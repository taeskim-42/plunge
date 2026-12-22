use crate::cf::{self, Cf};
use crate::ffi::*;
use crate::guard;
use crate::sys;
use std::cell::{Cell, RefCell};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

const ATTRS: [&str; 11] = [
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
];
const MAX_NODES: usize = 3000;
const TEXT_BUDGET: usize = 6000;
const MAX_DEPTH: usize = 40;
const OFFSPACE_BUDGET: Duration = Duration::from_millis(300);
const INVALID_ELEMENT: i32 = -25202;
const NEAR_DEPTH: usize = 3;
const NEAR_NODES: usize = 40;
pub const GONE: &str = "that element is gone (the window or page changed since you saw it), so nothing was done; observe again for current numbers";
const WEB_WAKE: Duration = Duration::from_millis(1500);
const HIT_ASKS: usize = 6;
const FRONT_WAIT: Duration = Duration::from_millis(1500);
const TAKES_PRESSES_AFTER: Duration = Duration::from_millis(500);
const TREE_REBUILT: Duration = Duration::from_millis(300);
const STEADY_LOOKS: usize = 4;
const WAKE_NODES: usize = 2000;
const PRESS_READY: Duration = Duration::from_secs(3);
const DIALOG_SUBROLES: [&str; 3] = ["AXDialog", "AXSystemDialog", "AXFloatingWindow"];

#[derive(Clone)]
pub struct Node {
    pub index: usize,
    pub depth: usize,
    pub role: String,
    pub label: String,
    pub value: String,
    pub ident: String,
    pub enabled: bool,
    pub focused: bool,
    pub visible: bool,
    pub in_web: bool,
    pub page: Option<Cf>,
    pub parent: Option<usize>,
    pub masked: bool,
    pub el: Cf,
}

type Rect = (f64, f64, f64, f64);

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

pub struct App {
    pub pid: i32,
    pub path: String,
    el: Cf,
    attrs: Cf,
    offspace: RefCell<Vec<Cf>>,
    window: RefCell<Option<String>>,
    fronted: Cell<Option<Instant>>,
    restore_manual: bool,
    restore_enhanced: bool,
}

pub fn marks<'a>(rows: impl Iterator<Item = (&'a str, usize, &'a str, &'a str)>) -> Vec<u64> {
    use std::hash::{Hash, Hasher};
    rows.scan(0u64, |shape, (role, depth, label, ident)| {
        let mut h = std::collections::hash_map::DefaultHasher::new();
        (*shape, role, depth).hash(&mut h);
        *shape = h.finish();
        let mut h = std::collections::hash_map::DefaultHasher::new();
        (*shape, label, ident).hash(&mut h);
        Some(h.finish())
    })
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

#[derive(Clone, Copy, PartialEq)]
pub enum Want {
    Press,
    Text,
    Any,
}

pub fn screen_locked() -> bool {
    let Some(session) = Cf::owned(unsafe { CGSessionCopyCurrentDictionary() }) else {
        return false;
    };
    let key = cf::string("CGSSessionScreenIsLocked");
    cf::as_bool(unsafe { CFDictionaryGetValue(session.raw(), key.raw()) }).unwrap_or(false)
}

pub const LOCKED: &str = "the Mac screen is locked; unlock it and plunge can act again";

pub fn has_window(pid: i32) -> bool {
    let Some(list) = Cf::owned(unsafe { CGWindowListCopyWindowInfo(0, 0) }) else {
        return false;
    };
    let owner = cf::string("kCGWindowOwnerPID");
    let layer = cf::string("kCGWindowLayer");
    let number = |dict: CFTypeRef, key: &Cf| {
        let mut out: i32 = -1;
        let raw = unsafe { CFDictionaryGetValue(dict, key.raw()) };
        (!raw.is_null()
            && unsafe { CFNumberGetValue(raw, 3, &mut out as *mut i32 as *mut std::ffi::c_void) })
        .then_some(out)
    };
    cf::items(list.raw())
        .into_iter()
        .any(|w| number(w, &owner) == Some(pid) && number(w, &layer) == Some(0))
}

pub fn trusted() -> bool {
    unsafe { AXIsProcessTrusted() }
}

pub fn ask_for_trust() -> bool {
    let key = cf::string("AXTrustedCheckOptionPrompt");
    cf::dict(&[(key.raw(), unsafe { kCFBooleanTrue })])
        .is_some_and(|options| unsafe { AXIsProcessTrustedWithOptions(options.raw()) })
}

fn front_process() -> Option<(ProcessSerialNumber, i32)> {
    let mut psn = ProcessSerialNumber::default();
    let mut pid = 0;
    (unsafe { GetFrontProcess(&mut psn) } == 0
        && unsafe { GetProcessPID(&psn, &mut pid) } == 0
        && pid > 0)
        .then_some((psn, pid))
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

fn give_front_back((psn, pid): (ProcessSerialNumber, i32)) -> bool {
    let start = Instant::now();
    loop {
        unsafe { SetFrontProcessWithOptions(&psn, 1) };
        std::thread::sleep(Duration::from_millis(60));
        if front_process().is_some_and(|(_, p)| p == pid) {
            return true;
        }
        if start.elapsed() > Duration::from_millis(1500) {
            return false;
        }
    }
}

pub fn returning_front<T>(work: impl FnOnce() -> T) -> T {
    let me = std::process::id() as i32;
    let before = front_process().filter(|&(_, p)| p != me);
    let out = work();
    let kept = front_process().is_some_and(|(_, p)| p == me);
    if let Some(back) = before.filter(|_| kept) {
        give_front_back(back);
    }
    out
}

pub struct FrontLease {
    give_back: Option<(ProcessSerialNumber, i32)>,
}

impl Drop for FrontLease {
    fn drop(&mut self) {
        if let Some(back) = self.give_back {
            std::thread::sleep(Duration::from_millis(120));
            if !give_front_back(back) {
                eprintln!("plunge: could not give the front back to pid {}", back.1);
            }
        }
    }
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

pub fn line_of(label: &str, text: &str) -> Option<(usize, usize)> {
    let lines: Vec<&str> = label
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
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

    pub fn key(&self) -> (String, String, String) {
        match self.ident.is_empty() {
            true => (self.role.clone(), self.label.clone(), String::new()),
            false => (self.role.clone(), String::new(), self.ident.clone()),
        }
    }

    pub fn line(&self) -> String {
        let mut s = format!("#{} {}", self.index, self.role);
        if !self.label.is_empty() {
            s += &format!(" {:?}", guard::clean(&self.label, 80));
        }
        if self.role == "securefield" {
            s += " (secret: use the secret command)";
        } else if self.masked {
            s += " value=(hidden)";
        } else if editable(&self.role) || (!self.value.is_empty() && self.value != self.label) {
            s += &format!(" value={:?}", guard::clean(&self.value, 80));
        }
        let ident = guard::clean_ident(&self.ident);
        if !ident.is_empty() {
            s += &format!(" @{ident}");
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
        let path = sys::exe_path(pid).ok_or(format!("no running process with pid {pid}"))?;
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

    fn chosen_window(&self) -> Option<Cf> {
        let title = self.window.borrow().clone()?;
        self.attr(&self.el, "AXWindows")
            .map(|w| Self::elements(w.raw()))
            .unwrap_or_default()
            .into_iter()
            .find(|w| self.text_of(w, "AXTitle").starts_with(&title))
    }

    pub fn window_rect(&self) -> Option<(f64, f64, f64, f64)> {
        let w = self
            .chosen_window()
            .or_else(|| self.attr(&self.el, "AXFocusedWindow"))
            .or_else(|| self.attr(&self.el, "AXMainWindow"))?;
        let p = self
            .attr(&w, "AXPosition")
            .and_then(|v| cf::point(v.raw()))?;
        let s = self.attr(&w, "AXSize").and_then(|v| cf::size(v.raw()))?;
        Some((p.x, p.y, s.width, s.height))
    }

    pub fn ready_for_keys(&self) {
        let Some(window) = self.chosen_window() else {
            return;
        };
        let main = cf::string("AXMain");
        unsafe { AXUIElementSetAttributeValue(window.raw(), main.raw(), kCFBooleanTrue) };
        let _ = self.perform(&window, "AXRaise");
        let start = Instant::now();
        while start.elapsed() < Duration::from_millis(500)
            && !self
                .attr(&window, "AXMain")
                .and_then(|v| cf::as_bool(v.raw()))
                .unwrap_or(false)
        {
            std::thread::sleep(Duration::from_millis(20));
        }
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
        if guard::browser(&self.path) && (page_unseen || !self.enhanced()) {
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
        let key = cf::string(name);
        let mut out: CFTypeRef = std::ptr::null();
        let err = unsafe { AXUIElementCopyAttributeValue(el.raw(), key.raw(), &mut out) };
        (err == 0).then(|| Cf::owned(out)).flatten()
    }

    fn text_of(&self, el: &Cf, name: &str) -> String {
        self.attr(el, name)
            .and_then(|v| cf::text(v.raw()))
            .unwrap_or_default()
    }

    pub fn fresh_text(&self, el: &Cf) -> String {
        ["AXTitle", "AXDescription", "AXIdentifier", "AXHelp"]
            .map(|a| self.text_of(el, a))
            .join(" ")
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
        self.name_parts(el).join(" ")
    }

    pub fn name_of(&self, el: &Cf) -> String {
        let own = self.named(el);
        match own.trim().is_empty() {
            true => self.below(el, |e| self.named(e)).join(" "),
            false => own,
        }
    }

    fn above(&self, el: &Cf, wanted: impl Fn(&str) -> bool) -> Vec<String> {
        std::iter::successors(self.attr(el, "AXParent"), |p| self.attr(p, "AXParent"))
            .take(NEAR_DEPTH)
            .filter(|a| cf::is_element(a.raw()) && wanted(&self.fresh_role(a)))
            .map(|a| self.fresh_text(&a))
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

    pub fn names_inside(&self, el: &Cf) -> String {
        let read = |e: &Cf| match self.text_of(e, "AXRole") == "AXStaticText" {
            true => format!("{} {}", self.fresh_text(e), self.text_of(e, "AXValue")),
            false => self.fresh_text(e),
        };
        format!("{} {}", read(el), self.below(el, read).join(" "))
    }

    pub fn press_words(&self, el: &Cf) -> String {
        let holds = |role: &str| pressable(role) && !matches!(role, "row" | "cell");
        format!(
            "{} {} {}",
            self.fresh_text(el),
            self.name_of(el),
            self.above(el, holds).join(" ")
        )
    }

    pub fn words_near(&self, el: &Cf) -> String {
        let read = |e: &Cf| format!("{} {}", self.fresh_text(e), self.text_of(e, "AXValue"));
        [
            vec![read(el)],
            self.below(el, read),
            self.above(el, pressable),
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

    pub fn path_box_open(&self, panel: &Cf) -> bool {
        self.roles_below(panel).iter().any(|r| r == "AXSheet")
    }

    pub fn alive(&self, el: &Cf) -> bool {
        self.role_of(el).is_some()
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
        let in_dialog = self.text_of(&top, "AXRole") == "AXSheet"
            || DIALOG_SUBROLES.contains(&self.text_of(&top, "AXSubrole").as_str());
        in_dialog
            && self
                .attr(&top, "AXDefaultButton")
                .is_some_and(|d| cf::same(&d, el))
    }

    pub fn value_text(&self, el: &Cf) -> String {
        self.attr(el, "AXValue")
            .and_then(|v| cf::text(v.raw()).or_else(|| cf::number_f64(v.raw()).map(number_text)))
            .unwrap_or_default()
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
        let in_dialog = self.text_of(&holder, "AXRole") == "AXSheet"
            || DIALOG_SUBROLES.contains(&self.text_of(&holder, "AXSubrole").as_str());
        self.attr(&holder, "AXDefaultButton")
            .filter(|b| cf::is_element(b.raw()))
            .map(|b| (b, in_dialog))
    }

    pub fn signer(&self) -> Option<String> {
        sys::verified_signer(self.pid)
    }

    pub fn focused_element(&self) -> Option<Cf> {
        self.attr(&self.el, "AXFocusedUIElement")
            .filter(|e| cf::is_element(e.raw()))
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
        self.attr(&self.el, "AXFrontmost")
            .is_some_and(|v| unsafe { CFEqual(v.raw(), kCFBooleanTrue) })
    }

    pub fn lease_front(&self, until: Instant) -> Result<FrontLease, String> {
        let before = front_process().filter(|&(_, p)| p != self.pid);
        self.bring_to_front(until)?;
        self.ready_for_keys();
        Ok(FrontLease { give_back: before })
    }

    pub fn focus(&self, el: &Cf) {
        let key = cf::string("AXFocused");
        unsafe { AXUIElementSetAttributeValue(el.raw(), key.raw(), kCFBooleanTrue) };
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
        if self.frontmost() {
            return Ok(());
        }
        crate::human::wait_quiet(crate::human::Input::Any, until)?;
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
                return Err("the app did not come to the front".into());
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        self.just_fronted();
        std::thread::sleep(Duration::from_millis(120));
        Ok(())
    }

    pub fn element_at(&self, (x, y): (f64, f64)) -> Option<Cf> {
        let mut out: CFTypeRef = std::ptr::null();
        let err = unsafe {
            AXUIElementCopyElementAtPosition(self.el.raw(), x as f32, y as f32, &mut out)
        };
        if err != 0 {
            return None;
        }
        Cf::owned(out).filter(|e| cf::is_element(e.raw()))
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

    pub fn probe(&self) -> String {
        let away = self.windows_on_other_spaces().len();
        let windows = self
            .attr(&self.el, "AXWindows")
            .map(|w| cf::items(w.raw()).len());
        if windows == Some(0) && away == 0 {
            return format!("{} has no open window", display_name(&self.path));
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
        if !listed.is_empty() {
            let main = ["AXFocusedWindow", "AXMainWindow"]
                .iter()
                .find_map(|a| self.attr(&self.el, a).filter(|f| cf::is_element(f.raw())))
                .or_else(|| listed.first().cloned());
            let keep = |w: &Cf| {
                main.as_ref().is_some_and(|f| cf::same(f, w))
                    || DIALOG_SUBROLES.contains(&self.text_of(w, "AXSubrole").as_str())
            };
            return listed.into_iter().filter(keep).collect();
        }
        let cached = self.offspace.borrow().clone();
        if !cached.is_empty() && cached.iter().all(|w| self.attr(w, "AXRole").is_some()) {
            return cached;
        }
        let _ =
            ["AXChildren", "AXMainWindow", "AXFocusedWindow"].map(|name| self.attr(&self.el, name));
        let found = self.windows_on_other_spaces();
        *self.offspace.borrow_mut() = found.clone();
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
        let start = Instant::now();
        (0u64..2000)
            .take_while(|_| start.elapsed() < OFFSPACE_BUDGET && !sys::cancelled())
            .filter_map(|id| self.token_element(id))
            .filter(|el| self.role_of(el).as_deref() == Some("AXWindow"))
            .collect()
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
        self.walk(self.roots())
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
        self.walk(vec![root.clone()])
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
        let mut later: Vec<Item> = Vec::new();
        while let Some((el, depth, view, page, parent)) = stack.pop().or_else(|| later.pop()) {
            if nodes.len() >= MAX_NODES || start.elapsed() > limit || sys::cancelled() {
                cut = true;
                break;
            }
            let Some((vals, _held)) = self.read(&el, &mut slow_reads) else {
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
                let queue = if visible { &mut stack } else { &mut later };
                queue.extend(
                    kids.into_iter()
                        .rev()
                        .map(|k| (k, depth + 1, view, below.clone(), me)),
                );
            }
            nodes.push(Node {
                index: nodes.len(),
                depth,
                role,
                label,
                value,
                ident: text(4),
                enabled: flag(5).unwrap_or(true),
                focused: flag(6).unwrap_or(false),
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
        let name = cf::string(action);
        match unsafe { AXUIElementPerformAction(el.raw(), name.raw()) } {
            0 => Ok(()),
            INVALID_ELEMENT => Err(GONE.into()),
            e => Err(format!("{action} failed (AX error {e})")),
        }
    }

    pub fn set_text(&self, el: &Cf, text: &str) -> Result<(), String> {
        let value = cf::string("AXValue");
        let s = cf::string(text);
        self.focus(el);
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

impl Snapshot {
    pub fn render(&self) -> String {
        self.render_with(false)
    }

    pub fn render_with(&self, offscreen_text: bool) -> String {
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
            lines.push(n.line());
        }
        if self.cut {
            lines.push(format!(
                "(screen read stopped after {} elements to stay fast; what is visible came first)",
                self.nodes.len()
            ));
        }
        if offscreen > 0 {
            lines.push(format!("({offscreen} links and text lines outside the visible area are not listed; click them by exact \"label\" without scrolling)"));
        }
        if text_dropped > 0 {
            lines.push(format!("({text_dropped} more text lines not shown; every button, link and field is listed above)"));
        }
        lines.join("\n")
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
            Sel::Index(i) => self.nodes.get(*i),
            Sel::Ident(id) => pick(&|n| n.ident == *id),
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
