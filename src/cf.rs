use crate::ffi::*;
use std::collections::HashMap;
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

const CHROME_CUTS_NAMES_AT_BYTES: CFIndex = 10_000;
pub const MAX_CHARS: CFIndex = CHROME_CUTS_NAMES_AT_BYTES / 3 - 33;
const LAST_CHARS: CFIndex = 300;
pub const NOT_READ: &str = "\u{2026}\u{2060}\u{2026}";

pub fn property_list(bytes: &[u8]) -> Option<Cf> {
    let data = data(bytes)?;
    Cf::owned(unsafe {
        CFPropertyListCreateWithData(
            std::ptr::null(),
            data.raw(),
            0,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        )
    })
}

pub fn file_url(path: &std::path::Path) -> Option<Cf> {
    let bytes = std::os::unix::ffi::OsStrExt::as_bytes(path.as_os_str());
    Cf::owned(unsafe {
        CFURLCreateFromFileSystemRepresentation(
            std::ptr::null(),
            bytes.as_ptr(),
            bytes.len() as CFIndex,
            false,
        )
    })
}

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

pub fn hash(a: &Cf) -> usize {
    unsafe { CFHash(a.raw()) }
}

#[derive(Default)]
pub struct Met(HashMap<usize, Vec<Cf>>);

impl Met {
    pub fn for_the_first_time(&mut self, el: &Cf) -> bool {
        let alike = self.0.entry(hash(el)).or_default();
        let new = !alike.iter().any(|known| same(known, el));
        if new {
            alike.push(el.clone());
        }
        new
    }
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

pub fn unseen(c: char) -> bool {
    matches!(c, '\u{ad}' | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{feff}')
}

pub fn same_letters(text: &str) -> String {
    match text.is_ascii() {
        true => text.to_string(),
        false => normalized(text, FORM_KC),
    }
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

fn converted(raw: CFTypeRef) -> Option<String> {
    unsafe {
        let cap = CFStringGetMaximumSizeForEncoding(CFStringGetLength(raw), UTF8) + 1;
        let mut buf = vec![0u8; cap as usize];
        CFStringGetCString(raw, buf.as_mut_ptr() as *mut c_char, cap, UTF8).then(|| {
            let end = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
            String::from_utf8_lossy(&buf[..end]).into_owned()
        })
    }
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
        let part = |location, length| {
            Cf::owned(unsafe {
                CFStringCreateWithSubstring(std::ptr::null(), raw, CFRange { location, length })
            })
            .and_then(|p| converted(p.raw()))
        };
        let end = (len - LAST_CHARS).max(cut);
        let last = unsafe { CFStringGetRangeOfComposedCharactersAtIndex(raw, end) }.location;
        let last = match last >= cut && end - last < LAST_CHARS {
            true => last,
            false => end,
        };
        let rest = part(last, len - last).unwrap_or_default();
        return part(0, cut).map(|start| format!("{start} {NOT_READ} {rest}"));
    }
    converted(raw)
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

pub fn real(value: f64) -> Option<Cf> {
    const DOUBLE: isize = 13;
    let at = &value as *const f64 as *const c_void;
    Cf::owned(unsafe { CFNumberCreate(std::ptr::null(), DOUBLE, at) })
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Clock {
    second: i32,
    minute: i32,
    hour: i32,
    day: i32,
    month: i32,
    year: i32,
    of_week: i32,
    of_year: i32,
    summer: i32,
    offset: i64,
    zone: usize,
}

unsafe extern "C" {
    fn mktime(clock: *mut Clock) -> i64;
    fn localtime_r(at: *const i64, clock: *mut Clock) -> *mut Clock;
}

const SECONDS_BEFORE_2001: f64 = 978_307_200.0;

fn clock_at(absolute: f64) -> Clock {
    let (at, mut clock) = ((absolute + SECONDS_BEFORE_2001) as i64, Clock::default());
    unsafe { localtime_r(&at, &mut clock) };
    clock
}

pub fn absolute_time(raw: CFTypeRef) -> Option<f64> {
    is_type(raw, unsafe { CFDateGetTypeID() }).then(|| unsafe { CFDateGetAbsoluteTime(raw) })
}

pub fn date_text(absolute: f64) -> String {
    let c = clock_at(absolute);
    let day = format!("{:04}-{:02}-{:02}", c.year + 1900, c.month + 1, c.day);
    match (c.hour, c.minute) {
        (0, 0) => day,
        (hour, minute) => format!("{day} {hour:02}:{minute:02}"),
    }
}

pub fn date_said(text: &str, now: Option<f64>) -> Option<f64> {
    let (day, time) = match text.trim().split_once([' ', 'T']) {
        Some((day, time)) => (day, Some(time)),
        None => (text.trim(), None),
    };
    let numbers = |s: &str, by: char| {
        s.split(by)
            .map(|p| p.parse().ok())
            .collect::<Option<Vec<i32>>>()
    };
    let &[year, month, date] = numbers(day, '-')?.as_slice() else {
        return None;
    };
    let kept = now.map(clock_at).unwrap_or_default();
    let (hour, minute) = match time.map(|t| numbers(t, ':')) {
        None => (kept.hour, kept.minute),
        Some(said) => match said?.as_slice() {
            &[hour, minute] | &[hour, minute, _] => (hour, minute),
            _ => return None,
        },
    };
    let wanted = Clock {
        minute,
        hour,
        day: date,
        month: month - 1,
        year: year - 1900,
        summer: -1,
        ..Clock::default()
    };
    let mut there = wanted;
    let at = unsafe { mktime(&mut there) } as f64 - SECONDS_BEFORE_2001;
    let same = (there.day, there.month, there.year) == (wanted.day, wanted.month, wanted.year);
    (same && (0..24).contains(&hour) && (0..60).contains(&minute)).then_some(at)
}

pub fn date(absolute: f64) -> Option<Cf> {
    Cf::owned(unsafe { CFDateCreate(std::ptr::null(), absolute) })
}

pub fn number(value: i32) -> Option<Cf> {
    Cf::owned(unsafe { CFNumberCreate(std::ptr::null(), 3, &value as *const i32 as *const c_void) })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_date_is_read_as_it_is_written_and_a_wrong_one_is_refused() {
        let noon = date_said("2027-01-05 12:30", None).unwrap();
        assert_eq!(date_text(noon), "2027-01-05 12:30");
        assert_eq!(date_said("2027-01-05T12:30:59", None), Some(noon));
        let another_day = date_said("2027-07-06", Some(noon)).unwrap();
        assert_eq!(date_text(another_day), "2027-07-06 12:30", "its time stays");
        let without_a_time = date_said("2027-07-06", None).unwrap();
        assert_eq!(date_text(without_a_time), "2027-07-06");
        for wrong in [
            "",
            "tomorrow",
            "2027-02-30",
            "2027-13-01",
            "05.01.2027",
            "2027-01-05 25:00",
            "2027-01-05 noon",
        ] {
            assert_eq!(date_said(wrong, Some(noon)), None, "{wrong}");
        }
        assert_eq!(date(noon).and_then(|d| absolute_time(d.raw())), Some(noon));
        assert_eq!(absolute_time(string("2027").raw()), None);
    }

    #[test]
    fn the_end_of_a_long_label_is_read_too() {
        let long = format!("{} 삭제", "가".repeat(5000));
        let read = as_string(string(&long).raw()).unwrap();
        assert!(
            read.starts_with("가가") && read.ends_with("가 삭제"),
            "{}",
            read.len()
        );
        assert!(read.chars().count() < 4400);
        let cut_by_chrome = "가".repeat(3333);
        let read = as_string(string(&cut_by_chrome).raw()).unwrap();
        assert!(read.contains(NOT_READ));
        let short = "가".repeat(3000);
        assert_eq!(as_string(string(&short).raw()).unwrap(), short);
        let one_cluster = format!("e{}", "\u{301}".repeat(400_000));
        let start = std::time::Instant::now();
        let read = as_string(string(&one_cluster).raw()).unwrap();
        assert!(read.contains(NOT_READ) && read.chars().count() < 4400);
        assert!(start.elapsed() < std::time::Duration::from_secs(2));
        let emoji = "👩‍👩‍👧".repeat(1200);
        assert!(
            !as_string(string(&emoji).raw())
                .unwrap()
                .contains('\u{fffd}')
        );
    }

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
        let read = text(string(APART).raw()).unwrap();
        assert!(crate::guard::risky_word(&read).is_some());
        assert_eq!(crate::agent::never_words(APART), ["삭제"]);
        assert!(crate::agent::same_text(APART, "삭제"));
        assert_eq!(
            crate::plan::parse(&format!("click \"{APART}\"")),
            crate::plan::parse("click \"삭제\"")
        );
    }
}
