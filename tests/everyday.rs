mod common;

use common::{Mcp, finder_in_front, launch_site, open_command, open_safari, watch_the_front};
use serde_json::json;
use std::path::PathBuf;
use std::process::Command;
use std::time::{Duration, Instant};

const LISTS: &str = r#"<!doctype html><html lang="en"><head><meta charset="utf-8"><title>lists</title></head><body>
<label>Language <select id="s" onchange="o.textContent='chosen '+s.value"><option>Choose</option><option>Korean</option><option>Japanese</option></select></label>
<label>Plan <select id="t" size="3" onchange="o.textContent='plan '+t.value"><option>Free</option><option>Team</option></select></label>
<label>Day <input id="d" type="date" oninput="o.textContent='day '+d.value"></label>
<label>How much <input id="r" type="range" min="0" max="10" value="3" oninput="o.textContent='much '+r.value"></label>
<label><input id="c" type="checkbox" onchange="o.textContent='agreed '+c.checked"> I agree</label>
<p id="o">nothing yet</p></body></html>"#;

fn only_on_a_machine_of_nobody() {
    let is_one = std::env::var_os("GITHUB_ACTIONS").is_some();
    assert!(
        is_one,
        "this survey opens apps and changes files; it runs only on a machine that nobody uses"
    );
}

fn pid_of(app: &str) -> i32 {
    let start = Instant::now();
    loop {
        let out = Command::new("/usr/bin/pgrep")
            .args(["-x", app])
            .output()
            .unwrap();
        let first = String::from_utf8_lossy(&out.stdout)
            .lines()
            .next()
            .and_then(|l| l.parse().ok());
        if let Some(pid) = first {
            return pid;
        }
        assert!(
            start.elapsed() < Duration::from_secs(20),
            "{app} did not start"
        );
        std::thread::sleep(Duration::from_millis(200));
    }
}

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("plunge-{name}-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("inner")).unwrap();
    std::fs::write(dir.join("letter.txt"), "first line\n").unwrap();
    std::fs::write(dir.join("numbers.csv"), "a,b\n1,2\n").unwrap();
    dir
}

fn opened_behind(what: &[&str], app: &str) -> i32 {
    finder_in_front();
    open_command().arg("-g").args(what).status().unwrap();
    let pid = pid_of(app);
    std::thread::sleep(Duration::from_secs(4));
    pid
}

fn survey(app: &str, pid: i32, steps: &[(&str, &str)]) {
    let mut mcp = Mcp::start();
    let (err, tree) = mcp.call("observe", json!({"pid": pid}));
    println!("=== {app} at first (error: {err})");
    tree.lines()
        .take(90)
        .for_each(|l| println!("{}", l.chars().take(160).collect::<String>()));
    for (what, lines) in steps {
        let start = Instant::now();
        let args = json!({"pid": pid, "lines": lines, "confirm": true, "observe": false});
        let ((err, out), seen) = watch_the_front(pid, || mcp.call("act", args));
        let word = if err { "FAILS" } else { "works" };
        let took = start.elapsed().as_millis();
        let said = out.replace('\n', " / ");
        println!(
            "--- {word} | {app} | {what} | {took} ms | came forward {} time(s) | {}",
            seen.jumps.len(),
            said.chars().take(420).collect::<String>()
        );
    }
    let (_, tree) = mcp.call("observe", json!({"pid": pid}));
    println!("=== {app} in the end");
    tree.lines()
        .take(60)
        .for_each(|l| println!("{}", l.chars().take(160).collect::<String>()));
}

#[test]
#[ignore = "surveys what works in the Finder; only on a machine that nobody uses"]
fn finder_in_the_back() {
    only_on_a_machine_of_nobody();
    let dir = folder("finder");
    open_command().arg(&dir).status().unwrap();
    std::thread::sleep(Duration::from_secs(3));
    let pid = pid_of("Finder");
    open_command()
        .args(["-a", "TextEdit"])
        .arg(dir.join("letter.txt"))
        .status()
        .unwrap();
    std::thread::sleep(Duration::from_secs(4));
    survey(
        "Finder",
        pid,
        &[
            ("choose a file", "click \"letter.txt\""),
            ("choose a folder", "click \"inner\""),
            ("open the chosen folder with keys", "press cmd+o"),
            ("a new folder with keys", "press cmd+shift+n"),
            ("the button for searching", "click \"Search\""),
            (
                "words into the search field",
                "type \"Search\" \"numbers\"\nwait 1500",
            ),
            ("a place in the sidebar", "click \"Downloads\"\nwait 800"),
            ("back", "click \"Back\"\nwait 800"),
            ("a menu command by name", "click \"New Folder\"\nwait 800"),
            ("what the File menu holds", "menu \"File\""),
            ("the folder again", "click \"Back\"\nwait 800"),
            ("view as a list", "menu \"View > as List\"\nwait 1000"),
            ("choose a row", "click \"numbers.csv\""),
            (
                "a new folder in the menu",
                "menu \"File > New Folder\"\nwait 1500",
            ),
            (
                "copy the chosen file twice",
                "click \"numbers.csv\"\nmenu \"File > Duplicate\"\nwait 1500",
            ),
        ],
    );
    let made: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .flatten()
        .map(|f| f.file_name())
        .collect();
    println!("in the folder now: {made:?}");
}

#[test]
#[ignore = "surveys what works in TextEdit; only on a machine that nobody uses"]
fn textedit_in_the_back() {
    only_on_a_machine_of_nobody();
    let dir = folder("textedit");
    let file = dir.join("letter.txt");
    let pid = opened_behind(&["-a", "TextEdit", &file.to_string_lossy()], "TextEdit");
    survey(
        "TextEdit",
        pid,
        &[
            (
                "new text into the document",
                "type \"First Text View\" \"written by plunge\"",
            ),
            ("the same by number", "type new:1 \"written by plunge\""),
            ("save with keys", "press cmd+s"),
            ("a menu command by name", "click \"Save\"\nwait 800"),
            ("what the File menu holds", "menu \"File\""),
            ("save in the menu", "menu \"File > Save\"\nwait 1500"),
            (
                "a new document in the menu",
                "menu \"File > New\"\nwait 1500",
            ),
            ("bold with a button", "click \"bold\""),
        ],
    );
    std::thread::sleep(Duration::from_secs(3));
    println!("the file holds: {:?}", std::fs::read_to_string(&file));
}

#[test]
#[ignore = "surveys what works in Notes; only on a machine that nobody uses"]
fn notes_in_the_back() {
    only_on_a_machine_of_nobody();
    let pid = opened_behind(&["-a", "Notes"], "Notes");
    survey(
        "Notes",
        pid,
        &[
            ("away with the welcome", "click \"Continue\"\nwait 1500"),
            ("a new note", "click \"New Note\"\nwait 1500"),
            ("what the File menu holds", "menu \"File\""),
            (
                "a new note in the menu",
                "menu \"File > New Note\"\nwait 1500",
            ),
            (
                "words into the note",
                "type new:1 \"Milk and bread\"\nwait 800",
            ),
            ("words where the keyboard is", "write \"Milk and bread\""),
            ("search", "type \"Search\" \"Milk\"\nwait 1000"),
        ],
    );
}

#[test]
#[ignore = "surveys what Mail shows; only on a machine that nobody uses"]
fn mail_in_the_back() {
    only_on_a_machine_of_nobody();
    let pid = opened_behind(&["-a", "Mail"], "Mail");
    survey(
        "Mail",
        pid,
        &[
            ("a new message", "click \"New Message\"\nwait 1500"),
            ("what the File menu holds", "menu \"File\""),
            (
                "away with the choice of accounts",
                "click \"Cancel\"\nwait 800",
            ),
        ],
    );
}

const IN_A_FORM: [(&str, &str); 9] = [
    (
        "open a list and choose",
        "click \"Language\"\nwait 700\nclick \"Korean\"\nexpect \"chosen Korean\"",
    ),
    ("type into a list", "type \"Language\" \"Korean\""),
    (
        "choose in a list that is always open",
        "click \"Team\"\nexpect \"plan Team\"",
    ),
    (
        "a date",
        "type \"Day\" \"2027-01-05\"\nexpect \"day 2027-01-05\"",
    ),
    ("a slider", "type \"How much\" \"7\"\nexpect \"much 7\""),
    ("a box to tick", "click \"I agree\"\nexpect \"agreed true\""),
    ("come to the front", "front\nwait 700"),
    (
        "in front: open a list and choose",
        "click \"Language\"\nwait 700\nclick \"Japanese\"\nexpect \"chosen Japanese\"",
    ),
    (
        "in front: a list with keys",
        "click \"Language\"\nwait 500\npress k\npress return\nexpect \"chosen Korean\"",
    ),
];

#[test]
#[ignore = "surveys the fields of a form in a real Chrome; only on a machine that nobody uses"]
fn a_form_in_chrome_in_the_back() {
    only_on_a_machine_of_nobody();
    let chrome = launch_site("lists", &[("page.html", LISTS)]);
    finder_in_front();
    survey("Chrome", chrome.pid, &IN_A_FORM);
}

#[test]
#[ignore = "surveys the fields of a form in Safari; only on a machine that nobody uses"]
fn a_form_in_safari_in_the_back() {
    only_on_a_machine_of_nobody();
    let safari = open_safari(LISTS);
    finder_in_front();
    survey("Safari", safari.pid, &IN_A_FORM);
}
