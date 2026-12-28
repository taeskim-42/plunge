use std::time::{Duration, Instant};

pub const HELD_FOR: Duration = Duration::from_millis(300);
const QUIET_BEFORE: Duration = Duration::from_millis(300);

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Key {
    Talk { alone: bool },
    TalkUp,
    Other,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct KeyIsDown(());

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Step {
    Open(KeyIsDown),
    Finish,
    Fold,
    Nothing,
}

#[derive(Default)]
pub struct Gate {
    held: Option<Instant>,
    open: bool,
    last_other: Option<Instant>,
}

impl Gate {
    pub fn press(&mut self, key: Key, now: Instant) -> Step {
        let was_open = std::mem::take(&mut self.open);
        self.held = None;
        match (key, was_open) {
            (Key::Talk { alone }, false) => {
                let since = |t: Instant| now.duration_since(t);
                let is_quiet = self.last_other.is_none_or(|t| since(t) >= QUIET_BEFORE);
                self.held = (alone && is_quiet).then_some(now);
                Step::Nothing
            }
            (Key::TalkUp, true) => Step::Finish,
            (Key::TalkUp, false) => Step::Nothing,
            (_, was_open) => {
                self.last_other = Some(now);
                match was_open {
                    true => Step::Fold,
                    false => Step::Nothing,
                }
            }
        }
    }

    pub fn look(&mut self, now: Instant) -> Step {
        let long_enough = |t: Instant| now.duration_since(t) >= HELD_FOR;
        match self.held.take_if(|t| long_enough(*t)) {
            Some(_) => {
                self.open = true;
                Step::Open(KeyIsDown(()))
            }
            None => Step::Nothing,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALONE: Key = Key::Talk { alone: true };
    const OPEN: Step = Step::Open(KeyIsDown(()));

    fn steps(events: &[(u64, Key)]) -> Vec<Step> {
        let start = Instant::now() + Duration::from_secs(1);
        let at = |ms: u64| start + Duration::from_millis(ms);
        let mut gate = Gate::default();
        let mut looks: Option<u64> = None;
        let mut all = Vec::new();
        for (ms, key) in events {
            if let Some(look) = looks.take_if(|l| *l <= *ms) {
                all.push(gate.look(at(look)));
            }
            all.push(gate.press(*key, at(*ms)));
            if matches!(key, Key::Talk { .. }) {
                looks = Some(ms + HELD_FOR.as_millis() as u64);
            }
        }
        all.retain(|s| *s != Step::Nothing);
        all
    }

    #[test]
    fn only_the_key_alone_and_held_opens_the_microphone() {
        let held = [(0, ALONE), (1500, Key::TalkUp)];
        assert_eq!(steps(&held), [OPEN, Step::Finish]);
        assert_eq!(steps(&[(0, ALONE), (250, Key::TalkUp)]), []);
        let with_shift = [(0, Key::Talk { alone: false }), (1500, Key::TalkUp)];
        assert_eq!(steps(&with_shift), []);
        let while_typing = [(0, Key::Other), (120, ALONE), (1500, Key::TalkUp)];
        assert_eq!(steps(&while_typing), []);
        let after_typing = [(0, Key::Other), (400, ALONE), (1500, Key::TalkUp)];
        assert_eq!(steps(&after_typing), [OPEN, Step::Finish]);
    }

    #[test]
    fn another_key_while_speaking_drops_what_was_said() {
        let folded = [(0, ALONE), (900, Key::Other), (1500, Key::TalkUp)];
        assert_eq!(steps(&folded), [OPEN, Step::Fold]);
    }

    struct Dice(u64);

    impl Dice {
        fn between(&mut self, least: u64, most: u64) -> u64 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            least + self.0 % (most - least + 1)
        }
    }

    fn typing(dice: &mut Dice, chords: usize, lead: (u64, u64)) -> Vec<(u64, Key)> {
        let mut now = 0;
        (0..chords)
            .flat_map(|_| {
                let letters: Vec<(u64, Key)> = (0..dice.between(0, 6))
                    .map(|_| {
                        now += dice.between(60, 900);
                        (now, Key::Other)
                    })
                    .collect();
                let down = now + dice.between(60, 900);
                let letter = down + dice.between(lead.0, lead.1);
                now = letter + dice.between(30, 400);
                let chord = [(down, ALONE), (letter, Key::Other), (now, Key::TalkUp)];
                letters.into_iter().chain(chord)
            })
            .collect()
    }

    #[test]
    fn typing_with_the_option_key_never_becomes_words_and_seldom_shows_the_band() {
        const CHORDS: usize = 10_000;
        let mut dice = Dice(0x9E37_79B9_7F4A_7C15);
        for (lead, shown_at_most) in [((20, 299), 0), ((20, 600), 6_000), ((301, 2000), CHORDS)] {
            let all = steps(&typing(&mut dice, CHORDS, lead));
            let count = |step: Step| all.iter().filter(|s| **s == step).count();
            println!(
                "{CHORDS} option+letter, the letter {lead:?} ms later: the band showed {} times, words {}",
                count(OPEN),
                count(Step::Finish)
            );
            assert_eq!(count(Step::Finish), 0, "{lead:?}");
            assert_eq!(count(Step::Fold), count(OPEN), "{lead:?}");
            assert!(count(OPEN) <= shown_at_most, "{lead:?}");
        }
    }
}
