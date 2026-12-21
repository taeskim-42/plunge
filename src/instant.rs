use crate::plan::Cmd;

const SUFFIXES: [&str; 12] = [
    "해주세요",
    "주세요",
    "해줘요",
    "해줘",
    "가줘",
    "가기",
    "하기",
    "해",
    "줘",
    "가",
    "요",
    "please",
];

struct Entry {
    words: &'static [&'static str],
    buttons: &'static [&'static str],
    chord: &'static str,
}

const TABLE: [Entry; 10] = [
    Entry {
        words: &[
            "back",
            "goback",
            "뒤로",
            "이전페이지",
            "이전페이지로",
            "뒤로가",
        ],
        buttons: &["Back", "뒤로", "戻る", "Zurück", "Retour", "Atrás"],
        chord: "cmd+[",
    },
    Entry {
        words: &[
            "forward",
            "goforward",
            "앞으로",
            "다음페이지",
            "다음페이지로",
        ],
        buttons: &[
            "Forward",
            "앞으로",
            "進む",
            "Vorwärts",
            "Avancer",
            "Adelante",
        ],
        chord: "cmd+]",
    },
    Entry {
        words: &["reload", "refresh", "새로고침"],
        buttons: &[
            "Reload",
            "Refresh",
            "Reload this page",
            "새로고침",
            "再読み込み",
            "Neu laden",
            "Actualiser",
            "Volver a cargar",
        ],
        chord: "cmd+r",
    },
    Entry {
        words: &[
            "scrolldown",
            "pagedown",
            "아래로",
            "스크롤내려",
            "내려",
            "아래로스크롤",
        ],
        buttons: &[],
        chord: "pagedown",
    },
    Entry {
        words: &[
            "scrollup",
            "pageup",
            "위로",
            "스크롤올려",
            "올려",
            "위로스크롤",
        ],
        buttons: &[],
        chord: "pageup",
    },
    Entry {
        words: &[
            "top",
            "scrolltotop",
            "gototop",
            "맨위로",
            "맨위",
            "처음으로",
        ],
        buttons: &[],
        chord: "home",
    },
    Entry {
        words: &[
            "bottom",
            "scrolltobottom",
            "gotobottom",
            "맨아래로",
            "맨아래",
            "끝으로",
        ],
        buttons: &[],
        chord: "end",
    },
    Entry {
        words: &["undo", "실행취소", "되돌리기", "되돌려"],
        buttons: &["Undo", "실행 취소"],
        chord: "cmd+z",
    },
    Entry {
        words: &["newtab", "opennewtab", "새탭", "새탭열기", "새탭열어"],
        buttons: &["New Tab", "새 탭"],
        chord: "cmd+t",
    },
    Entry {
        words: &["find", "찾기창", "찾기열기"],
        buttons: &[],
        chord: "cmd+f",
    },
];

fn normalize(task: &str) -> String {
    let mut t: String = task
        .to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric())
        .collect();
    while let Some(s) = SUFFIXES
        .iter()
        .find(|s| t.len() > s.len() && t.ends_with(*s))
    {
        t.truncate(t.len() - s.len());
    }
    t
}

pub fn plan(task: &str) -> Option<Vec<Cmd>> {
    let t = normalize(task);
    TABLE
        .iter()
        .find(|e| e.words.contains(&t.as_str()))
        .map(|e| {
            vec![
                Cmd::ButtonOrKey(
                    e.buttons.iter().map(|b| b.to_string()).collect(),
                    e.chord.to_string(),
                ),
                Cmd::Done(None),
            ]
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chord(task: &str) -> Option<String> {
        plan(task).and_then(|cmds| match cmds.first() {
            Some(Cmd::ButtonOrKey(_, c)) => Some(c.clone()),
            _ => None,
        })
    }

    #[test]
    fn matches_short_commands_only() {
        assert_eq!(chord("뒤로 가줘").as_deref(), Some("cmd+["));
        assert_eq!(chord("Go back.").as_deref(), Some("cmd+["));
        assert_eq!(chord("새로고침 해줘").as_deref(), Some("cmd+r"));
        assert_eq!(chord("스크롤 내려").as_deref(), Some("pagedown"));
        assert_eq!(chord("맨 위로 가줘").as_deref(), Some("home"));
        assert_eq!(chord("새 탭 열어").as_deref(), Some("cmd+t"));
        assert_eq!(chord("뒤로 가서 두 번째 결과 열어줘"), None);
        assert_eq!(chord("Search for back pain"), None);
    }
}
