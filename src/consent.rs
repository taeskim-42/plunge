use crate::hud::{self, Answer};
use crate::{keychain, say};
use std::sync::Mutex;
use std::time::Instant;

const TO_ASK_NOBODY: &str = "as little as the agent";

static SAID: Mutex<Option<bool>> = Mutex::new(None);

fn what_it_means(answer: Answer) -> (Option<bool>, bool) {
    match answer {
        Answer::GoOn => (Some(true), true),
        Answer::Allowed => (Some(true), false),
        Answer::Denied => (Some(false), false),
        Answer::Silent => (None, false),
    }
}

pub fn to_ask_nobody(asker: &str, until: Instant) -> Result<bool, String> {
    let mut said = SAID
        .lock()
        .map_err(|_| "plunge lost what the person said")?;
    if said.is_none() && keychain::remembers(TO_ASK_NOBODY) {
        *said = Some(true);
    }
    if let Some(said) = *said {
        return Ok(said);
    }
    let ask = say::to_ask_nobody(asker);
    let means = keychain::available().is_ok().then_some(ask.means.as_str());
    let answer = hud::confirm(&ask.title, &ask.text, means, &ask.buttons, until)?;
    let (now, for_good) = what_it_means(answer);
    if for_good {
        keychain::remember(TO_ASK_NOBODY)?;
    }
    *said = now;
    Ok(now.unwrap_or(false))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_click_on_yes_lets_plunge_ask_nobody_and_only_always_is_kept() {
        assert_eq!(what_it_means(Answer::GoOn), (Some(true), true));
        assert_eq!(what_it_means(Answer::Allowed), (Some(true), false));
        assert_eq!(what_it_means(Answer::Denied), (Some(false), false));
        assert_eq!(what_it_means(Answer::Silent), (None, false));
    }
}
