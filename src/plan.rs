use crate::ax::Sel;
use crate::{cf, guard, mcp};

#[derive(Clone, Debug, PartialEq)]
pub enum Cmd {
    Click(Sel),
    Type(Sel, String),
    Press(String),
    Wait(Sel),
    Expect(String),
    Look,
    Secret(Sel, String),
    Say(String),
    Done(Option<String>),
    ButtonOrKey(Vec<String>, String),
    Tap(i64, i64),
    Write(String),
    File(String),
    Pause(u64),
    Front,
    Menu(Vec<String>),
    Open,
    Visit(String),
    Close,
    Show(Sel),
}

pub const LONGEST_PAUSE_MS: u64 = 30_000;

impl Cmd {
    pub fn only_looks(&self) -> bool {
        matches!(
            self,
            Cmd::Wait(_) | Cmd::Expect(_) | Cmd::Look | Cmd::Say(_) | Cmd::Done(_) | Cmd::Pause(_)
        )
    }

    pub fn acts(&self) -> bool {
        matches!(
            self,
            Cmd::Click(_)
                | Cmd::Type(..)
                | Cmd::Press(_)
                | Cmd::Secret(..)
                | Cmd::Tap(..)
                | Cmd::Write(_)
                | Cmd::Menu(_)
                | Cmd::File(_)
        )
    }

    pub fn needs_the_front(&self) -> bool {
        matches!(
            self,
            Cmd::Press(_) | Cmd::Write(_) | Cmd::File(_) | Cmd::Tap(..)
        )
    }

    pub fn target(&self) -> Option<&Sel> {
        match self {
            Cmd::Click(s) | Cmd::Type(s, _) | Cmd::Wait(s) | Cmd::Secret(s, _) | Cmd::Show(s) => {
                Some(s)
            }
            _ => None,
        }
    }
}

fn millis(s: &str) -> Option<(u64, &str)> {
    let (word, left) = one_word(s)?;
    let (number, left) = match word.strip_suffix("ms") {
        Some(number) => (number, left),
        None => (word, left.trim_start().strip_prefix("ms").unwrap_or(left)),
    };
    let ms = number.parse::<u64>().ok()?;
    Some((ms.min(LONGEST_PAUSE_MS), left))
}

fn quoted(s: &str) -> Option<(String, &str)> {
    let s = s.trim_start();
    if !s.starts_with('"') {
        return None;
    }
    let mut escaped = false;
    let end = s[1..]
        .char_indices()
        .find_map(|(i, c)| match (escaped, c) {
            (true, _) => {
                escaped = false;
                None
            }
            (false, '\\') => {
                escaped = true;
                None
            }
            (false, '"') => Some(i + 1),
            _ => None,
        })?;
    let text = serde_json::from_str::<String>(&s[..=end]).ok()?;
    Some((text, &s[end + 1..]))
}

fn selector(s: &str) -> Option<(Sel, &str)> {
    let s = s.trim_start();
    if let Some((text, rest)) = quoted(s) {
        return Some((Sel::Label(cf::composed(text)), rest));
    }
    let end = s.find(char::is_whitespace).unwrap_or(s.len());
    let (word, rest) = s.split_at(end);
    if let Some(n) = word.strip_prefix("new:") {
        return Some((Sel::New(n.parse().ok().filter(|&n| n > 0)?), rest));
    }
    let sel = match word.chars().next()? {
        '#' => Sel::Index(word[1..].parse().ok()?),
        '@' if word.len() > 1 => Sel::Ident(word[1..].to_string()),
        _ => return None,
    };
    Some((sel, rest))
}

fn clean(line: &str) -> &str {
    let t = line.trim().trim_matches('`').trim();
    let t = t.strip_prefix("- ").unwrap_or(t);
    let digits = t.find(|c: char| !c.is_ascii_digit()).unwrap_or(0);
    match (digits > 0, t[digits..].strip_prefix(". ")) {
        (true, Some(rest)) => rest,
        _ => t,
    }
}

pub fn front_is_over_after<'a>(cmds: impl Iterator<Item = &'a Cmd>) -> Option<usize> {
    let cmds: Vec<&Cmd> = cmds.collect();
    let first = cmds.iter().position(|c| **c == Cmd::Front)?;
    let last = cmds.iter().rposition(|c| !c.only_looks())?;
    let is_for_a_step = cmds[first..].iter().any(|c| c.needs_the_front());
    (is_for_a_step && *cmds[last] != Cmd::Front).then_some(last)
}

fn one_word(s: &str) -> Option<(&str, &str)> {
    let s = s.trim_start();
    let end = s.find(char::is_whitespace).unwrap_or(s.len());
    (end > 0).then(|| s.split_at(end))
}

fn pixel(s: &str) -> Option<(i64, &str)> {
    let (word, rest) = one_word(s)?;
    Some((word.trim_matches(',').parse().ok()?, rest))
}

fn first_command(line: &str) -> Option<(Cmd, &str)> {
    let (verb, rest) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
    let rest = rest.trim();
    let on = |cmd: fn(Sel) -> Cmd| selector(rest).map(|(sel, left)| (cmd(sel), left));
    let with = |cmd: fn(String) -> Cmd| quoted(rest).map(|(text, left)| (cmd(text), left));
    let into = |cmd: fn(Sel, String) -> Cmd| {
        let (sel, tail) = selector(rest)?;
        quoted(tail).map(|(text, left)| (cmd(sel, text), left))
    };
    match verb.to_lowercase().as_str() {
        "click" => on(Cmd::Click),
        "type" => into(Cmd::Type),
        "press" | "key" => one_word(rest).map(|(keys, left)| (Cmd::Press(keys.into()), left)),
        "wait" => millis(rest)
            .map(|(ms, left)| (Cmd::Pause(ms), left))
            .or_else(|| on(Cmd::Wait)),
        "front" => Some((Cmd::Front, rest)),
        "menu" => {
            let (path, left) = quoted(rest)?;
            let steps: Vec<String> = path.split('>').map(|p| p.trim().to_string()).collect();
            let is_whole = steps.iter().all(|s| !s.is_empty());
            is_whole.then_some((Cmd::Menu(steps), left))
        }
        "open" => Some((Cmd::Open, rest)),
        "visit" => with(Cmd::Visit),
        "close" => Some((Cmd::Close, rest)),
        "scroll" => on(Cmd::Show),
        "expect" => with(|text| Cmd::Expect(cf::composed(text))),
        "look" => Some((Cmd::Look, rest)),
        "tap" => {
            let (x, tail) = pixel(rest)?;
            pixel(tail).map(|(y, left)| (Cmd::Tap(x, y), left))
        }
        "write" => with(Cmd::Write),
        "file" => with(Cmd::File),
        "secret" => into(Cmd::Secret),
        "say" => with(Cmd::Say),
        "done" => with(|text| Cmd::Done(Some(text)))
            .or_else(|| Some((Cmd::Done((!rest.is_empty()).then(|| rest.into())), ""))),
        _ => None,
    }
}

#[derive(Debug, PartialEq)]
pub enum Wrong {
    NoCommand,
    Beyond(Cmd, String),
}

pub fn read(line: &str) -> Result<Cmd, Wrong> {
    let (cmd, left) = first_command(clean(line)).ok_or(Wrong::NoCommand)?;
    let left = left.trim();
    match left.chars().all(|c| ".,;".contains(c)) {
        true => Ok(cmd),
        false => Err(Wrong::Beyond(cmd, left.into())),
    }
}

fn how_to_write(line: &str) -> Option<String> {
    let (verb, _) = one_word(clean(line))?;
    let verb = verb.to_lowercase();
    let forms: Vec<&str> = mcp::ACT_LINES
        .lines()
        .filter(|l| one_word(l).is_some_and(|(first, _)| first == verb))
        .filter_map(|l| l.split("  ").next())
        .collect();
    let of_an_element = forms.iter().any(|f| f.contains("SEL"));
    let sel = match of_an_element {
        true => ", where SEL is #N from the tree, \"exact label\" in double quotes, or @identifier",
        false => "",
    };
    (!forms.is_empty()).then(|| format!("{}{sel}", forms.join(" or ")))
}

pub fn why_not(line: &str) -> Option<String> {
    let shown = |text: &str| format!("{:?}", guard::clean(text.trim(), 80));
    match read(line).err()? {
        Wrong::NoCommand => Some(match how_to_write(line) {
            Some(form) => format!("{} (write {form})", shown(line)),
            None => shown(line),
        }),
        Wrong::Beyond(_, left) => {
            let line = clean(line);
            let done = shown(line.strip_suffix(left.as_str()).unwrap_or(line));
            Some(format!(
                "{} (plunge would do {done} and leave out {}; put each command on a line of its own and nothing else after it)",
                shown(line),
                shown(&left)
            ))
        }
    }
}

pub fn parse(line: &str) -> Option<Cmd> {
    read(line).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_front_is_lent_until_the_last_step_after_which_only_looks_follow() {
        let over_after = |lines: &str| {
            let cmds: Vec<Cmd> = lines.split(" ; ").filter_map(parse).collect();
            front_is_over_after(cmds.iter())
        };
        for (lines, last) in [
            ("front ; press cmd+v ; wait 1500", 1),
            (
                "wait 200 ; front ; click \"Title\" ; press cmd+v ; wait \"Saved\"",
                3,
            ),
            ("front ; write \"a\" ; click \"Next\" ; wait 300", 2),
            ("front ; press cmd+v ; wait 300 ; press return", 3),
        ] {
            assert_eq!(over_after(lines), Some(last), "{lines}");
        }
        for stays in [
            "front",
            "front ; wait 700",
            "front ; click \"Attach\"",
            "front ; press cmd+v ; front",
            "press cmd+v ; wait 300",
            "press escape ; front",
        ] {
            assert_eq!(over_after(stays), None, "{stays}");
        }
    }

    #[test]
    fn grammar() {
        assert_eq!(
            parse("click @search-button"),
            Some(Cmd::Click(Sel::Ident("search-button".into())))
        );
        assert_eq!(parse("click #12"), Some(Cmd::Click(Sel::Index(12))));
        assert_eq!(
            parse("file \"/Users/me/a b.jpg\""),
            Some(Cmd::File("/Users/me/a b.jpg".into()))
        );
        assert_eq!(parse("tap 120, 45"), Some(Cmd::Tap(120, 45)));
        assert_eq!(parse("tap 120"), None);
        assert_eq!(parse("tap 120 45."), None);
        assert_eq!(
            parse("write \"hi there\""),
            Some(Cmd::Write("hi there".into()))
        );
        assert_eq!(
            parse("click \"Jev result 2\""),
            Some(Cmd::Click(Sel::Label("Jev result 2".into())))
        );
        assert_eq!(
            parse("type @search-field \"Jev \\\"J\\\"\""),
            Some(Cmd::Type(
                Sel::Ident("search-field".into()),
                "Jev \"J\"".into()
            ))
        );
        assert_eq!(parse("press cmd+a"), Some(Cmd::Press("cmd+a".into())));
        assert_eq!(
            parse("expect \"Results for Jev\""),
            Some(Cmd::Expect("Results for Jev".into()))
        );
        assert_eq!(parse("2. done"), Some(Cmd::Done(None)));
        assert_eq!(
            parse("done it is 42"),
            Some(Cmd::Done(Some("it is 42".into())))
        );
        assert_eq!(parse("- look"), Some(Cmd::Look));
        assert_eq!(parse("`say \"hi\"`"), Some(Cmd::Say("hi".into())));
        assert_eq!(parse("I will now click the button"), None);
        assert_eq!(parse("type @x"), None);
        assert_eq!(parse("click Search"), None);
        assert_eq!(parse("click new:2"), Some(Cmd::Click(Sel::New(2))));
        assert_eq!(parse("click new:0"), None);
        assert_eq!(parse("wait 800"), Some(Cmd::Pause(800)));
        assert_eq!(parse("wait 2500ms"), Some(Cmd::Pause(2500)));
        assert_eq!(parse("wait 99999999"), Some(Cmd::Pause(LONGEST_PAUSE_MS)));
        assert_eq!(parse("wait #4"), Some(Cmd::Wait(Sel::Index(4))));
        assert_eq!(parse("front"), Some(Cmd::Front));
        let steps = |path: &[&str]| Cmd::Menu(path.iter().map(|s| s.to_string()).collect());
        assert_eq!(parse("menu \"File\""), Some(steps(&["File"])));
        assert_eq!(
            parse("menu \"File > Export as > PDF…\""),
            Some(steps(&["File", "Export as", "PDF…"]))
        );
        assert_eq!(parse("menu \"File > \""), None, "half a path");
        assert_eq!(parse("menu File"), None);
        assert_eq!(parse("open"), Some(Cmd::Open));
        assert_eq!(parse("open the second result"), None);
        assert_eq!(
            parse("visit \"https://example.com/a\""),
            Some(Cmd::Visit("https://example.com/a".into()))
        );
        assert_eq!(parse("visit https://example.com"), None);
        assert_eq!(parse("close"), Some(Cmd::Close));
        assert_eq!(parse("close the window"), None);
        assert_eq!(
            parse("scroll \"발행\""),
            Some(Cmd::Show(Sel::Label("발행".into())))
        );
        assert_eq!(parse("scroll down"), None);
        assert_eq!(
            parse("secret @password \"Naver password\""),
            Some(Cmd::Secret(
                Sel::Ident("password".into()),
                "Naver password".into()
            ))
        );
    }

    #[test]
    fn a_line_that_is_almost_a_command_is_answered_with_its_form() {
        let slips = [
            ("click Search", "click SEL"),
            ("Click the Search button", "click SEL"),
            ("type Search hello", "type SEL \"text\""),
            ("type #3 hello", "type SEL \"text\""),
            ("write hello", "write \"text\""),
            ("visit https://example.com", "visit \"https://"),
            ("file /tmp/a.png", "file \"/full/path\""),
            ("scroll down", "scroll SEL"),
            ("wait 2s", "wait SEL or wait 800"),
            ("tap 120", "tap X Y"),
            ("press", "press KEYS"),
            ("expect Saved", "expect \"text\""),
            ("secret #3", "secret SEL \"what\""),
        ];
        for (line, form) in slips {
            let told = why_not(line).unwrap();
            assert!(told.contains(&format!("(write {form}")), "{line}: {told}");
        }
        let told = why_not("click Search").unwrap();
        assert!(told.contains("\"exact label\" in double quotes"), "{told}");
        assert_eq!(why_not("I will look").as_deref(), Some("\"I will look\""));
    }

    #[test]
    fn a_line_with_more_than_plunge_would_do_is_no_command() {
        let whole = [
            "click #3",
            "click \"Save\"",
            "type #3 \"a\"",
            "press cmd+a",
            "wait #4",
            "wait 800",
            "front",
            "open",
            "visit \"https://example.com/\"",
            "close",
            "scroll @list",
            "expect \"Saved\"",
            "look",
            "tap 120, 45",
            "write \"a\"",
            "file \"/tmp/a\"",
            "secret #3 \"code\"",
            "say \"hi\"",
            "done \"42\"",
        ];
        let more = ["cmd+c", "\"Search\"", "# the search button", "5", "+ a"];
        for line in whole {
            let cmd = read(line).unwrap_or_else(|_| panic!("{line}"));
            for end in ["", " .", " ;", "  "] {
                assert_eq!(
                    read(&format!("{line}{end}")).as_ref(),
                    Ok(&cmd),
                    "{line}{end}"
                );
            }
            for more in more {
                let longer = format!("{line} {more}");
                let expected = Err(Wrong::Beyond(cmd.clone(), more.into()));
                assert_eq!(read(&longer), expected, "{longer}");
            }
        }
        assert_eq!(read("I press cmd+a now"), Err(Wrong::NoCommand));
        assert_eq!(why_not("press cmd+a"), None);
        assert_eq!(why_not("dance").as_deref(), Some("\"dance\""));
        let told = why_not("press cmd+a cmd+c").unwrap();
        assert!(
            told.contains("would do \"press cmd+a\" and leave out \"cmd+c\""),
            "{told}"
        );
    }
}
