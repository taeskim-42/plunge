mod common;

use common::{Mcp, launch_url, to_front};
use serde_json::json;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::process::Command;
use std::time::{Duration, Instant};

const FIRST_LATE: u64 = 1_100;
const LATER: u64 = 200;
const DEFAULTS: [(&str, &str); 2] = [("PLUNGE_CONFIRM", "person"), ("PLUNGE_HUD", "on")];

fn calculators() -> Vec<String> {
    let out = Command::new("/usr/bin/pgrep")
        .args(["-x", "Calculator"])
        .output()
        .unwrap();
    String::from_utf8_lossy(&out.stdout)
        .split_whitespace()
        .map(str::to_string)
        .collect()
}

fn quit_calculator() {
    for pid in calculators() {
        Command::new("/bin/kill").arg(pid).status().unwrap();
    }
    std::thread::sleep(Duration::from_secs(1));
}

#[test]
#[ignore = "opens and closes Calculator; run with cargo test --release -- --ignored --test-threads=1"]
fn a_sum_in_calculator_needs_no_question_and_no_open_app() {
    quit_calculator();
    let mut mcp = Mcp::start_with(&DEFAULTS);
    let (err, out) = mcp.call("observe", json!({"app": "calculator"}));
    assert!(err && out.contains("is not running"), "{out}");
    let sum = "open\nclick @AllClear\nclick \"1\"\nclick \"2\"\nclick \"7\"\nclick @Multiply\nclick \"4\"\nclick \"6\"\nclick @Equals";
    let start = Instant::now();
    let (err, out) = mcp.call("act", json!({"app": "calculator", "lines": sum}));
    let took = start.elapsed();
    to_front(calculators()[0].parse().unwrap());
    let keys = "write \"12+1\"\nclick @Delete\npress 5\npress return";
    let (keys_err, keys_out) = mcp.call("act", json!({"app": "Calculator", "lines": keys}));
    quit_calculator();
    println!("{took:?}\n{out}\n{keys_out}");
    let digits: String = out.chars().filter(|c| *c != ',').collect();
    assert!(!err && digits.contains("5842"), "{out}");
    assert!(took < Duration::from_secs(12), "{took:?}");
    assert!(!keys_err, "{keys_out}");
}

#[test]
#[ignore = "opens a menu of Calculator; run with cargo test --release -- --ignored --test-threads=1"]
fn an_open_menu_in_calculator_ends_its_exception() {
    quit_calculator();
    let mut mcp = Mcp::start();
    let mut act = |lines: &str| mcp.call("act", json!({"app": "Calculator", "lines": lines}));
    let (err, out) = act("open");
    assert!(!err, "{out}");
    std::thread::sleep(Duration::from_secs(2));
    Command::new("/usr/bin/open")
        .args(["-a", "Calculator"])
        .status()
        .unwrap();
    std::thread::sleep(Duration::from_secs(1));
    let (err, out) = act("press 5");
    assert!(!err, "{out}");
    std::thread::sleep(Duration::from_secs(1));
    let script = "tell application \"System Events\" to tell process \"Calculator\" to click menu bar item 3 of menu bar 1";
    let mut opener = Command::new("/usr/bin/osascript")
        .args(["-e", script])
        .spawn()
        .unwrap();
    std::thread::sleep(Duration::from_secs(2));
    let (err, out) = act("press 5");
    let _ = opener.kill();
    let _ = opener.wait();
    quit_calculator();
    assert!(
        err && out.contains("needs the user's confirmation"),
        "{out}"
    );
}

fn late_by(path: &str) -> Option<u64> {
    path.strip_prefix("/late")?.parse().ok()
}

fn slow_site() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let site = format!("http://{}", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            std::thread::spawn(move || {
                let mut first = String::new();
                BufReader::new(stream.try_clone().unwrap())
                    .read_line(&mut first)
                    .unwrap();
                let path = first.split_whitespace().nth(1).unwrap_or("/").to_string();
                let late = late_by(&path);
                std::thread::sleep(Duration::from_millis(late.unwrap_or(0)));
                let next = late.map_or(FIRST_LATE, |ms| ms + LATER);
                let page = format!(
                    "<!doctype html><html lang=\"en\"><head><title>{path}</title></head><body><h1>This is {path}</h1><a href=\"/late{next}\">The late story</a> <button>Nothing here</button></body></html>"
                );
                let _ = write!(
                    stream,
                    "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{page}",
                    page.len()
                );
            });
        }
    });
    site
}

#[test]
#[ignore = "drives a real Chrome window; run with cargo test --release -- --ignored --test-threads=1"]
fn a_page_that_opens_late_is_waited_for_and_a_dead_button_is_not() {
    let site = slow_site();
    let chrome = launch_url("late", &format!("{site}/start"));
    let mut mcp = Mcp::start();
    for ms in (FIRST_LATE..=3_100).step_by(LATER as usize) {
        let lines = format!("click \"The late story\"\nexpect \"This is /late{ms}\"");
        let (err, out) = mcp.call(
            "act",
            json!({"pid": chrome.pid, "lines": lines, "observe": false}),
        );
        assert!(!err, "{ms} ms late: {out}");
    }
    let start = Instant::now();
    let (err, out) = mcp.call(
        "act",
        json!({"pid": chrome.pid, "lines": "click \"Nothing here\"", "observe": false}),
    );
    assert!(err && out.contains("nothing in the page changed"), "{out}");
    assert!(start.elapsed() < Duration::from_secs(5), "{out}");
}

#[test]
#[ignore = "drives a real Chrome window; run with cargo test --release -- --ignored --test-threads=1"]
fn every_step_to_another_site_asks() {
    let site = slow_site();
    let other = site.replace("127.0.0.1", "localhost");
    let chrome = launch_url("sites", &format!("{site}/start"));
    let asked = chrome.dir.join("asked");
    let answer = format!("/bin/cat >> '{}'", asked.display());
    let mut mcp = Mcp::start_with(&[
        ("PLUNGE_CONFIRM", "person"),
        ("PLUNGE_CONFIRM_CMD", answer.as_str()),
    ]);
    to_front(chrome.pid);
    let mut open = |address: String| {
        let (_, tree) = mcp.call("observe", json!({"pid": chrome.pid}));
        let bar = tree
            .lines()
            .find(|l| l.contains(" textfield "))
            .and_then(|l| l.split_whitespace().next())
            .unwrap();
        let lines = format!("type {bar} \"{address}\"\npress return\nwait 1500");
        let (err, out) = mcp.call("act", json!({"pid": chrome.pid, "lines": lines}));
        assert!(!err && out.contains(&format!("page: {address}")), "{out}");
        let said = std::fs::read_to_string(&asked).unwrap_or_default();
        said.split("\"kind\"")
            .filter(|q| q.contains("another site than the one on screen"))
            .count()
    };
    let mut questions = 0;
    for path in ["/one", "/one", "/two?q=notes"] {
        for address in [format!("{other}{path}"), format!("{site}/start")] {
            let now = open(address.clone());
            assert!(now > questions, "{address}: {now} questions, as before");
            questions = now;
        }
    }
}
