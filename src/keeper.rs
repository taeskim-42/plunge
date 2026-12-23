use crate::ax;
use crate::ffi::*;
use crate::{human, keys, sys, vision};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime};

const LOOK_EVERY: Duration = Duration::from_millis(1);
const APPS_MAY_BE_LATE: Duration = Duration::from_millis(1500);
const FRONT_WINDOW_ONLY: u32 = 1;
const A_MOMENT: f64 = 1.0;
const MORE_THAN_A_VISIT: Duration = Duration::from_millis(400);
const LOOK_FOR_LAUNCHERS_EVERY: Duration = Duration::from_millis(100);
const LAUNCHERS_TAKE: Duration = Duration::from_secs(3);

pub struct Keeper(Arc<AtomicBool>);

fn allowed() -> &'static Mutex<HashMap<i32, Instant>> {
    static ALLOWED: OnceLock<Mutex<HashMap<i32, Instant>>> = OnceLock::new();
    ALLOWED.get_or_init(Mutex::default)
}

fn note_for_other_plunges() -> Option<PathBuf> {
    sys::private_dir().ok().map(|d| d.join("front"))
}

pub fn let_come_forward(app: i32) {
    if let Ok(mut apps) = allowed().lock() {
        apps.insert(app, Instant::now());
    }
    if let Some(note) = note_for_other_plunges() {
        let _ = std::fs::write(note, app.to_string());
    }
}

fn may_come_forward(app: i32, since: Instant) -> bool {
    let apps = allowed().lock();
    apps.is_ok_and(|a| a.get(&app).is_some_and(|at| *at >= since))
}

fn another_plunge_brought(app: i32, since: SystemTime) -> bool {
    note_for_other_plunges().is_some_and(|note| {
        let fresh = std::fs::metadata(&note).and_then(|m| m.modified());
        let named = std::fs::read_to_string(&note);
        fresh.is_ok_and(|at| at >= since) && named.is_ok_and(|n| n == app.to_string())
    })
}

#[derive(Clone, Copy)]
struct Place {
    process: ProcessSerialNumber,
    pid: i32,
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

fn keep(app: i32, done: &AtomicBool) {
    let (start, clock) = (Instant::now(), SystemTime::now());
    let place = || ax::front_process().map(|(process, pid)| Place { process, pid });
    let mut watch = Watch::starting_at(place(), app);
    let mut chord_held: Option<Instant> = None;
    let mut ends: Option<Instant> = None;
    let mut looked: Option<Instant> = None;
    let mut launcher: Option<Instant> = None;
    while !may_come_forward(app, start) && ends.is_none_or(|t| Instant::now() < t) {
        if ends.is_none() && done.load(Ordering::SeqCst) {
            ends = Some(Instant::now() + APPS_MAY_BE_LATE);
        }
        if human::holds(keys::CMD | keys::CTRL) {
            chord_held = Some(Instant::now());
        }
        if looked.is_none_or(|t| t.elapsed() > LOOK_FOR_LAUNCHERS_EVERY) {
            looked = Some(Instant::now());
            if vision::launcher_open() {
                launcher = looked;
            }
        }
        let moved = || {
            launcher.is_some_and(|t| t.elapsed() < LAUNCHERS_TAKE)
                || chord_held.is_some_and(|t| t.elapsed().as_secs_f64() < A_MOMENT)
                || human::clicked_or_swiped(A_MOMENT)
                || another_plunge_brought(app, clock)
        };
        let back = place().and_then(|f| watch.give_back_to(f, app, Instant::now(), moved));
        if let Some(home) = back {
            unsafe { SetFrontProcessWithOptions(&home.process, FRONT_WINDOW_ONLY) };
        }
        std::thread::sleep(LOOK_EVERY);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
