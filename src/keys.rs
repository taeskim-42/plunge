use crate::ffi::*;
use crate::human;
use crate::layout::{Layout, Stroke};
use crate::main_thread;

pub const CMD: u64 = 0x10_0000;
pub const SHIFT: u64 = 0x2_0000;
pub const CTRL: u64 = 0x4_0000;
pub const ALT: u64 = 0x8_0000;

const KNOWN_KEYS: &str = "keys are one letter, digit or sign, or return, tab, space, delete, forwarddelete, escape, home, end, pageup, pagedown, up, down, left, right, f1 to f12";

fn modifier(name: &str) -> Option<u64> {
    match name {
        "cmd" | "command" | "super" | "meta" => Some(CMD),
        "shift" => Some(SHIFT),
        "ctrl" | "control" => Some(CTRL),
        "alt" | "option" | "opt" => Some(ALT),
        _ => None,
    }
}

fn keycode(name: &str) -> Option<u16> {
    let named = match name {
        "return" | "enter" => 36,
        "tab" => 48,
        "space" | "spacebar" => 49,
        "delete" | "backspace" => 51,
        "escape" | "esc" => 53,
        "forwarddelete" => 117,
        "home" => 115,
        "end" => 119,
        "pageup" | "pgup" => 116,
        "pagedown" | "pgdn" => 121,
        "left" | "arrowleft" | "leftarrow" => 123,
        "right" | "arrowright" | "rightarrow" => 124,
        "down" | "arrowdown" | "downarrow" => 125,
        "up" | "arrowup" | "uparrow" => 126,
        "f1" => 122,
        "f2" => 120,
        "f3" => 99,
        "f4" => 118,
        "f5" => 96,
        "f6" => 97,
        "f7" => 98,
        "f8" => 100,
        "f9" => 101,
        "f10" => 109,
        "f11" => 103,
        "f12" => 111,
        _ => u16::MAX,
    };
    if named != u16::MAX {
        return Some(named);
    }
    let chars = "asdfhgzxcv\u{0}bqweryt123465=97-80]ou[ip\u{0}lj'k;\\,/nm.";
    let mut it = name.chars();
    match (it.next(), it.next()) {
        (Some(c), None) => chars.chars().position(|k| k == c).map(|i| i as u16),
        _ => None,
    }
}

pub const V: u16 = 9;
pub const A: u16 = 0;
pub const RETURN: u16 = 36;
pub const TAB: u16 = 48;
pub const SPACE: u16 = 49;
pub const DELETE: u16 = 51;
pub const FORWARD_DELETE: u16 = 117;

pub fn moves_the_page(code: u16) -> bool {
    const MOVES: [u16; 9] = [SPACE, 115, 116, 119, 121, 123, 124, 125, 126];
    MOVES.contains(&code)
}

fn typed_key(chord: &str) -> Option<char> {
    let key = chord.rsplit('+').next()?.trim().to_lowercase();
    let mut it = key.chars();
    it.next().filter(|_| it.next().is_none())
}

pub fn stroke(chord: &str) -> Result<Stroke, String> {
    let (code, flags) = parse(chord)?;
    let as_is = Stroke {
        code,
        flags,
        text: None,
    };
    let Some(key) = typed_key(chord) else {
        return Ok(as_is);
    };
    let on_this_keyboard = move || {
        let layout = Layout::current()?;
        Some((layout.stroke(key, code, flags), layout.name()))
    };
    let looked = main_thread::run_there(on_this_keyboard).map_err(
        |_| "plunge could not read the keyboard layout in time, so nothing was pressed; try again",
    )?;
    let Some((there, name)) = looked.flatten() else {
        return Ok(as_is);
    };
    there.ok_or_else(|| {
        format!(
            "the keyboard layout in use ({name}) has no plain {key:?} key, so apps here use another shortcut than {chord}; nothing was pressed. Click the button or menu item instead"
        )
    })
}

pub fn parse(chord: &str) -> Result<(u16, u64), String> {
    let parts: Vec<String> = chord.split('+').map(|p| p.trim().to_lowercase()).collect();
    if parts.iter().any(String::is_empty) {
        return Err(format!("bad key chord {chord:?}"));
    }
    let (key, mods) = parts.split_last().ok_or("empty key")?;
    let flags = mods
        .iter()
        .map(|m| modifier(m).ok_or(format!("unknown modifier {m}; use cmd, shift, ctrl or alt")))
        .try_fold(0u64, |acc, m| match m? {
            m if acc & m != 0 => Err("that key chord names a modifier twice".to_string()),
            m => Ok(acc | m),
        })?;
    let code = keycode(key).ok_or(format!("unknown key {key}; {KNOWN_KEYS}"))?;
    Ok((code, flags))
}

const MODIFIER_KEYS: [(u64, u16); 4] = [(CMD, 55), (SHIFT, 56), (ALT, 58), (CTRL, 59)];

#[derive(Clone, Copy)]
pub enum To {
    App(i32),
    Front,
}

unsafe fn deliver(to: To, ev: CGEventRef) {
    match to {
        To::App(pid) => unsafe { CGEventPostToPid(pid, ev) },
        To::Front => unsafe { CGEventPost(0, ev) },
    }
}

fn send(
    to: To,
    source: *mut std::ffi::c_void,
    code: u16,
    down: bool,
    flags: u64,
    text: Option<char>,
) -> Result<(), String> {
    unsafe {
        let ev = CGEventCreateKeyboardEvent(source, code, down);
        if ev.is_null() {
            return Err("could not create key event".into());
        }
        CGEventSetFlags(ev, flags);
        if let Some(c) = text {
            let mut units = [0u16; 2];
            let units = c.encode_utf16(&mut units);
            CGEventKeyboardSetUnicodeString(ev, units.len(), units.as_ptr());
        }
        human::tag(ev);
        deliver(to, ev);
        CFRelease(ev as CFTypeRef);
    }
    Ok(())
}

pub fn write(pid: i32, text: &str) -> Result<(), String> {
    write_to(To::App(pid), text)
}

pub fn post(pid: i32, stroke: Stroke) -> Result<(), String> {
    post_to(To::App(pid), stroke)
}

const PIECE: usize = 16;

pub fn is_break(c: char) -> bool {
    matches!(c, '\n' | '\r' | '\t')
}

pub fn pieces(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut piece = String::new();
    for c in text.chars() {
        let used: usize = piece.chars().map(char::len_utf16).sum();
        if used + c.len_utf16() > PIECE {
            let carried = match is_break(c) && piece.chars().count() > 1 {
                true => piece.pop(),
                false => None,
            };
            out.push(std::mem::take(&mut piece));
            piece.extend(carried);
        }
        piece.push(c);
    }
    if !piece.is_empty() {
        out.push(piece);
    }
    out
}

pub fn write_to(to: To, text: &str) -> Result<(), String> {
    let pieces: Vec<Vec<u16>> = pieces(text)
        .iter()
        .map(|p| p.encode_utf16().collect())
        .collect();
    let source = unsafe { CGEventSourceCreate(human::PRIVATE_SOURCE) };
    let result = pieces.iter().try_for_each(|chunk| {
        [true, false].into_iter().try_for_each(|down| unsafe {
            let ev = CGEventCreateKeyboardEvent(source, 0, down);
            if ev.is_null() {
                return Err("could not create key event".to_string());
            }
            CGEventKeyboardSetUnicodeString(ev, chunk.len(), chunk.as_ptr());
            human::tag(ev);
            deliver(to, ev);
            CFRelease(ev as CFTypeRef);
            Ok(())
        })
    });
    if !source.is_null() {
        unsafe { CFRelease(source as CFTypeRef) };
    }
    result
}

pub fn post_to(to: To, stroke: Stroke) -> Result<(), String> {
    let Stroke { code, flags, text } = stroke;
    let held: Vec<(u64, u16)> = MODIFIER_KEYS
        .into_iter()
        .filter(|(f, _)| flags & f != 0)
        .collect();
    let source = unsafe { CGEventSourceCreate(human::PRIVATE_SOURCE) };
    let mut on = 0;
    let result = held
        .iter()
        .try_for_each(|(f, k)| {
            on |= f;
            send(to, source, *k, true, on, None)
        })
        .and_then(|_| send(to, source, code, true, flags, text))
        .and_then(|_| send(to, source, code, false, flags, text))
        .and_then(|_| {
            held.iter().rev().try_for_each(|(f, k)| {
                on &= !f;
                send(to, source, *k, false, on, None)
            })
        });
    if !source.is_null() {
        unsafe { CFRelease(source as CFTypeRef) };
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_names_of_other_tools_are_known_and_an_unknown_one_is_answered_with_the_list() {
        let same = |a: &str, b: &str| assert_eq!(parse(a).unwrap(), parse(b).unwrap(), "{a}");
        for (theirs, ours) in [
            ("ArrowDown", "down"),
            ("ArrowLeft", "left"),
            ("Enter", "return"),
            ("Meta+A", "cmd+a"),
            ("Control+Shift+Tab", "ctrl+shift+tab"),
            ("PageDown", "pagedown"),
            ("pgdn", "pagedown"),
            ("Option+Backspace", "alt+delete"),
        ] {
            same(theirs, ours);
        }
        assert!(parse("printscreen").unwrap_err().contains("f1 to f12"));
        assert!(
            parse("win+a")
                .unwrap_err()
                .contains("use cmd, shift, ctrl or alt")
        );
    }

    #[test]
    fn a_chord_cannot_fill_the_question_with_repeated_modifiers() {
        assert!(parse(&format!("{}return", "cmd+".repeat(2_000))).is_err());
        assert!(parse("cmd+command+a").is_err());
        assert!(parse("cmd+shift+alt+ctrl+a").is_ok());
    }

    #[test]
    fn written_text_is_cut_where_nothing_turns_into_a_key() {
        for text in [
            "0123456789abcdef\nrest of the text\nand more lines here\n",
            "가나다라마바사아자차카타파하거너\n다음 줄",
            "0123456789abcde😀 and 😀😀😀😀😀😀😀😀😀\nlast",
        ] {
            let cut = pieces(text);
            assert_eq!(cut.concat(), text);
            assert!(cut.iter().all(|p| p.encode_utf16().count() <= PIECE));
            assert!(cut.iter().all(|p| !p.starts_with(is_break)), "{cut:?}");
        }
        assert!(pieces("\nfirst")[0].starts_with(is_break));
        assert!(
            pieces(&"\n".repeat(40))
                .iter()
                .any(|p| p.starts_with(is_break))
        );
        assert!(pieces("").is_empty());
    }

    #[test]
    fn chords() {
        assert_eq!(parse("Return").unwrap(), (36, 0));
        assert_eq!(parse("cmd+a").unwrap(), (0, CMD));
        assert_eq!(parse("cmd+v").unwrap(), (V, CMD));
        assert_eq!(parse("cmd+shift+t").unwrap(), (17, CMD | SHIFT));
        assert_eq!(parse("ctrl+Tab").unwrap(), (48, CTRL));
        assert_eq!(parse("ctrl+F2").unwrap(), (120, CTRL));
        assert!(parse("hyper+x").is_err());
        assert!(parse("return+").is_err());
        assert!(parse("+return").is_err());
        assert!(parse("shift+shift+a").is_err());
    }
}
