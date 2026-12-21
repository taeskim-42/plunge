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
    hedge_after: Duration,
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

fn setting(env: &str, file: &str) -> Option<String> {
    std::env::var(env).ok().filter(|v| !v.trim().is_empty()).or_else(|| {
        let home = std::env::var("HOME").ok()?;
        std::fs::read_to_string(format!("{home}/.config/plunge/{file}"))
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
    })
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
        let hedge_ms = std::env::var("PLUNGE_HEDGE_MS")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(0);
        let base = setting("PLUNGE_BASE_URL", "base_url")
            .unwrap_or_else(|| "https://api.openai.com/v1".into());
        if !base.starts_with("https://") {
            return Err(format!(
                "PLUNGE_BASE_URL must start with https:// (got {})",
                guard::clean(&base, 80)
            ));
        }
        if std::env::var("PLUNGE_DUMP_INPUT").is_ok() {
            eprintln!(
                "plunge: PLUNGE_DUMP_INPUT is set; everything sent to the model is also written to that file"
            );
        }
        Ok(Model {
            agent,
            base,
            key: key_from_env()?,
            name: setting("PLUNGE_MODEL", "model").ok_or(
                "no model: set PLUNGE_MODEL or write the model name to ~/.config/plunge/model",
            )?,
            effort: std::env::var("PLUNGE_EFFORT").unwrap_or_else(|_| "low".into()),
            hedge_after: Duration::from_millis(hedge_ms),
        })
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
        if let Ok(path) = std::env::var("PLUNGE_DUMP_INPUT") {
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
            let hedging = winner.is_none() && reply.attempts < 2;
            let wait = if hedging {
                (start + self.hedge_after)
                    .saturating_duration_since(Instant::now())
                    .clamp(Duration::from_millis(1), TICK)
            } else {
                TICK
            };
            let (id, event) = match rx.recv_timeout(wait) {
                Ok(got) => {
                    last_event = Instant::now();
                    got
                }
                Err(RecvTimeoutError::Timeout)
                    if hedging && Instant::now() >= start + self.hedge_after =>
                {
                    if !self.hedge_after.is_zero() {
                        eprintln!(
                            "plunge: no first token after {} ms, sending a second request",
                            self.hedge_after.as_millis()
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
    fn azure_gets_an_api_key_header_and_others_a_bearer_token() {
        assert_eq!(auth_header("https://me.openai.azure.com/openai/v1", "k").0, "api-key");
        assert_eq!(auth_header("https://api.openai.com/v1", "k"), ("authorization", "Bearer k".to_string()));
        assert_eq!(auth_header("https://openrouter.ai/api/v1", "k").0, "authorization");
    }
}
