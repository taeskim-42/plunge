mod common;
mod pointer;

use common::{
    Browser, ITS_WINDOW, Mcp, ask_system_events, behind_finder, close_the_window,
    cover_with_finder, finder_in_front, frame_of, front_pid, launch_private_site, launch_site,
    launch_site_with_bubbles, new_window_from_outside, on_a_desktop_of_its_own, open_tab,
    size_of_the_screen, the_person_comes_to, until, watch_the_front,
};
use common::{place, windows_out_of_place};
use pointer::{
    Drawn, LIKE_HARDWARE, Point, click_from, drawn_by_plunge, owner_at, script, stop_buttons,
    windows_of,
};
use serde_json::json;
use std::cell::RefCell;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::time::{Duration, Instant};

const FIRST: &str = r#"<!doctype html><html lang="ko"><head><meta charset="utf-8"><title>first page</title></head><body>
<h1>첫 쪽</h1><button onclick="document.getElementById('o').textContent='눌림 '+(++n)">세기</button> <a href="/second" target="_blank">다른 탭으로</a> <a href="/own">여기서</a>
<p id="o">눌림 0</p><input aria-label="메모"><script>let n=0</script></body></html>"#;
const SECOND: &str = r#"<!doctype html><html lang="ko"><head><meta charset="utf-8"><title>second page</title></head><body><h1>둘째 쪽</h1>
<button onclick="document.getElementById('o').textContent='둘째 눌림 '+(++n)">둘째 단추</button><p id="o">둘째 눌림 0</p><script>let n=0</script></body></html>"#;
const OWN: &str = r#"<!doctype html><html lang="ko"><head><meta charset="utf-8"><title>own page</title></head><body><h1>제 쪽</h1>
<button onclick="document.getElementById('o').textContent='제 눌림 '+(++n)">제 단추</button><p id="o">제 눌림 0</p><script>let n=0</script></body></html>"#;
const FIELD: &str = r#"<!doctype html><html lang="ko"><head><meta charset="utf-8"><title>field page</title></head><body>
<textarea aria-label="큰 칸" style="position:fixed;inset:0;width:100%;height:100%"></textarea></body></html>"#;
const OPENER: &str = r#"<!doctype html><html lang="ko"><head><meta charset="utf-8"><title>opener page</title></head><body><h1>여는 쪽</h1>
<button onclick="window.open('popup.html','login','width=420,height=520')">로그인</button><p id="o">아직</p>
<script>addEventListener('message',()=>{document.getElementById('o').textContent='로그인됨'})</script></body></html>"#;
const POPUP: &str = r#"<!doctype html><html lang="ko"><head><meta charset="utf-8"><title>popup page</title></head><body><h1>작은 창</h1>
<button onclick="opener.postMessage('ok','*');setTimeout(()=>window.close(),300)">들어가기</button></body></html>"#;
const FRENCH: &str = "<p>Le matin, elle ouvre la fenêtre et regarde la rue encore vide. Les marchands installent leurs étals, le boulanger sort ses premiers pains, et les enfants partent lentement vers l'école en parlant de leurs vacances. Plus tard, elle descend acheter du café, des fruits et le journal.</p>";

fn site(name: &str) -> Browser {
    let browser = launch_site(name, &[("page.html", FIRST), ("second.html", SECOND)]);
    let second = format!("file://{}/second.html", browser.dir.display());
    open_tab(&browser, &second);
    browser
}

fn tabs_in_front(pid: i32) -> Vec<String> {
    let mut other = Mcp::start();
    let (_, tree) = other.call("observe", json!({"pid": pid}));
    let tabs = tree.lines().filter_map(|l| l.split_once(" radio "));
    tabs.map(|(_, tab)| tab.to_string()).collect()
}

fn go_to_tab(chrome: &Browser, title: &str) {
    let mut other = Mcp::start();
    let (_, tree) = other.call("observe", json!({"pid": chrome.pid}));
    let tab = tree
        .lines()
        .find(|l| l.contains(&format!(" radio \"{title}")))
        .and_then(|l| l.split_whitespace().next())
        .unwrap_or_else(|| panic!("no tab {title:?} in\n{tree}"));
    let lines = format!("click {tab}\nwait 500");
    let (err, out) = act(&mut other, chrome.pid, &lines);
    assert!(!err, "{out}");
    println!("went to {title:?}");
}

fn windows_shown(chrome: &Browser) -> Vec<i64> {
    let own = windows_of(&|owner| owner == chrome.pid);
    let mut all: Vec<i64> = own
        .iter()
        .filter(|w| w.layer == 0 && w.at.high > 200.0)
        .map(|w| w.id)
        .collect();
    all.sort_unstable();
    all
}

fn serve() -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            let mut asked = [0u8; 2048];
            let read = stream.read(&mut asked).unwrap_or(0);
            let asked = String::from_utf8_lossy(&asked[..read]).into_owned();
            let asked_for = asked.split(' ').nth(1);
            if asked_for == Some("/slow") {
                std::thread::sleep(Duration::from_secs(1));
            }
            let page = match asked_for {
                Some("/second") => SECOND,
                Some("/own") => OWN,
                Some("/field") => FIELD,
                _ => FIRST,
            };
            let _ = write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{page}",
                page.len()
            );
        }
    });
    port
}

fn act(mcp: &mut Mcp, pid: i32, lines: &str) -> (bool, String) {
    mcp.call("act", json!({"pid": pid, "lines": lines, "confirm": true}))
}

fn window_of(chrome: &Browser) -> Drawn {
    let own = windows_of(&|owner| owner == chrome.pid);
    *own.iter()
        .find(|w| w.layer == 0 && w.at.high > 200.0)
        .unwrap()
}

fn fills_the_screen(chrome: &Browser) {
    let (wide, high) = size_of_the_screen();
    for what in [
        format!("set position of {ITS_WINDOW} to {{0, 0}}"),
        format!("set size of {ITS_WINDOW} to {{{wide}, {high}}}"),
    ] {
        ask_system_events(chrome.pid, &what);
    }
}

fn a_free_point_of(chrome: &Browser) -> Point {
    let at = window_of(chrome).at;
    let across = |low: f64| {
        (1..10).map(move |n| Point {
            x: at.x + at.wide * f64::from(n) / 10.0,
            y: at.y + at.high * low,
        })
    };
    let mut points = [0.6, 0.75, 0.9].into_iter().flat_map(across);
    let free = points.find(|p| owner_at(*p) == chrome.pid);
    free.unwrap_or_else(|| panic!("something covers the lower half of {at:?}"))
}

#[test]
#[ignore = "drives a real Chrome window and draws over it; run with cargo test --release -- --ignored --test-threads=1"]
fn the_marks_lie_over_the_tab_and_the_page_and_follow_them() {
    let chrome = site("marks");
    let mut mcp = Mcp::start_with(&[("PLUNGE_HUD", "on")]);
    let (err, tree) = mcp.call("observe", json!({"pid": chrome.pid}));
    assert!(!err && tree.contains("둘째 쪽"), "{tree}");
    std::thread::sleep(Duration::from_millis(900));
    let window = window_of(&chrome).at;
    let marks = drawn_by_plunge();
    println!("window {window:?}");
    marks.iter().for_each(|m| println!("  {m:?}"));
    let inside = |m: &&Drawn| {
        m.at.x >= window.x - 1.0
            && m.at.y >= window.y - 1.0
            && m.at.x + m.at.wide <= window.x + window.wide + 1.0
            && m.at.y + m.at.high <= window.y + window.high + 1.0
    };
    let page = marks.iter().filter(inside).find(|m| {
        m.at.wide > window.wide * 0.9 && m.at.high > window.high * 0.6 && m.at.y > window.y + 40.0
    });
    assert!(page.is_some(), "no frame around the page");
    let tab = marks
        .iter()
        .filter(inside)
        .find(|m| m.at.wide < 400.0 && (24.0..60.0).contains(&m.at.high) && m.layer == 0);
    assert!(tab.is_some(), "no frame around the tab");
    assert_eq!(stop_buttons().len(), 1, "no Stop, or more than one");
    go_to_tab(&chrome, "first page");
    std::thread::sleep(Duration::from_millis(700));
    let over_the_page = |m: &Drawn| m.at.wide > window.wide * 0.9;
    let left = drawn_by_plunge();
    left.iter().for_each(|m| println!("  other tab {m:?}"));
    assert!(
        !left.iter().any(over_the_page),
        "the frame lies over the page of another tab"
    );
    go_to_tab(&chrome, "second page");
    std::thread::sleep(Duration::from_millis(700));
    assert!(drawn_by_plunge().iter().any(over_the_page));
    drop(mcp);
    std::thread::sleep(Duration::from_millis(700));
    assert!(
        drawn_by_plunge().is_empty(),
        "marks without a plunge at work"
    );
}

#[test]
#[ignore = "drives a real Chrome window; run with cargo test --release -- --ignored --test-threads=1"]
fn plunge_stays_in_its_tab() {
    let chrome = site("stays");
    let pid = chrome.pid;
    let mut mcp = Mcp::start();
    let (_, tree) = mcp.call("observe", json!({"pid": pid}));
    assert!(tree.contains("둘째 쪽"), "{tree}");
    go_to_tab(&chrome, "first page");
    std::thread::sleep(Duration::from_secs(4));
    let (err, out) = act(&mut mcp, pid, "click \"세기\"");
    assert!(
        err && out.contains("another tab is in front"),
        "worked in a tab it does not hold: {out}"
    );
    let (err, out) = mcp.call("observe", json!({"pid": pid}));
    assert!(err && !out.contains("첫 쪽"), "read another tab: {out}");
    go_to_tab(&chrome, "second page");
    std::thread::sleep(Duration::from_millis(500));
    let (err, out) = act(&mut mcp, pid, "click \"둘째 단추\"");
    assert!(!err && out.contains("둘째 눌림 1"), "{out}");
    go_to_tab(&chrome, "first page");
    std::thread::sleep(Duration::from_secs(4));
    let (err, tree) = mcp.call("observe", json!({"pid": pid, "tab": "front"}));
    assert!(!err && tree.contains("눌림 0"), "{tree}");
    let (err, out) = act(&mut mcp, pid, "click \"다른 탭으로\"\nwait 1500");
    assert!(
        !err,
        "a tab that plunge's own press opened was not followed: {out}"
    );
}

fn tab_in_front(pid: i32) -> String {
    let front = tabs_in_front(pid).into_iter();
    let mut front = front.filter(|t| t.contains("value=\"on\""));
    front.next().unwrap_or_default()
}

#[test]
#[ignore = "opens a window beside the one of a real Chrome of the test; run with cargo test --release -- --ignored --test-threads=1"]
fn visit_opens_a_window_beside_the_one_the_person_looks_at() {
    let chrome = site("beside");
    let pid = chrome.pid;
    let port = serve();
    the_person_comes_to(&chrome);
    let theirs = tabs_in_front(pid);
    let windows = windows_shown(&chrome);
    println!("before: {windows:?} {theirs:?}");
    let mut mcp = Mcp::start();
    let url = format!("http://127.0.0.1:{port}/first");
    let (err, out) = act(&mut mcp, pid, &format!("visit {}", json!(url)));
    println!("{}", out.lines().take(3).collect::<Vec<_>>().join(" / "));
    assert!(!err && out.contains("첫 쪽"), "{out}");
    let two = windows_shown(&chrome);
    assert_eq!(two.len(), windows.len() + 1, "no window of its own");
    assert_eq!(tabs_in_front(pid), theirs, "their window is not on top");
    let (err, out) = act(&mut mcp, pid, "click \"세기\"\ntype \"메모\" \"글\"");
    assert!(!err && out.contains("눌림 1"), "{out}");
    let slow = json!(format!("http://127.0.0.1:{port}/slow"));
    let lines = format!("visit {slow}\ntype \"메모\" \"다음 글\"\nclick \"세기\"");
    let (err, out) = act(&mut mcp, pid, &lines);
    assert!(!err && out.contains("다음 글"), "{out}");
    assert_eq!(tabs_in_front(pid), theirs, "typing took their window");
    let two = windows_shown(&chrome);
    assert_eq!(
        two.len(),
        windows.len() + 1,
        "the page before is still open"
    );
    let (err, out) = act(&mut mcp, pid, "close");
    assert!(!err && out.contains("holds no page"), "{out}");
    assert!(!out.contains("둘째 쪽"), "it read their page: {out}");
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!(windows_shown(&chrome), windows, "the window is still there");
}

#[test]
#[ignore = "opens a page in a real Chrome of the test behind the Finder; run with cargo test --release -- --ignored --test-threads=1"]
fn visit_takes_no_focus_from_another_app_on_the_same_desktop() {
    let chrome = site("visible");
    let pid = chrome.pid;
    let port = serve();
    let finder = finder_in_front();
    let windows = windows_shown(&chrome);
    let theirs = tab_in_front(pid);
    let mut mcp = Mcp::start();
    let url = format!("http://127.0.0.1:{port}/first");
    let lines = format!("visit {}\nclick \"세기\"", json!(url));
    let ((err, out), seen) = watch_the_front(pid, || act(&mut mcp, pid, &lines));
    println!("visit behind the Finder: {:?} {out}", seen.jumps);
    assert!(!err && out.contains("눌림 1"), "{out}");
    assert!(seen.jumps.is_empty(), "{:?}", seen.jumps);
    assert_eq!(front_pid(), finder);
    assert_eq!(windows_shown(&chrome), windows, "it opened a window");
    let ((err, out), seen) = watch_the_front(pid, || act(&mut mcp, pid, "close"));
    assert!(!err, "{out}");
    assert!(seen.jumps.is_empty(), "{:?}", seen.jumps);
    assert_eq!(tab_in_front(pid), theirs, "not the tab they left");
}

#[test]
#[ignore = "opens a page in a real Chrome of the test that is on another desktop; run with cargo test --release -- --ignored --test-threads=1"]
fn visit_works_while_chrome_is_on_another_desktop_without_moving_the_screen() {
    let chrome = site("away");
    on_a_desktop_of_its_own(&chrome);
    behind_finder(&chrome);
    works_while_nobody_sees_chrome(&chrome, true);
}

#[test]
#[ignore = "opens a page in a real Chrome of the test that the Finder covers completely; run with cargo test --release -- --ignored --test-threads=1"]
fn visit_works_while_another_window_covers_all_of_chrome() {
    let chrome = site("covered");
    let (wide, high) = size_of_the_screen();
    let _cover = cover_with_finder(&chrome, (wide, high - 90));
    works_while_nobody_sees_chrome(&chrome, false);
}

#[test]
#[ignore = "opens a page in a real Chrome of the test under a Finder window that fills the screen; run with cargo test --release -- --ignored --test-threads=1"]
fn visit_works_while_another_app_fills_the_screen() {
    let chrome = site("beneath");
    let _cover = cover_with_finder(&chrome, size_of_the_screen());
    works_while_nobody_sees_chrome(&chrome, false);
}

#[test]
#[ignore = "fills the screen with a real Chrome of the test and lets visit open a window behind it; run with cargo test --release -- --ignored --test-threads=1"]
fn a_window_of_plunge_goes_on_behind_one_that_fills_the_screen() {
    let chrome = site("filled");
    let pid = chrome.pid;
    let port = serve();
    fills_the_screen(&chrome);
    the_person_comes_to(&chrome);
    let theirs = tabs_in_front(pid);
    let mut mcp = Mcp::start();
    let first = json!(format!("http://127.0.0.1:{port}/first"));
    let (err, out) = act(&mut mcp, pid, &format!("visit {first}\nwait 4000"));
    assert!(!err && out.contains("첫 쪽"), "{out}");
    let (err, out) = act(&mut mcp, pid, "click \"세기\"\ntype \"메모\" \"글\"");
    assert!(!err && out.contains("눌림 1"), "{out}");
    let link = "click \"여기서\"\nwait 700\nclick \"제 단추\"";
    let (err, out) = act(&mut mcp, pid, link);
    assert!(!err && out.contains("제 눌림 1"), "{out}");
    assert_eq!(tabs_in_front(pid), theirs, "their window is not on top");
}

#[test]
#[ignore = "opens pages in a real Chrome of the test under a Finder window of the same size; run with cargo test --release -- --ignored --test-threads=1"]
fn a_window_as_large_as_its_cover_comes_home_each_time() {
    let chrome = site("same-size");
    let port = serve();
    let (wide, high) = size_of_the_screen();
    let size = (wide, high - 90);
    let _cover = cover_with_finder(&chrome, size);
    place(chrome.pid, (0, 30), size);
    let at_home = frame_of(&chrome);
    let mut mcp = Mcp::start();
    for name in ["/own", "/first"] {
        finder_in_front();
        let page = json!(format!("http://127.0.0.1:{port}{name}"));
        let (err, out) = act(&mut mcp, chrome.pid, &format!("visit {page}"));
        assert!(!err, "{out}");
        println!("{name}: home {at_home}, now {}", frame_of(&chrome));
        assert_eq!(windows_out_of_place(), 1, "it did not have to move");
        the_person_comes_to(&chrome);
        until("their window did not go back", || {
            frame_of(&chrome) == at_home
        });
        until("plunge goes on moving it", || windows_out_of_place() == 0);
    }
}

#[test]
#[ignore = "kills plunge while it works in a real Chrome of the test that the Finder covers; run with cargo test --release -- --ignored --test-threads=1"]
fn a_window_goes_back_even_if_plunge_is_killed() {
    let chrome = site("killed");
    let port = serve();
    let _cover = cover_with_finder(&chrome, size_of_the_screen());
    let place = frame_of(&chrome);
    let own = json!(format!("http://127.0.0.1:{port}/own"));
    let visits_and_dies = |env: &[(&str, &str)]| {
        let mut mcp = Mcp::start_with(env);
        let (err, out) = act(&mut mcp, chrome.pid, &format!("visit {own}"));
        assert!(!err && out.contains("제 쪽"), "{out}");
        assert_ne!(frame_of(&chrome), place, "their window did not move");
    };
    visits_and_dies(&[("PLUNGE_HUD", "on")]);
    until("their window stayed away", || frame_of(&chrome) == place);
    visits_and_dies(&[("PLUNGE_HUD", "off")]);
    assert_ne!(
        frame_of(&chrome),
        place,
        "without marks nobody is left to put it back"
    );
    let _next = Mcp::start();
    until("the next plunge did not put it back", || {
        frame_of(&chrome) == place
    });
}

#[test]
#[ignore = "asks for a page while a real Chrome of the test is on another desktop; run with cargo test --release -- --ignored --test-threads=1"]
fn visit_asks_before_it_opens_a_window_where_chrome_has_none() {
    let chrome = site("asked");
    let port = serve();
    on_a_desktop_of_its_own(&chrome);
    behind_finder(&chrome);
    let asked = chrome.dir.join("asked.json");
    let says_no = format!("cat > '{}'; false", asked.display());
    let mut mcp = Mcp::start_with(&[
        ("PLUNGE_CONFIRM", "person"),
        ("PLUNGE_CONFIRM_CMD", says_no.as_str()),
    ]);
    let windows = windows_shown(&chrome);
    let lines = format!("visit {}", json!(format!("http://127.0.0.1:{port}/own")));
    let ((err, out), seen) = watch_the_front(chrome.pid, || act(&mut mcp, chrome.pid, &lines));
    let question = std::fs::read_to_string(&asked).unwrap_or_default();
    println!("{question}");
    assert!(question.contains("Chrome comes forward") || question.contains("앞으로 나와요"));
    assert!(err && seen.jumps.is_empty() && !seen.moved, "{out}");
    assert_eq!(windows_shown(&chrome), windows, "it opened a window");
}

#[test]
#[ignore = "asks for a page while a real Chrome of the test has only an Incognito window; run with cargo test --release -- --ignored --test-threads=1"]
fn visit_asks_before_it_opens_a_normal_window_beside_private_ones() {
    let chrome = launch_private_site("private", &[("page.html", FIRST)]);
    let port = serve();
    finder_in_front();
    let asked = chrome.dir.join("asked.json");
    let says_no = format!("cat > '{}'; false", asked.display());
    let mut mcp = Mcp::start_with(&[
        ("PLUNGE_CONFIRM", "person"),
        ("PLUNGE_CONFIRM_CMD", says_no.as_str()),
    ]);
    let windows = windows_shown(&chrome);
    let lines = format!("visit {}", json!(format!("http://127.0.0.1:{port}/own")));
    let ((err, out), seen) = watch_the_front(chrome.pid, || act(&mut mcp, chrome.pid, &lines));
    let question = std::fs::read_to_string(&asked).unwrap_or_default();
    println!("{question}");
    let pid = chrome.pid;
    let windows_named = script(&format!(
        "tell application \"System Events\" to tell (first process whose unix id is {pid}) to get {{role, subrole, name}} of windows"
    ));
    println!("the windows of Chrome: {windows_named}");
    assert!(question.contains("only Incognito or guest windows") || question.contains("시크릿"));
    assert!(err && seen.jumps.is_empty() && !seen.moved, "{out}");
    assert_eq!(windows_shown(&chrome), windows, "it opened a window");
}

#[test]
#[ignore = "closes the tab of plunge in a real Chrome of the test; run with cargo test --release -- --ignored --test-threads=1"]
fn a_tab_they_close_takes_its_permission_along() {
    let chrome = site("permission");
    let pid = chrome.pid;
    let port = serve();
    let page = |name: &str| json!(format!("http://127.0.0.1:{port}{name}"));
    let asked = chrome.dir.join("asked.log");
    let goes_on = format!("cat >> '{0}'; echo >> '{0}'; echo 'go on'", asked.display());
    let times_asked = || {
        let log = std::fs::read_to_string(&asked).unwrap_or_default();
        log.lines().filter(|l| l.contains("risky-step")).count()
    };
    finder_in_front();
    let mut mcp = Mcp::start_with(&[
        ("PLUNGE_CONFIRM", "person"),
        ("PLUNGE_CONFIRM_CMD", goes_on.as_str()),
        ("PLUNGE_HUD", "on"),
    ]);
    let mut visit = |name: &str| {
        let (err, out) = act(&mut mcp, pid, &format!("visit {}", page(name)));
        assert!(!err, "{out}");
        println!("{name}: asked {} time(s) so far", times_asked());
    };
    visit("/own");
    assert_eq!(times_asked(), 1, "it did not ask at first");
    visit("/first");
    assert_eq!(times_asked(), 1, "the permission did not go along");
    let mut other = Mcp::start();
    let (_, tree) = other.call("observe", json!({"pid": pid}));
    let chosen = tree
        .lines()
        .position(|l| l.contains(" radio ") && l.contains("value=\"on\""));
    let button = chosen.and_then(|at| tree.lines().skip(at).find(|l| l.contains(" button ")));
    let number = button.and_then(|l| l.split_whitespace().next()).unwrap();
    let (err, out) = act(&mut other, pid, &format!("click {number}\nwait 700"));
    assert!(!err, "{out}");
    visit("/own");
    assert_eq!(times_asked(), 2, "a closed tab still allowed the next one");
}

fn works_while_nobody_sees_chrome(chrome: &Browser, in_a_window_of_its_own: bool) {
    let pid = chrome.pid;
    let port = serve();
    let page = |name: &str| json!(format!("http://127.0.0.1:{port}{name}"));
    let front = front_pid();
    let (windows, place) = (windows_shown(chrome), frame_of(chrome));
    let mut mcp = Mcp::start();
    let mut watched = |what: &str, lines: String| {
        let start = Instant::now();
        let ((err, out), seen) = watch_the_front(pid, || act(&mut mcp, pid, &lines));
        println!(
            "{what}: {} ms, jumps {:?}, screen moved {}, Chrome at {}",
            start.elapsed().as_millis(),
            seen.jumps,
            seen.moved,
            frame_of(chrome)
        );
        assert!(!err, "{out}");
        assert!(!seen.moved, "the screen moved");
        (out, seen.jumps)
    };
    println!("at first: Chrome at {place}");
    let lines = format!(
        "visit {}\nclick \"세기\"\ntype \"메모\" \"글\"",
        page("/first")
    );
    let (out, jumps) = watched("the first page", lines);
    assert!(out.contains("눌림 1"), "{out}");
    let is_short = |j: &common::Jump| j.lasted < Duration::from_millis(150);
    assert!(jumps.iter().all(is_short), "{jumps:?}");
    assert_eq!(front_pid(), front, "the front did not go back");
    if !in_a_window_of_its_own {
        assert!(jumps.is_empty(), "{jumps:?}");
        assert_eq!(windows_shown(chrome), windows, "it opened a window");
    }
    let mut quietly = |what: &str, lines: String, shows: &str| {
        let (out, jumps) = watched(what, lines);
        assert!(out.contains(shows) && jumps.is_empty(), "{jumps:?} {out}");
    };
    let later = "wait 4000\nclick \"세기\"";
    quietly("after four seconds", later.into(), "눌림 2");
    let link = "click \"여기서\"\nwait 700\nclick \"제 단추\"";
    quietly("a link in the page", link.into(), "제 눌림 1");
    let lines = format!("visit {}\nclick \"세기\"", page("/first"));
    quietly("the next page", lines, "눌림 1");
    if !in_a_window_of_its_own {
        the_person_comes_to(chrome);
        until("their window did not go back", || frame_of(chrome) == place);
        until("the tab they left did not come back", || {
            tab_in_front(pid).contains("second page")
        });
        finder_in_front();
    }
    quietly("closing it", "close".into(), "");
}

#[test]
#[ignore = "opens a page behind the Finder in a real Chrome of the test; run with cargo test --release -- --ignored --test-threads=1"]
fn visit_works_in_a_tab_behind_and_gives_the_tab_they_left_back() {
    let chrome = site("behind");
    let pid = chrome.pid;
    let port = serve();
    finder_in_front();
    let mut mcp = Mcp::start();
    let url = format!("http://127.0.0.1:{port}/first");
    let start = Instant::now();
    let ((err, out), seen) =
        watch_the_front(pid, || act(&mut mcp, pid, &format!("visit {}", json!(url))));
    println!(
        "visit took {} ms, jumps {:?}: {}",
        start.elapsed().as_millis(),
        seen.jumps,
        out.lines().take(3).collect::<Vec<_>>().join(" / ")
    );
    assert!(!err && out.contains("첫 쪽"), "{out}");
    assert!(seen.jumps.is_empty(), "{:?}", seen.jumps);
    let next = format!("http://127.0.0.1:{port}/own");
    let lines = format!(
        "click \"세기\"\ntype \"메모\" \"글\"\nvisit {}\nclick \"제 단추\"",
        json!(next)
    );
    let ((err, out), seen) = watch_the_front(pid, || act(&mut mcp, pid, &lines));
    println!("the next page, jumps {:?}", seen.jumps);
    assert!(!err && out.contains("제 눌림 1"), "{out}");
    assert!(seen.jumps.is_empty(), "{:?}", seen.jumps);
    the_person_comes_to(&chrome);
    until("the tab they left did not come back", || {
        tab_in_front(pid).contains("second page")
    });
    finder_in_front();
    let ((err, out), seen) = watch_the_front(pid, || act(&mut mcp, pid, "click \"제 단추\""));
    assert!(!err && out.contains("제 눌림 2"), "{out}");
    assert!(seen.jumps.is_empty(), "{:?}", seen.jumps);
    let before = tabs_in_front(pid).len();
    let (err, out) = act(&mut mcp, pid, "close");
    assert!(!err, "{out}");
    let left = tabs_in_front(pid);
    assert_eq!(left.len(), before - 1, "{left:?}");
    let (err, out) = act(&mut mcp, pid, "visit \"javascript:alert(1)\"");
    assert!(err && out.contains("only http"), "{out}");
}

fn keyboard_in(pid: i32) -> String {
    let field = "value of attribute \"AXFocusedUIElement\"";
    ask_system_events(pid, &format!("get role of ({field})"))
}

#[test]
#[ignore = "opens a page in a real Chrome of the test and looks at it like a person; run with cargo test --release -- --ignored --test-threads=1"]
fn a_page_of_plunge_that_the_person_picks_stays_in_front() {
    let chrome = site("picked");
    let pid = chrome.pid;
    let port = serve();
    finder_in_front();
    let mut mcp = Mcp::start();
    let url = format!("http://127.0.0.1:{port}/own");
    let (err, out) = act(&mut mcp, pid, &format!("visit {}", json!(url)));
    assert!(!err && out.contains("제 쪽"), "{out}");
    assert!(tab_in_front(pid).contains("own page"));
    the_person_comes_to(&chrome);
    until("the tab they left did not come back", || {
        tab_in_front(pid).contains("second page")
    });
    go_to_tab(&chrome, "own page");
    std::thread::sleep(Duration::from_secs(2));
    let front = tab_in_front(pid);
    assert!(front.contains("own page"), "taken away again: {front}");
    let (err, out) = act(&mut mcp, pid, "click \"제 단추\"");
    assert!(!err && out.contains("제 눌림 1"), "{out}");
}

#[test]
#[ignore = "closes the window of a real Chrome of the test and lets visit open one behind the Finder; run with cargo test --release -- --ignored --test-threads=1"]
fn visit_opens_a_window_where_there_is_none_and_gives_the_front_back() {
    let chrome = site("no-window");
    let pid = chrome.pid;
    let port = serve();
    println!("closing: {}", close_the_window(&chrome));
    until("the window did not close", || {
        windows_shown(&chrome).is_empty()
    });
    let finder = finder_in_front();
    let mut mcp = Mcp::start();
    let lines = format!(
        "visit {}\nclick \"세기\"",
        json!(format!("http://127.0.0.1:{port}/first"))
    );
    let start = Instant::now();
    let ((err, out), seen) = watch_the_front(pid, || act(&mut mcp, pid, &lines));
    println!(
        "visit without a window took {} ms, jumps {:?}",
        start.elapsed().as_millis(),
        seen.jumps
    );
    assert!(!err && out.contains("눌림 1"), "{out}");
    assert_eq!(front_pid(), finder, "the front did not go back");
    assert_eq!(windows_shown(&chrome).len(), 1);
    let own = json!(format!("http://127.0.0.1:{port}/own"));
    let lines = format!("visit {own}\nclick \"제 단추\"");
    let start = Instant::now();
    let ((err, out), seen) = watch_the_front(pid, || act(&mut mcp, pid, &lines));
    println!("the next page took {} ms", start.elapsed().as_millis());
    assert!(!err && out.contains("제 눌림 1"), "{out}");
    assert!(seen.jumps.is_empty(), "{:?}", seen.jumps);
    assert_eq!(tabs_in_front(pid).len(), 1, "the page before is still open");
    let (err, out) = act(&mut mcp, pid, "close");
    assert!(!err, "{out}");
    until("the window is still there", || {
        windows_shown(&chrome).is_empty()
    });
}

#[test]
#[ignore = "opens pages in a real Chrome of the test and clicks into them like a person; run with cargo test --release -- --ignored --test-threads=1"]
fn a_page_of_plunge_stays_while_they_use_a_field_in_it() {
    let chrome = site("clicked");
    fills_the_screen(&chrome);
    let pid = chrome.pid;
    let port = serve();
    let mut mcp = Mcp::start();
    let visit = |mcp: &mut Mcp, page: &str| {
        let url = json!(format!("http://127.0.0.1:{port}{page}"));
        let (err, out) = act(mcp, pid, &format!("visit {url}"));
        assert!(!err, "{out}");
    };
    finder_in_front();
    visit(&mut mcp, "/field");
    assert!(tab_in_front(pid).contains("field page"));
    click_from(a_free_point_of(&chrome), LIKE_HARDWARE, pid);
    until("the click did not bring the browser forward", || {
        front_pid() == pid
    });
    std::thread::sleep(Duration::from_secs(2));
    let front = tab_in_front(pid);
    assert!(front.contains("field page"), "taken away: {front}");
    println!(
        "after the click that brought it forward: {}",
        keyboard_in(pid)
    );
    click_from(a_free_point_of(&chrome), LIKE_HARDWARE, pid);
    until(
        "the second click did not put the cursor into the field",
        || keyboard_in(pid) == "AXTextArea",
    );
    std::thread::sleep(Duration::from_secs(1));
    finder_in_front();
    the_person_comes_to(&chrome);
    std::thread::sleep(Duration::from_secs(2));
    let front = tab_in_front(pid);
    let they_fetched = "gone after they fetched a password from another app";
    assert!(front.contains("field page"), "{they_fetched}: {front}");
    finder_in_front();
    let elsewhere = json!(format!("http://127.0.0.1:{port}/own"));
    std::thread::sleep(Duration::from_secs(27));
    for lines in [format!("visit {elsewhere}"), "close".into()] {
        let (err, out) = act(&mut mcp, pid, &lines);
        let kept = err && out.contains("typing in plunge's page themselves");
        assert!(kept, "{lines} took the page they fill in: {out}");
    }
    assert!(tab_in_front(pid).contains("field page"));
    the_person_comes_to(&chrome);
    std::thread::sleep(Duration::from_secs(1));
    let windows = windows_shown(&chrome);
    visit(&mut mcp, "/first");
    let tabs = tabs_in_front(pid);
    println!("after a visit while they look at plunge's page: {tabs:?}");
    assert_eq!(windows_shown(&chrome), windows, "it opened a window");
    assert!(!tabs.iter().any(|t| t.contains("field page")), "{tabs:?}");
    finder_in_front();
    the_person_comes_to(&chrome);
    until("the tab they left did not come back", || {
        tab_in_front(pid).contains("second page")
    });
    finder_in_front();
    visit(&mut mcp, "/own");
    assert!(tab_in_front(pid).contains("own page"));
    click_from(a_free_point_of(&chrome), LIKE_HARDWARE, pid);
    until("a click beside everything kept their tab away", || {
        tab_in_front(pid).contains("second page")
    });
}

#[test]
#[ignore = "clicks once into a real Chrome of the test like a person and goes to another app; run with cargo test --release -- --ignored --test-threads=1"]
fn a_page_stays_after_one_click_that_only_brought_the_browser_forward() {
    let chrome = site("once");
    fills_the_screen(&chrome);
    let pid = chrome.pid;
    let port = serve();
    let mut mcp = Mcp::start();
    finder_in_front();
    let field = json!(format!("http://127.0.0.1:{port}/field"));
    let (err, out) = act(&mut mcp, pid, &format!("visit {field}"));
    assert!(!err, "{out}");
    click_from(a_free_point_of(&chrome), LIKE_HARDWARE, pid);
    until("the click did not bring the browser forward", || {
        front_pid() == pid
    });
    std::thread::sleep(Duration::from_secs(2));
    println!("the keyboard is in: {}", keyboard_in(pid));
    finder_in_front();
    let elsewhere = json!(format!("http://127.0.0.1:{port}/own"));
    let (err, out) = act(&mut mcp, pid, &format!("visit {elsewhere}"));
    let kept = err && out.contains("typing in plunge's page themselves");
    assert!(kept, "it left the page whose field they had clicked: {out}");
    the_person_comes_to(&chrome);
    std::thread::sleep(Duration::from_secs(2));
    let front = tab_in_front(pid);
    assert!(front.contains("field page"), "covered: {front}");
}

#[test]
#[ignore = "lets two plunges work in one real Chrome of the test; run with cargo test --release -- --ignored --test-threads=1"]
fn two_plunges_take_turns_in_one_browser() {
    let chrome = site("two");
    let pid = chrome.pid;
    let port = serve();
    finder_in_front();
    let (mut one, mut two) = (Mcp::start(), Mcp::start());
    let visit = |mcp: &mut Mcp, page: &str| {
        let url = json!(format!("http://127.0.0.1:{port}{page}"));
        let (err, out) = act(mcp, pid, &format!("visit {url}"));
        assert!(!err, "{out}");
    };
    visit(&mut one, "/own");
    visit(&mut two, "/first");
    let presses = |mcp: &mut Mcp, button: &str, says: &str| {
        for n in 1..=6 {
            let (err, out) = act(mcp, pid, &format!("click \"{button}\""));
            assert!(!err && out.contains(&format!("{says} {n}")), "{out}");
        }
    };
    let start = Instant::now();
    std::thread::scope(|s| {
        s.spawn(|| presses(&mut one, "제 단추", "제 눌림"));
        s.spawn(|| presses(&mut two, "세기", "눌림"));
    });
    println!(
        "12 presses of two plunges: {} ms",
        start.elapsed().as_millis()
    );
    the_person_comes_to(&chrome);
    until("the tab they left did not come back", || {
        tab_in_front(pid).contains("second page")
    });
}

#[test]
#[ignore = "opens a page in a real Chrome of the test and ends plunge; run with cargo test --release -- --ignored --test-threads=1"]
fn the_tab_they_left_comes_back_when_plunge_ends() {
    let chrome = site("ended");
    let pid = chrome.pid;
    let port = serve();
    let _cover = cover_with_finder(&chrome, size_of_the_screen());
    let place = frame_of(&chrome);
    let mut mcp = Mcp::start();
    let url = format!("http://127.0.0.1:{port}/own");
    let (err, out) = act(&mut mcp, pid, &format!("visit {}", json!(url)));
    assert!(!err && out.contains("제 쪽"), "{out}");
    mcp.ends_as_its_agent_does();
    until("their window did not go back", || {
        frame_of(&chrome) == place
    });
    until("the tab they left did not come back", || {
        tab_in_front(pid).contains("second page")
    });
}

#[test]
#[ignore = "drives a real Chrome window that opens a popup; run with cargo test --release -- --ignored --test-threads=1"]
fn plunge_goes_into_a_popup_of_its_own_press_and_comes_back() {
    let files = [("page.html", OPENER), ("popup.html", POPUP)];
    into_the_popup_and_back(&launch_site("popup", &files));
}

#[test]
#[ignore = "drives a real Chrome that offers to translate the page and its popup; run with cargo test --release -- --ignored --test-threads=1"]
fn a_bubble_over_a_popup_does_not_hide_it_from_plunge() {
    let foreign = |page: &str| page.replace("lang=\"ko\"", "lang=\"fr\"") + FRENCH;
    let (opener, popup) = (foreign(OPENER), foreign(POPUP));
    let files = [
        ("page.html", opener.as_str()),
        ("popup.html", popup.as_str()),
    ];
    into_the_popup_and_back(&launch_site_with_bubbles("bubbles", &files));
}

fn into_the_popup_and_back(chrome: &Browser) {
    let mcp = RefCell::new(Mcp::start());
    let seen = RefCell::new(String::new());
    let shows = |what: &str| {
        let (_, tree) = mcp.borrow_mut().call("observe", json!({"pid": chrome.pid}));
        let shown = tree.contains(what);
        if !shown && *seen.borrow() != tree {
            println!(
                "no {what} in: {}",
                tree.chars().take(900).collect::<String>()
            );
            *seen.borrow_mut() = tree;
        }
        shown
    };
    let press = |button: &str| {
        let (_, out) = act(
            &mut mcp.borrow_mut(),
            chrome.pid,
            &format!("click {button:?}"),
        );
        println!("{}", out.lines().take(2).collect::<Vec<_>>().join(" / "));
    };
    until("the first page did not show", || shows("여는 쪽"));
    press("로그인");
    until("plunge did not go into the popup", || shows("작은 창"));
    press("들어가기");
    until("plunge did not come back", || shows("로그인됨"));
}

#[test]
#[ignore = "opens a page beside one that a real Chrome of the test offers to translate; run with cargo test --release -- --ignored --test-threads=1"]
fn a_bubble_with_tabs_of_its_own_is_not_the_tab_strip() {
    let theirs = format!(
        "<!doctype html><html lang=\"fr\"><head><meta charset=\"utf-8\"><title>page de lecture</title></head><body>{FRENCH}</body></html>"
    );
    let chrome = launch_site_with_bubbles("bubble", &[("page.html", theirs.as_str())]);
    let pid = chrome.pid;
    let port = serve();
    let on = |title: &str| {
        let tabs = tabs_in_front(pid);
        tabs.iter()
            .any(|t| t.contains(title) && t.contains("value=\"on\""))
    };
    until("Chrome did not offer to translate the page", || {
        tabs_in_front(pid).len() > 1
    });
    finder_in_front();
    let mut mcp = Mcp::start();
    let url = json!(format!("http://127.0.0.1:{port}/own"));
    let lines = format!("visit {url}\nclick \"제 단추\"");
    let ((err, out), seen) = watch_the_front(pid, || act(&mut mcp, pid, &lines));
    assert!(!err && out.contains("제 눌림 1"), "{out}");
    assert!(seen.jumps.is_empty(), "{:?}", seen.jumps);
    the_person_comes_to(&chrome);
    until("the tab they left did not come back", || {
        on("page de lecture") && !on("own page")
    });
}

#[test]
#[ignore = "drives a real Chrome window beside another one; run with cargo test --release -- --ignored --test-threads=1"]
fn a_window_that_somebody_else_opens_is_left_alone() {
    let chrome = site("others");
    let pid = chrome.pid;
    let mut mcp = Mcp::start();
    let (_, tree) = mcp.call("observe", json!({"pid": pid}));
    assert!(tree.contains("둘째 쪽"), "{tree}");
    let first = format!("file://{}/page.html", chrome.dir.display());
    println!("{}", new_window_from_outside(&chrome, &first));
    std::thread::sleep(Duration::from_millis(1500));
    for n in 1..=3 {
        let (err, out) = act(&mut mcp, pid, "click \"둘째 단추\"");
        assert!(!err && out.contains(&format!("둘째 눌림 {n}")), "{out}");
        assert!(!out.contains("첫 쪽"), "read the window of others: {out}");
    }
}
