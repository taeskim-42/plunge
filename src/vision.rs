use crate::ax::{self, Frame, Snapshot};
use crate::cf::{self, Cf};
use crate::ffi::*;
use crate::guard;
use crate::hud;
use crate::sys;
use std::collections::HashSet;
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

impl Shot {
    fn point_with(&self, x: i64, y: i64, now: Frame) -> Result<(f64, f64), String> {
        let (left, top) = self.point(x, y)?;
        let slack = 2.0 + self.scale;
        let wide = f64::from(self.width) * self.scale;
        let high = f64::from(self.height) * self.scale;
        match (now.2 - wide).abs() <= slack && (now.3 - high).abs() <= slack {
            true => Ok((left + now.0 - self.left, top + now.1 - self.top)),
            false => Err("the window has another size than in the picture; observe with screenshot: true again".into()),
        }
    }

    pub fn point_now(&self, x: i64, y: i64) -> Result<(f64, f64), String> {
        let windows = all_windows(false).into_iter().map(|s| s.window);
        let mut same = windows.filter(|w| w.id == self.window);
        let now = same
            .next()
            .ok_or("the window in the picture is closed; observe with screenshot: true again")?;
        self.point_with(x, y, (now.left, now.top, now.width, now.height))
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

#[derive(Clone, Copy)]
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

const TALLER_THAN_A_MENU_BAR: f64 = 60.0;

impl Window {
    fn holds(&self, (x, y): (f64, f64)) -> bool {
        x >= self.left && x < self.left + self.width && y >= self.top && y < self.top + self.height
    }
}

#[derive(Clone, Copy)]
struct Shown {
    owner: i32,
    layer: f64,
    alpha: f64,
    window: Window,
}

fn all_windows(on_screen: bool) -> Vec<Shown> {
    let Some(list) = Cf::owned(unsafe { CGWindowListCopyWindowInfo(u32::from(on_screen), 0) })
    else {
        return Vec::new();
    };
    let bounds_key = cf::string("kCGWindowBounds");
    cf::items(list.raw())
        .into_iter()
        .filter_map(|w| {
            let b = cf::dict_get(w, bounds_key.raw());
            Some(Shown {
                owner: number(w, "kCGWindowOwnerPID")? as i32,
                layer: number(w, "kCGWindowLayer")?,
                alpha: number(w, "kCGWindowAlpha").unwrap_or(1.0),
                window: Window {
                    id: number(w, "kCGWindowNumber")? as u32,
                    left: number(b, "X")?,
                    top: number(b, "Y")?,
                    width: number(b, "Width")?,
                    height: number(b, "Height")?,
                },
            })
        })
        .collect()
}

pub fn floats_a_window(pid: i32) -> bool {
    all_windows(true)
        .iter()
        .any(|s| s.owner == pid && s.layer > 0.0)
}

pub fn launcher_open() -> bool {
    all_windows(true)
        .iter()
        .filter(|s| s.layer > 0.0 && s.window.height > TALLER_THAN_A_MENU_BAR)
        .any(|s| sys::app_path(s.owner).is_some_and(|p| guard::launcher(&p)))
}

fn windows(on_screen: bool) -> Vec<(i32, Window)> {
    all_windows(on_screen)
        .into_iter()
        .filter(|s| s.layer == 0.0)
        .map(|s| (s.owner, s.window))
        .collect()
}

pub fn layer_on_screen(window: u32) -> Option<f64> {
    all_windows(true)
        .into_iter()
        .find(|s| s.window.id == window)
        .map(|s| s.layer)
}

pub struct Above(Vec<Shown>);

pub fn above(window: u32) -> Option<Above> {
    let mut shown = all_windows(true);
    let at = shown.iter().position(|s| s.window.id == window)?;
    shown.truncate(at);
    Some(Above(shown))
}

impl Above {
    pub fn ids(&self) -> Vec<u32> {
        self.0.iter().map(|s| s.window.id).collect()
    }

    pub fn covers(&self) -> Vec<(f64, f64, f64, f64)> {
        let hides = |s: &&Shown| {
            let of_macos = s.layer > 0.0 && part_of_macos(s.owner);
            !of_macos && !is_plunge(s.owner)
        };
        let shown = self.0.iter().filter(hides).map(|s| &s.window);
        shown.map(|w| (w.left, w.top, w.width, w.height)).collect()
    }
}

pub fn screens() -> Vec<Frame> {
    const AT_MOST: usize = 16;
    let mut ids = [0u32; AT_MOST];
    let mut count = 0;
    unsafe { CGGetActiveDisplayList(AT_MOST as u32, ids.as_mut_ptr(), &mut count) };
    let bounds = ids.iter().take(count as usize);
    let bounds = bounds.map(|id| unsafe { CGDisplayBounds(*id) });
    bounds
        .map(|b| (b.origin.x, b.origin.y, b.size.width, b.size.height))
        .collect()
}

pub fn with_the_windows_above(window: u32) -> Option<(Frame, Vec<Frame>)> {
    let frame = |s: &Shown| (s.window.left, s.window.top, s.window.width, s.window.height);
    let shown = all_windows(true);
    let at = shown.iter().position(|s| s.window.id == window)?;
    let is_solid = |s: &&Shown| s.layer == 0.0 && s.alpha >= 1.0 && !is_plunge(s.owner);
    let above = shown[..at].iter().filter(is_solid).map(frame).collect();
    Some((frame(&shown[at]), above))
}

pub fn the_screen_sleeps() -> bool {
    unsafe { CGDisplayIsAsleep(CGMainDisplayID()) != 0 }
}

pub fn top_window() -> Option<(i32, u32)> {
    all_windows(true)
        .into_iter()
        .filter(|s| s.layer == 0.0 && s.window.width >= 80.0 && s.window.height >= 80.0)
        .find(|s| !is_plunge(s.owner))
        .map(|s| (s.owner, s.window.id))
}

pub fn owners(on_screen: bool) -> HashSet<i32> {
    windows(on_screen)
        .into_iter()
        .filter(|(_, w)| w.width >= 80.0 && w.height >= 80.0)
        .map(|(owner, _)| owner)
        .collect()
}

pub fn every_window_of(pid: i32) -> Vec<u32> {
    let own = all_windows(false).into_iter().filter(|s| s.owner == pid);
    own.map(|s| s.window.id).collect()
}

pub fn windows_owned(pid: i32) -> Vec<u32> {
    let own =
        |s: &Shown| s.owner == pid && s.layer == 0.0 && s.window.height > TALLER_THAN_A_MENU_BAR;
    let all = all_windows(false).into_iter().filter(own);
    all.map(|s| s.window.id).collect()
}

pub fn has_any_window(pid: i32) -> bool {
    windows(false).iter().any(|(owner, _)| *owner == pid)
}

pub fn shows_window(pid: i32) -> bool {
    owners(true).contains(&pid)
}

fn window_of(pid: i32, read: &[u32]) -> Option<Window> {
    let of_app = all_windows(false).into_iter().filter(|s| s.owner == pid);
    let larger = |a: &Window, b: &Window| (a.width * a.height).total_cmp(&(b.width * b.height));
    of_app
        .filter(|s| match read.is_empty() {
            true => s.layer == 0.0 && s.window.width >= 80.0 && s.window.height >= 80.0,
            false => read.contains(&s.window.id),
        })
        .map(|s| s.window)
        .max_by(larger)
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

pub fn capture(pid: i32, read: &[u32]) -> Result<Shot, String> {
    let window = window_of(pid, read).ok_or("the app has no window to look at")?;
    let file = sys::passing_file("look", "jpg")?;
    let path = file.to_string_lossy().to_string();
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
    (pid, window): (i32, u32),
    point: (f64, f64),
    until: Instant,
    still: impl Fn() -> bool,
) -> Result<(), String> {
    click_when((pid, Some(window)), point, until, still)
}

pub fn click_in(
    pid: i32,
    point: (f64, f64),
    until: Instant,
    still: impl Fn() -> bool,
) -> Result<(), String> {
    click_when((pid, None), point, until, still)
}

#[derive(Debug, PartialEq)]
enum At {
    Ours,
    Other,
    Permission(String),
}

fn at_point(
    (app, window): (i32, Option<u32>),
    (x, y): (f64, f64),
    shown: &[Shown],
    program: impl Fn(i32) -> Option<String>,
    drawn: impl Fn(i32) -> bool,
    takes_the_click: impl Fn(i32, f64) -> bool,
) -> At {
    shown
        .iter()
        .filter(|s| s.window.holds((x, y)))
        .find_map(|s| {
            let own = s.owner == app;
            match program(s.owner).filter(|p| guard::asks_for_permission(p)) {
                Some(path) => Some(At::Permission(path)),
                None if s.layer == 0.0 && own && window.is_none_or(|w| w == s.window.id) => {
                    Some(At::Ours)
                }
                None if s.layer == 0.0 && drawn(s.owner) => None,
                None if s.layer == 0.0 => Some(At::Other),
                None if s.layer > 0.0 && !own && takes_the_click(s.owner, s.layer) => {
                    Some(At::Other)
                }
                None => None,
            }
        })
        .unwrap_or(At::Other)
}

fn is_plunge(pid: i32) -> bool {
    pid == std::process::id() as i32 || sys::app_path(pid).is_some_and(|p| p.ends_with("/plunge"))
}

fn plunge_takes(floating: i32, layer: f64) -> bool {
    layer >= hud::STOP_LEVEL as f64 && is_plunge(floating)
}

pub fn is_on_a_sign(at: (f64, f64)) -> bool {
    let shown = all_windows(true);
    let mut over_it = shown.iter().filter(|s| s.window.holds(at));
    over_it.any(|s| plunge_takes(s.owner, s.layer))
}

fn part_of_macos(pid: i32) -> bool {
    sys::app_path(pid).is_some_and(|p| p.starts_with("/System/Library/"))
}

fn lands_above(
    app: i32,
    floating: i32,
    taker: Option<i32>,
    inside: impl Fn() -> Option<i32>,
) -> bool {
    match taker {
        _ if is_plunge(floating) => false,
        Some(t) => t != app && !is_plunge(t) && inside() != Some(t),
        None => !part_of_macos(floating),
    }
}

fn click_when(
    target: (i32, Option<u32>),
    (x, y): (f64, f64),
    until: Instant,
    still: impl Fn() -> bool,
) -> Result<(), String> {
    let at = || {
        let taker = ax::pid_at(None, (x, y));
        let asks = taker.and_then(sys::app_path);
        if let Some(path) = asks.filter(|p| guard::asks_for_permission(p)) {
            return At::Permission(path);
        }
        let inside = || ax::pid_at(Some(target.0), (x, y));
        let above = |floating: i32, layer: f64| {
            plunge_takes(floating, layer) || lands_above(target.0, floating, taker, inside)
        };
        let shown = all_windows(true);
        at_point(target, (x, y), &shown, sys::app_path, is_plunge, above)
    };
    let covered =
        |path: &str| guard::left_to_the_person(path, "covers that point, so nothing was clicked");
    let quiet = || crate::human::wait_quiet(crate::human::Input::Any, until);
    let mut start = Instant::now();
    let mut sign = None;
    loop {
        match at() {
            At::Ours => break,
            At::Permission(path) => return Err(covered(&path)),
            At::Other if sign.is_none() && is_on_a_sign((x, y)) => {
                quiet()?;
                sign = Some(hud::SignAway::until_dropped()?);
                start = Instant::now();
            }
            At::Other if start.elapsed() > WINDOW_WAIT => {
                return Err(
                    "the app's window is not in front at that point, so nothing was clicked".into(),
                );
            }
            At::Other => std::thread::sleep(Duration::from_millis(30)),
        }
    }
    quiet()?;
    if hud::stopped() {
        return Err(hud::who_stopped());
    }
    let _sign = match sign {
        None if crate::tab::is_shown() => Some(hud::SignAway::until_dropped()?),
        away => away,
    };
    let same = still();
    if hud::stopped() {
        return Err(hud::who_stopped());
    }
    match at() {
        At::Ours if same => {}
        At::Permission(path) => return Err(covered(&path)),
        _ => {
            return Err(
                "what was at that point changed while plunge waited, so nothing was clicked; observe again".into(),
            );
        }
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
    fn a_click_never_lands_on_a_permission_window() {
        let window_at =
            |owner: i32, layer: f64, (left, top, width, height): (f64, f64, f64, f64)| Shown {
                owner,
                layer,
                alpha: 1.0,
                window: Window {
                    id: owner as u32,
                    left,
                    top,
                    width,
                    height,
                },
            };
        let program = |pid: i32| {
            let path = match pid {
                1 => {
                    "/System/Library/CoreServices/UserNotificationCenter.app/Contents/MacOS/UserNotificationCenter"
                }
                2 => "/System/Library/CoreServices/Dock.app/Contents/MacOS/Dock",
                _ => "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
            };
            Some(path.to_string())
        };
        let shown = [
            window_at(1, 8.0, (755.0, 116.0, 410.0, 417.0)),
            window_at(2, 20.0, (0.0, 0.0, 1920.0, 1080.0)),
            window_at(3, 0.0, (0.0, 30.0, 1500.0, 972.0)),
            window_at(4, 0.0, (0.0, 30.0, 1920.0, 972.0)),
        ];
        let (no, none) = (|_: i32| false, |_: i32, _: f64| false);
        let at = |point, pid| at_point((pid, None), point, &shown, program, no, none);
        assert!(matches!(at((900.0, 480.0), 3), At::Permission(p) if p.contains("Notification")));
        assert_eq!(at((300.0, 480.0), 3), At::Ours);
        assert_eq!(at((300.0, 480.0), 4), At::Other);
        assert_eq!(at((1600.0, 480.0), 4), At::Ours);
        assert_eq!(at((300.0, 10.0), 3), At::Other);
        let window = |id| at_point((3, Some(id)), (300.0, 480.0), &shown, program, no, none);
        assert_eq!((window(3), window(7)), (At::Ours, At::Other));
        let under_the_dock = |taker| {
            at_point((3, None), (300.0, 990.0), &shown, program, no, |pid, _| {
                pid == taker
            })
        };
        assert_eq!(
            (under_the_dock(2), under_the_dock(3)),
            (At::Other, At::Ours)
        );
        let below = |pid| {
            at_point(
                (4, None),
                (300.0, 480.0),
                &shown,
                program,
                |p| p == pid,
                none,
            )
        };
        assert_eq!((below(3), below(5)), (At::Ours, At::Other), "the outline");
        let (me, launchd, nobody) = (std::process::id() as i32, 1, i32::MAX);
        let to_click = hud::STOP_LEVEL as f64;
        let under_a_sign = |owner: i32, layer: f64| {
            let mut signed = vec![window_at(owner, layer, (1000.0, 40.0, 400.0, 26.0))];
            signed.extend(shown);
            at_point(
                (3, None),
                (1200.0, 50.0),
                &signed,
                program,
                no,
                plunge_takes,
            )
        };
        assert_eq!(
            under_a_sign(me, to_click),
            At::Other,
            "the click would hit the sign or a question"
        );
        assert_eq!(
            under_a_sign(me, to_click - 1.0),
            At::Ours,
            "it lets clicks through"
        );
        assert_eq!(
            under_a_sign(2, to_click),
            At::Ours,
            "not a window of plunge"
        );
        assert!(is_plunge(me) && !is_plunge(launchd));
        let above = |floating, taker, inside| lands_above(50, floating, taker, || inside);
        assert!(!above(launchd, Some(50), Some(50)), "the app itself");
        assert!(
            !above(launchd, Some(60), Some(60)),
            "a helper inside the app"
        );
        assert!(
            above(launchd, Some(60), Some(50)),
            "a helper of the window above"
        );
        assert!(above(nobody, None, None), "nobody knows who takes it");
        assert!(!above(me, Some(60), None), "the pointer plunge draws");
    }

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
        let moved = shot.point_with(5, 5, (252.0, 152.0, 200.0, 100.0));
        assert_eq!(moved, Ok((262.0, 162.0)), "it goes along with the window");
        let larger = shot.point_with(5, 5, (10.0, 20.0, 260.0, 100.0));
        assert!(larger.is_err(), "nothing is where the picture shows it");
    }
}
