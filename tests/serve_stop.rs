mod common;

use common::{finder_in_front, launch, to_front};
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

unsafe extern "C" {
    fn kill(pid: i32, signal: i32) -> i32;
}

const INTERRUPT: i32 = 2;
const LIKE_HARDWARE: i32 = 1;
const ESCAPE: u16 = 53;
const PAGE: &str = r#"<!doctype html><html lang="en"><head><meta charset="utf-8"><title>plunge serve test</title></head><body><h1>A long page</h1><div style="height:6000px"></div></body></html>"#;

fn escape_twice() {
    for _ in 0..2 {
        for down in [true, false] {
            common::only_finder_is_in_front();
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
    started(home, plunge(home, &["serve"]))
}

fn started(home: &Path, mut command: Command) -> Serve {
    std::fs::create_dir_all(home).unwrap();
    let running = Serve(command.spawn().unwrap());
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
    to_front(chrome.pid);
    let (ok, said) = scroll();
    assert!(ok, "the first task failed:\n{said}");
    finder_in_front();
    escape_twice();
    std::thread::sleep(Duration::from_millis(500));
    to_front(chrome.pid);
    let (ok, said) = scroll();
    assert!(
        ok,
        "a stop from before this task stopped this one as well:\n{said}"
    );
}

#[test]
#[ignore = "starts plunge serve; run with cargo test --release -- --ignored --test-threads=1"]
fn another_program_is_named_by_how_it_was_started_and_ctrl_c_ends_the_server() {
    let home = std::env::temp_dir().join(format!("plunge-who-{}", std::process::id()));
    let asked = home.join("asked.json");
    std::fs::create_dir_all(&home).unwrap();
    let answer = format!("cat > '{}'; false", asked.display());
    let mut command = plunge(&home, &["serve"]);
    command.env("PLUNGE_CONFIRM_CMD", answer);
    let mut running = started(&home, command);
    let socket = home.join(".config/plunge/plunge.sock");
    let answered = home.join("reply.txt");
    let early = home.join("early.txt");
    let script = format!(
        r#"cd '{home}' && {{ printf '%s\n' '{{"app":"Finder","task":"scroll down"}}'; sleep 1; }} | /usr/bin/nc -U '{socket}' > '{early}'
ls asked.json >> '{early}' 2>/dev/null
mkfifo in out && {{ /usr/bin/nc -U '{socket}' < in > out & }}
exec 3> in 4< out
read -r greeting <&4; hello=${{greeting#*:\"}}; hello=${{hello%\"*}}
printf '%s\n' "{{\"hello\":\"$hello\",\"app\":\"Finder\",\"task\":\"scroll down\"}}" >&3
read -r reply <&4; printf '%s' "$reply" > '{answered}'"#,
        home = home.display(),
        socket = socket.display(),
        early = early.display(),
        answered = answered.display()
    );
    let launchctl = |args: &[&str]| Command::new("/bin/launchctl").args(args).status();
    let job = format!("plunge-test-{}", std::process::id());
    launchctl(&["submit", "-l", &job, "--", "/bin/sh", "-c", &script]).unwrap();
    std::thread::sleep(Duration::from_secs(7));
    launchctl(&["remove", &job]).unwrap();
    let early = std::fs::read_to_string(&early).unwrap_or_default();
    let reply = std::fs::read_to_string(&answered).unwrap_or_default();
    let question = std::fs::read_to_string(&asked).unwrap_or_default();
    unsafe { kill(running.0.id() as i32, INTERRUPT) };
    let start = Instant::now();
    while running.0.try_wait().unwrap().is_none() && start.elapsed() < Duration::from_secs(5) {
        std::thread::sleep(Duration::from_millis(50));
    }
    let ended = running.0.try_wait().unwrap();
    let left = socket.exists();
    let _ = std::fs::remove_dir_all(&home);
    assert!(
        early.contains("hello") && !early.contains("asked.json") && !early.contains("ok"),
        "a task that came before the greeting was taken: {early}"
    );
    assert!(reply.contains("did not allow"), "{reply}");
    assert!(
        question.contains("Program: /usr/bin/nc")
            && question.contains("It says it was started as: /usr/bin/nc -U"),
        "{question}"
    );
    assert!(ended.is_some_and(|s| s.success()) && !left, "{ended:?}");
}
