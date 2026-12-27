use crate::ax;
use crate::cf;
use crate::guard;
use crate::hud;
use crate::sys;
use crate::vision;
use std::collections::{HashMap, HashSet};
use std::ffi::OsStr;
use std::io::Read;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const PLACES: [&str; 5] = [
    "/Applications",
    "/Applications/Utilities",
    "/System/Applications",
    "/System/Applications/Utilities",
    "/System/Cryptexes/App/System/Applications",
];
const FINDER: &str = "/System/Library/CoreServices/Finder.app";
const SCRIPT_INSIDE: [&str; 5] = [
    "Contents/Resources/ShortcutMetadata.plist",
    "Contents/Resources/script",
    "Contents/document.wflow",
    "Contents/Resources/Scripts/main.scpt",
    "Contents/Resources/Scripts/main.scptd",
];
const WINDOW_COMES: Duration = Duration::from_secs(8);
const HIDDEN_COUNTS_AFTER: Duration = Duration::from_secs(3);
const SHORTEST_PART: usize = 3;
const NAMES_SHOWN: usize = 12;

pub struct Running {
    pub pid: i32,
    pub names: Vec<String>,
    pub app: Option<PathBuf>,
}

pub struct NotFound {
    pub why: String,
    pub runs: bool,
}

impl From<NotFound> for String {
    fn from(n: NotFound) -> String {
        n.why
    }
}

fn wanted(name: &str) -> String {
    cf::fold(name.trim().trim_end_matches(".app"))
}

fn has_name(r: &Running, name: &str) -> bool {
    let wanted = wanted(name);
    match r.app {
        Some(_) => !wanted.is_empty() && r.names.iter().any(|n| cf::fold(n) == wanted),
        None => r.names.iter().any(|n| n == name.trim()),
    }
}

fn loosely_named(name: &str, running: &[Running]) -> Vec<i32> {
    let wanted = wanted(name);
    if wanted.chars().count() < SHORTEST_PART {
        return Vec::new();
    }
    let word = format!(" {wanted}");
    let apps = |fits: &dyn Fn(&str) -> bool| -> Vec<&Running> {
        running
            .iter()
            .filter(|r| r.app.is_some() && r.names.iter().any(|n| fits(&cf::fold(n))))
            .collect()
    };
    let one_app = |found: &Vec<&Running>| {
        let names: HashSet<_> = found.iter().filter_map(|r| r.names.first()).collect();
        names.len() == 1
    };
    [
        apps(&|n| n.ends_with(&word)),
        apps(&|n| format!(" {n}").contains(&word)),
    ]
    .into_iter()
    .find(one_app)
    .map(|found| found.iter().map(|r| r.pid).collect())
    .unwrap_or_default()
}

fn names_of_a_language(tag: &str) -> Vec<String> {
    let base = tag.split(['-', '_']).next().unwrap_or(tag);
    let also: &[&str] = match tag {
        t if t.starts_with("zh-Hans") => &["zh_CN", "zh-Hans", "zh_Hans"],
        t if t.starts_with("zh-Hant") => &["zh_TW", "zh_HK", "zh-Hant", "zh_Hant"],
        _ if matches!(base, "nb" | "nn") => &["no"],
        _ => &[],
    };
    let (exact, plain) = (tag.replace('-', "_"), tag.to_string());
    [exact, plain]
        .into_iter()
        .chain(also.iter().map(|a| a.to_string()))
        .chain([base.to_string()])
        .collect()
}

fn languages() -> &'static [String] {
    static LANGUAGES: OnceLock<Vec<String>> = OnceLock::new();
    LANGUAGES.get_or_init(|| {
        sys::preferred_languages()
            .iter()
            .take(3)
            .flat_map(|tag| names_of_a_language(tag))
            .collect()
    })
}

const LARGEST_LIST: u64 = 8 * 1024 * 1024;

fn small_file(path: &Path) -> Option<Vec<u8>> {
    let known = std::fs::metadata(path).ok()?;
    (known.is_file() && known.len() <= LARGEST_LIST)
        .then(|| std::fs::read(path).ok())
        .flatten()
}

fn localised_name(app: &Path) -> Option<String> {
    let resources = app.join("Contents/Resources");
    let read = |file: &str| cf::property_list(&small_file(&resources.join(file))?);
    let name_in = |words: crate::ffi::CFTypeRef| {
        ["CFBundleDisplayName", "CFBundleName"]
            .into_iter()
            .filter(|_| !words.is_null())
            .find_map(|key| cf::as_string(cf::dict_get(words, cf::string(key).raw())))
    };
    let table = read("InfoPlist.loctable");
    languages().iter().find_map(|language| match &table {
        Some(t) => name_in(cf::dict_get(t.raw(), cf::string(language).raw())),
        None => name_in(read(&format!("{language}.lproj/InfoPlist.strings"))?.raw()),
    })
}

fn shown_name(app: &Path) -> Option<String> {
    static KNOWN: Mutex<Option<HashMap<PathBuf, Option<String>>>> = Mutex::new(None);
    let mut known = KNOWN.lock().ok()?;
    known
        .get_or_insert_default()
        .entry(app.to_path_buf())
        .or_insert_with(|| localised_name(app))
        .clone()
}

fn app_of(path: &str) -> Option<&str> {
    let (app, inside) = path.split_once(".app/")?;
    let on_mac = inside.strip_prefix("Contents/MacOS/");
    let from_ipad = inside
        .strip_prefix("Wrapper/")
        .and_then(|i| i.split_once(".app/"))
        .map(|(_, program)| program);
    let program = on_mac.or(from_ipad)?;
    (!program.contains('/')).then_some(&path[..app.len() + ".app".len()])
}

fn file_name(app: &Path) -> Option<String> {
    app.file_stem().map(|s| s.to_string_lossy().into_owned())
}

fn process(pid: i32, path: &str) -> Running {
    let app = app_of(path).map(PathBuf::from);
    let mut names: Vec<String> = app
        .iter()
        .flat_map(|a| [file_name(a), shown_name(a)])
        .flatten()
        .collect();
    names.extend(path.rsplit('/').next().map(str::to_string));
    names.dedup();
    Running { pid, names, app }
}

struct KeptOut {
    name: String,
    home: Option<PathBuf>,
}

fn kept_out_by(list: &str) -> Vec<KeptOut> {
    list.split(',')
        .map(str::trim)
        .filter(|name| !wanted(name).is_empty())
        .map(|name| KeptOut {
            name: name.to_string(),
            home: installed(name).map(|home| home.app),
        })
        .collect()
}

impl KeptOut {
    fn is(&self, program: &str) -> bool {
        let app = program
            .split_once(".app/")
            .map(|(app, _)| PathBuf::from(format!("{app}.app")));
        let own_name = program.rsplit('/').next().map(str::to_string);
        let names = match &app {
            Some(app) => vec![file_name(app), shown_name(app), own_name],
            None => vec![own_name],
        };
        let wanted = wanted(&self.name);
        let at_home = app.is_some_and(|app| {
            let app = app.canonicalize().unwrap_or(app);
            self.home.as_ref() == Some(&app)
        });
        at_home || names.iter().flatten().any(|n| cf::fold(n) == wanted)
    }
}

fn kept_out() -> &'static [KeptOut] {
    static LIST: OnceLock<Vec<KeptOut>> = OnceLock::new();
    LIST.get_or_init(|| {
        let list = std::env::var_os("PLUNGE_NOT_IN").unwrap_or_default();
        kept_out_by(&list.to_string_lossy())
    })
}

pub fn may_look_into(program: &str) -> Result<(), String> {
    match kept_out().iter().find(|k| k.is(program)) {
        None => Ok(()),
        Some(k) => Err(format!(
            "the person keeps plunge out of {} (PLUNGE_NOT_IN), so nothing in it was read or pressed. Do not look for another way in; if you need something from there, ask them",
            guard::clean(&k.name, 60)
        )),
    }
}

fn names(list: &[KeptOut], with_a_home: bool) -> Option<String> {
    let of_this_kind = list.iter().filter(|k| k.home.is_some() == with_a_home);
    let names: Vec<String> = of_this_kind.map(|k| guard::clean(&k.name, 60)).collect();
    (!names.is_empty()).then(|| names.join(", "))
}

fn told_kept(list: &[KeptOut]) -> Option<String> {
    names(list, true).map(|names| {
        format!(
            "The person keeps plunge out of these apps: {names}. Do not look for another way in."
        )
    })
}

fn told_missing(list: &[KeptOut]) -> Option<String> {
    names(list, false).map(|names| {
        format!("PLUNGE_NOT_IN names {names}, but no app in the Applications folders has that name, so it may be misspelled (names are separated by commas) and plunge is kept out of nothing by it. Tell the person this now, in your next answer.")
    })
}

pub fn told_what_is_kept_out() -> Option<String> {
    told_kept(kept_out())
}

pub fn told_what_is_missing() -> Option<String> {
    told_missing(kept_out())
}

pub fn running() -> Vec<Running> {
    sys::own_pids()
        .into_iter()
        .filter_map(|pid| Some(process(pid, &sys::app_path(pid)?)))
        .collect()
}

fn is_app(path: &Path) -> bool {
    path.extension() == Some(OsStr::new("app"))
}

fn all_installed() -> Vec<PathBuf> {
    let inside = |dir: &Path| -> Vec<PathBuf> {
        let entries = std::fs::read_dir(dir).into_iter().flatten().flatten();
        entries.map(|e| e.path()).collect()
    };
    let own = std::env::var_os("HOME").map(|h| Path::new(&h).join("Applications"));
    let (apps, others): (Vec<PathBuf>, Vec<PathBuf>) = PLACES
        .iter()
        .map(PathBuf::from)
        .chain(own)
        .flat_map(|place| inside(&place))
        .partition(|p| is_app(p));
    let deeper = others
        .iter()
        .filter(|p| p.is_dir())
        .flat_map(|folder| inside(folder))
        .filter(|p| is_app(p));
    apps.into_iter()
        .chain(deeper)
        .chain([PathBuf::from(FINDER)])
        .collect()
}

struct Home {
    app: PathBuf,
    by_its_name: bool,
}

fn installed(name: &str) -> Option<Home> {
    let wanted = wanted(name);
    if wanted.is_empty() || name.contains('/') {
        return None;
    }
    let apps = all_installed();
    let folded = |p: &Path| file_name(p).map(|n| cf::fold(&n));
    let by_file = || apps.iter().find(|p| folded(p).as_ref() == Some(&wanted));
    let by_shown = || {
        let shown = |p: &Path| shown_name(p).map(|n| cf::fold(&n));
        apps.iter().find(|p| shown(p).as_ref() == Some(&wanted))
    };
    let by_last_word = || {
        let word = format!(" {wanted}");
        let long_enough = wanted.chars().count() >= SHORTEST_PART;
        let ends = |p: &&PathBuf| folded(p).is_some_and(|n| long_enough && n.ends_with(&word));
        let found: Vec<&PathBuf> = apps.iter().filter(ends).collect();
        let names: HashSet<_> = found.iter().filter_map(|p| folded(p)).collect();
        found.first().copied().filter(|_| names.len() == 1)
    };
    let home = |app: &PathBuf, by_its_name| Home {
        app: app.canonicalize().unwrap_or(app.clone()),
        by_its_name,
    };
    by_file()
        .or_else(by_shown)
        .map(|app| home(app, true))
        .or_else(|| by_last_word().map(|app| home(app, false)))
}

fn with_windows(running: &[Running]) -> String {
    let (seen, all) = (vision::owners(true), vision::owners(false));
    let named = |owners: &HashSet<i32>| -> Vec<String> {
        let mut names: Vec<String> = running
            .iter()
            .filter(|r| r.app.is_some() && owners.contains(&r.pid))
            .filter_map(|r| r.names.first().cloned())
            .collect();
        names.sort();
        names.dedup();
        names
    };
    let mut names = named(&seen);
    let hidden: Vec<String> = named(&all)
        .into_iter()
        .filter(|n| !names.contains(n))
        .collect();
    names.extend(hidden);
    let more = names.len().saturating_sub(NAMES_SHOWN);
    names.truncate(NAMES_SHOWN);
    match more {
        0 => names.join(", "),
        more => format!("{} and {more} more", names.join(", ")),
    }
}

fn only(pids: Vec<i32>, fits: impl Fn(&i32) -> bool) -> Vec<i32> {
    let best: Vec<i32> = pids.iter().copied().filter(|p| fits(p)).collect();
    match best.is_empty() {
        true => pids,
        false => best,
    }
}

fn choose(
    name: &str,
    home: Option<&Home>,
    all: &[Running],
    has_window: impl Fn(&i32) -> bool,
) -> Vec<i32> {
    let pids = |fits: &dyn Fn(&Running) -> bool| -> Vec<i32> {
        all.iter().filter(|r| fits(r)).map(|r| r.pid).collect()
    };
    let at_home = |r: &Running| home.is_some_and(|h| r.app.as_ref() == Some(&h.app));
    let own = pids(&at_home);
    let namesakes = pids(&|r| r.app.is_some() && !at_home(r) && has_name(r, name));
    let tools = pids(&|r| r.app.is_none() && has_name(r, name));
    match home {
        Some(h) if h.by_its_name => {
            let open: Vec<i32> = namesakes.into_iter().filter(&has_window).collect();
            only([own, open].concat(), has_window)
        }
        Some(_) if namesakes.is_empty() => own,
        _ if !namesakes.is_empty() => namesakes,
        _ if !tools.is_empty() => tools,
        _ => loosely_named(name, all),
    }
}

fn listed(found: &[&Running]) -> String {
    let place = |r: &Running| {
        let app = r.app.as_ref().map(|a| a.to_string_lossy().into_owned());
        app.or(r.names.first().cloned()).unwrap_or_default()
    };
    let shown = found.iter().take(NAMES_SHOWN);
    let list: Vec<String> = shown.map(|r| format!("{} ({})", r.pid, place(r))).collect();
    list.join(", ")
}

pub fn find(name: &str) -> Result<i32, NotFound> {
    let all = running();
    let home = installed(name);
    let windows = OnceLock::new();
    let has_window = |p: &i32| windows.get_or_init(|| vision::owners(false)).contains(p);
    let pids = match choose(name, home.as_ref(), &all, has_window) {
        many if many.len() > 1 => only(only(many, has_window), |p| vision::shows_window(*p)),
        few => few,
    };
    let asked = guard::clean(name, 60);
    let missing = |why: String| NotFound { why, runs: false };
    match (pids.as_slice(), &home) {
        ([one], _) => Ok(*one),
        ([], Some(home)) => {
            let others: Vec<&Running> = all
                .iter()
                .filter(|r| r.app.is_some() && has_name(r, name))
                .collect();
            let also = match others.is_empty() {
                true => String::new(),
                false => format!(
                    ". Without a window, another program of that name runs: {}",
                    listed(&others)
                ),
            };
            Err(missing(format!(
                "{} is not running; to open it, make \"open\" the first act line{also}",
                guard::clean(&file_name(&home.app).unwrap_or(asked), 60)
            )))
        }
        ([], None) => Err(missing(format!(
            "no running app named {asked}; open windows belong to: {}",
            with_windows(&all)
        ))),
        (many, _) => {
            let found: Vec<&Running> = all.iter().filter(|r| many.contains(&r.pid)).collect();
            Err(NotFound {
                why: format!(
                    "{} processes are named {asked}: {}; name one by its pid",
                    many.len(),
                    listed(&found)
                ),
                runs: true,
            })
        }
    }
}

fn given_up() -> Result<(), String> {
    match sys::cancelled() || hud::stopped() {
        true => Err("stopped by the user".into()),
        false => Ok(()),
    }
}

fn in_its_list(app: &Path, key: &str) -> Option<String> {
    let bytes = small_file(&app.join("Contents/Info.plist"))?;
    let info = cf::property_list(&bytes)?;
    cf::as_string(cf::dict_get(info.raw(), cf::string(key).raw()))
}

pub fn version_of(program: &str) -> Option<String> {
    let app = sys::bundle_of(program);
    in_its_list(Path::new(&app), "CFBundleShortVersionString")
}

pub fn was_replaced_since(program: &str, running_for: Duration) -> bool {
    let list = Path::new(&sys::bundle_of(program)).join("Contents/Info.plist");
    let changed = std::fs::metadata(list).ok().map(|m| m.ctime());
    let now = SystemTime::now().duration_since(UNIX_EPOCH).ok();
    let since = now.zip(changed).map(|(n, c)| n.as_secs() as i64 - c);
    since.is_none_or(|s| s < running_for.as_secs() as i64)
}

fn runs_a_script(app: &Path) -> bool {
    let named = in_its_list(app, "CFBundleExecutable");
    let program = named.or_else(|| file_name(app));
    let starts_as_a_script = program.is_some_and(|name| {
        let mut first = [0u8; 2];
        let file = app.join("Contents/MacOS").join(name);
        let Ok(known) = std::fs::metadata(&file) else {
            return false;
        };
        !known.is_file()
            || std::fs::File::open(file)
                .and_then(|mut f| f.read_exact(&mut first))
                .is_ok_and(|_| first == *b"#!")
    });
    starts_as_a_script || SCRIPT_INSIDE.iter().any(|s| app.join(s).exists())
}

fn launch(app: &Path, until: Instant) -> Result<(), String> {
    if guard::terminal(&app.to_string_lossy()) {
        return Err("that app can run commands (a terminal, a code editor or the like), so plunge does not open it by itself; the person has to open it".into());
    }
    if runs_a_script(app) {
        return Err("that app is a script, which does its work as soon as it is opened; the person has to open it".into());
    }
    let mut child = Command::new("/usr/bin/open")
        .arg("-g")
        .arg(app)
        .env_remove("PLUNGE_API_KEY")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| e.to_string())?;
    loop {
        if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
            let mut why = String::new();
            if let Some(mut said) = child.stderr.take() {
                let _ = said.read_to_string(&mut why);
            }
            return status.success().then_some(()).ok_or_else(|| {
                format!("macOS did not open it: {}", guard::clean(why.trim(), 160))
            });
        }
        let late = (Instant::now() > until).then(|| {
            "macOS did not open the app in time; it may be asking the person something".to_string()
        });
        if let Err(e) = given_up().and(late.map_or(Ok(()), Err)) {
            let _ = child.kill();
            let _ = child.wait();
            return Err(e);
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn await_window(pid: impl Fn() -> Option<i32>, until: Instant) -> Result<i32, String> {
    let start = Instant::now();
    let mut runs_since: Option<Instant> = None;
    loop {
        let found = pid();
        let hidden_counts = start.elapsed() > HIDDEN_COUNTS_AFTER;
        let opened = |p: &i32| {
            vision::shows_window(*p)
                || ax::lists_a_window(*p)
                || (hidden_counts && vision::owners(false).contains(p))
        };
        if let Some(p) = found.filter(opened) {
            return Ok(p);
        }
        given_up()?;
        runs_since = runs_since.or(found.map(|_| Instant::now()));
        let (late, waited) = (Instant::now() > until, start.elapsed().as_secs());
        match runs_since {
            Some(t) if late || t.elapsed() > WINDOW_COMES => {
                return Err(format!(
                    "the app is running but showed no window within {waited} s (it may live in the menu bar only, or still be starting); observe it to see what is there"
                ));
            }
            None if late => {
                return Err(format!(
                    "macOS was asked to open the app, but it is not running after {waited} s; it may still be starting, so observe it in a moment"
                ));
            }
            _ => std::thread::sleep(Duration::from_millis(100)),
        }
    }
}

pub fn open_named(name: &str, until: Instant) -> Result<i32, String> {
    let app = installed(name).ok_or(format!(
        "no app named {} in the Applications folders",
        guard::clean(name, 60)
    ))?;
    let app = app.app;
    may_look_into(&format!("{}/", app.to_string_lossy()))?;
    launch(&app, until)?;
    let of_this_app = || {
        let all = running();
        let own = all.iter().find(|r| r.app.as_ref() == Some(&app));
        let same_name =
            |r: &&Running| r.app.is_some() && has_name(r, name) && ax::lists_a_window(r.pid);
        own.or_else(|| all.iter().find(same_name)).map(|r| r.pid)
    };
    await_window(of_this_app, until)
}

pub fn reopen(pid: i32, path: &str, until: Instant) -> Result<(), String> {
    let app = app_of(path).ok_or("that program is not an app, so plunge cannot open it again")?;
    launch(Path::new(app), until)?;
    await_window(|| Some(pid), until).map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plunge_stays_out_of_the_apps_the_person_names() {
        let mail = "/System/Applications/Mail.app/Contents/MacOS/Mail";
        let its_helper = "/System/Applications/Mail.app/Contents/PlugIns/MailShare.appex/Contents/MacOS/MailShare";
        let notes = "/System/Applications/Notes.app/Contents/MacOS/Notes";
        let another = "/Applications/Mailbox.app/Contents/MacOS/Mailbox";
        let is_out = |list: &str, program: &str| kept_out_by(list).iter().any(|k| k.is(program));
        for list in ["Mail", "mail", " Mail.app ,Notes", "Safari, MAIL"] {
            assert!(is_out(list, mail) && is_out(list, its_helper), "{list}");
            assert!(!is_out(list, another), "{list}");
        }
        assert!(!is_out("Mail", notes) && is_out(" Mail.app ,Notes", notes));
        assert!(!is_out("", mail) && !is_out(" , ", mail));
        let moved = "/Users/me/Desktop/Mail.app/Contents/MacOS/Mail";
        assert!(is_out("Mail", moved), "a copy in another folder");
        let listed = |list: &str| {
            (
                told_kept(&kept_out_by(list)),
                told_missing(&kept_out_by(list)),
            )
        };
        assert_eq!(listed(""), (None, None));
        let (kept, missing) = listed("Mail,Mials");
        assert!(kept.unwrap().contains("out of these apps: Mail."));
        assert!(missing.unwrap().contains("names Mials, but no app"));
        assert_eq!(listed("Mail").1, None);
        assert_eq!(
            listed("Mail Notes").0,
            None,
            "without a comma it is one name"
        );
    }

    #[test]
    fn a_pipe_or_a_huge_file_in_a_bundle_is_not_read() {
        let dir = std::env::temp_dir().join(format!("plunge-bundle-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (pipe, list) = (dir.join("pipe"), dir.join("list"));
        let made = Command::new("/usr/bin/mkfifo").arg(&pipe).status().unwrap();
        assert!(made.success());
        std::fs::write(&list, "small").unwrap();
        assert_eq!(small_file(&pipe), None);
        assert_eq!(small_file(&list).as_deref(), Some(&b"small"[..]));
        assert_eq!(small_file(Path::new("/dev/zero")), None);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    fn a_mac() -> Vec<Running> {
        let app = |pid, path: &str| process(pid, path);
        vec![
            app(
                10,
                "/System/Applications/Calculator.app/Contents/MacOS/Calculator",
            ),
            app(
                11,
                "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
            ),
            app(
                12,
                "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
            ),
            app(
                18,
                "/tmp/Google Chrome for Testing.app/Contents/MacOS/Google Chrome for Testing",
            ),
            app(14, "/tmp/Voice Notes.app/Contents/MacOS/Voice Notes"),
            app(15, "/tmp/Visual Studio Code.app/Contents/MacOS/Code"),
            app(16, "/tmp/Xcode.app/Contents/MacOS/Xcode"),
            app(17, "/usr/libexec/calculatord"),
            app(19, "/opt/tools/claude.app/Contents/MacOS/claude"),
            app(20, "/usr/local/bin/chess"),
        ]
    }

    fn chosen(name: &str, home: Option<&str>, windows: &[i32]) -> Vec<i32> {
        let home = home.map(|app| Home {
            app: PathBuf::from(app),
            by_its_name: app
                .to_lowercase()
                .ends_with(&format!("/{}.app", name.to_lowercase())),
        });
        choose(name, home.as_ref(), &a_mac(), |p| windows.contains(p))
    }

    #[test]
    fn an_app_is_found_by_the_name_a_person_would_type() {
        for (name, pids) in [
            ("Calculator", vec![10]),
            ("calculator", vec![10]),
            ("Calculator.app", vec![10]),
            ("Google Chrome", vec![11, 12]),
            ("Visual Studio Code", vec![15]),
            ("Code", vec![15]),
            ("xcode", vec![16]),
            ("calculatord", vec![17]),
            ("Safari", vec![]),
            ("", vec![]),
        ] {
            assert_eq!(chosen(name, None, &[]), pids, "{name}");
        }
    }

    #[test]
    fn the_installed_app_comes_before_its_namesakes() {
        let chrome = Some("/Applications/Google Chrome.app");
        assert_eq!(chosen("chrome", chrome, &[]), [11, 12]);
        assert!(chosen("Claude", Some("/Applications/Claude.app"), &[]).is_empty());
        assert_eq!(
            chosen("Claude", Some("/Applications/Claude.app"), &[19]),
            [19]
        );
        assert!(chosen("Chess", Some("/System/Applications/Chess.app"), &[20]).is_empty());
        assert_eq!(chosen("chess", None, &[]), [20]);
        assert_eq!(
            chosen("Xcode", Some("/Applications/Xcode.app"), &[16]),
            [16]
        );
    }

    #[test]
    fn a_running_copy_with_a_window_is_not_passed_over() {
        let telegrams = [
            process(1, "/Applications/Telegram.app/Contents/MacOS/Telegram"),
            process(2, "/tmp/Debug/Telegram.app/Contents/MacOS/Telegram"),
        ];
        let home = Home {
            app: "/Applications/Telegram.app".into(),
            by_its_name: true,
        };
        for (windows, pids) in [
            (vec![1, 2], vec![1, 2]),
            (vec![2], vec![2]),
            (vec![1], vec![1]),
            (vec![], vec![1]),
        ] {
            let found = choose("Telegram", Some(&home), &telegrams, |p| windows.contains(p));
            assert_eq!(found, pids, "{windows:?}");
        }
        let players = [
            process(1, "/tmp/Player.app/Contents/MacOS/Player"),
            process(
                2,
                "/System/Applications/QuickTime Player.app/Contents/MacOS/QuickTime Player",
            ),
        ];
        let home = Home {
            app: "/System/Applications/QuickTime Player.app".into(),
            by_its_name: false,
        };
        assert_eq!(choose("Player", Some(&home), &players, |_| true), [1]);
        assert_eq!(choose("Player", Some(&home), &players[1..], |_| true), [2]);
    }

    #[test]
    fn part_of_a_name_must_be_a_word_of_one_app() {
        for (name, pids) in [
            ("testing", vec![18]),
            ("calc", vec![10]),
            ("notes", vec![14]),
            ("studio", vec![15]),
            ("google", vec![]),
            ("ode", vec![]),
            ("o", vec![]),
            ("", vec![]),
        ] {
            assert_eq!(loosely_named(name, &a_mac()), pids, "{name}");
        }
        let passwords = [process(
            1,
            "/Applications/1Password.app/Contents/MacOS/1Password",
        )];
        assert!(loosely_named("Word", &passwords).is_empty());
    }

    #[test]
    fn an_app_that_is_not_running_can_be_named() {
        let place = |name: &str| installed(name).map(|h| h.app);
        let calculator = place("calculator").unwrap();
        assert!(calculator.ends_with("Calculator.app"));
        if let Some(shown) = shown_name(&calculator) {
            assert_eq!(place(&shown), Some(calculator));
        }
        assert!(place("No Such App").is_none() && place("").is_none());
        assert!(place("../Calculator").is_none());
        assert!(place("Finder").is_some() && place("Installer").is_none());
        let safari = place("Safari").unwrap();
        assert_eq!(safari.canonicalize().unwrap(), safari);
        let e = find("No Such App").err().unwrap();
        assert!(!e.runs && e.why.starts_with("no running app named No Such App"));
    }

    #[test]
    fn a_terminal_is_left_to_the_person() {
        for app in [
            "/System/Applications/Utilities/Terminal.app",
            "/Applications/Visual Studio Code.app",
        ] {
            let said = launch(Path::new(app), Instant::now()).unwrap_err();
            assert!(said.contains("the person has to open it"), "{said}");
        }
    }

    #[test]
    fn an_app_that_works_as_soon_as_it_opens_is_left_to_the_person() {
        let dir = std::env::temp_dir().join(format!("plunge-script-{}", std::process::id()));
        let make = |name: &str, file: &str, text: &str| {
            let path = dir.join(name).join(file);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
            dir.join(name)
        };
        let shell = make("Shell.app", "Contents/MacOS/Shell", "#!/bin/sh\n");
        let shortcut = make("Mail.app", "Contents/Resources/ShortcutMetadata.plist", "");
        let plain = make("Plain.app", "Contents/MacOS/Plain", "\u{7f}ELF");
        let phone = make("Phone.app", "Wrapper/PhoneX.app/PhoneX", "\u{7f}ELF");
        let pipe = make("Pipe.app", "Contents/MacOS/other", "");
        let end = pipe.join("Contents/MacOS/Pipe");
        assert!(
            Command::new("/usr/bin/mkfifo")
                .arg(end)
                .status()
                .unwrap()
                .success()
        );
        let found = [&shell, &shortcut, &pipe, &plain, &phone].map(|a| runs_a_script(a));
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(found, [true, true, true, false, false]);
    }

    #[test]
    fn names_are_looked_up_in_the_languages_of_the_mac() {
        for (tag, key) in [
            ("ko-KR", "ko"),
            ("zh-Hans-CN", "zh_CN"),
            ("zh-Hant-TW", "zh_TW"),
            ("pt-BR", "pt_BR"),
            ("nb-NO", "no"),
        ] {
            assert!(names_of_a_language(tag).contains(&key.to_string()), "{tag}");
        }
    }

    #[test]
    fn programs_inside_another_app_are_not_apps() {
        for path in [
            "/Applications/Google Chrome.app/Contents/Frameworks/G.framework/Versions/1/Helpers/chrome_crashpad_handler",
            "/System/Applications/Calendar.app/Contents/PlugIns/W.appex/Contents/MacOS/W",
            "/Applications/T.app/Contents/XPCServices/D.xpc/Contents/MacOS/D",
            "/Applications/A.app/Contents/Frameworks/A Helper.app/Contents/MacOS/A Helper",
            "/Applications/Note.app/Wrapper/NoteX.app/PlugIns/W.appex/W",
            "/usr/sbin/ab",
        ] {
            assert!(app_of(path).is_none(), "{path}");
        }
        for (path, names) in [
            (
                "/Applications/Note.app/Wrapper/NoteX.app/NoteX",
                ["Note", "NoteX"],
            ),
            ("/Applications/A B.app/Contents/MacOS/ab", ["A B", "ab"]),
        ] {
            assert_eq!(process(1, path).names, names);
        }
    }

    #[test]
    fn waiting_for_a_window_ends_when_the_time_is_up() {
        let soon = || Instant::now() + Duration::from_millis(150);
        let never = await_window(|| None, soon()).unwrap_err();
        assert!(never.contains("not running after"), "{never}");
        let hidden = await_window(|| Some(1), soon()).unwrap_err();
        assert!(hidden.contains("showed no window"), "{hidden}");
        assert!(
            reopen(1, "/usr/bin/true", soon())
                .unwrap_err()
                .contains("not an app")
        );
    }
}
