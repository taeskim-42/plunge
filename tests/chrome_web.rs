mod common;

use common::{
    Mcp, full_access, hold_clipboard, launch, launch_cold, launch_site, set_clipboard, to_front,
};
use serde_json::json;
use std::time::Duration;

const PAGE: &str = r#"<!doctype html><html lang="ko"><head><meta charset="utf-8"><title>plunge web test</title></head><body>
<div id="log"></div>
<header><span id="status"></span><button id="pub">발행</button><button id="save">저장</button><button id="dead">빈단추</button><button id="slow">느린변화</button><button id="tick">시계</button><span id="clock"></span></header>
<div id="help">도움말 <button aria-label="닫기" onclick="this.parentNode.remove()">x</button></div>
<div id="title" contenteditable="true" role="textbox" aria-label="제목"></div>
<script>
document.getElementById('pub').onclick=()=>{document.getElementById('status').textContent='발행됨'};
document.getElementById('save').onclick=()=>{document.getElementById('status').textContent='임시저장 완료'};
document.getElementById('slow').onclick=()=>{let k=0;const t=setInterval(()=>{const d=document.createElement('p');d.textContent='변화 '+(++k);document.getElementById('log').appendChild(d);if(k>=8)clearInterval(t)},150)};
document.getElementById('tick').onclick=()=>{setInterval(()=>{document.getElementById('clock').textContent=String(Date.now())},100)};
</script></body></html>"#;

#[test]
#[ignore = "drives a real Chrome window; run with cargo test --release -- --ignored --test-threads=1"]
fn chrome_pages_are_read_pressed_and_checked() {
    let chrome = launch("web", PAGE);
    let mut mcp = Mcp::start();
    let pid = chrome.pid;

    let (err, tree) = mcp.call("observe", json!({"pid": pid}));
    assert!(!err, "{tree}");
    assert!(
        tree.contains("page: file://"),
        "web content is not visible:\n{tree}"
    );
    assert!(tree.contains("button \"저장\""), "{tree}");

    let (err, out) = mcp.call(
        "act",
        json!({"pid": pid, "lines": "click \"닫기\"", "observe": false}),
    );
    assert!(err && out.contains("both in the web page"), "{out}");

    let (err, out) = mcp.call(
        "act",
        json!({"pid": pid, "lines": "click \"빈단추\"", "observe": false}),
    );
    assert!(err && out.contains("nothing in the page changed"), "{out}");

    let (err, out) = mcp.call(
        "act",
        json!({"pid": pid, "lines": "click \"느린변화\"\nclick \"빈단추\"", "observe": false}),
    );
    assert!(
        err && out.contains("nothing in the page changed"),
        "a change still under way counted as the press:\n{out}"
    );

    let (err, out) = mcp.call(
        "act",
        json!({"pid": pid, "lines": "click \"시계\"", "observe": false}),
    );
    assert!(!err, "{out}");
    let (err, out) = mcp.call(
        "act",
        json!({"pid": pid, "lines": "click \"빈단추\"", "observe": false}),
    );
    assert!(
        err && out.contains("nothing in the page changed"),
        "a ticking clock counted as the press:\n{out}"
    );

    let (err, out) = mcp.call(
        "act",
        json!({"pid": pid, "lines": "click \"저장\"\nexpect \"임시저장 완료\""}),
    );
    assert!(!err, "{out}");

    let (_, tree) = mcp.call("observe", json!({"pid": pid}));
    let publish = tree
        .lines()
        .find(|l| l.ends_with("button \"발행\""))
        .and_then(|l| l.split_whitespace().next())
        .unwrap()
        .to_string();
    let (held, out) = mcp.call(
        "act",
        json!({"pid": pid, "lines": format!("click \"느린변화\"\nclick {publish}")}),
    );
    assert!(
        held && out.contains("needs the user's confirmation"),
        "{out}"
    );
    assert!(
        !out.contains("After:"),
        "a held act must not hand out new numbers:\n{out}"
    );
    std::thread::sleep(Duration::from_secs(2));
    let (err, out) = mcp.call(
        "act",
        json!({"pid": pid, "lines": format!("click {publish}\nexpect \"발행됨\""), "confirm": true}),
    );
    assert!(
        !err,
        "the number pointed somewhere else after the hold:\n{out}"
    );

    to_front(pid);
    let held = hold_clipboard();
    set_clipboard("2027 시험 제목");
    let (refused, out) = mcp.call(
        "act",
        json!({"pid": pid, "lines": "front\nclick \"제목\"\npress cmd+v"}),
    );
    assert!(
        refused && out.contains("needs the user's confirmation"),
        "{out}"
    );
    let (err, out) = mcp.call(
        "act",
        json!({"pid": pid, "lines": "press cmd+v", "confirm": true}),
    );
    drop(held);
    assert!(!err, "{out}");
    assert!(
        out.contains("value=\"2027 시험 제목\""),
        "paste did not land:\n{out}"
    );
}

const LINKS: &str = r#"<!doctype html><html lang="ko"><head><meta charset="utf-8"><title>처음 쪽</title></head><body>
<a href="second.html" target="_blank">새 탭으로 열기</a><a href="second.html">여기서 열기</a><button>빈단추</button></body></html>"#;
const SECOND: &str = r#"<!doctype html><html lang="ko"><head><meta charset="utf-8"><title>둘째 쪽</title></head><body><p>둘째 쪽 글</p></body></html>"#;

#[test]
#[ignore = "drives a real Chrome window; run with cargo test --release -- --ignored --test-threads=1"]
fn opening_another_page_counts_as_a_change() {
    let chrome = launch_site("links", &[("page.html", LINKS), ("second.html", SECOND)]);
    let mut mcp = Mcp::start();
    let pid = chrome.pid;
    let (err, tree) = mcp.call("observe", json!({"pid": pid}));
    assert!(!err && tree.contains("새 탭으로 열기"), "{tree}");
    let (err, out) = mcp.call(
        "act",
        json!({"pid": pid, "lines": "click \"빈단추\"", "observe": false}),
    );
    assert!(err && out.contains("nothing in the page changed"), "{out}");
    let (err, out) = mcp.call(
        "act",
        json!({"pid": pid, "lines": "click \"여기서 열기\"\nexpect \"둘째 쪽 글\""}),
    );
    assert!(!err, "{out}");
    to_front(pid);
    let (err, out) = mcp.call("act", json!({"pid": pid, "lines": "front\npress cmd+left\nwait \"새 탭으로 열기\"", "confirm": true}));
    assert!(!err, "{out}");
    let (err, out) = mcp.call(
        "act",
        json!({"pid": pid, "lines": "click \"새 탭으로 열기\"\nexpect \"둘째 쪽 글\""}),
    );
    assert!(
        !err,
        "a link that opened a new tab looked like nothing:\n{out}"
    );
}

#[test]
#[ignore = "drives a real Chrome window; run with cargo test --release -- --ignored --test-threads=1"]
fn a_browser_still_starting_up_is_seen_in_the_end() {
    let mut mcp = Mcp::start();
    for round in 1..=3 {
        let chrome = launch_cold("cold", PAGE);
        let args = json!({"pid": chrome.pid});
        let (_, first) = mcp.call("observe", args.clone());
        std::thread::sleep(Duration::from_secs(2));
        let (err, later) = mcp.call("observe", args);
        assert!(
            !err && later.contains("button \"저장\""),
            "round {round}: the page never showed up\nfirst:\n{first}\nlater:\n{later}"
        );
    }
}

const LONG: &str = r#"<!doctype html><html lang="ko"><head><meta charset="utf-8"><title>긴 쪽</title></head><body>
<header style="position:sticky;top:0;background:#fff"><button onclick="document.getElementById('n').textContent=+document.getElementById('n').textContent+1">하나 더</button><span id="n">0</span></header>
<div id="text"></div><script>for(let i=0;i<200;i++){const p=document.createElement('p');p.textContent='문단 '+i;document.getElementById('text').append(p)}scrollTo(0,3000)</script></body></html>"#;

#[test]
#[ignore = "drives a real Chrome window; run with cargo test --release -- --ignored --test-threads=1"]
fn another_app_turning_full_access_off_does_not_stop_presses() {
    let chrome = launch("flag", LONG);
    let mut mcp = Mcp::start();
    let pid = chrome.pid;
    to_front(pid);
    let (err, tree) = mcp.call("observe", json!({"pid": pid}));
    assert!(!err && tree.contains("하나 더"), "{tree}");
    for round in 1..=3 {
        full_access(pid, Some(false));
        let (err, out) = mcp.call(
            "act",
            json!({"pid": pid, "lines": "front\nclick \"하나 더\"", "observe": false}),
        );
        assert!(!err, "round {round}:\n{out}");
        assert_eq!(full_access(pid, None), "true", "round {round}: left off");
    }
    let (_, tree) = mcp.call("observe", json!({"pid": pid}));
    assert!(
        tree.contains("text \"3\""),
        "three presses, not more:\n{tree}"
    );
}

const COUNTS_KEYS: &str = r#"<!doctype html><html lang="en"><head><meta charset="utf-8"><title>plunge last key</title></head><body>
<p id="count">0 keys</p>
<script>
let n=0;
addEventListener('keydown',e=>{if(e.key==='Escape'){document.getElementById('count').textContent=(++n)+' keys'}});
</script></body></html>"#;

#[test]
#[ignore = "drives a real Chrome window; run with cargo test --release -- --ignored --test-threads=1"]
fn a_key_sent_by_the_last_line_arrives_although_plunge_ends() {
    let chrome = launch("lastkey", COUNTS_KEYS);
    to_front(chrome.pid);
    for _ in 0..12 {
        let out = std::process::Command::new(env!("CARGO_BIN_EXE_plunge"))
            .args(["act", "--pid", &chrome.pid.to_string(), "--yes"])
            .arg("press escape")
            .env("PLUNGE_HUD", "off")
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stdout)
        );
    }
    let mut mcp = Mcp::start();
    let (_, tree) = mcp.call("observe", json!({"pid": chrome.pid}));
    assert!(tree.contains("12 keys"), "{tree}");
}
