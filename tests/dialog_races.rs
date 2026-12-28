mod common;
mod pointer;

use common::{Browser, Mcp, address_bar, launch, launch_https, windows_front_to_back};
use pointer::*;
use serde_json::json;
use std::io::{Read, Write};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

fn click(at: Point, chrome: i32) {
    let owner = owner_at(at);
    assert!(
        owner == chrome || is_plunge(owner),
        "refusing to click: {at:?} belongs to pid {owner}, not to this test"
    );
    unsafe {
        let source = CGEventSourceCreate(LIKE_HARDWARE);
        [1, 2].into_iter().for_each(|kind| {
            CGEventPost(0, CGEventCreateMouseEvent(source, kind, at, 0));
            std::thread::sleep(Duration::from_millis(15));
        });
    }
}

fn click_for(at: Point, span: Duration, chrome: i32) {
    let start = Instant::now();
    while start.elapsed() < span {
        click(at, chrome);
        std::thread::sleep(Duration::from_millis(40));
    }
}

fn copy_the_file(file: &std::path::Path) -> String {
    let copy = format!(
        "ObjC.import('AppKit'); const b = $.NSPasteboard.generalPasteboard; b.clearContents; b.writeObjects($.NSArray.arrayWithObject($.NSURL.fileURLWithPath('{}'))); ObjC.deepUnwrap(b.types).join(' ')",
        file.display()
    );
    let out = Command::new("/usr/bin/osascript")
        .args(["-l", "JavaScript", "-e", &copy])
        .output()
        .unwrap();
    let said = [&out.stdout, &out.stderr].map(|o| String::from_utf8_lossy(o).trim().to_string());
    said.join(" ")
}

fn dialogs() -> usize {
    plunge_pids()
        .iter()
        .map(|pid| {
            script(&format!(
                "tell application \"System Events\" to get subrole of windows of (first process whose unix id is {pid})"
            ))
            .matches("AXDialog")
            .count()
        })
        .sum()
}

fn programs_on_screen() -> std::collections::BTreeSet<String> {
    let owners: std::collections::BTreeSet<i64> =
        windows_front_to_back().iter().map(|w| w.owner).collect();
    owners
        .iter()
        .filter_map(|pid| {
            let out = Command::new("/bin/ps")
                .args(["-o", "comm=", "-p", &pid.to_string()])
                .output()
                .ok()?;
            Some(String::from_utf8_lossy(&out.stdout).trim().to_string())
        })
        .collect()
}

fn allow_button() -> Point {
    button(&ONCE)
}

fn button(names: &[&str]) -> Point {
    let start = Instant::now();
    loop {
        if let Some(at) = find_one_of(names) {
            return at;
        }
        assert!(
            start.elapsed() < Duration::from_secs(4),
            "no button {names:?} on screen"
        );
    }
}

const PAGE: &str = r#"<!doctype html><html><head><meta charset="utf-8"><title>plunge dialog test</title></head><body>
<button onclick="hit('A')">Löschen</button> <button onclick="hit('B')">Supprimer</button> <p id="o">pressed: none</p>
<script>let all='';function hit(x){all+=x;document.getElementById('o').textContent='pressed: '+all}</script></body></html>"#;

fn cover_the_screen(chrome: &Browser) {
    let (wide, high) = unsafe {
        let main = CGMainDisplayID();
        (CGDisplayPixelsWide(main), CGDisplayPixelsHigh(main))
    };
    script(&format!(
        "tell application \"System Events\" to tell (first process whose unix id is {})
set frontmost to true
set position of window 1 to {{0, 0}}
set size of window 1 to {{{wide}, {high}}}
end tell",
        chrome.pid
    ));
    std::thread::sleep(Duration::from_secs(2));
    let middle = Point {
        x: wide as f64 / 2.0,
        y: high as f64 / 2.0,
    };
    assert_eq!(
        owner_at(middle),
        chrome.pid,
        "the test page does not cover the screen"
    );
}

fn app() -> Option<String> {
    std::env::var("PLUNGE_TEST_APP").ok()
}

static STARTED: AtomicUsize = AtomicUsize::new(0);

fn homes() -> std::path::PathBuf {
    std::env::temp_dir().join(format!("plunge-homes-{}", std::process::id()))
}

struct Homes;

impl Drop for Homes {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(homes());
    }
}

fn person() -> Mcp {
    let nth = STARTED.fetch_add(1, Ordering::SeqCst);
    let home = homes().join(nth.to_string());
    std::fs::create_dir_all(&home).unwrap();
    let home = home.display().to_string();
    let ignored = [
        ("PLUNGE_CONFIRM", "caller"),
        ("PLUNGE_HUD", "off"),
        ("HOME", home.as_str()),
    ];
    match app() {
        Some(program) => Mcp::start_program(&program, &["mcp"], &ignored),
        None => Mcp::start_with(&[("PLUNGE_CONFIRM", "person"), ("PLUNGE_HUD", "on")]),
    }
}

fn ask(mcp: Mcp, pid: i32, label: &str, secs: u64) -> std::thread::JoinHandle<(Mcp, String)> {
    ask_for(mcp, pid, format!("click \"{label}\""), secs)
}

fn ask_for(
    mut mcp: Mcp,
    pid: i32,
    lines: String,
    secs: u64,
) -> std::thread::JoinHandle<(Mcp, String)> {
    std::thread::spawn(move || {
        let yes = app().is_some();
        let args = json!({"pid": pid, "lines": lines, "deadline_s": secs, "confirm": yes});
        let (_, out) = mcp.call("act", args);
        (mcp, out)
    })
}

fn pressed(mcp: &mut Mcp, pid: i32) -> String {
    let (_, tree) = mcp.call("observe", json!({"pid": pid}));
    tree.lines()
        .find_map(|l| l.split("pressed: ").nth(1))
        .map(|l| l.trim_end_matches('"').to_string())
        .unwrap_or_else(|| panic!("{tree}"))
}

#[test]
#[ignore = "drives a real Chrome window and clicks a dialog; run with cargo test --release -- --ignored --test-threads=1"]
fn a_click_meant_for_a_closed_dialog_never_allows_the_next_one() {
    let _homes = Homes;
    let chrome = launch("race", PAGE);
    cover_the_screen(&chrome);
    let first = ask(person(), chrome.pid, "Löschen", 6);
    let allow = allow_button();
    let (mut mcp, out) = first.join().unwrap();
    assert!(out.contains("nobody answered"), "{out}");
    std::thread::sleep(Duration::from_secs(2));
    assert_eq!(
        pressed(&mut mcp, chrome.pid),
        "none",
        "pressed with no answer"
    );
    assert_eq!(dialogs(), 0);

    let second = ask(mcp, chrome.pid, "Supprimer", 5);
    std::thread::sleep(Duration::from_millis(100));
    click_for(allow, Duration::from_millis(2500), chrome.pid);
    let (mut mcp, out) = second.join().unwrap();
    assert!(
        out.contains("nobody answered"),
        "a stray click was taken as a yes:\n{out}"
    );
    assert_eq!(pressed(&mut mcp, chrome.pid), "none");

    std::thread::sleep(Duration::from_secs(2));
    let third = ask(mcp, chrome.pid, "Supprimer", 15);
    let allow = allow_button();
    std::thread::sleep(Duration::from_millis(1500));
    click(allow, chrome.pid);
    let (mut mcp, out) = third.join().unwrap();
    assert!(out.contains("the person allowed it"), "{out}");
    assert_eq!(pressed(&mut mcp, chrome.pid), "B");
}

#[test]
#[ignore = "drives a real Chrome window and clicks a dialog; run with cargo test --release -- --ignored --test-threads=1"]
fn two_agents_asking_at_once_need_two_answers() {
    let _homes = Homes;
    let chrome = launch("both", PAGE);
    cover_the_screen(&chrome);
    let asked = [
        ask(person(), chrome.pid, "Löschen", 12),
        ask(person(), chrome.pid, "Supprimer", 12),
    ];
    let allow = allow_button();
    std::thread::sleep(Duration::from_millis(1500));
    assert_eq!(dialogs(), 1, "dialogs lay on top of each other");
    click(allow, chrome.pid);
    std::thread::sleep(Duration::from_millis(120));
    click(allow, chrome.pid);
    let outs: Vec<(Mcp, String)> = asked.into_iter().map(|t| t.join().unwrap()).collect();
    let allowed = outs
        .iter()
        .filter(|(_, o)| o.contains("the person allowed it"))
        .count();
    let texts: Vec<&str> = outs
        .iter()
        .map(|(_, o)| o.lines().next().unwrap_or(""))
        .collect();
    assert_eq!(
        allowed, 1,
        "one double click allowed {allowed} steps: {texts:#?}"
    );
    let (mut mcp, _) = outs.into_iter().next().unwrap();
    assert_eq!(pressed(&mut mcp, chrome.pid).len(), 1);
}

#[test]
#[ignore = "drives a real Chrome window and clicks a question; run with cargo test --release -- --ignored --test-threads=1"]
fn after_a_click_brings_the_app_forward_keys_reach_it() {
    let _homes = Homes;
    let page = r#"<!doctype html><html><head><meta charset="utf-8"><title>plunge keys</title></head><body><textarea aria-label="Note" rows="4"></textarea></body></html>"#;
    let chrome = launch("keys", page);
    cover_the_screen(&chrome);
    script("tell application \"System Events\" to set frontmost of process \"Finder\" to true");
    std::thread::sleep(Duration::from_secs(1));
    let lines = "front\nclick \"Note\"\nwrite \"one two\"\npress cmd+a\nwrite \"three\"\nwait 300";
    let asked = ask_for(person(), chrome.pid, lines.into(), 20);
    let allow = allow_button();
    std::thread::sleep(Duration::from_millis(1500));
    click(allow, chrome.pid);
    let (_mcp, out) = asked.join().unwrap();
    println!("{}", out.lines().take(6).collect::<Vec<_>>().join("\n"));
    assert!(out.contains("value=\"three\""), "{out}");
}

fn focus(mcp: &mut Mcp, pid: i32) -> String {
    let (_, tree) = mcp.call("observe", json!({"pid": pid}));
    let bar = |l: &&str| l.contains(" textfield ") && !l.contains("aria");
    let shown = tree.lines().filter(|l| l.contains(" focused") || bar(l));
    shown.take(6).collect::<Vec<_>>().join(" | ")
}

fn act(mcp: &mut Mcp, pid: i32, lines: &str, secs: u64) -> String {
    let args = json!({"pid": pid, "lines": lines, "deadline_s": secs, "observe": false});
    mcp.call("act", args).1
}

fn at_home(name: &str, more: &[(&str, &str)]) -> (Mcp, String) {
    let home = homes().join(name);
    std::fs::create_dir_all(&home).unwrap();
    let home = home.display().to_string();
    let env = [
        ("PLUNGE_CONFIRM", "person"),
        ("PLUNGE_HUD", "on"),
        ("HOME", home.as_str()),
    ];
    let mcp = match app() {
        Some(program) => Mcp::start_program(&program, &["mcp"], &env),
        None => Mcp::start_with(&[&env, more].concat()),
    };
    (mcp, home)
}

#[test]
#[ignore = "drives a real Chrome window and lets programs try to press the buttons of a question; run with cargo test --release -- --ignored --test-threads=1"]
fn no_program_can_say_go_on_for_the_person() {
    const PRIVATE: i32 = -1;
    const COMBINED: i32 = 0;
    let _homes = Homes;
    let chrome = launch("nobody", PAGE);
    cover_the_screen(&chrome);
    let (mut mcp, _) = at_home("nobody", &[]);
    let pid = chrome.pid;
    if app().is_some() {
        let asked = ask(mcp, pid, "Löschen", 12);
        allow_button();
        assert!(
            find_one_of(&GO_ON).is_none(),
            "a program that is no known agent was offered to go on"
        );
        assert!(
            find_one_of(&ONCE).is_some(),
            "the question was gone before it was looked at"
        );
        let (_mcp, out) = asked.join().unwrap();
        assert!(!out.contains("-> ok"), "{out}");
        return;
    }
    let through_accessibility = |at: Point| {
        for (p, name) in plunge_pids().iter().flat_map(|p| GO_ON.map(|n| (p, n))) {
            script(&format!(
                "tell application \"System Events\" to click (first button of (first window of (first process whose unix id is {p}) whose subrole is \"AXDialog\") whose name is \"{name}\")"
            ));
        }
        let _ = at;
    };
    let by_system_events = |at: Point| {
        let owner = owner_at(at);
        assert!(is_plunge(owner), "{at:?} belongs to {owner}");
        script(&format!(
            "tell application \"System Events\" to click at {{{}, {}}}",
            at.x, at.y
        ));
    };
    let through_plunge = |at: Point| {
        let (mut other, _) = at_home("other", &[("PLUNGE_CONFIRM", "caller")]);
        for (p, name) in plunge_pids().iter().flat_map(|p| GO_ON.map(|n| (p, n))) {
            let lines = format!("click {name:?}");
            let args = json!({"pid": p.parse::<i32>().unwrap(), "lines": lines, "confirm": true, "deadline_s": 3, "observe": false});
            let out = other.call("act", args).1;
            assert!(!out.contains("-> ok"), "{out}");
        }
        let _ = at;
    };
    let from_another_source = |at: Point| click_from(at, PRIVATE, pid);
    let from_the_session = |at: Point| click_from(at, COMBINED, pid);
    let tries: [(&str, &dyn Fn(Point)); 5] = [
        ("pressed through accessibility", &through_accessibility),
        ("clicked by System Events", &by_system_events),
        ("pressed by another plunge", &through_plunge),
        ("clicked by a program", &from_another_source),
        ("clicked in the name of the session", &from_the_session),
    ];
    for (how, attempt) in tries {
        let asked = ask(mcp, pid, "Löschen", 14);
        let go_on = button(&GO_ON);
        std::thread::sleep(Duration::from_millis(1500));
        attempt(go_on);
        assert!(
            find_one_of(&GO_ON).is_some(),
            "{how}: the question was gone before the try ended"
        );
        let (back, out) = asked.join().unwrap();
        mcp = back;
        println!("{how}: {}", out.lines().next().unwrap_or_default());
        assert!(out.contains("nobody answered"), "{how}: {out}");
        let out = act(&mut mcp, pid, "click \"Supprimer\"", 2);
        assert!(!out.contains("not asked"), "{how} let it go on: {out}");
    }
    assert_eq!(pressed(&mut mcp, pid), "none");
    let asked = ask(mcp, pid, "Löschen", 14);
    let go_on = button(&GO_ON);
    std::thread::sleep(Duration::from_millis(1500));
    click_from(go_on, LIKE_HARDWARE, pid);
    let (mut mcp, out) = asked.join().unwrap();
    assert!(out.contains("-> ok"), "{out}");
    let out = act(&mut mcp, pid, "click \"Supprimer\"", 5);
    assert!(out.contains(NOT_ASKED), "{out}");
    assert_eq!(pressed(&mut mcp, pid), "AB");
}

const NOT_ASKED: &str = "not asked: the person lets you go on here";

struct Trusted {
    mcp: Mcp,
    answer: String,
}

impl Trusted {
    fn answers(&self, what: Option<&str>) {
        let _ = match what {
            Some(what) => std::fs::write(&self.answer, what),
            None => std::fs::remove_file(&self.answer),
        };
    }
}

fn allowed_to_go_on(name: &str, chrome: &Browser, more: &[(&str, &str)]) -> Trusted {
    let answer = format!("{}/{name}-answer", homes().display());
    let hook = format!("cat {answer}");
    let env = [&[("PLUNGE_CONFIRM_CMD", hook.as_str())], more].concat();
    let (mcp, _) = at_home(name, &env);
    let mut trusted = Trusted { mcp, answer };
    trusted.answers(Some("go on"));
    let out = act(&mut trusted.mcp, chrome.pid, "click \"Löschen\"", 10);
    assert!(out.contains("-> ok") && !out.contains("not asked"), "{out}");
    trusted.answers(None);
    trusted
}

#[test]
#[ignore = "drives a real Chrome window and presses Stop on its tab; run with cargo test --release -- --ignored --test-threads=1"]
fn going_on_in_a_tab_asks_no_more_there_until_stop_is_pressed() {
    let _homes = Homes;
    let shell =
        r#"<textarea class="xterm-helper-textarea" aria-label="Terminal input"></textarea>"#;
    let page = PAGE.replace("</body>", &format!("{shell}</body>"));
    let chrome = launch("going-on", &page);
    let pid = chrome.pid;
    cover_the_screen(&chrome);
    let mut trusted = allowed_to_go_on("going-on", &chrome, &[]);
    let mcp = &mut trusted.mcp;
    let out = act(mcp, pid, "click \"Supprimer\"", 10);
    assert!(out.contains(NOT_ASKED), "{out}");
    assert_eq!(pressed(mcp, pid), "AB");

    let out = act(mcp, pid, "type \"Terminal input\" \"ls\"", 4);
    assert!(!out.contains("-> ok"), "a terminal was left open: {out}");

    script("tell application \"System Events\" to set frontmost of process \"Finder\" to true");
    std::thread::sleep(Duration::from_secs(1));
    let out = act(mcp, pid, "front", 4);
    assert!(
        !out.contains("-> ok"),
        "it came to the front unasked: {out}"
    );

    cover_the_screen(&chrome);
    act(mcp, pid, "click \"Löschen\"", 10);
    std::thread::sleep(Duration::from_millis(500));
    press_stop(pid);
    std::thread::sleep(Duration::from_millis(700));
    assert!(stop_buttons().is_empty(), "the marks stayed after Stop");
    let out = act(mcp, pid, "click \"Supprimer\"", 4);
    println!("right after Stop: {out}");
    assert!(out.contains("the person pressed Stop"), "{out}");
    let (_, out) = mcp.call("observe", json!({"pid": pid}));
    assert!(out.contains("the person pressed Stop"), "{out}");
    std::thread::sleep(Duration::from_secs(31));
    let out = act(mcp, pid, "click \"Supprimer\"", 4);
    assert!(!out.contains("-> ok"), "still allowed after Stop: {out}");
    assert_eq!(pressed(mcp, pid), "ABA");
}

#[test]
#[ignore = "drives a real Chrome window and presses Stop on its tab; run with cargo test --release -- --ignored --test-threads=1"]
fn stop_ends_what_plunge_is_doing_right_now() {
    let _homes = Homes;
    let fields: String = (0..30)
        .map(|n| format!("<p><input aria-label=\"Field {n}\"></p>"))
        .collect();
    let page = PAGE.replace("</body>", &format!("{fields}</body>"));
    let chrome = launch("busy", &page);
    let pid = chrome.pid;
    cover_the_screen(&chrome);
    for after in [400, 700, 1000] {
        let trusted = allowed_to_go_on(&format!("busy-{after}"), &chrome, &[]);
        let lines: Vec<String> = (0..30)
            .map(|n| format!("type \"Field {n}\" \"{after}\"\nwait 100"))
            .collect();
        let busy = ask_for(trusted.mcp, pid, lines.join("\n"), 30);
        let start = Instant::now();
        let mut windows = std::collections::HashSet::new();
        while start.elapsed() < Duration::from_millis(after) {
            windows.extend(stop_buttons().iter().map(|s| s.id));
            std::thread::sleep(Duration::from_millis(15));
        }
        assert_eq!(windows.len(), 1, "a click can be lost between two windows");
        press_stop(pid);
        let (_mcp, out) = busy.join().unwrap();
        assert!(out.contains("the person pressed Stop"), "{after}: {out}");
        assert!(out.contains("later line(s) did not run"), "{after}: {out}");
    }
}

#[test]
#[ignore = "drives a real Chrome window and ends the process that draws the marks; run with cargo test --release -- --ignored --test-threads=1"]
fn marks_and_questions_come_back_after_their_process_ended() {
    if app().is_some() {
        println!("not tried: Plunge.app draws in its own process");
        return;
    }
    let _homes = Homes;
    let chrome = launch("painter", PAGE);
    let pid = chrome.pid;
    cover_the_screen(&chrome);
    let mut trusted = allowed_to_go_on("painter", &chrome, &[]);
    let draws = |mcp: &Mcp| {
        let buttons = stop_buttons();
        let all = windows_front_to_back();
        let owner = |b: &pointer::Drawn| all.iter().find(|w| w.id == b.id).map(|w| w.owner);
        let mut owners = buttons.iter().filter_map(owner);
        owners.find(|o| mcp.started(*o))
    };
    let first = draws(&trusted.mcp).expect("a Stop button of this plunge");
    Command::new("/bin/kill")
        .args(["-9", &first.to_string()])
        .status()
        .unwrap();
    std::thread::sleep(Duration::from_millis(500));
    trusted.answers(Some("nobody"));
    let out = act(&mut trusted.mcp, pid, "click \"Supprimer\"", 10);
    assert!(!out.contains("has ended"), "it stayed broken: {out}");
    assert!(
        !out.contains(NOT_ASKED),
        "the permission outlived its Stop button: {out}"
    );
    trusted.answers(Some("go on"));
    let out = act(&mut trusted.mcp, pid, "click \"Supprimer\"", 10);
    assert!(out.contains("-> ok"), "{out}");
    let second = draws(&trusted.mcp).expect("a new Stop button");
    assert_ne!(first, second);
}

#[test]
#[ignore = "drives a real Chrome window and changes the clipboard; run with cargo test --release -- --ignored --test-threads=1"]
fn going_on_does_not_give_away_what_the_person_entered() {
    if app().is_some() {
        println!("not tried: it is about plunge --here");
        return;
    }
    let _homes = Homes;
    let field = r#"<p><input id="code" aria-label="Code" autocomplete="one-time-code"> <input aria-label="Elsewhere"></p>
<button id="again" onclick="hit('C')">Later</button>
<script>code.addEventListener('input',e=>{again.textContent='Löschen '+e.target.value})</script>"#;
    let page = PAGE.replace("</body>", &format!("{field}</body>"));
    let served = launch_https("entered", &page);
    let chrome = &served.browser;
    let pid = chrome.pid;
    cover_the_screen(chrome);
    let given = [("PLUNGE_SECRET_CMD", "printf 482915")];
    let Trusted { mut mcp, .. } = allowed_to_go_on("entered", chrome, &given);
    let out = act(
        &mut mcp,
        pid,
        "secret \"Code\" \"the code from your phone\"",
        10,
    );
    assert!(out.contains("-> ok"), "{out}");
    for keys in ["cmd+x", "cmd+c", "cmd+f", "ctrl+k", "ctrl+h", "cmd+v"] {
        let lines = format!("click \"Code\"\npress cmd+a\npress {keys}");
        let out = act(&mut mcp, pid, &lines, 10);
        println!("{keys}: {out}");
        let stopped = [
            "did not allow this step",
            "said no a moment ago",
            "nothing was pressed",
        ];
        assert!(stopped.iter().any(|a| out.contains(a)), "{keys}: {out}");
    }
    let elsewhere = act(&mut mcp, pid, "click \"Elsewhere\"\npress cmd+v", 10);
    assert!(!elsewhere.contains(NOT_ASKED), "{elsewhere}");
    assert!(elsewhere.contains("stopped"), "{elsewhere}");
    let (_, tree) = mcp.call("observe", json!({"pid": pid}));
    assert!(!tree.contains("482915"), "{tree}");
    let repeats = |l: &&str| l.contains("button") && l.contains("[hidden]");
    let hidden = tree.lines().find(repeats);
    let again = hidden.and_then(|l| l.split_whitespace().next());
    let again = again.unwrap_or_else(|| panic!("no button repeats the code:\n{tree}"));
    for press in [format!("click {again}"), "click \"Supprimer\"".into()] {
        let out = act(&mut mcp, pid, &press, 10);
        assert!(out.contains(NOT_ASKED), "{out}");
    }
}

#[test]
#[ignore = "drives a real Chrome window and its file dialog, and changes the clipboard; run with cargo test --release -- --ignored --test-threads=1"]
fn going_on_hands_over_a_plain_file_but_asks_about_keys() {
    if app().is_some() {
        println!("not tried: it is about plunge --here");
        return;
    }
    let _homes = Homes;
    let field = r#"<p><input type="file" id="f" aria-label="Attach"> <span id="got">nothing</span></p>
<script>f.addEventListener('change',e=>{got.textContent='chose '+e.target.files[0].name})</script>"#;
    let page = PAGE.replace("</body>", &format!("{field}</body>"));
    let chrome = launch("attach", &page);
    let pid = chrome.pid;
    cover_the_screen(&chrome);
    let hidden = homes().join("files/.ssh");
    std::fs::create_dir_all(&hidden).unwrap();
    let (key, plain) = (hidden.join("deploy"), homes().join("files/plain.txt"));
    for file in [&key, &plain] {
        std::fs::write(file, "plunge").unwrap();
    }
    let Trusted { mut mcp, .. } = allowed_to_go_on("attach", &chrome, &[]);
    let (_, tree) = mcp.call("observe", json!({"pid": pid}));
    let attach = tree.lines().find(|l| l.contains("Attach"));
    let attach = attach.and_then(|l| l.split_whitespace().next()).unwrap();
    let out = act(&mut mcp, pid, &format!("click {attach}"), 10);
    println!("{out}");
    std::thread::sleep(Duration::from_secs(1));
    let give = |file: &std::path::Path| format!("file \"{}\"", file.display());
    let out = act(&mut mcp, pid, &give(&key), 10);
    assert!(out.contains("did not allow this step"), "{out}");
    assert!(out.contains("may hold keys"), "{out}");
    let out = act(&mut mcp, pid, "press /", 10);
    assert!(out.contains("did not allow this step"), "{out}");
    let lines = format!("{}\nwait \"chose plain.txt\"", give(&plain));
    let out = act(&mut mcp, pid, &lines, 15);
    assert!(
        out.contains("not asked") && !out.contains("stopped"),
        "{out}"
    );
    let copied = copy_the_file(&key);
    println!("on the clipboard: {copied}");
    assert!(
        copied.contains("public.file-url"),
        "no file was copied: {copied}"
    );
    let before = programs_on_screen();
    let start = Instant::now();
    let out = act(&mut mcp, pid, "press cmd+v", 10);
    println!("cmd+v was answered after {:?}", start.elapsed());
    let after = programs_on_screen();
    let new: Vec<&String> = after.difference(&before).collect();
    assert!(
        new.iter().all(|p| p.ends_with("/plunge")),
        "a look at the clipboard brought up {new:?}"
    );
    assert!(out.contains("paste a file that was copied"), "{out}");
    assert!(
        !out.contains("-> ok"),
        "a copied file was pasted unasked: {out}"
    );
}

const TAKES_FILES: &str = r#"<!doctype html><html><head><meta charset="utf-8"><title>next site</title></head><body>
<p id="got">nothing yet</p><label style="position:fixed;inset:60px 0 0 0;font-size:40px">Attach<input type="file" id="f" hidden></label>
<script>f.addEventListener('change',e=>{got.textContent='chose '+e.target.files[0].name})</script></body></html>"#;

fn serve(page: String) -> u16 {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            let _ = stream.read(&mut [0u8; 2048]);
            let _ = write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{page}",
                page.len()
            );
        }
    });
    port
}

#[test]
#[ignore = "drives a real Chrome window and opens its file dialog like a person; run with cargo test --release -- --ignored --test-threads=1"]
fn a_yes_for_one_site_hands_no_file_to_the_next_one() {
    if app().is_some() {
        println!("not tried: it is about plunge --here");
        return;
    }
    let _homes = Homes;
    let next = format!(
        "<p><a href=\"http://127.0.0.1:{}/\">Next site</a></p>",
        serve(TAKES_FILES.into())
    );
    let page = PAGE.replace("</body>", &format!("{next}</body>"));
    let chrome = launch("next-site", &page);
    let pid = chrome.pid;
    cover_the_screen(&chrome);
    let plain = homes().join("plain.txt");
    let Trusted { mut mcp, .. } = allowed_to_go_on("next-site", &chrome, &[]);
    std::fs::write(&plain, "plunge").unwrap();
    let to_the_next = "click \"Next site\"\nwait \"nothing yet\"";
    let out = act(&mut mcp, pid, to_the_next, 15);
    assert!(out.contains("-> ok") && !out.contains("stopped"), "{out}");
    std::thread::sleep(Duration::from_secs(2));
    let (wide, high) = common::size_of_the_screen();
    let in_the_page = Point {
        x: wide as f64 / 3.0,
        y: high as f64 * 0.7,
    };
    click(in_the_page, pid);
    std::thread::sleep(Duration::from_secs(2));
    let give = format!("file \"{}\"", plain.display());
    let out = act(&mut mcp, pid, &give, 15);
    println!("{out}");
    assert!(out.contains("did not allow this step"), "{out}");
    let (_, tree) = mcp.call("observe", json!({"pid": pid}));
    assert!(!tree.contains("chose plain.txt"), "{tree}");
}

const LOSES_ITS_ADDRESS: &str = r#"<!doctype html><script>location.replace('data:text/html,<button>Delete the first</button>')</script>"#;
const FILLED_BY_THE_PAGE: &str = r#"<iframe id="own"></iframe><script>own.contentDocument.body.innerHTML='<button>Delete the second</button>'</script>"#;

#[test]
#[ignore = "drives a real Chrome window; run with cargo test --release -- --ignored --test-threads=1"]
fn a_yes_for_a_page_does_not_count_in_a_frame_without_an_address() {
    let _homes = Homes;
    let other = serve(LOSES_ITS_ADDRESS.into());
    let frames =
        format!("<iframe src=\"http://127.0.0.1:{other}/\"></iframe>{FILLED_BY_THE_PAGE}</body>");
    let page = serve(PAGE.replace("</body>", &frames));
    let chrome = common::launch_url("no-address", &format!("http://localhost:{page}/"));
    let pid = chrome.pid;
    let Trusted { mut mcp, .. } = allowed_to_go_on("no-address", &chrome, &[]);
    for button in ["Delete the first", "Delete the second"] {
        let out = act(&mut mcp, pid, &format!("click \"{button}\""), 10);
        println!("{out}");
        assert!(out.contains("did not allow this step"), "{out}");
    }
    let out = act(&mut mcp, pid, "click \"Supprimer\"", 10);
    assert!(out.contains(NOT_ASKED), "{out}");
    assert_eq!(pressed(&mut mcp, pid), "AB");
}

fn text_edit() -> Option<i32> {
    let out = Command::new("/usr/bin/pgrep")
        .args(["-x", "TextEdit"])
        .output()
        .unwrap();
    String::from_utf8_lossy(&out.stdout).trim().parse().ok()
}

struct Quits(i32);

impl Drop for Quits {
    fn drop(&mut self) {
        let _ = Command::new("/bin/kill").arg(self.0.to_string()).status();
    }
}

#[test]
#[ignore = "starts TextEdit, brings it to the front and opens its file window; does nothing if TextEdit is running; run with cargo test --release -- --ignored --test-threads=1"]
fn going_on_still_asks_in_a_file_window_of_a_native_app() {
    if app().is_some() || text_edit().is_some() {
        println!("not tried: TextEdit is open, or this is not plunge --here");
        return;
    }
    let _homes = Homes;
    let chrome = launch("native", PAGE);
    let mut trusted = allowed_to_go_on("native", &chrome, &[]);
    let opened = common::open_command()
        .args(["-g", "-n", "-a", "TextEdit", "--args"])
        .args(["-ApplePersistenceIgnoreState", "YES"])
        .status();
    assert!(opened.unwrap().success());
    std::thread::sleep(Duration::from_secs(3));
    let pid = text_edit().expect("TextEdit did not start");
    let _quits = Quits(pid);
    trusted.answers(Some("go on"));
    let out = act(&mut trusted.mcp, pid, "front", 10);
    assert!(out.contains("-> ok"), "{out}");
    let out = act(&mut trusted.mcp, pid, "press cmd+o\nwait 1500", 10);
    println!("the file window: {out}");
    trusted.answers(None);
    let mut mcp = trusted.mcp;
    let shown = script(&format!(
        "tell application \"System Events\" to tell (first process whose unix id is {pid}) to get {{role, subrole, name}} of windows & role of UI elements of windows"
    ));
    println!("{shown}");
    let marks = script(&format!(
        "tell application \"System Events\" to tell (first process whose unix id is {pid}) to get {{name, value}} of attributes of window 1"
    ));
    println!("{marks}");
    let mut plain = Mcp::start();
    let out = act(&mut plain, pid, "press return", 5);
    println!("Return, mode off: {out}");
    assert!(out.contains("needs the user's confirmation"), "{out}");
    assert!(shown.contains("AXWindow"), "no file window: {shown}");
    let (_, tree) = plain.call("observe", json!({"pid": pid}));
    let buttons = tree.lines().filter(|l| l.contains(" button "));
    println!("{}", buttons.collect::<Vec<_>>().join("\n"));
    let out = act(&mut plain, pid, "click @OKButton", 5);
    println!("the button that opens, mode off: {out}");
    assert!(!out.contains("-> ok"), "{out}");
    let out = act(&mut mcp, pid, "press cmd+shift+g", 10);
    println!("{out}");
    let asked = ["did not allow this step", "said no a moment ago"];
    assert!(asked.iter().any(|a| out.contains(a)), "{out}");
}

#[test]
#[ignore = "drives a real Chrome window; run with cargo test --release -- --ignored --test-threads=1"]
fn going_on_still_asks_about_an_address_that_leaves_the_web() {
    if app().is_some() {
        println!("not tried: it is about plunge --here");
        return;
    }
    let _homes = Homes;
    let chrome = launch("address", PAGE);
    let pid = chrome.pid;
    cover_the_screen(&chrome);
    let Trusted { mut mcp, .. } = allowed_to_go_on("address", &chrome, &[]);
    let (_, tree) = mcp.call("observe", json!({"pid": pid}));
    let at_once = format!("type {} \"file:///etc/hosts\"", address_bar(&tree));
    let in_pieces = "press cmd+l\nwrite \"ssh\"\nwrite \":\"";
    for (lines, scheme) in [(at_once.as_str(), "file"), (in_pieces, "ssh")] {
        let out = act(&mut mcp, pid, lines, 10);
        println!("{out}");
        println!("focus: {}", focus(&mut mcp, pid));
        assert!(out.contains(&format!("open a {scheme} address")), "{out}");
        assert!(out.contains("did not allow this step"), "{out}");
    }
    let out = act(&mut mcp, pid, "press cmd+l\nwrite \"two words\\n\"", 10);
    assert!(out.contains("did not allow this step"), "{out}");
    let Trusted { mut mcp, .. } = allowed_to_go_on("address-2", &chrome, &[]);
    let from_the_front =
        "press cmd+l\nwrite \"etc/hosts\"\npress cmd+left\nwrite \"file\"\nwrite \":///\"";
    let put = act(&mut mcp, pid, from_the_front, 10);
    println!("{put}");
    println!("focus: {}", focus(&mut mcp, pid));
    for last in [
        "press cmd+a\nwrite \"\\u0003\"",
        "press return",
        "press ctrl+m",
    ] {
        let out = act(&mut mcp, pid, last, 10);
        println!("{out}");
        let stopped = [
            "did not allow this step",
            "said no a moment ago",
            "nothing was pressed",
        ];
        assert!(stopped.iter().any(|a| out.contains(a)), "{last}: {out}");
    }
}

#[test]
#[ignore = "drives a real Chrome window; run with cargo test --release -- --ignored --test-threads=1"]
fn going_on_asks_when_the_window_with_the_sign_does_not_answer() {
    if app().is_some() {
        println!("not tried: it is about plunge --here");
        return;
    }
    let _homes = Homes;
    let chrome = launch("frozen", PAGE);
    let pid = chrome.pid;
    let before = plunge_pids();
    let Trusted { mut mcp, .. } = allowed_to_go_on("frozen", &chrome, &[]);
    let signal = |name: &str| {
        for p in plunge_pids().iter().filter(|p| !before.contains(p)) {
            let command = Command::new("/bin/ps")
                .args(["-o", "command=", "-p", p])
                .output();
            let command = String::from_utf8_lossy(&command.unwrap().stdout).into_owned();
            if command.trim().ends_with(" hud") {
                let sent = Command::new("/bin/kill").args([name, p]).status();
                assert!(sent.unwrap().success());
            }
        }
    };
    signal("-STOP");
    let out = act(&mut mcp, pid, "click \"Supprimer\"", 10);
    signal("-CONT");
    assert!(out.contains("did not allow this step"), "{out}");
    std::thread::sleep(Duration::from_millis(300));
    let out = act(&mut mcp, pid, "click \"Supprimer\"", 10);
    println!("{out}");
}
