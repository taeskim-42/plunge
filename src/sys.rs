use std::ffi::{CString, c_char, c_void};
use std::os::fd::AsRawFd;
use std::os::unix::net::UnixStream;
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};

pub static CANCEL: AtomicBool = AtomicBool::new(false);

pub const SIGINT: i32 = 2;
pub const SIGKILL: i32 = 9;
pub const SIGUSR1: i32 = 30;
const SIGHUP: i32 = 1;
const SIGTERM: i32 = 15;
pub static ENDING: AtomicBool = AtomicBool::new(false);
static FORWARD_TO: AtomicI32 = AtomicI32::new(0);

const SOL_LOCAL: i32 = 0;
const LOCAL_PEERPID: i32 = 2;
const LOCAL_PEERTOKEN: i32 = 6;
const RTLD_DEFAULT: *mut c_void = -2isize as *mut c_void;
const PATH_MAX_BYTES: usize = 4096;

unsafe extern "C" {
    fn posix_spawnattr_init(attr: *mut *mut c_void) -> i32;
    fn posix_spawnattr_destroy(attr: *mut *mut c_void) -> i32;
    fn posix_spawn_file_actions_init(actions: *mut *mut c_void) -> i32;
    fn posix_spawn_file_actions_adddup2(actions: *mut *mut c_void, fd: i32, to: i32) -> i32;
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
    fn proc_pidpath_audittoken(token: *mut [u32; 8], buf: *mut c_void, size: u32) -> i32;
    fn getuid() -> u32;
    fn kill(pid: i32, sig: i32) -> i32;
    fn signal(sig: i32, handler: usize) -> usize;
    fn umask(mask: u16) -> u16;
    fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
    fn _exit(code: i32) -> !;
    fn sysctl(
        name: *mut i32,
        namelen: u32,
        oldp: *mut c_void,
        oldlenp: *mut usize,
        newp: *mut c_void,
        newlen: usize,
    ) -> i32;
}

type Disclaim = unsafe extern "C" fn(*mut *mut c_void, i32) -> i32;

const AS_APP_MARK: &str = "PLUNGE_AS_APP";

pub fn may_respawn_as_app() -> bool {
    packaged() && !own_app() && std::env::var_os(AS_APP_MARK).is_none()
}

pub fn own_app() -> bool {
    let me = std::process::id() as i32;
    responsible_pid(me) == Some(me)
}

pub fn permission_holder() -> String {
    let me = std::process::id() as i32;
    responsible_pid(me)
        .or(Some(me))
        .and_then(exe_path)
        .map_or("the program that started plunge".into(), |p| {
            crate::ax::display_name(&p)
        })
}

pub fn packaged() -> bool {
    std::env::current_exe().is_ok_and(|p| in_bundle(&p))
}

fn in_bundle(exe: &std::path::Path) -> bool {
    std::fs::canonicalize(exe)
        .is_ok_and(|real| real.to_string_lossy().contains(".app/Contents/MacOS/"))
}

pub fn spawn_as_app(args: &[String], stdout: Option<i32>) -> Result<i32, String> {
    let c_args: Vec<CString> = args
        .iter()
        .map(|a| CString::new(a.as_str()))
        .collect::<Result<_, _>>()
        .map_err(|e| e.to_string())?;
    let program = c_args.first().ok_or("nothing to start")?;
    let mut argv: Vec<*const c_char> = c_args.iter().map(|a| a.as_ptr()).collect();
    argv.push(std::ptr::null());
    let env: Vec<CString> = std::env::vars_os()
        .filter(|(k, _)| k != AS_APP_MARK)
        .filter_map(|(k, v)| {
            let mut pair = k.into_encoded_bytes();
            pair.push(b'=');
            pair.extend(v.into_encoded_bytes());
            CString::new(pair).ok()
        })
        .chain(CString::new(format!("{AS_APP_MARK}=1")).ok())
        .collect();
    let mut envp: Vec<*const c_char> = env.iter().map(|e| e.as_ptr()).collect();
    envp.push(std::ptr::null());
    let disclaim = symbol("responsibility_spawnattrs_setdisclaim")
        .map(|p| unsafe { std::mem::transmute::<*mut c_void, Disclaim>(p) })
        .ok_or("this macOS cannot start plunge as its own app")?;
    let mut attr: *mut c_void = std::ptr::null_mut();
    let mut actions: *mut c_void = std::ptr::null_mut();
    let mut child: i32 = 0;
    let rc = unsafe {
        posix_spawnattr_init(&mut attr);
        posix_spawn_file_actions_init(&mut actions);
        if let Some(fd) = stdout {
            posix_spawn_file_actions_adddup2(&mut actions, fd, 1);
        }
        disclaim(&mut attr, 1);
        let rc = posix_spawn(
            &mut child,
            program.as_ptr(),
            &actions,
            &attr,
            argv.as_ptr(),
            envp.as_ptr(),
        );
        posix_spawn_file_actions_destroy(&mut actions);
        posix_spawnattr_destroy(&mut attr);
        rc
    };
    match rc {
        0 => Ok(child),
        e => Err(format!("could not start plunge as its own app (error {e})")),
    }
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
    fn SecCodeCopySigningInformation(
        code: crate::ffi::CFTypeRef,
        flags: u32,
        info: *mut crate::ffi::CFTypeRef,
    ) -> i32;
}

const KNOWN_BROWSERS: [(&str, &str); 2] = [
    (
        "Google Chrome",
        "identifier \"com.google.Chrome\" and anchor apple generic and certificate leaf[subject.OU] = \"EQHXZ8M8AV\"",
    ),
    ("Safari", "identifier \"com.apple.Safari\" and anchor apple"),
];

fn guest_code(pid: i32) -> Option<crate::cf::Cf> {
    use crate::cf::{self, Cf};
    let number = cf::number(pid)?;
    let attrs = cf::dict(&[(unsafe { kSecGuestAttributePid }, number.raw())])?;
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

fn signing_info(code: &crate::cf::Cf, flags: u32) -> Option<crate::cf::Cf> {
    let mut info: crate::ffi::CFTypeRef = std::ptr::null();
    if unsafe { SecCodeCopySigningInformation(code.raw(), flags, &mut info) } != 0 {
        return None;
    }
    crate::cf::Cf::owned(info)
}

pub fn verified_browser(pid: i32) -> Option<&'static str> {
    let code = guest_code(pid)?;
    KNOWN_BROWSERS
        .iter()
        .find(|(_, text)| meets(&code, text))
        .map(|(name, _)| *name)
}

const DEVELOPER_ID: &str =
    "anchor apple generic and certificate leaf[field.1.2.840.113635.100.6.1.13]";
const MAC_APP_STORE: &str =
    "anchor apple generic and certificate leaf[field.1.2.840.113635.100.6.1.9]";

pub fn verified_signer(pid: i32) -> Option<String> {
    use crate::cf::{self, Cf};
    let code = guest_code(pid)?;
    let info = signing_info(&code, SIGNING_INFORMATION)?;
    let ident = cf::as_string(cf::dict_get(info.raw(), unsafe { kSecCodeInfoIdentifier }))
        .unwrap_or_default();
    let leaf = cf::items(cf::dict_get(info.raw(), unsafe {
        kSecCodeInfoCertificates
    }))
    .first()
    .and_then(|c| Cf::owned(unsafe { SecCertificateCopySubjectSummary(*c) }))
    .and_then(|s| cf::as_string(s.raw()))
    .unwrap_or_default();
    let who = if meets(&code, "anchor apple") {
        "Apple".to_string()
    } else if meets(&code, DEVELOPER_ID) {
        leaf
    } else if meets(&code, MAC_APP_STORE) {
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

pub fn with_umask<T>(mask: u16, f: impl FnOnce() -> T) -> T {
    let old = unsafe { umask(mask) };
    let out = f();
    unsafe { umask(old) };
    out
}

extern "C" fn interrupted(_: i32) {
    if CANCEL.swap(true, Ordering::SeqCst) {
        unsafe { _exit(130) }
    }
}

extern "C" fn stop_requested(_: i32) {
    CANCEL.store(true, Ordering::SeqCst);
}

pub fn stop_on_ctrl_c() {
    unsafe { signal(SIGINT, interrupted as extern "C" fn(i32) as usize) };
}

extern "C" fn ending(sig: i32) {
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
    let meta = std::fs::symlink_metadata(&dir).map_err(|e| e.to_string())?;
    if !meta.is_dir() || meta.uid() != uid() || meta.mode() & 0o077 != 0 {
        return Err(format!(
            "{} must be a folder only you can open (chmod 700)",
            dir.display()
        ));
    }
    Ok(dir)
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
    let mut pipe = child.stdout.take()?;
    let reader = std::thread::spawn(move || {
        let mut out = Vec::new();
        let _ = std::io::Read::read_to_end(&mut pipe, &mut out);
        out
    });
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
    Some((status.code().unwrap_or(-1), reader.join().ok()?))
}

pub fn dev_hook(name: &str) -> Option<String> {
    static PACKAGED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    match *PACKAGED.get_or_init(runtime_on) {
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

pub fn runtime_on() -> bool {
    let mut code: crate::ffi::CFTypeRef = std::ptr::null();
    if unsafe { SecCodeCopySelf(0, &mut code) } != 0 {
        return false;
    }
    let Some(code) = crate::cf::Cf::owned(code) else {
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

pub fn process_args(pid: i32) -> Option<Vec<String>> {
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
    let start = rest[path_end..].iter().position(|b| *b != 0)? + path_end;
    let args: Vec<String> = rest[start..]
        .split(|b| *b == 0)
        .take(argc)
        .map(|a| String::from_utf8_lossy(a).into_owned())
        .collect();
    (args.len() == argc).then_some(args)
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
    if !exe_path(pid).is_some_and(|p| STANDARD_BROWSERS.contains(&bundle_of(&p).as_str())) {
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

    #[test]
    fn browsers_are_checked_by_signature() {
        assert_eq!(verified_browser(std::process::id() as i32), None);
        assert_eq!(verified_browser(1), None);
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
