use crate::cf::{self, Cf};
use crate::ffi::*;
use crate::keys::{ALT, CMD, CTRL, SHIFT};
use std::ffi::c_void;

#[link(name = "Carbon", kind = "framework")]
unsafe extern "C" {
    static kTISPropertyUnicodeKeyLayoutData: CFTypeRef;
    static kTISPropertyLocalizedName: CFTypeRef;
    fn TISCopyCurrentKeyboardLayoutInputSource() -> CFTypeRef;
    fn TISGetInputSourceProperty(source: CFTypeRef, key: CFTypeRef) -> CFTypeRef;
    fn LMGetKbdType() -> u8;
    fn UCKeyTranslate(
        layout: *const c_void,
        code: u16,
        action: u16,
        modifiers: u32,
        keyboard: u32,
        options: u32,
        dead: *mut u32,
        max: usize,
        len: *mut usize,
        out: *mut u16,
    ) -> i32;
}

unsafe extern "C" {
    fn pthread_main_np() -> i32;
}

const DISPLAY: u16 = 3;
const NO_DEAD_KEYS: u32 = 1;
const CMD_DOWN: u32 = 1;
const LAST_CODE: u16 = 50;
const LEVELS: [(u32, u64); 4] = [(0, 0), (2, SHIFT), (8, ALT), (10, SHIFT | ALT)];

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Stroke {
    pub code: u16,
    pub flags: u64,
    pub text: Option<char>,
}

pub struct Layout(Cf);

impl Layout {
    pub fn current() -> Option<Layout> {
        if unsafe { pthread_main_np() } == 0 {
            return None;
        }
        unsafe { CFRunLoopRunInMode(kCFRunLoopDefaultMode, 0.01, false) };
        Cf::owned(unsafe { TISCopyCurrentKeyboardLayoutInputSource() }).map(Layout)
    }

    pub fn name(&self) -> String {
        let name = unsafe { TISGetInputSourceProperty(self.0.raw(), kTISPropertyLocalizedName) };
        cf::as_string(name).unwrap_or_else(|| "unknown".into())
    }

    fn typed(&self, code: u16, modifiers: u32) -> Option<char> {
        let mut out = [0u16; 4];
        let (mut dead, mut len) = (0u32, 0usize);
        let err = unsafe {
            let data = TISGetInputSourceProperty(self.0.raw(), kTISPropertyUnicodeKeyLayoutData);
            if data.is_null() {
                return None;
            }
            UCKeyTranslate(
                CFDataGetBytePtr(data) as *const c_void,
                code,
                DISPLAY,
                modifiers,
                LMGetKbdType() as u32,
                NO_DEAD_KEYS,
                &mut dead,
                out.len(),
                &mut len,
                out.as_mut_ptr(),
            )
        };
        match (err, len) {
            (0, 1) => char::from_u32(out[0] as u32),
            _ => None,
        }
    }

    pub fn stroke(&self, key: char, us_code: u16, flags: u64) -> Option<Stroke> {
        place(key, us_code, flags, |code, down| self.typed(code, down))
    }
}

fn search(typed: &impl Fn(u16, u32) -> Option<char>, key: char, base: u32) -> Option<(u16, u64)> {
    LEVELS.iter().find_map(|(down, extra)| {
        (0..=LAST_CODE)
            .find(|code| typed(*code, base | down) == Some(key))
            .map(|code| (code, *extra))
    })
}

fn place(
    key: char,
    us_code: u16,
    flags: u64,
    typed: impl Fn(u16, u32) -> Option<char>,
) -> Option<Stroke> {
    let shortcut = flags & (CMD | CTRL | ALT) != 0;
    let base = match flags & CMD != 0 {
        true => CMD_DOWN,
        false => 0,
    };
    let at = |code, flags, text| Some(Stroke { code, flags, text });
    match search(&typed, key, base) {
        Some((code, extra)) if extra & !flags == 0 => at(code, flags, None),
        Some((code, SHIFT)) if !shortcut => at(code, flags | SHIFT, None),
        _ if !shortcut => at(us_code, flags, (flags & SHIFT == 0).then_some(key)),
        Some(_) if key.is_ascii_digit() => at(us_code, flags, None),
        Some(_) => None,
        None => search(&typed, 'a', base).is_none().then_some(Stroke {
            code: us_code,
            flags,
            text: None,
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keys;

    unsafe extern "C" {
        static kTISPropertyInputSourceID: CFTypeRef;
        fn TISCreateInputSourceList(filter: CFTypeRef, all: bool) -> CFTypeRef;
    }

    fn layout(id: &str) -> Layout {
        let all = Cf::owned(unsafe { TISCreateInputSourceList(std::ptr::null(), true) }).unwrap();
        let wanted = format!("com.apple.keylayout.{id}");
        cf::items(all.raw())
            .into_iter()
            .find(|s| {
                let got = unsafe { TISGetInputSourceProperty(*s, kTISPropertyInputSourceID) };
                cf::as_string(got).as_deref() == Some(&wanted)
            })
            .and_then(Cf::retained)
            .map(Layout)
            .unwrap_or_else(|| panic!("{id} is not on this Mac"))
    }

    fn press(on: &Layout, chord: &str) -> Option<Stroke> {
        let (code, flags) = keys::parse(chord).unwrap();
        on.stroke(chord.chars().last().unwrap(), code, flags)
    }

    #[test]
    fn real_layouts_pass_on_the_main_thread() {
        let out = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["layout::tests::on_main", "--ignored", "--test-threads=1"])
            .output()
            .unwrap();
        let text = String::from_utf8_lossy(&out.stdout);
        assert!(out.status.success() && text.contains("3 passed"), "{text}");
    }

    #[test]
    #[ignore = "started by real_layouts_pass_on_the_main_thread"]
    fn on_main_chords_land_on_the_right_key_of_each_layout() {
        let code = |id: &str, chord: &str| press(&layout(id), chord).map(|s| (s.code, s.flags));
        for chord in ["cmd+a", "cmd+q", "cmd+[", "cmd+shift+t", "cmd+1", "/"] {
            let us = keys::parse(chord).unwrap();
            assert_eq!(code("US", chord), Some(us), "{chord}");
            assert_eq!(code("ABC", chord), Some(us), "{chord}");
        }
        assert_eq!(code("French", "cmd+a"), Some((12, CMD)));
        assert_eq!(code("French", "cmd+q"), Some((0, CMD)));
        assert_eq!(code("French", "cmd+w"), Some((6, CMD)));
        assert_eq!(code("French", "cmd+1"), Some((18, CMD)));
        assert_eq!(code("German", "cmd+z"), Some((16, CMD)));
        assert_eq!(code("German", "cmd+shift+z"), Some((16, CMD | SHIFT)));
        assert_eq!(code("Spanish-ISO", "cmd+v"), Some((9, CMD)));
        assert_eq!(code("Spanish-ISO", "/"), Some((26, SHIFT)));
        assert_eq!(code("2SetHangul", "cmd+v"), Some((9, CMD)));
        assert_eq!(code("Russian", "cmd+c"), Some((8, CMD)));
    }

    #[test]
    #[ignore = "started by real_layouts_pass_on_the_main_thread"]
    fn on_main_a_shortcut_the_layout_cannot_type_is_refused() {
        assert_eq!(press(&layout("Spanish-ISO"), "cmd+["), None);
        assert_eq!(press(&layout("German"), "cmd+["), None);
    }

    #[test]
    #[ignore = "started by real_layouts_pass_on_the_main_thread"]
    fn on_main_a_single_key_a_layout_lacks_is_sent_as_text() {
        let on_hangul = press(&layout("2SetHangul"), "j").unwrap();
        assert_eq!(
            on_hangul,
            Stroke {
                code: 38,
                flags: 0,
                text: Some('j')
            }
        );
    }
}
