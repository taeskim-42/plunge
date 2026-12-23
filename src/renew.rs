use crate::human;
use crate::sys;
use serde_json::Value;
use std::ffi::c_void;
use std::fs::File;
use std::io::{ErrorKind, PipeReader, PipeWriter, Read, Write, pipe};
use std::os::fd::{AsRawFd, FromRawFd};
use std::os::unix::fs::MetadataExt;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

const HANDED_OVER: &str = "PLUNGE_HANDED_OVER";
const FITS_A_PIPE: usize = 60_000;
const TRIAL_RUN: Duration = Duration::from_secs(8);
const CHUNK: usize = 64 * 1024;

const SET_FD_FLAGS: i32 = 2;
const SET_FILE_FLAGS: i32 = 4;
const NON_BLOCKING: i32 = 4;

unsafe extern "C" {
    fn read(fd: i32, buf: *mut c_void, n: usize) -> isize;
    fn fcntl(fd: i32, cmd: i32, ...) -> i32;
}

const UPDATED: &str = "plunge was updated while this copy of it was running, so macOS no longer knows this copy and refuses it. The permission is still on and needs no change. Connect plunge again: in Claude Code type /mcp, choose plunge, then Reconnect; in another agent, quit it and start it again.";

const UPDATED_ITSELF: &str = "plunge was updated while this copy of it was running, so macOS no longer knows this copy and refuses it. Quit the app that started plunge and open it again. macOS may then want the permission again, because it gave it to the old copy: take the old plunge out of the list with \u{2212} and turn the new one on.";

pub fn updated() -> String {
    match sys::own_app() {
        true => UPDATED_ITSELF.into(),
        false => UPDATED.into(),
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Mark {
    device: u64,
    file: u64,
    size: u64,
    changed: (i64, i64),
}

fn mark(path: &Path) -> Option<Mark> {
    let m = std::fs::metadata(path).ok().filter(|m| m.is_file())?;
    Some(Mark {
        device: m.dev(),
        file: m.ino(),
        size: m.size(),
        changed: (m.mtime(), m.mtime_nsec()),
    })
}

pub struct OwnFile {
    path: PathBuf,
    started_as: Option<Mark>,
}

impl OwnFile {
    pub fn now() -> OwnFile {
        let path = std::env::current_exe().unwrap_or_default();
        OwnFile {
            started_as: mark(&path),
            path,
        }
    }

    pub fn replaced(&self) -> bool {
        mark(&self.path).is_some_and(|m| Some(m) != self.started_as)
    }

    pub fn lost(&self) -> bool {
        let runs_from = sys::exe_path(std::process::id() as i32);
        let there = runs_from.and_then(|p| mark(Path::new(&p)));
        self.started_as.is_some() && there != self.started_as
    }
}

fn version(said: &str) -> Option<Vec<u32>> {
    let number = said.trim().strip_prefix("plunge ")?;
    number.split('.').map(|n| n.parse().ok()).collect()
}

fn can_follow(said: &str) -> bool {
    version(said) >= version(&format!("plunge {}", env!("CARGO_PKG_VERSION")))
}

pub fn runs(own: &OwnFile) -> bool {
    let path = own.path.to_string_lossy();
    if sys::own_app() && !sys::signed_like_me(&own.path) {
        return false;
    }
    sys::run_with_its_own_permissions(&path, &["--version"], TRIAL_RUN)
        .is_some_and(|(code, out)| code == 0 && can_follow(&String::from_utf8_lossy(&out)))
}

pub fn hand_over(own: &OwnFile, note: &Value, waiting: &[u8]) -> String {
    let mut all = format!("{note}\n").into_bytes();
    all.extend_from_slice(waiting);
    if all.len() > FITS_A_PIPE {
        return "too much was waiting to be handed over".into();
    }
    let (from, mut to) = match pipe() {
        Ok(ends) => ends,
        Err(e) => return e.to_string(),
    };
    unsafe { fcntl(to.as_raw_fd(), SET_FILE_FLAGS, NON_BLOCKING) };
    if let Err(e) = to.write_all(&all) {
        return e.to_string();
    }
    unsafe { fcntl(from.as_raw_fd(), SET_FD_FLAGS, 0) };
    human::let_input_arrive();
    Command::new(&own.path)
        .args(std::env::args_os().skip(1))
        .env(HANDED_OVER, from.as_raw_fd().to_string())
        .exec()
        .to_string()
}

pub fn handed_over() -> Option<(Value, Vec<u8>)> {
    let fd: i32 = std::env::var(HANDED_OVER).ok()?.parse().ok()?;
    unsafe { std::env::remove_var(HANDED_OVER) };
    if fd <= 2 {
        return None;
    }
    let mut all = Vec::new();
    unsafe { File::from_raw_fd(fd) }
        .read_to_end(&mut all)
        .ok()?;
    let end = all.iter().position(|b| *b == b'\n')?;
    let waiting = all.split_off(end + 1);
    Some((serde_json::from_slice(&all).ok()?, waiting))
}

pub struct Lines {
    input: i32,
    stop: PipeReader,
    rest: Vec<u8>,
    searched: usize,
    ended: bool,
}

impl Lines {
    pub fn of(input: i32, rest: Vec<u8>) -> std::io::Result<(Lines, PipeWriter)> {
        let (stop, stopper) = pipe()?;
        let lines = Lines {
            input,
            stop,
            rest,
            searched: 0,
            ended: false,
        };
        Ok((lines, stopper))
    }

    pub fn ended(&self) -> bool {
        self.ended
    }

    pub fn into_rest(self) -> Vec<u8> {
        self.rest
    }

    fn take(&mut self, end: usize) -> String {
        let line: Vec<u8> = self.rest.drain(..end).collect();
        self.searched = 0;
        String::from_utf8_lossy(&line).into_owned()
    }
}

fn passes(error: ErrorKind) -> bool {
    matches!(error, ErrorKind::Interrupted | ErrorKind::WouldBlock)
}

impl Iterator for Lines {
    type Item = String;

    fn next(&mut self) -> Option<String> {
        loop {
            let new = self.rest[self.searched..].iter();
            if let Some(at) = new.clone().position(|b| *b == b'\n') {
                return Some(self.take(self.searched + at + 1));
            }
            self.searched = self.rest.len();
            if self.ended {
                return (!self.rest.is_empty()).then(|| self.take(self.rest.len()));
            }
            match sys::with_input([self.input, self.stop.as_raw_fd()], None) {
                Some([_, true]) => return None,
                Some([true, _]) => {}
                _ => continue,
            }
            let start = self.rest.len();
            self.rest.resize(start + CHUNK, 0);
            let got = unsafe { read(self.input, self.rest[start..].as_mut_ptr().cast(), CHUNK) };
            let broken = got < 0 && !passes(std::io::Error::last_os_error().kind());
            self.rest.truncate(start + got.max(0) as usize);
            self.ended = got == 0 || broken;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_put_in_its_place_is_noticed_and_a_moved_one_is_not_lost() {
        let dir = std::env::temp_dir().join(format!("plunge-renew-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("program");
        std::fs::write(&path, "one").unwrap();
        let own = OwnFile {
            started_as: mark(&path),
            path: path.clone(),
        };
        assert!(!own.replaced());
        let next = dir.join("next");
        std::fs::write(&next, "two").unwrap();
        std::fs::rename(&next, &path).unwrap();
        assert!(own.replaced());
        std::fs::remove_file(&path).unwrap();
        assert!(!own.replaced(), "there is nothing to go on with");
        std::fs::remove_dir_all(&dir).unwrap();
        let mine = OwnFile::now();
        assert!(!mine.lost() && !mine.replaced());
    }

    #[test]
    fn only_the_same_or_a_newer_plunge_takes_over() {
        let mine = env!("CARGO_PKG_VERSION");
        assert!(can_follow(&format!("plunge {mine}\n")));
        assert!(can_follow("plunge 99.0.0"));
        for other in ["plunge 0.1.1", "", "something else 99.0.0", "plunge x"] {
            assert!(!can_follow(other), "{other:?}");
        }
    }

    #[test]
    fn an_input_that_cannot_be_read_ends_instead_of_spinning() {
        let folder = File::open("/").unwrap();
        for input in [folder.as_raw_fd(), 9_999] {
            let (mut lines, _stopper) = Lines::of(input, b"last".to_vec()).unwrap();
            assert_eq!(lines.next().as_deref(), Some("last"), "{input}");
            assert_eq!(lines.next(), None);
            assert!(lines.ended());
        }
    }

    #[test]
    fn nothing_read_is_lost_when_reading_stops() {
        let (from, mut to) = pipe().unwrap();
        let (mut lines, stopper) = Lines::of(from.as_raw_fd(), b"kept ".to_vec()).unwrap();
        to.write_all("before\n둘째\nhalf a li".as_bytes()).unwrap();
        assert_eq!(lines.next().as_deref(), Some("kept before\n"));
        assert_eq!(lines.next().as_deref(), Some("둘째\n"));
        drop(stopper);
        assert_eq!(lines.next(), None);
        assert!(!lines.ended());
        let rest = lines.into_rest();
        assert_eq!(rest, b"half a li");
        let (mut again, _stopper) = Lines::of(from.as_raw_fd(), rest).unwrap();
        to.write_all(b"ne\nlast").unwrap();
        drop(to);
        assert_eq!(again.next().as_deref(), Some("half a line\n"));
        assert_eq!(again.next().as_deref(), Some("last"));
        assert_eq!(again.next(), None);
        assert!(again.ended());
    }
}
