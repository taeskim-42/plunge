use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

const ASKS: &str = "this is where macOS would be asked for Accessibility";

struct Running {
    child: Child,
    output: BufReader<std::process::ChildStdout>,
    dir: PathBuf,
}

fn start(name: &str, permission: Option<&str>) -> Running {
    let dir = std::env::temp_dir().join(format!("plunge-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::copy(env!("CARGO_BIN_EXE_plunge"), dir.join("plunge")).unwrap();
    begin(
        dir.clone(),
        &dir.join("plunge"),
        &["mcp", "--here"],
        permission,
    )
}

fn begin(dir: PathBuf, program: &Path, args: &[&str], permission: Option<&str>) -> Running {
    let mut child = Command::new(program)
        .args(args)
        .env("PLUNGE_HUD", "off")
        .envs(permission.map(|p| ("PLUNGE_ACCESSIBILITY", p)))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let output = BufReader::new(child.stdout.take().unwrap());
    let mut running = Running { child, output, dir };
    running.send(&[json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"clientInfo": {"name": "test"}}})]);
    assert_eq!(running.read()["id"], 1);
    running
}

impl Running {
    fn send(&mut self, messages: &[Value]) {
        let all: String = messages.iter().map(|m| format!("{m}\n")).collect();
        let input = self.child.stdin.as_mut().unwrap();
        input.write_all(all.as_bytes()).unwrap();
        input.flush().unwrap();
    }

    fn read(&mut self) -> Value {
        let mut line = String::new();
        self.output.read_line(&mut line).unwrap();
        serde_json::from_str(&line).unwrap_or_else(|e| panic!("{e}: {line:?}"))
    }

    fn observe(&mut self, id: u64) -> String {
        self.send(&[look(id)]);
        let reply = self.read();
        assert_eq!(reply["id"], id);
        let said = reply["result"]["content"].as_array().unwrap();
        let texts: Vec<&str> = said.iter().filter_map(|c| c["text"].as_str()).collect();
        texts.join("\n")
    }

    fn end(mut self) -> String {
        drop(self.child.stdin.take());
        let mut said = String::new();
        let mut errors = self.child.stderr.take().unwrap();
        errors.read_to_string(&mut said).unwrap();
        self.child.wait().unwrap();
        std::fs::remove_dir_all(&self.dir).unwrap();
        said
    }
}

fn look(id: u64) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "method": "tools/call", "params": {"name": "observe", "arguments": {"app": "Finder"}}})
}

fn put_in_place(dir: &Path, version: &str) -> PathBuf {
    put_in_place_slowly(dir, version, 0)
}

fn put_in_place_slowly(dir: &Path, version: &str, seconds: u32) -> PathBuf {
    let (next, started) = (dir.join("next"), dir.join("started"));
    let script = format!(
        "#!/bin/sh\n[ \"$1\" = --version ] && {{ sleep {seconds}; echo 'plunge {version}'; exit 0; }}\necho start >> '{}'\nexec '{}' \"$@\"\n",
        started.display(),
        env!("CARGO_BIN_EXE_plunge")
    );
    std::fs::write(&next, script).unwrap();
    std::fs::set_permissions(&next, std::fs::Permissions::from_mode(0o755)).unwrap();
    std::fs::rename(&next, dir.join("plunge")).unwrap();
    started
}

#[test]
fn a_running_plunge_goes_on_as_the_version_put_in_its_place() {
    let mut plunge = start("renew", Some("off"));
    assert!(plunge.observe(2).contains("may not use Accessibility yet"));
    let started = put_in_place(&plunge.dir, "99.0.0");
    let ping = json!({"jsonrpc": "2.0", "id": 11, "method": "ping"});
    plunge.send(&[look(10), ping, look(12)]);
    let ids: Vec<Value> = (0..3).map(|_| plunge.read()["id"].clone()).collect();
    assert_eq!(
        ids,
        [json!(10), json!(11), json!(12)],
        "a request got lost or answered twice"
    );
    let starts = std::fs::read_to_string(started).unwrap();
    assert_eq!(starts, "start\n", "the new version was not started once");
    plunge.end();
}

#[test]
fn a_request_cancelled_during_the_change_is_never_answered() {
    let mut plunge = start("cancel", Some("off"));
    assert!(plunge.observe(2).contains("may not use Accessibility yet"));
    put_in_place_slowly(&plunge.dir, "99.0.0", 2);
    let cancel =
        json!({"jsonrpc": "2.0", "method": "notifications/cancelled", "params": {"requestId": 10}});
    plunge.send(&[look(10)]);
    std::thread::sleep(std::time::Duration::from_millis(700));
    plunge.send(&[
        cancel,
        json!({"jsonrpc": "2.0", "id": 11, "method": "ping"}),
    ]);
    assert_eq!(plunge.read()["id"], 11);
    plunge.end();
}

#[test]
fn a_plunge_whose_file_is_gone_says_so_and_asks_macos_nothing() {
    let mut plunge = start("gone", Some("off"));
    std::fs::remove_file(plunge.dir.join("plunge")).unwrap();
    let said = plunge.observe(2);
    assert!(said.contains("plunge was updated while"), "{said}");
    assert!(said.contains("/mcp"), "{said}");
    let errors = plunge.end();
    assert!(!errors.contains(ASKS), "{errors}");
}

#[test]
fn an_older_version_never_takes_over() {
    let mut plunge = start("older", Some("off"));
    let started = put_in_place(&plunge.dir, "0.1.1");
    assert!(plunge.observe(2).contains("plunge was updated while"));
    assert!(!started.exists());
    assert!(!plunge.end().contains(ASKS));
}

#[test]
fn macos_is_asked_once_when_the_permission_is_really_off() {
    let mut plunge = start("ask-once", Some("off"));
    for id in 2..5 {
        assert!(plunge.observe(id).contains("may not use Accessibility yet"));
    }
    let errors = plunge.end();
    assert_eq!(errors.matches(ASKS).count(), 1, "{errors}");
}

#[test]
#[ignore = "needs Accessibility for the test runner; it only reads Finder and shows nothing"]
fn a_permission_that_is_on_stays_on_after_an_update() {
    let mut plunge = start("still-on", None);
    let before = plunge.observe(2);
    assert!(before.contains("Finder"), "{before}");
    let started = put_in_place(&plunge.dir, "99.0.0");
    let after = plunge.observe(3);
    assert!(
        after.contains("Finder") && !after.contains("Accessibility yet"),
        "{after}"
    );
    assert!(started.exists());
    plunge.end();
}

fn run(program: &str, args: &[&str]) -> String {
    let out = Command::new(program).args(args).output().unwrap();
    assert!(out.status.success(), "{program} {args:?}");
    String::from_utf8_lossy(&out.stdout).into_owned()
}

#[test]
#[ignore = "needs PLUNGE_TEST_APP, the program in a signed Plunge.app that has the permission; it only reads Finder"]
fn an_app_goes_on_only_as_a_copy_that_is_signed_like_it() {
    let Ok(program) = std::env::var("PLUNGE_TEST_APP") else {
        return;
    };
    let earlier = std::env::var("PLUNGE_TEST_APP_BEFORE").unwrap_or(program.clone());
    let of = |program: &str| {
        program
            .strip_suffix("/Contents/MacOS/plunge")
            .unwrap()
            .to_string()
    };
    let (bundle, earlier) = (&of(&program), &of(&earlier));
    let dir = std::env::temp_dir().join(format!("plunge-app-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let at = |name: &str| dir.join(name).display().to_string();
    run("/bin/cp", &["-R", earlier, &at("Plunge.app")]);
    let inside = dir.join("Plunge.app/Contents/MacOS/plunge");
    let mut plunge = begin(dir.clone(), &inside, &["mcp"], None);
    let said = plunge.observe(2);
    assert!(said.contains("Finder"), "{said}");
    let parent = plunge.child.id().to_string();
    let own = run("/usr/bin/pgrep", &["-P", &parent]).trim().to_string();
    let runs_from = || run("/usr/sbin/lsof", &["-a", "-p", &own, "-d", "txt", "-Fn"]);

    run("/bin/cp", &["-R", bundle, &at("next")]);
    std::fs::rename(dir.join("Plunge.app"), dir.join("first")).unwrap();
    std::fs::rename(dir.join("next"), dir.join("Plunge.app")).unwrap();
    assert!(runs_from().contains("/first/Contents"), "{}", runs_from());
    let said = plunge.observe(3);
    assert!(
        said.contains("Finder") && !said.contains("another version"),
        "{said}"
    );
    assert!(
        runs_from().contains("/Plunge.app/Contents"),
        "{}",
        runs_from()
    );

    run("/bin/cp", &["-R", bundle, &at("stranger")]);
    run(
        "/usr/bin/codesign",
        &["--force", "-s", "-", &at("stranger")],
    );
    std::fs::rename(dir.join("Plunge.app"), dir.join("second")).unwrap();
    std::fs::rename(dir.join("stranger"), dir.join("Plunge.app")).unwrap();
    let said = plunge.observe(4);
    println!("{}", said.lines().take(4).collect::<Vec<_>>().join("\n"));
    assert!(
        said.contains("Finder") && said.contains("another version of plunge was installed"),
        "{said}"
    );
    assert!(runs_from().contains("/second/Contents"), "{}", runs_from());
    plunge.end();
}
