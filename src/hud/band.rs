use super::*;
use std::ops::Range as Span;

const ROOM_BELOW: f64 = 40.0;
const PAD: Size = Size { w: 26.0, h: 16.0 };
const GAP: f64 = 18.0;
const WIDEST: f64 = 980.0;
const RADIUS: f64 = 26.0;
const LINES: f64 = 2.0;
const DARK: (f64, f64, f64) = (0.15, 0.13, 0.23);
const BRIGHT: (f64, f64, f64) = (0.36, 0.17, 0.88);
const KEY_TEXT: (f64, f64, f64) = (0.15, 0.13, 0.23);
const PALE: (f64, f64, f64) = (0.79, 0.72, 1.0);
const NUMBER_GROWS: f64 = 1.45;
const NUMBER: (f64, f64, f64) = (1.0, 0.88, 0.36);
const BARS: [f64; 7] = [14.0, 26.0, 38.0, 22.0, 34.0, 18.0, 12.0];

#[link(name = "QuartzCore", kind = "framework")]
unsafe extern "C" {
    static kCAMediaTimingFunctionEaseInEaseOut: *const AnyObject;
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Look {
    Hold,
    Talking,
    Working,
    Locked,
    Note,
}

#[derive(Clone, Default)]
pub struct Words {
    pub hold: String,
    pub let_go: String,
    pub working: String,
    pub stop: String,
    pub unheard: String,
    pub stopped: String,
}

impl Words {
    pub fn of(c: &Value) -> Words {
        let word = |k: &str| c[k].as_str().unwrap_or_default().to_string();
        Words {
            hold: word("hold"),
            let_go: word("let_go"),
            working: word("working"),
            stop: word("stop"),
            unheard: word("unheard"),
            stopped: word("stopped"),
        }
    }
}

type Part = (Retained<AnyObject>, Size);

#[repr(C)]
#[derive(Clone, Copy)]
struct Utf16 {
    from: usize,
    long: usize,
}

unsafe impl Encode for Utf16 {
    const ENCODING: Encoding = Encoding::Struct("_NSRange", &[usize::ENCODING, usize::ENCODING]);
}

struct Drawn {
    look: Look,
    root: Retained<AnyObject>,
    text: Retained<AnyObject>,
    before: Vec<Part>,
    after: Vec<Part>,
    widest_text: f64,
}

pub struct Band {
    window: Retained<AnyObject>,
    stop: Retained<AnyObject>,
    stop_came: Option<Instant>,
    drawn: Option<Drawn>,
}

fn is_a_korean_number(word: &str) -> bool {
    const ONES: &str = "영일이삼사오육칠팔구";
    const TIMES: &str = "십백천만억조";
    let is_in = |c: char| ONES.contains(c) || TIMES.contains(c);
    let rest = word.trim_start_matches(is_in);
    let number = &word[..word.len() - rest.len()];
    let is_counted = rest.is_empty() || counts_something(rest);
    is_counted && number.chars().count() > 1 && number.contains(|c| TIMES.contains(c))
}

fn counts_something(rest: &str) -> bool {
    const COUNTED: [&str; 18] = [
        "원",
        "달러",
        "개",
        "명",
        "장",
        "번",
        "권",
        "퍼센트",
        "시",
        "가지",
        "병",
        "잔",
        "마리",
        "분",
        "대",
        "통",
        "달",
        "살",
    ];
    COUNTED.iter().any(|c| rest.starts_with(c))
}

fn is_a_count_in_korean(word: &str, next: &str) -> bool {
    const TENS: [&str; 10] = [
        "열", "스물", "스무", "서른", "마흔", "쉰", "예순", "일흔", "여든", "아흔",
    ];
    const ONES: [&str; 9] = [
        "한", "두", "세", "네", "다섯", "여섯", "일곱", "여덟", "아홉",
    ];
    let taken = |word: &str, all: &[&str]| -> usize {
        let first = all.iter().find(|n| word.starts_with(**n));
        first.map_or(0, |n| n.len())
    };
    let tens = taken(word, &TENS);
    let long = tens + taken(&word[tens..], &ONES);
    long > 0
        && match &word[long..] {
            "" => counts_something(next),
            rest => counts_something(rest),
        }
}

fn numbers_in(text: &str) -> Vec<Span<usize>> {
    const JOINS: &str = ".,:/";
    const BEFORE: &str = "$€£¥₩-";
    const AFTER: &str = "%십백천만억조百千万億兆";
    let mut found: Vec<Span<usize>> = Vec::new();
    for (at, c) in text.char_indices() {
        let end = at + c.len_utf8();
        let goes_on = found.last().is_some_and(|n| {
            let between = &text[n.end..at];
            between.is_empty() || between.chars().count() == 1 && JOINS.contains(between)
        });
        match found.last_mut().filter(|_| goes_on) {
            Some(n) if c.is_numeric() => n.end = end,
            Some(n) if n.end == at && AFTER.contains(c) => n.end = end,
            _ if c.is_numeric() => {
                let sign = text[..at].chars().next_back();
                let sign = sign.filter(|s| BEFORE.contains(*s));
                found.push(at - sign.map_or(0, char::len_utf8)..end);
            }
            _ => {}
        }
    }
    let words: Vec<&str> = text.split_whitespace().collect();
    let numbers = words.iter().enumerate().filter(|(i, w)| {
        let next = words.get(i + 1).copied().unwrap_or_default();
        is_a_korean_number(w) || is_a_count_in_korean(w, next)
    });
    found.extend(numbers.map(|(_, w)| {
        let at = w.as_ptr() as usize - text.as_ptr() as usize;
        at..at + w.len()
    }));
    found
}

unsafe fn with_large_numbers(text: &str, points: f64) -> Retained<AnyObject> {
    const BY_WORDS: usize = 0xFFFF;
    let in_utf16 = |span: Span<usize>| Utf16 {
        from: text[..span.start].encode_utf16().count(),
        long: text[span].encode_utf16().count(),
    };
    unsafe {
        let all: objc2::rc::Allocated<AnyObject> =
            msg_send![class("NSMutableAttributedString"), alloc];
        let all: Retained<AnyObject> = msg_send![all, initWithString: &*ns_string(text)];
        let set = |name: &str, value: &AnyObject, on: Span<usize>| {
            let _: () = msg_send![&*all, addAttribute: &*ns_string(name), value: value, range: in_utf16(on)];
        };
        let bold = |points: f64| -> Retained<AnyObject> {
            msg_send![class("NSFont"), boldSystemFontOfSize: points]
        };
        let lines: Retained<AnyObject> = msg_send![class("NSMutableParagraphStyle"), new];
        let _: () = msg_send![&*lines, setLineBreakStrategy: BY_WORDS];
        let (r, g, b) = NUMBER;
        set("NSParagraphStyle", &lines, 0..text.len());
        set("NSFont", &bold(points), 0..text.len());
        set("NSColor", &color(1.0, 1.0, 1.0, 1.0), 0..text.len());
        for number in numbers_in(text) {
            set("NSFont", &bold(points * NUMBER_GROWS), number.clone());
            set("NSColor", &color(r, g, b, 1.0), number);
        }
        all
    }
}

fn the_end_that_fits(text: &str, fits: impl Fn(&str) -> bool) -> String {
    if fits(text) {
        return text.to_string();
    }
    let starts: Vec<usize> = text.char_indices().map(|(i, _)| i).collect();
    let from = |at: usize| format!("…{}", text[at..].trim_start());
    let first = starts.partition_point(|at| !fits(&from(*at)));
    let at = starts.get(first).copied().unwrap_or(text.len());
    let word = text[at..].find(' ').filter(|n| *n < 24).map(|n| at + n);
    from(word.unwrap_or(at))
}

unsafe fn plate(size: Size, radius: f64, (r, g, b): (f64, f64, f64)) -> Retained<AnyObject> {
    unsafe {
        let view: objc2::rc::Allocated<AnyObject> = msg_send![class("NSView"), alloc];
        let view: Retained<AnyObject> =
            msg_send![view, initWithFrame: rect(0.0, 0.0, size.w, size.h)];
        let _: () = msg_send![&*view, setWantsLayer: Bool::YES];
        let layer: *mut AnyObject = msg_send![&*view, layer];
        let _: () = msg_send![layer, setCornerRadius: radius];
        let _: () = msg_send![layer, setBackgroundColor: cg_color(r, g, b, 0.96)];
        view
    }
}

unsafe fn in_a_column(lines: Vec<Part>, room: Size) -> Vec<(Retained<AnyObject>, Rect)> {
    let high: f64 = lines.iter().map(|(_, s)| s.h).sum();
    let mut top = (room.h + high) / 2.0;
    lines
        .into_iter()
        .map(|(view, size)| {
            top -= size.h;
            (view, rect((room.w - size.w) / 2.0, top, size.w, size.h))
        })
        .collect()
}

unsafe fn key(sign: Option<&str>, name: &str, size: Size, held: bool) -> Part {
    unsafe {
        let view = plate(size, 10.0, WHITE);
        if held {
            let layer: *mut AnyObject = msg_send![&*view, layer];
            let (r, g, b) = PALE;
            let _: () = msg_send![layer, setBorderWidth: 3.0f64];
            let _: () = msg_send![layer, setBorderColor: cg_color(r, g, b, 1.0)];
        }
        let sign = sign.map(|s| written(s, size.h * 0.34, KEY_TEXT));
        let name = written(
            name,
            size.h * if sign.is_some() { 0.24 } else { 0.32 },
            KEY_TEXT,
        );
        let lines = sign.into_iter().chain([name]).collect();
        for (field, at) in in_a_column(lines, size) {
            let _: () = msg_send![&*field, setFrame: at];
            let _: () = msg_send![&*view, addSubview: &*field];
        }
        (view, size)
    }
}

unsafe fn the_stop(text: &str) -> Part {
    const HIGH: f64 = 42.0;
    unsafe {
        let (_, needs) = written(text, HIGH * 0.32, KEY_TEXT);
        let size = Size {
            w: needs.w.ceil() + 28.0,
            h: HIGH,
        };
        key(None, text, size, false)
    }
}

unsafe fn waves() -> Part {
    unsafe {
        let (bar, gap, high) = (5.0, 4.0, 40.0);
        let size = Size {
            w: BARS.len() as f64 * (bar + gap) - gap,
            h: high,
        };
        let view: objc2::rc::Allocated<AnyObject> = msg_send![class("NSView"), alloc];
        let view: Retained<AnyObject> =
            msg_send![view, initWithFrame: rect(0.0, 0.0, size.w, size.h)];
        let _: () = msg_send![&*view, setWantsLayer: Bool::YES];
        let into: *mut AnyObject = msg_send![&*view, layer];
        for (i, tall) in BARS.iter().enumerate() {
            let layer: Retained<AnyObject> = msg_send![class("CALayer"), layer];
            let at = rect(i as f64 * (bar + gap), (high - tall) / 2.0, bar, *tall);
            let _: () = msg_send![&*layer, setFrame: at];
            let _: () = msg_send![&*layer, setCornerRadius: bar / 2.0];
            let _: () = msg_send![&*layer, setBackgroundColor: cg_color(1.0, 1.0, 1.0, 1.0)];
            let moves: Retained<AnyObject> = msg_send![class("CABasicAnimation"), animationWithKeyPath: &*ns_string("transform.scale.y")];
            let least: Retained<AnyObject> =
                msg_send![class("NSNumber"), numberWithDouble: 0.35f64];
            let _: () = msg_send![&*moves, setToValue: &*least];
            let _: () = msg_send![&*moves, setDuration: 0.28 + 0.05 * (i % 4) as f64];
            let _: () = msg_send![&*moves, setAutoreverses: Bool::YES];
            let _: () = msg_send![&*moves, setRepeatCount: f32::MAX];
            let soft: Retained<AnyObject> = msg_send![class("CAMediaTimingFunction"), functionWithName: kCAMediaTimingFunctionEaseInEaseOut];
            let _: () = msg_send![&*moves, setTimingFunction: &*soft];
            let _: () = msg_send![&*layer, addAnimation: &*moves, forKey: &*ns_string("speaks")];
            let _: () = msg_send![into, addSublayer: &*layer];
        }
        (view, size)
    }
}

unsafe fn microphone() -> Option<Part> {
    unsafe {
        let named: Option<Retained<AnyObject>> = msg_send![class("NSImage"), imageWithSystemSymbolName: &*ns_string("mic.fill"), accessibilityDescription: std::ptr::null::<AnyObject>()];
        let big: Retained<AnyObject> = msg_send![class("NSImageSymbolConfiguration"), configurationWithPointSize: 30.0f64, weight: 0.23f64];
        let image: Option<Retained<AnyObject>> =
            msg_send![&*named?, imageWithSymbolConfiguration: &*big];
        let image = image?;
        let size: Size = msg_send![&*image, size];
        let view: Retained<AnyObject> =
            msg_send![class("NSImageView"), imageViewWithImage: &*image];
        let _: () = msg_send![&*view, setContentTintColor: &*color(1.0, 1.0, 1.0, 1.0)];
        Some((view, size))
    }
}

unsafe fn put_in_front(window: &AnyObject, level: isize, at: Rect) {
    unsafe {
        let _: () = msg_send![window, setCollectionBehavior: ON_EVERY_SPACE];
        let _: () = msg_send![window, setLevel: level];
        let _: () = msg_send![window, setFrame: at, display: Bool::YES];
        let _: () = msg_send![window, orderFrontRegardless];
    }
}

fn points_of(look: Look) -> f64 {
    match look {
        Look::Hold | Look::Talking => 30.0,
        Look::Working | Look::Locked | Look::Note => 24.0,
    }
}

impl Drawn {
    unsafe fn new(look: Look, words: &Words) -> Drawn {
        unsafe {
            let big = Size { w: 78.0, h: 58.0 };
            let small = Size { w: 54.0, h: 42.0 };
            let (before, after) = match look {
                Look::Hold => (
                    vec![key(Some("⌥"), "option", big, true)],
                    microphone().into_iter().collect(),
                ),
                Look::Talking => (
                    vec![waves()],
                    vec![
                        key(Some("⌥"), "option", small, true),
                        written(&words.let_go, 14.0, PALE),
                    ],
                ),
                Look::Working => (
                    vec![written(&words.working, 15.0, PALE)],
                    vec![
                        key(None, "esc", small, false),
                        written(&words.stop, 15.0, WHITE),
                    ],
                ),
                Look::Locked => {
                    let (_, room) = the_stop(&words.stop);
                    (
                        vec![written(&words.working, 15.0, PALE)],
                        vec![(plate(room, 10.0, DARK), room)],
                    )
                }
                Look::Note => (vec![], vec![]),
            };
            let dress = match look {
                Look::Hold | Look::Talking => BRIGHT,
                Look::Working | Look::Locked | Look::Note => DARK,
            };
            let root = plate(Size { w: 10.0, h: 10.0 }, RADIUS, dress);
            let (text, _) = label("", points_of(look), true, WIDEST);
            for (view, _) in before.iter().chain(&after) {
                let _: () = msg_send![&*root, addSubview: &**view];
            }
            let _: () = msg_send![&*root, addSubview: &*text];
            Drawn {
                look,
                root,
                text,
                before,
                after,
                widest_text: 0.0,
            }
        }
    }

    unsafe fn size_of_the_text(&self, text: &str, width: f64) -> Size {
        unsafe {
            let shown = with_large_numbers(text, points_of(self.look));
            let _: () = msg_send![&*self.text, setAttributedStringValue: &*shown];
            let cell: *mut AnyObject = msg_send![&*self.text, cell];
            let fits: Size =
                msg_send![cell, cellSizeForBounds: rect(0.0, 0.0, width.max(1.0), 100_000.0)];
            Size {
                w: fits.w.ceil(),
                h: fits.h.ceil(),
            }
        }
    }

    unsafe fn write(&mut self, said: &str, widest: f64) -> Size {
        let of = |parts: &[Part]| parts.iter().map(|(_, s)| s.w + GAP).sum::<f64>();
        let room = widest - 2.0 * PAD.w - of(&self.before) - of(&self.after);
        unsafe {
            let highest = match numbers_in(said).is_empty() {
                true => "가g",
                false => "가0",
            };
            let one_line = self.size_of_the_text(highest, room).h;
            let fits = |t: &str| self.size_of_the_text(t, room).h <= one_line * LINES + 2.0;
            let shown = the_end_that_fits(said, fits);
            let text = self.size_of_the_text(&shown, room);
            self.widest_text = self.widest_text.max(text.w).min(room);
            let sides = self.before.iter().chain(&self.after);
            let tallest = sides.map(|(_, s)| s.h).fold(text.h, f64::max);
            let high = tallest + 2.0 * PAD.h;
            let mut x = PAD.w;
            let mut put_next = |view: &AnyObject, size: Size, takes: f64| {
                let at = rect(x, ((high - size.h) / 2.0).floor(), size.w, size.h);
                let _: () = msg_send![view, setFrame: at];
                x += takes + GAP;
            };
            for (view, size) in &self.before {
                put_next(view, *size, size.w);
            }
            put_next(&self.text, text, self.widest_text);
            for (view, size) in &self.after {
                put_next(view, *size, size.w);
            }
            Size {
                w: x - GAP + PAD.w,
                h: high,
            }
        }
    }
}

impl Band {
    pub unsafe fn new() -> Band {
        Band {
            window: unsafe { plain_window(NOWHERE) },
            stop: unsafe { window_to_click() },
            stop_came: None,
            drawn: None,
        }
    }

    unsafe fn draw(&mut self, look: Look, text: &str, words: &Words, widest: f64) -> Size {
        unsafe {
            let same = self.drawn.take().filter(|d| d.look == look);
            let mut drawn = same.unwrap_or_else(|| Drawn::new(look, words));
            if look == Look::Locked {
                let (button, _) = the_stop(&words.stop);
                let _: () = msg_send![&*self.stop, setContentView: &*button];
            }
            let size = drawn.write(text, widest);
            let _: () = msg_send![&*self.window, setContentView: &*drawn.root];
            self.drawn = Some(drawn);
            size
        }
    }

    pub unsafe fn show(&mut self, look: Look, text: &str, words: &Words) {
        unsafe {
            let screen: *mut AnyObject = msg_send![class("NSScreen"), mainScreen];
            let free: Rect = msg_send![screen, visibleFrame];
            let size = self.draw(look, text, words, WIDEST.min(free.size.w - 80.0));
            let at = rect(
                (free.origin.x + (free.size.w - size.w) / 2.0).floor(),
                free.origin.y + ROOM_BELOW,
                size.w,
                size.h,
            );
            put_in_front(&self.window, SIGN_LEVEL, at);
            match self.place_of_the_stop(&at) {
                Some(spot) => {
                    self.stop_came.get_or_insert_with(Instant::now);
                    put_in_front(&self.stop, STOP_LEVEL, spot);
                }
                None => self.stop_goes_away(),
            }
        }
    }

    unsafe fn place_of_the_stop(&self, at: &Rect) -> Option<Rect> {
        let drawn = self.drawn.as_ref().filter(|d| d.look == Look::Locked)?;
        let (view, _) = drawn.after.first()?;
        let spot: Rect = unsafe { msg_send![&**view, frame] };
        let (x, y) = (at.origin.x + spot.origin.x, at.origin.y + spot.origin.y);
        Some(rect(x, y, spot.size.w, spot.size.h))
    }

    unsafe fn stop_goes_away(&mut self) {
        self.stop_came = None;
        unsafe { away(&self.stop) };
    }

    pub fn stop_came(&self, window: *const AnyObject) -> Option<Instant> {
        self.stop_came
            .filter(|_| Retained::as_ptr(&self.stop) == window)
    }

    pub unsafe fn away(&mut self) {
        self.drawn = None;
        unsafe {
            self.stop_goes_away();
            away(&self.window);
        }
    }
}

#[cfg(test)]
pub unsafe fn looks_for_a_picture() -> Vec<(Retained<AnyObject>, Rect)> {
    let words = Words {
        hold: "누른 채 말하세요".into(),
        let_go: "손을 떼면 시작".into(),
        working: "작업 중".into(),
        stop: "멈추기".into(),
        unheard: "못 알아들었어요. 다시 누른 채 말해 주세요".into(),
        stopped: "멈췄어요".into(),
    };
    let long = "내일 오전에 서울에서 부산 가는 기차 가운데 열 시쯤 떠나는 것을 찾아서 시간하고 값을 알려 주고 돌아오는 표는 저녁 일곱 시 뒤로 두 가지만 골라 줘";
    let longer = format!("{long} 그리고 {long} 마지막으로 이 말이 꼭 보여야 해요");
    let shown = [
        (Look::Hold, words.hold.clone()),
        (Look::Talking, "내일 서울 날씨 찾아 줘".into()),
        (Look::Talking, "적금 통장에서 20000 원 보내 줘".into()),
        (Look::Talking, longer),
        (
            Look::Working,
            "엄마한테 이백만 원 보내고 오후 3:30 표 12장 사 줘".into(),
        ),
        (Look::Working, long.into()),
        (Look::Locked, "내 메일에 로그인해 줘".into()),
        (Look::Note, words.unheard.clone()),
    ];
    let mut low = 20.0;
    let place = |(look, text): (Look, String)| unsafe {
        let mut band = Band::new();
        let size = band.draw(look, &text, &words, WIDEST);
        let at = rect((1100.0 - size.w) / 2.0, low, size.w, size.h);
        low += size.h + 20.0;
        let stop = band.place_of_the_stop(&at).map(|spot| (band.stop, spot));
        [Some((band.window, at)), stop].into_iter().flatten()
    };
    shown.into_iter().rev().flat_map(place).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_stand_out_in_what_was_heard() {
        let found = |text: &'static str| -> Vec<&str> {
            numbers_in(text).into_iter().map(|n| &text[n]).collect()
        };
        assert_eq!(found("20000원 보내 줘"), ["20000"]);
        assert_eq!(found("₩1,200,000 말고 $3.50"), ["₩1,200,000", "$3.50"]);
        assert_eq!(found("오후 3:30에 12장, 2만 원"), ["3:30", "12", "2만"]);
        assert_eq!(found("이백만 원하고 삼천원"), ["이백만", "삼천원"]);
        assert_eq!(found("send 5 of them, 20% off"), ["5", "20%"]);
        assert_eq!(found("표 두 장하고 물 열여덟 병"), ["두", "열여덟"]);
        assert_eq!(found("저녁 일곱 시에 다섯명"), ["일곱", "다섯명"]);
        for plain in [
            "천천히 내려 줘",
            "이 사진 지워 줘",
            "일이 많아",
            "네 메일 열어 줘",
            "한글로 세기 시작해",
            "",
        ] {
            assert!(found(plain).is_empty(), "{plain}");
        }
    }

    #[test]
    fn long_words_keep_their_end_in_sight() {
        let fits = |t: &str| t.chars().count() <= 12;
        assert_eq!(the_end_that_fits("short", fits), "short");
        let told = the_end_that_fits("one two three four five six", fits);
        assert_eq!(told, "…five six");
        let without_spaces = "가".repeat(40);
        let told = the_end_that_fits(&without_spaces, fits);
        assert_eq!(told, format!("…{}", "가".repeat(11)));
    }
}
