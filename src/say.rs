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

fn in_korean() -> bool {
    matches!(language().split('-').next(), Some("ko"))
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
    buttons_in(in_korean(), place)
}

fn buttons_in(korean: bool, place: &Place) -> Buttons {
    let (deny, once) = match korean {
        true => ("거부", "이번만"),
        false => ("Deny", "Only now"),
    };
    let go_on = match (place, korean) {
        (Place::App(_), true) => "이 앱에서 계속",
        (Place::App(_), false) => "Go on in this app",
        (_, true) => "이 탭에서 계속",
        (_, false) => "Go on in this tab",
    };
    Buttons { deny, once, go_on }
}

pub fn title(app: &str) -> String {
    match in_korean() {
        true => format!("{app}에서 이것을 해도 될까요?"),
        false => format!("Allow this in {app}?"),
    }
}

pub fn wants(asker: &str, why: &[String]) -> String {
    wants_in(in_korean(), asker, why)
}

fn wants_in(korean: bool, asker: &str, why: &[String]) -> String {
    if korean {
        let all: Vec<String> = why.iter().map(|w| korean_of(w)).collect();
        return format!("{asker}가 하려는 일: {}", all.join(", 그리고 "));
    }
    let why = why.join(" and ");
    match asker == "plunge" {
        true => format!("plunge wants to {why}."),
        false => format!("{asker} wants plunge to {why}."),
    }
}

pub fn line(name: &str, what: &str) -> String {
    let name = match (in_korean(), name) {
        (true, "Site") => "사이트",
        (true, "Task") => "맡긴 일",
        (true, "App") => "앱",
        (true, "Window") => "창에 적힌 말",
        _ => name,
    };
    format!("{name}: {what}")
}

const BESIDE_THE_QUESTION: [(&str, &str); 8] = [
    ("Address: ", "주소: "),
    ("Text: ", "쓸 글: "),
    ("File: ", "파일: "),
    (
        "The page above asked for it, or a frame inside that page.",
        "위의 페이지나 그 안의 프레임이 달라고 한 것이에요.",
    ),
    (
        "Already in that field (more of it below): ",
        "그 칸에 이미 있는 글(아래에 더 있어요): ",
    ),
    ("Already in that field: ", "그 칸에 이미 있는 글: "),
    (
        "Already in that field, at more length: ",
        "그 칸에 이미 있는 글, 더 길게: ",
    ),
    (
        "plunge cannot see what was typed there before.",
        "그 칸에 전에 무엇을 썼는지는 plunge가 볼 수 없어요.",
    ),
];

pub fn beside_the_question(line: &str) -> String {
    beside_in(in_korean(), line)
}

fn beside_in(korean: bool, line: &str) -> String {
    let theirs = BESIDE_THE_QUESTION
        .iter()
        .find_map(|(en, ko)| line.strip_prefix(en).map(|rest| format!("{ko}{rest}")));
    theirs
        .filter(|_| korean)
        .unwrap_or_else(|| line.to_string())
}

pub fn calls_itself(name: &str, program: Option<&str>) -> String {
    let unknown = match in_korean() {
        true => "알 수 없는 프로그램",
        false => "a program plunge does not know",
    };
    let program = program.unwrap_or(unknown);
    match in_korean() {
        true => format!("자기를 {name}라고 하는 프로그램({program})"),
        false => format!("a program that calls itself {name} ({program})"),
    }
}

pub fn signed(by: Option<&str>) -> String {
    match (in_korean(), by) {
        (true, Some(name)) => format!("서명: {name}"),
        (true, None) => "서명을 확인하지 못했어요".into(),
        (false, Some(name)) => format!("signed by {name}"),
        (false, None) => "signature not verified".into(),
    }
}

pub fn going_on(place: &Place, asker: &str, app: &str) -> String {
    going_on_in(in_korean(), place, asker, app)
}

fn going_on_in(korean: bool, place: &Place, asker: &str, app: &str) -> String {
    let go_on = buttons_in(korean, place).go_on;
    let in_an_app = matches!(place, Place::App(_));
    let place = match (korean, place) {
        (true, Place::Tab(site)) => format!("이 탭과 plunge가 여기서 연 탭·창의 {site}"),
        (true, Place::NewTab(site)) => {
            format!("plunge가 지금 여는 탭과 거기서 연 탭·창의 {site}")
        }
        (true, Place::App(site)) if site.is_empty() => app.to_string(),
        (true, Place::App(site)) => format!("{app}의 {site}"),
        (false, Place::Tab(site)) => {
            format!("on {site} in this tab and in tabs and windows plunge opens from it")
        }
        (false, Place::NewTab(site)) => {
            format!(
                "on {site} in the tab plunge opens now and in tabs and windows it opens from there"
            )
        }
        (false, Place::App(site)) if site.is_empty() => format!("in {app}"),
        (false, Place::App(site)) => format!("on {site} in {app}"),
    };
    let (does, still_asks) = match (in_an_app, korean) {
        (false, true) => ("보내기·지우기·결제·파일 넘기기까지", "비밀번호 넣기는"),
        (true, true) => ("보내기·지우기·결제까지", "파일 넘기기, 비밀번호 넣기는"),
        (false, false) => ("deletes, pays or hands over files", "typing in a password"),
        (true, false) => (
            "deletes or pays",
            "handing over a file or typing in a password",
        ),
    };
    match korean {
        true => format!(
            "「{go_on}」을 누르면 {place}에서는 {does} 다시 묻지 않아요. 「멈추기」를 누르거나 30분 동안 쓰지 않으면 끝나요(plunge가 일하는 중에는 Esc 두 번도 돼요). 다른 탭·앱·사이트와 {still_asks} 따로 물어요."
        ),
        false => format!(
            "{go_on}: {place}, plunge does what {asker} asks without asking you again, also when it sends, {does}. It ends when you press Stop (or Escape twice while plunge works), or after 30 minutes without use. Your other tabs, apps and sites and {still_asks} still ask."
        ),
    }
}

fn between<'a>(text: &'a str, before: &str, after: &str) -> Option<&'a str> {
    text.strip_prefix(before)?.strip_suffix(after)
}

fn name_pressed(why: &str) -> Option<String> {
    let rest = why.strip_prefix("press ")?;
    let (name, about) = rest.rsplit_once(" (")?;
    let about = about.strip_suffix(" makes it a risky step)")?;
    let (_, word) = about
        .split_once("; ")
        .filter(|(role, _)| !role.contains(' '))?;
    let plain = |quoted: &str| serde_json::from_str::<String>(quoted).ok();
    let (name, word) = (plain(name)?, plain(word)?);
    let says_it = crate::cf::fold(&name).contains(&crate::cf::fold(&word));
    Some(match says_it {
        true => format!("「{name}」 누르기"),
        false => format!("「{name}」 누르기(“{word}”가 들어 있어서 물어요)"),
    })
}

fn nameless(why: &str) -> Option<&str> {
    let role = between(why, "press a ", " that has no name")?;
    let known = [("button", "단추"), ("link", "링크"), ("image", "그림")];
    let korean = known.iter().find(|(en, _)| *en == role).map(|(_, ko)| *ko);
    korean.or((!role.contains(' ')).then_some(role))
}

fn korean_of(why: &str) -> String {
    let forms = [
        (
            "open ",
            ", another site than the one on screen",
            "",
            " 열기(지금 화면과 다른 사이트)",
        ),
        (
            "open ",
            ", a site the task did not name",
            "",
            " 열기(맡긴 일에 없던 사이트)",
        ),
        (
            "send what you entered to ",
            "",
            "입력한 내용을 ",
            "에 보내기",
        ),
        (
            "bring ",
            " to the front, over what you see now",
            "",
            "을(를) 지금 보시는 화면 위로 꺼내기",
        ),
        ("close the tab ", "", "탭 ", " 닫기"),
        (
            "go to the tab ",
            " in the window you are using",
            "쓰고 계신 창에서 탭 ",
            "(으)로 넘어가기",
        ),
    ];
    let whole = match why {
        "hand over a file (a web page can upload it)" => {
            Some("파일 넘기기(웹페이지가 올릴 수 있음)".to_string())
        }
        "hand over a file that may hold keys or passwords (a web page can upload it)" => Some(
            "열쇠나 비밀번호가 들었을 수 있는 파일 넘기기(웹페이지가 올릴 수 있음)".to_string(),
        ),
        "press cmd+v" => Some("cmd+v 누르기(복사해 둔 것 붙여넣기)".to_string()),
        crate::visit::OPENS_A_WINDOW_HERE => Some(
            "이 데스크톱에 Chrome 창 하나 열기(여기에는 창이 없고, 열 때 Chrome이 0.05초쯤 앞으로 나와요)"
                .to_string(),
        ),
        "paste a file that was copied (a web page can upload it)" => {
            Some("복사해 둔 파일 붙여넣기(웹페이지가 올릴 수 있음)".to_string())
        }
        "paste text that a password manager marked as secret" => {
            Some("비밀번호 관리자가 비밀로 표시한 글 붙여넣기".to_string())
        }
        _ => None,
    };
    let form = || {
        forms.iter().find_map(|(before, after, first, last)| {
            between(why, before, after).map(|x| format!("{first}{x}{last}"))
        })
    };
    whole
        .or_else(form)
        .or_else(|| nameless(why).map(|what| format!("이름 없는 {what} 누르기")))
        .or_else(|| name_pressed(why))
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

    #[test]
    fn what_the_person_reads_keeps_every_name_in_it() {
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
        assert_eq!(korean_of("close the tab \"Mail\""), "탭 \"Mail\" 닫기");
        assert_eq!(
            korean_of("press a button that has no name"),
            "이름 없는 단추 누르기"
        );
        for kept in [
            "press \"Pay\" (one line of a row that holds 3 lines; \"Pay\" makes it a risky step)",
            "press a button that has no name and press a link that has no name",
            "press \"OK\", the default button of a dialog",
            "press cmd+w outside a text field, where a single key can act as a shortcut",
            "click at 10,20 without knowing what is there",
            "press a button that has no name and press \"\" in the dialog where a page asks for a file",
            "press \"Delete\" (button; \"Delete\" makes it a risky step) and press \"x\", the default button of a dialog",
        ] {
            assert_eq!(korean_of(kept), kept);
        }
        let two = [send.to_string(), open.to_string()];
        let said = wants_in(true, "Claude", &two);
        assert!(
            said.contains("보내기") && said.contains("example.com"),
            "{said}"
        );
        assert_eq!(
            wants_in(false, "Claude", &["press \"a\"".into()]),
            "Claude wants plunge to press \"a\"."
        );
    }

    #[test]
    fn a_line_beside_the_question_keeps_all_that_it_shows() {
        let text = "Text: “Text: two\nFile: three”";
        assert_eq!(beside_in(true, text), "쓸 글: “Text: two\nFile: three”");
        assert_eq!(beside_in(false, text), text);
        assert_eq!(beside_in(true, "Something new"), "Something new");
    }

    #[test]
    fn going_on_says_what_is_no_longer_asked_and_how_it_ends() {
        for place in [
            Place::Tab("example.com".into()),
            Place::NewTab("example.com".into()),
            Place::App(String::new()),
            Place::App("example.com".into()),
        ] {
            let english = going_on_in(false, &place, "Claude", "Mail");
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
            let korean = going_on_in(true, &place, "Claude", "Mail");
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
        }
    }
}
