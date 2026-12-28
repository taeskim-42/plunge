use super::*;

const TAB_LINE: f64 = 2.5;
const TAB_RADIUS: f64 = 10.0;
const PAGE_LINE: f64 = 4.0;
const PAGE_RADIUS: f64 = 4.0;
const GLOW: f64 = 8.0;
const PILL_HIGH: f64 = 18.0;
const ROOM_FOR_THE_TITLE: f64 = 74.0;
const LEFT_OF_THE_CLOSE_BUTTON: f64 = 30.0;
const FROM_THE_CORNER: f64 = 18.0;
const GROWS_WITH_ITS_WINDOW: usize = 1 << 1 | 1 << 4;

struct Marks {
    tag: Plate,
    pill: Retained<AnyObject>,
    page: Retained<AnyObject>,
    tab: Retained<AnyObject>,
}

thread_local! {
    static MARKS: OnceCell<Marks> = const { OnceCell::new() };
    static WIDE: Cell<Option<(Written, f64)>> = const { Cell::new(None) };
    static SAYS: RefCell<String> = const { RefCell::new(String::new()) };
    static IN_THE_CORNER: Cell<bool> = const { Cell::new(false) };
    static HELD_BACK: Cell<bool> = const { Cell::new(false) };
    static ANNOUNCES: Cell<bool> = const { Cell::new(false) };
}

static NEXT: Mutex<Option<Value>> = Mutex::new(None);

pub fn next(looks: Value) {
    if let Ok(mut n) = NEXT.lock() {
        *n = Some(looks);
    }
}

pub unsafe fn draw_what_came() {
    let next = NEXT.lock().ok().and_then(|mut n| n.take());
    if let Some(looks) = next {
        unsafe { draw(&looks) };
    }
}

pub fn holds_the_corner() -> bool {
    IN_THE_CORNER.get()
}

pub fn leaves_the_corner_to_an_announcement(yes: bool) {
    IN_THE_CORNER.set(false);
    ANNOUNCES.set(yes);
}

unsafe fn outline(view: &AnyObject, line: f64, radius: f64, strong: f64) {
    unsafe {
        let _: () = msg_send![view, setWantsLayer: Bool::YES];
        let layer: *mut AnyObject = msg_send![view, layer];
        let (r, g, b) = PURPLE;
        let _: () = msg_send![layer, setBorderWidth: line];
        let _: () = msg_send![layer, setCornerRadius: radius];
        let _: () = msg_send![layer, setBorderColor: cg_color(r, g, b, strong)];
    }
}

unsafe fn border(line: f64, radius: f64, glow: f64) -> Retained<AnyObject> {
    const SIDE: f64 = 100.0;
    unsafe {
        let w = plain_window(rect(0.0, 0.0, SIDE, SIDE));
        let view: Retained<AnyObject> = msg_send![&*w, contentView];
        outline(&view, line, radius, 0.95);
        if glow > 0.0 {
            let left = SIDE - 2.0 * line;
            let inner: objc2::rc::Allocated<AnyObject> = msg_send![class("NSView"), alloc];
            let inner: Retained<AnyObject> =
                msg_send![inner, initWithFrame: rect(line, line, left, left)];
            let _: () = msg_send![&*inner, setAutoresizingMask: GROWS_WITH_ITS_WINDOW];
            outline(&inner, glow, 0.0, 0.22);
            let _: () = msg_send![&*view, addSubview: &*inner];
        }
        w
    }
}

impl Marks {
    unsafe fn new() -> Marks {
        unsafe {
            Marks {
                tag: Plate::new(),
                pill: plain_window(NOWHERE),
                page: border(PAGE_LINE, PAGE_RADIUS, GLOW),
                tab: border(TAB_LINE, TAB_RADIUS, 0.0),
            }
        }
    }

    unsafe fn away(&self) {
        unsafe {
            self.tag.away();
            away(&self.pill);
            away(&self.page);
            away(&self.tab);
        }
    }

    unsafe fn write(&self, c: &Value) -> Option<(Written, f64)> {
        let word = |i: usize| c["words"][i].as_str().unwrap_or("");
        let said = [word(0), word(1), word(2)].join("|");
        if SAYS.replace(said.clone()) != said {
            unsafe {
                let (view, wide) = pill(word(0));
                let _: () = msg_send![&*self.pill, setContentView: &*view];
                WIDE.set(Some((self.tag.write(word(1), word(2)), wide)));
            }
        }
        WIDE.get()
    }
}

unsafe fn pill(text: &str) -> (Retained<AnyObject>, f64) {
    unsafe {
        let (field, mut needs) = written(&format!("● {text}"), 10.5, WHITE);
        needs.w = needs.w.ceil();
        let wide = needs.w + 14.0;
        let view = rounded(rect(0.0, 0.0, wide, PILL_HIGH), PURPLE);
        put(&view, &field, needs, 7.0, PILL_HIGH);
        (view, wide)
    }
}

type Place = (f64, f64, f64, f64);

fn on_screen((x, y, wide, high): Place, primary_height: f64) -> Rect {
    let (left, low) = ax_to_screen(primary_height, x, y, high);
    rect(left, low, wide, high)
}

unsafe fn put_over(w: &AnyObject, at: Option<Rect>, window: u32) {
    unsafe {
        match at {
            None => away(w),
            Some(at) => {
                let _: () = msg_send![w, setFrame: at, display: Bool::YES];
                show_just_above(w, Some(window));
            }
        }
    }
}

fn four(v: &Value) -> Option<Place> {
    let n = |i: usize| v.get(i).and_then(Value::as_f64);
    let all = (n(0)?, n(1)?, n(2)?, n(3)?);
    (all.2 >= 8.0 && all.3 >= 8.0).then_some(all)
}

fn place_of_the_tag((x, y, w, h): Place, wide: f64) -> Option<Place> {
    let fits = w > wide + 2.0 * FROM_THE_CORNER && h > 4.0 * SIGN_HIGH;
    let left = x + w - wide - FROM_THE_CORNER;
    let top = y + h - SIGN_HIGH - FROM_THE_CORNER;
    fits.then_some((left, top, wide, SIGN_HIGH))
}

fn place_of_the_pill((x, y, w, h): Place, wide: f64) -> Option<Place> {
    let left = x + w - LEFT_OF_THE_CLOSE_BUTTON - wide;
    let top = y + (h - PILL_HIGH) / 2.0;
    (w >= wide + ROOM_FOR_THE_TITLE).then_some((left, top, wide, PILL_HIGH))
}

fn covers(v: &Value, at: Point) -> bool {
    let all = v["covers"].as_array().into_iter().flatten();
    let holds_it = |(x, y, w, h): Place| (x..x + w).contains(&at.x) && (y..y + h).contains(&at.y);
    all.filter_map(four).any(holds_it)
}

unsafe fn on_some_screen(at: Point, high: f64) -> bool {
    unsafe {
        let screens: *mut AnyObject = msg_send![class("NSScreen"), screens];
        let count: usize = msg_send![screens, count];
        let here = Point {
            x: at.x,
            y: high - at.y,
        };
        (0..count).any(|i| {
            let screen: *mut AnyObject = msg_send![screens, objectAtIndex: i];
            let frame: Rect = msg_send![screen, frame];
            holds(&frame, here)
        })
    }
}

unsafe fn stop_can_be_seen(c: &Value, plate: Option<Place>, high: f64) -> bool {
    plate.is_some_and(|(x, y, w, h)| {
        let stop = Point {
            x: x + w - 20.0,
            y: y + h / 2.0,
        };
        !covers(c, stop) && unsafe { on_some_screen(stop, high) }
    })
}

unsafe fn draw(c: &Value) {
    let high = unsafe { primary_height() };
    let seen = MARKS.with(|m| unsafe {
        let m = m.get_or_init(|| Marks::new());
        let window = c["window"].as_u64().and_then(|w| u32::try_from(w).ok());
        let (Some(window), Some((tag, pill))) = (window, m.write(c)) else {
            m.away();
            return false;
        };
        let screen = |p: Place| on_screen(p, high);
        let at_work = c["at_work"].as_bool().unwrap_or(true);
        let (tab, page) = (four(&c["tab"]), four(&c["page"]));
        let plate = page.and_then(|p| place_of_the_tag(p, tag.wide));
        let pill = tab
            .filter(|_| at_work)
            .and_then(|t| place_of_the_pill(t, pill));
        let shown = plate.filter(|_| !HELD_BACK.get()).map(screen);
        put_over(&m.tag.stop, shown.map(|p| tag.stop_in(&p)), window);
        put_over(&m.tag.words, shown, window);
        put_over(&m.pill, pill.map(screen), window);
        put_over(&m.page, page.filter(|_| at_work).map(screen), window);
        put_over(&m.tab, tab.map(screen), window);
        stop_can_be_seen(c, plate, high)
    });
    let is_free = !HELD_BACK.get() && !ANNOUNCES.get();
    match c["corner"].as_str().filter(|_| !seen && is_free) {
        Some(text) => unsafe {
            SIGNS.fetch_add(1, Ordering::SeqCst);
            IN_THE_CORNER.set(true);
            show_sign(text, c["words"][2].as_str().unwrap_or(""));
        },
        None if IN_THE_CORNER.replace(false) => take_signs_away(),
        None => {}
    }
}

pub fn hold_the_tag_back(yes: bool) {
    HELD_BACK.set(yes);
    MARKS.with(|m| {
        if let Some(m) = m.get().filter(|_| yes) {
            unsafe { m.tag.away() };
        }
    });
}

pub fn take_all_away() {
    MARKS.with(|m| {
        if let Some(m) = m.get() {
            unsafe { m.away() };
        }
    });
}

pub fn is_the_stop_button(window: *const AnyObject) -> bool {
    MARKS.with(|m| {
        let tag = m.get().map(|m| Retained::as_ptr(&m.tag.stop));
        tag == Some(window)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tag_sits_inside_the_page_and_the_pill_inside_the_tab() {
        let page = (100.0, 130.0, 1000.0, 620.0);
        let tag = place_of_the_tag(page, 300.0);
        assert_eq!(tag, Some((782.0, 706.0, 300.0, SIGN_HIGH)));
        assert_eq!(place_of_the_tag((0.0, 0.0, 320.0, 620.0), 300.0), None);
        let pill = place_of_the_pill((200.0, 60.0, 240.0, 34.0), 60.0);
        assert_eq!(pill, Some((350.0, 68.0, 60.0, PILL_HIGH)));
        assert_eq!(place_of_the_pill((200.0, 60.0, 100.0, 34.0), 60.0), None);
    }

    unsafe extern "C" {
        fn CGColorSpaceCreateDeviceRGB() -> *mut c_void;
        fn CGBitmapContextCreate(
            data: *mut c_void,
            wide: usize,
            high: usize,
            bits: usize,
            row: usize,
            space: *mut c_void,
            info: u32,
        ) -> *mut c_void;
        fn CGContextTranslateCTM(c: *mut c_void, x: f64, y: f64);
        fn CGContextScaleCTM(c: *mut c_void, x: f64, y: f64);
        fn CGContextSaveGState(c: *mut c_void);
        fn CGContextRestoreGState(c: *mut c_void);
    }

    #[repr(transparent)]
    #[derive(Clone, Copy)]
    struct ContextRef(*mut c_void);

    unsafe impl Encode for ContextRef {
        const ENCODING: Encoding = Encoding::Pointer(&Encoding::Struct("CGContext", &[]));
    }

    #[used]
    #[unsafe(link_section = "__DATA,__mod_init_func")]
    static ON_THE_MAIN_THREAD: extern "C" fn() = draw_a_picture_when_asked;

    extern "C" fn draw_a_picture_when_asked() {
        let Ok(to) = std::env::var("PLUNGE_PICTURE") else {
            return;
        };
        let name = to.rsplit('/').next().unwrap_or_default();
        unsafe {
            let _: *mut AnyObject = msg_send![class("NSApplication"), sharedApplication];
            match name {
                "marks.raw" => picture((1400.0, 700.0), &to, the_marks()),
                "band.raw" => picture((1100.0, 960.0), &to, band::looks_for_a_picture()),
                _ => {
                    let panel = the_question();
                    let frame: Rect = msg_send![&*panel, frame];
                    let size = (frame.size.w, frame.size.h);
                    println!("{} x {}", size.0, size.1);
                    picture(size, &to, vec![(panel, rect(0.0, 0.0, size.0, size.1))]);
                }
            }
        }
        std::process::exit(0);
    }

    unsafe fn the_question() -> Retained<AnyObject> {
        let place = say::Place::Tab("portal.azure.com".into());
        let why = [
            "press \"만들기\" (button; \"만들기\" makes it a risky step)".to_string(),
            "send what you entered to portal.azure.com".to_string(),
        ];
        let lines = [
            say::wants("Claude", &why),
            say::line("Site", "portal.azure.com"),
            say::line(
                "App",
                &format!(
                    "/Applications/Google Chrome.app ({})",
                    say::signed(Some("Google LLC"))
                ),
            ),
        ];
        let buttons = say::buttons(&place);
        let c = json!({
            "means": say::going_on(&place, "Claude", "Google Chrome"),
            "deny": buttons.deny,
            "once": buttons.once,
            "go_on": buttons.go_on,
        });
        let title = say::title("Google Chrome");
        let limit = Duration::from_secs(60);
        unsafe {
            let q = put_question(&title, &lines.join("\n"), &c, limit);
            for (_, button, _) in &q.buttons {
                let _: () = msg_send![&**button, setEnabled: Bool::YES];
            }
            q.panel
        }
    }

    unsafe fn the_marks() -> Vec<(Retained<AnyObject>, Rect)> {
        let c = json!({"words": ["작업 중", "plunge가 이 탭에서만 일하는 중", "멈추기"]});
        let tab = (628.0, 46.0, 240.0, 34.0);
        let page = (0.0, 166.0, 1400.0, 534.0);
        unsafe {
            let m = Marks::new();
            let (tag, pill) = m.write(&c).unwrap();
            let at = |p| on_screen(p, 700.0);
            let plate = at(place_of_the_tag(page, tag.wide).unwrap());
            vec![
                (m.page, at(page)),
                (m.tab, at(tab)),
                (m.pill, at(place_of_the_pill(tab, pill).unwrap())),
                (m.tag.words, plate),
                (m.tag.stop, tag.stop_in(&plate)),
            ]
        }
    }

    unsafe fn picture((wide, high): (f64, f64), to: &str, all: Vec<(Retained<AnyObject>, Rect)>) {
        unsafe {
            let space = CGColorSpaceCreateDeviceRGB();
            let (dots_wide, dots_high) = (wide as usize * 2, high as usize * 2);
            let mut dots = vec![0u8; dots_wide * dots_high * 4];
            let into = dots.as_mut_ptr() as *mut c_void;
            let context =
                CGBitmapContextCreate(into, dots_wide, dots_high, 8, dots_wide * 4, space, 1);
            CGContextScaleCTM(context, 2.0, 2.0);
            for (w, at) in all {
                let _: () = msg_send![&*w, setFrame: at, display: Bool::YES];
                let view: *mut AnyObject = msg_send![&*w, contentView];
                let _: () = msg_send![view, setWantsLayer: Bool::YES];
                let _: () = msg_send![view, layoutSubtreeIfNeeded];
                let _: () = msg_send![view, display];
                let _: () = msg_send![class("CATransaction"), flush];
                let layer: *mut AnyObject = msg_send![view, layer];
                CGContextSaveGState(context);
                CGContextTranslateCTM(context, at.origin.x, at.origin.y);
                let _: () = msg_send![layer, renderInContext: ContextRef(context)];
                CGContextRestoreGState(context);
            }
            std::fs::write(to, dots).unwrap();
        }
    }

    #[test]
    fn a_window_over_the_stop_button_hides_it() {
        let c = json!({"covers": [[0.0, 0.0, 500.0, 400.0], [900.0, 600.0, 200.0, 200.0]]});
        let at = |x, y| Point { x, y };
        assert!(covers(&c, at(10.0, 10.0)) && covers(&c, at(1000.0, 700.0)));
        assert!(!covers(&c, at(700.0, 500.0)));
        assert!(!covers(&json!({}), at(10.0, 10.0)));
    }

    #[test]
    fn the_stop_button_lies_at_the_right_end_of_its_plate() {
        let written = Written {
            wide: 300.0,
            stop: Size { w: 60.0, h: 20.0 },
        };
        let plate = rect(50.0, 80.0, 300.0, SIGN_HIGH);
        let stop = written.stop_in(&plate);
        assert!(stop.origin.x > plate.origin.x + 200.0);
        assert!(stop.origin.x + stop.size.w < plate.origin.x + plate.size.w);
        assert!(stop.origin.y > plate.origin.y);
        assert!(stop.origin.y + stop.size.h < plate.origin.y + plate.size.h);
    }
}
