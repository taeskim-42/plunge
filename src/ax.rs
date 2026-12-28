use crate::cf::{self, Cf};
use crate::ffi::*;
use crate::guard;
use crate::hud;
use crate::risky::{APART, IDENTIFIER};
use crate::sight::{self, View};
use crate::sys;
use crate::tab::Hold;
use crate::vision;
use std::cell::{Cell, OnceCell, RefCell};
use std::collections::{HashMap, VecDeque};
use std::ffi::c_void;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

const ATTRS: [&str; 12] = [
    "AXRole",
    "AXTitle",
    "AXDescription",
    "AXValue",
    "AXIdentifier",
    "AXEnabled",
    "AXFocused",
    "AXChildren",
    "AXSubrole",
    "AXPosition",
    "AXSize",
    "AXSelected",
];
const MAX_NODES: usize = 3000;
const IN_VIEW_THEN_IN_PAGE_ORDER: u64 = 2;
const TEXT_BUDGET: usize = 6000;
const MAX_DEPTH: usize = 40;
const OFFSPACE_BUDGET: Duration = Duration::from_millis(300);
const INVALID_ELEMENT: i32 = -25202;
const NO_ANSWER_IN_TIME: i32 = -25204;
const NOT_OFFERED: i32 = -25206;
const NEAR_DEPTH: usize = 3;
const CARD_DEPTH: usize = 10;
const CARD_NODES: usize = 300;
const NEAR_NODES: usize = 40;
pub const GONE: &str = "that element is gone (the window or page changed since you saw it), so nothing was done; observe again for current numbers";
const WEB_WAKE: Duration = Duration::from_millis(1500);
const NEWS_TAKE: Duration = Duration::from_millis(80);
const HIT_ASKS: usize = 6;
const FRONT_WAIT: Duration = Duration::from_millis(1500);
const TAKES_PRESSES_AFTER: Duration = Duration::from_millis(500);
const TREE_REBUILT: Duration = Duration::from_millis(300);
const STEADY_LOOKS: usize = 4;
const WAKE_NODES: usize = 2000;
const PRESS_READY: Duration = Duration::from_secs(3);
const FIRST_WINDOW: Duration = Duration::from_secs(2);
const YOUNG: Duration = Duration::from_secs(10);
const FRAME_NODES: usize = 200;
const APPLES_CALCULATOR: &str = "Apple (com.apple.calculator)";
const A_PAUSE: Duration = Duration::from_secs(3);
const DIALOG_SUBROLES: [&str; 3] = ["AXDialog", "AXSystemDialog", "AXFloatingWindow"];
const FILE_WINDOWS: [&str; 2] = ["open-panel", "save-panel"];

#[derive(Clone)]
pub struct Node {
    pub index: usize,
    pub number: usize,
    pub depth: usize,
    pub role: String,
    pub label: String,
    pub value: String,
    pub ident: String,
    pub enabled: bool,
    pub focused: bool,
    pub chosen: bool,
    pub visible: bool,
    pub in_web: bool,
    pub page: Option<Cf>,
    pub parent: Option<usize>,
    pub masked: bool,
    pub el: Cf,
}

type Rect = (f64, f64, f64, f64);

struct Words {
    texts: [String; 4],
    shown: String,
}

impl Words {
    fn line(&self) -> String {
        self.texts.join(" ")
    }

    fn pieces(&self) -> String {
        let [title, about, ident, help] = &self.texts;
        let ident = format!("{IDENTIFIER}{ident}");
        [title, about, &ident, help, &self.shown]
            .map(String::as_str)
            .join(&APART.to_string())
    }
}

pub struct PressWords {
    pub line: String,
    pub pieces: String,
}

impl PressWords {
    fn of(own: &Words, name: &str, below: &[String], above: &[Words]) -> PressWords {
        let line = [own.line(), name.to_string()]
            .into_iter()
            .chain(above.iter().map(Words::line))
            .collect::<Vec<_>>()
            .join(" ");
        let pieces = [own.pieces(), name.to_string()]
            .into_iter()
            .chain(below.iter().cloned())
            .chain(above.iter().map(Words::pieces))
            .collect::<Vec<_>>()
            .join(&APART.to_string());
        PressWords { line, pieces }
    }

    pub fn risky(&self, known: &str) -> Option<&'static str> {
        crate::risky::word_in(&format!("{known} {}", self.line))
            .or_else(|| guard::risky_word(&format!("{known}{APART}{}", self.pieces)))
    }
}

#[derive(Default)]
pub struct Loading {
    says_so: bool,
    hints: Vec<((i64, i64), u64)>,
}

impl Loading {
    pub fn since(&self, before: &Loading) -> bool {
        let new_here = |(at, now): &((i64, i64), u64)| {
            before.hints.iter().any(|(a, _)| a == at)
                && !before.hints.iter().any(|(_, was)| was == now)
        };
        (self.says_so && !before.says_so) || self.hints.iter().any(new_here)
    }
}

type Seen<'a> = (&'a str, &'a str, &'a str, bool, bool);

pub fn row_of(item: Seen) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    item.hash(&mut h);
    h.finish()
}

#[derive(Clone, Default)]
pub struct PageRows {
    pub rows: Vec<u64>,
    pub cut: bool,
}

impl PageRows {
    pub fn differing(&self, other: &PageRows) -> std::collections::HashSet<usize> {
        self.rows
            .iter()
            .zip(&other.rows)
            .enumerate()
            .filter(|(_, (a, b))| a != b)
            .map(|(i, _)| i)
            .collect()
    }

    pub fn count_changed(&self, other: &PageRows) -> bool {
        !self.cut && !other.cut && self.rows.len() != other.rows.len()
    }

    pub fn moved_from(&self, base: &PageRows, ticking: &std::collections::HashSet<usize>) -> bool {
        self.count_changed(base) || self.differing(base).iter().any(|i| !ticking.contains(i))
    }
}

fn overlaps(a: Rect, b: Rect) -> bool {
    a.0 < b.0 + b.2 && b.0 < a.0 + a.2 && a.1 < b.1 + b.3 && b.1 < a.1 + a.3
}

pub type Rows = Vec<(usize, String)>;

#[derive(Clone)]
pub struct Snapshot {
    pub nodes: Vec<Node>,
    pub took: Duration,
    pub slow_reads: usize,
    pub cut: bool,
}

fn budget() -> Duration {
    let ms = std::env::var("PLUNGE_SNAPSHOT_MS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(300);
    Duration::from_millis(ms)
}

#[derive(Clone)]
pub struct Written {
    pub field: Cf,
    pub label: String,
    pub place: PlaceOfAnElement,
    pub left_there: Option<u64>,
}

#[derive(Clone)]
pub struct PlaceOfAnElement {
    page: Option<Cf>,
    window: Option<u32>,
}

impl PlaceOfAnElement {
    pub fn is(&self, other: &PlaceOfAnElement) -> bool {
        match (&self.page, &other.page) {
            (Some(a), Some(b)) => cf::same(a, b),
            (None, None) => self.window.is_some() && self.window == other.window,
            _ => false,
        }
    }
}

pub struct App {
    pub pid: i32,
    pub path: String,
    el: Cf,
    attrs: Cf,
    offspace: RefCell<Vec<Cf>>,
    window: RefCell<Option<String>>,
    fronted: Cell<Option<Instant>>,
    hold: RefCell<Option<Hold>>,
    pub pressed_tab: RefCell<Option<Cf>>,
    pub opened: RefCell<Vec<Hold>>,
    pub known_values: RefCell<Vec<(Cf, u64)>>,
    looked_at: Cell<bool>,
    pub written: RefCell<Vec<Written>>,
    pub file_asked_by: RefCell<Option<String>>,
    signer: OnceCell<Option<String>>,
    saves_drawing: OnceCell<bool>,
    pub has_no_window_for_a_page: RefCell<Option<(Instant, Vec<u32>)>>,
    restore_manual: bool,
    restore_enhanced: bool,
}

const TOO_SHORT_TO_LOOK_UP: u64 = 0xff_ffff;
const DIGITS_OF_A_CODE: usize = 4;

pub fn marks<'a>(rows: impl Iterator<Item = (&'a str, usize, &'a str, &'a str)>) -> Vec<u64> {
    use std::hash::{Hash, Hasher};
    let named = |role: &str, label: &str| match role {
        "text" => label.chars().count().to_string(),
        _ if label.chars().filter(|c| c.is_numeric()).count() >= DIGITS_OF_A_CODE => {
            label.replace(char::is_numeric, "0")
        }
        _ => label.to_string(),
    };
    rows.scan(
        IN_VIEW_THEN_IN_PAGE_ORDER,
        |shape, (role, depth, label, ident)| {
            let mut h = std::collections::hash_map::DefaultHasher::new();
            (*shape, role, depth).hash(&mut h);
            *shape = h.finish();
            let mut h = std::collections::hash_map::DefaultHasher::new();
            (*shape, named(role, label), ident).hash(&mut h);
            Some(h.finish() & TOO_SHORT_TO_LOOK_UP)
        },
    )
    .collect()
}

pub fn stale(saved: &[u64], now: &[u64], used: &[usize]) -> Vec<usize> {
    used.iter()
        .copied()
        .filter(|&i| saved.get(i).is_none() || saved.get(i) != now.get(i))
        .collect()
}

#[derive(Clone, Debug, PartialEq)]
pub enum Sel {
    Index(usize),
    Ident(String),
    Label(String),
    New(usize),
}

impl std::fmt::Display for Sel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Sel::Index(n) => write!(f, "#{n}"),
            Sel::Ident(name) => write!(f, "@{name}"),
            Sel::Label(text) => write!(f, "{:?}", guard::clean(text, 60)),
            Sel::New(n) => write!(f, "new:{n}"),
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Want {
    Press,
    Text,
    Any,
}

type WindowId = unsafe extern "C" fn(CFTypeRef, *mut u32) -> AXError;

const NO_SUCH_ELEMENT: i32 = -25202;
const NO_ANSWER: i32 = -25204;
const A_BUSY_APP_TAKES: Duration = Duration::from_millis(100);

fn has_ended(error: i32, took: Duration) -> bool {
    error == NO_SUCH_ELEMENT || (error == NO_ANSWER && took < A_BUSY_APP_TAKES)
}

fn is_too_busy(error: i32, took: Duration) -> bool {
    error == NO_ANSWER && !has_ended(error, took)
}

fn asks_for_its_role(el: &Cf) -> (i32, Duration) {
    let key = cf::string("AXRole");
    let mut out: CFTypeRef = std::ptr::null();
    let start = Instant::now();
    let error = unsafe { AXUIElementCopyAttributeValue(el.raw(), key.raw(), &mut out) };
    drop(Cf::owned(out));
    (error, start.elapsed())
}

pub fn gone(el: &Cf) -> bool {
    let (error, took) = asks_for_its_role(el);
    has_ended(error, took)
}

pub type Frame = (f64, f64, f64, f64);

fn read(el: &Cf, name: &str) -> Option<Cf> {
    let key = cf::string(name);
    let mut out: CFTypeRef = std::ptr::null();
    let err = unsafe { AXUIElementCopyAttributeValue(el.raw(), key.raw(), &mut out) };
    (err == 0).then(|| Cf::owned(out)).flatten()
}

pub fn text(el: &Cf, name: &str) -> String {
    let value = read(el, name).and_then(|v| cf::text(v.raw()));
    value.unwrap_or_default()
}

pub fn url(el: &Cf) -> Option<String> {
    read(el, "AXURL").and_then(|v| cf::url_string(v.raw()))
}

pub fn children(el: &Cf) -> Vec<Cf> {
    let kids = read(el, "AXChildren").map(|c| App::elements(c.raw()));
    kids.unwrap_or_default()
}

pub fn tab_around(button: &Cf) -> Option<Cf> {
    let parent = read(button, "AXParent").filter(|p| cf::is_element(p.raw()))?;
    let is_a_tab = text(&parent, "AXSubrole") == "AXTabButton";
    is_a_tab.then_some(parent)
}

const TEXT_FIELDS: [&str; 3] = ["AXTextField", "AXTextArea", "AXComboBox"];

pub struct FieldOfAPage {
    pub page: String,
    pub secret: bool,
}

pub struct MenuItem {
    pub el: Cf,
    pub title: String,
    pub enabled: bool,
    pub key: String,
    pub key_with: f64,
    pub opens_more: bool,
}

pub enum Under {
    Nothing,
    AControl,
    AField(FieldOfAPage),
}

fn element_in(of: &Cf, what: &str) -> Option<Cf> {
    read(of, what).filter(|e| cf::is_element(e.raw()))
}

pub fn field_with_the_keyboard(browser: i32) -> Option<FieldOfAPage> {
    let app = Cf::owned(unsafe { AXUIElementCreateApplication(browser) })?;
    field_of_a_page(element_in(&app, "AXFocusedUIElement")?)
}

fn field_of_a_page(field: Cf) -> Option<FieldOfAPage> {
    const PARENTS_AT_MOST: usize = 200;
    if !TEXT_FIELDS.contains(&text(&field, "AXRole").as_str()) {
        return None;
    }
    let names = [
        "AXTitle",
        "AXDescription",
        "AXPlaceholderValue",
        "AXDOMIdentifier",
    ];
    let named = names.map(|name| text(&field, name)).join(" ");
    let secret = text(&field, "AXSubrole") == "AXSecureTextField" || guard::asks_for_a_code(&named);
    let around = std::iter::successors(Some(field), |el| element_in(el, "AXParent"));
    let pages = around.take(PARENTS_AT_MOST);
    let top = pages
        .filter(|el| text(el, "AXRole") == "AXWebArea")
        .last()?;
    let page = url(&top).unwrap_or_default();
    Some(FieldOfAPage { page, secret })
}

pub fn window_around(el: &Cf) -> Option<Cf> {
    let around = ["AXWindow", "AXTopLevelUIElement"].iter();
    let mut windows = around.filter_map(|a| read(el, a));
    windows.find(|w| cf::is_element(w.raw()))
}

pub fn words_in(window: &Cf) -> String {
    const PARTS_AT_MOST: usize = 300;
    let mut waiting = std::collections::VecDeque::from([window.clone()]);
    let mut words: Vec<String> = Vec::new();
    for _ in 0..PARTS_AT_MOST {
        let Some(el) = waiting.pop_front() else {
            break;
        };
        let says = match text(&el, "AXRole").as_str() {
            "AXStaticText" => text(&el, "AXValue"),
            "AXWebArea" => continue,
            _ => ["AXTitle", "AXDescription"].map(|a| text(&el, a)).join(" "),
        };
        let says = says.trim().to_string();
        if !says.is_empty() && !words.contains(&says) {
            words.push(says);
        }
        waiting.extend(children(&el));
    }
    words.join(" / ")
}

pub fn press(el: &Cf) -> bool {
    let name = cf::string("AXPress");
    not_in_a_permission_window(el).is_ok()
        && unsafe { AXUIElementPerformAction(el.raw(), name.raw()) } == 0
}

pub fn menu_bar(pid: i32) -> Option<Cf> {
    let app = Cf::owned(unsafe { AXUIElementCreateApplication(pid) })?;
    read(&app, "AXMenuBar").filter(|b| cf::is_element(b.raw()))
}

pub fn make_main(window: &Cf) {
    let main = cf::string("AXMain");
    unsafe { AXUIElementSetAttributeValue(window.raw(), main.raw(), kCFBooleanTrue) };
}

const A_POINT: u32 = 1;
const A_SIZE: u32 = 2;

fn set_pair(window: &Cf, name: &str, kind: u32, pair: (f64, f64)) {
    let pair = [pair.0, pair.1];
    let key = cf::string(name);
    let value = Cf::owned(unsafe { AXValueCreate(kind, pair.as_ptr().cast()) });
    if let Some(value) = value {
        unsafe { AXUIElementSetAttributeValue(window.raw(), key.raw(), value.raw()) };
    }
}

pub fn place(window: &Cf, frame: Frame) {
    let now = frame_of(window);
    if now.is_none_or(|n| (n.2, n.3) != (frame.2, frame.3)) {
        set_pair(window, "AXSize", A_SIZE, (frame.2, frame.3));
    }
    set_pair(window, "AXPosition", A_POINT, (frame.0, frame.1));
}

pub fn is_a_plain_window(window: &Cf) -> bool {
    text(window, "AXSubrole") == "AXStandardWindow"
}

pub fn uses_the_full_screen(pid: i32) -> bool {
    let used = [window_in_use(pid), browser_window_in_use(pid)];
    used.iter().flatten().any(is_full_screen)
}

pub fn is_full_screen(window: &Cf) -> bool {
    read(window, "AXFullScreen")
        .and_then(|v| cf::as_bool(v.raw()))
        .unwrap_or(false)
}

pub fn frame_of(el: &Cf) -> Option<Frame> {
    let at = read(el, "AXPosition").and_then(|v| cf::point(v.raw()))?;
    let size = read(el, "AXSize").and_then(|v| cf::size(v.raw()))?;
    Some((at.x, at.y, size.width, size.height))
}

pub fn holds((left, top, wide, high): Frame, (x, y): (f64, f64)) -> bool {
    (left..left + wide).contains(&x) && (top..top + high).contains(&y)
}

pub fn under_a_click(pid: i32, at: (f64, f64)) -> Under {
    const ANSWERS_FOR_SURE_AFTER: Duration = Duration::from_millis(40);
    const PARTS_AROUND: usize = 6;
    let Some(app) = Cf::owned(unsafe { AXUIElementCreateApplication(pid) }) else {
        return Under::AControl;
    };
    let _ = element_under(&app, at);
    std::thread::sleep(ANSWERS_FOR_SURE_AFTER);
    let around = std::iter::successors(element_under(&app, at), |el| element_in(el, "AXParent"));
    let parts: Vec<Cf> = around.take(PARTS_AROUND).collect();
    let takes_a_click = |el: &&Cf| {
        let role = short_role(&text(el, "AXRole"));
        editable(&role) || pressable(&role) && !only_lists(&role)
    };
    match parts.iter().find(takes_a_click) {
        Some(part) => field_of_a_page(part.clone()).map_or(Under::AControl, Under::AField),
        None if parts.is_empty() => Under::AControl,
        None => Under::Nothing,
    }
}

pub fn is_on(el: &Cf) -> bool {
    let value = read(el, "AXValue");
    value
        .is_some_and(|v| cf::number_f64(v.raw()) == Some(1.0) || cf::as_bool(v.raw()) == Some(true))
}

pub fn is_gone(el: &Cf) -> bool {
    let key = cf::string("AXRole");
    let mut out: CFTypeRef = std::ptr::null();
    let err = unsafe { AXUIElementCopyAttributeValue(el.raw(), key.raw(), &mut out) };
    drop(Cf::owned(out));
    err == INVALID_ELEMENT
}

pub fn frames_around(el: &Cf) -> Vec<Frame> {
    std::iter::successors(Some(el.clone()), |el| {
        read(el, "AXParent").filter(|p| cf::is_element(p.raw()))
    })
    .take(MAX_DEPTH)
    .filter_map(|el| frame_of(&el))
    .filter(|f| f.2 > 0.0 && f.3 > 0.0)
    .collect()
}

fn first_window_named(pid: i32, names: [&str; 2]) -> Option<Cf> {
    let app = Cf::owned(unsafe { AXUIElementCreateApplication(pid) })?;
    let is_a_window = |w: &Cf| cf::is_element(w.raw());
    let mut windows = names.iter().filter_map(|a| read(&app, a));
    windows.find(is_a_window)
}

pub fn window_in_use(pid: i32) -> Option<Cf> {
    first_window_named(pid, ["AXFocusedWindow", "AXMainWindow"])
}

pub fn browser_window_in_use(pid: i32) -> Option<Cf> {
    first_window_named(pid, ["AXMainWindow", "AXFocusedWindow"])
}

pub fn window_numbered(pid: i32, id: u32) -> Option<Cf> {
    let app = Cf::owned(unsafe { AXUIElementCreateApplication(pid) })?;
    let listed = read(&app, "AXWindows");
    let listed = listed.map(|w| App::elements(w.raw())).unwrap_or_default();
    let used = [window_in_use(pid), browser_window_in_use(pid)];
    let mut all = listed.into_iter().chain(used.into_iter().flatten());
    all.find(|w| window_id(w) == Some(id))
}

pub fn window_id(el: &Cf) -> Option<u32> {
    if !cf::is_element(el.raw()) {
        return None;
    }
    let ask = sys::symbol("_AXUIElementGetWindow")
        .map(|p| unsafe { std::mem::transmute::<*mut c_void, WindowId>(p) })?;
    let mut id = 0;
    (unsafe { ask(el.raw(), &mut id) } == 0 && id != 0).then_some(id)
}

pub fn screen_locked() -> bool {
    let Some(session) = Cf::owned(unsafe { CGSessionCopyCurrentDictionary() }) else {
        return false;
    };
    let key = cf::string("CGSSessionScreenIsLocked");
    cf::as_bool(unsafe { CFDictionaryGetValue(session.raw(), key.raw()) }).unwrap_or(false)
}

pub const LOCKED: &str = "the Mac screen is locked; unlock it and plunge can act again";

fn acts_as_if_off() -> bool {
    std::env::var("PLUNGE_ACCESSIBILITY").is_ok_and(|v| v == "off")
}

pub fn trusted() -> bool {
    !acts_as_if_off() && unsafe { AXIsProcessTrusted() }
}

pub fn ask_for_trust() -> bool {
    if acts_as_if_off() {
        eprintln!("plunge: this is where macOS would be asked for Accessibility");
        return false;
    }
    let key = cf::string("AXTrustedCheckOptionPrompt");
    cf::dict(&[(key.raw(), unsafe { kCFBooleanTrue })])
        .is_some_and(|options| unsafe { AXIsProcessTrustedWithOptions(options.raw()) })
}

pub fn lists_a_window(pid: i32) -> bool {
    let Some(el) = Cf::owned(unsafe { AXUIElementCreateApplication(pid) }) else {
        return false;
    };
    let key = cf::string("AXWindows");
    let mut out: CFTypeRef = std::ptr::null();
    let err = unsafe { AXUIElementCopyAttributeValue(el.raw(), key.raw(), &mut out) };
    Cf::owned(out).is_some_and(|w| err == 0 && !cf::items(w.raw()).is_empty())
}

pub fn front_process() -> Option<(ProcessSerialNumber, i32)> {
    let mut psn = ProcessSerialNumber::default();
    let mut pid = 0;
    (unsafe { GetFrontProcess(&mut psn) } == 0
        && unsafe { GetProcessPID(&psn, &mut pid) } == 0
        && pid > 0)
        .then_some((psn, pid))
}

fn kept_in_the_back(front: Option<String>) -> String {
    match front {
        Some(path) if guard::asks_for_permission(&path) => {
            guard::left_to_the_person(&path, "is open and keeps other apps in the back")
        }
        Some(path) => format!(
            "the app did not come to the front; {} is in front",
            guard::clean(&display_name(&path), 60)
        ),
        None => "the app did not come to the front".into(),
    }
}

fn pid_of(el: &Cf) -> Option<i32> {
    let mut pid = 0;
    (unsafe { AXUIElementGetPid(el.raw(), &mut pid) } == 0 && pid > 0).then_some(pid)
}

fn owner_of(el: &Cf) -> Option<String> {
    pid_of(el).and_then(sys::app_path)
}

fn element_under(from: &Cf, (x, y): (f64, f64)) -> Option<Cf> {
    let mut out: CFTypeRef = std::ptr::null();
    let err = unsafe { AXUIElementCopyElementAtPosition(from.raw(), x as f32, y as f32, &mut out) };
    let found = Cf::owned(out).filter(|_| err == 0);
    found.filter(|e| cf::is_element(e.raw()))
}

pub fn pid_at(app: Option<i32>, at: (f64, f64)) -> Option<i32> {
    let from = Cf::owned(unsafe {
        match app {
            Some(pid) => AXUIElementCreateApplication(pid),
            None => AXUIElementCreateSystemWide(),
        }
    })?;
    element_under(&from, at).as_ref().and_then(pid_of)
}

fn refuse_permission_window(owner: Option<String>, what: &str) -> Result<(), String> {
    match owner {
        Some(path) if guard::asks_for_permission(&path) => {
            Err(guard::left_to_the_person(&path, what))
        }
        Some(path) => crate::apps::may_look_into(&path),
        None => Ok(()),
    }
}

pub fn not_in_a_permission_window(el: &Cf) -> Result<(), String> {
    refuse_permission_window(owner_of(el), "is where this would have gone")
}

pub fn keys_reach_no_permission_window() -> Result<(), String> {
    let focused = Cf::owned(unsafe { AXUIElementCreateSystemWide() }).and_then(|wide| {
        let key = cf::string("AXFocusedApplication");
        let mut out: CFTypeRef = std::ptr::null();
        let err = unsafe { AXUIElementCopyAttributeValue(wide.raw(), key.raw(), &mut out) };
        Cf::owned(out).filter(|_| err == 0)
    });
    refuse_permission_window(focused.as_ref().and_then(owner_of), "has the keyboard")
}

pub fn frontmost_pid() -> Option<i32> {
    if let Some((_, pid)) = front_process() {
        return Some(pid);
    }
    let wide = Cf::owned(unsafe { AXUIElementCreateSystemWide() })?;
    let key = cf::string("AXFocusedApplication");
    let mut out: CFTypeRef = std::ptr::null();
    let err = unsafe { AXUIElementCopyAttributeValue(wide.raw(), key.raw(), &mut out) };
    let app = Cf::owned(out).filter(|_| err == 0)?;
    let mut pid = 0;
    (unsafe { AXUIElementGetPid(app.raw(), &mut pid) } == 0 && pid > 0).then_some(pid)
}

pub fn display_name(path: &str) -> String {
    let bundle = sys::bundle_of(path);
    let last = bundle.rsplit('/').next().unwrap_or(&bundle);
    last.trim_end_matches(".app").to_string()
}

fn short_role(role: &str) -> String {
    let named = match role {
        "AXButton" => "button",
        "AXTextField" => "textfield",
        "AXTextArea" => "textarea",
        "AXStaticText" => "text",
        "AXLink" => "link",
        "AXCheckBox" => "checkbox",
        "AXRadioButton" => "radio",
        "AXPopUpButton" => "popup",
        "AXComboBox" => "combobox",
        "AXMenuItem" => "menuitem",
        "AXMenuButton" => "menubutton",
        "AXScrollArea" => "scroll",
        "AXTabGroup" => "tabs",
        other => return guard::clean_ident(&other.trim_start_matches("AX").to_lowercase()),
    };
    named.to_string()
}

pub fn line_center((x, y, w, h): (f64, f64, f64, f64), line: usize, lines: usize) -> (f64, f64) {
    (x + w / 2.0, y + h * (line as f64 + 0.5) / lines as f64)
}

pub fn lines_in(label: &str) -> Vec<&str> {
    label
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect()
}

pub fn line_of(label: &str, text: &str) -> Option<(usize, usize)> {
    let lines = lines_in(label);
    let want = text.trim().to_lowercase();
    match lines.len() {
        0 | 1 => None,
        n => lines
            .iter()
            .position(|l| l.to_lowercase() == want)
            .map(|i| (i, n)),
    }
}

pub fn number_text(n: f64) -> String {
    match n.fract() == 0.0 && n.abs() < 1e15 {
        true => format!("{}", n as i64),
        false => format!("{n}"),
    }
}

pub fn toggle_state(role: &str, value: f64) -> Option<String> {
    let toggles = matches!(role, "checkbox" | "radio" | "switch" | "togglebutton");
    let word = match value {
        0.0 => "off",
        1.0 => "on",
        _ => "mixed",
    };
    toggles.then(|| word.to_string())
}

pub fn pressable(role: &str) -> bool {
    matches!(
        role,
        "button"
            | "link"
            | "checkbox"
            | "radio"
            | "popup"
            | "menuitem"
            | "menubutton"
            | "cell"
            | "row"
            | "disclosuretriangle"
    )
}

pub fn only_lists(role: &str) -> bool {
    matches!(
        role,
        "row" | "cell" | "table" | "outline" | "list" | "browser" | "scroll" | "window" | "group"
    )
}

pub fn editable(role: &str) -> bool {
    matches!(
        role,
        "textfield" | "textarea" | "combobox" | "searchfield" | "securefield"
    )
}

impl Node {
    fn shown(&self) -> bool {
        !self.label.is_empty()
            || !self.ident.is_empty()
            || pressable(&self.role)
            || editable(&self.role)
            || self.role == "window"
    }

    fn has_words(&self) -> bool {
        !(self.label.is_empty() && self.value.is_empty() && self.ident.is_empty())
    }

    pub fn key(&self) -> (String, String, String) {
        match self.ident.is_empty() {
            true => (self.role.clone(), self.label.clone(), String::new()),
            false => (self.role.clone(), String::new(), self.ident.clone()),
        }
    }

    pub fn line(&self) -> String {
        let mut s = format!("#{} {}", self.number, self.role);
        if !self.label.is_empty() {
            s += &format!(" {:?}", guard::clean(&self.label, 80));
        }
        if self.role == "securefield" {
            s += " (secret: use the secret command)";
        } else if self.masked {
            s += " value=(hidden)";
        } else if editable(&self.role) || (!self.value.is_empty() && self.value != self.label) {
            s += &format!(" value={}", guard::shown_value(&self.value, 80));
        }
        let ident = guard::clean_ident(&self.ident);
        if !ident.is_empty() {
            s += &format!(" @{ident}");
        }
        if self.chosen && self.role != "radio" {
            s += " chosen";
        }
        if self.focused {
            s += " focused";
        }
        if !self.enabled {
            s += " disabled";
        }
        s
    }

    fn fits(&self, want: Want) -> bool {
        match want {
            Want::Press => pressable(&self.role),
            Want::Text => editable(&self.role),
            Want::Any => true,
        }
    }
}

type RemoteToken = unsafe extern "C" fn(CFTypeRef) -> CFTypeRef;

fn remote_token() -> Option<RemoteToken> {
    static FOUND: OnceLock<Option<usize>> = OnceLock::new();
    let addr = (*FOUND
        .get_or_init(|| sys::symbol("_AXUIElementCreateWithRemoteToken").map(|p| p as usize)))?;
    Some(unsafe { std::mem::transmute::<usize, RemoteToken>(addr) })
}

impl App {
    pub fn new(pid: i32) -> Result<App, String> {
        if pid <= 0 {
            return Err(format!("bad pid {pid}"));
        }
        let path = sys::app_path(pid).ok_or(format!("no running process with pid {pid}"))?;
        if guard::is_plunge(&path) {
            return Err(guard::PLUNGES_OWN.into());
        }
        crate::apps::may_look_into(&path)?;
        let el = Cf::owned(unsafe { AXUIElementCreateApplication(pid) })
            .ok_or("could not reach the app")?;
        unsafe { AXUIElementSetMessagingTimeout(el.raw(), 1.0) };
        if let Some(system) = Cf::owned(unsafe { AXUIElementCreateSystemWide() }) {
            unsafe { AXUIElementSetMessagingTimeout(system.raw(), 1.0) };
        }
        let names: Vec<Cf> = ATTRS.iter().map(|a| cf::string(a)).collect();
        let attrs = cf::array(&names.iter().collect::<Vec<_>>())
            .ok_or("could not allocate the attribute list")?;
        let mut app = App {
            pid,
            path,
            el,
            attrs,
            offspace: RefCell::default(),
            window: RefCell::default(),
            fronted: Cell::default(),
            hold: RefCell::default(),
            pressed_tab: RefCell::default(),
            opened: RefCell::default(),
            known_values: RefCell::default(),
            looked_at: Cell::default(),
            written: RefCell::default(),
            file_asked_by: RefCell::default(),
            signer: OnceCell::new(),
            saves_drawing: OnceCell::new(),
            has_no_window_for_a_page: RefCell::default(),
            restore_manual: false,
            restore_enhanced: false,
        };
        let before = app
            .attr(&app.el, "AXManualAccessibility")
            .and_then(|v| cf::as_bool(v.raw()));
        let manual = cf::string("AXManualAccessibility");
        let set =
            unsafe { AXUIElementSetAttributeValue(app.el.raw(), manual.raw(), kCFBooleanTrue) };
        app.restore_manual = set == 0 && before != Some(true);
        if guard::browser(&app.path) {
            app.restore_enhanced = !app.enhanced();
            app.await_web(WEB_WAKE);
        }
        Ok(app)
    }

    pub fn only_window(&self, title: &str) {
        *self.window.borrow_mut() = Some(cf::composed(title.to_string()));
    }

    fn held_window(&self) -> Option<Cf> {
        let window = self.holds().map(|h| h.window().clone())?;
        (self.role_of(&window).as_deref() == Some("AXWindow")).then_some(window)
    }

    pub fn named_window(&self) -> Option<Cf> {
        let title = self.window.borrow().clone()?;
        let mut listed = self.open_windows().into_iter();
        listed.find(|w| self.text_of(w, "AXTitle").starts_with(&title))
    }

    fn chosen_window(&self) -> Option<Cf> {
        match self.window.borrow().is_some() {
            true => self.named_window(),
            false => self.held_window(),
        }
    }

    pub fn window_of_its_menus(&self) -> Option<Cf> {
        let window = |name| {
            self.attr(&self.el, name)
                .filter(|w| cf::is_element(w.raw()))
        };
        window("AXMainWindow").or_else(|| window("AXFocusedWindow"))
    }

    pub fn window_shown(&self) -> Option<hud::Spot> {
        let w = self
            .chosen_window()
            .or_else(|| self.attr(&self.el, "AXFocusedWindow"))
            .or_else(|| self.attr(&self.el, "AXMainWindow"))?;
        let window = window_id(&w)?;
        let p = self
            .attr(&w, "AXPosition")
            .and_then(|v| cf::point(v.raw()))?;
        let s = self.attr(&w, "AXSize").and_then(|v| cf::size(v.raw()))?;
        Some(hud::Spot {
            window,
            at: (p.x, p.y),
            size: (s.width, s.height),
        })
    }

    pub fn spot(&self, el: &Cf) -> Option<hud::Spot> {
        Some(hud::Spot {
            window: window_id(el)?,
            at: self.center(el)?,
            size: (0.0, 0.0),
        })
    }

    fn chosen_is_main(&self) -> bool {
        self.chosen_window().is_none_or(|w| {
            self.attr(&w, "AXMain")
                .and_then(|v| cf::as_bool(v.raw()))
                .unwrap_or(false)
        })
    }

    pub fn needs_the_front(&self, instead: &str) -> Result<(), String> {
        if self.frontmost() && self.chosen_is_main() {
            return Ok(());
        }
        let name = guard::clean(&display_name(&self.path), 60);
        if self.frontmost() && self.holds().is_some() {
            return Err(format!(
                "plunge's page is not in the window of {name} that is in front, and this step works only in front, so nothing was done. {instead}"
            ));
        }
        let other = front_process()
            .filter(|(_, pid)| *pid != self.pid)
            .and_then(|(_, pid)| sys::app_path(pid))
            .map(|p| format!(" ({} is in front)", guard::clean(&display_name(&p), 60)))
            .unwrap_or_default();
        Err(format!(
            "{name} is in the back{other}, and this step works only in front. plunge does not bring an app forward by itself, so nothing was done. {instead} Only if the person wants {name} in front, put the line front before this one; plunge then asks them first."
        ))
    }

    fn enhanced(&self) -> bool {
        self.attr(&self.el, "AXEnhancedUserInterface")
            .and_then(|v| cf::as_bool(v.raw()))
            .unwrap_or(false)
    }

    pub fn hold_full_access(&self) {
        if guard::browser(&self.path) && !self.enhanced() {
            let enhanced = cf::string("AXEnhancedUserInterface");
            unsafe { AXUIElementSetAttributeValue(self.el.raw(), enhanced.raw(), kCFBooleanTrue) };
        }
    }

    pub fn reconnect_web(&self, page_unseen: bool) {
        let may_be_drawn = || {
            let window = browser_window_in_use(self.pid);
            window.is_none_or(|w| sight::of(self, &w) == View::Seen)
        };
        if guard::browser(&self.path) && (page_unseen && may_be_drawn() || !self.enhanced()) {
            self.await_web(WEB_WAKE);
        }
    }

    fn wake_tree(&self, start: Instant, limit: Duration) {
        let mut stack = vec![self.el.clone()];
        let mut walked = 0;
        while let Some(el) = stack.pop() {
            walked += 1;
            if walked > WAKE_NODES || start.elapsed() > limit || sys::cancelled() {
                break;
            }
            let _ = self.attr(&el, "AXRole");
            if let Some(kids) = self.attr(&el, "AXChildren") {
                stack.extend(Self::elements(kids.raw()));
            }
        }
    }

    fn await_web(&self, limit: Duration) {
        let start = Instant::now();
        loop {
            self.hold_full_access();
            if self.snapshot().page_node().is_some() || start.elapsed() > limit {
                break;
            }
            self.wake_tree(start, limit);
            std::thread::sleep(Duration::from_millis(60));
        }
        while start.elapsed() < limit + PRESS_READY {
            self.hold_full_access();
            let snap = self.snapshot();
            match snap
                .nodes
                .iter()
                .find(|n| n.in_web && matches!(n.role.as_str(), "button" | "link"))
            {
                Some(n) if !self.can_press(&n.el) => std::thread::sleep(Duration::from_millis(60)),
                _ => break,
            }
        }
    }

    fn attr(&self, el: &Cf, name: &str) -> Option<Cf> {
        read(el, name)
    }

    pub fn window_with(&self, id: u32) -> Option<Cf> {
        let is_it = |w: &Cf| window_id(w) == Some(id);
        let listed = self.open_windows().into_iter().find(is_it);
        listed.or_else(|| self.windows_on_other_spaces().into_iter().find(is_it))
    }

    pub fn browser_windows(&self) -> Vec<Cf> {
        let mut found = self.open_windows();
        found.retain(|w| self.role_of(w).as_deref() == Some("AXWindow"));
        if vision::windows_owned(self.pid).len() > found.len() {
            let away = self.windows_on_other_spaces();
            let new = |w: &Cf| !found.iter().any(|f| cf::same(f, w));
            let away: Vec<Cf> = away.into_iter().filter(new).collect();
            found.extend(away);
        }
        found
    }

    pub fn close_button(&self, window: &Cf) -> Option<Cf> {
        let button = self.attr(window, "AXCloseButton");
        button.filter(|b| cf::is_element(b.raw()))
    }

    pub fn open_windows(&self) -> Vec<Cf> {
        self.attr(&self.el, "AXWindows")
            .map(|w| Self::elements(w.raw()))
            .unwrap_or_default()
    }

    pub fn holds(&self) -> Option<Hold> {
        self.hold.borrow().clone()
    }

    pub fn hold(&self, tab: Option<Hold>) {
        *self.hold.borrow_mut() = tab;
    }

    fn text_of(&self, el: &Cf, name: &str) -> String {
        self.attr(el, name)
            .and_then(|v| cf::text(v.raw()))
            .unwrap_or_default()
    }

    pub fn fresh_text(&self, el: &Cf) -> String {
        self.texts(el).join(" ")
    }

    pub fn texts(&self, el: &Cf) -> [String; 4] {
        ["AXTitle", "AXDescription", "AXIdentifier", "AXHelp"].map(|a| self.text_of(el, a))
    }

    fn words_of(&self, el: &Cf) -> Words {
        Words {
            texts: self.texts(el),
            shown: match self.text_of(el, "AXRole") == "AXStaticText" {
                true => self.text_of(el, "AXValue"),
                false => String::new(),
            },
        }
    }

    pub fn name_parts(&self, el: &Cf) -> [String; 4] {
        let shown = match self.text_of(el, "AXRole") == "AXStaticText" {
            true => self.text_of(el, "AXValue"),
            false => String::new(),
        };
        let [title, about, help] =
            ["AXTitle", "AXDescription", "AXHelp"].map(|a| self.text_of(el, a));
        [title, about, help, shown]
    }

    fn named(&self, el: &Cf) -> String {
        let parts = self.name_parts(el);
        let once = |(i, part): &(usize, &String)| !part.is_empty() && !parts[..*i].contains(part);
        let said: Vec<&str> = parts
            .iter()
            .enumerate()
            .filter(once)
            .map(|(_, part)| part.as_str())
            .collect();
        said.join(" ")
    }

    pub fn name_of(&self, el: &Cf) -> String {
        let own = self.named(el);
        match own.trim().is_empty() {
            true => self.below(el, |e| self.named(e)).join(" "),
            false => own,
        }
    }

    fn parents(&self, el: &Cf) -> impl Iterator<Item = Cf> {
        let parent = |e: &Cf| self.attr(e, "AXParent").filter(|p| cf::is_element(p.raw()));
        std::iter::successors(parent(el), move |p| parent(p))
    }

    pub fn web_names(&self, el: &Cf) -> (String, String) {
        let marked = |e: &Cf| {
            let classes = self.attr(e, "AXDOMClassList");
            let classes: Vec<String> = classes
                .iter()
                .flat_map(|c| cf::items(c.raw()))
                .filter_map(cf::text)
                .collect();
            format!(
                "{} {}",
                self.text_of(e, "AXDOMIdentifier"),
                classes.join(" ")
            )
        };
        let around: Vec<String> = self
            .parents(el)
            .take(NEAR_DEPTH * 2)
            .take_while(|p| self.fresh_role(p) != "webarea")
            .map(|p| marked(&p))
            .collect();
        let own = format!("{} {}", self.fresh_text(el), marked(el));
        (own, around.join(" "))
    }

    fn above(&self, el: &Cf, wanted: impl Fn(&str) -> bool) -> Vec<Words> {
        self.parents(el)
            .take(NEAR_DEPTH)
            .filter(|a| wanted(&self.fresh_role(a)))
            .map(|a| self.words_of(&a))
            .collect()
    }

    fn below(&self, el: &Cf, read: impl Fn(&Cf) -> String) -> Vec<String> {
        let mut found = Vec::new();
        let mut queue = vec![(el.clone(), 0usize)];
        let mut visited = 0;
        while let Some((e, depth)) = queue.pop() {
            visited += 1;
            if visited > NEAR_NODES {
                break;
            }
            if depth > 0 {
                found.push(read(&e));
            }
            if depth < NEAR_DEPTH {
                queue.extend(self.kids(&e).into_iter().map(|k| (k, depth + 1)));
            }
        }
        found
    }

    pub fn holds_a_control(&self, el: &Cf) -> bool {
        let mut queue = vec![(el.clone(), 0usize)];
        let mut visited = 0;
        while let Some((e, depth)) = queue.pop() {
            visited += 1;
            if visited > CARD_NODES || depth > 0 && pressable(&self.fresh_role(&e)) {
                return true;
            }
            if depth < CARD_DEPTH {
                queue.extend(self.kids(&e).into_iter().map(|k| (k, depth + 1)));
            }
        }
        false
    }

    pub fn names_inside(&self, el: &Cf) -> String {
        let read = |e: &Cf| match self.text_of(e, "AXRole") == "AXStaticText" {
            true => format!("{} {}", self.fresh_text(e), self.text_of(e, "AXValue")),
            false => self.fresh_text(e),
        };
        format!("{} {}", read(el), self.below(el, read).join(" "))
    }

    pub fn press_words(&self, el: &Cf) -> PressWords {
        let holds = |role: &str| pressable(role) && !matches!(role, "row" | "cell");
        PressWords::of(
            &self.words_of(el),
            &self.name_of(el),
            &self.below(el, |e| self.words_of(e).pieces()),
            &self.above(el, holds),
        )
    }

    pub fn words_near(&self, el: &Cf) -> String {
        let read = |e: &Cf| format!("{} {}", self.fresh_text(e), self.text_of(e, "AXValue"));
        [
            vec![read(el)],
            self.below(el, read),
            self.above(el, pressable).iter().map(Words::line).collect(),
        ]
        .concat()
        .join(" ")
    }

    fn kids(&self, el: &Cf) -> Vec<Cf> {
        self.attr(el, "AXChildren")
            .map(|c| Self::elements(c.raw()))
            .unwrap_or_default()
    }

    fn roles_below(&self, el: &Cf) -> Vec<String> {
        self.kids(el)
            .iter()
            .filter_map(|k| self.role_of(k))
            .collect()
    }

    pub fn file_panel(&self) -> Option<Cf> {
        self.attr(&self.el, "AXWindows")
            .map(|w| Self::elements(w.raw()))
            .unwrap_or_default()
            .iter()
            .flat_map(|w| self.kids(w))
            .find(|k| {
                self.role_of(k).as_deref() == Some("AXSheet") && {
                    let below = self.roles_below(k);
                    below.iter().any(|r| r == "AXSplitGroup")
                        && !below.iter().any(|r| r == "AXButton")
                }
            })
    }

    fn asks_for_a_choice(&self, w: &Cf) -> bool {
        let has = |button: &str| {
            self.attr(w, button)
                .is_some_and(|b| cf::is_element(b.raw()))
        };
        self.text_of(w, "AXRole") == "AXSheet"
            || DIALOG_SUBROLES.contains(&self.text_of(w, "AXSubrole").as_str())
            || FILE_WINDOWS.contains(&self.text_of(w, "AXIdentifier").as_str())
            || has("AXDefaultButton") && has("AXCancelButton")
    }

    pub fn in_a_file_window(&self, el: Option<&Cf>) -> bool {
        let looks_like_one = |w: &Cf| {
            FILE_WINDOWS.contains(&self.text_of(w, "AXIdentifier").as_str())
                || self.asks_for_a_choice(w)
                    && self.roles_below(w).iter().any(|r| r == "AXSplitGroup")
        };
        let its_window = el
            .and_then(|e| self.attr(e, "AXTopLevelUIElement"))
            .filter(|w| cf::is_element(w.raw()));
        match its_window {
            Some(w) => {
                looks_like_one(&w)
                    || self
                        .parents(&w)
                        .take(NEAR_DEPTH)
                        .any(|p| looks_like_one(&p))
            }
            None => self
                .attr(&self.el, "AXWindows")
                .is_some_and(|w| Self::elements(w.raw()).iter().any(looks_like_one)),
        }
    }

    pub fn path_box_open(&self, panel: &Cf) -> bool {
        self.roles_below(panel).iter().any(|r| r == "AXSheet")
    }

    pub fn alive(&self, el: &Cf) -> bool {
        self.role_of(el).is_some()
    }

    pub fn shows_plain_text(&self, el: &Cf) -> bool {
        match self.role_of(el) {
            Some(_) => {
                self.fresh_role(el) != "securefield" && !self.value_text(el).trim().is_empty()
            }
            None => !gone(el),
        }
    }

    pub fn fresh_role(&self, el: &Cf) -> String {
        match self.text_of(el, "AXSubrole").as_str() {
            "AXSecureTextField" => "securefield".into(),
            "AXSearchField" => "searchfield".into(),
            _ => short_role(&self.text_of(el, "AXRole")),
        }
    }

    pub fn is_dialog_default(&self, el: &Cf) -> bool {
        let Some(top) = self
            .attr(el, "AXTopLevelUIElement")
            .filter(|t| cf::is_element(t.raw()))
        else {
            return false;
        };
        self.asks_for_a_choice(&top)
            && self
                .attr(&top, "AXDefaultButton")
                .is_some_and(|d| cf::same(&d, el))
    }

    pub fn value_text(&self, el: &Cf) -> String {
        self.attr(el, "AXValue")
            .and_then(|v| cf::text(v.raw()).or_else(|| cf::number_f64(v.raw()).map(number_text)))
            .unwrap_or_default()
    }

    pub fn window_around(&self, el: &Cf) -> Option<u32> {
        let around = self
            .attr(el, "AXWindow")
            .filter(|w| cf::is_element(w.raw()));
        around.as_ref().map_or_else(|| window_id(el), window_id)
    }

    pub fn all_selected(&self, el: &Cf) -> bool {
        let value = self.value_text(el);
        !value.is_empty() && self.text_of(el, "AXSelectedText") == value
    }

    pub fn shows_a_selection(&self, el: &Cf) -> bool {
        !self.text_of(el, "AXSelectedText").is_empty()
    }

    pub fn has_focus(&self, el: &Cf) -> bool {
        self.focused_element().is_some_and(|f| cf::same(&f, el))
    }

    pub fn default_button(&self) -> Option<(Cf, bool)> {
        let window = self
            .attr(&self.el, "AXFocusedWindow")
            .filter(|w| cf::is_element(w.raw()))?;
        let sheet = self
            .kids(&window)
            .into_iter()
            .find(|c| self.text_of(c, "AXRole") == "AXSheet");
        let holder = sheet.unwrap_or(window);
        let in_dialog = self.asks_for_a_choice(&holder);
        self.attr(&holder, "AXDefaultButton")
            .filter(|b| cf::is_element(b.raw()))
            .map(|b| (b, in_dialog))
    }

    pub fn signer(&self) -> Option<String> {
        sys::verified_signer(self.pid)
    }

    pub fn nothing_to_lose(&self) -> bool {
        let signer = self.signer.get_or_init(|| self.signer());
        signer.as_deref() == Some(APPLES_CALCULATOR)
    }

    pub fn menus(&self) -> Vec<MenuItem> {
        const MENU_OF_THE_MAC: usize = 1;
        let bar = self
            .attr(&self.el, "AXMenuBar")
            .filter(|b| cf::is_element(b.raw()));
        let all = bar.map(|b| self.menu_items(&b)).unwrap_or_default();
        all.into_iter().skip(MENU_OF_THE_MAC).collect()
    }

    pub fn inside_the_menu(&self, item: &MenuItem) -> Vec<MenuItem> {
        let menus = self.kids(&item.el).into_iter();
        let mut items: Vec<MenuItem> = menus.flat_map(|m| self.menu_items(&m)).collect();
        items.retain(|i| !i.title.is_empty());
        items
    }

    fn menu_items(&self, menu: &Cf) -> Vec<MenuItem> {
        let one = |el: Cf| MenuItem {
            title: self.text_of(&el, "AXTitle"),
            enabled: self
                .attr(&el, "AXEnabled")
                .is_none_or(|v| cf::as_bool(v.raw()) != Some(false)),
            key: self.text_of(&el, "AXMenuItemCmdChar"),
            key_with: self
                .number_of(&el, "AXMenuItemCmdModifiers")
                .unwrap_or_default(),
            opens_more: !self.kids(&el).is_empty(),
            el,
        };
        self.kids(menu).into_iter().map(one).collect()
    }

    pub fn menu_open(&self) -> bool {
        let chosen = |item: &Cf| {
            self.attr(item, "AXSelected")
                .is_some_and(|v| cf::as_bool(v.raw()) == Some(true))
        };
        let bar = self
            .attr(&self.el, "AXMenuBar")
            .filter(|b| cf::is_element(b.raw()));
        bar.is_some_and(|b| self.kids(&b).iter().any(chosen)) || vision::floats_a_window(self.pid)
    }

    pub fn windows_open(&self) -> Option<Vec<Cf>> {
        let listed = self.attr(&self.el, "AXWindows")?;
        let mut windows = Self::elements(listed.raw());
        windows.extend(self.windows_in_use());
        Some(windows)
    }

    pub fn opened_a_window(&self, before: &[Cf]) -> bool {
        let is_a_dialog = |w: &Cf| DIALOG_SUBROLES.contains(&self.text_of(w, "AXSubrole").as_str());
        let is_new = |w: &Cf| !before.iter().any(|b| cf::same(b, w));
        let mut asking = self.windows_open().unwrap_or_default();
        asking.retain(is_a_dialog);
        asking.iter().chain(&self.windows_in_use()).any(is_new)
    }

    pub fn dialog_open(&self) -> bool {
        let Some(windows) = self.attr(&self.el, "AXWindows") else {
            return true;
        };
        let windows = Self::elements(windows.raw());
        windows.is_empty()
            || windows.iter().any(|w| {
                DIALOG_SUBROLES.contains(&self.text_of(w, "AXSubrole").as_str())
                    || self.roles_below(w).iter().any(|r| r == "AXSheet")
            })
    }

    pub fn loading_marks(&self) -> Loading {
        use std::hash::{Hash, Hasher};
        let mut marks = Loading::default();
        if !guard::browser(&self.path) {
            return marks;
        }
        let mut stack = self.roots();
        let mut read = 0;
        while let Some(el) = stack.pop() {
            read += 1;
            let role = self.role_of(&el).unwrap_or_default();
            if read > FRAME_NODES || role == "AXWebArea" {
                continue;
            }
            if self
                .text_of(&el, "AXIdentifier")
                .contains("IsPageLoaded=false")
            {
                marks.says_so = true;
            }
            let hint = match role.as_str() {
                "AXButton" => self.attr(&el, "AXCustomContent"),
                _ => None,
            };
            if let Some(bytes) = hint.and_then(|c| cf::data_bytes(c.raw())) {
                let at = self
                    .attr(&el, "AXPosition")
                    .and_then(|v| cf::point(v.raw()))
                    .map_or((0, 0), |p| (p.x as i64, p.y as i64));
                let mut h = std::collections::hash_map::DefaultHasher::new();
                bytes.hash(&mut h);
                marks.hints.push((at, h.finish()));
            }
            stack.extend(self.kids(&el));
        }
        marks
    }

    pub fn focused_element(&self) -> Option<Cf> {
        self.attr(&self.el, "AXFocusedUIElement")
            .filter(|e| cf::is_element(e.raw()))
    }

    pub fn pages_around(&self, el: &Cf) -> Option<Vec<Option<String>>> {
        const PARENTS_AT_MOST: usize = 400;
        let mut pages = Vec::new();
        let mut cur = el.clone();
        for _ in 0..PARENTS_AT_MOST {
            if self.text_of(&cur, "AXRole") == "AXWebArea" {
                let url = self.attr(&cur, "AXURL");
                pages.push(url.and_then(|u| cf::url_string(u.raw())));
            }
            let parent = self.attr(&cur, "AXParent");
            match parent.filter(|p| cf::is_element(p.raw())) {
                Some(parent) => cur = parent,
                None => return Some(pages),
            }
        }
        None
    }

    pub fn top_page_url(&self, el: &Cf) -> Option<String> {
        let mut cur = el.clone();
        let mut top: Option<Option<String>> = None;
        for _ in 0..120 {
            if self.text_of(&cur, "AXRole") == "AXWebArea" {
                top = Some(
                    self.attr(&cur, "AXURL")
                        .and_then(|u| cf::url_string(u.raw())),
                );
            }
            match self
                .attr(&cur, "AXParent")
                .filter(|p| cf::is_element(p.raw()))
            {
                Some(parent) => cur = parent,
                None => break,
            }
        }
        top.flatten()
    }

    pub fn page_url(&self, el: &Cf) -> Option<String> {
        self.web_url(el).flatten()
    }

    pub fn is_enabled(&self, el: &Cf) -> bool {
        self.attr(el, "AXEnabled")
            .and_then(|v| cf::as_bool(v.raw()))
            .unwrap_or(true)
    }

    pub fn row_of(&self, el: &Cf) -> Option<Cf> {
        const CELLS_BETWEEN: usize = 4;
        let is_a_row = |e: &Cf| self.text_of(e, "AXRole") == "AXRow";
        let around = self.parents(el).take(CELLS_BETWEEN);
        std::iter::once(el.clone()).chain(around).find(is_a_row)
    }

    pub fn choose_row(&self, row: &Cf) -> Result<(), String> {
        const TAKES_IT: Duration = Duration::from_millis(600);
        const NOT_TAKEN: &str = "the app did not take the choice of that row, so another one may still be chosen; observe and look";
        not_in_a_permission_window(row)?;
        let holds_rows = |e: &Cf| {
            let role = self.text_of(e, "AXRole");
            matches!(role.as_str(), "AXTable" | "AXOutline" | "AXList")
        };
        let list = self.parents(row).take(3).find(holds_rows);
        let list = list.ok_or("that row lies in no list that plunge knows")?;
        let (all, only) = (cf::string("AXSelectedRows"), cf::array(&[row]));
        let only = only.ok_or(NOT_TAKEN)?;
        unsafe { AXUIElementSetAttributeValue(list.raw(), all.raw(), only.raw()) };
        let is_the_only_one = || {
            let chosen = self.attr(&list, "AXSelectedRows");
            let chosen = chosen.map(|c| Self::elements(c.raw())).unwrap_or_default();
            matches!(chosen.as_slice(), [one] if cf::same(one, row))
        };
        let start = Instant::now();
        while !is_the_only_one() {
            if start.elapsed() > TAKES_IT {
                return Err(NOT_TAKEN.into());
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        self.focus(&list);
        Ok(())
    }

    pub fn chosen_rows(&self) -> Vec<String> {
        const PARTS_AROUND: usize = 6;
        let Some(focus) = self.focused_element() else {
            return Vec::new();
        };
        let around = self.parents(&focus).take(PARTS_AROUND);
        let mut rows = std::iter::once(focus.clone()).chain(around).map(|e| {
            let chosen = |name| {
                let chosen = self.attr(&e, name).map(|c| Self::elements(c.raw()));
                chosen.filter(|c| !c.is_empty())
            };
            chosen("AXSelectedRows")
                .or_else(|| chosen("AXSelectedChildren"))
                .unwrap_or_default()
        });
        let rows = rows.find(|r| !r.is_empty()).unwrap_or_default();
        rows.iter().map(|r| self.words_of_a_row(r)).collect()
    }

    fn words_of_a_row(&self, row: &Cf) -> String {
        const PARTS_READ: usize = 40;
        let mut waiting = vec![row.clone()];
        let mut words: Vec<String> = Vec::new();
        for _ in 0..PARTS_READ {
            let Some(part) = waiting.pop() else { break };
            let is_secret = self.text_of(&part, "AXSubrole") == "AXSecureTextField";
            let said = ["AXTitle", "AXDescription", "AXValue"].map(|n| self.text_of(&part, n));
            let new = said.into_iter().filter(|w| !w.trim().is_empty());
            for word in new.filter(|_| !is_secret) {
                if !words.contains(&word) {
                    words.push(word);
                }
            }
            waiting.extend(self.kids(&part).into_iter().rev());
        }
        match words.is_empty() {
            true => format!(
                "#{}",
                self.number_of(row, "AXIndex").unwrap_or_default() + 1.0
            ),
            false => words.join(" "),
        }
    }

    pub fn list_that_opened(&self, item: &Cf) -> Option<Cf> {
        let is_one = |e: &Cf| self.text_of(e, "AXRole") == "AXPopUpButton";
        self.parents(item).take(2).find(is_one)
    }

    pub fn in_a_row(&self, el: &Cf) -> bool {
        self.parents(el)
            .take(3)
            .map(|p| self.fresh_role(&p))
            .find(|role| pressable(role))
            .is_some_and(|role| matches!(role.as_str(), "row" | "cell"))
    }

    pub fn can_press(&self, el: &Cf) -> bool {
        let mut out: CFTypeRef = std::ptr::null();
        if unsafe { AXUIElementCopyActionNames(el.raw(), &mut out) } != 0 {
            return true;
        }
        Cf::owned(out).is_none_or(|names| {
            cf::items(names.raw())
                .into_iter()
                .any(|n| cf::as_string(n).as_deref() == Some("AXPress"))
        })
    }

    pub fn hits(&self, point: (f64, f64), el: &Cf) -> bool {
        let mut sure = 0;
        for _ in 0..HIT_ASKS {
            sure = match self.answers_at(point, el) {
                true => sure + 1,
                false => 0,
            };
            if sure == 2 {
                return true;
            }
            std::thread::sleep(Duration::from_millis(30));
        }
        false
    }

    fn answers_at(&self, point: (f64, f64), el: &Cf) -> bool {
        let mut cur = self.element_at(point);
        for _ in 0..12 {
            match cur {
                Some(c) if cf::same(&c, el) => return true,
                Some(c) => {
                    cur = self
                        .attr(&c, "AXParent")
                        .filter(|p| cf::is_element(p.raw()))
                }
                None => return false,
            }
        }
        false
    }

    pub fn path_up_to(&self, node: &Cf, from: Cf) -> Option<Vec<Cf>> {
        let mut path = Vec::new();
        let mut cur = Some(from);
        for _ in 0..12 {
            let c = cur?;
            if cf::same(&c, node) {
                return Some(path);
            }
            cur = self
                .attr(&c, "AXParent")
                .filter(|p| cf::is_element(p.raw()));
            path.push(c);
        }
        None
    }

    pub fn line_point(&self, el: &Cf, line: usize, lines: usize) -> Option<(f64, f64)> {
        let p = self
            .attr(el, "AXPosition")
            .and_then(|v| cf::point(v.raw()))?;
        let s = self.attr(el, "AXSize").and_then(|v| cf::size(v.raw()))?;
        (s.width > 0.0 && s.height > 0.0 && line < lines)
            .then(|| line_center((p.x, p.y, s.width, s.height), line, lines))
    }

    pub fn center(&self, el: &Cf) -> Option<(f64, f64)> {
        let p = self
            .attr(el, "AXPosition")
            .and_then(|v| cf::point(v.raw()))?;
        let s = self.attr(el, "AXSize").and_then(|v| cf::size(v.raw()))?;
        (s.width > 0.0 && s.height > 0.0).then(|| (p.x + s.width / 2.0, p.y + s.height / 2.0))
    }

    pub fn frontmost(&self) -> bool {
        match front_process() {
            Some((_, pid)) => pid == self.pid,
            None => self
                .attr(&self.el, "AXFrontmost")
                .is_some_and(|v| unsafe { CFEqual(v.raw(), kCFBooleanTrue) }),
        }
    }

    pub fn on_top(&self) -> bool {
        let chosen = self.chosen_window().and_then(|w| window_id(&w));
        self.frontmost()
            && vision::top_window().is_some_and(|(owner, id)| {
                owner == self.pid && chosen.is_none_or(|wanted| wanted == id)
            })
    }

    pub fn focus(&self, el: &Cf) {
        let key = cf::string("AXFocused");
        unsafe { AXUIElementSetAttributeValue(el.raw(), key.raw(), kCFBooleanTrue) };
    }

    pub fn is_on_this_desktop(&self, el: &Cf) -> bool {
        window_id(el).is_some_and(|w| vision::layer_on_screen(w).is_some())
    }

    pub fn just_fronted(&self) {
        self.fronted.set(Some(Instant::now()));
    }

    pub fn ready_to_press(&self, el: &Cf) {
        if self.fronted.get().is_none() && self.can_press(el) {
            return;
        }
        let fresh = self.fronted.take();
        if let Some(at) = fresh {
            std::thread::sleep(TAKES_PRESSES_AFTER.saturating_sub(at.elapsed()));
        }
        let wanted = match fresh {
            Some(_) => STEADY_LOOKS,
            None => 1,
        };
        let start = Instant::now();
        let mut steady = 0;
        while steady < wanted && start.elapsed() < PRESS_READY {
            if guard::browser(&self.path) && !self.enhanced() {
                self.hold_full_access();
                steady = 0;
                std::thread::sleep(TREE_REBUILT);
                continue;
            }
            steady = match self.can_press(el) {
                true => steady + 1,
                false => 0,
            };
            if steady < wanted {
                std::thread::sleep(Duration::from_millis(60));
            }
        }
    }

    pub fn bring_to_front(&self, until: Instant) -> Result<(), String> {
        if self.on_top() {
            return Ok(());
        }
        let a_pause = until.min(Instant::now() + A_PAUSE);
        let _ = crate::human::wait_quiet(crate::human::Input::Any, a_pause);
        crate::human::wait_quiet(crate::human::Input::Keyboard, until)?;
        if crate::hud::stopped() || sys::cancelled() {
            return Err(crate::hud::who_stopped());
        }
        let key = cf::string("AXFrontmost");
        unsafe { AXUIElementSetAttributeValue(self.el.raw(), key.raw(), kCFBooleanTrue) };
        if let Some(window) = self
            .chosen_window()
            .or_else(|| self.attr(&self.el, "AXMainWindow"))
            .or_else(|| self.attr(&self.el, "AXFocusedWindow"))
        {
            let _ = self.perform(&window, "AXRaise");
        }
        let start = Instant::now();
        while !self.frontmost() {
            if start.elapsed() > FRONT_WAIT {
                return Err(kept_in_the_back(frontmost_pid().and_then(sys::app_path)));
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        self.just_fronted();
        std::thread::sleep(Duration::from_millis(120));
        Ok(())
    }

    pub fn element_at(&self, at: (f64, f64)) -> Option<Cf> {
        element_under(&self.el, at)
    }

    pub fn web_url(&self, el: &Cf) -> Option<Option<String>> {
        let mut cur = el.clone();
        for _ in 0..80 {
            if self.text_of(&cur, "AXRole") == "AXWebArea" {
                return Some(
                    self.attr(&cur, "AXURL")
                        .and_then(|u| cf::url_string(u.raw())),
                );
            }
            cur = self
                .attr(&cur, "AXParent")
                .filter(|p| cf::is_element(p.raw()))?;
        }
        None
    }

    pub fn has_open_window(&self) -> bool {
        let windows = self.attr(&self.el, "AXWindows");
        windows.is_some_and(|w| !cf::items(w.raw()).is_empty())
            || !self.windows_on_other_spaces().is_empty()
    }

    pub fn probe(&self) -> String {
        let away = self.windows_on_other_spaces().len();
        let listed = self.attr(&self.el, "AXWindows");
        let none = listed.is_some_and(|w| {
            let mut roles = Self::elements(w.raw())
                .into_iter()
                .map(|w| self.role_of(&w));
            roles.all(|r| r.as_deref() != Some("AXWindow"))
        });
        if (none || !crate::vision::has_any_window(self.pid)) && away == 0 {
            return format!(
                "{} is running but has no open window (the command open gives it one)",
                display_name(&self.path)
            );
        }
        ["AXWindows", "AXChildren", "AXMainWindow", "AXFocusedWindow"]
            .iter()
            .map(|name| {
                let n = self.attr(&self.el, name).map(|h| cf::items(h.raw()).len());
                format!(
                    "{name}: {}",
                    n.map_or("unreadable".into(), |n| format!("{n} items"))
                )
            })
            .collect::<Vec<_>>()
            .join("; ")
            + &format!("; windows on other Spaces: {away}")
    }

    fn elements(raw: CFTypeRef) -> Vec<Cf> {
        cf::items(raw)
            .into_iter()
            .filter(|r| cf::is_element(*r))
            .filter_map(Cf::retained)
            .collect()
    }

    fn roots(&self) -> Vec<Cf> {
        let listed: Vec<Cf> = self
            .attr(&self.el, "AXWindows")
            .map(|w| Self::elements(w.raw()))
            .unwrap_or_default()
            .into_iter()
            .filter(|w| self.role_of(w).as_deref() == Some("AXWindow"))
            .collect();
        if let Some(title) = self.window.borrow().as_deref() {
            return listed
                .into_iter()
                .filter(|w| self.text_of(w, "AXTitle").starts_with(title))
                .collect();
        }
        if self.holds().is_some_and(|h| gone(h.window())) {
            return Vec::new();
        }
        let is_a_dialog = |w: &Cf| DIALOG_SUBROLES.contains(&self.text_of(w, "AXSubrole").as_str());
        let is_listed = |h: &Cf| listed.iter().any(|w| cf::same(w, h));
        let in_use = self.windows_in_use();
        let main = self.held_window().or_else(|| in_use.first().cloned());
        if let Some(away) = main.clone().filter(|w| !is_listed(w)) {
            let others = in_use.into_iter().filter(|w| !cf::same(w, &away));
            let dialogs: Vec<Cf> = others.filter(is_a_dialog).collect();
            return std::iter::once(away).chain(dialogs).collect();
        }
        if !listed.is_empty() {
            let main = main.or_else(|| listed.first().cloned());
            let is_main = |w: &Cf| main.as_ref().is_some_and(|f| cf::same(f, w));
            let mut shown = listed;
            shown.retain(|w| is_main(w) || is_a_dialog(w));
            return shown;
        }
        let cached = self.offspace.borrow().clone();
        if !cached.is_empty() && cached.iter().all(|w| self.attr(w, "AXRole").is_some()) {
            return cached;
        }
        let found = self.windows_on_other_spaces();
        *self.offspace.borrow_mut() = found.clone();
        found
    }

    fn windows_in_use(&self) -> Vec<Cf> {
        let mut found: Vec<Cf> = Vec::new();
        for name in ["AXFocusedWindow", "AXMainWindow"] {
            let window = self.attr(&self.el, name);
            let window = window.filter(|w| cf::is_element(w.raw()));
            let window = window.filter(|w| self.role_of(w).as_deref() == Some("AXWindow"));
            let another = |w: &Cf| !found.iter().any(|f| cf::same(f, w));
            if let Some(w) = window.filter(another) {
                found.push(w);
            }
        }
        found
    }

    fn role_of(&self, el: &Cf) -> Option<String> {
        self.attr(el, "AXRole").and_then(|r| cf::as_string(r.raw()))
    }

    fn token_element(&self, id: u64) -> Option<Cf> {
        let create = remote_token()?;
        let mut token = [0u8; 20];
        token[..4].copy_from_slice(&self.pid.to_le_bytes());
        token[8..12].copy_from_slice(&0x636f_636fu32.to_le_bytes());
        token[12..].copy_from_slice(&id.to_le_bytes());
        let data = Cf::owned(unsafe { CFDataCreate(std::ptr::null(), token.as_ptr(), 20) })?;
        Cf::owned(unsafe { create(data.raw()) }).filter(|e| cf::is_element(e.raw()))
    }

    fn windows_on_other_spaces(&self) -> Vec<Cf> {
        let mut found = self.windows_in_use();
        if found.len() >= vision::windows_owned(self.pid).len() && !found.is_empty() {
            return found;
        }
        let start = Instant::now();
        let more = (0u64..2000)
            .take_while(|_| start.elapsed() < OFFSPACE_BUDGET && !sys::cancelled())
            .filter_map(|id| self.token_element(id))
            .filter(|el| self.role_of(el).as_deref() == Some("AXWindow"));
        for window in more {
            if !found.iter().any(|f| cf::same(f, &window)) {
                found.push(window);
            }
        }
        found
    }

    fn read(&self, el: &Cf, slow: &mut usize) -> Option<(Vec<CFTypeRef>, Vec<Cf>)> {
        let mut out: CFTypeRef = std::ptr::null();
        let err = unsafe {
            AXUIElementCopyMultipleAttributeValues(el.raw(), self.attrs.raw(), 0, &mut out)
        };
        if let Some(held) = (err == 0).then(|| Cf::owned(out)).flatten() {
            return Some((cf::items(held.raw()), vec![held]));
        }
        *slow += 1;
        let each: Vec<Option<Cf>> = ATTRS.iter().map(|a| self.attr(el, a)).collect();
        each.iter().any(Option::is_some).then(|| {
            let raws = each
                .iter()
                .map(|v| v.as_ref().map_or(std::ptr::null(), Cf::raw))
                .collect();
            (raws, each.into_iter().flatten().collect())
        })
    }

    pub fn snapshot(&self) -> Snapshot {
        self.read_with_news(self.roots())
    }

    pub fn first_look(&self) -> Snapshot {
        let start = Instant::now();
        let seen_before = self.looked_at.replace(true);
        loop {
            let snap = self.snapshot();
            let young = sys::age(self.pid).is_none_or(|a| a < YOUNG);
            let may_come = match snap.nodes.is_empty() {
                true => young,
                false => !seen_before && snap.shows_only_windows(),
            };
            if !may_come || start.elapsed() > FIRST_WINDOW || screen_locked() || sys::cancelled() {
                return snap;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }

    pub fn place_of(&self, el: &Cf) -> PlaceOfAnElement {
        PlaceOfAnElement {
            page: self.page_root(el),
            window: window_id(el),
        }
    }

    pub fn page_root(&self, inside: &Cf) -> Option<Cf> {
        std::iter::successors(Some(inside.clone()), |el| {
            self.attr(el, "AXParent")
                .filter(|p| cf::is_element(p.raw()))
        })
        .take(MAX_DEPTH * 2)
        .filter(|el| self.role_of(el).as_deref() == Some("AXWebArea"))
        .last()
    }

    pub fn page_snapshot(&self, root: &Cf) -> Snapshot {
        self.read_with_news(vec![root.clone()])
    }

    pub fn draws_only_what_is_seen(&self) -> bool {
        const DRAWS_ALWAYS: &str = "--disable-backgrounding-occluded-windows";
        let decided = || {
            let args = sys::process_args(self.pid).unwrap_or_default();
            guard::chromium(&self.path) && !args.iter().any(|a| a == DRAWS_ALWAYS)
        };
        *self.saves_drawing.get_or_init(decided)
    }

    pub fn is_unseen(&self, part: &Cf) -> bool {
        let is_hidden = |w| vision::the_screen_sleeps() || sight::of_window(w) != View::Seen;
        let nobody_sees_it = || self.window_around(part).is_some_and(is_hidden);
        self.draws_only_what_is_seen() && nobody_sees_it()
    }

    pub fn is_surely_unseen(&self, part: &Cf) -> bool {
        let window = self.window_around(part);
        self.is_unseen(part) && !window.is_some_and(sight::shows_only_a_corner)
    }

    fn read_with_news(&self, roots: Vec<Cf>) -> Snapshot {
        let seen = self.walk(roots.clone());
        let page = seen.page_node();
        if !page.is_some_and(|page| self.is_unseen(&page.el)) {
            return seen;
        }
        seen.parts_to_ask().iter().for_each(ask_for_news);
        std::thread::sleep(NEWS_TAKE);
        self.walk(roots)
    }

    fn shows_an_app_kept_out(&self, el: &Cf) -> bool {
        let another = pid_of(el).filter(|pid| *pid != self.pid);
        let program = another.and_then(sys::app_path);
        program.is_some_and(|p| crate::apps::may_look_into(&p).is_err())
    }

    fn walk(&self, roots: Vec<Cf>) -> Snapshot {
        let start = Instant::now();
        let limit = budget();
        let mut nodes = Vec::new();
        let mut slow_reads = 0;
        let mut cut = false;
        type Item = (Cf, usize, Option<Rect>, Option<Cf>, Option<usize>);
        let mut stack: Vec<Item> = roots
            .into_iter()
            .rev()
            .map(|w| (w, 0, None, None, None))
            .collect();
        let mut later: VecDeque<Vec<Item>> = VecDeque::new();
        let mut out_of_view = false;
        let mut met = cf::Met::default();
        loop {
            if stack.is_empty() {
                (stack, out_of_view) = (later.pop_front().unwrap_or_default(), true);
            }
            let Some((el, depth, view, page, parent)) = stack.pop() else {
                break;
            };
            if !met.for_the_first_time(&el) || self.shows_an_app_kept_out(&el) {
                continue;
            }
            if nodes.len() >= MAX_NODES || start.elapsed() > limit || sys::cancelled() {
                cut = true;
                break;
            }
            let Some((vals, _held)) = self.read(&el, &mut slow_reads) else {
                let (error, took) = asks_for_its_role(&el);
                cut |= is_too_busy(error, took);
                continue;
            };
            let text = |i: usize| vals.get(i).and_then(|&v| cf::text(v)).unwrap_or_default();
            let flag = |i: usize| vals.get(i).and_then(|&v| cf::as_bool(v));
            let role = match text(8).as_str() {
                "AXSecureTextField" => "securefield".to_string(),
                "AXSearchField" => "searchfield".to_string(),
                _ => short_role(&text(0)),
            };
            let value = match text(3) {
                t if t.is_empty() => vals
                    .get(3)
                    .and_then(|&v| cf::number_f64(v).or_else(|| cf::as_bool(v).map(f64::from)))
                    .map(|n| toggle_state(&role, n).unwrap_or_else(|| number_text(n)))
                    .or_else(|| {
                        let date = vals.get(3).and_then(|&v| cf::absolute_time(v));
                        date.map(cf::date_text)
                    })
                    .unwrap_or_default(),
                t => t,
            };
            let label = [text(1), text(2)]
                .into_iter()
                .find(|s| !s.is_empty())
                .unwrap_or_else(|| {
                    if role == "text" {
                        value.clone()
                    } else {
                        String::new()
                    }
                });
            let origin = vals.get(9).and_then(|&v| cf::point(v));
            let size = vals.get(10).and_then(|&v| cf::size(v));
            let rect = origin.zip(size).map(|(o, s)| (o.x, o.y, s.width, s.height));
            let view = view.or(rect);
            let visible = match (rect, view) {
                (Some(r), Some(v)) if r.2 > 0.0 || r.3 > 0.0 => overlaps(r, v),
                _ => true,
            };
            if depth < MAX_DEPTH {
                let kids = vals.get(7).map(|&v| Self::elements(v)).unwrap_or_default();
                let below = page
                    .clone()
                    .or_else(|| (role == "webarea").then(|| el.clone()));
                let me = Some(nodes.len());
                let kids = kids.into_iter().rev();
                let kids = kids.map(|k| (k, depth + 1, view, below.clone(), me));
                match visible || out_of_view {
                    true => stack.extend(kids),
                    false => later.extend(Some(kids.collect::<Vec<_>>()).filter(|k| !k.is_empty())),
                }
            }
            nodes.push(Node {
                index: nodes.len(),
                number: nodes.len(),
                depth,
                role,
                label,
                value,
                ident: text(4),
                enabled: flag(5).unwrap_or(true),
                focused: flag(6).unwrap_or(false),
                chosen: flag(11).unwrap_or(false),
                visible,
                in_web: page.is_some(),
                page,
                parent,
                masked: false,
                el,
            });
        }
        Snapshot {
            nodes,
            took: start.elapsed(),
            slow_reads,
            cut,
        }
    }

    pub fn perform(&self, el: &Cf, action: &str) -> Result<(), String> {
        match self.act(el, action)? {
            true => Ok(()),
            false => Err(format!("that element does not offer {action}")),
        }
    }

    pub fn press(&self, el: &Cf) -> Result<bool, String> {
        self.act(el, "AXPress")
    }

    fn act(&self, el: &Cf, action: &str) -> Result<bool, String> {
        not_in_a_permission_window(el)?;
        let name = cf::string(action);
        match unsafe { AXUIElementPerformAction(el.raw(), name.raw()) } {
            0 => Ok(true),
            NOT_OFFERED => Ok(false),
            INVALID_ELEMENT => Err(GONE.into()),
            NO_ANSWER_IN_TIME => Err(format!(
                "the app did not answer {action} in time, so it may have worked or not; observe before doing it again"
            )),
            e => Err(format!("{action} failed (AX error {e})")),
        }
    }

    pub fn date_in(&self, el: &Cf) -> Option<f64> {
        self.attr(el, "AXValue")
            .and_then(|v| cf::absolute_time(v.raw()))
    }

    pub fn number_in(&self, el: &Cf) -> Option<f64> {
        self.number_of(el, "AXValue")
    }

    pub fn least_and_most(&self, el: &Cf) -> Option<(f64, f64)> {
        let ends = self
            .number_of(el, "AXMinValue")
            .zip(self.number_of(el, "AXMaxValue"));
        ends.filter(|(least, most)| least < most)
    }

    fn number_of(&self, el: &Cf, name: &str) -> Option<f64> {
        self.attr(el, name).and_then(|v| cf::number_f64(v.raw()))
    }

    pub fn set_text(&self, el: &Cf, text: &str, focus: bool) -> Result<(), String> {
        self.set_value(el, &cf::string(text), focus)
    }

    pub fn set_value(&self, el: &Cf, s: &Cf, focus: bool) -> Result<(), String> {
        not_in_a_permission_window(el)?;
        let value = cf::string("AXValue");
        if focus {
            self.focus(el);
        }
        unsafe {
            match AXUIElementSetAttributeValue(el.raw(), value.raw(), s.raw()) {
                0 => Ok(()),
                INVALID_ELEMENT => Err(GONE.into()),
                e => Err(format!("set value failed (AX error {e})")),
            }
        }
    }
}

impl Drop for App {
    fn drop(&mut self) {
        if self.restore_enhanced {
            let enhanced = cf::string("AXEnhancedUserInterface");
            unsafe { AXUIElementSetAttributeValue(self.el.raw(), enhanced.raw(), kCFBooleanFalse) };
        }
        if self.restore_manual {
            let manual = cf::string("AXManualAccessibility");
            unsafe { AXUIElementSetAttributeValue(self.el.raw(), manual.raw(), kCFBooleanFalse) };
        }
    }
}

pub fn ask_for_news(part: &Cf) {
    let show = cf::string("AXScrollToVisible");
    unsafe { AXUIElementPerformAction(part.raw(), show.raw()) };
}

fn view_around(page: &Cf) -> Option<Frame> {
    let frames = frames_around(page).into_iter();
    frames.reduce(|a, b| crate::tab::meet(a, b).unwrap_or(a))
}

fn lies_in(part: Frame, view: Frame) -> bool {
    let within = |at: f64, long: f64, from: f64, all: f64| at >= from && at + long <= from + all;
    within(part.0, part.2, view.0, view.2) && within(part.1, part.3, view.1, view.3)
}

pub fn in_their_old_order(places: &[usize]) -> Vec<bool> {
    let mut ends: Vec<usize> = Vec::new();
    let mut before: Vec<Option<usize>> = Vec::with_capacity(places.len());
    for (at, place) in places.iter().enumerate() {
        let long = ends.partition_point(|end| places[*end] < *place);
        before.push(long.checked_sub(1).map(|l| ends[l]));
        match ends.get_mut(long) {
            Some(end) => *end = at,
            None => ends.push(at),
        }
    }
    let mut stays = vec![false; places.len()];
    std::iter::successors(ends.last().copied(), |at| before[*at]).for_each(|at| stays[at] = true);
    stays
}

impl Snapshot {
    fn is_inside(&self, node: &Node, around: usize) -> bool {
        let mut up = std::iter::successors(node.parent, |i| self.nodes[*i].parent);
        up.any(|i| i == around)
    }

    fn parts_to_ask(&self) -> Vec<Cf> {
        const PARTS_LOOKED_AT: usize = 12;
        let pages: Vec<&Node> = self.nodes.iter().filter(|n| n.role == "webarea").collect();
        let view_of_the_first = pages.first().and_then(|first| view_around(&first.el));
        let shows = |el: &Cf, view: Option<Frame>| {
            let both = frame_of(el).zip(view);
            both.is_some_and(|(part, view)| lies_in(part, view))
        };
        let a_part_in_view = |page: &Node| {
            let view = view_around(&page.el);
            let inside = |n: &&Node| n.visible && self.is_inside(n, page.index);
            let mut parts = self.nodes.iter().filter(inside).take(PARTS_LOOKED_AT);
            parts.find(|n| shows(&n.el, view)).map(|n| n.el.clone())
        };
        let asked = pages.iter().filter_map(|page| {
            match !page.in_web || shows(&page.el, view_of_the_first) {
                true => Some(page.el.clone()),
                false => a_part_in_view(page),
            }
        });
        asked.collect()
    }

    pub fn windows(&self) -> Vec<u32> {
        let roots = self.nodes.iter().filter(|n| n.role == "window");
        roots.filter_map(|n| window_id(&n.el)).collect()
    }

    pub fn render(&self) -> String {
        self.render_with(false)
    }

    pub fn render_with(&self, offscreen_text: bool) -> String {
        let (rows, notes) = self.rows(offscreen_text);
        let lines = rows.into_iter().map(|(_, line)| line);
        lines.chain(notes).collect::<Vec<_>>().join("\n")
    }

    fn shows_only_windows(&self) -> bool {
        let is_more = |n: &&Node| n.role != "window" && n.shown();
        !self.nodes.iter().any(|n| is_more(&n))
    }

    pub fn takes_new_numbers(&mut self, used: usize) -> usize {
        for node in &mut self.nodes {
            node.number = node.index + used + 1;
        }
        used + self.nodes.len()
    }

    pub fn takes_the_numbers_of(&mut self, before: &Snapshot, used: usize) -> Option<usize> {
        let mut known: HashMap<usize, Vec<&Node>> = HashMap::new();
        for node in &before.nodes {
            known.entry(cf::hash(&node.el)).or_default().push(node);
        }
        let numbers: Vec<Option<usize>> = self
            .nodes
            .iter()
            .map(|n| {
                let alike = known.get(&cf::hash(&n.el))?;
                let same = alike.iter().find(|b| cf::same(&b.el, &n.el));
                same.map(|b| b.number)
            })
            .collect();
        let shown = self
            .nodes
            .iter()
            .zip(&numbers)
            .filter(|(n, _)| n.has_words());
        let (all, kept) = shown.fold((0, 0), |(all, kept), (_, number)| {
            (all + 1, kept + usize::from(number.is_some()))
        });
        if kept * 2 < all {
            return None;
        }
        let mut last = used;
        for (node, number) in self.nodes.iter_mut().zip(numbers) {
            node.number = number.unwrap_or_else(|| {
                last += 1;
                last
            });
        }
        Some(last)
    }

    pub fn rows(&self, offscreen_text: bool) -> (Rows, Vec<String>) {
        let budget = match offscreen_text {
            true => usize::MAX,
            false => std::env::var("PLUNGE_TEXT_BUDGET")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(TEXT_BUDGET),
        };
        let mut ancestors: Vec<(usize, &str)> = Vec::new();
        let mut text_used = 0;
        let mut text_dropped = 0;
        let mut offscreen = 0;
        let mut lines = Vec::new();
        for n in &self.nodes {
            while ancestors.last().is_some_and(|(d, _)| *d >= n.depth) {
                ancestors.pop();
            }
            let echoes_parent = n.role == "text"
                && (n.label.trim().is_empty()
                    || ancestors.iter().any(|(_, l)| l.trim() == n.label.trim()));
            ancestors.push((n.depth, &n.label));
            if !n.shown() || echoes_parent {
                continue;
            }
            let kept_offscreen = editable(&n.role)
                || matches!(
                    n.role.as_str(),
                    "button" | "checkbox" | "radio" | "popup" | "menubutton"
                );
            if !n.visible && !kept_offscreen && !offscreen_text {
                offscreen += 1;
                continue;
            }
            if n.role == "text" {
                text_used += n.label.len();
                if text_used > budget {
                    text_dropped += 1;
                    continue;
                }
            }
            lines.push((n.number, n.line()));
        }
        let mut notes = Vec::new();
        if self.cut {
            notes.push(format!(
                "(screen read stopped after {} elements to stay fast; what is visible came first; observe again before you use a number that is not listed here)",
                self.nodes.len()
            ));
        }
        if offscreen > 0 {
            notes.push(format!("({offscreen} links and text lines outside the visible area are not listed; click them by exact \"label\" without scrolling)"));
        }
        if text_dropped > 0 {
            notes.push(format!("({text_dropped} more text lines not shown; every button, link and field is listed above)"));
        }
        (lines, notes)
    }

    pub fn line_hit(&self, text: &str) -> Option<(&Node, usize, usize)> {
        let hits: Vec<(&Node, usize, usize)> = self
            .nodes
            .iter()
            .filter(|n| n.visible && pressable(&n.role))
            .filter_map(|n| line_of(&n.label, text).map(|(i, c)| (n, i, c)))
            .collect();
        match hits.as_slice() {
            [one] => Some(*one),
            _ => None,
        }
    }

    pub fn find(&self, sel: &Sel, want: Want) -> Option<&Node> {
        let pick = |pred: &dyn Fn(&Node) -> bool| {
            let hits: Vec<&Node> = self.nodes.iter().filter(|n| pred(n)).collect();
            hits.iter()
                .find(|n| n.fits(want) && n.visible)
                .or_else(|| hits.iter().find(|n| n.fits(want)))
                .or(hits.first())
                .copied()
        };
        match sel {
            Sel::Index(i) => self.nodes.iter().find(|n| n.number == *i),
            Sel::Ident(id) => {
                let shown = guard::clean_ident(id);
                pick(&|n| n.ident == *id).or_else(|| {
                    pick(&|n| !shown.is_empty() && guard::clean_ident(&n.ident) == shown)
                })
            }
            Sel::New(_) => None,
            Sel::Label(text) => {
                let t = text.to_lowercase();
                pick(&|n| n.label.to_lowercase() == t)
                    .or_else(|| pick(&|n| !n.value.is_empty() && n.value.to_lowercase() == t))
                    .or_else(|| {
                        (want == Want::Any)
                            .then(|| pick(&|n| n.label.to_lowercase().contains(&t)))
                            .flatten()
                    })
            }
        }
    }

    pub fn marks(&self) -> Vec<u64> {
        marks(
            self.nodes
                .iter()
                .map(|n| (n.role.as_str(), n.depth, n.label.as_str(), n.ident.as_str())),
        )
    }

    pub fn page_rows(&self, with_focus: bool) -> PageRows {
        PageRows {
            rows: self
                .nodes
                .iter()
                .filter(|n| n.in_web)
                .map(|n| {
                    row_of((
                        n.role.as_str(),
                        n.label.as_str(),
                        n.value.as_str(),
                        n.focused && with_focus,
                        n.enabled,
                    ))
                })
                .collect(),
            cut: self.cut,
        }
    }

    pub fn page_and_frame(&self, sel: &Sel, want: Want) -> bool {
        let Sel::Label(text) = sel else {
            return false;
        };
        let t = text.to_lowercase();
        let hits: Vec<&Node> = self
            .nodes
            .iter()
            .filter(|n| n.visible && n.fits(want) && n.label.to_lowercase() == t)
            .collect();
        hits.iter().any(|n| n.in_web) && hits.iter().any(|n| !n.in_web)
    }

    pub fn new_since(&self, before: &Snapshot, nth: usize, want: Want) -> Option<&Node> {
        let old: std::collections::HashSet<_> = before.nodes.iter().map(Node::key).collect();
        let fresh = self
            .nodes
            .iter()
            .filter(|n| !old.contains(&Node::key(n)) && n.shown());
        let mut fitting = fresh.clone().filter(|n| n.fits(want)).peekable();
        match fitting.peek() {
            Some(_) => fitting.nth(nth.checked_sub(1)?),
            None => fresh
                .filter(|n| !n.label.is_empty())
                .nth(nth.checked_sub(1)?),
        }
    }

    pub fn contains_text(&self, text: &str) -> bool {
        let t = text.to_lowercase();
        self.nodes
            .iter()
            .any(|n| n.label.to_lowercase().contains(&t) || n.value.to_lowercase().contains(&t))
    }

    pub fn page_node(&self) -> Option<&Node> {
        self.nodes
            .iter()
            .find(|n| n.role == "webarea" && n.visible)
            .or_else(|| self.nodes.iter().find(|n| n.role == "webarea"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    fn tree_marks(rows: &[(&'static str, usize, &'static str, &'static str)]) -> Vec<u64> {
        marks(rows.iter().copied())
    }

    #[test]
    fn what_stays_in_its_order_is_found() {
        assert_eq!(in_their_old_order(&[0, 1, 2]), [true; 3]);
        assert_eq!(in_their_old_order(&[]), Vec::<bool>::new());
        assert_eq!(in_their_old_order(&[0, 3, 1, 2]), [true, false, true, true]);
        let stays = in_their_old_order(&[5, 0, 1, 9, 2]);
        assert_eq!(stays.iter().filter(|s| **s).count(), 3);
    }

    #[test]
    fn a_window_without_anything_in_it_is_told_from_one_that_shows_something() {
        let bare = one("window", "Notes", "", "");
        assert!(bare.shows_only_windows());
        let mut boxed = one("window", "Notes", "", "");
        boxed.nodes.extend(one("group", "", "", "").nodes);
        assert!(
            boxed.shows_only_windows(),
            "a box without words says nothing"
        );
        boxed.nodes.extend(one("button", "New Note", "", "").nodes);
        assert!(!boxed.shows_only_windows());
    }

    #[test]
    fn a_number_stays_with_its_element_and_is_never_given_again() {
        let element = |pid: i32| Cf::owned(unsafe { AXUIElementCreateApplication(pid) }).unwrap();
        let look = |pids: &[i32]| Snapshot {
            nodes: pids
                .iter()
                .enumerate()
                .map(|(at, pid)| Node {
                    index: at,
                    number: at,
                    el: element(*pid),
                    ..one("button", "", "", "").nodes.remove(0)
                })
                .collect(),
            took: Duration::ZERO,
            slow_reads: 0,
            cut: false,
        };
        let numbers = |s: &Snapshot| s.nodes.iter().map(|n| n.number).collect::<Vec<_>>();
        let first = look(&[1_000_001, 1_000_002, 1_000_003]);
        let mut second = look(&[1_000_001, 1_000_009, 1_000_003]);
        let used = second.takes_the_numbers_of(&first, 3).unwrap();
        assert_eq!((numbers(&second), used), (vec![0, 4, 2], 4));
        let mut drawn_again = look(&[1_000_001, 2_000_002, 1_000_003]);
        drawn_again.takes_the_numbers_of(&first, 3).unwrap();
        assert_eq!(
            numbers(&drawn_again),
            [0, 4, 2],
            "the same words are not enough"
        );
        let mut third = look(&[1_000_003, 1_000_002, 1_000_001]);
        let used = third.takes_the_numbers_of(&second, used).unwrap();
        assert_eq!(
            (numbers(&third), used),
            (vec![2, 5, 0], 5),
            "#4 is not used again"
        );
        assert!(cf::same(
            &third.find(&Sel::Index(0), Want::Any).unwrap().el,
            &element(1_000_001)
        ));
    }

    #[test]
    fn a_field_belongs_to_a_button_only_in_the_same_page_or_window() {
        let element = |pid| Cf::owned(unsafe { AXUIElementCreateApplication(pid) });
        let place = |page: Option<i32>, window| PlaceOfAnElement {
            page: page.and_then(element),
            window,
        };
        assert!(place(Some(1_000_001), Some(7)).is(&place(Some(1_000_001), Some(8))));
        assert!(!place(Some(1_000_001), Some(7)).is(&place(Some(1_000_002), Some(7))));
        assert!(place(None, Some(7)).is(&place(None, Some(7))));
        assert!(!place(None, Some(7)).is(&place(None, Some(8))));
        assert!(
            !place(None, None).is(&place(None, None)),
            "unknown is not the same"
        );
        assert!(!place(Some(1_000_001), Some(7)).is(&place(None, Some(7))));
    }

    #[test]
    #[ignore = "reads, without changing anything, the browser window of a running program, also on another desktop: PLUNGE_PID=<its process number>"]
    fn a_window_on_another_desktop_is_read() {
        let pid = std::env::var("PLUNGE_PID").unwrap().parse().unwrap();
        let app = App::new(pid).unwrap();
        let listed = app.open_windows().len();
        let start = Instant::now();
        let snap = app.snapshot();
        let read_in = start.elapsed();
        let windows = app.browser_windows();
        let found_in = start.elapsed() - read_in;
        let tabs: Vec<usize> = windows
            .iter()
            .map(|w| crate::strip::look(w).tabs.len())
            .collect();
        println!(
            "{listed} windows listed; {} parts read in {read_in:?}; {} windows found in {found_in:?} with {tabs:?} tabs",
            snap.nodes.len(),
            windows.len()
        );
        assert!(!snap.nodes.is_empty() && !windows.is_empty());
    }

    #[test]
    fn one_line_of_a_menu_drawn_as_one_button_is_found_and_aimed_at() {
        let label = "미디어 등록\n미디어 설정\n변경 이력\n리뷰 활용 현황";
        assert_eq!(line_of(label, "미디어 등록"), Some((0, 4)));
        assert_eq!(line_of(label, " 변경 이력 "), Some((2, 4)));
        assert_eq!(line_of(label, "미디어"), None);
        assert_eq!(line_of("한 줄 단추", "한 줄 단추"), None);
        assert_eq!(
            line_center((1034.0, 256.0, 199.0, 132.0), 0, 4),
            (1133.5, 272.5)
        );
        assert_eq!(line_center((0.0, 0.0, 10.0, 40.0), 3, 4), (5.0, 35.0));
    }

    #[test]
    fn a_button_is_judged_by_all_its_texts_in_the_order_of_0_1_1() {
        let words = |title: &str, about: &str, ident: &str| Words {
            texts: [title, about, ident, ""].map(str::to_string),
            shown: String::new(),
        };
        for label in [
            "Schließen Sie Ihr Konto",
            "Subscription, Cancel",
            "History: Clear",
            "Cuenta: cerrar",
        ] {
            for ident in ["", "_NS:123"] {
                for own in [words(label, "", ident), words("", label, ident)] {
                    let said = PressWords::of(&own, label, &[], &[]);
                    let known = format!("{label}{APART}{IDENTIFIER}{ident}{APART}{label}");
                    assert!(said.risky(&known).is_some(), "{label} {ident:?}");
                }
            }
        }
        let own = words("", "", "");
        let inside = [words("", "Pay now", "").pieces()];
        assert_eq!(
            PressWords::of(&own, "", &inside, &[]).risky(""),
            Some("pay")
        );
        let around = [words("", "", "delete-row")];
        assert!(PressWords::of(&own, "x", &[], &around).risky("").is_some());
        assert!(
            PressWords::of(&words("Next", "", "run-panel"), "Next", &[], &[])
                .risky("")
                .is_none()
        );
    }

    #[test]
    fn a_page_that_is_busy_is_not_taken_for_one_that_was_closed() {
        let (at_once, after_a_while) = (Duration::from_micros(20), Duration::from_secs(1));
        assert!(has_ended(NO_SUCH_ELEMENT, at_once) && has_ended(NO_SUCH_ELEMENT, after_a_while));
        assert!(has_ended(NO_ANSWER, at_once) && !has_ended(NO_ANSWER, after_a_while));
        assert!(!has_ended(0, at_once) && !has_ended(-25205, at_once));
        assert!(is_too_busy(NO_ANSWER, after_a_while) && !is_too_busy(NO_ANSWER, at_once));
        assert!(!is_too_busy(NO_SUCH_ELEMENT, after_a_while) && !is_too_busy(0, after_a_while));
        let nobody = Cf::owned(unsafe { AXUIElementCreateApplication(1_000_001) }).unwrap();
        assert!(gone(&nobody));
    }

    #[test]
    fn what_keeps_an_app_in_the_back_is_named() {
        let window = "/System/Library/CoreServices/UserNotificationCenter.app/Contents/MacOS/UserNotificationCenter";
        let said = kept_in_the_back(Some(window.into()));
        assert!(
            said.contains("a permission window of macOS (UserNotificationCenter) is open")
                && said.contains("never answers it; tell the person at this Mac"),
            "{said}"
        );
        let said = kept_in_the_back(Some("/Applications/Notes.app/Contents/MacOS/Notes".into()));
        assert!(said.ends_with("Notes is in front"), "{said}");
        assert!(kept_in_the_back(None).contains("did not come to the front"));
    }

    #[test]
    fn a_permission_window_shown_inside_another_app_is_not_answered() {
        for path in [
            "/System/Library/CoreServices/AuthorizationPromptService.app/Contents/MacOS/AuthorizationPromptService",
            "/System/Library/PrivateFrameworks/LocalAuthenticationUI.framework/Versions/A/XPCServices/LocalAuthenticationRemoteService.xpc/Contents/MacOS/LocalAuthenticationRemoteService",
        ] {
            let said = refuse_permission_window(Some(path.into()), "has the keyboard").unwrap_err();
            assert!(said.contains("never answers it"), "{said}");
        }
        let chrome = "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome";
        assert!(refuse_permission_window(Some(chrome.into()), "x").is_ok());
        assert!(refuse_permission_window(None, "x").is_ok());
        let me = Cf::owned(unsafe { AXUIElementCreateApplication(std::process::id() as i32) });
        let mine = owner_of(&me.unwrap()).unwrap();
        assert_eq!(mine, sys::app_path(std::process::id() as i32).unwrap());
    }

    #[test]
    fn only_the_reload_button_changing_in_place_means_loading() {
        let hints = |h: &[((i64, i64), u64)]| Loading {
            says_so: false,
            hints: h.to_vec(),
        };
        let before = hints(&[((10, 5), 1), ((40, 5), 2)]);
        assert!(!hints(&[((10, 5), 1), ((40, 5), 2)]).since(&before));
        assert!(hints(&[((10, 5), 1), ((40, 5), 9)]).since(&before));
        assert!(!hints(&[((10, 5), 1), ((40, 5), 2), ((400, 5), 7)]).since(&before));
        assert!(
            !hints(&[((10, 5), 7), ((40, 5), 1), ((70, 5), 2)]).since(&hints(&[
                ((10, 5), 7),
                ((40, 5), 1),
                ((70, 5), 2),
                ((70, 5), 3),
            ]))
        );
        let busy = Loading {
            says_so: true,
            hints: Vec::new(),
        };
        assert!(busy.since(&Loading::default()));
        assert!(!busy.since(&busy) && !Loading::default().since(&busy));
    }

    fn one(role: &str, label: &str, value: &str, ident: &str) -> Snapshot {
        let el = Cf::owned(unsafe { AXUIElementCreateSystemWide() }).unwrap();
        Snapshot {
            nodes: vec![Node {
                index: 0,
                number: 0,
                depth: 0,
                role: role.into(),
                label: label.into(),
                value: value.into(),
                ident: ident.into(),
                enabled: true,
                focused: false,
                chosen: false,
                visible: true,
                in_web: false,
                page: None,
                parent: None,
                masked: false,
                el,
            }],
            took: Duration::ZERO,
            slow_reads: 0,
            cut: false,
        }
    }

    #[test]
    fn a_name_is_found_the_way_it_is_shown() {
        let snap = one("textarea", "", "", "First Text View");
        assert!(snap.render().contains("@FirstTextView"));
        for name in ["FirstTextView", "First Text View"] {
            assert!(
                snap.find(&Sel::Ident(name.into()), Want::Text).is_some(),
                "{name}"
            );
        }
        assert!(snap.find(&Sel::Ident("Other".into()), Want::Text).is_none());
    }

    #[test]
    fn line_breaks_in_a_value_are_shown() {
        let snap = one("textarea", "", "milk\neggs\r\nbread\tx\u{202e}y", "");
        let shown = snap.render();
        assert!(
            shown.contains(r#"value="milk\neggs\nbread\tx y""#),
            "{shown}"
        );
    }

    #[test]
    fn a_selector_is_named_as_it_was_written() {
        assert_eq!(Sel::Index(3).to_string(), "#3");
        assert_eq!(Sel::Ident("Seven".into()).to_string(), "@Seven");
        assert_eq!(Sel::Label("Save".into()).to_string(), "\"Save\"");
        assert_eq!(Sel::New(2).to_string(), "new:2");
    }

    #[test]
    fn a_number_field_reads_as_the_number_typed() {
        assert_eq!(number_text(3.0), "3");
        assert_eq!(number_text(-12.0), "-12");
        assert_eq!(number_text(2.5), "2.5");
        assert_eq!(toggle_state("incrementor", 3.0), None);
    }

    #[test]
    fn a_ticked_box_reads_differently_from_an_empty_one() {
        assert_eq!(toggle_state("checkbox", 1.0).as_deref(), Some("on"));
        assert_eq!(toggle_state("checkbox", 0.0).as_deref(), Some("off"));
        assert_eq!(toggle_state("radio", 1.0).as_deref(), Some("on"));
        assert_eq!(toggle_state("checkbox", 2.0).as_deref(), Some("mixed"));
        assert_eq!(toggle_state("slider", 1.0), None);
        let row = |v: &str| row_of(("checkbox", "전체 약관 동의하기", v, false, true));
        assert_ne!(row("off"), row("on"));
    }

    #[test]
    fn a_number_from_an_unchanged_tree_still_points_at_the_same_thing() {
        let rows = [
            ("window", 0, "Safari", ""),
            ("textfield", 1, "제목", ""),
            ("textfield", 1, "", ""),
        ];
        let then = tree_marks(&rows);
        assert_eq!(
            stale(&then, &tree_marks(&rows), &[1, 2]),
            Vec::<usize>::new()
        );
    }

    #[test]
    fn a_row_inserted_above_makes_later_numbers_stale() {
        let then = tree_marks(&[
            ("window", 0, "Safari", ""),
            ("textfield", 1, "", ""),
            ("textfield", 1, "", ""),
        ]);
        let now = tree_marks(&[
            ("window", 0, "Safari", ""),
            ("statictext", 1, "알림", ""),
            ("textfield", 1, "", ""),
            ("textfield", 1, "", ""),
        ]);
        assert_eq!(stale(&then, &now, &[0, 1, 2]), vec![1, 2]);
    }

    #[test]
    fn a_relabelled_target_is_stale_but_its_neighbours_are_not() {
        let then = tree_marks(&[
            ("window", 0, "Safari", ""),
            ("button", 1, "저장", ""),
            ("button", 1, "발행", ""),
        ]);
        let now = tree_marks(&[
            ("window", 0, "Safari", ""),
            ("button", 1, "저장", ""),
            ("button", 1, "삭제", ""),
        ]);
        assert_eq!(stale(&then, &now, &[1, 2]), vec![2]);
    }

    #[test]
    fn what_a_text_says_cannot_be_looked_up_in_the_kept_marks() {
        let code = |text| tree_marks(&[("window", 0, "Messages", ""), ("text", 1, text, "")]);
        assert_eq!(code("Your code is 482915"), code("Your code is 111111"));
        assert_ne!(code("Your code is 482915"), code("Thanks"));
        assert!(code("x").iter().all(|m| *m <= TOO_SHORT_TO_LOOK_UP));
        let button = |label| tree_marks(&[("button", 0, label, "")]);
        assert_eq!(button("Copy 482915"), button("Copy 111111"));
        assert_ne!(button("Copy 482915"), button("Send 482915"));
        assert_ne!(button("Page 41"), button("Page 42"));
    }

    #[test]
    fn a_number_past_the_end_is_stale() {
        let then = tree_marks(&[("window", 0, "a", ""), ("button", 1, "b", "")]);
        let now = tree_marks(&[("window", 0, "a", "")]);
        assert_eq!(stale(&then, &now, &[1]), vec![1]);
        assert_eq!(stale(&then, &then, &[5]), vec![5]);
    }

    fn page(items: &[Seen], cut: bool) -> PageRows {
        PageRows {
            rows: items.iter().map(|&i| row_of(i)).collect(),
            cut,
        }
    }

    #[test]
    fn a_page_moves_when_its_content_does() {
        let base = [
            ("button", "저장", "", false, true),
            ("textarea", "제목", "", false, true),
        ];
        let none = HashSet::new();
        let before = page(&base, false);
        assert!(!page(&base, false).moved_from(&before, &none));
        let mut typed = base;
        typed[1].2 = "2027 운세";
        assert!(page(&typed, false).moved_from(&before, &none));
        let mut focused = base;
        focused[1].3 = true;
        assert!(page(&focused, false).moved_from(&before, &none));
        let saved = [base[0], base[1], ("text", "임시저장 완료", "", false, true)];
        assert!(page(&saved, false).moved_from(&before, &none));
        assert!(page(&base[..1], false).moved_from(&before, &none));
    }

    #[test]
    fn a_cut_tree_is_not_a_change_by_its_length() {
        let long = [
            ("text", "a", "", false, true),
            ("text", "b", "", false, true),
            ("text", "c", "", false, true),
        ];
        let none = HashSet::new();
        let before = page(&long[..2], true);
        assert!(!page(&long, true).moved_from(&before, &none));
        assert!(!page(&long[..1], true).moved_from(&before, &none));
        let mut changed = long;
        changed[0].1 = "z";
        assert!(page(&changed, true).moved_from(&before, &none));
    }

    #[test]
    fn a_ticking_clock_is_not_a_change_but_a_new_element_is() {
        let at = |t: &'static str| {
            page(
                &[
                    ("text", t, "", false, true),
                    ("button", "저장", "", false, true),
                ],
                false,
            )
        };
        let ticking: HashSet<usize> = at("11:00:01").differing(&at("11:00:02"));
        assert_eq!(ticking, HashSet::from([0]));
        let before = at("11:00:02");
        assert!(!at("11:00:03").moved_from(&before, &ticking));
        let mut saved = at("11:00:03");
        saved
            .rows
            .push(row_of(("text", "임시저장 완료", "", false, true)));
        assert!(saved.moved_from(&before, &ticking));
        let toggled = page(
            &[
                ("text", "11:00:03", "", false, true),
                ("button", "저장", "", false, false),
            ],
            false,
        );
        assert!(toggled.moved_from(&before, &ticking));
    }
}
