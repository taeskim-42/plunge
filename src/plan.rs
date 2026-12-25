use crate::ax::Sel;
use crate::cf;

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
                | Cmd::File(_)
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

fn millis(s: &str) -> Option<u64> {
    let s = s.trim();
    s.strip_suffix("ms")
        .unwrap_or(s)
        .trim()
        .parse::<u64>()
        .ok()
        .map(|ms| ms.min(LONGEST_PAUSE_MS))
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

pub fn parse(line: &str) -> Option<Cmd> {
    let line = clean(line);
    let (verb, rest) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
    let rest = rest.trim();
    match verb.to_lowercase().as_str() {
        "click" => selector(rest).map(|(s, _)| Cmd::Click(s)),
        "type" => selector(rest).and_then(|(s, tail)| quoted(tail).map(|(t, _)| Cmd::Type(s, t))),
        "press" | "key" if !rest.is_empty() => {
            Some(Cmd::Press(rest.split_whitespace().next()?.to_string()))
        }
        "wait" => millis(rest)
            .map(Cmd::Pause)
            .or_else(|| selector(rest).map(|(s, _)| Cmd::Wait(s))),
        "front" => Some(Cmd::Front),
        "open" if rest.is_empty() => Some(Cmd::Open),
        "visit" => quoted(rest).map(|(url, _)| Cmd::Visit(url)),
        "close" if rest.is_empty() => Some(Cmd::Close),
        "scroll" => selector(rest).map(|(s, _)| Cmd::Show(s)),
        "expect" => quoted(rest).map(|(t, _)| Cmd::Expect(cf::composed(t))),
        "look" => Some(Cmd::Look),
        "tap" => {
            let mut it = rest
                .split_whitespace()
                .map(|n| n.trim_matches(',').parse::<i64>());
            match (it.next(), it.next()) {
                (Some(Ok(x)), Some(Ok(y))) => Some(Cmd::Tap(x, y)),
                _ => None,
            }
        }
        "write" => quoted(rest).map(|(t, _)| Cmd::Write(t)),
        "file" => quoted(rest).map(|(t, _)| Cmd::File(t)),
        "secret" => {
            selector(rest).and_then(|(s, tail)| quoted(tail).map(|(t, _)| Cmd::Secret(s, t)))
        }
        "say" => quoted(rest).map(|(t, _)| Cmd::Say(t)),
        "done" => Some(Cmd::Done(quoted(rest).map(|(t, _)| t))),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
