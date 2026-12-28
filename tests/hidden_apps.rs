mod common;

use common::{Mcp, front_pid};
use serde_json::json;
use std::io::{BufRead, BufReader};
use std::path::PathBuf;
use std::process::{Child, ChildStdout, Command, Stdio};

const WITH_MENUS: &str = include_str!("fixture/menus.swift");
const WITH_CONTROLS: &str = include_str!("fixture/controls.swift");
const WITH_A_PAGE: &str = include_str!("fixture/web.swift");
const INBOX: &str = include_str!("fixture/inbox.html");

struct Hidden {
    child: Child,
    says: BufReader<ChildStdout>,
    dir: PathBuf,
}

impl Hidden {
    fn start(name: &str, source_text: &str) -> Hidden {
        Hidden::start_with(name, source_text, INBOX)
    }

    fn start_with(name: &str, source_text: &str, shows: &str) -> Hidden {
        let dir = std::env::temp_dir().join(format!("plunge-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (source, program) = (dir.join("app.swift"), dir.join("hidden"));
        std::fs::write(&source, source_text).unwrap();
        let built = Command::new("/usr/bin/swiftc")
            .arg(&source)
            .arg("-o")
            .arg(&program)
            .status()
            .unwrap();
        assert!(built.success(), "the practice app does not build");
        let page = dir.join("page.html");
        std::fs::write(&page, shows).unwrap();
        let mut child = Command::new(&program)
            .arg(&page)
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let says = BufReader::new(child.stdout.take().unwrap());
        let mut app = Hidden { child, says, dir };
        while !app.next().starts_with("up") {}
        app
    }

    fn next(&mut self) -> String {
        let mut line = String::new();
        self.says.read_line(&mut line).unwrap();
        line.trim().to_string()
    }
}

impl Drop for Hidden {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

#[test]
#[ignore = "chooses commands in the menus of a practice app without a visible window; run with cargo test --test hidden_apps -- --ignored"]
fn a_command_in_a_menu_is_chosen_in_the_back_and_only_with_a_yes() {
    let mut app = Hidden::start("menus", WITH_MENUS);
    let pid = app.child.id();
    let front = front_pid();
    let mut mcp = Mcp::start();
    let mut choose = |lines: &str, yes: bool| {
        let args = json!({"pid": pid, "lines": lines, "confirm": yes, "observe": false});
        mcp.call("act", args)
    };
    let (err, out) = choose("menu \"File\"", false);
    assert!(
        err && out.contains("\"New Note\", \"Delete Note…\", \"Not now\" (greyed out), \"More\" >"),
        "{out}"
    );
    let (err, out) = choose("menu \"File > New Note\"", false);
    assert!(
        err && out.contains("needs the user's confirmation"),
        "{out}"
    );
    let (err, out) = choose(
        "menu \"file > new note\"\nmenu \"File > More > Nested\"",
        true,
    );
    assert!(!err, "{out}");
    assert_eq!(
        app.next(),
        "new note active: false",
        "it was asked for once"
    );
    assert_eq!(app.next(), "nested active: false");
    for (line, says) in [
        (
            "menu \"File > Not now\"",
            "apps in the back switch off most",
        ),
        (
            "menu \"Edit > Paste\"",
            "put front before press cmd+v in one act",
        ),
        ("menu \"File > Missing\"", "holds no"),
        ("menu \"Apple > Shut Down…\"", "the menu bar holds no"),
        ("press cmd+n", "menu \\\"File > ...\\\""),
    ] {
        let (err, out) = choose(line, true);
        assert!(
            err && (out.contains(says) || out.contains(&says.replace('\\', ""))),
            "{line}: {out}"
        );
    }
    assert_eq!(front_pid(), front, "another app is in front");
}

#[test]
#[ignore = "fills in a practice app without a visible window; run with cargo test --test hidden_apps -- --ignored"]
fn the_usual_controls_of_an_app_are_set_in_the_back_and_checked() {
    let mut app = Hidden::start("controls", WITH_CONTROLS);
    let pid = app.child.id();
    let front = front_pid();
    let mut mcp = Mcp::start();
    let mut act = |lines: &str| {
        let args = json!({"pid": pid, "lines": lines, "confirm": true, "observe": false});
        mcp.call("act", args)
    };
    for (line, heard) in [
        ("click \"Beta note\"", "row = 1 back"),
        ("click \"Alpha note\"", "row = 0 back"),
        ("type \"Volume\" \"7\"", "Volume = 7 back"),
        ("type \"Copies\" \"1\"", "Copies = 1 back"),
        ("click \"Gallery\"", "View = 1 back"),
        ("click \"Pinned\"", "Pinned = 1 back"),
        ("type \"Body\" \"Milk\"", "body changed = Milk back"),
    ] {
        let (err, out) = act(line);
        assert!(!err, "{line}: {out}");
        assert_eq!(app.next(), heard, "{line}");
    }
    let (err, out) = act("type \"Due\" \"2027-01-05 14:30\"");
    assert!(!err && app.next().starts_with("Due = "), "{out}");
    for (line, says) in [
        ("type \"Volume\" \"70\"", "takes 0 to 10"),
        ("type \"Volume\" \"loud\"", "plain number"),
        ("type \"Copies\" \"100\"", "takes 0 to 59"),
        ("type \"Due\" \"2027-02-30\"", "2027-01-05"),
        ("type \"Size\" \"Large\"", "is a list to choose from"),
    ] {
        let (err, out) = act(line);
        assert!(err && out.contains(says), "{line}: {out}");
    }
    let (_, tree) = mcp.call("observe", json!({"pid": pid}));
    let chosen: Vec<&str> = tree
        .lines()
        .filter(|l| l.ends_with(" row chosen"))
        .collect();
    assert_eq!(chosen.len(), 1, "{tree}");
    let shows = |what: &str| tree.lines().any(|l| l.contains(what));
    assert!(
        shows("\"Volume\" value=\"7\"") && shows("\"Due\" value=\"2027-01-05 14:30\""),
        "{tree}"
    );
    assert_eq!(front_pid(), front, "another app is in front");
}

#[test]
#[ignore = "asks to bring a practice app without a visible window to the front; run with cargo test --test hidden_apps -- --ignored"]
fn nothing_comes_to_the_front_and_nobody_is_asked_where_the_person_ruled_it_out() {
    let app = Hidden::start("behind", WITH_CONTROLS);
    let asked = app.dir.join("asked.json");
    let says_yes = format!("cat >> '{}'; echo yes", asked.display());
    let front = front_pid();
    let mut mcp = Mcp::start_with(&[
        ("PLUNGE_FRONT", "never"),
        ("PLUNGE_CONFIRM", "person"),
        ("PLUNGE_CONFIRM_CMD", &says_yes),
    ]);
    let args = json!({"pid": app.child.id(), "lines": "front", "observe": false});
    let (err, out) = mcp.call("act", args);
    assert!(err && out.contains("PLUNGE_FRONT=never"), "{out}");
    assert!(!asked.exists(), "the person was asked");
    assert_eq!(front_pid(), front);
}

#[test]
#[ignore = "sends from a practice app without a visible window; run with cargo test --test hidden_apps -- --ignored"]
fn the_question_about_a_menu_shows_what_goes_out_and_holds_the_app_to_it() {
    let mut app = Hidden::start("sends", WITH_CONTROLS);
    let pid = app.child.id();
    let asked = app.dir.join("asked.json");
    let says = |more: &str| format!("cat >> '{}'; {more}", asked.display());
    let mut fill_in = Mcp::start();
    let mut act = |lines: &str| {
        let args = json!({"pid": pid, "lines": lines, "observe": false});
        fill_in.call("act", args)
    };
    let filled = "type \"Title\" \"Groceries for Bob\"\nclick \"Beta note\"";
    let (err, out) = act(filled);
    assert!(!err, "{out}");
    drop(act);
    let send = |cmd: &str, lines: &str| {
        let person = [("PLUNGE_CONFIRM", "person"), ("PLUNGE_CONFIRM_CMD", cmd)];
        let mut mcp = Mcp::start_with(&person);
        let args = json!({"pid": pid, "lines": lines, "observe": false});
        let answer = mcp.call("act", args);
        let question = std::fs::read_to_string(&asked).unwrap_or_default();
        let _ = std::fs::remove_file(&asked);
        (answer, question)
    };
    let lines = "type \"Title\" \"Groceries for Eve\"\nclick \"Beta note\"\nmenu \"File > Send\"";
    let ((err, out), question) = send(&says("false"), lines);
    assert!(err && out.contains("not done"), "{out}");
    for shown in ["File > Send", "Groceries for Eve", "Beta note", "controls"] {
        assert!(question.contains(shown), "{shown} is not in {question}");
    }
    let changes_first = says(&format!("kill -USR1 {pid}; sleep 0.5; echo yes"));
    let ((err, out), _) = send(&changes_first, lines);
    assert!(err && out.contains("changed while plunge waited"), "{out}");
    let ((err, out), _) = send(&says("echo yes"), lines);
    assert!(!err, "{out}");
    let heard = std::iter::repeat_with(|| app.next()).find(|l| l.starts_with("sent"));
    assert_eq!(heard.as_deref(), Some("sent back"));
    drop(app.child.kill());
    let more: Vec<String> = (&mut app.says).lines().map_while(Result::ok).collect();
    assert!(!more.iter().any(|l| l.starts_with("sent")), "{more:?}");
}

#[test]
#[ignore = "fills in a practice app without a visible window; run with cargo test --test hidden_apps -- --ignored"]
fn an_answer_after_a_step_holds_only_what_changed_and_the_numbers_stay() {
    let app = Hidden::start("changes", WITH_CONTROLS);
    let pid = app.child.id();
    let mut mcp = Mcp::start_with(&[("PLUNGE_TREE", "")]);
    let (_, tree) = mcp.call("observe", json!({"pid": pid}));
    let number = |tree: &str, what: &str| {
        let line = tree.lines().find(|l| l.contains(what)).unwrap();
        line.split_whitespace().next().unwrap().to_string()
    };
    let (title, pinned) = (number(&tree, "\"Title\""), number(&tree, "\"Pinned\""));
    let mut act = |lines: &str| mcp.call("act", json!({"pid": pid, "lines": lines}));
    let (err, out) = act(&format!("type {title} \"Milk\""));
    assert!(
        !err && out.contains(&format!("{title} textfield \"Title\" value=\"Milk\"")),
        "{out}"
    );
    assert!(
        out.contains("Only what changed") && !out.contains("Pinned"),
        "{out}"
    );
    let (err, out) = act(&format!("click {pinned}"));
    assert!(
        !err && out.contains(&format!("{pinned} checkbox \"Pinned\" value=\"on\"")),
        "{out}"
    );
    let (_, out) = act("click \"Gamma note\"");
    assert!(out.contains(" row chosen"), "{out}");
    let (_, out) = act("wait 50");
    assert!(out.contains("Nothing in the tree changed"), "{out}");
}

struct Inbox {
    app: Hidden,
    mcp: Mcp,
    removes: Vec<(usize, String)>,
    gone: Vec<String>,
}

impl Inbox {
    fn open(name: &str, keeps_elements: bool, all_text: bool) -> Inbox {
        let keeps = format!("const keeps={keeps_elements};");
        let page = INBOX.replace("const keeps=false;", &keeps);
        let app = Hidden::start_with(name, WITH_A_PAGE, &page);
        let mut mcp = Mcp::start_with(&[("PLUNGE_TREE", ""), ("PLUNGE_SNAPSHOT_MS", "5000")]);
        let pid = app.child.id();
        let tree = read_until(&mut mcp, pid, all_text, |tree| tree.contains("Remove"));
        let buttons = tree.lines().filter(|l| l.contains("button \"Remove\""));
        let numbers = buttons.map(|l| l.split_whitespace().next().unwrap().to_string());
        let removes: Vec<(usize, String)> = (1..).zip(numbers).collect();
        assert_eq!(removes.len(), 28);
        Inbox {
            app,
            mcp,
            removes,
            gone: Vec::new(),
        }
    }

    fn remove(&mut self, row: usize) -> (bool, String) {
        let number = &self.removes.iter().find(|(r, _)| *r == row).unwrap().1;
        let lines = format!("click {number}");
        let args = json!({"pid": self.app.child.id(), "lines": lines, "confirm": true});
        let (err, out) = self.mcp.call("act", args);
        if !err {
            self.gone.push(row.to_string());
            let gone = self.gone.join(",");
            let wanted = format!("page {{\"gone\":[{gone}],\"star\":[]}}");
            assert_eq!(self.app.next(), wanted, "another line was removed: {out}");
        }
        (err, out)
    }
}

#[test]
#[ignore = "removes lines from a page in a practice app without a visible window; run with cargo test --test hidden_apps -- --ignored"]
fn an_old_number_presses_its_own_button_on_a_page_that_keeps_its_elements() {
    let mut inbox = Inbox::open("keeps", true, false);
    for row in [5, 21, 6, 1, 28, 12, 13] {
        let (err, out) = inbox.remove(row);
        assert!(!err && out.contains("Only what changed"), "{row}: {out}");
        assert!(out.len() < 1200, "{} bytes: {out}", out.len());
    }
    let (err, out) = inbox.remove(5);
    assert!(err && out.contains("no element"), "{out}");
}

#[test]
#[ignore = "removes lines from a page in a practice app without a visible window; run with cargo test --test hidden_apps -- --ignored"]
fn an_old_number_presses_nothing_on_a_page_that_drew_all_again() {
    let mut inbox = Inbox::open("draws", false, false);
    let (err, out) = inbox.remove(5);
    assert!(!err, "{out}");
    for row in [21, 6, 4, 1, 28] {
        let (err, out) = inbox.remove(row);
        assert!(err && out.contains("no element"), "{row}: {out}");
    }
}

#[test]
#[ignore = "removes lines from a page in a practice app without a visible window; run with cargo test --test hidden_apps -- --ignored"]
fn numbers_stay_with_their_elements_after_a_look_at_all_text() {
    let mut inbox = Inbox::open("alltext", true, true);
    for row in [5, 21, 20] {
        let (err, out) = inbox.remove(row);
        assert!(!err && out.contains("Only what changed"), "{row}: {out}");
    }
}

#[test]
#[ignore = "changes a line out of view in a practice app without a visible window; run with cargo test --test hidden_apps -- --ignored"]
fn a_change_out_of_view_is_told_to_an_agent_that_asked_for_all_text() {
    let far_away = "onclick=()=>{list.lastChild.querySelector('span').textContent='Somebody else';";
    let page = INBOX
        .replace("const keeps=false;", "const keeps=true;")
        .replace("length:28", "length:150")
        .replacen("onclick=()=>{", far_away, 1);
    for (all_text, name) in [(true, "farawayall"), (false, "faraway")] {
        let app = Hidden::start_with(name, WITH_A_PAGE, &page);
        let pid = app.child.id();
        let mut mcp = Mcp::start_with(&[("PLUNGE_TREE", "")]);
        let tree = read_rows(&mut mcp, pid, all_text, 150);
        assert!(!tree.contains("Somebody else"), "it changes only later");
        let line = tree.lines().find(|l| l.contains("button \"Star\""));
        let number = line.unwrap().split_whitespace().next().unwrap();
        let args = json!({"pid": pid, "lines": format!("click {number}")});
        let (err, out) = mcp.call("act", args);
        assert!(!err && out.contains("Only what changed"), "{out}");
        assert_eq!(out.contains("Somebody else"), all_text, "{out}");
    }
}

fn read_until(mcp: &mut Mcp, pid: u32, all_text: bool, shows: impl Fn(&str) -> bool) -> String {
    let start = std::time::Instant::now();
    loop {
        let (_, tree) = mcp.call("observe", json!({"pid": pid, "all_text": all_text}));
        if shows(&tree) {
            return tree;
        }
        assert!(start.elapsed().as_secs() < 20, "{tree}");
        std::thread::sleep(std::time::Duration::from_millis(300));
    }
}

fn read_rows(mcp: &mut Mcp, pid: u32, all_text: bool, rows: usize) -> String {
    let removes = |tree: &str| tree.matches("button \"Remove\"").count();
    read_until(mcp, pid, all_text, |tree| removes(tree) == rows)
}

#[test]
#[ignore = "reads a long page in a practice app without a visible window; run with cargo test --test hidden_apps -- --ignored"]
fn rows_out_of_view_are_listed_in_the_order_of_the_page() {
    let page = INBOX
        .replace("length:28", "length:150")
        .replace("about:about[(i*5)%8]", "about:'Mail number '+(i+1)");
    let app = Hidden::start_with("order", WITH_A_PAGE, &page);
    let mut mcp = Mcp::start_with(&[("PLUNGE_TREE", "")]);
    let tree = read_rows(&mut mcp, app.child.id(), true, 150);
    let number_of = |l: &str| {
        let after = l.split("Mail number ").nth(1)?;
        let digits: String = after.chars().take_while(char::is_ascii_digit).collect();
        digits.parse::<usize>().ok()
    };
    let read: Vec<usize> = tree.lines().filter_map(number_of).collect();
    assert_eq!(read, (1..=150).collect::<Vec<_>>());
}

#[test]
#[ignore = "changes the end of a long line in a practice app without a visible window; run with cargo test --test hidden_apps -- --ignored"]
fn a_change_behind_the_part_of_a_line_that_is_shown_is_told() {
    let long = "x".repeat(90);
    let second = "onclick=()=>{list.children[1].querySelector('span').firstChild.data='";
    let page = INBOX
        .replace("const keeps=false;", "const keeps=true;")
        .replace("from:from[(i*3)%7]", &format!("from:'{long}'"))
        .replacen("onclick=()=>{", &format!("{second}{long} new end';"), 1);
    let app = Hidden::start_with("longline", WITH_A_PAGE, &page);
    let pid = app.child.id();
    let mut mcp = Mcp::start_with(&[("PLUNGE_TREE", "")]);
    let tree = read_rows(&mut mcp, pid, false, 28);
    let start_of = |tree: &str, nth: usize, what: &str| {
        let line = tree.lines().filter(|l| l.contains(what)).nth(nth).unwrap();
        line.split_whitespace().next().unwrap().to_string()
    };
    let star = start_of(&tree, 0, "button \"Star\"");
    let second = start_of(&tree, 1, &long[..60]);
    let (err, out) = mcp.call("act", json!({"pid": pid, "lines": format!("click {star}")}));
    assert!(!err && out.contains("Only what changed"), "{out}");
    assert!(!out.contains("new end"), "it is shown after all: {out}");
    let named = out.lines().any(|l| l.starts_with(&format!("{second} ")));
    assert!(
        named,
        "{second} changed, but the answer does not say so: {out}"
    );
}

#[test]
#[ignore = "reads a page in a practice app without a visible window with little time; run with cargo test --test hidden_apps -- --ignored"]
fn a_line_that_was_not_reached_in_time_is_not_called_gone() {
    let page = INBOX
        .replace("const keeps=false;", "const keeps=true;")
        .replace("length:28", "length:400");
    let app = Hidden::start_with("cut", WITH_A_PAGE, &page);
    let pid = app.child.id();
    let roomy = [("PLUNGE_TREE", ""), ("PLUNGE_SNAPSHOT_MS", "5000")];
    read_rows(&mut Mcp::start_with(&roomy), pid, false, 400);
    let mut mcp = Mcp::start_with(&[("PLUNGE_TREE", ""), ("PLUNGE_SNAPSHOT_MS", "40")]);
    let mut was_cut = false;
    for _ in 0..12 {
        let (_, tree) = mcp.call("observe", json!({"pid": pid}));
        let (_, out) = mcp.call("act", json!({"pid": pid, "lines": "wait 100"}));
        was_cut |= [&tree, &out]
            .iter()
            .any(|t| t.contains("screen read stopped"));
        assert!(!out.contains("gone:"), "nothing went away: {out}");
    }
    assert!(was_cut, "there was time enough");
    mcp.call("observe", json!({"pid": pid}));
    let (err, out) = mcp.call("act", json!({"pid": pid, "lines": "click new:1"}));
    assert!(err && out.contains("cannot tell what is new"), "{out}");
}

#[test]
#[ignore = "asks plunge to listen while nobody holds the key; run with cargo test --test hidden_apps -- --ignored"]
fn without_the_key_nothing_opens_the_microphone_and_plunge_says_why() {
    let home = std::env::temp_dir().join(format!("plunge-no-key-{}", std::process::id()));
    std::fs::create_dir_all(&home).unwrap();
    let ran = |args: &[&str]| {
        let out = std::process::Command::new(env!("CARGO_BIN_EXE_plunge"))
            .args(args)
            .env("HOME", &home)
            .env("PLUNGE_SAID_WITHIN_MS", "700")
            .output()
            .unwrap();
        let said = String::from_utf8_lossy(&[out.stdout, out.stderr].concat()).into_owned();
        (out.status.success(), said)
    };
    let (listened, why) = ran(&["listen", "--app", "Finder"]);
    let (transcribed, no_such) = ran(&["transcribe"]);
    let _ = std::fs::remove_dir_all(&home);
    assert!(!listened && why.contains("right option key"), "{why}");
    assert!(
        !transcribed && no_such.contains("there is no command"),
        "{no_such}"
    );
}

const PRESSES: &str = r##"<!doctype html><html lang="en"><head><meta charset="utf-8"><title>Presses</title></head><body><h1>Presses</h1>
<p><button id="mode">Mode</button> <button id="more">Details</button> <button id="dead">Nothing</button> <a id="top" href="#">Top</a></p>
<script>
const tell=what=>webkit.messageHandlers.log.postMessage(what);
document.getElementById('mode').onclick=()=>tell('ask: Change the mode?');
document.getElementById('more').onclick=()=>{history.pushState({},'','#details');tell('moved')};
document.getElementById('dead').onclick=()=>tell('dead');
document.getElementById('top').onclick=()=>tell('top');
</script></body></html>"##;

fn press(name: &str, page: &str, presses: &[&str]) -> Vec<(bool, String)> {
    let app = Hidden::start_with(name, WITH_A_PAGE, page);
    let pid = app.child.id();
    let mut mcp = Mcp::start();
    read_until(&mut mcp, pid, false, |tree| tree.contains("Mode"));
    let one = |what: &&str| {
        let lines = format!("click \"{what}\"");
        mcp.call("act", json!({"pid": pid, "lines": lines, "observe": false}))
    };
    presses.iter().map(one).collect()
}

fn did_nothing(page: &str, (err, out): &(bool, String)) {
    let said_so = *err && out.contains("nothing in the page changed");
    assert!(said_so, "{page}: {out}");
}

#[test]
#[ignore = "presses a button in a practice app without a visible window; run with cargo test --test hidden_apps -- --ignored"]
fn a_window_in_which_the_page_asks_shows_that_the_press_worked() {
    let said = press("asks", PRESSES, &["Mode", "Go on", "Nothing"]);
    assert!(!said[0].0, "{}", said[0].1);
    assert!(!said[1].0, "{}", said[1].1);
    did_nothing("asks", &said[2]);
}

#[test]
#[ignore = "presses a button in a practice app without a visible window; run with cargo test --test hidden_apps -- --ignored"]
fn a_new_address_of_the_page_shows_that_the_press_worked() {
    let said = press("moves", PRESSES, &["Details", "Details"]);
    assert!(!said[0].0, "{}", said[0].1);
    did_nothing("moves", &said[1]);
}

#[test]
#[ignore = "presses a button in a practice app without a visible window; run with cargo test --test hidden_apps -- --ignored"]
fn a_press_that_did_nothing_is_still_called_that() {
    press("dead", PRESSES, &["Nothing", "Top"])
        .iter()
        .for_each(|answer| did_nothing("dead", answer));
    let restless = "<script>let n=0;setInterval(()=>history.replaceState({},'','#'+n++),100);";
    let page = PRESSES.replacen("<script>", restless, 1);
    press("restless", &page, &["Nothing"])
        .iter()
        .for_each(|answer| did_nothing("restless", answer));
}
