mod agent;
mod auth;
mod ax;
mod cf;
mod ffi;
mod guard;
mod hud;
mod human;
mod instant;
mod keychain;
mod keys;
mod layout;
mod mcp;
mod model;
mod plan;
mod risky;
mod secret;
mod sys;
mod vision;
mod voice;

use agent::{Confirm, Hidden, Mode, Options, Report};
use ax::{App, Sel, Want};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

const MAX_REQUEST: u64 = 64 * 1024;
const MAX_REPLY: u64 = 8 * 1024 * 1024;
const MAX_TASK_CHARS: usize = 4000;
const MAX_UNTRUSTED_TASK_CHARS: usize = 200;
const DENY_PAUSE: Duration = Duration::from_secs(5 * 60);
const QUIET_AFTER_DENIAL: Duration = Duration::from_secs(60);
const SESSION_TTL: Duration = Duration::from_secs(30 * 60);

const USAGE: &str = "plunge: fast computer use for macOS apps through accessibility

  plunge doctor [--touch-id]   show which permissions are on, and what is still missing
  plunge --version
  plunge tree  --app NAME | --pid N [--window TITLE] [--repeat N]
  plunge act   --app NAME [--window TITLE] [--yes] 'click @search-button' ['type @f \"x\"' ...]
  plunge serve [--yes]         keep a warm session; run then goes through it
  plunge stop                  stop the task plunge serve is running
  plunge allow [--check]       ask macOS to let Plunge.app use Accessibility and Screen Recording (--check: only show, never ask)
  plunge mcp [--here]          observe and act tools for Claude Code and other MCP clients, over stdio
  plunge keychain [add SITE ACCOUNT | forget SITE]   logins plunge saved in your Keychain
  plunge listen --app NAME [--locale en-US] [--file AUDIO] [run options]   say the task instead of typing it, in the Mac's language or the one named
  plunge run   --app NAME [--mode fast|classic] [--yes] [--deadline SECS] [--local] [-v] \"task\"
  plunge speed --app NAME --sel @search-button [--n 200]
  plunge bench --fixture PATH [--runs N] [--modes fast,classic] [--out FILE] [-v]

Model (only for run, listen, bench): PLUNGE_BASE_URL (or ~/.config/plunge/base_url), PLUNGE_MODEL (or ~/.config/plunge/model), PLUNGE_EFFORT, key in PLUNGE_API_KEY or ~/.config/plunge/api_key. PLUNGE_HEDGE_MS=800 sends a request again when no answer has started by then and takes the first reply; both are billed";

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
}

fn regex_escape(s: &str) -> String {
    s.chars()
        .flat_map(|c| {
            if "\\.^$|?*+()[]{}".contains(c) {
                vec!['\\', c]
            } else {
                vec![c]
            }
        })
        .collect()
}

fn pid_of(name: &str) -> Result<i32, String> {
    let out = Command::new("/usr/bin/pgrep")
        .args(["-U", &sys::uid().to_string(), "-x", &regex_escape(name)])
        .env_remove("PLUNGE_API_KEY")
        .output()
        .map_err(|e| e.to_string())?;
    let pids: Vec<i32> = String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|l| l.trim().parse().ok())
        .collect();
    let shown: Vec<i32> = match pids.len() {
        0 | 1 => pids.clone(),
        _ => pids
            .iter()
            .copied()
            .filter(|p| vision::shows_window(*p))
            .collect(),
    };
    match (pids.as_slice(), shown.as_slice()) {
        ([], _) => Err(format!("no running app named {}", guard::clean(name, 60))),
        ([one], _) | (_, [one]) => Ok(*one),
        (many, _) => Err(format!(
            "{} processes are named {}: {many:?}; use --pid",
            many.len(),
            guard::clean(name, 60)
        )),
    }
}

fn target(args: &mut Args) -> Result<App, String> {
    if !ax::trusted() {
        return Err("this terminal has no Accessibility permission (System Settings > Privacy & Security > Accessibility)".into());
    }
    let pid = match (args.value("--pid"), args.value("--app")) {
        (Some(p), _) => p.parse().map_err(|_| "bad --pid")?,
        (None, Some(name)) => pid_of(&name)?,
        _ => return Err("give --app NAME or --pid N".into()),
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
    println!("plunge {}", env!("CARGO_PKG_VERSION"));
    println!(
        "accessibility for tree, act and mcp --here: {}",
        permission(ax::trusted(), &sys::permission_holder(), "Accessibility")
    );
    println!(
        "screen recording for the same (optional): {}",
        permission(
            unsafe { ffi::CGPreflightScreenCaptureAccess() },
            &sys::permission_holder(),
            "Screen & System Audio Recording"
        )
    );
    match (sys::packaged(), sys::may_respawn_as_app()) {
        (true, true) => {
            if let Err(e) = allow(true) {
                println!("Plunge.app: {e}");
            }
        }
        (false, _) => {
            println!("Plunge.app: not installed, so every command uses the permissions above")
        }
        _ => {}
    }
    println!(
        "screen: {}",
        if ax::screen_locked() {
            "LOCKED"
        } else {
            "unlocked"
        }
    );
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
            let Ok(pid) = pid_of(name) else { continue };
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
            println!("model: not set up; only plunge run, listen and bench need one ({e})");
            return Ok(());
        }
    };
    println!(
        "model: {} (connect {:.0} ms)",
        model.name,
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
    let app = target(&mut args)?;
    if let Some(title) = window.as_deref() {
        app.only_window(title);
    }
    for i in 0..repeat {
        let snap = app.snapshot();
        eprintln!(
            "{:4} ms: {} nodes in {:.1} ms",
            i * 200,
            snap.nodes.len(),
            snap.took.as_secs_f64() * 1000.0
        );
        std::thread::sleep(Duration::from_millis(200));
    }
    let snap = app.snapshot();
    println!("{}", snap.render());
    if let Err(e) = save_marks(app.pid, &snap.marks()) {
        eprintln!("plunge: could not remember this tree for #N: {e}");
    }
    eprintln!(
        "{} nodes in {:.1} ms ({} slow reads{})",
        snap.nodes.len(),
        snap.took.as_secs_f64() * 1000.0,
        snap.slow_reads,
        if snap.cut { ", cut" } else { "" }
    );
    if snap.nodes.is_empty() && ax::screen_locked() {
        eprintln!("{}", ax::LOCKED);
    } else if snap.nodes.is_empty() {
        eprintln!("nothing readable: {}", app.probe());
    }
    Ok(())
}

fn marks_path(pid: i32) -> Result<PathBuf, String> {
    Ok(config_dir()?.join(format!("tree-{pid}.marks")))
}

fn save_marks(pid: i32, marks: &[u64]) -> Result<(), String> {
    let text: String = marks.iter().map(|m| format!("{m:x}\n")).collect();
    std::fs::write(marks_path(pid)?, text).map_err(|e| e.to_string())
}

fn load_marks(pid: i32) -> Option<Vec<u64>> {
    let text = std::fs::read_to_string(marks_path(pid).ok()?).ok()?;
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

fn act(mut args: Args) -> Result<(), String> {
    let window = args.value("--window");
    let app = target(&mut args)?;
    if let Some(title) = window.as_deref() {
        app.only_window(title);
    }
    let opts = options(&mut args)?;
    let lines = args.rest.join("\n");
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

fn same_program(pid: i32) -> bool {
    let canon = |p: &str| std::fs::canonicalize(p).ok();
    let mine = std::env::current_exe()
        .ok()
        .and_then(|p| std::fs::canonicalize(p).ok());
    sys::exe_path(pid)
        .and_then(|p| canon(&p))
        .is_some_and(|p| Some(p) == mine)
}

fn via_server(request: &Value, wait: Duration) -> Option<Result<Value, String>> {
    let stream = UnixStream::connect(socket_path().ok()?).ok()?;
    if !sys::peer_pid(&stream).is_some_and(same_program) {
        return Some(Err(
            "the plunge socket is held by a different program; the task was not sent".into(),
        ));
    }
    let talk = || -> Result<Value, String> {
        stream
            .set_write_timeout(Some(Duration::from_secs(5)))
            .map_err(|e| e.to_string())?;
        stream
            .set_read_timeout(Some(wait))
            .map_err(|e| e.to_string())?;
        let mut out = &stream;
        writeln!(out, "{request}")
            .and_then(|_| out.flush())
            .map_err(|e| e.to_string())?;
        let mut line = String::new();
        BufReader::new((&stream).take(MAX_REPLY))
            .read_line(&mut line)
            .map_err(|e| e.to_string())?;
        serde_json::from_str(&line).map_err(|e| format!("bad reply from plunge serve: {e}"))
    };
    Some(talk())
}

struct Caller {
    pid: i32,
    path: String,
    trusted: bool,
}

fn caller(stream: &UnixStream) -> Option<Caller> {
    let peer = sys::peer(stream)?;
    let path = peer.path()?;
    let me = std::process::id() as i32;
    let same = match (sys::responsible_pid(peer.pid), sys::responsible_pid(me)) {
        (Some(a), Some(b)) => a == b,
        _ => false,
    };
    let still_same = peer.path().is_some_and(|p| p == path);
    Some(Caller {
        pid: peer.pid,
        path,
        trusted: same && still_same,
    })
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

struct Server {
    model: Arc<model::Model>,
    apps: HashMap<i32, App>,
    sessions: HashMap<i32, (Hidden, Instant)>,
    denied: HashMap<String, Instant>,
    auto_yes: bool,
}

impl Server {
    fn handle(&mut self, line: &str, who: &Caller) -> Value {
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
            (None, Some(name)) => match pid_of(name) {
                Ok(p) => p,
                Err(e) => return fail(&e),
            },
            _ => return fail("give either app or a valid pid"),
        };
        let Some(target_path) = sys::exe_path(pid) else {
            return fail("no running process with that pid");
        };
        let caller_name = guard::clean(&ax::display_name(&who.path), 60);
        eprintln!(
            "plunge serve: task from pid {} ({}{}): {}",
            who.pid,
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
            let signed = sys::verified_signer(who.pid)
                .map_or("signature not verified".to_string(), |s| {
                    format!("signed by {s}")
                });
            let lines = vec![
                "A program that is not your terminal wants plunge to operate an app.".to_string(),
                format!("Program ({signed}): {}", sys::bundle_of(&who.path)),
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
            if !secret::confirm("other-program", &lines, secret::CONFIRM_WAIT) {
                self.denied.insert(who.path.clone(), Instant::now());
                return fail("the user did not allow a task from another program");
            }
        }
        let fresh = |a: &App| sys::exe_path(pid).is_some_and(|p| p == a.path);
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
        secret::notify("plunge", &format!("{target}: {}", guard::clean(&task, 120)));
        eprintln!("plunge serve: {caller_name} -> {target}");
        let opts = Options {
            mode: if req["mode"] == "classic" {
                Mode::Classic
            } else {
                Mode::Fast
            },
            confirm: Confirm::Dialog,
            approve_risky: self.auto_yes && who.trusted,
            allow_saved_logins: who.trusted && default_model(),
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
    if !ax::trusted() {
        return Err("this terminal has no Accessibility permission".into());
    }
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
    sys::stop_on_ctrl_c();
    std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(pid_file()?)
        .and_then(|mut f| write!(f, "{}", std::process::id()))
        .map_err(|e| format!("cannot write the pid file: {e}"))?;
    let model = Arc::new(model::Model::from_env()?);
    eprintln!(
        "plunge serve: {} warm in {:.0} ms",
        model.name,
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
        "plunge serve: listening on {}{}; plunge stop or Ctrl-C stops a running task",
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
    for stream in listener.incoming() {
        let Ok(stream) = stream else { continue };
        sys::CANCEL.store(false, Ordering::SeqCst);
        if stream
            .set_read_timeout(Some(Duration::from_secs(2)))
            .is_err()
            || stream
                .set_write_timeout(Some(Duration::from_secs(5)))
                .is_err()
        {
            continue;
        }
        let Some(who) = caller(&stream) else { continue };
        let Some(line) = read_request(&stream).filter(|l| !l.trim().is_empty()) else {
            continue;
        };
        let done = Arc::new(AtomicBool::new(false));
        let watcher = watch_disconnect(&stream, done.clone());
        let started = Instant::now();
        let reply = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            server.handle(&line, &who)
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
        sys::CANCEL.store(false, Ordering::SeqCst);
    }
    Ok(())
}

fn stop() -> Result<(), String> {
    let text = std::fs::read_to_string(pid_file()?)
        .map_err(|_| "no plunge serve is running".to_string())?;
    let pid: i32 = text
        .trim()
        .parse()
        .map_err(|_| "the pid file is damaged".to_string())?;
    let stream = UnixStream::connect(socket_path()?)
        .map_err(|_| "no plunge serve is running".to_string())?;
    let serving = sys::peer_pid(&stream);
    drop(stream);
    if serving != Some(pid) || !same_program(pid) {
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

fn permission(on: bool, holder: &str, pane: &str) -> String {
    match on {
        true => format!("on ({holder})"),
        false => {
            format!("off: turn on {holder} in System Settings > Privacy & Security > {pane}")
        }
    }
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
        permission(accessibility, &holder, "Accessibility")
    );
    println!(
        "screen recording: {}",
        permission(screen, &holder, "Screen & System Audio Recording")
    );
    Ok(())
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

fn transcribe(mut args: Args) -> Result<(), String> {
    let locale = args.value("--locale");
    let file = args.value("--file");
    let heard = voice::transcribe_here(file.as_deref(), locale.as_deref())?;
    println!("{heard}");
    Ok(())
}

fn listen(mut args: Args) -> Result<(), String> {
    let locale = args.value("--locale");
    let file = args.value("--file");
    let start = Instant::now();
    let heard = voice::transcribe(file.as_deref(), locale.as_deref())?;
    eprintln!(
        "plunge: heard {:?} ({:.0} ms after you stopped)",
        guard::clean(&heard, 200),
        start.elapsed().as_secs_f64() * 1000.0
    );
    args.rest.push(heard);
    run(args)
}

fn run(mut args: Args) -> Result<(), String> {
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
    if !local {
        if yes {
            eprintln!(
                "plunge: --yes is ignored when plunge serve runs the task; start it with plunge serve --yes instead"
            );
        }
        let request = json!({
            "pid": pid.as_deref().and_then(|p| p.parse::<i64>().ok()), "app": name, "task": task,
            "mode": mode, "deadline": secs,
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
                Err(reply["error"].as_str().unwrap_or("failed").to_string())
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
    let app = target(&mut args)?;
    let opts = Options {
        allow_saved_logins: default_model(),
        ..options(&mut args)?
    };
    let model = model::Model::from_env()?;
    model.warm();
    sys::stop_on_ctrl_c();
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
    if guard::risky_text(&format!("{} {}", probe.label, probe.ident))
        || app.is_dialog_default(&probe.el)
    {
        return Err("speed only presses harmless buttons".into());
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
    if !ax::trusted() {
        return Err("this terminal has no Accessibility permission".into());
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
            while !ax::has_window(pid) && ready.elapsed() < Duration::from_secs(15) {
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
    let mut argv: Vec<String> = std::env::args().skip(1).collect();
    if argv.is_empty() {
        println!("{USAGE}");
        return;
    }
    let sub = argv.remove(0);
    let args = Args { rest: argv };
    let result = match sub.as_str() {
        "doctor" => doctor(args),
        "tree" => tree(args),
        "act" => act(args),
        "run" => run(args),
        "serve" => serve(args),
        "stop" => stop(),
        "keychain" => keychain_cmd(args),
        "listen" => listen(args),
        "transcribe" => transcribe(args),
        "allow" => {
            let mut args = args;
            allow(args.flag("--check"))
        }
        "hud" => hud::serve(),
        "mcp" => {
            let mut args = args;
            mcp::serve(args.flag("--here"))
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
    if let Err(e) = result {
        eprintln!("plunge: {e}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_used_by_a_script_are_found() {
        let lines = "click #3\ntype #7 \"x\"\nclick \"저장\"\npress cmd+v\nwait #3";
        assert_eq!(indexes_in(lines), vec![3, 7, 3]);
        assert!(indexes_in("click \"저장\"\nwrite \"#4\"").is_empty());
    }
}
