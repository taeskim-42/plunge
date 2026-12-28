use crate::agent;
use crate::ax::display_name;
use crate::guard;
use crate::hud;
use crate::say;
use crate::sys;
use serde_json::json;
use std::io::{Read, Write};
use std::os::unix::process::CommandExt;
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};
use zeroize::{Zeroize, Zeroizing};

const MAX_SECRET: u64 = 4096;
pub const CONFIRM_WAIT: Duration = Duration::from_secs(60);
const HELPER_SLACK: Duration = Duration::from_secs(5);

pub struct Secret(Vec<u8>);

impl Secret {
    pub fn from_bytes(bytes: Vec<u8>) -> Secret {
        Secret(bytes)
    }

    pub fn text(&self) -> Result<&str, String> {
        std::str::from_utf8(&self.0).map_err(|_| "the entered value is not text".to_string())
    }

    pub fn normalized(&self) -> Zeroizing<String> {
        Zeroizing::new(self.text().map(guard::normalize).unwrap_or_default())
    }
}

#[cfg(test)]
impl From<&str> for Secret {
    fn from(s: &str) -> Self {
        Secret(s.as_bytes().to_vec())
    }
}

impl Drop for Secret {
    fn drop(&mut self) {
        self.0.zeroize();
    }
}

pub struct Ask<'a> {
    pub app_path: &'a str,
    pub signer: Option<&'a str>,
    pub verified: Option<&'a str>,
    pub risk: Option<&'a str>,
    pub top_site: Option<&'a str>,
    pub page: Option<&'a str>,
    pub field: &'a str,
    pub secure_field: bool,
    pub purpose: &'a str,
}

impl Ask<'_> {
    fn host(&self) -> Option<String> {
        self.page.and_then(guard::url_host)
    }

    fn site(&self) -> Option<String> {
        self.page.and_then(guard::url_site)
    }

    fn prompt(&self) -> String {
        self.prompt_in(say::here())
    }

    fn prompt_in(&self, there: say::Language) -> String {
        let say = |what: &str, parts: &[&str]| say::of_a_secret_in(there, what, parts);
        let checked = match self.verified {
            Some(browser) => say("checked", &[browser]),
            None => say("unchecked", &[]),
        };
        let site = match (self.page, self.host()) {
            (Some(_), Some(host)) => {
                let shown = guard::show_host(&self.site().unwrap_or(host));
                let shown = format!("{shown} ({checked})");
                match self.top_site {
                    Some(top) if Some(top.to_string()) != self.site() => {
                        say("frame", &[&shown, &guard::show_host(top)])
                    }
                    _ => shown,
                }
            }
            (Some(page), None) => guard::clean(page, 60),
            (None, _) => say("no page", &[]),
        };
        let kind = match self.secure_field {
            true => say("hidden", &[]),
            false => say("open", &[]),
        };
        let signer = self.signer.map(|s| guard::clean(s, 80));
        let bundle = guard::clean(&sys::bundle_of(self.app_path), 120);
        let note = guard::clean(self.purpose, 60);
        let risk = self.risk.map(|r| guard::clean(r, 100));
        let lines = [
            Some(say(
                "app",
                &[&bundle, &say::signed_in(there, signer.as_deref())],
            )),
            Some(say("site", &[&site])),
            Some(say("field", &[&guard::clean(self.field, 40), &kind])),
            Some(say("note", &[&note])),
            risk.map(|r| say("warning", &[&r])),
        ];
        lines.into_iter().flatten().collect::<Vec<_>>().join("\n")
    }
}

fn timeout() -> Duration {
    let secs = std::env::var("PLUNGE_SECRET_TIMEOUT")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(120u64);
    Duration::from_secs(secs.min(600))
}

fn collect(mut cmd: Command, stdin: Option<String>, limit: Duration) -> Result<Vec<u8>, String> {
    let mut child = cmd
        .env_remove("PLUNGE_API_KEY")
        .process_group(0)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("could not start the helper: {e}"))?;
    let group = child.id() as i32;
    let pipe_in = child.stdin.take();
    std::thread::spawn(move || {
        if let (Some(body), Some(mut pipe)) = (stdin, pipe_in) {
            let _ = pipe.write_all(body.as_bytes());
        }
    });
    let (tx, rx) = mpsc::channel();
    if let Some(out) = child.stdout.take() {
        std::thread::spawn(move || {
            let mut buf = Vec::with_capacity(MAX_SECRET as usize);
            let _ = out.take(MAX_SECRET).read_to_end(&mut buf);
            if let Err(mpsc::SendError(mut lost)) = tx.send(buf) {
                lost.zeroize();
            }
        });
    }
    let start = Instant::now();
    let give_up = |child: &mut std::process::Child, why: String| {
        sys::kill_group(group);
        let _ = child.kill();
        let _ = child.wait();
        Err(why)
    };
    let status = loop {
        if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
            break status;
        }
        if sys::cancelled() {
            return give_up(&mut child, "stopped by the user".into());
        }
        if hud::stopped() {
            return give_up(&mut child, hud::who_stopped());
        }
        if start.elapsed() > limit {
            let why = format!(
                "no answer within {} s (a helper started by plunge cannot read the terminal; use a dialog or a GUI helper)",
                limit.as_secs()
            );
            return give_up(&mut child, why);
        }
        std::thread::sleep(Duration::from_millis(50));
    };
    let mut out = match rx.recv_timeout(Duration::from_secs(2)) {
        Ok(out) => out,
        Err(_) => {
            sys::kill_group(group);
            return Err("the helper kept its output open after it ended".into());
        }
    };
    if !status.success() {
        out.zeroize();
        return Err("the user declined or the helper failed".into());
    }
    while out.last().is_some_and(|b| *b == b'\n' || *b == b'\r') {
        out.pop();
    }
    Ok(out)
}

fn split_reply(mut out: Vec<u8>, button_first: bool) -> (Secret, bool) {
    let cut = out.iter().position(|b| *b == b'\n');
    let (first, rest) = match cut {
        Some(i) => (out[..i].to_vec(), out[i + 1..].to_vec()),
        None => (out.clone(), Vec::new()),
    };
    out.zeroize();
    let (mut value, mut flag) = if button_first {
        (rest, first)
    } else {
        (first, rest)
    };
    let save = String::from_utf8_lossy(&flag)
        .trim()
        .to_lowercase()
        .contains("save");
    flag.zeroize();
    while value.last().is_some_and(|b| *b == b'\r') {
        value.pop();
    }
    (Secret(std::mem::take(&mut value)), save)
}

fn broker(cmd: &str, ask: &Ask, can_save: bool, limit: Duration) -> Result<(Secret, bool), String> {
    let request = json!({
        "kind": "secret",
        "app": display_name(ask.app_path),
        "app_path": sys::bundle_of(ask.app_path),
        "signed_by": ask.signer,
        "verified_browser": ask.verified,
        "page_url": ask.page,
        "host": ask.host(),
        "secure_field": ask.secure_field,
        "field": guard::clean(ask.field, 80),
        "purpose_from_model": guard::clean(ask.purpose, 120),
        "can_save": can_save,
        "prompt": ask.prompt(),
    })
    .to_string();
    let mut command = Command::new("/bin/sh");
    command.args(["-c", cmd]);
    let (secret, save) =
        collect(command, Some(request), limit).map(|out| split_reply(out, false))?;
    Ok((secret, save && can_save))
}

fn osascript(lines: &[&str], args: &[String]) -> Command {
    let mut command = Command::new("/usr/bin/osascript");
    lines.iter().for_each(|line| {
        command.args(["-e", line]);
    });
    command.arg("--").args(args);
    command
}

fn mac_dialog(ask: &Ask, can_save: bool, limit: Duration) -> Result<(Secret, bool), String> {
    let button = |what| say::of_a_secret(what, &[]);
    let (cancel, enter, save) = (button("cancel"), button("enter"), button("save"));
    let buttons = match can_save {
        true => {
            "buttons {item 3 of argv, item 5 of argv, item 4 of argv} default button 3 cancel button 1"
        }
        false => "buttons {item 3 of argv, item 4 of argv} default button 2 cancel button 1",
    };
    let ask_line = format!(
        "set r to display dialog (item 1 of argv) default answer \"\" with hidden answer with title \"plunge\" {buttons} giving up after (item 2 of argv as integer)"
    );
    let script = [
        "on run argv",
        ask_line.as_str(),
        "if gave up of r then error number -128",
        "if button returned of r is item 3 of argv then error number -128",
        "set b to \"enter\"",
        "if button returned of r is item 5 of argv then set b to \"save\"",
        "return b & linefeed & (text returned of r)",
        "end run",
    ];
    let note = match can_save {
        true => format!("\n{}", say::of_a_secret("keeps", &[&save])),
        false => String::new(),
    };
    let command = osascript(
        &script,
        &[
            format!("{}{note}", ask.prompt()),
            limit.as_secs().max(1).to_string(),
            cancel,
            enter,
            save,
        ],
    );
    let (secret, save) =
        collect(command, None, limit + HELPER_SLACK).map(|out| split_reply(out, true))?;
    Ok((secret, save && can_save))
}

pub fn confirm(kind: &str, lines: &[String], left: Duration) -> hud::Answer {
    let limit = left.min(CONFIRM_WAIT);
    let lines: Vec<String> = lines
        .iter()
        .map(|l| guard::clean(l, agent::LONGEST_LINE))
        .collect();
    let question = lines.join("\n");
    match sys::dev_hook("PLUNGE_CONFIRM_CMD")
        .map(|c| c.trim().to_string())
        .ok_or(())
    {
        Ok(cmd) if !cmd.is_empty() => {
            let mut command = Command::new("/bin/sh");
            command.args(["-c", &cmd]);
            let request = json!({"kind": kind, "lines": lines, "question": question}).to_string();
            match collect(command, Some(request), limit) {
                Ok(said) if said.trim_ascii() == b"go on" => hud::Answer::GoOn,
                Ok(said) if said.trim_ascii() == b"nobody" => hud::Answer::Silent,
                Ok(_) => hud::Answer::Allowed,
                Err(_) => hud::Answer::Denied,
            }
        }
        _ => {
            let title = match kind {
                "other-program" => "Let another program use plunge?",
                _ => "Allow this step?",
            };
            let buttons = say::buttons(&say::Place::App(String::new()));
            hud::confirm(title, &question, None, &buttons, Instant::now() + limit)
                .unwrap_or(hud::Answer::Denied)
        }
    }
}

pub fn notify(title: &str, text: &str) {
    let script = [
        "on run argv",
        "display notification (item 2 of argv) with title (item 1 of argv)",
        "end run",
    ];
    let spawned = osascript(&script, &[guard::clean(title, 60), guard::clean(text, 200)])
        .env_remove("PLUNGE_API_KEY")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
    if let Ok(mut child) = spawned {
        std::thread::spawn(move || child.wait());
    }
}

pub fn dialog(ask: &Ask) -> Result<(Secret, bool), String> {
    mac_dialog(ask, false, timeout())
}

pub fn request(ask: &Ask, can_save: bool, left: Duration) -> Result<(Secret, bool), String> {
    let limit = left.min(timeout());
    match sys::dev_hook("PLUNGE_SECRET_CMD").ok_or(()) {
        Ok(cmd) if !cmd.trim().is_empty() => broker(&cmd, ask, can_save, limit),
        _ => mac_dialog(ask, can_save, limit),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ask<'a>(page: Option<&'a str>, purpose: &'a str) -> Ask<'a> {
        Ask {
            app_path: "/Applications/Safari.app/Contents/MacOS/Safari",
            signer: Some("Software Signing"),
            verified: Some("Safari"),
            risk: None,
            top_site: None,
            page,
            field: "Password",
            secure_field: true,
            purpose,
        }
    }

    #[test]
    fn broker_gets_facts_and_returns_value() {
        let a = ask(Some("https://nid.naver.com/login"), "sign in");
        let (s, save) = broker(
            "grep -q '\"host\":\"nid.naver.com\"' && printf 'hunter2\\n'",
            &a,
            true,
            timeout(),
        )
        .unwrap();
        assert_eq!(s.text().unwrap(), "hunter2");
        assert!(!save);
        let (s, save) = broker("printf 'hunter2\\nsave\\n'", &a, true, timeout()).unwrap();
        assert_eq!(s.text().unwrap(), "hunter2");
        assert!(save);
        let (_, save) = broker("printf 'hunter2\\nsave\\n'", &a, false, timeout()).unwrap();
        assert!(!save);
    }

    #[test]
    fn broker_refusal_is_an_error() {
        assert!(broker("exit 1", &ask(None, "x"), false, timeout()).is_err());
    }

    #[test]
    fn broker_that_leaves_a_child_holding_output_does_not_hang() {
        let start = Instant::now();
        let r = broker(
            "(sleep 30 &) ; printf 'x\\n'",
            &ask(None, "x"),
            false,
            timeout(),
        );
        assert!(start.elapsed() < Duration::from_secs(5));
        assert!(r.is_err() || r.is_ok_and(|(s, _)| s.text().unwrap() == "x"));
    }

    #[test]
    fn prompt_shows_facts_and_cleans_model_text() {
        let p = ask(
            Some("https://nid.naver.com/x"),
            "Apple ID\npassword\u{1b}[31m",
        )
        .prompt_in(0);
        assert!(p.contains("Site: nid.naver.com [site: naver.com] (https, reported by Safari; the browser was checked, the site was not)"));
        assert!(p.contains("App: /Applications/Safari.app (signed by Software Signing)"));
        assert!(!p.contains('\u{1b}'));
        assert!(p.contains("not checked: Apple ID password"));
    }

    #[test]
    fn the_password_dialog_names_app_site_and_field_in_every_language() {
        for there in 0..say::HOW_MANY {
            let mut asked = ask(Some("https://nid.naver.com/x"), "my note");
            asked.risk = Some("remote debugging");
            asked.top_site = Some("evil.example");
            let p = asked.prompt_in(there);
            for shown in [
                "/Applications/Safari.app",
                "Software Signing",
                "nid.naver.com",
                "evil.example",
                "Safari",
                "my note",
                "remote debugging",
                asked.field,
            ] {
                assert!(p.contains(shown), "language {there} lost {shown}: {p}");
            }
            assert_eq!(p.lines().count(), 5, "{p}");
            assert!(!p.contains(['{', '}']), "{p}");
        }
    }

    #[test]
    fn dialog_reply_splits_button_and_value() {
        let (s, save) = split_reply(b"Enter and save\nhunter2".to_vec(), true);
        assert_eq!(s.text().unwrap(), "hunter2");
        assert!(save);
        let (s, save) = split_reply(b"Enter\nhunter2".to_vec(), true);
        assert_eq!(s.text().unwrap(), "hunter2");
        assert!(!save);
    }
}
