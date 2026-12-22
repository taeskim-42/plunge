use crate::ffi::*;
use std::ffi::{c_char, c_void};

const FORM_D: CFIndex = 0;
const FORM_C: CFIndex = 2;
const FORM_KC: CFIndex = 3;

pub struct Cf(CFTypeRef);

impl Cf {
    pub fn owned(raw: CFTypeRef) -> Option<Cf> {
        (!raw.is_null()).then(|| Cf(raw))
    }

    pub fn retained(raw: CFTypeRef) -> Option<Cf> {
        (!raw.is_null()).then(|| unsafe { Cf(CFRetain(raw)) })
    }

    pub fn raw(&self) -> CFTypeRef {
        self.0
    }
}

impl Clone for Cf {
    fn clone(&self) -> Self {
        unsafe { Cf(CFRetain(self.0)) }
    }
}

impl Drop for Cf {
    fn drop(&mut self) {
        unsafe { CFRelease(self.0) }
    }
}

const MAX_CHARS: CFIndex = 4000;

pub fn string(s: &str) -> Cf {
    let raw = unsafe {
        CFStringCreateWithBytes(
            std::ptr::null(),
            s.as_ptr(),
            s.len() as CFIndex,
            UTF8,
            false,
        )
    };
    Cf::owned(raw).unwrap_or_else(|| {
        let empty =
            unsafe { CFStringCreateWithBytes(std::ptr::null(), "".as_ptr(), 0, UTF8, false) };
        Cf::owned(empty).expect("CoreFoundation could not allocate a string")
    })
}

pub fn same(a: &Cf, b: &Cf) -> bool {
    unsafe { CFEqual(a.raw(), b.raw()) }
}

pub fn is_element(raw: CFTypeRef) -> bool {
    is_type(raw, unsafe { AXUIElementGetTypeID() })
}

pub fn url_string(raw: CFTypeRef) -> Option<String> {
    if is_type(raw, unsafe { CFURLGetTypeID() }) {
        return as_string(unsafe { CFURLGetString(raw) });
    }
    as_string(raw)
}

pub fn is_type(raw: CFTypeRef, id: CFTypeID) -> bool {
    !raw.is_null() && unsafe { CFGetTypeID(raw) } == id
}

fn decomposed(c: char) -> bool {
    matches!(c, '\u{300}'..='\u{36f}' | '\u{1100}'..='\u{11ff}' | '\u{3099}' | '\u{309a}')
}

pub fn composed(text: String) -> String {
    if !text.contains(decomposed) {
        return text;
    }
    normalized(&text, FORM_C)
}

fn normalized(text: &str, form: CFIndex) -> String {
    let source = string(text);
    Cf::owned(unsafe { CFStringCreateMutableCopy(std::ptr::null(), 0, source.raw()) })
        .and_then(|copy| {
            unsafe { CFStringNormalize(copy.raw(), form) };
            as_string(copy.raw())
        })
        .unwrap_or_else(|| text.to_string())
}

pub fn joins(c: char) -> bool {
    decomposed(c)
}

fn unseen(c: char) -> bool {
    matches!(c, '\u{ad}' | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{feff}')
}

pub fn compatible(text: &str) -> String {
    let shown: String = text.chars().filter(|c| !unseen(*c)).collect();
    match shown.is_ascii() {
        true => shown,
        false => normalized(&shown, FORM_KC),
    }
}

pub fn fold(text: &str) -> String {
    let lower = compatible(text).to_lowercase();
    if lower.is_ascii() {
        return lower;
    }
    let bare: String = normalized(&lower, FORM_D)
        .chars()
        .filter(|c| !matches!(c, '\u{300}'..='\u{36f}'))
        .collect();
    normalized(&bare, FORM_C)
}

pub fn text(raw: CFTypeRef) -> Option<String> {
    as_string(raw).map(composed)
}

pub fn as_string(raw: CFTypeRef) -> Option<String> {
    if !is_type(raw, unsafe { CFStringGetTypeID() }) {
        return None;
    }
    let len = unsafe { CFStringGetLength(raw) };
    if len > MAX_CHARS {
        let edge = unsafe { CFStringGetRangeOfComposedCharactersAtIndex(raw, MAX_CHARS) };
        let cut = if edge.location > 0 && edge.location <= MAX_CHARS {
            edge.location
        } else {
            MAX_CHARS
        };
        let part = Cf::owned(unsafe {
            CFStringCreateWithSubstring(
                std::ptr::null(),
                raw,
                CFRange {
                    location: 0,
                    length: cut,
                },
            )
        })?;
        return as_string(part.raw());
    }
    unsafe {
        let cap = CFStringGetMaximumSizeForEncoding(len, UTF8) + 1;
        let mut buf = vec![0u8; cap as usize];
        CFStringGetCString(raw, buf.as_mut_ptr() as *mut c_char, cap, UTF8).then(|| {
            let end = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
            String::from_utf8_lossy(&buf[..end]).into_owned()
        })
    }
}

pub fn as_bool(raw: CFTypeRef) -> Option<bool> {
    is_type(raw, unsafe { CFBooleanGetTypeID() }).then(|| unsafe { CFBooleanGetValue(raw) })
}

pub fn items(raw: CFTypeRef) -> Vec<CFTypeRef> {
    if !is_type(raw, unsafe { CFArrayGetTypeID() }) {
        return Vec::new();
    }
    unsafe {
        (0..CFArrayGetCount(raw))
            .map(|i| CFArrayGetValueAtIndex(raw, i))
            .collect()
    }
}

pub fn array(values: &[&Cf]) -> Option<Cf> {
    let raws: Vec<CFTypeRef> = values.iter().map(|v| v.raw()).collect();
    Cf::owned(unsafe {
        CFArrayCreate(
            std::ptr::null(),
            raws.as_ptr(),
            raws.len() as CFIndex,
            &kCFTypeArrayCallBacks as *const c_void,
        )
    })
}

fn ax_value<T: Default>(raw: CFTypeRef, kind: u32) -> Option<T> {
    if !is_type(raw, unsafe { AXValueGetTypeID() }) {
        return None;
    }
    let mut out = T::default();
    unsafe { AXValueGetValue(raw, kind, &mut out as *mut T as *mut c_void) }.then_some(out)
}

pub fn point(raw: CFTypeRef) -> Option<CGPoint> {
    ax_value(raw, AX_VALUE_CGPOINT)
}

pub fn size(raw: CFTypeRef) -> Option<CGSize> {
    ax_value(raw, AX_VALUE_CGSIZE)
}

pub fn dict(pairs: &[(CFTypeRef, CFTypeRef)]) -> Option<Cf> {
    let keys: Vec<CFTypeRef> = pairs.iter().map(|p| p.0).collect();
    let values: Vec<CFTypeRef> = pairs.iter().map(|p| p.1).collect();
    Cf::owned(unsafe {
        CFDictionaryCreate(
            std::ptr::null(),
            keys.as_ptr(),
            values.as_ptr(),
            keys.len() as CFIndex,
            &kCFTypeDictionaryKeyCallBacks as *const c_void,
            &kCFTypeDictionaryValueCallBacks as *const c_void,
        )
    })
}

pub fn dict_get(dict: CFTypeRef, key: CFTypeRef) -> CFTypeRef {
    if !is_type(dict, unsafe { CFDictionaryGetTypeID() }) {
        return std::ptr::null();
    }
    unsafe { CFDictionaryGetValue(dict, key) }
}

pub fn data(bytes: &[u8]) -> Option<Cf> {
    Cf::owned(unsafe { CFDataCreate(std::ptr::null(), bytes.as_ptr(), bytes.len() as CFIndex) })
}

pub fn data_bytes(raw: CFTypeRef) -> Option<Vec<u8>> {
    if !is_type(raw, unsafe { CFDataGetTypeID() }) {
        return None;
    }
    let len = unsafe { CFDataGetLength(raw) };
    if len == 0 {
        return Some(Vec::new());
    }
    let ptr = unsafe { CFDataGetBytePtr(raw) };
    if len < 0 || (len > 0 && ptr.is_null()) {
        return None;
    }
    Some(unsafe { std::slice::from_raw_parts(ptr, len as usize) }.to_vec())
}

pub fn number_f64(raw: CFTypeRef) -> Option<f64> {
    let mut value: f64 = 0.0;
    (is_type(raw, unsafe { CFNumberGetTypeID() })
        && unsafe { CFNumberGetValue(raw, 13, &mut value as *mut f64 as *mut c_void) })
    .then_some(value)
}

pub fn number_u32(raw: CFTypeRef) -> Option<u32> {
    let mut value: i64 = 0;
    (is_type(raw, unsafe { CFNumberGetTypeID() })
        && unsafe { CFNumberGetValue(raw, 4, &mut value as *mut i64 as *mut c_void) })
    .then_some(value as u32)
}

pub fn number(value: i32) -> Option<Cf> {
    Cf::owned(unsafe { CFNumberCreate(std::ptr::null(), 3, &value as *const i32 as *const c_void) })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn null_is_not_owned() {
        assert!(Cf::owned(std::ptr::null()).is_none());
        assert!(Cf::retained(std::ptr::null()).is_none());
    }

    const APART: &str = "\u{1109}\u{1161}\u{11a8}\u{110c}\u{1166}";

    #[test]
    fn screen_text_in_separate_letters_reads_like_any_other() {
        assert_ne!(APART, "삭제");
        assert_eq!(text(string(APART).raw()).as_deref(), Some("삭제"));
        assert_eq!(composed("cafe\u{301} 가 a".into()), "café 가 a");
        assert_eq!(composed("발행 plain".into()), "발행 plain");
        assert!(crate::guard::risky_text(
            &text(string(APART).raw()).unwrap()
        ));
        assert_eq!(crate::agent::never_words(APART), ["삭제"]);
        assert!(crate::agent::same_text(APART, "삭제"));
        assert_eq!(
            crate::plan::parse(&format!("click \"{APART}\"")),
            crate::plan::parse("click \"삭제\"")
        );
    }
}
