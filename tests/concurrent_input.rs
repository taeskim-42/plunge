mod common;

use common::{Mcp, launch, number_of};
use serde_json::json;
use std::process::Command;

fn front_pid() -> String {
    let out = Command::new("/usr/bin/osascript")
        .args([
            "-e",
            "tell application \"System Events\" to unix id of first process whose frontmost is true",
        ])
        .output()
        .unwrap();
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

fn send_to_back(pid: i32) -> String {
    Command::new("/usr/bin/osascript")
        .args(["-e", "tell application \"Finder\" to activate"])
        .status()
        .unwrap();
    let start = std::time::Instant::now();
    loop {
        let front = front_pid();
        if front != pid.to_string() {
            return front;
        }
        assert!(start.elapsed().as_secs() < 5, "Chrome stayed in front");
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
}

fn plunge(args: &[&str]) -> (bool, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_plunge"))
        .args(args)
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
}

const FIELDS: &str = r#"<!doctype html><html lang="ko"><head><meta charset="utf-8"><title>plunge concurrent test</title></head><body>
<input id="free" aria-label="자유칸">
<input id="held" aria-label="통제칸">
<script>
const held=document.getElementById('held');
let state='', keyed=0;
held.addEventListener('keydown',()=>{keyed=Date.now()});
held.addEventListener('input',()=>{if(Date.now()-keyed<300)state=held.value});
setInterval(()=>{if(held.value!==state)held.value=state},40);
</script></body></html>"#;

#[test]
#[ignore = "drives a real Chrome window; run with cargo test --release -- --ignored --test-threads=1"]
fn keys_reach_a_background_chrome_field_and_the_front_is_given_back() {
    let chrome = launch("bgwrite", FIELDS);
    let mut mcp = Mcp::start();
    let pid = chrome.pid;
    let front = send_to_back(pid);

    let (err, tree) = mcp.call("observe", json!({"pid": pid}));
    assert!(!err && tree.contains("자유칸"), "{tree}");
    let (err, out) = mcp.call(
        "act",
        json!({"pid": pid, "lines": "type \"자유칸\" \"\"\nwrite \"가나 plunge\""}),
    );
    assert!(!err, "{out}");
    assert!(
        out.contains("value=\"가나 plunge\""),
        "keys posted to the pid did not land in a background Chrome field:\n{out}"
    );
    assert_eq!(front_pid(), front, "plunge did not give the front back");
}

#[test]
#[ignore = "drives a real Chrome window; run with cargo test --release -- --ignored --test-threads=1"]
fn a_field_the_page_resets_is_an_error_not_ok() {
    let chrome = launch("reset", FIELDS);
    let mut mcp = Mcp::start();
    let pid = chrome.pid;
    let (err, tree) = mcp.call("observe", json!({"pid": pid}));
    assert!(!err && tree.contains("통제칸"), "{tree}");

    let (err, out) = mcp.call(
        "act",
        json!({"pid": pid, "lines": "type \"통제칸\" \"abc\"", "observe": false}),
    );
    assert!(
        err && out.contains("but the field shows"),
        "a value the page threw away was reported as typed:\n{out}"
    );

    let (err, out) = mcp.call(
        "act",
        json!({"pid": pid, "lines": "type \"자유칸\" \"그대로 남는 글\"", "observe": false}),
    );
    assert!(!err, "a plain field failed the read-back:\n{out}");

    let (err, out) = mcp.call(
        "act",
        json!({"pid": pid, "lines": "type \"통제칸\" \"\"\nwrite \"xyz\""}),
    );
    assert!(!err, "keystrokes into the reset field failed:\n{out}");
    assert!(out.contains("value=\"xyz\""), "{out}");
}

const SHIFTING: &str = r#"<!doctype html><html lang="ko"><head><meta charset="utf-8"><title>plunge stale test</title></head><body>
<div id="top"></div><span id="status"></span>
<button onclick="const p=document.createElement('button');p.textContent='끼어든단추';document.getElementById('top').appendChild(p)">끼우기</button>
<button onclick="document.getElementById('status').textContent='표시됨'">표시</button>
</body></html>"#;

#[test]
#[ignore = "drives a real Chrome window; run with cargo test --release -- --ignored --test-threads=1"]
fn a_number_from_an_old_tree_is_refused_by_the_cli() {
    let chrome = launch("stale", SHIFTING);
    let pid = chrome.pid.to_string();

    let (ok, tree) = plunge(&["tree", "--pid", &pid]);
    assert!(ok && tree.contains("표시"), "{tree}");
    let old = number_of(&tree, "button \"표시\"");

    let (ok, out) = plunge(&["act", "--pid", &pid, "click \"끼우기\""]);
    assert!(ok, "{out}");

    let (ok, out) = plunge(&["act", "--pid", &pid, &format!("click {old}")]);
    assert!(
        !ok && out.contains("changed since plunge tree"),
        "a number from the old tree was used on the new one:\n{out}"
    );

    let (ok, tree) = plunge(&["tree", "--pid", &pid]);
    assert!(ok, "{tree}");
    let new = number_of(&tree, "button \"표시\"");
    let (ok, out) = plunge(&[
        "act",
        "--pid",
        &pid,
        &format!("click {new}"),
        "expect \"표시됨\"",
    ]);
    assert!(ok, "{out}");
}

const TICKS: &str = r#"<!doctype html><html lang="ko"><head><meta charset="utf-8"><title>plunge tick test</title></head><body>
<label><input type="checkbox" id="agree" aria-label="모두 동의"> 모두 동의</label>
<button onclick="document.getElementById('out').textContent=document.getElementById('agree').checked?'동의함':'안 함'">다음</button>
<span id="out"></span>
<button onclick="const w=window.open('','_blank','popup,width=420,height=320');w.document.write('<title>둘째 창</title><input aria-label=둘째칸>');w.document.close()">새 창</button>
</body></html>"#;

#[test]
#[ignore = "drives a real Chrome window; run with cargo test --release -- --ignored --test-threads=1"]
fn a_ticked_box_counts_as_a_change_and_the_plan_goes_on() {
    let chrome = launch("tick", TICKS);
    let pid = chrome.pid.to_string();
    let (ok, out) = plunge(&[
        "act",
        "--pid",
        &pid,
        "--yes",
        "click \"모두 동의\"",
        "click \"다음\"",
        "expect \"동의함\"",
    ]);
    assert!(ok, "ticking a box stopped the plan:\n{out}");
    let (ok, tree) = plunge(&["tree", "--pid", &pid]);
    assert!(
        ok && tree.contains("checkbox \"모두 동의\" value=\"on\""),
        "the tree does not say the box is ticked:\n{tree}"
    );
}

#[test]
#[ignore = "drives a real Chrome window; run with cargo test --release -- --ignored --test-threads=1"]
fn keys_go_to_the_window_named_not_the_one_in_front() {
    let chrome = launch("window", TICKS);
    let pid = chrome.pid.to_string();
    let (ok, out) = plunge(&["act", "--pid", &pid, "--yes", "click \"새 창\""]);
    assert!(ok, "{out}");
    let start = std::time::Instant::now();
    while !plunge(&["tree", "--pid", &pid, "--window", "둘째 창"])
        .1
        .contains("둘째칸")
    {
        assert!(
            start.elapsed().as_secs() < 5,
            "the second window never showed"
        );
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
    Command::new("/usr/bin/osascript")
        .args([
            "-e",
            &format!("tell application \"System Events\" to perform action \"AXRaise\" of (first window of (first process whose unix id is {pid}) whose name starts with \"plunge tick test\")"),
        ])
        .status()
        .unwrap();
    let (ok, out) = plunge(&[
        "act",
        "--pid",
        &pid,
        "--window",
        "둘째 창",
        "--yes",
        "type \"둘째칸\" \"\"",
        "write \"창 고르기\"",
    ]);
    assert!(ok, "keys went to the wrong window:\n{out}");
    let (_, tree) = plunge(&["tree", "--pid", &pid, "--window", "둘째 창"]);
    assert!(tree.contains("value=\"창 고르기\""), "{tree}");
}

const UPLOAD: &str = r#"<!doctype html><html lang="ko"><head><meta charset="utf-8"><title>plunge file test</title></head><body>
<input type="file" id="f" aria-label="첨부 파일"><span id="name"></span>
<script>document.getElementById('f').addEventListener('change',e=>{document.getElementById('name').textContent='고른 파일 '+(e.target.files[0]||{}).name})</script>
</body></html>"#;

#[test]
#[ignore = "drives a real Chrome window; run with cargo test --release -- --ignored --test-threads=1"]
fn a_file_is_chosen_in_the_dialog_a_page_opened() {
    let chrome = launch("upload", UPLOAD);
    let pid = chrome.pid.to_string();
    let dir = std::env::temp_dir().join(format!("plunge-upload-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("고를 파일.txt");
    std::fs::write(&file, "plunge").unwrap();

    let (ok, out) = plunge(&["act", "--pid", &pid, "file \"/etc/hosts\""]);
    assert!(
        !ok && out.contains("no file dialog is open"),
        "file without an open dialog should refuse:\n{out}"
    );

    let (ok, out) = plunge(&[
        "act",
        "--pid",
        &pid,
        "--yes",
        "click \"첨부 파일: 선택된 파일 없음\"",
    ]);
    assert!(ok || out.contains("nothing in the page changed"), "{out}");
    let front = send_to_back(chrome.pid);

    let (ok, out) = plunge(&[
        "act",
        "--pid",
        &pid,
        "--yes",
        &format!("file \"{}\"", file.display()),
        "wait \"고른 파일 고를 파일.txt\"",
    ]);
    std::fs::remove_dir_all(&dir).ok();
    assert!(ok, "the file was not chosen:\n{out}");
    assert_eq!(front_pid(), front, "plunge did not give the front back");
}
