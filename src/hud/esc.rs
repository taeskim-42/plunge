use super::*;
use std::cell::Cell;

type Ref = *mut c_void;

#[repr(C)]
struct EventKind {
    class: u32,
    kind: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct KeyId {
    signature: u32,
    id: u32,
}

#[link(name = "Carbon", kind = "framework")]
unsafe extern "C" {
    fn GetEventDispatcherTarget() -> Ref;
    fn InstallEventHandler(
        target: Ref,
        handler: extern "C" fn(Ref, Ref, *mut c_void) -> i32,
        count: usize,
        kinds: *const EventKind,
        data: *mut c_void,
        installed: *mut Ref,
    ) -> i32;
    fn RegisterEventHotKey(
        code: u32,
        modifiers: u32,
        id: KeyId,
        target: Ref,
        options: u32,
        key: *mut Ref,
    ) -> i32;
    fn UnregisterEventHotKey(key: Ref) -> i32;
    fn GetEventKind(event: Ref) -> u32;
    fn CopyEventCGEvent(event: Ref) -> CGEventRef;
}

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGEventSourceKeyState(state: i32, key: u16) -> bool;
}

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    static kCFRunLoopCommonModes: CFTypeRef;
    fn CFRunLoopGetMain() -> CFTypeRef;
    fn CFRunLoopPerformBlock(
        run_loop: CFTypeRef,
        mode: CFTypeRef,
        block: &block2::DynBlock<dyn Fn()>,
    );
    fn CFRunLoopWakeUp(run_loop: CFTypeRef);
}

pub fn the_window_thread_says_it_is_awake(asked: u64) {
    let answer = RcBlock::new(move || say(json!({"awake": asked})));
    unsafe {
        let main = CFRunLoopGetMain();
        CFRunLoopPerformBlock(main, kCFRunLoopCommonModes, &answer);
        CFRunLoopWakeUp(main);
    }
}

const KEYBOARD: u32 = u32::from_be_bytes(*b"keyb");
const PRESSED: u32 = 5;
const RELEASED: u32 = 6;
const ALONE: u32 = 0;
const WITH_OPTION: u32 = 1 << 11;
const OURS: KeyId = KeyId {
    signature: u32::from_be_bytes(*b"plng"),
    id: 1,
};

#[derive(Clone, Copy, Default, PartialEq, Debug)]
struct Hold {
    band_is_shown: bool,
    is_down: bool,
}

impl Hold {
    fn takes_esc(self) -> bool {
        self.band_is_shown || self.is_down
    }
}

thread_local! {
    static HOLD: Cell<Hold> = const { Cell::new(Hold { band_is_shown: false, is_down: false }) };
    static TAKEN: Cell<[Ref; 2]> = const { Cell::new([std::ptr::null_mut(); 2]) };
    static LISTENS: Cell<bool> = const { Cell::new(false) };
}

fn listen() {
    if LISTENS.get() {
        return;
    }
    let kinds = [PRESSED, RELEASED].map(|kind| EventKind {
        class: KEYBOARD,
        kind,
    });
    let failed = unsafe {
        InstallEventHandler(
            GetEventDispatcherTarget(),
            on_key,
            kinds.len(),
            kinds.as_ptr(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        )
    };
    LISTENS.set(failed == 0);
}

fn take(modifiers: u32) -> Ref {
    let mut key = std::ptr::null_mut();
    unsafe {
        RegisterEventHotKey(
            ESCAPE as u32,
            modifiers,
            OURS,
            GetEventDispatcherTarget(),
            0,
            &mut key,
        )
    };
    key
}

fn give_back(key: Ref) {
    if !key.is_null() {
        unsafe { UnregisterEventHotKey(key) };
    }
}

fn now(hold: Hold) {
    let before = HOLD.replace(hold).takes_esc();
    if before != hold.takes_esc() {
        say(json!({"keeps_esc": hold.takes_esc()}));
    }
    match (before, hold.takes_esc()) {
        (false, true) => {
            listen();
            if LISTENS.get() {
                TAKEN.set([ALONE, WITH_OPTION].map(take));
            }
        }
        (true, false) => TAKEN
            .replace([std::ptr::null_mut(); 2])
            .into_iter()
            .for_each(give_back),
        _ => {}
    }
}

fn mark_of(event: Ref) -> Option<i64> {
    unsafe {
        let cg = CopyEventCGEvent(event);
        if cg.is_null() {
            return None;
        }
        let mark = CGEventGetIntegerValueField(cg, USER_DATA_FIELD);
        CFRelease(cg as CFTypeRef);
        Some(mark)
    }
}

fn stops_the_agent(mark: Option<i64>) -> bool {
    mark != Some(human::TAG)
}

extern "C" fn on_key(_: Ref, event: Ref, _: *mut c_void) -> i32 {
    let is_down = unsafe { GetEventKind(event) } == PRESSED;
    now(Hold {
        is_down,
        ..HOLD.get()
    });
    if is_down && stops_the_agent(mark_of(event)) {
        the_person_pressed_escape();
    }
    0
}

pub fn goes_to_plunge_while_the_band_is_shown(band_is_shown: bool) {
    now(Hold {
        band_is_shown,
        ..HOLD.get()
    });
}

pub fn is_let_go_unless_still_down() {
    let hold = HOLD.get();
    if hold.is_down && !unsafe { CGEventSourceKeyState(HID_STATE as i32, ESCAPE as u16) } {
        now(Hold {
            is_down: false,
            ..hold
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_esc_plunge_took_stops_the_agent_unless_plunge_pressed_it_itself() {
        assert!(stops_the_agent(Some(0)) && stops_the_agent(Some(7)));
        assert!(stops_the_agent(None));
        assert!(!stops_the_agent(Some(human::TAG)));
    }

    #[test]
    fn plunge_takes_esc_only_for_the_band_or_until_the_key_it_took_is_up() {
        let takes = |band_is_shown, is_down| {
            Hold {
                band_is_shown,
                is_down,
            }
            .takes_esc()
        };
        assert!(!takes(false, false));
        assert!(takes(true, false));
        assert!(takes(true, true));
        assert!(takes(false, true));
    }
}
