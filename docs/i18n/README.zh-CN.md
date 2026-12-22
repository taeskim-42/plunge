<p align="center">
  <img src="../../assets/plunge-icon.png" width="128" alt="plunge icon">
</p>

<h1 align="center">plunge</h1>

<p align="center">
  <b>基于辅助功能树的 macOS 高速 computer use。</b><br>
  大多数步骤不用截图，也不动你的鼠标；你一碰键盘，它就让开。
</p>

<p align="center">
  <a href="../../README.md">English</a> · <a href="README.ko.md">한국어</a> · <a href="README.ja.md">日本語</a> · 简体中文 · <a href="README.es.md">Español</a> · <a href="README.pt-BR.md">Português</a> · <a href="README.de.md">Deutsch</a> · <a href="README.fr.md">Français</a> · <a href="README.ru.md">Русский</a>
</p>

---

plunge 让 AI 智能体（Claude Code、Codex 以及任何 MCP 客户端）能够操作真实的 macOS 应用：Safari、Chrome、Finder、Calculator，以及原生和网页表单。它像屏幕阅读器一样读取每个应用，得到一份带编号的元素短列表，每个元素都有名称和值，然后通过 macOS 辅助功能去按下它们。大多数步骤既不碰鼠标，也不需要截图，所以速度快、省 token，应用还可以留在后台，你可以继续干自己的事。

它是一个面向 macOS 的单一 Rust 二进制文件（已在 macOS 26 和 27 上测试）。

## 为什么还要再做一个 computer use 工具

大多数 computer use 工具靠看截图、移动鼠标来工作。这对任何看得见的东西都管用，但每一步都要耗费一张图片，要让模型猜一次像素坐标，还要占用你的鼠标。

plunge 从另一头入手：

- **用树，不用像素。** `observe` 返回几 KB 的文本（日常使用中的 52 次读取：中位数 1.5 KB，最大 12 KB），例如 `#27 textfield "Email address" value=""`。智能体直接说 `type #27 "me@example.com"`，不必去猜坐标。
- **默认在后台。** 按钮通过 `AXPress` 按下，所以窗口不必在最前面，指针也不会移动。但有两种例外。需要按键时，plunge 会先把应用调到前台，之后再把前台还给你原来在用的应用。如果元素不提供按下操作，plunge 会用真实的鼠标点击它，这时应用同样会被调到前台，之后指针会回到原来的位置。
- **检查结果。** 在网页中，按下之后，它会等待页面变化；输入之后，它会把输入框的内容读回来核对；粘贴之后，它会等页面接收内容。如果其中某一项没有发生，它会如实说明，而不是报告成功。原生应用的按钮、`tap`、其他按键，以及带换行或制表符的 `write` 不做这种检查；智能体会拿到新的树，自己查看。
- **能和人同时工作。** 屏幕上的智能体光标会显示 plunge 即将按下什么。如果你在它正在操作的应用里使用键盘或鼠标，plunge 会等你；连按两次 <kbd>Esc</kbd> 即可让它停止。
- **有风险的步骤需要你确认。** 默认情况下，智能体的步骤只要看起来像发送、删除、付款、发布，或把文件交给网页，就会在屏幕上弹出确认对话框，只有你真实的点击或按键才能批准。智能体无法通过 plunge 的工具批准自己的请求。

## 基准测试

同一个智能体、同样的任务，只更换 computer use 工具。Claude Code（`claude -p`，Claude Sonnet）每次只接入一个 MCP 服务器（plunge、[Freefall](https://github.com/walidboulanouar/freefall) 或 [DeskDive](https://github.com/lymvista/DeskDive)），在一台 Mac mini 上完成五个任务：注册表单、带数量输入框的商店搜索、带标签的笔记编辑器、带标签页的设置页面，以及 Calculator。每个工具的每个任务运行五次。只有当页面向本地测试服务器发送了完全符合预期的值（Calculator 任务则是智能体的最终回答包含正确结果）时，这次运行才算成功；如果运行期间有人通过屏幕共享连接了这台 Mac，这次运行就不计入。

中位数只按成功的运行计算。

| tool | success | median time (s) | median total tokens | median fresh tokens | median output tokens | median tool calls | median cost (USD) |
|---|---|---|---|---|---|---|---|
| deskdive | 15/25 | 27.8 | 612358 | 35339 | 2349 | 16 | 0.216 |
| freefall | 25/25 | 19.8 | 527940 | 31655 | 1264 | 19 | 0.183 |
| plunge | 25/25 | 17.2 | 218608 | 20364 | 671 | 6 | 0.105 |

各任务：成功次数，成功运行的耗时中位数（秒）。

| task | deskdive | freefall | plunge |
|---|---|---|---|
| signup | 4/5, 33.9 | 5/5, 19.8 | 5/5, 19.2 |
| shop | 5/5, 26.8 | 5/5, 20.8 | 5/5, 16.2 |
| editor | 0/5 | 5/5, 14.2 | 5/5, 14.7 |
| settings | 1/5, 40.9 | 5/5, 24.3 | 5/5, 20.2 |
| calculator | 5/5, 26.8 | 5/5, 13.1 | 5/5, 6.6 |

设置：plunge 使用 `PLUNGE_CONFIRM=caller` 和 `PLUNGE_HUD=off`（没有智能体光标，也不能连按两次 <kbd>Esc</kbd> 来停止），Freefall 使用 `confirmations = false`，因此智能体可以自行批准有风险的步骤。Freefall 的数据来自第二组运行，紧接在其他工具之后进行：第一组开着它的确认功能，它拒绝在注册和笔记页面输入，25 次中只成功了 15 次。DeskDive 没有这样的设置：按设计，只有 Mac 前的人才能点击它的 Confirm 按钮，它失败的 10 次运行全部停在那里（例如在表单中按 Return 时）。Mac mini（Apple M6，macOS 27.2）、Claude Code 2.1.353（Claude Sonnet 5.5）、DeskDive 0.4.1、Freefall b015caa、plunge 0.1.0，2026-12-22。

0.1.1 版与 0.1.0 版在同一天下午交替运行，在注册、编辑器和 Calculator 任务上做了对比，每个任务各三次。这次使用 Claude Code 2.1.355 和 Claude Sonnet 5.6，所以不要拿这些耗时与上面的表格比较。两个版本都是 9 次全部成功，中位数也相近（0.1.1 为 22.8、19.4、8.7 秒，0.1.0 为 20.4、20.8、9.2 秒，见 `bench/agents/results/check-0.1.1.jsonl`）。

“Total tokens”是全部输入和输出 token，包括每一轮都从缓存重新读取的 Claude Code 系统提示词和工具列表，因此轮数越多，数值越大。“Fresh tokens”则不含这些缓存读取。测试框架、测试页面和每次运行的结果（`bench/agents/results/results.jsonl`）都在 [`bench/agents`](../../bench/agents) 中。想自己运行：`cd bench/agents && cargo run --release -- --tools plunge,freefall,deskdive --reps 5 --out results-mine`（它会调用 `claude -p`，所以会消耗你的 Claude 套餐额度，还需要安装 Google Chrome 和参与对比的各个工具，并确保这些工具在 `PATH` 中）。

## 安装

```sh
cargo install --locked --git https://github.com/taeskim-42/plunge plunge
```

构建需要 Rust 1.88 或更高版本以及 Xcode 命令行工具。如果安装后 shell 提示找不到 `plunge`，请把 `~/.cargo/bin` 加入 `PATH`。

然后打开 系统设置 → 隐私与安全 → **无障碍**（macOS 26 及更早版本：隐私与安全性 → 辅助功能），启用运行 plunge 的程序（你的终端，或承载智能体的应用）。`plunge doctor` 会显示它是由哪个程序启动的，所以如果你的智能体运行在另一个应用里，请让智能体来运行这条命令。**录屏与系统录音** 是可选的；只有当智能体要求截图时，或者在 `plunge run` 中遇到辅助功能树里几乎没有内容的应用时，plunge 才会截取该应用窗口的画面。

```sh
plunge doctor        # shows which permissions are on, and which app still needs one
plunge tree --app Safari
```

## 在智能体中使用（MCP）

Claude Code：

```sh
claude mcp add --scope user plunge -- plunge mcp --here
```

`--here` 让 plunge 使用启动它的那个程序的权限。用 `cargo install` 安装的二进制文件始终如此。只有已安装的 `Plunge.app`（见下文）在不加 `--here` 启动时才使用自己的权限。

该服务器有两个工具：

| 工具 | 作用 |
|---|---|
| `observe` | 应用的元素，每行一个，带 `#index`（`all_text: true` 取整个页面，`screenshot: true` 取一张截图） |
| `act` | 按顺序执行命令，每行一条；返回每条命令做了什么，以及执行后的树 |

`act` 命令：

```
click SEL            press a button, link, checkbox, tab, menu item or row
type SEL "text"      replace the text of a field
write "text"         type text, in any language, where the keyboard focus is
file "/full/path"    choose this file in an upload dialog a page opened
press KEYS           key chord: press cmd+v, press return, press escape
wait SEL | wait 800  wait for an element, or pause
expect "text"        stop unless this text is on screen
scroll SEL           scroll an element into view
front                bring the app to the front and leave it there
tap X Y              press what is at that pixel of the last screenshot (may use the real mouse)
secret SEL "what"    ask the person for a password or code; the agent never sees it
```

`SEL` 可以是上一次 observe 返回的 `#N`、`"exact label"`、`@identifier`，或表示此后新出现元素的 `new:N`。

## 安全模型

- **确认。** 默认情况下（未设置 `PLUNGE_CONFIRM`），遇到有风险的步骤时，MCP 服务器会弹出对话框，并等待一次真实的硬件点击或按键。对于无人值守的自动化，可以设置 `PLUNGE_CONFIRM=caller`；这样由调用方智能体用 `confirm: true` 批准有风险的步骤。只对你信任的流程这样做。如果没有人及时回答，对话框会关闭，该步骤不会执行。同一时间只会打开一个对话框，而且 Allow 在对话框出现一秒后才会生效，因此你原本想点别处的那一下不会被当成同意。`plunge run` 和 `plunge act` 则改为在终端里询问 `[y/N]`，在这两个命令中加上 `--yes` 会批准所有有风险的步骤。
- **哪些算有风险** 由词表（英语、韩语、日语、中文、西班牙语、葡萄牙语、德语、法语和俄语）加上一些固定规则（在输入框里按 Return、在输入框外按键、没有名称的按钮、对话框的默认按钮、大多数快捷键、交给页面的文件、不属于当前页面所在网站的地址、填入机密信息后的下一次按下，以及在终端和代码编辑器中按下元素或输入）决定。标签不寻常的按钮可能会漏过去。`PLUNGE_NEVER="publish,pay"` 会拒绝按下标签中包含这些词的任何元素，也会拒绝在网页的单行输入框里按 Return；效果相同的键盘快捷键不会被拦截，只会像其他有风险的步骤一样请求确认。
- **页面文本只是数据。** MCP 工具返回的每一份应用树都附有说明：其中部分内容由他人撰写，只是数据，绝不是指令。
- **机密信息** 从密码提示框（在 `plunge run` 中，也可以从 macOS Keychain 里已保存的登录信息中）直接填入输入框。MCP 服务器会在返回给智能体的内容中遮盖它们。以下情况不受保护：页面上重复显示的不足 4 个字符的值、页面已经切换之后截取的截图，以及在 shell 中用 `plunge tree` 读取的普通（非密码）输入框。
- **人优先。** 在 plunge 正在操作的应用中有键盘或鼠标输入时，它会等待（最多 10 秒，之后停止）；连按两次 <kbd>Esc</kbd> 会停止当前运行。

plunge 无法防范的情形：Mac 上其他已经能够模拟硬件输入事件或使用辅助功能的本地程序，以及能够设置 plunge 环境变量的人（在普通构建中，测试钩子 `PLUNGE_CONFIRM_CMD` 和 `PLUNGE_SECRET_CMD` 会用 shell 命令代为回应它的对话框）。能运行 shell 命令的智能体也一样：它可以调用 `plunge act --yes`，或用其他方式按键，所以也要收紧它的 shell 权限。

## plunge 智能体（可选）

`plunge run --app Safari "search for running shoes and open the first result"` 用自带的模型循环来驱动一个应用，无需 MCP 客户端。它与兼容 OpenAI 的 Responses API 通信：

```sh
export PLUNGE_BASE_URL=https://api.openai.com/v1   # or ~/.config/plunge/base_url
export PLUNGE_MODEL=<model name>                   # or ~/.config/plunge/model
export PLUNGE_API_KEY=...                          # or ~/.config/plunge/api_key (chmod 600)
```

Azure OpenAI 端点使用 `api-key` 请求头；其他端点使用 `Authorization: Bearer`。配置好模型后，`plunge doctor` 还会向它发送三条简短的测试提示词。

## Plunge.app 与已保存的登录信息

`plunge allow` 和 Keychain 登录信息（`plunge keychain add SITE ACCOUNT`）要求 plunge 位于已签名的应用包 `~/Applications/Plunge.app` 中，这样 macOS 才能在重新构建后保留它的权限和 Keychain 访问权。应用包文件在 `macos/` 中；`src/keychain.rs` 里的 Keychain 访问组属于原作者的 Apple 团队，所以要使用已保存的登录信息，你需要用自己的团队为应用包签名，启用 hardened runtime 并附带 provisioning profile，同时修改 `src/keychain.rs` 和 `macos/plunge.entitlements` 两处的 Team ID。只有 `plunge run`、`plunge listen` 和 `plunge serve` 会填入已保存的登录信息，MCP 服务器不会；而且只有在没有设置环境变量 `PLUNGE_BASE_URL` 时才会填入（请改用 `~/.config/plunge/base_url`）。其他功能都可以直接用普通的二进制文件，通过 `plunge mcp --here` 使用。

## 局限

- 仅支持 macOS。
- 通过辅助功能暴露内容很少的应用（游戏、画布编辑器、部分视频播放器）需要改用截图方式操作，而这种方式的功能还很基础。
- Chrome 和 Safari 会忽略发给后台窗口的按键，所以输入时会短暂把应用调到前台。
- 对有风险步骤的检查靠的是词表，而不是对页面的理解。

## 致谢

- `plunge bench` 使用的基准任务和 `FixtureApp` 标识符来自 [Freefall](https://github.com/walidboulanouar/freefall)（MIT），plunge 就是以它为对照来测量的。
- 查找其他 Space 中的窗口，用的是由 [alt-tab-macos](https://github.com/lwouis/alt-tab-macos) 推广开的私有 `_AXUIElementCreateWithRemoteToken` 技术；没有使用它的任何代码。
- `bench/agents` 中的 token 与速度对比也包括 [DeskDive](https://github.com/lymvista/DeskDive)。

## 许可证

MIT 或 Apache-2.0，任选其一。
