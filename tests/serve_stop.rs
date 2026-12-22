mod common;

use common::{finder_in_front, launch};
use std::ffi::c_void;
use std::path::Path;
use std::process::{Child, Command};
use std::time::{Duration, Instant};

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGEventSourceCreate(state: i32) -> *mut c_void;
    fn CGEventCreateKeyboardEvent(source: *mut c_void, key: u16, down: bool) -> *mut c_void;
    fn CGEventPost(tap: u32, event: *mut c_void);
}

const LIKE_HARDWARE: i32 = 1;
const ESCAPE: u16 = 53;
const PAGE: &str = r#"<!doctype html><html lang="en"><head><meta charset="utf-8"><title>plunge serve test</title></head><body><h1>A long page</h1><div style="height:6000px"></div></body></html>"#;

fn escape_twice() {
    for _ in 0..2 {
        for down in [true, false] {
            unsafe {
                let source = CGEventSourceCreate(LIKE_HARDWARE);
                CGEventPost(0, CGEventCreateKeyboardEvent(source, ESCAPE, down));
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        std::thread::sleep(Duration::from_millis(120));
    }
}

fn plunge(home: &Path, args: &[&str]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_plunge"));
    command
        .args(args)
        .env("HOME", home)
        .env("PLUNGE_API_KEY", "unused")
        .env("PLUNGE_MODEL", "unused")
        .env("PLUNGE_BASE_URL", "https://127.0.0.1:9/v1")
        .env("PLUNGE_HUD", "on");
    command
}

struct Serve(Child);

impl Drop for Serve {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn serve(home: &Path) -> Serve {
    std::fs::create_dir_all(home).unwrap();
    let running = Serve(plunge(home, &["serve"]).spawn().unwrap());
    let ready = home.join(".config/plunge/serve.pid");
    let start = Instant::now();
    while !ready.exists() {
        assert!(
            start.elapsed() < Duration::from_secs(10),
            "serve did not start"
        );
        std::thread::sleep(Duration::from_millis(50));
    }
    std::thread::sleep(Duration::from_secs(1));
    running
}

#[test]
#[ignore = "drives a real Chrome window; run with cargo test --release -- --ignored --test-threads=1"]
fn escape_twice_stops_one_task_and_not_every_later_one() {
    let chrome = launch("serve", PAGE);
    let home = chrome.dir.join("h");
    let _serve = serve(&home);
    let pid = chrome.pid.to_string();
    let scroll = || {
        let out = plunge(&home, &["run", "--pid", &pid, "scroll down"])
            .output()
            .unwrap();
        (
            out.status.success(),
            format!(
                "{}{}",
                String::from_utf8_lossy(&out.stdout),
                String::from_utf8_lossy(&out.stderr)
            ),
        )
    };
    let (ok, said) = scroll();
    assert!(ok, "the first task failed:\n{said}");
    finder_in_front();
    escape_twice();
    std::thread::sleep(Duration::from_millis(500));
    let (ok, said) = scroll();
    assert!(
        ok,
        "a stop from before this task stopped this one as well:\n{said}"
    );
}
