mod common;

use common::{Mcp, hold_clipboard, launch, launch_site, number_of, set_clipboard, to_front};
use serde_json::json;
use std::process::Command;
use std::time::{Duration, Instant};

const EDITOR: &str = r#"<!doctype html><html lang="ko"><head><meta charset="utf-8"><title>글쓰기 연습</title>
<style>body{font:16px sans-serif;margin:0}header{display:flex;gap:8px;justify-content:flex-end;padding:8px;border-bottom:1px solid #ddd}
#title{font-size:28px;padding:16px;min-height:40px;outline:none}#body{padding:16px;min-height:400px;outline:none}
.help{position:fixed;top:60px;right:20px;background:#ffe;border:1px solid #cc0;padding:12px}
#cover{position:fixed;inset:0;background:rgba(0,0,0,.4);display:flex;align-items:center;justify-content:center}
#cover>div{background:#fff;padding:24px}</style></head><body>
<header><span id="status"></span><button id="save" disabled>저장</button><button id="pub">발행</button><button id="reload">다시 불러오기</button><button id="ad">광고 보기</button><button id="pick">단추 고르기</button><div id="divpub"><span>발행하기</span></div></header>
<div class="help" id="help">글감 찾기 도움말 <button aria-label="도움말 닫기" onclick="this.parentNode.remove()">×</button></div>
<div id="title" contenteditable="true" role="textbox" aria-label="제목"></div>
<div id="body" contenteditable="true" role="textbox" aria-multiline="true" aria-label="본문"></div>
<div id="cover" role="dialog" aria-label="작성 중인 글"><div><p>작성 중인 글이 있습니다. 이어서 작성하시겠습니까?</p><button id="no">취소</button><button id="yes">확인</button></div></div>
<script>
const $=id=>document.getElementById(id);
let tries=0;
$('no').onclick=()=>$('cover').remove();
$('yes').onclick=()=>{$('title').textContent='어제 쓰던 글';$('cover').remove();$('save').disabled=false};
$('title').addEventListener('input',()=>{$('save').disabled=!$('title').innerText.trim()});
$('body').addEventListener('paste',e=>{const f=[...e.clipboardData.files].find(f=>f.type.startsWith('image/'));
 if(!f)return; e.preventDefault(); const r=getSelection().getRangeAt(0); const url=URL.createObjectURL(f);
 setTimeout(()=>{const img=document.createElement('img');img.alt='올린 사진';img.src=url;r.insertNode(img);r.setStartAfter(img)},1200)});
$('save').onclick=()=>{tries++;
 $('status').textContent=tries===1?'저장하지 못했어요. 다시 시도해 주세요':'임시저장 완료 · 사진 '+document.querySelectorAll('#body img').length+' · 제목 '+$('title').innerText};
$('pub').onclick=()=>{$('status').textContent='발행됨(연습)'};
$('reload').onclick=()=>location.reload();
$('ad').onclick=()=>{const b=document.createElement('button');b.id='adx';b.textContent='광고 닫기';document.body.appendChild(b);setTimeout(()=>b.remove(),5000)};
$('pick').onclick=()=>$('pub').focus();
$('divpub').onclick=()=>{$('status').textContent='발행됨(연습)'};
</script></body></html>"#;

const OUTER: &str = r##"<!doctype html><html lang="ko"><head><meta charset="utf-8"><title>블로그</title><style>body{margin:0}iframe{border:0;width:100%;height:900px}</style></head><body><div>상단 메뉴 <a href="#">내 블로그</a></div><iframe id="mainFrame" name="mainFrame" src="editor.html"></iframe></body></html>"##;

const DOT_PNG: &str = "89504e470d0a1a0a0000000d49484452000000080000000808020000004b6d29dc0000001149444154789c63b8e0e08015310c2d0900f6a85401cc0b63db0000000049454e44ae426082";

fn copy_image(dir: &std::path::Path) {
    let bytes: Vec<u8> = (0..DOT_PNG.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&DOT_PNG[i..i + 2], 16).unwrap())
        .collect();
    let path = dir.join("dot.png");
    std::fs::write(&path, bytes).unwrap();
    let script = format!(
        "set the clipboard to (read (POSIX file \"{}\") as «class PNGf»)",
        path.display()
    );
    let ok = Command::new("/usr/bin/osascript")
        .args(["-e", &script])
        .status()
        .unwrap();
    assert!(ok.success());
}

#[test]
#[ignore = "drives a real Chrome window; run with cargo test --release -- --ignored --test-threads=1"]
fn a_blog_editor_flow_recovers_from_what_goes_wrong() {
    let chrome = launch("editor", EDITOR);
    let mut mcp = Mcp::start();
    let pid = chrome.pid;
    let act = |mcp: &mut Mcp, lines: &str, confirm: bool| {
        mcp.call(
            "act",
            json!({"pid": pid, "lines": lines, "confirm": confirm, "observe": false}),
        )
    };

    let (err, tree) = mcp.call("observe", json!({"pid": pid}));
    assert!(!err && tree.contains("작성 중인 글이 있습니다"), "{tree}");

    let start = Instant::now();
    let (err, out) = act(&mut mcp, "click \"저장\"", false);
    assert!(err && out.contains("disabled"), "{out}");
    assert!(
        start.elapsed() < Duration::from_millis(2500),
        "a disabled button should be refused at once, took {:?}:\n{out}",
        start.elapsed()
    );

    let (err, out) = act(&mut mcp, "click \"취소\"\nclick \"도움말 닫기\"", false);
    assert!(!err, "{out}");
    let (_, tree) = mcp.call("observe", json!({"pid": pid}));
    assert!(!tree.contains("작성 중인 글이 있습니다"), "{tree}");
    assert!(!tree.contains("도움말 닫기"), "{tree}");

    to_front(pid);
    let held = hold_clipboard();
    set_clipboard("2027 연습 제목");
    let (err, out) = act(&mut mcp, "front\nclick \"제목\"\npress cmd+v", true);
    assert!(!err, "{out}");
    copy_image(&chrome.dir);
    let (err, out) = act(
        &mut mcp,
        "front\nclick \"본문\"\npress cmd+v\nwait \"올린 사진\"",
        true,
    );
    drop(held);
    assert!(!err, "the late picture was not waited for:\n{out}");

    let (err, out) = act(&mut mcp, "click \"저장\"\nexpect \"임시저장 완료\"", false);
    assert!(
        err && out.contains("임시저장 완료") && out.contains("not on screen"),
        "a failed save must not pass:\n{out}"
    );
    let (err, out) = act(&mut mcp, "click \"저장\"\nexpect \"임시저장 완료\"", false);
    assert!(!err, "{out}");
    let (_, tree) = mcp.call("observe", json!({"pid": pid}));
    assert!(
        tree.contains("임시저장 완료 · 사진 1 · 제목 2027 연습 제목"),
        "{tree}"
    );

    let (err, out) = act(&mut mcp, "click \"광고 보기\"", false);
    assert!(!err, "{out}");
    let (_, tree) = mcp.call("observe", json!({"pid": pid}));
    let gone = number_of(&tree, "button \"광고 닫기\"");
    std::thread::sleep(Duration::from_secs(6));
    let (err, out) = act(&mut mcp, &format!("click {gone}"), false);
    assert!(
        err && out.contains("element is gone"),
        "pressing a button that went away must fail:\n{out}"
    );

    let (_, tree) = mcp.call("observe", json!({"pid": pid}));
    let old_save = number_of(&tree, "button \"저장\"");
    let (err, out) = act(&mut mcp, "click \"다시 불러오기\"", false);
    assert!(!err, "{out}");
    std::thread::sleep(Duration::from_secs(1));
    let (err, out) = act(&mut mcp, &format!("click {old_save}"), false);
    assert!(
        err && out.contains("element is gone"),
        "a number from before the reload must not press anything:\n{out}"
    );
    let (err, tree) = mcp.call("observe", json!({"pid": pid}));
    assert!(!err && tree.contains("작성 중인 글이 있습니다"), "{tree}");
    let (err, out) = act(&mut mcp, "click \"확인\"\nexpect \"어제 쓰던 글\"", true);
    assert!(!err, "{out}");
    drop(mcp);

    let mut guarded = Mcp::start_with(&[("PLUNGE_NEVER", "발행,등록")]);
    let (_, tree) = guarded.call("observe", json!({"pid": pid}));
    let publish = number_of(&tree, "button \"발행\"");
    let (err, out) = act(&mut guarded, &format!("click {publish}"), true);
    assert!(
        err && out.contains("not allowed in this session"),
        "PLUNGE_NEVER must hold even with confirm:\n{out}"
    );
    to_front(pid);
    let _ = act(&mut guarded, "click \"단추 고르기\"", false);
    for key in ["press space", "press return"] {
        let (err, out) = act(&mut guarded, key, true);
        assert!(
            err && out.contains("not allowed in this session"),
            "{key} on a focused 발행 button must be refused:\n{out}"
        );
    }
    let (err, out) = act(&mut guarded, "click \"발행하기\"", true);
    assert!(
        err && out.contains("not allowed in this session"),
        "text inside a clickable box must count:\n{out}"
    );
    let (_, tree) = guarded.call("observe", json!({"pid": pid}));
    assert!(!tree.contains("발행됨(연습)"), "{tree}");
}

#[test]
#[ignore = "drives a real Chrome window; run with cargo test --release -- --ignored --test-threads=1"]
fn an_editor_inside_an_iframe_is_read_pressed_and_checked() {
    let chrome = launch_site("iframe", &[("outer.html", OUTER), ("editor.html", EDITOR)]);
    let mut mcp = Mcp::start();
    let pid = chrome.pid;
    let act = |mcp: &mut Mcp, lines: &str, confirm: bool| {
        mcp.call(
            "act",
            json!({"pid": pid, "lines": lines, "confirm": confirm, "observe": false}),
        )
    };

    let (err, tree) = mcp.call("observe", json!({"pid": pid}));
    assert!(!err && tree.contains("작성 중인 글이 있습니다"), "{tree}");
    let (err, out) = act(&mut mcp, "click \"취소\"\nclick \"도움말 닫기\"", false);
    assert!(!err, "{out}");
    let (err, out) = act(&mut mcp, "click \"저장\"", false);
    assert!(err && out.contains("disabled"), "{out}");

    to_front(pid);
    let held = hold_clipboard();
    set_clipboard("틀 안 제목");
    let (err, out) = act(&mut mcp, "front\nclick \"제목\"\npress cmd+v", true);
    drop(held);
    assert!(!err, "{out}");
    let (err, out) = act(&mut mcp, "click \"저장\"\nexpect \"임시저장 완료\"", false);
    assert!(err && out.contains("not on screen"), "{out}");
    let (err, out) = act(&mut mcp, "click \"저장\"\nexpect \"임시저장 완료\"", false);
    assert!(!err, "{out}");
    let (_, tree) = mcp.call("observe", json!({"pid": pid}));
    assert!(tree.contains("제목 틀 안 제목"), "{tree}");
}
