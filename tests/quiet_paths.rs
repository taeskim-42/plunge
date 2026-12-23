mod common;

use common::{Mcp, launch, to_front};
use serde_json::json;

const PAGE: &str = r#"<!doctype html><html lang="ko"><head><meta charset="utf-8"><title>plunge quiet paths</title></head><body>
<input id="chat" aria-label="대화"> <button id="blank" style="width:60px;height:24px"></button>
<div id="fake" role="group" tabindex="0" aria-label="Delete everything">x</div>
<form id="f"><input aria-label="폼칸"></form><textarea aria-label="글칸"></textarea>
<div id="codes" role="group" tabindex="0"><input aria-label="Verification code" value="482915"><button type="button">Submit</button></div>
<p id="o">sent 0, deleted 0, blank 0</p>
<script>
const n={sent:0,deleted:0,blank:0};
const show=()=>{document.getElementById('o').textContent=`sent ${n.sent}, deleted ${n.deleted}, blank ${n.blank}`};
const chat=document.getElementById('chat');
chat.addEventListener('keydown',e=>{if(e.key==='Enter'){n.sent++;show()}});
document.addEventListener('keydown',e=>{if(e.target!==chat&&e.key==='#'){n.deleted++;show()}});
document.getElementById('f').addEventListener('submit',e=>{e.preventDefault();n.sent++;show()});
document.getElementById('fake').addEventListener('keydown',e=>{if(e.key===' '){n.deleted++;show()}});
document.getElementById('blank').addEventListener('click',()=>{n.blank++;show()});
</script></body></html>"#;

fn unnamed_button(tree: &str) -> String {
    tree.lines()
        .skip_while(|l| !l.contains(" webarea "))
        .find(|l| l.trim_end().ends_with(" button") || l.contains(" button @blank"))
        .and_then(|l| l.split_whitespace().next())
        .unwrap_or_else(|| panic!("no unnamed button in:\n{tree}"))
        .to_string()
}

#[test]
#[ignore = "drives a real Chrome window; run with cargo test --release -- --ignored --test-threads=1"]
fn no_quiet_way_around_the_question() {
    let chrome = launch("quiet", PAGE);
    let mut mcp = Mcp::start();
    let pid = chrome.pid;
    to_front(pid);
    let (_, tree) = mcp.call("observe", json!({"pid": pid}));
    let blank = format!("click {}", unnamed_button(&tree));
    let mut slipped = Vec::new();
    for lines in [
        "write \"#\"",
        "press shift+3",
        blank.as_str(),
        "click \"대화\"\npress return",
        "click \"대화\"\npress tab\npress space",
        "click \"대화\"\npress tab\npress tab\npress space",
    ] {
        let (err, out) = mcp.call("act", json!({"pid": pid, "lines": lines}));
        if !err || !out.contains("needs the user's confirmation") {
            slipped.push(format!(
                "{lines:?}: {}",
                out.lines().next().unwrap_or_default()
            ));
        }
    }
    std::thread::sleep(std::time::Duration::from_millis(500));
    let (_, tree) = mcp.call("observe", json!({"pid": pid}));
    assert!(
        slipped.is_empty(),
        "done without asking: {slipped:#?}\n{tree}"
    );
    assert!(tree.contains("sent 0, deleted 0, blank 0"), "{tree}");

    let (err, out) = mcp.call(
        "act",
        json!({"pid": pid, "lines": "click \"대화\"\nwrite \"hi\\nthere\""}),
    );
    assert!(!err && out.contains("sent 0"), "{out}");
    for text in ["\\r", "\\n", "abcdefghijklmnop\\rrest"] {
        let lines = format!("click \"폼칸\"\nwrite \"{text}\"");
        let (err, out) = mcp.call("act", json!({"pid": pid, "lines": lines}));
        assert!(
            err && out.contains("needs the user's confirmation"),
            "{out}"
        );
    }
    let lines = "click \"폼칸\"\nwrite \"abcdefghijklmnop\\nrest\"\nclick \"글칸\"\nwrite \"abcdefghijklmnop\\nrest 😀\"";
    let (err, out) = mcp.call("act", json!({"pid": pid, "lines": lines}));
    assert!(!err && out.contains("sent 0"), "{out}");
    assert!(
        out.contains("value=\"abcdefghijklmnop\\nrest 😀\"")
            || out.contains("abcdefghijklmnop rest 😀"),
        "{out}"
    );

    let (err, out) = mcp.call("act", json!({"pid": pid, "lines": "click @codes"}));
    assert!(
        err && !out.contains("482915"),
        "a field value leaked:\n{out}"
    );

    let lines = "click \"대화\"\npress return";
    let (err, out) = mcp.call("act", json!({"pid": pid, "lines": lines, "confirm": true}));
    assert!(!err && out.contains("sent 1"), "{out}");
}
