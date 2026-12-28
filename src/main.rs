mod address;
mod agent;
mod apps;
mod auth;
mod ax;
mod cf;
mod clipboard;
mod consent;
mod ffi;
mod grant;
mod guard;
mod hear;
mod hud;
mod human;
mod instant;
mod keeper;
mod keychain;
mod keys;
mod layout;
mod ledger;
mod main_thread;
mod mcp;
mod model;
mod plan;
mod renew;
mod risky;
mod say;
mod secret;
mod sight;
mod strip;
mod sys;
mod tab;
mod turns;
mod vision;
mod visit;
mod voice;

use agent::{Confirm, Hidden, Mode, Options, Report};
use ax::{App, Sel, Want};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::fd::AsRawFd;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

const MAX_REQUEST: u64 = 64 * 1024;
const LOOK_UP_EVERY: Duration = Duration::from_secs(1);
const VERSION_WAIT: Duration = Duration::from_secs(2);
const MAX_REPLY: u64 = 8 * 1024 * 1024;
const MAX_TASK_CHARS: usize = 4000;
const MAX_UNTRUSTED_TASK_CHARS: usize = 200;
const DENY_PAUSE: Duration = Duration::from_secs(5 * 60);
const QUIET_AFTER_DENIAL: Duration = Duration::from_secs(60);
const SESSION_TTL: Duration = Duration::from_secs(30 * 60);

const USAGE: &str = "plunge: fast computer use for macOS apps through accessibility

  plunge doctor [--all] [--touch-id]   start here: says what to turn on and how to add plunge to your agent (--all: also what only run, listen and serve use)
  plunge --version
  plunge tree  --app NAME | --pid N [--window TITLE] [--repeat N]
  plunge act   --app NAME | --pid N [--window TITLE] [--yes] [--deadline SECS] 'click @search-button' ['type @f \"x\"' ...]
  plunge serve [--yes]         keep a warm session; run then goes through it
  plunge stop                  stop the task plunge serve is running
  plunge allow [--check]       only if you built Plunge.app yourself: ask macOS for its permissions (--check: only show, never ask); everyone else: plunge doctor
  plunge allow --ask-again     take back the Always you gave plunge, so that it asks again before risky steps
  plunge mcp [--here]          observe and act tools for Claude Code and other MCP clients, over stdio
  plunge keychain [add SITE ACCOUNT | forget SITE]   logins plunge saved in your Keychain
  plunge listen --app NAME | --pid N [--locale en-US] [--file AUDIO] [run options]   say the task while you hold the right option key, in the Mac's language or the one named; needs macOS 26, and the sound stays on this Mac
  plunge listen --download [--locale en-US]   fetch the speech model of macOS for that language from Apple
  plunge run   --app NAME | --pid N [--mode fast|classic] [--yes] [--deadline SECS] [--local] [-v] \"task\"
  plunge speed --app NAME | --pid N --sel @search-button [--n 200]
  plunge bench --fixture PATH [--runs N] [--modes fast,classic] [--out FILE] [-v]

Model (only for run, listen, serve, bench): PLUNGE_BASE_URL (or ~/.config/plunge/base_url), PLUNGE_MODEL (or ~/.config/plunge/model), PLUNGE_EFFORT, key in PLUNGE_API_KEY or ~/.config/plunge/api_key. PLUNGE_HEDGE_MS=800 sends a request again when no answer has started by then and takes the first reply; both are billed";

struct Args {
    rest: Vec<String>,
}

impl Args {
    fn flag(&mut self, name: &str) -> bool {
        let at = self.rest.iter().position(|a| a == name);
        at.map(|i| self.rest.remove(i)).is_some()
    }

    fn value(&mut self, name: &str) -> Option<String> {
        let i = self.rest.iter().position(|a| a == name)?;
        self.rest.remove(i);
        (i < self.rest.len()).then(|| self.rest.remove(i))
    }

    fn known(&self, sub: &str) -> Result<(), String> {
        let usage = match sub {
            "listen" => usage_of("listen") + &usage_of("run"),
            _ => usage_of(sub),
        };
        let options: Vec<&str> = usage
            .split(|c: char| !(c.is_ascii_alphanumeric() || c == '-'))
            .filter(|w| w.starts_with("--") && w.len() > 2)
            .collect();
        let odd = self.rest.iter().find(|a| {
            a.strip_prefix("--")
                .is_some_and(|w| w.starts_with(|c: char| c.is_ascii_alphabetic()))
                && !options.contains(&a.as_str())
        });
        match odd {
            None => Ok(()),
            Some(a) => Err(format!(
                "{} is not an option of plunge {sub}; it takes: {}",
                guard::clean(a, 40),
                options.join(" ")
            )),
        }
    }
}

fn usage_of(sub: &str) -> String {
    USAGE
        .lines()
        .filter(|l| {
            l.trim_start()
                .strip_prefix("plunge ")
                .is_some_and(|l| l.split_whitespace().next() == Some(sub))
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn target(args: &mut Args) -> Result<App, String> {
    mcp::may_work()?;
    if let Some(missing) = apps::told_what_is_missing() {
        eprintln!("plunge: {missing}");
    }
    let pid = match (args.value("--pid"), args.value("--app")) {
        (Some(p), _) => p.parse().map_err(|_| "bad --pid")?,
        (None, Some(name)) => apps::find(&name)?,
        _ => return Err("name the app: --app Calculator (or --pid N)".into()),
    };
    App::new(pid)
}

fn options(args: &mut Args) -> Result<Options, String> {
    let mode = match args.value("--mode").as_deref() {
        None | Some("fast") => Mode::Fast,
        Some("classic") => Mode::Classic,
        Some(m) => return Err(format!("unknown mode {m}")),
    };
    let deadline = args
        .value("--deadline")
        .and_then(|v| v.parse().ok())
        .map(Duration::from_secs);
    Ok(Options {
        mode,
        approve_risky: args.flag("--yes"),
        verbose: args.flag("-v"),
        deadline: deadline
            .unwrap_or(Options::default().deadline)
            .min(agent::MAX_DEADLINE),
        ..Options::default()
    })
}

fn report_json(r: &Report) -> serde_json::Value {
    json!({
        "ok": r.ok, "answer": r.answer, "error": r.error,
        "first_token_ms": r.first_token_ms, "first_action_ms": r.first_action_ms, "done_ms": r.done_ms,
        "model_calls": r.model_calls, "actions": r.actions,
        "model_ms": r.model_ms, "exec_ms": r.exec_ms, "observe_ms": r.observe_ms,
        "input_tokens": r.input_tokens, "cached_tokens": r.cached_tokens, "output_tokens": r.output_tokens,
        "extra_requests": r.extra_requests,
        "events": r.events,
    })
}

fn doctor(mut args: Args) -> Result<(), String> {
    if args.flag("--touch-id") {
        if !sys::in_users_terminal() {
            return Err(
                "run plunge doctor --touch-id yourself, in the foreground of your terminal".into(),
            );
        }
        auth::owner("check that Touch ID works with plunge (nothing is unlocked)")
            .map(|c| auth::release(&c))?;
        println!("Touch ID: confirmed");
        return Ok(());
    }
    let shows_all = args.flag("--all");
    let health = Health {
        trusted: ax::trusted(),
        locked: ax::screen_locked(),
        sandboxed: sys::sandboxed(),
        takes_pictures: unsafe { ffi::CGPreflightScreenCaptureAccess() },
        holder: sys::permission_holder(),
        path: sys::permission_holder_path().unwrap_or_default(),
        others: other_versions(),
        missing: apps::told_what_is_missing(),
        packaged: sys::packaged(),
        page: sys::PermissionPage::of_this_mac(),
    };
    health.lines().iter().for_each(|line| println!("{line}"));
    if sys::may_respawn_as_app()
        && let Err(e) = allow(true)
    {
        println!("Plunge.app: {e}");
    }
    match shows_all {
        true => {
            println!(
                "screen recording, only for pictures of apps that show little text: {}",
                permission(health.takes_pictures, &health.holder, SCREEN_PAGE)
            );
            for_the_model_commands()
        }
        false if model::Model::from_env().is_ok() => {
            println!("{ONLY_WITH_ALL}");
            Ok(())
        }
        false => Ok(()),
    }
}

const ONLY_WITH_ALL: &str = "(plunge doctor --all also checks what only plunge run, listen and serve use, and sends the model you set up for them three short requests)";

struct Health {
    trusted: bool,
    locked: bool,
    sandboxed: bool,
    takes_pictures: bool,
    holder: String,
    path: String,
    others: Vec<(PathBuf, String)>,
    missing: Option<String>,
    packaged: bool,
    page: sys::PermissionPage,
}

impl Health {
    fn state(&self) -> String {
        let Health { holder, .. } = self;
        match (self.trusted, self.locked, self.sandboxed) {
            (true, false, _) => format!("ready: plunge can use your apps when {holder} starts it"),
            (true, true, _) => format!("not ready: {}", ax::LOCKED),
            (false, _, true) => "cannot tell: this shell runs in a sandbox (Codex and some agents do that), which hides the permission; let the agent call plunge's observe tool instead".into(),
            (false, _, false) => format!(
                "not ready: {holder} needs one permission. This line opens the page for it ({}):",
                self.page.name
            ),
        }
    }

    fn needs_the_permission(&self) -> bool {
        !self.trusted && !self.sandboxed
    }

    fn how_to_turn_it_on(&self) -> Vec<String> {
        let Health { holder, path, .. } = self;
        let there = match self.page.choice {
            None => {
                format!("Turn on {holder} there. If it is not in the list, add it with + ({path}).")
            }
            Some(choice) => {
                format!("Add {holder} there with + ({path}) and choose {choice}.")
            }
        };
        vec![
            format!("  {}", sys::OPENS_THE_ACCESSIBILITY_PAGE),
            there,
            format!(
                "Then run plunge doctor again. If it still says not ready, quit {holder} and open it again first."
            ),
        ]
    }

    fn next(&self) -> Vec<String> {
        let here = match self.packaged {
            true => "",
            false => " --here",
        };
        vec![
            "next: if Claude Code does not have plunge yet, run this line:".into(),
            format!("  {}{here}", mcp::ADD_TO_CLAUDE_CODE),
            "for other agents see https://github.com/taeskim-42/plunge#others".into(),
        ]
    }

    fn lines(&self) -> Vec<String> {
        let others = self.others.iter().map(|(path, version)| {
            format!(
                "another plunge: {} is {version}. Remove it (a cargo copy: cargo uninstall plunge), take it out of the list on the permission page if it is there, and set up the agent again if it was set up with that path",
                path.display()
            )
        });
        let steps = match (self.needs_the_permission(), self.trusted) {
            (true, _) => self.how_to_turn_it_on(),
            (false, true) => self.next(),
            (false, false) => Vec::new(),
        };
        let version = format!("plunge {}", env!("CARGO_PKG_VERSION"));
        [version, self.state()]
            .into_iter()
            .chain(steps)
            .chain(others)
            .chain(self.missing.clone())
            .collect()
    }
}

fn for_the_model_commands() -> Result<(), String> {
    println!("only for plunge run, listen and serve:");
    if !sys::packaged() {
        println!("Plunge.app: not installed, so every command uses the permission above");
    }
    println!("signature: {}", signing_note());
    match keychain::available() {
        Ok(()) => println!(
            "saved logins: {} (Touch ID enforced by the keychain)",
            keychain::saved().len()
        ),
        Err(e) => println!("saved logins: off ({e})"),
    }
    if keychain::available().is_ok() {
        for name in ["Google Chrome", "Safari"] {
            let Ok(pid) = apps::find(name) else { continue };
            let state = match (
                sys::verified_browser(pid),
                sys::verified_browser(pid).and_then(|b| sys::browser_risk(pid, b)),
            ) {
                (None, _) => "not verified, saved logins off".to_string(),
                (Some(_), Some(risk)) => format!("saved logins off: {risk}"),
                (Some(_), None) => "saved logins can be used".to_string(),
            };
            println!("{name} (pid {pid}): {state}");
        }
    }
    let model = match model::Model::from_env() {
        Ok(m) => m,
        Err(e) => {
            println!("model: not set up ({e})");
            return Ok(());
        }
    };
    println!(
        "model: {} at {} (connect {:.0} ms)",
        model.name,
        model.host(),
        model.warm().as_secs_f64() * 1000.0
    );
    for _ in 0..3 {
        let reply = model.stream("Reply with exactly: done", "ping", |_| true)?;
        println!(
            "first token {:.0} ms, total {:.0} ms, reply {:?}",
            reply.first_token.unwrap_or_default().as_secs_f64() * 1000.0,
            reply.total.as_secs_f64() * 1000.0,
            reply.text.trim()
        );
    }
    Ok(())
}

fn tree(mut args: Args) -> Result<(), String> {
    let repeat: usize = args
        .value("--repeat")
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    let window = args.value("--window");
    if let [name] = args.rest.as_slice()
        && !name.starts_with('-')
    {
        args.rest = vec!["--app".into(), name.clone()];
    }
    sys::end_cleanly_on_signals(None);
    let app = target(&mut args)?;
    if let Some(title) = window.as_deref() {
        app.only_window(title);
    }
    for i in 0..repeat {
        if sys::cancelled() {
            return Err("stopped".into());
        }
        let snap = app.snapshot();
        eprintln!(
            "{:4} ms: {} nodes in {:.1} ms",
            i * 200,
            snap.nodes.len(),
            snap.took.as_secs_f64() * 1000.0
        );
        std::thread::sleep(Duration::from_millis(200));
    }
    let snap = app.first_look();
    if snap.nodes.is_empty() {
        return Err(match ax::screen_locked() {
            true => ax::LOCKED.into(),
            false => format!("nothing readable: {}", app.probe()),
        });
    }
    if let Err(e) = save_marks(app.pid, &snap.marks()) {
        eprintln!("plunge: could not remember this tree for #N: {e}");
    }
    drop(app);
    println!("{}", snap.render());
    eprintln!(
        "{} nodes in {:.1} ms ({} slow reads{})",
        snap.nodes.len(),
        snap.took.as_secs_f64() * 1000.0,
        snap.slow_reads,
        if snap.cut { ", cut" } else { "" }
    );
    Ok(())
}

fn marks_path(pid: i32) -> Result<PathBuf, String> {
    Ok(config_dir()?.join(format!("tree-{pid}.marks")))
}

fn save_marks(pid: i32, marks: &[u64]) -> Result<(), String> {
    sys::forget_ended();
    let text: String = marks.iter().map(|m| format!("{m:x}\n")).collect();
    sys::write_note(&marks_path(pid)?, &text).map_err(|e| e.to_string())
}

fn load_marks(pid: i32) -> Option<Vec<u64>> {
    let (_, text) = sys::read_note(&marks_path(pid).ok()?)?;
    text.lines()
        .map(|l| u64::from_str_radix(l, 16).ok())
        .collect()
}

fn indexes_in(lines: &str) -> Vec<usize> {
    lines
        .lines()
        .filter_map(plan::parse)
        .filter_map(|c| match c.target() {
            Some(Sel::Index(i)) => Some(*i),
            _ => None,
        })
        .collect()
}

fn check_indexes(app: &App, lines: &str, seen: &ax::Snapshot) -> Result<(), String> {
    let used = indexes_in(lines);
    if used.is_empty() {
        return Ok(());
    }
    let saved = load_marks(app.pid).ok_or(
        "run plunge tree for this app first: #N points into the tree it printed (or use a \"label\")",
    )?;
    let changed = ax::stale(&saved, &seen.marks(), &used);
    match changed.first() {
        None => Ok(()),
        Some(i) => Err(format!(
            "nothing was done: the app changed since plunge tree, so #{i} would now be {}; run plunge tree again or use a \"label\"",
            seen.nodes
                .get(*i)
                .map(|n| format!("{} {:?}", n.role, guard::clean(&n.label, 60)))
                .unwrap_or_else(|| "missing".into())
        )),
    }
}

fn only_commands(lines: &str) -> Result<(), String> {
    let given: Vec<&str> = lines.lines().filter(|l| !l.trim().is_empty()).collect();
    let unknown: Vec<String> = given.iter().filter_map(|l| plan::why_not(l)).collect();
    match (given.is_empty(), unknown.is_empty()) {
        (true, _) => Err("nothing to do; give at least one line, for example 'click \"7\"' (plunge act --help lists them)".into()),
        (_, false) => Err(format!(
            "nothing was done; these are not plunge commands: {} (plunge act --help lists them)",
            unknown.join(", ")
        )),
        _ => Ok(()),
    }
}

fn act(mut args: Args) -> Result<(), String> {
    let window = args.value("--window");
    let (mut pid, name) = (args.value("--pid"), args.value("--app"));
    let mut opts = options(&mut args)?;
    let lines = args.rest.join("\n");
    only_commands(&lines)?;
    sys::end_cleanly_on_signals(None);
    let opens = lines.lines().find_map(plan::parse) == Some(plan::Cmd::Open);
    if let (true, None, Some(name)) = (opens, &pid, &name)
        && mcp::may_work().is_ok()
        && apps::find(name).is_err_and(|e| !e.runs)
    {
        let start = Instant::now();
        hud::listen();
        opts.listening = true;
        pid = Some(apps::open_named(name, start + opts.deadline)?.to_string());
        opts.deadline = opts.deadline.saturating_sub(start.elapsed());
    }
    let flags = [("--pid", pid), ("--app", name)];
    let mut args = Args {
        rest: flags
            .into_iter()
            .filter_map(|(flag, value)| value.map(|v| [flag.to_string(), v]))
            .flatten()
            .collect(),
    };
    let app = target(&mut args)?;
    if let Some(title) = window.as_deref() {
        app.only_window(title);
    }
    let seen = app.snapshot();
    check_indexes(&app, &lines, &seen)?;
    let report = agent::run_script(&app, &lines, &seen, None, "", &opts, agent::new_vault());
    println!(
        "{}",
        serde_json::to_string_pretty(&report_json(&report)).unwrap_or_default()
    );
    report
        .ok
        .then_some(())
        .ok_or_else(|| report.error.unwrap_or_default())
}

fn config_dir() -> Result<PathBuf, String> {
    sys::private_dir()
}

fn socket_path() -> Result<PathBuf, String> {
    Ok(config_dir()?.join("plunge.sock"))
}

fn pid_file() -> Result<PathBuf, String> {
    Ok(config_dir()?.join("serve.pid"))
}

fn same_program(path: Option<String>) -> bool {
    let mine = std::env::current_exe()
        .ok()
        .and_then(|p| std::fs::canonicalize(p).ok());
    path.and_then(|p| std::fs::canonicalize(p).ok())
        .is_some_and(|p| Some(p) == mine)
}

fn is_plunge_serve(stream: &UnixStream) -> bool {
    sys::peer(stream).is_some_and(|peer| {
        let serves = sys::process_args(peer.pid).and_then(|a| a.into_iter().nth(1));
        serves.as_deref() == Some("serve") && same_program(peer.path())
    })
}

fn via_server(request: &Value, wait: Duration) -> Option<Result<Value, String>> {
    let stream = UnixStream::connect(socket_path().ok()?).ok()?;
    let other =
        || Err("the plunge socket is held by a different program; the task was not sent".into());
    if !is_plunge_serve(&stream) {
        return Some(other());
    }
    let mut lines = BufReader::new((&stream).take(MAX_REPLY));
    let mut next = |wait: Duration| -> Result<Value, String> {
        stream
            .set_read_timeout(Some(wait))
            .map_err(|e| e.to_string())?;
        let mut line = String::new();
        let read = lines.read_line(&mut line).map_err(|e| match e.kind() {
            std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut => NO_ANSWER.into(),
            _ => e.to_string(),
        })?;
        if read == 0 {
            return Err(HUNG_UP.into());
        }
        serde_json::from_str(&line).map_err(|e| format!("bad reply from plunge serve: {e}"))
    };
    let mut talk = || -> Result<Value, String> {
        let greeting = next(wait)?;
        if !is_plunge_serve(&stream) {
            return other();
        }
        if !may_be_sent(request, &greeting) {
            return Err(WOULD_NOT_ASK.into());
        }
        let mut request = request.clone();
        request["hello"] = greeting["hello"].clone();
        stream
            .set_write_timeout(Some(Duration::from_secs(5)))
            .map_err(|e| e.to_string())?;
        let mut out = &stream;
        writeln!(out, "{request}")
            .and_then(|_| out.flush())
            .map_err(|e| e.to_string())?;
        next(wait)
    };
    Some(talk())
}

fn may_be_sent(request: &Value, greeting: &Value) -> bool {
    request["spoken"] != true || greeting["asks_after_a_voice"] == true
}

fn announced(target: &str, task: &str, spoken: bool) -> String {
    match spoken {
        true => target.to_string(),
        false => format!("{target}: {}", guard::clean(task, 120)),
    }
}

const NO_ANSWER: &str = "plunge serve did not answer in time; it may be busy, stopped or an older version. Stop it and start it again, or use --local";
const WOULD_NOT_ASK: &str = "plunge serve is an older version that does not know which tasks were spoken and could do risky steps of one without asking, so the task was not sent; stop it and start it again, or use --local";
const HUNG_UP: &str = "plunge serve closed the connection without an answer; if it is an older version, stop it and start it again";

struct Caller {
    peer: sys::Peer,
    path: String,
    started_as: String,
    trusted: bool,
}

impl Caller {
    fn still_there(&self, stream: &UnixStream) -> bool {
        sys::peer(stream).is_some_and(|now| now == self.peer)
            && self.peer.path().is_some_and(|p| p == self.path)
    }
}

fn caller(stream: &UnixStream) -> Option<Caller> {
    let peer = sys::peer(stream)?;
    let path = peer.path()?;
    let me = std::process::id() as i32;
    let same = match (sys::responsible_pid(peer.pid), sys::responsible_pid(me)) {
        (Some(a), Some(b)) => a == b,
        _ => false,
    };
    let started_as = sys::process_args(peer.pid).unwrap_or_default().join(" ");
    let who = Caller {
        peer,
        path,
        started_as,
        trusted: same,
    };
    who.still_there(stream).then_some(who)
}

fn read_request(stream: &UnixStream) -> Option<String> {
    let deadline = Instant::now() + Duration::from_secs(2);
    let mut buf = Vec::new();
    let mut chunk = [0u8; 4096];
    while !buf.contains(&b'\n') && (buf.len() as u64) < MAX_REQUEST {
        let left = deadline
            .checked_duration_since(Instant::now())
            .filter(|d| !d.is_zero())?;
        stream.set_read_timeout(Some(left)).ok()?;
        match (&*stream).read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => buf.extend_from_slice(&chunk[..n]),
            Err(_) => return None,
        }
    }
    let end = buf.iter().position(|b| *b == b'\n')?;
    String::from_utf8(buf[..end].to_vec()).ok()
}

fn asked(stream: &UnixStream) -> Option<(Caller, String)> {
    let who = caller(stream)?;
    let hello = sys::no_one_guesses().ok()?;
    writeln!(
        &*stream,
        "{}",
        json!({"hello": hello, "asks_after_a_voice": true})
    )
    .ok()?;
    let line = read_request(stream)?;
    let answers = serde_json::from_str::<Value>(&line).is_ok_and(|req| req["hello"] == hello);
    (answers && who.still_there(stream)).then_some((who, line))
}

struct Server {
    model: Arc<model::Model>,
    apps: HashMap<i32, App>,
    sessions: HashMap<i32, (Hidden, Instant)>,
    denied: HashMap<String, Instant>,
    auto_yes: bool,
}

impl Server {
    fn handle(&mut self, line: &str, who: &Caller, stream: &UnixStream) -> Value {
        let fail = |e: &str| json!({"ok": false, "error": e});
        let Ok(req) = serde_json::from_str::<Value>(line) else {
            return fail("bad request");
        };
        let task = req["task"].as_str().unwrap_or_default().trim().to_string();
        let limit = if who.trusted {
            MAX_TASK_CHARS
        } else {
            MAX_UNTRUSTED_TASK_CHARS
        };
        if task.is_empty() || task.chars().count() > limit {
            return fail(&format!("the task must be 1 to {limit} characters"));
        }
        let pid = req["pid"].as_i64();
        let name = req["app"].as_str().map(str::to_string);
        if pid.is_some() == name.is_some()
            || pid.is_some_and(|p| !(1..=i64::from(i32::MAX)).contains(&p))
        {
            return fail("give either app or a valid pid, not both");
        }
        let pid = match (pid, &name) {
            (Some(p), _) => p as i32,
            (None, Some(name)) => match apps::find(name) {
                Ok(p) => p,
                Err(e) => return fail(&e.why),
            },
            _ => return fail("give either app or a valid pid"),
        };
        let Some(target_path) = sys::app_path(pid) else {
            return fail("no running process with that pid");
        };
        let caller_name = guard::clean(&ax::display_name(&who.path), 60);
        eprintln!(
            "plunge serve: task from pid {} ({}{}): {}",
            who.peer.pid,
            guard::clean(&who.path, 120),
            if who.trusted {
                ", same terminal"
            } else {
                ", OTHER program"
            },
            guard::clean(&task, 160)
        );
        if !who.trusted {
            self.denied.retain(|_, at| at.elapsed() < DENY_PAUSE);
            let quiet = self
                .denied
                .values()
                .any(|at| at.elapsed() < QUIET_AFTER_DENIAL);
            if quiet || self.denied.contains_key(&who.path) {
                return fail(
                    "tasks from other programs were refused a moment ago; try again later",
                );
            }
            let lines = vec![
                "A program that is not your terminal wants plunge to operate an app.".to_string(),
                format!("Program: {}", guard::clean(&who.path, 300)),
                format!(
                    "It says it was started as: {}",
                    guard::clean(&who.started_as, 300)
                ),
                format!(
                    "Target ({}): {}",
                    sys::verified_signer(pid)
                        .map_or("signature not verified".to_string(), |s| format!(
                            "signed by {s}"
                        )),
                    sys::bundle_of(&target_path)
                ),
                format!("Task: {task}"),
            ];
            hud::begin();
            let answer = secret::confirm("other-program", &lines, secret::CONFIRM_WAIT);
            if answer != hud::Answer::Allowed {
                self.denied.insert(who.path.clone(), Instant::now());
                return fail("the user did not allow a task from another program");
            }
            if !who.still_there(stream) {
                return fail("the program that asked changed while the user was asked");
            }
        }
        let fresh = |a: &App| sys::still_at(pid, &a.path);
        if !self.apps.get(&pid).is_some_and(fresh) {
            self.sessions.remove(&pid);
            match App::new(pid) {
                Ok(app) => self.apps.insert(pid, app),
                Err(e) => return fail(&e),
            };
        }
        let Some(app) = self.apps.get(&pid) else {
            return fail("app went away");
        };
        if app.path != target_path {
            return fail("the target app changed while the user was asked");
        }
        let target = guard::clean(&ax::display_name(&app.path), 60);
        let spoken = req["spoken"] == true;
        secret::notify("plunge", &announced(&target, &task, spoken));
        eprintln!("plunge serve: {caller_name} -> {target}");
        let unasked = self.auto_yes && who.trusted && !spoken;
        let opts = Options {
            mode: if req["mode"] == "classic" {
                Mode::Classic
            } else {
                Mode::Fast
            },
            confirm: match unasked {
                true => Confirm::Caller,
                false => Confirm::Person,
            },
            approve_risky: unasked,
            allow_saved_logins: who.trusted && default_model(),
            model_host: self.model.host(),
            deadline: req["deadline"]
                .as_u64()
                .map(Duration::from_secs)
                .unwrap_or(Options::default().deadline)
                .min(agent::MAX_DEADLINE),
            ..Options::default()
        };
        self.sessions
            .retain(|_, (_, at)| at.elapsed() < SESSION_TTL);
        let vault = self
            .sessions
            .entry(pid)
            .or_insert_with(|| (agent::new_vault(), Instant::now()));
        vault.1 = Instant::now();
        let vault = vault.0.clone();
        let seen = app.snapshot();
        let report = agent::run(app, &self.model, &task, seen, Instant::now(), &opts, vault);
        report_json(&report)
    }
}

fn watch_disconnect(
    stream: &UnixStream,
    done: Arc<AtomicBool>,
) -> Option<std::thread::JoinHandle<()>> {
    let watch = stream.try_clone().ok()?;
    watch
        .set_read_timeout(Some(Duration::from_millis(200)))
        .ok()?;
    Some(std::thread::spawn(move || {
        let mut byte = [0u8; 1];
        while !done.load(Ordering::SeqCst) {
            match (&watch).read(&mut byte) {
                Ok(0) => {
                    sys::CANCEL.store(true, Ordering::SeqCst);
                    return;
                }
                Ok(_) => {}
                Err(e)
                    if matches!(
                        e.kind(),
                        std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                    ) => {}
                Err(_) => {
                    sys::CANCEL.store(true, Ordering::SeqCst);
                    return;
                }
            }
        }
    }))
}

fn serve(mut args: Args) -> Result<(), String> {
    let auto_yes = args.flag("--yes");
    mcp::may_work()?;
    let path = socket_path()?;
    if UnixStream::connect(&path).is_ok() {
        return Err(
            "another plunge serve is already running; run plunge stop or close it first".into(),
        );
    }
    let _ = std::fs::remove_file(&path);
    let listener = sys::with_umask(0o177, || UnixListener::bind(&path))
        .map_err(|e| format!("cannot listen on {}: {e}", path.display()))?;
    sys::stop_on_usr1();
    sys::end_cleanly_on_signals(None);
    listener.set_nonblocking(true).map_err(|e| e.to_string())?;
    sys::write_note(&pid_file()?, &std::process::id().to_string())
        .map_err(|e| format!("cannot write the pid file: {e}"))?;
    let model = Arc::new(model::Model::from_env()?);
    eprintln!(
        "plunge serve: {} at {} steers and gets each app's screen as text; warm in {:.0} ms",
        model.name,
        model.host(),
        model.warm_pair().as_secs_f64() * 1000.0
    );
    let keeper = Arc::clone(&model);
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(Duration::from_secs(20));
            keeper.warm_pair();
        }
    });
    eprintln!(
        "plunge serve: listening on {}{}; plunge stop stops a running task, Ctrl-C ends the server",
        path.display(),
        if auto_yes {
            " (--yes: risky steps from this terminal run without asking)"
        } else {
            ""
        }
    );
    let mut server = Server {
        model,
        apps: HashMap::new(),
        sessions: HashMap::new(),
        denied: HashMap::new(),
        auto_yes,
    };
    while !sys::ENDING.load(Ordering::SeqCst) {
        let Some([true]) = sys::with_input([listener.as_raw_fd()], Some(LOOK_UP_EVERY)) else {
            continue;
        };
        let Ok((stream, _)) = listener.accept() else {
            continue;
        };
        if stream.set_nonblocking(false).is_err() {
            continue;
        }
        sys::CANCEL.store(sys::ENDING.load(Ordering::SeqCst), Ordering::SeqCst);
        if stream
            .set_read_timeout(Some(Duration::from_secs(2)))
            .is_err()
            || stream
                .set_write_timeout(Some(Duration::from_secs(5)))
                .is_err()
        {
            continue;
        }
        let Some((who, line)) = asked(&stream) else {
            continue;
        };
        let done = Arc::new(AtomicBool::new(false));
        let watcher = watch_disconnect(&stream, done.clone());
        let started = Instant::now();
        let reply = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            server.handle(&line, &who, &stream)
        }))
        .unwrap_or_else(
            |_| json!({"ok": false, "error": "plunge hit an internal error; the task was stopped"}),
        );
        done.store(true, Ordering::SeqCst);
        if let Some(w) = watcher {
            let _ = w.join();
        }
        eprintln!(
            "plunge serve: task done in {:.0} ms, ok={}",
            started.elapsed().as_secs_f64() * 1000.0,
            reply["ok"]
        );
        let mut out = &stream;
        let _ = writeln!(out, "{reply}");
    }
    let _ = std::fs::remove_file(&path);
    Ok(())
}

fn stop() -> Result<(), String> {
    let (_, text) = sys::read_note(&pid_file()?).ok_or("no plunge serve is running")?;
    let pid: i32 = text
        .trim()
        .parse()
        .map_err(|_| "the pid file is damaged".to_string())?;
    let stream = UnixStream::connect(socket_path()?)
        .map_err(|_| "no plunge serve is running".to_string())?;
    let serving = sys::peer_pid(&stream);
    let ours = is_plunge_serve(&stream);
    drop(stream);
    if serving != Some(pid) || !ours {
        return Err(
            "the running plunge serve does not match its pid file; not sending anything".into(),
        );
    }
    if !sys::send_signal(pid, sys::SIGUSR1) {
        return Err("could not reach plunge serve".into());
    }
    println!("asked plunge serve (pid {pid}) to stop its current task");
    Ok(())
}

fn keychain_owner(what: &str) -> Result<(), String> {
    if !sys::in_users_terminal() {
        return Err("run plunge keychain yourself, in the foreground of your terminal".into());
    }
    keychain::available()?;
    auth::owner(what).map(|context| auth::release(&context))
}

fn keychain_cmd(args: Args) -> Result<(), String> {
    match args.rest.as_slice() {
        [] => {
            keychain_owner("show the sites and accounts of the logins plunge saved")?;
            let saved = keychain::saved();
            if saved.is_empty() {
                println!("plunge has no saved logins");
            }
            saved.iter().for_each(|(host, account)| {
                println!("{}  {}", guard::clean(host, 80), guard::clean(account, 80))
            });
            Ok(())
        }
        [verb, host] if verb == "forget" => {
            keychain_owner(&format!(
                "delete the logins plunge saved for {}",
                guard::show_host(host)
            ))?;
            let gone = keychain::forget(host)?;
            println!(
                "removed {gone} saved login(s) for {}",
                guard::clean(host, 80)
            );
            Ok(())
        }
        [verb, site, account] if verb == "add" => {
            if !sys::runtime_on() {
                return Err("this plunge build runs without the hardened runtime, so it does not save logins".into());
            }
            let given = if site.contains("://") {
                site.to_string()
            } else {
                format!("https://{site}")
            };
            let site = guard::url_site(&given)
                .filter(|s| s.contains('.'))
                .ok_or("give a site like nid.naver.com")?;
            keychain_owner(&format!(
                "save a login {:?} for {} in plunge",
                guard::clean(account, 40),
                guard::show_host(&site)
            ))?;
            let me = std::env::current_exe()
                .map(|p| p.display().to_string())
                .unwrap_or_default();
            let ask = secret::Ask {
                app_path: &me,
                signer: None,
                verified: None,
                risk: None,
                top_site: None,
                page: None,
                field: &format!("password for {account} on {site}"),
                secure_field: true,
                purpose: "save a login for plunge",
            };
            let (value, _) = secret::dialog(&ask)?;
            keychain::save(&site, account, value.text()?)?;
            println!(
                "saved the login for {} on {}",
                guard::clean(account, 80),
                guard::clean(&site, 80)
            );
            Ok(())
        }
        _ => Err("use: plunge keychain [add SITE ACCOUNT | forget SITE]".into()),
    }
}

const SCREEN_PAGE: &str =
    "in System Settings > Privacy & Security > Screen & System Audio Recording";

fn permission(on: bool, holder: &str, page: &str) -> String {
    match on {
        true => format!("on ({holder})"),
        false => {
            format!("off: turn on {holder} {page}")
        }
    }
}

fn ask_again() -> Result<(), String> {
    keychain::available()
        .map_err(|_| "this plunge cannot see an Always that Plunge.app keeps; run this with the plunge inside that app: ~/Applications/Plunge.app/Contents/MacOS/plunge allow --ask-again")?;
    match consent::ask_again()? {
        true => println!(
            "plunge asks again before risky steps, also where it runs already; a yes for one session ends with that session"
        ),
        false => println!("there was no Always to take back"),
    }
    Ok(())
}

fn allow(check: bool) -> Result<(), String> {
    if !sys::packaged() {
        return Err("plunge allow is for Plunge.app; this plunge uses the permissions of the program that starts it (see plunge doctor)".into());
    }
    if sys::may_respawn_as_app() {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let mut argv = vec![exe.to_string_lossy().to_string(), "allow".into()];
        if check {
            argv.push("--check".into());
        }
        let child = sys::spawn_as_app(&argv, None)?;
        return match sys::wait_child(child) {
            0 => Ok(()),
            code => Err(format!("plunge allow ended with code {code}")),
        };
    }
    if sys::open_to_others() {
        return Err(sys::OPEN_TO_OTHERS.into());
    }
    let accessibility = ax::trusted() || (!check && ax::ask_for_trust());
    let screen = unsafe {
        ffi::CGPreflightScreenCaptureAccess() || (!check && ffi::CGRequestScreenCaptureAccess())
    };
    let holder = sys::permission_holder();
    println!(
        "Plunge.app ({})",
        sys::bundle_of(
            &std::env::current_exe()
                .map_err(|e| e.to_string())?
                .to_string_lossy()
        )
    );
    println!(
        "accessibility: {}",
        permission(
            accessibility,
            &holder,
            &sys::PermissionPage::of_this_mac().told_to_an_agent()
        )
    );
    println!(
        "screen recording: {}",
        permission(screen, &holder, SCREEN_PAGE)
    );
    Ok(())
}

const USUAL_PLACES: [&str; 5] = [
    ".cargo/bin",
    ".local/bin",
    "Applications/Plunge.app/Contents/MacOS",
    "/opt/homebrew/bin",
    "/usr/local/bin",
];

fn other_versions() -> Vec<(PathBuf, String)> {
    if sys::own_app() {
        return Vec::new();
    }
    let home = std::env::var("HOME").map(PathBuf::from).unwrap_or_default();
    let listed = std::env::var_os("PATH").unwrap_or_default();
    let dirs = std::env::split_paths(&listed).chain(USUAL_PLACES.map(|d| home.join(d)));
    let mine = std::env::current_exe().ok();
    let mut seen: Vec<PathBuf> = mine
        .and_then(|p| std::fs::canonicalize(p).ok())
        .into_iter()
        .collect();
    let mut found = Vec::new();
    for file in dirs.filter_map(|d| std::fs::canonicalize(d.join("plunge")).ok()) {
        if !file.is_file() || seen.contains(&file) {
            continue;
        }
        let program = file.to_string_lossy();
        let said = sys::run_with_its_own_permissions(&program, &["--version"], VERSION_WAIT);
        let version = said.and_then(|(_, out)| {
            let text = String::from_utf8_lossy(&out);
            let version = text.trim().strip_prefix("plunge ")?;
            (version != env!("CARGO_PKG_VERSION")).then(|| guard::clean(version, 20))
        });
        found.extend(version.map(|v| (file.clone(), v)));
        seen.push(file);
    }
    found
}

fn signing_note() -> String {
    match sys::runtime_on() {
        true => "hardened runtime on".into(),
        false => "hardened runtime OFF: saved logins are switched off in this build".into(),
    }
}

fn default_model() -> bool {
    std::env::var_os("PLUNGE_BASE_URL").is_none()
}

const NO_YES_BY_VOICE: &str = "plunge listen does not take --yes: risky steps of a spoken task always ask on screen or in the terminal";

fn listen(mut args: Args) -> Result<(), String> {
    if args.flag("--yes") {
        return Err(NO_YES_BY_VOICE.into());
    }
    let locale = args.value("--locale");
    if args.flag("--download") {
        let language = voice::download(locale.as_deref())?;
        println!("macOS now understands {language} on this Mac");
        return Ok(());
    }
    let file = args.value("--file");
    let task = move || {
        let heard = match file.as_deref() {
            Some(path) => voice::in_a_file(path, locale.as_deref())?,
            None => voice::while_the_key_is_down(locale.as_deref())?,
        };
        eprintln!("plunge: heard {:?}", guard::clean(&heard, 200));
        args.rest.push(heard);
        run_task(args, true)
    };
    main_thread::work_beside(task, finish)
}

fn rule_set_here(is_set: impl Fn(&str) -> bool) -> Option<&'static str> {
    ["PLUNGE_NOT_IN", "PLUNGE_NEVER", "PLUNGE_FRONT"]
        .into_iter()
        .find(|name| is_set(name))
}

fn run(args: Args) -> Result<(), String> {
    run_task(args, false)
}

fn run_task(mut args: Args, spoken: bool) -> Result<(), String> {
    let local = args.flag("--local");
    let pid = args.value("--pid");
    let name = args.value("--app");
    let mode = args.value("--mode");
    let deadline = args.value("--deadline");
    let yes = args.flag("--yes");
    let verbose = args.flag("-v");
    let task = args.rest.join(" ");
    if task.trim().is_empty() {
        return Err("give a task".into());
    }
    let secs = deadline.as_deref().and_then(|d| d.parse::<u64>().ok());
    let own_rule = rule_set_here(|name| std::env::var_os(name).is_some());
    if let Some(name) = own_rule.filter(|_| !local) {
        eprintln!(
            "plunge: {name} is set here, and plunge serve would not know it, so this task does not go through plunge serve"
        );
    }
    if !local && own_rule.is_none() {
        if yes {
            eprintln!(
                "plunge: --yes is ignored when plunge serve runs the task; start it with plunge serve --yes instead"
            );
        }
        let request = json!({
            "pid": pid.as_deref().and_then(|p| p.parse::<i64>().ok()), "app": name, "task": task,
            "mode": mode, "deadline": secs, "spoken": spoken,
        });
        let wait = Duration::from_secs(secs.unwrap_or(120).min(600) + 60);
        if let Some(reply) = via_server(&request, wait) {
            let reply = reply?;
            println!(
                "{}",
                serde_json::to_string_pretty(&reply).unwrap_or_default()
            );
            return if reply["ok"] == true {
                Ok(())
            } else {
                let lines = reply["error"].as_str().unwrap_or("failed").lines();
                let lines: Vec<String> = lines.map(|l| guard::clean(l, 2_000)).collect();
                Err(lines.join("\n"))
            };
        }
    }
    let mut rebuilt = Vec::new();
    for (flag, value) in [
        ("--pid", pid),
        ("--app", name),
        ("--mode", mode),
        ("--deadline", deadline),
    ] {
        if let Some(v) = value {
            rebuilt.extend([flag.to_string(), v]);
        }
    }
    rebuilt.extend(yes.then(|| "--yes".to_string()));
    rebuilt.extend(verbose.then(|| "-v".to_string()));
    let mut args = Args { rest: rebuilt };
    sys::end_cleanly_on_signals(None);
    let app = target(&mut args)?;
    let model = model::Model::from_env()?;
    eprintln!(
        "plunge: {} at {} steers and gets the app's screen as text",
        model.name,
        model.host()
    );
    let opts = Options {
        allow_saved_logins: default_model(),
        model_host: model.host(),
        ..options(&mut args)?
    };
    model.warm();
    let seen = app.snapshot();
    let report = agent::run(
        &app,
        &model,
        &task,
        seen,
        Instant::now(),
        &opts,
        agent::new_vault(),
    );
    println!(
        "{}",
        serde_json::to_string_pretty(&report_json(&report)).unwrap_or_default()
    );
    report
        .ok
        .then_some(())
        .ok_or_else(|| report.error.unwrap_or_default())
}

fn speed(mut args: Args) -> Result<(), String> {
    let app = target(&mut args)?;
    let sel = args.value("--sel").ok_or("give --sel")?;
    let n: usize = args
        .value("--n")
        .and_then(|v| v.parse().ok())
        .unwrap_or(200);
    let sel = plan::parse(&format!("click {sel}")).and_then(|c| match c {
        plan::Cmd::Click(s) => Some(s),
        _ => None,
    });
    let sel = sel.ok_or("bad selector")?;
    let probe = app
        .snapshot()
        .find(&sel, Want::Press)
        .cloned()
        .ok_or("selector matched nothing")?;
    if !app.nothing_to_lose() || app.dialog_open() || !ax::pressable(&probe.role) {
        return Err("speed presses one button again and again without asking, so it works only on the buttons of Apple's Calculator".into());
    }
    let snaps: Vec<f64> = (0..20)
        .map(|_| app.snapshot().took.as_secs_f64() * 1000.0)
        .collect();
    let node = app
        .snapshot()
        .find(&sel, Want::Press)
        .cloned()
        .ok_or("selector matched nothing")?;
    let start = Instant::now();
    for _ in 0..n {
        app.perform(&node.el, "AXPress")?;
    }
    let took = start.elapsed().as_secs_f64();
    let cold_start = Instant::now();
    for _ in 0..n.min(50) {
        let node = app
            .snapshot()
            .find(&sel, Want::Press)
            .cloned()
            .ok_or("lost the element")?;
        app.perform(&node.el, "AXPress")?;
    }
    let cold = cold_start.elapsed().as_secs_f64() / n.min(50) as f64;
    println!(
        "{}",
        serde_json::to_string_pretty(&json!({
            "snapshot_ms_p50": pct(&snaps, 50.0), "snapshot_ms_p95": pct(&snaps, 95.0),
            "press_ms_mean": took * 1000.0 / n as f64, "presses_per_minute": n as f64 / took * 60.0,
            "find_and_press_ms_mean": cold * 1000.0, "find_and_press_per_minute": 60.0 / cold,
        }))
        .unwrap_or_default()
    );
    Ok(())
}

fn pct(xs: &[f64], p: f64) -> Option<f64> {
    let mut v: Vec<f64> = xs.iter().copied().filter(|x| x.is_finite()).collect();
    if v.is_empty() {
        return None;
    }
    v.sort_by(|a, b| a.total_cmp(b));
    let rank = (p / 100.0 * (v.len() - 1) as f64).round() as usize;
    Some((v[rank] * 10.0).round() / 10.0)
}

fn watch_goal(
    pid: i32,
    ident: &'static str,
    text: &'static str,
    t0: Instant,
    stop: std::sync::Arc<std::sync::atomic::AtomicBool>,
) -> std::thread::JoinHandle<Option<f64>> {
    std::thread::spawn(move || {
        let app = App::new(pid).ok()?;
        let sel = Sel::Ident(ident.into());
        while !stop.load(std::sync::atomic::Ordering::Relaxed) {
            let hit = app
                .snapshot()
                .find(&sel, Want::Any)
                .is_some_and(|n| n.label == text || n.value == text);
            if hit {
                return Some(t0.elapsed().as_secs_f64() * 1000.0);
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        None
    })
}

fn bench(mut args: Args) -> Result<(), String> {
    mcp::may_work()?;
    if sys::only_a_person_counts() {
        return Err("bench starts a program that you name, and it would get the permission that plunge holds itself here; run it from a terminal that has the permission".into());
    }
    let fixture = args
        .value("--fixture")
        .ok_or("give --fixture PATH: the executable of a test app to time (for example Freefall's FixtureApp)")?;
    let runs: usize = args
        .value("--runs")
        .and_then(|v| v.parse().ok())
        .unwrap_or(5);
    let modes: Vec<Mode> = args
        .value("--modes")
        .unwrap_or("fast,classic".into())
        .split(',')
        .map(|m| match m {
            "fast" => Ok(Mode::Fast),
            "classic" => Ok(Mode::Classic),
            other => Err(format!("unknown mode {other}")),
        })
        .collect::<Result<_, _>>()?;
    let out = args.value("--out");
    let verbose = args.flag("-v");
    let task = "Search for Jev, J E V. Then open the second result.";
    let model = model::Model::from_env()?;
    let mut rows = Vec::new();
    for run_no in 0..runs {
        for &mode in &modes {
            let mut child = Command::new(&fixture)
                .env_remove("PLUNGE_API_KEY")
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .map_err(|e| format!("could not start {fixture}: {e}"))?;
            let pid = child.id() as i32;
            let ready = Instant::now();
            while !vision::owners(false).contains(&pid) && ready.elapsed() < Duration::from_secs(15)
            {
                std::thread::sleep(Duration::from_millis(50));
            }
            std::thread::sleep(Duration::from_millis(300));
            let app = match App::new(pid) {
                Ok(app) => app,
                Err(e) => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(e);
                }
            };
            while app
                .snapshot()
                .find(&Sel::Ident("search-field".into()), Want::Any)
                .is_none()
                && ready.elapsed() < Duration::from_secs(15)
            {
                std::thread::sleep(Duration::from_millis(50));
            }
            if ax::screen_locked() {
                let _ = child.kill();
                let _ = child.wait();
                return Err(ax::LOCKED.into());
            }
            if ready.elapsed() >= Duration::from_secs(15) {
                eprintln!(
                    "run {} {:7}  FixtureApp not readable: {}",
                    run_no + 1,
                    mode.name(),
                    app.probe()
                );
                let _ = child.kill();
                let _ = child.wait();
                rows.push(json!({"mode": mode.name(), "run": run_no + 1, "goal_ms": null, "error": "fixture not readable"}));
                continue;
            }
            model.warm();
            let seen = app.snapshot();
            let opts = Options {
                mode,
                approve_risky: false,
                verbose,
                ..Options::default()
            };
            let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
            let t0 = Instant::now();
            let watcher = watch_goal(pid, "opened-label", "Opened Jev result 2", t0, stop.clone());
            let report = agent::run(&app, &model, task, seen, t0, &opts, agent::new_vault());
            std::thread::sleep(Duration::from_millis(300));
            stop.store(true, std::sync::atomic::Ordering::Relaxed);
            let goal_ms = watcher.join().ok().flatten();
            let _ = child.kill();
            let _ = child.wait();
            eprintln!(
                "run {} {:7}  goal {:>7}  first action {:>7}  calls {}  {}",
                run_no + 1,
                mode.name(),
                goal_ms
                    .map(|g| format!("{g:.0} ms"))
                    .unwrap_or("MISSED".into()),
                report
                    .first_action_ms
                    .map(|g| format!("{g:.0} ms"))
                    .unwrap_or("-".into()),
                report.model_calls,
                report.error.clone().unwrap_or_default()
            );
            let mut row = report_json(&report);
            row["mode"] = json!(mode.name());
            row["run"] = json!(run_no + 1);
            row["goal_ms"] = json!(goal_ms);
            rows.push(row);
            std::thread::sleep(Duration::from_millis(500));
        }
    }
    let summary: Vec<serde_json::Value> = modes
        .iter()
        .map(|m| {
            let mine: Vec<&serde_json::Value> = rows.iter().filter(|r| r["mode"] == m.name()).collect();
            let col = |k: &str| mine.iter().filter_map(|r| r[k].as_f64()).collect::<Vec<f64>>();
            let mean = |k: &str| {
                let v = col(k);
                (!v.is_empty()).then(|| v.iter().sum::<f64>() / v.len() as f64)
            };
            json!({
                "mode": m.name(),
                "success": format!("{}/{}", mine.iter().filter(|r| !r["goal_ms"].is_null()).count(), mine.len()),
                "goal_ms_p50": pct(&col("goal_ms"), 50.0), "goal_ms_p95": pct(&col("goal_ms"), 95.0),
                "first_action_ms_p50": pct(&col("first_action_ms"), 50.0), "first_action_ms_p95": pct(&col("first_action_ms"), 95.0),
                "first_token_ms_p50": pct(&col("first_token_ms"), 50.0),
                "done_ms_p50": pct(&col("done_ms"), 50.0),
                "model_calls_mean": mean("model_calls"), "model_ms_mean": mean("model_ms"),
                "exec_ms_mean": mean("exec_ms"), "observe_ms_mean": mean("observe_ms"),
                "input_tokens_mean": mean("input_tokens"), "cached_tokens_mean": mean("cached_tokens"), "output_tokens_mean": mean("output_tokens"),
            })
        })
        .collect();
    let result =
        json!({"model": model.name, "task": task, "runs": runs, "summary": summary, "rows": rows});
    if let Some(path) = out {
        std::fs::write(
            &path,
            serde_json::to_string_pretty(&result).unwrap_or_default(),
        )
        .map_err(|e| e.to_string())?;
    }
    println!(
        "{}",
        serde_json::to_string_pretty(&json!({"model": model.name, "summary": summary}))
            .unwrap_or_default()
    );
    Ok(())
}

fn main() {
    sys::nobody_waits_for_a_crash();
    let mut argv: Vec<String> = std::env::args().skip(1).collect();
    if argv.is_empty() {
        println!("{USAGE}");
        return;
    }
    let sub = argv.remove(0);
    let args = Args { rest: argv };
    let asks_for_help = args.rest.iter().any(|a| a == "--help" || a == "-h");
    let usage = usage_of(&sub);
    if asks_for_help && !usage.is_empty() {
        println!("{usage}");
        if sub == "act" {
            println!("\n{}", mcp::ACT_LINES);
        }
        return;
    }
    if matches!(sub.as_str(), "doctor" | "tree" | "keychain") {
        sys::end_quietly_when_the_reader_leaves();
    }
    if !usage.is_empty()
        && let Err(e) = args.known(&sub)
    {
        eprintln!("plunge: {e}");
        std::process::exit(1);
    }
    let result = match sub.as_str() {
        "doctor" => doctor(args),
        "tree" => tree(args),
        "act" => main_thread::work_beside(move || act(args), finish),
        "run" => main_thread::work_beside(move || run(args), finish),
        "serve" => main_thread::work_beside(move || serve(args), finish),
        "stop" => stop(),
        "keychain" => keychain_cmd(args),
        "listen" => listen(args),
        "allow" => {
            let mut args = args;
            match args.flag("--ask-again") {
                true => ask_again(),
                false => allow(args.flag("--check")),
            }
        }
        "hud" => hud::serve(),
        "mcp" => {
            let mut args = args;
            let here = args.flag("--here");
            main_thread::work_beside(move || mcp::serve(here), finish)
        }
        "speed" => speed(args),
        "bench" => bench(args),
        "--version" | "-V" | "version" => {
            println!("plunge {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        "--help" | "-h" | "help" => {
            println!("{USAGE}");
            Ok(())
        }
        other => Err(format!(
            "there is no command {:?}; plunge help lists them",
            guard::clean(other, 40)
        )),
    };
    finish(result)
}

fn finish(result: Result<(), String>) -> ! {
    human::let_input_arrive();
    sight::put_all_back();
    std::process::exit(match result {
        Ok(()) => 0,
        Err(e) => {
            let _ = writeln!(std::io::stderr(), "plunge: {e}");
            1
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn health(trusted: bool) -> Health {
        Health {
            trusted,
            locked: false,
            sandboxed: false,
            takes_pictures: false,
            holder: "Terminal".into(),
            path: "/System/Applications/Utilities/Terminal.app".into(),
            others: Vec::new(),
            missing: None,
            packaged: false,
            page: sys::PermissionPage::in_macos(Some((26, 7))),
        }
    }

    #[test]
    fn a_rule_of_the_person_is_not_lost_on_the_way_to_plunge_serve() {
        assert_eq!(rule_set_here(|_| false), None);
        assert_eq!(rule_set_here(|n| n == "PLUNGE_NEVER"), Some("PLUNGE_NEVER"));
        assert_eq!(rule_set_here(|_| true), Some("PLUNGE_NOT_IN"));
    }

    #[test]
    fn a_newcomer_reads_one_state_and_what_to_do_next() {
        let only_for_some = [
            "model",
            "signature",
            "login",
            "Touch ID",
            "OFF",
            "recording",
        ];
        for (trusted, says) in [
            (false, "not ready: Terminal needs one permission"),
            (true, "ready: "),
        ] {
            let lines = health(trusted).lines();
            assert!(lines.len() <= 5, "{lines:?}");
            assert!(lines[1].starts_with(says), "{}", lines[1]);
            for line in &lines {
                assert!(line.chars().count() <= 130, "too long to take in: {line}");
            }
            for word in only_for_some {
                assert!(!lines.iter().any(|l| l.contains(word)), "{word}: {lines:?}");
            }
        }
        let shown = |trusted, starts: &str| {
            let lines = health(trusted).lines();
            lines.into_iter().any(|l| l.trim().starts_with(starts))
        };
        assert!(shown(false, "open ") && !shown(false, "claude "));
        assert!(shown(true, "claude ") && !shown(true, "open "));
    }

    #[test]
    fn a_command_to_copy_stands_alone_on_its_line() {
        let commands = [
            sys::OPENS_THE_ACCESSIBILITY_PAGE.to_string(),
            format!("{} --here", mcp::ADD_TO_CLAUDE_CODE),
        ];
        for trusted in [false, true] {
            for line in health(trusted).lines() {
                let has_one = ["x-apple.systempreferences", "claude mcp add"];
                if has_one.iter().any(|c| line.contains(c)) {
                    assert!(commands.iter().any(|c| c == line.trim()), "{line}");
                }
            }
        }
    }

    #[test]
    fn the_page_is_called_as_this_macos_calls_it() {
        let told = |version| {
            let page = sys::PermissionPage::in_macos(version);
            let lines = Health {
                page,
                ..health(false)
            }
            .lines();
            lines.join("\n")
        };
        assert!(told(None).contains("(Accessibility)"));
        assert!(told(Some((27, 2))).contains("(Device Control and Data Access)"));
        let newest = told(Some((27, 3)));
        assert!(newest.contains("(System & App Protection Override)"));
        assert!(newest.contains("with +") && newest.contains("Override System Protections."));
        assert!(!told(Some((26, 7))).contains("Override"));
    }

    fn settings_in(text: &str) -> Vec<String> {
        text.split(|c: char| !(c.is_ascii_uppercase() || c == '_'))
            .filter(|w| w.starts_with("PLUNGE_") && w.len() > "PLUNGE_".len())
            .map(str::to_string)
            .collect()
    }

    #[test]
    fn every_line_of_the_list_of_screen_tests_names_a_test() {
        let tests = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
        let list = std::fs::read_to_string(tests.join("screen/list.txt")).unwrap();
        for line in list.lines().filter(|l| !l.starts_with("units")) {
            let (file, name) = line.split_once(' ').unwrap();
            let source = std::fs::read_to_string(tests.join(format!("{file}.rs"))).unwrap();
            assert!(source.contains(&format!("fn {name}()")), "{line}");
        }
    }

    #[test]
    fn every_readme_calls_the_buttons_as_the_question_does() {
        let here = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        for (language, names) in say::names_of_the_buttons() {
            let file = match language {
                "en" => "README.md".to_string(),
                "zh" => "docs/i18n/README.zh-CN.md".to_string(),
                "pt" => "docs/i18n/README.pt-BR.md".to_string(),
                "zh-Hant" => continue,
                other => format!("docs/i18n/README.{other}.md"),
            };
            let text = std::fs::read_to_string(here.join(&file)).unwrap();
            for name in names {
                assert!(text.contains(&format!("**{name}")), "{name}: {file}");
            }
        }
    }

    fn commands_and_links(text: &str) -> (Vec<&str>, Vec<&str>) {
        let shells = text.split("\n```sh\n").skip(1);
        let commands = shells.filter_map(|s| s.split("\n```").next()).collect();
        let after = text.split("](#").skip(1);
        let mut links: Vec<&str> = after.filter_map(|l| l.split(')').next()).collect();
        links.sort_unstable();
        (commands, links)
    }

    #[test]
    fn every_translation_has_the_commands_and_links_of_the_readme() {
        let here = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let english = std::fs::read_to_string(here.join("README.md")).unwrap();
        let wanted = commands_and_links(&english);
        assert!(wanted.0.len() > 5 && wanted.1.len() > 5);
        for place in &wanted.1 {
            assert!(english.contains(&format!("id=\"{place}\"")), "#{place}");
        }
        for file in std::fs::read_dir(here.join("docs/i18n")).unwrap().flatten() {
            let text = std::fs::read_to_string(file.path()).unwrap();
            let name = file.path();
            let (commands, links) = commands_and_links(&text);
            assert_eq!(commands, wanted.0, "{}", name.display());
            assert_eq!(links, wanted.1, "{}", name.display());
            let lines = (text.lines().count(), english.lines().count());
            assert_eq!(lines.0, lines.1, "{}", name.display());
        }
    }

    #[test]
    fn every_readme_gives_the_same_command_as_the_program() {
        let here = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let translated = std::fs::read_dir(here.join("docs/i18n")).unwrap().flatten();
        let all = translated.map(|f| f.path()).chain([here.join("README.md")]);
        let command = format!("{} --here", mcp::ADD_TO_CLAUDE_CODE);
        let sources = std::fs::read_dir(here.join("src")).unwrap().flatten();
        let rust = sources.filter_map(|f| std::fs::read_to_string(f.path()).ok());
        let program: String = rust.collect();
        let mut read = 0;
        for file in all.filter(|f| f.extension().is_some_and(|e| e == "md")) {
            let text = std::fs::read_to_string(&file).unwrap();
            assert!(text.contains(&command), "{}", file.display());
            assert!(text.contains("plunge doctor --all"), "{}", file.display());
            let tag = format!("--tag v{} plunge", env!("CARGO_PKG_VERSION"));
            for line in text.lines().filter(|l| l.contains("cargo install")) {
                let is_right = !line.contains("--tag") || line.contains(&tag);
                assert!(is_right, "{line}: {}", file.display());
            }
            for setting in settings_in(&text) {
                assert!(program.contains(&setting), "{setting}: {}", file.display());
            }
            read += 1;
        }
        assert_eq!(read, 9);
    }

    fn args(given: &[&str]) -> Args {
        Args {
            rest: given.iter().map(|a| a.to_string()).collect(),
        }
    }

    #[test]
    fn a_task_counts_only_from_the_program_that_answers_the_greeting() {
        let said = |reply: fn(&str) -> String| {
            let (server, client) = UnixStream::pair().unwrap();
            let talk = std::thread::spawn(move || {
                let early = reply("");
                if !early.is_empty() {
                    writeln!(&client, "{early}").unwrap();
                }
                let mut line = String::new();
                BufReader::new(&client).read_line(&mut line).unwrap();
                let hello = serde_json::from_str::<Value>(&line).unwrap()["hello"].clone();
                if early.is_empty() {
                    writeln!(&client, "{}", reply(hello.as_str().unwrap())).unwrap();
                }
                client
            });
            let got = asked(&server);
            drop(talk.join().unwrap());
            got.map(|(who, line)| (who.peer.pid, line))
        };
        let answered = said(|hello| match hello {
            "" => String::new(),
            _ => json!({"hello": hello, "task": "scroll"}).to_string(),
        });
        let (pid, line) = answered.unwrap();
        assert_eq!(pid, std::process::id() as i32);
        assert!(line.contains("scroll"));
        assert!(said(|_| json!({"task": "scroll"}).to_string()).is_none());
        let wrong = said(|hello| match hello {
            "" => String::new(),
            _ => json!({"hello": "0000000000000000", "task": "scroll"}).to_string(),
        });
        assert!(wrong.is_none());
    }

    #[test]
    fn a_spoken_task_goes_only_to_a_server_that_will_ask_and_leaves_no_words_behind() {
        let (old, new) = (json!({"hello": "1"}), json!({"asks_after_a_voice": true}));
        let (typed, spoken) = (json!({"task": "x"}), json!({"task": "x", "spoken": true}));
        assert!(may_be_sent(&typed, &old) && may_be_sent(&spoken, &new));
        assert!(!may_be_sent(&spoken, &old));
        assert_eq!(announced("Mail", "send it", false), "Mail: send it");
        assert_eq!(announced("Mail", "my code is 4812", true), "Mail");
    }

    #[test]
    fn a_misspelled_option_is_refused() {
        let e = args(&["--app", "Calculator", "--windw", "x"])
            .known("tree")
            .unwrap_err();
        assert!(e.contains("--windw") && e.contains("--window"), "{e}");
        assert!(
            args(&["--app", "X", "--yes", "click \"1\""])
                .known("act")
                .is_ok()
        );
        assert!(
            args(&["--app", "X", "type #1 \"--windw\""])
                .known("act")
                .is_ok()
        );
        assert!(args(&["--here"]).known("mcp").is_ok());
        assert!(
            args(&["--pid", "9", "--deadline", "5"])
                .known("act")
                .is_ok()
        );
        assert!(
            args(&["--pid", "9", "--mode", "fast"])
                .known("listen")
                .is_ok()
        );
        assert!(args(&["add", "a.example", "kim"]).known("keychain").is_ok());
        assert!(args(&["--app", "X", "2 -- 1"]).known("run").is_ok());
    }

    #[test]
    fn a_misspelled_command_line_does_nothing() {
        assert!(only_commands("click \"1\"\nwait 200").is_ok());
        for lines in ["", "  \n", "click \"1\"\nexpct \"gone\"\nclick \"3\""] {
            assert!(only_commands(lines).is_err(), "{lines:?}");
        }
    }

    #[test]
    fn every_command_has_its_own_help() {
        for sub in ["doctor", "tree", "act", "mcp", "run", "keychain"] {
            assert!(usage_of(sub).contains(sub), "{sub}");
        }
        assert_eq!(usage_of("nope"), "");
        assert!(mcp::ACT_HELP.contains(mcp::ACT_LINES));
    }

    #[test]
    fn numbers_used_by_a_script_are_found() {
        let lines = "click #3\ntype #7 \"x\"\nclick \"저장\"\npress cmd+v\nwait #3";
        assert_eq!(indexes_in(lines), vec![3, 7, 3]);
        assert!(indexes_in("click \"저장\"\nwrite \"#4\"").is_empty());
    }
}
