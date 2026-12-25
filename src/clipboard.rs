use objc2::msg_send;
use objc2::rc::{Retained, autoreleasepool};
use objc2::runtime::{AnyClass, AnyObject};
use std::ffi::CStr;

const HARMLESS: [&str; 9] = [
    "plain-text",
    "nsstringpboardtype",
    "public.html",
    "html pasteboard",
    "public.rtf",
    "rich text format",
    "public.png",
    "public.tiff",
    "public.jpeg",
];
const MAY_BE_A_FILE: [&str; 5] = ["file", "6675726c", "promise", "public.url", "public.item"];
const SECRET: [&str; 5] = [
    "concealed",
    "transient",
    "sensitive",
    "onepassword",
    "keeweb",
];

fn why_ask(kinds: &[String]) -> Option<&'static str> {
    let any_of = |list: &[&str]| {
        kinds.iter().any(|kind| {
            let kind = kind.to_lowercase();
            list.iter().any(|k| kind.contains(k))
        })
    };
    if any_of(&SECRET) {
        return Some("paste text that a password manager marked as secret");
    }
    (!any_of(&HARMLESS) || any_of(&MAY_BE_A_FILE))
        .then_some("paste a file that was copied (a web page can upload it)")
}

fn kinds_on(board: &AnyObject) -> Vec<String> {
    unsafe {
        let types: Option<Retained<AnyObject>> = msg_send![board, types];
        let Some(types) = types else {
            return Vec::new();
        };
        let count: usize = msg_send![&*types, count];
        (0..count)
            .filter_map(|i| {
                let kind: Option<Retained<AnyObject>> = msg_send![&*types, objectAtIndex: i];
                let kind = kind?;
                let c: *const std::ffi::c_char = msg_send![&*kind, UTF8String];
                (!c.is_null()).then(|| CStr::from_ptr(c).to_string_lossy().into_owned())
            })
            .collect()
    }
}

pub fn changes() -> isize {
    autoreleasepool(|_| {
        let board: Option<Retained<AnyObject>> = AnyClass::get(c"NSPasteboard")
            .and_then(|class| unsafe { msg_send![class, generalPasteboard] });
        board.map_or(0, |b| unsafe { msg_send![&*b, changeCount] })
    })
}

pub fn needs_a_question() -> Option<&'static str> {
    autoreleasepool(|_| {
        let board: Option<Retained<AnyObject>> = AnyClass::get(c"NSPasteboard")
            .and_then(|class| unsafe { msg_send![class, generalPasteboard] });
        why_ask(&board.map(|b| kinds_on(&b)).unwrap_or_default())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(s: &CStr) -> Retained<AnyObject> {
        let class = AnyClass::get(c"NSString").unwrap();
        unsafe { msg_send![class, stringWithUTF8String: s.as_ptr()] }
    }

    fn with_kind(kind: &CStr) -> bool {
        autoreleasepool(|_| unsafe {
            let class = AnyClass::get(c"NSPasteboard").unwrap();
            let board: Retained<AnyObject> = msg_send![class, pasteboardWithUniqueName];
            let array = AnyClass::get(c"NSArray").unwrap();
            let kinds: Retained<AnyObject> = msg_send![array, arrayWithObject: &*text(kind)];
            let _: isize =
                msg_send![&*board, declareTypes: &*kinds, owner: std::ptr::null::<AnyObject>()];
            let found = why_ask(&kinds_on(&board)).is_some();
            let _: () = msg_send![&*board, releaseGlobally];
            found
        })
    }

    #[test]
    fn a_copied_file_is_told_from_copied_text() {
        assert!(with_kind(c"public.file-url"));
        assert!(with_kind(c"NSFilenamesPboardType"));
        assert!(!with_kind(c"public.utf8-plain-text"));
        assert!(!with_kind(c"public.png"));
    }

    #[test]
    fn what_plunge_cannot_name_counts_as_a_file() {
        let may = |kinds: &[&str]| {
            let kinds: Vec<String> = kinds.iter().map(|k| k.to_string()).collect();
            why_ask(&kinds).is_some()
        };
        assert!(may(&[]), "macOS may hide the kinds from plunge");
        assert!(may(&["com.example.thing"]));
        assert!(may(&[
            "public.utf16-external-plain-text",
            "public.file-url"
        ]));
        assert!(may(&[
            "CorePasteboardFlavorType 0x6675726C",
            "public.utf8-plain-text"
        ]));
        assert!(may(&["public.url", "public.utf8-plain-text"]));
        assert!(may(&[
            "public.utf8-plain-text",
            "org.nspasteboard.ConcealedType"
        ]));
        assert!(!may(&[
            "public.html",
            "public.utf8-plain-text",
            "org.chromium.source-url"
        ]));
    }
}
