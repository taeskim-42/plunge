use crate::cf::unseen;
use crate::guard::{clean, percent_decoded};

const PRIVATE_PARTS: [&str; 28] = [
    "verifier",
    "password",
    "passwd",
    "passwort",
    "pwd",
    "pass",
    "pw",
    "pin",
    "token",
    "secret",
    "code",
    "otp",
    "key",
    "apikey",
    "auth",
    "session",
    "sid",
    "sig",
    "signature",
    "ticket",
    "credential",
    "jwt",
    "clave",
    "creds",
    "senha",
    "contrasena",
    "otc",
    "vcode",
];
const PRIVATE_INSIDE: [&str; 44] = [
    "samlresponse",
    "samlart",
    "password",
    "token",
    "secret",
    "session",
    "accesskey",
    "apikey",
    "authcode",
    "signature",
    "verificationcode",
    "oobcode",
    "accesscode",
    "logincode",
    "smscode",
    "securitycode",
    "confirmationcode",
    "resetcode",
    "passcode",
    "otpcode",
    "authorizationcode",
    "sessid",
    "authkey",
    "rlkey",
    "resourcekey",
    "passphrase",
    "credentials",
    "contraseña",
    "motdepasse",
    "비밀번호",
    "인증번호",
    "인증코드",
    "暗証番号",
    "パスワード",
    "認証コード",
    "密码",
    "密碼",
    "验证码",
    "驗證碼",
    "пароль",
    "verifycode",
    "activationcode",
    "invitecode",
    "privatekey",
];

fn apart(name: &str) -> String {
    let mut before = ' ';
    name.chars()
        .flat_map(|c| {
            let new_word = before.is_lowercase() && c.is_uppercase();
            before = c;
            new_word.then_some(' ').into_iter().chain([c])
        })
        .collect()
}

fn private_part(name: &str) -> bool {
    let name = percent_decoded(name);
    let together = name.to_lowercase();
    apart(&name)
        .to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .any(|p| PRIVATE_PARTS.contains(&p))
        || PRIVATE_INSIDE.iter().any(|w| together.contains(w))
}

fn often_private(name: &str) -> bool {
    apart(&percent_decoded(name))
        .to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .any(|p| OFTEN_PRIVATE.contains(&p))
}

pub fn hide_params(text: &str) -> String {
    let start = text.find(['?', '#']).unwrap_or(text.len());
    let (front, rest) = text.split_at(start);
    let hidden: String = rest
        .split_inclusive(['?', '#', '&', ';'])
        .map(|part| match part.split_once('=') {
            Some((name, value)) if private_part(name) => {
                let end = value.find(|c: char| "?#&;".contains(c) || c.is_whitespace());
                format!("{name}=[hidden]{}", end.map_or("", |i| &value[i..]))
            }
            _ => part.to_string(),
        })
        .collect();
    format!("{front}{hidden}")
}

const KEY_PATHS: [&str; 82] = [
    "reset",
    "recover",
    "recovery",
    "forgot",
    "password",
    "passwd",
    "pwd",
    "verify",
    "verification",
    "validate",
    "confirm",
    "confirmation",
    "activate",
    "activation",
    "magic",
    "magiclink",
    "onetime",
    "token",
    "tokens",
    "secret",
    "secrets",
    "otp",
    "2fa",
    "pin",
    "code",
    "codes",
    "key",
    "keys",
    "apikey",
    "auth",
    "oauth",
    "oauth2",
    "sso",
    "login",
    "signin",
    "session",
    "sessions",
    "ticket",
    "unlock",
    "unsubscribe",
    "jwt",
    "webhook",
    "webhooks",
    "hooks",
    "callback",
    "invite",
    "invites",
    "invitation",
    "invitations",
    "join",
    "register",
    "registration",
    "authenticate",
    "authentication",
    "authorize",
    "authorization",
    "passcode",
    "autologin",
    "resetpw",
    "pwreset",
    "accept",
    "claim",
    "redeem",
    "approve",
    "hook",
    "passwort",
    "zuruecksetzen",
    "bestaetigen",
    "aktivieren",
    "restablecer",
    "contrasena",
    "redefinir",
    "senha",
    "passe",
    "비밀번호",
    "재설정",
    "인증",
    "密码",
    "重置",
    "パスワード",
    "пароль",
    "joinchat",
];
const KEY_STARTS: [&str; 11] = [
    "reset",
    "verify",
    "confirm",
    "activat",
    "invit",
    "forgot",
    "password",
    "webhook",
    "unsubscribe",
    "magiclink",
    "recover",
];
const KEY_ENDS: [&str; 11] = [
    "password",
    "webhook",
    "verification",
    "confirmation",
    "activation",
    "invitation",
    "token",
    "reset",
    "login",
    "verify",
    "confirm",
];
const JOINED_WORDS: usize = 8;
const CODE_PATHS: [&str; 22] = [
    "verify",
    "verification",
    "otp",
    "2fa",
    "pin",
    "code",
    "onetime",
    "confirm",
    "confirmation",
    "activate",
    "activation",
    "reset",
    "magic",
    "passcode",
    "validate",
    "unlock",
    "recover",
    "recovery",
    "authenticate",
    "login",
    "signin",
    "invite",
];
const KEY_HOSTS: [&str; 12] = [
    "hooks", "hook", "webhook", "webhooks", "auth", "login", "sso", "reset", "verify", "invite",
    "oauth", "signin",
];
const OFTEN_PRIVATE: [&str; 22] = [
    "verify",
    "reset",
    "invite",
    "confirm",
    "activate",
    "activation",
    "magic",
    "hash",
    "hmac",
    "sign",
    "tk",
    "tok",
    "bearer",
    "access",
    "nonce",
    "assertion",
    "cookie",
    "sess",
    "share",
    "bypass",
    "authorization",
    "upn",
];
const HELPERS: [&str; 76] = [
    "email", "mail", "account", "accounts", "user", "users", "link", "links", "new", "shared",
    "share", "my", "your", "sign", "up", "in", "log", "one", "time", "request", "requests", "form",
    "page", "complete", "check", "step", "api", "url", "send", "resend", "change", "set", "update",
    "two", "factor", "mfa", "sms", "phone", "device", "devices", "access", "member", "members",
    "team", "org", "build", "deploy", "test", "address", "id", "private", "public", "personal",
    "service", "app", "bot", "via", "by", "with", "to", "the", "mot", "de", "le", "la", "el",
    "und", "zu", "submit", "process", "result", "success", "client", "admin", "customer", "portal",
];
const SOURCE_PATHS: [&str; 12] = [
    "commit", "commits", "blob", "tree", "raw", "pull", "issues", "releases", "compare", "blame",
    "src", "archive",
];
const KNOWN_KEYS: [&str; 14] = [
    "ghp_",
    "gho_",
    "ghs_",
    "github_pat_",
    "glpat-",
    "xoxb-",
    "xoxp-",
    "xapp-",
    "sk_live_",
    "rk_live_",
    "sk_test_",
    "sk-ant-",
    "sk-proj-",
    "shpat_",
];
const KEY_REACH: usize = 3;
const LONGEST_WORD: usize = 20;
const SHORTEST_KEY: usize = 8;
const SHORTEST_CODE: usize = 6;
const WORDS_OF_A_STEP: usize = 4;
const SHORTEST_VALUE: usize = 10;
const SHORT_PIECE: usize = 4;
const LONGEST_CODE: usize = 12;
const PAGE_ENDINGS: [&str; 7] = [".php", ".html", ".htm", ".aspx", ".asp", ".jsp", ".do"];
const OPEN_NAMES: [&str; 8] = [
    "client_id",
    "clientid",
    "app_id",
    "appid",
    "project",
    "tenant",
    "locale",
    "lang",
];
const DEEPEST_ENCODING: usize = 6;
const LONG_NAME: usize = 16;
const LONG_KEY: usize = 20;
const BOT_KEY: usize = 30;

const TAKEN_OUT: [(&str, &str); 2] = [("[phone]", "\u{fdd0}"), ("[card]", "\u{fdd1}")];

fn joins_a_key(c: char) -> bool {
    unseen(c) || matches!(c, '\u{fdd0}' | '\u{fdd1}')
}

pub fn hide_keys_and_numbers(text: &str, hide_numbers: impl Fn(&str) -> String) -> String {
    let marked = TAKEN_OUT
        .iter()
        .fold(hide_numbers(text), |t, (tag, mark)| t.replace(tag, mark));
    TAKEN_OUT
        .iter()
        .fold(hide_keys(&marked), |t, (tag, mark)| t.replace(mark, tag))
}

fn one_long_word(letters: &str) -> bool {
    let vowels = letters.chars().filter(|c| "aeiou".contains(*c)).count();
    letters.chars().all(|c| c.is_ascii_lowercase()) && vowels * 5 >= letters.len()
}

fn reads_like_words(letters: &str) -> bool {
    let one_case = |w: &&str| {
        w.chars().skip(1).all(|c| c.is_ascii_lowercase())
            || w.chars().all(|c| c.is_ascii_uppercase())
    };
    let spaced = apart(letters);
    let in_words: usize = spaced
        .split(' ')
        .filter(|w| (3..=LONGEST_WORD).contains(&w.len()))
        .filter(one_case)
        .filter(|w| w.to_lowercase().contains(['a', 'e', 'i', 'o', 'u']))
        .map(str::len)
        .sum();
    in_words * 3 >= letters.len() * 2
}

fn ordinary(piece: &str) -> bool {
    let letters = piece.trim_end_matches(|c: char| c.is_ascii_digit());
    let one_case = letters.chars().skip(1).all(|c| c.is_ascii_lowercase())
        || letters.chars().all(|c| c.is_ascii_uppercase());
    (piece.len() <= SHORT_PIECE && one_case)
        || (piece.len() - letters.len() <= 2
            && letters.chars().all(|c| c.is_ascii_alphabetic())
            && (one_long_word(letters) || reads_like_words(letters)))
}

fn made_by_a_machine(part: &str, codes: bool, shortest: usize) -> bool {
    let plain = percent_decoded(part);
    if !plain.is_empty() && plain.chars().all(|c| c.is_ascii_digit()) {
        return codes && (SHORT_PIECE..=LONGEST_CODE).contains(&plain.len()) && !a_year(&plain);
    }
    plain.chars().filter(|c| c.is_ascii_alphanumeric()).count() >= shortest
        && !plain
            .split(|c: char| !c.is_ascii_alphanumeric())
            .all(ordinary)
}

fn a_file(part: &str) -> bool {
    part.rsplit_once('.').is_some_and(|(name, ending)| {
        !name.is_empty()
            && (2..=5).contains(&ending.len())
            && ending.chars().all(|c| c.is_ascii_lowercase())
    })
}

fn a_long_key(part: &str) -> bool {
    part.split(|c: char| !c.is_ascii_alphanumeric())
        .any(|p| p.len() >= LONG_KEY && !ordinary(p) && !p.bytes().all(|b| b.is_ascii_digit()))
}

fn a_year(part: &str) -> bool {
    part.len() == 4 && (part.starts_with("19") || part.starts_with("20"))
}

fn a_date(part: &str) -> bool {
    let lengths: Vec<usize> = part.split('-').map(str::len).collect();
    part.starts_with(|c: char| c.is_ascii_digit()) && lengths == [4, 2, 2]
}

fn a_code(part: &str) -> bool {
    let sign = |c: char| c.is_ascii_uppercase() || c.is_ascii_digit();
    let signs = part.chars().filter(|c| sign(*c)).count();
    let longest = match part.bytes().all(|b| b.is_ascii_digit()) {
        true => LONGEST_CODE,
        false => 2 * LONGEST_CODE,
    };
    let of_signs = part.chars().all(|c| sign(c) || c == '-');
    let a_word = !part.contains(|c: char| c == '-' || c.is_ascii_digit()) && reads_like_words(part);
    of_signs
        && (SHORT_PIECE..=longest).contains(&signs)
        && !a_date(part)
        && !a_year(part)
        && !a_word
}

fn names_its_key(part: &str) -> bool {
    let a_word = |p: &str| p.len() >= 3 && !p.contains(|c: char| c.is_ascii_digit()) && ordinary(p);
    part.split_once(['-', '_', '.', '='])
        .is_some_and(|(name, key)| {
            KEY_PATHS.contains(&name.to_lowercase().as_str())
                && !a_file(part)
                && !key.split(|c: char| !c.is_ascii_alphanumeric()).any(a_word)
                && made_by_a_machine(key, false, SHORTEST_VALUE)
        })
}

fn known_key(part: &str) -> bool {
    let web_token =
        part.starts_with("eyJ") && part.matches('.').count() >= 2 && part.len() >= LONG_KEY;
    let bot = part.strip_prefix("bot").unwrap_or(part);
    let bot = bot.split_once(':').is_some_and(|(id, key)| {
        !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit()) && key.len() >= BOT_KEY
    });
    web_token
        || bot
        || KNOWN_KEYS
            .iter()
            .any(|k| part.starts_with(k) && part.len() > k.len() + 8)
}

fn key_in(part: &str) -> &str {
    let closes = |c: char| (!c.is_ascii() && !joins_a_key(c)) || "\"'<>)]}|\\`".contains(c);
    let end = part.find(closes).unwrap_or(part.len());
    part[..end].trim_end_matches(['.', ',', ':', '!', '*'])
}

fn without_login(authority: &str, after_a_scheme: bool) -> String {
    let Some((login, host)) = authority.rsplit_once('@') else {
        return authority.to_string();
    };
    let has_a_port = host
        .rsplit_once(':')
        .is_some_and(|(_, port)| !port.is_empty() && port.bytes().all(|b| b.is_ascii_digit()));
    if !after_a_scheme && !has_a_port {
        return authority.to_string();
    }
    let is_key = |name: &str| known_key(name) || made_by_a_machine(name, false, LONG_NAME);
    match login.split_once(':') {
        Some((name, _)) if is_key(name) => format!("[hidden]@{host}"),
        Some((name, _)) => format!("{name}:[hidden]@{host}"),
        None if is_key(login) => format!("[hidden]@{host}"),
        None => authority.to_string(),
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Mark {
    Start,
    Slash,
    Query,
    And,
    Equals,
}

struct Part<'a> {
    at: usize,
    kind: Mark,
    depth: usize,
    mark: &'a str,
    text: &'a str,
}

fn mark_at(rest: &str) -> Option<(usize, Mark, usize)> {
    let (code, len, depth) = match rest.as_bytes().first()? {
        b'\\' if rest[1..].starts_with('/') => (b'/', 2, 0),
        b'\\' => {
            let digits = rest[1..].strip_prefix("u00")?.get(..2)?;
            (u8::from_str_radix(digits, 16).ok()?, 6, 0)
        }
        b'%' => {
            let mut digits = &rest[1..];
            let mut depth = 1;
            while depth < DEEPEST_ENCODING
                && let Some(deeper) = digits.strip_prefix("25")
            {
                digits = deeper;
                depth += 1;
            }
            let code = u8::from_str_radix(digits.get(..2)?, 16).ok()?;
            (code, rest.len() - digits.len() + 2, depth)
        }
        code => (*code, 1, 0),
    };
    let kind = match code {
        b'/' => Mark::Slash,
        b'?' | b'#' => Mark::Query,
        b'&' | b';' => Mark::And,
        b'=' => Mark::Equals,
        _ => return None,
    };
    Some((len, kind, depth))
}

fn parts(word: &str) -> Vec<Part<'_>> {
    let mut found = vec![Part {
        at: 0,
        kind: Mark::Start,
        depth: 0,
        mark: "",
        text: word,
    }];
    let mut from = 0;
    let mut at = 0;
    while let Some(step) = word[at..].find(['/', '?', '#', '&', ';', '=', '%', '\\']) {
        at += step;
        let Some((len, kind, depth)) = mark_at(&word[at..]) else {
            at += 1;
            continue;
        };
        if let Some(last) = found.last_mut() {
            last.text = &word[from..at];
        }
        from = at + len;
        found.push(Part {
            at: from,
            kind,
            depth,
            mark: &word[at..from],
            text: &word[from..],
        });
        at = from;
    }
    found
}

fn host_name(text: &str) -> Option<String> {
    let text: String = text.chars().filter(|c| !unseen(*c)).collect();
    if let Some(i) = text.rfind('[').filter(|i| text[*i..].contains("]:")) {
        return Some(text[i..].to_string());
    }
    let name = text
        .rsplit(|c: char| !(c.is_alphanumeric() || "-_.:@".contains(c)))
        .next()?;
    let name = name.rsplit('@').next()?;
    let (host, port) = match name.rsplit_once(':') {
        Some((h, p)) if !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()) => (h, true),
        Some((_, after)) if !after.is_empty() => (after, false),
        _ => (name, false),
    };
    let host = host.rsplit(':').next().unwrap_or(host);
    let host = host.strip_suffix('.').unwrap_or(host);
    let labels: Vec<&str> = host.split('.').collect();
    let plain = |l: &&str| {
        !l.is_empty()
            && l.chars()
                .all(|c| c.is_alphanumeric() || c == '-' || c == '_')
    };
    let last = labels.last()?;
    let named = last.starts_with("xn--")
        || (last.chars().count() >= 2 && last.chars().all(char::is_alphabetic));
    let numbered = labels.len() == 4 && labels.iter().all(|l| l.parse::<u8>().is_ok());
    let one_label =
        host == "localhost" || (port && host.starts_with(|c: char| c.is_ascii_alphabetic()));
    (labels.iter().all(plain) && ((labels.len() > 1 && (named || numbered)) || one_label))
        .then(|| host.to_lowercase())
}

fn starts_with_a_host(all: &[Part], i: usize) -> bool {
    let part = &all[i];
    if part.kind == Mark::Slash
        && i >= 2
        && all[i - 1].kind == Mark::Slash
        && all[i - 1].text.is_empty()
    {
        let before = all[i - 2].text;
        let scheme = before.ends_with(':') || before.to_lowercase().ends_with("3a");
        return scheme || (i == 2 && !before.contains(char::is_alphanumeric));
    }
    matches!(part.kind, Mark::Start | Mark::Equals)
        && all
            .get(i + 1)
            .is_some_and(|n| matches!(n.kind, Mark::Slash | Mark::Query))
        && host_name(part.text).is_some()
}

fn on_the_web(scheme: &str) -> bool {
    let scheme = percent_decoded(scheme).to_lowercase();
    ["http:", "https:", "ws:", "wss:", "webcal:"]
        .iter()
        .any(|w| scheme.ends_with(w))
}

fn authority<'a>(word: &'a str, all: &[Part<'a>], i: usize) -> &'a str {
    let part = &all[i];
    let ends_here = all.get(i + 1).is_some_and(|n| n.depth <= part.depth);
    let a_plain_host = !part.text.contains('@') && host_name(part.text).is_some();
    if part.kind != Mark::Slash || (ends_here && a_plain_host) {
        return part.text;
    }
    let next = |from: usize, any: bool| {
        let ends = |p: &&Part| {
            let kind = any || matches!(p.kind, Mark::Slash | Mark::Query);
            p.at > from && p.depth <= part.depth && kind
        };
        let end = all[i + 1..].iter().find(ends);
        end.map_or(word.len(), |p| p.at - p.mark.len())
    };
    let near = &word[part.at..next(part.at, false)];
    if let Some(at) = near.rfind('@') {
        return &word[part.at..next(part.at + at, true)];
    }
    let a_port = |p: &str| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit());
    let an_open_login = near.rsplit_once(':').is_some_and(|(_, p)| !a_port(p));
    if an_open_login && !on_the_web(all[i - 2].text) {
        let rest = &word[part.at..];
        let link = &rest[..rest.find("://").unwrap_or(rest.len())];
        if let Some(at) = link.rfind('@') {
            return &word[part.at..next(part.at + at, true)];
        }
    }
    part.text
}

#[derive(Default, Clone, Copy)]
struct Nearby {
    reach: usize,
    codes: bool,
    feed: bool,
    source: bool,
    values: bool,
}

impl Nearby {
    fn on(place: &str, feed: bool) -> Nearby {
        let host = host_name(place).unwrap_or_else(|| place.to_lowercase());
        let keys = host
            .split(|c: char| !c.is_alphanumeric())
            .map(|l| l.trim_end_matches(|c: char| c.is_ascii_digit()))
            .any(|l| KEY_HOSTS.contains(&l));
        let everywhere = (keys || feed).then_some(usize::MAX);
        Nearby {
            reach: everywhere.unwrap_or_default(),
            feed,
            ..Nearby::default()
        }
    }

    fn is_secret(&self, part: &Part, key: &str) -> bool {
        let codes = self.codes && self.reach >= KEY_REACH;
        let code = codes && a_code(key);
        if part.kind != Mark::Slash {
            let has = |sign: fn(&char) -> bool| key.chars().any(|c| sign(&c));
            let a_word = |p: &str| p.len() > SHORT_PIECE && ordinary(p);
            let long = part.mark.ends_with('#')
                && !self.source
                && a_long_key(key)
                && !key.split(|c: char| !c.is_ascii_alphanumeric()).any(a_word)
                && has(char::is_ascii_uppercase)
                && has(char::is_ascii_lowercase)
                && has(char::is_ascii_digit);
            return long
                || (self.values
                    && (self.codes && a_code(key)
                        || made_by_a_machine(key, self.codes, SHORTEST_VALUE)));
        }
        let shortest = match self.codes || self.reach == usize::MAX {
            true => SHORTEST_CODE,
            false => SHORTEST_KEY,
        };
        names_its_key(key)
            || (self.reach > 0
                && (self.feed || !a_file(key))
                && (code || made_by_a_machine(key, codes, shortest)))
    }

    fn pass(&mut self, part: &str) {
        let page = PAGE_ENDINGS.iter().find_map(|e| part.strip_suffix(e));
        let part = page.unwrap_or(part);
        self.source |= SOURCE_PATHS.contains(&part) && self.reach != usize::MAX;
        if self.source {
            self.reach = 0;
            self.codes = false;
            return;
        }
        let name = apart(&percent_decoded(part)).to_lowercase();
        let words: Vec<&str> = name
            .split(|c: char| !c.is_alphanumeric())
            .filter(|w| !w.is_empty())
            .collect();
        let is_key = |w: &&str| {
            KEY_PATHS.contains(w)
                || (w.len() >= JOINED_WORDS
                    && (KEY_STARTS.iter().any(|k| w.starts_with(k))
                        || KEY_ENDS.iter().any(|k| w.ends_with(k))))
        };
        let only_keys = words.iter().all(|w| is_key(w) || HELPERS.contains(w));
        let a_step = words.len() <= WORDS_OF_A_STEP && !a_file(part);
        let together = words.concat();
        let says = |list: &[&str]| {
            words.iter().any(|w| list.contains(w)) || list.contains(&together.as_str())
        };
        let joined = words.iter().any(|w| is_key(w) && !KEY_PATHS.contains(w));
        let whole = KEY_PATHS.contains(&together.as_str());
        if a_step && (whole || (only_keys && words.iter().any(is_key))) {
            self.reach = self.reach.max(KEY_REACH);
            self.codes |= joined || says(&CODE_PATHS);
        } else if self.reach != usize::MAX && !only_keys {
            self.reach = self.reach.saturating_sub(1);
            self.codes &= self.reach > 0;
        }
    }
}

fn wraps_a_secret(value: &str) -> bool {
    value.starts_with("http") && value.contains("-3A__") && {
        let plain = percent_decoded(&value.replace('_', "/").replace('-', "%"));
        hide_keys(&plain) != plain
    }
}

fn in_a_value(all: &[Part], i: usize) -> bool {
    match all[i].kind {
        Mark::Slash => {
            let scheme = &all[i - 2];
            let bare = percent_decoded(scheme.text);
            scheme.kind == Mark::Equals
                && bare.strip_suffix(':').is_some_and(|s| {
                    s.chars()
                        .all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c))
                })
        }
        kind => kind == Mark::Equals,
    }
}

fn a_path_of_its_own(all: &[Part], i: usize) -> bool {
    i == 1
        && all[0].text.is_empty()
        && all[1].kind == Mark::Slash
        && KEY_PATHS.contains(&all[1].text)
}

fn without_keys(word: &str) -> String {
    let all = parts(word);
    let mut out = String::with_capacity(word.len());
    let mut near: Option<Nearby> = None;
    let mut around: Vec<(usize, Nearby)> = Vec::new();
    let mut private: Option<usize> = None;
    let mut value_depth = 0;
    let mut done = 0;
    let path = word.split(['?', '#']).next().unwrap_or(word).to_lowercase();
    let feed = path.ends_with(".ics") || path.starts_with("webcal:");
    for (i, part) in all.iter().enumerate() {
        if part.at < done {
            continue;
        }
        let ends_a_value =
            |depth: usize| matches!(part.kind, Mark::And | Mark::Query) && part.depth <= depth;
        if let Some(depth) = private {
            if !ends_a_value(depth) {
                continue;
            }
            private = None;
        }
        out += part.mark;
        if part.kind == Mark::Equals {
            value_depth = part.depth;
        }
        if starts_with_a_host(&all, i) {
            let place = authority(word, &all, i);
            match in_a_value(&all, i) {
                true => around.extend(near.map(|n| (value_depth, n))),
                false => around.clear(),
            }
            let mut here = Nearby::on(place, feed);
            if part.kind == Mark::Slash && !on_the_web(all[i - 2].text) {
                here.pass(place);
            }
            near = Some(here);
            out += &without_login(place, part.kind == Mark::Slash);
            done = part.at + place.len();
            continue;
        }
        if part.kind == Mark::And {
            while let Some((_, outer)) = around.pop_if(|(depth, _)| part.depth <= *depth) {
                let inner = near.unwrap_or_default();
                near = Some(Nearby {
                    values: outer.values || inner.values,
                    codes: outer.codes || inner.codes,
                    ..outer
                });
            }
        }
        if near.is_none() && a_path_of_its_own(&all, i) {
            near = Some(Nearby::default());
        }
        let Some(near) = &mut near else {
            out += part.text;
            continue;
        };
        if part.kind == Mark::Query {
            near.values = near.reach >= KEY_REACH;
        }
        let of_a_private_name = part.kind == Mark::Equals && {
            let name = all[i - 1].text;
            private_part(name)
                || wraps_a_secret(part.text)
                || (often_private(name) && made_by_a_machine(part.text, true, SHORTEST_VALUE))
        };
        if of_a_private_name {
            out += "[hidden]";
            private = Some(part.depth);
            continue;
        }
        let key = key_in(part.text);
        let next = all.get(i + 1).map(|n| n.kind);
        let openly_named = part.kind == Mark::Equals
            && OPEN_NAMES.contains(&all[i - 1].text.to_lowercase().as_str());
        let a_name =
            part.kind != Mark::Slash && next == Some(Mark::Equals) && !all[i + 1].text.is_empty();
        match (!a_name && !openly_named && near.is_secret(part, key)) || known_key(key) {
            true => {
                out += "[hidden]";
                out += &part.text[key.len()..];
            }
            false => out += part.text,
        }
        if part.kind == Mark::Slash || next == Some(Mark::Slash) {
            near.pass(part.text.trim_start_matches('!'));
        }
    }
    out
}

pub fn hide_paths(text: &str) -> String {
    let address = |word: &str| word.contains(['/', '%']) || word.contains("\\u00");
    if !address(text) {
        return text.to_string();
    }
    text.split_inclusive(char::is_whitespace)
        .map(|word| match address(word) {
            true => {
                let bare = word.trim_end();
                without_keys(bare) + &word[bare.len()..]
            }
            false => word.to_string(),
        })
        .collect()
}

pub fn hide_keys(text: &str) -> String {
    hide_params(&hide_paths(text))
}

pub fn page_line(url: &str) -> String {
    clean(&hide_keys(url), 300)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hiding_a_value_keeps_the_lines_below_it() {
        let post = "kim\nhttps://www.dropbox.com/scl/fi/a/b.pdf?rlkey=xyz\nReply\nLike & share\nDelete\nShow more\nyesterday";
        let shown = hide_keys(post);
        assert_eq!(shown, post.replace("rlkey=xyz", "rlkey=[hidden]"));
        for text in ["Reply", "Like & share", "Delete", "Show more"] {
            let line = crate::ax::line_of(post, text);
            assert!(line.is_some() && line == crate::ax::line_of(&shown, text));
        }
        assert_eq!(
            hide_keys("https://a.example/f?resourcekey=0-abc Pay now"),
            "https://a.example/f?resourcekey=[hidden] Pay now"
        );
    }

    #[test]
    fn tokens_are_hidden_in_any_address_on_screen() {
        for name in [
            "code",
            "verificationCode",
            "oobCode",
            "authCode",
            "accessKey",
            "jwt",
            "verificationcode",
            "otpcode",
            "authorizationcode",
            "id_token",
            "X-Amz-Signature",
        ] {
            let shown = hide_params(&format!("https://a.example/cb?{name}=SeCrEt12&lang=ko"));
            assert!(
                !shown.contains("SeCrEt12") && shown.contains("lang=ko"),
                "{shown}"
            );
        }
        for plain in [
            "https://shop.example/s?keyword=lamp&author=kim",
            "2 + 2 = 4?",
            "a=b",
        ] {
            assert_eq!(hide_params(plain), plain);
        }
    }

    #[test]
    fn a_token_in_the_path_of_an_address_is_hidden() {
        for (address, shown) in [
            (
                "https://a.example/reset/AbCdEf123456",
                "https://a.example/reset/[hidden]",
            ),
            (
                "a.example/reset/AbCdEf123456?lang=ko",
                "a.example/reset/[hidden]?lang=ko",
            ),
            (
                "https://a.example/reset/AbCdEf/edit",
                "https://a.example/reset/[hidden]/edit",
            ),
            (
                "https://a.example/reset-password/dGhpcyBpcyBh",
                "https://a.example/reset-password/[hidden]",
            ),
            (
                "https://a.example/password/new/0f8fad5b-d9cb-469f-a165-70867728950e",
                "https://a.example/password/new/[hidden]",
            ),
            (
                "https://a.example/users/confirm/9f86d081884c7d65",
                "https://a.example/users/confirm/[hidden]",
            ),
            (
                "https://a.example/verify/482915",
                "https://a.example/verify/[hidden]",
            ),
            (
                "https://a.example/magic-link/xY7-pQ_9zL2k",
                "https://a.example/magic-link/[hidden]",
            ),
            (
                "https://a.example/reset/AbC%2B123xy%3D",
                "https://a.example/reset/[hidden]%3D",
            ),
            (
                "https://hooks.slack.com/services/T024BE7LD/B024BE7LH/a1B2c3D4e5F6",
                "https://hooks.slack.com/services/[hidden]/[hidden]/[hidden]",
            ),
            (
                "https://a.example/api/webhooks/77/aB3_xYz-90Qw",
                "https://a.example/api/webhooks/77/[hidden]",
            ),
            (
                "https://a.example/u/eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxMjM0In0.c2lnbmF0dXJl",
                "https://a.example/u/[hidden]",
            ),
            (
                "https://a.example/home;jsessionid=1A2B3C4D?x=1",
                "https://a.example/home;jsessionid=[hidden]?x=1",
            ),
            (
                "https://kim:hunter2@a.example/x",
                "https://kim:[hidden]@a.example/x",
            ),
            (
                "postgres://app:S3cret@db.example:5432/main",
                "postgres://app:[hidden]@db.example:5432/main",
            ),
            (
                "https://ghp_NotAReal0Token1@git.example/x.git",
                "https://[hidden]@git.example/x.git",
            ),
            (
                "Open https://a.example/reset/AbCdEf123456, then sign in",
                "Open https://a.example/reset/[hidden], then sign in",
            ),
            (
                "(https://a.example/reset/AbCdEf123456).",
                "(https://a.example/reset/[hidden]).",
            ),
            (
                "주소는 https://a.example/reset/AbCdEf123456입니다",
                "주소는 https://a.example/reset/[hidden]입니다",
            ),
            (
                "http://localhost:3000/reset/AbCdEf123456",
                "http://localhost:3000/reset/[hidden]",
            ),
            (
                "a.example/login/x?next=/b/reset/AbCdEf123456#top",
                "a.example/login/x?next=/b/reset/[hidden]#top",
            ),
        ] {
            assert_eq!(hide_keys(address), shown, "{address}");
        }
    }

    #[test]
    fn a_secret_is_hidden_in_the_shapes_links_really_have() {
        for (address, shown) in [
            (
                "a.example/reset/AbCdEf123456?next=https://b.example/home",
                "a.example/reset/[hidden]?next=https://b.example/home",
            ),
            (
                "app.example/verify/482915?return=https://app.example/home",
                "app.example/verify/[hidden]?return=https://app.example/home",
            ),
            (
                "[a.example/reset/AbCdEf123456](https://a.example/reset/AbCdEf123456)",
                "[a.example/reset/[hidden]](https://a.example/reset/[hidden])",
            ),
            (
                "hooks.slack.com/services/T024BE7LD/B024BE7LH/a1B2c3D4e5F6|https://x.example",
                "hooks.slack.com/services/[hidden]/[hidden]/[hidden]|https://x.example",
            ),
            (
                "https://a.example/activate/InRpbUBhLmV4YW1wbGUi:1tPZ3k:Qk7r2nS_xH0a9b8c7d6e5f4g3h2/",
                "https://a.example/activate/[hidden]/",
            ),
            (
                "https://a.example/activate/kim:1tPZ3k:Qk7r2nS_xH0a9b8c7d6e5f4g3h2/",
                "https://a.example/activate/[hidden]/",
            ),
            (
                "https://a.example/reset/AbCd$Ef123456",
                "https://a.example/reset/[hidden]",
            ),
            (
                "https://a.example/reset/AbCdEf,GhIj123456",
                "https://a.example/reset/[hidden]",
            ),
            (
                "https://a.example/verify/login/482915",
                "https://a.example/verify/login/[hidden]",
            ),
            (
                "https://a.example/otp/confirm/482915",
                "https://a.example/otp/confirm/[hidden]",
            ),
            (
                "https://a.example/confirm/482915",
                "https://a.example/confirm/[hidden]",
            ),
            (
                "https://a.example/verify/123456789012",
                "https://a.example/verify/[hidden]",
            ),
            (
                "https://nam02.safelinks.protection.outlook.com/?url=https%3A%2F%2Fa.example%2Freset-password%3Ftoken%3DAbCdEf123456&data=05",
                "https://nam02.safelinks.protection.outlook.com/?url=https%3A%2F%2Fa.example%2Freset-password%3Ftoken%3D[hidden]&data=05",
            ),
            (
                "https://a.example/in?continue=https%3A%2F%2Fa.example%2Fcb%3Fcode%3DAbCdEf123456%26lang%3Dko",
                "https://a.example/in?continue=https%3A%2F%2Fa.example%2Fcb%3Fcode%3D[hidden]%26lang%3Dko",
            ),
            (
                "https://a.example/r?u=https%253A%252F%252Fa.example%252Freset%252FAbCdEf123456",
                "https://a.example/r?u=https%253A%252F%252Fa.example%252Freset%252F[hidden]",
            ),
            (
                "https://a.example/resetpassword/AbCdEf123456",
                "https://a.example/resetpassword/[hidden]",
            ),
            (
                "https://a.example/verifyemail/AbCdEf123456",
                "https://a.example/verifyemail/[hidden]",
            ),
            (
                "https://a.example/invite/AbCdEf123456",
                "https://a.example/invite/[hidden]",
            ),
            (
                "https://api.telegram.org/bot123456789:AANotAReal0Token_1OnlyForThisTest-2/getUpdates",
                "https://api.telegram.org/[hidden]/getUpdates",
            ),
            (
                "https://HOOKS.SLACK.COM/services/T024BE7LD/B024BE7LH/a1B2c3D4e5F6",
                "https://HOOKS.SLACK.COM/services/[hidden]/[hidden]/[hidden]",
            ),
            (
                "https://a.example/reset?t=AbCdEf123456",
                "https://a.example/reset?t=[hidden]",
            ),
            (
                "https://a.example/verify?c=482915",
                "https://a.example/verify?c=[hidden]",
            ),
            (
                "https://a.example/acs?SAMLResponse=PHNhbWw%2B&RelayState=home",
                "https://a.example/acs?SAMLResponse=[hidden]&RelayState=home",
            ),
            (
                r#"{"home":"https://a.example/","db":"postgres://app:hunter2@db.example/main"}"#,
                r#"{"home":"https://a.example/","db":"postgres://app:[hidden]@db.example/main"}"#,
            ),
            (
                "https://a.example/lnk/https://kim:hunter2@b.example/",
                "https://a.example/lnk/https://kim:[hidden]@b.example/",
            ),
            (
                "intranet:8080/reset/AbCdEf123456",
                "intranet:8080/reset/[hidden]",
            ),
            ("[::1]:3000/reset/AbCdEf123456", "[::1]:3000/reset/[hidden]"),
            (
                "//a.example/reset/AbCdEf123456",
                "//a.example/reset/[hidden]",
            ),
            (
                "https://a.example/raw/ghp_NotAReal0Token1OnlyForThisTest23456",
                "https://a.example/raw/[hidden]",
            ),
            (
                "https://a.example/reset/TiEyJSoCLOqSUCJTAkdA",
                "https://a.example/reset/[hidden]",
            ),
            (
                "https://a.example/reset/mANYUnhw",
                "https://a.example/reset/[hidden]",
            ),
            (
                "postgres://app:AbC%2FdEf123%3D@db.example:5432/main",
                "postgres://app:[hidden]@db.example:5432/main",
            ),
            (
                "postgresql://app:p/ssw0rd#Zx9@db.example/main?ssl=true",
                "postgresql://app:[hidden]@db.example/main?ssl=true",
            ),
            (
                "rediss://:AbCdEf0123456789AbCdEf0123456789=@name.example:6380/0",
                "rediss://:[hidden]@name.example:6380/0",
            ),
            (
                "https://kim:p%23ssw0rd@nas.example/dav",
                "https://kim:[hidden]@nas.example/dav",
            ),
            (
                "https://AbCdEf123456GhIjKl:X@acme.example/api/v2/tickets",
                "https://[hidden]@acme.example/api/v2/tickets",
            ),
            (
                "https://a.example/reset/\u{200b}AbCd\u{200b}Ef123456",
                "https://a.example/reset/[hidden]",
            ),
            (
                "\u{200e}a.example/reset/AbCdEf123456",
                "\u{200e}a.example/reset/[hidden]",
            ),
            (
                "重置密码：a.example/reset/AbCdEf123456，请点击",
                "重置密码：a.example/reset/[hidden]，请点击",
            ),
            (
                r#"{"url":"https:\/\/a.example\/reset\/AbCdEf123456"}"#,
                r#"{"url":"https:\/\/a.example\/reset\/[hidden]"}"#,
            ),
            (
                r#"{"url":"https://a.example/cb?state=x\u0026code=AbCdEf123456"}"#,
                r#"{"url":"https://a.example/cb?state=x\u0026code=[hidden]"#,
            ),
            (
                "https://calendar.example/ical/kim%40a.example/private-9f86d081884c7d659a2feaa0c55ad015/basic.ics",
                "https://calendar.example/ical/kim%40a.example/[hidden]/basic.ics",
            ),
            (
                "https://a.example/cat.jpg?verify=1484063787-9JQB8vP1z0yc5DEBnH6JGWM3m&w=200",
                "https://a.example/cat.jpg?verify=[hidden]&w=200",
            ),
            (
                "https://a.example/비밀번호-재설정/AbCdEf123456",
                "https://a.example/비밀번호-재설정/[hidden]",
            ),
            (
                "https://a.example/x?비밀번호=hunter2&lang=ko",
                "https://a.example/x?비밀번호=[hidden]&lang=ko",
            ),
            (
                "링크:a.example/reset/AbCdEf123456",
                "링크:a.example/reset/[hidden]",
            ),
            (
                "https://app.example/#reset/AbCdEf123456",
                "https://app.example/#reset/[hidden]",
            ),
            (
                "https://app.example/index.php?r=reset/AbCdEf123456",
                "https://app.example/index.php?r=reset/[hidden]",
            ),
            (
                "https://a.example/reset?next=/home/a/b&t=AbCdEf123456",
                "https://a.example/reset?next=/home/a/b&t=[hidden]",
            ),
            (
                "https://a.example/verify?continue=https%3A%2F%2Fa.example%2Fhome&c=482915",
                "https://a.example/verify?continue=https%3A%2F%2Fa.example%2Fhome&c=[hidden]",
            ),
            ("myapp://verify/482915", "myapp://verify/[hidden]"),
            (
                "https://verify.example/AbCdEf123456",
                "https://verify.example/[hidden]",
            ),
            (
                "https://a.example/activate/BDWP-HQPK",
                "https://a.example/activate/[hidden]",
            ),
            (
                "https://a.example/reset-9f86d081884c7d659a2f",
                "https://a.example/[hidden]",
            ),
            (
                "https://a.example/magic-link#3f9c1b2d4e5f60718293a4b5c6d7e8f9:a2ltQGEuZXhhbXBsZQ==",
                "https://a.example/magic-link#[hidden]==",
            ),
            (
                "https://share.example/s#AbCdEf123456GhIjKlAbCdEf123456GhIjKl",
                "https://share.example/s#[hidden]",
            ),
            (
                "GET /reset/AbCdEf123456 HTTP/1.1",
                "GET /reset/[hidden] HTTP/1.1",
            ),
            (
                "webcal://p12.example/published/2/MTIzNDU2Nzg5MDEyMzQ1NpAbCdEf",
                "webcal://p12.example/published/2/[hidden]",
            ),
            (
                "jdbc:postgresql://db.example:5432/main?user=kim@a.example&password=hunter2",
                "jdbc:postgresql://db.example:5432/main?user=kim@a.example&password=[hidden]",
            ),
            (
                "smtps://smtp.example:465?username=kim@a.example&password=hunter2",
                "smtps://smtp.example:465?username=kim@a.example&password=[hidden]",
            ),
            (
                "jdbc:sqlserver://db.example:1433;database=db;user=kim@my;password=hunter2;encrypt=true",
                "jdbc:sqlserver://db.example:1433;database=db;user=kim@my;password=[hidden];encrypt=true",
            ),
            (
                "https://a.example/reset/?t=AbCdEf123456",
                "https://a.example/reset/?t=[hidden]",
            ),
            (
                "https://a.example/reset-password/new?t=AbCdEf123456",
                "https://a.example/reset-password/new?t=[hidden]",
            ),
            (
                "https://a.example/reset.php?t=AbCdEf123456",
                "https://a.example/reset.php?t=[hidden]",
            ),
            (
                "https://a.example/verify/email?c=482915",
                "https://a.example/verify/email?c=[hidden]",
            ),
            (
                "https://a.example/2fa/sms/482915",
                "https://a.example/2fa/sms/[hidden]",
            ),
            (
                "https://b.example/home,https://a.example/reset?lang=ko&t=AbCdEf123456",
                "https://b.example/home,https://a.example/reset?lang=ko&t=[hidden]",
            ),
            (
                "https://a.example/reset?t=AbCdEf123456%3D%3D",
                "https://a.example/reset?t=[hidden]%3D%3D",
            ),
            (
                "https://a.example/reset?t=AbCdEf123456==",
                "https://a.example/reset?t=[hidden]==",
            ),
            (
                "https://defend.example/v2/url?u=https-3A__a.example_reset-3Ftoken-3DAbCdEf123456&d=x",
                "https://defend.example/v2/url?u=[hidden]&d=x",
            ),
            (
                "https://a.example/login/482915",
                "https://a.example/login/[hidden]",
            ),
            (
                "kim:hunter2@db.example:5432/main",
                "kim:[hidden]@db.example:5432/main",
            ),
            (
                "https://bot.example/123456789:AANotAReal0Token_1OnlyForThisTest-2",
                "https://bot.example/[hidden]",
            ),
        ] {
            assert_eq!(hide_keys(address), shown, "{address}");
        }
    }

    #[test]
    fn an_address_without_a_secret_stays_whole() {
        for plain in [
            "https://accounts.google.com/v3/signin/identifier?continue=https%3A%2F%2Fwww.youtube.com%2Fsignin&hl=ko",
            "https://id.example/nidlogin.login?mode=form&url=https://www.b.example/",
            "https://shop.example/login?next=https%3A%2F%2Fwww.evil.example%2Fhome",
            "https://a.example/auth/sign-in",
            "https://a.example/auth/login.php",
            "https://a.example/login/index.html",
            "https://a.example/login/my-team",
            "https://a.example/account/password/edit.html",
            "https://a.example/docs/webhooks/best-practices.html",
            "https://a.example/reset-password/step-by-step",
            "https://a.example/code/index.ts",
            "https://www.npmjs.com/package/oauth2/v/my-lib.js",
            "https://docs.rs/oauth2/4.4.2/oauth2/struct.AuthUrl.html",
            "https://login.example/index.html",
            "https://a.example/presets/AbCdEf123456",
            "https://a.example/login?utm_source=newsletter&utm_campaign=winter",
            "https://a.example/search?hash=plunge&access=read&share=1",
            "docker://registry.example:5000/team/app@sha256:9f86d081884c7d65",
            "https://a.example/windows/reset-your-pc-0ef73740-b927-549b-b7c9-e6f2b48d275e",
            "https://a.example/team/Key-results-0123456789abcdef9999456789abcdef",
            "https://a.example/@kim/password-managers-compared-9f86d081884c",
            "https://a.example/e/secret-santa-party-tickets-1234567890",
            "https://a.example/pin/1234567890123456780/",
            "https://a.example/login?error=INVALID",
            "https://a.example/signin/KAKAO",
            "https://a.example/ICD10CM/Codes/E00-E89/E08-E13/E11-/E11.9",
            "https://login.example/oauth2/authorize?client_id=4765445b-32c6-49b0-83e6-1d93765276ca",
            "\u{e000} Payment failed",
            "https://maps.example/place/Key+West/@24.5625566,-81.8157815,13z",
            "https://shop.example/Command-Large-Utility-Hooks/dp/B073XR4X72",
            "https://apps.example/us/app/bitwarden-password-manager/id1137397744",
            "https://git.example/me/claude-code/actions/runs/20480738823",
            "https://news.example/r/ClaudeCode/comments/1pabcde/how_do_you_use_it/",
            "https://a.example/auth/clients?project=invented-name-412345",
            "https://a.example/docs/auth/bcrypt",
            "https://a.example/login/datenschutzgrundverordnung",
            "https://a.example/codes/california/2024/",
            "https://a.example/verify/2026/report",
            "mailto:support@a.example?subject=Help%20me",
            "이메일:kim@a.example/전화:02-123-4567",
            "https://git.example/x/y/issues/12#issuecomment-2384761235",
            "https://a.example/verify/EMAIL_ADDRESS",
            "https://a.example/page#customizingprioritizationwithworkers",
            "https://a.example/classes.html#af19fe070a7073df4ecc666b44137c4e5",
            "https://a.example/guide.html#security-iam-policy-S3UnlockBucketPolicy",
            "https://git.example/x/y/pull/39271/files#diff-2ae382eb5bbc830a6b884b8a6ba5d95fR1171",
            "To:kim@a.example",
            "/Users/kim/keys/readme.txt",
            "https://news.example/2026/12/18/1password-to-ditch-linux-after-a-breach/5317662",
            "https://qa.example/questions/17398931/deflate-with-static-huffman-codes/17415203",
            "https://doc.example/error_codes/E0106.html",
            "https://docs.example/ring/signature/struct.RsaKeyPair.html#method.from_pkcs8",
            "https://git.example/x/password-hashes/actions/workflows/pbkdf2/badge.svg",
            "https://git.example/x/password-hashes/actions?query=workflow%3Apbkdf2",
            "https://git.example/x/y/blob/main/core/auth/signer/AbstractAws4Signer.java#L70",
            "https://lists.example/lkml/CAHk-=wjv+K2fdecBN=dHT96_zQk9w7rkzhg@mail.example/",
            "https://a.example/claim/how-to-claim",
            "https://a.example/team/calendar.ics",
            "https://a.example:8080/find?mail=kim@b.example",
            "myapp://open?user=kim@a.example",
            "git@github.com:me/plunge.git",
            "https://a.example/reset/password",
            "https://a.example/auth/callback",
            "https://a.example/login/kakao",
            "https://a.example/verify/email/step-2",
            "https://a.example/oauth2/v2.0/authorize",
            "https://a.example/login/MyCompanyName",
            "https://a.example/confirm/2026-12-22",
            "https://a.example/sessions/98765432",
            "https://a.example/blog/how-to-reset-your-password",
            "https://a.example/docs/reset-password/internationalization",
            "https://a.example/keynote/AbCd1234EfGh",
            "https://github.com/me/x/commit/0f3a9c1b2d4e5f60718293a4b5c6d7e8f9012345",
            "https://docs.google.com/document/d/1A2b3C4d5E6f7G8h9I0jKlMnOpQr/edit",
            "https://www.notion.so/My-page-0123456789abcdef0123456789abcdef",
            "https://blog.example/a-day-at-the-sea/123456789012",
            "https://youtu.be/AbCdEf12345",
            "https://www.amazon.com/dp/B08N5WRWNW",
            "https://medium.com/@kim/reset-your-day",
            "https://a.example/?m=eyJ0IjoiTWVycnkgQ2hyaXN0bWFzIEhOISIsImIiOiIifQ",
            "https://github.com/me/auth/commit/0f3a9c1b2d4e5f60718293a4b5c6d7e8f9012345",
            "https://github.com/me/auth/blob/main/src/Login2FA.tsx",
            "~/dev/reset/AbCdEf123456",
            "and/or 1/2 km/h 24/7",
            "kim@a.example",
            "12:30/13:30",
        ] {
            assert_eq!(hide_keys(plain), plain);
        }
    }

    #[test]
    fn long_text_takes_time_in_step_with_its_length() {
        let words = |n: usize| "https://a.example/reset/AbCdEf123456 and/or ".repeat(n);
        let one = |n: usize| format!("https://a.example/{}", "reset/AbCdEf123456/".repeat(n));
        let best = |text: String| {
            (0..3)
                .map(|_| {
                    let start = std::time::Instant::now();
                    assert!(!hide_keys(&text).contains("AbCdEf123456"));
                    start.elapsed()
                })
                .min()
                .unwrap()
        };
        let list = |n: usize| "\"https://a.example/reset/AbCdEf123456\",".repeat(n);
        for (short, long) in [
            (words(500), words(4_000)),
            (one(1_000), one(8_000)),
            (list(500), list(4_000)),
        ] {
            let (short, long) = (best(short), best(long));
            assert!(long < short * 48, "8 times the text: {short:?} to {long:?}");
        }
    }

    #[test]
    fn secrets_in_an_address_are_not_printed() {
        let line = page_line(
            "https://a.example/in?user=kim&password=hunter2&next=%2Fhome#access_token=abc.def&x=1",
        );
        assert!(
            !line.contains("hunter2") && !line.contains("abc.def"),
            "{line}"
        );
        assert!(line.starts_with("https://a.example/in?user=kim&"), "{line}");
        assert!(
            line.contains("next=%2Fhome") && line.ends_with("x=1"),
            "{line}"
        );
        let plain = "https://a.example/search?q=pass+the+salt";
        assert_eq!(page_line(plain), plain);
    }
}
