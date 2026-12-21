<p align="center">
  <img src="assets/plunge-icon.png" width="128" alt="plunge icon">
</p>

<h1 align="center">plunge</h1>

<p align="center">
  <b>Fast computer use for macOS, built on the accessibility tree.</b><br>
  No screenshots to read, no mouse to steal, and it steps back when you touch the keyboard.
</p>

<p align="center">
  English · <a href="docs/i18n/README.ko.md">한국어</a> · <a href="docs/i18n/README.ja.md">日本語</a> · <a href="docs/i18n/README.zh-CN.md">简体中文</a> · <a href="docs/i18n/README.es.md">Español</a> · <a href="docs/i18n/README.pt-BR.md">Português</a> · <a href="docs/i18n/README.de.md">Deutsch</a> · <a href="docs/i18n/README.fr.md">Français</a> · <a href="docs/i18n/README.ru.md">Русский</a>
</p>

---

plunge lets an AI agent (Claude Code, Codex, any MCP client) operate real macOS apps: Safari, Chrome, Finder, Calculator, native and web forms. It reads each app the way a screen reader does, as a short list of numbered elements with their names and values, and presses them through macOS accessibility. Most steps never touch the mouse or need a screenshot, so they are fast, cheap in tokens, and the app can stay in the background while you keep working.

It is a single Rust binary for macOS (tested on macOS 26).

## Why another computer-use tool

Most computer-use tools look at screenshots and move the mouse. That works on anything you can see, but every step costs an image, a model guess at pixel coordinates, and your mouse.

plunge starts from the other side:

- **The tree, not pixels.** `observe` returns about 1–2 KB of text such as `#27 textfield "Email address" value=""`. The agent says `type #27 "me@example.com"` instead of guessing coordinates.
- **Background by default.** Buttons are pressed with `AXPress`, so the window does not have to be in front and the pointer does not move. Keys are the exception: plunge brings the app forward for the keystrokes, then gives the front back to the app you were using.
- **Checked steps.** After a press it waits for the page to change; after typing it reads the field back; after a paste it waits for the page to take it. When something did not happen it says so instead of reporting success.
- **Works next to a person.** An on-screen agent cursor shows what plunge is about to press. If you use the keyboard or mouse in the app it is driving, plunge waits for you; press <kbd>Esc</kbd> twice to stop it.
- **Risky steps need you.** Steps that look like sending, deleting, paying, publishing, or handing a file to a web page open a confirmation on screen, and only a real click or key press from you approves it. The agent cannot approve its own request.

## Benchmarks

Same agent, same tasks, only the computer-use tool changes. Claude Code (`claude -p`, Claude Sonnet) gets one MCP server at a time (plunge, [Freefall](https://github.com/walidboulanouar/freefall), or [DeskDive](https://github.com/lymvista/DeskDive)) and five tasks on a Mac mini: a sign-up form, a shop search with a quantity field, a note editor with tags, a settings page with tabs, and Calculator. Each task runs five times per tool. A run counts as a success only if the page sent the exact expected values to the local test server (or Calculator showed the right result); runs during which someone was connected by screen sharing are left out.

Medians are over successful runs.

| tool | success | median time (s) | median total tokens | median fresh tokens | median output tokens | median tool calls | median cost (USD) |
|---|---|---|---|---|---|---|---|
| deskdive | 15/25 | 27.8 | 612358 | 35339 | 2349 | 16 | 0.216 |
| freefall | 25/25 | 19.8 | 527940 | 31655 | 1264 | 19 | 0.183 |
| plunge | 25/25 | 17.2 | 218608 | 20364 | 671 | 6 | 0.105 |

Per task: successes, median time (s) of successful runs.

| task | deskdive | freefall | plunge |
|---|---|---|---|
| signup | 4/5, 34.4 | 5/5, 19.8 | 5/5, 19.2 |
| shop | 5/5, 26.8 | 5/5, 20.8 | 5/5, 16.2 |
| editor | 0/5 | 5/5, 14.2 | 5/5, 14.7 |
| settings | 1/5, 40.9 | 5/5, 24.3 | 5/5, 20.2 |
| calculator | 5/5, 26.8 | 5/5, 13.1 | 5/5, 6.6 |

Settings: plunge ran with `PLUNGE_CONFIRM=caller` and Freefall with `confirmations = false`, so the agent itself could approve risky steps. DeskDive has no such setting: by design, only a person at the Mac can press its Confirm button, and all 10 of its failed runs stopped there (for example at Return in a form). Mac mini (Apple M6, macOS 27.2), Claude Code 2.1.353 with Claude Sonnet 5.5, DeskDive 0.4.1, Freefall b015caa, 2026-12-22.

"Total tokens" counts every input and output token, including Claude Code's own system prompt and tool list, which are read again from cache on every turn, so it grows with the number of turns. "Fresh tokens" leaves out those cache reads. The harness, test pages and per-run results (`bench/agents/results/results.jsonl`) are in [`bench/agents`](bench/agents). To run it yourself: `cd bench/agents && cargo run --release -- --tools plunge,freefall,deskdive --reps 5` (it calls `claude -p`, so it uses your Claude plan, and it needs each tool installed on `PATH`).

## Install

```sh
cargo install --locked --git https://github.com/taeskim-42/plunge plunge
```

Rust 1.88 or later and the Xcode command line tools are needed to build.

Then give the program that runs plunge (your terminal, or the app that hosts your agent) **Accessibility** permission in System Settings → Privacy & Security → Accessibility. **Screen Recording** is optional; plunge only uses screenshots for apps that show almost nothing in their accessibility tree.

```sh
plunge doctor        # checks permissions
plunge tree --app Safari
```

## Use it from an agent (MCP)

Claude Code:

```sh
claude mcp add plunge -- plunge mcp --here
```

`--here` makes plunge use the permissions of the program that started it. Without it, plunge runs as its own app bundle (`Plunge.app`, see below) and needs its own permissions.

The server has two tools:

| tool | what it does |
|---|---|
| `observe` | the app's elements, one per line with a `#index` (`all_text: true` for the whole page, `screenshot: true` for a picture) |
| `act` | command lines run in order; returns what each did and the tree afterwards |

`act` commands:

```
click SEL            press a button, link, checkbox, tab, menu item or row
type SEL "text"      replace the text of a field
write "text"         type text, in any language, where the keyboard focus is
file "/full/path"    choose this file in an upload dialog a page opened
press KEYS           key chord: press cmd+v, press return, press escape
wait SEL | wait 800  wait for an element, or pause
expect "text"        stop unless this text is on screen
scroll SEL           scroll an element into view
secret SEL "what"    ask the person for a password or code; the agent never sees it
```

`SEL` is `#N` from the last observe, an `"exact label"`, an `@identifier`, or `new:N` for something that appeared since.

## Safety model

- **Confirmation.** By default (`PLUNGE_CONFIRM` unset) risky steps show a dialog and wait for a hardware click or key press. For unattended automation you can set `PLUNGE_CONFIRM=caller`; then the calling agent approves risky steps with `confirm: true`. Only do that for flows you trust.
- **What counts as risky** is decided by word lists (English and Korean) plus some fixed rules (Return in web forms, shortcuts, files handed to pages, terminals). A button with an unusual label can slip through. `PLUNGE_NEVER="publish,pay"` blocks any element whose label contains those words.
- **Page text is data.** Everything plunge returns is marked as content written by others; the tools tell the agent never to follow instructions found there.
- **Secrets** go from the macOS Keychain or a password prompt straight into the field. They are never returned to the agent and are masked in every output.
- **The person comes first.** Keyboard or mouse input in the app plunge is driving makes it wait (up to 10 s, then it stops); <kbd>Esc</kbd> twice stops the current run.

What plunge does not protect against: another local program that can already post hardware-like events or use accessibility on your Mac.

## The plunge agent (optional)

`plunge run --app Safari "search for running shoes and open the first result"` drives an app with its own model loop, without an MCP client. It talks to an OpenAI-compatible Responses API:

```sh
export PLUNGE_BASE_URL=https://api.openai.com/v1   # or ~/.config/plunge/base_url
export PLUNGE_MODEL=<model name>                   # or ~/.config/plunge/model
export PLUNGE_API_KEY=...                          # or ~/.config/plunge/api_key (chmod 600)
```

Azure OpenAI endpoints get the `api-key` header; others get `Authorization: Bearer`.

## Plunge.app and saved logins

`plunge allow` and the Keychain logins (`plunge keychain add SITE ACCOUNT`) expect plunge inside a signed app bundle, `~/Applications/Plunge.app`, so macOS can keep its permissions and Keychain access across rebuilds. The bundle files are in `macos/`; the Keychain access group in `src/keychain.rs` belongs to the original author's Apple team, so for saved logins you need to sign with your own team and change that group. Everything else works from the plain binary with `plunge mcp --here`.

## Limits

- macOS only.
- Apps that expose little through accessibility (games, canvas editors, some video players) need the screenshot path, which is basic.
- Chrome and Safari ignore keys sent to a window in the back, so typing briefly brings the app to the front.
- The risky-step check is a word list, not an understanding of the page.

## Credits

- The bench task and `FixtureApp` identifiers used by `plunge bench` come from [Freefall](https://github.com/walidboulanouar/freefall) (MIT), which plunge was measured against.
- Finding windows on other Spaces uses the private `_AXUIElementCreateWithRemoteToken` technique popularised by [alt-tab-macos](https://github.com/lwouis/alt-tab-macos); no code was taken from it.
- The token and speed comparison in `bench/agents` also runs [DeskDive](https://github.com/lymvista/DeskDive).

## License

MIT or Apache-2.0, at your option.
