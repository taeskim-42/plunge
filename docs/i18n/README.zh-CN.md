<p align="center">
  <img src="../../assets/plunge-icon.png" width="128" alt="plunge icon">
</p>

<h1 align="center">plunge</h1>

<p align="center">
  <b>让 Claude Code 和其他 AI 智能体使用你 Mac 上的应用。</b><br>
  大多数步骤不用截图，也不动你的鼠标。你的应用大多会留在后台；要把某个应用调到前台时，plunge 会先问你。
</p>

<p align="center">
  <a href="../../README.md">English</a> · <a href="README.ko.md">한국어</a> · <a href="README.ja.md">日本語</a> · 简体中文 · <a href="README.es.md">Español</a> · <a href="README.pt-BR.md">Português</a> · <a href="README.de.md">Deutsch</a> · <a href="README.fr.md">Français</a> · <a href="README.ru.md">Русский</a>
</p>

---

你用平常的话提出要求，你的智能体（Claude Code、Codex 或其他智能体）就会在你真实的应用里替你点击和输入：Safari、Chrome、访达（Finder）、计算器（Calculator），以及网页上的表单。到第一个任务大约需要 5 分钟。

plunge 读取应用的方式和屏幕阅读器一样：得到一份简短的列表，里面是带编号的按钮和输入框；按下它们时，用的也是 macOS 的同一套功能（辅助功能）。所以速度快、省 token，你可以继续干自己的事。

<p align="center">
  <img src="../../assets/demo.gif" width="700" alt="Google Chrome 中的一份联系表单正在逐项自动填写，画面上有一个小小的紫色智能体光标。随后弹出对话框，询问“Allow this in Google Chrome?”，并说明 claude-code 想让 plunge 按下 Send；可以选择 Allow 或 Deny。">
</p>

图中，Claude Code 正在填写一个测试页面。在按下 Send 之前，plunge 会先问你。它会漏掉一些有风险的按钮（在我们的测试中大约每五个漏一个，与钱有关的按钮最多每三个漏一个），所以它工作时请留在 Mac 前（[详情](#safety)）。（一段录屏，原速播放，剪掉了一部分。）

## 开始使用

你需要一台运行 macOS 14 或更高版本的 Mac，以及一个智能体，例如 Claude Code。plunge 是免费的，不需要账号，也不需要 API 密钥；你的智能体照常使用它自己的套餐。[卸载](#remove)只要一分钟。到目前为止，我们只在装有 macOS 26 和 27 的 Apple 芯片 Mac 上测试过，它也还没有付费的 Apple 签名（[更多说明](#macs)）。plunge 从应用中读到的内容会交给你的智能体，再由智能体发送给它的模型提供商（[更多说明](#questions)）。

请把下面的命令粘贴到没有运行 Claude Code 的终端窗口里（按 <kbd>Cmd</kbd>+<kbd>N</kbd> 可以打开一个新窗口）。

### 1. 安装 plunge

使用 [Homebrew](https://brew.sh)：

```sh
brew install taeskim-42/tap/plunge
```

没有 Homebrew？下面这两行命令不用它也能完成同样的安装：

```sh
mkdir -p ~/.local/bin && curl -fsSL https://github.com/taeskim-42/plunge/releases/latest/download/plunge-macos-universal.tar.gz | tar -xz -C ~/.local/bin plunge
echo 'export PATH="$HOME/.local/bin:$PATH"' >> ~/.zshrc && source ~/.zshrc
```

想确认是否成功，请运行 `plunge --version`：它会显示 `plunge` 和一个数字。如果没有，请看[出问题时](#fails)。

### 2. 允许它控制应用

> **打开这项权限之前，请先了解：** macOS 会把这项权限授予你的整个终端应用，而不是只授予 plunge。权限打开期间，在这个终端里运行的一切都能读取和控制你 Mac 上的应用，包括邮件和聊天消息（[更多说明](#questions)）。只是试用 plunge？用完后请在同一个页面上把它重新关掉。如果每天都用，另外准备一个只给智能体用的终端应用（例如 iTerm）更安全。

如果你的智能体不在终端里运行（Claude Desktop、VS Code），请改为按照[其他智能体](#others)一节操作。其他所有人，请在运行智能体的那个终端应用里：

```sh
plunge doctor
```

如果显示 `ready:`，请继续第 3 步。如果显示 `not ready:`，请运行它给出的命令：会打开一个带有开关的页面。在那里打开它所写的那个程序的开关。如果你在“终端”（Terminal）里使用 Claude Code，这个程序就是“终端”，不是 plunge，也不是 Claude。如果列表里没有它，请点击 **+** 并选择它（“终端”在“应用程序 → 实用工具”中）。macOS 可能会要求你输入密码。

然后再运行一次 `plunge doctor`。仍然显示 `not ready:`？请退出那个程序（<kbd>Cmd</kbd>+<kbd>Q</kbd>），重新打开，再试一次。

### 3. 把它添加到你的智能体中

Claude Code：

```sh
claude mcp add --scope user plunge -- "$(command -v plunge)" mcp --here
```

如果不想让 plunge 查看 Mail 和 Messages（[能做到哪一步](#safety)），请改用下面这一行（已经添加过？请先运行 `claude mcp remove plunge`）：

```sh
claude mcp add --scope user plunge -e PLUNGE_NOT_IN=Mail,Messages -- "$(command -v plunge)" mcp --here
```

Codex：

```sh
codex mcp add plunge -- "$(command -v plunge)" mcp --here
```

如果返回的信息中有 `Added`，就表示成功了（`already exists` 表示之前已经添加过；如果当时添加的是 0.1.0 或 0.1.1，请看[下文](#old)）。**如果你的智能体正在运行，请退出后重新启动它**（Claude Code：输入 `/exit`，再运行 `claude`）。更多：[其他智能体](#others)。

### 4. 交给它第一个任务

先把终端窗口移到一边，这样计算器（Calculator）打开时你就能看到它。然后把下面这句话发给你的智能体（意思是：用 plunge 在计算器里算出这道乘法）：

```
Use plunge to work out 127 × 46 in Calculator.
```

第一次使用时，智能体会先在终端里询问你，然后才使用 plunge，而且可能不止问一次：如果问题里写着 plunge，请选择 **Yes**。在你回答之前，计算器不会有任何动作。之后计算器会打开，一个小小的紫色光标会显示正在按下的每个键，答案是 5,842。plunge 工作时，随时按两次 <kbd>Esc</kbd> 就能让它停下。

如果你得到了答案，但计算器没有打开，就说明没有用到 plunge：请在 Claude Code 中输入 `/mcp`，查看 plunge 是否已连接，并参阅[如果出了问题](#fails)。

接下来，试试你自己想做的事，例如：`Use plunge to look at my front Safari window and tell me what it is about.`（意思是：用 plunge 看看我最前面的 Safari 窗口，告诉我它讲的是什么。）

## 更多设置说明

### <a id="fails"></a>如果出了问题

| 看到的提示 | 解决办法 |
|---|---|
| `command not found: plunge` | 打开一个新的终端窗口；如果还是不行，请用和之前一样的方法把第 1 步重新做一遍（如果这时出现错误，说明下载失败了）；如果是用 `cargo install` 安装的，请运行“自己构建”一节中带 `PATH` 的那行命令 |
| 打开开关后，仍然显示 `not ready:` | 先确认那一行写出的程序的开关已经打开，然后退出那个程序（<kbd>Cmd</kbd>+<kbd>Q</kbd>），重新打开它，再运行一次 `plunge doctor` |
| `Missing a command after the server name` | 你的 shell 找不到 plunge；解决办法与本表第一行相同 |
| `Failed to connect` | 先运行 `claude mcp remove plunge`，确认 `plunge --version` 能正常运行，再用第 3 步中的命令重新添加 |
| `claude mcp list` 中显示 `Not checked` | 先进入你运行 `claude mcp list` 时所在的文件夹，在那里启动一次 `claude` |
| `plunge may not use Accessibility yet` | 运行提示中给出的 `open` 命令，为它指出的程序打开权限；在 tmux 中，这个程序是 `tmux`，而不是你的终端 |
| `nothing readable` | 这个应用没有打开的窗口，或者其中没有 plunge 能读取的内容；请打开一个窗口，然后重试 |
| `no running app named` | 改用它列出的名称之一 |
| `plunge doctor` 的回答中出现 `another plunge:` | 这台 Mac 上还留着一份旧的副本，而且启动它的可能正是你的智能体：删掉那份副本，运行 `claude mcp remove plunge`，再重做第 3 步 |
| `this step works only in front` | plunge 不会自己把应用调到前台；请你自己把应用调到前台，或者在智能体请 plunge 这样做时点击 **仅此一次** |
| `N processes are named` | 同一个应用打开了不止一份；请告诉智能体，你指的是列出的进程号（`pid`）中的哪一个 |

如果想手动找到带有开关的页面：它在“系统设置”的“隐私与安全性”下面，名称因 macOS 版本而异。在 macOS 26 及之前的版本中叫 **辅助功能**，在 macOS 27.0 到 27.2 中叫 **设备控制和数据访问**。据说从 27.3 起，它的英文名称改为 **System & App Protection Override**（中文名称尚不清楚）；我们自己还没有见过这个版本。根据 [Anthropic 的文档](https://code.claude.com/docs/en/computer-use)，要在那里用 **+** 添加程序，然后选择 **Override System Protections**，而不是 **Choose Apps**。注意，它不是“系统设置”中另外那个包含“旁白”和“缩放”的“辅助功能”部分。

### <a id="others"></a>其他智能体

任何能启动程序的 MCP 客户端都可以使用。大多数客户端只需在 JSON 配置文件中加入下面这一项。`command` 请填写 `command -v plunge` 输出的路径（在 Intel Mac 上，Homebrew 使用的是 `/usr/local/bin/plunge`）：

```json
{"mcpServers": {"plunge": {"command": "/opt/homebrew/bin/plunge", "args": ["mcp", "--here"]}}}
```

| 客户端 | 操作方法 |
|---|---|
| Claude Desktop | 把这一项加入 `~/Library/Application Support/Claude/claude_desktop_config.json`，然后退出 Claude Desktop 并重新打开；智能体第一次使用 plunge 时，macOS 会请求授予权限；请打开 `plunge` 本身的开关（[这会允许什么](#questions)），其他的都不要打开。请使用 Homebrew 或 `curl` 安装的版本；用 cargo 构建的副本在这种用法下会拒绝工作（[原因](#safety)） |
| VS Code (Copilot) | 把这一项加入 `~/.copilot/mcp-config.json`，并在其中加上 `"type": "stdio"` 和 `"tools": ["*"]` |
| Gemini CLI | 运行 `gemini mcp add --scope user plunge "$(command -v plunge)" mcp --here` |

如果你的智能体运行在另一个应用里，那么要打开开关的程序就是那个应用，在第 2 步的那个页面上打开。让智能体运行 `plunge doctor`，就能看到那个应用的名称。

`--here` 的意思是：使用启动 plunge 的那个程序的权限。请保留它，除非你构建了 `Plunge.app`（见下文）；那个应用可以拥有自己的权限。

### 屏幕截图

**录屏与系统录音** 同样在“隐私与安全性”下面，是可选的。只有当智能体要求截图时，或者在 `plunge run` 中遇到辅助功能树里几乎没有内容的应用时，plunge 才会截取该应用窗口的画面。

### <a id="macs"></a>支持哪些 Mac，以及为什么不能用普通方式下载

它支持搭载 Apple 芯片或 Intel 处理器、运行 macOS 14 或更高版本的 Mac。目前只在 Apple 芯片的 Mac 上用 macOS 26 和 27 测试过；如果你在 Intel Mac 上试用，请提一个 issue，说说结果如何。

plunge 还没有付费的 Apple 签名（Developer ID），所以用浏览器下载的副本会被 macOS 拦下。第 1 步中的命令才是受支持的安装方式。macOS 不会检查这些命令下载的内容。如果你想自己核对文件，它的 sha256 写在[发布说明](https://github.com/taeskim-42/plunge/releases/latest)里（Homebrew 会替你核对）。

### <a id="build"></a>自己构建

只适合已经在使用 Rust 的人（1.88 或更高版本，并装有 Xcode 命令行工具）；构建需要几分钟：

```sh
cargo install --locked --git https://github.com/taeskim-42/plunge --tag v0.1.5 plunge
```

请务必使用完整的命令：单独运行 `cargo install plunge` 会去 crates.io 上找同名的包，而 plunge 不在那里。如果之后 shell 找不到 `plunge`，请运行 `echo 'export PATH="$HOME/.cargo/bin:$PATH"' >> ~/.zshrc`，然后打开一个新的终端窗口。

### <a id="old"></a>已经安装了 0.1.0 或 0.1.1？

**请更新。** 这两个版本可能会不经你确认，就执行有风险的步骤：在 macOS 的权限窗口里，或在窗口中间按下按钮，或在某些消息框里按 Return（[详情](https://github.com/taeskim-42/plunge/releases/tag/v0.1.3)）。这两个版本当时只能用 cargo 安装，所以请先运行 `cargo uninstall plunge` 删掉旧的副本，按第 1 步安装 plunge，确认 `plunge --version` 显示 0.1.5（如果更低，说明旧的副本还在），运行 `claude mcp remove plunge`（用其他智能体的话，运行对应的命令），再重做第 3 步。或者继续用 cargo（Claude Desktop 不适用）：运行[自己构建](#build)一节中的命令并加上 `--force`，然后重启智能体。如果你曾在第 2 步的那个页面中打开过 `plunge` 本身，或你自己的 `Plunge.app`，请用 **−** 把该条目从列表中移除，并删除旧的 `Plunge.app`：只要它还在，任何程序仍然可以使用它。如果你曾用自己的 Apple 团队给那个 `Plunge.app` 签过名，macOS 无法区分旧版的副本和新版，所以在打开权限之前，请给新的 bundle 换一个 `CFBundleIdentifier`。

## 智能体看到什么、发出什么

plunge 就是一个程序，用 Rust 编写。下面是智能体从它那里得到的内容，以及智能体发回给它的命令：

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

如果 Calculator（计算器）还没打开，`open` 会先启动它。之后按一次按钮大约需要 10 毫秒，期间 Calculator 一直在后台，鼠标也留在原处。按钮和输入框的名称就是应用界面上显示的名称，所以 Mac 的系统语言不同，名称也会不同；`@identifiers` 则保持不变。

该服务器有三个工具：

| 工具 | 作用 |
|---|---|
| `observe` | 应用的元素，每行一个，带 `#index`（`all_text: true` 取整个页面，`screenshot: true` 取一张截图） |
| `act` | 按顺序执行命令，每行一条；返回每条命令做了什么，以及树中发生了哪些变化，变化很大时返回整棵树（`PLUNGE_TREE=whole`：每次都返回整棵树） |
| `hear` | 等你按住右侧 option 键说话并松开，然后返回你说的话。要在 Claude Code 中用语音工作，请输入 `/mcp__plunge__talk`。需要 macOS 26 或更新版本。屏幕底部的条带显示你的任务时，按一次 esc 会让智能体在下一步停下，最前面的应用不会收到这次 esc；在密码框中，条带还会显示停止按钮。它当时正在别处运行的命令仍会运行到结束。在由 plunge 自己持有权限的情况下（Claude Desktop 或 `Plunge.app`），只有由 Anthropic 或 OpenAI 签名的智能体才能使用它。 |

`act` 命令：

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

`SEL` 可以是最近一次列出该元素的结果中的 `#N`、`"exact label"`、`@identifier`，或表示此后新出现元素的 `new:N`。

## 为什么还要再做一个 computer use 工具

大多数 computer use 工具靠看截图、移动鼠标来工作。这对任何看得见的东西都管用，但每一步都要耗费一张图片，要让模型猜一次像素坐标，还要占用你的鼠标。

plunge 从另一头入手：

- **用树，不用像素。** `observe` 返回几 KB 的文本（日常使用中的 52 次读取：中位数 1.5 KB，最大 12 KB；很长的网页会达到 16 到 24 KB，不过上述读取中不包含这样的网页），例如 `#27 textfield "Email address" value=""`。智能体直接说 `type #27 "me@example.com"`，不必去猜坐标。
- **在后台。** 按钮通过 `AXPress` 按下，输入框通过辅助功能填写，所以窗口不必在最前面，指针也不会移动。在 Google Chrome（159 或更新版本）中，智能体用 `visit` 打开网页；转到另一个地址时，plunge 会关闭之前的网页。

  <details><summary>更多</summary>

  Chrome 在后台时会一直留在后台，plunge 在其中自己的标签页里工作；当你回到那个窗口时，正在进行的步骤或询问一结束，你离开时的那个标签页就会重新回到前面。如果那个窗口在你正在用的应用旁边一直看得见，那么在 plunge 工作期间以及之后最多 25 秒内，你会在里面看到 plunge 的网页。如果你点击了 plunge 网页里的输入框、按钮或链接，或者看着这个网页回答了 plunge 的询问，这个网页就会留在那里，直到你离开那个窗口。当光标在这个网页的文本框里时，即使你去了别的应用（例如去复制密码），它也会留在那里。你正在使用 Chrome 时，或者当前桌面上没有 Chrome 的窗口时，plunge 会打开自己的窗口：它会等到你有 3 秒没有碰键盘和鼠标，用一个小标记提示你，然后打开；这时窗口可能会短暂盖在你的窗口上面。如果当前桌面上没有 Chrome 的窗口，或者 Chrome 在后台且只开着无痕式窗口，plunge 会先问你（除非你已允许它在那个标签页里继续），因为打开时 Chrome 会短暂来到前台：在我们的测试中大多不到 0.1 秒，在较慢的机器上约半秒。你的屏幕不会切换到别的桌面。如果你没有停手，或者正在全屏幕视图下，它什么都不会打开。Chrome 不会在被其他窗口完全盖住的窗口里绘制任何内容，所以当 plunge 打开的网页在这样的窗口里时，它会把这个窗口稍微移动一点，让它在其他窗口的边缘露出一条细线；当你回到那个窗口、工作停下来或 plunge 结束时（如果是被强制结束，最迟在它下次启动时），再把它放回原处。有些步骤只能在前台进行：按键、文件对话框，以及对不提供按下操作的元素做的真实鼠标点击。plunge 不会为这些步骤抢占前台，而是停下来并说明；智能体接着可以用 `front` 来问你，由你在屏幕上决定。Safari 和 Chrome 在某些步骤会自己来到前台，最常见的是链接或新标签页按钮打开标签页时；plunge 会把前台还给你原来在用的应用，但如果浏览器在另一个桌面上，macOS 可能会把你的屏幕短暂切换过去。

  </details>

- **检查结果。** 在网页中，按下之后，它会等待页面变化，如果正在加载新页面，最多等 10 秒；输入之后，它会把输入框的内容读回来核对；粘贴之后，它会等页面接收内容。如果其中某一项没有发生，它会如实说明，而不是报告成功。如果页面自己在变化，例如有走动的时钟，它可能会把这种变化误认为是这次按下的效果。在非常繁忙的 Mac 上，即使按下后什么也没发生，它也可能回答 ok。原生应用的按钮、`tap`、其他按键，以及带换行或制表符的 `write` 不做这种检查；智能体会拿到新的树，自己查看。
- **在人旁边工作。** 在浏览器里，plunge 只在一个标签页中工作。工作时，这个标签页和它的页面会有紫色边框和一个 **停止** 按钮；看不到这个标签页时，按钮在屏幕右上角的小标记上。如果你在那个窗口里切换到别的标签页，plunge 在那里什么都不做，并告诉你的智能体。你可以随意使用别的窗口或别的应用：plunge 会在自己的标签页里继续，只有当你正在使用那一个窗口时才会等待。唯独当它的标签页在那个窗口里被你的标签页挡在后面时（你来到那个窗口时，以及它的工作结束 25 秒后，它会把你的标签页重新放到前面），它才会退到一旁，直到你离开浏览器，除非你的智能体让它另外打开一个自己的窗口。

  <details><summary>更多</summary>

  如果多个智能体在同一个浏览器里使用 plunge，它们会轮流工作。在其他应用里，标记会显示应用的名称。智能体光标显示 plunge 接下来要按什么。按 **停止**，或按两次 <kbd>Esc</kbd>，它就会停下正在做的事。

  </details>

- **有风险的步骤需要你确认。** 默认情况下，智能体的步骤只要看起来像发送、删除、付款、发布，或把文件交给网页，就会在屏幕右上角弹出一个小的询问窗口。它不会占用你的键盘，只有你真实的点击才能批准这一步。智能体无法通过 plunge 的工具批准自己的请求。

## 基准测试

同一个智能体、同样的任务，只更换 computer use 工具。Claude Code（`claude -p`，Claude Sonnet）每次只接入一个 MCP 服务器（plunge、[Freefall](https://github.com/walidboulanouar/freefall) 或 [DeskDive](https://github.com/lymvista/DeskDive)），在一台 Mac mini 上完成五个任务：注册表单、带数量输入框的商店搜索、带标签的笔记编辑器、带标签页的设置页面，以及 Calculator。每个工具的每个任务运行五次。只有当页面向本地测试服务器发送了完全符合预期的值（Calculator 任务则是智能体的最终回答包含正确结果）时，这次运行才算成功；如果运行期间有人通过屏幕共享连接了这台 Mac，这次运行就不计入。

中位数只按成功的运行计算。

| 工具 | 成功次数 | 耗时中位数（秒） | 总 token 中位数 | 新增 token 中位数 | 输出 token 中位数 | 工具调用次数中位数 | 费用中位数（美元） |
|---|---|---|---|---|---|---|---|
| deskdive | 15/25 | 27.8 | 612358 | 35339 | 2349 | 16 | 0.216 |
| freefall | 25/25 | 19.8 | 527940 | 31655 | 1264 | 19 | 0.183 |
| plunge | 25/25 | 17.2 | 218608 | 20364 | 671 | 6 | 0.105 |

各任务：成功次数，成功运行的耗时中位数（秒）。

| 任务 | deskdive | freefall | plunge |
|---|---|---|---|
| signup | 4/5, 33.9 | 5/5, 19.8 | 5/5, 19.2 |
| shop | 5/5, 26.8 | 5/5, 20.8 | 5/5, 16.2 |
| editor | 0/5 | 5/5, 14.2 | 5/5, 14.7 |
| settings | 1/5, 40.9 | 5/5, 24.3 | 5/5, 20.2 |
| calculator | 5/5, 26.8 | 5/5, 13.1 | 5/5, 6.6 |

设置：plunge 使用 `PLUNGE_CONFIRM=caller` 和 `PLUNGE_HUD=off`（没有智能体光标，也不能连按两次 <kbd>Esc</kbd> 来停止），Freefall 使用 `confirmations = false`，因此智能体可以自行批准有风险的步骤。Freefall 的数据来自第二组运行，紧接在其他工具之后进行：第一组开着它的确认功能，它拒绝在注册和笔记页面输入，25 次中只成功了 15 次。DeskDive 没有这样的设置：按设计，只有 Mac 前的人才能点击它的 Confirm 按钮，它失败的 10 次运行全部停在那里（例如在表单中按 Return 时）。Mac mini（Apple M6，macOS 27.2）、Claude Code 2.1.353（Claude Sonnet 5.5）、DeskDive 0.4.1、Freefall b015caa、plunge 0.1.0，2026-12-22。

0.1.1 版与 0.1.0 版在同一天下午交替运行，在注册、编辑器和 Calculator 任务上做了对比，每个任务各三次。这次使用 Claude Code 2.1.355 和 Claude Sonnet 5.6，所以不要拿这些耗时与上面的表格比较。两个版本都是 9 次全部成功，中位数也相近（0.1.1 为 22.8、19.4、8.7 秒，0.1.0 为 20.4、20.8、9.2 秒，见 `bench/agents/results/check-0.1.1.jsonl`）。0.1.3 版也在 2026-12-23 以同样的方式与 0.1.1 版做了对比，使用 Claude Code 2.1.356 和 Claude Sonnet 5.6：两个版本依然都是 9 次全部成功，中位数为 0.1.3 的 18.7、15.7、7.1 秒和 0.1.1 的 21.8、17.7、8.6 秒（见 `bench/agents/results/check-0.1.3.jsonl`）。

“总 token”是全部输入和输出 token，包括每一轮都从缓存重新读取的 Claude Code 系统提示词和工具列表，因此轮数越多，数值越大。“新增 token”则不含这些缓存读取。测试框架、测试页面和每次运行的结果（`bench/agents/results/results.jsonl`）都在 [`bench/agents`](../../bench/agents) 中。想自己运行：`cd bench/agents && cargo run --release -- --tools plunge,freefall,deskdive --reps 5 --out results-mine`（它会调用 `claude -p`，所以会消耗你的 Claude 套餐额度，还需要安装 Google Chrome 和参与对比的各个工具，并确保这些工具在 `PATH` 中）。开始之前，请关闭所有含有隐私内容的窗口：在这些运行中，智能体会自己批准有风险的步骤，并且可以读取每一个打开的窗口，它看到的内容会保存在日志文件夹中。

## <a id="safety"></a>安全模型

- **确认。** 默认情况下（未设置 `PLUNGE_CONFIRM`），遇到有风险的步骤时，MCP 服务器会弹出询问窗口，并等待一次真实的硬件点击。对于无人值守的自动化，可以设置 `PLUNGE_CONFIRM=caller`；这样由调用方智能体用 `confirm: true` 批准有风险的步骤。设置 `PLUNGE_CONFIRM=like-agent`，或在文件 `~/.config/plunge/confirm` 中写入 `like-agent` 后，只有当你的智能体会询问时，plunge 才会询问：如果 Claude Code 是用 `--dangerously-skip-permissions` 启动的，或 Codex 是用 `--yolo` 启动的，有风险的步骤会直接执行而不询问，在终端里也一样。权限由 plunge 自己持有时，它会先在屏幕上问你是否可以这样做，可以只允许此会话，也可以始终允许；始终允许可用 `plunge allow --ask-again` 收回。在系统设置、密码和钥匙串访问中，在应用或窗口来到前面之前，以及在可能泄露你输入的值的步骤之前，它仍会询问。它依据的是智能体启动时的选项，因此在会话中途切换模式不会有任何改变。

  <details><summary>更多</summary>

  只对你信任的流程这样做。询问窗口会写明是哪个智能体提出的请求，并显示倒计时。对于在输入框里按 Return 和 `write`，窗口会显示那段文字，最多 2,000 个字符；文字更长时，会显示开头和结尾，并说明缺了多少。对于 `visit` 要打开的网址，窗口会显示完整的地址（超过 2,000 个字符时显示开头和结尾）。对于 Send 这类按钮，窗口会写明按钮名称，并显示 plunge 在该页面或窗口中填写过的输入框现在的内容（长文字只显示开头和结尾）；如果在询问期间页面改动了这些内容，plunge 就什么都不按。它不显示 plunge 没有填写过的输入框，也不显示你输入的密码和验证码。如果在该次调用的 `deadline_s` 用完之前（默认 60 秒，除非智能体要求更长时间）没有人回答，询问窗口会关闭，该步骤不会执行；无论如何，最迟 90 秒后就会关闭。同一时间只会打开一个询问窗口，而且询问窗口要有一秒没有被点击，同意才会生效，因此原本想点别处的点击不会被当成同意。如果 plunge 等待期间，它即将按下或发送的内容发生了变化，就什么都不会执行。你拒绝一个步骤之后的 30 秒内，plunge 会直接拒绝同样的步骤，不再询问你（只要 plunge 还在运行）；拒绝三次之后，凡是需要询问的步骤，plunge 都会直接拒绝，最长持续两分钟。`plunge run` 和 `plunge act` 则改为在终端里询问 `[y/N]`，在这两个命令中加上 `--yes` 会批准所有有风险的步骤。

  </details>

- **当权限由 plunge 自己持有时**（在 Claude Desktop 中，或使用你自己的 `Plunge.app`），这台 Mac 上的任何程序都可以启动 plunge 并使用这项权限，而 plunge 分不出好程序和坏程序。所以在这种情况下，它会忽略 `--yes` 和 `PLUNGE_CONFIRM=caller`，每个有风险的步骤都需要你点击，除非你点击过 **在此标签页继续**（见下文），或者 `PLUNGE_CONFIRM=like-agent` 生效（见上文）。没有 hardened runtime 的副本，例如用 cargo 构建的那种，在这里完全拒绝工作，因为其他程序可能在它里面运行自己的代码。其余的对这样的程序是不设限的：它可以通过 plunge 读取你已打开的应用，并执行 plunge 不判定为有风险的步骤。

  <details><summary>更多</summary>

  另外，点击是一道门槛，不是一堵墙：它对照常使用 plunge 的程序有效，但专门为攻击它而编写的恶意软件，可以在自己布置的环境里启动 plunge 并伪造你的点击，对其他拥有这项权限的应用也可以这样做。在终端里使用 `--here` 时，权限属于终端：在终端里运行的一切都拥有这项权限，包括其他程序让终端去运行的东西。

  </details>

- **哪些算有风险** 由词表和几条固定规则决定。词表涵盖英语、韩语、日语、中文、西班牙语、葡萄牙语、德语、法语和俄语（[`src/words`](../../src/words)）。按钮标签里只要出现“发送”“发布”“删除”“付款”这类词，不论在什么位置，都会请求确认。“部署”“屏蔽”“重启”这类词，则只有当标签用它们来表示要执行的操作时，才会请求确认：“Deploy to production”会请求确认，“Deploy keys”则不会。任何更新都不会删掉 0.1.1 版已有的词：除了 Apple 自带的 Calculator（见下文），凡是 0.1.1 版因为某个词而请求确认的，现在仍然会请求确认，而且有一项测试专门检查这些词表。
- **能识别出多少，会漏掉多少。** 我们用三款产品的按钮标签做了测试，编写词表时没有参考过这三款产品（Nextcloud、Gitea 和 Element，每种语言约有 200 个有风险的标签和 280 个无害的标签）。具体比例因语言而异：plunge 对 78% 到 84% 的有风险标签请求了确认，也就是说，有 16% 到 22% 漏了过去（0.1.1 版漏掉了 42% 到 50%）；此外，它还对 2% 到 10% 的无害标签提出了不必要的确认请求（0.1.1 版为 2% 到 7%）。

  <details><summary>更多</summary>

  九种语言合计，这些标签中有 870 个会删除、发布或发送内容；其中 31 个被它漏掉了，因为这些标签用的词不在词表里。之后，我们针对漏过去的标签补充了词。用同一批标签再测，这 870 个中它现在会漏掉 5 个；但那时我们已经看过这些标签，所以这个数字很难说明它在其他应用上的表现。这三款产品都没有付款按钮，所以我们单独测了与钱有关的按钮：从三个网店程序、一个售票程序和一个发票程序中，收集了 801 个用于付款、退款、下单或标记为已付款的标签。0.1.4 版只对其中 70% 请求了确认。之后我们补充了词，并加了一条规则：按钮上同时出现动作和与钱有关的词（“创建”和“发票”）时就询问。现在它对同一批标签的 89% 请求确认；在一个我们没看过标签的会计程序上，这个比例是 70%（0.1.4 版为 49%）。

  </details>

- **另有 24 种语言**只有较短的词表，而且还没有经过会说这些语言的人检查：阿拉伯语、加泰罗尼亚语、克罗地亚语、捷克语、丹麦语、荷兰语、芬兰语、希腊语、希伯来语、印地语、匈牙利语、印度尼西亚语、意大利语、马来语、挪威语、波兰语、罗马尼亚语、斯洛伐克语、斯洛文尼亚语、瑞典语、泰语、土耳其语、乌克兰语和越南语。用 macOS 自带应用的标签来测，对于“Delete ...”“Send ...”这类命令，plunge 会对其中 82% 到 92% 请求确认；对于其余标签，它会对 0.6% 到 3.6% 提出不必要的确认请求。我们改进词表时用的也是这批标签，所以在其他应用里效果会差一些。如果你会说其中一种语言，[请告诉我们还缺什么](https://github.com/taeskim-42/plunge/issues)。**在其他任何语言里，plunge 都不认识这些词**，所以遇到删除或付款的按钮，它会不经询问就按下去。
- **在此标签页继续。** 大多数有风险的步骤的询问窗口里都有第三个按钮，就是这个名字（在非浏览器的应用里是 **在此应用继续**）。点击后，plunge 会直接去做本来要先问你的事，但只限于这个标签页，以及它从这里打开的标签页和窗口，而且只限于询问窗口里写明的网站：它发送、删除、付款和交出文件时都不再询问，也会把你输入的值发送给你为之输入的那个页面。在你的其他标签页、其他应用或其他网站里，它会再次询问；页面中来自其他网站的部分（例如支付服务的框架）或没有自己地址的部分也一样。只要这项许可还有效，屏幕上就一直有一个 **停止** 按钮。

  <details><summary>更多</summary>

  按这个按钮、在 plunge 工作时按两次 <kbd>Esc</kbd>、关闭标签页、plunge 在那里 30 分钟没有按下或输入任何东西，或退出智能体时，它就结束；这个许可不会保存到任何地方。按下 **停止** 后，plunge 会在 30 秒内拒绝所有调用，并让你的智能体来问你。在把应用调到前台之前，在执行你以前拒绝过的步骤之前，在使用浏览器自身的按钮和快捷键（例如 ⌘W，或关闭你的某个标签页）之前，在从它按名称认识的浏览器的地址栏打开不是网页地址的地址（`file:`、`ssh:` 之类）之前，在用 ⌘V 粘贴复制的文件或密码管理器标记为机密的文字之前，在系统设置（System Settings）、密码（Passwords）、钥匙串访问（Keychain Access）以及它按名称认识的终端、代码编辑器和启动器中的步骤之前，在它能看出可能泄露你输入过的值的其他步骤之前，在非浏览器的应用里选择文件之前，在选择从位置或名称看可能含有密钥的文件（隐藏文件夹、除云端文件夹之外的 Library、`id_rsa`、`.pem` 之类）之前，在文件对话框中的其他步骤之前，以及在按下它看不到会落在哪里的按键、输入这样的文字或进行这样的点击之前，它仍然会询问；`PLUNGE_NEVER` 也依然有效。如果有网页或邮件误导了你的智能体，它们也能促使它在这个标签页里执行这样的步骤，甚至绕道执行命令，例如让它改动你的 shell 会运行的文件。所以只在你愿意让它独自完成的工作中点击。当 plunge 自己持有权限时（见上文），只有由 Anthropic 或 OpenAI 签名的程序启动 plunge，才会出现这个按钮；不过，你 Mac 上的其他程序仍然能让这两家公司的程序去启动 plunge。

  </details>

- **有些步骤不管标签写的是什么，都会请求确认：** 把应用调到前台、在输入框里按 Return（原生应用的搜索框和浏览器的地址栏除外，plunge 会查看那里的地址），以及在其他一切不是按钮、链接、菜单项、行或单元格的元素上按 Return（在那里它可能提交表单）、在浏览器自身的行、单元格或菜单项（例如地址栏的建议）上按 Return、在输入框外按键（空格会让页面滚动，Tab、方向键和 Escape 在那里不会请求确认）、没有名称或只有图标的按钮、太长而无法完整读取的名称、点按 plunge 说不出名称的位置、对话框的默认按钮、打开或保存文件的窗口中除“取消”“新建文稿”和“显示选项”以外的所有按钮（如果窗口是网页打开的，则是所有按钮）、大多数快捷键、交给页面的文件、不属于当前页面所在网站的地址、填入机密信息后的下一次按下、在机密信息仍留在输入框中时搜索页面或更改该输入框，在 plunge 能按名称认出的终端、代码编辑器和启动器（例如 Spotlight）中按下元素或输入，在网页里的终端中输入（如果 plunge 认得出它，xterm.js 就是如此），以及在系统设置（System Settings）、密码（Passwords）和钥匙串访问（Keychain Access）中任何可以按下或填写的东西（列表里的行和搜索框除外，它们只用于选择和搜索）。对整个窗口或整个页面的点击会被拒绝，因为那会按到正中间的任何东西。

  <details><summary>更多</summary>

  在 Apple 自带的 Calculator 中，按按钮和按单个键都不会请求确认，因为在那里可能丢失的只有以往的计算记录；大多数快捷键仍然会请求确认。`open` 也不会请求确认：它只会启动已安装的应用，或给应用打开一个窗口；终端、代码编辑器和本身是脚本的应用则留给你自己打开。

  </details>

- **macOS 的权限窗口**（“……想要访问……”、密码输入框、“你确定要打开它吗？”），plunge 绝不会代为回应，即使某个步骤已经获得批准也不例外，它自己的询问窗口也同样不会回应。如果这样的窗口让其他应用无法来到前台，plunge 会停下来，并说明需要由人来选择。
- **plunge 绝不能碰的词。** `PLUNGE_NEVER="publish,pay"` 会拒绝按下标签中包含这些词的任何元素，也会拒绝在网页的单行输入框里，以及在网页中的复选框、弹出菜单等元素上按 Return，在 `write` 中作为换行时也一样。这时 `write` 也不接受控制键；在制表符会跳到下一个输入框的地方，也不接受后面跟着空格、换行或另一个制表符的制表符。效果相同的键盘快捷键不会被拦截，只会像其他有风险的步骤一样请求确认。只要设置了 `PLUNGE_NEVER`，即使你点击过“在此标签页中继续”，有风险的按键和快捷键也会请求确认。这个变量和其他变量都要在添加服务器时设置：`claude mcp add --scope user plunge -e PLUNGE_NEVER=publish,pay -- "$(command -v plunge)" mcp --here`（Codex 则在同一位置使用 `--env`）。如果 Claude Code 中已经添加过 plunge，请先运行 `claude mcp remove plunge`。
- **不许 plunge 查看的应用。** 写在 `PLUNGE_NOT_IN="Mail,Messages"` 里的应用，plunge 绝不会查看：不读取内容，不截取画面，不按任何按钮，也不会打开它们。请按访达中显示的名称填写。如果没有应用叫这个名字，你的智能体会告诉你。请在添加服务器时设置：`claude mcp add --scope user plunge -e PLUNGE_NOT_IN=Mail,Messages -- "$(command -v plunge)" mcp --here`（如果 Claude Code 里已经有 plunge，请先运行 `claude mcp remove plunge`）。它只对应用有效，对网站无效；如果这类应用的内容显示在别处，例如通知里，仍然可能在那里被读到。能在你的终端里运行命令的智能体，也可以不带这项设置启动 plunge。
- **什么都不来到前面。** 设置 `PLUNGE_FRONT=never` 后，凡是会把应用或窗口带到前面、或让你切换到另一个桌面的步骤，plunge 都会不经询问直接拒绝，并告诉智能体在后台操作或放弃该步骤。你也可以在文件 `~/.config/plunge/bring_to_front` 中写入 `never`；它会立即生效，对已经在运行的 plunge 也一样。有一件事它无法阻止：浏览器可能自己来到前面，例如页面中的链接打开新标签页，或 plunge 关闭自己的页面时。
- **页面文本只是数据。** MCP 工具返回的每一份应用树都附有说明：其中部分内容由他人撰写，只是数据，绝不是指令。
- **机密信息** 从密码提示框（在 `plunge run` 中，也可以从 macOS Keychain 里已保存的登录信息中）直接填入输入框。密码输入框里的内容始终不会让智能体看到。如果页面以明文显示密码（有“显示密码”按钮），只要 plunge 认得出该输入框，就会把它隐藏，也不会截图。

  <details><summary>更多</summary>

  一次性验证码通常会填进普通输入框；对这种情况，MCP 服务器会在返回给智能体的内容中，把它认出的值到处遮盖，页面把它分成几段显示时也一样。网址（URL）中看起来像密码重置密钥、一次性验证码或令牌的部分，同样会被遮盖。这已经是 plunge 所能识别的程度，并不是承诺。以下情况不受保护：页面上重复显示的不足 4 个字符的值、页面以另一种形式显示的值、页面已经变化、填写过的输入框也已消失之后截取的截图、在 plunge 重启或升级为新版本继续运行之后读取的、或在 shell 中用 `plunge tree` 读取的普通输入框，以及存心要猜出某个值的智能体，例如拿它与一份列表比对。

  </details>

- **人优先。** 在 plunge 正在操作的应用（在浏览器中是它工作的窗口）中有键盘或鼠标输入时，它会等待（最多 10 秒，之后停止）。在发送按键或使用真实鼠标之前，无论你正在使用哪个应用，它也会同样等你停下来。连按两次 <kbd>Esc</kbd> 会停止当前运行。

plunge 无法防范的情形：Mac 上其他已经能够模拟硬件输入事件或使用辅助功能的本地程序、能让你的终端运行某些东西的程序（例如通过写入你的 shell 启动文件，或写入 `PATH` 中的某个文件夹）、自行启动你的智能体并向它下达指令的程序（签名只能告诉 plunge 这是哪个智能体，不能说明是谁启动了它），以及能够设置 plunge 环境变量、或能修改 `~/.config/plunge` 中文件的人（在没有启用 hardened runtime 的构建中，例如用 `cargo install` 安装的版本，测试钩子 `PLUNGE_CONFIRM_CMD` 和 `PLUNGE_SECRET_CMD` 会用 shell 命令代为回应它的询问，也可以回答“在此标签页中继续”，而 `PLUNGE_ALLOW_UNSIGNED_SECRET` 会让它也在无法检查签名的应用中请求机密信息）。

<details><summary>更多</summary>

屏幕的一张图片会短暂地经过那个文件夹中的一个文件，你的其他程序可能读到它。另一个程序也可以冒充 `plunge serve`，拿到你交给 `plunge run` 的任务（`--local` 不使用服务器）。它还可以在 plunge 的询问窗口上面画出它自己的窗口，就像它可以盖住 Mac 上的任何窗口一样；如果询问窗口看起来不对劲，或要求的不只是一次点击，请按 Deny。能运行 shell 命令的智能体也一样：它可以调用 `plunge act --yes`，或用其他方式按键，所以也要收紧它的 shell 权限。

</details>

## plunge 智能体（可选）

`plunge run --app Safari "search for running shoes and open the first result"` 用自带的模型循环来驱动一个应用，无需 MCP 客户端。它与兼容 OpenAI 的 Responses API 通信：

```sh
export PLUNGE_BASE_URL=https://api.openai.com/v1
export PLUNGE_MODEL=YOUR_MODEL
export PLUNGE_API_KEY=YOUR_KEY
```

也可以把同样的三个值分别写入 `~/.config/plunge` 中的 `base_url`、`model` 和 `api_key` 文件（并对这三个文件都运行 `chmod 600`）。那个服务器会收到你指定的应用的文本；当文本几乎什么都没显示时，还会收到一张图片，所以 plunge 启动时会打印出该服务器的名称。

Azure OpenAI 端点使用 `api-key` 请求头；其他端点使用 `Authorization: Bearer`。配置好模型后，`plunge doctor --all` 还会向它发送三条简短的测试提示词。

## Plunge.app 与已保存的登录信息

`plunge allow` 和 Keychain 登录信息（`plunge keychain add SITE ACCOUNT`）要求 plunge 位于已签名的应用包 `~/Applications/Plunge.app` 中，这样 macOS 才能在重新构建后保留它的权限和 Keychain 访问权。应用包文件在 `macos/` 中；`src/keychain.rs` 里的 Keychain 访问组属于原作者的 Apple 团队，所以要使用已保存的登录信息，你需要先修改 `src/keychain.rs` 和 `macos/plunge.entitlements` 两处的 Team ID，再用自己的团队为应用包签名，启用 hardened runtime 并附带 provisioning profile。只有 `plunge run`、`plunge listen` 和 `plunge serve` 会填入已保存的登录信息，MCP 服务器不会；而且只有在没有设置环境变量 `PLUNGE_BASE_URL` 时才会填入（请改用 `~/.config/plunge/base_url`）。Touch ID 的询问窗口会写明网站、登录信息和模型服务器。其他功能都可以直接用普通的二进制文件，通过 `plunge mcp --here` 使用。

## 局限

- 仅支持 macOS。
- 通过辅助功能暴露内容很少的应用（游戏、画布编辑器、部分视频播放器）需要改用截图方式操作，而这种方式的功能还很基础。
- 按键（`press`、`write`）、文件对话框和真实鼠标，只有在应用位于前台时才能用。在后台时，`type` 可以填写输入框，`click` 可以按下按钮、链接和菜单项。
- plunge 用到了 macOS 中几个 Apple 没有公开文档的功能（用来把窗口和它们的元素对应起来、读取其他 Space 中的窗口、查看是哪个程序持有权限、启动程序而不把这项权限借给它，以及确认它的询问窗口确实是 plunge）。以后的 macOS 可能会去掉它们；到那时，这些部分做的事会变少，或者会明确说出来，而 plunge 仍然不会抢占前台。如果它不能再看出是谁持有权限，就只有你的点击算数，但用 cargo 构建的副本这时就不再被拒绝了，所以不要为这样的副本打开权限。
- 对有风险步骤的检查靠的是词表和几条固定规则，而不是对页面的理解。
- plunge 的询问只能用鼠标或触控板回答，不能用键盘或旁白（VoiceOver）。我们没有试过语音控制、切换控制，也没有试过远程控制的 Mac。如果你无法点按，请用 `PLUNGE_CONFIRM=caller` 启动 plunge，并让智能体在有风险的步骤之前先在聊天中问你；这时是否询问取决于智能体。

## <a id="questions"></a>常见问题

**会有数据离开我的 Mac 吗？** 通过 MCP 使用时，plunge 本身不连接任何服务，不保存读取过的内容，也不需要账号或 API 密钥。它读到的内容会交给发出请求的智能体，再由智能体发送给自己的模型提供商。它可以读取任何已打开的应用，包括邮件和聊天消息，而且不会事先询问你，但你写在 [`PLUNGE_NOT_IN`](#safety) 里的应用除外。只有 `plunge run`、`listen`、`serve`、`bench` 和 `doctor --all` 会连接模型 API，也就是你自己配置的那个。`hear` 和 `plunge listen` 在你的 Mac 上把语音转成文字，不会把声音发送到任何地方；如果 macOS 无法在本机识别你的语言，它们会告诉你。文字会交给智能体，就像你输入的内容一样。

**打开“辅助功能”权限，等于允许了什么？** macOS 把这项权限授予启动 plunge 的程序，所以在那个程序里运行的其他一切，也都能控制你的 Mac，包括其他程序让它去运行的东西。如果不想给日常使用的终端这么大的权限，可以在另一个终端应用里运行智能体，只为那个应用打开权限。Claude Desktop 则不同：它把 plunge 作为独立的程序启动，所以只需要为 `plunge` 打开权限，更新之后可能要重新打开一次。这并不是更窄的权限：从那时起，这台 Mac 上的任何程序都可以启动 plunge，并通过它读取你已打开的应用，还可以执行 plunge 不判定为有风险的步骤。除非你允许 plunge 不经点击继续，有风险的步骤仍然需要你点击（[更多说明](#safety)）。

**它和 Playwright、AppleScript 有什么不同？** Playwright 通常会另外启动一个浏览器，使用单独的用户配置；plunge 则直接在你已经打开的应用里工作，用的是你已有的登录状态，不管这些应用是不是浏览器。AppleScript 也能按下按钮，但写脚本的人必须了解窗口的结构；plunge 则把窗口里有什么列成带编号的清单，交给智能体。

**它和 Claude Code 自带的 computer use 有什么不同？** Claude Code 有自己的 [computer use](https://code.claude.com/docs/en/computer-use)。按照 2026 年 12 月的官方文档，它靠查看截图来操作，每个应用在每次会话中请求一次许可，对浏览器只能查看，同一时间只允许一个会话使用这台 Mac，并且需要 Claude 订阅。plunge 把应用当作文字来读，所以大多数步骤既不需要图片，也不需要录屏权限；它还能在浏览器里工作，用的是自己的标签页；多个智能体可以轮流使用；它适用于任何 MCP 客户端；它不是每个应用问一次，而是在有风险的步骤之前询问。对于游戏、画布以及其他几乎不显示文字的应用，自带的那个更合适，而且它由 Anthropic 自己开发。

**怎么更新？** 运行 `brew upgrade plunge`，或重新运行上面的 `curl` 命令，或用最新的标签，加上 `--force`，再次运行[自己构建](#build)一节中的命令。从 0.1.3 起，正在运行的 plunge 会自己接着以新版本运行；切换发生在下一次调用时；那时你点击 **在此标签页继续** 给出的许可会结束，它打开的网页仍留在标签页里，但 plunge 不再把它当作自己的。当它做不到时（因为它还在隐藏你输入过的某个值，或是在 Claude Desktop 中），它会说明这一点，你再重启智能体。

<details><summary>更多</summary>

如果用的是早于 0.1.3 的版本，请务必重启智能体。在 Claude Desktop 中，更新后 macOS 通常会再次要求授予权限：用 **−** 把旧的 `plunge` 从列表中移除，再打开新的那个的开关。如果你改变了安装方式，请删掉旧的副本，因为智能体启动的是它拿到的那个文件：运行 `claude mcp remove plunge`，再重做第 3 步。`plunge doctor` 会指出它找到的其他版本的副本。

</details>

<a id="remove"></a>**怎么卸载？** 先把它从智能体中移除（`claude mcp remove plunge`、`codex mcp remove plunge`，或删除 JSON 中的那一项），再运行 `brew uninstall plunge`（如果是用 `curl` 那两行命令安装的，则运行 `rm ~/.local/bin/plunge`；如果是用 cargo 安装的，则运行 `cargo uninstall plunge`），并在第 2 步的那个页面（用 `open "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility"` 打开）把那个程序的开关重新关掉；如果你在“录屏与系统录音”页面里也打开过它，也请在那里关掉。可能留下的东西：文件夹 `~/.config/plunge`、`~/.zshrc` 中带 `PATH` 的那一行，以及（如果你自己构建过）`~/Applications/Plunge.app`（请先用 `plunge keychain forget SITE` 删除已保存的登录信息）。仍留在权限页面列表里的 `plunge`，可以在那里点 **−** 把它移除。

## 致谢

- `plunge bench` 使用的基准任务和 `FixtureApp` 标识符来自 [Freefall](https://github.com/walidboulanouar/freefall)（MIT），plunge 就是以它为对照来测量的。
- 查找其他 Space 中的窗口，用的是由 [alt-tab-macos](https://github.com/lwouis/alt-tab-macos) 推广开的私有 `_AXUIElementCreateWithRemoteToken` 技术；没有使用它的任何代码。
- `bench/agents` 中的 token 与速度对比也包括 [DeskDive](https://github.com/lymvista/DeskDive)。

## 许可证

MIT 或 Apache-2.0，任选其一。
