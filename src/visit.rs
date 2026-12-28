use crate::ax::{self, App};
use crate::cf::{self, Cf};
use crate::sight::{self, View};
use crate::strip::{self, EVERY_TAB, Looks, Tab};
use crate::tab::{self, Hold, Own};
use crate::{apps, guard, hud, human, ledger, sys, turns, vision};
use std::time::{Duration, Instant};

const HANDED_OVER: Duration = Duration::from_secs(6);
const OPENS: Duration = Duration::from_secs(6);
const PAGE_SHOWS: Duration = Duration::from_secs(12);
const CLOSES: Duration = Duration::from_secs(4);
const COMES_LATE: Duration = Duration::from_secs(1);
const STAYS_LEARNED: Duration = Duration::from_secs(120);
const GOES_BACK: Duration = Duration::from_millis(600);
const STEP: Duration = Duration::from_millis(50);
const READS_THE_TABS: Duration = Duration::from_secs(4);
const RESTS_BEFORE_THE_SIGN: Duration = Duration::from_secs(2);
const SIGN_BEFORE_THE_WINDOW: Duration = Duration::from_secs(1);
const WAITS_FOR_A_REST: Duration = Duration::from_secs(10);
const FIRST_TO_OPEN_BEHIND: u32 = 159;
const NO_COPY_OF_THE_BROWSER: &str = "--disable-features=MacAppCodeSignClone";
const BEHIND: &str = "--open-in-background";
const IN_A_WINDOW: &str = "--new-window";

const ONLY_WEB: &str = "visit opens only http and https addresses, written out in full, such as \"https://example.com/page\"";
const NOT_THIS_BROWSER: &str = "visit works in Google Chrome from version 159 on. In this browser work in the tab that is open, or ask the person to open the page";
const NOT_THE_REAL_ONE: &str = "visit starts only a Google Chrome (also Beta, Dev or Canary) on which macOS finds Google's signature. This one has none, or it is another program, such as Chrome for Testing, so nothing was opened; work in the tab that is open, or ask the person to open the page";
const START_IT_AGAIN: &str = "Google Chrome was updated and still runs in its older version, so visit cannot open a page there without bringing it forward; ask the person to start Chrome again when it suits them";
const WHICH_PROFILE: &str = "plunge cannot tell for sure which profile folder this browser was started with, so visit could open the page in another browser; work in the tab that is open, or ask the person to open the page";
const IT_ENDED: &str =
    "the browser was closed meanwhile; send visit again as the first line, then plunge starts it";
const FULL_SCREEN: &str = "this page needs a window of its own, and the person is in full screen, where a new window would move their screen, so nothing was opened. Do not ask them to leave; do something else first, or send this again in a minute";
const NO_REST: &str = "this page needs a window of its own, which covers the person's screen for a moment, so plunge waited for them to pause; they went on typing or using the mouse, and nothing was opened. Do not ask them to stop; do something else first, or send this again in a minute";
const ELSEWHERE_IN_FULL_SCREEN: &str = "the window of Chrome is on another desktop or in the Dock, where Chrome draws no new page, and a window of plunge's own would move the screen of the person, who is in full screen; so nothing was opened. Do something else first, or send this again later; if it cannot wait, tell them that you need the Chrome window on the desktop they use";
const CAME_HERE: &str = "the window of Chrome came to this desktop while plunge waited for the person to pause, so nothing was opened; send visit again now";
const SCREEN_IS_OFF: &str = "the screen of this Mac is off, and Chrome draws no page then, so nothing was opened. Do something else, or send this again when the person is back";
const NOT_DRAWN: &str = "plunge opened the page in a new tab, but nothing of it showed within 6 s: it is slow, or Chrome drew nothing because other windows cover all of its window";
const NOT_ASKED_YET: &str = "Chrome has no window for this page on the desktop of the person now, and they were not asked about opening one, so nothing was opened; send visit again: plunge then asks them";
const TABS_NOT_READ: &str = "plunge could not read all windows and tabs of this browser just now, so it opened nothing; send visit again in a moment, and if it stays so, ask the person to open a window of Chrome";
const NO_NEW_TAB: &str = "the browser was given the address, but plunge does not see the new tab yet; it may still open behind the others. Wait a few seconds and observe; visit again only if no new tab is there, and not at all if the address is a download: that is probably in the Downloads folder already";
const NO_NEW_WINDOW: &str = "the browser was given the address, but plunge does not see its new window yet; it may still open. Wait a few seconds and observe; visit again only if no new window is there";
const THEY_CAME_BACK: &str = "the person came back to this browser while the page was opening, so plunge did not put it in front of their tab";
const NOT_IN_FRONT: &str = "plunge opened the page in a new tab behind the others, but could not put that tab in front inside its window";
const CLOSED_ITSELF: &str = "the new tab closed before its page came; the address was probably a download, so look in the Downloads folder and do not visit it again (or the person closed that tab)";
pub const ASKS_TO_STAY: &str = "plunge's page did not close, so the new address was not opened; the page may be asking whether to leave it: observe, answer that, then send visit again";
pub const ASKS_TO_STAY_BEHIND: &str = "the new page is open, but the one before did not close; it may be asking whether to leave it, so plunge holds that one again: observe, answer that, then send visit again";
const NOT_OPENED: &str =
    "the browser could not open that address and shows its error page; observe to read it";

pub fn address(text: &str) -> Result<String, String> {
    let text = text.trim();
    let plain = !text.chars().any(|c| c.is_control() || c.is_whitespace());
    let written_out = text.starts_with("https://") || text.starts_with("http://");
    let target = guard::url_target(text).filter(|t| t.on_the_web() && !t.userinfo);
    match plain && written_out && target.is_some_and(|t| t.site().is_some()) {
        true => Ok(text.to_string()),
        false => Err(ONLY_WEB.into()),
    }
}

fn first_number(version: &str) -> Option<u32> {
    version.split('.').next()?.parse().ok()
}

pub fn may_open_in(app: &App) -> Result<(), String> {
    let on_disk = apps::version_of(&app.path);
    let same_as_on_disk = || {
        let age = sys::age(app.pid);
        age.is_some_and(|age| !apps::was_replaced_since(&app.path, age))
    };
    let running = sys::version_its_helpers_run(app.pid)
        .or_else(|| on_disk.clone().filter(|_| same_as_on_disk()));
    let opens_behind =
        |v: &Option<String>| v.as_deref().and_then(first_number) >= Some(FIRST_TO_OPEN_BEHIND);
    if !guard::opens_pages_behind(&app.path) || !opens_behind(&on_disk) {
        return Err(NOT_THIS_BROWSER.into());
    }
    if !opens_behind(&running) {
        return Err(START_IT_AGAIN.into());
    }
    match sys::runs_as_a_chrome_of_google(app.pid) {
        true => profile_of(app).map(|_| ()),
        false => Err(NOT_THE_REAL_ONE.into()),
    }
}

fn names_one_folder(profile: &str) -> bool {
    let unreadable = profile.contains(char::REPLACEMENT_CHARACTER);
    profile.starts_with('/') && !profile.contains("/../") && !unreadable
}

fn profile_of(app: &App) -> Result<Option<String>, String> {
    let args = sys::process_args(app.pid).ok_or(WHICH_PROFILE)?;
    let mut last_first = args.iter().rev();
    match last_first.find_map(|a| a.strip_prefix("--user-data-dir=")) {
        Some(p) if !names_one_folder(p) => Err(WHICH_PROFILE.into()),
        profile => Ok(profile.map(String::from)),
    }
}

fn wait_for<T>(
    limit: Duration,
    until: Instant,
    mut found: impl FnMut() -> Option<T>,
) -> Result<Option<T>, String> {
    let start = Instant::now();
    loop {
        if let Some(it) = found() {
            return Ok(Some(it));
        }
        if hud::stopped() || sys::cancelled() {
            return Err(hud::who_stopped());
        }
        if start.elapsed() > limit || Instant::now() > until {
            return Ok(None);
        }
        std::thread::sleep(STEP);
    }
}

fn hand_over(app: &App, how: &str, url: &str, until: Instant) -> Result<(), String> {
    let profile = profile_of(app)?.map(|p| format!("--user-data-dir={p}"));
    let still_runs = || sys::still_at(app.pid, &app.path);
    if !still_runs() {
        return Err(IT_ENDED.into());
    }
    let of_this_visit = [NO_COPY_OF_THE_BROWSER, how, url];
    let args: Vec<&str> = profile
        .as_deref()
        .into_iter()
        .chain(of_this_visit)
        .collect();
    let is_real = sys::is_a_chrome_of_google;
    let mut asked = sys::start_with_its_own_permissions(&app.path, &args, is_real)
        .map_err(|e| format!("the browser did not take the address: {e}; nothing was opened"))?;
    let over = || (asked.has_ended() || !still_runs()).then_some(());
    wait_for(HANDED_OVER, until, over)?;
    match still_runs() {
        true => Ok(()),
        false => Err(IT_ENDED.into()),
    }
}

pub fn they_look_at_a_page_of_plunge(app: &App) -> bool {
    let used = ax::browser_window_in_use(app.pid);
    let in_it = |h: &Hold| used.as_ref().is_some_and(|w| cf::same(w, h.window()));
    let opened = app.opened.borrow();
    opened
        .iter()
        .any(|h| in_it(h) && h.tab().is_some_and(ax::is_on))
}

fn they_use_a_page_of_theirs(app: &App) -> bool {
    tab::the_person_is_in(app.pid, None) && !they_look_at_a_page_of_plunge(app)
}

pub enum Need {
    NoWindowIsOpen,
    TheyUseTheirs,
    TheirsIsElsewhere(Cf),
    OnlyPrivateOnesAreOpen,
}

fn is_elsewhere(app: &App, window: &Cf) -> bool {
    sight::of(app, window) == View::Elsewhere
}

pub const OPENS_A_WINDOW_HERE: &str = "open a window of Chrome on this desktop, where it has none (Chrome comes forward for a moment)";
pub const OPENS_A_NORMAL_WINDOW: &str = "open a normal window of Chrome, which has only Incognito or guest windows open (Chrome comes forward for a moment)";

fn is_private(title: &str) -> bool {
    const CHANNELS: [&str; 3] = ["Beta", "Dev", "Canary"];
    let Some((_, after)) = title.rsplit_once("Chrome") else {
        return false;
    };
    let after = after.trim_start();
    let after = CHANNELS
        .iter()
        .find_map(|c| after.strip_prefix(c))
        .unwrap_or(after);
    let after = after.trim_start_matches(|c: char| c.is_whitespace() || "“”\"".contains(c));
    after.starts_with(['(', '（']) && after.trim_end().ends_with([')', '）'])
}

fn is_open_to_all(title: &str) -> bool {
    title.contains("Chrome") && !is_private(title)
}

fn are_only_private(titles: &[String]) -> bool {
    titles.iter().any(|t| is_private(t)) && !titles.iter().any(|t| is_open_to_all(t))
}

fn title_of(window: &Cf) -> String {
    ax::text(window, "AXTitle")
}

fn has_only_private_windows(app: &App) -> bool {
    let titles: Vec<String> = app.browser_windows().iter().map(title_of).collect();
    are_only_private(&titles)
}

impl Need {
    pub fn reason(&self) -> Option<String> {
        match self {
            Need::TheyUseTheirs => None,
            Need::OnlyPrivateOnesAreOpen => Some(OPENS_A_NORMAL_WINDOW.into()),
            Need::NoWindowIsOpen | Need::TheirsIsElsewhere(_) => Some(OPENS_A_WINDOW_HERE.into()),
        }
    }

    fn is_still_there(&self, app: &App) -> bool {
        match self {
            Need::NoWindowIsOpen => true,
            Need::TheyUseTheirs => they_use_a_page_of_theirs(app),
            Need::TheirsIsElsewhere(window) => is_elsewhere(app, window),
            Need::OnlyPrivateOnesAreOpen => has_only_private_windows(app),
        }
    }
}

fn windows_here(app: &App) -> Vec<u32> {
    let mut all = vision::windows_owned(app.pid);
    all.retain(|id| vision::layer_on_screen(*id).is_some());
    all.sort_unstable();
    all
}

fn is_known_to_have_no_window(app: &App) -> bool {
    let learned = app.has_no_window_for_a_page.borrow();
    let still_true = |(at, windows): &(Instant, Vec<u32>)| {
        at.elapsed() < STAYS_LEARNED && *windows == windows_here(app)
    };
    learned.as_ref().is_some_and(still_true)
}

pub fn needs_a_window(app: &App) -> Result<Option<Need>, String> {
    if app.draws_only_what_is_seen() && vision::the_screen_sleeps() {
        return Err(SCREEN_IS_OFF.into());
    }
    if !app.has_open_window() {
        return Ok(Some(Need::NoWindowIsOpen));
    }
    if they_use_a_page_of_theirs(app) {
        return Ok(Some(Need::TheyUseTheirs));
    }
    if is_known_to_have_no_window(app) {
        return Ok(Some(Need::NoWindowIsOpen));
    }
    let used = ax::browser_window_in_use(app.pid);
    let may_be_private = used.as_ref().is_none_or(|w| !is_open_to_all(&title_of(w)));
    if may_be_private && has_only_private_windows(app) {
        return Ok(Some(Need::OnlyPrivateOnesAreOpen));
    }
    let is_here = |w: &Cf| !is_elsewhere(app, w);
    Ok(match used {
        Some(used) if is_here(&used) => None,
        Some(used) => Some(Need::TheirsIsElsewhere(used)),
        None if app.browser_windows().iter().any(is_here) => None,
        None => Some(Need::NoWindowIsOpen),
    })
}

pub fn open(app: &App, url: &str, until: Instant, told: bool) -> Result<Hold, String> {
    turns::note_what_opens(app.pid);
    let beside = match needs_a_window(app)? {
        Some(need) if need.reason().is_some() && !told => return Err(NOT_ASKED_YET.into()),
        Some(need) => in_a_window_of_its_own(app, url, until, &need)?,
        None => None,
    };
    let opened = beside.map_or_else(|| behind(app, url, until, told), Ok);
    turns::note_what_opens(app.pid);
    opened
}

fn in_a_new_window_after_all(
    app: &App,
    url: &str,
    until: Instant,
    told: bool,
    need: &Need,
) -> Result<Hold, String> {
    if !told {
        let learned = (Instant::now(), windows_here(app));
        app.has_no_window_for_a_page.replace(Some(learned));
        return Err(NOT_ASKED_YET.into());
    }
    let hold = in_a_window_of_its_own(app, url, until, need)?;
    hold.ok_or(CAME_HERE.into())
}

struct Strip {
    window: Cf,
    tabs: Vec<Tab>,
    front: Option<Cf>,
}

impl Strip {
    fn of(window: &Cf) -> Option<Strip> {
        let looks = strip::look_with(window, EVERY_TAB);
        looks.is_whole().then(|| Strip {
            window: window.clone(),
            front: looks.front_or_a_chosen_one().map(|t| t.el.clone()),
            tabs: looks.tabs,
        })
    }

    fn the_new_one(&self) -> Option<Tab> {
        let now = Strip::of(&self.window)?.tabs;
        let known = |t: &Tab| self.tabs.iter().any(|b| cf::same(&b.el, &t.el));
        let opened_behind = |t: &&Tab| !known(t) && !t.on;
        let mut new = now.iter().filter(opened_behind);
        let one = new.next().cloned();
        one.filter(|_| new.next().is_none())
    }
}

fn strips_of(app: &App, until: Instant) -> Result<Vec<Strip>, String> {
    let read = || {
        let windows = app.browser_windows();
        let none_is_missing = !windows.is_empty() || vision::windows_owned(app.pid).is_empty();
        let all = windows.iter().map(Strip::of).collect::<Option<Vec<_>>>();
        all.filter(|_| none_is_missing)
    };
    wait_for(READS_THE_TABS, until, read)?.ok_or(TABS_NOT_READ.into())
}

enum Opened<'a> {
    Tab(&'a Strip, Cf),
    Window(Cf),
}

fn behind(app: &App, url: &str, until: Instant, told: bool) -> Result<Hold, String> {
    let before = strips_of(app, until)?;
    if before.iter().all(|s| s.tabs.is_empty()) {
        return in_a_new_window_after_all(app, url, until, told, &Need::NoWindowIsOpen);
    }
    let windows = vision::every_window_of(app.pid);
    hand_over(app, BEHIND, url, until)?;
    let opened = || {
        let mut strips = before.iter();
        let tab = strips.find_map(|s| Some(Opened::Tab(s, s.the_new_one()?.el)));
        tab.or_else(|| a_new_window(app, &windows, url).map(Opened::Window))
    };
    match wait_for(OPENS, until, opened)?.ok_or(NO_NEW_TAB)? {
        Opened::Tab(strip, own) if is_elsewhere(app, &strip.window) => {
            if !close_tab(&own) {
                let hold = Hold::of_a_tab_behind(app, &strip.window, &own);
                app.opened.borrow_mut().push(hold);
            }
            let need = Need::TheirsIsElsewhere(strip.window.clone());
            in_a_new_window_after_all(app, url, until, told, &need)
        }
        Opened::Tab(strip, own) => {
            tab::keep_in_sight(app, &strip.window, Some(&own));
            put_in_front(app, strip, own, until)
        }
        Opened::Window(window) => take_the_window(app, &window, until),
    }
}

fn put_in_front(app: &App, strip: &Strip, own: Cf, until: Instant) -> Result<Hold, String> {
    let window = &strip.window;
    let in_front = || {
        let hold = Hold::of_window(app, window)?;
        hold.is_on_the_tab(&own).then_some(hold)
    };
    let covers_an_own_page =
        || tab::is_before_them(app.pid, window) && they_look_at_a_page_of_plunge(app);
    let they_came_back = tab::the_person_is_in(app.pid, None) && !covers_an_own_page();
    let chosen = !they_came_back && strip::choose(app.pid, window, &own);
    if chosen {
        tab::owe(app, window, &own, strip.front.clone());
    }
    let hold = match chosen {
        true => wait_for(OPENS, until, in_front),
        false => Ok(None),
    };
    let why = match hold {
        Ok(Some(hold)) => return Ok(hold.owned(Own::Tab)),
        Err(stopped) => stopped,
        Ok(None) if ax::is_gone(&own) => return Err(CLOSED_ITSELF.into()),
        Ok(None) if they_came_back => THEY_CAME_BACK.into(),
        Ok(None) if sight::of(app, window) != View::Seen => NOT_DRAWN.into(),
        Ok(None) => NOT_IN_FRONT.into(),
    };
    let left = match close_tab(&own) {
        true => "it closed that tab again",
        false => {
            let hold = Hold::of_a_tab_behind(app, window, &own);
            app.opened.borrow_mut().push(hold);
            "that tab stays open behind the others until close"
        }
    };
    let next = match they_came_back {
        true => ". Send visit again: it then opens a window of its own",
        false => "",
    };
    Err(format!("{why}; {left}{next}"))
}

fn a_new_window(app: &App, before: &[u32], url: &str) -> Option<Cf> {
    let mut new = vision::windows_owned(app.pid);
    new.retain(|id| !before.contains(id) && vision::layer_on_screen(*id).is_some());
    let windows = new.into_iter().filter_map(|id| app.window_with(id));
    let mut seen: Vec<(Cf, Looks)> = windows
        .map(|w| (w.clone(), strip::look_with(&w, EVERY_TAB)))
        .filter(|(_, looks)| looks.shows_a_strip())
        .collect();
    let site = guard::url_site(url);
    let shows_it = |(_, looks): &(Cf, Looks)| {
        let shown = looks.page.as_ref().and_then(ax::url);
        site.is_some() && shown.and_then(|u| guard::url_site(&u)) == site
    };
    let at = seen.iter().position(shows_it).or(match seen.as_slice() {
        [(_, looks)] if looks.tabs.len() == 1 && !looks.shows_an_empty_tab() => Some(0),
        _ => None,
    });
    at.map(|at| seen.swap_remove(at).0)
}

fn has_one_tab_at_most(window: &Cf) -> bool {
    let looks = strip::look_with(window, EVERY_TAB);
    looks.is_whole() && looks.tabs.len() <= 1
}

fn take_the_window(app: &App, window: &Cf, until: Instant) -> Result<Hold, String> {
    let mut stays_there = !has_one_tab_at_most(window);
    let hold = wait_for(OPENS, until, || {
        stays_there = stays_there || sight::goes_right_behind_the_front(app, window);
        Hold::of_window(app, window)
    });
    let hold = hold.and_then(|found| {
        let goes_behind = || sight::goes_right_behind_the_front(app, window).then_some(());
        if found.is_some() && !stays_there {
            wait_for(GOES_BACK, until, goes_behind)?;
        }
        Ok(found)
    });
    let why = match hold {
        Ok(Some(hold)) => return Ok(hold.owned(Own::Window)),
        Ok(None) => "the new window shows no page that plunge can read".to_string(),
        Err(stopped) => stopped,
    };
    Err(
        match has_one_tab_at_most(window) && close_window(app, window) {
            true => format!("{why}; plunge closed its window again"),
            false => format!("{why}; the new window stays open"),
        },
    )
}

fn may_be_the_page_of(window: &Cf, url: &str) -> bool {
    let shown = strip::look_with(window, EVERY_TAB).page;
    let shown = shown.as_ref().and_then(ax::url).unwrap_or_default();
    let has_no_address_yet = shown.is_empty() || shown == "about:blank";
    has_no_address_yet || guard::url_site(&shown) == guard::url_site(url)
}

fn close_a_late_window(app: &App, url: &str, found: impl Fn() -> Option<Cf>) {
    let start = Instant::now();
    let is_plunges = |w: &Cf| has_one_tab_at_most(w) && may_be_the_page_of(w, url);
    while start.elapsed() < COMES_LATE {
        if let Some(window) = found().filter(is_plunges) {
            close_window(app, &window);
            return;
        }
        std::thread::sleep(STEP);
    }
}

pub fn may_show_a_window(need: &Need) -> Result<(), String> {
    crate::keeper::front_is_free()?;
    let front = ax::front_process().map(|(_, pid)| pid);
    match (front.is_some_and(ax::uses_the_full_screen), need) {
        (false, _) => Ok(()),
        (true, Need::TheirsIsElsewhere(_)) => Err(ELSEWHERE_IN_FULL_SCREEN.into()),
        (true, _) => Err(FULL_SCREEN.into()),
    }
}

enum Pause {
    TheyRest,
    NoLongerNeeded,
}

fn they_pause(
    until: Instant,
    sign: &mut hud::OpensAWindow,
    needed: impl Fn() -> bool,
) -> Result<Pause, String> {
    let start = Instant::now();
    let mut told: Option<Instant> = None;
    let paused = || {
        if !needed() {
            return Some(Pause::NoLongerNeeded);
        }
        let may_begin = told.is_some() || start.elapsed() < WAITS_FOR_A_REST;
        let rests = may_begin && human::rests_for(RESTS_BEFORE_THE_SIGN);
        if rests != told.is_some() {
            told = rests.then(Instant::now);
            sign.shows(rests);
        }
        let seen = told.is_some_and(|t| t.elapsed() >= SIGN_BEFORE_THE_WINDOW);
        seen.then_some(Pause::TheyRest)
    };
    let limit = WAITS_FOR_A_REST + SIGN_BEFORE_THE_WINDOW + STEP;
    wait_for(limit, until, paused)?.ok_or(NO_REST.into())
}

fn put_theirs_on_top_again(app: &App, theirs: &Cf, window: &Cf) {
    let shown = Instant::now();
    let in_use = || ax::browser_window_in_use(app.pid);
    let covers_theirs = || in_use().is_some_and(|used| cf::same(&used, window));
    while app.frontmost() && shown.elapsed() < GOES_BACK {
        if covers_theirs() {
            let _ = app.perform(theirs, "AXRaise");
        }
        std::thread::sleep(STEP);
    }
}

fn in_a_window_of_its_own(
    app: &App,
    url: &str,
    until: Instant,
    need: &Need,
) -> Result<Option<Hold>, String> {
    may_show_a_window(need)?;
    let mut sign = hud::OpensAWindow::default();
    let needed = || need.is_still_there(app);
    if let Pause::NoLongerNeeded = they_pause(until, &mut sign, needed)? {
        return Ok(None);
    }
    may_show_a_window(need)?;
    let is_theirs = |w: &Cf| tab::the_person_is_in(app.pid, None) && app.is_on_this_desktop(w);
    let theirs = ax::browser_window_in_use(app.pid).filter(is_theirs);
    let before = vision::every_window_of(app.pid);
    let found = || a_new_window(app, &before, url);
    let window = hand_over(app, IN_A_WINDOW, url, until)
        .and_then(|()| wait_for(OPENS, until, found))
        .inspect_err(|_| close_a_late_window(app, url, found))?;
    let window = window.ok_or(NO_NEW_WINDOW)?;
    app.has_no_window_for_a_page.take();
    if let Some(theirs) = theirs {
        put_theirs_on_top_again(app, &theirs, &window);
    }
    take_the_window(app, &window, until).map(Some)
}

pub fn wait_for_the_page(app: &App, hold: &Hold, until: Instant) -> Result<(), String> {
    let filled = || {
        if hold.is_closed() {
            return Some(Err(CLOSED_ITSELF.to_string()));
        }
        let page = strip::look(hold.window()).page?;
        let url = ax::url(&page).unwrap_or_default();
        if url.starts_with("chrome-error:") {
            return Some(Err(NOT_OPENED.to_string()));
        }
        let shows = guard::url_site(&url).is_some() && app.page_snapshot(&page).nodes.len() > 1;
        shows.then_some(Ok(()))
    };
    wait_for(PAGE_SHOWS, until, filled)?.unwrap_or(Ok(()))
}

fn close_tab(tab: &Cf) -> bool {
    ledger::plunge_closes(tab, true);
    let pressed = strip::close_button(tab).is_some_and(|b| ax::press(&b));
    let start = Instant::now();
    while pressed && !ax::is_gone(tab) && start.elapsed() < CLOSES {
        std::thread::sleep(STEP);
    }
    let closed = ax::is_gone(tab);
    if !closed {
        ledger::plunge_closes(tab, false);
    }
    closed
}

fn close_window(app: &App, window: &Cf) -> bool {
    let button = app.close_button(window);
    let pressed = button.is_some_and(|b| ax::press(&b));
    let start = Instant::now();
    while pressed && !ax::is_gone(window) && start.elapsed() < CLOSES {
        std::thread::sleep(STEP);
    }
    ax::is_gone(window)
}

fn close_own_tab(app: &App, hold: &Hold, tab: &Cf) -> bool {
    let window = hold.window();
    if !ax::is_on(tab) && hold.can_come_to_the_front() {
        let theirs = tab::front_tab_of(window);
        if strip::choose(app.pid, window, tab) {
            tab::owe(app, window, tab, theirs);
        }
    }
    close_tab(tab)
}

pub fn is_all_there_is_in_its_window(app: &App, hold: &Hold) -> bool {
    has_one_tab_at_most(hold.window()) || tab::is_left_to_plunge(app, hold.window(), None)
}

pub fn can_be_closed(hold: &Hold) -> bool {
    let has_a_button = |t: &Cf| strip::close_button(t).is_some();
    hold.tab().is_none_or(|t| !ax::is_on(t) || has_a_button(t))
}

pub fn close(app: &App, hold: &Hold) -> bool {
    if hold.is_closed() {
        return true;
    }
    if let Some(tab) = hold.tab() {
        return close_own_tab(app, hold, tab);
    }
    has_one_tab_at_most(hold.window()) && close_window(app, hold.window())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_private_window_is_known_by_its_title_in_every_language() {
        for private in [
            "New Tab - Google Chrome (Incognito)",
            "New Tab - Google Chrome (Guest)",
            "New Tab - Google Chrome Beta (Incognito)",
            "로그인 - Chrome (시크릿 모드)",
            "로그인 - Chrome(게스트)",
            "新しいタブ - Google Chrome（シークレット）",
            "„Naujas skirtukas - „Google Chrome“ (Inkognito)",
        ] {
            assert!(is_private(private), "{private}");
        }
        for open in [
            "New Tab - Google Chrome",
            "New Tab - Google Chrome - Mina (work)",
            "New Tab – Google Chrome – Mina",
            "Nova guia - Google Chrome: Mina",
            "Chrome (browser) - Wikipedia - Google Chrome",
            "Notes (draft)",
            "",
        ] {
            assert!(!is_private(open), "{open}");
        }
    }

    #[test]
    fn a_window_that_does_not_name_chrome_hides_no_private_one() {
        let only = |titles: &[&str]| {
            let titles: Vec<String> = titles.iter().map(|t| t.to_string()).collect();
            are_only_private(&titles)
        };
        let (private, open) = ("a - Google Chrome (Incognito)", "a - Google Chrome");
        assert!(only(&[private]) && only(&[private, "", "Restore pages?"]));
        for others in [
            &[][..],
            &[""],
            &[open],
            &[private, open],
            &[open, "", private],
        ] {
            assert!(!only(others), "{others:?}");
        }
    }

    #[test]
    fn a_profile_that_could_mean_another_browser_is_not_used() {
        assert!(names_one_folder("/Users/me/.chrome-automation"));
        for other in [
            "profile",
            "./profile",
            "~/profile",
            "",
            "/a/../b",
            "/a\u{FFFD}",
        ] {
            assert!(!names_one_folder(other), "{other:?}");
        }
    }

    #[test]
    fn a_version_is_judged_by_its_first_number() {
        assert_eq!(first_number("159.0.8154.113"), Some(159));
        assert_eq!(first_number("7.9"), Some(7));
        assert_eq!(first_number(""), None);
    }

    #[test]
    fn only_a_plain_web_address_is_visited() {
        for good in ["https://example.com", "http://localhost:3000/a?b=c#d"] {
            assert_eq!(address(good).as_deref(), Ok(good));
        }
        for bad in [
            "example.com",
            "javascript:alert(1)",
            "file:///etc/passwd",
            "chrome://settings",
            "https://good.example@evil.example/",
            "https://example.com/a b",
            "https://example.com\n--headless",
            "--headless",
            "",
        ] {
            assert!(address(bad).is_err(), "{bad:?}");
        }
    }
}
