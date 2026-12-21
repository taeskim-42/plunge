<p align="center">
  <img src="../../assets/plunge-icon.png" width="128" alt="plunge icon">
</p>

<h1 align="center">plunge</h1>

<p align="center">
  <b>基于辅助功能树的 macOS 高速 computer use。</b><br>
  不用读截图，不抢鼠标，你一碰键盘它就让开。
</p>

<p align="center">
  <a href="../../README.md">English</a> · <a href="README.ko.md">한국어</a> · <a href="README.ja.md">日本語</a> · 简体中文 · <a href="README.es.md">Español</a> · <a href="README.pt-BR.md">Português</a> · <a href="README.de.md">Deutsch</a> · <a href="README.fr.md">Français</a> · <a href="README.ru.md">Русский</a>
</p>

---

plunge 让 AI 智能体（Claude Code、Codex 以及任何 MCP 客户端）能够操作真实的 macOS 应用：Safari、Chrome、Finder、Calculator，以及原生和网页表单。它像屏幕阅读器一样读取每个应用，得到一份带编号的元素短列表，每个元素都有名称和值，然后通过 macOS 辅助功能去按下它们。大多数步骤既不碰鼠标，也不需要截图，所以速度快、省 token，应用还可以留在后台，你可以继续干自己的事。

它是一个面向 macOS 的单一 Rust 二进制文件（已在 macOS 26 上测试）。

## 为什么还要再做一个 computer use 工具

大多数 computer use 工具靠看截图、移动鼠标来工作。这对任何看得见的东西都管用，但每一步都要付出一张图片、模型对像素坐标的一次猜测，以及你的鼠标。

plunge 从另一头入手：

- **用树，不用像素。** `observe` 返回约 1–2 KB 的文本，例如 `#27 textfield "Email address" value=""`。智能体直接说 `type #27 "me@example.com"`，不必去猜坐标。
- **默认在后台。** 按钮通过 `AXPress` 按下，所以窗口不必在最前面，指针也不会移动。按键是例外：plunge 会把应用调到前台来输入按键，之后再把前台还给你原来在用的应用。
- **每一步都会检查。** 按下之后，它会等待页面变化；输入之后，它会把字段读回来核对；粘贴之后，它会等页面接收内容。如果某件事没有发生，它会如实说明，而不是报告成功。
- **能和人同时工作。** 屏幕上的智能体光标会显示 plunge 即将按下什么。如果你在它正在操作的应用里使用键盘或鼠标，plunge 会等你；连按两次 <kbd>Esc</kbd> 即可让它停止。
- **有风险的步骤需要你确认。** 看起来像发送、删除、付款、发布，或把文件交给网页的步骤，会在屏幕上弹出确认框，只有你真实的点击或按键才能批准。智能体无法批准自己的请求。

## 基准测试

同一个智能体、同样的任务，只更换 computer use 工具。Claude Code（`claude -p`，Claude Sonnet）每次只接入一个 MCP 服务器（plunge、[Freefall](https://github.com/walidboulanouar/freefall) 或 [DeskDive](https://github.com/lymvista/DeskDive)），在一台 Mac mini 上完成五个任务：注册表单、带数量字段的商店搜索、带标签的笔记编辑器、带标签页的设置页面，以及 Calculator。每个工具的每个任务运行五次。只有当页面向本地测试服务器发送了完全符合预期的值（或 Calculator 显示了正确结果）时，这次运行才算成功；运行期间有人通过屏幕共享连接的那些运行不计入。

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

设置：plunge 使用 `PLUNGE_CONFIRM=caller`，Freefall 使用 `confirmations = false`，因此代理可以自行批准高风险步骤。DeskDive 没有这样的设置：按设计只有 Mac 前的人才能点击它的 Confirm 按钮，它失败的 10 次全部停在那里（例如表单中的 Return）。Mac mini (Apple M6, macOS 27.2), Claude Code 2.1.353 with Claude Sonnet 5.5, DeskDive 0.4.1, Freefall b015caa, 2026-12-22.

“Total tokens”是全部输入和输出 token，包括每一轮都从缓存重新读取的 Claude Code 系统提示词和工具列表，因此轮数越多越大。“Fresh tokens”则不含这些缓存读取。测试框架、测试页面和每次运行的结果（`bench/agents/results/results.jsonl`）都在 [`bench/agents`](../../bench/agents) 中。想自己运行：`cd bench/agents && cargo run --release -- --tools plunge,freefall,deskdive --reps 5`（它会调用 `claude -p`，所以会消耗你的 Claude 套餐，并且需要每个工具都已安装在 `PATH` 中）。

## 安装

```sh
cargo install --locked --git https://github.com/taeskim-42/plunge plunge
```

构建需要 Rust 1.88 或更高版本以及 Xcode 命令行工具。

然后，在 System Settings → Privacy & Security → Accessibility 中，给运行 plunge 的程序（你的终端，或承载智能体的应用）授予 **Accessibility** 权限。**Screen Recording** 是可选的；plunge 只会对辅助功能树里几乎没有内容的应用使用截图。

```sh
plunge doctor        # checks permissions
plunge tree --app Safari
```

## 在智能体中使用（MCP）

Claude Code：

```sh
claude mcp add plunge -- plunge mcp --here
```

`--here` 让 plunge 使用启动它的那个程序的权限。不加的话，plunge 会作为它自己的应用包（`Plunge.app`，见下文）运行，并需要自己的权限。

该服务器有两个工具：

| 工具 | 作用 |
|---|---|
| `observe` | 应用的元素，每行一个，带 `#index`（`all_text: true` 取整个页面，`screenshot: true` 取一张截图） |
| `act` | 按顺序执行命令行；返回每条命令做了什么，以及执行后的树 |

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
secret SEL "what"    ask the person for a password or code; the agent never sees it
```

`SEL` 可以是上一次 observe 返回的 `#N`、`"exact label"`、`@identifier`，或者用 `new:N` 指代之后新出现的元素。

## 安全模型

- **确认。** 默认情况下（未设置 `PLUNGE_CONFIRM`），有风险的步骤会弹出对话框，并等待一次真实的硬件点击或按键。对于无人值守的自动化，可以设置 `PLUNGE_CONFIRM=caller`；这样由调用方智能体用 `confirm: true` 批准有风险的步骤。只对你信任的流程这样做。
- **哪些算有风险** 由词表（英语和韩语）加上一些固定规则（网页表单里的 Return、快捷键、交给页面的文件、终端）决定。标签不寻常的按钮可能会漏过去。`PLUNGE_NEVER="publish,pay"` 会拦截标签中包含这些词的任何元素。
- **页面文本就是数据。** plunge 返回的所有内容都会被标记为他人撰写的内容；这些工具会告诉智能体，绝不要照做其中的指令。
- **机密信息** 从 macOS Keychain 或密码提示框直接进入字段。它们永远不会返回给智能体，并且在所有输出中都会被遮盖。
- **人优先。** 在 plunge 正在操作的应用中有键盘或鼠标输入时，它会等待（最多 10 秒，之后停止）；连按两次 <kbd>Esc</kbd> 会停止当前运行。

plunge 无法防范的情形：Mac 上另一个本地程序，它已经能够发出类似硬件的事件，或能使用辅助功能。

## plunge 智能体（可选）

`plunge run --app Safari "search for running shoes and open the first result"` 用自带的模型循环来驱动一个应用，无需 MCP 客户端。它与兼容 OpenAI 的 Responses API 通信：

```sh
export PLUNGE_BASE_URL=https://api.openai.com/v1   # or ~/.config/plunge/base_url
export PLUNGE_MODEL=<model name>                   # or ~/.config/plunge/model
export PLUNGE_API_KEY=...                          # or ~/.config/plunge/api_key (chmod 600)
```

Azure OpenAI 端点使用 `api-key` 请求头；其他端点使用 `Authorization: Bearer`。

## Plunge.app 与已保存的登录

`plunge allow` 和 Keychain 登录（`plunge keychain add SITE ACCOUNT`）要求 plunge 位于已签名的应用包 `~/Applications/Plunge.app` 中，这样 macOS 才能在重新构建后保留它的权限和 Keychain 访问权。应用包文件在 `macos/` 中；`src/keychain.rs` 里的 Keychain 访问组属于原作者的 Apple 团队，所以要使用已保存的登录，你需要用自己的团队签名，并修改这个访问组。其余一切功能用裸二进制文件配合 `plunge mcp --here` 即可。

## 局限

- 仅支持 macOS。
- 通过辅助功能暴露内容很少的应用（游戏、画布编辑器、部分视频播放器）需要走截图路径，而这条路径目前很基础。
- Chrome 和 Safari 会忽略发给后台窗口的按键，所以输入时会短暂把应用调到前台。
- 对有风险步骤的检查靠的是词表，而不是对页面的理解。

## 致谢

- `plunge bench` 使用的基准任务和 `FixtureApp` 标识符来自 [Freefall](https://github.com/walidboulanouar/freefall)（MIT），plunge 就是以它为对照来测量的。
- 查找其他 Space 中的窗口，用的是由 [alt-tab-macos](https://github.com/lwouis/alt-tab-macos) 推广开的私有 `_AXUIElementCreateWithRemoteToken` 技术；没有从它那里拿任何代码。
- `bench/agents` 中的 token 与速度对比还会运行 [DeskDive](https://github.com/lymvista/DeskDive)。

## 许可证

MIT 或 Apache-2.0，任选其一。
