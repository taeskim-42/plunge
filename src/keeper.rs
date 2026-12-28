use crate::ax;
use crate::cf::Cf;
use crate::ffi::*;
use crate::{guard, hud, human, keys, ledger, sys, vision};
use std::cell::Cell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime};

const GOES_BACK_WITHIN: Duration = Duration::from_millis(400);
const SLOW_APPS_TAKE: Duration = Duration::from_secs(10);
const HANDS_MAY_REST: Duration = Duration::from_millis(600);
const LOOK_EVERY: Duration = Duration::from_millis(1);
const APPS_MAY_BE_LATE: Duration = Duration::from_millis(1500);
const FRONT_WINDOW_ONLY: u32 = 1;
const A_MOMENT: f64 = 1.0;
const MORE_THAN_A_VISIT: Duration = Duration::from_millis(400);
const LOOK_FOR_LAUNCHERS_EVERY: Duration = Duration::from_millis(100);
const LAUNCHERS_TAKE: Duration = Duration::from_secs(3);
const A_LOOK_MAY_STILL_TELL: Duration = Duration::from_millis(50);

pub struct Keeper(Arc<AtomicBool>);

fn allowed() -> &'static Mutex<HashMap<i32, Instant>> {
    static ALLOWED: OnceLock<Mutex<HashMap<i32, Instant>>> = OnceLock::new();
    ALLOWED.get_or_init(Mutex::default)
}

fn note_for_other_plunges() -> Option<PathBuf> {
    sys::private_dir().ok().map(|d| d.join("front"))
}

const STAYS_BEHIND: &str = "the person set that nothing may come to the front on this Mac (PLUNGE_FRONT=never), and this step would do that now, so nothing was done and they were not asked. Work in the back: open pages with visit, and use click, type and scroll in them. visit needs a window of its own while they are using the browser or have no window of it on their desktop; do something else then and try again later. If the step cannot be done in the back, leave it and tell them; do not bring the app forward by other means";

fn rule_for_the_front(said: Option<&str>) -> Result<(), String> {
    match said.map(str::to_lowercase).as_deref() {
        None | Some("ask") => Ok(()),
        Some("never") => Err(STAYS_BEHIND.into()),
        Some(other) => Err(format!(
            "PLUNGE_FRONT (or the file ~/.config/plunge/bring_to_front) says {other:?}, but plunge knows only never and ask, so nothing came to the front; tell the person"
        )),
    }
}

pub fn front_is_free() -> Result<(), String> {
    rule_for_the_front(crate::model::setting("PLUNGE_FRONT", "bring_to_front")?.as_deref())
}

pub fn let_come_forward(app: i32) {
    if let Ok(mut apps) = allowed().lock() {
        apps.insert(app, Instant::now());
    }
    if let Some(note) = note_for_other_plunges() {
        let _ = sys::write_note(&note, &app.to_string());
    }
}

fn may_come_forward(app: i32, since: Instant) -> bool {
    let apps = allowed().lock();
    apps.is_ok_and(|a| a.get(&app).is_some_and(|at| *at >= since))
}

fn another_plunge_brought(place: Option<&Path>, app: i32, since: SystemTime) -> bool {
    let note = place.and_then(sys::read_note);
    note.is_some_and(|(written, named)| written >= since && named == app.to_string())
}

#[derive(Clone, Copy)]
struct Place {
    process: ProcessSerialNumber,
    pid: i32,
}

pub struct Loan {
    app: i32,
    home: Place,
    since: Instant,
    they_acted: bool,
    marked: Option<Cf>,
}

impl Loan {
    pub fn theirs_before(app: i32) -> Option<impl FnOnce(Option<Cf>) -> Loan> {
        let (process, pid) = ax::front_process().filter(|(_, pid)| *pid != app)?;
        let program = sys::app_path(pid);
        let is_an_app = program.is_some_and(|p| !guard::is_plunge(&p));
        let since = Instant::now();
        is_an_app.then_some(move |marked| Loan {
            app,
            home: Place { process, pid },
            since,
            they_acted: false,
            marked,
        })
    }

    pub fn notice_the_person(&mut self) {
        let answered = hud::last_answer().unwrap_or(self.since);
        self.they_acted |= human::person_acted_since(self.since.max(answered));
    }

    pub fn give_back(mut self) -> Option<Keeper> {
        let in_front = || ax::front_process().map(|(_, pid)| pid);
        human::let_input_arrive();
        let _ = human::wait_quiet(human::Input::Any, Instant::now() + HANDS_MAY_REST);
        self.notice_the_person();
        if !may_go_back(in_front(), self.app, self.they_acted) {
            return None;
        }
        let asked = Instant::now();
        unsafe { SetFrontProcessWithOptions(&self.home.process, FRONT_WINDOW_ONLY) };
        while in_front() == Some(self.app) && asked.elapsed() < GOES_BACK_WITHIN {
            std::thread::sleep(Duration::from_millis(5));
        }
        if let Some(window) = self.marked {
            match in_front() == Some(self.app) {
                true => unmark_once_it_left(Marked(window), self.app, asked),
                false => ledger::they_left_it(&window),
            }
        }
        Some(Keeper::of(self.app))
    }
}

struct Marked(Cf);

unsafe impl Send for Marked {}

fn unmark_once_it_left(marked: Marked, app: i32, asked: Instant) {
    std::thread::spawn(move || {
        let Marked(window) = { marked };
        while ax::front_process().is_some_and(|(_, pid)| pid == app) {
            if asked.elapsed() > SLOW_APPS_TAKE || human::person_acted_since(asked) {
                return;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        ledger::they_left_it(&window);
    });
}

fn may_go_back(front: Option<i32>, app: i32, they_acted: bool) -> bool {
    front == Some(app) && !they_acted
}

#[derive(Default)]
struct Watch {
    home: Option<Place>,
    visitor: Option<(i32, Instant)>,
}

impl Watch {
    fn starting_at(front: Option<Place>, app: i32) -> Watch {
        Watch {
            home: front.filter(|p| p.pid != app),
            visitor: None,
        }
    }

    fn give_back_to(
        &mut self,
        front: Place,
        app: i32,
        now: Instant,
        person_moved: impl Fn() -> bool,
    ) -> Option<Place> {
        if front.pid == app {
            self.visitor = None;
            if self.home.is_some() && person_moved() {
                self.home = None;
            }
            return self.home;
        }
        if self.home.is_some_and(|h| h.pid == front.pid) {
            self.visitor = None;
            return None;
        }
        let since = match self.visitor {
            Some((pid, since)) if pid == front.pid => since,
            _ => now,
        };
        self.visitor = Some((front.pid, since));
        if now.duration_since(since) >= MORE_THAN_A_VISIT {
            self.home = Some(front);
        }
        None
    }
}

impl Keeper {
    pub fn of(app: i32) -> Keeper {
        let done = Arc::new(AtomicBool::new(false));
        let own = done.clone();
        std::thread::spawn(move || keep(app, &own));
        Keeper(done)
    }
}

impl Drop for Keeper {
    fn drop(&mut self) {
        self.0.store(true, Ordering::SeqCst);
    }
}

struct Launchers {
    seen: Arc<Mutex<Option<Instant>>>,
    looking: Arc<AtomicBool>,
    over: Arc<AtomicBool>,
}

impl Launchers {
    fn watched_with(look: impl Fn() -> bool + Send + 'static) -> Launchers {
        let seen = Arc::new(Mutex::new(look().then(Instant::now)));
        let looking = Arc::new(AtomicBool::new(false));
        let over = Arc::new(AtomicBool::new(false));
        let (note, looks, ends) = (seen.clone(), looking.clone(), over.clone());
        std::thread::spawn(move || {
            while !ends.load(Ordering::SeqCst) {
                std::thread::sleep(LOOK_FOR_LAUNCHERS_EVERY);
                let at = Instant::now();
                looks.store(true, Ordering::SeqCst);
                if look()
                    && let Ok(mut seen) = note.lock()
                {
                    *seen = Some(at);
                }
                looks.store(false, Ordering::SeqCst);
            }
        });
        Launchers {
            seen,
            looking,
            over,
        }
    }

    fn may_still_tell(&self, came: Instant) -> bool {
        self.looking.load(Ordering::SeqCst) && came.elapsed() < A_LOOK_MAY_STILL_TELL
    }

    fn one_was_open_lately(&self) -> bool {
        let seen = self.seen.lock().ok().and_then(|seen| *seen);
        seen.is_some_and(|at| at.elapsed() < LAUNCHERS_TAKE)
    }
}

impl Drop for Launchers {
    fn drop(&mut self) {
        self.over.store(true, Ordering::SeqCst);
    }
}

#[derive(Clone, Copy, Default)]
struct Spent {
    rounds: u32,
    on_the_person: Duration,
    on_the_note: Duration,
    longest_look: Duration,
    longest_rest: Duration,
}

impl Spent {
    fn story(&self) -> String {
        format!(
            "rounds {}, asking about the person {}, reading the note {}, longest look at the front {}, longest rest {}",
            self.rounds,
            ms(self.on_the_person),
            ms(self.on_the_note),
            ms(self.longest_look),
            ms(self.longest_rest)
        )
    }
}

fn ms(t: Duration) -> String {
    format!("{:.1} ms", t.as_secs_f64() * 1000.0)
}

fn timed<T>(
    spent: &Cell<Spent>,
    does: impl FnOnce() -> T,
    note: impl FnOnce(&mut Spent, Duration),
) -> T {
    let start = Instant::now();
    let done = does();
    let mut now = spent.get();
    note(&mut now, start.elapsed());
    spent.set(now);
    done
}

struct Visit {
    came: Instant,
    first_asked: Option<(Instant, Spent)>,
    asks: u32,
    longest_ask: Duration,
}

impl Visit {
    fn begins() -> Visit {
        Visit {
            came: Instant::now(),
            first_asked: None,
            asks: 0,
            longest_ask: Duration::ZERO,
        }
    }

    fn ask_for(&mut self, home: &Place, spent: Spent) {
        let asked = Instant::now();
        unsafe { SetFrontProcessWithOptions(&home.process, FRONT_WINDOW_ONLY) };
        self.first_asked.get_or_insert((asked, spent));
        self.asks += 1;
        self.longest_ask = self.longest_ask.max(asked.elapsed());
    }

    fn story(&self, spent: Spent) -> String {
        let asked = self.first_asked.map(|(at, _)| ms(at - self.came));
        let before = self.first_asked.map_or(spent, |(_, before)| before);
        format!(
            "in front {}, first asked back after {}, asks {}, longest ask {}; until then: {}",
            ms(self.came.elapsed()),
            asked.unwrap_or("never".into()),
            self.asks,
            ms(self.longest_ask),
            before.story()
        )
    }

    fn note_it(self, spent: Spent) {
        use std::io::Write;
        let mut lines = std::fs::File::options();
        let log = sys::dev_hook("PLUNGE_FRONT_LOG")
            .and_then(|at| sys::own_file(at.as_ref(), lines.append(true).create(true)));
        if let Some(mut log) = log {
            let _ = writeln!(log, "{}", self.story(spent));
        }
    }
}

fn keep(app: i32, done: &AtomicBool) {
    let (start, clock) = (Instant::now(), SystemTime::now());
    let place = || ax::front_process().map(|(process, pid)| Place { process, pid });
    let mut watch = Watch::starting_at(place(), app);
    let mut chord_held: Option<Instant> = None;
    let mut ends: Option<Instant> = None;
    let mut visit: Option<Visit> = None;
    let launchers = Launchers::watched_with(vision::launcher_open);
    let note = note_for_other_plunges();
    let spent = Cell::new(Spent::default());
    let on_the_person = |s: &mut Spent, took| s.on_the_person += took;
    let on_the_note = |s: &mut Spent, took| s.on_the_note += took;
    let on_a_look = |s: &mut Spent, took| s.longest_look = s.longest_look.max(took);
    let on_a_rest = |s: &mut Spent, took| s.longest_rest = s.longest_rest.max(took);
    while !may_come_forward(app, start) && ends.is_none_or(|t| Instant::now() < t) {
        if ends.is_none() && done.load(Ordering::SeqCst) {
            ends = Some(Instant::now() + APPS_MAY_BE_LATE);
        }
        if timed(
            &spent,
            || human::holds(keys::CMD | keys::CTRL),
            on_the_person,
        ) {
            chord_held = Some(Instant::now());
        }
        let moved = || {
            launchers.one_was_open_lately()
                || chord_held.is_some_and(|t| t.elapsed().as_secs_f64() < A_MOMENT)
                || timed(&spent, || human::clicked_or_swiped(A_MOMENT), on_the_person)
                || timed(
                    &spent,
                    || another_plunge_brought(note.as_deref(), app, clock),
                    on_the_note,
                )
        };
        let already = visit.is_none() && moved();
        let front = timed(&spent, place, on_a_look);
        match front.is_some_and(|f| f.pid == app) {
            true if visit.is_none() => {
                spent.set(Spent::default());
                visit = Some(Visit::begins());
            }
            true => {}
            false => _ = visit.take().map(|v| v.note_it(spent.get())),
        };
        spent.update(|s| Spent {
            rounds: s.rounds + 1,
            ..s
        });
        let waits = visit
            .as_ref()
            .is_some_and(|v| launchers.may_still_tell(v.came));
        let judged = front.filter(|_| !waits);
        let back =
            judged.and_then(|f| watch.give_back_to(f, app, Instant::now(), || already || moved()));
        if let (Some(home), Some(visit)) = (back, visit.as_mut()) {
            visit.ask_for(&home, spent.get());
        }
        timed(&spent, || std::thread::sleep(LOOK_EVERY), on_a_rest);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_word_that_plunge_does_not_know_keeps_everything_behind_too() {
        assert!(rule_for_the_front(None).is_ok() && rule_for_the_front(Some("ask")).is_ok());
        for said in ["never", "Never", "nevr", "off"] {
            assert!(rule_for_the_front(Some(said)).is_err(), "{said}");
        }
    }

    const APP: i32 = 1;
    const THEIRS: i32 = 2;
    const OTHER: i32 = 3;

    fn at(pid: i32) -> Place {
        Place {
            process: ProcessSerialNumber::default(),
            pid,
        }
    }

    fn backs(start: i32, seen: &[(u64, i32, bool)]) -> Vec<Option<i32>> {
        let mut watch = Watch::starting_at(Some(at(start)), APP);
        let t = Instant::now();
        seen.iter()
            .map(|(ms, front, moved)| {
                let now = t + Duration::from_millis(*ms);
                let back = watch.give_back_to(at(*front), APP, now, || *moved);
                back.map(|p| p.pid)
            })
            .collect()
    }

    #[test]
    fn the_front_goes_back_only_from_the_app_it_was_lent_to_and_only_if_nobody_acted() {
        assert!(may_go_back(Some(APP), APP, false));
        assert!(!may_go_back(Some(APP), APP, true));
        assert!(!may_go_back(Some(OTHER), APP, false));
        assert!(!may_go_back(None, APP, false));
    }

    #[test]
    fn a_slow_look_at_the_windows_does_not_hold_up_the_way_back() {
        const SLOW: Duration = Duration::from_millis(400);
        let looks = Arc::new(std::sync::atomic::AtomicU32::new(0));
        let counted = looks.clone();
        let launchers = Launchers::watched_with(move || {
            let before = counted.fetch_add(1, Ordering::SeqCst);
            if before > 0 {
                std::thread::sleep(SLOW);
            }
            before == 1
        });
        assert!(!launchers.one_was_open_lately());
        let start = Instant::now();
        let mut longest = Duration::ZERO;
        while !launchers.one_was_open_lately() {
            let asked = Instant::now();
            launchers.one_was_open_lately();
            longest = longest.max(asked.elapsed());
            assert!(start.elapsed() < SLOW * 20, "it never saw the launcher");
            std::thread::sleep(LOOK_EVERY);
        }
        assert!(looks.load(Ordering::SeqCst) >= 2);
        assert!(longest < SLOW / 4, "asking took {longest:?}");
    }

    #[test]
    fn a_look_that_is_under_way_is_waited_for_but_not_long() {
        let ends = Arc::new(AtomicBool::new(false));
        let (first, until) = (AtomicBool::new(true), ends.clone());
        let launchers = Launchers::watched_with(move || {
            while !first.swap(false, Ordering::SeqCst) && !until.load(Ordering::SeqCst) {
                std::thread::sleep(LOOK_EVERY);
            }
            false
        });
        assert!(
            !launchers.may_still_tell(Instant::now()),
            "none is under way"
        );
        let start = Instant::now();
        while !launchers.may_still_tell(Instant::now()) {
            assert!(start.elapsed() < Duration::from_secs(20), "it never looked");
            std::thread::sleep(LOOK_EVERY);
        }
        let came = Instant::now();
        while launchers.may_still_tell(came) {
            std::thread::sleep(LOOK_EVERY);
        }
        assert!(
            came.elapsed() >= A_LOOK_MAY_STILL_TELL,
            "it was not waited for"
        );
        ends.store(true, Ordering::SeqCst);
    }

    #[test]
    fn a_visit_tells_what_the_time_before_the_first_ask_went_on() {
        let spent = Cell::new(Spent::default());
        let nap = Duration::from_millis(3);
        let rests = |s: &mut Spent, took| s.longest_rest = s.longest_rest.max(took);
        assert_eq!(timed(&spent, || std::thread::sleep(nap), rests), ());
        assert!(spent.get().longest_rest >= nap);
        let before = Spent {
            rounds: 7,
            on_the_person: Duration::from_micros(200_100),
            ..Spent::default()
        };
        let later = Spent {
            rounds: 900,
            ..before
        };
        let mut visit = Visit::begins();
        assert!(visit.story(later).contains("until then: rounds 900"));
        visit.first_asked = Some((visit.came + Duration::from_micros(281_100), before));
        let told = visit.story(later);
        assert!(told.contains("first asked back after 281.1 ms"), "{told}");
        assert!(
            told.contains(
                "until then: rounds 7, asking about the person 200.1 ms, reading the note 0.0 ms"
            ),
            "{told}"
        );
    }

    #[test]
    fn the_front_goes_back_only_when_the_app_took_it_by_itself() {
        let took_it = [(10, THEIRS, false), (20, APP, false)];
        assert_eq!(backs(THEIRS, &took_it), [None, Some(THEIRS)]);
        let person_went = [(10, THEIRS, false), (20, APP, true), (30, APP, false)];
        assert_eq!(backs(THEIRS, &person_went), [None, None, None]);
        let was_there = [(10, APP, false), (900, APP, false)];
        assert_eq!(backs(APP, &was_there), [None, None]);
    }

    #[test]
    fn a_short_visit_of_another_app_is_not_where_the_person_is() {
        let visit = [(10, APP, false), (20, OTHER, false), (150, APP, false)];
        assert_eq!(backs(APP, &visit), [None, None, None]);
        let visit = [(10, OTHER, false), (100, APP, false)];
        assert_eq!(backs(THEIRS, &visit), [None, Some(THEIRS)]);
        let moved_on = [(10, OTHER, false), (420, OTHER, false), (430, APP, false)];
        assert_eq!(backs(THEIRS, &moved_on), [None, None, Some(OTHER)]);
        assert_eq!(backs(APP, &moved_on), [None, None, Some(OTHER)]);
    }
}
