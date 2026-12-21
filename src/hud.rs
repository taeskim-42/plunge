use crate::ffi::*;
use crate::human::{self, KEY_DOWN};
use block2::RcBlock;
use objc2::encode::{Encode, Encoding};
use objc2::msg_send;
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, Bool};
use serde_json::{Value, json};
use std::cell::RefCell;
use std::ffi::{CString, c_void};
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

#[link(name = "AppKit", kind = "framework")]
unsafe extern "C" {}

#[link(name = "QuartzCore", kind = "framework")]
unsafe extern "C" {}

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGPathCreateMutable() -> *mut c_void;
    fn CGPathMoveToPoint(path: *mut c_void, m: *const c_void, x: f64, y: f64);
    fn CGPathAddLineToPoint(path: *mut c_void, m: *const c_void, x: f64, y: f64);
    fn CGPathCloseSubpath(path: *mut c_void);
    fn CGColorCreateSRGB(r: f64, g: f64, b: f64, a: f64) -> *mut c_void;
}

unsafe extern "C" {
    static _dispatch_main_q: c_void;
    fn dispatch_async_f(
        queue: *const c_void,
        context: *mut c_void,
        work: extern "C" fn(*mut c_void),
    );
}

const ESCAPE: i64 = 53;
const TWICE: Duration = Duration::from_millis(600);
const HUMAN_EVERY: Duration = Duration::from_millis(250);
const CONFIRM_WAIT: Duration = Duration::from_secs(90);
const QUIET_FOR: Duration = Duration::from_millis(1500);
const TAKEOVER_PATIENCE: Duration = Duration::from_secs(10);
const SOURCE_STATE_FIELD: u32 = 45;
const USER_DATA_FIELD: u32 = 42;
const HID_STATE: i64 = 1;

#[repr(C)]
#[derive(Clone, Copy)]
struct Point {
    x: f64,
    y: f64,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Size {
    w: f64,
    h: f64,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Rect {
    origin: Point,
    size: Size,
}

unsafe impl Encode for Point {
    const ENCODING: Encoding = Encoding::Struct("CGPoint", &[f64::ENCODING, f64::ENCODING]);
}

unsafe impl Encode for Size {
    const ENCODING: Encoding = Encoding::Struct("CGSize", &[f64::ENCODING, f64::ENCODING]);
}

unsafe impl Encode for Rect {
    const ENCODING: Encoding = Encoding::Struct("CGRect", &[Point::ENCODING, Size::ENCODING]);
}

#[repr(transparent)]
#[derive(Clone, Copy)]
struct PathRef(*mut c_void);

unsafe impl Encode for PathRef {
    const ENCODING: Encoding = Encoding::Pointer(&Encoding::Struct("CGPath", &[]));
}

#[repr(transparent)]
#[derive(Clone, Copy)]
struct ColorRef(*mut c_void);

unsafe impl Encode for ColorRef {
    const ENCODING: Encoding = Encoding::Pointer(&Encoding::Struct("CGColor", &[]));
}

fn rect(x: f64, y: f64, w: f64, h: f64) -> Rect {
    Rect {
        origin: Point { x, y },
        size: Size { w, h },
    }
}

fn class(name: &str) -> &'static AnyClass {
    let name = CString::new(name).unwrap_or_default();
    AnyClass::get(&name).unwrap_or_else(|| panic!("AppKit class missing"))
}

fn ns_string(text: &str) -> Retained<AnyObject> {
    let c = CString::new(text.replace('\0', " ")).unwrap_or_default();
    unsafe { msg_send![class("NSString"), stringWithUTF8String: c.as_ptr()] }
}

fn color(r: f64, g: f64, b: f64, a: f64) -> Retained<AnyObject> {
    unsafe { msg_send![class("NSColor"), colorWithSRGBRed: r, green: g, blue: b, alpha: a] }
}

fn cg_color(r: f64, g: f64, b: f64, a: f64) -> ColorRef {
    ColorRef(unsafe { CGColorCreateSRGB(r, g, b, a) })
}

pub fn ax_to_screen(primary_height: f64, x: f64, y: f64, h: f64) -> (f64, f64) {
    (x, primary_height - y - h)
}

pub fn is_double_escape(last: Option<Instant>, now: Instant) -> bool {
    last.is_some_and(|t| now.duration_since(t) <= TWICE)
}

pub fn from_person(source_state: i64, user_data: i64) -> bool {
    source_state == HID_STATE && user_data != human::TAG
}

struct Overlay {
    cursor: Retained<AnyObject>,
    label: Retained<AnyObject>,
    border: Retained<AnyObject>,
    primary_height: f64,
}

thread_local! {
    static OVERLAY: RefCell<Option<Overlay>> = const { RefCell::new(None) };
}

static OUT: Mutex<()> = Mutex::new(());
static LAST_ESCAPE: Mutex<Option<Instant>> = Mutex::new(None);
static LAST_HUMAN: Mutex<Option<Instant>> = Mutex::new(None);

fn say(v: Value) {
    let _g = OUT.lock();
    let mut out = std::io::stdout().lock();
    let _ = writeln!(out, "{v}");
    let _ = out.flush();
}

fn sharing() -> usize {
    match std::env::var("PLUNGE_HUD_CAPTURE").as_deref() {
        Ok("1") => 1,
        _ => 0,
    }
}

unsafe fn plain_window(frame: Rect) -> Retained<AnyObject> {
    unsafe {
        let w: objc2::rc::Allocated<AnyObject> = msg_send![class("NSWindow"), alloc];
        let w: Retained<AnyObject> = msg_send![w, initWithContentRect: frame, styleMask: 0usize, backing: 2usize, defer: Bool::NO];
        let _: () = msg_send![&*w, setReleasedWhenClosed: Bool::NO];
        let _: () = msg_send![&*w, setOpaque: Bool::NO];
        let clear: Retained<AnyObject> = msg_send![class("NSColor"), clearColor];
        let _: () = msg_send![&*w, setBackgroundColor: &*clear];
        let _: () = msg_send![&*w, setIgnoresMouseEvents: Bool::YES];
        let _: () = msg_send![&*w, setHasShadow: Bool::NO];
        let _: () = msg_send![&*w, setLevel: 1000isize];
        let _: () = msg_send![&*w, setCollectionBehavior: (1usize | 16 | 64 | 256)];
        let _: () = msg_send![&*w, setSharingType: sharing()];
        let view: *mut AnyObject = msg_send![&*w, contentView];
        let _: () = msg_send![view, setWantsLayer: Bool::YES];
        w
    }
}

unsafe fn build() -> Overlay {
    unsafe {
        let screens: *mut AnyObject = msg_send![class("NSScreen"), screens];
        let first: *mut AnyObject = msg_send![screens, firstObject];
        let frame: Rect = msg_send![first, frame];
        let cursor = plain_window(rect(0.0, 0.0, 320.0, 40.0));
        let view: *mut AnyObject = msg_send![&*cursor, contentView];
        let layer: *mut AnyObject = msg_send![view, layer];
        let shape: Retained<AnyObject> = msg_send![class("CAShapeLayer"), layer];
        let path = CGPathCreateMutable();
        for (i, (x, y)) in [
            (2.0, 38.0),
            (2.0, 16.0),
            (8.0, 21.0),
            (12.0, 12.0),
            (16.0, 14.0),
            (12.0, 23.0),
            (19.0, 23.0),
        ]
        .iter()
        .enumerate()
        {
            match i {
                0 => CGPathMoveToPoint(path, std::ptr::null(), *x, *y),
                _ => CGPathAddLineToPoint(path, std::ptr::null(), *x, *y),
            }
        }
        CGPathCloseSubpath(path);
        let _: () = msg_send![&*shape, setPath: PathRef(path)];
        let _: () = msg_send![&*shape, setFillColor: cg_color(0.49, 0.36, 1.0, 1.0)];
        let _: () = msg_send![&*shape, setStrokeColor: cg_color(1.0, 1.0, 1.0, 1.0)];
        let _: () = msg_send![&*shape, setLineWidth: 1.5f64];
        let _: () = msg_send![layer, addSublayer: &*shape];
        let label: Retained<AnyObject> =
            msg_send![class("NSTextField"), labelWithString: &*ns_string("")];
        let _: () = msg_send![&*label, setFrame: rect(24.0, 2.0, 290.0, 18.0)];
        let _: () = msg_send![&*label, setDrawsBackground: Bool::YES];
        let _: () = msg_send![&*label, setBackgroundColor: &*color(0.49, 0.36, 1.0, 0.92)];
        let _: () = msg_send![&*label, setTextColor: &*color(1.0, 1.0, 1.0, 1.0)];
        let font: Retained<AnyObject> = msg_send![class("NSFont"), boldSystemFontOfSize: 12.0f64];
        let _: () = msg_send![&*label, setFont: &*font];
        let _: () = msg_send![view, addSubview: &*label];
        let border = plain_window(rect(0.0, 0.0, 100.0, 100.0));
        let bview: *mut AnyObject = msg_send![&*border, contentView];
        let blayer: *mut AnyObject = msg_send![bview, layer];
        let _: () = msg_send![blayer, setBorderWidth: 3.0f64];
        let _: () = msg_send![blayer, setCornerRadius: 10.0f64];
        let _: () = msg_send![blayer, setBorderColor: cg_color(0.49, 0.36, 1.0, 0.85)];
        Overlay {
            cursor,
            label,
            border,
            primary_height: frame.size.h,
        }
    }
}

fn on_main(command: Value) {
    let boxed = Box::into_raw(Box::new(command)) as *mut c_void;
    unsafe { dispatch_async_f(&raw const _dispatch_main_q, boxed, run_on_main) };
}

extern "C" fn run_on_main(ctx: *mut c_void) {
    let command = unsafe { Box::from_raw(ctx as *mut Value) };
    OVERLAY.with(|o| {
        let mut o = o.borrow_mut();
        let overlay = o.get_or_insert_with(|| unsafe { build() });
        unsafe { handle(overlay, &command) };
    });
}

unsafe fn handle(o: &Overlay, c: &Value) {
    let num = |k: &str| c.get(k).and_then(Value::as_f64);
    unsafe {
        match c.get("op").and_then(Value::as_str).unwrap_or("") {
            "point" => {
                let (Some(x), Some(y)) = (num("x"), num("y")) else {
                    return;
                };
                let text = c.get("label").and_then(Value::as_str).unwrap_or("");
                let _: () = msg_send![&*o.label, setStringValue: &*ns_string(&format!(" {text} "))];
                let _: () = msg_send![&*o.label, sizeToFit];
                let (sx, sy) = ax_to_screen(o.primary_height, x - 2.0, y - 2.0, 40.0);
                let visible: Bool = msg_send![&*o.cursor, isVisible];
                let _: () = msg_send![&*o.cursor, setFrame: rect(sx, sy, 320.0, 40.0), display: Bool::YES, animate: visible];
                let _: () = msg_send![&*o.cursor, orderFrontRegardless];
            }
            "frame" => match (num("x"), num("y"), num("w"), num("h")) {
                (Some(x), Some(y), Some(w), Some(h)) => {
                    let (sx, sy) = ax_to_screen(o.primary_height, x - 4.0, y - 4.0, h + 8.0);
                    let _: () = msg_send![&*o.border, setFrame: rect(sx, sy, w + 8.0, h + 8.0), display: Bool::YES];
                    let _: () = msg_send![&*o.border, orderFrontRegardless];
                }
                _ => {
                    let _: () = msg_send![&*o.border, orderOut: std::ptr::null::<AnyObject>()];
                }
            },
            "hide" => {
                let _: () = msg_send![&*o.cursor, orderOut: std::ptr::null::<AnyObject>()];
                let _: () = msg_send![&*o.border, orderOut: std::ptr::null::<AnyObject>()];
            }
            "confirm" => {
                let id = c.get("id").and_then(Value::as_u64).unwrap_or(0);
                let text = c.get("text").and_then(Value::as_str).unwrap_or("");
                let (ok, person) = ask(text);
                say(json!({"confirm": id, "ok": ok, "person": person}));
            }
            "abort" => {
                let app: *mut AnyObject = msg_send![class("NSApplication"), sharedApplication];
                let _: () = msg_send![app, abortModal];
            }
            _ => {}
        }
    }
}

unsafe fn ask(text: &str) -> (bool, bool) {
    unsafe {
        let app: *mut AnyObject = msg_send![class("NSApplication"), sharedApplication];
        let alert: Retained<AnyObject> = msg_send![class("NSAlert"), new];
        let _: () =
            msg_send![&*alert, setMessageText: &*ns_string("plunge wants to do a risky step")];
        let _: () = msg_send![&*alert, setInformativeText: &*ns_string(text)];
        let _: *mut AnyObject = msg_send![&*alert, addButtonWithTitle: &*ns_string("Deny")];
        let _: *mut AnyObject = msg_send![&*alert, addButtonWithTitle: &*ns_string("Allow")];
        let window: *mut AnyObject = msg_send![&*alert, window];
        let _: () = msg_send![window, setLevel: 1001isize];
        let _: () = msg_send![window, setSharingType: 0usize];
        let _: () = msg_send![app, activateIgnoringOtherApps: Bool::YES];
        let answer: isize = msg_send![&*alert, runModal];
        let event: *mut AnyObject = msg_send![app, currentEvent];
        let person = match event.is_null() {
            true => false,
            false => {
                let cg: CGEventRef = msg_send![event, CGEvent];
                !cg.is_null()
                    && from_person(
                        CGEventGetIntegerValueField(cg, SOURCE_STATE_FIELD),
                        CGEventGetIntegerValueField(cg, USER_DATA_FIELD),
                    )
            }
        };
        (answer == 1001 && person, person)
    }
}

fn on_event(event: *mut AnyObject) {
    if event.is_null() {
        return;
    }
    let (cg, kind, key): (CGEventRef, usize, u16) = unsafe {
        let cg: CGEventRef = msg_send![event, CGEvent];
        let kind: usize = msg_send![event, type];
        let key: u16 = match kind {
            10 => msg_send![event, keyCode],
            _ => 0,
        };
        (cg, kind, key)
    };
    if cg.is_null() {
        return;
    }
    let (state, data) = unsafe {
        (
            CGEventGetIntegerValueField(cg, SOURCE_STATE_FIELD),
            CGEventGetIntegerValueField(cg, USER_DATA_FIELD),
        )
    };
    if !from_person(state, data) {
        return;
    }
    let now = Instant::now();
    if kind == KEY_DOWN as usize && i64::from(key) == ESCAPE {
        let mut last = LAST_ESCAPE.lock().unwrap_or_else(|e| e.into_inner());
        if is_double_escape(*last, now) {
            *last = None;
            say(json!({"stop": true}));
        } else {
            *last = Some(now);
        }
    }
    let mut last = LAST_HUMAN.lock().unwrap_or_else(|e| e.into_inner());
    if last.is_none_or(|t| now.duration_since(t) >= HUMAN_EVERY) {
        *last = Some(now);
        say(json!({"human": true}));
    }
}

pub fn serve() -> Result<(), String> {
    unsafe {
        let app: *mut AnyObject = msg_send![class("NSApplication"), sharedApplication];
        let _: Bool = msg_send![app, setActivationPolicy: 1isize];
        let mask: u64 = (1 << KEY_DOWN) | (1 << 1) | (1 << 3) | (1 << 5) | (1 << 6) | (1 << 22);
        let handler = RcBlock::new(|event: *mut AnyObject| on_event(event));
        let monitor: *mut AnyObject = msg_send![class("NSEvent"), addGlobalMonitorForEventsMatchingMask: mask, handler: &*handler];
        std::mem::forget(handler);
        std::thread::spawn(|| {
            for line in std::io::stdin().lock().lines() {
                match line
                    .ok()
                    .and_then(|l| serde_json::from_str::<Value>(&l).ok())
                {
                    Some(v) => on_main(v),
                    None => continue,
                }
            }
            std::process::exit(0);
        });
        say(json!({"ready": true, "watching": !monitor.is_null()}));
        let _: () = msg_send![app, run];
    }
    Ok(())
}

pub struct Hud {
    input: Mutex<ChildStdin>,
    _child: Mutex<Child>,
    answers: Mutex<Receiver<(u64, bool)>>,
    last_human_ms: Arc<AtomicU64>,
    stop: Arc<AtomicBool>,
    ready: Arc<AtomicBool>,
    asks: AtomicU64,
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

impl Hud {
    fn start() -> Option<Hud> {
        if std::env::var("PLUNGE_HUD").is_ok_and(|v| v == "off") || crate::ax::screen_locked() {
            return None;
        }
        let exe = std::env::current_exe().ok()?;
        let mut child = Command::new(exe)
            .arg("hud")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .ok()?;
        let input = child.stdin.take()?;
        let output = child.stdout.take()?;
        let (tx, rx) = channel::<(u64, bool)>();
        let ready = Arc::new(AtomicBool::new(false));
        let last_human_ms = Arc::new(AtomicU64::new(0));
        let stop = Arc::new(AtomicBool::new(false));
        let (human, halt, up) = (last_human_ms.clone(), stop.clone(), ready.clone());
        std::thread::spawn(move || {
            for line in BufReader::new(output).lines().map_while(Result::ok) {
                let Ok(v) = serde_json::from_str::<Value>(&line) else {
                    continue;
                };
                if v.get("ready").is_some() {
                    up.store(true, Ordering::SeqCst);
                }
                if v.get("human").is_some() {
                    human.store(now_ms(), Ordering::SeqCst);
                }
                if v.get("stop").is_some() {
                    halt.store(true, Ordering::SeqCst);
                }
                if let Some(id) = v.get("confirm").and_then(Value::as_u64) {
                    let ok = v.get("ok").and_then(Value::as_bool).unwrap_or(false);
                    let _ = tx.send((id, ok));
                }
            }
        });
        Some(Hud {
            input: Mutex::new(input),
            _child: Mutex::new(child),
            answers: Mutex::new(rx),
            last_human_ms,
            stop,
            ready,
            asks: AtomicU64::new(0),
        })
    }

    fn send(&self, v: Value) {
        if let Ok(mut i) = self.input.lock() {
            let _ = writeln!(i, "{v}");
            let _ = i.flush();
        }
    }
}

static HUD: OnceLock<Option<Hud>> = OnceLock::new();

fn hud() -> Option<&'static Hud> {
    HUD.get_or_init(Hud::start).as_ref()
}

pub fn point(at: (f64, f64), label: &str) {
    if let Some(h) = hud() {
        h.send(
            json!({"op": "point", "x": at.0, "y": at.1, "label": crate::guard::clean(label, 60)}),
        );
    }
}

pub fn frame(r: Option<(f64, f64, f64, f64)>) {
    if let Some(h) = hud() {
        match r {
            Some((x, y, w, h2)) => h.send(json!({"op": "frame", "x": x, "y": y, "w": w, "h": h2})),
            None => h.send(json!({"op": "frame"})),
        }
    }
}

pub fn hide() {
    if let Some(h) = HUD.get().and_then(Option::as_ref) {
        h.send(json!({"op": "hide"}));
    }
}

pub fn begin() {
    if let Some(h) = HUD.get().and_then(Option::as_ref) {
        h.stop.store(false, Ordering::SeqCst);
    }
}

pub fn stopped() -> bool {
    HUD.get()
        .and_then(Option::as_ref)
        .is_some_and(|h| h.stop.load(Ordering::SeqCst))
}

fn human_age() -> Option<Duration> {
    let h = HUD.get().and_then(Option::as_ref)?;
    let at = h.last_human_ms.load(Ordering::SeqCst);
    (at > 0).then(|| Duration::from_millis(now_ms().saturating_sub(at)))
}

pub fn wait_for_person(in_their_app: impl Fn() -> bool) -> Result<(), String> {
    let start = Instant::now();
    while human_age().is_some_and(|a| a < QUIET_FOR) && in_their_app() {
        if stopped() {
            return Err("stopped: the person pressed Escape twice".into());
        }
        if start.elapsed() > TAKEOVER_PATIENCE {
            return Err("the person is using this app, so plunge stepped back and stopped here; call act again when they are done".into());
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    Ok(())
}

pub fn confirm(text: &str) -> Result<bool, String> {
    let h = hud().ok_or("no screen to ask on (the HUD could not start)")?;
    let start = Instant::now();
    while !h.ready.load(Ordering::SeqCst) {
        if start.elapsed() > Duration::from_secs(5) {
            return Err("the HUD did not come up to ask the person".into());
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    let id = h.asks.fetch_add(1, Ordering::SeqCst) + 1;
    h.send(json!({"op": "confirm", "id": id, "text": text}));
    let rx = h.answers.lock().map_err(|_| "the HUD broke")?;
    let start = Instant::now();
    while start.elapsed() < CONFIRM_WAIT {
        match rx.recv_timeout(Duration::from_millis(200)) {
            Ok((got, ok)) if got == id => return Ok(ok),
            Ok(_) => continue,
            Err(_) if stopped() => break,
            Err(_) => continue,
        }
    }
    h.send(json!({"op": "abort"}));
    Ok(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn screen_and_accessibility_coordinates_meet() {
        assert_eq!(ax_to_screen(1080.0, 100.0, 0.0, 40.0), (100.0, 1040.0));
        assert_eq!(ax_to_screen(1080.0, 10.0, 1040.0, 40.0), (10.0, 0.0));
    }

    #[test]
    fn escape_twice_in_a_moment_stops_but_slowly_does_not() {
        let t = Instant::now();
        assert!(!is_double_escape(None, t));
        assert!(is_double_escape(Some(t), t + Duration::from_millis(300)));
        assert!(!is_double_escape(Some(t), t + Duration::from_millis(900)));
    }

    #[test]
    fn only_hardware_input_counts_as_the_person() {
        assert!(from_person(HID_STATE, 0));
        assert!(!from_person(HID_STATE, human::TAG));
        assert!(!from_person(0, 0));
        assert!(!from_person(-1, 0));
    }
}
