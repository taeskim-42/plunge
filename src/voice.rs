use crate::hear::{self, Ear, Prepare, Said, Sound};
use crate::hud::Hearing;
use crate::{ax, mcp, sys, turns};
use std::path::Path;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::{Duration, Instant};

const LOOK_EVERY: Duration = Duration::from_millis(50);
const SAID_WITHIN: Duration = Duration::from_secs(120);
const ANSWER_WAIT: Duration = Duration::from_secs(120);
const DOWNLOAD_WAIT: Duration = Duration::from_secs(30 * 60);
const ONE_MAY_BE_ENDING: Duration = Duration::from_secs(1);
const ANOTHER_ONE_HEARS: &str = "another agent on this Mac is listening to the person now, and only one can at a time; tell the person in one sentence and stop";
const HEARS_FOR_NOBODY_KNOWN: &str = "nothing was heard: here plunge holds the microphone permission itself, and then it listens only for an agent it knows by its signature (Claude Code or Codex)";

fn may_hear(
    holds_the_microphone_itself: bool,
    is_known: bool,
    starter: Option<String>,
) -> Result<(), String> {
    match holds_the_microphone_itself && !is_known {
        true => Err(format!(
            "{HEARS_FOR_NOBODY_KNOWN}. It was started by {}. The person can write the task instead, or start plunge with mcp --here from a program that may use the microphone",
            starter.as_deref().unwrap_or("a program it cannot name")
        )),
        false => Ok(()),
    }
}

#[derive(Clone, Copy)]
pub struct MayListen(());

pub fn may_listen() -> Result<MayListen, String> {
    let itself = sys::only_a_person_counts();
    may_hear(itself, sys::started_by_a_known_agent(), sys::starter()).map(|_| MayListen(()))
}

fn last_word(rx: &mpsc::Receiver<Said>, limit: Duration) -> Result<String, String> {
    let start = Instant::now();
    loop {
        match rx.recv_timeout(LOOK_EVERY) {
            Ok(Said::Heard(text)) => return Ok(text),
            Ok(Said::NoWords) => return Err("no words were understood".into()),
            Ok(Said::Failed(why)) => return Err(why),
            Ok(Said::Partly(_) | Said::Listening) => {}
            Err(RecvTimeoutError::Disconnected) => return Err("nothing was understood".into()),
            Err(RecvTimeoutError::Timeout) if sys::cancelled() => {
                return Err("stopped by the user".into());
            }
            Err(RecvTimeoutError::Timeout) if start.elapsed() > limit => {
                return Err("no answer from macOS in time".into());
            }
            Err(RecvTimeoutError::Timeout) => {}
        }
    }
}

pub fn download(locale: Option<&str>) -> Result<String, String> {
    let (tx, rx) = mpsc::channel();
    hear::prepare(Prepare::Download, locale, move |said| drop(tx.send(said)))?;
    last_word(&rx, DOWNLOAD_WAIT)
}

pub fn in_a_file(path: &str, locale: Option<&str>) -> Result<String, String> {
    let path = Path::new(path);
    if !path.is_file() {
        return Err(format!("there is no sound file {}", path.display()));
    }
    let sound = Sound::File {
        path,
        at_its_speed: false,
    };
    let (tx, rx) = mpsc::channel();
    let _ear = Ear::open(sound, locale, move |said| drop(tx.send(said)))?;
    last_word(&rx, ANSWER_WAIT)
}

pub fn the_only_one_that_hears() -> Result<std::fs::File, String> {
    let place = sys::private_dir()?.join("hear.lock");
    let file = sys::own_file(&place, std::fs::File::options().create(true).append(true));
    let file = file.ok_or_else(|| format!("{} is no plain file", place.display()))?;
    turns::alone(file, Instant::now() + ONE_MAY_BE_ENDING).ok_or_else(|| ANOTHER_ONE_HEARS.into())
}

pub fn while_the_key_is_down(locale: Option<&str>) -> Result<String, String> {
    may_listen()?;
    if !ax::trusted() {
        return Err(format!(
            "plunge hears only while you hold the right option key, and it cannot see that key: {}",
            mcp::no_accessibility()
        ));
    }
    let _alone = the_only_one_that_hears()?;
    let hearing = Hearing::begin(locale)?;
    eprintln!("plunge: hold the right option key, say the task and let go");
    let limit = sys::dev_hook("PLUNGE_SAID_WITHIN_MS").and_then(|ms| ms.parse().ok());
    let limit = limit.map_or(SAID_WITHIN, Duration::from_millis);
    let start = Instant::now();
    while start.elapsed() < limit && !sys::cancelled() {
        if let Some(words) = hearing.heard(LOOK_EVERY) {
            hearing.is_over();
            return words.map(|w| w.text);
        }
    }
    Err(match sys::cancelled() {
        true => "stopped by the user".into(),
        false => format!(
            "nobody said a task within {} s; plunge listens only while you hold the right option key",
            limit.as_secs_f32()
        ),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_program_plunge_does_not_know_cannot_borrow_its_microphone() {
        let other = || Some("\"/tmp/other\", not signed".to_string());
        assert_eq!(may_hear(true, true, other()), Ok(()));
        assert_eq!(may_hear(false, false, other()), Ok(()));
        let why = may_hear(true, false, other()).unwrap_err();
        assert!(why.starts_with(HEARS_FOR_NOBODY_KNOWN) && why.contains("/tmp/other"));
        assert!(may_hear(true, false, None).is_err());
    }
}
