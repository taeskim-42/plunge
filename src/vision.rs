use crate::ax::Snapshot;
use crate::cf::{self, Cf};
use crate::ffi::*;
use crate::sys;
use std::time::{Duration, Instant};

const MAX_SIDE: u32 = 1024;
const FEW_CONTROLS: usize = 3;
const LEFT_DOWN: u32 = 1;
const LEFT_UP: u32 = 2;
const CLICK_STATE: u32 = 1;
const HID_TAP: u32 = 0;
const WINDOW_WAIT: Duration = Duration::from_millis(1500);

pub struct Shot {
    pub data_url: String,
    pub width: u32,
    pub height: u32,
    left: f64,
    top: f64,
    scale: f64,
    pub window: u32,
}

impl Shot {
    pub fn point(&self, x: i64, y: i64) -> Result<(f64, f64), String> {
        if x < 0 || y < 0 || x >= self.width as i64 || y >= self.height as i64 {
            return Err(format!(
                "tap {x} {y} is outside the {}x{} screenshot",
                self.width, self.height
            ));
        }
        Ok((
            self.left + x as f64 * self.scale,
            self.top + y as f64 * self.scale,
        ))
    }
}

pub fn poor(snap: &Snapshot) -> bool {
    snap.nodes
        .iter()
        .filter(|n| {
            n.visible
                && n.enabled
                && (crate::ax::editable(&n.role)
                    || (crate::ax::pressable(&n.role) && !n.label.trim().is_empty()))
        })
        .take(FEW_CONTROLS)
        .count()
        < FEW_CONTROLS
}

struct Window {
    id: u32,
    left: f64,
    top: f64,
    width: f64,
    height: f64,
}

fn number(dict: CFTypeRef, key: &str) -> Option<f64> {
    let key = cf::string(key);
    cf::number_f64(cf::dict_get(dict, key.raw()))
}

fn windows(on_screen: bool) -> Vec<(i32, Window)> {
    let Some(list) = Cf::owned(unsafe { CGWindowListCopyWindowInfo(u32::from(on_screen), 0) })
    else {
        return Vec::new();
    };
    let bounds_key = cf::string("kCGWindowBounds");
    cf::items(list.raw())
        .into_iter()
        .filter(|w| number(*w, "kCGWindowLayer") == Some(0.0))
        .filter_map(|w| {
            let b = cf::dict_get(w, bounds_key.raw());
            Some((
                number(w, "kCGWindowOwnerPID")? as i32,
                Window {
                    id: number(w, "kCGWindowNumber")? as u32,
                    left: number(b, "X")?,
                    top: number(b, "Y")?,
                    width: number(b, "Width")?,
                    height: number(b, "Height")?,
                },
            ))
        })
        .collect()
}

pub fn shows_window(pid: i32) -> bool {
    windows(true)
        .iter()
        .any(|(owner, w)| *owner == pid && w.width >= 80.0 && w.height >= 80.0)
}

fn window_of(pid: i32) -> Option<Window> {
    windows(false)
        .into_iter()
        .filter(|(owner, w)| *owner == pid && w.width >= 80.0 && w.height >= 80.0)
        .map(|(_, w)| w)
        .max_by(|a, b| (a.width * a.height).total_cmp(&(b.width * b.height)))
}

fn jpeg_size(bytes: &[u8]) -> Option<(u32, u32)> {
    let mut i = 2;
    while i + 9 < bytes.len() {
        if bytes[i] != 0xFF {
            return None;
        }
        let marker = bytes[i + 1];
        let len = u16::from_be_bytes([bytes[i + 2], bytes[i + 3]]) as usize;
        if matches!(marker, 0xC0..=0xC3) {
            let h = u16::from_be_bytes([bytes[i + 5], bytes[i + 6]]) as u32;
            let w = u16::from_be_bytes([bytes[i + 7], bytes[i + 8]]) as u32;
            return Some((w, h));
        }
        i += 2 + len;
    }
    None
}

pub fn base64(bytes: &[u8]) -> String {
    const ABC: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    bytes
        .chunks(3)
        .flat_map(|c| {
            let n = (c[0] as u32) << 16
                | (*c.get(1).unwrap_or(&0) as u32) << 8
                | *c.get(2).unwrap_or(&0) as u32;
            (0..4).map(move |k| match k < c.len() + 1 {
                true => ABC[(n >> (18 - 6 * k) & 63) as usize] as char,
                false => '=',
            })
        })
        .collect()
}

pub fn capture(pid: i32) -> Result<Shot, String> {
    let window = window_of(pid).ok_or("the app has no window to look at")?;
    let dir = sys::private_dir()?;
    let file = dir.join(format!("look-{}.jpg", std::process::id()));
    let path = file.to_string_lossy().to_string();
    let _ = std::fs::remove_file(&file);
    let shot = sys::run_quiet(
        "/usr/sbin/screencapture",
        &["-x", "-o", &format!("-l{}", window.id), "-t", "jpg", &path],
        Duration::from_secs(3),
    );
    let side = MAX_SIDE.to_string();
    let taken = shot
        .filter(|(code, _)| *code == 0)
        .and_then(|_| std::fs::read(&file).ok());
    let big = taken
        .as_deref()
        .and_then(jpeg_size)
        .is_some_and(|(w, h)| w.max(h) > MAX_SIDE);
    let bytes = match big {
        false => taken,
        true => sys::run_quiet(
            "/usr/bin/sips",
            &["-Z", &side, "-s", "formatOptions", "70", &path],
            Duration::from_secs(3),
        )
        .filter(|(code, _)| *code == 0)
        .and_then(|_| std::fs::read(&file).ok()),
    };
    let _ = std::fs::remove_file(&file);
    let bytes =
        bytes.ok_or("could not take a screenshot of the window (is Screen Recording allowed?)")?;
    let (width, height) = jpeg_size(&bytes).ok_or("the screenshot is not a readable JPEG")?;
    Ok(Shot {
        data_url: format!("data:image/jpeg;base64,{}", base64(&bytes)),
        width,
        height,
        left: window.left,
        top: window.top,
        scale: window.width / width.max(1) as f64,
        window: window.id,
    })
}

pub fn click(
    window: u32,
    point: (f64, f64),
    until: Instant,
    still: impl Fn() -> bool,
) -> Result<(), String> {
    click_when(point, until, |top| top.0 == window, still)
}

pub fn click_in(
    pid: i32,
    point: (f64, f64),
    until: Instant,
    still: impl Fn() -> bool,
) -> Result<(), String> {
    click_when(point, until, |top| top.1 == pid, still)
}

fn topmost_owner_at((x, y): (f64, f64)) -> Option<(u32, i32)> {
    windows(true)
        .into_iter()
        .find(|(_, w)| x >= w.left && x < w.left + w.width && y >= w.top && y < w.top + w.height)
        .map(|(pid, w)| (w.id, pid))
}

fn click_when(
    (x, y): (f64, f64),
    until: Instant,
    ours: impl Fn((u32, i32)) -> bool,
    still: impl Fn() -> bool,
) -> Result<(), String> {
    let start = Instant::now();
    while !topmost_owner_at((x, y)).is_some_and(&ours) {
        if start.elapsed() > WINDOW_WAIT {
            return Err(
                "the app's window is not in front at that point, so nothing was clicked".into(),
            );
        }
        std::thread::sleep(Duration::from_millis(30));
    }
    crate::human::wait_quiet(crate::human::Input::Any, until)?;
    if !topmost_owner_at((x, y)).is_some_and(&ours) || !still() {
        return Err(
            "what was at that point changed while plunge waited, so nothing was clicked; observe again".into(),
        );
    }
    unsafe {
        let probe = CGEventCreate(std::ptr::null_mut());
        let back = (!probe.is_null()).then(|| CGEventGetLocation(probe));
        if !probe.is_null() {
            CFRelease(probe as CFTypeRef);
        }
        let point = CGPoint { x, y };
        let result = [LEFT_DOWN, LEFT_UP].into_iter().try_for_each(|kind| {
            let ev = CGEventCreateMouseEvent(std::ptr::null_mut(), kind, point, 0);
            if ev.is_null() {
                return Err("could not create a mouse event".to_string());
            }
            CGEventSetIntegerValueField(ev, CLICK_STATE, 1);
            crate::human::tag(ev);
            CGEventPost(HID_TAP, ev);
            CFRelease(ev as CFTypeRef);
            std::thread::sleep(Duration::from_millis(25));
            Ok(())
        });
        if let Some(p) = back {
            CGWarpMouseCursorPosition(p);
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_matches_the_standard() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
        assert_eq!(base64(b"foobar"), "Zm9vYmFy");
    }

    #[test]
    fn jpeg_size_reads_the_frame_header() {
        let jpeg = [
            0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x04, 0x00, 0x00, 0xFF, 0xC0, 0x00, 0x11, 0x08, 0x02,
            0x00, 0x01, 0x20, 0x03,
        ];
        assert_eq!(jpeg_size(&jpeg), Some((288, 512)));
    }

    #[test]
    fn taps_outside_the_picture_are_refused() {
        let shot = Shot {
            data_url: String::new(),
            width: 100,
            height: 50,
            left: 10.0,
            top: 20.0,
            scale: 2.0,
            window: 1,
        };
        assert_eq!(shot.point(5, 5), Ok((20.0, 30.0)));
        assert!(shot.point(100, 5).is_err());
        assert!(shot.point(-1, 5).is_err());
    }
}
