use crate::{hud, sys};
use std::fs::File;
use std::io::Write;
use std::os::fd::AsRawFd;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

const LOCK_NOW: i32 = 2 | 4;
const LOOK_EVERY: Duration = Duration::from_millis(50);
const NOW: &str = "now";
const NEXT: &str = "next";
pub const ANOTHER_AGENT: &str = "another agent is working in this browser right now, so plunge waited and did nothing; do something else first, or send this again in a minute";

unsafe extern "C" {
    fn flock(fd: i32, how: i32) -> i32;
}

struct Held {
    browser: i32,
    file: Option<File>,
}

static HELD: Mutex<Option<Held>> = Mutex::new(None);

pub struct Alone(());

impl Drop for Alone {
    fn drop(&mut self) {
        if let Ok(mut held) = HELD.lock() {
            *held = None;
        }
    }
}

fn locks(file: &File) -> bool {
    unsafe { flock(file.as_raw_fd(), LOCK_NOW) == 0 }
}

pub fn alone(file: File, until: Instant) -> Option<File> {
    while !locks(&file) {
        if hud::stopped() || sys::cancelled() || Instant::now() >= until {
            return None;
        }
        std::thread::sleep(LOOK_EVERY);
    }
    Some(file)
}

fn place_of(browser: i32, what: &str) -> Option<PathBuf> {
    let dir = sys::private_dir().ok()?;
    Some(dir.join(format!("browser-{browser}.{what}")))
}

fn open(place: &Path) -> Option<File> {
    sys::own_file(place, File::options().create(true).append(true))
}

fn after_the_others(now: File, next: File, until: Instant) -> Option<File> {
    let _next = alone(next, until)?;
    alone(now, until)
}

pub fn hold(browser: i32, until: Instant) -> Result<(), String> {
    let file_of = |what: &str| place_of(browser, what).and_then(|p| open(&p));
    let file = match file_of(NOW).zip(file_of(NEXT)) {
        Some((now, next)) => {
            let taken = after_the_others(now, next, until);
            Some(
                taken.ok_or_else(|| match hud::stopped() || sys::cancelled() {
                    true => hud::who_stopped(),
                    false => ANOTHER_AGENT.into(),
                })?,
            )
        }
        None => None,
    };
    if let Ok(mut held) = HELD.lock() {
        *held = Some(Held { browser, file });
    }
    Ok(())
}

pub fn alone_in(browser: i32, until: Instant) -> Result<Alone, String> {
    hold(browser, until).map(|()| Alone(()))
}

pub fn set_aside() -> Option<i32> {
    let held = HELD.lock().ok()?.take();
    held.map(|h| h.browser)
}

fn plunge_works_there(browser: i32) -> bool {
    let held = HELD.lock();
    held.is_ok_and(|h| h.as_ref().is_some_and(|h| h.browser == browser))
}

pub fn unless_another_works<T>(browser: i32, what: impl FnOnce() -> T) -> Option<T> {
    let file = place_of(browser, NOW).and_then(|p| open(&p));
    match plunge_works_there(browser) || file.as_ref().is_none_or(locks) {
        true => Some(what()),
        false => None,
    }
}

pub fn another_works(browser: i32) -> bool {
    unless_another_works(browser, || ()).is_none()
}

pub fn note_what_opens(browser: i32) {
    let Ok(mut held) = HELD.lock() else {
        return;
    };
    let here = held.as_mut().filter(|h| h.browser == browser);
    if let Some(file) = here.and_then(|h| h.file.as_mut()) {
        let _ = file.set_len(0);
        let _ = write!(file, "{}", std::process::id());
    }
}

fn is_of_another(note: &str) -> bool {
    !note.is_empty() && note != std::process::id().to_string()
}

pub fn another_opened(browser: i32, within: Duration) -> bool {
    let note = place_of(browser, NOW).and_then(|place| sys::read_note(&place));
    note.is_some_and(|(written, by)| {
        written.elapsed().is_ok_and(|e| e < within) && is_of_another(&by)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn soon(ms: u64) -> Instant {
        Instant::now() + Duration::from_millis(ms)
    }

    #[test]
    fn who_waits_gets_the_next_turn_and_not_who_just_had_one() {
        let dir = std::env::temp_dir().join(format!("plunge-turns-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = |name: &str| open(&dir.join(name)).unwrap();
        let first = after_the_others(file(NOW), file(NEXT), soon(100)).unwrap();
        assert!(after_the_others(file(NOW), file(NEXT), soon(120)).is_none());
        let (now, next) = (file(NOW), file(NEXT));
        let waits = std::thread::spawn(move || after_the_others(now, next, soon(3000)));
        std::thread::sleep(Duration::from_millis(150));
        assert!(
            !locks(&file(NEXT)),
            "a newcomer could pass the one who waits"
        );
        drop(first);
        let second = waits.join().unwrap().expect("a turn after the first");
        assert!(!locks(&file(NOW)));
        drop(second);
        assert!(locks(&file(NOW)));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_page_that_another_plunge_opens_is_told_from_an_own_one() {
        assert!(is_of_another("1"));
        assert!(!is_of_another(&std::process::id().to_string()));
        assert!(!is_of_another(""));
    }
}
