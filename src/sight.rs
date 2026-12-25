use crate::ax::{self, App, Frame};
use crate::cf::Cf;
use crate::{guard, sys, tab, turns, vision};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, Once};
use std::time::{Duration, Instant};

const A_LINE: f64 = 1.0;
const PAST_ROUND_CORNERS: f64 = 30.0;
const MENU_BAR: f64 = 45.0;
const WINDOWS_IN_A_ROW: usize = 10;
const HIDES_A_BROWSER: (f64, f64) = (600.0, 400.0);
const DRAWS_AGAIN: Duration = Duration::from_millis(300);
const THEY_MAY_COME: Duration = Duration::from_millis(30);
const OTHERS_MAY_END: Duration = Duration::from_secs(2);
const NOTES: &str = "moved-";
const NEAR: f64 = 1.5;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum View {
    Seen,
    Covered,
    Elsewhere,
}

fn without(part: Frame, cover: Frame) -> Vec<Frame> {
    let (left, top) = (part.0.max(cover.0), part.1.max(cover.1));
    let right = (part.0 + part.2).min(cover.0 + cover.2);
    let bottom = (part.1 + part.3).min(cover.1 + cover.3);
    if right <= left || bottom <= top {
        return vec![part];
    }
    let (end, foot) = (part.0 + part.2, part.1 + part.3);
    let around = [
        (part.0, part.1, part.2, top - part.1),
        (part.0, bottom, part.2, foot - bottom),
        (part.0, top, left - part.0, bottom - top),
        (right, top, end - right, bottom - top),
    ];
    let is_left = |f: &Frame| f.2 > 0.0 && f.3 > 0.0;
    around.into_iter().filter(is_left).collect()
}

fn is_hidden(own: Frame, screen: Frame, above: &[Frame]) -> bool {
    let shown = tab::meet(own, screen).into_iter().collect();
    let left = above.iter().fold(shown, |left: Vec<Frame>, cover| {
        let parts = left.into_iter();
        parts.flat_map(|part| without(part, *cover)).collect()
    });
    left.is_empty()
}

fn around(a: Frame, b: Frame) -> Frame {
    let (left, top) = (a.0.min(b.0), a.1.min(b.1));
    let right = (a.0 + a.2).max(b.0 + b.2);
    let bottom = (a.1 + a.3).max(b.1 + b.3);
    (left, top, right - left, bottom - top)
}

fn moved_out(own: Frame, over: Frame, screen: Frame) -> Frame {
    let (left, top, wide, high) = own;
    let (right, bottom) = (over.0 + over.2, over.1 + over.3);
    let (before, above) = (over.0 - A_LINE, over.1 - A_LINE);
    let shows = |line: Frame| tab::meet(line, screen).is_some();
    let ways = [
        (
            shows((right, top, A_LINE, high)),
            (right + A_LINE - wide, top),
        ),
        (
            shows((left, bottom, wide, A_LINE)),
            (left, bottom + A_LINE - high),
        ),
        (shows((before, top, A_LINE, high)), (before, top)),
        (above >= screen.1 + MENU_BAR, (left, above)),
    ];
    let far = |to: &(f64, f64)| (to.0 - left).abs() + (to.1 - top).abs();
    let open = ways.into_iter().filter(|(shows, _)| *shows);
    let nearest = open
        .map(|(_, to)| to)
        .min_by(|a, b| far(a).total_cmp(&far(b)));
    let past_the_corner = || {
        (
            (right + PAST_ROUND_CORNERS - wide).max(left),
            (bottom + PAST_ROUND_CORNERS - high).max(top),
        )
    };
    let (x, y) = nearest.unwrap_or_else(past_the_corner);
    (x, y, wide, high)
}

fn peeking_out(own: Frame, screen: Frame, above: &[Frame]) -> Frame {
    let covers: Vec<Frame> = above.iter().filter_map(|c| tab::meet(*c, screen)).collect();
    let next = |(now, so_far): &(Frame, Option<Frame>)| {
        let here = covers.iter().filter(|c| tab::meet(*now, **c).is_some());
        let over = here.copied().chain(*so_far).reduce(around)?;
        let is_hidden = is_hidden(*now, screen, &covers);
        is_hidden.then(|| (moved_out(own, over, screen), Some(over)))
    };
    let steps = std::iter::successors(Some((own, None)), next);
    let last = steps.take(WINDOWS_IN_A_ROW).last();
    last.map_or(own, |(place, _)| place)
}

fn screen_of(window: Frame) -> Frame {
    let shared = |s: &Frame| tab::meet(window, *s).map_or(0.0, |both| both.2 * both.3);
    let all = vision::screens().into_iter();
    let one = all.max_by(|a, b| shared(a).total_cmp(&shared(b)));
    one.unwrap_or_default()
}

pub fn of_window(id: u32) -> View {
    match vision::with_the_windows_above(id) {
        None => View::Elsewhere,
        Some((own, above)) if is_hidden(own, screen_of(own), &above) => View::Covered,
        Some(_) => View::Seen,
    }
}

pub fn of(app: &App, window: &Cf) -> View {
    let id = ax::window_id(window).filter(|_| app.draws_only_what_is_seen());
    id.map_or(View::Seen, of_window)
}

struct Moved {
    pid: i32,
    id: u32,
    window: Cf,
    before: Option<Frame>,
    wanted: Frame,
    now: Frame,
}

unsafe impl Send for Moved {}

static MOVED: Mutex<Vec<Moved>> = Mutex::new(Vec::new());
static LEFT_OVER: Once = Once::new();

fn with<T>(what: impl FnOnce(&mut Vec<Moved>) -> T) -> Option<T> {
    MOVED.lock().ok().map(|mut moved| what(&mut moved))
}

fn is_near(a: Frame, b: Frame) -> bool {
    let pairs = [(a.0, b.0), (a.1, b.1), (a.2, b.2), (a.3, b.3)];
    pairs.iter().all(|(a, b)| (a - b).abs() < NEAR)
}

type Line = (i32, u32, Frame, Frame);

fn own_pid() -> i32 {
    std::process::id() as i32
}

fn write_down(moved: &[Moved]) {
    let theirs = moved.iter().filter_map(|m| Some((m, m.before?)));
    let lines: Vec<Value> = theirs
        .map(|(m, before)| json!([m.pid, m.id, before, m.now]))
        .collect();
    let Ok(dir) = sys::private_dir() else {
        return;
    };
    let note = dir.join(format!("{NOTES}{}", own_pid()));
    let _ = match lines.is_empty() {
        true => std::fs::remove_file(note),
        false => sys::write_note(&note, &Value::from(lines).to_string()),
    };
}

fn notes() -> Vec<(i32, PathBuf)> {
    let dir = sys::private_dir().ok();
    let files = dir.and_then(|d| std::fs::read_dir(d).ok());
    let files = files.into_iter().flatten().flatten();
    let of_a_plunge = |file: std::fs::DirEntry| {
        let name = file.file_name();
        let number = name.to_str()?.strip_prefix(NOTES)?;
        Some((number.parse().ok()?, file.path()))
    };
    files.filter_map(of_a_plunge).collect()
}

fn keeps_its_size((_, _, before, left_at): &Line) -> bool {
    is_near(
        (0.0, 0.0, before.2, before.3),
        (0.0, 0.0, left_at.2, left_at.3),
    )
}

fn read_note(note: &Path) -> Vec<Line> {
    let text = sys::read_note(note)
        .map(|(_, text)| text)
        .unwrap_or_default();
    let mut lines: Vec<Line> = serde_json::from_str(&text).unwrap_or_default();
    lines.retain(keeps_its_size);
    lines
}

fn where_it_stood(browser: i32, id: u32, at: Frame) -> Frame {
    let mut lines = notes().into_iter().flat_map(|(_, note)| read_note(&note));
    let moved_it = |(pid, window, before, left_at): &Line| {
        let same = *pid == browser && *window == id;
        same && rest_of(at, *left_at, *before) == Rest::AsPlungeLeftIt
    };
    lines.find(moved_it).map_or(at, |(_, _, before, _)| before)
}

fn change<T>(what: impl FnOnce(&mut Vec<Moved>) -> T) -> Option<T> {
    with(|moved| {
        let out = what(moved);
        write_down(moved);
        out
    })
}

fn move_to(app: &App, window: &Cf, id: u32, wanted: Frame, is_plunges: bool) {
    put_back_what_was_left_over();
    let Some(at) = ax::frame_of(window) else {
        return;
    };
    let noted = change(|moved| {
        moved.retain(|m| !ax::gone(&m.window));
        let one = moved.iter().position(|m| m.id == id);
        let last = one.map(|i| moved.swap_remove(i));
        let stands_as_left = |m: &Moved| match m.before {
            Some(before) => rest_of(at, m.now, before) == Rest::AsPlungeLeftIt,
            None => is_near(m.now, at),
        };
        let did_not_budge =
            |m: &Moved| m.wanted == wanted && is_near(m.now, at) && !is_near(m.now, wanted);
        let last = last.filter(|m| stands_as_left(m) || did_not_budge(m));
        let was_tried = last.as_ref().is_some_and(|m| m.wanted == wanted);
        let stood = || Some(where_it_stood(app.pid, id, at));
        let before = last.map_or_else(stood, |m| m.before);
        let before = before.filter(|_| !is_plunges);
        moved.push(Moved {
            pid: app.pid,
            id,
            window: window.clone(),
            before,
            wanted,
            now: if was_tried { at } else { wanted },
        });
        (was_tried, before)
    });
    let Some((false, before)) = noted else {
        return;
    };
    tab::watch();
    ax::place(window, wanted);
    std::thread::sleep(DRAWS_AGAIN);
    let now = ax::frame_of(window).unwrap_or(wanted);
    let is_noted = change(|moved| {
        let mut same = moved.iter_mut().filter(|m| m.id == id);
        same.next().map(|m| m.now = now).is_some()
    });
    if let Some(before) = before.filter(|_| is_noted == Some(false)) {
        ax::place(window, before);
    }
}

pub fn keep(app: &App, window: &Cf, is_plunges: bool) {
    let id = ax::window_id(window).filter(|_| app.draws_only_what_is_seen());
    let place = id.and_then(|id| Some((id, vision::with_the_windows_above(id)?)));
    if let Some((id, (own, above))) = place {
        let wanted = peeking_out(own, screen_of(own), &above);
        if wanted != own {
            move_to(app, window, id, wanted, is_plunges);
        }
    }
}

pub fn goes_right_behind_the_front(app: &App, window: &Cf) -> bool {
    let is_a_window = |f: &Frame| f.2 >= 80.0 && f.3 >= 80.0;
    let is_large = |f: &Frame| f.2 >= HIDES_A_BROWSER.0 && f.3 >= HIDES_A_BROWSER.1;
    let Some(id) = ax::window_id(window) else {
        return false;
    };
    let above = vision::with_the_windows_above(id).map(|(_, above)| above);
    let front = above.and_then(|above| above.into_iter().find(is_a_window));
    if let Some(front) = front.filter(is_large) {
        let wanted = moved_out(front, front, screen_of(front));
        move_to(app, window, id, wanted, true);
    }
    front.is_some()
}

fn is_out_at_a_corner(own: Frame, screen: Frame, above: &[Frame]) -> bool {
    let next = peeking_out(own, screen, above);
    is_hidden(own, screen, above) && is_hidden(next, screen, above) && is_near(next, own)
}

pub fn shows_only_a_corner(id: u32) -> bool {
    let place = vision::with_the_windows_above(id);
    let is_out = |(own, above): (Frame, Vec<Frame>)| {
        let screen = screen_of(own);
        is_out_at_a_corner(own, screen, &above)
    };
    place.is_some_and(is_out) && !vision::the_screen_sleeps()
}

#[derive(Debug, PartialEq)]
enum Rest {
    AtHome,
    AsPlungeLeftIt,
    WhereTheyPutIt,
}

fn rest_of(at: Frame, left_at: Frame, before: Frame) -> Rest {
    let is_off_by = |from: Frame| {
        let pairs = [
            (at.0, from.0),
            (at.1, from.1),
            (at.2, from.2),
            (at.3, from.3),
        ];
        pairs.iter().map(|(a, b)| (a - b).abs()).fold(0.0, f64::max)
    };
    match (is_off_by(before), is_off_by(left_at)) {
        (home, away) if home <= away && home < NEAR => Rest::AtHome,
        (_, away) if away < NEAR => Rest::AsPlungeLeftIt,
        _ => Rest::WhereTheyPutIt,
    }
}

fn goes_back(window: &Cf, left_at: Frame, before: Frame) -> bool {
    let rest = || ax::frame_of(window).map(|at| rest_of(at, left_at, before));
    if rest() == Some(Rest::AsPlungeLeftIt) {
        ax::place(window, before);
    }
    rest().is_some_and(|rest| rest != Rest::AsPlungeLeftIt) || ax::gone(window)
}

fn put_back(is_due: impl Fn(&Moved) -> bool) {
    let ends = |m: &mut Moved| m.before.is_some() && is_due(m);
    let due: Vec<Moved> = with(|moved| moved.extract_if(.., ends).collect()).unwrap_or_default();
    if due.is_empty() {
        return;
    }
    let is_back = |m: &Moved| m.before.is_some_and(|b| goes_back(&m.window, m.now, b));
    let left: Vec<Moved> = due.into_iter().filter(|m| !is_back(m)).collect();
    change(|moved| {
        let is_new = |m: &Moved| moved.iter().all(|known| known.id != m.id);
        let more: Vec<Moved> = left.into_iter().filter(is_new).collect();
        moved.extend(more);
    });
}

pub fn put_back_when_they_come_or(at_rest: bool) {
    put_back(|m| {
        let rests = || at_rest && !turns::another_works(m.pid);
        tab::they_are_surely_at(m.pid, &m.window) || rests()
    });
}

pub fn put_back_what_could_be_seen() {
    let would_show = |id: u32, place: Frame| {
        let above = vision::with_the_windows_above(id).map(|(_, above)| above);
        above.is_some_and(|above| !is_hidden(place, screen_of(place), &above))
    };
    put_back(|m| m.before.is_some_and(|place| would_show(m.id, place)));
}

pub fn put_all_back() {
    let start = Instant::now();
    let is_used = |m: &Moved| m.before.is_some() && turns::another_works(m.pid);
    let another_uses_one = || with(|moved| moved.iter().any(is_used)).unwrap_or(false);
    while another_uses_one() && start.elapsed() < OTHERS_MAY_END {
        std::thread::sleep(THEY_MAY_COME);
    }
    put_back(|_| true);
}

fn is_settled((browser, id, before, left_at): &Line) -> bool {
    match sys::app_path(*browser) {
        Some(program) if !guard::browser(&program) => return true,
        None => return sys::age(*browser).is_none(),
        Some(_) => {}
    }
    match ax::window_numbered(*browser, *id) {
        Some(window) => goes_back(&window, *left_at, *before),
        None => !vision::every_window_of(*browser).contains(id),
    }
}

fn is_running(plunge: i32) -> bool {
    match sys::app_path(plunge) {
        Some(program) => guard::is_plunge(&program),
        None => sys::age(plunge).is_some(),
    }
}

pub fn put_back_what_a_dead_plunge_moved(ended: i32) {
    let is_dead = |plunge: i32| plunge == ended || !is_running(plunge);
    let dead = notes().into_iter().filter(|(p, _)| is_dead(*p));
    for (_, note) in dead.filter(|_| ax::trusted()) {
        let mut lines = read_note(&note);
        lines.retain(|line| !is_settled(line));
        let _ = match lines.is_empty() {
            true => std::fs::remove_file(note),
            false => sys::write_note(&note, &json!(lines).to_string()),
        };
    }
}

pub fn put_back_what_was_left_over() {
    LEFT_OVER.call_once(|| put_back_what_a_dead_plunge_moved(own_pid()));
}

pub fn is_any_out_of_place() -> bool {
    let theirs = |moved: &mut Vec<Moved>| moved.iter().any(|m| m.before.is_some());
    with(theirs).unwrap_or(false)
}

pub fn wait_and_watch(time: Duration) {
    let start = Instant::now();
    while is_any_out_of_place() && start.elapsed() < time {
        std::thread::sleep(THEY_MAY_COME);
        put_back_when_they_come_or(false);
    }
    std::thread::sleep(time.saturating_sub(start.elapsed()));
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: Frame = (0.0, 0.0, 1000.0, 800.0);
    const FILLS_IT: Frame = (0.0, 30.0, 1000.0, 770.0);
    const ABOVE_THE_DOCK: Frame = (0.0, 30.0, 1000.0, 700.0);
    const SMALL: Frame = (100.0, 100.0, 300.0, 200.0);

    #[test]
    fn a_window_is_hidden_when_the_ones_above_leave_no_part_of_it_on_a_screen() {
        let own = (100.0, 100.0, 800.0, 600.0);
        let is_hidden = |own, above: &[Frame]| is_hidden(own, SCREEN, above);
        assert!(is_hidden(own, &[FILLS_IT]) && is_hidden(own, &[own]));
        assert!(!is_hidden(own, &[]));
        let left = (0.0, 0.0, 500.0, 800.0);
        let right = (500.0, 0.0, 500.0, 800.0);
        assert!(is_hidden(own, &[left, right]));
        assert!(!is_hidden(own, &[left]));
        let but_a_line = (0.0, 0.0, 899.0, 800.0);
        assert!(!is_hidden(own, &[but_a_line]));
        let in_the_middle = (300.0, 300.0, 100.0, 100.0);
        assert!(!is_hidden(own, &[in_the_middle, left]));
        let past_the_edge = (20.0, 50.0, 1000.0, 770.0);
        assert!(is_hidden(past_the_edge, &[FILLS_IT]));
        let off_the_screen = (1200.0, 0.0, 300.0, 300.0);
        assert!(is_hidden(off_the_screen, &[]));
    }

    #[test]
    fn a_covered_window_moves_until_a_line_of_it_shows_and_keeps_its_size() {
        let over = (50.0, 50.0, 400.0, 500.0);
        let aside = peeking_out(SMALL, SCREEN, &[over]);
        assert_eq!(aside, (151.0, 100.0, 300.0, 200.0));
        assert!(!is_hidden(aside, SCREEN, &[over]));
        let below = peeking_out(SMALL, SCREEN, &[ABOVE_THE_DOCK]);
        assert_eq!(below, (100.0, 531.0, 300.0, 200.0));
        assert!(!is_hidden(below, SCREEN, &[ABOVE_THE_DOCK]));
        assert_eq!(peeking_out(SMALL, SCREEN, &[]), SMALL);
    }

    #[test]
    fn it_goes_to_the_side_that_is_free() {
        let right_half = (90.0, 0.0, 910.0, 800.0);
        let out = peeking_out(SMALL, SCREEN, &[right_half]);
        assert_eq!(out, (89.0, 100.0, 300.0, 200.0));
        let lower_part = (0.0, 95.0, 1000.0, 705.0);
        let out = peeking_out(SMALL, SCREEN, &[lower_part]);
        assert_eq!(out, (100.0, 94.0, 300.0, 200.0));
    }

    #[test]
    fn windows_beside_the_cover_do_not_hide_the_line_either() {
        let over = (50.0, 50.0, 400.0, 500.0);
        let right = (450.0, 0.0, 200.0, 800.0);
        let left = (0.0, 0.0, 50.0, 800.0);
        for beside in [vec![right], vec![left, right]] {
            let above = [vec![over], beside].concat();
            let out = peeking_out(SMALL, SCREEN, &above);
            assert!(!is_hidden(out, SCREEN, &above), "{out:?}");
            assert_eq!((out.2, out.3), (SMALL.2, SMALL.3));
        }
    }

    #[test]
    fn a_cover_that_reaches_past_the_screen_does_not_take_the_window_along() {
        let own = (600.0, 200.0, 300.0, 300.0);
        let reaches_out = (700.0, 100.0, 900.0, 600.0);
        let out = peeking_out(own, SCREEN, &[FILLS_IT, reaches_out]);
        assert_eq!(out, (730.0, 530.0, 300.0, 300.0));
    }

    #[test]
    fn where_nothing_is_left_of_the_screen_it_goes_past_the_corner_once() {
        let past = peeking_out(SMALL, SCREEN, &[FILLS_IT]);
        assert_eq!(past, (730.0, 630.0, 300.0, 200.0));
        assert_eq!(peeking_out(past, SCREEN, &[FILLS_IT]), past);
        assert!(is_out_at_a_corner(past, SCREEN, &[FILLS_IT]));
        assert!(!is_out_at_a_corner(SMALL, SCREEN, &[FILLS_IT]));
        assert!(!is_out_at_a_corner(past, SCREEN, &[]));
        let as_large = ABOVE_THE_DOCK;
        assert!(!is_out_at_a_corner(as_large, SCREEN, &[as_large]));
    }

    #[test]
    fn a_window_of_plunge_goes_right_behind_the_front_one() {
        let front = (100.0, 100.0, 700.0, 500.0);
        let behind = moved_out(front, front, SCREEN);
        assert_eq!(behind, (101.0, 100.0, 700.0, 500.0));
        let behind = moved_out(ABOVE_THE_DOCK, ABOVE_THE_DOCK, SCREEN);
        assert_eq!(behind, (0.0, 31.0, 1000.0, 700.0));
        let behind = moved_out(FILLS_IT, FILLS_IT, SCREEN);
        assert_eq!(behind, (30.0, 60.0, 1000.0, 770.0));
    }

    #[test]
    fn a_window_that_moved_by_a_single_line_still_comes_home() {
        let before = ABOVE_THE_DOCK;
        let left_at = moved_out(before, before, SCREEN);
        assert_eq!(left_at, (0.0, 31.0, 1000.0, 700.0));
        assert_eq!(rest_of(before, left_at, before), Rest::AtHome);
        assert_eq!(rest_of(left_at, left_at, before), Rest::AsPlungeLeftIt);
        assert_eq!(rest_of(SMALL, left_at, before), Rest::WhereTheyPutIt);
        let off_by_rounding = (0.0, 30.4, 1000.0, 700.0);
        assert_eq!(rest_of(off_by_rounding, left_at, before), Rest::AtHome);
        let moved_and_widened = (0.0, 31.0, 1040.0, 700.0);
        let rest = rest_of(moved_and_widened, left_at, before);
        assert_eq!(rest, Rest::WhereTheyPutIt);
    }

    #[test]
    fn a_note_is_read_back_as_it_was_written() {
        let line: Line = (7, 42, SMALL, FILLS_IT);
        let text = json!([line]).to_string();
        let read: Vec<Line> = serde_json::from_str(&text).unwrap();
        assert_eq!(read, [line]);
        let moved: Line = (7, 42, SMALL, (5.0, 30.0, SMALL.2, SMALL.3));
        let note = std::env::temp_dir().join(format!("plunge-moved-{}", std::process::id()));
        sys::write_note(&note, &json!([line, moved]).to_string()).unwrap();
        let read = read_note(&note);
        std::fs::remove_file(&note).unwrap();
        assert_eq!(read, [moved], "plunge never changes the size of a window");
    }
}
