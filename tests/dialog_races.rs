mod common;

use common::{Browser, Mcp, launch};
use serde_json::json;
use std::ffi::c_void;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

#[repr(C)]
#[derive(Clone, Copy, Debug)]
struct Point {
    x: f64,
    y: f64,
}

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGEventSourceCreate(state: i32) -> *mut c_void;
    fn CGEventCreateMouseEvent(
        source: *mut c_void,
        kind: u32,
        at: Point,
        button: u32,
    ) -> *mut c_void;
    fn CGEventPost(tap: u32, event: *mut c_void);
    fn CGMainDisplayID() -> u32;
    fn CGDisplayPixelsWide(display: u32) -> usize;
    fn CGDisplayPixelsHigh(display: u32) -> usize;
}

#[link(name = "ApplicationServices", kind = "framework")]
unsafe extern "C" {
    fn AXUIElementCreateSystemWide() -> *mut c_void;
    fn AXUIElementCopyElementAtPosition(
        app: *mut c_void,
        x: f32,
        y: f32,
        out: *mut *mut c_void,
    ) -> i32;
    fn AXUIElementGetPid(el: *mut c_void, pid: *mut i32) -> i32;
}

fn owner_at(at: Point) -> i32 {
    let (mut el, mut pid) = (std::ptr::null_mut(), 0);
    unsafe {
        let all = AXUIElementCreateSystemWide();
        AXUIElementCopyElementAtPosition(all, at.x as f32, at.y as f32, &mut el);
        if !el.is_null() {
            AXUIElementGetPid(el, &mut pid);
        }
    }
    pid
}

fn is_plunge(pid: i32) -> bool {
    let out = Command::new("/bin/ps")
        .args(["-o", "comm=", "-p", &pid.to_string()])
        .output()
        .unwrap();
    String::from_utf8_lossy(&out.stdout)
        .trim()
        .ends_with("/plunge")
}

const LIKE_HARDWARE: i32 = 1;

fn click(at: Point, chrome: i32) {
    let owner = owner_at(at);
    assert!(
        owner == chrome || is_plunge(owner),
        "refusing to click: {at:?} belongs to pid {owner}, not to this test"
    );
    unsafe {
        let source = CGEventSourceCreate(LIKE_HARDWARE);
        [1, 2].into_iter().for_each(|kind| {
            CGEventPost(0, CGEventCreateMouseEvent(source, kind, at, 0));
            std::thread::sleep(Duration::from_millis(15));
        });
    }
}

fn click_for(at: Point, span: Duration, chrome: i32) {
    let start = Instant::now();
    while start.elapsed() < span {
        click(at, chrome);
        std::thread::sleep(Duration::from_millis(40));
    }
}

fn script(lines: &str) -> String {
    let out = Command::new("/usr/bin/osascript")
        .args(["-e", lines])
        .output()
        .unwrap();
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

fn dialogs() -> usize {
    script("tell application \"System Events\" to get subrole of windows of (every process whose name is \"plunge\")")
        .matches("AXDialog")
        .count()
}

fn plunge_pids() -> Vec<String> {
    let out = Command::new("/usr/bin/pgrep")
        .args(["-x", "plunge"])
        .output()
        .unwrap();
    String::from_utf8_lossy(&out.stdout)
        .split_whitespace()
        .map(str::to_string)
        .collect()
}

fn find_allow() -> Option<Point> {
    plunge_pids().iter().find_map(|pid| {
        let button = format!(
            "(first button of (first window of (first process whose unix id is {pid}) whose subrole is \"AXDialog\") whose name is \"Allow\")"
        );
        let found = script(&format!(
            "tell application \"System Events\" to get {{position of {button}, size of {button}}}"
        ));
        let n: Vec<f64> = found
            .split(',')
            .filter_map(|n| n.trim().parse().ok())
            .collect();
        (n.len() == 4).then(|| Point {
            x: n[0] + n[2] / 2.0,
            y: n[1] + n[3] / 2.0,
        })
    })
}

fn allow_button() -> Point {
    let start = Instant::now();
    loop {
        if let Some(at) = find_allow() {
            return at;
        }
        assert!(
            start.elapsed() < Duration::from_secs(4),
            "no Allow button on screen"
        );
    }
}

const PAGE: &str = r#"<!doctype html><html><head><meta charset="utf-8"><title>plunge dialog test</title></head><body>
<button onclick="hit('A')">Löschen</button> <button onclick="hit('B')">Supprimer</button> <p id="o">pressed: none</p>
<script>let all='';function hit(x){all+=x;document.getElementById('o').textContent='pressed: '+all}</script></body></html>"#;

fn cover_the_screen(chrome: &Browser) {
    let (wide, high) = unsafe {
        let main = CGMainDisplayID();
        (CGDisplayPixelsWide(main), CGDisplayPixelsHigh(main))
    };
    script(&format!(
        "tell application \"System Events\" to tell (first process whose unix id is {})
set frontmost to true
set position of window 1 to {{0, 0}}
set size of window 1 to {{{wide}, {high}}}
end tell",
        chrome.pid
    ));
    std::thread::sleep(Duration::from_secs(2));
    let middle = Point {
        x: wide as f64 / 2.0,
        y: high as f64 / 2.0,
    };
    assert_eq!(
        owner_at(middle),
        chrome.pid,
        "the test page does not cover the screen"
    );
}

fn app() -> Option<String> {
    std::env::var("PLUNGE_TEST_APP").ok()
}

static STARTED: AtomicUsize = AtomicUsize::new(0);

fn homes() -> std::path::PathBuf {
    std::env::temp_dir().join(format!("plunge-homes-{}", std::process::id()))
}

struct Homes;

impl Drop for Homes {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(homes());
    }
}

fn person() -> Mcp {
    let nth = STARTED.fetch_add(1, Ordering::SeqCst);
    let home = homes().join(nth.to_string());
    std::fs::create_dir_all(&home).unwrap();
    let home = home.display().to_string();
    let ignored = [
        ("PLUNGE_CONFIRM", "caller"),
        ("PLUNGE_HUD", "off"),
        ("HOME", home.as_str()),
    ];
    match app() {
        Some(program) => Mcp::start_program(&program, &["mcp"], &ignored),
        None => Mcp::start_with(&[("PLUNGE_CONFIRM", "person"), ("PLUNGE_HUD", "on")]),
    }
}

fn ask(mcp: Mcp, pid: i32, label: &str, secs: u64) -> std::thread::JoinHandle<(Mcp, String)> {
    ask_for(mcp, pid, format!("click \"{label}\""), secs)
}

fn ask_for(
    mut mcp: Mcp,
    pid: i32,
    lines: String,
    secs: u64,
) -> std::thread::JoinHandle<(Mcp, String)> {
    std::thread::spawn(move || {
        let yes = app().is_some();
        let args = json!({"pid": pid, "lines": lines, "deadline_s": secs, "confirm": yes});
        let (_, out) = mcp.call("act", args);
        (mcp, out)
    })
}

fn pressed(mcp: &mut Mcp, pid: i32) -> String {
    let (_, tree) = mcp.call("observe", json!({"pid": pid}));
    tree.lines()
        .find_map(|l| l.split("pressed: ").nth(1))
        .map(|l| l.trim_end_matches('"').to_string())
        .unwrap_or_else(|| panic!("{tree}"))
}

#[test]
#[ignore = "drives a real Chrome window and clicks a dialog; run with cargo test --release -- --ignored --test-threads=1"]
fn a_click_meant_for_a_closed_dialog_never_allows_the_next_one() {
    let _homes = Homes;
    let chrome = launch("race", PAGE);
    cover_the_screen(&chrome);
    let first = ask(person(), chrome.pid, "Löschen", 6);
    let allow = allow_button();
    let (mut mcp, out) = first.join().unwrap();
    assert!(out.contains("nobody answered"), "{out}");
    std::thread::sleep(Duration::from_secs(2));
    assert_eq!(
        pressed(&mut mcp, chrome.pid),
        "none",
        "pressed with no answer"
    );
    assert_eq!(dialogs(), 0);

    let second = ask(mcp, chrome.pid, "Supprimer", 5);
    std::thread::sleep(Duration::from_millis(100));
    click_for(allow, Duration::from_millis(2500), chrome.pid);
    let (mut mcp, out) = second.join().unwrap();
    assert!(
        out.contains("nobody answered"),
        "a stray click was taken as a yes:\n{out}"
    );
    assert_eq!(pressed(&mut mcp, chrome.pid), "none");

    std::thread::sleep(Duration::from_secs(2));
    let third = ask(mcp, chrome.pid, "Supprimer", 15);
    let allow = allow_button();
    std::thread::sleep(Duration::from_millis(1500));
    click(allow, chrome.pid);
    let (mut mcp, out) = third.join().unwrap();
    assert!(out.contains("the person allowed it"), "{out}");
    assert_eq!(pressed(&mut mcp, chrome.pid), "B");
}

#[test]
#[ignore = "drives a real Chrome window and clicks a dialog; run with cargo test --release -- --ignored --test-threads=1"]
fn two_agents_asking_at_once_need_two_answers() {
    let _homes = Homes;
    let chrome = launch("both", PAGE);
    cover_the_screen(&chrome);
    let asked = [
        ask(person(), chrome.pid, "Löschen", 12),
        ask(person(), chrome.pid, "Supprimer", 12),
    ];
    let allow = allow_button();
    std::thread::sleep(Duration::from_millis(1500));
    assert_eq!(dialogs(), 1, "dialogs lay on top of each other");
    click(allow, chrome.pid);
    std::thread::sleep(Duration::from_millis(120));
    click(allow, chrome.pid);
    let outs: Vec<(Mcp, String)> = asked.into_iter().map(|t| t.join().unwrap()).collect();
    let allowed = outs
        .iter()
        .filter(|(_, o)| o.contains("the person allowed it"))
        .count();
    let texts: Vec<&str> = outs
        .iter()
        .map(|(_, o)| o.lines().next().unwrap_or(""))
        .collect();
    assert_eq!(
        allowed, 1,
        "one double click allowed {allowed} steps: {texts:#?}"
    );
    let (mut mcp, _) = outs.into_iter().next().unwrap();
    assert_eq!(pressed(&mut mcp, chrome.pid).len(), 1);
}

#[test]
#[ignore = "drives a real Chrome window and clicks a question; run with cargo test --release -- --ignored --test-threads=1"]
fn after_a_click_brings_the_app_forward_keys_reach_it() {
    let _homes = Homes;
    let page = r#"<!doctype html><html><head><meta charset="utf-8"><title>plunge keys</title></head><body><textarea aria-label="Note" rows="4"></textarea></body></html>"#;
    let chrome = launch("keys", page);
    cover_the_screen(&chrome);
    script("tell application \"System Events\" to set frontmost of process \"Finder\" to true");
    std::thread::sleep(Duration::from_secs(1));
    let lines = "front\nclick \"Note\"\nwrite \"one two\"\npress cmd+a\nwrite \"three\"\nwait 300";
    let asked = ask_for(person(), chrome.pid, lines.into(), 20);
    let allow = allow_button();
    std::thread::sleep(Duration::from_millis(1500));
    click(allow, chrome.pid);
    let (_mcp, out) = asked.join().unwrap();
    println!("{}", out.lines().take(6).collect::<Vec<_>>().join("\n"));
    assert!(out.contains("value=\"three\""), "{out}");
}
