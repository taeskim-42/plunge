use crate::cf::{self, Cf};
use crate::{ax, guard, hud, human, strip, sys, tab, turns, vision};
use std::sync::Mutex;
use std::time::{Duration, Instant};

const THEY_CHOSE_IT: Duration = Duration::from_secs(3);
const TRIES_AGAIN: Duration = Duration::from_secs(3);
const COMES_AFTER_A_CLICK: Duration = Duration::from_millis(600);

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Stand {
    closed_without_them: bool,
    they_use_it: bool,
    in_a_field: bool,
    waits_for_the_keyboard: bool,
    astray: Option<Instant>,
    not_before: Option<Instant>,
}

#[derive(Clone)]
struct Debt {
    pid: i32,
    window: Cf,
    own: Cf,
    theirs: Cf,
    stand: Stand,
}

unsafe impl Send for Debt {}

#[derive(Clone, Copy, PartialEq)]
enum Front {
    PlungesTab,
    AfterItClosed,
    Another,
}

#[derive(Clone, Copy, PartialEq)]
enum On {
    AControl,
    AField,
}

#[derive(Clone, Copy)]
struct Sight {
    over: bool,
    front: Front,
    before_them: bool,
    they_are_there: bool,
    a_moment_away: bool,
    they_use_the_browser: bool,
    they_clicked: Option<On>,
    keyboard_in_a_field: bool,
    another_works: bool,
    resting: bool,
}

#[derive(Debug, PartialEq)]
enum Next {
    Forget,
    Wait,
    Pay,
}

impl Stand {
    fn after(self, seen: &Sight, now: Instant) -> (Stand, Next) {
        let there = seen.they_are_there;
        let clicked = there && seen.they_clicked.is_some();
        let begins_to_use_it = clicked && seen.front == Front::PlungesTab;
        let clicked_a_field = match seen.they_clicked.filter(|_| there) {
            Some(on) => on == On::AField && seen.front == Front::PlungesTab,
            None => self.waits_for_the_keyboard,
        };
        let waits_for_the_keyboard = clicked_a_field && !seen.keyboard_in_a_field;
        let in_a_field = match seen.before_them {
            true => seen.keyboard_in_a_field || waits_for_the_keyboard,
            false => self.in_a_field,
        };
        let in_another_app = !seen.before_them && !seen.they_use_the_browser;
        let has_not_left =
            seen.before_them || seen.a_moment_away || in_another_app && self.in_a_field;
        let closed_just_now = !there && seen.front == Front::AfterItClosed;
        let stand = Stand {
            closed_without_them: self.closed_without_them || closed_just_now,
            they_use_it: has_not_left && (self.they_use_it || begins_to_use_it),
            in_a_field: has_not_left && in_a_field,
            waits_for_the_keyboard: has_not_left && waits_for_the_keyboard,
            astray: None,
            ..self
        };
        match seen.front {
            _ if seen.over => (stand, Next::Forget),
            Front::AfterItClosed if !stand.closed_without_them => (stand, Next::Forget),
            Front::AfterItClosed | Front::Another if clicked => (stand, Next::Forget),
            Front::Another => {
                let counts = there && !seen.another_works;
                let astray = self.astray.or(Some(now)).filter(|_| counts);
                let chosen = astray.is_some_and(|t| now.duration_since(t) > THEY_CHOSE_IT);
                match chosen {
                    true => (stand, Next::Forget),
                    false => (Stand { astray, ..stand }, Next::Wait),
                }
            }
            Front::PlungesTab | Front::AfterItClosed => {
                let left_alone = seen.resting && !seen.they_use_the_browser;
                let can = (there || left_alone) && !stand.they_use_it;
                match can && self.not_before.is_none_or(|t| now >= t) {
                    true => (stand, Next::Pay),
                    false => (stand, Next::Wait),
                }
            }
        }
    }
}

impl Debt {
    fn is(&self, other: &Debt) -> bool {
        let pairs = [
            (&self.window, &other.window),
            (&self.own, &other.own),
            (&self.theirs, &other.theirs),
        ];
        pairs.iter().all(|(a, b)| cf::same(a, b))
    }

    fn is_over(&self) -> bool {
        ax::gone(&self.window) || ax::is_gone(&self.theirs) || ax::is_on(&self.theirs)
    }

    fn front(&self) -> Front {
        match ax::is_on(&self.own) {
            true => Front::PlungesTab,
            false if ax::is_gone(&self.own) => Front::AfterItClosed,
            false => Front::Another,
        }
    }

    fn another_program_took(&self, click: (f64, f64)) -> bool {
        let taker = ax::pid_at(None, click).filter(|taker| *taker != self.pid);
        let program = taker.and_then(sys::app_path);
        program.is_some_and(|p| !guard::is_plunge(&p))
    }

    fn they_clicked(&self, looked_at: Instant) -> Option<On> {
        let before = looked_at.checked_sub(COMES_AFTER_A_CLICK);
        let since = before.max(hud::last_answer()).unwrap_or(looked_at);
        let at = human::clicked_since(since)?;
        let lies_in = |el: &Cf| ax::frame_of(el).is_some_and(|f| ax::holds(f, at));
        if vision::is_on_a_sign(at) || self.another_program_took(at) {
            return None;
        }
        if lies_in(&self.own) {
            return Some(On::AControl);
        }
        match lies_in(&self.window).then(|| ax::under_a_click(self.pid, at))? {
            ax::Under::Nothing => None,
            ax::Under::AControl => Some(On::AControl),
            ax::Under::AField(_) => Some(On::AField),
        }
    }

    fn they_are_a_moment_away(&self) -> bool {
        let Some((_, front)) = ax::front_process() else {
            return false;
        };
        if front == self.pid {
            let used = ax::browser_window_in_use(self.pid);
            return used.is_some_and(|w| !strip::look(&w).shows_a_strip());
        }
        let asks = |p: String| guard::asks_for_permission(&p) || guard::asks_the_person(&p);
        sys::app_path(front).is_some_and(asks)
    }

    fn seen(&self, resting: bool, looked_at: Instant) -> Sight {
        let front = self.front();
        let before_them = tab::is_before_them(self.pid, &self.window);
        let there = before_them && !tab::only_plunge_is_in(self.pid);
        let may_click = there && hud::told_to_stop().is_none();
        let used_it = self.stand.they_use_it && !before_them;
        let types_into_it = self.stand.they_use_it && before_them && front == Front::PlungesTab;
        Sight {
            over: self.is_over(),
            front,
            before_them,
            they_are_there: there,
            a_moment_away: used_it && self.they_are_a_moment_away(),
            they_use_the_browser: there || tab::the_person_is_in(self.pid, None),
            they_clicked: may_click.then(|| self.they_clicked(looked_at)).flatten(),
            keyboard_in_a_field: types_into_it && ax::field_with_the_keyboard(self.pid).is_some(),
            another_works: front == Front::Another && turns::another_works(self.pid),
            resting,
        }
    }
}

static OWED: Mutex<Vec<Debt>> = Mutex::new(Vec::new());

fn with<T>(what: impl FnOnce(&mut Vec<Debt>) -> T) -> Option<T> {
    OWED.lock().ok().map(|mut owed| what(&mut owed))
}

fn all() -> Vec<Debt> {
    with(|owed| owed.clone()).unwrap_or_default()
}

fn keep(seen: &Debt, stand: Option<Stand>) {
    let is_unchanged = |d: &Debt| d.is(seen) && d.stand == seen.stand;
    with(|owed| match stand {
        Some(stand) => {
            let same = owed.iter_mut().filter(|d| is_unchanged(d));
            same.for_each(|d| d.stand = stand);
        }
        None => owed.retain(|d| !is_unchanged(d)),
    });
}

pub fn owe(pid: i32, window: &Cf, own: &Cf, theirs: Option<Cf>) {
    with(|owed| {
        let of_the_window = |d: &Debt| cf::same(&d.window, window);
        owed.retain(|d| !of_the_window(d) || !ax::is_gone(&d.theirs));
        match owed.iter_mut().find(|d| of_the_window(d)) {
            Some(debt) => {
                debt.own = own.clone();
                debt.stand = Stand {
                    they_use_it: debt.stand.they_use_it,
                    ..Stand::default()
                };
            }
            None => owed.extend(theirs.map(|theirs| Debt {
                pid,
                window: window.clone(),
                own: own.clone(),
                theirs,
                stand: Stand::default(),
            })),
        }
    });
}

pub fn covers_it_instead(window: &Cf, before: &Cf, now: &Cf) {
    with(|owed| {
        let same = |d: &&mut Debt| cf::same(&d.window, window) && cf::same(&d.own, before);
        for debt in owed.iter_mut().filter(same) {
            debt.own = now.clone();
            debt.stand.closed_without_them = false;
        }
    });
}

pub fn plunge_closes(own: &Cf, yes: bool) {
    with(|owed| {
        let same = owed.iter_mut().filter(|d| cf::same(&d.own, own));
        same.for_each(|d| d.stand.closed_without_them = yes);
    });
}

pub fn they_use_it(window: &Cf) -> bool {
    let set = |owed: &mut Vec<Debt>| {
        let same = owed.iter_mut().filter(|d| cf::same(&d.window, window));
        same.fold(false, |is_new, d| {
            is_new | !std::mem::replace(&mut d.stand.they_use_it, true)
        })
    };
    with(set).unwrap_or(false)
}

pub fn they_left_it(window: &Cf) {
    with(|owed| {
        let same = owed.iter_mut().filter(|d| cf::same(&d.window, window));
        same.for_each(|d| d.stand.they_use_it = false);
    });
}

pub fn nobody_uses_one_in(browser: i32) {
    with(|owed| {
        let there = owed.iter_mut().filter(|d| d.pid == browser);
        there.for_each(|d| d.stand.they_use_it = false);
    });
}

pub fn is_empty() -> bool {
    with(|owed| owed.is_empty()).unwrap_or(true)
}

pub fn has_one_due(resting: bool, looked_at: Instant) -> bool {
    let mut due = false;
    for debt in all() {
        let seen = debt.seen(resting, looked_at);
        let (stand, next) = debt.stand.after(&seen, Instant::now());
        due |= next == Next::Pay;
        keep(&debt, (next != Next::Forget).then_some(stand));
    }
    due
}

pub fn pay_what_is_due(resting: bool) -> Vec<Cf> {
    let mut paid = Vec::new();
    for debt in all() {
        let seen = debt.seen(resting, Instant::now());
        let (stand, next) = debt.stand.after(&seen, Instant::now());
        let choose = || strip::choose(debt.pid, &debt.window, &debt.theirs);
        let chosen = (next == Next::Pay).then(|| match seen.they_are_there {
            true => Some(choose()),
            false => turns::unless_another_works(debt.pid, choose),
        });
        match chosen.flatten() {
            Some(true) => {
                paid.push(debt.own.clone());
                keep(&debt, None);
            }
            Some(false) => {
                let not_before = Some(Instant::now() + TRIES_AGAIN);
                keep(
                    &debt,
                    Some(Stand {
                        not_before,
                        ..stand
                    }),
                );
            }
            None => keep(&debt, (next != Next::Forget).then_some(stand)),
        }
    }
    paid
}

pub fn give_all_back() {
    for debt in all() {
        let covers = debt.front() != Front::Another;
        if covers && !debt.stand.they_use_it && !debt.is_over() {
            strip::choose(debt.pid, &debt.window, &debt.theirs);
        }
    }
    with(Vec::clear);
}

#[cfg(test)]
mod tests {
    use super::*;

    const PLUNGES_TAB: Sight = Sight {
        over: false,
        front: Front::PlungesTab,
        before_them: false,
        they_are_there: false,
        a_moment_away: false,
        they_use_the_browser: false,
        they_clicked: None,
        keyboard_in_a_field: false,
        another_works: false,
        resting: false,
    };
    const THEY_ARE_THERE: Sight = Sight {
        before_them: true,
        they_are_there: true,
        they_use_the_browser: true,
        ..PLUNGES_TAB
    };

    fn at(start: Instant, ms: u64) -> Instant {
        start + Duration::from_millis(ms)
    }

    fn ends(steps: &[(u64, Sight)]) -> Vec<Next> {
        let start = Instant::now();
        let mut stand = Stand::default();
        let step = |(ms, seen): &(u64, Sight)| {
            let (after, next) = stand.after(seen, at(start, *ms));
            stand = after;
            next
        };
        steps.iter().map(step).collect()
    }

    #[test]
    fn the_tab_they_left_comes_back_when_they_come_or_when_plunge_rests() {
        let rests = Sight {
            resting: true,
            ..PLUNGES_TAB
        };
        assert_eq!(ends(&[(0, PLUNGES_TAB)]), [Next::Wait]);
        assert_eq!(ends(&[(0, THEY_ARE_THERE)]), [Next::Pay]);
        assert_eq!(ends(&[(0, rests)]), [Next::Pay]);
        let over = Sight {
            over: true,
            ..THEY_ARE_THERE
        };
        assert_eq!(ends(&[(0, over)]), [Next::Forget]);
    }

    #[test]
    fn a_page_they_clicked_into_stays_until_they_leave_the_window() {
        let clicked = Sight {
            they_clicked: Some(On::AControl),
            ..THEY_ARE_THERE
        };
        let rests_there = Sight {
            resting: true,
            ..THEY_ARE_THERE
        };
        let gone_and_resting = Sight {
            resting: true,
            ..PLUNGES_TAB
        };
        let steps = [
            (0, clicked),
            (100, THEY_ARE_THERE),
            (30_000, rests_there),
            (30_100, PLUNGES_TAB),
            (30_200, THEY_ARE_THERE),
        ];
        let expected = [Next::Wait, Next::Wait, Next::Wait, Next::Wait, Next::Pay];
        assert_eq!(ends(&steps), expected);
        let steps = [(0, clicked), (100, gone_and_resting)];
        assert_eq!(ends(&steps), [Next::Wait, Next::Pay]);
    }

    #[test]
    fn a_page_whose_field_they_fill_in_waits_while_they_fetch_a_password_elsewhere() {
        let clicked = Sight {
            they_clicked: Some(On::AControl),
            ..THEY_ARE_THERE
        };
        let in_the_field = Sight {
            keyboard_in_a_field: true,
            ..THEY_ARE_THERE
        };
        let in_another_app = Sight {
            resting: true,
            ..PLUNGES_TAB
        };
        let in_another_window = Sight {
            they_use_the_browser: true,
            ..PLUNGES_TAB
        };
        let to_the_field = [(0, clicked), (120, in_the_field)];
        let fetches = [(5_000, in_another_app), (90_000, in_another_app)];
        let steps = [&to_the_field[..], &fetches, &[(95_000, in_the_field)]].concat();
        assert_eq!(ends(&steps), [const { Next::Wait }; 5]);
        let steps = [&to_the_field[..], &[(5_000, in_another_window)]].concat();
        let comes_back = [&steps[..], &[(9_000, THEY_ARE_THERE)]].concat();
        let expected = [Next::Wait, Next::Wait, Next::Wait, Next::Pay];
        assert_eq!(ends(&comes_back), expected);
        let out_of_the_field = [&to_the_field[..], &[(300, THEY_ARE_THERE)]].concat();
        let steps = [&out_of_the_field[..], &fetches[..1]].concat();
        assert_eq!(ends(&steps), expected);
    }

    #[test]
    fn a_first_click_on_a_field_counts_though_it_only_brought_the_browser_forward() {
        let clicked = |on| Sight {
            they_clicked: Some(on),
            ..THEY_ARE_THERE
        };
        let in_another_app = Sight {
            resting: true,
            ..PLUNGES_TAB
        };
        let fetches = [(4_000, in_another_app), (90_000, in_another_app)];
        let twice = [
            &fetches[..],
            &[(95_000, THEY_ARE_THERE)],
            &[(99_000, in_another_app)],
        ]
        .concat();
        let on_a_field = [(0, clicked(On::AField)), (700, THEY_ARE_THERE)];
        let steps = [&on_a_field[..], &twice].concat();
        assert_eq!(ends(&steps), [const { Next::Wait }; 6]);
        let beside_it = [&on_a_field[..], &[(2_000, clicked(On::AControl))]].concat();
        let steps = [&beside_it[..], &fetches[..1]].concat();
        let expected = [Next::Wait, Next::Wait, Next::Wait, Next::Pay];
        assert_eq!(ends(&steps), expected);
    }

    #[test]
    fn a_page_they_use_waits_for_them_during_a_login_window_or_while_they_only_read() {
        let clicked = Sight {
            they_clicked: Some(On::AControl),
            ..THEY_ARE_THERE
        };
        let in_a_small_window = Sight {
            a_moment_away: true,
            they_use_the_browser: true,
            resting: true,
            ..PLUNGES_TAB
        };
        let steps = [
            (0, clicked),
            (5_000, in_a_small_window),
            (9_000, THEY_ARE_THERE),
        ];
        assert_eq!(ends(&steps), [Next::Wait, Next::Wait, Next::Wait]);
        let brought_forward = Stand {
            they_use_it: true,
            ..Stand::default()
        };
        let only_read = Sight {
            before_them: true,
            resting: true,
            ..PLUNGES_TAB
        };
        let (stand, next) = brought_forward.after(&only_read, Instant::now());
        assert_eq!((stand.they_use_it, next), (true, Next::Wait));
    }

    #[test]
    fn in_every_order_of_steps_a_field_they_chose_keeps_the_page_and_another_window_ends_it() {
        let clicked = |on| Sight {
            they_clicked: Some(on),
            ..THEY_ARE_THERE
        };
        let in_the_field = Sight {
            keyboard_in_a_field: true,
            ..THEY_ARE_THERE
        };
        let in_another_app = Sight {
            resting: true,
            ..PLUNGES_TAB
        };
        let in_another_window = Sight {
            they_use_the_browser: true,
            ..PLUNGES_TAB
        };
        let steps = [
            clicked(On::AField),
            clicked(On::AControl),
            in_the_field,
            THEY_ARE_THERE,
            in_another_app,
            in_another_window,
        ];
        const LONGEST: u32 = 6;
        for order in 0..steps.len().pow(LONGEST) {
            let digits = (0..LONGEST).map(|n| order / steps.len().pow(n) % steps.len());
            let chosen: Vec<usize> = digits.collect();
            let sights: Vec<(u64, Sight)> = chosen
                .iter()
                .enumerate()
                .map(|(n, step)| (n as u64 * 700, steps[*step]))
                .collect();
            let next = ends(&sights);
            for n in 1..chosen.len() {
                let since = chosen[..n].iter().rposition(|step| *step < 2 || *step == 5);
                let last = since.map(|at| chosen[at]);
                let undisturbed = since.is_some_and(|at| {
                    let after = &chosen[at + 1..=n];
                    let typed = after.iter().position(|step| *step == 2);
                    typed.is_none_or(|typed| !after[typed..].contains(&3))
                });
                let stays = matches!(chosen[n], 3 | 4);
                if last == Some(0) && undisturbed && stays {
                    assert_eq!(next[n], Next::Wait, "covered at {n} in {chosen:?}");
                }
                if last == Some(5) && chosen[n] == 3 {
                    assert_eq!(next[n], Next::Pay, "kept from them at {n} in {chosen:?}");
                }
            }
        }
    }

    #[test]
    fn a_click_in_another_app_is_no_click_into_the_page() {
        let elsewhere = Sight {
            they_clicked: Some(On::AControl),
            ..PLUNGES_TAB
        };
        let steps = [(0, elsewhere), (100, THEY_ARE_THERE)];
        assert_eq!(ends(&steps), [Next::Wait, Next::Pay]);
    }

    #[test]
    fn a_tab_they_chose_themselves_is_not_covered_by_the_old_one() {
        let another = Sight {
            front: Front::Another,
            ..THEY_ARE_THERE
        };
        let steps = [(0, another), (2_900, another), (3_100, another)];
        assert_eq!(ends(&steps), [Next::Wait, Next::Wait, Next::Forget]);
        let left = Sight {
            front: Front::Another,
            ..PLUNGES_TAB
        };
        let steps = [(0, another), (2_000, left), (4_000, another)];
        assert_eq!(ends(&steps), [Next::Wait, Next::Wait, Next::Wait]);
        let clicked = Sight {
            they_clicked: Some(On::AControl),
            another_works: true,
            ..another
        };
        assert_eq!(ends(&[(0, clicked)]), [Next::Forget]);
    }

    #[test]
    fn the_tab_of_another_plunge_is_not_taken_for_their_choice() {
        let another = Sight {
            front: Front::Another,
            another_works: true,
            ..THEY_ARE_THERE
        };
        let steps = [(0, another), (10_000, another), (10_100, THEY_ARE_THERE)];
        assert_eq!(ends(&steps), [Next::Wait, Next::Wait, Next::Pay]);
    }

    #[test]
    fn who_closed_the_page_decides_what_comes_after_it() {
        let closed = Sight {
            front: Front::AfterItClosed,
            ..THEY_ARE_THERE
        };
        assert_eq!(ends(&[(0, closed)]), [Next::Forget]);
        let by_plunge = Stand {
            closed_without_them: true,
            ..Stand::default()
        };
        let (_, next) = by_plunge.after(&closed, Instant::now());
        assert_eq!(next, Next::Pay);
        let by_itself = Sight {
            front: Front::AfterItClosed,
            ..PLUNGES_TAB
        };
        let steps = [(0, by_itself), (5_000, closed)];
        assert_eq!(ends(&steps), [Next::Wait, Next::Pay]);
        let clicked_another_tab = Sight {
            they_clicked: Some(On::AControl),
            ..closed
        };
        let steps = [(0, by_itself), (5_000, clicked_another_tab)];
        assert_eq!(ends(&steps), [Next::Wait, Next::Forget]);
    }

    #[test]
    fn work_in_another_window_of_the_browser_costs_no_time_when_they_come() {
        let in_another_window = Sight {
            they_use_the_browser: true,
            resting: true,
            ..PLUNGES_TAB
        };
        let comes = Sight {
            resting: true,
            ..THEY_ARE_THERE
        };
        let steps = [
            (0, in_another_window),
            (120, in_another_window),
            (240, comes),
        ];
        assert_eq!(ends(&steps), [Next::Wait, Next::Wait, Next::Pay]);
        let start = Instant::now();
        let failed = Stand {
            not_before: Some(at(start, 3_000)),
            ..Stand::default()
        };
        assert_eq!(failed.after(&comes, at(start, 100)).1, Next::Wait);
        assert_eq!(failed.after(&comes, at(start, 3_000)).1, Next::Pay);
    }
}
