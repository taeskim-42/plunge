#![allow(dead_code)]

use std::ffi::c_void;
use std::process::Command;
use std::time::Duration;

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct Place {
    pub x: f64,
    pub y: f64,
    pub wide: f64,
    pub high: f64,
}

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFArrayGetCount(array: *const c_void) -> isize;
    fn CFArrayGetValueAtIndex(array: *const c_void, at: isize) -> *const c_void;
    fn CFDictionaryGetValue(dict: *const c_void, key: *const c_void) -> *const c_void;
    fn CFNumberGetValue(number: *const c_void, kind: isize, out: *mut i64) -> bool;
}

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    static kCGWindowBounds: *const c_void;
    static kCGWindowLayer: *const c_void;
    static kCGWindowNumber: *const c_void;
    static kCGWindowOwnerPID: *const c_void;
    pub fn CGWindowListCopyWindowInfo(option: u32, relative_to: u32) -> *const c_void;
    pub fn CGRectMakeWithDictionaryRepresentation(dict: *const c_void, into: *mut Place) -> bool;
    pub fn CGEventSourceCreate(state: i32) -> *mut c_void;
    pub fn CGEventCreateMouseEvent(
        source: *mut c_void,
        kind: u32,
        at: Point,
        button: u32,
    ) -> *mut c_void;
    pub fn CGEventPost(tap: u32, event: *mut c_void);
    pub fn CGMainDisplayID() -> u32;
    pub fn CGDisplayPixelsWide(display: u32) -> usize;
    pub fn CGDisplayPixelsHigh(display: u32) -> usize;
}

#[link(name = "ApplicationServices", kind = "framework")]
unsafe extern "C" {
    pub fn AXUIElementCreateSystemWide() -> *mut c_void;
    pub fn AXUIElementCopyElementAtPosition(
        app: *mut c_void,
        x: f32,
        y: f32,
        out: *mut *mut c_void,
    ) -> i32;
    pub fn AXUIElementGetPid(el: *mut c_void, pid: *mut i32) -> i32;
}

pub fn owner_at(at: Point) -> i32 {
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

pub fn is_plunge(pid: i32) -> bool {
    plunge_pids().contains(&pid.to_string())
}

pub const LIKE_HARDWARE: i32 = 1;

pub fn script(lines: &str) -> String {
    let out = Command::new("/usr/bin/osascript")
        .args(["-e", lines])
        .output()
        .unwrap();
    let trouble = String::from_utf8_lossy(&out.stderr);
    if !trouble.trim().is_empty() {
        println!("osascript: {}", trouble.trim());
    }
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

pub fn plunge_pids() -> Vec<String> {
    let out = Command::new("/bin/ps")
        .args(["-axo", "pid=,ppid=,ucomm="])
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    let all: Vec<(u32, u32, &str)> = text
        .lines()
        .filter_map(|l| {
            let mut words = l.split_whitespace();
            let mut number = || words.next()?.parse().ok();
            Some((number()?, number()?, words.next()?))
        })
        .collect();
    let parent = |pid: &u32| all.iter().find(|p| p.0 == *pid).map(|p| p.1);
    let started_here =
        |pid: u32| std::iter::successors(Some(pid), parent).any(|p| p == std::process::id());
    all.iter()
        .filter(|(pid, _, name)| *name == "plunge" && started_here(*pid))
        .map(|(pid, ..)| pid.to_string())
        .collect()
}

pub const ONCE: [&str; 2] = ["이번만", "Only now"];
pub const GO_ON: [&str; 2] = ["이 탭에서 계속", "Go on in this tab"];

pub fn find_one_of(names: &[&str]) -> Option<Point> {
    names.iter().find_map(|name| find_button(name))
}

pub fn find_button(name: &str) -> Option<Point> {
    plunge_pids().iter().find_map(|pid| {
        let button = format!(
            "(first button of (first window of (first process whose unix id is {pid}) whose subrole is \"AXDialog\") whose name is \"{name}\")"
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

pub fn click_from(at: Point, source: i32, chrome: i32) {
    let owner = owner_at(at);
    assert!(owner == chrome || is_plunge(owner), "{at:?} is not ours");
    unsafe {
        let source = CGEventSourceCreate(source);
        for kind in [1, 2] {
            CGEventPost(0, CGEventCreateMouseEvent(source, kind, at, 0));
            std::thread::sleep(Duration::from_millis(60));
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Drawn {
    pub id: i64,
    pub layer: i64,
    pub at: Place,
}

impl Drawn {
    pub fn middle(&self) -> Point {
        Point {
            x: self.at.x + self.at.wide / 2.0,
            y: self.at.y + self.at.high / 2.0,
        }
    }
}

pub fn drawn_by_plunge() -> Vec<Drawn> {
    windows_of(&|owner| is_plunge(owner))
}

pub fn windows_of(whose: &dyn Fn(i32) -> bool) -> Vec<Drawn> {
    let mut found = Vec::new();
    unsafe {
        let list = CGWindowListCopyWindowInfo(1, 0);
        for i in 0..CFArrayGetCount(list) {
            let window = CFArrayGetValueAtIndex(list, i);
            let number = |key: *const c_void| {
                let mut n = 0i64;
                CFNumberGetValue(CFDictionaryGetValue(window, key), 4, &mut n);
                n
            };
            let mut at = Place::default();
            let bounds = CFDictionaryGetValue(window, kCGWindowBounds);
            if whose(number(kCGWindowOwnerPID) as i32)
                && CGRectMakeWithDictionaryRepresentation(bounds, &mut at)
            {
                found.push(Drawn {
                    id: number(kCGWindowNumber),
                    layer: number(kCGWindowLayer),
                    at,
                });
            }
        }
    }
    found
}

const HIGH_AS_A_STOP_BUTTON: f64 = 20.0;

pub fn stop_buttons() -> Vec<Drawn> {
    let mut all = drawn_by_plunge();
    all.retain(|w| (w.at.high - HIGH_AS_A_STOP_BUTTON).abs() < 1.0 && w.at.wide < 140.0);
    all
}

pub fn press_stop(chrome: i32) {
    let button = stop_buttons().into_iter().next();
    let at = button.expect("no Stop while plunge works").middle();
    let owner = owner_at(at);
    assert!(is_plunge(owner), "{at:?} belongs to {owner}");
    click_from(at, LIKE_HARDWARE, chrome);
}
