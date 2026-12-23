mod common;

use common::{Mcp, ScreenWatch, finder_in_front, front_pid, launch, launch_url, to_front};
use serde_json::json;
use std::process::Command;
use std::time::{Duration, Instant};

fn dialogs() -> usize {
    let out = Command::new("/usr/bin/osascript")
        .args([
            "-e",
            "tell application \"System Events\" to get subrole of windows of (every process whose name is \"plunge\")",
        ])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout)
        .matches("AXDialog")
        .count()
}

fn address_bar(tree: &str) -> String {
    tree.lines()
        .find(|l| l.contains(" textfield "))
        .and_then(|l| l.split_whitespace().next())
        .unwrap_or_else(|| panic!("no address bar in:\n{tree}"))
        .to_string()
}

#[test]
#[ignore = "drives a real Chrome window and shows a dialog; run with cargo test --release -- --ignored --test-threads=1"]
fn an_unanswered_question_ends_with_the_call_and_leaves_nothing_on_screen() {
    let chrome = launch_url("askwait", "chrome://newtab");
    let mut mcp = Mcp::start_with(&[("PLUNGE_CONFIRM", "person"), ("PLUNGE_HUD", "on")]);
    let pid = chrome.pid;
    let front = finder_in_front();
    for round in 0..2 {
        let (_, tree) = mcp.call("observe", json!({"pid": pid}));
        let line = format!(
            "type {} \"plunge-test.example/{round}\"",
            address_bar(&tree)
        );
        let during = std::thread::spawn(|| {
            std::thread::sleep(Duration::from_secs(2));
            dialogs()
        });
        let start = Instant::now();
        let watch = ScreenWatch::on(pid);
        let (err, out) = mcp.call("act", json!({"pid": pid, "lines": line, "deadline_s": 4}));
        let took = start.elapsed();
        assert_eq!(watch.changes(), Vec::<String>::new());
        assert_eq!(during.join().unwrap(), 1, "the dialog never showed");
        assert_eq!(dialogs(), 0, "the dialog stayed on screen");
        println!(
            "round {round}: {took:?}\n{}",
            out.lines().take(3).collect::<Vec<_>>().join("\n")
        );
        assert!(err, "{out}");
        assert!(took < Duration::from_secs(7), "took {took:?}:\n{out}");
        assert!(out.contains("nobody answered"), "{out}");
        assert_eq!(front_pid(), front, "the dialog kept the front");
    }
}

#[test]
#[ignore = "drives a real Chrome window; run with cargo test --release -- --ignored --test-threads=1"]
fn nothing_is_typed_when_the_person_left_the_app_while_asked() {
    let chrome = launch_url("askfront", "chrome://newtab");
    let answer = "/usr/bin/open -a Finder; sleep 1";
    let mut mcp = Mcp::start_with(&[("PLUNGE_CONFIRM", "person"), ("PLUNGE_CONFIRM_CMD", answer)]);
    let pid = chrome.pid;
    let finder = finder_in_front();
    to_front(pid);
    let (_, tree) = mcp.call("observe", json!({"pid": pid}));
    let lines = format!(
        "click {}\nwrite \"plunge-test.example/x\"",
        address_bar(&tree)
    );
    let (err, out) = mcp.call("act", json!({"pid": pid, "lines": lines}));
    println!("{}", out.lines().take(4).collect::<Vec<_>>().join("\n"));
    assert!(
        err && out.contains("went to the back while plunge waited")
            && !out.contains("value=\"plunge-test.example/x\""),
        "{out}"
    );
    assert_eq!(front_pid(), finder, "plunge took the front back");
    let lines = format!("type {} \"plunge-test.example/y\"", address_bar(&out));
    let (err, out) = mcp.call("act", json!({"pid": pid, "lines": lines}));
    assert!(
        !err && out.contains("value=\"plunge-test.example/y\""),
        "{out}"
    );
}

#[test]
#[ignore = "drives a real Chrome window; run with cargo test --release -- --ignored --test-threads=1"]
fn an_allowed_press_counts_even_right_after_chrome_comes_back() {
    let page = r#"<!doctype html><title>plunge allowed press</title><button onclick="n.textContent=1+(+n.textContent)">Delete</button><p>pressed <b id=n>0</b></p>"#;
    let chrome = launch("askback", page);
    let pid = chrome.pid;
    let answer = format!(
        "/usr/bin/open -a Finder; sleep 1; /usr/bin/osascript -e 'tell application \"System Events\" to set frontmost of (first process whose unix id is {pid}) to true'"
    );
    let mut mcp = Mcp::start_with(&[
        ("PLUNGE_CONFIRM", "person"),
        ("PLUNGE_CONFIRM_CMD", answer.as_str()),
    ]);
    let (err, out) = mcp.call("act", json!({"pid": pid, "lines": "click \"Delete\""}));
    assert!(!err && out.contains("text \"1\""), "{out}");
}
