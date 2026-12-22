use crate::cf::{self, Cf};
use crate::ffi::*;
use crate::sys;
use block2::RcBlock;
use objc2::msg_send;
use objc2::rc::{Allocated, Retained, autoreleasepool};
use objc2::runtime::{AnyClass, AnyObject, Bool};
use std::sync::mpsc;
use std::time::{Duration, Instant};

#[link(name = "Speech", kind = "framework")]
unsafe extern "C" {}

#[link(name = "AVFoundation", kind = "framework")]
unsafe extern "C" {
    static AVMediaTypeAudio: *const AnyObject;
    static AVFormatIDKey: *const AnyObject;
    static AVSampleRateKey: *const AnyObject;
    static AVNumberOfChannelsKey: *const AnyObject;
    static AVLinearPCMBitDepthKey: *const AnyObject;
}

unsafe extern "C" {
    fn pipe(fds: *mut i32) -> i32;
    fn close(fd: i32) -> i32;
}

const AUTHORIZED: isize = 3;
const LINEAR_PCM: u32 = 0x6C70_636D;
const SPEAKING_DB: f32 = -38.0;
const QUIET_DB: f32 = -45.0;
const QUIET_FOR: Duration = Duration::from_millis(900);
const LONGEST: Duration = Duration::from_secs(15);
const NOBODY_SPOKE: Duration = Duration::from_secs(8);
const ANSWER_WAIT: Duration = Duration::from_secs(60);

fn class(name: &std::ffi::CStr) -> Result<&'static AnyClass, String> {
    AnyClass::get(name)
        .ok_or_else(|| format!("{} is not available on this Mac", name.to_string_lossy()))
}

fn wait_for<T>(rx: &mpsc::Receiver<T>, limit: Duration) -> Result<T, String> {
    let start = Instant::now();
    loop {
        unsafe { CFRunLoopRunInMode(kCFRunLoopDefaultMode, 0.05, true) };
        if let Ok(v) = rx.try_recv() {
            return Ok(v);
        }
        if sys::cancelled() {
            return Err("stopped by the user".into());
        }
        if start.elapsed() > limit {
            return Err("no answer from macOS in time".into());
        }
    }
}

fn file_url(path: &str) -> Result<Retained<AnyObject>, String> {
    let ns_url = class(c"NSURL")?;
    let text = cf::string(path);
    let url: Option<Retained<AnyObject>> =
        unsafe { msg_send![ns_url, fileURLWithPath: text.raw() as *const AnyObject] };
    url.ok_or_else(|| "could not make a file URL".to_string())
}

fn allow_speech() -> Result<(), String> {
    let recognizer = class(c"SFSpeechRecognizer")?;
    let status: isize = unsafe { msg_send![recognizer, authorizationStatus] };
    if status == AUTHORIZED {
        return Ok(());
    }
    let (tx, rx) = mpsc::channel::<isize>();
    let reply = RcBlock::new(move |status: isize| {
        let _ = tx.send(status);
    });
    unsafe {
        let _: () = msg_send![recognizer, requestAuthorization: &*reply];
    }
    match wait_for(&rx, ANSWER_WAIT)? {
        AUTHORIZED => Ok(()),
        _ => Err("speech recognition is not allowed for plunge (System Settings > Privacy & Security > Speech Recognition)".into()),
    }
}

fn allow_microphone() -> Result<(), String> {
    let device = class(c"AVCaptureDevice")?;
    let audio = unsafe { AVMediaTypeAudio };
    let status: isize = unsafe { msg_send![device, authorizationStatusForMediaType: audio] };
    if status == AUTHORIZED {
        return Ok(());
    }
    let (tx, rx) = mpsc::channel::<bool>();
    let reply = RcBlock::new(move |granted: Bool| {
        let _ = tx.send(granted.as_bool());
    });
    unsafe {
        let _: () = msg_send![device, requestAccessForMediaType: audio, completionHandler: &*reply];
    }
    match wait_for(&rx, ANSWER_WAIT)? {
        true => Ok(()),
        false => Err("the microphone is not allowed for plunge (System Settings > Privacy & Security > Microphone)".into()),
    }
}

fn record(path: &str) -> Result<(), String> {
    allow_microphone()?;
    let url = file_url(path)?;
    let numbers = [
        cf::number(LINEAR_PCM as i32),
        cf::number(16000),
        cf::number(1),
        cf::number(16),
    ];
    let numbers: Vec<Cf> = numbers
        .into_iter()
        .collect::<Option<_>>()
        .ok_or("could not build the recording settings")?;
    let keys = unsafe {
        [
            AVFormatIDKey,
            AVSampleRateKey,
            AVNumberOfChannelsKey,
            AVLinearPCMBitDepthKey,
        ]
    };
    let pairs: Vec<(CFTypeRef, CFTypeRef)> = keys
        .iter()
        .zip(&numbers)
        .map(|(k, v)| (*k as CFTypeRef, v.raw()))
        .collect();
    let settings = cf::dict(&pairs).ok_or("could not build the recording settings")?;
    let recorder_class = class(c"AVAudioRecorder")?;
    let recorder: Option<Retained<AnyObject>> = unsafe {
        let made: Allocated<AnyObject> = msg_send![recorder_class, alloc];
        msg_send![made, initWithURL: &*url, settings: settings.raw() as *const AnyObject, error: std::ptr::null_mut::<*mut AnyObject>()]
    };
    let recorder = recorder.ok_or("could not open the microphone")?;
    unsafe {
        let _: () = msg_send![&*recorder, setMeteringEnabled: Bool::YES];
        let started: Bool = msg_send![&*recorder, record];
        if !started.as_bool() {
            return Err("could not start recording".into());
        }
    }
    eprintln!("plunge: listening… (stops after you pause)");
    let start = Instant::now();
    let mut spoke = false;
    let mut quiet_since: Option<Instant> = None;
    let outcome = loop {
        std::thread::sleep(Duration::from_millis(50));
        let level: f32 = unsafe {
            let _: () = msg_send![&*recorder, updateMeters];
            msg_send![&*recorder, averagePowerForChannel: 0usize]
        };
        spoke |= level > SPEAKING_DB;
        quiet_since = match (spoke, level < QUIET_DB) {
            (true, true) => quiet_since.or(Some(Instant::now())),
            _ => None,
        };
        if sys::cancelled() {
            break Err("stopped by the user".to_string());
        }
        if quiet_since.is_some_and(|q| q.elapsed() > QUIET_FOR) || start.elapsed() > LONGEST {
            break Ok(());
        }
        if !spoke && start.elapsed() > NOBODY_SPOKE {
            break Err("heard nothing".to_string());
        }
    };
    unsafe {
        let _: () = msg_send![&*recorder, stop];
    }
    outcome
}

fn recognizer(locale: Option<&str>) -> Result<Retained<AnyObject>, String> {
    let made: Allocated<AnyObject> = unsafe { msg_send![class(c"SFSpeechRecognizer")?, alloc] };
    let recognizer: Option<Retained<AnyObject>> = match locale {
        None => unsafe { msg_send![made, init] },
        Some(name) => {
            let locale_class = class(c"NSLocale")?;
            let id = cf::string(name);
            let locale: Option<Retained<AnyObject>> = unsafe {
                msg_send![locale_class, localeWithLocaleIdentifier: id.raw() as *const AnyObject]
            };
            let locale = locale.ok_or("unknown language")?;
            unsafe { msg_send![made, initWithLocale: &*locale] }
        }
    };
    recognizer.ok_or_else(|| {
        "speech recognition does not support this language; name another with --locale, for example --locale en-US".into()
    })
}

fn recognize(path: &str, locale: Option<&str>) -> Result<String, String> {
    allow_speech()?;
    let url = file_url(path)?;
    let recognizer = recognizer(locale)?;
    let queue_class = class(c"NSOperationQueue")?;
    let request_class = class(c"SFSpeechURLRecognitionRequest")?;
    let (tx, rx) = mpsc::channel::<Result<String, String>>();
    let handler = RcBlock::new(move |result: *mut AnyObject, error: *mut AnyObject| {
        if !error.is_null() {
            let text: *const AnyObject = unsafe { msg_send![error, localizedDescription] };
            let _ = tx.send(Err(cf::as_string(text as CFTypeRef)
                .unwrap_or_else(|| "speech recognition failed".into())));
            return;
        }
        if result.is_null() || !unsafe { msg_send![result, isFinal] } {
            return;
        }
        let text: *const AnyObject = unsafe {
            let best: *mut AnyObject = msg_send![result, bestTranscription];
            msg_send![best, formattedString]
        };
        let _ = tx.send(
            cf::as_string(text as CFTypeRef).ok_or_else(|| "no words were recognized".to_string()),
        );
    });
    let request: Option<Retained<AnyObject>> = unsafe {
        let made: Allocated<AnyObject> = msg_send![request_class, alloc];
        msg_send![made, initWithURL: &*url]
    };
    let request = request.ok_or("could not make a speech request")?;
    let _task: Option<Retained<AnyObject>> = unsafe {
        let queue: Retained<AnyObject> = msg_send![queue_class, new];
        let _: () = msg_send![&*recognizer, setQueue: &*queue];
        let on_device: Bool = msg_send![&*recognizer, supportsOnDeviceRecognition];
        let _: () = msg_send![&*request, setRequiresOnDeviceRecognition: on_device];
        let _: () = msg_send![&*request, setShouldReportPartialResults: Bool::NO];
        msg_send![&*recognizer, recognitionTaskWithRequest: &*request, resultHandler: &*handler]
    };
    wait_for(&rx, ANSWER_WAIT)?
        .map(|t| t.trim().to_string())
        .and_then(|t| match t.is_empty() {
            true => Err("no words were recognized".into()),
            false => Ok(t),
        })
}

pub fn transcribe_here(file: Option<&str>, locale: Option<&str>) -> Result<String, String> {
    autoreleasepool(|_| match file {
        Some(path) => recognize(path, locale),
        None => {
            let dir = sys::private_dir()?;
            let path = dir
                .join(format!("voice-{}.wav", std::process::id()))
                .to_string_lossy()
                .to_string();
            let heard = record(&path).and_then(|_| recognize(&path, locale));
            let _ = std::fs::remove_file(&path);
            heard
        }
    })
}

pub fn transcribe(file: Option<&str>, locale: Option<&str>) -> Result<String, String> {
    if !sys::may_respawn_as_app() {
        return transcribe_here(file, locale);
    }
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let mut args = vec![exe.to_string_lossy().to_string(), "transcribe".into()];
    if let Some(l) = locale {
        args.extend(["--locale".into(), l.into()]);
    }
    if let Some(f) = file {
        args.extend(["--file".into(), f.into()]);
    }
    let mut fds = [0i32; 2];
    if unsafe { pipe(fds.as_mut_ptr()) } != 0 {
        return Err("could not open a pipe".into());
    }
    let child = sys::spawn_as_app(&args, Some(fds[1]));
    unsafe { close(fds[1]) };
    let child = child.inspect_err(|_| unsafe {
        close(fds[0]);
    })?;
    let mut out = String::new();
    let mut reader = unsafe { <std::fs::File as std::os::fd::FromRawFd>::from_raw_fd(fds[0]) };
    let _ = std::io::Read::read_to_string(&mut reader, &mut out);
    let status = sys::wait_child(child);
    let heard = out.trim().to_string();
    match (status == 0, heard.is_empty()) {
        (true, false) => Ok(heard),
        _ => Err("nothing was understood".into()),
    }
}
