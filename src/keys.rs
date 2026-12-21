use crate::ffi::*;
use crate::human;

pub const CMD: u64 = 0x10_0000;
pub const SHIFT: u64 = 0x2_0000;
pub const CTRL: u64 = 0x4_0000;
pub const ALT: u64 = 0x8_0000;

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
        "space" => 49,
        "delete" | "backspace" => 51,
        "escape" | "esc" => 53,
        "forwarddelete" => 117,
        "home" => 115,
        "end" => 119,
        "pageup" => 116,
        "pagedown" => 121,
        "left" => 123,
        "right" => 124,
        "down" => 125,
        "up" => 126,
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
pub const RETURN: u16 = 36;
pub const SPACE: u16 = 49;
pub const DELETE: u16 = 51;
pub const FORWARD_DELETE: u16 = 117;

pub fn parse(chord: &str) -> Result<(u16, u64), String> {
    let parts: Vec<String> = chord.split('+').map(|p| p.trim().to_lowercase()).collect();
    if parts.iter().any(String::is_empty) {
        return Err(format!("bad key chord {chord:?}"));
    }
    let (key, mods) = parts.split_last().ok_or("empty key")?;
    let flags = mods
        .iter()
        .map(|m| modifier(m).ok_or(format!("unknown modifier {m}")))
        .try_fold(0u64, |acc, m| m.map(|m| acc | m))?;
    let code = keycode(key).ok_or(format!("unknown key {key}"))?;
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
) -> Result<(), String> {
    unsafe {
        let ev = CGEventCreateKeyboardEvent(source, code, down);
        if ev.is_null() {
            return Err("could not create key event".into());
        }
        CGEventSetFlags(ev, flags);
        human::tag(ev);
        deliver(to, ev);
        CFRelease(ev as CFTypeRef);
    }
    Ok(())
}

pub fn write(pid: i32, text: &str) -> Result<(), String> {
    write_to(To::App(pid), text)
}

pub fn post(pid: i32, chord: &str) -> Result<(), String> {
    post_to(To::App(pid), chord)
}

pub fn write_to(to: To, text: &str) -> Result<(), String> {
    human::wait_quiet(human::Input::Keyboard)?;
    let units: Vec<u16> = text.encode_utf16().collect();
    let source = unsafe { CGEventSourceCreate(human::PRIVATE_SOURCE) };
    let result = units.chunks(16).try_for_each(|chunk| {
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

pub fn post_to(to: To, chord: &str) -> Result<(), String> {
    let (code, flags) = parse(chord)?;
    let held: Vec<(u64, u16)> = MODIFIER_KEYS
        .into_iter()
        .filter(|(f, _)| flags & f != 0)
        .collect();
    human::wait_quiet(human::Input::Keyboard)?;
    let source = unsafe { CGEventSourceCreate(human::PRIVATE_SOURCE) };
    let mut on = 0;
    let result = held
        .iter()
        .try_for_each(|(f, k)| {
            on |= f;
            send(to, source, *k, true, on)
        })
        .and_then(|_| send(to, source, code, true, flags))
        .and_then(|_| send(to, source, code, false, flags))
        .and_then(|_| {
            held.iter().rev().try_for_each(|(f, k)| {
                on &= !f;
                send(to, source, *k, false, on)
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
        assert_eq!(parse("shift+shift+a").unwrap(), (0, SHIFT));
    }
}
