use crate::ffi::*;
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub const TAG: i64 = 0x706c_756e_6765;
pub const QUIET: Duration = Duration::from_millis(800);
pub const PATIENCE: Duration = Duration::from_secs(10);
pub const PRIVATE_SOURCE: i32 = -1;
const USER_DATA: u32 = 42;
const HID_STATE: i32 = 1;
const ANY_INPUT: u32 = u32::MAX;
pub const KEY_DOWN: u32 = 10;
const FLAGS_CHANGED: u32 = 12;
const LEFT_DOWN: u32 = 1;
const MOUSE_DOWNS: [u32; 3] = [LEFT_DOWN, 3, 25];
const TYPING_AND_MOVING: [u32; 12] = [2, 4, 5, 6, 7, KEY_DOWN, 11, FLAGS_CHANGED, 22, 26, 27, 14];
pub const BUSY: &str = "the person is using the ";
const OWN_SLACK: f64 = 0.05;
const A_DAY: f64 = 86_400.0;
const STEP: Duration = Duration::from_millis(50);
pub const SESSION_TAP: u32 = 1;
pub const TAIL_APPEND: u32 = 1;
pub const LISTEN_ONLY: u32 = 1;

const TRAVEL: Duration = Duration::from_millis(150);

static LAST_POST: Mutex<Option<Instant>> = Mutex::new(None);

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Input {
    Keyboard,
    Any,
}

pub fn busy(since_last: f64, since_ours: Option<f64>, quiet: Duration) -> bool {
    since_last < quiet.as_secs_f64()
        && since_ours.is_none_or(|o| (o - since_last).abs() > OWN_SLACK)
}

pub fn wait_quiet_with(
    mut busy_now: impl FnMut() -> bool,
    mut pause: impl FnMut(Duration),
    patience: Duration,
    input: Input,
) -> Result<(), String> {
    let mut waited = Duration::ZERO;
    while busy_now() {
        if waited >= patience {
            let what = match input {
                Input::Keyboard => "keyboard",
                Input::Any => "keyboard or mouse",
            };
            return Err(format!("{BUSY}{what}, so plunge did not act; try again"));
        }
        pause(STEP);
        waited += STEP;
    }
    Ok(())
}

pub fn stray_key(kind: u32, user_data: i64) -> bool {
    kind == KEY_DOWN && user_data != TAG
}

fn since(kind: u32) -> f64 {
    unsafe { CGEventSourceSecondsSinceLastEventType(HID_STATE, kind) }
}

fn since_human(input: Input) -> f64 {
    match input {
        Input::Keyboard => since(KEY_DOWN).min(since(FLAGS_CHANGED)),
        Input::Any => since(ANY_INPUT),
    }
}

pub fn holds(flags: u64) -> bool {
    unsafe { CGEventSourceFlagsState(HID_STATE) & flags != 0 }
}

fn pointer() -> Option<(f64, f64)> {
    unsafe {
        let probe = CGEventCreate(std::ptr::null_mut());
        if probe.is_null() {
            return None;
        }
        let at = CGEventGetLocation(probe);
        CFRelease(probe as CFTypeRef);
        Some((at.x, at.y))
    }
}

pub fn clicked_since(start: Instant) -> Option<(f64, f64)> {
    let last = since(LEFT_DOWN);
    let theirs = last < start.elapsed().as_secs_f64() && busy(last, since_ours(), Duration::MAX);
    theirs.then(pointer).flatten()
}

pub fn rests_for(time: Duration) -> bool {
    !busy(since_human(Input::Any), since_ours(), time)
}

pub fn clicked_or_swiped(within: f64) -> bool {
    let last = since(ANY_INPUT);
    let least = |kinds: &[u32]| kinds.iter().map(|k| since(*k)).fold(f64::MAX, f64::min);
    let pressed = least(&MOUSE_DOWNS) < within;
    pressed || last < within && last + OWN_SLACK < least(&TYPING_AND_MOVING)
}

fn since_ours() -> Option<f64> {
    LAST_POST
        .lock()
        .ok()
        .and_then(|t| *t)
        .map(|t| t.elapsed().as_secs_f64())
}

pub fn someone_typed_since(start: Instant) -> bool {
    let typed = since_human(Input::Keyboard);
    typed < start.elapsed().as_secs_f64() && busy(typed, since_ours(), Duration::MAX)
}

fn since_a_press() -> f64 {
    let kinds = MOUSE_DOWNS.iter().chain([&KEY_DOWN]);
    kinds.map(|k| since(*k)).fold(f64::MAX, f64::min)
}

pub fn person_acted_since(start: Instant) -> bool {
    let last = since_a_press();
    let covered = THEY_ACTED.lock().ok().and_then(|noted| *noted);
    covered.is_some_and(|at| at >= start)
        || last < start.elapsed().as_secs_f64() && busy(last, since_ours(), Duration::MAX)
}

pub fn person_acted_within(time: Duration) -> bool {
    Instant::now()
        .checked_sub(time)
        .is_some_and(person_acted_since)
}

pub fn patience(most: Duration, until: Instant) -> Duration {
    most.min(until.saturating_duration_since(Instant::now()))
}

pub fn wait_quiet(input: Input, until: Instant) -> Result<(), String> {
    wait_quiet_with(
        || busy(since_human(input), since_ours(), QUIET),
        std::thread::sleep,
        patience(PATIENCE, until),
        input,
    )
}

static THEY_ACTED: Mutex<Option<Instant>> = Mutex::new(None);

fn note_what_ours_will_cover() {
    let last = since_a_press();
    if last < A_DAY && busy(last, since_ours(), Duration::MAX) {
        let at = Instant::now().checked_sub(Duration::from_secs_f64(last));
        if let Ok(mut noted) = THEY_ACTED.lock() {
            *noted = at.max(*noted);
        }
    }
}

pub fn tag(ev: CGEventRef) {
    note_what_ours_will_cover();
    unsafe { CGEventSetIntegerValueField(ev, USER_DATA, TAG) };
    if let Ok(mut t) = LAST_POST.lock() {
        *t = Some(Instant::now());
    }
}

pub fn let_input_arrive() {
    let sent = LAST_POST.lock().ok().and_then(|t| *t);
    let rest = sent.and_then(|t| TRAVEL.checked_sub(t.elapsed()));
    std::thread::sleep(rest.unwrap_or_default());
}

extern "C" fn on_key(_: *mut c_void, kind: u32, ev: CGEventRef, info: *mut c_void) -> CGEventRef {
    let from = || unsafe { CGEventGetIntegerValueField(ev, USER_DATA) };
    if kind == KEY_DOWN && !ev.is_null() && stray_key(kind, from()) {
        unsafe { &*(info as *const AtomicUsize) }.fetch_add(1, Ordering::SeqCst);
    }
    ev
}

pub struct Watch {
    strays: Arc<AtomicUsize>,
    done: Arc<AtomicBool>,
    thread: std::thread::JoinHandle<()>,
}

impl Watch {
    pub fn keys() -> Option<Watch> {
        let strays = Arc::new(AtomicUsize::new(0));
        let done = Arc::new(AtomicBool::new(false));
        let (tx, rx) = std::sync::mpsc::channel();
        let (count, stop) = (strays.clone(), done.clone());
        let thread = std::thread::spawn(move || {
            let info = Arc::into_raw(count) as *mut c_void;
            let port = unsafe {
                CGEventTapCreate(
                    SESSION_TAP,
                    TAIL_APPEND,
                    LISTEN_ONLY,
                    1 << KEY_DOWN,
                    on_key,
                    info,
                )
            };
            let source = match port.is_null() {
                true => std::ptr::null(),
                false => unsafe { CFMachPortCreateRunLoopSource(std::ptr::null(), port, 0) },
            };
            let _ = tx.send(!source.is_null());
            if !source.is_null() {
                unsafe { CFRunLoopAddSource(CFRunLoopGetCurrent(), source, kCFRunLoopDefaultMode) };
                while !stop.load(Ordering::SeqCst) {
                    unsafe { CFRunLoopRunInMode(kCFRunLoopDefaultMode, 0.02, false) };
                }
                unsafe { CFRunLoopRunInMode(kCFRunLoopDefaultMode, 0.0, false) };
            }
            unsafe {
                if !port.is_null() {
                    CFMachPortInvalidate(port);
                    CFRelease(port);
                }
                if !source.is_null() {
                    CFRelease(source);
                }
                drop(Arc::from_raw(info as *const AtomicUsize));
            }
        });
        match rx.recv() {
            Ok(true) => Some(Watch {
                strays,
                done,
                thread,
            }),
            _ => {
                let _ = thread.join();
                None
            }
        }
    }

    pub fn stop(self) -> usize {
        self.done.store(true, Ordering::SeqCst);
        let _ = self.thread.join();
        self.strays.load(Ordering::SeqCst)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_end_waits_for_what_was_just_sent() {
        *LAST_POST.lock().unwrap() = Some(Instant::now());
        let start = Instant::now();
        let_input_arrive();
        assert!(start.elapsed() >= TRAVEL * 9 / 10);
        let again = Instant::now();
        let_input_arrive();
        assert!(again.elapsed() < TRAVEL / 2);
    }

    #[test]
    fn a_recent_event_that_is_not_ours_means_someone_is_there() {
        assert!(busy(0.1, None, QUIET));
        assert!(busy(0.1, Some(3.0), QUIET));
        assert!(!busy(0.9, None, QUIET));
        assert!(!busy(0.1, Some(0.1), QUIET));
        assert!(!busy(0.12, Some(0.1), QUIET));
        assert!(busy(0.1, Some(0.5), QUIET));
    }

    #[test]
    fn waiting_ends_when_the_person_stops() {
        let mut left = 5;
        let mut paused = Duration::ZERO;
        let out = wait_quiet_with(
            || {
                left -= 1;
                left > 0
            },
            |d| paused += d,
            PATIENCE,
            Input::Keyboard,
        );
        assert_eq!(out, Ok(()));
        assert!(paused > Duration::ZERO && paused < PATIENCE);
    }

    #[test]
    fn waiting_gives_up_and_says_why() {
        let mut paused = Duration::ZERO;
        let out = wait_quiet_with(|| true, |d| paused += d, PATIENCE, Input::Keyboard);
        let e = out.unwrap_err();
        assert!(e.contains("the person is using the keyboard"), "{e}");
        assert!(e.contains("try again"), "{e}");
        assert!(paused >= PATIENCE && paused < PATIENCE + Duration::from_secs(1));
        let e = wait_quiet_with(|| true, |_| {}, PATIENCE, Input::Any).unwrap_err();
        assert!(e.contains("keyboard or mouse"), "{e}");
    }

    #[test]
    fn patience_never_outlasts_the_call() {
        let now = Instant::now();
        assert_eq!(patience(PATIENCE, now + Duration::from_secs(60)), PATIENCE);
        assert!(patience(PATIENCE, now + Duration::from_secs(2)) <= Duration::from_secs(2));
        assert_eq!(patience(PATIENCE, now), Duration::ZERO);
    }

    #[test]
    fn no_wait_when_nobody_is_there() {
        let mut paused = Duration::ZERO;
        assert_eq!(
            wait_quiet_with(|| false, |d| paused += d, PATIENCE, Input::Any),
            Ok(())
        );
        assert_eq!(paused, Duration::ZERO);
    }

    #[test]
    fn only_untagged_key_downs_are_strays() {
        assert!(stray_key(10, 0));
        assert!(!stray_key(10, TAG));
        assert!(!stray_key(11, 0));
        assert!(!stray_key(5, 0));
    }
}
