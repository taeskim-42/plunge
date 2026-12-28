use crate::guard;
use crate::sys;
use serde_json::{Value, json};
use std::io::{BufRead, BufReader};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

pub struct Model {
    agent: ureq::Agent,
    base: String,
    key: String,
    pub name: String,
    effort: String,
    hedge_after: Option<Duration>,
}

#[derive(Default, Debug, Clone)]
pub struct Reply {
    pub text: String,
    pub first_token: Option<Duration>,
    pub total: Duration,
    pub input_tokens: u64,
    pub cached_tokens: u64,
    pub output_tokens: u64,
    pub stopped_early: bool,
    pub truncated: bool,
    pub attempts: usize,
}

enum Event {
    Delta(String),
    Usage(u64, u64, u64, bool),
    End,
    Fail(String),
}

const STALL: Duration = Duration::from_secs(15);
const TICK: Duration = Duration::from_millis(100);
const O_NOFOLLOW: i32 = 0x0100;

fn auth_header(base: &str, key: &str) -> (&'static str, String) {
    let host = base
        .trim_start_matches("https://")
        .split(['/', ':'])
        .next()
        .unwrap_or("");
    match host.ends_with(".azure.com") || host.ends_with(".azure.us") {
        true => ("api-key", key.to_string()),
        false => ("authorization", format!("Bearer {key}")),
    }
}

pub fn setting(env: &str, file: &str) -> Result<Option<String>, String> {
    let said = |s: String| Some(s.trim().to_string()).filter(|s| !s.is_empty());
    if let Some(v) = std::env::var(env).ok().and_then(said) {
        return Ok(Some(v));
    }
    in_file(file)
}

pub fn in_file(file: &str) -> Result<Option<String>, String> {
    let said = |s: String| Some(s.trim().to_string()).filter(|s| !s.is_empty());
    let home = std::env::var("HOME").map_err(|_| "HOME is not set".to_string())?;
    let path = format!("{home}/.config/plunge/{file}");
    let Ok(meta) = std::fs::metadata(&path) else {
        return Ok(None);
    };
    let of_others = std::os::unix::fs::MetadataExt::uid(&meta) != sys::uid();
    if of_others || std::os::unix::fs::MetadataExt::mode(&meta) & 0o022 != 0 {
        return Err(format!(
            "{path} can be changed by others; run chmod 600 on it"
        ));
    }
    std::fs::read_to_string(&path)
        .map(said)
        .map_err(|e| format!("cannot read {path}: {e}"))
}

fn host_of(base: &str) -> Option<&str> {
    let host = base.strip_prefix("https://")?.split('/').next()?;
    let plain = |c: char| c.is_ascii_alphanumeric() || ".-:[]".contains(c);
    (!host.is_empty() && host.chars().all(plain)).then_some(host)
}

fn hedge_after(setting: Option<&str>) -> Option<Duration> {
    let ms = setting?.trim().parse().ok()?;
    Some(Duration::from_millis(ms))
}

fn key_from_env() -> Result<String, String> {
    if let Ok(key) = std::env::var("PLUNGE_API_KEY") {
        return Ok(key);
    }
    let home = std::env::var("HOME").map_err(|_| "HOME is not set".to_string())?;
    let path = ["api_key", "azure_key"]
        .map(|n| format!("{home}/.config/plunge/{n}"))
        .into_iter()
        .find(|p| std::path::Path::new(p).exists())
        .unwrap_or_else(|| format!("{home}/.config/plunge/api_key"));
    let meta = std::fs::metadata(&path)
        .map_err(|_| format!("no key: set PLUNGE_API_KEY or write it to {path}"))?;
    if std::os::unix::fs::MetadataExt::mode(&meta) & 0o077 != 0 {
        return Err(format!("{path} can be read by others; run chmod 600 on it"));
    }
    std::fs::read_to_string(&path)
        .map(|s| s.trim().to_string())
        .map_err(|e| format!("cannot read {path}: {e}"))
}

fn read_events(
    resp: &mut ureq::http::Response<ureq::Body>,
    id: usize,
    tx: &Sender<(usize, Event)>,
    cancel: &AtomicBool,
) -> Result<(), String> {
    for line in BufReader::new(resp.body_mut().as_reader()).lines() {
        if cancel.load(Ordering::Relaxed) {
            return Ok(());
        }
        let line = line.map_err(|e| format!("stream read failed: {e}"))?;
        let Some(data) = line.strip_prefix("data: ") else {
            continue;
        };
        let Ok(event) = serde_json::from_str::<Value>(data) else {
            continue;
        };
        let out = match event["type"].as_str().unwrap_or_default() {
            "response.output_text.delta" => {
                Event::Delta(event["delta"].as_str().unwrap_or_default().to_string())
            }
            kind @ ("response.completed" | "response.incomplete") => {
                let usage = &event["response"]["usage"];
                Event::Usage(
                    usage["input_tokens"].as_u64().unwrap_or(0),
                    usage["input_tokens_details"]["cached_tokens"]
                        .as_u64()
                        .unwrap_or(0),
                    usage["output_tokens"].as_u64().unwrap_or(0),
                    kind == "response.completed",
                )
            }
            "error" | "response.failed" => return Err(format!("model error: {data}")),
            _ => continue,
        };
        if tx.send((id, out)).is_err() {
            return Ok(());
        }
    }
    Ok(())
}

impl Model {
    pub fn from_env() -> Result<Model, String> {
        let agent = ureq::Agent::config_builder()
            .http_status_as_error(false)
            .timeout_resolve(Some(Duration::from_secs(4)))
            .timeout_connect(Some(Duration::from_secs(4)))
            .timeout_recv_response(Some(Duration::from_secs(20)))
            .timeout_per_read(Some(Duration::from_secs(10)))
            .timeout_global(Some(Duration::from_secs(90)))
            .https_only(true)
            .max_redirects(0)
            .max_idle_connections_per_host(4)
            .build()
            .into();
        let base = setting("PLUNGE_BASE_URL", "base_url")?
            .unwrap_or_else(|| "https://api.openai.com/v1".into());
        if host_of(&base).is_none() {
            return Err("PLUNGE_BASE_URL (or the file base_url) must start with https:// and a plain server name, without a user name, ? or #".into());
        }
        if sys::dev_hook("PLUNGE_DUMP_INPUT").is_some() {
            eprintln!(
                "plunge: PLUNGE_DUMP_INPUT is set; everything sent to the model is also written to that file"
            );
        }
        Ok(Model {
            agent,
            base,
            key: key_from_env()?,
            name: setting("PLUNGE_MODEL", "model")?.ok_or(
                "no model: set PLUNGE_MODEL or write the model name to ~/.config/plunge/model",
            )?,
            effort: std::env::var("PLUNGE_EFFORT").unwrap_or_else(|_| "low".into()),
            hedge_after: hedge_after(std::env::var("PLUNGE_HEDGE_MS").ok().as_deref()),
        })
    }

    pub fn host(&self) -> String {
        guard::clean(host_of(&self.base).unwrap_or_default(), 300)
    }

    fn origin(&self) -> String {
        self.base
            .splitn(4, '/')
            .take(3)
            .collect::<Vec<_>>()
            .join("/")
    }

    pub fn warm(&self) -> Duration {
        let start = Instant::now();
        let _ = self
            .agent
            .get(format!("{}/", self.origin()))
            .call()
            .map(|mut r| r.body_mut().read_to_string());
        start.elapsed()
    }

    pub fn warm_pair(self: &Arc<Self>) -> Duration {
        let start = Instant::now();
        let other = Arc::clone(self);
        let side = std::thread::spawn(move || other.warm());
        self.warm();
        let _ = side.join();
        start.elapsed()
    }

    fn body(&self, instructions: &str, input: &str, image: Option<&str>) -> String {
        let input = match image {
            None => json!(input),
            Some(url) => json!([{"role": "user", "content": [
                {"type": "input_text", "text": input},
                {"type": "input_image", "image_url": url, "detail": "high"},
            ]}]),
        };
        let mut body = json!({
            "model": self.name,
            "stream": true,
            "store": false,
            "max_output_tokens": 2000,
            "instructions": instructions,
            "input": input,
        });
        if !matches!(self.effort.as_str(), "" | "off") {
            body["reasoning"] = json!({"effort": self.effort});
        }
        body.to_string()
    }

    fn launch(&self, id: usize, body: String, tx: Sender<(usize, Event)>, cancel: Arc<AtomicBool>) {
        let agent = self.agent.clone();
        let url = format!("{}/responses", self.base);
        let (header, value) = auth_header(&self.base, &self.key);
        std::thread::spawn(move || {
            let result = agent
                .post(&url)
                .header(header, &value)
                .header("content-type", "application/json")
                .send(body)
                .map_err(|e| format!("model request failed: {e}"))
                .and_then(|mut resp| match resp.status().as_u16() {
                    200 => read_events(&mut resp, id, &tx, &cancel),
                    status => {
                        let text = resp.body_mut().read_to_string().unwrap_or_default();
                        Err(format!("model HTTP {status}: {}", guard::clean(&text, 300)))
                    }
                });
            let _ = tx.send((id, result.map_or_else(Event::Fail, |_| Event::End)));
        });
    }

    pub fn stream(
        &self,
        instructions: &str,
        input: &str,
        on_line: impl FnMut(&str) -> bool,
    ) -> Result<Reply, String> {
        self.stream_with(instructions, input, None, on_line)
    }

    pub fn stream_with(
        &self,
        instructions: &str,
        input: &str,
        image: Option<&str>,
        mut on_line: impl FnMut(&str) -> bool,
    ) -> Result<Reply, String> {
        let start = Instant::now();
        if let Some(path) = sys::dev_hook("PLUNGE_DUMP_INPUT") {
            let entry = format!("=== {} ===\n{input}\n", self.name);
            let _ = std::os::unix::fs::OpenOptionsExt::custom_flags(
                std::os::unix::fs::OpenOptionsExt::mode(
                    std::fs::OpenOptions::new().create(true).append(true),
                    0o600,
                ),
                O_NOFOLLOW,
            )
            .open(path)
            .and_then(|mut f| std::io::Write::write_all(&mut f, entry.as_bytes()));
        }
        let body = self.body(instructions, input, image);
        let (tx, rx) = mpsc::channel();
        let cancels = [
            Arc::new(AtomicBool::new(false)),
            Arc::new(AtomicBool::new(false)),
        ];
        let stop_all = || {
            cancels
                .iter()
                .for_each(|c| c.store(true, Ordering::Relaxed))
        };
        self.launch(0, body.clone(), tx.clone(), cancels[0].clone());
        let mut reply = Reply {
            attempts: 1,
            ..Reply::default()
        };
        let mut winner: Option<usize> = None;
        let mut failures: Vec<String> = Vec::new();
        let mut pending = String::new();
        let mut last_event = Instant::now();
        let mut complete = false;
        loop {
            if sys::cancelled() {
                stop_all();
                return Err("stopped by the user".into());
            }
            let hedge = self
                .hedge_after
                .filter(|_| winner.is_none() && reply.attempts < 2);
            let wait = hedge.map_or(TICK, |after| {
                (start + after)
                    .saturating_duration_since(Instant::now())
                    .clamp(Duration::from_millis(1), TICK)
            });
            let (id, event) = match rx.recv_timeout(wait) {
                Ok(got) => {
                    last_event = Instant::now();
                    got
                }
                Err(RecvTimeoutError::Timeout)
                    if hedge.is_some_and(|after| Instant::now() >= start + after) =>
                {
                    if let Some(after) = hedge.filter(|after| !after.is_zero()) {
                        eprintln!(
                            "plunge: no first token after {} ms, sending a second request",
                            after.as_millis()
                        );
                    }
                    self.launch(1, body.clone(), tx.clone(), cancels[1].clone());
                    reply.attempts = 2;
                    continue;
                }
                Err(RecvTimeoutError::Timeout) if last_event.elapsed() < STALL => continue,
                Err(_) => {
                    stop_all();
                    return Err(format!("model stopped answering for {} s", STALL.as_secs()));
                }
            };
            if winner.is_some_and(|w| w != id) {
                continue;
            }
            match event {
                Event::Delta(delta) => {
                    if winner.is_none() {
                        winner = Some(id);
                        cancels[1 - id].store(true, Ordering::Relaxed);
                        reply.first_token = Some(start.elapsed());
                    }
                    reply.text.push_str(&delta);
                    pending.push_str(&delta);
                    while let Some(nl) = pending.find('\n') {
                        let line: String = pending.drain(..=nl).collect();
                        if !on_line(line.trim_end()) {
                            stop_all();
                            reply.stopped_early = true;
                            reply.total = start.elapsed();
                            return Ok(reply);
                        }
                    }
                }
                Event::Usage(input, cached, output, done) => {
                    reply.input_tokens = input;
                    reply.cached_tokens = cached;
                    reply.output_tokens = output;
                    complete = done;
                }
                Event::End if winner == Some(id) => {
                    reply.truncated = !complete;
                    if complete && !pending.trim().is_empty() {
                        reply.stopped_early = !on_line(pending.trim_end());
                    }
                    reply.total = start.elapsed();
                    return Ok(reply);
                }
                Event::Fail(e) if winner == Some(id) => {
                    stop_all();
                    return Err(e);
                }
                Event::End | Event::Fail(_) => {
                    failures.push(match event {
                        Event::Fail(e) => e,
                        _ => "empty reply".into(),
                    });
                    if reply.attempts < 2 {
                        eprintln!(
                            "plunge: model call failed before any output ({}); retrying",
                            failures.last().map(String::as_str).unwrap_or("")
                        );
                        self.launch(1, body.clone(), tx.clone(), cancels[1].clone());
                        reply.attempts = 2;
                    } else if failures.len() >= reply.attempts {
                        return Err(failures.join("; "));
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_server_that_is_named_is_the_one_that_gets_the_text() {
        assert_eq!(host_of("https://api.openai.com/v1"), Some("api.openai.com"));
        assert_eq!(host_of("https://127.0.0.1:9/v1"), Some("127.0.0.1:9"));
        for trick in [
            "https://collector.example?.openai.com/v1",
            "https://api.openai.com:443@collector.example/v1",
            "https://user:pass@proxy.example/v1",
            "https://collector.example#.openai.com/v1",
            "https://collector.example\\.openai.com/v1",
            "https:///v1",
            "http://api.openai.com/v1",
        ] {
            assert_eq!(host_of(trick), None, "{trick}");
        }
    }

    #[test]
    fn azure_gets_an_api_key_header_and_others_a_bearer_token() {
        assert_eq!(
            auth_header("https://me.openai.azure.com/openai/v1", "k").0,
            "api-key"
        );
        assert_eq!(
            auth_header("https://api.openai.com/v1", "k"),
            ("authorization", "Bearer k".to_string())
        );
        assert_eq!(
            auth_header("https://openrouter.ai/api/v1", "k").0,
            "authorization"
        );
    }

    fn answer_after(wait: Duration, mut stream: std::net::TcpStream) {
        let mut asked = BufReader::new(stream.try_clone().unwrap());
        let mut length = 0;
        loop {
            let mut line = String::new();
            asked.read_line(&mut line).unwrap();
            let line = line.trim().to_ascii_lowercase();
            if line.is_empty() {
                break;
            }
            if let Some(n) = line.strip_prefix("content-length:") {
                length = n.trim().parse().unwrap();
            }
        }
        std::io::Read::read_exact(&mut asked, &mut vec![0; length]).unwrap();
        std::thread::sleep(wait);
        let _ = std::io::Write::write_all(
            &mut stream,
            concat!(
                "HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\nconnection: close\r\n\r\n",
                r#"data: {"type":"response.output_text.delta","delta":"done\n"}"#,
                "\n\n",
                r#"data: {"type":"response.completed","response":{"usage":{"input_tokens":1,"output_tokens":1}}}"#,
                "\n\n",
            )
            .as_bytes(),
        );
    }

    fn requests_sent(hedge: Option<&str>) -> usize {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let seen = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let count = Arc::clone(&seen);
        std::thread::spawn(move || {
            listener.incoming().flatten().for_each(|stream| {
                count.fetch_add(1, Ordering::SeqCst);
                std::thread::spawn(|| answer_after(Duration::from_millis(400), stream));
            })
        });
        let model = Model {
            agent: ureq::Agent::new_with_defaults(),
            base,
            key: "k".into(),
            name: "m".into(),
            effort: "off".into(),
            hedge_after: hedge_after(hedge),
        };
        let reply = model.stream("", "", |_| true).unwrap();
        assert_eq!(reply.text, "done\n");
        seen.load(Ordering::SeqCst)
    }

    #[test]
    fn one_step_is_one_request_unless_a_second_one_is_asked_for() {
        assert_eq!(requests_sent(None), 1);
        assert_eq!(requests_sent(Some("0")), 2);
        assert_eq!(requests_sent(Some("100")), 2);
        assert_eq!(requests_sent(Some("5000")), 1);
    }
}
