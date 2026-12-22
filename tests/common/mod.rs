#![allow(dead_code)]

use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::time::{Duration, Instant};

pub struct Browser {
    pub pid: i32,
    pub dir: PathBuf,
}

impl Drop for Browser {
    fn drop(&mut self) {
        let _ = Command::new("/bin/kill").arg(self.pid.to_string()).status();
        std::thread::sleep(Duration::from_millis(800));
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

pub fn launch(name: &str, page_html: &str) -> Browser {
    launch_site(name, &[("page.html", page_html)])
}

pub fn launch_site(name: &str, files: &[(&str, &str)]) -> Browser {
    let dir = std::env::temp_dir().join(format!("plunge-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    files
        .iter()
        .for_each(|(file, html)| std::fs::write(dir.join(file), html).unwrap());
    let page = format!("file://{}", dir.join(files[0].0).display());
    let browser = open_chrome(dir, &page);
    std::thread::sleep(Duration::from_secs(2));
    browser
}

pub fn launch_cold(name: &str, html: &str) -> Browser {
    let dir = std::env::temp_dir().join(format!("plunge-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let page = dir.join("page.html");
    std::fs::write(&page, html).unwrap();
    open_chrome(dir, &format!("file://{}", page.display()))
}

pub fn full_access(pid: i32, set: Option<bool>) -> String {
    let what = set.map_or("get".to_string(), |_| "set".into());
    let to = set.map_or(String::new(), |on| format!(" to {on}"));
    let script = format!(
        "tell application \"System Events\" to tell (first process whose unix id is {pid}) to {what} value of attribute \"AXEnhancedUserInterface\"{to}"
    );
    let out = Command::new("/usr/bin/osascript")
        .args(["-e", &script])
        .output()
        .unwrap();
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

pub fn launch_url(name: &str, url: &str) -> Browser {
    let dir = std::env::temp_dir().join(format!("plunge-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let browser = open_chrome(dir, url);
    std::thread::sleep(Duration::from_secs(2));
    browser
}

fn open_chrome(dir: PathBuf, url: &str) -> Browser {
    let profile = dir.join("profile");
    Command::new("/usr/bin/open")
        .args(["-gna", "Google Chrome", "--args"])
        .arg(format!("--user-data-dir={}", profile.display()))
        .args(["--no-first-run", "--no-default-browser-check"])
        .arg(url)
        .status()
        .unwrap();
    let start = Instant::now();
    loop {
        if let Some(pid) = main_pid(&profile) {
            return Browser { pid, dir };
        }
        assert!(
            start.elapsed() < Duration::from_secs(20),
            "Chrome did not start"
        );
        std::thread::sleep(Duration::from_millis(50));
    }
}

fn main_pid(profile: &Path) -> Option<i32> {
    let out = Command::new("/bin/ps")
        .args(["-axo", "pid=,command="])
        .output()
        .ok()?;
    let needle = format!("--user-data-dir={}", profile.display());
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .find(|l| l.contains(&needle) && !l.contains("--type="))
        .and_then(|l| l.split_whitespace().next()?.parse().ok())
}

pub struct Mcp {
    child: Child,
    input: ChildStdin,
    output: BufReader<ChildStdout>,
    next: u64,
}

impl Mcp {
    pub fn start() -> Mcp {
        Mcp::start_with(&[])
    }

    pub fn start_with(env: &[(&str, &str)]) -> Mcp {
        let mut child = Command::new(env!("CARGO_BIN_EXE_plunge"))
            .args(["mcp", "--here"])
            .env("PLUNGE_CONFIRM", "caller")
            .env("PLUNGE_HUD", "off")
            .envs(env.iter().copied())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let input = child.stdin.take().unwrap();
        let output = BufReader::new(child.stdout.take().unwrap());
        let mut m = Mcp {
            child,
            input,
            output,
            next: 0,
        };
        m.rpc(
            "initialize",
            json!({"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "test", "version": "0"}}),
        );
        m
    }

    pub fn rpc(&mut self, method: &str, params: Value) -> Value {
        self.next += 1;
        let msg = json!({"jsonrpc": "2.0", "id": self.next, "method": method, "params": params});
        writeln!(self.input, "{msg}").unwrap();
        self.input.flush().unwrap();
        let mut line = String::new();
        self.output.read_line(&mut line).unwrap();
        serde_json::from_str(&line).unwrap()
    }

    pub fn picture(&mut self, pid: i32) -> Option<String> {
        let args = json!({"name": "observe", "arguments": {"pid": pid, "screenshot": true}});
        let reply = self.rpc("tools/call", args);
        let content = reply["result"]["content"].as_array()?;
        content
            .iter()
            .find_map(|c| c["data"].as_str())
            .map(str::to_string)
    }

    pub fn call(&mut self, tool: &str, args: Value) -> (bool, String) {
        let reply = self.rpc("tools/call", json!({"name": tool, "arguments": args}));
        let result = &reply["result"];
        let text = result["content"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|c| c["text"].as_str())
            .collect::<Vec<_>>()
            .join("\n");
        (result["isError"].as_bool().unwrap_or(false), text)
    }
}

impl Drop for Mcp {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

pub fn front_pid() -> i32 {
    let front = Command::new("/usr/bin/lsappinfo")
        .arg("front")
        .output()
        .unwrap();
    let asn = String::from_utf8_lossy(&front.stdout).trim().to_string();
    let info = Command::new("/usr/bin/lsappinfo")
        .args(["info", "-only", "pid", &asn])
        .output()
        .unwrap();
    String::from_utf8_lossy(&info.stdout)
        .chars()
        .filter(char::is_ascii_digit)
        .collect::<String>()
        .parse()
        .unwrap()
}

pub fn finder_in_front() -> i32 {
    Command::new("/usr/bin/open")
        .args(["-a", "Finder"])
        .status()
        .unwrap();
    std::thread::sleep(Duration::from_secs(1));
    front_pid()
}

pub fn clipboard() -> String {
    let out = Command::new("/usr/bin/pbpaste").output().unwrap();
    String::from_utf8_lossy(&out.stdout).into_owned()
}

pub struct HeldClipboard(String);

impl Drop for HeldClipboard {
    fn drop(&mut self) {
        set_clipboard(&self.0);
    }
}

pub fn hold_clipboard() -> HeldClipboard {
    HeldClipboard(clipboard())
}

pub fn set_clipboard(text: &str) {
    let mut p = Command::new("/usr/bin/pbcopy")
        .stdin(Stdio::piped())
        .spawn()
        .unwrap();
    p.stdin.take().unwrap().write_all(text.as_bytes()).unwrap();
    p.wait().unwrap();
}

pub fn number_of(tree: &str, line_end: &str) -> String {
    tree.lines()
        .find(|l| l.ends_with(line_end))
        .and_then(|l| l.split_whitespace().next())
        .unwrap_or_else(|| panic!("no line ending with {line_end} in:\n{tree}"))
        .to_string()
}
