use crate::ax::{self, App, Frame, Snapshot};
use crate::cf::{self, Cf};
use crate::sight::{self, View};
use crate::strip::{self, EVERY_TAB, Looks};
use crate::turns::{self, Alone};
use crate::{grant, guard, hud, human, ledger, say, sys, vision};
use serde_json::{Value, json};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

const LOOK_EVERY: Duration = Duration::from_millis(120);
const LOOK_NOW_AND_THEN: Duration = Duration::from_millis(400);
pub const STAYS: Duration = Duration::from_secs(25);
const JUST_BEFORE: Duration = Duration::from_millis(1500);
const OPENS_WITHIN: Duration = Duration::from_secs(5);
const FETCHES_SOMETHING: Duration = Duration::from_secs(5 * 60);
const COMES_AFTER_A_CLICK: Duration = Duration::from_millis(600);
pub const WAITS_FOR_THE_PERSON: Duration = Duration::from_secs(20);
const SHOWS_A_PAGE: Duration = Duration::from_secs(4);
const LOOKS_AGAIN_AFTER: Duration = Duration::from_secs(1);
const LOOK_AT_THE_EDGES_EVERY: u32 = 8;

const ELSEWHERE: &str = "another tab is in front in the window plunge works in, and the person may be using it, so nothing was read or done there. Only if you opened that tab yourself, or the person wants you to work there, call observe with tab: \"front\"";
const CLOSED: &str = "the tab plunge worked in is closed or was moved to another window, so nothing was read or done. If you did not close it, the person may have: ask them before you open that page again. Only if the person wants you to work in the tab that is in front now, call observe with tab: \"front\"";
pub const THEY_ARE_THERE: &str = "the person is using this browser and your page is behind their tab, so plunge waited and did nothing here. Do not ask them to leave. Send this and what follows it again in a minute, or visit the address again: plunge then opens it in a window of its own beside theirs";
const NOT_CHOSEN: &str = "your page is open in a tab behind the others, but plunge could not put that tab in front inside its window, so nothing was done; send this again once, and if it stays so, use close and visit the address again";
const NO_PAGE_YET: &str = "a new tab opened, but plunge cannot read a page in it yet, so nothing more was done; observe in a moment, and if it stays so, call observe with tab: \"front\"";

#[derive(Clone, Copy, PartialEq)]
pub enum Own {
    Window,
    Tab,
    Popup,
}

#[derive(Clone)]
pub struct Hold {
    pid: i32,
    app: String,
    title: String,
    window: Cf,
    tab: Option<Cf>,
    page: Cf,
    tabs: Vec<Cf>,
    windows: Vec<u32>,
    own: Option<Own>,
    came_from: Option<Box<Hold>>,
}

unsafe impl Send for Hold {}

fn is_one_of(all: &[Cf], one: &Cf) -> bool {
    all.iter().any(|a| cf::same(a, one))
}

impl Hold {
    pub fn of_window(app: &App, window: &Cf) -> Option<Hold> {
        let looks = strip::look_with(window, EVERY_TAB);
        let page = looks.page.clone()?;
        let front = looks.front();
        let name = front.map_or_else(|| ax::text(&page, "AXTitle"), |t| t.title.clone());
        Some(Hold {
            pid: app.pid,
            app: guard::clean(&ax::display_name(&app.path), 40),
            title: guard::clean(&name, 60),
            window: window.clone(),
            tab: front.map(|t| t.el.clone()),
            page,
            tabs: looks.tabs.iter().map(|t| t.el.clone()).collect(),
            windows: vision::every_window_of(app.pid),
            own: None,
            came_from: None,
        })
    }

    pub fn of_a_tab_behind(app: &App, window: &Cf, tab: &Cf) -> Hold {
        let looks = strip::look_with(window, EVERY_TAB);
        let one = looks.tabs.iter().find(|t| cf::same(&t.el, tab));
        Hold {
            pid: app.pid,
            app: guard::clean(&ax::display_name(&app.path), 40),
            title: one.map_or(String::new(), |t| guard::clean(&t.title, 60)),
            window: window.clone(),
            tab: Some(tab.clone()),
            page: tab.clone(),
            tabs: looks.tabs.iter().map(|t| t.el.clone()).collect(),
            windows: vision::every_window_of(app.pid),
            own: Some(Own::Tab),
            came_from: None,
        }
    }

    pub fn owned(self, own: Own) -> Hold {
        Hold {
            own: Some(own),
            ..self
        }
    }

    pub fn own(&self) -> Option<Own> {
        self.own
    }

    pub fn came_from_a_press_of_plunge(&self) -> bool {
        self.came_from.is_some()
    }

    fn where_it_came_from(&self) -> impl Iterator<Item = &Hold> {
        std::iter::successors(self.came_from.as_deref(), |h| h.came_from.as_deref())
    }

    pub fn page(&self) -> &Cf {
        &self.page
    }

    pub fn window(&self) -> &Cf {
        &self.window
    }

    pub fn tab(&self) -> Option<&Cf> {
        self.tab.as_ref()
    }

    pub fn can_come_to_the_front(&self) -> bool {
        self.tab.is_none() || self.is_surely_in_front() || !the_person_is_in(self.pid, None)
    }

    pub fn is_on_the_tab(&self, tab: &Cf) -> bool {
        self.tab.as_ref().is_some_and(|t| cf::same(t, tab))
    }

    pub fn is_the_tab_of(&self, now: &Hold) -> bool {
        match (&self.tab, &now.tab) {
            (Some(a), Some(b)) => cf::same(a, b),
            _ => cf::same(&self.page, &now.page),
        }
    }

    fn is_the_place_of(&self, now: &Hold) -> bool {
        let without_tabs = self.tab.is_none() && now.tab.is_none();
        self.is_the_tab_of(now) || without_tabs && cf::same(&self.window, &now.window)
    }

    pub fn is_closed(&self) -> bool {
        let shows_it = || {
            let page = strip::look(&self.window).page;
            !ax::is_gone(&self.page) && page.is_some_and(|p| cf::same(&p, &self.page))
        };
        ax::gone(&self.window) || self.tab.as_ref().is_some_and(ax::is_gone) && !shows_it()
    }

    fn knows_the_window(&self, id: u32) -> bool {
        self.windows.contains(&id)
    }

    fn is_in_front_in(&self, looks: &Looks) -> bool {
        let same_page = || looks.page.as_ref().is_some_and(|p| cf::same(p, &self.page));
        match (&self.tab, looks.front()) {
            (Some(own), Some(front)) => cf::same(own, &front.el),
            (Some(own), None) => !looks.many_are_chosen() && ax::is_on(own) || same_page(),
            (None, _) => same_page(),
        }
    }

    fn is_all_there_is_in(&self, looks: &Looks) -> bool {
        let no_other_tab = looks.is_whole() && !looks.shows_a_strip();
        self.tab.is_none() && no_other_tab && !ax::is_full_screen(&self.window)
    }

    fn is_there_in(&self, looks: &Looks) -> bool {
        self.is_in_front_in(looks) || self.is_all_there_is_in(looks)
    }

    fn is_surely_in_front(&self) -> bool {
        !ax::gone(&self.window) && self.tab.as_ref().is_some_and(ax::is_on)
    }

    fn seen_again(self, looks: Looks) -> Hold {
        let front = looks.front().cloned();
        let every_tab = looks.is_whole() && looks.shows_a_strip();
        Hold {
            title: front
                .as_ref()
                .map_or(self.title, |t| guard::clean(&t.title, 60)),
            tab: front.map(|t| t.el).or(self.tab.filter(|t| !ax::is_gone(t))),
            page: looks.page.unwrap_or(self.page),
            tabs: match every_tab {
                true => looks.tabs.into_iter().map(|t| t.el).collect(),
                false => self.tabs,
            },
            windows: windows_without_popups(self.pid),
            ..self
        }
    }
}

fn windows_without_popups(pid: i32) -> Vec<u32> {
    let mut all = vision::every_window_of(pid);
    with_state(|s| all.retain(|id| !s.popups.contains(id)));
    all
}

enum Left {
    ByPlungeFor(Cf),
    ByOthers,
}

struct Marked {
    hold: Hold,
    until: Option<Instant>,
    left: Option<Left>,
}

impl Marked {
    fn at_work(&self) -> bool {
        self.until.is_none_or(|t| Instant::now() < t)
    }
}

struct State {
    marked: Option<Marked>,
    watched: bool,
    again: bool,
    pressed: Option<(i32, Instant)>,
    popups: Vec<u32>,
    no_popups: Vec<(u32, Instant)>,
    strangers: Vec<u32>,
    waited_for: Option<u32>,
    own_pages: Vec<Hold>,
    filled_in: Option<FilledIn>,
}

struct FilledIn {
    hold: Hold,
    page: String,
    waits_for_the_keyboard: bool,
    at: Instant,
}

unsafe impl Send for State {}

static STATE: Mutex<State> = Mutex::new(State {
    marked: None,
    watched: false,
    again: false,
    pressed: None,
    popups: Vec::new(),
    no_popups: Vec::new(),
    strangers: Vec::new(),
    waited_for: None,
    own_pages: Vec::new(),
    filled_in: None,
});

fn with_state<T>(what: impl FnOnce(&mut State) -> T) -> Option<T> {
    STATE.lock().ok().map(|mut s| what(&mut s))
}

static TURN: Mutex<()> = Mutex::new(());

pub struct Turn {
    _held: Option<MutexGuard<'static, ()>>,
    _alone: Option<Alone>,
}

impl Turn {
    fn take() -> Turn {
        Turn {
            _held: TURN.lock().ok(),
            _alone: None,
        }
    }

    fn without_others(app: &App, until: Instant) -> Result<Turn, String> {
        let alone = alone_in(app, until)?;
        Ok(Turn {
            _alone: alone,
            ..Turn::take()
        })
    }

    pub fn only_to_look(self) -> Turn {
        Turn {
            _held: None,
            ..self
        }
    }
}

pub fn alone_in(app: &App, until: Instant) -> Result<Option<Alone>, String> {
    let until = until.min(Instant::now() + WAITS_FOR_THE_PERSON);
    let is_a_browser = guard::browser(&app.path);
    let taken = is_a_browser.then(|| turns::alone_in(app.pid, until));
    taken.transpose()
}

pub fn watch() {
    let start = with_state(|s| !std::mem::replace(&mut s.watched, true));
    if start == Some(true) {
        std::thread::spawn(keep_watch);
    }
}

fn show(hold: &Hold) {
    if hud::told_to_stop().is_some() {
        return;
    }
    with_state(|s| {
        let before = s.marked.take();
        let same = before.filter(|m| m.hold.is_the_tab_of(hold));
        s.marked = Some(Marked {
            hold: hold.clone(),
            until: None,
            left: same.and_then(|m| m.left),
        });
        if hold.own.is_some() {
            s.own_pages.retain(|h| !h.is_the_place_of(hold));
            s.own_pages.push(hold.clone());
        }
    });
    watch();
}

pub fn is_shown() -> bool {
    with_state(|s| s.marked.as_ref().is_some_and(Marked::at_work)).unwrap_or(false)
}

fn works_elsewhere() {
    with_state(|s| {
        if let Some(m) = s.marked.as_mut() {
            m.until = Some(Instant::now());
        }
    });
}

pub fn rest() {
    with_state(|s| {
        if let Some(m) = s.marked.as_mut() {
            m.until.get_or_insert(Instant::now() + STAYS);
        }
    });
}

pub fn end() {
    with_state(|s| s.marked.take());
}

pub fn draw_again() {
    with_state(|s| s.again = true);
}

pub fn presses_now(pid: i32) {
    with_state(|s| s.pressed = Some((pid, Instant::now())));
    turns::note_what_opens(pid);
}

static BROUGHT: Mutex<Option<(i32, Instant)>> = Mutex::new(None);

pub fn brought_by_plunge(pid: i32) {
    if let Ok(mut brought) = BROUGHT.lock() {
        *brought = Some((pid, Instant::now()));
    }
}

pub fn only_plunge_is_in(pid: i32) -> bool {
    let brought = BROUGHT.lock().ok().and_then(|b| *b);
    brought.is_some_and(|(app, at)| app == pid && !human::person_acted_since(at))
}

pub fn is_before_them(pid: i32, window: &Cf) -> bool {
    let in_front = ax::front_process().is_some_and(|(_, front)| front == pid);
    in_front && ax::browser_window_in_use(pid).is_none_or(|used| cf::same(&used, window))
}

pub fn they_are_surely_at(pid: i32, window: &Cf) -> bool {
    let in_front = ax::front_process().is_some_and(|(_, front)| front == pid);
    in_front && ax::browser_window_in_use(pid).is_some_and(|used| cf::same(&used, window))
}

pub fn the_person_is_in(pid: i32, window: Option<&Cf>) -> bool {
    let in_front = || ax::front_process().is_some_and(|(_, front)| front == pid);
    let there = window.map_or_else(in_front, |w| is_before_them(pid, w));
    there && !only_plunge_is_in(pid)
}

pub fn they_use_this_page(app: &App) {
    let held = app.holds().filter(|h| is_before_them(app.pid, &h.window));
    if let Some(held) = held {
        ledger::they_use_it(&held.window);
    }
}

fn plunge_just_pressed(s: &State, pid: i32, window: Option<&Cf>) -> bool {
    let just_now = |(p, at): (i32, Instant)| p == pid && at.elapsed() < OPENS_WITHIN;
    let acted_since = |(_, at): (i32, Instant)| {
        let since = hud::last_answer().map_or(at, |answer| answer.max(at));
        human::person_acted_within(JUST_BEFORE) || human::person_acted_since(since)
    };
    let by_the_person = || the_person_is_in(pid, window) && s.pressed.is_some_and(acted_since);
    s.pressed.is_some_and(just_now) && !by_the_person() && !turns::another_opened(pid, OPENS_WITHIN)
}

fn plunge_opened(held: &Hold, front: Option<&Cf>) -> bool {
    let is_new = front.is_none_or(|f| !is_one_of(&held.tabs, f));
    let by_plunge = |s: &mut State| match s.marked.as_ref().and_then(|m| m.left.as_ref()) {
        Some(Left::ByPlungeFor(tab)) => front.is_some_and(|f| cf::same(f, tab)),
        Some(Left::ByOthers) => false,
        None => plunge_just_pressed(s, held.pid, Some(&held.window)),
    };
    is_new && with_state(by_plunge).unwrap_or(false)
}

fn sort_new_windows(held: &Hold) -> Vec<u32> {
    let mut new = vision::windows_owned(held.pid);
    new.retain(|id| !held.knows_the_window(*id));
    with_state(|s| {
        let seen = |id: &&u32| s.strangers.contains(id) || s.popups.contains(id);
        let first_seen: Vec<u32> = new.iter().filter(|id| !seen(id)).copied().collect();
        if !first_seen.is_empty() {
            match plunge_just_pressed(s, held.pid, None) {
                true => s.popups.extend(first_seen),
                false => s.strangers.extend(first_seen),
            }
        }
        let ours = |id: &u32| s.popups.contains(id);
        new.into_iter().filter(ours).collect()
    })
    .unwrap_or_default()
}

fn a_popup_of_plunge(app: &App, held: &Hold) -> Option<Cf> {
    let mut ours = sort_new_windows(held);
    let known = std::iter::once(held).chain(held.where_it_came_from());
    let known: Vec<u32> = known.filter_map(|h| ax::window_id(&h.window)).collect();
    ours.retain(|id| !known.contains(id));
    with_state(|s| {
        s.no_popups
            .retain(|(_, at)| at.elapsed() < LOOKS_AGAIN_AFTER);
        ours.retain(|id| !s.no_popups.iter().any(|(no, _)| no == id));
    });
    let is_one = |w: &Cf| ax::is_a_plain_window(w) && !strip::look(w).shows_a_strip();
    ours.into_iter().find_map(|id| {
        let popup = app.window_with(id).filter(is_one);
        if popup.is_none() {
            with_state(|s| s.no_popups.push((id, Instant::now())));
        }
        popup
    })
}

fn inside_a_popup(app: &App, held: &Hold) -> Option<Hold> {
    let window = a_popup_of_plunge(app, held)?;
    let id = ax::window_id(&window);
    let first_time = with_state(|s| std::mem::replace(&mut s.waited_for, id) != id);
    match first_time {
        Some(true) => once_it_shows_a_page(app, &window).ok(),
        _ => Hold::of_window(app, &window),
    }
}

pub fn opened_a_popup(app: &App) -> bool {
    let held = app.holds();
    held.is_some_and(|h| a_popup_of_plunge(app, &h).is_some())
}

pub fn owe(app: &App, window: &Cf, own: &Cf, theirs: Option<Cf>) {
    let opened = app.opened.borrow();
    let is_theirs = |t: &Cf| !cf::same(t, own) && !opened.iter().any(|o| o.is_on_the_tab(t));
    ledger::owe(app.pid, window, own, theirs.filter(is_theirs));
    watch();
}

fn covers_it_instead(before: &Hold, now: &Hold) {
    if let (Some(was), Some(is)) = (&before.tab, &now.tab) {
        ledger::covers_it_instead(&now.window, was, is);
    }
}

fn keep_what_is_own(app: &App, hold: Hold) -> Hold {
    let mut opened = app.opened.borrow_mut();
    match opened.iter_mut().find(|o| o.is_the_place_of(&hold)) {
        Some(known) => {
            let own = hold.own.or(known.own);
            *known = Hold { own, ..hold };
            known.clone()
        }
        None => {
            opened.extend(hold.own.is_some().then(|| hold.clone()));
            hold
        }
    }
}

fn take(app: &App, now: Option<Hold>) {
    let now = now.map(|h| keep_what_is_own(app, h));
    match &now {
        Some(held) => show(held),
        None => works_elsewhere(),
    }
    app.hold(now);
}

fn go_on_with(app: &App, from: &Hold, now: Hold) {
    grant::goes_along(app.pid, from, &now);
    covers_it_instead(from, &now);
    take(app, Some(now));
}

fn first_window(app: &App) -> Option<Cf> {
    let used = app
        .named_window()
        .or_else(|| ax::browser_window_in_use(app.pid));
    let used = used.filter(|w| ax::text(w, "AXRole") == "AXWindow");
    used.or_else(|| {
        let mut ids = vision::windows_owned(app.pid).into_iter();
        ids.find_map(|id| app.window_with(id))
    })
}

fn take_the_front_tab(app: &App) {
    let now = match guard::browser(&app.path) {
        true => first_window(app).and_then(|w| Hold::of_window(app, &w)),
        false => None,
    };
    take(app, now);
}

pub fn take_what_is_in_front(app: &App) {
    let _turn = Turn::take();
    let held = app.holds();
    let theirs_in_the_same_window =
        held.filter(|h| !ax::gone(&h.window) && !h.is_in_front_in(&strip::look(&h.window)));
    match theirs_in_the_same_window {
        Some(h) => take(app, Hold::of_window(app, &h.window)),
        None => take_the_front_tab(app),
    }
}

pub fn let_go(app: &App) {
    app.hold(None);
    end();
    ledger::nobody_uses_one_in(app.pid);
}

pub fn hold_own(app: &App, own: Hold) {
    if let Some(before) = app.holds() {
        grant::goes_along(app.pid, &before, &own);
    }
    take(app, Some(own));
}

pub fn hold_again(app: &App, own: &Hold) {
    take(app, Some(own.clone()));
}

fn once_it_shows_a_page(app: &App, window: &Cf) -> Result<Hold, String> {
    let start = Instant::now();
    loop {
        if let Some(hold) = Hold::of_window(app, window) {
            return Ok(hold);
        }
        if hud::stopped() || sys::cancelled() {
            return Err(hud::who_stopped());
        }
        if start.elapsed() > SHOWS_A_PAGE {
            return Err(NO_PAGE_YET.into());
        }
        std::thread::sleep(LOOK_EVERY);
    }
}

enum Found {
    Here,
    TheyAreThere,
}

pub fn front_tab_of(window: &Cf) -> Option<Cf> {
    let looks = strip::look_with(window, EVERY_TAB);
    looks.front_or_a_chosen_one().map(|t| t.el.clone())
}

fn forget_who_left() {
    with_state(|s| {
        if let Some(m) = s.marked.as_mut() {
            m.left = None;
        }
    });
}

fn come_back(app: &App, held: &Hold, tab: &Cf) -> Result<Found, String> {
    if the_person_is_in(app.pid, None) {
        return Ok(Found::TheyAreThere);
    }
    let front = front_tab_of(&held.window);
    if !strip::choose(app.pid, &held.window, tab) {
        return Err(NOT_CHOSEN.into());
    }
    owe(app, &held.window, tab, front);
    forget_who_left();
    let now = held.clone().seen_again(strip::look(&held.window));
    go_on_with(app, held, now);
    Ok(Found::Here)
}

fn find(app: &App) -> Result<Found, String> {
    let Some(held) = app.holds() else {
        return Ok(Found::Here);
    };
    if let Some(inside) = inside_a_popup(app, &held) {
        let inside = Hold {
            came_from: Some(Box::new(held.clone())),
            own: held.own.is_some().then_some(Own::Popup),
            ..inside
        };
        go_on_with(app, &held, inside);
        return Ok(Found::Here);
    }
    if held.is_closed() {
        grant::ends_with(&held);
        let mut before = held.where_it_came_from();
        let before = before.find(|b| !b.is_closed()).cloned().ok_or(CLOSED)?;
        let looks = strip::look_with(&before.window, EVERY_TAB);
        let back = match before.is_in_front_in(&looks) {
            true => before.seen_again(looks),
            false => Hold {
                windows: windows_without_popups(app.pid),
                tabs: looks.tabs.iter().map(|t| t.el.clone()).collect(),
                ..before
            },
        };
        go_on_with(app, &held, back);
        return find(app);
    }
    let looks = strip::look(&held.window);
    if held.is_there_in(&looks) {
        go_on_with(app, &held.clone(), held.seen_again(looks));
        return Ok(Found::Here);
    }
    let looks = match looks.is_whole() {
        true => looks,
        false => strip::look_with(&held.window, EVERY_TAB),
    };
    let front = looks.front().map(|t| t.el.clone());
    let pressed = app.pressed_tab.borrow_mut().take();
    let was_pressed = |f: &Cf| pressed.as_ref().is_some_and(|p| cf::same(p, f));
    if front.as_ref().is_some_and(was_pressed) {
        take(app, Hold::of_window(app, &held.window));
        return Ok(Found::Here);
    }
    let another_page = front.is_some() || held.tab.is_none() && looks.page.is_some();
    if another_page && plunge_opened(&held, front.as_ref()) {
        let next = once_it_shows_a_page(app, &held.window)?;
        let next = Hold {
            own: held.own,
            came_from: Some(Box::new(held.clone())),
            ..next
        };
        go_on_with(app, &held, next);
        return Ok(Found::Here);
    }
    match (held.own, &held.tab) {
        (Some(_), Some(tab)) => come_back(app, &held, tab),
        _ => Err(elsewhere(app)),
    }
}

fn elsewhere(app: &App) -> String {
    match guard::opens_pages_behind(&app.path) {
        true => format!("{ELSEWHERE}. To open a page of your own, use visit"),
        false => ELSEWHERE.into(),
    }
}

fn could_be_there_now(app: &App) -> bool {
    let changed = |h: Hold| h.can_come_to_the_front() || h.is_closed();
    app.holds().is_none_or(changed)
}

pub fn my_turn(app: &App, until: Instant) -> Result<Turn, String> {
    let until = until.min(Instant::now() + WAITS_FOR_THE_PERSON);
    let mut looked = false;
    loop {
        if !looked || could_be_there_now(app) {
            looked = true;
            let turn = Turn::without_others(app, until)?;
            settle_in_this_turn();
            keep_own_page_in_sight(app);
            if let Found::Here = find(app)? {
                keep_own_page_in_sight(app);
                return Ok(turn);
            }
        }
        if hud::stopped() || sys::cancelled() {
            return Err(hud::who_stopped());
        }
        if Instant::now() > until {
            return Err(THEY_ARE_THERE.into());
        }
        std::thread::sleep(LOOK_EVERY);
    }
}

pub fn is_left_to_plunge(app: &App, window: &Cf, new: Option<&Cf>) -> bool {
    let looks = strip::look_with(window, EVERY_TAB);
    let opened = app.opened.borrow();
    let is_new = |t: &Cf| new.is_some_and(|n| cf::same(n, t));
    let is_own = |t: &strip::Tab| is_new(&t.el) || opened.iter().any(|h| h.is_on_the_tab(&t.el));
    looks.is_whole() && looks.shows_a_strip() && looks.tabs.iter().all(is_own)
}

pub fn keep_in_sight(app: &App, window: &Cf, new: Option<&Cf>) {
    if sight::of(app, window) == View::Covered {
        sight::keep(app, window, is_left_to_plunge(app, window, new));
    }
}

fn keep_own_page_in_sight(app: &App) {
    let own = app.holds().filter(|h| h.own.is_some());
    own.iter().for_each(|h| keep_in_sight(app, &h.window, None));
}

pub fn a_turn_without_a_look() -> Turn {
    Turn::take()
}

pub fn is_sure_in_this_turn(app: &App) -> Result<(), String> {
    match find(app)? {
        Found::Here => Ok(()),
        Found::TheyAreThere => Err(THEY_ARE_THERE.into()),
    }
}

pub fn is_still_there(app: &App) -> bool {
    app.holds().is_none_or(|h| {
        h.is_surely_in_front() || h.tab.is_none() && h.is_there_in(&strip::look(&h.window))
    })
}

pub fn look_again(app: &App, until: Instant) -> Result<Snapshot, String> {
    if app.holds().is_none() {
        let first = app.first_look();
        take_the_front_tab(app);
        if app.holds().is_none() {
            return Ok(first);
        }
    }
    let _turn = my_turn(app, until)?;
    match app.holds() {
        Some(held) => show(&held),
        None => works_elsewhere(),
    }
    Ok(app.snapshot())
}

pub fn may_be_in_their_hands(app: &App) -> bool {
    app.frontmost()
        && app
            .holds()
            .is_none_or(|h| the_person_is_in(app.pid, Some(&h.window)))
}

pub fn is_in_front(app: &App) -> bool {
    let used = ax::browser_window_in_use(app.pid);
    let holds_it = |h: Hold| used.is_none_or(|u| cf::same(&u, &h.window));
    app.frontmost() && app.holds().is_none_or(holds_it)
}

pub fn begin(app: &App, opens_its_own: bool) {
    match app.holds() {
        Some(held) if held.own.is_some() || !opens_its_own => show(&held),
        _ if opens_its_own => works_elsewhere(),
        _ => take_the_front_tab(app),
    }
}

static OPENS_A_PAGE: AtomicBool = AtomicBool::new(false);

pub struct Opening;

impl Drop for Opening {
    fn drop(&mut self) {
        OPENS_A_PAGE.store(false, Ordering::SeqCst);
    }
}

pub fn opens_a_page() -> Opening {
    OPENS_A_PAGE.store(true, Ordering::SeqCst);
    Opening
}

fn is_at_rest() -> bool {
    !is_shown() && !OPENS_A_PAGE.load(Ordering::SeqCst)
}

fn put_windows_back() {
    let may_rest = sight::is_any_out_of_place() && is_at_rest();
    let no_step_runs = may_rest.then(|| TURN.try_lock().ok()).flatten();
    sight::put_back_when_they_come_or(no_step_runs.is_some());
    sight::put_back_what_could_be_seen();
}

fn settle_debts(looked_at: Instant) {
    if ledger::has_one_due(is_at_rest(), looked_at)
        && let Ok(_turn) = TURN.try_lock()
    {
        settle_in_this_turn();
    }
}

pub fn settle_in_this_turn() {
    for own in ledger::pay_what_is_due(is_at_rest()) {
        with_state(|s| {
            let left = s.marked.as_mut().filter(|m| m.hold.is_on_the_tab(&own));
            if let Some(m) = left {
                m.left = Some(Left::ByOthers);
            }
        });
    }
}

pub fn give_all_back() {
    let _turn = Turn::take();
    ledger::give_all_back();
    sight::put_all_back();
}

type Edges = (f64, f64, f64, f64);

fn edges_of(page: &Cf, window: Frame) -> Option<Edges> {
    let around = ax::frames_around(page);
    if around.is_empty() {
        return None;
    }
    let seen = around.into_iter().try_fold(window, meet)?;
    Some((
        seen.0 - window.0,
        seen.1 - window.1,
        window.0 + window.2 - seen.0 - seen.2,
        window.1 + window.3 - seen.1 - seen.3,
    ))
}

pub fn meet(a: Frame, b: Frame) -> Option<Frame> {
    let (left, top) = (a.0.max(b.0), a.1.max(b.1));
    let right = (a.0 + a.2).min(b.0 + b.2);
    let bottom = (a.1 + a.3).min(b.1 + b.3);
    let both = (left, top, right - left, bottom - top);
    (both.2 >= 1.0 && both.3 >= 1.0).then_some(both)
}

fn within(window: Frame, e: Edges) -> Frame {
    (
        window.0 + e.0,
        window.1 + e.1,
        window.2 - e.0 - e.2,
        window.3 - e.1 - e.3,
    )
}

fn nothing() -> Value {
    json!({"op": "tab"})
}

fn looks(hold: &Hold, at_work: bool, window: Frame, edges: Option<Edges>) -> Value {
    let list = |f: Frame| json!([f.0, f.1, f.2, f.3]);
    let id = ax::window_id(&hold.window);
    let above = id.and_then(vision::above);
    let on = hold.tab.as_ref().is_none_or(ax::is_on);
    let tab = hold.tab.as_ref().and_then(ax::frame_of);
    let page = edges.filter(|_| on).map(|e| within(window, e));
    let words = say::on_the_marks();
    let tag = match at_work {
        true => words.only_here,
        false => words.may_go_on,
    };
    let says = match at_work {
        true => words.working,
        false => words.may_go_on,
    };
    let corner = || format!("{says} · {} · {}", hold.app, hold.title);
    json!({
        "op": "tab",
        "window": id.filter(|_| above.is_some()),
        "tab": tab.map(list),
        "page": page.map(list),
        "at_work": at_work,
        "above": above.as_ref().map(|a| a.ids()),
        "covers": above.map(|a| a.covers()),
        "words": [words.working, tag, words.stop],
        "corner": (at_work || !hud::works_now()).then(corner),
    })
}

struct Now {
    hold: Hold,
    at_work: bool,
    again: bool,
}

fn marked_now() -> Option<Now> {
    let over = |m: &mut Marked| !m.at_work() && !grant::is_for(&m.hold);
    with_state(|s| {
        s.marked.take_if(over);
        if s.marked.is_none() {
            s.marked = grant::a_tab_left_to_plunge().map(|hold| Marked {
                hold,
                until: Some(Instant::now()),
                left: None,
            });
        }
        let again = std::mem::take(&mut s.again);
        s.marked.as_ref().map(|m| Now {
            hold: m.hold.clone(),
            at_work: m.at_work(),
            again,
        })
    })?
}

fn nobody_needs_a_watch() -> bool {
    with_state(|s| {
        let theirs_is_changed = !ledger::is_empty() || sight::is_any_out_of_place();
        s.watched = s.marked.is_some() || theirs_is_changed || !s.own_pages.is_empty();
        !s.watched
    })
    .unwrap_or(true)
}

fn is_being_filled_in(before: Option<&str>, field: &ax::FieldOfAPage, clicked: bool) -> bool {
    clicked || before.is_some_and(|page| field.secret || page == field.page)
}

fn page_filled_in(
    before: Option<(&str, bool)>,
    with_the_keyboard: Option<ax::FieldOfAPage>,
    clicked: bool,
    field_clicked: impl FnOnce() -> Option<ax::FieldOfAPage>,
) -> Option<(String, bool)> {
    let page = before.map(|(page, _)| page);
    match with_the_keyboard {
        Some(field) => is_being_filled_in(page, &field, clicked).then_some((field.page, false)),
        None if clicked => field_clicked().map(|field| (field.page, true)),
        None => before
            .filter(|(_, waits)| *waits)
            .map(|(page, _)| (page.into(), true)),
    }
}

fn is_before_them_now(own: &Hold) -> bool {
    let shows = own.tab.as_ref().is_none_or(ax::is_on);
    shows && the_person_is_in(own.pid, Some(&own.window))
}

fn note_who_fills_one_in(looked_at: Instant) {
    let mut pages = with_state(|s| s.own_pages.clone()).unwrap_or_default();
    let known = pages.len();
    pages.retain(|h| !h.is_closed());
    if pages.len() < known {
        with_state(|s| {
            s.own_pages
                .retain(|h| pages.iter().any(|p| p.is_the_place_of(h)))
        });
    }
    let Some(used) = pages.into_iter().find(is_before_them_now) else {
        return;
    };
    let since = looked_at.checked_sub(COMES_AFTER_A_CLICK);
    let click = human::clicked_since(since.unwrap_or(looked_at)).filter(|at| {
        let window = ax::frame_of(&used.window);
        window.is_some_and(|f| ax::holds(f, *at)) && !vision::is_on_a_sign(*at)
    });
    let before = with_state(|s| {
        let same = s
            .filled_in
            .as_ref()
            .filter(|f| f.hold.is_the_place_of(&used));
        same.map(|f| (f.page.clone(), f.waits_for_the_keyboard))
    });
    let before = before.flatten();
    let filled = page_filled_in(
        before.as_ref().map(|(page, waits)| (page.as_str(), *waits)),
        ax::field_with_the_keyboard(used.pid),
        click.is_some(),
        || match ax::under_a_click(used.pid, click?) {
            ax::Under::AField(field) => Some(field),
            _ => None,
        },
    );
    with_state(|s| {
        s.filled_in = filled.map(|(page, waits_for_the_keyboard)| FilledIn {
            hold: used,
            page,
            waits_for_the_keyboard,
            at: Instant::now(),
        });
    });
}

pub fn they_fetch_something_for(own: &Hold) -> bool {
    let is_it = |f: &FilledIn| f.hold.is_the_place_of(own) && f.at.elapsed() < FETCHES_SOMETHING;
    let noted = with_state(|s| s.filled_in.as_ref().is_some_and(is_it));
    noted.unwrap_or(false) && !is_before_them_now(own)
}

fn note_who_left(hold: &Hold) {
    let away = hold.tab.is_some() && !hold.is_surely_in_front();
    let is_noted = with_state(|s| {
        let same = |m: &&mut Marked| m.hold.is_the_tab_of(hold);
        s.marked.as_mut().filter(same).is_none_or(|m| {
            m.left = m.left.take().filter(|_| away);
            m.left.is_some()
        })
    });
    if !away || is_noted != Some(false) {
        return;
    }
    let looks = strip::look_with(&hold.window, EVERY_TAB);
    let front = looks.front().map(|t| t.el.clone());
    if front.is_none() && !looks.is_whole() {
        return;
    }
    with_state(|s| {
        let by_plunge = plunge_just_pressed(s, hold.pid, Some(&hold.window));
        let left = match front.filter(|_| by_plunge) {
            Some(tab) => Left::ByPlungeFor(tab),
            None => Left::ByOthers,
        };
        let same = |m: &&mut Marked| m.hold.is_the_tab_of(hold);
        if let Some(m) = s.marked.as_mut().filter(same) {
            m.left.get_or_insert(left);
        }
    });
}

fn keep_watch() {
    let mut drawn = nothing();
    let mut draw = |now: Value, again: bool| {
        if again || now != drawn {
            hud::draw_the_tab(&now);
            drawn = now;
        }
    };
    let mut had_marks = false;
    let mut place: Option<Frame> = None;
    let mut edges: Option<(Cf, Option<Edges>)> = None;
    let mut calm = false;
    let mut looked_at = Instant::now();
    for turn in 0u32.. {
        let may_wait = calm && ledger::is_empty();
        sight::wait_and_watch(match may_wait {
            true => LOOK_NOW_AND_THEN,
            false => LOOK_EVERY,
        });
        put_windows_back();
        let since = std::mem::replace(&mut looked_at, Instant::now());
        settle_debts(since);
        note_who_fills_one_in(since);
        let Some(now) = marked_now() else {
            calm = true;
            draw(nothing(), false);
            if std::mem::take(&mut had_marks) && !hud::works_now() {
                hud::show_an_app_left_to_plunge();
            }
            if nobody_needs_a_watch() {
                return;
            }
            continue;
        };
        had_marks = true;
        let hold = now.hold;
        calm = !now.at_work;
        let now_and_then = turn % LOOK_AT_THE_EDGES_EVERY == 0;
        if calm && now_and_then && hold.is_closed() {
            grant::ends_with(&hold);
        }
        if !calm {
            sort_new_windows(&hold);
            note_who_left(&hold);
        }
        let here = ax::frame_of(&hold.window);
        if here.is_none() && !ax::gone(&hold.window) {
            continue;
        }
        let rests = here == place;
        place = here;
        let Some(window) = here.filter(|_| rests) else {
            draw(nothing(), false);
            continue;
        };
        let known = edges.as_ref().is_some_and(|(p, _)| cf::same(p, &hold.page));
        if !known || now_and_then {
            let seen = edges_of(&hold.page, window);
            let before = edges.take().and_then(|(_, e)| e);
            edges = Some((hold.page.clone(), seen.or(before)));
        }
        let inside = edges.as_ref().and_then(|(_, e)| *e);
        draw(looks(&hold, now.at_work, window, inside), now.again);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_is_being_filled_in_from_a_click_until_another_page_comes() {
        let field = |page: &str, secret| ax::FieldOfAPage {
            page: page.into(),
            secret,
        };
        let (login, home) = (
            field("https://a.example/login", false),
            "https://a.example/",
        );
        assert!(
            !is_being_filled_in(None, &login, false),
            "a field that has the focus by itself"
        );
        assert!(is_being_filled_in(None, &login, true));
        assert!(is_being_filled_in(Some(&login.page), &login, false));
        let search = field(home, false);
        assert!(
            !is_being_filled_in(Some(&login.page), &search, false),
            "the login is over"
        );
        let second_step = field("https://a.example/password", true);
        assert!(is_being_filled_in(Some(&login.page), &second_step, false));
    }

    #[test]
    fn a_field_clicked_while_the_browser_only_came_forward_counts_until_another_click() {
        let login = || ax::FieldOfAPage {
            page: "https://a.example/login".into(),
            secret: false,
        };
        let told = |page: Option<(String, bool)>| page.map(|(_, waits)| waits);
        let first_click = page_filled_in(None, None, true, || Some(login()));
        assert_eq!(told(first_click.clone()), Some(true));
        let before = first_click
            .as_ref()
            .map(|(page, waits)| (page.as_str(), *waits));
        let later = page_filled_in(before, None, false, || None);
        assert_eq!(later, first_click, "nothing was clicked since");
        let beside = page_filled_in(before, None, true, || None);
        assert_eq!(told(beside), None, "a click on something else");
        let second_click = page_filled_in(before, Some(login()), true, || None);
        assert_eq!(told(second_click), Some(false));
        let typed_in = Some(("https://a.example/login", false));
        let left_the_field = page_filled_in(typed_in, None, false, || None);
        assert_eq!(told(left_the_field), None);
    }

    #[test]
    fn what_the_agent_is_told_is_not_cut_off() {
        for told in [ELSEWHERE, CLOSED, THEY_ARE_THERE, NOT_CHOSEN, NO_PAGE_YET] {
            assert!(told.len() < 390, "{} letters: {told}", told.len());
        }
    }

    #[test]
    fn the_frame_of_the_page_keeps_its_distance_to_the_edges_of_the_window() {
        let window = (100.0, 50.0, 1000.0, 700.0);
        let long_page = (100.0, -900.0, 1000.0, 9000.0);
        let view = (100.0, 130.0, 1000.0, 620.0);
        let seen = [view, long_page].into_iter().try_fold(window, meet);
        assert_eq!(seen, Some(view));
        let edges = (0.0, 80.0, 0.0, 0.0);
        assert_eq!(within(window, edges), view);
        assert_eq!(
            within((0.0, 0.0, 500.0, 400.0), edges),
            (0.0, 80.0, 500.0, 320.0)
        );
        assert_eq!(meet(window, (2000.0, 0.0, 300.0, 300.0)), None);
    }
}
