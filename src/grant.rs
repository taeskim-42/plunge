use crate::ax::{self, App};
use crate::tab::Hold;
use crate::{hud, sys};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant, SystemTime};

pub const UNUSED_AT_MOST: Duration = Duration::from_secs(30 * 60);

#[derive(Clone, Copy)]
pub struct Moment {
    awake: Instant,
    clock: SystemTime,
}

impl Moment {
    pub fn now() -> Moment {
        Moment {
            awake: Instant::now(),
            clock: SystemTime::now(),
        }
    }

    pub fn passed(&self) -> Duration {
        let slept_too = self.clock.elapsed().unwrap_or(Duration::MAX);
        self.awake.elapsed().max(slept_too)
    }

    #[cfg(test)]
    pub fn before_a_sleep_of(time: Duration) -> Moment {
        Moment {
            awake: Instant::now(),
            clock: SystemTime::now() - time,
        }
    }
}

struct Grant {
    pid: i32,
    path: String,
    tab: Option<Hold>,
    sites: Vec<String>,
    used: Moment,
}

static GIVEN: Mutex<Vec<Grant>> = Mutex::new(Vec::new());

fn with<T>(what: impl FnOnce(&mut Vec<Grant>) -> T) -> Option<T> {
    let mut given = GIVEN.lock().ok()?;
    given.retain(|g| g.used.passed() < UNUSED_AT_MOST);
    Some(what(&mut given))
}

fn same_tab(given: &Option<Hold>, now: &Option<Hold>) -> bool {
    match (given, now) {
        (Some(a), Some(b)) => a.is_the_tab_of(b),
        (None, None) => true,
        _ => false,
    }
}

impl Grant {
    fn is_for(&self, app: &App, now: &Option<Hold>) -> bool {
        self.pid == app.pid && self.path == app.path && same_tab(&self.tab, now)
    }
}

pub const IN_A_FRAME: &str = ", inside a frame on ";

fn plain(site: &str) -> &str {
    if site.contains(IN_A_FRAME) {
        return site;
    }
    let host = site.split(" [site: ").next().unwrap_or(site);
    host.strip_prefix("www.").unwrap_or(host)
}

const THE_APP_ITSELF: &str = "";

fn or_the_app_itself(sites: Vec<String>) -> Vec<String> {
    match sites.is_empty() {
        true => vec![THE_APP_ITSELF.into()],
        false => sites,
    }
}

fn knows(given: &[String], sites: &[String]) -> bool {
    if sites.is_empty() {
        return given.iter().any(|g| g == THE_APP_ITSELF);
    }
    let same = |g: &str, s: &str| plain(g) == plain(s);
    let known = |s: &String| {
        given.iter().any(|g| {
            let now_protected = g.strip_prefix("http://");
            same(g, s) || now_protected.is_some_and(|g| same(g, s))
        })
    };
    sites.iter().all(known)
}

pub fn covers(app: &App, sites: &[String]) -> bool {
    let now = app.holds();
    with(|given| {
        let mut all = given.iter_mut();
        let one = all.find(|g| g.is_for(app, &now) && knows(&g.sites, sites));
        one.map(|g| g.used = Moment::now()).is_some()
    })
    .unwrap_or(false)
}

pub fn give(app: &App, sites: Vec<String>) {
    let (now, sites) = (app.holds(), or_the_app_itself(sites));
    with(|given| {
        if hud::told_to_stop().is_some() {
            return;
        }
        match given.iter_mut().find(|g| g.is_for(app, &now)) {
            Some(g) => {
                g.sites.extend(sites);
                g.used = Moment::now();
            }
            None => given.push(Grant {
                pid: app.pid,
                path: app.path.clone(),
                tab: now.clone(),
                sites,
                used: Moment::now(),
            }),
        }
    });
}

pub fn goes_along(pid: i32, before: &Hold, now: &Hold) {
    let is_it = |g: &Grant, hold: &Hold| {
        g.pid == pid && g.tab.as_ref().is_some_and(|t| t.is_the_tab_of(hold))
    };
    with(|given| {
        if let Some(g) = given.iter_mut().find(|g| is_it(g, now)) {
            g.tab = Some(now.clone());
        } else {
            let more = given.iter().find(|g| is_it(g, before)).map(|g| Grant {
                pid,
                path: g.path.clone(),
                tab: Some(now.clone()),
                sites: g.sites.clone(),
                used: g.used,
            });
            given.extend(more);
        }
        given.retain(|g| g.tab.as_ref().is_none_or(|t| !t.is_closed()));
    });
}

pub fn is_for(hold: &Hold) -> bool {
    with(|given| {
        let mut tabs = given.iter().filter_map(|g| g.tab.as_ref());
        tabs.any(|t| t.is_the_tab_of(hold))
    })
    .unwrap_or(false)
}

pub fn is_used(app: &App) {
    let now = app.holds();
    with(|given| {
        let here = given.iter_mut().filter(|g| g.is_for(app, &now));
        here.for_each(|g| g.used = Moment::now());
    });
}

pub fn is_there_any() -> bool {
    with(|given| !given.is_empty()).unwrap_or(false)
}

pub fn ends_with(hold: &Hold) {
    with(|given| given.retain(|g| g.tab.as_ref().is_none_or(|t| !t.is_the_tab_of(hold))));
}

pub fn a_tab_left_to_plunge() -> Option<Hold> {
    with(|given| given.iter().rev().find_map(|g| g.tab.clone())).flatten()
}

pub fn app_left_to_plunge() -> Option<String> {
    with(|given| {
        given.retain(|g| g.tab.is_some() || sys::still_at(g.pid, &g.path));
        let apps = given.iter().filter(|g| g.tab.is_none());
        apps.max_by_key(|g| g.used.awake)
            .map(|g| ax::display_name(&g.path))
    })
    .flatten()
}

static ENDED: AtomicU64 = AtomicU64::new(0);

pub fn end_all() {
    ENDED.fetch_add(1, Ordering::SeqCst);
    with(Vec::clear);
}

pub fn times_ended() -> u64 {
    ENDED.load(Ordering::SeqCst)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn of(sites: &[&str]) -> Vec<String> {
        sites.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn only_the_sites_the_person_saw_are_covered() {
        let given = of(&["example.com"]);
        assert!(knows(&given, &of(&["example.com"])));
        assert!(
            !knows(&given, &[]),
            "a yes for a site in an app is none for the buttons of the app itself"
        );
        let app_itself = or_the_app_itself(Vec::new());
        assert!(knows(&app_itself, &[]) && !knows(&app_itself, &given));
        let both = [given.clone(), app_itself].concat();
        assert!(knows(&both, &[]) && knows(&both, &given));
        for more in [
            "evil.example",
            "mail.example.com [site: example.com]",
            "http://example.com",
            "pay.example, inside a frame on example.com",
        ] {
            assert!(!knows(&given, &of(&["example.com", more])), "{more}");
        }
    }

    #[test]
    fn a_site_with_and_without_www_is_the_same() {
        let shown = "www.example.com [site: example.com]";
        assert!(knows(&of(&["example.com"]), &of(&[shown])));
        assert!(knows(&of(&[shown]), &of(&["example.com"])));
        assert!(!knows(&of(&["www.example"]), &of(&["www.example.com"])));
        let framed = "www.example.com [site: example.com], inside a frame on evil.example";
        assert!(!knows(&of(&["example.com"]), &of(&[framed])));
    }

    #[test]
    fn a_site_that_goes_over_to_https_is_still_the_same_but_not_back() {
        let plain_web = of(&["http://www.example.com [site: example.com]"]);
        assert!(knows(&plain_web, &of(&["example.com"])));
        assert!(knows(
            &plain_web,
            &of(&["www.example.com [site: example.com]"])
        ));
        assert!(!knows(&of(&["example.com"]), &of(&["http://example.com"])));
        assert!(!knows(&plain_web, &of(&["http://evil.example"])));
    }

    #[test]
    fn a_moment_counts_the_time_this_mac_slept() {
        let just_now = Moment::now();
        assert!(just_now.passed() < Duration::from_secs(5));
        let asleep = Duration::from_secs(8 * 60 * 60);
        assert!(Moment::before_a_sleep_of(asleep).passed() >= asleep);
        let set_back = Moment {
            clock: SystemTime::now() + UNUSED_AT_MOST,
            ..just_now
        };
        assert!(
            set_back.passed() > UNUSED_AT_MOST,
            "a clock that was set back"
        );
    }

    #[test]
    fn a_tab_is_never_taken_for_the_whole_app() {
        assert!(same_tab(&None, &None));
    }
}
