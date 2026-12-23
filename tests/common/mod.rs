#![allow(dead_code)]

use serde_json::{Value, json};
use std::ffi::{CString, c_char, c_void};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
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
}

fn in_front() -> i32 {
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

pub struct SafariPage {
    dir: PathBuf,
    pub pid: i32,
    started_here: bool,
}

impl Drop for SafariPage {
    fn drop(&mut self) {
        if self.started_here {
            let _ = Command::new("/bin/kill").arg(self.pid.to_string()).status();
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

pub fn open_safari(html: &str) -> SafariPage {
    let already = safari();
    assert!(
        already.is_none() || std::env::var("PLUNGE_TEST_IN_OPEN_SAFARI").is_ok(),
        "Safari runs already and is left alone; set PLUNGE_TEST_IN_OPEN_SAFARI=1 to let this test open a tab in it, and close that tab yourself"
    );
    let dir = std::env::temp_dir().join(format!("plunge-safari-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let page = dir.join("page.html");
    std::fs::write(&page, html).unwrap();
    Command::new("/usr/bin/open")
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
    SafariPage {
        dir,
        pid: safari().unwrap(),
        started_here: already.is_none(),
    }
}

pub fn launch(name: &str, page_html: &str) -> Browser {
    launch_site(name, &[("page.html", page_html)])
}

pub fn launch_site(name: &str, files: &[(&str, &str)]) -> Browser {
    let dir = std::env::temp_dir().join(format!("plunge-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    files
        .iter()
        .for_each(|(file, html)| std::fs::write(dir.join(file), html).unwrap());
    let page = format!("file://{}", dir.join(files[0].0).display());
    let browser = open_chrome(dir, &page);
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
    let browser = open_chrome_with(dir, &page, &["--ignore-certificate-errors"]);
    std::thread::sleep(Duration::from_secs(3));
    Secure { browser, server }
}

const NO_COPY_OF_CHROME: &str = "--disable-features=MacAppCodeSignClone";

fn open_chrome(dir: PathBuf, url: &str) -> Browser {
    open_chrome_with(dir, url, &[])
}

fn open_chrome_with(dir: PathBuf, url: &str, more: &[&str]) -> Browser {
    let profile = dir.join("profile");
    Command::new("/usr/bin/open")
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
    input: ChildStdin,
    output: BufReader<ChildStdout>,
    next: u64,
}

impl Mcp {
    pub fn start() -> Mcp {
        Mcp::start_with(&[])
    }

    pub fn start_with(env: &[(&str, &str)]) -> Mcp {
        let quiet = [("PLUNGE_CONFIRM", "caller"), ("PLUNGE_HUD", "off")];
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
        let input = child.stdin.take().unwrap();
        let output = BufReader::new(child.stdout.take().unwrap());
        let mut m = Mcp {
            child,
            input,
            output,
            next: 0,
        };
        m.rpc(
            "initialize",
            json!({"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "test", "version": "0"}}),
        );
        m
    }

    pub fn rpc(&mut self, method: &str, params: Value) -> Value {
        self.next += 1;
        let msg = json!({"jsonrpc": "2.0", "id": self.next, "method": method, "params": params});
        writeln!(self.input, "{msg}").unwrap();
        self.input.flush().unwrap();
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
    Command::new("/usr/bin/open")
        .args(["-a", "Finder"])
        .status()
        .unwrap();
    std::thread::sleep(Duration::from_secs(1));
    front_pid()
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
