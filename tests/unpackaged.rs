use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};

#[test]
fn a_plain_binary_never_asks_for_a_permission_of_its_own() {
    let mut server = Command::new(env!("CARGO_BIN_EXE_plunge"))
        .arg("mcp")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = server.stdin.take().unwrap();
    writeln!(
        input,
        r#"{{"jsonrpc":"2.0","id":1,"method":"initialize","params":{{"protocolVersion":"2025-06-18"}}}}"#
    )
    .unwrap();
    let mut line = String::new();
    BufReader::new(server.stdout.take().unwrap())
        .read_line(&mut line)
        .unwrap();
    let helpers = Command::new("/usr/bin/pgrep")
        .args(["-P", &server.id().to_string()])
        .output()
        .unwrap();
    drop(input);
    let _ = server.wait();
    assert!(line.contains("\"plunge\""), "{line}");
    assert!(
        helpers.stdout.is_empty(),
        "started a copy of itself that macOS lists as another plunge"
    );
}
