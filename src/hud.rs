use crate::ffi::*;
use crate::grant;
use crate::human::{self, KEY_DOWN};
use crate::main_thread;
use crate::say;
use crate::sight;
use crate::sys;
use crate::tab;
use crate::turns::alone;
use block2::RcBlock;
use objc2::encode::{Encode, Encoding};
use objc2::msg_send;
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, Bool, Sel};
use serde_json::{Value, json};
use std::cell::{Cell, OnceCell, RefCell};
use std::ffi::{CString, c_void};
use std::fs::File;
use std::io::{BufRead, BufReader, PipeWriter, Read, Write, pipe};
use std::os::fd::AsRawFd;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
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
    fn dispatch_time(from: u64, nanoseconds: i64) -> u64;
    fn dispatch_after_f(
        when: u64,
        queue: *const c_void,
        context: *mut c_void,
        work: extern "C" fn(*mut c_void),
    );
    fn dispatch_async_f(
        queue: *const c_void,
        context: *mut c_void,
        work: extern "C" fn(*mut c_void),
    );
}

mod band;
mod esc;
mod gate;
pub use gate::KeyIsDown;
mod marks;
mod talk;

const ESCAPE: i64 = 53;
const TWICE: Duration = Duration::from_millis(600);
const HUMAN_EVERY: Duration = Duration::from_millis(250);
pub const CONFIRM_WAIT: Duration = Duration::from_secs(90);
const ICON: &[u8] = include_bytes!("../assets/plunge-icon-128.png");
const QUIET_FOR: Duration = Duration::from_millis(1500);
const TAKEOVER_PATIENCE: Duration = Duration::from_secs(10);
const START_WAIT: Duration = Duration::from_secs(5);
const DIALOG_TICK: f64 = 0.1;
const ALLOW_AFTER: Duration = Duration::from_secs(1);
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
struct EventRef(CGEventRef);

unsafe impl Encode for EventRef {
    const ENCODING: Encoding = Encoding::Pointer(&Encoding::Struct("__CGEvent", &[]));
}

fn event_beneath(event: *mut AnyObject) -> CGEventRef {
    let beneath: EventRef = unsafe { msg_send![event, CGEvent] };
    beneath.0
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

const fn rect(x: f64, y: f64, w: f64, h: f64) -> Rect {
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

const TRANSIENT: usize = 1 << 3;
const IGNORES_CYCLE: usize = 1 << 6;
const BESIDE_A_FULL_SCREEN_WINDOW: usize = 1 << 8;
const STOP_INSET: f64 = 3.0;
const STAYS_WITH_ITS_WINDOW: usize = TRANSIENT | IGNORES_CYCLE | BESIDE_A_FULL_SCREEN_WINDOW;
const ABOVE: isize = 1;
const SIGN_LEVEL: isize = 1000;
pub const STOP_LEVEL: isize = SIGN_LEVEL + 1;
const QUESTION_LEVEL: isize = STOP_LEVEL + 1;
const AT_WORK: u64 = 0x00ff_ffff & !(1 << 20);
const SIGN_HIGH: f64 = 26.0;
const NOWHERE: Rect = rect(0.0, 0.0, 1.0, 1.0);
const SIGN_WIDEST: f64 = 420.0;
const SIGN_STAYS: Duration = Duration::from_secs(25);
const SHORTEST_TEXT: f64 = 60.0;
const ANSWERS_WITHIN: Duration = Duration::from_secs(3);
const STANDS_STILL_AFTER: Duration = Duration::from_secs(2);
const PUTS_BACK_WITHIN: Duration = Duration::from_secs(1);
const IS_ASKED_EVERY: Duration = Duration::from_millis(500);
const MEANT_FOR_ANOTHER_APP: Duration = Duration::from_millis(500);
const PURPLE: (f64, f64, f64) = (0.49, 0.36, 1.0);
const WHITE: (f64, f64, f64) = (1.0, 1.0, 1.0);

#[derive(Clone, Copy, Debug)]
pub struct Spot {
    pub window: u32,
    pub at: (f64, f64),
    pub size: (f64, f64),
}

struct Overlay {
    cursor: Retained<AnyObject>,
    label: Retained<AnyObject>,
    border: Retained<AnyObject>,
    primary_height: f64,
}

thread_local! {
    static SIGN_CAME: Cell<Option<Instant>> = const { Cell::new(None) };
    static OVERLAY: RefCell<Option<Overlay>> = const { RefCell::new(None) };
    static LAST_POINT: Cell<Option<(f64, f64)>> = const { Cell::new(None) };
    static SIGN: OnceCell<Plate> = const { OnceCell::new() };
}

static STOPPED_AT: Mutex<Option<Instant>> = Mutex::new(None);
static STOPS: AtomicU64 = AtomicU64::new(0);
static LAST_HUMAN_MS: AtomicU64 = AtomicU64::new(0);
static UNHEARD: AtomicBool = AtomicBool::new(false);
const STOPPED_BY_VOICE: &str = "stopped: the person stopped you. Do nothing more, with plunge or with any other tool; your next call is hear, which waits for what they say next";
const STOP_HOLDS: Duration = Duration::from_secs(30);
static LAST_ESCAPE: Mutex<Option<Instant>> = Mutex::new(None);
static LAST_HUMAN: Mutex<Option<Instant>> = Mutex::new(None);
static ABORTED: AtomicU64 = AtomicU64::new(0);
static SIGNS: AtomicU64 = AtomicU64::new(0);
static WORKING_IN: Mutex<String> = Mutex::new(String::new());
static ANSWERED_AT: Mutex<Option<Instant>> = Mutex::new(None);

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Answer {
    Allowed,
    GoOn,
    Denied,
    Silent,
}

impl Answer {
    fn of(word: &str) -> Answer {
        match word {
            "allow" => Answer::Allowed,
            "go on" => Answer::GoOn,
            _ => Answer::Denied,
        }
    }

    fn word(self) -> &'static str {
        match self {
            Answer::Allowed => "allow",
            Answer::GoOn => "go on",
            Answer::Denied | Answer::Silent => "deny",
        }
    }
}

static ANSWERS_GO_TO: OnceLock<Mutex<Box<dyn Write + Send>>> = OnceLock::new();

fn say(v: Value) {
    if let Some(mut out) = ANSWERS_GO_TO.get().and_then(|o| o.lock().ok()) {
        let _ = writeln!(out, "{v}");
        let _ = out.flush();
    }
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
        dress(&w);
        w
    }
}

unsafe fn dress(w: &AnyObject) {
    unsafe {
        let _: () = msg_send![w, setReleasedWhenClosed: Bool::NO];
        let _: () = msg_send![w, setOpaque: Bool::NO];
        let clear: Retained<AnyObject> = msg_send![class("NSColor"), clearColor];
        let _: () = msg_send![w, setBackgroundColor: &*clear];
        let _: () = msg_send![w, setIgnoresMouseEvents: Bool::YES];
        let _: () = msg_send![w, setHasShadow: Bool::NO];
        let _: () = msg_send![w, setCollectionBehavior: STAYS_WITH_ITS_WINDOW];
        let _: () = msg_send![w, setSharingType: sharing()];
        let view: *mut AnyObject = msg_send![w, contentView];
        let _: () = msg_send![view, setWantsLayer: Bool::YES];
    }
}

unsafe fn primary_height() -> f64 {
    unsafe {
        let screens: *mut AnyObject = msg_send![class("NSScreen"), screens];
        let first: *mut AnyObject = msg_send![screens, firstObject];
        let frame: Rect = msg_send![first, frame];
        frame.size.h
    }
}

unsafe fn build() -> Overlay {
    unsafe {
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
            primary_height: primary_height(),
        }
    }
}

fn on_main(command: Value) {
    let boxed = Box::into_raw(Box::new(command)) as *mut c_void;
    unsafe { dispatch_async_f(&raw const _dispatch_main_q, boxed, run_on_main) };
}

pub fn on_the_window_thread(job: Box<dyn FnOnce() + Send>) {
    let boxed = Box::into_raw(Box::new(job)) as *mut c_void;
    unsafe { dispatch_async_f(&raw const _dispatch_main_q, boxed, run_job) };
}

extern "C" fn run_job(ctx: *mut c_void) {
    let job = unsafe { Box::from_raw(ctx as *mut Box<dyn FnOnce() + Send>) };
    job();
}

extern "C" fn run_on_main(ctx: *mut c_void) {
    let command = unsafe { Box::from_raw(ctx as *mut Value) };
    OVERLAY.with(|o| {
        let mut o = o.borrow_mut();
        if command["op"] == "frame"
            && let Some(old) = o.take()
        {
            unsafe { take_away(&old) };
        }
        let overlay = o.get_or_insert_with(|| unsafe { build() });
        unsafe { handle(overlay, &command) };
    });
}

struct Plate {
    words: Retained<AnyObject>,
    stop: Retained<AnyObject>,
}

impl Plate {
    unsafe fn new() -> Plate {
        unsafe {
            Plate {
                words: plain_window(NOWHERE),
                stop: window_to_click(),
            }
        }
    }

    unsafe fn write(&self, text: &str, stop: &str) -> Written {
        unsafe {
            let (words, wide) = banner(text);
            let _: () = msg_send![&*self.words, setContentView: &*words];
            let (button, room) = stop_button(stop);
            let _: () = msg_send![&*self.stop, setContentView: &*button];
            Written {
                wide: wide + room.w + STOP_INSET,
                stop: room,
            }
        }
    }

    unsafe fn away(&self) {
        unsafe {
            away(&self.stop);
            away(&self.words);
        }
    }
}

#[derive(Clone, Copy)]
struct Written {
    wide: f64,
    stop: Size,
}

impl Written {
    fn stop_in(&self, plate: &Rect) -> Rect {
        rect(
            plate.origin.x + plate.size.w - self.stop.w - STOP_INSET,
            plate.origin.y + STOP_INSET,
            self.stop.w,
            self.stop.h,
        )
    }
}

unsafe fn away(w: &AnyObject) {
    unsafe {
        let _: () = msg_send![w, orderOut: std::ptr::null::<AnyObject>()];
    }
}

fn take_signs_away() {
    SIGN.with(|s| {
        if let Some(plate) = s.get() {
            unsafe { plate.away() };
        }
    });
}

unsafe fn window_to_click() -> Retained<AnyObject> {
    unsafe {
        let w: objc2::rc::Allocated<AnyObject> = msg_send![class("NSPanel"), alloc];
        let w: Retained<AnyObject> = msg_send![w, initWithContentRect: NOWHERE, styleMask: LEAVES_THE_OTHER_APP_ACTIVE, backing: 2usize, defer: Bool::NO];
        dress(&w);
        let _: () = msg_send![&*w, setHidesOnDeactivate: Bool::NO];
        let _: () = msg_send![&*w, setBecomesKeyOnlyIfNeeded: Bool::YES];
        let _: () = msg_send![&*w, setIgnoresMouseEvents: Bool::NO];
        w
    }
}

unsafe fn written(
    text: &str,
    points: f64,
    (r, g, b): (f64, f64, f64),
) -> (Retained<AnyObject>, Size) {
    unsafe {
        let field: Retained<AnyObject> =
            msg_send![class("NSTextField"), labelWithString: &*ns_string(text)];
        let font: Retained<AnyObject> = msg_send![class("NSFont"), boldSystemFontOfSize: points];
        let _: () = msg_send![&*field, setFont: &*font];
        let _: () = msg_send![&*field, setTextColor: &*color(r, g, b, 1.0)];
        let _: () = msg_send![&*field, setLineBreakMode: 4usize];
        let needs: Size = msg_send![&*field, fittingSize];
        (field, needs)
    }
}

unsafe fn rounded(frame: Rect, (r, g, b): (f64, f64, f64)) -> Retained<AnyObject> {
    unsafe {
        let view: objc2::rc::Allocated<AnyObject> = msg_send![class("NSView"), alloc];
        let view: Retained<AnyObject> = msg_send![view, initWithFrame: frame];
        let _: () = msg_send![&*view, setWantsLayer: Bool::YES];
        let layer: *mut AnyObject = msg_send![&*view, layer];
        let _: () = msg_send![layer, setCornerRadius: frame.size.h / 2.0];
        let _: () = msg_send![layer, setBackgroundColor: cg_color(r, g, b, 0.94)];
        view
    }
}

unsafe fn put(into: &AnyObject, field: &AnyObject, needs: Size, x: f64, high: f64) {
    unsafe {
        let low = ((high - needs.h) / 2.0).floor();
        let _: () = msg_send![field, setFrame: rect(x, low, needs.w, needs.h.ceil())];
        let _: () = msg_send![into, addSubview: field];
    }
}

unsafe fn banner(text: &str) -> (Retained<AnyObject>, f64) {
    unsafe {
        let (says, mut needs) = written(text, 12.0, WHITE);
        needs.w = needs.w.ceil().min(SIGN_WIDEST);
        let wide = 29.0 + needs.w + 8.0;
        let view = rounded(rect(0.0, 0.0, wide, SIGN_HIGH), PURPLE);
        if let Some(image) = icon() {
            let picture: Retained<AnyObject> =
                msg_send![class("NSImageView"), imageViewWithImage: &*image];
            let _: () = msg_send![&*picture, setFrame: rect(7.0, 4.0, 18.0, 18.0)];
            let _: () = msg_send![&*view, addSubview: &*picture];
        }
        put(&view, &says, needs, 29.0, SIGN_HIGH);
        (view, wide)
    }
}

unsafe fn stop_button(text: &str) -> (Retained<AnyObject>, Size) {
    unsafe {
        let (word, mut needs) = written(text, 11.5, PURPLE);
        needs.w = needs.w.ceil();
        let room = Size {
            w: needs.w + 18.0,
            h: SIGN_HIGH - 2.0 * STOP_INSET,
        };
        let view = rounded(rect(0.0, 0.0, room.w, room.h), WHITE);
        put(&view, &word, needs, 9.0, room.h);
        (view, room)
    }
}

unsafe fn show_sign(text: &str, stop: &str) {
    SIGN.with(|s| unsafe {
        let plate = s.get_or_init(|| Plate::new());
        let there: Bool = msg_send![&*plate.words, isVisible];
        if !there.as_bool() {
            SIGN_CAME.set(Some(Instant::now()));
        }
        let written = plate.write(text, stop);
        let screen: *mut AnyObject = msg_send![class("NSScreen"), mainScreen];
        let free: Rect = msg_send![screen, visibleFrame];
        let at = rect(
            free.origin.x + free.size.w - written.wide - 14.0,
            free.origin.y + free.size.h - SIGN_HIGH - 10.0,
            written.wide,
            SIGN_HIGH,
        );
        let both = [
            (&plate.words, SIGN_LEVEL, at),
            (&plate.stop, STOP_LEVEL, written.stop_in(&at)),
        ];
        for (w, level, at) in both {
            let _: () = msg_send![&**w, setCollectionBehavior: ON_EVERY_SPACE];
            let _: () = msg_send![&**w, setLevel: level];
            let _: () = msg_send![&**w, setFrame: at, display: Bool::YES];
            let _: () = msg_send![&**w, orderFrontRegardless];
        }
    });
}

fn is_on_the_sign(window: *const AnyObject) -> bool {
    let is_it = |stop: &Retained<AnyObject>| Retained::as_ptr(stop) == window;
    SIGN.with(|s| s.get().is_some_and(|p| is_it(&p.stop)))
}

fn is_a_stop_button(window: *const AnyObject) -> bool {
    is_on_the_sign(window)
        || marks::is_the_stop_button(window)
        || talk::stop_of_the_band_came(window).is_some()
}

fn just_came_under_the_mouse(window: *const AnyObject) -> bool {
    let just_now = |shown: Instant| shown.elapsed() < MEANT_FOR_ANOTHER_APP;
    let on_the_sign = SIGN_CAME.get().filter(|_| is_on_the_sign(window));
    let came = on_the_sign.or_else(|| talk::stop_of_the_band_came(window));
    came.is_some_and(just_now)
}

extern "C" fn sign_is_over(shown_as: *mut c_void) {
    if SIGNS.load(Ordering::SeqCst) == shown_as as u64 {
        take_signs_away();
    }
}

fn sign_ends_in(ms: i64) {
    let now = SIGNS.fetch_add(1, Ordering::SeqCst) + 1;
    unsafe {
        dispatch_after_f(
            dispatch_time(0, ms * 1_000_000),
            &raw const _dispatch_main_q,
            now as *mut c_void,
            sign_is_over,
        );
    }
}

unsafe fn take_away(o: &Overlay) {
    unsafe {
        let _: () = msg_send![&*o.cursor, orderOut: std::ptr::null::<AnyObject>()];
        let _: () = msg_send![&*o.border, orderOut: std::ptr::null::<AnyObject>()];
    }
}

unsafe fn show_just_above(w: &AnyObject, window: Option<u32>) {
    let layer = window.and_then(crate::vision::layer_on_screen);
    unsafe {
        match (window, layer) {
            (Some(target), Some(layer)) => {
                let _: () = msg_send![w, setLevel: layer as isize];
                let _: () = msg_send![w, orderWindow: ABOVE, relativeTo: target as isize];
            }
            _ => {
                let _: () = msg_send![w, orderOut: std::ptr::null::<AnyObject>()];
            }
        }
    }
}

unsafe fn handle(o: &Overlay, c: &Value) {
    let num = |k: &str| c.get(k).and_then(Value::as_f64);
    let window = c["window"].as_u64().and_then(|w| u32::try_from(w).ok());
    talk::is_worked_for();
    unsafe {
        match c.get("op").and_then(Value::as_str).unwrap_or("") {
            "hear" => talk::arm(c),
            "hear no more" => talk::disarm(c["id"].as_u64().unwrap_or(0)),
            "heard all" => talk::rest(),
            "sign" => {
                SIGNS.fetch_add(1, Ordering::SeqCst);
                marks::leaves_the_corner_to_an_announcement(c["announces"] == true);
                let word = |k: &str| c[k].as_str().unwrap_or("plunge");
                show_sign(word("text"), word("stop"));
            }
            "sign away" => {
                take_signs_away();
                marks::hold_the_tag_back(true);
                say(json!({"here": c["id"]}));
            }
            "signs back" => marks::hold_the_tag_back(false),
            "no sign" if !marks::holds_the_corner() => {
                marks::leaves_the_corner_to_an_announcement(false);
                take_signs_away();
            }
            "marks" => marks::draw_what_came(),
            "point" => {
                let (Some(x), Some(y)) = (num("x"), num("y")) else {
                    return;
                };
                let text = c.get("label").and_then(Value::as_str).unwrap_or("");
                let _: () = msg_send![&*o.label, setStringValue: &*ns_string(&format!(" {text} "))];
                let _: () = msg_send![&*o.label, sizeToFit];
                let (sx, sy) = ax_to_screen(o.primary_height, x - 2.0, y - 2.0, 40.0);
                let from = LAST_POINT.replace(Some((sx, sy)));
                if let Some((fx, fy)) = from {
                    let _: () = msg_send![&*o.cursor, setFrame: rect(fx, fy, 320.0, 40.0), display: Bool::NO];
                }
                show_just_above(&o.cursor, window);
                let glides: Bool = msg_send![&*o.cursor, isVisible];
                let _: () = msg_send![&*o.cursor, setFrame: rect(sx, sy, 320.0, 40.0), display: Bool::YES, animate: glides];
            }
            "frame" => match (num("x"), num("y"), num("w"), num("h")) {
                (Some(x), Some(y), Some(w), Some(h)) => {
                    let (sx, sy) = ax_to_screen(o.primary_height, x - 4.0, y - 4.0, h + 8.0);
                    let _: () = msg_send![&*o.border, setFrame: rect(sx, sy, w + 8.0, h + 8.0), display: Bool::YES];
                    show_just_above(&o.border, window);
                }
                _ => {
                    let _: () = msg_send![&*o.border, orderOut: std::ptr::null::<AnyObject>()];
                }
            },
            "hide" => {
                take_away(o);
                if !marks::holds_the_corner() {
                    sign_ends_in(c["stays_ms"].as_i64().unwrap_or(0));
                }
            }
            "confirm" => {
                let id = c.get("id").and_then(Value::as_u64).unwrap_or(0);
                let text = c.get("text").and_then(Value::as_str).unwrap_or("");
                let title = c.get("title").and_then(Value::as_str).unwrap_or("");
                let limit = Duration::from_millis(c["limit_ms"].as_u64().unwrap_or(0));
                take_signs_away();
                let answer = ask(id, title, text, c, limit);
                say(json!({"confirm": id, "answer": answer.word()}));
            }
            _ => {}
        }
    }
}

pub fn deny_title(name: &str, left: Duration) -> String {
    format!("{name} ({})", left.as_secs_f64().ceil() as u64)
}

unsafe fn icon() -> Option<Retained<AnyObject>> {
    unsafe {
        let data: Retained<AnyObject> = msg_send![class("NSData"), dataWithBytes: ICON.as_ptr() as *const c_void, length: ICON.len()];
        let image: objc2::rc::Allocated<AnyObject> = msg_send![class("NSImage"), alloc];
        msg_send![image, initWithData: &*data]
    }
}

const PANEL_WIDTH: f64 = 470.0;
const MARGIN: f64 = 18.0;
const TEXT_LEFT: f64 = 76.0;
const LONGEST_TEXT: f64 = 400.0;
const BUTTON: Size = Size { w: 104.0, h: 30.0 };
const BETWEEN_BUTTONS: f64 = 8.0;
const TITLED: usize = 1;
const LEAVES_THE_OTHER_APP_ACTIVE: usize = 1 << 7;
const CONTENT_UNDER_TITLE: usize = 1 << 15;
const ON_EVERY_SPACE: usize = 1 | 1 << 4 | IGNORES_CYCLE | BESIDE_A_FULL_SCREEN_WINDOW;
const MOUSE_DOWN: usize = 1;
const MOUSE_UP: usize = 2;
const RIGHT_MOUSE_DOWN: usize = 3;
const FLAGS_CHANGED: usize = 12;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Button {
    Allow,
    GoOn,
    Deny,
}

fn holds(r: &Rect, p: Point) -> bool {
    let (dx, dy) = (p.x - r.origin.x, p.y - r.origin.y);
    dx >= 0.0 && dx < r.size.w && dy >= 0.0 && dy < r.size.h
}

#[derive(Default)]
struct Clicks {
    down_on: Option<Button>,
}

impl Clicks {
    fn answer(
        &mut self,
        kind: usize,
        on: Option<Button>,
        person: bool,
        may_allow: bool,
    ) -> Option<Button> {
        let counts = person && (may_allow || on == Some(Button::Deny));
        let on = on.filter(|_| counts);
        match kind {
            MOUSE_DOWN => {
                self.down_on = on;
                None
            }
            _ => self.down_on.take().filter(|b| Some(*b) == on),
        }
    }
}

struct Question {
    panel: Retained<AnyObject>,
    deny: String,
    buttons: Vec<(Button, Retained<AnyObject>, Rect)>,
    scrolls_at: Option<Rect>,
}

impl Question {
    unsafe fn draw_as_held(&self, held: Option<Button>) {
        for (which, view, _) in &self.buttons {
            unsafe {
                let _: () = msg_send![&**view, highlight: Bool::new(held == Some(*which))];
            }
        }
    }
}

unsafe fn label(text: &str, size: f64, bold: bool, width: f64) -> (Retained<AnyObject>, f64) {
    unsafe {
        let field: Retained<AnyObject> =
            msg_send![class("NSTextField"), wrappingLabelWithString: &*ns_string(text)];
        let font: Retained<AnyObject> = match bold {
            true => msg_send![class("NSFont"), boldSystemFontOfSize: size],
            false => msg_send![class("NSFont"), systemFontOfSize: size],
        };
        let _: () = msg_send![&*field, setFont: &*font];
        let _: () = msg_send![&*field, setSelectable: Bool::NO];
        let cell: *mut AnyObject = msg_send![&*field, cell];
        let fits: Size = msg_send![cell, cellSizeForBounds: rect(0.0, 0.0, width, 100_000.0)];
        (field, fits.h.ceil())
    }
}

unsafe fn button(title: &str, at: Rect) -> Retained<AnyObject> {
    unsafe {
        let b: Retained<AnyObject> = msg_send![class("NSButton"), buttonWithTitle: &*ns_string(title), target: std::ptr::null::<AnyObject>(), action: None::<Sel>];
        let _: () = msg_send![&*b, setFrame: at];
        b
    }
}

fn names_of(c: &Value) -> Vec<(Button, String)> {
    let name = |k: &str, else_: &str| c[k].as_str().unwrap_or(else_).to_string();
    let two = [
        (Button::Deny, name("deny", "Deny")),
        (Button::Allow, name("once", "Allow")),
    ];
    let third = c["go_on"].as_str().map(|n| (Button::GoOn, n.to_string()));
    two.into_iter().chain(third).collect()
}

unsafe fn put_question(title: &str, text: &str, c: &Value, limit: Duration) -> Question {
    unsafe {
        let width = PANEL_WIDTH - TEXT_LEFT - MARGIN;
        let (heading, heading_high) = label(title, 13.0, true, width);
        let (body, body_high) = label(text, 12.0, false, width);
        let small = c["means"]
            .as_str()
            .map(|what| label(what, 11.0, false, PANEL_WIDTH - 2.0 * MARGIN));
        let small_high = small.as_ref().map_or(0.0, |(_, h)| h + 10.0);
        let around = MARGIN * 3.0 + BUTTON.h + small_high + 8.0 + heading_high + 6.0;
        let screen: *mut AnyObject = msg_send![class("NSScreen"), mainScreen];
        let free: Rect = msg_send![screen, visibleFrame];
        let room = free.size.h - around - SIGN_HIGH - 30.0;
        let longest = LONGEST_TEXT.min(room).max(SHORTEST_TEXT);
        let scrolls = body_high > longest;
        let shown = body_high.min(longest);
        let high = around + shown;
        let frame = rect(
            free.origin.x + free.size.w - PANEL_WIDTH - 14.0,
            free.origin.y + free.size.h - high - SIGN_HIGH - 20.0,
            PANEL_WIDTH,
            high,
        );
        let panel: objc2::rc::Allocated<AnyObject> = msg_send![class("NSPanel"), alloc];
        let style = TITLED | LEAVES_THE_OTHER_APP_ACTIVE | CONTENT_UNDER_TITLE;
        let panel: Retained<AnyObject> = msg_send![panel, initWithContentRect: frame, styleMask: style, backing: 2usize, defer: Bool::NO];
        let _: () = msg_send![&*panel, setReleasedWhenClosed: Bool::NO];
        let _: () = msg_send![&*panel, setTitle: &*ns_string("plunge")];
        let _: () = msg_send![&*panel, setTitleVisibility: 1isize];
        let _: () = msg_send![&*panel, setTitlebarAppearsTransparent: Bool::YES];
        let _: () = msg_send![&*panel, setHidesOnDeactivate: Bool::NO];
        let _: () = msg_send![&*panel, setBecomesKeyOnlyIfNeeded: Bool::YES];
        let _: () = msg_send![&*panel, setCollectionBehavior: ON_EVERY_SPACE];
        let _: () = msg_send![&*panel, setLevel: QUESTION_LEVEL];
        let _: () = msg_send![&*panel, setSharingType: sharing()];
        let _: () = msg_send![&*panel, setAccessibilitySubrole: &*ns_string("AXDialog")];
        let view: *mut AnyObject = msg_send![&*panel, contentView];
        if let Some(image) = icon() {
            let picture: Retained<AnyObject> =
                msg_send![class("NSImageView"), imageViewWithImage: &*image];
            let _: () =
                msg_send![&*picture, setFrame: rect(MARGIN, high - MARGIN - 46.0, 44.0, 44.0)];
            let _: () = msg_send![view, addSubview: &*picture];
        }
        let heading_low = high - MARGIN - heading_high;
        let _: () =
            msg_send![&*heading, setFrame: rect(TEXT_LEFT, heading_low, width, heading_high)];
        let _: () = msg_send![view, addSubview: &*heading];
        let body_at = rect(TEXT_LEFT, heading_low - 8.0 - shown, width, shown);
        if scrolls {
            let scroll: objc2::rc::Allocated<AnyObject> = msg_send![class("NSScrollView"), alloc];
            let scroll: Retained<AnyObject> = msg_send![scroll, initWithFrame: body_at];
            let _: () = msg_send![&*scroll, setDrawsBackground: Bool::NO];
            let _: () = msg_send![&*scroll, setHasVerticalScroller: Bool::YES];
            let _: () = msg_send![&*scroll, setAutohidesScrollers: Bool::NO];
            let _: () = msg_send![&*scroll, setScrollerStyle: 0isize];
            let inner = width - 20.0;
            let cell: *mut AnyObject = msg_send![&*body, cell];
            let fits: Size = msg_send![cell, cellSizeForBounds: rect(0.0, 0.0, inner, 100_000.0)];
            let _: () = msg_send![&*body, setFrame: rect(0.0, 0.0, inner, fits.h.ceil())];
            let _: () = msg_send![&*scroll, setDocumentView: &*body];
            let _: () = msg_send![view, addSubview: &*scroll];
        } else {
            let _: () = msg_send![&*body, setFrame: body_at];
            let _: () = msg_send![view, addSubview: &*body];
        }
        if let Some((small, high)) = &small {
            let grey: Retained<AnyObject> = msg_send![class("NSColor"), secondaryLabelColor];
            let _: () = msg_send![&**small, setTextColor: &*grey];
            let wide = PANEL_WIDTH - 2.0 * MARGIN;
            let _: () =
                msg_send![&**small, setFrame: rect(MARGIN, MARGIN + BUTTON.h + 10.0, wide, *high)];
            let _: () = msg_send![view, addSubview: &**small];
        }
        let names = names_of(c);
        let deny = names[0].1.clone();
        let shown = |which: Button, name: &str| match which {
            Button::Deny => deny_title(name, limit),
            _ => name.to_string(),
        };
        let wide: Vec<(Button, f64)> = names
            .iter()
            .map(|(which, name)| (*which, written(&shown(*which, name), 13.0, WHITE).1.w))
            .collect();
        let buttons: Vec<(Button, Retained<AnyObject>, Rect)> = places(&wide)
            .into_iter()
            .zip(&names)
            .map(|((which, at), (_, name))| {
                let made = button(&shown(which, name), at);
                if which == Button::GoOn {
                    let (r, g, b) = PURPLE;
                    let _: () = msg_send![&*made, setBezelColor: &*color(r, g, b, 1.0)];
                }
                let _: () = msg_send![&*made, setEnabled: Bool::new(which == Button::Deny)];
                let _: () = msg_send![view, addSubview: &*made];
                (which, made, at)
            })
            .collect();
        Question {
            panel,
            deny,
            buttons,
            scrolls_at: scrolls.then_some(body_at),
        }
    }
}

fn places(texts: &[(Button, f64)]) -> Vec<(Button, Rect)> {
    let wide = |text: f64| (text.ceil() + 32.0).max(BUTTON.w);
    let all: f64 = texts.iter().map(|(_, t)| wide(*t) + BETWEEN_BUTTONS).sum();
    let mut left = PANEL_WIDTH - MARGIN + BETWEEN_BUTTONS - all;
    let row = |(which, text): &(Button, f64)| {
        let at = rect(left, MARGIN, wide(*text), BUTTON.h);
        left += at.size.w + BETWEEN_BUTTONS;
        (*which, at)
    };
    texts.iter().map(row).collect()
}

fn by_person(event: *mut AnyObject) -> bool {
    let cg = event_beneath(event);
    !cg.is_null() && {
        let read = |field| unsafe { CGEventGetIntegerValueField(cg, field) };
        from_person(read(SOURCE_STATE_FIELD), read(USER_DATA_FIELD))
    }
}

unsafe fn ask(id: u64, title: &str, text: &str, c: &Value, limit: Duration) -> Answer {
    let start = Instant::now();
    let over = || ABORTED.load(Ordering::SeqCst) >= id || start.elapsed() > limit;
    if over() {
        return Answer::Silent;
    }
    unsafe {
        let app: *mut AnyObject = msg_send![class("NSApplication"), sharedApplication];
        let q = put_question(title, text, c, limit);
        let _: () = msg_send![&*q.panel, orderFrontRegardless];
        let mut calm_since = Instant::now();
        let mut clicks = Clicks::default();
        let mut answer = None;
        while answer.is_none() && !over() {
            marks::draw_what_came();
            answer = objc2::rc::autoreleasepool(|_| {
                let may_allow = calm_since.elapsed() > ALLOW_AFTER;
                let left = deny_title(&q.deny, limit.saturating_sub(start.elapsed()));
                for (which, view, _) in &q.buttons {
                    match which {
                        Button::Deny => {
                            let _: () = msg_send![&**view, setTitle: &*ns_string(&left)];
                        }
                        Button::Allow | Button::GoOn => {
                            let _: () = msg_send![&**view, setEnabled: Bool::new(may_allow)];
                        }
                    }
                }
                let tick: Retained<AnyObject> =
                    msg_send![class("NSDate"), dateWithTimeIntervalSinceNow: DIALOG_TICK];
                let event: *mut AnyObject = msg_send![app, nextEventMatchingMask: u64::MAX, untilDate: &*tick, inMode: &*ns_string("kCFRunLoopDefaultMode"), dequeue: Bool::YES];
                if event.is_null() {
                    return None;
                }
                let kind: usize = msg_send![event, type];
                let window: *const AnyObject = msg_send![event, window];
                if !matches!(kind, MOUSE_DOWN | MOUSE_UP) || window != Retained::as_ptr(&q.panel) {
                    let _: () = msg_send![app, sendEvent: event];
                    return None;
                }
                let at: Point = msg_send![event, locationInWindow];
                let on = q.buttons.iter().find(|(.., r)| holds(r, at));
                let on = on.map(|(which, ..)| *which);
                if kind == MOUSE_DOWN && !may_allow {
                    calm_since = Instant::now();
                }
                let scrolls = q.scrolls_at.as_ref().is_some_and(|r| holds(r, at));
                if on.is_none() && scrolls && by_person(event) {
                    clicks = Clicks::default();
                    q.draw_as_held(None);
                    let _: () = msg_send![app, sendEvent: event];
                    return None;
                }
                let given = clicks.answer(kind, on, by_person(event), may_allow);
                q.draw_as_held(clicks.down_on);
                given
            });
        }
        let _: () = msg_send![&*q.panel, orderOut: std::ptr::null::<AnyObject>()];
        let _: () = msg_send![&*q.panel, close];
        match answer {
            Some(Button::Allow) => Answer::Allowed,
            Some(Button::GoOn) => Answer::GoOn,
            Some(Button::Deny) => Answer::Denied,
            None => Answer::Silent,
        }
    }
}

fn from_plunge(event: *mut AnyObject) -> bool {
    let cg = event_beneath(event);
    !cg.is_null() && unsafe { CGEventGetIntegerValueField(cg, USER_DATA_FIELD) } == human::TAG
}

fn on_a_click_here(event: *mut AnyObject) -> *mut AnyObject {
    if event.is_null() || from_plunge(event) {
        return event;
    }
    let window: *const AnyObject = unsafe { msg_send![event, window] };
    if !is_a_stop_button(window) {
        return event;
    }
    if just_came_under_the_mouse(window) {
        return std::ptr::null_mut();
    }
    take_signs_away();
    marks::take_all_away();
    talk::ends_the_work();
    say(json!({"stop": true, "by": "button"}));
    std::ptr::null_mut()
}

fn on_event(event: *mut AnyObject) {
    if event.is_null() {
        return;
    }
    let (cg, kind, key): (CGEventRef, usize, u16) = unsafe {
        let cg = event_beneath(event);
        let kind: usize = msg_send![event, type];
        let key: u16 = match kind {
            10 | FLAGS_CHANGED => msg_send![event, keyCode],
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
    esc::is_let_go_unless_still_down();
    match kind {
        FLAGS_CHANGED => {
            let flags: usize = unsafe { msg_send![event, modifierFlags] };
            return talk::flags_changed(key, flags);
        }
        MOUSE_DOWN | RIGHT_MOUSE_DOWN => talk::press(gate::Key::Other),
        _ if kind == KEY_DOWN as usize && i64::from(key) == ESCAPE => {
            return the_person_pressed_escape();
        }
        _ if kind == KEY_DOWN as usize => talk::press(gate::Key::Other),
        _ => {}
    }
    the_person_is_here();
}

fn the_person_pressed_escape() {
    talk::escape();
    let now = Instant::now();
    let mut last = LAST_ESCAPE.lock().unwrap_or_else(|e| e.into_inner());
    if is_double_escape(*last, now) {
        *last = None;
        say(json!({"stop": true}));
    } else {
        *last = Some(now);
    }
    drop(last);
    the_person_is_here();
}

fn the_person_is_here() {
    let now = Instant::now();
    let mut last = LAST_HUMAN.lock().unwrap_or_else(|e| e.into_inner());
    if last.is_none_or(|t| now.duration_since(t) >= HUMAN_EVERY) {
        *last = Some(now);
        say(json!({"human": true}));
    }
}

pub fn serve() -> Result<(), String> {
    let server = std::os::unix::process::parent_id() as i32;
    draw(std::io::stdin(), std::io::stdout(), move || {
        sight::put_back_what_a_dead_plunge_moved(server);
    });
    Ok(())
}

pub fn draw(
    input: impl Read + Send + 'static,
    output: impl Write + Send + 'static,
    at_the_end: impl FnOnce() + Send + 'static,
) {
    let _ = ANSWERS_GO_TO.set(Mutex::new(Box::new(output)));
    unsafe {
        let app: *mut AnyObject = msg_send![class("NSApplication"), sharedApplication];
        let _: Bool = msg_send![app, setActivationPolicy: 1isize];
        let process: *mut AnyObject = msg_send![class("NSProcessInfo"), processInfo];
        let awake: Retained<AnyObject> = msg_send![process, beginActivityWithOptions: AT_WORK, reason: &*ns_string("an agent may ask plunge at any time")];
        std::mem::forget(awake);
        let mask: u64 = (1 << KEY_DOWN)
            | (1 << MOUSE_DOWN)
            | (1 << RIGHT_MOUSE_DOWN)
            | (1 << 5)
            | (1 << 6)
            | (1 << FLAGS_CHANGED)
            | (1 << 22);
        let handler = RcBlock::new(|event: *mut AnyObject| on_event(event));
        let monitor: *mut AnyObject = msg_send![class("NSEvent"), addGlobalMonitorForEventsMatchingMask: mask, handler: &*handler];
        std::mem::forget(handler);
        let here = RcBlock::new(|event: *mut AnyObject| on_a_click_here(event));
        let clicks: *mut AnyObject = msg_send![class("NSEvent"), addLocalMonitorForEventsMatchingMask: 1u64 << MOUSE_DOWN, handler: &*here];
        std::mem::forget(here);
        let _ = clicks;
        std::thread::spawn(|| {
            for line in BufReader::new(input).lines() {
                match line
                    .ok()
                    .and_then(|l| serde_json::from_str::<Value>(&l).ok())
                {
                    Some(v) if v["op"] == "abort" => {
                        ABORTED.fetch_max(v["id"].as_u64().unwrap_or(0), Ordering::SeqCst);
                    }
                    Some(v) if v["op"] == "call" => say(json!({"here": v["id"]})),
                    Some(v) if v["op"] == "awake" => {
                        esc::the_window_thread_says_it_is_awake(v["id"].as_u64().unwrap_or(0));
                    }
                    Some(v) if v["op"] == "tab" => {
                        marks::next(v);
                        on_main(json!({"op": "marks"}));
                    }
                    Some(v) => on_main(v),
                    None => continue,
                }
            }
            at_the_end();
            std::process::exit(0);
        });
        say(json!({"ready": true, "watching": !monitor.is_null()}));
        let _: () = msg_send![app, run];
    }
}

pub struct Hud {
    input: Arc<Mutex<PipeWriter>>,
    child: Option<i32>,
    answers: Mutex<Receiver<(u64, Answer)>>,
    stop: Arc<AtomicBool>,
    ready: Arc<AtomicBool>,
    gone: Arc<AtomicBool>,
    asks: AtomicU64,
    called: AtomicU64,
    answered: Arc<AtomicU64>,
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

struct KeepsEsc {
    now: AtomicBool,
    awake: AtomicU64,
}

impl KeepsEsc {
    fn stands_still(&self, input: &Mutex<PipeWriter>, asked: u64) -> bool {
        write_to(input, &json!({"op": "awake", "id": asked}));
        let start = Instant::now();
        let silent =
            || self.now.load(Ordering::SeqCst) && self.awake.load(Ordering::SeqCst) < asked;
        while silent() && start.elapsed() < STANDS_STILL_AFTER {
            std::thread::sleep(Duration::from_millis(20));
        }
        silent()
    }

    fn ends_in_a_standstill(&self, took: Receiver<()>, input: &Mutex<PipeWriter>) -> bool {
        let mut asked = 0;
        for () in took {
            while self.now.load(Ordering::SeqCst) {
                asked += 1;
                if self.stands_still(input, asked) {
                    return true;
                }
                std::thread::sleep(IS_ASKED_EVERY);
            }
        }
        false
    }
}

fn give_esc_back_by_ending(child: Option<i32>) {
    eprintln!("plunge: its window stood still while it kept the escape key, so it was ended");
    match child {
        Some(child) => sys::end_soon(child),
        None => {
            put_back_what_moved_within(PUTS_BACK_WITHIN);
            std::process::exit(1)
        }
    }
    note_the_stop(true);
}

fn put_back_what_moved_within(limit: Duration) {
    let (done, is_done) = channel::<()>();
    std::thread::spawn(move || {
        sight::put_all_back();
        let _ = done.send(());
    });
    let _ = is_done.recv_timeout(limit);
}

fn write_to(input: &Mutex<PipeWriter>, v: &Value) {
    if let Ok(mut i) = input.lock() {
        let _ = writeln!(i, "{v}");
        let _ = i.flush();
    }
}

impl Hud {
    fn start() -> Option<Hud> {
        let own_app = sys::own_app();
        if std::env::var("PLUNGE_HUD").is_ok_and(|v| v == "off") && !own_app {
            return None;
        }
        let (theirs, input) = pipe().ok()?;
        let (output, said) = pipe().ok()?;
        let child = match own_app {
            true => main_thread::draw_windows(theirs, said).then_some(None)?,
            false => {
                let child = sys::start_own_copy(&["hud"], theirs.as_raw_fd(), said.as_raw_fd());
                Some(
                    child
                        .inspect_err(|e| eprintln!("plunge: no window to ask in: {e}"))
                        .ok()?,
                )
            }
        };
        let (tx, rx) = channel::<(u64, Answer)>();
        let ready = Arc::new(AtomicBool::new(false));
        let stop = Arc::new(AtomicBool::new(false));
        let gone = Arc::new(AtomicBool::new(false));
        let (halt, up) = (stop.clone(), ready.clone());
        let ended = gone.clone();
        let answered = Arc::new(AtomicU64::new(0));
        let heard = answered.clone();
        let input = Arc::new(Mutex::new(input));
        let esc = Arc::new(KeepsEsc {
            now: AtomicBool::new(false),
            awake: AtomicU64::new(0),
        });
        let (took_esc, took) = channel::<()>();
        let (watched, asks_there) = (esc.clone(), input.clone());
        std::thread::spawn(move || {
            if watched.ends_in_a_standstill(took, &asks_there) {
                give_esc_back_by_ending(child);
            }
        });
        std::thread::spawn(move || {
            for line in BufReader::new(output).lines().map_while(Result::ok) {
                let Ok(v) = serde_json::from_str::<Value>(&line) else {
                    continue;
                };
                if v.get("ready").is_some() {
                    up.store(true, Ordering::SeqCst);
                }
                if v.get("human").is_some() {
                    LAST_HUMAN_MS.store(now_ms(), Ordering::SeqCst);
                }
                if v.get("stop").is_some() {
                    note_the_stop(v["by"] == "button" || v["by"] == "voice");
                    halt.store(true, Ordering::SeqCst);
                }
                if let Some(id) = v.get("heard").and_then(Value::as_u64) {
                    let words = match v["text"].as_str() {
                        Some(text) => Ok(Words {
                            text: text.to_string(),
                            ms: v["ms"].as_u64(),
                            came: Instant::now(),
                        }),
                        None => Err(v["error"].as_str().unwrap_or("heard nothing").to_string()),
                    };
                    if let Ok(mut last) = WORDS.lock() {
                        *last = Some((id, words));
                    }
                }
                if let Some(keeps) = v.get("keeps_esc").and_then(Value::as_bool) {
                    esc.now.store(keeps, Ordering::SeqCst);
                    if keeps {
                        let _ = took_esc.send(());
                    }
                }
                if let Some(asked) = v.get("awake").and_then(Value::as_u64) {
                    esc.awake.fetch_max(asked, Ordering::SeqCst);
                }
                if let Some(call) = v.get("here").and_then(Value::as_u64) {
                    heard.fetch_max(call, Ordering::SeqCst);
                }
                if let Some(id) = v.get("confirm").and_then(Value::as_u64) {
                    let answer = Answer::of(v["answer"].as_str().unwrap_or_default());
                    let _ = tx.send((id, answer));
                }
            }
            esc.now.store(false, Ordering::SeqCst);
            ended.store(true, Ordering::SeqCst);
        });
        Some(Hud {
            input,
            child,
            answers: Mutex::new(rx),
            stop,
            ready,
            gone,
            asks: AtomicU64::new(0),
            called: AtomicU64::new(0),
            answered,
        })
    }

    fn comes_up(&self, until: Instant, gives_up: fn() -> bool) -> bool {
        let start = Instant::now();
        let wait = human::patience(START_WAIT, until);
        let ready = || self.ready.load(Ordering::SeqCst);
        let gone = || self.gone.load(Ordering::SeqCst);
        while !ready() && !gone() && start.elapsed() < wait && !gives_up() {
            std::thread::sleep(Duration::from_millis(20));
        }
        ready() || gone()
    }

    fn answers(&self) -> bool {
        self.heard(|id| json!({"op": "call", "id": id}))
    }

    fn heard(&self, what: impl Fn(u64) -> Value) -> bool {
        let call = self.called.fetch_add(1, Ordering::SeqCst) + 1;
        self.send(what(call));
        let start = Instant::now();
        let heard = || self.answered.load(Ordering::SeqCst) >= call;
        while !heard() && start.elapsed() < ANSWERS_WITHIN && !self.gone.load(Ordering::SeqCst) {
            std::thread::sleep(Duration::from_millis(1));
        }
        heard()
    }

    fn send(&self, v: Value) {
        write_to(&self.input, &v);
    }
}

struct Kept<T>(Mutex<Option<Option<Arc<T>>>>);

impl<T> Kept<T> {
    const fn nothing() -> Kept<T> {
        Kept(Mutex::new(None))
    }

    fn now(&self) -> Option<Arc<T>> {
        self.0.lock().ok()?.clone().flatten()
    }

    fn or_start(
        &self,
        locked: impl Fn() -> bool,
        start: impl FnOnce() -> Option<T>,
    ) -> Option<Arc<T>> {
        let mut slot = self.0.lock().ok()?;
        if slot.is_none() && locked() {
            return None;
        }
        slot.get_or_insert_with(|| start().map(Arc::new)).clone()
    }

    fn give_up(&self, has_ended: impl Fn(&T) -> bool) -> Option<Arc<T>> {
        let mut slot = self.0.lock().ok()?;
        let goes = |kept: &mut Option<Arc<T>>| kept.as_deref().is_none_or(&has_ended);
        slot.take_if(goes).flatten()
    }
}

static HUD: Kept<Hud> = Kept::nothing();

pub fn close() {
    if let Some(child) = HUD.give_up(|_| true).and_then(|h| h.child) {
        sys::end_child(child);
    }
}

fn hud() -> Option<Arc<Hud>> {
    let not_now = || crate::ax::screen_locked() || !crate::ax::trusted();
    HUD.or_start(not_now, Hud::start)
}

pub fn is_there(until: Instant) -> bool {
    hud().is_some_and(|h| h.comes_up(until, given_up) && h.answers())
}

pub fn draw_the_tab(looks: &Value) {
    if let Some(h) = hud() {
        h.send(looks.clone());
    }
}

pub struct Words {
    pub text: String,
    pub ms: Option<u64>,
    came: Instant,
}

static WORDS: Mutex<Option<(u64, Result<Words, String>)>> = Mutex::new(None);
static HAS_HEARD: AtomicBool = AtomicBool::new(false);

pub fn has_heard() -> bool {
    HAS_HEARD.load(Ordering::SeqCst)
}

pub fn a_voice_was_heard() {
    HAS_HEARD.store(true, Ordering::SeqCst);
}

pub struct Hearing {
    id: u64,
    hud: Arc<Hud>,
}

impl Hearing {
    pub fn begin(locale: Option<&str>) -> Result<Hearing, String> {
        static HEARINGS: AtomicU64 = AtomicU64::new(0);
        clear_away_one_that_ended();
        let hud = hud().ok_or("plunge cannot listen: its window could not start")?;
        if !hud.comes_up(Instant::now() + START_WAIT, sys::cancelled) {
            return Err("plunge cannot listen: its window did not come up".into());
        }
        let id = HEARINGS.fetch_add(1, Ordering::SeqCst) + 1;
        let words = json!({
            "hold": say::of_a_talk("hold"),
            "let_go": say::of_a_talk("let go"),
            "unheard": say::of_a_talk("unheard"),
            "stopped": say::of_a_talk("stopped"),
            "working": say::on_the_marks().working,
            "stop": say::on_the_marks().stop,
        });
        hud.send(json!({"op": "hear", "id": id, "locale": locale, "words": words}));
        Ok(Hearing { id, hud })
    }

    pub fn heard(&self, wait: Duration) -> Option<Result<Words, String>> {
        std::thread::sleep(wait);
        let mut last = WORDS.lock().ok()?;
        if let Some((_, words)) = last.take_if(|(id, _)| *id == self.id) {
            if let Ok(words) = &words {
                a_voice_was_heard();
                forget_a_stop_before(words.came);
            }
            return Some(words);
        }
        self.hud.gone.load(Ordering::SeqCst).then(|| {
            Err("the process of plunge that listens has ended; call hear again to start it".into())
        })
    }

    pub fn is_over(&self) {
        self.hud.send(json!({"op": "heard all"}));
    }
}

impl Drop for Hearing {
    fn drop(&mut self) {
        self.hud.send(json!({"op": "hear no more", "id": self.id}));
    }
}

fn is_over_once_said(stop: Option<Instant>, words: Instant) -> bool {
    stop.is_none_or(|at| at < words)
}

fn forget_a_stop_before(words: Instant) {
    if let Ok(mut at) = STOPPED_AT.lock()
        && is_over_once_said(*at, words)
    {
        *at = None;
        UNHEARD.store(false, Ordering::SeqCst);
    }
}

fn note_the_stop(by_the_button: bool) {
    STOPS.fetch_add(1, Ordering::SeqCst);
    if by_the_button || tab::is_shown() {
        grant::end_all();
        let is_left = !by_the_button && !works_now();
        if let Some(h) = HUD.now().filter(|_| is_left) {
            h.send(json!({"op": "no sign"}));
        }
    }
    if by_the_button {
        if let Ok(mut at) = STOPPED_AT.lock() {
            *at = Some(Instant::now());
        }
        UNHEARD.store(true, Ordering::SeqCst);
        tab::end();
    }
}

pub fn stops() -> u64 {
    STOPS.load(Ordering::SeqCst)
}

pub fn told_to_stop() -> Option<String> {
    let at = STOPPED_AT.lock().ok().and_then(|at| *at)?;
    let left = STOP_HOLDS.checked_sub(at.elapsed())?;
    if has_heard() {
        return Some(STOPPED_BY_VOICE.into());
    }
    Some(format!(
        "stopped: the person pressed Stop on the screen. Do nothing more with plunge now; tell them what you were doing and ask how to go on. plunge does not work again for {} s",
        left.as_secs() + 1
    ))
}

pub fn a_stop_counts() -> bool {
    told_to_stop().is_some() || UNHEARD.load(Ordering::SeqCst)
}

pub fn refusal() -> Option<String> {
    let unheard = UNHEARD.swap(false, Ordering::SeqCst);
    let ago = || {
        STOPPED_AT
            .lock()
            .ok()
            .and_then(|at| *at)
            .map(|at| at.elapsed().as_secs())
    };
    told_to_stop().or_else(|| {
        ago().filter(|_| unheard).map(|s| {
            if has_heard() {
                return STOPPED_BY_VOICE.into();
            }
            format!("stopped: the person pressed Stop {s} s ago, after your last call. If they have written to you since then, send this again; otherwise do nothing more with plunge, tell them what you were doing and ask how to go on")
        })
    })
}

fn show_what_it_does(first: &str, what: &str, announces: bool) {
    if told_to_stop().is_some() {
        return;
    }
    if let Some(h) = hud()
        && let Ok(app) = WORKING_IN.lock()
    {
        let what = crate::guard::clean(what, 60);
        let text: Vec<&str> = [first, &app, &what]
            .into_iter()
            .filter(|t| !t.is_empty())
            .collect();
        let stop = say::on_the_marks().stop;
        let text = text.join(" · ");
        h.send(json!({"op": "sign", "text": text, "stop": stop, "announces": announces}));
    }
}

fn sign(what: &str) {
    if !tab::is_shown() {
        show_what_it_does(say::on_the_marks().working, what, false);
    }
}

#[derive(Default)]
pub struct OpensAWindow {
    shown: bool,
}

impl OpensAWindow {
    pub fn shows(&mut self, yes: bool) {
        let before = std::mem::replace(&mut self.shown, yes);
        if yes {
            show_what_it_does(say::on_the_marks().opens_a_window, "", true);
        } else if before {
            if let Some(h) = HUD.now() {
                h.send(json!({"op": "no sign"}));
            }
            sign_again();
        }
    }
}

impl Drop for OpensAWindow {
    fn drop(&mut self) {
        self.shows(false);
    }
}

pub fn works_now() -> bool {
    WORKING_IN.lock().is_ok_and(|app| !app.is_empty())
}

pub fn sign_again() {
    tab::draw_again();
    if works_now() {
        sign("");
    }
}

pub struct SignAway;

impl SignAway {
    pub fn until_dropped() -> Result<SignAway, String> {
        let gone = HUD.now().is_none_or(|h| {
            let gone = h.heard(|id| json!({"op": "sign away", "id": id}));
            if !gone {
                h.send(json!({"op": "signs back"}));
            }
            gone
        });
        match gone {
            true => Ok(SignAway),
            false => Err("plunge's own Stop button may be in the way and did not go, so nothing was clicked; try again".into()),
        }
    }
}

impl Drop for SignAway {
    fn drop(&mut self) {
        if let Some(h) = HUD.now() {
            h.send(json!({"op": "signs back"}));
        }
        sign_again();
    }
}

pub fn working_in(app: &str) {
    if let Ok(mut now) = WORKING_IN.lock() {
        *now = crate::guard::clean(app, 40);
    }
    if tab::is_shown()
        && let Some(h) = HUD.now()
    {
        h.send(json!({"op": "no sign"}));
    }
    sign("");
}

pub fn looked_at(app: &str) {
    working_in(app);
    hide();
    tab::draw_again();
}

pub fn point(spot: Option<Spot>, at: Option<(f64, f64)>, label: &str) {
    sign(match label.starts_with("write ") {
        true => "write",
        false => label,
    });
    if let (Some(s), Some(h)) = (spot, hud()) {
        let (x, y) = at.unwrap_or(s.at);
        let label = crate::guard::clean(label, 60);
        h.send(json!({"op": "point", "window": s.window, "x": x, "y": y, "label": label}));
    }
}

pub fn frame(shown: Option<Spot>) {
    if let Some(h) = hud() {
        h.send(match shown {
            Some(s) => json!({"op": "frame", "window": s.window, "x": s.at.0, "y": s.at.1, "w": s.size.0, "h": s.size.1}),
            None => json!({"op": "frame"}),
        });
    }
}

fn goes_away_after(h: &Hud, stays: Duration) {
    h.send(json!({"op": "hide", "stays_ms": stays.as_millis() as u64}));
}

pub fn show_an_app_left_to_plunge() -> bool {
    let left = grant::app_left_to_plunge();
    let Some((h, app)) = HUD.now().zip(left) else {
        return false;
    };
    let words = say::on_the_marks();
    let text = format!("{} · {}", words.left_to, crate::guard::clean(&app, 40));
    h.send(json!({"op": "sign", "text": text, "stop": words.stop}));
    goes_away_after(&h, grant::UNUSED_AT_MOST);
    true
}

pub fn hide() {
    tab::rest();
    if let Ok(mut now) = WORKING_IN.lock() {
        now.clear();
    }
    if !show_an_app_left_to_plunge()
        && let Some(h) = HUD.now()
    {
        goes_away_after(&h, SIGN_STAYS);
    }
}

pub fn listen() {
    hud();
    begin();
}

fn clear_away_one_that_ended() {
    let has_ended = |h: &Hud| h.child.is_some() && h.gone.load(Ordering::SeqCst);
    if let Some(child) = HUD.give_up(has_ended).and_then(|h| h.child) {
        sys::end_child(child);
        STOPS.fetch_add(1, Ordering::SeqCst);
        grant::end_all();
        tab::draw_again();
    }
}

pub fn begin() {
    clear_away_one_that_ended();
    if let Some(h) = HUD.now() {
        h.stop.store(false, Ordering::SeqCst);
    }
}

fn lost_its_painter(h: &Hud) -> bool {
    h.ready.load(Ordering::SeqCst) && h.gone.load(Ordering::SeqCst)
}

pub fn who_stopped() -> String {
    let painter = HUD.now();
    told_to_stop().unwrap_or_else(|| match painter.is_some_and(|h| lost_its_painter(&h)) {
        _ if sys::cancelled() => "stopped by the user".into(),
        true => "stopped: the process that draws plunge's marks and its Stop button has ended, so nothing more was done. Observe and go on: the next call starts it again. If this comes back, connect plunge again (in Claude Code: /mcp, plunge, Reconnect)".into(),
        false => "stopped: the person pressed Escape twice. Do nothing more with plunge now; tell them what you were doing and ask how to go on".into(),
    })
}

pub fn stopped() -> bool {
    HUD.now()
        .is_some_and(|h| h.stop.load(Ordering::SeqCst) || lost_its_painter(&h))
        || told_to_stop().is_some()
}

fn human_age() -> Option<Duration> {
    let at = LAST_HUMAN_MS.load(Ordering::SeqCst);
    (at > 0).then(|| Duration::from_millis(now_ms().saturating_sub(at)))
}

pub fn wait_for_person(in_their_app: impl Fn() -> bool, until: Instant) -> Result<(), String> {
    let start = Instant::now();
    let patience = human::patience(TAKEOVER_PATIENCE, until);
    while human_age().is_some_and(|a| a < QUIET_FOR) && in_their_app() {
        if stopped() {
            return Err(who_stopped());
        }
        if start.elapsed() > patience {
            return Err("the person is using this app right now, so plunge stepped back and did nothing more. Do not ask them to stop; do something else first, or send the rest again in a minute".into());
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    Ok(())
}

fn given_up() -> bool {
    stopped() || sys::cancelled()
}

fn turns() -> Result<Vec<File>, String> {
    let cannot = |e: std::io::Error| format!("could not take a turn on screen: {e}");
    let own_file = sys::own_app()
        .then(|| sys::exe_path(std::process::id() as i32))
        .flatten()
        .map(|program| File::open(program).map_err(cannot))
        .transpose()?;
    let shared = sys::private_dir().and_then(|dir| {
        let place = dir.join("dialog.lock");
        let file = sys::own_file(&place, File::options().create(true).append(true));
        file.ok_or_else(|| {
            let place = place.display();
            format!("could not take a turn on screen: {place} cannot be opened or is no plain file")
        })
    });
    match (own_file, shared) {
        (Some(own), shared) => Ok(std::iter::once(own).chain(shared.ok()).collect()),
        (None, shared) => shared.map(|s| vec![s]),
    }
}

fn only_dialog(file: File, until: Instant) -> Result<File, String> {
    alone(file, until).ok_or("not done: another plunge dialog was still open on this Mac; tell the person, then send this line again".into())
}

pub fn confirm(
    title: &str,
    text: &str,
    means: Option<&str>,
    buttons: &say::Buttons,
    until: Instant,
) -> Result<Answer, String> {
    let h = hud().ok_or("no screen to ask on (the HUD could not start)")?;
    let _turns = turns()?
        .into_iter()
        .map(|file| only_dialog(file, until))
        .collect::<Result<Vec<File>, String>>()?;
    if !h.comes_up(until, given_up) {
        return Err("the HUD did not come up to ask the person".into());
    }
    let id = h.asks.fetch_add(1, Ordering::SeqCst) + 1;
    let limit = human::patience(CONFIRM_WAIT, until);
    h.send(json!({
        "op": "confirm",
        "id": id,
        "title": title,
        "text": text,
        "means": means,
        "deny": buttons.deny,
        "once": buttons.once,
        "go_on": means.map(|_| buttons.go_on),
        "limit_ms": limit.as_millis() as u64,
    }));
    let rx = h.answers.lock().map_err(|_| "the HUD broke")?;
    let answer = answer_to(id, &rx, Instant::now() + limit, given_up);
    if answer == Ok(Answer::Silent) {
        h.send(json!({"op": "abort", "id": id}));
    } else if let Ok(mut at) = ANSWERED_AT.lock() {
        *at = Some(Instant::now());
    }
    answer
}

pub fn last_answer() -> Option<Instant> {
    ANSWERED_AT.lock().ok().and_then(|at| *at)
}

fn answer_to(
    id: u64,
    rx: &Receiver<(u64, Answer)>,
    until: Instant,
    stopped: impl Fn() -> bool,
) -> Result<Answer, String> {
    while Instant::now() < until && !stopped() {
        match rx.recv_timeout(Duration::from_millis(100)) {
            Ok((got, answer)) if got == id && Instant::now() < until => return Ok(answer),
            Err(RecvTimeoutError::Disconnected) => {
                return Err("not done: plunge's dialog went away before anyone answered; send this line again: plunge then opens it anew".into());
            }
            _ => continue,
        }
    }
    Ok(Answer::Silent)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn in_bold(text: &str) -> f64 {
        unsafe {
            let font: Retained<AnyObject> =
                msg_send![class("NSFont"), boldSystemFontOfSize: 13.0f64];
            let looks: Retained<AnyObject> = msg_send![class("NSDictionary"), dictionaryWithObject: &*font, forKey: &*ns_string("NSFont")];
            let size: Size = msg_send![&*ns_string(text), sizeWithAttributes: &*looks];
            size.w
        }
    }

    #[test]
    fn what_a_person_does_is_read_from_its_event() {
        const MOVED: u32 = 5;
        let read = |tag: i64| unsafe {
            let source = CGEventSourceCreate(HID_STATE as i32);
            let made = CGEventCreateMouseEvent(source, MOVED, CGPoint { x: 1.0, y: 1.0 }, 0);
            CGEventSetIntegerValueField(made, USER_DATA_FIELD, tag);
            let event: *mut AnyObject =
                msg_send![class("NSEvent"), eventWithCGEvent: EventRef(made)];
            on_event(event);
            (by_person(event), from_plunge(event))
        };
        assert_eq!(read(0), (true, false));
        assert_eq!(read(human::TAG), (false, true));
    }

    #[test]
    fn the_buttons_of_every_language_fit_into_the_question() {
        const AROUND_A_LABEL: f64 = 4.0;
        for buttons in crate::say::buttons_of_every_language() {
            let deny = deny_title(buttons.deny, Duration::from_secs(90));
            let named = [
                (Button::Deny, deny.as_str()),
                (Button::Allow, buttons.once),
                (Button::GoOn, buttons.go_on),
            ];
            let wide = named.map(|(which, name)| (which, in_bold(name) + AROUND_A_LABEL));
            let first = places(&wide)[0].1.origin.x;
            assert!(first >= MARGIN - 1.0, "{} starts at {first}", buttons.go_on);
        }
    }

    #[test]
    fn screen_and_accessibility_coordinates_meet() {
        assert_eq!(ax_to_screen(1080.0, 100.0, 0.0, 40.0), (100.0, 1040.0));
        assert_eq!(ax_to_screen(1080.0, 10.0, 1040.0, 40.0), (10.0, 0.0));
    }

    #[test]
    fn the_deny_button_counts_down() {
        let title = |ms| deny_title("Deny", Duration::from_millis(ms));
        assert_eq!(title(59_200), "Deny (60)");
        assert_eq!(title(0), "Deny (0)");
    }

    #[test]
    fn what_was_clicked_is_what_is_understood() {
        for answer in [Answer::Allowed, Answer::GoOn, Answer::Denied] {
            assert_eq!(Answer::of(answer.word()), answer);
        }
        assert_eq!(Answer::Silent.word(), "deny");
        for word in ["", "true", "ALWAYS", "allowed"] {
            assert_eq!(Answer::of(word), Answer::Denied, "{word:?}");
        }
    }

    #[test]
    fn the_buttons_lie_side_by_side_inside_the_window() {
        let texts = [
            (Button::Deny, 62.0),
            (Button::Allow, 52.0),
            (Button::GoOn, 118.0),
        ];
        for shown in [&texts[..2], &texts[..]] {
            let row: Vec<Rect> = places(shown).into_iter().map(|(_, at)| at).collect();
            let right = |r: &Rect| r.origin.x + r.size.w;
            assert!(row.len() == shown.len() && row[0].origin.x >= MARGIN);
            assert!(row.windows(2).all(|two| right(&two[0]) < two[1].origin.x));
            assert_eq!(right(row.last().unwrap()), PANEL_WIDTH - MARGIN);
            assert!(
                row.iter()
                    .zip(shown)
                    .all(|(at, (_, text))| at.size.w > *text)
            );
        }
    }

    #[test]
    fn words_end_only_a_stop_that_came_before_them() {
        let said = Instant::now();
        let later = said + Duration::from_millis(1);
        assert!(is_over_once_said(None, said));
        assert!(is_over_once_said(Some(said), later));
        assert!(!is_over_once_said(Some(later), said));
    }

    #[test]
    fn escape_twice_in_a_moment_stops_but_slowly_does_not() {
        let t = Instant::now();
        assert!(!is_double_escape(None, t));
        assert!(is_double_escape(Some(t), t + Duration::from_millis(300)));
        assert!(!is_double_escape(Some(t), t + Duration::from_millis(900)));
    }

    #[test]
    fn a_locked_screen_is_forgotten_once_it_is_unlocked() {
        let slot = Kept::nothing();
        assert!(slot.or_start(|| true, || Some(1)).is_none());
        assert_eq!(slot.or_start(|| false, || Some(1)).as_deref(), Some(&1));
        assert_eq!(slot.or_start(|| true, || None).as_deref(), Some(&1));
    }

    #[test]
    fn a_window_process_that_ended_is_started_again_by_the_next_call() {
        let slot = Kept::nothing();
        let start = |n| slot.or_start(|| false, || Some(n)).as_deref().copied();
        assert_eq!((start(1), start(2)), (Some(1), Some(1)), "one is enough");
        assert!(slot.give_up(|_| false).is_none(), "it still runs");
        assert_eq!(start(3), Some(1));
        assert_eq!(slot.give_up(|_| true).as_deref(), Some(&1));
        assert_eq!(start(4), Some(4), "a new one");
        let failed = Kept::<i32>::nothing();
        assert!(failed.or_start(|| false, || None).is_none());
        assert!(
            failed.or_start(|| false, || Some(5)).is_none(),
            "once a call"
        );
        assert!(failed.give_up(|_| false).is_none());
        let again = failed.or_start(|| false, || Some(6));
        assert_eq!(
            again.as_deref(),
            Some(&6),
            "a start that failed is tried again"
        );
    }

    #[test]
    fn only_a_whole_click_of_the_person_on_one_button_answers() {
        let click = |down: (Option<Button>, bool), up: (Option<Button>, bool), may_allow| {
            let mut clicks = Clicks::default();
            assert_eq!(clicks.answer(MOUSE_DOWN, down.0, down.1, may_allow), None);
            clicks.answer(MOUSE_UP, up.0, up.1, may_allow)
        };
        let (allow, deny) = (Some(Button::Allow), Some(Button::Deny));
        let go_on = Some(Button::GoOn);
        assert_eq!(click((go_on, true), (go_on, true), true), go_on);
        assert_eq!(click((allow, true), (allow, true), true), allow);
        assert_eq!(click((deny, true), (deny, true), false), deny);
        for (down, up, may_allow) in [
            ((allow, true), (allow, true), false),
            ((allow, false), (allow, true), true),
            ((allow, true), (allow, false), true),
            ((deny, true), (allow, true), true),
            ((go_on, true), (go_on, true), false),
            ((go_on, false), (go_on, true), true),
            ((go_on, true), (go_on, false), true),
            ((allow, true), (go_on, true), true),
            ((go_on, true), (allow, true), true),
            ((None, true), (allow, true), true),
            ((allow, true), (None, true), true),
        ] {
            assert_eq!(click(down, up, may_allow), None, "{down:?} {up:?}");
        }
        assert_eq!(Clicks::default().answer(MOUSE_UP, allow, true, true), None);
    }

    #[test]
    fn a_click_beside_a_button_hits_nothing() {
        let r = rect(10.0, 20.0, 100.0, 30.0);
        assert!(holds(&r, Point { x: 10.0, y: 20.0 }));
        for (x, y) in [(9.9, 30.0), (110.0, 30.0), (50.0, 19.9), (50.0, 50.0)] {
            assert!(!holds(&r, Point { x, y }), "{x} {y}");
        }
    }

    #[test]
    fn only_hardware_input_counts_as_the_person() {
        assert!(from_person(HID_STATE, 0));
        assert!(!from_person(HID_STATE, human::TAG));
        assert!(!from_person(0, 0));
        assert!(!from_person(-1, 0));
    }

    fn soon(ms: u64) -> Instant {
        Instant::now() + Duration::from_millis(ms)
    }

    #[test]
    fn no_answer_is_never_a_yes() {
        let (_tx, rx) = channel();
        assert_eq!(answer_to(1, &rx, soon(150), || false), Ok(Answer::Silent));
        assert_eq!(answer_to(1, &rx, soon(0), || false), Ok(Answer::Silent));
        assert_eq!(answer_to(1, &rx, soon(5000), || true), Ok(Answer::Silent));
    }

    #[test]
    fn a_late_yes_does_not_allow_the_next_step() {
        let (tx, rx) = channel();
        assert_eq!(answer_to(1, &rx, soon(120), || false), Ok(Answer::Silent));
        tx.send((1, Answer::Allowed)).unwrap();
        assert_eq!(answer_to(2, &rx, soon(250), || false), Ok(Answer::Silent));
        tx.send((1, Answer::Allowed)).unwrap();
        tx.send((3, Answer::Denied)).unwrap();
        assert_eq!(answer_to(3, &rx, soon(1000), || false), Ok(Answer::Denied));
        tx.send((4, Answer::Allowed)).unwrap();
        assert_eq!(answer_to(4, &rx, soon(1000), || false), Ok(Answer::Allowed));
        tx.send((5, Answer::GoOn)).unwrap();
        assert_eq!(answer_to(5, &rx, soon(1000), || false), Ok(Answer::GoOn));
    }

    #[test]
    fn a_dialog_that_died_is_an_error_at_once() {
        let (tx, rx) = channel();
        drop(tx);
        let start = Instant::now();
        assert!(answer_to(1, &rx, soon(5000), || false).is_err());
        assert!(start.elapsed() < Duration::from_secs(1));
    }

    #[test]
    fn only_one_dialog_at_a_time() {
        let path = std::env::temp_dir().join(format!("plunge-lock-test-{}", std::process::id()));
        std::fs::write(&path, "").unwrap();
        let file = || File::open(&path).unwrap();
        let first = only_dialog(file(), soon(100)).unwrap();
        let start = Instant::now();
        assert!(only_dialog(file(), soon(200)).is_err());
        assert!(start.elapsed() >= Duration::from_millis(200));
        drop(first);
        assert!(only_dialog(file(), soon(100)).is_ok());
        let _ = std::fs::remove_file(&path);
    }
}
