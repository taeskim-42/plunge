use crate::ffi::*;
use crate::human::{self, KEY_DOWN};
use crate::main_thread;
use crate::sys;
use block2::RcBlock;
use objc2::encode::{Encode, Encoding};
use objc2::msg_send;
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, Bool, Sel};
use serde_json::{Value, json};
use std::cell::{Cell, RefCell};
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
    fn flock(fd: i32, how: i32) -> i32;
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
const LOCK_NOW: i32 = 2 | 4;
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

const TRANSIENT: usize = 1 << 3;
const IGNORES_CYCLE: usize = 1 << 6;
const BESIDE_A_FULL_SCREEN_WINDOW: usize = 1 << 8;
const STAYS_WITH_ITS_WINDOW: usize = TRANSIENT | IGNORES_CYCLE | BESIDE_A_FULL_SCREEN_WINDOW;
const ABOVE: isize = 1;
const SIGN_LEVEL: isize = 1000;
const AT_WORK: u64 = 0x00ff_ffff & !(1 << 20);
const SIGN_HIGH: f64 = 26.0;
const SIGN_WIDEST: f64 = 420.0;
const SIGN_STAYS_MS: i64 = 3000;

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
    static OVERLAY: RefCell<Option<Overlay>> = const { RefCell::new(None) };
    static LAST_POINT: Cell<Option<(f64, f64)>> = const { Cell::new(None) };
    static SIGN: RefCell<Option<Retained<AnyObject>>> = const { RefCell::new(None) };
}

static LAST_ESCAPE: Mutex<Option<Instant>> = Mutex::new(None);
static LAST_HUMAN: Mutex<Option<Instant>> = Mutex::new(None);
static ABORTED: AtomicU64 = AtomicU64::new(0);
static SIGNS: AtomicU64 = AtomicU64::new(0);
static WORKING_IN: Mutex<String> = Mutex::new(String::new());

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Answer {
    Allowed,
    Denied,
    Silent,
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
        let _: () = msg_send![&*w, setReleasedWhenClosed: Bool::NO];
        let _: () = msg_send![&*w, setOpaque: Bool::NO];
        let clear: Retained<AnyObject> = msg_send![class("NSColor"), clearColor];
        let _: () = msg_send![&*w, setBackgroundColor: &*clear];
        let _: () = msg_send![&*w, setIgnoresMouseEvents: Bool::YES];
        let _: () = msg_send![&*w, setHasShadow: Bool::NO];
        let _: () = msg_send![&*w, setCollectionBehavior: STAYS_WITH_ITS_WINDOW];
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

fn put_sign(new: Option<Retained<AnyObject>>) {
    let old = SIGN.with(|s| std::mem::replace(&mut *s.borrow_mut(), new));
    if let Some(old) = old {
        unsafe {
            let _: () = msg_send![&*old, orderOut: std::ptr::null::<AnyObject>()];
        }
    }
}

unsafe fn show_sign(text: &str) {
    unsafe {
        let field: Retained<AnyObject> =
            msg_send![class("NSTextField"), labelWithString: &*ns_string(text)];
        let font: Retained<AnyObject> = msg_send![class("NSFont"), boldSystemFontOfSize: 12.0f64];
        let _: () = msg_send![&*field, setFont: &*font];
        let _: () = msg_send![&*field, setTextColor: &*color(1.0, 1.0, 1.0, 1.0)];
        let _: () = msg_send![&*field, setLineBreakMode: 4usize];
        let needs: Size = msg_send![&*field, fittingSize];
        let words = needs.w.ceil().min(SIGN_WIDEST);
        let screen: *mut AnyObject = msg_send![class("NSScreen"), mainScreen];
        let free: Rect = msg_send![screen, visibleFrame];
        let wide = words + 40.0;
        let w = plain_window(rect(
            free.origin.x + free.size.w - wide - 14.0,
            free.origin.y + free.size.h - SIGN_HIGH - 10.0,
            wide,
            SIGN_HIGH,
        ));
        let _: () = msg_send![&*w, setCollectionBehavior: ON_EVERY_SPACE];
        let _: () = msg_send![&*w, setLevel: SIGN_LEVEL];
        let view: *mut AnyObject = msg_send![&*w, contentView];
        let layer: *mut AnyObject = msg_send![view, layer];
        let _: () = msg_send![layer, setCornerRadius: SIGN_HIGH / 2.0];
        let _: () = msg_send![layer, setBackgroundColor: cg_color(0.49, 0.36, 1.0, 0.92)];
        if let Some(image) = icon() {
            let picture: Retained<AnyObject> =
                msg_send![class("NSImageView"), imageViewWithImage: &*image];
            let _: () = msg_send![&*picture, setFrame: rect(7.0, 4.0, 18.0, 18.0)];
            let _: () = msg_send![view, addSubview: &*picture];
        }
        let low = ((SIGN_HIGH - needs.h) / 2.0).floor();
        let _: () = msg_send![&*field, setFrame: rect(29.0, low, words, needs.h.ceil())];
        let _: () = msg_send![view, addSubview: &*field];
        let _: () = msg_send![&*w, orderFrontRegardless];
        put_sign(Some(w));
    }
}

extern "C" fn sign_is_over(shown_as: *mut c_void) {
    if SIGNS.load(Ordering::SeqCst) == shown_as as u64 {
        put_sign(None);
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
    unsafe {
        match c.get("op").and_then(Value::as_str).unwrap_or("") {
            "sign" => {
                SIGNS.fetch_add(1, Ordering::SeqCst);
                show_sign(c["text"].as_str().unwrap_or("plunge"));
            }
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
                let now = SIGNS.fetch_add(1, Ordering::SeqCst) + 1;
                let later = dispatch_time(0, SIGN_STAYS_MS * 1_000_000);
                dispatch_after_f(
                    later,
                    &raw const _dispatch_main_q,
                    now as *mut c_void,
                    sign_is_over,
                );
            }
            "confirm" => {
                let id = c.get("id").and_then(Value::as_u64).unwrap_or(0);
                let text = c.get("text").and_then(Value::as_str).unwrap_or("");
                let title = c.get("title").and_then(Value::as_str).unwrap_or("");
                let limit = Duration::from_millis(c["limit_ms"].as_u64().unwrap_or(0));
                put_sign(None);
                let (ok, person) = ask(id, title, text, limit);
                say(json!({"confirm": id, "ok": ok, "person": person}));
            }
            _ => {}
        }
    }
}

pub fn deny_title(left: Duration) -> String {
    format!("Deny ({})", left.as_secs_f64().ceil() as u64)
}

unsafe fn icon() -> Option<Retained<AnyObject>> {
    unsafe {
        let data: Retained<AnyObject> = msg_send![class("NSData"), dataWithBytes: ICON.as_ptr() as *const c_void, length: ICON.len()];
        let image: objc2::rc::Allocated<AnyObject> = msg_send![class("NSImage"), alloc];
        msg_send![image, initWithData: &*data]
    }
}

const PANEL_WIDTH: f64 = 440.0;
const MARGIN: f64 = 18.0;
const TEXT_LEFT: f64 = 76.0;
const LONGEST_TEXT: f64 = 400.0;
const BUTTON: Size = Size { w: 104.0, h: 30.0 };
const TITLED: usize = 1;
const LEAVES_THE_OTHER_APP_ACTIVE: usize = 1 << 7;
const CONTENT_UNDER_TITLE: usize = 1 << 15;
const ON_EVERY_SPACE: usize = 1 | 1 << 4 | IGNORES_CYCLE | BESIDE_A_FULL_SCREEN_WINDOW;
const MOUSE_DOWN: usize = 1;
const MOUSE_UP: usize = 2;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Button {
    Allow,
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
        let counts = person && (may_allow || on != Some(Button::Allow));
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
    allow: Retained<AnyObject>,
    deny: Retained<AnyObject>,
    allow_at: Rect,
    deny_at: Rect,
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

unsafe fn put_question(title: &str, text: &str, limit: Duration) -> Question {
    unsafe {
        let width = PANEL_WIDTH - TEXT_LEFT - MARGIN;
        let (heading, heading_high) = label(title, 13.0, true, width);
        let (body, body_high) = label(text, 12.0, false, width);
        let scrolls = body_high > LONGEST_TEXT;
        let shown = body_high.min(LONGEST_TEXT);
        let high = MARGIN * 3.0 + BUTTON.h + shown + 8.0 + heading_high + 6.0;
        let screen: *mut AnyObject = msg_send![class("NSScreen"), mainScreen];
        let free: Rect = msg_send![screen, visibleFrame];
        let frame = rect(
            free.origin.x + free.size.w - PANEL_WIDTH - 14.0,
            free.origin.y + free.size.h - high - 14.0,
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
        let _: () = msg_send![&*panel, setLevel: 1001isize];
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
        let deny_at = Rect {
            origin: Point {
                x: PANEL_WIDTH - MARGIN - BUTTON.w,
                y: MARGIN,
            },
            size: BUTTON,
        };
        let allow_at = Rect {
            origin: Point {
                x: deny_at.origin.x - 8.0 - BUTTON.w,
                y: MARGIN,
            },
            size: BUTTON,
        };
        let deny = button(&deny_title(limit), deny_at);
        let allow = button("Allow", allow_at);
        let _: () = msg_send![&*allow, setEnabled: Bool::NO];
        let _: () = msg_send![view, addSubview: &*deny];
        let _: () = msg_send![view, addSubview: &*allow];
        let _: () = msg_send![&*panel, orderFrontRegardless];
        Question {
            panel,
            allow,
            deny,
            allow_at,
            deny_at,
        }
    }
}

fn by_person(event: *mut AnyObject) -> bool {
    let cg: CGEventRef = unsafe { msg_send![event, CGEvent] };
    !cg.is_null() && {
        let read = |field| unsafe { CGEventGetIntegerValueField(cg, field) };
        from_person(read(SOURCE_STATE_FIELD), read(USER_DATA_FIELD))
    }
}

unsafe fn ask(id: u64, title: &str, text: &str, limit: Duration) -> (bool, bool) {
    let start = Instant::now();
    let over = || ABORTED.load(Ordering::SeqCst) >= id || start.elapsed() > limit;
    if over() {
        return (false, false);
    }
    unsafe {
        let app: *mut AnyObject = msg_send![class("NSApplication"), sharedApplication];
        let q = put_question(title, text, limit);
        let mut calm_since = Instant::now();
        let mut clicks = Clicks::default();
        let mut answer = None;
        while answer.is_none() && !over() {
            answer = objc2::rc::autoreleasepool(|_| {
                let may_allow = calm_since.elapsed() > ALLOW_AFTER;
                let _: () = msg_send![&*q.allow, setEnabled: Bool::new(may_allow)];
                let left = deny_title(limit.saturating_sub(start.elapsed()));
                let _: () = msg_send![&*q.deny, setTitle: &*ns_string(&left)];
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
                let on = [(Button::Allow, &q.allow_at), (Button::Deny, &q.deny_at)]
                    .into_iter()
                    .find(|(_, r)| holds(r, at))
                    .map(|(b, _)| b);
                let given = clicks.answer(kind, on, by_person(event), may_allow);
                if kind == MOUSE_DOWN && !may_allow {
                    calm_since = Instant::now();
                }
                for (b, view) in [(Button::Allow, &q.allow), (Button::Deny, &q.deny)] {
                    let held = Bool::new(clicks.down_on == Some(b));
                    let _: () = msg_send![&**view, highlight: held];
                }
                given
            });
        }
        let _: () = msg_send![&*q.panel, orderOut: std::ptr::null::<AnyObject>()];
        let _: () = msg_send![&*q.panel, close];
        (answer == Some(Button::Allow), answer.is_some())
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
    draw(std::io::stdin(), std::io::stdout());
    Ok(())
}

pub fn draw(input: impl Read + Send + 'static, output: impl Write + Send + 'static) {
    let _ = ANSWERS_GO_TO.set(Mutex::new(Box::new(output)));
    unsafe {
        let app: *mut AnyObject = msg_send![class("NSApplication"), sharedApplication];
        let _: Bool = msg_send![app, setActivationPolicy: 1isize];
        let process: *mut AnyObject = msg_send![class("NSProcessInfo"), processInfo];
        let awake: Retained<AnyObject> = msg_send![process, beginActivityWithOptions: AT_WORK, reason: &*ns_string("an agent may ask plunge at any time")];
        std::mem::forget(awake);
        let mask: u64 = (1 << KEY_DOWN) | (1 << 1) | (1 << 3) | (1 << 5) | (1 << 6) | (1 << 22);
        let handler = RcBlock::new(|event: *mut AnyObject| on_event(event));
        let monitor: *mut AnyObject = msg_send![class("NSEvent"), addGlobalMonitorForEventsMatchingMask: mask, handler: &*handler];
        std::mem::forget(handler);
        std::thread::spawn(|| {
            for line in BufReader::new(input).lines() {
                match line
                    .ok()
                    .and_then(|l| serde_json::from_str::<Value>(&l).ok())
                {
                    Some(v) if v["op"] == "abort" => {
                        ABORTED.fetch_max(v["id"].as_u64().unwrap_or(0), Ordering::SeqCst);
                    }
                    Some(v) => on_main(v),
                    None => continue,
                }
            }
            std::process::exit(0);
        });
        say(json!({"ready": true, "watching": !monitor.is_null()}));
        let _: () = msg_send![app, run];
    }
}

pub struct Hud {
    input: Mutex<PipeWriter>,
    child: Option<i32>,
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
            child,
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

fn unless_locked<T>(
    slot: &OnceLock<Option<T>>,
    locked: impl Fn() -> bool,
    start: impl FnOnce() -> Option<T>,
) -> Option<&T> {
    if slot.get().is_none() && locked() {
        return None;
    }
    slot.get_or_init(start).as_ref()
}

pub fn close() {
    if let Some(child) = HUD.get().and_then(Option::as_ref).and_then(|h| h.child) {
        sys::end_child(child);
    }
}

fn hud() -> Option<&'static Hud> {
    let not_now = || crate::ax::screen_locked() || !crate::ax::trusted();
    unless_locked(&HUD, not_now, Hud::start)
}

fn sign(what: &str) {
    if let Some(h) = hud()
        && let Ok(app) = WORKING_IN.lock()
    {
        let text = match what.is_empty() {
            true => app.clone(),
            false => format!("{app} · {}", crate::guard::clean(what, 60)),
        };
        h.send(json!({"op": "sign", "text": text}));
    }
}

pub fn working_in(app: &str) {
    if let Ok(mut now) = WORKING_IN.lock() {
        *now = crate::guard::clean(app, 40);
    }
    sign("");
}

pub fn looked_at(app: &str) {
    working_in(app);
    hide();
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

pub fn hide() {
    if let Some(h) = HUD.get().and_then(Option::as_ref) {
        h.send(json!({"op": "hide"}));
    }
}

pub fn listen() {
    hud();
    begin();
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

pub fn wait_for_person(in_their_app: impl Fn() -> bool, until: Instant) -> Result<(), String> {
    let start = Instant::now();
    let patience = human::patience(TAKEOVER_PATIENCE, until);
    while human_age().is_some_and(|a| a < QUIET_FOR) && in_their_app() {
        if stopped() {
            return Err("stopped: the person pressed Escape twice".into());
        }
        if start.elapsed() > patience {
            return Err("the person is using this app, so plunge stepped back and stopped here; call act again when they are done".into());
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
        File::options()
            .create(true)
            .append(true)
            .open(dir.join("dialog.lock"))
            .map_err(cannot)
    });
    match (own_file, shared) {
        (Some(own), shared) => Ok(std::iter::once(own).chain(shared.ok()).collect()),
        (None, shared) => shared.map(|s| vec![s]),
    }
}

fn only_dialog(file: File, until: Instant) -> Result<File, String> {
    while unsafe { flock(file.as_raw_fd(), LOCK_NOW) } != 0 {
        if given_up() || Instant::now() >= until {
            return Err("not done: another plunge dialog was still open on this Mac; tell the person, then send this line again".into());
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    Ok(file)
}

pub fn confirm(title: &str, text: &str, until: Instant) -> Result<Answer, String> {
    let h = hud().ok_or("no screen to ask on (the HUD could not start)")?;
    let _turns = turns()?
        .into_iter()
        .map(|file| only_dialog(file, until))
        .collect::<Result<Vec<File>, String>>()?;
    let start = Instant::now();
    let start_wait = human::patience(START_WAIT, until);
    while !h.ready.load(Ordering::SeqCst) {
        if given_up() || start.elapsed() > start_wait {
            return Err("the HUD did not come up to ask the person".into());
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    let id = h.asks.fetch_add(1, Ordering::SeqCst) + 1;
    let limit = human::patience(CONFIRM_WAIT, until);
    h.send(json!({"op": "confirm", "id": id, "title": title, "text": text, "limit_ms": limit.as_millis() as u64}));
    let rx = h.answers.lock().map_err(|_| "the HUD broke")?;
    let answer = answer_to(id, &rx, Instant::now() + limit, given_up);
    if answer == Ok(Answer::Silent) {
        h.send(json!({"op": "abort", "id": id}));
    }
    answer
}

fn answer_to(
    id: u64,
    rx: &Receiver<(u64, bool)>,
    until: Instant,
    stopped: impl Fn() -> bool,
) -> Result<Answer, String> {
    while Instant::now() < until && !stopped() {
        match rx.recv_timeout(Duration::from_millis(100)) {
            Ok((got, ok)) if got == id && Instant::now() < until => {
                return Ok(if ok { Answer::Allowed } else { Answer::Denied });
            }
            Err(RecvTimeoutError::Disconnected) => {
                return Err("not done: plunge's dialog went away before anyone answered; restart plunge (the MCP server)".into());
            }
            _ => continue,
        }
    }
    Ok(Answer::Silent)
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
    fn the_deny_button_counts_down() {
        assert_eq!(deny_title(Duration::from_millis(59_200)), "Deny (60)");
        assert_eq!(deny_title(Duration::ZERO), "Deny (0)");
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
        let slot = OnceLock::new();
        assert!(unless_locked(&slot, || true, || Some(1)).is_none());
        assert!(slot.get().is_none(), "the refusal was kept");
        assert_eq!(unless_locked(&slot, || false, || Some(1)), Some(&1));
        assert_eq!(unless_locked(&slot, || true, || None), Some(&1));
    }

    #[test]
    fn only_a_whole_click_of_the_person_on_one_button_answers() {
        let click = |down: (Option<Button>, bool), up: (Option<Button>, bool), may_allow| {
            let mut clicks = Clicks::default();
            assert_eq!(clicks.answer(MOUSE_DOWN, down.0, down.1, may_allow), None);
            clicks.answer(MOUSE_UP, up.0, up.1, may_allow)
        };
        let (allow, deny) = (Some(Button::Allow), Some(Button::Deny));
        assert_eq!(click((allow, true), (allow, true), true), allow);
        assert_eq!(click((deny, true), (deny, true), false), deny);
        for (down, up, may_allow) in [
            ((allow, true), (allow, true), false),
            ((allow, false), (allow, true), true),
            ((allow, true), (allow, false), true),
            ((deny, true), (allow, true), true),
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
        tx.send((1, true)).unwrap();
        assert_eq!(answer_to(2, &rx, soon(250), || false), Ok(Answer::Silent));
        tx.send((1, true)).unwrap();
        tx.send((3, false)).unwrap();
        assert_eq!(answer_to(3, &rx, soon(1000), || false), Ok(Answer::Denied));
        tx.send((4, true)).unwrap();
        assert_eq!(answer_to(4, &rx, soon(1000), || false), Ok(Answer::Allowed));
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
