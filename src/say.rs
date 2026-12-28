use crate::sys;
use std::sync::OnceLock;

pub struct Marks {
    pub working: &'static str,
    pub only_here: &'static str,
    pub may_go_on: &'static str,
    pub left_to: &'static str,
    pub opens_a_window: &'static str,
    pub stop: &'static str,
}

const fn marks(
    working: &'static str,
    only_here: &'static str,
    may_go_on: &'static str,
    left_to: &'static str,
    opens_a_window: &'static str,
    stop: &'static str,
) -> Marks {
    Marks {
        working,
        only_here,
        may_go_on,
        left_to,
        opens_a_window,
        stop,
    }
}

const ENGLISH: Marks = marks(
    "working",
    "plunge works only in this tab",
    "plunge may go on in this tab",
    "left to plunge",
    "opening a window in a moment",
    "Stop",
);

const MARKS: [(&str, Marks); 9] = [
    (
        "ko",
        marks(
            "작업 중",
            "plunge가 이 탭에서만 일하는 중",
            "plunge에게 이 탭을 맡겨 두었어요",
            "plunge에게 맡겨 둔 앱",
            "창 하나 열게요",
            "멈추기",
        ),
    ),
    (
        "ja",
        marks(
            "作業中",
            "plunge はこのタブだけで作業中",
            "plunge にこのタブを任せています",
            "plunge に任せたアプリ",
            "ウィンドウを 1 つ開きます",
            "停止",
        ),
    ),
    (
        "zh-Hant",
        marks(
            "工作中",
            "plunge 只在這個分頁裡工作",
            "plunge 可以在這個分頁裡繼續",
            "交給 plunge 的 App",
            "要打開一個視窗",
            "停止",
        ),
    ),
    (
        "zh",
        marks(
            "工作中",
            "plunge 只在这个标签页里工作",
            "plunge 可以在这个标签页里继续",
            "交给 plunge 的 App",
            "要打开一个窗口",
            "停止",
        ),
    ),
    (
        "es",
        marks(
            "trabajando",
            "plunge trabaja solo en esta pestaña",
            "plunge puede seguir en esta pestaña",
            "en manos de plunge",
            "va a abrir una ventana",
            "Detener",
        ),
    ),
    (
        "pt",
        marks(
            "trabalhando",
            "plunge trabalha só nesta aba",
            "plunge pode continuar nesta aba",
            "nas mãos do plunge",
            "vai abrir uma janela",
            "Parar",
        ),
    ),
    (
        "de",
        marks(
            "arbeitet",
            "plunge arbeitet nur in diesem Tab",
            "plunge darf in diesem Tab weitermachen",
            "plunge überlassen",
            "öffnet gleich ein Fenster",
            "Stopp",
        ),
    ),
    (
        "fr",
        marks(
            "au travail",
            "plunge ne travaille que dans cet onglet",
            "plunge peut continuer dans cet onglet",
            "confié à plunge",
            "va ouvrir une fenêtre",
            "Arrêter",
        ),
    ),
    (
        "ru",
        marks(
            "работает",
            "plunge работает только в этой вкладке",
            "plunge может продолжать в этой вкладке",
            "доверено plunge",
            "сейчас откроет окно",
            "Стоп",
        ),
    ),
];

fn marks_in(first: &str) -> &'static Marks {
    let is_it = |l: &str| {
        first
            .strip_prefix(l)
            .is_some_and(|r| r.is_empty() || r.starts_with('-'))
    };
    let known = MARKS.iter().find(|(l, _)| is_it(l));
    known.map_or(&ENGLISH, |(_, m)| m)
}

fn language() -> &'static str {
    static FIRST: OnceLock<String> = OnceLock::new();
    FIRST.get_or_init(|| {
        let mut all = sys::preferred_languages().into_iter();
        all.next().unwrap_or_default()
    })
}

pub fn on_the_marks() -> &'static Marks {
    marks_in(language())
}

pub type Language = usize;

#[cfg(test)]
pub const HOW_MANY: Language = COLUMNS.len() + 1;

const ENGLISH_COLUMN: Language = 0;
const COLUMNS: [(&str, Language); 9] = [
    ("ko", 1),
    ("ja", 2),
    ("zh-Hant", 4),
    ("zh", 3),
    ("es", 5),
    ("pt", 6),
    ("de", 7),
    ("fr", 8),
    ("ru", 9),
];

struct Row {
    used_for: &'static str,
    said: Vec<&'static str>,
}

fn table() -> &'static [Row] {
    static TABLE: OnceLock<Vec<Row>> = OnceLock::new();
    TABLE.get_or_init(|| {
        let lines = include_str!("say.tsv").lines();
        let rows = lines.filter(|l| !l.starts_with('#'));
        rows.filter_map(|l| l.split_once('\t'))
            .map(|(used_for, said)| Row {
                used_for,
                said: said.split('\t').collect(),
            })
            .collect()
    })
}

fn column_of(first: &str) -> Language {
    let is_it = |l: &str| {
        let rest = first.strip_prefix(l);
        rest.is_some_and(|r| r.is_empty() || r.starts_with('-'))
    };
    let known = COLUMNS.iter().find(|(l, _)| is_it(l));
    known.map_or(ENGLISH_COLUMN, |(_, column)| *column)
}

pub fn here() -> Language {
    column_of(language())
}

fn put(template: &str, parts: &[&str]) -> String {
    let mut out = String::new();
    let mut rest = template;
    while let Some(at) = rest.find('{') {
        let number = rest[at + 1..].chars().next().and_then(|c| c.to_digit(10));
        let part = number.and_then(|n| parts.get((n as usize).checked_sub(1)?));
        out += &rest[..at];
        out += part.copied().unwrap_or_default();
        rest = &rest[(at + "{1}".len()).min(rest.len())..];
    }
    out + rest
}

fn said(there: Language, what: &str, parts: &[&str]) -> String {
    let row = table().iter().find(|r| r.used_for == what);
    let template = row.and_then(|r| r.said.get(there).copied());
    template.map_or_else(|| parts.join(" "), |t| put(t, parts))
}

fn only_said(there: Language, what: &str) -> &'static str {
    let row = table().iter().find(|r| r.used_for == what);
    row.and_then(|r| r.said.get(there).copied())
        .unwrap_or_default()
}

pub enum Place {
    Tab(String),
    NewTab(String),
    App(String),
}

pub struct Buttons {
    pub deny: &'static str,
    pub once: &'static str,
    pub go_on: &'static str,
}

pub fn buttons(place: &Place) -> Buttons {
    buttons_in(here(), place)
}

fn buttons_in(there: Language, place: &Place) -> Buttons {
    Buttons {
        deny: only_said(there, "deny"),
        once: only_said(there, "once"),
        go_on: match place {
            Place::App(_) => only_said(there, "in the app"),
            _ => only_said(there, "in the tab"),
        },
    }
}

#[cfg(test)]
pub fn names_of_the_buttons() -> Vec<(&'static str, [&'static str; 3])> {
    let all = [("en", ENGLISH_COLUMN)].into_iter().chain(COLUMNS);
    all.map(|(language, there)| {
        let names = ["once", "in the tab", "in the app"];
        (language, names.map(|what| only_said(there, what)))
    })
    .collect()
}

pub struct ToAskNobody {
    pub title: String,
    pub text: String,
    pub means: String,
    pub buttons: Buttons,
}

fn buttons_to_ask_nobody(there: Language) -> Buttons {
    Buttons {
        once: only_said(there, "nobody session"),
        go_on: only_said(there, "nobody always"),
        ..buttons_in(there, &Place::App(String::new()))
    }
}

pub fn to_ask_nobody(asker: &str, step: &str) -> ToAskNobody {
    let there = here();
    let buttons = buttons_to_ask_nobody(there);
    ToAskNobody {
        title: said(there, "nobody title", &[asker]),
        text: format!("{step}\n{}", said(there, "nobody text", &[asker])),
        means: said(there, "nobody means", &[buttons.go_on, asker]),
        buttons,
    }
}

#[cfg(test)]
pub fn buttons_of_every_language() -> Vec<Buttons> {
    let places = || [Place::App(String::new()), Place::Tab(String::new())];
    let all = (0..=COLUMNS.len()).flat_map(|l| places().map(|p| buttons_in(l, &p)));
    let nobody = (0..=COLUMNS.len()).map(buttons_to_ask_nobody);
    all.chain(nobody).collect()
}

pub fn of_a_secret(what: &str, parts: &[&str]) -> String {
    of_a_secret_in(here(), what, parts)
}

pub fn of_a_secret_in(there: Language, what: &str, parts: &[&str]) -> String {
    said(there, &format!("secret {what}"), parts)
}

pub fn of_a_talk(what: &str) -> &'static str {
    only_said(here(), &format!("talk {what}"))
}

pub fn title(app: &str) -> String {
    said(here(), "title", &[app])
}

pub fn wants(asker: &str, why: &[String]) -> String {
    wants_in(here(), asker, why)
}

fn wants_in(there: Language, asker: &str, why: &[String]) -> String {
    let all = why.iter().map(|w| why_in(there, w));
    let why = all.reduce(|a, b| said(there, "and", &[&a, &b]));
    let why = why.unwrap_or_default();
    match there == ENGLISH_COLUMN && asker == "plunge" {
        true => format!("plunge wants to {why}."),
        false => said(there, "wants", &[asker, &why]),
    }
}

pub fn line(name: &str, what: &str) -> String {
    match table().iter().any(|r| r.used_for == name) {
        true => said(here(), name, &[what]),
        false => format!("{name}: {what}"),
    }
}

pub fn now_holds(field: &str, text: &str) -> String {
    said(here(), "holds", &[field, text])
}

pub fn hidden_since_it_changed() -> &'static str {
    only_said(here(), "changed field")
}

pub fn fields_not_shown(how_many: usize) -> String {
    said(here(), "more fields", &[&how_many.to_string()])
}

pub fn without_quotes(name: &str) -> String {
    const QUOTES: [char; 12] = [
        '“', '”', '„', '‟', '«', '»', '「', '」', '『', '』', '｢', '｣',
    ];
    name.replace(QUOTES, "\"")
}

pub fn beside_the_question(line: &str) -> String {
    beside_in(here(), line)
}

fn beside_in(there: Language, line: &str) -> String {
    let theirs = table()
        .iter()
        .filter(|r| r.used_for == "beside")
        .find_map(|r| {
            let english = r.said[ENGLISH_COLUMN];
            let rest = match english.strip_suffix("{1}") {
                Some(before) => line.strip_prefix(before)?,
                None => (line == english).then_some("")?,
            };
            Some(put(r.said.get(there)?, &[rest]))
        });
    theirs.unwrap_or_else(|| line.to_string())
}

pub fn calls_itself(name: &str, program: Option<&str>) -> String {
    let there = here();
    let program = program.unwrap_or(only_said(there, "unknown program"));
    said(there, "calls itself", &[name, program])
}

pub fn signed(by: Option<&str>) -> String {
    signed_in(here(), by)
}

pub fn signed_in(there: Language, by: Option<&str>) -> String {
    match by {
        Some(name) => said(there, "signed", &[name]),
        None => only_said(there, "unsigned").into(),
    }
}

pub fn going_on(place: &Place, asker: &str, app: &str) -> String {
    going_on_in(here(), place, asker, app)
}

fn going_on_in(there: Language, place: &Place, asker: &str, app: &str) -> String {
    let go_on = buttons_in(there, place).go_on;
    let (where_to, means) = match place {
        Place::Tab(site) => (said(there, "where tab", &[site]), "means in a tab"),
        Place::NewTab(site) => (said(there, "where new tab", &[site]), "means in a tab"),
        Place::App(site) if site.is_empty() => {
            (said(there, "where app", &[app]), "means in an app")
        }
        Place::App(site) => (
            said(there, "where app site", &[site, app]),
            "means in an app",
        ),
    };
    said(there, means, &[go_on, &where_to, asker])
}

fn quoted(text: &str) -> Option<(String, &str)> {
    let mut all = serde_json::Deserializer::from_str(text).into_iter::<String>();
    let name = all.next()?.ok()?;
    let end = all.byte_offset();
    Some((without_quotes(&name), &text[end..]))
}

fn fits(form: &str, text: &str) -> Option<Vec<String>> {
    let Some(at) = form.find('{') else {
        return (form == text).then(Vec::new);
    };
    let kind = form[at + 1..].chars().next()?;
    let (before, after) = (&form[..at], &form[at + "{q}".len()..]);
    let text = text.strip_prefix(before)?;
    let with = |part: String, rest: &str| {
        let more = fits(after, rest)?;
        Some([vec![part], more].concat())
    };
    if kind == 'q' {
        let (name, rest) = quoted(text)?;
        return with(name, rest);
    }
    let ends = text.char_indices().map(|(i, c)| i + c.len_utf8());
    let is_one_word = |part: &str| !part.contains([' ', '"']);
    ends.filter(|end| kind != 'k' || is_one_word(&text[..*end]))
        .find_map(|end| with(text[..end].to_string(), &text[end..]))
}

fn name_pressed(there: Language, why: &str) -> Option<String> {
    let (name, about) = quoted(why.strip_prefix("press ")?)?;
    let about = about.strip_prefix(" (")?;
    let about = about.strip_suffix(" makes it a risky step)")?;
    let (_, word) = about
        .split_once("; ")
        .filter(|(role, _)| !role.contains(' '))?;
    let word = quoted(word).filter(|(_, rest)| rest.is_empty())?.0;
    let says_it = crate::cf::fold(&name).contains(&crate::cf::fold(&word));
    Some(match says_it {
        true => said(there, "pressed", &[&name]),
        false => said(there, "pressed for a word", &[&name, &word]),
    })
}

fn why_in(there: Language, why: &str) -> String {
    if there == ENGLISH_COLUMN {
        return why.to_string();
    }
    let form = || {
        let whys = table().iter().filter(|r| r.used_for == "why");
        whys.filter_map(|r| Some((fits(r.said[ENGLISH_COLUMN], why)?, r.said.get(there)?)))
            .map(|(parts, template)| {
                let parts: Vec<&str> = parts.iter().map(String::as_str).collect();
                put(template, &parts)
            })
            .next()
    };
    name_pressed(there, why)
        .or_else(form)
        .unwrap_or_else(|| why.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_marks_follow_the_first_language_of_the_mac() {
        assert_eq!(marks_in("ko-KR").stop, "멈추기");
        assert_eq!(marks_in("zh-Hant-TW").working, "工作中");
        assert_ne!(
            marks_in("zh-Hant-TW").only_here,
            marks_in("zh-Hans-CN").only_here
        );
        assert_eq!(marks_in("pt-BR").stop, "Parar");
        for unknown in ["it-IT", "", "kok-IN"] {
            assert_eq!(marks_in(unknown).stop, "Stop", "{unknown}");
        }
    }

    const KOREAN: Language = 1;

    #[test]
    fn what_the_person_reads_keeps_every_name_in_it() {
        let korean_of = |why: &str| why_in(KOREAN, why);
        let send = "press \"보내기\" (button; \"보내\" makes it a risky step)";
        assert_eq!(korean_of(send), "「보내기」 누르기");
        let open = "open example.com, another site than the one on screen";
        assert_eq!(korean_of(open), "example.com 열기(지금 화면과 다른 사이트)");
        let front = "bring Google Chrome to the front, over what you see now";
        assert!(korean_of(front).starts_with("Google Chrome"));
        let quoted =
            "press \"\\\"report.pdf\\\" (2MB) 삭제\" (button; \"삭제\" makes it a risky step)";
        assert_eq!(korean_of(quoted), "「\"report.pdf\" (2MB) 삭제」 누르기");
        assert_eq!(
            korean_of("press \"계속\" (button; \"delete\" makes it a risky step)"),
            "「계속」 누르기(“delete”가 들어 있어서 물어요)"
        );
        assert_eq!(korean_of("close the tab \"Mail\""), "탭 「Mail」 닫기");
        assert_eq!(
            korean_of("press a button that has no name"),
            "이름 없는 단추 누르기"
        );
        let field = "press Return in \"메시지\" (textarea), which may send or submit it";
        assert_eq!(
            korean_of(field),
            "「메시지」 칸에서 Return 누르기(보내지거나 제출될 수 있어요)"
        );
        for kept in [
            "press a button that has no name and press a link that has no name",
            "press \"Delete\" (button; \"Delete\" makes it a risky step) and press \"x\", the default button of a dialog",
            "press \"a\" now",
        ] {
            assert_eq!(korean_of(kept), kept);
        }
        let two = [send.to_string(), open.to_string()];
        let said = wants_in(KOREAN, "Claude", &two);
        assert!(
            said.contains("보내기") && said.contains("example.com"),
            "{said}"
        );
        assert_eq!(
            wants_in(ENGLISH_COLUMN, "Claude", &["press \"a\"".into()]),
            "Claude wants plunge to press \"a\"."
        );
        let both = ["press cmd+w".to_string(), "press \"b\"".to_string()];
        assert_eq!(
            wants_in(ENGLISH_COLUMN, "plunge", &both),
            "plunge wants to press cmd+w and press \"b\"."
        );
    }

    fn texts_in(source: &str) -> Vec<String> {
        let mut texts = Vec::new();
        let mut open: Option<String> = None;
        let mut letters = source.chars();
        while let Some(c) = letters.next() {
            match (c, &mut open) {
                ('"', Some(_)) => texts.extend(open.take()),
                ('"', None) => open = Some(String::new()),
                ('\\', Some(text)) => text.extend(letters.next()),
                (c, Some(text)) => text.push(c),
                ('\'', None) => {
                    let rest = letters.as_str();
                    let quote = ["\"'", "\\\"'"].iter().find(|q| rest.starts_with(**q));
                    letters = rest[quote.map_or(0, |q| q.len())..].chars();
                }
                _ => {}
            }
        }
        texts
    }

    fn filled_in(form: &str) -> String {
        let (mut out, mut rest) = (String::new(), form);
        while let Some((before, after)) = rest.split_once('{') {
            let (name, after) = after.split_once('}').unwrap();
            let word = match name {
                "TERMINAL" | "kind" => "an app that can run commands",
                "what" => "one line of a row that holds 3 lines",
                "x" | "y" => "7",
                "chord" => "cmd+w",
                "scheme" => "ftp",
                n if n.ends_with(":?") => "\"Büro 7\"",
                _ => "Mail",
            };
            out += before;
            out += word;
            rest = after;
        }
        out + rest
    }

    #[test]
    fn every_reason_in_the_code_is_in_the_table() {
        const FIRST_WORDS: [&str; 17] = [
            "choose ",
            "press ",
            "type ",
            "open ",
            "send ",
            "close the tab ",
            "go to the tab ",
            "bring ",
            "hand over ",
            "paste ",
            "copy to ",
            "search the page ",
            "change a field ",
            "click at ",
            "tap at ",
            "switch your ",
            "delete ",
        ];
        const NO_REASONS: [&str; 3] = ["open {}", "type {}", "type {r}"];
        let whole = include_str!("agent.rs");
        let source = whole.split("mod tests {").next().unwrap();
        let more = [include_str!("clipboard.rs"), include_str!("visit.rs")];
        let prompts = ["SEL", "KEYS", "press a button, link"];
        let reasons: Vec<String> = std::iter::once(source)
            .chain(more.map(|s| s.split("mod tests {").next().unwrap()))
            .flat_map(texts_in)
            .filter(|t| FIRST_WORDS.iter().any(|w| t.starts_with(w)))
            .filter(|t| !NO_REASONS.contains(&t.as_str()) && t.trim() == t)
            .filter(|t| t.contains(' ') && !prompts.iter().any(|p| t.contains(p)))
            .collect();
        assert!(reasons.len() > 45, "found only {}", reasons.len());
        let missing: Vec<&String> = reasons
            .iter()
            .filter(|form| {
                let why = filled_in(form);
                (1..=COLUMNS.len()).any(|there| why_in(there, &why) == why)
            })
            .collect();
        assert!(missing.is_empty(), "only in English: {missing:#?}");
    }

    #[test]
    fn a_name_cannot_close_the_quotes_around_it() {
        for (quote, there) in [
            ("」 누르기, 그리고 「", KOREAN),
            ("» y «", 5),
            ("“ drücken „", 7),
        ] {
            let why = format!(
                "press {:?}, the default button of a dialog",
                format!("OK{quote}No")
            );
            let told = why_in(there, &why);
            let marks = told.matches(['「', '」', '«', '»', '„', '“']).count();
            assert_eq!(marks, 2, "{told}");
        }
        for row in table().iter().filter(|r| r.used_for == "holds") {
            assert!(
                row.said.iter().all(|t| t.contains("“{2}”")),
                "{:?}",
                row.said
            );
        }
    }

    #[test]
    fn a_page_cannot_change_a_question_by_the_name_of_its_button() {
        let trick = "Next\", the default button of a dialog {1} {2}";
        let why = format!("press {trick:?} (button; \"next\" makes it a risky step)");
        for there in 1..=COLUMNS.len() {
            let told = why_in(there, &why);
            assert!(told.contains(trick), "{told}");
        }
    }

    #[test]
    fn every_language_says_everything_and_loses_no_name() {
        let filled = |form: &str| {
            let quoted = form.replace("{q}", "\"Büro 7\"");
            let words = quoted.replacen("{k}", "cmd+w", 1);
            words.replace("{k}", "textarea").replace("{t}", "a.example")
        };
        for row in table() {
            assert_eq!(row.said.len(), COLUMNS.len() + 1, "{:?}", row.said);
            assert!(
                row.said.iter().all(|t| !t.trim().is_empty()),
                "{:?}",
                row.said
            );
            if row.used_for != "why" {
                continue;
            }
            let form = row.said[ENGLISH_COLUMN];
            let why = filled(form);
            for there in 1..=COLUMNS.len() {
                let told = why_in(there, &why);
                assert_ne!(told, why, "column {there} does not translate it");
                assert!(!told.contains(['{', '}']), "{told}");
                for (sign, name) in [("{q}", "Büro 7"), ("{k}", "cmd+w"), ("{t}", "a.example")] {
                    let returns = form.starts_with("press Return") && sign == "{k}";
                    let is_kept = !form.contains(sign) || returns || told.contains(name);
                    assert!(is_kept, "column {there} lost {name}: {told}");
                }
            }
        }
        assert_eq!(column_of("zh-Hant-TW"), 4);
        assert_eq!(column_of("zh-Hans-CN"), 3);
        assert_eq!(column_of("de-AT"), 7);
        assert_eq!(column_of("it-IT"), ENGLISH_COLUMN);
    }

    #[test]
    fn a_line_beside_the_question_keeps_all_that_it_shows() {
        let text = "Text: “Text: two\nFile: three {1}”";
        assert_eq!(
            beside_in(KOREAN, text),
            "쓸 글: “Text: two\nFile: three {1}”"
        );
        assert_eq!(beside_in(ENGLISH_COLUMN, text), text);
        assert_eq!(beside_in(KOREAN, "Something new"), "Something new");
    }

    #[test]
    fn going_on_says_what_is_no_longer_asked_and_how_it_ends() {
        for place in [
            Place::Tab("example.com".into()),
            Place::NewTab("example.com".into()),
            Place::App(String::new()),
            Place::App("example.com".into()),
        ] {
            let english = going_on_in(ENGLISH_COLUMN, &place, "Claude", "Mail");
            for word in [
                "send",
                "delete",
                "pay",
                "file",
                "Stop",
                "30 minutes",
                "still ask",
                "without asking you",
            ] {
                assert!(english.contains(word), "{word}: {english}");
            }
            let korean = going_on_in(KOREAN, &place, "Claude", "Mail");
            for word in [
                "보내기",
                "지우기",
                "결제",
                "파일",
                "멈추기",
                "30분",
                "따로 물어요",
            ] {
                assert!(korean.contains(word), "{word}: {korean}");
            }
            let in_an_app = matches!(place, Place::App(_));
            assert_eq!(english.contains("handing over a file"), in_an_app);
            assert_eq!(korean.contains("파일 넘기기, 비밀번호"), in_an_app);
            assert_eq!(korean.contains("파일 넘기기까지"), !in_an_app);
            for (language, there) in COLUMNS {
                let told = going_on_in(there, &place, "Claude", "Mail");
                let shown = [
                    marks_in(language).stop,
                    buttons_in(there, &place).go_on,
                    "30",
                ];
                for word in shown {
                    assert!(told.contains(word), "{language}, {word}: {told}");
                }
                let named = match &place {
                    Place::App(site) if site.is_empty() => "Mail",
                    _ => "example.com",
                };
                assert!(told.contains(named), "{language}: {told}");
            }
        }
    }
}
