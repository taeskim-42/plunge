use super::band::{Band, Look, Words};
use super::gate::{Gate, HELD_FOR, Key, KeyIsDown, Step};
use super::*;
use crate::hear::{self, Ear, Prepare, Said, Sound};
use crate::voice::{self, MayListen};
use std::path::Path;

pub const TALK_KEY: u16 = 61;
const TALK_KEY_IS_DOWN: usize = 0x40;
const OTHER_MODIFIERS: usize = 1 << 17 | 1 << 18 | 1 << 20 | 1 << 23 | 0x20;
const ANY_OPTION: u64 = 1 << 19;
const NOTE_STAYS: Duration = Duration::from_millis(2500);
const STILL_HELD_EVERY: Duration = Duration::from_millis(250);
const AT_WORK_LOOK_EVERY: Duration = Duration::from_secs(20);
const ESC_LOOK_EVERY: Duration = Duration::from_millis(250);
const NOBODY_WORKS_AFTER: Duration = Duration::from_secs(180);

unsafe extern "C" {
    fn CGEventSourceFlagsState(state: i32) -> u64;
}

#[link(name = "Carbon", kind = "framework")]
unsafe extern "C" {
    fn IsSecureEventInputEnabled() -> bool;
}

struct Rehearsed {
    file: String,
    held_ms: u64,
}

struct Talk {
    id: u64,
    locale: Option<String>,
    words: Words,
    gate: Gate,
    ear: Option<Ear>,
    turn: u64,
    let_go: Option<Instant>,
    at_work: bool,
    said: String,
    esc_comes: Option<bool>,
    rehearsed: Option<Rehearsed>,
    may_listen: Option<MayListen>,
}

thread_local! {
    static TALK: RefCell<Option<Talk>> = const { RefCell::new(None) };
    static BAND: RefCell<Option<Band>> = const { RefCell::new(None) };
    static SHOWN: Cell<u64> = const { Cell::new(0) };
    static LAST_WORK: Cell<Option<Instant>> = const { Cell::new(None) };
}

static TURNS: AtomicU64 = AtomicU64::new(0);

fn with<T>(f: impl FnOnce(&mut Talk) -> T) -> Option<T> {
    TALK.with(|t| t.borrow_mut().as_mut().map(f))
}

fn on_the_band(f: impl FnOnce(&mut Band)) {
    SHOWN.set(SHOWN.get() + 1);
    BAND.with(|b| f(b.borrow_mut().get_or_insert_with(|| unsafe { Band::new() })));
}

fn show(look: Look, text: &str, words: &Words) {
    on_the_band(|b| unsafe { b.show(look, text, words) });
    esc::goes_to_plunge_while_the_band_is_shown(true);
}

fn away() {
    on_the_band(|b| unsafe { b.away() });
    esc::goes_to_plunge_while_the_band_is_shown(false);
}

fn later(wait: Duration, job: impl FnOnce() + 'static) {
    extern "C" fn run(ctx: *mut c_void) {
        let job = unsafe { Box::from_raw(ctx as *mut Box<dyn FnOnce()>) };
        job();
    }
    let boxed: Box<dyn FnOnce()> = Box::new(job);
    let boxed = Box::into_raw(Box::new(boxed)) as *mut c_void;
    unsafe {
        let when = dispatch_time(0, wait.as_nanos() as i64);
        dispatch_after_f(when, &raw const _dispatch_main_q, boxed, run);
    }
}

fn note(text: &str, words: &Words) {
    show(Look::Note, text, words);
    let shown = SHOWN.get();
    later(NOTE_STAYS, move || {
        if SHOWN.get() == shown {
            away();
        }
    });
}

fn rehearsed(nth: usize) -> Option<Rehearsed> {
    let all = sys::dev_hook("PLUNGE_HEAR_FILES")?;
    let (file, held) = all.split(':').nth(nth)?.rsplit_once('@')?;
    Some(Rehearsed {
        file: file.to_string(),
        held_ms: held.parse().ok()?,
    })
}

pub fn arm(c: &Value) {
    static ARMED: AtomicU64 = AtomicU64::new(0);
    let nth = ARMED.fetch_add(1, Ordering::SeqCst) as usize;
    let id = c["id"].as_u64().unwrap_or(0);
    let rehearsed = rehearsed(nth);
    let may_listen = match rehearsed.is_none().then(voice::may_listen).transpose() {
        Ok(may_listen) => may_listen,
        Err(why) => return tell_that_it_failed(id, &why),
    };
    let what = may_listen.map_or(Prepare::ForFiles, Prepare::ToListen);
    let locale = c["locale"].as_str().map(str::to_string);
    let talk = Talk {
        id,
        locale: locale.clone(),
        words: Words::of(&c["words"]),
        gate: Gate::default(),
        ear: None,
        turn: 0,
        let_go: None,
        at_work: false,
        said: String::new(),
        esc_comes: None,
        rehearsed,
        may_listen,
    };
    TALK.with(|t| *t.borrow_mut() = Some(talk));
    away();
    let told = move |said| on_the_window_thread(Box::new(move || is_ready(id, said)));
    if let Err(why) = hear::prepare(what, locale.as_deref(), told) {
        tell_that_it_failed(id, &why);
    }
}

fn is_ready(id: u64, said: Said) {
    let waits = with(|t| (t.id == id && !t.at_work).then_some(t.rehearsed.is_some()));
    match (waits.flatten(), said) {
        (Some(_), Said::Failed(why)) => tell_that_it_failed(id, &why),
        (Some(true), Said::Heard(_)) => open(None),
        _ => {}
    }
}

pub fn disarm(id: u64) {
    let is_it = with(|t| t.id == id && !t.at_work).unwrap_or(false);
    if is_it {
        TALK.with(|t| *t.borrow_mut() = None);
        away();
    }
}

pub fn is_worked_for() {
    LAST_WORK.set(Some(Instant::now()));
}

fn watch_the_work(id: u64) {
    later(AT_WORK_LOOK_EVERY, move || {
        if !with(|t| t.id == id && t.at_work).unwrap_or(false) {
            return;
        }
        match LAST_WORK
            .get()
            .is_some_and(|t| t.elapsed() > NOBODY_WORKS_AFTER)
        {
            true => {
                TALK.with(|t| *t.borrow_mut() = None);
                away();
            }
            false => watch_the_work(id),
        }
    });
}

pub fn flags_changed(key: u16, flags: usize) {
    press(match key {
        TALK_KEY if flags & TALK_KEY_IS_DOWN != 0 => Key::Talk {
            alone: flags & OTHER_MODIFIERS == 0,
        },
        TALK_KEY => Key::TalkUp,
        _ => Key::Other,
    });
}

pub fn ends_the_work() -> bool {
    let stops = with(|t| t.at_work.then(|| t.words.clone())).flatten();
    if let Some(words) = &stops {
        TALK.with(|t| *t.borrow_mut() = None);
        note(&words.stopped, words);
    }
    stops.is_some()
}

pub fn escape() {
    if ends_the_work() {
        return say(json!({"stop": true, "by": "voice"}));
    }
    press(Key::Other);
    take(Step::Fold);
}

pub fn rest() {
    TALK.with(|t| *t.borrow_mut() = None);
    away();
}

pub fn stop_of_the_band_came(window: *const AnyObject) -> Option<Instant> {
    BAND.with(|b| b.borrow().as_ref()?.stop_came(window))
}

fn keys_come() -> bool {
    !unsafe { IsSecureEventInputEnabled() }
}

fn show_the_work(id: u64) {
    let esc_comes = keys_come();
    let at_work = with(|t| (t.id == id && t.at_work).then_some(t.esc_comes)).flatten();
    let Some(shown) = at_work else {
        return;
    };
    let changed = with(|t| {
        t.esc_comes = Some(esc_comes);
        (t.said.clone(), t.words.clone())
    });
    if let Some((said, words)) = changed.filter(|_| shown != Some(esc_comes)) {
        let look = match esc_comes {
            true => Look::Working,
            false => Look::Locked,
        };
        show(look, &said, &words);
    }
    later(ESC_LOOK_EVERY, move || show_the_work(id));
}

pub fn press(key: Key) {
    let step = with(|t| match t.at_work {
        true => Step::Nothing,
        false => t.gate.press(key, Instant::now()),
    });
    if matches!(key, Key::Talk { .. }) && step.is_some() {
        later(HELD_FOR, || {
            let step = with(|t| t.gate.look(Instant::now()));
            take(step.unwrap_or(Step::Nothing));
        });
    }
    take(step.unwrap_or(Step::Nothing));
}

fn take(step: Step) {
    match step {
        Step::Open(key) if keys_come() => open(Some(key)),
        Step::Open(_) => {}
        Step::Finish => {
            with(|t| {
                t.let_go = Some(Instant::now());
                if let Some(ear) = &t.ear {
                    ear.finish();
                }
            });
        }
        Step::Fold => {
            with(|t| t.ear = None);
            away();
        }
        Step::Nothing => {}
    }
}

fn open(key: Option<KeyIsDown>) {
    let turn = TURNS.fetch_add(1, Ordering::SeqCst) + 1;
    let hears = move |said: Said| on_the_window_thread(Box::new(move || heard(turn, said)));
    let failed = with(|t| {
        let file = t.rehearsed.as_ref().map(|r| Sound::File {
            path: Path::new(&r.file),
            at_its_speed: true,
        });
        let microphone = |key| Some(Sound::Microphone(key, t.may_listen?));
        let sound = file.or_else(|| key.and_then(microphone))?;
        t.turn = turn;
        t.let_go = None;
        let ear = Ear::open(sound, t.locale.as_deref(), hears);
        let failed = ear.as_ref().err().cloned();
        t.ear = ear.ok();
        failed.map(|why| (t.id, why))
    });
    if let Some((id, why)) = failed.flatten() {
        tell_that_it_failed(id, &why);
    } else if with(|t| t.rehearsed.is_none()).unwrap_or(false) {
        watch_the_key(turn);
    }
}

fn watch_the_key(turn: u64) {
    later(STILL_HELD_EVERY, move || {
        let listens = with(|t| t.turn == turn && t.ear.is_some() && t.let_go.is_none());
        if !listens.unwrap_or(false) {
            return;
        }
        match unsafe { CGEventSourceFlagsState(HID_STATE as i32) } & ANY_OPTION {
            0 => press(Key::TalkUp),
            _ => watch_the_key(turn),
        }
    });
}

fn tell_that_it_failed(id: u64, why: &str) {
    TALK.with(|t| *t.borrow_mut() = None);
    away();
    say(json!({"heard": id, "error": why}));
}

fn heard(turn: u64, said: Said) {
    let now = with(|t| (t.turn == turn && t.ear.is_some()).then(|| (t.id, t.words.clone())));
    let Some((id, words)) = now.flatten() else {
        return;
    };
    match said {
        Said::Listening => {
            show(Look::Hold, &words.hold, &words);
            let held = with(|t| t.rehearsed.as_ref().map(|r| r.held_ms)).flatten();
            if let Some(ms) = held {
                later(Duration::from_millis(ms), || take(Step::Finish));
            }
        }
        Said::Partly(text) if text.trim().is_empty() => {}
        Said::Partly(text) => show(Look::Talking, text.trim(), &words),
        Said::Heard(text) => {
            let ms = with(|t| {
                t.ear = None;
                t.at_work = true;
                t.said = text.clone();
                t.let_go.map(|at| at.elapsed().as_millis() as u64)
            });
            say(json!({"heard": id, "text": text, "ms": ms.flatten()}));
            show_the_work(id);
            is_worked_for();
            watch_the_work(id);
        }
        Said::NoWords => {
            with(|t| t.ear = None);
            note(&words.unheard, &words);
        }
        Said::Failed(why) => tell_that_it_failed(id, &why),
    }
}
