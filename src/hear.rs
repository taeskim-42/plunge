use crate::hud::KeyIsDown;
use crate::voice::MayListen;
use std::ffi::{CStr, CString, c_char, c_void};
use std::path::Path;

#[derive(Debug, Clone, PartialEq)]
pub enum Said {
    Listening,
    Partly(String),
    Heard(String),
    NoWords,
    Failed(String),
}

pub enum Sound<'a> {
    Microphone(KeyIsDown, MayListen),
    File { path: &'a Path, at_its_speed: bool },
}

const NEEDS_A_NEWER_MAC: &str = "understanding speech on this Mac itself needs macOS 26 or newer, and plunge sends no sound anywhere else, so it cannot listen here";

type Tell = Box<dyn FnMut(Said) + Send>;
type Say = extern "C" fn(*mut c_void, i32, *const c_char);

#[cfg(has_ears)]
unsafe extern "C" {
    fn plunge_hear_open(
        locale: *const c_char,
        file: *const c_char,
        at_its_speed: bool,
        say: Say,
        to: *mut c_void,
    ) -> *mut c_void;
    fn plunge_hear_finish(ear: *mut c_void);
    fn plunge_hear_drop(ear: *mut c_void);
    fn plunge_hear_prepare(
        locale: *const c_char,
        with_microphone: bool,
        may_download: bool,
        say: Say,
        to: *mut c_void,
    ) -> bool;
}

#[cfg(not(has_ears))]
mod without_ears {
    use super::*;
    pub unsafe fn plunge_hear_open(
        _: *const c_char,
        _: *const c_char,
        _: bool,
        _: Say,
        _: *mut c_void,
    ) -> *mut c_void {
        std::ptr::null_mut()
    }
    pub unsafe fn plunge_hear_finish(_: *mut c_void) {}
    pub unsafe fn plunge_hear_drop(_: *mut c_void) {}
    pub unsafe fn plunge_hear_prepare(
        _: *const c_char,
        _: bool,
        _: bool,
        _: Say,
        _: *mut c_void,
    ) -> bool {
        false
    }
}
#[cfg(not(has_ears))]
use without_ears::*;

fn told(kind: i32, text: String) -> Option<Said> {
    Some(match kind {
        0 => Said::Partly(text),
        1 if text.trim().is_empty() => Said::NoWords,
        1 => Said::Heard(text.trim().to_string()),
        2 => Said::Failed(format!("macOS could not understand it: {text}")),
        3 => Said::Failed(format!(
            "macOS does not understand {text} on this Mac itself, and plunge sends no sound anywhere else; name another language with --locale, for example --locale en-US"
        )),
        4 => Said::Failed(format!(
            "macOS has not downloaded its speech model for {text} yet; plunge listen --download fetches it from Apple (no sound is sent)"
        )),
        5 => Said::Failed("this Mac has no microphone".into()),
        6 => Said::Failed("the microphone is not allowed for plunge or the program that started it (System Settings > Privacy & Security > Microphone)".into()),
        7 => Said::Listening,
        _ => return None,
    })
}

extern "C" fn say(to: *mut c_void, kind: i32, text: *const c_char) {
    let tell = to.cast::<Tell>();
    let text = unsafe { CStr::from_ptr(text) }
        .to_string_lossy()
        .into_owned();
    match told(kind, text) {
        Some(said) => unsafe { (*tell)(said) },
        None => drop(unsafe { Box::from_raw(tell) }),
    }
}

fn c(text: &str) -> Result<CString, String> {
    CString::new(text).map_err(|_| "a name with a zero byte in it".to_string())
}

fn or_null(text: &Option<CString>) -> *const c_char {
    text.as_ref().map_or(std::ptr::null(), |t| t.as_ptr())
}

fn handed_over(tell: impl FnMut(Said) + Send + 'static) -> *mut Tell {
    Box::into_raw(Box::new(Box::new(tell)))
}

pub struct Ear(*mut c_void);

unsafe impl Send for Ear {}

impl Ear {
    pub fn open(
        sound: Sound,
        locale: Option<&str>,
        tell: impl FnMut(Said) + Send + 'static,
    ) -> Result<Ear, String> {
        let locale = locale.map(c).transpose()?;
        let (file, at_its_speed) = match sound {
            Sound::Microphone(..) => (None, false),
            Sound::File { path, at_its_speed } => (Some(c(&path.to_string_lossy())?), at_its_speed),
        };
        let to = handed_over(tell);
        let (locale, file) = (or_null(&locale), or_null(&file));
        let ear = unsafe { plunge_hear_open(locale, file, at_its_speed, say, to.cast()) };
        if ear.is_null() {
            drop(unsafe { Box::from_raw(to) });
            return Err(NEEDS_A_NEWER_MAC.into());
        }
        Ok(Ear(ear))
    }

    pub fn finish(&self) {
        unsafe { plunge_hear_finish(self.0) }
    }
}

impl Drop for Ear {
    fn drop(&mut self) {
        unsafe { plunge_hear_drop(self.0) }
    }
}

pub enum Prepare {
    ToListen(MayListen),
    ForFiles,
    Download,
}

pub fn prepare(
    what: Prepare,
    locale: Option<&str>,
    tell: impl FnMut(Said) + Send + 'static,
) -> Result<(), String> {
    let locale = locale.map(c).transpose()?;
    let to = handed_over(tell);
    let microphone = matches!(what, Prepare::ToListen(_));
    let download = matches!(what, Prepare::Download);
    let begun =
        unsafe { plunge_hear_prepare(or_null(&locale), microphone, download, say, to.cast()) };
    if !begun {
        drop(unsafe { Box::from_raw(to) });
        return Err(NEEDS_A_NEWER_MAC.into());
    }
    Ok(())
}
