#![allow(dead_code)]

use serde_json::{Value, json};
use std::cell::Cell;
use std::ffi::{CString, c_char, c_void};
use std::io::{BufRead, BufReader, Write};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Once};
use std::time::{Duration, Instant};

#[link(name = "ApplicationServices", kind = "framework")]
unsafe extern "C" {
    fn GetFrontProcess(psn: *mut [u32; 2]) -> i32;
    fn GetProcessPID(psn: *const [u32; 2], pid: *mut i32) -> i32;
    fn CGWindowListCopyWindowInfo(option: u32, relative_to: u32) -> *const c_void;
    fn CFArrayGetCount(array: *const c_void) -> isize;
    fn CFArrayGetValueAtIndex(array: *const c_void, at: isize) -> *const c_void;
    fn CFDictionaryGetValue(dict: *const c_void, key: *const c_void) -> *const c_void;
    fn CFNumberGetValue(number: *const c_void, kind: isize, out: *mut i64) -> bool;
    fn CFStringCreateWithCString(a: *const c_void, s: *const c_char, e: u32) -> *const c_void;
    fn CFRelease(object: *const c_void);
    fn CGMainDisplayID() -> u32;
    fn CGDisplayPixelsWide(display: u32) -> usize;
    fn CGDisplayPixelsHigh(display: u32) -> usize;
}

pub fn in_front() -> i32 {
    let (mut psn, mut pid) = ([0u32; 2], 0);
    unsafe {
        GetFrontProcess(&mut psn);
        GetProcessPID(&psn, &mut pid);
    }
    pid
}

#[derive(Clone, Debug, PartialEq)]
pub struct Shown {
    pub owner: i64,
    pub id: i64,
    pub layer: i64,
}

pub fn windows_front_to_back() -> Vec<Shown> {
    unsafe {
        let text = |s: &str| {
            let s = CString::new(s).unwrap();
            CFStringCreateWithCString(std::ptr::null(), s.as_ptr(), 0x0800_0100)
        };
        let keys = ["kCGWindowOwnerPID", "kCGWindowNumber", "kCGWindowLayer"].map(text);
        let list = CGWindowListCopyWindowInfo(1, 0);
        let all = (0..CFArrayGetCount(list))
            .map(|i| {
                let window = CFArrayGetValueAtIndex(list, i);
                let [owner, id, layer] = keys.map(|key| {
                    let mut n = 0i64;
                    CFNumberGetValue(CFDictionaryGetValue(window, key), 4, &mut n);
                    n
                });
                Shown { owner, id, layer }
            })
            .collect();
        CFRelease(list);
        keys.iter().for_each(|k| CFRelease(*k));
        all
    }
}

fn plain_order() -> Vec<Shown> {
    let all = windows_front_to_back().into_iter();
    all.filter(|w| w.layer == 0).collect()
}

pub struct ScreenWatch {
    done: Arc<AtomicBool>,
    thread: std::thread::JoinHandle<Vec<String>>,
}

impl ScreenWatch {
    pub fn on(target: i32) -> ScreenWatch {
        let done = Arc::new(AtomicBool::new(false));
        let stop = done.clone();
        let (front, top) = (in_front(), plain_order().first().cloned());
        assert_ne!(front, target, "the app under test is in front already");
        let thread = std::thread::spawn(move || {
            let mut changes: Vec<String> = Vec::new();
            let mut note = |what: String| {
                if changes.last() != Some(&what) {
                    changes.push(what);
                }
            };
            let mut before = front;
            while !stop.load(Ordering::SeqCst) {
                let now = in_front();
                if now != front && now == before {
                    note(format!("process {now} stayed in front, not {front}"));
                }
                before = now;
                let order = plain_order();
                if order.first() != top.as_ref() {
                    note(format!(
                        "the top window is {:?}, not {top:?}",
                        order.first()
                    ));
                }
                std::thread::sleep(Duration::from_millis(3));
            }
            changes
        });
        ScreenWatch { done, thread }
    }

    pub fn changes(self) -> Vec<String> {
        self.done.store(true, Ordering::SeqCst);
        self.thread.join().unwrap()
    }
}

#[derive(Clone, Debug)]
pub struct Jump {
    pub after: Duration,
    pub who: i32,
    pub lasted: Duration,
}

pub struct Watched {
    pub jumps: Vec<Jump>,
    pub shown: bool,
    pub moved: bool,
}

pub fn watch_the_front<T>(app: i32, step: impl FnOnce() -> T) -> (T, Watched) {
    let done = Arc::new(AtomicBool::new(false));
    let stop = done.clone();
    let start = Instant::now();
    let home = in_front();
    let front = std::thread::spawn(move || {
        let (mut jumps, mut now): (Vec<Jump>, _) = (Vec::new(), home);
        while !stop.load(Ordering::SeqCst) {
            let seen = in_front();
            let at = start.elapsed();
            if let Some(last) = jumps.last_mut().filter(|j| j.who == now && now != home) {
                last.lasted = at - last.after;
            }
            if seen != now && seen != home {
                jumps.push(Jump {
                    after: at,
                    who: seen,
                    lasted: Duration::ZERO,
                });
            }
            now = seen;
            std::thread::sleep(Duration::from_micros(100));
        }
        jumps
    });
    let stop = done.clone();
    let before = shows_a_window(app);
    let theirs = shows_a_window(home);
    let screen = std::thread::spawn(move || {
        let (mut shown, mut moved) = (false, false);
        while !stop.load(Ordering::SeqCst) {
            shown |= shows_a_window(app) != before;
            moved |= shows_a_window(home) != theirs;
            std::thread::sleep(Duration::from_millis(2));
        }
        (shown, moved)
    });
    let out = step();
    done.store(true, Ordering::SeqCst);
    let (jumps, (shown, moved)) = (front.join().unwrap(), screen.join().unwrap());
    (
        out,
        Watched {
            jumps,
            shown,
            moved,
        },
    )
}

pub fn size_of_the_screen() -> (usize, usize) {
    unsafe {
        let main = CGMainDisplayID();
        (CGDisplayPixelsWide(main), CGDisplayPixelsHigh(main))
    }
}

pub fn windows_out_of_place() -> usize {
    let home = std::env::var("HOME").unwrap();
    let files = std::fs::read_dir(format!("{home}/.config/plunge"));
    let files = files.into_iter().flatten().flatten();
    let is_a_note = |f: &std::fs::DirEntry| f.file_name().to_string_lossy().starts_with("moved-");
    files.filter(is_a_note).count()
}

pub fn place(pid: i32, at: (usize, usize), size: (usize, usize)) {
    for (what, (a, b)) in [("position", at), ("size", size)] {
        let line = format!("set {what} of {ITS_WINDOW} to {{{a}, {b}}}");
        ask_system_events(pid, &line);
    }
}

pub fn frame_of(chrome: &Browser) -> String {
    let get = format!("get {{position, size}} of {ITS_WINDOW}");
    ask_system_events(chrome.pid, &get)
}

fn is_a_frame(said: &str) -> bool {
    let numbers = said.split(',').map(|n| n.trim().parse::<i64>());
    numbers.clone().count() == 4 && numbers.into_iter().all(|n| n.is_ok())
}

pub struct Cover(i32);

impl Drop for Cover {
    fn drop(&mut self) {
        place(self.0, (52, 92), (920, 436));
    }
}

pub fn cover_with_finder(chrome: &Browser, size: (usize, usize)) -> Cover {
    let finder = finder_in_front();
    place(chrome.pid, (200, 200), (620, 400));
    place(finder, (0, 30), size);
    std::thread::sleep(Duration::from_millis(2500));
    until("the place of the window of Chrome cannot be read", || {
        is_a_frame(&frame_of(chrome))
    });
    Cover(finder)
}

pub fn shows_a_window(pid: i32) -> bool {
    let mut all = windows_front_to_back().into_iter();
    all.any(|w| w.owner == i64::from(pid) && w.layer == 0)
}

pub struct Browser {
    pub pid: i32,
    pub dir: PathBuf,
}

impl Drop for Browser {
    fn drop(&mut self) {
        let _ = Command::new("/bin/kill").arg(self.pid.to_string()).status();
        std::thread::sleep(Duration::from_millis(800));
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

const ELSEWHERE: &str =
    "another tab is in front, so nothing was done there and what it shows is not kept";

fn windows_of(pid: i32) -> usize {
    let all = windows_front_to_back().into_iter();
    all.filter(|w| w.owner == i64::from(pid)).count()
}

fn only_the_page(said: &str) -> String {
    let (mut page, mut past) = (false, false);
    let own = |l: &&str| {
        page |= l.contains(" webarea ");
        past |= page && l.starts_with('#') && l.contains(" @");
        !l.starts_with('#') || !past && !l.contains(" radio ")
    };
    said.lines().filter(own).collect::<Vec<_>>().join("\n")
}

#[derive(Clone)]
struct Only {
    pid: i32,
    address: String,
    windows: usize,
}

impl Only {
    fn shows(&self, said: &str) -> bool {
        said.lines()
            .any(|l| l.strip_prefix("page: ") == Some(self.address.as_str()))
    }

    fn one_more_window(&self) -> bool {
        windows_of(self.pid) > self.windows
    }
}

pub struct SafariPage {
    dir: PathBuf,
    pub pid: i32,
    title: String,
    started_here: bool,
    windows: usize,
    closed: Cell<bool>,
}

impl SafariPage {
    fn only(&self) -> Only {
        Only {
            pid: self.pid,
            address: format!("file://{}/page.html", self.dir.display()),
            windows: self.windows,
        }
    }

    pub fn mcp(&self) -> Mcp {
        let mut mcp = Mcp::start();
        mcp.only = Some(self.only());
        mcp
    }

    pub fn is_the_one_in_front(&self, mcp: &mut Mcp) -> bool {
        let look = json!({"pid": self.pid});
        mcp.only = Some(self.only());
        if self.only().shows(&mcp.ask("observe", look.clone()).1) {
            return true;
        }
        let own_tab = format!("click {}\nwait 800", json!(self.title));
        let lines = json!({"pid": self.pid, "lines": own_tab, "observe": false});
        mcp.ask("act", lines);
        self.only().shows(&mcp.ask("observe", look).1)
    }

    pub fn close(&self, mcp: &mut Mcp) -> bool {
        let act = |mcp: &mut Mcp, lines: &str| {
            let args = json!({"pid": self.pid, "lines": lines, "confirm": true, "observe": false});
            !mcp.call("act", args).0
        };
        let done = self.is_the_one_in_front(mcp)
            && act(mcp, "front")
            && act(mcp, "press cmd+w\nwait 1500");
        let look = json!({"pid": self.pid});
        let gone = done && !self.only().shows(&mcp.ask("observe", look).1);
        self.closed.set(gone);
        gone
    }
}

impl Drop for SafariPage {
    fn drop(&mut self) {
        if self.started_here {
            let _ = Command::new("/bin/kill").arg(self.pid.to_string()).status();
        } else if !self.closed.get() {
            let close = AssertUnwindSafe(|| self.close(&mut Mcp::start()));
            match catch_unwind(close).unwrap_or(false) {
                true => println!("closed the tab that this test opened"),
                false => println!("LEFT OPEN in Safari: {}", self.only().address),
            }
        }
        if !self.started_here {
            let _ = open_command().args(["-a", "Finder"]).status();
        }
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn safari() -> Option<i32> {
    let out = Command::new("/usr/bin/pgrep")
        .args(["-x", "Safari"])
        .output()
        .ok()?;
    String::from_utf8_lossy(&out.stdout).trim().parse().ok()
}

pub fn open_command() -> Command {
    let mut open = Command::new("/usr/bin/open");
    if let Ok(home) = std::env::var("PLUNGE_TEST_REAL_HOME") {
        open.env("HOME", home).env_remove("TMPDIR");
    }
    open
}

pub fn open_safari(html: &str) -> SafariPage {
    static PAGES: AtomicUsize = AtomicUsize::new(0);
    let already = safari();
    assert!(
        already.is_none()
            || PAGES.load(Ordering::SeqCst) > 0
            || std::env::var("PLUNGE_TEST_IN_OPEN_SAFARI").is_ok(),
        "Safari runs already and is left alone; set PLUNGE_TEST_IN_OPEN_SAFARI=1 to let this test open a tab in it and close that tab again"
    );
    let name = format!(
        "plunge-safari-{}-{}",
        std::process::id(),
        PAGES.fetch_add(1, Ordering::SeqCst)
    );
    let dir = std::env::temp_dir().join(&name);
    std::fs::create_dir_all(&dir).unwrap();
    let dir = dir.canonicalize().unwrap();
    let page = dir.join("page.html");
    let (head, rest) = html.split_once("<title>").expect("a page with a title");
    let own = rest.split("</title>").next().unwrap();
    let title = format!("{name} {own}");
    std::fs::write(&page, format!("{head}<title>{name} {rest}")).unwrap();
    let before = already.map(windows_of);
    open_command()
        .args(["-g", "-a", "Safari"])
        .arg(&page)
        .status()
        .unwrap();
    let start = Instant::now();
    while safari().is_none() {
        assert!(start.elapsed() < Duration::from_secs(20));
        std::thread::sleep(Duration::from_millis(100));
    }
    std::thread::sleep(Duration::from_secs(3));
    let pid = safari().unwrap();
    SafariPage {
        dir,
        pid,
        title,
        started_here: already.is_none(),
        windows: before.unwrap_or_else(|| windows_of(pid)).max(1),
        closed: Cell::new(false),
    }
}

pub fn launch(name: &str, page_html: &str) -> Browser {
    launch_site(name, &[("page.html", page_html)])
}

fn folder_with(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("plunge-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    files
        .iter()
        .for_each(|(file, html)| std::fs::write(dir.join(file), html).unwrap());
    dir
}

pub fn launch_speaking(language: &str, name: &str, page_html: &str) -> Browser {
    let dir = folder_with(name, &[("page.html", page_html)]);
    let page = format!("file://{}", dir.join("page.html").display());
    offers_no_translation(&dir);
    let languages = format!("<array><string>{language}</string></array>");
    let browser = open_chrome_with(dir, &page, &["-AppleLanguages", &languages]);
    std::thread::sleep(Duration::from_secs(2));
    browser
}

pub fn launch_site(name: &str, files: &[(&str, &str)]) -> Browser {
    let dir = folder_with(name, files);
    let page = format!("file://{}", dir.join(files[0].0).display());
    let browser = open_chrome(dir, &page);
    std::thread::sleep(Duration::from_secs(2));
    browser
}

pub fn launch_private_site(name: &str, files: &[(&str, &str)]) -> Browser {
    let dir = folder_with(name, files);
    let page = format!("file://{}", dir.join(files[0].0).display());
    let browser = open_chrome_with(dir, &page, &["--incognito"]);
    std::thread::sleep(Duration::from_secs(2));
    browser
}

pub fn launch_site_with_bubbles(name: &str, files: &[(&str, &str)]) -> Browser {
    let dir = folder_with(name, files);
    let page = format!("file://{}", dir.join(files[0].0).display());
    let browser = open_chrome_with(dir, &page, &[]);
    std::thread::sleep(Duration::from_secs(2));
    browser
}

pub fn launch_cold(name: &str, html: &str) -> Browser {
    let dir = std::env::temp_dir().join(format!("plunge-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let page = dir.join("page.html");
    std::fs::write(&page, html).unwrap();
    open_chrome(dir, &format!("file://{}", page.display()))
}

pub fn full_access(pid: i32, set: Option<bool>) -> String {
    let what = set.map_or("get".to_string(), |_| "set".into());
    let to = set.map_or(String::new(), |on| format!(" to {on}"));
    let script = format!(
        "tell application \"System Events\" to tell (first process whose unix id is {pid}) to {what} value of attribute \"AXEnhancedUserInterface\"{to}"
    );
    let out = Command::new("/usr/bin/osascript")
        .args(["-e", &script])
        .output()
        .unwrap();
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

pub fn launch_url(name: &str, url: &str) -> Browser {
    let dir = std::env::temp_dir().join(format!("plunge-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let browser = open_chrome(dir, url);
    std::thread::sleep(Duration::from_secs(2));
    browser
}

pub struct Secure {
    pub browser: Browser,
    server: Child,
}

impl Drop for Secure {
    fn drop(&mut self) {
        let _ = self.server.kill();
        let _ = self.server.wait();
    }
}

pub fn address_bar(tree: &str) -> String {
    tree.lines()
        .find(|l| l.contains(" textfield "))
        .and_then(|l| l.split_whitespace().next())
        .unwrap_or_else(|| panic!("no address bar in:\n{tree}"))
        .to_string()
}

pub fn launch_https(name: &str, html: &str) -> Secure {
    let dir = std::env::temp_dir().join(format!("plunge-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("page.html"), html).unwrap();
    let openssl = |args: &[&str]| {
        let mut command = Command::new("/usr/bin/openssl");
        command.args(args).current_dir(&dir);
        command.stdout(Stdio::null()).stderr(Stdio::null());
        command
    };
    let made = openssl(&[
        "req",
        "-x509",
        "-newkey",
        "rsa:2048",
        "-nodes",
        "-keyout",
        "key.pem",
        "-out",
        "cert.pem",
        "-days",
        "2",
        "-subj",
        "/CN=localhost",
    ])
    .status()
    .unwrap();
    assert!(made.success());
    let port = (20_000 + std::process::id() % 20_000).to_string();
    let server = openssl(&[
        "s_server", "-accept", &port, "-cert", "cert.pem", "-key", "key.pem", "-WWW",
    ])
    .stdin(Stdio::null())
    .spawn()
    .unwrap();
    std::thread::sleep(Duration::from_millis(500));
    let page = format!("https://localhost:{port}/page.html");
    offers_no_translation(&dir);
    let browser = open_chrome_with(dir, &page, &["--ignore-certificate-errors"]);
    std::thread::sleep(Duration::from_secs(3));
    Secure { browser, server }
}

const NO_COPY_OF_CHROME: &str = "--disable-features=MacAppCodeSignClone";
const OFFERS_NO_TRANSLATION: &str = r#"{"translate":{"enabled":false}}"#;
const PLUNGE_KEEPS_THE_FRONT: Duration = Duration::from_millis(1700);
pub const ITS_WINDOW: &str = "(first window whose subrole is \"AXStandardWindow\")";

fn takes_a_picture_of_a_failure() {
    static ONCE: Once = Once::new();
    let Ok(folder) = std::env::var("PLUNGE_TEST_PICTURES") else {
        return;
    };
    ONCE.call_once(|| {
        let usual = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            let test = std::thread::current().name().unwrap_or("test").to_string();
            let picture = format!("{folder}/{test}-at-the-failure.png");
            let mut capture = Command::new("/usr/sbin/screencapture");
            let _ = capture.args(["-x", &picture]).status();
            println!(
                "in front: {}, windows {:?}",
                in_front(),
                windows_front_to_back()
            );
            usual(info);
        }));
    });
}

fn open_chrome(dir: PathBuf, url: &str) -> Browser {
    offers_no_translation(&dir);
    open_chrome_with(dir, url, &[])
}

fn offers_no_translation(dir: &std::path::Path) {
    let default = dir.join("profile/Default");
    std::fs::create_dir_all(&default).unwrap();
    std::fs::write(default.join("Preferences"), OFFERS_NO_TRANSLATION).unwrap();
}

fn open_chrome_with(dir: PathBuf, url: &str, more: &[&str]) -> Browser {
    takes_a_picture_of_a_failure();
    let profile = dir.join("profile");
    open_command()
        .args(["-gna", "Google Chrome", "--args"])
        .arg(format!("--user-data-dir={}", profile.display()))
        .args(["--no-first-run", "--no-default-browser-check"])
        .arg(NO_COPY_OF_CHROME)
        .args(more)
        .arg(url)
        .status()
        .unwrap();
    let start = Instant::now();
    loop {
        if let Some(pid) = main_pid(&profile) {
            return Browser { pid, dir };
        }
        assert!(
            start.elapsed() < Duration::from_secs(20),
            "Chrome did not start"
        );
        std::thread::sleep(Duration::from_millis(50));
    }
}

pub fn open_tab(browser: &Browser, url: &str) {
    Command::new("/Applications/Google Chrome.app/Contents/MacOS/Google Chrome")
        .arg(format!(
            "--user-data-dir={}",
            browser.dir.join("profile").display()
        ))
        .arg(NO_COPY_OF_CHROME)
        .arg(url)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .unwrap();
    std::thread::sleep(Duration::from_secs(2));
}

pub fn new_window_from_outside(browser: &Browser, url: &str) -> String {
    let profile = browser.dir.join("profile");
    let mut second = Command::new("/Applications/Google Chrome.app/Contents/MacOS/Google Chrome")
        .arg(format!("--user-data-dir={}", profile.display()))
        .arg(NO_COPY_OF_CHROME)
        .args(["--new-window", url])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let start = Instant::now();
    while second.try_wait().unwrap().is_none() {
        if start.elapsed() > Duration::from_secs(8) {
            let _ = second.kill();
            let _ = second.wait();
            return "the second Chrome did not end by itself".into();
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    format!("handed over in {} ms", start.elapsed().as_millis())
}

fn main_pid(profile: &Path) -> Option<i32> {
    let out = Command::new("/bin/ps")
        .args(["-axo", "pid=,command="])
        .output()
        .ok()?;
    let needle = format!("--user-data-dir={}", profile.display());
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .find(|l| l.contains(&needle) && !l.contains("--type="))
        .and_then(|l| l.split_whitespace().next()?.parse().ok())
}

pub struct Mcp {
    child: Child,
    input: Option<ChildStdin>,
    output: BufReader<ChildStdout>,
    next: u64,
    only: Option<Only>,
}

impl Mcp {
    pub fn start() -> Mcp {
        Mcp::start_with(&[])
    }

    pub fn start_with(env: &[(&str, &str)]) -> Mcp {
        let quiet = [
            ("PLUNGE_CONFIRM", "caller"),
            ("PLUNGE_HUD", "off"),
            ("PLUNGE_TREE", "whole"),
        ];
        let env = [&quiet, env].concat();
        Mcp::start_program(env!("CARGO_BIN_EXE_plunge"), &["mcp", "--here"], &env)
    }

    pub fn start_program(program: &str, args: &[&str], env: &[(&str, &str)]) -> Mcp {
        let mut child = Command::new(program)
            .args(args)
            .envs(env.iter().copied())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let input = child.stdin.take();
        let output = BufReader::new(child.stdout.take().unwrap());
        let mut m = Mcp {
            child,
            input,
            output,
            next: 0,
            only: None,
        };
        m.rpc(
            "initialize",
            json!({"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "test", "version": "0"}}),
        );
        m
    }

    pub fn started(&self, pid: i64) -> bool {
        let out = Command::new("/bin/ps")
            .args(["-o", "ppid=", "-p", &pid.to_string()])
            .output()
            .unwrap();
        String::from_utf8_lossy(&out.stdout).trim() == self.child.id().to_string()
    }

    pub fn rpc(&mut self, method: &str, params: Value) -> Value {
        self.next += 1;
        let msg = json!({"jsonrpc": "2.0", "id": self.next, "method": method, "params": params});
        let input = self.input.as_mut().unwrap();
        writeln!(input, "{msg}").unwrap();
        input.flush().unwrap();
        let mut line = String::new();
        self.output.read_line(&mut line).unwrap();
        serde_json::from_str(&line).unwrap()
    }

    pub fn picture(&mut self, pid: i32) -> Option<String> {
        let args = json!({"name": "observe", "arguments": {"pid": pid, "screenshot": true}});
        let reply = self.rpc("tools/call", args);
        let content = reply["result"]["content"].as_array()?;
        content
            .iter()
            .find_map(|c| c["data"].as_str())
            .map(str::to_string)
    }

    pub fn call(&mut self, tool: &str, args: Value) -> (bool, String) {
        let Some(only) = self.only.clone() else {
            return self.ask(tool, args);
        };
        assert!(
            !only.one_more_window(),
            "Safari shows one more window (it may offer a password), so this test stops and presses nothing"
        );
        if !only.shows(&self.ask("observe", json!({"pid": only.pid})).1) {
            return (true, ELSEWHERE.into());
        }
        let (err, said) = self.ask(tool, args);
        match said.contains("\npage: ") && !only.shows(&said) {
            true => (true, ELSEWHERE.into()),
            false => (err, only_the_page(&said)),
        }
    }

    fn ask(&mut self, tool: &str, args: Value) -> (bool, String) {
        let reply = self.rpc("tools/call", json!({"name": tool, "arguments": args}));
        let result = &reply["result"];
        let text = result["content"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|c| c["text"].as_str())
            .collect::<Vec<_>>()
            .join("\n");
        (result["isError"].as_bool().unwrap_or(false), text)
    }
}

impl Mcp {
    pub fn ends_as_its_agent_does(mut self) {
        drop(self.input.take());
        let _ = self.child.wait();
    }
}

impl Drop for Mcp {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

pub fn front_pid() -> i32 {
    let front = Command::new("/usr/bin/lsappinfo")
        .arg("front")
        .output()
        .unwrap();
    let asn = String::from_utf8_lossy(&front.stdout).trim().to_string();
    let info = Command::new("/usr/bin/lsappinfo")
        .args(["info", "-only", "pid", &asn])
        .output()
        .unwrap();
    String::from_utf8_lossy(&info.stdout)
        .chars()
        .filter(char::is_ascii_digit)
        .collect::<String>()
        .parse()
        .unwrap()
}

pub fn to_front(pid: i32) {
    let out = Command::new(env!("CARGO_BIN_EXE_plunge"))
        .args(["act", "--pid", &pid.to_string(), "--yes", "front"])
        .env("PLUNGE_HUD", "off")
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&out.stdout);
    assert!(out.status.success(), "{said}");
}

pub fn finder_in_front() -> i32 {
    open_command().args(["-a", "Finder"]).status().unwrap();
    std::thread::sleep(Duration::from_secs(1));
    front_pid()
}

pub fn only_finder_is_in_front() {
    let out = Command::new("/usr/bin/pgrep")
        .args(["-x", "Finder"])
        .output()
        .unwrap();
    let finder = String::from_utf8_lossy(&out.stdout).trim().to_string();
    let front = front_pid().to_string();
    assert!(
        finder.lines().any(|p| p == front),
        "refusing to send keys: pid {front} is in front, not Finder"
    );
}

pub fn clipboard() -> String {
    let out = Command::new("/usr/bin/pbpaste").output().unwrap();
    String::from_utf8_lossy(&out.stdout).into_owned()
}

pub struct HeldClipboard(String);

impl Drop for HeldClipboard {
    fn drop(&mut self) {
        set_clipboard(&self.0);
    }
}

pub fn hold_clipboard() -> HeldClipboard {
    HeldClipboard(clipboard())
}

pub fn set_clipboard(text: &str) {
    let mut p = Command::new("/usr/bin/pbcopy")
        .stdin(Stdio::piped())
        .spawn()
        .unwrap();
    p.stdin.take().unwrap().write_all(text.as_bytes()).unwrap();
    p.wait().unwrap();
}

pub fn number_of(tree: &str, line_end: &str) -> String {
    tree.lines()
        .find(|l| l.ends_with(line_end))
        .and_then(|l| l.split_whitespace().next())
        .unwrap_or_else(|| panic!("no line ending with {line_end} in:\n{tree}"))
        .to_string()
}

fn said_by(mut run: Command) -> String {
    let out = run.output().unwrap();
    let both = [&out.stdout, &out.stderr].map(|o| String::from_utf8_lossy(o).trim().to_string());
    both.join(" ").trim().to_string()
}

pub fn ask_system_events(pid: i32, what: &str) -> String {
    let line = format!(
        "tell application \"System Events\" to tell (first process whose unix id is {pid}) to {what}"
    );
    let mut run = Command::new("/usr/bin/osascript");
    run.args(["-e", &line]);
    said_by(run)
}

pub fn until(what: &str, holds: impl Fn() -> bool) {
    let start = Instant::now();
    while !holds() {
        assert!(start.elapsed() < Duration::from_secs(8), "{what}");
        std::thread::sleep(Duration::from_millis(100));
    }
}

pub fn close_the_window(chrome: &Browser) -> String {
    let close = format!(
        "perform action \"AXPress\" of (first button of {ITS_WINDOW} whose subrole is \"AXCloseButton\")"
    );
    ask_system_events(chrome.pid, &close)
}

pub fn on_a_desktop_of_its_own(chrome: &Browser) {
    let its = format!("value of attribute \"AXFullScreen\" of {ITS_WINDOW}");
    until("the window did not go into full screen", || {
        ask_system_events(chrome.pid, &format!("set {its} to true"));
        ask_system_events(chrome.pid, &format!("get {its}")).trim() == "true"
    });
    std::thread::sleep(Duration::from_millis(2500));
}

pub fn the_person_comes_to(chrome: &Browser) {
    std::thread::sleep(PLUNGE_KEEPS_THE_FRONT);
    ask_system_events(chrome.pid, "set frontmost to true");
    until("the browser did not come to the front", || {
        front_pid() == chrome.pid
    });
}

pub fn behind_finder(chrome: &Browser) {
    finder_in_front();
    until("the browser did not get a desktop of its own", || {
        !shows_a_window(chrome.pid)
    });
    std::thread::sleep(Duration::from_secs(1));
}
