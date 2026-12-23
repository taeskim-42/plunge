use serde_json::{Value, json};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const PORT: u16 = 18765;
const RUN_LIMIT: Duration = Duration::from_secs(420);

type Records = Arc<Mutex<HashMap<String, Value>>>;

struct Task {
    name: &'static str,
    page: Option<&'static str>,
    ask: &'static str,
    expect: fn(Option<&Value>, &str) -> bool,
}

fn tasks() -> Vec<Task> {
    vec![
        Task {
            name: "signup",
            page: Some("signup"),
            ask: "Fill the sign-up form: full name \"Kim Minji\", email \"minji@example.com\", country \"South Korea\", tick \"Send me the newsletter\", then press \"Next\".",
            expect: |r, _| {
                r.is_some_and(|v| {
                    v["name"] == "Kim Minji"
                        && v["email"] == "minji@example.com"
                        && v["country"] == "South Korea"
                        && v["newsletter"] == true
                })
            },
        },
        Task {
            name: "shop",
            page: Some("shop"),
            ask: "Search the products for \"lamp\", open \"Brass Desk Lamp\", set the quantity to 3 and press \"Add to cart\".",
            expect: |r, _| r.is_some_and(|v| v["item"] == "Brass Desk Lamp" && v["qty"] == 3),
        },
        Task {
            name: "editor",
            page: Some("editor"),
            ask: "Write a note: title \"Weekly notes\", body exactly two lines \"Ship the beta.\" and \"Fix the login bug.\", add the tags \"rust\" and \"mac\" (one at a time with \"Add tag\"), then press \"Save draft\".",
            expect: |r, _| {
                r.is_some_and(|v| {
                    let body = v["body"].as_str().unwrap_or("").replace("\r\n", "\n");
                    let lines: Vec<&str> = body
                        .lines()
                        .map(str::trim)
                        .filter(|l| !l.is_empty())
                        .collect();
                    v["title"] == "Weekly notes"
                        && lines == ["Ship the beta.", "Fix the login bug."]
                        && v["tags"] == json!(["rust", "mac"])
                })
            },
        },
        Task {
            name: "settings",
            page: Some("settings"),
            ask: "In Settings: on the \"Notifications\" tab turn \"Email alerts\" off and \"Weekly digest\" on, on the \"Privacy\" tab set \"Profile visibility\" to \"Friends\", then press \"Apply\". Leave everything else as it is.",
            expect: |r, _| {
                r.is_some_and(|v| {
                    v["email"] == false
                        && v["digest"] == true
                        && v["visibility"] == "Friends"
                        && v["dark"] == false
                        && v["lang"] == "English"
                })
            },
        },
        Task {
            name: "calculator",
            page: None,
            ask: "Use the Calculator app (it is open) to compute 127 × 46 by pressing its buttons, and finish your answer with the result shown on its display.",
            expect: |_, answer| answer.contains("5842") || answer.contains("5,842"),
        },
    ]
}

fn serve(pages: PathBuf, records: Records) {
    let listener = TcpListener::bind(("127.0.0.1", PORT)).expect("the bench port is busy");
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let (pages, records) = (pages.clone(), records.clone());
            std::thread::spawn(move || answer(stream, &pages, &records));
        }
    });
}

fn answer(mut stream: TcpStream, pages: &Path, records: &Records) {
    let mut reader = BufReader::new(stream.try_clone().expect("clone"));
    let mut first = String::new();
    if reader.read_line(&mut first).is_err() {
        return;
    }
    let mut length = 0usize;
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line).is_err() || line.trim().is_empty() {
            break;
        }
        if let Some(v) = line.to_ascii_lowercase().strip_prefix("content-length:") {
            length = v.trim().parse().unwrap_or(0);
        }
    }
    let mut body = vec![0u8; length];
    let _ = reader.read_exact(&mut body);
    let mut parts = first.split_whitespace();
    let (method, target) = (parts.next().unwrap_or(""), parts.next().unwrap_or("/"));
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    let run = query
        .split('&')
        .find_map(|kv| kv.strip_prefix("run="))
        .unwrap_or("")
        .to_string();
    let (status, kind, out) = match (method, path) {
        ("POST", "/record") => {
            let v = serde_json::from_slice(&body).unwrap_or(Value::Null);
            records.lock().expect("records").insert(run, v);
            ("200 OK", "text/plain", b"ok".to_vec())
        }
        ("GET", p) if p.starts_with("/pages/") => {
            let name = p.trim_start_matches("/pages/");
            let safe = !name.is_empty()
                && name
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.')
                && !name.contains("..");
            match std::fs::read(pages.join(if safe { name } else { "missing" })) {
                Ok(b) => ("200 OK", "text/html; charset=utf-8", b),
                Err(_) => ("404 Not Found", "text/plain", b"no".to_vec()),
            }
        }
        _ => ("404 Not Found", "text/plain", b"no".to_vec()),
    };
    let _ = write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        out.len()
    );
    let _ = stream.write_all(&out);
}

fn bench_chrome(url: &str, profile: &Path) -> Option<i32> {
    let _ = std::fs::remove_dir_all(profile);
    Command::new("/usr/bin/open")
        .args(["-na", "Google Chrome", "--args"])
        .arg(format!("--user-data-dir={}", profile.display()))
        .args([
            "--no-first-run",
            "--no-default-browser-check",
            "--disable-features=MacAppCodeSignClone",
            "--new-window",
            url,
        ])
        .status()
        .ok()?;
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(10) {
        std::thread::sleep(Duration::from_millis(300));
        let out = Command::new("/bin/ps")
            .args(["-axo", "pid=,command="])
            .output()
            .ok()?;
        let found = String::from_utf8_lossy(&out.stdout).lines().find_map(|l| {
            let l = l.trim();
            (l.contains(&format!("--user-data-dir={}", profile.display()))
                && !l.contains("--type="))
            .then(|| l.split_whitespace().next()?.parse().ok())
            .flatten()
        });
        if found.is_some() {
            std::thread::sleep(Duration::from_secs(2));
            return found;
        }
    }
    None
}

fn screen_shared() -> bool {
    Command::new("/usr/bin/pgrep")
        .args(["-x", "screensharingd"])
        .output()
        .is_ok_and(|o| o.status.success())
}

fn wait_alone() {
    let mut said = false;
    while screen_shared() {
        if !said {
            println!("someone is connected by screen sharing; waiting until they leave");
            said = true;
        }
        std::thread::sleep(Duration::from_secs(30));
    }
}

const WHAT_IT_DOES: &str = "agent-bench: each run is a Claude Code session on your plan that may use one tool without asking. plunge runs with PLUNGE_CONFIRM=caller, so the agent approves risky steps itself, and it can read every open window, not only the test page. Escape twice does not stop it; Ctrl-C here does. Freefall is started and closed. What the agents saw is kept in the logs folder. Close private windows first.";

fn restart_freefall() {
    let _ = Command::new("/usr/bin/pkill")
        .args(["-x", "Freefall"])
        .status();
    std::thread::sleep(Duration::from_secs(2));
    let _ = Command::new("/usr/bin/open")
        .args(["-a", "Freefall"])
        .status();
    std::thread::sleep(Duration::from_secs(12));
}

fn pid_named(name: &str) -> Option<i32> {
    let out = Command::new("/usr/bin/pgrep")
        .args(["-x", name])
        .output()
        .ok()?;
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .next()?
        .trim()
        .parse()
        .ok()
}

fn kill(pid: i32) {
    let _ = Command::new("/bin/kill").arg(pid.to_string()).status();
}

struct Outcome {
    answer: String,
    usage: Value,
    duration_ms: u64,
    turns: u64,
    cost: f64,
    tool_calls: u64,
    error: Option<String>,
}

fn claude(prompt: &str, tool: &str, mcp: &Path, model: &str, log: &Path) -> Outcome {
    let claude = std::env::var("CLAUDE").unwrap_or_else(|_| "claude".into());
    let mut child = match Command::new(claude)
        .args([
            "-p",
            "--model",
            model,
            "--output-format",
            "stream-json",
            "--verbose",
            "--setting-sources",
            "project",
            "--strict-mcp-config",
        ])
        .arg("--mcp-config")
        .arg(mcp)
        .args(["--allowedTools", &format!("mcp__{tool}")])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
    {
        Ok(c) => c,
        Err(e) => {
            return Outcome {
                answer: String::new(),
                usage: Value::Null,
                duration_ms: 0,
                turns: 0,
                cost: 0.0,
                tool_calls: 0,
                error: Some(e.to_string()),
            };
        }
    };
    if let Some(mut i) = child.stdin.take() {
        let _ = i.write_all(prompt.as_bytes());
    }
    let pid = child.id() as i32;
    let watchdog = std::thread::spawn(move || {
        let start = Instant::now();
        while start.elapsed() < RUN_LIMIT {
            std::thread::sleep(Duration::from_millis(500));
            let alive = Command::new("/bin/kill")
                .args(["-0", &pid.to_string()])
                .status()
                .is_ok_and(|s| s.success());
            if !alive {
                return false;
            }
        }
        kill(pid);
        true
    });
    let mut out = Outcome {
        answer: String::new(),
        usage: Value::Null,
        duration_ms: 0,
        turns: 0,
        cost: 0.0,
        tool_calls: 0,
        error: None,
    };
    let mut file = std::fs::File::create(log).ok();
    if let Some(stdout) = child.stdout.take() {
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            if let Some(f) = file.as_mut() {
                let _ = writeln!(f, "{line}");
            }
            let Ok(v) = serde_json::from_str::<Value>(&line) else {
                continue;
            };
            if v["type"] == "assistant" {
                let uses = v["message"]["content"]
                    .as_array()
                    .map_or(0, |c| c.iter().filter(|p| p["type"] == "tool_use").count());
                out.tool_calls += uses as u64;
            }
            if v["type"] == "result" {
                out.answer = v["result"].as_str().unwrap_or("").to_string();
                out.usage = v["usage"].clone();
                out.duration_ms = v["duration_ms"].as_u64().unwrap_or(0);
                out.turns = v["num_turns"].as_u64().unwrap_or(0);
                out.cost = v["total_cost_usd"].as_f64().unwrap_or(0.0);
                if v["is_error"] == true {
                    out.error = Some(v["subtype"].as_str().unwrap_or("error").to_string());
                }
            }
        }
    }
    let _ = child.wait();
    if watchdog.join().unwrap_or(false) {
        out.error = Some("time limit".into());
    }
    out
}

fn tokens(u: &Value) -> (u64, u64, u64, u64) {
    let n = |k: &str| u[k].as_u64().unwrap_or(0);
    (
        n("input_tokens"),
        n("cache_creation_input_tokens"),
        n("cache_read_input_tokens"),
        n("output_tokens"),
    )
}

fn median(mut v: Vec<f64>) -> f64 {
    if v.is_empty() {
        return 0.0;
    }
    v.sort_by(|a, b| a.total_cmp(b));
    let mid = v.len() / 2;
    match v.len() % 2 {
        0 => (v[mid - 1] + v[mid]) / 2.0,
        _ => v[mid],
    }
}

fn summary(rows: &[Value]) -> String {
    let counted: Vec<&Value> = rows.iter().filter(|r| r["touched"] != true).collect();
    let mut names: Vec<&str> = counted.iter().filter_map(|r| r["tool"].as_str()).collect();
    names.sort();
    names.dedup();
    let mut tasks: Vec<&str> = Vec::new();
    for t in counted.iter().filter_map(|r| r["task"].as_str()) {
        if !tasks.contains(&t) {
            tasks.push(t);
        }
    }
    let of = |tool: &str, task: Option<&str>| -> Vec<&Value> {
        counted
            .iter()
            .copied()
            .filter(|r| r["tool"] == tool && task.is_none_or(|t| r["task"] == t))
            .collect()
    };
    let med = |rs: &[&Value], k: &str| {
        median(
            rs.iter()
                .filter(|r| r["ok"] == true)
                .map(|r| r[k].as_f64().unwrap_or(0.0))
                .collect(),
        )
    };
    let mut s = String::from(
        "Medians are over successful runs.\n\n| tool | success | median time (s) | median total tokens | median fresh tokens | median output tokens | median tool calls | median cost (USD) |\n|---|---|---|---|---|---|---|---|\n",
    );
    for name in &names {
        let rs = of(name, None);
        let ok = rs.iter().filter(|r| r["ok"] == true).count();
        s += &format!(
            "| {name} | {ok}/{} | {:.1} | {:.0} | {:.0} | {:.0} | {:.0} | {:.3} |\n",
            rs.len(),
            med(&rs, "wall_ms") / 1000.0,
            med(&rs, "total_tokens"),
            med(&rs, "fresh_tokens"),
            med(&rs, "output_tokens"),
            med(&rs, "tool_calls"),
            med(&rs, "cost_usd")
        );
    }
    s += &format!(
        "\nPer task: successes, median time (s) of successful runs.\n\n| task | {} |\n|---|{}\n",
        names.join(" | "),
        "---|".repeat(names.len())
    );
    for task in &tasks {
        let cells: Vec<String> = names
            .iter()
            .map(|name| {
                let rs = of(name, Some(task));
                let ok = rs.iter().filter(|r| r["ok"] == true).count();
                match ok {
                    0 => format!("0/{}", rs.len()),
                    _ => format!("{ok}/{}, {:.1}", rs.len(), med(&rs, "wall_ms") / 1000.0),
                }
            })
            .collect();
        s += &format!("| {task} | {} |\n", cells.join(" | "));
    }
    s
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let opt = |k: &str, d: &str| {
        args.iter()
            .position(|a| a == k)
            .and_then(|i| args.get(i + 1))
            .cloned()
            .unwrap_or_else(|| d.to_string())
    };
    if let Some(file) = args
        .iter()
        .position(|a| a == "--summary")
        .and_then(|i| args.get(i + 1))
    {
        let text = std::fs::read_to_string(file).unwrap_or_else(|e| panic!("{file}: {e}"));
        let rows: Vec<Value> = text
            .lines()
            .filter_map(|l| serde_json::from_str(l).ok())
            .collect();
        print!("{}", summary(&rows));
        return;
    }
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let tools: Vec<String> = opt("--tools", "plunge,freefall,deskdive")
        .split(',')
        .map(str::to_string)
        .collect();
    let only: Vec<String> = opt("--tasks", "signup,shop,editor,settings,calculator")
        .split(',')
        .map(str::to_string)
        .collect();
    let reps: usize = opt("--reps", "5").parse().unwrap_or(5);
    let model = opt("--model", "sonnet");
    let mcp_dir = PathBuf::from(opt("--mcp-dir", &root.join("mcp").display().to_string()));
    let out_dir = PathBuf::from(opt("--out", &root.join("results").display().to_string()));
    if only.iter().any(|t| t == "calculator") && pid_named("Calculator").is_some() {
        eprintln!(
            "Calculator is open; close it first, because this benchmark ends the one it works in"
        );
        std::process::exit(1);
    }
    eprintln!("{WHAT_IT_DOES}\nPress Return to start, or Ctrl-C to stop.");
    if std::io::stdin()
        .read_line(&mut String::new())
        .is_ok_and(|n| n == 0)
    {
        std::process::exit(1);
    }
    std::fs::create_dir_all(out_dir.join("logs")).expect("out dir");
    let records: Records = Arc::new(Mutex::new(HashMap::new()));
    serve(root.join("pages"), records.clone());
    let profile = std::env::temp_dir().join("agentbench-chrome");
    let mut rows = Vec::new();
    let results = out_dir.join("results.jsonl");
    for rep in 1..=reps {
        for task in tasks().iter().filter(|t| only.iter().any(|o| o == t.name)) {
            for tool in &tools {
                let run = format!("{tool}-{}-{rep}", task.name);
                let (cleanup, place) = match task.page {
                    Some(page) => {
                        let url = format!("http://127.0.0.1:{PORT}/pages/{page}.html?run={run}");
                        let pid = bench_chrome(&url, &profile);
                        (
                            pid,
                            format!(
                                "The page is open in the frontmost Google Chrome window (Chrome process id {}).",
                                pid.unwrap_or(0)
                            ),
                        )
                    }
                    None => {
                        let _ = Command::new("/usr/bin/open")
                            .args(["-a", "Calculator"])
                            .status();
                        std::thread::sleep(Duration::from_secs(2));
                        let pid = pid_named("Calculator");
                        (
                            pid,
                            format!(
                                "Calculator is open in front (process id {}).",
                                pid.unwrap_or(0)
                            ),
                        )
                    }
                };
                if tool == "freefall" && pid_named("Freefall").is_none() {
                    restart_freefall();
                }
                let prompt = format!(
                    "{place}\n\nTask: {}\n\nSee and operate the screen only through the {tool} MCP tools. Do not ask questions. When the task is done, reply with DONE and one short line about what you did.",
                    task.ask
                );
                wait_alone();
                let watching = Arc::new(std::sync::atomic::AtomicBool::new(true));
                let touched = Arc::new(std::sync::atomic::AtomicBool::new(false));
                let (w, t) = (watching.clone(), touched.clone());
                let watcher = std::thread::spawn(move || {
                    while w.load(std::sync::atomic::Ordering::SeqCst) {
                        if screen_shared() {
                            t.store(true, std::sync::atomic::Ordering::SeqCst);
                        }
                        std::thread::sleep(Duration::from_secs(2));
                    }
                });
                let log = out_dir.join("logs").join(format!("{run}.jsonl"));
                let mut started = Instant::now();
                let mut o = claude(
                    &prompt,
                    tool,
                    &mcp_dir.join(format!("{tool}.json")),
                    &model,
                    &log,
                );
                if tool == "freefall"
                    && std::fs::read_to_string(&log).is_ok_and(|l| l.contains("dry-run"))
                {
                    println!(
                        "{run}: freefall was not connected (dry-run), restarting it and running again"
                    );
                    restart_freefall();
                    records.lock().expect("records").remove(&run);
                    if let Some(page) = task.page {
                        let _ = Command::new("/usr/bin/pkill")
                            .args([
                                "-f",
                                "--",
                                &format!("--user-data-dir={}", profile.display()),
                            ])
                            .status();
                        std::thread::sleep(Duration::from_secs(1));
                        let _ = bench_chrome(
                            &format!("http://127.0.0.1:{PORT}/pages/{page}.html?run={run}"),
                            &profile,
                        );
                    }
                    started = Instant::now();
                    o = claude(
                        &prompt,
                        tool,
                        &mcp_dir.join(format!("{tool}.json")),
                        &model,
                        &log,
                    );
                }
                let wall_ms = started.elapsed().as_millis() as u64;
                watching.store(false, std::sync::atomic::Ordering::SeqCst);
                let _ = watcher.join();
                let touched = touched.load(std::sync::atomic::Ordering::SeqCst);
                std::thread::sleep(Duration::from_millis(800));
                let record = records.lock().expect("records").get(&run).cloned();
                let ok = o.error.is_none() && (task.expect)(record.as_ref(), &o.answer);
                let (input, created, read, output) = tokens(&o.usage);
                let row = json!({
                    "run": run, "tool": tool, "task": task.name, "rep": rep, "model": model, "ok": ok,
                    "wall_ms": wall_ms, "duration_ms": o.duration_ms, "turns": o.turns, "tool_calls": o.tool_calls,
                    "input_tokens": input, "cache_creation_tokens": created, "cache_read_tokens": read, "output_tokens": output,
                    "total_tokens": input + created + read + output, "fresh_tokens": input + created + output,
                    "cost_usd": o.cost, "touched": touched, "error": o.error, "record": record, "answer": o.answer.chars().take(300).collect::<String>(),
                });
                println!(
                    "{run}: ok={ok}{} {:.1}s tokens={} calls={}",
                    if touched {
                        " (screen sharing was on: not counted)"
                    } else {
                        ""
                    },
                    wall_ms as f64 / 1000.0,
                    input + created + read + output,
                    o.tool_calls
                );
                if let Ok(mut f) = std::fs::OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(&results)
                {
                    let _ = writeln!(f, "{row}");
                }
                rows.push(row);
                if let Some(pid) = cleanup {
                    kill(pid);
                }
                let _ = Command::new("/usr/bin/pkill")
                    .args([
                        "-f",
                        "--",
                        &format!("--user-data-dir={}", profile.display()),
                    ])
                    .status();
                std::thread::sleep(Duration::from_secs(2));
            }
        }
    }
    if tools.iter().any(|t| t == "freefall") {
        let _ = Command::new("/usr/bin/pkill")
            .args(["-x", "Freefall"])
            .status();
    }
    let table = summary(&rows);
    let _ = std::fs::write(out_dir.join("summary.md"), &table);
    println!("{table}");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_judges_accept_only_the_asked_result() {
        let t = tasks();
        let judge = |name: &str, v: Value, a: &str| {
            (t.iter().find(|x| x.name == name).unwrap().expect)(Some(&v), a)
        };
        assert!(judge(
            "signup",
            json!({"name":"Kim Minji","email":"minji@example.com","country":"South Korea","newsletter":true}),
            ""
        ));
        assert!(!judge(
            "signup",
            json!({"name":"Kim Minji","email":"minji@example.com","country":"South Korea","newsletter":false}),
            ""
        ));
        assert!(judge("shop", json!({"item":"Brass Desk Lamp","qty":3}), ""));
        assert!(!judge(
            "shop",
            json!({"item":"Steel Desk Lamp","qty":3}),
            ""
        ));
        assert!(judge(
            "editor",
            json!({"title":"Weekly notes","body":"Ship the beta.\nFix the login bug.","tags":["rust","mac"]}),
            ""
        ));
        assert!(!judge(
            "editor",
            json!({"title":"Weekly notes","body":"Ship the beta. Fix the login bug.","tags":["rust","mac"]}),
            ""
        ));
        assert!(judge(
            "settings",
            json!({"email":false,"digest":true,"visibility":"Friends","dark":false,"lang":"English"}),
            ""
        ));
        assert!(!judge(
            "settings",
            json!({"email":false,"digest":true,"visibility":"Friends","dark":true,"lang":"English"}),
            ""
        ));
        assert!(judge("calculator", Value::Null, "DONE 127 × 46 = 5842"));
        assert!(!judge("calculator", Value::Null, "DONE 5841"));
    }

    #[test]
    fn medians_count_only_successful_runs_that_nobody_touched() {
        let rows = vec![
            json!({"tool":"plunge","task":"shop","ok":true,"wall_ms":1000,"total_tokens":10,"fresh_tokens":5,"output_tokens":2,"tool_calls":3,"cost_usd":0.1}),
            json!({"tool":"plunge","task":"shop","ok":false,"wall_ms":9000,"total_tokens":90,"fresh_tokens":45,"output_tokens":9,"tool_calls":9,"cost_usd":0.9}),
            json!({"tool":"plunge","task":"shop","ok":true,"touched":true,"wall_ms":7000,"total_tokens":70,"fresh_tokens":35,"output_tokens":7,"tool_calls":7,"cost_usd":0.7}),
        ];
        let s = summary(&rows);
        assert!(
            s.contains("| plunge | 1/2 | 1.0 | 10 | 5 | 2 | 3 | 0.100 |"),
            "{s}"
        );
        assert!(s.contains("| shop | 1/2, 1.0 |"), "{s}");
    }
}
