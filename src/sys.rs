use std::ffi::{CString, c_char, c_void};
use std::os::fd::AsRawFd;
use std::os::unix::net::UnixStream;
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};

pub static CANCEL: AtomicBool = AtomicBool::new(false);

pub const SIGINT: i32 = 2;
pub const SIGKILL: i32 = 9;
pub const SIGUSR1: i32 = 30;
const SIGHUP: i32 = 1;
const SIGCONT: i32 = 19;
const START_SUSPENDED: i16 = 0x80;
const START_WITHOUT_THE_TERMINAL: i16 = 0x400;
const CS_OPS_STATUS: u32 = 0;
const CS_OPS_CDHASH: u32 = 5;
const CS_OPS_IDENTITY: u32 = 11;
const CS_OPS_TEAM: u32 = 14;
const CS_OPS_CATEGORY: u32 = 17;
const WITHOUT_WAITING: i32 = 1;
const LAST_WORDS: std::time::Duration = std::time::Duration::from_millis(500);
const O_NONBLOCK: i32 = 0x0004;
const O_NOFOLLOW: i32 = 0x0100;
const LONGEST_NOTE: u64 = 1024 * 1024;
const READABLE_BY_ALL: &str = "/";
const FOR_ANY_PROGRAM: [&str; 6] = ["HOME", "LOGNAME", "PATH", "SHELL", "TMPDIR", "USER"];
const SIGTERM: i32 = 15;
const SIGPIPE: i32 = 13;
const SIG_DFL: usize = 0;
pub static ENDING: AtomicBool = AtomicBool::new(false);
static FORWARD_TO: AtomicI32 = AtomicI32::new(0);
static SIGNALS: AtomicI32 = AtomicI32::new(0);
const PATIENT_WITH_SIGNALS: i32 = 3;

const SOL_LOCAL: i32 = 0;
const LOCAL_PEERPID: i32 = 2;
const LOCAL_PEERTOKEN: i32 = 6;
const RTLD_DEFAULT: *mut c_void = -2isize as *mut c_void;
const PATH_MAX_BYTES: usize = 4096;

unsafe extern "C" {
    fn posix_spawnattr_init(attr: *mut *mut c_void) -> i32;
    fn posix_spawnattr_destroy(attr: *mut *mut c_void) -> i32;
    fn posix_spawnattr_setflags(attr: *mut *mut c_void, flags: i16) -> i32;
    fn posix_spawn_file_actions_init(actions: *mut *mut c_void) -> i32;
    fn posix_spawn_file_actions_adddup2(actions: *mut *mut c_void, fd: i32, to: i32) -> i32;
    fn posix_spawn_file_actions_addchdir_np(
        actions: *mut *mut c_void,
        folder: *const c_char,
    ) -> i32;
    fn posix_spawn_file_actions_destroy(actions: *mut *mut c_void) -> i32;
    fn posix_spawn(
        pid: *mut i32,
        path: *const c_char,
        actions: *const *mut c_void,
        attr: *const *mut c_void,
        argv: *const *const c_char,
        envp: *const *const c_char,
    ) -> i32;
    fn waitpid(pid: i32, status: *mut i32, options: i32) -> i32;
    fn getsockopt(fd: i32, level: i32, name: i32, value: *mut c_void, len: *mut u32) -> i32;
    fn proc_pidpath(pid: i32, buf: *mut c_void, size: u32) -> i32;
    fn proc_pidinfo(pid: i32, flavor: i32, arg: u64, buf: *mut c_void, size: i32) -> i32;
    fn proc_listpids(kind: u32, info: u32, buf: *mut c_void, size: i32) -> i32;
    fn proc_pidpath_audittoken(token: *mut [u32; 8], buf: *mut c_void, size: u32) -> i32;
    fn getuid() -> u32;
    fn kill(pid: i32, sig: i32) -> i32;
    fn signal(sig: i32, handler: usize) -> usize;
    fn umask(mask: u16) -> u16;
    fn tcflush(fd: i32, queue: i32) -> i32;
    fn getentropy(buf: *mut c_void, len: usize) -> i32;
    fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
    fn _exit(code: i32) -> !;
    fn sysctlbyname(
        name: *const c_char,
        old: *mut c_void,
        long: *mut usize,
        new: *mut c_void,
        new_long: usize,
    ) -> i32;
    fn sysctl(
        name: *mut i32,
        namelen: u32,
        oldp: *mut c_void,
        oldlenp: *mut usize,
        newp: *mut c_void,
        newlen: usize,
    ) -> i32;
}

unsafe extern "C" {
    static mach_task_self_: u32;
    fn task_set_exception_ports(
        task: u32,
        exceptions: u32,
        port: u32,
        behavior: i32,
        flavor: i32,
    ) -> i32;
}

const EVERY_EXCEPTION: u32 = 0x3ffe;
const NO_PORT: u32 = 0;
const EXCEPTION_DEFAULT: i32 = 1;
#[cfg(target_arch = "aarch64")]
const THREAD_STATE_NONE: i32 = 5;
#[cfg(target_arch = "x86_64")]
const THREAD_STATE_NONE: i32 = 13;

pub fn nobody_waits_for_a_crash() -> bool {
    let cleared = unsafe {
        task_set_exception_ports(
            mach_task_self_,
            EVERY_EXCEPTION,
            NO_PORT,
            EXCEPTION_DEFAULT,
            THREAD_STATE_NONE,
        )
    };
    cleared == 0
}

type Disclaim = unsafe extern "C" fn(*mut *mut c_void, i32) -> i32;
type Csops = unsafe extern "C" fn(i32, u32, *mut c_void, usize) -> i32;

const AS_APP_MARK: &str = "PLUNGE_AS_APP";

pub fn may_respawn_as_app() -> bool {
    packaged() && !own_app() && std::env::var_os(AS_APP_MARK).is_none()
}

pub fn own_app() -> bool {
    let me = std::process::id() as i32;
    let holder = responsible_pid(me);
    let named = |pid| exe_path(pid).is_some_and(|p| p.ends_with("/plunge"));
    holder.is_some_and(|holder| holder == me || named(holder) || same_program(holder, me))
}

fn same_program(pid: i32, other: i32) -> bool {
    let same_name = || signing_name(pid).is_some_and(|name| signing_name(other) == Some(name));
    code_hash(pid).is_some_and(|hash| code_hash(other) == Some(hash)) || same_name()
}

fn kernel_says<const N: usize>(pid: i32, what: u32) -> Option<[u8; N]> {
    let ask = symbol("csops").map(|p| unsafe { std::mem::transmute::<*mut c_void, Csops>(p) })?;
    let mut said = [0u8; N];
    let got = unsafe { ask(pid, what, said.as_mut_ptr().cast(), said.len()) };
    (got == 0).then_some(said)
}

fn kernel_names(pid: i32, what: u32) -> Option<Vec<u8>> {
    const BEFORE_THE_NAME: usize = 8;
    let said = kernel_says::<1024>(pid, what)?;
    let name = said[BEFORE_THE_NAME..].split(|b| *b == 0).next()?;
    (!name.is_empty()).then(|| name.to_vec())
}

fn signing_name(pid: i32) -> Option<Vec<u8>> {
    kernel_names(pid, CS_OPS_IDENTITY)
}

struct DeveloperId {
    team: String,
    name: String,
}

fn developer_id_of(pid: i32) -> Option<DeveloperId> {
    const DEVELOPER_ID_OF_APPLE: u32 = 6;
    const IS_VALID: u32 = 1;
    let number = |what| kernel_says(pid, what).map(u32::from_ne_bytes);
    let is_valid = number(CS_OPS_STATUS)? & IS_VALID != 0;
    let named = |what| String::from_utf8(kernel_names(pid, what)?).ok();
    (is_valid && number(CS_OPS_CATEGORY)? == DEVELOPER_ID_OF_APPLE).then_some(DeveloperId {
        team: named(CS_OPS_TEAM)?,
        name: named(CS_OPS_IDENTITY)?,
    })
}

fn is_a_copy_of_plunge(pid: i32, me: i32) -> bool {
    const OWN_TEAM: &str = "KC564L7GQ8";
    let same_file = code_hash(pid).is_some_and(|hash| code_hash(me) == Some(hash));
    same_file || same_program(pid, me) && from_team(pid, OWN_TEAM)
}

fn started_by() -> Option<i32> {
    const COPIES_OF_PLUNGE_AT_MOST: usize = 3;
    let me = std::process::id() as i32;
    std::iter::successors(parent_of(me), |pid| parent_of(*pid))
        .take(COPIES_OF_PLUNGE_AT_MOST)
        .find(|pid| !is_a_copy_of_plunge(*pid, me))
        .filter(|pid| *pid > 1)
}

fn parent_of(pid: i32) -> Option<i32> {
    const PARENT: usize = 16;
    let info = basic_info(pid)?;
    let parent = i32::from_ne_bytes(info[PARENT..PARENT + 4].try_into().ok()?);
    (parent > 0).then_some(parent)
}

fn basic_info(pid: i32) -> Option<[u8; 136]> {
    const BASIC_INFO: i32 = 3;
    let mut info = [0u8; 136];
    let size = info.len() as i32;
    let got = unsafe { proc_pidinfo(pid, BASIC_INFO, 0, info.as_mut_ptr() as *mut c_void, size) };
    (got == size).then_some(info)
}

pub fn holder_unknown() -> bool {
    let me = std::process::id() as i32;
    responsible_pid(me).is_none_or(|holder| {
        holder != me && (exe_path(holder).is_none() || started_after(holder, me))
    })
}

fn started_after(pid: i32, other: i32) -> bool {
    born_as(pid).zip(born_as(other)).is_none_or(|(a, b)| a > b)
}

fn born_as(pid: i32) -> Option<u64> {
    const UNIQUE_NUMBERS: i32 = 17;
    const ITS_OWN: usize = 16;
    let mut info = [0u8; 56];
    let size = info.len() as i32;
    let into = info.as_mut_ptr() as *mut c_void;
    let got = unsafe { proc_pidinfo(pid, UNIQUE_NUMBERS, 0, into, size) };
    let number = u64::from_ne_bytes(info[ITS_OWN..ITS_OWN + 8].try_into().ok()?);
    (got == size && number > 0).then_some(number)
}

pub fn only_a_person_counts() -> bool {
    own_app() || holder_unknown()
}

pub const OPEN_TO_OTHERS: &str = "nothing was done: here plunge would hold the Accessibility permission itself, but this copy was built without the hardened runtime, so any program on this Mac could run its own code inside it and use that permission without a question. If plunge is on on the permission page, turn it off there. Then either install it with Homebrew or the curl line of the README and turn that copy on, or let plunge start from a terminal that has the permission, with mcp --here";

pub fn open_to_others() -> bool {
    own_app() && !runtime_on()
}

pub const OPENS_THE_ACCESSIBILITY_PAGE: &str =
    "open \"x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility\"";

#[derive(Clone, Copy)]
pub struct PermissionPage {
    pub name: &'static str,
    pub choice: Option<&'static str>,
}

impl PermissionPage {
    pub fn of_this_mac() -> PermissionPage {
        PermissionPage::in_macos(macos_version())
    }

    pub fn in_macos(version: Option<(u32, u32)>) -> PermissionPage {
        let (name, choice) = match version {
            Some(v) if v >= (27, 3) => (
                "System & App Protection Override",
                Some("Override System Protections"),
            ),
            Some(v) if v >= (27, 0) => ("Device Control and Data Access", None),
            _ => ("Accessibility", None),
        };
        PermissionPage { name, choice }
    }

    pub fn told_to_an_agent(self) -> String {
        let choice = self.choice.map(|c| format!(", choosing {c}"));
        format!(
            "in System Settings > Privacy & Security > {}{}; this command opens that page: {OPENS_THE_ACCESSIBILITY_PAGE}",
            self.name,
            choice.unwrap_or_default()
        )
    }
}

fn major_and_minor(said: &str) -> Option<(u32, u32)> {
    let mut parts = said.trim_end_matches('\0').split('.').map(str::parse);
    let major = parts.next()?.ok()?;
    Some((major, parts.next().and_then(Result::ok).unwrap_or(0)))
}

fn macos_version() -> Option<(u32, u32)> {
    let mut said = [0u8; 32];
    let mut long = said.len();
    let got = unsafe {
        sysctlbyname(
            c"kern.osproductversion".as_ptr(),
            said.as_mut_ptr().cast(),
            &mut long,
            std::ptr::null_mut(),
            0,
        )
    };
    let said = said.get(..long).filter(|_| got == 0)?;
    major_and_minor(std::str::from_utf8(said).ok()?)
}

pub fn permission_holder_path() -> Option<String> {
    let me = std::process::id() as i32;
    let path = responsible_pid(me).or(Some(me)).and_then(exe_path)?;
    Some(bundle_of(&path))
}

pub fn permission_holder() -> String {
    permission_holder_path().map_or("the program that started plunge".into(), |p| {
        crate::ax::display_name(&p)
    })
}

pub fn sandboxed() -> bool {
    type Check = unsafe extern "C" fn(i32, *const c_char, i32) -> i32;
    symbol("sandbox_check")
        .map(|p| unsafe { std::mem::transmute::<*mut c_void, Check>(p) })
        .is_some_and(|check| unsafe { check(std::process::id() as i32, std::ptr::null(), 0) != 0 })
}

pub fn end_quietly_when_the_reader_leaves() {
    unsafe { signal(SIGPIPE, SIG_DFL) };
}

pub fn packaged() -> bool {
    std::env::current_exe().is_ok_and(|p| in_bundle(&p))
}

fn in_bundle(exe: &std::path::Path) -> bool {
    std::fs::canonicalize(exe)
        .is_ok_and(|real| real.to_string_lossy().contains(".app/Contents/MacOS/"))
}

struct Start<'a> {
    program: &'a str,
    args: &'a [&'a str],
    env: Vec<CString>,
    fds: &'a [(i32, i32)],
    folder: Option<&'a str>,
    with_its_own_permissions: bool,
    held: bool,
    away_from_the_terminal: bool,
}

impl Start<'_> {
    fn go(self) -> Result<i32, String> {
        let text = |s: &str| CString::new(s).map_err(|e| e.to_string());
        let program = text(self.program)?;
        let folder = self.folder.map(text).transpose()?;
        let args = std::iter::once(Ok(program.clone()))
            .chain(self.args.iter().map(|a| text(a)))
            .collect::<Result<Vec<CString>, String>>()?;
        let pointers = |all: &[CString]| -> Vec<*const c_char> {
            let ends = std::iter::once(std::ptr::null());
            all.iter().map(|c| c.as_ptr()).chain(ends).collect()
        };
        let (argv, envp) = (pointers(&args), pointers(&self.env));
        let disclaim = symbol("responsibility_spawnattrs_setdisclaim")
            .map(|p| unsafe { std::mem::transmute::<*mut c_void, Disclaim>(p) });
        if self.with_its_own_permissions && disclaim.is_none() {
            return Err("this macOS cannot start a program with its own permissions".into());
        }
        let mut attr: *mut c_void = std::ptr::null_mut();
        let mut actions: *mut c_void = std::ptr::null_mut();
        let mut child: i32 = 0;
        let rc = unsafe {
            let mut ready = posix_spawnattr_init(&mut attr);
            ready |= posix_spawn_file_actions_init(&mut actions);
            for (fd, to) in self.fds {
                ready |= posix_spawn_file_actions_adddup2(&mut actions, *fd, *to);
            }
            if let Some(folder) = &folder {
                ready |= posix_spawn_file_actions_addchdir_np(&mut actions, folder.as_ptr());
            }
            let flags = [
                (self.held, START_SUSPENDED),
                (self.away_from_the_terminal, START_WITHOUT_THE_TERMINAL),
            ];
            let flags = flags.iter().filter(|(on, _)| *on).map(|(_, f)| f).sum();
            ready |= posix_spawnattr_setflags(&mut attr, flags);
            if let Some(disclaim) = disclaim.filter(|_| self.with_its_own_permissions) {
                ready |= disclaim(&mut attr, 1);
            }
            let rc = match ready {
                0 => posix_spawn(
                    &mut child,
                    program.as_ptr(),
                    &actions,
                    &attr,
                    argv.as_ptr(),
                    envp.as_ptr(),
                ),
                not_ready => not_ready,
            };
            posix_spawn_file_actions_destroy(&mut actions);
            posix_spawnattr_destroy(&mut attr);
            rc
        };
        match rc {
            0 => Ok(child),
            e => Err(format!("could not start {} (error {e})", self.program)),
        }
    }
}

fn environment_without(names: &[&str]) -> Vec<CString> {
    environment(|name| !names.iter().any(|n| name == n))
}

fn environment(keeps: impl Fn(&std::ffi::OsString) -> bool) -> Vec<CString> {
    std::env::vars_os()
        .filter(|(name, _)| keeps(name))
        .filter_map(|(k, v)| {
            let mut pair = k.into_encoded_bytes();
            pair.push(b'=');
            pair.extend(v.into_encoded_bytes());
            CString::new(pair).ok()
        })
        .collect()
}

pub fn spawn_as_app(args: &[String], stdout: Option<i32>) -> Result<i32, String> {
    let (program, rest) = args.split_first().ok_or("nothing to start")?;
    let rest: Vec<&str> = rest.iter().map(String::as_str).collect();
    let mut env = environment_without(&[AS_APP_MARK]);
    env.extend(CString::new(format!("{AS_APP_MARK}=1")).ok());
    let fds: Vec<(i32, i32)> = stdout.into_iter().map(|fd| (fd, 1)).collect();
    Start {
        program,
        args: &rest,
        env,
        fds: &fds,
        folder: None,
        with_its_own_permissions: true,
        held: false,
        away_from_the_terminal: false,
    }
    .go()
}

pub fn code_hash(pid: i32) -> Option<[u8; 20]> {
    kernel_says(pid, CS_OPS_CDHASH)
}

pub fn start_own_copy(args: &[&str], input: i32, output: i32) -> Result<i32, String> {
    let me = std::process::id() as i32;
    let program = exe_path(me).ok_or("plunge cannot find its own program file")?;
    let nothing = std::fs::File::options()
        .write(true)
        .open("/dev/null")
        .map_err(|e| e.to_string())?;
    let child = Start {
        program: &program,
        args,
        env: environment_without(&["PLUNGE_API_KEY"]),
        fds: &[(input, 0), (output, 1), (nothing.as_raw_fd(), 2)],
        folder: None,
        with_its_own_permissions: false,
        held: true,
        away_from_the_terminal: false,
    }
    .go()?;
    if code_hash(child) != code_hash(me) {
        end_child(child);
        return Err("the program file of plunge was replaced while it was running".into());
    }
    unsafe { kill(child, SIGCONT) };
    Ok(child)
}

pub fn end_soon(pid: i32) {
    if pid > 0 {
        unsafe { kill(pid, SIGKILL) };
    }
}

pub fn end_child(pid: i32) {
    if pid > 0 {
        end_soon(pid);
        wait_child(pid);
    }
}

pub struct StartedAlone(i32);

impl StartedAlone {
    pub fn has_ended(&mut self) -> bool {
        let mut status = 0;
        if self.0 > 0 && unsafe { waitpid(self.0, &mut status, WITHOUT_WAITING) } != 0 {
            self.0 = 0;
        }
        self.0 == 0
    }
}

impl Drop for StartedAlone {
    fn drop(&mut self) {
        end_child(self.0);
    }
}

pub fn start_with_its_own_permissions(
    program: &str,
    args: &[&str],
    is_the_right_one: impl Fn(i32) -> bool,
) -> Result<StartedAlone, String> {
    let nothing = std::fs::File::options()
        .read(true)
        .write(true)
        .open("/dev/null")
        .map_err(|e| e.to_string())?;
    let nowhere = nothing.as_raw_fd();
    let child = Start {
        program,
        args,
        env: environment(|name| FOR_ANY_PROGRAM.iter().any(|n| name == n)),
        fds: &[(nowhere, 0), (nowhere, 1), (nowhere, 2)],
        folder: Some(READABLE_BY_ALL),
        with_its_own_permissions: true,
        held: true,
        away_from_the_terminal: true,
    }
    .go()
    .map(StartedAlone)?;
    if !is_the_right_one(child.0) {
        return Err("its program file is not the one that runs".into());
    }
    unsafe { kill(child.0, SIGCONT) };
    Ok(child)
}

pub fn run_with_its_own_permissions(
    program: &str,
    args: &[&str],
    limit: std::time::Duration,
) -> Option<(i32, Vec<u8>)> {
    let nothing = std::fs::File::options()
        .read(true)
        .write(true)
        .open("/dev/null")
        .ok()?;
    let (from, to) = std::io::pipe().ok()?;
    let child = Start {
        program,
        args,
        env: Vec::new(),
        fds: &[
            (nothing.as_raw_fd(), 0),
            (to.as_raw_fd(), 1),
            (nothing.as_raw_fd(), 2),
        ],
        folder: None,
        with_its_own_permissions: true,
        held: false,
        away_from_the_terminal: true,
    }
    .go()
    .ok()?;
    drop(to);
    let said = heard_from(from);
    let start = std::time::Instant::now();
    let mut status = 0;
    loop {
        match unsafe { waitpid(child, &mut status, WITHOUT_WAITING) } {
            0 if start.elapsed() < limit => {
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            0 => {
                end_child(child);
                return None;
            }
            ended if ended == child => break,
            _ => return None,
        }
    }
    let code = if status & 0x7f == 0 {
        (status >> 8) & 0xff
    } else {
        -1
    };
    Some((code, said.recv_timeout(LAST_WORDS).ok()?))
}

const MOST_HEARD: u64 = 4 * 1024 * 1024;

fn heard_from(from: impl std::io::Read + Send + 'static) -> std::sync::mpsc::Receiver<Vec<u8>> {
    use std::io::Read;
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut out = Vec::new();
        let _ = from.take(MOST_HEARD).read_to_end(&mut out);
        let _ = tx.send(out);
    });
    rx
}

pub fn wait_child(pid: i32) -> i32 {
    let mut status = 0;
    if unsafe { waitpid(pid, &mut status, 0) } != pid {
        return 1;
    }
    match status & 0x7f {
        0 => (status >> 8) & 0xff,
        signal => 128 + signal,
    }
}

pub fn cancelled() -> bool {
    CANCEL.load(Ordering::SeqCst)
}

pub fn uid() -> u32 {
    unsafe { getuid() }
}

pub fn symbol(name: &str) -> Option<*mut c_void> {
    let name = CString::new(name).ok()?;
    let ptr = unsafe { dlsym(RTLD_DEFAULT, name.as_ptr()) };
    (!ptr.is_null()).then_some(ptr)
}

pub fn exe_path(pid: i32) -> Option<String> {
    if pid <= 0 {
        return None;
    }
    let mut buf = vec![0u8; PATH_MAX_BYTES];
    let n = unsafe { proc_pidpath(pid, buf.as_mut_ptr() as *mut c_void, buf.len() as u32) };
    (n > 0).then(|| String::from_utf8_lossy(&buf[..n as usize]).into_owned())
}

const CHROME_PROGRAM: &str = "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome";

fn chrome_home(now: &str, started: impl FnOnce() -> Option<String>) -> Option<String> {
    let own_copy = now.starts_with("/private/var/folders/")
        && now.contains("/X/com.google.Chrome.code_sign_clone/code_sign_clone.")
        && now.ends_with("/Google Chrome.app.bundle/Contents/MacOS/Google Chrome");
    own_copy
        .then(started)
        .flatten()
        .filter(|s| s == CHROME_PROGRAM)
}

type Home = (i32, String, String);

fn or_as_seen_before(
    seen: &mut Vec<Home>,
    (pid, copy): (i32, &str),
    home: Option<String>,
) -> Option<String> {
    let is_it = |(p, c, _): &Home| *p == pid && c == copy;
    if let Some(home) = home {
        seen.retain(|(p, ..)| *p != pid);
        seen.push((pid, copy.to_string(), home));
    }
    seen.iter()
        .find(|h| is_it(h))
        .map(|(.., home)| home.clone())
}

fn home_of_a_copy(pid: i32, now: &str) -> Option<String> {
    static SEEN: std::sync::Mutex<Vec<Home>> = std::sync::Mutex::new(Vec::new());
    let home = chrome_home(now, || started_from(pid));
    match SEEN.lock() {
        Ok(mut seen) => or_as_seen_before(&mut seen, (pid, now), home),
        Err(_) => home,
    }
}

pub fn app_path(pid: i32) -> Option<String> {
    let now = exe_path(pid)?;
    home_of_a_copy(pid, &now)
        .filter(|_| verified_browser(pid) == Some("Google Chrome"))
        .or(Some(now))
}

pub fn still_at(pid: i32, path: &str) -> bool {
    exe_path(pid)
        .is_some_and(|now| now == path || home_of_a_copy(pid, &now).as_deref() == Some(path))
}

fn version_in(helper: &str) -> Option<&str> {
    let (_, after) = helper.split_once(".framework/Versions/")?;
    after.split_once("/Helpers/").map(|(version, _)| version)
}

pub fn version_its_helpers_run(browser: i32) -> Option<String> {
    let is_a_helper = |p: &i32| parent_of(*p) == Some(browser);
    let mut helpers = own_pids()
        .into_iter()
        .filter(is_a_helper)
        .filter_map(exe_path);
    helpers.find_map(|path| version_in(&path).map(String::from))
}

pub fn own_pids() -> Vec<i32> {
    const OF_USER: u32 = 4;
    let mut pids = vec![0i32; 16_384];
    let size = std::mem::size_of_val(pids.as_slice()) as i32;
    let used =
        unsafe { proc_listpids(OF_USER, uid(), pids.as_mut_ptr() as *mut c_void, size) }.max(0);
    pids.truncate(used as usize / std::mem::size_of::<i32>());
    pids.retain(|p| *p > 0);
    pids.sort_unstable();
    pids
}

fn its_file_was_replaced(pid: i32) -> bool {
    use std::os::unix::fs::MetadataExt;
    const FILES_OF_A_PROGRAM: i32 = 8;
    const DEVICE: usize = 96;
    const FILE: usize = 104;
    const ALL: usize = 1272;
    let mut first = [0u8; ALL];
    let buf = first.as_mut_ptr().cast();
    let got = unsafe { proc_pidinfo(pid, FILES_OF_A_PROGRAM, 0, buf, ALL as i32) };
    if got as usize != ALL {
        return false;
    }
    let device = i32::from_ne_bytes(first[DEVICE..DEVICE + 4].try_into().unwrap_or_default());
    let file = u64::from_ne_bytes(first[FILE..FILE + 8].try_into().unwrap_or_default());
    let on_disk = exe_path(pid).and_then(|path| std::fs::metadata(path).ok());
    file != 0 && on_disk.is_none_or(|now| (now.dev() as i32, now.ino()) != (device, file))
}

pub fn age(pid: i32) -> Option<std::time::Duration> {
    const STARTED_AT: usize = 120;
    let info = basic_info(pid)?;
    let started = u64::from_ne_bytes(info[STARTED_AT..STARTED_AT + 8].try_into().ok()?);
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?;
    Some(now.saturating_sub(std::time::Duration::from_secs(started)))
}

pub fn preferred_languages() -> Vec<String> {
    use crate::cf::{self, Cf};
    let (key, any) = (
        cf::string("AppleLanguages"),
        cf::string("kCFPreferencesAnyApplication"),
    );
    let list = Cf::owned(unsafe { CFPreferencesCopyAppValue(key.raw(), any.raw()) });
    list.map(|l| {
        cf::items(l.raw())
            .into_iter()
            .filter_map(cf::as_string)
            .collect()
    })
    .unwrap_or_default()
}

pub fn bundle_of(path: &str) -> String {
    match path.rfind(".app/") {
        Some(i) => path[..i + 4].to_string(),
        None => path.to_string(),
    }
}

pub fn peer_pid(stream: &UnixStream) -> Option<i32> {
    let mut pid: i32 = 0;
    let mut len = std::mem::size_of::<i32>() as u32;
    let rc = unsafe {
        getsockopt(
            stream.as_raw_fd(),
            SOL_LOCAL,
            LOCAL_PEERPID,
            &mut pid as *mut i32 as *mut c_void,
            &mut len,
        )
    };
    (rc == 0 && pid > 0).then_some(pid)
}

pub fn responsible_pid(pid: i32) -> Option<i32> {
    if pid <= 0 {
        return None;
    }
    let f = symbol("responsibility_get_pid_responsible_for_pid")?;
    let f: unsafe extern "C" fn(i32) -> i32 = unsafe { std::mem::transmute(f) };
    let r = unsafe { f(pid) };
    (r > 0).then_some(r)
}

#[derive(PartialEq)]
pub struct Peer {
    pub pid: i32,
    token: [u32; 8],
}

impl Peer {
    pub fn path(&self) -> Option<String> {
        let mut token = self.token;
        let mut buf = vec![0u8; PATH_MAX_BYTES];
        let n = unsafe {
            proc_pidpath_audittoken(
                &mut token,
                buf.as_mut_ptr() as *mut c_void,
                buf.len() as u32,
            )
        };
        (n > 0).then(|| String::from_utf8_lossy(&buf[..n as usize]).into_owned())
    }
}

pub fn peer(stream: &UnixStream) -> Option<Peer> {
    let mut token = [0u32; 8];
    let mut len = std::mem::size_of::<[u32; 8]>() as u32;
    let rc = unsafe {
        getsockopt(
            stream.as_raw_fd(),
            SOL_LOCAL,
            LOCAL_PEERTOKEN,
            token.as_mut_ptr() as *mut c_void,
            &mut len,
        )
    };
    let pid = token[5] as i32;
    (rc == 0 && len as usize == std::mem::size_of::<[u32; 8]>() && pid > 0)
        .then_some(Peer { pid, token })
}

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFPreferencesCopyAppValue(
        key: crate::ffi::CFTypeRef,
        app: crate::ffi::CFTypeRef,
    ) -> crate::ffi::CFTypeRef;
}

#[link(name = "Security", kind = "framework")]
unsafe extern "C" {
    static kSecGuestAttributePid: crate::ffi::CFTypeRef;
    fn SecCodeCopyGuestWithAttributes(
        host: crate::ffi::CFTypeRef,
        attributes: crate::ffi::CFTypeRef,
        flags: u32,
        guest: *mut crate::ffi::CFTypeRef,
    ) -> i32;
    fn SecRequirementCreateWithString(
        text: crate::ffi::CFTypeRef,
        flags: u32,
        requirement: *mut crate::ffi::CFTypeRef,
    ) -> i32;
    fn SecCodeCheckValidity(
        code: crate::ffi::CFTypeRef,
        flags: u32,
        requirement: crate::ffi::CFTypeRef,
    ) -> i32;
    static kSecCodeInfoStatus: crate::ffi::CFTypeRef;
    static kSecCodeInfoIdentifier: crate::ffi::CFTypeRef;
    static kSecCodeInfoCertificates: crate::ffi::CFTypeRef;
    fn SecCertificateCopySubjectSummary(
        certificate: crate::ffi::CFTypeRef,
    ) -> crate::ffi::CFTypeRef;
    fn SecCodeCopySelf(flags: u32, code: *mut crate::ffi::CFTypeRef) -> i32;
    fn SecCodeCopyDesignatedRequirement(
        code: crate::ffi::CFTypeRef,
        flags: u32,
        requirement: *mut crate::ffi::CFTypeRef,
    ) -> i32;
    fn SecStaticCodeCreateWithPath(
        url: crate::ffi::CFTypeRef,
        flags: u32,
        code: *mut crate::ffi::CFTypeRef,
    ) -> i32;
    fn SecStaticCodeCheckValidity(
        code: crate::ffi::CFTypeRef,
        flags: u32,
        requirement: crate::ffi::CFTypeRef,
    ) -> i32;
    fn SecCodeCopySigningInformation(
        code: crate::ffi::CFTypeRef,
        flags: u32,
        info: *mut crate::ffi::CFTypeRef,
    ) -> i32;
}

const GOOGLE: &str = "EQHXZ8M8AV";
const ANTHROPIC: &str = "Q6L2SF6YDW";
const OPENAI: &str = "2DC432GLL2";
const KNOWN_TEAMS: [(&str, &str); 3] = [
    (GOOGLE, "Google"),
    (ANTHROPIC, "Anthropic"),
    (OPENAI, "OpenAI"),
];
const KNOWN_BROWSERS: [(&str, &str); 2] = [
    (
        "Google Chrome",
        "identifier \"com.google.Chrome\" and anchor apple generic and certificate leaf[subject.OU] = \"EQHXZ8M8AV\"",
    ),
    ("Safari", "identifier \"com.apple.Safari\" and anchor apple"),
];

fn guest_code(pid: i32) -> Option<crate::cf::Cf> {
    code_with(unsafe { kSecGuestAttributePid }, &crate::cf::number(pid)?)
}

fn code_with(which: crate::ffi::CFTypeRef, value: &crate::cf::Cf) -> Option<crate::cf::Cf> {
    use crate::cf::{self, Cf};
    let attrs = cf::dict(&[(which, value.raw())])?;
    let mut code: crate::ffi::CFTypeRef = std::ptr::null();
    if unsafe { SecCodeCopyGuestWithAttributes(std::ptr::null(), attrs.raw(), 0, &mut code) } != 0 {
        return None;
    }
    Cf::owned(code)
}

fn meets(code: &crate::cf::Cf, requirement: &str) -> bool {
    use crate::cf::{self, Cf};
    let text = cf::string(requirement);
    let mut out: crate::ffi::CFTypeRef = std::ptr::null();
    if unsafe { SecRequirementCreateWithString(text.raw(), 0, &mut out) } != 0 {
        return false;
    }
    Cf::owned(out).is_some_and(|r| unsafe { SecCodeCheckValidity(code.raw(), 0, r.raw()) } == 0)
}

fn signer_if_its_file_was_replaced(pid: i32) -> Option<DeveloperId> {
    its_file_was_replaced(pid)
        .then(|| developer_id_of(pid))
        .flatten()
}

fn signing_info(code: &crate::cf::Cf, flags: u32) -> Option<crate::cf::Cf> {
    let mut info: crate::ffi::CFTypeRef = std::ptr::null();
    if unsafe { SecCodeCopySigningInformation(code.raw(), flags, &mut info) } != 0 {
        return None;
    }
    crate::cf::Cf::owned(info)
}

pub fn verified_browser(pid: i32) -> Option<&'static str> {
    let is_known = |code| KNOWN_BROWSERS.iter().find(|(_, text)| meets(&code, text));
    let known = guest_code(pid).and_then(is_known);
    let was_updated = || {
        let signer = signer_if_its_file_was_replaced(pid)?;
        (signer.team == GOOGLE && signer.name == CHROMES[0]).then_some(KNOWN_BROWSERS[0].0)
    };
    known.map(|(name, _)| *name).or_else(was_updated)
}

const CHROME_OF_GOOGLE: &str = "(identifier \"com.google.Chrome\" or identifier \"com.google.Chrome.beta\" or identifier \"com.google.Chrome.dev\" or identifier \"com.google.Chrome.canary\") and anchor apple generic and certificate leaf[subject.OU] = \"EQHXZ8M8AV\"";

const CHROMES: [&str; 4] = [
    "com.google.Chrome",
    "com.google.Chrome.beta",
    "com.google.Chrome.dev",
    "com.google.Chrome.canary",
];

pub fn is_a_chrome_of_google(pid: i32) -> bool {
    guest_code(pid).is_some_and(|code| meets(&code, CHROME_OF_GOOGLE))
}

pub fn runs_as_a_chrome_of_google(pid: i32) -> bool {
    let is_one = |s: DeveloperId| s.team == GOOGLE && CHROMES.contains(&s.name.as_str());
    is_a_chrome_of_google(pid) || signer_if_its_file_was_replaced(pid).is_some_and(is_one)
}

const DEVELOPER_ID: &str =
    "anchor apple generic and certificate leaf[field.1.2.840.113635.100.6.1.13]";
const MAC_APP_STORE: &str =
    "anchor apple generic and certificate leaf[field.1.2.840.113635.100.6.1.9]";

struct Starter {
    known: bool,
    asks_nobody: bool,
    shown: Option<String>,
}

fn first_starter() -> &'static Starter {
    const ANTHROPIC_AND_OPENAI: [&str; 2] = [ANTHROPIC, OPENAI];
    static STARTER: std::sync::OnceLock<Starter> = std::sync::OnceLock::new();
    STARTER.get_or_init(|| {
        let pid = started_by();
        let program = pid.and_then(app_path);
        let known = pid.is_some_and(|p| ANTHROPIC_AND_OPENAI.iter().any(|t| from_team(p, t)));
        let args = pid.filter(|_| known).and_then(process_args);
        Starter {
            known,
            asks_nobody: args.is_some_and(|args| asks_nobody(&args)),
            shown: program.map(|path| {
                let signer = pid.and_then(verified_signer);
                format!("{path:?}, {}", crate::say::signed(signer.as_deref()))
            }),
        }
    })
}

pub fn remember_who_started_plunge() {
    first_starter();
}

pub fn started_by_a_known_agent() -> bool {
    first_starter().known
}

pub fn started_by_an_agent_that_asks_nobody() -> bool {
    first_starter().asks_nobody
}

fn asks_nobody(args: &[String]) -> bool {
    const MODE: &str = "--permission-mode";
    const FLAGS: [&str; 3] = [
        "--dangerously-skip-permissions",
        "--dangerously-bypass-approvals-and-sandbox",
        "--yolo",
    ];
    let args = args.iter().skip(1).map(String::as_str);
    let options: Vec<&str> = args.take_while(|a| *a != "--").collect();
    let apart = options.windows(2).filter(|two| two[0] == MODE);
    let joined = options.iter().filter_map(|a| a.strip_prefix(MODE));
    let named = joined.filter_map(|rest| rest.strip_prefix('='));
    let modes: Vec<&str> = apart.map(|two| two[1]).chain(named).collect();
    match modes.is_empty() {
        true => options.iter().any(|a| FLAGS.contains(a)),
        false => modes.iter().all(|m| *m == "bypassPermissions"),
    }
}

pub fn starter() -> Option<String> {
    first_starter().shown.clone()
}

fn from_team(pid: i32, team: &str) -> bool {
    let rule = format!("{DEVELOPER_ID} and certificate leaf[subject.OU] = \"{team}\"");
    guest_code(pid).is_some_and(|code| meets(&code, &rule))
        || signer_if_its_file_was_replaced(pid).is_some_and(|s| s.team == team)
}

pub fn verified_signer(pid: i32) -> Option<String> {
    let was_updated = || {
        let DeveloperId { team, name } = signer_if_its_file_was_replaced(pid)?;
        let (_, company) = KNOWN_TEAMS.iter().find(|(known, _)| *known == team)?;
        let told = format!("{company}, Developer ID team {team} ({name})");
        Some(crate::guard::clean(&told, 120))
    };
    guest_code(pid)
        .and_then(|code| signer_of(&code))
        .or_else(was_updated)
}

fn signer_of(code: &crate::cf::Cf) -> Option<String> {
    use crate::cf::{self, Cf};
    let info = signing_info(code, SIGNING_INFORMATION)?;
    let ident = cf::as_string(cf::dict_get(info.raw(), unsafe { kSecCodeInfoIdentifier }))
        .unwrap_or_default();
    let leaf = cf::items(cf::dict_get(info.raw(), unsafe {
        kSecCodeInfoCertificates
    }))
    .first()
    .and_then(|c| Cf::owned(unsafe { SecCertificateCopySubjectSummary(*c) }))
    .and_then(|s| cf::as_string(s.raw()))
    .unwrap_or_default();
    let who = if meets(code, "anchor apple") {
        "Apple".to_string()
    } else if meets(code, DEVELOPER_ID) {
        leaf
    } else if meets(code, MAC_APP_STORE) {
        "the Mac App Store".to_string()
    } else {
        return None;
    };
    Some(crate::guard::clean(&format!("{who} ({ident})"), 120))
}

pub fn send_signal(pid: i32, sig: i32) -> bool {
    pid > 0 && unsafe { kill(pid, sig) } == 0
}

pub fn kill_group(pgid: i32) {
    if pgid > 0 {
        unsafe { kill(-pgid, SIGKILL) };
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
struct PollFd {
    fd: i32,
    events: i16,
    seen: i16,
}

unsafe extern "C" {
    fn poll(fds: *mut PollFd, n: u32, timeout: i32) -> i32;
}

const POLL_IN: i16 = 1;

pub fn with_input<const N: usize>(
    fds: [i32; N],
    limit: Option<std::time::Duration>,
) -> Option<[bool; N]> {
    let mut all = fds.map(|fd| PollFd {
        fd,
        events: POLL_IN,
        seen: 0,
    });
    let wait = limit.map_or(-1, |l| i32::try_from(l.as_millis()).unwrap_or(i32::MAX));
    let ready = unsafe { poll(all.as_mut_ptr(), N as u32, wait) };
    (ready >= 0).then(|| all.map(|p| p.seen != 0))
}

const NOT_READ_YET: i32 = 1;

pub fn forget_typed_ahead(terminal: i32) {
    unsafe { tcflush(terminal, NOT_READ_YET) };
}

pub fn with_umask<T>(mask: u16, f: impl FnOnce() -> T) -> T {
    let old = unsafe { umask(mask) };
    let out = f();
    unsafe { umask(old) };
    out
}

extern "C" fn stop_requested(_: i32) {
    CANCEL.store(true, Ordering::SeqCst);
}

extern "C" fn ending(sig: i32) {
    if SIGNALS.fetch_add(1, Ordering::SeqCst) >= PATIENT_WITH_SIGNALS {
        unsafe { _exit(128 + sig) }
    }
    ENDING.store(true, Ordering::SeqCst);
    CANCEL.store(true, Ordering::SeqCst);
    let child = FORWARD_TO.load(Ordering::SeqCst);
    if child > 0 {
        unsafe { kill(child, sig) };
    }
}

pub fn end_cleanly_on_signals(child: Option<i32>) {
    if let Some(c) = child {
        FORWARD_TO.store(c, Ordering::SeqCst);
        if ENDING.load(Ordering::SeqCst) {
            unsafe { kill(c, SIGTERM) };
        }
    }
    for sig in [SIGHUP, SIGINT, SIGTERM] {
        unsafe { signal(sig, ending as extern "C" fn(i32) as usize) };
    }
}

pub fn stop_on_usr1() {
    unsafe { signal(SIGUSR1, stop_requested as extern "C" fn(i32) as usize) };
}

pub fn private_dir() -> Result<std::path::PathBuf, String> {
    use std::os::unix::fs::{DirBuilderExt, MetadataExt};
    let home = std::env::var("HOME")
        .ok()
        .filter(|h| h.starts_with('/'))
        .ok_or("HOME is not set to an absolute path")?;
    let dir = std::path::PathBuf::from(home).join(".config/plunge");
    if !dir.exists() {
        std::fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(&dir)
            .map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
    }
    let mut meta = std::fs::symlink_metadata(&dir).map_err(|e| e.to_string())?;
    if meta.is_dir() && meta.uid() == uid() && meta.mode() & 0o077 != 0 {
        let only_me = std::os::unix::fs::PermissionsExt::from_mode(0o700);
        let _ = std::fs::set_permissions(&dir, only_me);
        meta = std::fs::symlink_metadata(&dir).map_err(|e| e.to_string())?;
    }
    if !meta.is_dir() || meta.uid() != uid() || meta.mode() & 0o077 != 0 {
        return Err(format!(
            "{} must be a folder only you can open (chmod 700)",
            dir.display()
        ));
    }
    Ok(dir)
}

pub fn own_file(place: &std::path::Path, how: &mut std::fs::OpenOptions) -> Option<std::fs::File> {
    use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
    let file = how.custom_flags(O_NOFOLLOW | O_NONBLOCK).open(place).ok()?;
    let is_plain = file.metadata().is_ok_and(|m| m.is_file() && m.nlink() == 1);
    is_plain.then_some(file)
}

pub fn read_note(place: &std::path::Path) -> Option<(std::time::SystemTime, String)> {
    use std::io::Read;
    let file = own_file(place, std::fs::File::options().read(true))?;
    let about = file.metadata().ok().filter(|m| m.len() <= LONGEST_NOTE)?;
    let mut text = String::new();
    file.take(LONGEST_NOTE).read_to_string(&mut text).ok()?;
    Some((about.modified().ok()?, text))
}

pub fn write_note(place: &std::path::Path, text: &str) -> std::io::Result<()> {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    let name = place.file_name().unwrap_or_default().to_string_lossy();
    let new = place.with_file_name(format!("new-{}-{name}", std::process::id()));
    let _ = std::fs::remove_file(&new);
    std::fs::File::options()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&new)?
        .write_all(text.as_bytes())?;
    std::fs::rename(&new, place)
}

const LEFT_BY: [(&str, &str); 6] = [
    ("new-", ""),
    ("tree-", ".marks"),
    ("look-", ".jpg"),
    ("voice-", ".wav"),
    ("browser-", ".now"),
    ("browser-", ".next"),
];

fn left_by(file: &str) -> Option<i32> {
    LEFT_BY.iter().find_map(|(start, end)| {
        let middle = file.strip_prefix(start)?.strip_suffix(end)?;
        middle.split('-').next()?.parse().ok()
    })
}

pub fn forget_ended() {
    let files = private_dir().ok().and_then(|d| std::fs::read_dir(d).ok());
    files
        .into_iter()
        .flatten()
        .flatten()
        .filter(|f| {
            left_by(&f.file_name().to_string_lossy()).is_some_and(|pid| exe_path(pid).is_none())
        })
        .for_each(|f| {
            let _ = std::fs::remove_file(f.path());
        });
}

pub fn no_one_guesses() -> Result<String, String> {
    let mut random = [0u8; 16];
    match unsafe { getentropy(random.as_mut_ptr().cast(), random.len()) } {
        0 => Ok(random.iter().map(|b| format!("{b:02x}")).collect()),
        _ => Err("macOS gave no random number".into()),
    }
}

pub fn passing_file(kind: &str, end: &str) -> Result<std::path::PathBuf, String> {
    forget_ended();
    let name = format!("{kind}-{}-{}.{end}", std::process::id(), no_one_guesses()?);
    Ok(private_dir()?.join(name))
}

pub fn run_quiet(
    program: &str,
    args: &[&str],
    limit: std::time::Duration,
) -> Option<(i32, Vec<u8>)> {
    let mut child = std::process::Command::new(program)
        .args(args)
        .env_clear()
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .spawn()
        .ok()?;
    let said = heard_from(child.stdout.take()?);
    let start = std::time::Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if start.elapsed() < limit => {
                std::thread::sleep(std::time::Duration::from_millis(10))
            }
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    };
    Some((
        status.code().unwrap_or(-1),
        said.recv_timeout(LAST_WORDS).ok()?,
    ))
}

pub fn dev_hook(name: &str) -> Option<String> {
    static HARDENED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    match *HARDENED.get_or_init(runtime_on) || only_a_person_counts() {
        true => None,
        false => std::env::var(name).ok(),
    }
}

unsafe extern "C" {
    fn tcgetpgrp(fd: i32) -> i32;
    fn getpgrp() -> i32;
}

pub fn in_users_terminal() -> bool {
    let me = std::process::id() as i32;
    let foreground = unsafe { tcgetpgrp(0) } == unsafe { getpgrp() };
    foreground
        && responsible_pid(me)
            .and_then(exe_path)
            .is_some_and(|p| crate::guard::terminal(&p))
}

const SIGNING_INFORMATION: u32 = 2;
const DYNAMIC_INFORMATION: u32 = 8;
const RUNTIME_FLAG: u32 = 0x10000;

fn made(create: impl FnOnce(*mut crate::ffi::CFTypeRef) -> i32) -> Option<crate::cf::Cf> {
    let mut out: crate::ffi::CFTypeRef = std::ptr::null();
    match create(&mut out) {
        0 => crate::cf::Cf::owned(out),
        _ => None,
    }
}

fn own_code() -> Option<crate::cf::Cf> {
    made(|out| unsafe { SecCodeCopySelf(0, out) })
}

pub fn signed_like_me(file: &std::path::Path) -> bool {
    let same = || {
        let me = own_code()?;
        let rule = made(|out| unsafe { SecCodeCopyDesignatedRequirement(me.raw(), 0, out) })?;
        let url = crate::cf::file_url(&std::fs::canonicalize(file).ok()?)?;
        let other = made(|out| unsafe { SecStaticCodeCreateWithPath(url.raw(), 0, out) })?;
        Some(unsafe { SecStaticCodeCheckValidity(other.raw(), 0, rule.raw()) } == 0)
    };
    same() == Some(true)
}

pub fn runtime_on() -> bool {
    let Some(code) = own_code() else {
        return false;
    };
    signing_info(&code, DYNAMIC_INFORMATION)
        .and_then(|info| {
            crate::cf::number_u32(crate::cf::dict_get(info.raw(), unsafe {
                kSecCodeInfoStatus
            }))
        })
        .is_some_and(|status| status & RUNTIME_FLAG != 0)
}

const ASKS_A_BUSY_MAC: u32 = 6;

fn asked_again<T>(
    mut read: impl FnMut() -> Option<T>,
    may_still_answer: impl Fn() -> bool,
    pause: std::time::Duration,
) -> Option<T> {
    (0..ASKS_A_BUSY_MAC)
        .take_while(|asked| *asked == 0 || may_still_answer())
        .find_map(|asked| {
            std::thread::sleep(pause * asked);
            read()
        })
}

fn launch(pid: i32) -> Option<(String, Vec<String>)> {
    let is_ours_and_runs = || unsafe { kill(pid, 0) } == 0;
    asked_again(
        || read_launch(pid),
        is_ours_and_runs,
        std::time::Duration::from_millis(10),
    )
}

fn read_launch(pid: i32) -> Option<(String, Vec<String>)> {
    let mut argmax_mib = [1i32, 8];
    let mut argmax: i32 = 0;
    let mut len = std::mem::size_of::<i32>();
    if unsafe {
        sysctl(
            argmax_mib.as_mut_ptr(),
            2,
            &mut argmax as *mut i32 as *mut c_void,
            &mut len,
            std::ptr::null_mut(),
            0,
        )
    } != 0
    {
        return None;
    }
    let mut size = argmax.max(4096) as usize;
    let mut buf = vec![0u8; size];
    let mut mib = [1i32, 49, pid];
    if unsafe {
        sysctl(
            mib.as_mut_ptr(),
            3,
            buf.as_mut_ptr() as *mut c_void,
            &mut size,
            std::ptr::null_mut(),
            0,
        )
    } != 0
        || size < 4
    {
        return None;
    }
    let argc = i32::from_ne_bytes(buf[..4].try_into().ok()?).max(0) as usize;
    let rest = &buf[4..size.min(buf.len())];
    let path_end = rest.iter().position(|b| *b == 0)?;
    let program = String::from_utf8_lossy(&rest[..path_end]).into_owned();
    let start = rest[path_end..].iter().position(|b| *b != 0)? + path_end;
    let args: Vec<String> = rest[start..]
        .split(|b| *b == 0)
        .take(argc)
        .map(|a| String::from_utf8_lossy(a).into_owned())
        .collect();
    (args.len() == argc).then_some((program, args))
}

pub fn process_args(pid: i32) -> Option<Vec<String>> {
    launch(pid).map(|(_, args)| args)
}

pub fn started_from(pid: i32) -> Option<String> {
    launch(pid).map(|(program, _)| program)
}

const HARMLESS_BROWSER_ARGS: [&str; 7] = [
    "--no-startup-window",
    "--profile-directory=",
    "--restart",
    "--restore-last-session",
    "--flag-switches-begin",
    "--flag-switches-end",
    "-psn_",
];

pub const STANDARD_BROWSERS: [&str; 3] = [
    "/Applications/Google Chrome.app",
    "/Applications/Safari.app",
    "/System/Volumes/Preboot/Cryptexes/App/System/Applications/Safari.app",
];

fn listening_ports(pid: i32) -> Option<Vec<String>> {
    let pid = pid.to_string();
    let (code, out) = run_quiet(
        "/usr/sbin/lsof",
        &["-a", "-p", &pid, "-iTCP", "-sTCP:LISTEN", "-nP", "-Fn"],
        std::time::Duration::from_secs(2),
    )?;
    let ports: Vec<String> = String::from_utf8_lossy(&out)
        .lines()
        .filter_map(|l| l.strip_prefix('n'))
        .map(str::to_string)
        .collect();
    match (code, ports.is_empty()) {
        (0, _) | (1, true) => Some(ports),
        _ => None,
    }
}

fn safari_pref_on(key: &str) -> bool {
    use crate::cf::{self, Cf};
    let key = cf::string(key);
    let app = cf::string("com.apple.Safari");
    Cf::owned(unsafe { CFPreferencesCopyAppValue(key.raw(), app.raw()) }).is_some_and(|v| {
        let yes = unsafe { crate::ffi::CFEqual(v.raw(), crate::ffi::kCFBooleanTrue) };
        yes || cf::number_u32(v.raw()).is_some_and(|n| n != 0)
    })
}

pub fn browser_risk(pid: i32, browser: &str) -> Option<String> {
    let Some(args) = process_args(pid) else {
        return Some("its launch arguments could not be read".into());
    };
    if let Some(arg) = args
        .iter()
        .skip(1)
        .find(|a| !HARMLESS_BROWSER_ARGS.iter().any(|h| a.starts_with(h)))
    {
        return Some(format!(
            "it was started with the argument {:?}",
            crate::guard::clean(arg, 60)
        ));
    }
    if !app_path(pid).is_some_and(|p| STANDARD_BROWSERS.contains(&bundle_of(&p).as_str())) {
        return Some("it does not run from its standard place in /Applications".into());
    }
    match listening_ports(pid) {
        None => return Some("plunge could not check whether it accepts remote connections".into()),
        Some(ports) if !ports.is_empty() => {
            return Some(format!(
                "it listens for connections on {}, so other programs can control it (remote debugging)",
                crate::guard::clean(&ports.join(", "), 60)
            ));
        }
        Some(_) => {}
    }
    match browser {
        "Safari" if safari_pref_on("AllowJavaScriptFromAppleEvents") => Some(
            "it allows JavaScript from Apple Events, so other programs can run code in its pages"
                .into(),
        ),
        "Safari" if safari_pref_on("AllowRemoteAutomation") => {
            Some("it allows remote automation".into())
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_version_that_runs_stands_in_the_path_of_a_helper() {
        let inside = "/Applications/Google Chrome.app/Contents";
        let helper = "Frameworks/Google Chrome Framework.framework/Versions/159.0.8154.113/Helpers/Google Chrome Helper.app/Contents/MacOS/Google Chrome Helper";
        assert_eq!(
            version_in(&format!("{inside}/{helper}")),
            Some("159.0.8154.113")
        );
        assert_eq!(version_in(&format!("{inside}/MacOS/Google Chrome")), None);
    }

    #[test]
    fn a_program_that_is_only_looked_at_does_not_reach_the_terminal() {
        let look = |args: &[&str]| {
            let limit = std::time::Duration::from_secs(5);
            run_with_its_own_permissions("/bin/sh", args, limit).unwrap()
        };
        let (_, session) = look(&[
            "-c",
            "/bin/ps -o pid=,pgid= -p $$; (: > /dev/tty) 2>/dev/null && echo reached",
        ]);
        let said = String::from_utf8_lossy(&session).into_owned();
        assert!(!said.contains("reached"), "{said}");
        let ids: Vec<&str> = said.split_whitespace().collect();
        assert_eq!(ids[0], ids[1], "it leads a session of its own");
    }

    #[test]
    fn the_program_that_started_plunge_is_found_above_its_own_copies() {
        let me = std::process::id() as i32;
        let above = parent_of(me).unwrap();
        assert_eq!(started_by(), Some(above));
        assert!(born_as(above) < born_as(me));
        let mut child = std::process::Command::new("/bin/sleep")
            .arg("5")
            .spawn()
            .unwrap();
        assert_eq!(parent_of(child.id() as i32), Some(me));
        assert!(!from_team(child.id() as i32, "Q6L2SF6YDW"));
        let _ = child.kill();
        let _ = child.wait();
        assert_eq!(parent_of(1_000_000), None);
    }

    #[test]
    fn the_arguments_of_a_program_are_read_without_its_environment() {
        let mut child = std::process::Command::new("/bin/sleep")
            .arg("7")
            .env("PLUNGE_TEST", "--profile=no")
            .spawn()
            .unwrap();
        let pid = child.id() as i32;
        let start = std::time::Instant::now();
        let shown = || process_args(pid).filter(|a| a.len() == 2);
        while shown().is_none() && start.elapsed().as_secs() < 5 {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let args = shown().unwrap();
        let _ = child.kill();
        let _ = child.wait();
        assert_eq!(args[1], "7");
    }

    fn this_build_is_signed() -> bool {
        let signed = code_hash(std::process::id() as i32).is_some();
        let only_intel_runs_unsigned_code = cfg!(target_arch = "x86_64");
        assert!(signed || only_intel_runs_unsigned_code);
        signed
    }

    #[test]
    fn a_holder_that_started_after_plunge_is_not_the_one_that_started_it() {
        let me = std::process::id() as i32;
        let mut later = std::process::Command::new("/bin/sleep")
            .arg("5")
            .spawn()
            .unwrap();
        let child = later.id() as i32;
        assert!(started_after(child, me) && !started_after(me, child));
        assert!(
            started_after(1_000_000, me),
            "an ended one counts as unknown"
        );
        assert!(
            !started_after(1, me),
            "one of another user, such as the sshd that let the person in, is known too"
        );
        assert_eq!(same_program(me, me), this_build_is_signed());
        assert!(!same_program(child, me) && !same_program(1_000_000, me));
        assert!(signing_name(1).unwrap().starts_with(b"com.apple."));
        let _ = later.kill();
        let _ = later.wait();
    }

    #[test]
    fn whoever_started_plunge_gets_no_handle_on_it_when_something_goes_wrong() {
        assert!(nobody_waits_for_a_crash());
    }

    #[test]
    fn a_copy_of_plunge_runs_only_when_its_code_is_the_same() {
        let me = std::process::id() as i32;
        let mine = std::env::current_exe().unwrap();
        assert_eq!(signed_like_me(&mine), this_build_is_signed());
        assert!(!signed_like_me(std::path::Path::new("/bin/ls")));
        assert!(!signed_like_me(std::path::Path::new("/nowhere/plunge")));
        assert_ne!(code_hash(me), code_hash(1));
        let (theirs, _ours) = std::io::pipe().unwrap();
        let (said, output) = std::io::pipe().unwrap();
        let args = ["--list", "a_copy_of_plunge"];
        let child = start_own_copy(&args, theirs.as_raw_fd(), output.as_raw_fd()).unwrap();
        drop(output);
        let heard = heard_from(said).recv_timeout(std::time::Duration::from_secs(20));
        end_child(child);
        let heard = String::from_utf8(heard.unwrap()).unwrap();
        assert!(heard.contains("a_copy_of_plunge_runs_only"), "{heard}");
    }

    #[test]
    fn a_program_of_someone_else_gets_none_of_our_permissions() {
        let file = std::env::temp_dir().join(format!("plunge-alone-{}", std::process::id()));
        let script = format!("echo $$ > '{}'; sleep 2", file.display());
        let limit = std::time::Duration::from_secs(20);
        let responsible = |start: &dyn Fn()| {
            let _ = std::fs::remove_file(&file);
            start();
            loop {
                let text = std::fs::read_to_string(&file).unwrap_or_default();
                if let Ok(pid) = text.trim().parse::<i32>() {
                    break (pid, responsible_pid(pid));
                }
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
        };
        let (alone, ours) = (script.clone(), script);
        let (pid, by) = responsible(&|| {
            let script = alone.clone();
            std::thread::spawn(move || {
                run_with_its_own_permissions("/bin/sh", &["-c", &script], limit)
            });
        });
        assert_eq!(by, Some(pid), "it answers for itself");
        let (pid, by) = responsible(&|| {
            let script = ours.clone();
            std::thread::spawn(move || run_quiet("/bin/sh", &["-c", &script], limit));
        });
        assert_eq!(by, responsible_pid(std::process::id() as i32), "{pid}");
        let _ = std::fs::remove_file(&file);
        let said = run_with_its_own_permissions("/bin/sh", &["-c", "echo hi; exit 3"], limit);
        assert_eq!(said, Some((3, b"hi\n".to_vec())));
        let start = std::time::Instant::now();
        let limit = std::time::Duration::from_millis(200);
        for run in [run_quiet, run_with_its_own_permissions] {
            assert_eq!(run("/bin/sh", &["-c", "sleep 30"], limit), None);
            assert_eq!(run("/bin/sh", &["-c", "sleep 30 & true"], limit), None);
        }
        assert!(start.elapsed() < std::time::Duration::from_secs(10));
    }

    #[test]
    fn a_browser_is_started_with_none_of_our_permissions_and_little_of_our_environment() {
        let file = std::env::temp_dir().join(format!("plunge-lent-{}", std::process::id()));
        let _ = std::fs::remove_file(&file);
        let at = file.display();
        let script = format!(
            "{{ echo $$; pwd -P; env | cut -d= -f1; }} > '{at}.new'; mv '{at}.new' '{at}'; sleep 20"
        );
        let is_of_apple = |pid| guest_code(pid).is_some_and(|c| meets(&c, "anchor apple"));
        let start_sh = |args: &[&str]| start_with_its_own_permissions("/bin/sh", args, is_of_apple);
        let mut child = start_sh(&["-c", &script]).unwrap();
        let start = std::time::Instant::now();
        let said = loop {
            match std::fs::read_to_string(&file) {
                Ok(text) => break text,
                Err(e) => assert!(start.elapsed().as_secs() < 20, "{e}"),
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        };
        let _ = std::fs::remove_file(&file);
        let mut lines = said.lines();
        let pid: i32 = lines.next().unwrap().parse().unwrap();
        assert_eq!(responsible_pid(pid), Some(pid), "it answers for itself");
        let folder = lines.next().unwrap();
        assert_eq!(
            folder, "/",
            "it may have no right to read the folder of plunge"
        );
        let of_the_shell = ["OLDPWD", "PWD", "SHLVL", "_", "__CF_USER_TEXT_ENCODING"];
        let is_expected =
            |name: &&str| FOR_ANY_PROGRAM.contains(name) || of_the_shell.contains(name);
        let more: Vec<&str> = lines.filter(|name| !is_expected(name)).collect();
        assert!(more.is_empty(), "it was given {more:?}");
        assert!(!child.has_ended());
        drop(child);
        assert_eq!(exe_path(pid), None, "it stays behind");
        let mut quick = start_sh(&["-c", "true"]).unwrap();
        while !quick.has_ended() {
            assert!(start.elapsed().as_secs() < 40);
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert!(quick.has_ended());
    }

    #[test]
    fn a_program_that_is_not_the_right_one_never_runs() {
        let file = std::env::temp_dir().join(format!("plunge-ran-{}", std::process::id()));
        let _ = std::fs::remove_file(&file);
        let script = format!("echo ran > '{}'", file.display());
        let seen = std::cell::Cell::new(0);
        let is_chrome = |pid| {
            seen.set(pid);
            is_a_chrome_of_google(pid)
        };
        let started = start_with_its_own_permissions("/bin/sh", &["-c", &script], is_chrome);
        assert!(started.is_err());
        assert!(seen.get() > 0 && exe_path(seen.get()).is_none(), "it stays");
        std::thread::sleep(std::time::Duration::from_millis(200));
        assert!(!file.exists(), "it ran before it was checked");
    }

    #[test]
    fn a_planted_link_or_pipe_is_neither_followed_nor_waited_for() {
        let dir = std::env::temp_dir().join(format!("plunge-notes-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let at = |name: &str| dir.join(name);
        std::fs::write(at("of-the-person"), "a letter").unwrap();
        std::os::unix::fs::symlink(at("of-the-person"), at("link")).unwrap();
        std::fs::hard_link(at("of-the-person"), at("second-name")).unwrap();
        run_quiet(
            "/usr/bin/mkfifo",
            &[&at("pipe").display().to_string()],
            LAST_WORDS * 20,
        );
        for name in ["link", "second-name", "pipe"] {
            let mut to_add = std::fs::File::options();
            assert!(own_file(&at(name), to_add.append(true)).is_none(), "{name}");
            assert!(read_note(&at(name)).is_none(), "{name}");
            write_note(&at(name), "a note").unwrap();
            assert_eq!(read_note(&at(name)).unwrap().1, "a note", "{name}");
        }
        let letter = std::fs::read_to_string(at("of-the-person")).unwrap();
        let left = std::fs::read_dir(&dir).unwrap().count();
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!((letter.as_str(), left), ("a letter", 4));
    }

    #[test]
    fn files_that_only_pass_through_are_known_by_the_program_that_made_them() {
        assert_eq!(left_by("tree-42.marks"), Some(42));
        assert_eq!(left_by("look-42-00ff.jpg"), Some(42));
        assert_eq!(left_by("voice-42-00ff.wav"), Some(42));
        assert_eq!(left_by("new-42-moved-42"), Some(42));
        for other in [
            "api_key",
            "tree-x.marks",
            "look-42.png",
            "serve.pid",
            "front",
        ] {
            assert_eq!(left_by(other), None, "{other}");
        }
    }

    #[test]
    fn a_link_to_the_app_is_still_the_app() {
        let dir = std::env::temp_dir().join(format!("plunge-link-{}", std::process::id()));
        let real = dir.join("Plunge.app/Contents/MacOS/plunge");
        std::fs::create_dir_all(real.parent().unwrap()).unwrap();
        std::fs::write(&real, "").unwrap();
        let link = dir.join("plunge");
        std::os::unix::fs::symlink(&real, &link).unwrap();
        let (through_link, plain) = (in_bundle(&link), in_bundle(&dir));
        std::fs::remove_dir_all(&dir).unwrap();
        assert!(through_link && !plain);
    }

    #[test]
    fn own_process_facts() {
        let me = std::process::id() as i32;
        assert!(own_pids().contains(&me));
        assert!(age(me).unwrap() < std::time::Duration::from_secs(3600));
        assert!(age(1).is_none_or(|a| a > std::time::Duration::from_secs(60)));
        assert!(exe_path(me).is_some_and(|p| p.contains("plunge")));
        assert!(responsible_pid(me).is_some());
        assert!(exe_path(0).is_none());
        assert_eq!(
            bundle_of("/Applications/Safari.app/Contents/MacOS/Safari"),
            "/Applications/Safari.app"
        );
        assert_eq!(bundle_of("/usr/bin/python3"), "/usr/bin/python3");
        assert_eq!(
            bundle_of("/Applications/Xcode.app/Contents/Py/Python.app/Contents/MacOS/Python"),
            "/Applications/Xcode.app/Contents/Py/Python.app"
        );
    }

    #[test]
    fn peer_of_socket_pair_is_self() {
        let (a, _b) = UnixStream::pair().unwrap();
        assert_eq!(peer_pid(&a), Some(std::process::id() as i32));
        let p = peer(&a).unwrap();
        assert_eq!(p.pid, std::process::id() as i32);
        assert_eq!(p.path(), exe_path(p.pid));
    }

    const CHROME_COPY: &str = "/private/var/folders/ab/cd12/X/com.google.Chrome.code_sign_clone/code_sign_clone.442bJA/Google Chrome.app.bundle/Contents/MacOS/Google Chrome";

    #[test]
    fn chrome_running_from_its_own_copy_is_the_chrome_in_applications() {
        assert_eq!(
            chrome_home(CHROME_COPY, || Some(CHROME_PROGRAM.into())).as_deref(),
            Some(CHROME_PROGRAM)
        );
        for (now, started) in [
            (CHROME_COPY, None),
            (
                CHROME_COPY,
                Some("/tmp/Google Chrome.app/Contents/MacOS/Google Chrome"),
            ),
            (
                CHROME_COPY,
                Some("/Applications/Google Chrome.app/../../tmp/Google Chrome"),
            ),
            (
                "/tmp/Google Chrome.app/Contents/MacOS/Google Chrome",
                Some(CHROME_PROGRAM),
            ),
            (
                "/tmp/X/com.google.Chrome.code_sign_clone/code_sign_clone.1/Google Chrome.app.bundle/Contents/MacOS/Google Chrome",
                Some(CHROME_PROGRAM),
            ),
            (
                "/private/var/folders/ab/cd12/X/com.google.Chrome.code_sign_clone/code_sign_clone.1/evil",
                Some(CHROME_PROGRAM),
            ),
        ] {
            let before = started.map(str::to_string);
            assert_eq!(chrome_home(now, || before), None, "{now} from {started:?}");
        }
    }

    #[test]
    fn a_read_that_fails_on_a_busy_mac_is_tried_again_but_not_for_ever() {
        let asks = std::cell::Cell::new(0);
        let fails = |times: u32| {
            asks.set(0);
            let asks = &asks;
            move || {
                asks.set(asks.get() + 1);
                (asks.get() > times).then_some("read")
            }
        };
        let at_once = std::time::Duration::ZERO;
        for times in 0..ASKS_A_BUSY_MAC {
            assert_eq!(asked_again(fails(times), || true, at_once), Some("read"));
            assert_eq!(asks.get(), times + 1);
        }
        assert_eq!(asked_again(fails(u32::MAX), || true, at_once), None);
        assert_eq!(asks.get(), ASKS_A_BUSY_MAC);
        assert_eq!(asked_again(fails(1), || false, at_once), None);
        assert_eq!(asks.get(), 1);
    }

    #[test]
    fn the_home_of_a_copy_is_remembered_when_a_busy_mac_does_not_say_it() {
        let mut seen = Vec::new();
        let home = Some(CHROME_PROGRAM.to_string());
        assert_eq!(or_as_seen_before(&mut seen, (7, CHROME_COPY), None), None);
        assert_eq!(
            or_as_seen_before(&mut seen, (7, CHROME_COPY), home.clone()),
            home
        );
        assert_eq!(or_as_seen_before(&mut seen, (7, CHROME_COPY), None), home);
        for other in [
            (8, CHROME_COPY),
            (7, "/Applications/Other.app/Contents/MacOS/x"),
        ] {
            assert_eq!(or_as_seen_before(&mut seen, other, None), None, "{other:?}");
        }
    }

    #[test]
    #[ignore = "only sleeps: the next test starts a copy of this program with it, because macOS ends copies of its own programs"]
    fn sleeps() {
        std::thread::sleep(std::time::Duration::from_secs(20));
    }

    #[test]
    fn where_a_program_was_started_from_outlives_a_rename() {
        let dir = std::env::temp_dir().join(format!("plunge-home-{}", std::process::id()));
        let (first, copy) = (dir.join("first"), dir.join("copy"));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::copy(std::env::current_exe().unwrap(), &first).unwrap();
        std::fs::hard_link(&first, &copy).unwrap();
        let mut child = std::process::Command::new(&first)
            .args(["--ignored", "--exact", "sys::tests::sleeps"])
            .stdout(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        let pid = child.id() as i32;
        let start = std::time::Instant::now();
        let mut said = [0u8; 1];
        let runs = std::io::Read::read(child.stdout.as_mut().unwrap(), &mut said);
        assert_eq!(runs.ok(), Some(1), "macOS has let it run");
        let before = started_from(pid);
        std::fs::remove_file(&first).unwrap();
        let (now, started) = (exe_path(pid), started_from(pid));
        let error = std::io::Error::last_os_error();
        let ended = child.try_wait();
        let _ = child.kill();
        let _ = child.wait();
        std::fs::remove_dir_all(&dir).unwrap();
        assert!(now.is_none_or(|p| !p.ends_with("/first")));
        let expected = first.to_str().map(str::to_string);
        let took = start.elapsed();
        assert_eq!(before, expected, "{ended:?} {error} after {took:?}");
        assert_eq!(started, expected, "{ended:?} {error} after {took:?}");
    }

    #[test]
    #[ignore = "looks at the Chrome that is running now, without touching it; run it on a Mac whose Chrome was started from the Dock"]
    fn an_everyday_chrome_is_in_its_standard_place() {
        let (_, out) = run_quiet(
            "/usr/bin/pgrep",
            &["-x", "Google Chrome"],
            std::time::Duration::from_secs(5),
        )
        .unwrap();
        let everyday: Vec<i32> = String::from_utf8_lossy(&out)
            .lines()
            .filter_map(|l| l.trim().parse().ok())
            .filter(|p| process_args(*p).is_some_and(|a| a.len() == 1))
            .collect();
        assert!(!everyday.is_empty(), "no Chrome started without arguments");
        for pid in everyday {
            let risk = browser_risk(pid, "Google Chrome");
            let start = std::time::Instant::now();
            assert!((0..50).all(|_| still_at(pid, CHROME_PROGRAM)));
            println!("50 looks in {:?}", start.elapsed());
            assert!(!still_at(
                pid,
                "/Applications/Safari.app/Contents/MacOS/Safari"
            ));
            println!(
                "{pid} {:?} is shown as {:?}, risk {risk:?}",
                exe_path(pid),
                app_path(pid)
            );
            assert_eq!(verified_browser(pid), Some("Google Chrome"));
            assert!(is_a_chrome_of_google(pid));
            assert_eq!(app_path(pid).as_deref(), Some(CHROME_PROGRAM));
            assert!(!risk.is_some_and(|r| r.contains("standard place")));
        }
    }

    #[test]
    fn a_program_whose_file_was_replaced_while_it_ran_keeps_its_signer() {
        const SMALL_ONE_OF_GOOGLE: &str = "/Applications/Google Chrome.app/Contents/Frameworks/Google Chrome Framework.framework/Versions/Current/Helpers/chrome_crashpad_handler";
        if !std::path::Path::new(SMALL_ONE_OF_GOOGLE).exists() {
            println!("no Google Chrome on this Mac, so nothing was tried");
            return;
        }
        let folder = std::env::temp_dir().join(format!("plunge-updated-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let (program, newer) = (folder.join("program"), folder.join("newer"));
        std::fs::copy(SMALL_ONE_OF_GOOGLE, &program).unwrap();
        std::fs::copy("/bin/sleep", &newer).unwrap();
        let said = std::cell::RefCell::new(Vec::new());
        let looks = |pid: i32| {
            let look = || {
                let known = (from_team(pid, GOOGLE), verified_signer(pid).is_some());
                said.borrow_mut().push((its_file_was_replaced(pid), known));
            };
            look();
            std::fs::rename(&newer, &program).unwrap();
            look();
            std::fs::remove_file(&program).unwrap();
            look();
            assert!(!from_team(pid, "Q6L2SF6YDW"), "it is not of Anthropic");
            assert!(
                !is_a_chrome_of_google(pid),
                "it is of Google, but no Chrome"
            );
            false
        };
        let started = start_with_its_own_permissions(&program.to_string_lossy(), &[], looks);
        let _ = std::fs::remove_dir_all(&folder);
        assert!(started.is_err(), "it never ran");
        let known = (true, true);
        assert_eq!(
            *said.borrow(),
            [(false, known), (true, known), (true, known)]
        );
        let me = std::process::id() as i32;
        let started = parent_of(me).unwrap();
        assert!(![me, started].into_iter().any(its_file_was_replaced));
    }

    #[test]
    fn browsers_are_checked_by_signature() {
        assert_eq!(verified_browser(std::process::id() as i32), None);
        assert_eq!(verified_browser(1), None);
        assert!(!is_a_chrome_of_google(std::process::id() as i32));
        assert!(!is_a_chrome_of_google(1));
    }

    #[test]
    fn an_agent_asks_nobody_only_with_the_flags_for_it() {
        let asks = |line: &str| {
            let args: Vec<String> = line.split(' ').map(String::from).collect();
            !asks_nobody(&args)
        };
        for line in [
            "claude --dangerously-skip-permissions",
            "claude --dangerously-skip-permissions --resume 1",
            "claude -p --permission-mode bypassPermissions hello",
            "claude --permission-mode=bypassPermissions",
            "codex --yolo",
            "codex exec --dangerously-bypass-approvals-and-sandbox hello",
        ] {
            assert!(!asks(line), "{line}");
        }
        for line in [
            "claude",
            "--dangerously-skip-permissions",
            "claude --allow-dangerously-skip-permissions",
            "claude --permission-mode plan",
            "claude --dangerously-skip-permissions --permission-mode plan",
            "claude -p -- --dangerously-skip-permissions",
            "codex --full-auto",
        ] {
            assert!(asks(line), "{line}");
        }
    }

    #[test]
    fn own_arguments_are_readable() {
        let args = process_args(std::process::id() as i32).unwrap();
        assert!(!args.is_empty());
        assert!(args[0].contains("plunge"));
        let mut quiet = std::process::Command::new("/bin/cat")
            .stdin(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        std::thread::sleep(std::time::Duration::from_millis(200));
        let risk = browser_risk(quiet.id() as i32, "test");
        let _ = quiet.kill();
        let _ = quiet.wait();
        assert_eq!(
            risk.as_deref(),
            Some("it does not run from its standard place in /Applications")
        );
    }

    #[test]
    fn risky_browser_flags_are_seen() {
        let mut child = std::process::Command::new("/bin/sh")
            .args(["-c", "sleep 5; true", "-remote-debugging-port=9222"])
            .spawn()
            .unwrap();
        std::thread::sleep(std::time::Duration::from_millis(200));
        let risk = browser_risk(child.id() as i32, "test");
        let _ = child.kill();
        let _ = child.wait();
        assert_eq!(
            risk.as_deref(),
            Some("it was started with the argument \"-c\"")
        );
        assert!(browser_risk(-5, "test").is_some());
    }

    #[test]
    fn signers() {
        let mut child = std::process::Command::new("/bin/sleep")
            .arg("5")
            .spawn()
            .unwrap();
        let apple = verified_signer(child.id() as i32);
        let _ = child.kill();
        let _ = child.wait();
        assert!(apple.is_some_and(|s| s.starts_with("Apple (")));
        assert!(verified_signer(std::process::id() as i32).is_none());
        assert!(responsible_pid(0).is_none());
    }
}
