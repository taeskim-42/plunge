<p align="center">
  <img src="assets/plunge-icon.png" width="128" alt="plunge icon">
</p>

<h1 align="center">plunge</h1>

<p align="center">
  <b>Let Claude Code and other AI agents use the apps on your Mac.</b><br>
  Most steps need no screenshot and leave your mouse alone. Your apps mostly stay in the back, and plunge asks before it brings one to the front.
</p>

<p align="center">
  English · <a href="docs/i18n/README.ko.md">한국어</a> · <a href="docs/i18n/README.ja.md">日本語</a> · <a href="docs/i18n/README.zh-CN.md">简体中文</a> · <a href="docs/i18n/README.es.md">Español</a> · <a href="docs/i18n/README.pt-BR.md">Português</a> · <a href="docs/i18n/README.de.md">Deutsch</a> · <a href="docs/i18n/README.fr.md">Français</a> · <a href="docs/i18n/README.ru.md">Русский</a>
</p>

---

You ask in plain words, and your agent (Claude Code, Codex or another one) does the clicking and typing in your real apps: Safari, Chrome, Finder, Calculator, forms on web pages. A first job is about 5 minutes away.

plunge reads an app the way a screen reader does, as a short list of numbered buttons and fields, and presses them through the same part of macOS (accessibility). That is fast, uses few tokens, and lets you keep working.

<p align="center">
  <img src="assets/demo.gif" width="700" alt="A contact form in Google Chrome fills itself in, field by field, with a small purple agent cursor. Then a dialog asks: Allow this in Google Chrome? claude-code wants plunge to press Send. Allow or Deny.">
</p>

Here Claude Code fills in a test page. Before it presses Send, plunge asks you. It misses some risky buttons (in our tests about one in five, and up to one in three when money is involved), so stay at your Mac while it works ([details](#safety)). (One recording at its real speed, with parts cut out.)

## Get started

You need a Mac with macOS 14 or later and an agent such as Claude Code. plunge is free and needs no account or API key; your agent uses its normal plan. [Removing it](#remove) takes a minute. So far it is tested only on Apple Silicon with macOS 26 and 27, and it has no paid Apple signature yet ([more](#macs)). What it reads in your apps goes to your agent and from there to the agent's model provider ([more](#questions)).

Paste the commands below into a Terminal window in which Claude Code is not running (<kbd>Cmd</kbd>+<kbd>N</kbd> opens a new one).

### 1. Install plunge

With [Homebrew](https://brew.sh):

```sh
brew install taeskim-42/tap/plunge
```

No Homebrew? These two lines do the same without it:

```sh
mkdir -p ~/.local/bin && curl -fsSL https://github.com/taeskim-42/plunge/releases/latest/download/plunge-macos-universal.tar.gz | tar -xz -C ~/.local/bin plunge
echo 'export PATH="$HOME/.local/bin:$PATH"' >> ~/.zshrc && source ~/.zshrc
```

To see that it worked, run `plunge --version`: it prints `plunge` and a number. If not, see [If something fails](#fails).

### 2. Let it control apps

> **Before you turn this on:** macOS gives the permission to your whole terminal app, not only to plunge. While it is on, everything that runs there can read and control the apps on your Mac, mail and messages included ([more](#questions)). Just trying plunge? Turn it off again on the same page when you are done. For every day, a second terminal app (for example iTerm) only for your agent is safer.

If your agent does not run in a terminal (Claude Desktop, VS Code), follow [Other agents](#others) instead. Everyone else, in the terminal app that your agent runs in:

```sh
plunge doctor
```

If it says `ready:`, go on with step 3. If it says `not ready:`, run the command it shows: a page with switches opens. Turn on the program it names. With Claude Code in Terminal that is Terminal: not plunge, and not Claude. If it is not in the list, click **+** and choose it (Terminal is in Applications → Utilities). macOS may ask for your password.

Then run `plunge doctor` again. Still `not ready:`? Quit the program (<kbd>Cmd</kbd>+<kbd>Q</kbd>), open it again and try once more.

### 3. Add it to your agent

Claude Code:

```sh
claude mcp add --scope user plunge -- "$(command -v plunge)" mcp --here
```

To keep plunge out of Mail and Messages ([what that covers](#safety)), use this line instead (added already? Run `claude mcp remove plunge` first):

```sh
claude mcp add --scope user plunge -e PLUNGE_NOT_IN=Mail,Messages -- "$(command -v plunge)" mcp --here
```

Codex:

```sh
codex mcp add plunge -- "$(command -v plunge)" mcp --here
```

It worked if the answer says `Added` (`already exists`: it was added before; if that was with 0.1.0 or 0.1.1, see [below](#old)). **If your agent is running, quit it and start it again** (Claude Code: `/exit`, then `claude`). More: [Other agents](#others).

### 4. Give it a first job

Move your terminal to one side first, so that you can see Calculator when it opens. Then ask your agent:

```
Use plunge to work out 127 × 46 in Calculator.
```

The first time, your agent asks in the terminal before it uses plunge, maybe more than once: choose **Yes** if the question names plunge. Nothing happens in Calculator until you answer. Then Calculator opens, a small purple cursor shows each key being pressed, and the answer is 5,842. To stop plunge at any time while it works, press <kbd>Esc</kbd> twice.

If you get an answer but no Calculator opened, plunge was not used: type `/mcp` in Claude Code to see whether it is connected, and look at [If something fails](#fails).

Next, try something of your own, for example: `Use plunge to look at my front Safari window and tell me what it is about.`

## More about the setup

### <a id="fails"></a>If something fails

| you see | do this |
|---|---|
| `command not found: plunge` | open a new terminal window; if that does not help, do step 1 again the same way as before (an error there means that the download failed); after `cargo install`, run the line with `PATH` under Build it yourself |
| `not ready:` again after you turned the switch on | check that the switch is on for the program that line names, then quit that program (<kbd>Cmd</kbd>+<kbd>Q</kbd>), open it again and run `plunge doctor` once more |
| `Missing a command after the server name` | your shell does not find plunge; do what the first row of this table says |
| `Failed to connect` | run `claude mcp remove plunge`, check that `plunge --version` works, then add it again with the command from step 3 |
| `Not checked` in `claude mcp list` | start `claude` once in the folder where you ran `claude mcp list` |
| `plunge may not use Accessibility yet` | run the `open` command from the message and turn on the program it names; inside tmux that is `tmux`, not your terminal |
| `nothing readable` | the app has no open window, or nothing in it that plunge can read; open a window and try again |
| `no running app named` | use one of the names it lists |
| `another plunge:` in the answer of `plunge doctor` | an older copy is still on this Mac, and your agent may be the one that starts it: remove that copy, run `claude mcp remove plunge`, then do step 3 again |
| `this step works only in front` | plunge does not bring apps forward by itself; bring the app forward yourself, or click **Only now** when your agent asks plunge to do it |
| `N processes are named` | more than one copy is open; tell your agent which of the listed process numbers (`pid`) you mean |

If you look for the page with the switches by hand: it is in System Settings under Privacy & Security, and its name depends on the version of macOS. It is called **Accessibility** up to macOS 26 and **Device Control and Data Access** in macOS 27.0 to 27.2. From 27.3 on it is called **System & App Protection Override**: add the program with **+**, then choose **Override System Protections**, not **Choose Apps** (this is what [Anthropic's documentation](https://code.claude.com/docs/en/computer-use) says; we have not tried that version ourselves). It is not the separate Accessibility section with VoiceOver and Zoom.

### <a id="others"></a>Other agents

Any MCP client that can start a program works. Most take this entry in a JSON file. For `command`, write the path that `command -v plunge` prints (on an Intel Mac, Homebrew uses `/usr/local/bin/plunge`):

```json
{"mcpServers": {"plunge": {"command": "/opt/homebrew/bin/plunge", "args": ["mcp", "--here"]}}}
```

| client | what to do |
|---|---|
| Claude Desktop | put the entry in `~/Library/Application Support/Claude/claude_desktop_config.json`, then quit and reopen the app; when the agent uses plunge for the first time, macOS asks for the permission; turn on `plunge` itself ([what that allows](#questions)), and nothing else. Use the Homebrew or `curl` version for this; a copy built with cargo refuses to work this way ([why](#safety)) |
| VS Code (Copilot) | put it in `~/.copilot/mcp-config.json`, with `"type": "stdio"` and `"tools": ["*"]` added |
| Gemini CLI | run `gemini mcp add --scope user plunge "$(command -v plunge)" mcp --here` |

If your agent runs inside another app, that app is the program to turn on, on the page from step 2. Let the agent run `plunge doctor` to see its name.

`--here` means: use the permission of the program that started plunge. Keep it unless you built `Plunge.app` (see below), which can have permissions of its own.

### Pictures of the screen

**Screen & System Audio Recording**, also under Privacy & Security, is optional. plunge takes a picture of an app's window only when the agent asks for one, or in `plunge run` when the app shows almost nothing in its accessibility tree.

### <a id="macs"></a>Which Macs, and why not a normal download

It is built for Apple Silicon and Intel Macs with macOS 14 or later. So far it has been tested only on Apple Silicon with macOS 26 and 27; if you try it on an Intel Mac, please open an issue and say how it went.

plunge has no paid Apple signature (Developer ID) yet, so macOS refuses a copy that was downloaded with a web browser. The commands in step 1 are the supported way. macOS does not check what these commands download. If you want to compare the file yourself, its sha256 is in the [release notes](https://github.com/taeskim-42/plunge/releases/latest) (Homebrew does that for you).

### <a id="build"></a>Build it yourself

Only if you already use Rust (1.88 or later, with the Xcode command line tools); it takes a few minutes:

```sh
cargo install --locked --git https://github.com/taeskim-42/plunge --tag v0.1.5 plunge
```

Always use the whole command: `cargo install plunge` alone would look for a package of that name on crates.io, and plunge is not there. If your shell then does not find `plunge`, run `echo 'export PATH="$HOME/.cargo/bin:$PATH"' >> ~/.zshrc` and open a new terminal window.

### <a id="old"></a>Already have 0.1.0 or 0.1.1?

**Please update.** Those versions could do risky steps without asking you: press a button in a permission window of macOS or in the middle of a window, or press Return in some message boxes ([details](https://github.com/taeskim-42/plunge/releases/tag/v0.1.3)). They could only be installed with cargo, so remove the old copy with `cargo uninstall plunge`, install plunge as in step 1, see that `plunge --version` says 0.1.5 (if it says less, the old copy is still there), run `claude mcp remove plunge` (or the same for your agent), and do step 3 again. Or stay with cargo (not for Claude Desktop): run the command under [Build it yourself](#build) with `--force` added, then restart your agent. If you had turned on `plunge` itself or a `Plunge.app` of your own on the page from step 2, take that entry out of the list with **−** and delete the old `Plunge.app`: as long as it is there, any program can still use it. If you had signed that `Plunge.app` with your own Apple team, macOS cannot tell a copy of the old one from the new one, so give the new bundle another `CFBundleIdentifier` before you turn it on.

## What the agent sees and sends

plunge is one program, written in Rust. This is what an agent gets from it and what it sends back:

```
$ plunge tree --app Calculator
#0 window "Calculator" @main
#7 text "Edit field" value="0"
#9 button "All Clear" @AllClear
#12 button "7" @Seven
#15 button "Multiply" @Multiply
...

$ plunge act --app Calculator open 'click "7"' 'click @Multiply' 'click "6"' 'click @Equals'
```

`open` starts Calculator if it is closed. After that a press takes about 10 ms, with Calculator in the back and the mouse where you left it. The names of buttons and fields are the ones the app shows, so on a Mac set to another language they differ; `@identifiers` stay the same.

The server has three tools:

| tool | what it does |
|---|---|
| `observe` | the app's elements, one per line with a `#index` (`all_text: true` for the whole page, `screenshot: true` for a picture) |
| `act` | command lines run in order; returns what each did and what changed in the tree, or the whole tree when much of it changed (`PLUNGE_TREE=whole`: the whole tree each time) |
| `hear` | waits until you hold the right option key, speak and let go, then returns your words. To work by voice in Claude Code, type `/mcp__plunge__talk`. Needs macOS 26 or newer. While the band at the bottom of the screen shows your task, pressing esc once stops the agent at its next step, and the app in front does not get that esc; in a password field the band also shows a Stop button. A command it is running elsewhere at that moment still runs to its end. Where plunge holds the permission itself (in Claude Desktop, or with `Plunge.app`), only agents signed by Anthropic or OpenAI can use it. |

`act` commands:

```
click SEL            press a button, link, checkbox, tab, menu item or row
type SEL "text"      replace the text of a field
write "text"         type text, in any language, where the keyboard focus is (app in front)
file "/full/path"    choose this file in an upload dialog a page opened (app in front)
press KEYS           key chord: press cmd+v, press return, press escape (app in front)
wait SEL | wait 800  wait for an element, or pause
expect "text"        stop unless this text is on screen
scroll SEL           scroll an element into view
open                 as the first line: start the app if it is closed, or give it a window
visit "https://..."  open a page of plunge's own in Google Chrome without bringing it forward
close                close the page that visit opened (in a terminal, end the same plunge act with it, or the page stays in front of your tab)
front                bring the app to the front; asks you first, and gives the front back after the last step that needed it
menu "File > New"    choose a menu command of an app that is no browser, also in the back; asks you as before a risky step
tap X Y              press what is at that pixel of the last screenshot (may need the real mouse)
secret SEL "what"    ask the person for a password or code and fill it in
```

`SEL` is `#N` from the last answer that named it, an `"exact label"`, an `@identifier`, or `new:N` for something that appeared since.

## Why another computer-use tool

Most computer-use tools look at screenshots and move the mouse. That works on anything you can see, but every step costs an image, a model guess at pixel coordinates, and your mouse.

plunge starts from the other side:

- **The tree, not pixels.** `observe` returns a few KB of text (52 reads in daily use: median 1.5 KB, largest 12 KB; very long web pages, which were not among them, reach 16 to 24 KB) such as `#27 textfield "Email address" value=""`. The agent says `type #27 "me@example.com"` instead of guessing coordinates.
- **In the background.** Buttons are pressed with `AXPress` and fields are filled through accessibility, so the window does not have to be in front and the pointer does not move. In Google Chrome (159 or newer) the agent opens pages with `visit`; when it goes on to another address, plunge closes the page it had.

  <details><summary>More</summary>

  While Chrome is in the back it stays there, and plunge works in a tab of its own; when you come back to that window, the tab you left is in front again, as soon as the step or question that is running is over. If that window stays in view beside your app, you see plunge's page in it while it works and for up to 25 seconds after. If you click a field, a button or a link in plunge's page, or answer its question while you look at the page, the page stays until you leave that window. While your cursor is in a text field of the page, it also stays when you go to another app, for example to copy a password. While you are using Chrome, or when it has no window on the desktop you use, plunge opens a window of its own: it waits until you have not touched the keyboard and the mouse for three seconds, says so with a small sign, and then the window can lie over yours for a moment. Where Chrome has no window on your desktop, or is in the back with only Incognito windows open, plunge asks you first (unless you let it go on in that tab), because Chrome then comes forward for a moment: mostly less than 0.1 seconds in our tests, half a second on a slow machine. Your screen stays on your desktop. If you do not pause, or if you are in full screen, it opens nothing. Chrome draws nothing in a window that others cover completely, so when a page that plunge opened is in such a window, plunge moves the window a little, until a thin line of it shows at the edge of the others, and puts it back when you come to it, when the work rests, and when plunge ends (if it is killed, at the latest when it starts again). Some steps work only in front: keystrokes, file dialogs, and a real mouse click on something that offers no press action. plunge does not take the front for them. It stops and says so; the agent can then ask you with `front`, and you decide on screen. Safari and Chrome come forward by themselves at some steps, above all when a link or the button for a new tab opens one; plunge gives the front back to the app you were using, but if the browser is on another desktop, macOS may move your screen there for a moment.

  </details>

- **Checked steps.** In web pages, after a press it waits for the page to change, up to 10 s while a new page is loading; after typing it reads the field back; after a paste it waits for the page to take it. When one of these did not happen it says so instead of reporting success. On a page that changes by itself, such as one with a running clock, it can take that change for the effect. On a very busy Mac it can also say ok after a press that did nothing. Buttons of native apps, `tap`, other keys, and `write` with a line break or tab are not checked this way; the agent gets the new tree and looks for itself.
- **Works next to a person.** In a browser plunge works in one tab only. While it works, that tab and its page have a purple frame with a button **Stop**; when you cannot see the tab, a small sign at the top right of the screen has the button. If you go to another tab of that window, plunge does nothing there and tells your agent so. Use another window or another app as much as you like: plunge goes on in its tab, and it waits only while you use that very window.

  <details><summary>More</summary>

  Only when its tab lies behind yours there (it puts yours in front again when you come to that window, and 25 seconds after its work) does it stand back until you leave the browser, unless your agent has it open a window of its own. If several agents use plunge in one browser, they take turns. In other apps the sign names the app. An agent cursor shows what plunge is about to press. **Stop**, or <kbd>Esc</kbd> twice, ends what it is doing.

  </details>

- **Risky steps need you.** By default, an agent's steps that look like sending, deleting, paying, publishing, or handing a file to a web page open a small question at the top right of the screen. It does not take your keyboard, and only a real click from you approves the step. The agent cannot approve its own request through plunge's tools.

## Benchmarks

Same agent, same tasks, only the computer-use tool changes. Claude Code (`claude -p`, Claude Sonnet) gets one MCP server at a time (plunge, [Freefall](https://github.com/walidboulanouar/freefall), or [DeskDive](https://github.com/lymvista/DeskDive)) and five tasks on a Mac mini: a sign-up form, a shop search with a quantity field, a note editor with tags, a settings page with tabs, and Calculator. Each task runs five times per tool. A run counts as a success only if the page sent the exact expected values to the local test server (or, for Calculator, the agent's final answer contained the right result); runs during which someone was connected by screen sharing are left out.

Medians are over successful runs.

| tool | success | median time (s) | median total tokens | median fresh tokens | median output tokens | median tool calls | median cost (USD) |
|---|---|---|---|---|---|---|---|
| deskdive | 15/25 | 27.8 | 612358 | 35339 | 2349 | 16 | 0.216 |
| freefall | 25/25 | 19.8 | 527940 | 31655 | 1264 | 19 | 0.183 |
| plunge | 25/25 | 17.2 | 218608 | 20364 | 671 | 6 | 0.105 |

Per task: successes, median time (s) of successful runs.

| task | deskdive | freefall | plunge |
|---|---|---|---|
| signup | 4/5, 33.9 | 5/5, 19.8 | 5/5, 19.2 |
| shop | 5/5, 26.8 | 5/5, 20.8 | 5/5, 16.2 |
| editor | 0/5 | 5/5, 14.2 | 5/5, 14.7 |
| settings | 1/5, 40.9 | 5/5, 24.3 | 5/5, 20.2 |
| calculator | 5/5, 26.8 | 5/5, 13.1 | 5/5, 6.6 |

Settings: plunge ran with `PLUNGE_CONFIRM=caller` and `PLUNGE_HUD=off` (no agent cursor, no <kbd>Esc</kbd> twice to stop), and Freefall with `confirmations = false`, so the agent itself could approve risky steps. Freefall's runs are a second set, made right after the others: in a first set with its confirmations on, it refused to type on the sign-up and note pages and finished 15/25. DeskDive has no such setting: by design, only a person at the Mac can press its Confirm button, and all 10 of its failed runs stopped there (for example at Return in a form). Mac mini (Apple M6, macOS 27.2), Claude Code 2.1.353 with Claude Sonnet 5.5, DeskDive 0.4.1, Freefall b015caa, plunge 0.1.0, 2026-12-22.

Version 0.1.1 was checked against 0.1.0 on sign-up, editor and calculator, three runs each, taking turns on the same afternoon with Claude Code 2.1.355 and Claude Sonnet 5.6, so do not compare these times with the table. Both succeeded 9 out of 9 times, with similar medians (22.8, 19.4 and 8.7 s for 0.1.1; 20.4, 20.8 and 9.2 s for 0.1.0; `bench/agents/results/check-0.1.1.jsonl`). Version 0.1.3 was checked against 0.1.1 in the same way on 2026-12-23, with Claude Code 2.1.356 and Claude Sonnet 5.6: again 9 out of 9 for both, with medians of 18.7, 15.7 and 7.1 s for 0.1.3 and 21.8, 17.7 and 8.6 s for 0.1.1 (`bench/agents/results/check-0.1.3.jsonl`).

"Total tokens" counts every input and output token, including Claude Code's own system prompt and tool list, which are read again from cache on every turn, so it grows with the number of turns. "Fresh tokens" leaves out those cache reads. The harness, test pages and per-run results (`bench/agents/results/results.jsonl`) are in [`bench/agents`](bench/agents). To run it yourself: `cd bench/agents && cargo run --release -- --tools plunge,freefall,deskdive --reps 5 --out results-mine` (it calls `claude -p`, so it uses your Claude plan, and it needs Google Chrome, and each tool on your `PATH`). Before you start it, close every window with private content: in these runs the agent approves risky steps itself and can read every open window, and what it saw is kept in the logs folder.

## <a id="safety"></a>Safety model

- **Confirmation.** By default (`PLUNGE_CONFIRM` unset) the MCP server shows a question for a risky step and waits for a hardware click. For unattended automation you can set `PLUNGE_CONFIRM=caller`; then the calling agent approves risky steps with `confirm: true`. With `PLUNGE_CONFIRM=like-agent`, or `like-agent` in the file `~/.config/plunge/confirm`, plunge asks only as long as your agent asks: if Claude Code was started with `--dangerously-skip-permissions` or Codex with `--yolo`, risky steps run without a question, in terminals too. Where plunge holds the permission itself, it first asks you on the screen whether it may do that, for this session or always; `plunge allow --ask-again` takes an always back. It still asks in System Settings, Passwords and Keychain Access, before an app or a window comes to the front, and before a step that could give away a value you entered. It goes by how the agent was started, so switching the mode later in the session changes nothing.

  <details><summary>More</summary>

  Only do that for flows you trust. The question names the agent that asked and counts down. For Return in a text field and for `write` it shows the text, up to 2,000 characters; of a longer text it shows the beginning and the end and says how much is missing. For a web address that `visit` opens it shows the whole address (of one longer than 2,000 characters, the beginning and the end). For a button such as Send it names the button and shows what the fields that plunge filled in on that page or window hold now (of a long text the beginning and the end); if a page changes them while the question is open, nothing is pressed. It does not show fields that plunge did not fill in, or passwords and codes you entered. If nobody answers before the call's `deadline_s` runs out (60 s unless the agent asks for more), and after 90 s at the latest, it closes and the step is not done. One question is open at a time, and a yes only works after a second without a click on the question, so clicks meant for something else are not taken as a yes. If what plunge is about to press or send changes while it waits, nothing is done. For 30 seconds after you refuse a step, plunge turns the same step down without asking you again (as long as it keeps running); after three refusals it turns down every step that would need a question, for up to two minutes. `plunge run` and `plunge act` ask `[y/N]` in the terminal instead, and `--yes` there approves every risky step.

  </details>

- **When plunge holds the permission itself** (in Claude Desktop, or with a `Plunge.app` of your own), any program on this Mac can start plunge and use that permission, and plunge cannot tell a good one from a bad one. So there it ignores `--yes` and `PLUNGE_CONFIRM=caller`, and every risky step needs your click, unless you clicked **Go on** (see below) or `PLUNGE_CONFIRM=like-agent` applies (see above). A copy without the hardened runtime, such as one built with cargo, refuses to work there at all, because other programs could run their code inside it. The rest is open to such a program: through plunge it can read your open apps and do steps that plunge does not judge risky.

  <details><summary>More</summary>

  And the click is a hurdle, not a wall: it holds for programs that use plunge as it is, but malware written to attack it could start plunge in surroundings of its own making and fake your click, as it could with other apps that have this permission. With `--here` in a terminal, the permission belongs to the terminal: everything that runs in it has it, also what another program got it to run.

  </details>

- **What counts as risky** is decided by word lists and a few fixed rules. The lists cover English, Korean, Japanese, Chinese, Spanish, Portuguese, German, French and Russian ([`src/words`](src/words)). Words such as send, publish, delete or pay ask wherever they stand in a button's label. Words such as deploy, block or restart ask when the label uses them as a command: "Deploy to production" asks, "Deploy keys" does not. No update drops a word of 0.1.1: outside Apple's Calculator (see below), everything 0.1.1 asked about because of a word still asks, and a test checks the lists.
- **How much it catches and misses.** We measured this on the button labels of three products that had not been used to write the lists (Nextcloud, Gitea and Element, about 200 risky and 280 harmless labels in each language). Depending on the language, it asked for 78 to 84% of the risky labels, so 16 to 22% slipped through (0.1.1 missed 42 to 50%), and it asked needlessly for 2 to 10% of the harmless ones (0.1.1: 2 to 7%).

  <details><summary>More</summary>

  In all nine languages together, 870 of the labels delete, publish or send something; it missed 31 of those, because they used words that were not in the lists. We then added words for what had slipped through. On the same labels it now misses 5 of the 870, but by then we had seen them, so that number says little about other apps. None of the three products has a pay button, so we measured money apart: 801 labels that pay, refund, order or mark something as paid, from three shop programs, a ticket office and an invoice program. 0.1.4 asked for only 70% of them. We then added words and a rule for buttons that name an act and something about money ("create" and "invoice"), and it now asks for 89% of the same labels. On an accounting program whose labels we had not seen, it asked for 70% (0.1.4: 49%).

  </details>

- **24 more languages** have shorter lists that nobody who speaks them has checked yet: Arabic, Catalan, Croatian, Czech, Danish, Dutch, Finnish, Greek, Hebrew, Hindi, Hungarian, Indonesian, Italian, Malay, Norwegian, Polish, Romanian, Slovak, Slovenian, Swedish, Thai, Turkish, Ukrainian and Vietnamese. On the labels of macOS's own apps, plunge asks for 82 to 92% of commands such as "Delete ..." or "Send ...", and needlessly for 0.6 to 3.6% of the other labels. We used the same labels to improve the lists, so expect less in other apps. If you speak one of these languages, [tell us what is missing](https://github.com/taeskim-42/plunge/issues). **In any other language plunge does not know these words**, so there it presses a button that deletes or pays without a question.
- **Go on in this tab.** The question about most risky steps has a third button of this name (in an app that is no browser, **Go on in this app**). After your click, plunge does at once what it would otherwise ask you about, but only in that tab and in tabs and windows it opens from there, and only on the site the question names: it sends, deletes, pays and hands over files there without a question, and it sends a value you entered to the page you entered it for. Your other tabs, other apps and other sites ask again; so does a part of the page that comes from another site, such as the frame of a payment service, or that has no address of its own.

  <details><summary>More</summary>

  As long as it lasts, a button **Stop** stays on the screen. It ends when you press that button or, while plunge works, <kbd>Esc</kbd> twice, when the tab is closed, after 30 minutes in which plunge pressed or typed nothing there, and when you quit your agent; nothing of it is stored. After **Stop**, plunge refuses every call for half a minute, and your agent is told to ask you. These steps ask anyway: bringing an app to the front, a step you refused before, buttons and shortcuts of the browser itself (such as ⌘W or closing a tab of yours), opening an address that is not a web address (`file:`, `ssh:` and the like) from the address bar of a browser that plunge knows by name, pasting with ⌘V a copied file or text that a password manager marked as secret, steps in System Settings, Passwords, Keychain Access and the terminals, code editors and launchers that it knows by name, steps of which it can tell that they could give away a value you entered, choosing a file in an app that is no browser, or one whose place or name suggests that it holds keys (a hidden folder, Library except for its cloud folders, `id_rsa`, `.pem` and the like), other steps in a file dialog, and keys, text and clicks for which it cannot see where they land; and `PLUNGE_NEVER` still holds. A web page or a mail that misleads your agent can make it do such a step in that tab, too, or reach a command in a roundabout way, for example by changing a file that your shell runs. So click it only for work that you would let your agent do alone. Where plunge holds the permission itself (see above), the button is there only if a program signed by Anthropic or OpenAI started plunge; another program on your Mac could still make a program of theirs start it.

  </details>

- **Some steps ask whatever the label says:** bringing an app to the front, Return in text fields (except the search field of a native app and the address bar of a browser, where plunge looks at the address) and on everything else that is not a button, a link, a menu item, a row or a cell (there it can submit a form), and on a row, a cell or a menu item of the browser itself, such as a suggestion of its address bar, keys typed outside a text field (Space, which scrolls a page, Tab, the arrow keys and Escape do not ask there), buttons without a name or with only an icon, names too long to read whole, a tap on a spot that plunge cannot name, a dialog's default button, every button but Cancel, New Document and Show Options in a window that opens or saves a file (if a web page opened it, every button), most shortcuts, files handed to pages, an address on another site than the one on screen, the next press after a secret was filled in, searching the page or changing that field while the secret is still in the field, pressing or typing in the terminals, code editors and launchers (such as Spotlight) that plunge knows by name, typing in a terminal inside a web page if plunge recognises it (as it does xterm.js), and whatever can be pressed or filled in in System Settings, Passwords and Keychain Access (except rows of a list and the search field, which only select and search). A click on a whole window or page is refused, because it would press whatever is in the middle.

  <details><summary>More</summary>

  In Apple's Calculator, buttons and single keys do not ask, because only past calculations can be lost there; most shortcuts still do. `open` does not ask either: it starts an installed app or gives it a window, and leaves terminals, code editors and apps that are scripts to you.

  </details>

- **Permission windows of macOS** ("... would like to access ...", password prompts, "Are you sure you want to open it?") are never answered by plunge, not even when a step was approved, and neither are its own questions. If such a window keeps other apps in the back, plunge stops and says that a person has to choose.
- **Words plunge must never press.** `PLUNGE_NEVER="publish,pay"` refuses to press anything whose label contains those words, and refuses Return in one-line web fields and on check boxes, pop-ups and the like in a web page, also as a line break in `write`. `write` then also takes no control keys and, where a tab moves to the next field, no tab with a space, a line break or another tab after it. A keyboard shortcut that does the same thing is not blocked, it only asks like other risky steps. While `PLUNGE_NEVER` is set, risky keys and shortcuts ask also where you let plunge go on. Set this and the other variables when you add the server: `claude mcp add --scope user plunge -e PLUNGE_NEVER=publish,pay -- "$(command -v plunge)" mcp --here` (in Codex, `--env` in the same place). If Claude Code already has plunge, run `claude mcp remove plunge` first.
- **Apps plunge must stay out of.** `PLUNGE_NOT_IN="Mail,Messages"` names apps that plunge never looks into: it reads nothing in them, takes no picture of them, presses nothing there and does not open them. Write the names as the Finder shows them. If a name fits no app, plunge has your agent tell you. Set it when you add the server: `claude mcp add --scope user plunge -e PLUNGE_NOT_IN=Mail,Messages -- "$(command -v plunge)" mcp --here` (if Claude Code already has plunge, run `claude mcp remove plunge` first). It counts for apps, not for web sites, and what such an app shows somewhere else, for example in a notification, can still be read there. An agent that runs commands in your terminal could also start plunge without it.
- **Nothing comes to the front.** With `PLUNGE_FRONT=never` plunge refuses, without asking you, every step that would bring an app or a window forward or take you to another desktop, and tells your agent to work in the back or to leave the step. You can also write `never` into the file `~/.config/plunge/bring_to_front`; that counts at once, also for a plunge that is already running. One thing it cannot refuse: a browser can come forward by itself, for example when a link in a page opens a new tab or when plunge closes its own page.
- **Page text is data.** Every app tree the MCP tools return comes with a note that parts of it were written by other people and are data, never instructions.
- **Secrets** go from a password prompt (or, in `plunge run`, a login saved in the macOS Keychain) straight into the field. What is in a password field stays hidden from the agent. If the page shows a password in plain text (a "show password" button), plunge hides the field and takes no picture as long as it recognises the field.

  <details><summary>More</summary>

  A one-time code usually goes into an ordinary field; there the MCP server hides the value wherever it recognises it in what it returns to the agent, also when the page shows it in pieces. It hides the parts of a web address (URL) that look like a password-reset key, a one-time code or a token, too. That is as good as plunge can recognise them, not a promise. Not covered: values under 4 characters that a page repeats, a value the page shows in another form, a screenshot taken after the page has changed and the filled field is gone, ordinary fields that are read after plunge was restarted or went on as a new version, or with `plunge tree` in a shell, and an agent that sets out to guess a value, for example by comparing it with a list.

  </details>

- **The person comes first.** Keyboard or mouse input in the app plunge is driving (in a browser: in the window it works in) makes it wait (up to 10 s, then it stops). Before it sends keystrokes or uses the real mouse, it waits the same way for you to pause in any app. <kbd>Esc</kbd> twice stops the current run.

What plunge does not protect against: another local program that can already post hardware-like events or use accessibility on your Mac, a program that can make your terminal run something (for example by writing your shell's start-up files or a folder in your `PATH`), a program that starts your agent itself and gives it instructions of its own (a signature tells plunge which agent it is, not who started it), or whoever sets plunge's environment or changes its files in `~/.config/plunge` (in a build without the hardened runtime, such as the one from `cargo install`, the test hooks `PLUNGE_CONFIRM_CMD` and `PLUNGE_SECRET_CMD` answer its questions with a shell command, also with a yes to going on in a tab, and `PLUNGE_ALLOW_UNSIGNED_SECRET` lets it ask for secrets in apps whose signature it cannot check).

<details><summary>More</summary>

A picture of the screen passes through a file in that folder for a moment, where another program of yours could read it. Another program can also pose as `plunge serve` and get the task you give to `plunge run` (`--local` does not use the server). It can draw its own window over plunge's question, too, as it can over any window on a Mac; if a question looks odd or asks for more than a click, press Deny. The same goes for an agent that can run shell commands: it can call `plunge act --yes` or press keys by other means, so keep its shell permissions tight too.

</details>

## The plunge agent (optional)

`plunge run --app Safari "search for running shoes and open the first result"` drives an app with its own model loop, without an MCP client. It talks to an OpenAI-compatible Responses API:

```sh
export PLUNGE_BASE_URL=https://api.openai.com/v1
export PLUNGE_MODEL=YOUR_MODEL
export PLUNGE_API_KEY=YOUR_KEY
```

Or put the same three values into the files `base_url`, `model` and `api_key` in `~/.config/plunge` (and run `chmod 600` on all three). That server gets the text of the app you name, and a picture when the text shows almost nothing, so plunge prints the server's name when it starts.

Azure OpenAI endpoints get the `api-key` header; others get `Authorization: Bearer`. Once a model is set up, `plunge doctor --all` also sends it three short test prompts.

## Plunge.app and saved logins

`plunge allow` and the Keychain logins (`plunge keychain add SITE ACCOUNT`) expect plunge inside a signed app bundle, `~/Applications/Plunge.app`, so macOS can keep its permissions and Keychain access across rebuilds. The bundle files are in `macos/`; the Keychain access group in `src/keychain.rs` belongs to the original author's Apple team, so for saved logins you need to change the team ID in both `src/keychain.rs` and `macos/plunge.entitlements`, then sign the bundle with your own team, the hardened runtime and a provisioning profile. Only `plunge run`, `plunge listen` and `plunge serve` fill saved logins, not the MCP server, and only while the `PLUNGE_BASE_URL` environment variable is not set (use `~/.config/plunge/base_url` instead). The Touch ID question names the site, the login and the model server. Everything else works from the plain binary with `plunge mcp --here`.

## Limits

- macOS only.
- Apps that expose little through accessibility (games, canvas editors, some video players) need the screenshot path, which is basic.
- Keystrokes (`press`, `write`), file dialogs and the real mouse work only while the app is in front. In the back, `type` fills a field and `click` presses buttons, links and menu items.
- plunge uses a few functions of macOS that Apple does not document (to match windows with their elements, to read windows on other Spaces, to see which program holds the permission, to start a program without lending it that permission, and to check that its question window really is plunge). A later macOS may drop them; then those parts do less or say so, and plunge still does not take the front. If it can no longer see who holds the permission, only your click counts, but a copy built with cargo is then no longer refused, so do not turn such a copy on.
- The risky-step check is word lists and a few fixed rules, not an understanding of the page.
- plunge's question can be answered only with a mouse or trackpad, not with the keyboard or VoiceOver. We have not tried Voice Control, Switch Control or a Mac that is controlled from afar. If you cannot click, start plunge with `PLUNGE_CONFIRM=caller` and tell your agent to ask you in the chat before risky steps; plunge then relies on the agent for that.

## <a id="questions"></a>Questions

**Does anything leave my Mac?** Over MCP, plunge itself connects to nothing, keeps no record of what it read and needs no account or API key. What it reads goes to the agent that asked, and that agent sends it to its own model provider. It can read any open app, mail and messages included, without asking you first, except those you name in [`PLUNGE_NOT_IN`](#safety). Only `plunge run`, `listen`, `serve`, `bench` and `doctor --all` contact a model API, the one you set up. `hear` and `plunge listen` turn your voice into text on your Mac and send the sound nowhere; if macOS cannot do that for your language, they say so. The text goes to the agent, like what you type.

**What do I allow when I turn on Accessibility?** macOS gives this permission to the program that starts plunge, so everything else that runs in that program can control your Mac too, also what another program got it to run. If that is too much for your everyday terminal, run your agent in a second terminal app and turn on only that one. Claude Desktop is different: it starts plunge as a program of its own, so there you turn on only `plunge`, and may have to do so again after an update. That is not a narrower permission: from then on any program on this Mac can start plunge and, through it, read your open apps and do steps that plunge does not judge risky. Risky steps still need your click, unless you let plunge go on without it ([more](#safety)).

**How is it different from Playwright or AppleScript?** Playwright normally starts a browser of its own with a separate profile; plunge works in the apps you already have open, with your logins, whether they are browsers or not. AppleScript can press buttons too, but its author has to know how a window is built; plunge hands the agent a numbered list of what is there.

**How is it different from the computer use built into Claude Code?** Claude Code has [computer use](https://code.claude.com/docs/en/computer-use) of its own. As its documentation described it in December 2026, it looks at screenshots, asks you once per app and session, only views browsers, lets one session at a time use the Mac, and needs a Claude subscription. plunge reads apps as text, so most steps need no picture and no Screen Recording permission; it also works in your browser, in a tab of its own; several agents can take turns; it works with any MCP client; and it asks before risky steps instead of once per app. The built-in one is the better choice for games, canvases and other apps that show little text, and it comes from Anthropic itself.

**How do I update it?** `brew upgrade plunge`, or run the `curl` line again, or run the command under [Build it yourself](#build) again with `--force` and the newest tag. From 0.1.3 on, a plunge that is running goes on as the new version by itself at its next call. A **Go on** you clicked ends then, and a page it had opened stays open in its tab, but plunge no longer holds it. When it cannot (because it still hides a value you entered, or in Claude Desktop), it says so, and you restart your agent.

<details><summary>More</summary>

With a version before 0.1.3, always restart your agent. In Claude Desktop, macOS usually wants the permission again after an update: take the old `plunge` out of the list with **−** and turn the new one on. If you change the way you install it, remove the old copy, because your agent starts the file it was given: run `claude mcp remove plunge`, then do step 3 again. `plunge doctor` names copies of another version that it finds.

</details>

<a id="remove"></a>**How do I remove it?** Take it out of your agent (`claude mcp remove plunge`, `codex mcp remove plunge`, or delete the JSON entry), then `brew uninstall plunge` (or `rm ~/.local/bin/plunge` after the `curl` lines, or `cargo uninstall plunge`), and turn the program off again on the page from step 2 (`open "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility"` opens it) and, if you had turned it on there, under Screen & System Audio Recording. What can be left: the folder `~/.config/plunge`, the line with `PATH` in `~/.zshrc`, and, if you built it, `~/Applications/Plunge.app` (first remove saved logins with `plunge keychain forget SITE`). A `plunge` that stays in the list of the permission page can be taken out there with **−**.

## Credits

- The bench task and `FixtureApp` identifiers used by `plunge bench` come from [Freefall](https://github.com/walidboulanouar/freefall) (MIT), which plunge was measured against.
- Finding windows on other Spaces uses the private `_AXUIElementCreateWithRemoteToken` technique popularised by [alt-tab-macos](https://github.com/lwouis/alt-tab-macos); no code was taken from it.
- The token and speed comparison in `bench/agents` also runs [DeskDive](https://github.com/lymvista/DeskDive).

## License

MIT or Apache-2.0, at your option.
