mod common;

use common::{
    Browser, Mcp, ScreenWatch, Shown, finder_in_front, front_pid, launch, open_safari, to_front,
    watch_the_front, windows_front_to_back,
};
use serde_json::json;
use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

const ARTICLE: &str = r#"<!doctype html><html lang="ko"><head><meta charset="utf-8"><title>plunge long read</title>
<style>p{min-height:700px;font-size:20px}</style></head><body>
<h1>긴 글</h1><div id="list"></div><button id="more">더 보기</button><input aria-label="메모">
<script>
let n=0;
document.getElementById('more').onclick=()=>{n+=1;const p=document.createElement('p');p.textContent='문단 '+n+' 본문이에요';document.getElementById('list').appendChild(p)};
</script></body></html>"#;

fn send_to_back(pid: i32) -> i32 {
    let front = finder_in_front();
    assert_ne!(front, pid, "the browser stayed in front");
    front
}

fn read_twenty_pages(mcp: &mut Mcp, pid: i32) {
    let (err, tree) = mcp.call("observe", json!({"pid": pid}));
    assert!(!err && tree.contains("더 보기"), "{tree}");
    for page in 1..=20 {
        let lines = format!("click \"더 보기\"\nscroll \"문단 {page} 본문이에요\"");
        let (err, out) = mcp.call("act", json!({"pid": pid, "lines": lines}));
        assert!(!err, "page {page}: {out}");
    }
    let (_, tree) = mcp.call("observe", json!({"pid": pid, "all_text": true}));
    assert!(tree.contains("문단 20 본문이에요"), "{tree}");
    for text in ["첫 메모", "둘째 메모", "셋째 메모"] {
        let lines = format!("type \"메모\" \"{text}\"\nwait 300");
        let (err, out) = mcp.call("act", json!({"pid": pid, "lines": lines}));
        assert!(!err && out.contains(text), "{out}");
    }
}

#[test]
#[ignore = "drives a real Chrome window; run with cargo test --release -- --ignored --test-threads=1"]
fn a_long_page_is_read_in_chrome_without_changing_the_screen() {
    let chrome = launch("longread", ARTICLE);
    let front = send_to_back(chrome.pid);
    let mut mcp = Mcp::start();
    let watch = ScreenWatch::on(chrome.pid);
    read_twenty_pages(&mut mcp, chrome.pid);
    let new_tab = json!({"pid": chrome.pid, "lines": "click \"새 탭\"\nwait 1500"});
    let (err, out) = mcp.call("act", new_tab);
    assert!(!err, "{out}");
    assert_eq!(watch.changes(), Vec::<String>::new());
    assert_eq!(front_pid(), front);
}

#[test]
#[ignore = "reads a page in Safari; run with cargo test --release -- --ignored --test-threads=1"]
fn a_long_page_is_read_in_safari_without_changing_the_screen() {
    let page = open_safari(ARTICLE);
    let front = send_to_back(page.pid);
    let mut mcp = page.mcp();
    let watch = ScreenWatch::on(page.pid);
    read_twenty_pages(&mut mcp, page.pid);
    assert_eq!(watch.changes(), Vec::<String>::new());
    assert_eq!(front_pid(), front);
}

fn refused(mcp: &mut Mcp, chrome: &Browser, line: &str) {
    let args = json!({"pid": chrome.pid, "lines": line, "confirm": true, "observe": false});
    let (err, out) = mcp.call("act", args);
    assert!(
        err && out.contains("works only in front"),
        "{line} was not refused in the back:\n{out}"
    );
}

#[test]
#[ignore = "drives a real Chrome window; run with cargo test --release -- --ignored --test-threads=1"]
fn what_only_works_in_front_is_refused_and_the_screen_stays() {
    let chrome = launch("refuse", ARTICLE);
    let front = send_to_back(chrome.pid);
    let mut mcp = Mcp::start();
    let watch = ScreenWatch::on(chrome.pid);
    let (err, tree) = mcp.call("observe", json!({"pid": chrome.pid}));
    assert!(!err && tree.contains("메모"), "{tree}");
    for line in [
        "press pagedown",
        "press cmd+v",
        "press return",
        "write \"글\"",
    ] {
        refused(&mut mcp, &chrome, line);
    }
    let fill = json!({"pid": chrome.pid, "lines": "type \"메모\" \"뒤에서 쓴 글\""});
    let (err, out) = mcp.call("act", fill);
    assert!(!err && out.contains("뒤에서 쓴 글"), "{out}");
    let ask = json!({"pid": chrome.pid, "lines": "front", "observe": false});
    let (err, out) = mcp.call("act", ask);
    assert!(
        err && out.contains("needs the user's confirmation"),
        "{out}"
    );
    assert_eq!(watch.changes(), Vec::<String>::new());
    assert_eq!(front_pid(), front);
    let watch = ScreenWatch::on(chrome.pid);
    let allowed = json!({"pid": chrome.pid, "lines": "front\nclick \"메모\"\nwrite \" 앞에서\"", "confirm": true});
    let (err, out) = mcp.call("act", allowed);
    assert!(!err && out.contains("앞에서"), "{out}");
    assert_eq!(front_pid(), front, "the front was not given back");
    assert!(
        !watch.changes().is_empty(),
        "the watch missed a change it was there to see"
    );
}

#[test]
#[ignore = "drives a real Chrome window; run with cargo test --release -- --ignored --test-threads=1"]
fn the_front_is_given_back_before_the_waiting_starts() {
    const A_PASTE_MAY_TAKE: Duration = Duration::from_millis(1500);
    let chrome = launch("lend", ARTICLE);
    let front = send_to_back(chrome.pid);
    let mut mcp = Mcp::start();
    mcp.call("observe", json!({"pid": chrome.pid}));
    let act = |mcp: &mut Mcp, lines: &str| {
        let args = json!({"pid": chrome.pid, "lines": lines, "confirm": true});
        mcp.call("act", args)
    };
    let write = "front\nclick \"메모\"\nwrite \"잠깐 앞에서\"\nwait 3000";
    let ((err, out), seen) = watch_the_front(chrome.pid, || act(&mut mcp, write));
    println!("in front for {:?}", seen.jumps);
    assert!(!err && out.contains("잠깐 앞에서"), "{out}");
    assert_eq!(front_pid(), front, "the front was not given back");
    let longest = seen.jumps.iter().map(|j| j.lasted).max().unwrap();
    assert!(longest < A_PASTE_MAY_TAKE, "in front for {longest:?}");
    let (err, out) = act(&mut mcp, "press cmd+a");
    assert!(err && out.contains("works only in front"), "{out}");
    let (err, out) = act(&mut mcp, "front\nwait 300");
    assert!(!err, "{out}");
    assert_eq!(front_pid(), chrome.pid, "a front of its own was taken back");
}

fn drawn_by_plunge(all: &[Shown]) -> Vec<usize> {
    let out = Command::new("/usr/bin/pgrep")
        .args(["-x", "plunge"])
        .output()
        .unwrap();
    let pids: Vec<i64> = String::from_utf8_lossy(&out.stdout)
        .split_whitespace()
        .filter_map(|p| p.parse().ok())
        .collect();
    let own = |w: &Shown| pids.contains(&w.owner);
    (0..all.len()).filter(|i| own(&all[*i])).collect()
}

fn signs(all: &[Shown]) -> usize {
    let drawn = drawn_by_plunge(all);
    drawn.iter().filter(|i| all[**i].layer == 1000).count()
}

fn of(all: &[Shown], pid: i32) -> Option<usize> {
    let own = |w: &Shown| w.owner == i64::from(pid) && w.layer == 0;
    all.iter().position(own)
}

#[test]
#[ignore = "drives two real Chrome windows; run with cargo test --release -- --ignored --test-threads=1"]
fn only_the_small_sign_shows_over_another_window_and_only_while_plunge_works() {
    let below = launch("drawn-below", ARTICLE);
    let cover = launch("drawn-cover", "<title>cover</title><h1>cover</h1>");
    to_front(cover.pid);
    let mut mcp = Mcp::start_with(&[("PLUNGE_HUD", "on")]);
    let (_, tree) = mcp.call("observe", json!({"pid": below.pid}));
    assert!(tree.contains("더 보기"), "{tree}");
    let done = Arc::new(AtomicBool::new(false));
    let (stop, below_pid, cover_pid) = (done.clone(), below.pid, cover.pid);
    let watch = std::thread::spawn(move || {
        let (mut seen, mut wrong) = (0, Vec::new());
        while !stop.load(Ordering::SeqCst) {
            let all = windows_front_to_back();
            let mut drawn = drawn_by_plunge(&all);
            drawn.retain(|i| all[*i].layer < 1000);
            seen += usize::from(!drawn.is_empty() && signs(&all) == 1);
            let (over, under) = (of(&all, cover_pid), of(&all, below_pid));
            if drawn.iter().any(|i| Some(*i) < over || Some(*i) > under) {
                wrong.push(format!("{over:?} {drawn:?} {under:?}"));
            }
            std::thread::sleep(Duration::from_millis(15));
        }
        (seen, wrong)
    });
    let step = "click \"더 보기\"\nwait 400\n".repeat(4);
    let (err, out) = mcp.call("act", json!({"pid": below.pid, "lines": step}));
    done.store(true, Ordering::SeqCst);
    let (seen, wrong) = watch.join().unwrap();
    assert!(!err, "{out}");
    assert!(
        seen > 10,
        "the cursor, the outline and the sign were not there"
    );
    assert!(wrong.is_empty(), "drawn over another window: {wrong:?}");
    std::thread::sleep(Duration::from_secs(3));
    let still = signs(&windows_front_to_back());
    assert_eq!(still, 1, "the sign blinks between two calls");
    std::thread::sleep(Duration::from_secs(25));
    let left = drawn_by_plunge(&windows_front_to_back()).len();
    assert_eq!(left, 0, "the sign or the frame stayed after the work");
    assert_eq!(front_pid(), cover.pid);
}
