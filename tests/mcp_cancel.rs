use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

fn finder_pid() -> i32 {
    let out = Command::new("/usr/bin/pgrep")
        .args(["-x", "Finder"])
        .output()
        .unwrap();
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .next()
        .unwrap()
        .trim()
        .parse()
        .unwrap()
}

#[test]
#[ignore = "needs Accessibility for the test runner; run with cargo test --release -- --ignored --test-threads=1"]
fn a_cancel_aimed_at_a_queued_request_drops_it() {
    let mut child = Command::new(env!("CARGO_BIN_EXE_plunge"))
        .args(["mcp", "--here"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let input = std::cell::RefCell::new(child.stdin.take());
    let mut output = BufReader::new(child.stdout.take().unwrap());
    let send = |v: Value| {
        let mut i = input.borrow_mut();
        let i = i.as_mut().unwrap();
        writeln!(i, "{v}").and_then(|_| i.flush()).unwrap()
    };
    let mut read = || {
        let mut line = String::new();
        output.read_line(&mut line).unwrap();
        serde_json::from_str::<Value>(&line).unwrap()
    };
    send(
        json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"t","version":"0"}}}),
    );
    read();
    let pid = finder_pid();
    let wait = |id: i64, ms: u64| json!({"jsonrpc":"2.0","id":id,"method":"tools/call","params":{"name":"act","arguments":{"pid":pid,"lines":format!("wait {ms}"),"observe":false}}});
    let start = Instant::now();
    send(wait(2, 1500));
    send(wait(3, 1500));
    send(json!({"jsonrpc":"2.0","method":"notifications/cancelled","params":{"requestId":3}}));
    send(json!({"jsonrpc":"2.0","id":4,"method":"ping"}));
    send(wait(5, 20000));
    let ids: Vec<Value> = (0..2).map(|_| read()["id"].clone()).collect();
    assert_eq!(
        ids,
        [json!(2), json!(4)],
        "the cancelled request 3 must get no reply"
    );
    assert!(
        start.elapsed() < Duration::from_millis(2800),
        "request 3 ran anyway: {:?}",
        start.elapsed()
    );
    std::thread::sleep(Duration::from_millis(300));
    send(json!({"jsonrpc":"2.0","method":"notifications/cancelled","params":{"requestId":5}}));
    let last = read();
    assert_eq!(last["id"], json!(5));
    assert!(
        start.elapsed() < Duration::from_secs(5),
        "the running request ignored its cancel"
    );
    input.borrow_mut().take();
    child.wait().unwrap();
}
