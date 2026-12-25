mod common;

use common::{
    Browser, Mcp, Watched, ask_system_events, behind_finder, close_the_window, finder_in_front,
    front_pid, launch_site, new_window_from_outside, on_a_desktop_of_its_own, shows_a_window,
    until, watch_the_front, windows_front_to_back,
};
use serde_json::json;
use std::cell::RefCell;
use std::time::{Duration, Instant};

const FIRST: &str = r#"<!doctype html><html lang="ko"><head><meta charset="utf-8"><title>first page</title></head><body style="padding:60px 0 3000px">
<button onclick="document.getElementById('o').textContent='자리 '+Math.round(scrollY)">어디</button><a href="second.html" target="_blank">다른 탭으로</a><a href="second.html">여기서</a><button onclick="document.getElementById('o').textContent='눌림 '+(++n)">세기</button>
<p id="o">눌림 0</p><input aria-label="메모"><script>let n=0;addEventListener('load',()=>scrollTo(0,40))</script></body></html>"#;
const SECOND: &str = r#"<!doctype html><html lang="ko"><head><meta charset="utf-8"><title>second page</title></head><body><h1>둘째 쪽</h1><button onclick="document.title='pressed page'">둘째 단추</button></body></html>"#;

fn site(name: &str) -> Browser {
    launch_site(name, &[("page.html", FIRST), ("second.html", SECOND)])
}

fn press_in_the_file_menu(chrome: &Browser, key: char) -> String {
    let item = format!(
        "perform action \"AXPress\" of (first menu item of menu 1 of menu bar item 3 of menu bar 1 whose value of attribute \"AXMenuItemCmdChar\" is \"{key}\")"
    );
    ask_system_events(chrome.pid, &item)
}

fn in_its_language(chrome: &Browser) -> [&'static str; 3] {
    let tree = Mcp::start().call("observe", json!({"pid": chrome.pid})).1;
    match tree.contains("Address and search bar") {
        true => ["Back", "Reload", "New Tab"],
        false => ["뒤로", "새로고침", "새 탭"],
    }
}

fn told(what: &str, said: &str, seen: &Watched) {
    let ms = |d: Duration| d.as_secs_f64() * 1000.0;
    let jumps: Vec<String> = seen
        .jumps
        .iter()
        .map(|j| {
            format!(
                "pid {} after {:.0} ms for {:.1} ms",
                j.who,
                ms(j.after),
                ms(j.lasted)
            )
        })
        .collect();
    let said = said.lines().take(2).collect::<Vec<_>>().join(" / ");
    println!(
        "{what}: {} | {} | {}",
        match jumps.is_empty() {
            true => "stays back".to_string(),
            false => format!("JUMPS {}", jumps.join(", ")),
        },
        match seen.shown {
            true => "DESKTOP SWITCHED",
            false => "desktop stays",
        },
        said.chars().take(170).collect::<String>()
    );
}

type Way<'a> = (&'static str, Box<dyn FnMut() -> String + 'a>);

fn ways_to_open<'a>(chrome: &'a Browser, second: &'a str) -> Vec<Way<'a>> {
    vec![
        (
            "a tab from the menu",
            Box::new(move || press_in_the_file_menu(chrome, 'T')),
        ),
        (
            "a window from the menu",
            Box::new(move || press_in_the_file_menu(chrome, 'N')),
        ),
        (
            "closing that window",
            Box::new(move || close_the_window(chrome)),
        ),
        (
            "a window from outside",
            Box::new(move || new_window_from_outside(chrome, second)),
        ),
    ]
}

fn every_step(chrome: &Browser, home: &dyn Fn()) -> Vec<(&'static str, Watched)> {
    let second = format!("file://{}/second.html", chrome.dir.display());
    let mut steps: Vec<(&'static str, Watched)> = Vec::new();
    let mut watched = |what: &'static str, step: &mut dyn FnMut() -> String| {
        let (said, seen) = watch_the_front(chrome.pid, || {
            let out = step();
            std::thread::sleep(Duration::from_millis(1200));
            out
        });
        told(what, &said, &seen);
        if front_pid() == chrome.pid || seen.shown {
            home();
        }
        steps.push((what, seen));
    };
    let mcp = RefCell::new(Mcp::start());
    let look = || {
        let mut mcp = mcp.borrow_mut();
        mcp.call("observe", json!({"pid": chrome.pid})).1
    };
    let act = |lines: String| {
        let args = json!({"pid": chrome.pid, "lines": lines, "confirm": true, "observe": false});
        mcp.borrow_mut().call("act", args).1
    };
    let mut plunge = |what: &'static str, lines: String| {
        watched(what, &mut || act(lines.clone()));
    };
    plunge("a button in the page", "click \"세기\"".into());
    plunge("text into the page", "type \"메모\" \"글\"".into());
    plunge("a link to another tab", "click \"다른 탭으로\"".into());
    let [back, reload, new_tab] = in_its_language(chrome);
    plunge("back", format!("click {back:?}"));
    plunge("reload", format!("click {reload:?}"));
    let tree = look();
    let other = tree
        .lines()
        .find(|l| l.contains(" radio ") && l.contains("value=\"off\""))
        .and_then(|l| l.split_whitespace().next())
        .unwrap_or("#0");
    plunge("another tab of the window", format!("click {other}"));
    plunge("the button for a new tab", format!("click {new_tab:?}"));
    for (what, mut way) in ways_to_open(chrome, &second) {
        watched(what, &mut way);
    }
    watched("a button in that window", &mut || {
        look();
        act("click \"둘째 단추\"".into())
    });
    steps
}

#[test]
#[ignore = "drives a real Chrome window behind Finder and tells what makes it come forward; run with cargo test --release -- --ignored --test-threads=1"]
fn what_makes_a_browser_come_forward_on_the_same_desktop() {
    let chrome = site("forward");
    finder_in_front();
    let steps = every_step(&chrome, &|| {
        finder_in_front();
    });
    let of = |step: &str| &steps.iter().find(|(what, _)| *what == step).unwrap().1;
    for quiet in ["a button in the page", "text into the page"] {
        assert!(of(quiet).jumps.is_empty(), "{quiet}: {:?}", of(quiet).jumps);
    }
    let link = of("a link to another tab");
    let is_short = |j: &common::Jump| j.lasted < Duration::from_millis(150);
    assert!(link.jumps.iter().all(is_short), "{:?}", link.jumps);
}

#[test]
#[ignore = "puts a real Chrome window into full screen, so that it has a desktop of its own; run with cargo test --release -- --ignored --test-threads=1"]
fn nothing_switches_the_desktop_unasked() {
    let chrome = site("unasked");
    let mut mcp = Mcp::start();
    let tree = mcp.call("observe", json!({"pid": chrome.pid})).1;
    assert!(tree.contains("세기"), "{tree}");
    std::thread::sleep(Duration::from_millis(2500));
    on_a_desktop_of_its_own(&chrome);
    behind_finder(&chrome);
    std::thread::sleep(Duration::from_secs(2));
    let mut act = |lines: String, yes: bool| {
        let args = json!({"pid": chrome.pid, "lines": lines, "confirm": yes, "observe": false});
        let ((err, said), seen) = watch_the_front(chrome.pid, || {
            let out = mcp.call("act", args);
            std::thread::sleep(Duration::from_millis(1500));
            out
        });
        told(&lines.replace('\n', ", "), &said, &seen);
        (err, said, seen)
    };
    let lines = "click \"세기\"\nexpect \"눌림 1\"\ntype \"메모\" \"글\"\nclick \"어디\"\nexpect \"자리 40\"";
    let (err, said, seen) = act(lines.into(), false);
    assert!(!err && !seen.shown, "{said}");
    let [_, _, new_tab] = in_its_language(&chrome);
    let (err, said, seen) = act(format!("click {new_tab:?}"), false);
    assert!(err && said.contains("switch your screen"), "{said}");
    assert!(!seen.shown && seen.jumps.is_empty(), "{:?}", seen.jumps);
}

#[test]
#[ignore = "puts a real Chrome window into full screen before plunge has read it; run with cargo test --release -- --ignored --test-threads=1"]
fn a_page_that_nobody_can_see_is_not_taken_for_an_empty_one() {
    let chrome = site("undrawn");
    on_a_desktop_of_its_own(&chrome);
    behind_finder(&chrome);
    std::thread::sleep(Duration::from_secs(2));
    let mut mcp = Mcp::start();
    let tree = mcp.call("observe", json!({"pid": chrome.pid})).1;
    println!("{}", tree.lines().take(12).collect::<Vec<_>>().join("\n"));
    assert!(
        tree.contains("세기") || tree.contains("no page to read"),
        "{tree}"
    );
}

#[test]
#[ignore = "puts a real Chrome window into full screen and lets it come forward; run with cargo test --release -- --ignored --test-threads=1"]
fn what_switches_the_desktop_when_it_is_allowed() {
    let chrome = site("switches");
    on_a_desktop_of_its_own(&chrome);
    behind_finder(&chrome);
    every_step(&chrome, &|| behind_finder(&chrome));
}

#[test]
#[ignore = "puts one Chrome of the test into full screen in front and drives another one behind it; run with cargo test --release -- --ignored --test-threads=1"]
fn what_leaves_a_program_in_full_screen() {
    let chrome = site("beneath");
    let front = launch_site("front", &[("front.html", SECOND)]);
    on_a_desktop_of_its_own(&front);
    let home = || {
        ask_system_events(front.pid, "set frontmost to true");
        until("the program in full screen did not come back", || {
            front_pid() == front.pid && shows_a_window(front.pid) && !shows_a_window(chrome.pid)
        });
        std::thread::sleep(Duration::from_secs(1));
    };
    home();
    every_step(&chrome, &home);
}

fn on_top(chrome: &Browser) -> Option<i64> {
    let own = |w: &common::Shown| w.owner == i64::from(chrome.pid) && w.layer == 0;
    windows_front_to_back().into_iter().find(own).map(|w| w.id)
}

fn window_in_use(chrome: &Browser) -> String {
    ask_system_events(
        chrome.pid,
        "get name of (value of attribute \"AXFocusedWindow\")",
    )
}

#[test]
#[ignore = "opens windows in a Chrome of the test that is in front, as when a person uses the same browser; run with cargo test --release -- --ignored --test-threads=1"]
fn what_a_new_window_does_to_a_person_in_the_same_browser() {
    let chrome = site("beside");
    let second = format!("file://{}/second.html", chrome.dir.display());
    ask_system_events(chrome.pid, "set frontmost to true");
    until("the browser did not come to the front", || {
        front_pid() == chrome.pid
    });
    for (what, mut way) in ways_to_open(&chrome, &second) {
        let theirs = on_top(&chrome);
        println!("{what}: in use before: {}", window_in_use(&chrome));
        let said = way();
        std::thread::sleep(Duration::from_millis(700));
        let covered = on_top(&chrome) != theirs;
        println!(
            "{what}: {} | in use after: {} | {said}",
            match covered {
                true => "COVERS THE WINDOW IN USE",
                false => "the window in use stays on top",
            },
            window_in_use(&chrome)
        );
        let start = Instant::now();
        let back = ask_system_events(
            chrome.pid,
            "perform action \"AXRaise\" of (first window whose name starts with \"first page\")",
        );
        std::thread::sleep(Duration::from_millis(300));
        println!(
            "{what}: raised again after {} ms: {} | in use: {} | {back}",
            start.elapsed().as_millis(),
            on_top(&chrome) == theirs,
            window_in_use(&chrome)
        );
    }
}
