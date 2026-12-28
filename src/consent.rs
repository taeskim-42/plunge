use crate::hud::{self, Answer};
use crate::{keychain, say};
use std::sync::Mutex;
use std::time::Instant;

const TO_ASK_NOBODY: &str = "as little as the agent";

static SAID: Mutex<Option<bool>> = Mutex::new(None);

fn for_this_session(answer: Answer) -> Option<bool> {
    match answer {
        Answer::Allowed => Some(true),
        Answer::Denied => Some(false),
        Answer::GoOn | Answer::Silent => None,
    }
}

pub fn ask_again() -> Result<bool, String> {
    keychain::forgets(TO_ASK_NOBODY)
}

pub fn to_ask_nobody(asker: &str, step: &str, until: Instant) -> Result<bool, String> {
    let mut said = SAID
        .lock()
        .map_err(|_| "plunge lost what the person said")?;
    if let Some(said) = *said {
        return Ok(said);
    }
    if keychain::remembers(TO_ASK_NOBODY) {
        return Ok(true);
    }
    let ask = say::to_ask_nobody(asker, step);
    let means = keychain::available().is_ok().then_some(ask.means.as_str());
    let answer = hud::confirm(&ask.title, &ask.text, means, &ask.buttons, until)?;
    let always = answer == Answer::GoOn;
    if always {
        keychain::remember(TO_ASK_NOBODY)?;
    }
    *said = for_this_session(answer);
    Ok(always || *said == Some(true))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_yes_for_good_is_looked_up_each_time_so_that_it_can_be_taken_back() {
        assert_eq!(for_this_session(Answer::GoOn), None);
        assert_eq!(for_this_session(Answer::Allowed), Some(true));
        assert_eq!(for_this_session(Answer::Denied), Some(false));
        assert_eq!(for_this_session(Answer::Silent), None);
    }
}
