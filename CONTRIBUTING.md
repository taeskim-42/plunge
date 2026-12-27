# Contributing to plunge

The most useful thing you can add is your language.

## Risky words in your language

Before plunge presses a button that sends, deletes, pays or publishes, it asks the person. It knows such buttons by word lists ([`src/words`](src/words)). Nobody who speaks the language has checked the lists for Arabic, Catalan, Croatian, Czech, Danish, Dutch, Finnish, Greek, Hebrew, Hindi, Hungarian, Indonesian, Italian, Malay, Norwegian, Polish, Romanian, Slovak, Slovenian, Swedish, Thai, Turkish, Ukrainian and Vietnamese yet.

The smallest contribution is one label: open an issue with the exact text of a button, the app and the language, and say whether plunge missed it or asked for nothing.

To check a whole list you need no Accessibility permission and no window, the tests only read text. If you have no Mac, open the pull request anyway; the checks run on GitHub.

1. Read `src/words/<language>.txt`. The first lines of [`en.txt`](src/words/en.txt) explain the format. Take out what is wrong and add words from buttons of apps you use.
2. Add real labels to [`more-labels.tsv`](src/words/more-labels.tsv): those that must ask, and everyday ones that must not.
3. Run `cargo test --bin plunge risky`. It names every label that goes wrong, with the word that caught it, and every line that does nothing.

All lists work together, so a word of another language can catch an everyday label (the English "post" is in "Impostazioni"). The words of 0.1.1 stay as they are; leave such a label out and mention it in the pull request.

A language that is not there yet: make the file, add it to `FILES` in [`src/risky.rs`](src/risky.rs) and give it lines in `more-labels.tsv`. A test then tells you which sentence in `src/mcp.rs` has to change. 80 lines that are right are better than 300 from a dictionary.

## Other changes

- Open an issue first if the change is larger than a small fix.
- `cargo fmt --check && cargo clippy --all-targets && cargo test` must pass. Tests that move real windows are marked `#[ignore]`; run them only on a Mac that nobody is using. On GitHub the workflow "Screen" runs the ones in [`tests/screen/list.txt`](tests/screen/list.txt); people with write access start it.
- A step that plunge asks about today must not become one that it does not ask about.
- Found a way around a question? Do not describe it in an issue. Report it privately under Security → Report a vulnerability. If that button is not there, open an issue that says only that you found one, and wait for an answer.
