<p align="center">
  <img src="../../assets/plunge-icon.png" width="128" alt="plunge icon">
</p>

<h1 align="center">plunge</h1>

<p align="center">
  <b>Claude Code 같은 AI 에이전트가 내 Mac의 앱을 쓸 수 있게 해 줘요.</b><br>
  대부분의 단계는 스크린샷도 마우스도 쓰지 않아요. 앱은 대개 뒤에 그대로 있고, plunge는 앱을 앞으로 꺼내기 전에 먼저 물어봐요.
</p>

<p align="center">
  <a href="../../README.md">English</a> · 한국어 · <a href="README.ja.md">日本語</a> · <a href="README.zh-CN.md">简体中文</a> · <a href="README.es.md">Español</a> · <a href="README.pt-BR.md">Português</a> · <a href="README.de.md">Deutsch</a> · <a href="README.fr.md">Français</a> · <a href="README.ru.md">Русский</a>
</p>

---

평소 말하듯이 부탁하면, 에이전트(Claude Code, Codex 등)가 Safari, Chrome, Finder, 계산기, 웹 페이지의 폼처럼 내가 실제로 쓰는 앱에서 클릭과 입력을 대신해 줘요. 첫 작업까지는 5분쯤 걸려요.

plunge는 스크린 리더처럼 앱을 읽어 버튼과 입력란마다 번호가 붙은 짧은 목록으로 만들고, 스크린 리더가 쓰는 것과 같은 macOS 기능(접근성)으로 그 항목을 눌러요. 그래서 빠르고, 토큰도 적게 들고, 하던 일을 계속할 수 있어요.

<p align="center">
  <img src="../../assets/demo.gif" width="700" alt="Google Chrome에서 문의하기 폼의 입력란이 작은 보라색 에이전트 커서와 함께 하나씩 저절로 채워져요. 그다음 확인 창이 이렇게 물어요: Allow this in Google Chrome? claude-code가 plunge로 Send를 누르려고 해요. Allow 또는 Deny.">
</p>

Claude Code가 테스트 페이지의 폼을 채우는 모습이에요. Send를 누르기 전에 plunge가 사용자에게 물어봐요. 위험한 버튼을 놓칠 때도 있으니(저희 테스트에서 다섯 개 중 하나꼴, 돈과 관련된 버튼은 많게는 세 개 중 하나꼴) 일하는 동안에는 Mac 앞에 있어 주세요([자세히](#safety)). (한 번에 녹화한 영상이고 속도는 실제 그대로예요. 일부를 잘라 냈어요.)

## 시작하기

macOS 14 이상을 쓰는 Mac과, Claude Code 같은 에이전트가 필요해요. plunge는 무료이고 계정도 API 키도 필요 없어요. 에이전트는 평소 쓰던 요금제를 그대로 써요. [삭제하기](#remove)는 1분이면 돼요. 지금까지는 macOS 26과 27을 쓰는 Apple Silicon Mac에서만 테스트했고, 유료 Apple 서명은 아직 없어요([더 알아보기](#macs)). plunge가 앱에서 읽은 내용은 에이전트에게 가고, 거기서 에이전트의 모델 제공업체로 가요([더 알아보기](#questions)).

아래 명령은 Claude Code가 실행되고 있지 않은 터미널 창에 붙여 넣으세요(<kbd>Cmd</kbd>+<kbd>N</kbd>을 누르면 새 창이 열려요).

### 1. plunge 설치하기

[Homebrew](https://brew.sh)로 설치하려면:

```sh
brew install taeskim-42/tap/plunge
```

Homebrew가 없나요? 아래 두 줄을 실행하면 Homebrew 없이도 똑같이 설치돼요.

```sh
mkdir -p ~/.local/bin && curl -fsSL https://github.com/taeskim-42/plunge/releases/latest/download/plunge-macos-universal.tar.gz | tar -xz -C ~/.local/bin plunge
echo 'export PATH="$HOME/.local/bin:$PATH"' >> ~/.zshrc && source ~/.zshrc
```

설치됐는지 보려면 `plunge --version`을 실행하세요. `plunge`와 숫자가 나오면 된 거예요. 안 나오면 ‘[문제가 생기면](#fails)’을 보세요.

### 2. 앱을 제어할 권한 주기

> **이 권한을 켜기 전에:** macOS는 이 권한을 plunge에만 주는 것이 아니라 터미널 앱 전체에 줘요. 켜져 있는 동안에는 그 터미널에서 실행하는 모든 것이 메일과 메시지를 포함해 Mac의 앱을 읽고 제어할 수 있어요([더 알아보기](#questions)). 한번 써 보기만 하나요? 다 쓴 다음 같은 페이지에서 다시 끄세요. 매일 쓴다면 에이전트 전용으로 터미널 앱을 하나 더 두는 편이 더 안전해요(예: iTerm).

에이전트가 터미널에서 실행되지 않는다면(Claude Desktop, VS Code) 대신 ‘[다른 에이전트](#others)’를 따르세요. 그 밖의 모든 분은 에이전트를 실행하는 터미널 앱에서:

```sh
plunge doctor
```

`ready:`라고 나오면 3단계로 가세요. `not ready:`라고 나오면 함께 나온 명령을 실행하세요. 스위치가 있는 페이지가 열려요. 거기서 이름이 나온 프로그램을 켜세요. Claude Code를 ‘터미널’ 앱에서 쓴다면 그 프로그램은 ‘터미널’(Terminal)이에요. plunge도 아니고 Claude도 아니에요. 목록에 없으면 **+** 버튼을 클릭해서 고르세요(‘터미널’은 응용 프로그램 → 유틸리티에 있어요). macOS가 암호를 물어볼 수도 있어요.

그런 다음 `plunge doctor`를 다시 실행하세요. 아직도 `not ready:`인가요? 그 프로그램을 종료하고(<kbd>Cmd</kbd>+<kbd>Q</kbd>) 다시 열어서 한 번 더 해 보세요.

### 3. 에이전트에 추가하기

Claude Code:

```sh
claude mcp add --scope user plunge -- "$(command -v plunge)" mcp --here
```

plunge가 Mail과 Messages를 들여다보지 않게 하려면([어디까지 되는지](#safety)) 대신 이 줄을 쓰세요(이미 추가했다면 먼저 `claude mcp remove plunge`를 실행하세요).

```sh
claude mcp add --scope user plunge -e PLUNGE_NOT_IN=Mail,Messages -- "$(command -v plunge)" mcp --here
```

Codex:

```sh
codex mcp add plunge -- "$(command -v plunge)" mcp --here
```

실행한 뒤 `Added`라고 나오면 성공이에요(`already exists`는 전에 이미 추가했다는 뜻이에요. 0.1.0이나 0.1.1로 추가했다면 [아래](#old)를 보세요). **에이전트가 실행 중이면 종료했다가 다시 시작하세요**(Claude Code는 `/exit`, 그다음 `claude`). 더 보기: [다른 에이전트](#others).

### 4. 첫 작업 시켜 보기

먼저 터미널 창을 한쪽으로 옮겨서, 계산기가 열릴 때 보이게 하세요. 그런 다음 에이전트에게 이렇게 부탁하세요.

```
Use plunge to work out 127 × 46 in Calculator.
```

(뜻: plunge로 계산기에서 127 × 46을 계산해 줘.) 처음에는 에이전트가 plunge를 써도 되는지 터미널에서 먼저 물어봐요. 여러 번 물어볼 수도 있어요. 질문에 plunge가 나오면 **Yes**를 고르세요. 대답하기 전까지 계산기에서는 아무 일도 일어나지 않아요. 대답하고 나면 계산기가 열리고, 작은 보라색 커서가 어떤 버튼을 누르는지 하나하나 보여 줘요. 답은 5,842예요. plunge가 일하는 동안 언제든 멈추려면 <kbd>Esc</kbd>를 두 번 누르세요.

답은 나왔는데 계산기가 열리지 않았다면 plunge를 쓰지 않은 거예요. Claude Code에서 `/mcp`를 입력해 plunge가 연결됐는지 확인하고, 아래 ‘[문제가 생기면](#fails)’을 보세요.

다음에는 원하는 일을 직접 시켜 보세요. 예를 들면 이렇게요: `Use plunge to look at my front Safari window and tell me what it is about.` (뜻: plunge로 맨 앞의 Safari 창을 보고 무엇에 관한 것인지 알려 줘.) 한국어로 말해도 돼요.

## 설치와 설정 더 알아보기

### <a id="fails"></a>문제가 생기면

| 이렇게 나오면 | 이렇게 하세요 |
|---|---|
| `command not found: plunge` | 터미널 창을 새로 여세요. 그래도 안 되면 1단계를 전과 같은 방법으로 다시 하세요(이때 오류가 나오면 다운로드에 실패한 거예요). `cargo install`로 설치했다면 ‘직접 빌드하기’에 있는 `PATH` 줄을 실행하세요 |
| 스위치를 켠 뒤에도 또 `not ready:` | 그 줄에 나온 프로그램의 스위치가 켜져 있는지 확인한 다음, 그 프로그램을 종료하고(<kbd>Cmd</kbd>+<kbd>Q</kbd>) 다시 열어서 `plunge doctor`를 한 번 더 실행하세요 |
| `Missing a command after the server name` | 셸이 plunge를 찾지 못한다는 뜻이에요. 위의 ‘command not found’ 줄과 같은 방법으로 해결하세요 |
| `Failed to connect` | `claude mcp remove plunge`를 실행하고, `plunge --version`이 제대로 되는지 확인한 다음, 3단계의 명령으로 다시 추가하세요 |
| `claude mcp list`에 `Not checked` | `claude mcp list`를 실행한 폴더에서 `claude`를 한 번 실행하세요 |
| `plunge may not use Accessibility yet` | 메시지에 나온 `open` 명령을 실행한 다음, 메시지가 알려 주는 프로그램의 스위치를 켜세요. tmux 안에서는 터미널이 아니라 `tmux`를 켜야 해요 |
| `nothing readable` | 앱에 열린 창이 없거나, 창 안에 plunge가 읽을 수 있는 것이 없다는 뜻이에요. 창을 열고 다시 해 보세요 |
| `no running app named` | 메시지에 나온 이름 중 하나를 쓰세요 |
| `plunge doctor`의 답에 `another plunge:` | 예전 plunge가 이 Mac에 아직 남아 있고, 에이전트가 그것을 실행하고 있을 수 있어요. 그 복사본을 지우고 `claude mcp remove plunge`를 실행한 다음 3단계를 다시 하세요 |
| `this step works only in front` | plunge는 스스로 앱을 앞으로 가져오지 않아요. 앱을 직접 앞으로 가져오거나, 에이전트가 plunge에게 그렇게 하라고 요청했을 때 **이번만**을 누르세요 |
| `N processes are named` | 같은 앱이 두 개 이상 열려 있다는 뜻이에요. 목록에 나온 프로세스 번호(`pid`) 중 어느 것을 쓸지 에이전트에게 알려 주세요 |

스위치가 있는 페이지를 직접 찾으려면 시스템 설정의 ‘개인정보 보호 및 보안’ 안을 보세요. 페이지 이름은 macOS 버전에 따라 달라요. macOS 26까지는 **손쉬운 사용**, macOS 27.0~27.2에서는 **기기 제어 및 데이터 접근**이에요. 27.3부터는 영어 이름이 **System & App Protection Override**로 바뀐다고 하는데, 저희가 그 버전을 직접 확인하지는 못했고 한국어 이름도 아직 몰라요. [Anthropic의 문서](https://code.claude.com/docs/en/computer-use)에 따르면 거기서는 **+**로 프로그램을 추가한 다음 **Choose Apps**가 아니라 **Override System Protections**를 골라야 해요. VoiceOver와 확대/축소가 있는 별도의 ‘손쉬운 사용’ 메뉴와는 다른 곳이에요.

### <a id="others"></a>다른 에이전트

프로그램을 실행할 수 있는 MCP 클라이언트라면 모두 쓸 수 있어요. 대부분은 JSON 파일에 아래 항목을 넣으면 돼요. `command`에는 `command -v plunge`가 출력하는 경로를 적으세요(Intel Mac에서 Homebrew로 설치했다면 `/usr/local/bin/plunge`예요).

```json
{"mcpServers": {"plunge": {"command": "/opt/homebrew/bin/plunge", "args": ["mcp", "--here"]}}}
```

| 클라이언트 | 할 일 |
|---|---|
| Claude Desktop | 위 항목을 `~/Library/Application Support/Claude/claude_desktop_config.json`에 넣고, 앱을 종료했다가 다시 여세요. 에이전트가 plunge를 처음 쓸 때 macOS가 권한을 물어요. 그때 `plunge` 자체의 스위치를 켜고([그러면 무엇을 허용하는지](#questions)) 다른 것은 켜지 마세요. 이 경우에는 Homebrew나 `curl`로 설치한 버전을 쓰세요. cargo로 빌드한 것은 이런 방식에서는 동작을 거부해요([이유](#safety)) |
| VS Code (Copilot) | 위 항목을 `~/.copilot/mcp-config.json`에 넣고, `"type": "stdio"`와 `"tools": ["*"]`도 추가하세요 |
| Gemini CLI | `gemini mcp add --scope user plunge "$(command -v plunge)" mcp --here`를 실행하세요 |

에이전트가 다른 앱 안에서 돌아간다면, 2단계의 페이지에서 스위치를 켤 프로그램은 그 앱이에요. 에이전트가 `plunge doctor`를 실행하게 하면 그 앱의 이름을 알 수 있어요.

`--here`는 plunge를 실행한 프로그램의 권한을 쓰라는 뜻이에요. 자체 권한을 가질 수 있는 `Plunge.app`(아래 참고)을 빌드한 경우가 아니면 그대로 두세요.

### 화면 캡처

**화면 및 시스템 오디오 녹음**도 ‘개인정보 보호 및 보안’ 안에 있는데, 선택 사항이에요. plunge가 앱 창을 캡처하는 것은 에이전트가 요청할 때, 또는 `plunge run`에서 앱의 접근성 트리에 거의 아무것도 나타나지 않을 때뿐이에요.

### <a id="macs"></a>지원하는 Mac과 일반 다운로드가 안 되는 이유

macOS 14 이상을 쓰는 Apple Silicon Mac과 Intel Mac용으로 빌드했어요. 지금까지는 macOS 26과 27의 Apple Silicon에서만 테스트했으니, Intel Mac에서 써 봤다면 이슈를 열어 어땠는지 알려 주세요.

plunge에는 아직 Apple의 유료 서명(Developer ID)이 없어서, 웹 브라우저로 내려받은 파일은 macOS가 실행을 막아요. 지원하는 설치 방법은 1단계의 명령이에요. 이 명령들이 내려받는 파일은 macOS가 검사하지 않아요. 파일을 직접 비교하고 싶다면 sha256이 [릴리스 노트](https://github.com/taeskim-42/plunge/releases/latest)에 있어요(Homebrew는 이 비교를 대신 해 줘요).

### <a id="build"></a>직접 빌드하기

이미 Rust(1.88 이상, Xcode 명령줄 도구 포함)를 쓰고 있을 때만 이 방법을 쓰세요. 몇 분 걸려요.

```sh
cargo install --locked --git https://github.com/taeskim-42/plunge --tag v0.1.5 plunge
```

항상 명령 전체를 쓰세요. `cargo install plunge`만 실행하면 crates.io에서 그 이름의 패키지를 찾는데, plunge는 거기에 없어요. 설치한 뒤 셸이 `plunge`를 찾지 못하면 `echo 'export PATH="$HOME/.cargo/bin:$PATH"' >> ~/.zshrc`를 실행하고 터미널 창을 새로 여세요.

### <a id="old"></a>0.1.0이나 0.1.1을 이미 쓰고 있나요?

**업데이트해 주세요.** 이 두 버전은 사용자에게 묻지 않고 위험한 단계를 실행할 수 있었어요. macOS의 권한 창이나 창 한가운데에서 버튼을 누르거나, 일부 메시지 상자에서 Return을 누르는 것이에요([자세히](https://github.com/taeskim-42/plunge/releases/tag/v0.1.3)). 두 버전은 cargo로만 설치할 수 있었으니, `cargo uninstall plunge`로 예전 것을 지우고, 1단계처럼 plunge를 설치하고, `plunge --version`이 0.1.5인지 확인하고(더 낮으면 예전 것이 아직 남아 있는 거예요), `claude mcp remove plunge`(다른 에이전트라면 그 에이전트의 같은 명령)를 실행한 다음, 3단계를 다시 하세요. 아니면 cargo를 계속 쓰세요(Claude Desktop은 해당하지 않아요). [직접 빌드하기](#build)의 명령에 `--force`를 붙여 실행한 다음 에이전트를 다시 시작하세요. 2단계의 페이지에서 `plunge` 자체나 직접 만든 `Plunge.app`의 스위치를 켜 두었다면, 그 항목을 **−**로 목록에서 빼고 예전 `Plunge.app`을 지우세요. 그것이 남아 있는 동안에는 어떤 프로그램이든 여전히 그것을 쓸 수 있어요. 그 `Plunge.app`을 자신의 Apple 팀으로 서명했다면, macOS는 예전 것의 복사본과 새 것을 구별하지 못해요. 그러니 켜기 전에 새 번들에 다른 `CFBundleIdentifier`를 주세요.

## 에이전트가 보는 것과 보내는 것

plunge는 Rust로 만든 프로그램 하나예요. 에이전트가 plunge에서 받는 내용과 돌려보내는 명령은 이런 모습이에요.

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

`open`은 계산기(Calculator)가 닫혀 있으면 열어 줘요. 그다음부터는 한 번 누르는 데 10 ms쯤 걸려요. 계산기는 뒤에 그대로 있고, 마우스도 원래 자리에서 움직이지 않아요. 버튼과 입력란의 이름은 앱에 표시되는 그대로라서, Mac의 언어 설정이 다르면 이름도 달라져요. `@identifiers`는 언어가 달라도 그대로예요.

서버에는 도구가 세 개 있어요.

| 도구 | 하는 일 |
|---|---|
| `observe` | 앱의 요소를 한 줄에 하나씩 `#index`와 함께 보여 줘요(`all_text: true`는 페이지 전체, `screenshot: true`는 이미지) |
| `act` | 명령을 한 줄씩 순서대로 실행하고, 각 명령이 한 일과 트리에서 바뀐 부분을, 많이 바뀌었으면 트리 전체를 돌려줘요(`PLUNGE_TREE=whole`이면 매번 트리 전체) |
| `hear` | 오른쪽 option 키를 누른 채 말하고 손을 뗄 때까지 기다렸다가 말한 내용을 글로 돌려줘요. Claude Code에서 목소리로 일을 시키려면 `/mcp__plunge__talk`를 입력하세요. macOS 26 이상이 필요해요. 화면 아래 띠에 시킨 일이 보이는 동안 esc를 한 번 누르면 에이전트가 다음 단계에서 멈추고, 그 esc는 앞에 있는 앱에 가지 않아요. 비밀번호 칸에서는 띠에 멈추기 단추도 나와요. 그 순간 다른 곳에서 돌던 명령은 끝까지 돌아요. plunge가 권한을 직접 갖는 곳(Claude Desktop, `Plunge.app`)에서는 Anthropic이나 OpenAI가 서명한 에이전트만 쓸 수 있어요. |

`act` 명령:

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

`SEL`은 그 요소를 마지막으로 보여 준 답의 `#N`, `"exact label"`, `@identifier`, 또는 그 뒤에 나타난 것을 가리키는 `new:N`이에요.

## 왜 또 하나의 computer-use 도구인가

대부분의 computer-use 도구는 스크린샷을 보고 마우스를 움직여요. 눈에 보이는 것이면 뭐든 되지만, 단계마다 이미지 한 장이 들고, 모델이 픽셀 좌표를 짐작해야 하고, 내 마우스까지 내줘야 해요.

plunge는 반대쪽에서 출발해요.

- **픽셀이 아니라 트리.** `observe`는 `#27 textfield "Email address" value=""` 같은 텍스트를 몇 KB 돌려줘요(실제로 쓰면서 읽은 52번은 중앙값 1.5 KB, 최대 12 KB였어요. 여기에 들어 있지 않은 아주 긴 웹 페이지는 16~24 KB까지 나와요). 에이전트는 좌표를 짐작하는 대신 `type #27 "me@example.com"`이라고 말해요.
- **백그라운드에서.** 버튼은 `AXPress`로 누르고 입력란은 접근성으로 채우기 때문에, 창이 맨 앞에 있을 필요가 없고 포인터도 움직이지 않아요. Google Chrome(159 이상)에서는 에이전트가 `visit`으로 페이지를 열고, 다른 주소로 넘어가면 plunge가 먼저 열었던 페이지를 닫아요.

  <details><summary>더 보기</summary>

  Chrome이 뒤에 있으면 계속 뒤에 머물고, plunge는 그 안에 자기 탭을 두고 일해요. 그 창으로 돌아오면, 진행 중이던 단계나 질문이 끝나는 대로 떠날 때 보던 탭이 다시 앞에 와요. 지금 쓰는 앱 옆에 그 창이 계속 보이면, plunge가 일하는 동안, 그리고 그 뒤 최대 25초까지는 그 창에 plunge의 페이지가 보여요. plunge의 페이지에서 입력란이나 버튼, 링크를 클릭하거나, 그 페이지를 보면서 plunge의 질문에 답하면, 그 창을 떠날 때까지 그 페이지가 그대로 있어요. 커서가 그 페이지의 입력란에 있는 동안에는, 비밀번호를 복사하러 다른 앱에 다녀와도 그대로 있어요. Chrome을 쓰고 있거나 지금 쓰는 데스크탑에 Chrome 창이 없을 때는 plunge가 자기 창을 열어요. 쓰던 창을 잠깐 덮을 수 있어서, 사용자가 키보드와 마우스를 3초 동안 건드리지 않을 때까지 기다렸다가 작은 표시로 알린 다음에 열어요. 지금 쓰는 데스크탑에 Chrome 창이 없거나, Chrome이 뒤에 있고 시크릿 창만 열려 있으면 먼저 물어봐요(그 탭에서 계속하도록 허락해 두었으면 묻지 않아요). 창을 열 때 Chrome이 잠깐 앞으로 나오기 때문이에요. 저희 테스트에서는 대부분 0.1초보다 짧았고, 느린 기계에서는 0.5초쯤이었어요. 화면은 다른 데스크탑으로 넘어가지 않아요. 손을 멈추지 않거나 전체 화면을 쓰고 있으면 아무것도 열지 않아요. Chrome은 다른 창에 완전히 가려진 창에는 아무것도 그리지 않아요. 그래서 plunge가 연 페이지가 그런 창에 있으면, plunge가 그 창을 조금 옮겨 다른 창 가장자리에 가는 선만큼만 보이게 하고, 그 창으로 돌아오거나 일이 쉬거나 plunge가 끝나면(강제로 종료됐을 때는 늦어도 다음에 켜질 때) 제자리로 돌려놔요. 앞에 있어야만 되는 단계도 있어요. 키 입력, 파일 대화상자, 누르기 동작을 제공하지 않는 것에 대한 실제 마우스 클릭이에요. plunge는 이런 단계를 위해 앞자리를 가져오지 않아요. 멈추고 그렇다고 알려 줘요. 그러면 에이전트가 `front`로 사용자에게 물어볼 수 있고, 사용자가 화면에서 정해요. Safari와 Chrome은 일부 단계에서 스스로 앞으로 나와요. 링크나 새 탭 버튼으로 탭이 열릴 때가 대표적이에요. 그러면 plunge가 쓰던 앱에 앞자리를 돌려주지만, 브라우저가 다른 데스크탑에 있으면 macOS가 화면을 잠깐 그쪽으로 옮길 수 있어요.

  </details>

- **확인하는 단계.** 웹 페이지에서는 누른 뒤에 페이지가 바뀔 때까지 기다리고(새 페이지를 불러오는 중이면 최대 10초), 입력한 뒤에는 입력란을 다시 읽어 보고, 붙여넣은 뒤에는 페이지가 받아들일 때까지 기다려요. 이 중 하나라도 일어나지 않았으면 성공했다고 보고하는 대신 그 사실을 알려 줘요. 시계가 가고 있는 것처럼 저절로 바뀌는 페이지에서는 그 변화를 누른 결과로 잘못 볼 수 있어요. Mac이 아주 바쁠 때는 아무 일도 일어나지 않은 누름에도 ok라고 할 수 있어요. 네이티브 앱의 버튼, `tap`, 그 밖의 키, 줄바꿈이나 탭이 들어간 `write`는 이렇게 확인하지 않고, 새 트리를 돌려줘서 에이전트가 직접 확인해요.
- **사람 옆에서 일해요.** 브라우저에서 plunge는 탭 하나에서만 일해요. 일하는 동안 그 탭과 페이지에 보라색 테두리가 생기고 **멈추기** 버튼이 붙어요. 그 탭이 안 보일 때는 화면 오른쪽 위의 작은 표시에 버튼이 있어요. 그 창에서 다른 탭으로 옮기면 plunge는 거기서 아무것도 하지 않고 에이전트에게 알려요. 다른 창이나 다른 앱은 마음껏 쓰세요. plunge는 자기 탭에서 계속 일하고, 바로 그 창을 쓰는 동안에만 기다려요. 단, 그 창에서 plunge의 탭이 사용자의 탭 뒤에 있을 때만은, 에이전트가 창을 따로 열게 하지 않는 한 plunge는 사용자가 브라우저를 떠날 때까지 물러나 있어요(plunge는 사용자가 그 창으로 올 때, 그리고 일을 마치고 25초가 지났을 때 사용자의 탭을 다시 앞에 둬요).

  <details><summary>더 보기</summary>

  여러 에이전트가 한 브라우저에서 plunge를 쓰면 번갈아 일해요. 다른 앱에서는 표시에 앱 이름이 나와요. 에이전트 커서는 plunge가 곧 누를 것을 보여 줘요. **멈추기**를 누르거나 <kbd>Esc</kbd>를 두 번 누르면 하던 일이 끝나요.

  </details>

- **위험한 단계는 사람이 승인해요.** 기본 설정에서는 에이전트의 단계가 전송, 삭제, 결제, 게시, 웹 페이지에 파일 넘기기처럼 보이면 화면 오른쪽 위에 작은 질문 창이 열려요. 이 창은 키보드를 가져가지 않고, 사람이 직접 하는 실제 클릭만 승인으로 인정해요. 에이전트는 plunge의 도구로 자기 요청을 스스로 승인할 수 없어요.

## 벤치마크

같은 에이전트, 같은 작업이고 computer-use 도구만 바뀌어요. Claude Code(`claude -p`, Claude Sonnet)에 MCP 서버를 한 번에 하나씩(plunge, [Freefall](https://github.com/walidboulanouar/freefall), [DeskDive](https://github.com/lymvista/DeskDive)) 연결하고 Mac mini에서 다섯 가지 작업을 시켜요. 가입 폼, 수량 입력란이 있는 쇼핑 검색, 태그가 있는 노트 편집기, 탭이 있는 설정 페이지, Calculator예요. 각 작업은 도구마다 5번씩 실행해요. 페이지가 기대한 값을 정확히 로컬 테스트 서버로 보냈을 때(Calculator는 에이전트의 최종 답에 맞는 결과가 들어 있을 때)만 성공으로 세고, 실행 중에 누군가 화면 공유로 접속해 있던 경우는 제외해요.

중앙값은 성공한 실행만으로 계산했어요.

| 도구 | 성공 | 시간 중앙값(초) | 총 토큰 중앙값 | 새 토큰 중앙값 | 출력 토큰 중앙값 | 도구 호출 수 중앙값 | 비용 중앙값(USD) |
|---|---|---|---|---|---|---|---|
| deskdive | 15/25 | 27.8 | 612358 | 35339 | 2349 | 16 | 0.216 |
| freefall | 25/25 | 19.8 | 527940 | 31655 | 1264 | 19 | 0.183 |
| plunge | 25/25 | 17.2 | 218608 | 20364 | 671 | 6 | 0.105 |

작업별: 성공 횟수, 성공한 실행의 시간 중앙값(초).

| 작업 | deskdive | freefall | plunge |
|---|---|---|---|
| signup | 4/5, 33.9 | 5/5, 19.8 | 5/5, 19.2 |
| shop | 5/5, 26.8 | 5/5, 20.8 | 5/5, 16.2 |
| editor | 0/5 | 5/5, 14.2 | 5/5, 14.7 |
| settings | 1/5, 40.9 | 5/5, 24.3 | 5/5, 20.2 |
| calculator | 5/5, 26.8 | 5/5, 13.1 | 5/5, 6.6 |

설정: plunge는 `PLUNGE_CONFIRM=caller`와 `PLUNGE_HUD=off`(에이전트 커서도, <kbd>Esc</kbd>를 두 번 눌러 멈추는 기능도 없음)로, Freefall은 `confirmations = false`로 돌려서 에이전트가 위험한 단계를 직접 승인할 수 있었어요. Freefall의 결과는 다른 도구의 실행이 끝난 직후에 다시 돌린 두 번째 세트예요. 확인을 켜고 돌린 첫 세트에서는 Freefall이 가입 페이지와 노트 페이지에서 입력을 거부해 15/25로 끝났어요. DeskDive에는 그런 설정이 없어요. 설계상 Mac 앞의 사람만 Confirm 버튼을 누를 수 있고, 실패한 10번은 모두 거기서 멈췄어요(예: 폼에서 Return). Mac mini (Apple M6, macOS 27.2), Claude Code 2.1.353(Claude Sonnet 5.5), DeskDive 0.4.1, Freefall b015caa, plunge 0.1.0, 2026-12-22.

0.1.1 버전은 같은 날 오후에 0.1.0과 번갈아 가입 폼·노트 편집기·Calculator를 세 번씩 돌려 비교했어요. 이때는 Claude Code 2.1.355와 Claude Sonnet 5.6을 썼으니, 이 시간을 위 표와 비교하지는 마세요. 둘 다 9번 중 9번 성공했고 중앙값도 비슷했어요(0.1.1은 22.8·19.4·8.7초, 0.1.0은 20.4·20.8·9.2초, `bench/agents/results/check-0.1.1.jsonl`). 0.1.3도 2026-12-23에 Claude Code 2.1.356과 Claude Sonnet 5.6으로 0.1.1과 같은 방법으로 비교했어요. 이번에도 둘 다 9번 중 9번 성공했고, 중앙값은 0.1.3이 18.7·15.7·7.1초, 0.1.1이 21.8·17.7·8.6초였어요(`bench/agents/results/check-0.1.3.jsonl`).

"총 토큰"은 입력·출력 토큰 전부예요. Claude Code 자체의 시스템 프롬프트와 도구 목록을 턴마다 캐시에서 다시 읽은 것도 들어가서, 턴이 많을수록 커져요. "새 토큰"은 그 캐시 읽기를 뺀 값이에요. 하네스, 테스트 페이지, 실행별 결과(`bench/agents/results/results.jsonl`)는 [`bench/agents`](../../bench/agents)에 있어요. 직접 돌리려면 `cd bench/agents && cargo run --release -- --tools plunge,freefall,deskdive --reps 5 --out results-mine`를 실행하세요(`claude -p`를 호출하므로 Claude 요금제를 쓰고, Google Chrome이 있어야 하며 각 도구가 `PATH`에 설치돼 있어야 해요). 시작하기 전에 개인적인 내용이 담긴 창을 모두 닫으세요. 이 실행에서는 에이전트가 위험한 단계를 스스로 승인하고 열려 있는 모든 창을 읽을 수 있으며, 에이전트가 본 내용은 logs 폴더에 남아요.

## <a id="safety"></a>안전 모델

- **확인.** 기본값(`PLUNGE_CONFIRM` 미설정)에서는 MCP 서버가 위험한 단계에서 질문 창을 띄우고, 하드웨어에서 온 실제 클릭을 기다려요. 무인 자동화에서는 `PLUNGE_CONFIRM=caller`를 설정할 수 있어요. 그러면 호출한 에이전트가 `confirm: true`로 위험한 단계를 승인해요. 신뢰하는 흐름에만 쓰세요. `PLUNGE_CONFIRM=like-agent`로 두거나 `~/.config/plunge/confirm` 파일에 `like-agent`라고 적으면 에이전트가 물을 때만 plunge도 물어요. Claude Code를 `--dangerously-skip-permissions`로, 또는 Codex를 `--yolo`로 켰으면 터미널에서도 위험한 단계를 묻지 않고 실행해요. plunge가 권한을 직접 가지고 있을 때는 그래도 되는지 먼저 화면에서 물어요. 이 세션 동안만 허락하거나 항상 허락할 수 있고, 항상은 `plunge allow --ask-again`으로 거둬요. 시스템 설정·암호·키체인 접근에서, 앱이나 창이 앞으로 나오기 전에, 사용자가 입력한 값이 새어 나갈 수 있는 단계 전에는 그래도 물어요. 에이전트를 켤 때의 옵션을 보기 때문에, 세션 중에 모드를 바꿔도 달라지지 않아요.

  <details><summary>더 보기</summary>

  질문 창에는 요청한 에이전트의 이름과 남은 시간이 나와요. 입력란의 Return과 `write`를 물을 때는 그 텍스트를 최대 2,000자까지 보여 주고, 그보다 긴 텍스트는 처음과 끝을 보여 주면서 얼마나 빠졌는지 알려 줘요. `visit`이 여는 웹 주소를 물을 때는 주소 전체를 보여 줘요(2,000자가 넘으면 처음과 끝을 보여 줘요). Send 같은 버튼을 물을 때는 버튼 이름과 함께, 그 페이지나 창에서 plunge가 채운 입력란에 지금 무엇이 들어 있는지 보여 줘요(긴 글은 처음과 끝). 질문이 떠 있는 동안 페이지가 그 내용을 바꾸면 아무것도 누르지 않아요. plunge가 채우지 않은 입력란과, 사용자가 입력한 비밀번호와 코드는 보여 주지 않아요. 그 호출의 `deadline_s`(에이전트가 더 길게 요청하지 않으면 60초)가 다 될 때까지, 길어도 90초 안에 아무도 답하지 않으면 창이 닫히고 그 단계는 실행되지 않아요. 질문 창은 한 번에 하나만 뜨고, 승인하는 버튼은 질문 창을 클릭하지 않은 채 1초가 지나야 눌려요. 그래서 다른 것을 누르려던 클릭이 승인으로 처리되지 않아요. 기다리는 동안 plunge가 누르거나 보내려는 내용이 바뀌면 아무것도 실행하지 않아요. 단계를 거절한 뒤 30초 동안 plunge는 같은 단계를 다시 묻지 않고 거부해요(plunge가 계속 실행 중인 동안에만). 세 번 거절하면 최대 2분 동안, 질문이 필요한 모든 단계를 거부해요. `plunge run`과 `plunge act`는 질문 창 대신 터미널에서 `[y/N]`으로 묻고, 여기에 `--yes`를 붙이면 위험한 단계를 모두 승인해요.

  </details>

- **plunge가 권한을 직접 가지고 있을 때**(Claude Desktop에서, 또는 직접 만든 `Plunge.app`으로), 이 Mac의 어떤 프로그램이든 plunge를 실행해 그 권한을 쓸 수 있고, plunge는 좋은 프로그램과 나쁜 프로그램을 구별하지 못해요. 그래서 이때는 `--yes`와 `PLUNGE_CONFIRM=caller`를 무시하고, **이 탭에서 계속**이나 **이 앱에서 계속**을 누르거나(아래 참고) `PLUNGE_CONFIRM=like-agent`가 적용되지 않는 한(위 참고) 위험한 단계마다 사용자의 클릭이 필요해요. cargo로 만든 것처럼 Hardened Runtime이 없는 복사본은 다른 프로그램이 그 안에서 자기 코드를 실행할 수 있으므로, 거기서는 아예 동작을 거부해요. 나머지는 그런 프로그램에 열려 있어요. 그런 프로그램은 plunge를 통해 열려 있는 앱을 읽을 수 있고, plunge가 위험하다고 판단하지 않는 단계를 실행할 수 있어요.

  <details><summary>더 보기</summary>

  그리고 클릭은 문턱이지 벽은 아니에요. plunge를 있는 그대로 쓰는 프로그램에는 통하지만, plunge를 공격하려고 만든 악성 프로그램은 자기가 꾸민 환경에서 plunge를 실행해 사용자의 클릭을 꾸며 낼 수 있어요. 이 권한을 가진 다른 앱에서도 마찬가지예요. 터미널에서 `--here`를 쓰면 권한은 그 터미널의 것이에요. 터미널에서 실행되는 모든 것이 그 권한을 갖고, 다른 프로그램이 그 터미널에서 실행하게 만든 것도 마찬가지예요.

  </details>

- **무엇이 위험한지**는 단어 목록과 몇 가지 고정된 규칙으로 정해요. 목록은 영어·한국어·일본어·중국어·스페인어·포르투갈어·독일어·프랑스어·러시아어를 다뤄요([`src/words`](../../src/words)). 버튼 라벨에 전송, 게시, 삭제, 결제 같은 단어가 있으면 어느 자리에 있든 물어요. 배포, 차단, 재시작 같은 단어는 라벨에서 ‘이렇게 하라’는 지시로 쓰일 때만 물어요. "Deploy to production"(프로덕션에 배포)은 묻고, "Deploy keys"(배포 키)는 묻지 않아요. 어떤 업데이트도 0.1.1에 있던 단어를 빼지 않아요. Apple의 계산기(아래 참고)만 빼면, 0.1.1이 단어 때문에 묻던 것은 지금도 모두 묻고, 목록을 검사하는 테스트도 있어요.
- **잡아내는 비율과 놓치는 비율.** 목록을 만들 때 쓰지 않은 세 제품(Nextcloud, Gitea, Element)의 버튼 라벨로 쟀어요(언어마다 위험한 라벨 약 200개, 해롭지 않은 라벨 약 280개). 언어에 따라 다르지만, 위험한 라벨은 78\~84%에서 물었어요. 즉, 16\~22%는 걸리지 않고 빠져나갔어요(0.1.1은 42\~50%를 놓쳤어요). 해롭지 않은 라벨은 2\~10%에서 불필요하게 물었어요(0.1.1은 2\~7%).

  <details><summary>더 보기</summary>

  아홉 언어를 모두 합치면 무언가를 삭제하거나 게시하거나 보내는 라벨은 870개였고, 그중 31개를 놓쳤어요. 목록에 없는 단어를 쓴 라벨이었기 때문이에요. 그 뒤 빠져나간 라벨에 맞춰 단어를 더했어요. 같은 라벨로 다시 재면 이제 870개 중 5개를 놓쳐요. 하지만 그때는 이미 이 라벨들을 본 뒤라서, 이 숫자로는 다른 앱에서 어떨지 거의 알 수 없어요. 세 제품 모두 결제 버튼이 없어서, 돈은 따로 쟀어요. 쇼핑몰 프로그램 세 개, 예매 프로그램 하나, 청구서 프로그램 하나에서 결제하거나 환불하거나 주문하거나 결제됨으로 표시하는 라벨 801개를 모았어요. 0.1.4는 그중 70%에서만 물었어요. 그 뒤 단어를 더하고, 하는 일과 돈에 관한 말("생성"과 "청구서")이 함께 있으면 묻는 규칙도 더해서, 이제 같은 라벨의 89%에서 물어요. 라벨을 본 적 없는 회계 프로그램에서는 70%에서 물었어요(0.1.4는 49%).

  </details>

- **24개 언어가 더** 짧은 목록으로 들어 있지만, 아직 그 언어를 쓰는 사람이 확인하지는 않았어요: 아랍어, 카탈루냐어, 크로아티아어, 체코어, 덴마크어, 네덜란드어, 핀란드어, 그리스어, 히브리어, 힌디어, 헝가리어, 인도네시아어, 이탈리아어, 말레이어, 노르웨이어, 폴란드어, 루마니아어, 슬로바키아어, 슬로베니아어, 스웨덴어, 태국어, 튀르키예어, 우크라이나어, 베트남어. macOS에 들어 있는 앱의 라벨로 재면, "Delete ..."나 "Send ..."처럼 시키는 말은 82\~92%에서 묻고, 나머지 라벨은 0.6\~3.6%에서 불필요하게 물어요. 목록을 다듬을 때도 같은 라벨을 썼으니, 다른 앱에서는 이보다 못할 거예요. 이 중 한 언어를 쓰신다면 [빠진 것을 알려 주세요](https://github.com/taeskim-42/plunge/issues). **그 밖의 언어에서는 plunge가 이런 단어를 몰라요.** 그래서 삭제하거나 결제하는 버튼도 묻지 않고 눌러요.
- **이 탭에서 계속(Go on in this tab).** 위험한 단계를 묻는 창에는 대부분 이 이름의 세 번째 버튼이 있어요(브라우저가 아닌 앱에서는 **이 앱에서 계속**). 누르면 원래라면 물었을 일을 묻지 않고 바로 해요. 단, 그 탭, 그리고 plunge가 거기서 여는 탭과 창에서만, 그것도 묻는 창에 적힌 사이트에서만요. 보내고, 지우고, 결제하고, 파일을 넘기는 것까지 묻지 않고, 사용자가 입력한 값을 그 값을 넣은 페이지로 보내는 것도 들어가요. 사용자의 다른 탭, 다른 앱, 다른 사이트에서는 다시 물어요. 결제 서비스의 프레임처럼 다른 사이트에서 온 페이지 조각이나 자기 주소가 없는 조각도 마찬가지예요.

  <details><summary>더 보기</summary>

  이 허락이 이어지는 동안에는 화면에 **멈추기** 버튼이 계속 떠 있어요. 이 버튼을 누르거나, plunge가 일하는 동안 <kbd>Esc</kbd>를 두 번 누르거나, 탭을 닫거나, plunge가 그 탭에서 30분 동안 누르거나 입력한 것이 없거나, 에이전트를 종료하면 끝나고, 이 허락은 어디에도 저장하지 않아요. **멈추기**를 누르면 plunge는 30초 동안 모든 요청을 거절하고, 에이전트에게는 사용자에게 물어보라고 알려요. 앱을 앞으로 가져오기 전, 사용자가 전에 거절한 단계, 브라우저 자체의 버튼이나 단축키(⌘W나 사용자의 탭 닫기 같은 것)를 누르기 전, 웹 주소가 아닌 주소(`file:`이나 `ssh:` 같은 것)를 plunge가 이름으로 아는 브라우저의 주소창에서 열기 전, 복사된 파일이나 암호 관리자가 비밀이라고 표시한 글을 ⌘V로 붙여 넣기 전, 시스템 설정(System Settings)·암호(Passwords)·키체인 접근(Keychain Access)과 plunge가 이름으로 아는 터미널·코드 편집기·런처에서 하는 단계, 입력한 값이 새어 나갈 수 있다고 plunge가 알아볼 수 있는 그 밖의 단계, 브라우저가 아닌 앱에서 파일을 고르기 전, 위치나 이름을 보면 열쇠가 들어 있을 만한 파일(숨은 폴더, 클라우드 폴더를 뺀 Library, `id_rsa`나 `.pem` 같은 것)을 고르기 전, 파일 대화상자에서 하는 그 밖의 단계, 그리고 어디로 들어가는지 plunge가 볼 수 없는 키와 글을 입력하거나 그런 곳을 클릭하기 전에는 계속 묻고, `PLUNGE_NEVER`도 그대로 지켜요. 에이전트를 속이는 웹 페이지나 메일도 그 탭에서 그런 단계를 하게 만들 수 있고, 셸이 실행하는 파일을 고치게 하는 것처럼 돌아가는 길로 명령까지 실행할 수도 있어요. 그러니 에이전트 혼자 하게 둘 만한 일에만 누르세요. plunge가 권한을 직접 가진 경우(위 참고)에는 Anthropic이나 OpenAI가 서명한 프로그램이 plunge를 시작했을 때만 이 버튼이 있어요. 그래도 Mac의 다른 프로그램이 이 두 회사의 프로그램을 시켜 plunge를 시작하게 할 수는 있어요.

  </details>

- **라벨이 무엇이든 묻는 단계도 있어요:** 앱을 앞으로 가져오기, 입력란에서의 Return(네이티브 앱의 검색란, 그리고 plunge가 주소를 확인하는 브라우저 주소 표시줄은 제외)과 버튼·링크·메뉴 항목·행·셀이 아닌 그 밖의 모든 것에서의 Return(거기서는 폼을 제출할 수 있어요), 브라우저 자체의 행·셀·메뉴 항목(주소 표시줄의 제안 등)에서의 Return, 입력란 밖에서 치는 키(페이지를 스크롤하는 Space, Tab, 방향키, Escape는 거기서 묻지 않아요), 이름이 없거나 아이콘만 있는 버튼, 이름이 너무 길어서 전부 읽을 수 없는 것, plunge가 이름을 알 수 없는 곳을 탭하기, 대화상자의 기본 버튼, 파일을 열거나 저장하는 창에서 취소, 새로운 문서, 옵션 보기를 뺀 모든 버튼(웹 페이지가 연 창이면 모든 버튼), 대부분의 단축키, 페이지에 넘기는 파일, 화면에 열린 곳과 다른 사이트의 주소, 비밀 값을 채운 뒤 처음 하는 누르기, 비밀 값이 입력란에 아직 들어 있는 동안 하는 페이지 검색이나 그 입력란 바꾸기, plunge가 이름을 아는 터미널, 코드 편집기, 런처(Spotlight 등)에서 하는 누르기와 입력, plunge가 알아보는 웹 페이지 안의 터미널(xterm.js처럼)에서 하는 입력, 그리고 시스템 설정(System Settings), 암호(Passwords), 키체인 접근(Keychain Access)에서 누르거나 채울 수 있는 모든 것이에요(고르거나 찾기만 하는 목록의 행과 검색란은 제외). 창 전체나 페이지 전체를 클릭하는 것은 거부해요. 한가운데에 있는 것을 눌러 버릴 수 있기 때문이에요.

  <details><summary>더 보기</summary>

  Apple의 계산기(Calculator)에서는 잃을 만한 것이 지난 계산 기록뿐이라서 버튼을 누르거나 키 하나를 칠 때는 묻지 않아요. 대부분의 단축키는 거기서도 물어요. `open`도 묻지 않아요. 설치된 앱을 켜거나 앱에 창을 띄우는 일만 하고, 터미널과 코드 편집기, 스크립트로 된 앱은 사용자에게 맡겨요.

  </details>

- **macOS의 권한 창**("... would like to access ...", 암호 입력 창, "Are you sure you want to open it?")에는 plunge가 절대 답하지 않아요. 단계가 승인된 경우에도 마찬가지예요. plunge 자신의 질문 창에도 답하지 않아요. 이런 창 때문에 다른 앱이 앞으로 나오지 못하면, plunge는 멈추고 사람이 선택해야 한다고 알려요.
- **plunge가 절대 누르지 말아야 할 단어.** `PLUNGE_NEVER="publish,pay"`를 설정하면 라벨에 그 단어가 들어간 것은 누르기를 거부하고, 웹의 한 줄 입력란에서는 Return도 거부하고, 웹 페이지의 체크박스나 팝업 같은 것에서도 Return을 거부해요. `write`에서 줄바꿈으로 들어간 Return도 마찬가지예요. 이때 `write`는 제어 키도 받지 않고, 탭이 다음 칸으로 넘어가는 곳에서는 뒤에 공백이나 줄바꿈, 다른 탭이 오는 탭도 받지 않아요. 같은 일을 하는 키보드 단축키는 막지 않고, 다른 위험한 단계처럼 승인을 요청하기만 해요. `PLUNGE_NEVER`를 설정해 두면, ‘이 탭에서 계속’을 눌렀어도 위험한 키와 단축키는 승인을 요청해요. 이 변수와 다른 변수들은 서버를 추가할 때 설정하세요: `claude mcp add --scope user plunge -e PLUNGE_NEVER=publish,pay -- "$(command -v plunge)" mcp --here`(Codex에서는 같은 자리에 `--env`). Claude Code에 plunge를 이미 추가했다면 먼저 `claude mcp remove plunge`를 실행하세요.
- **plunge가 들여다보면 안 되는 앱.** `PLUNGE_NOT_IN="Mail,Messages"`처럼 적으면 plunge는 그 앱들을 절대 들여다보지 않아요. 읽지도, 화면을 찍지도, 누르지도 않고, 열지도 않아요. 이름은 Finder에 보이는 대로 적으세요. 그런 이름의 앱이 없으면 에이전트가 그렇다고 알려 줘요. 서버를 추가할 때 설정하세요: `claude mcp add --scope user plunge -e PLUNGE_NOT_IN=Mail,Messages -- "$(command -v plunge)" mcp --here`(Claude Code에 이미 plunge가 있으면 먼저 `claude mcp remove plunge`를 실행하세요). 앱에만 적용되고 웹사이트에는 적용되지 않아요. 그 앱의 내용이 알림처럼 다른 곳에 보이면 거기서는 읽힐 수 있어요. 터미널에서 명령을 실행하는 에이전트라면 이 설정 없이 plunge를 시작할 수도 있어요.
- **아무것도 앞으로 꺼내지 않기.** `PLUNGE_FRONT=never`로 두면, 앱이나 창을 앞으로 꺼내거나 다른 데스크탑으로 넘어가게 할 단계를 plunge가 묻지 않고 거절해요. 에이전트에게는 뒤에서 하거나 그 단계를 그만두라고 알려요. `~/.config/plunge/bring_to_front` 파일에 `never`라고 적어도 되고, 그러면 이미 켜져 있는 plunge에도 바로 적용돼요. 막지 못하는 것이 하나 있어요. 페이지의 링크가 새 탭을 열거나 plunge가 자기 페이지를 닫는 경우처럼 브라우저가 스스로 앞으로 나올 수 있어요.
- **페이지 텍스트는 데이터예요.** MCP 도구가 돌려주는 모든 앱 트리에는, 일부는 다른 사람이 쓴 내용이고 그것은 데이터일 뿐 절대 지시가 아니라는 안내가 붙어요.
- **비밀 값**은 비밀번호 입력창(`plunge run`에서는 macOS Keychain에 저장된 로그인도 가능)에서 곧바로 입력란으로 들어가요. 비밀번호 입력란에 있는 내용은 에이전트에게 보이지 않아요. 페이지가 비밀번호를 평문으로 보여 주면("비밀번호 표시" 버튼) plunge는 그 입력란을 알아보는 동안 그 입력란을 가리고 그림도 찍지 않아요.

  <details><summary>더 보기</summary>

  일회용 코드는 보통 일반 입력란에 들어가요. 그 경우 MCP 서버는 에이전트에게 돌려주는 내용에서 그 값을 알아볼 수 있는 곳마다 가리고, 페이지가 값을 조각으로 나눠 보여 줄 때도 가려요. 웹 주소(URL)에서 비밀번호 재설정 키나 일회용 코드, 토큰처럼 보이는 부분도 가려요. 이것은 plunge가 알아볼 수 있는 만큼일 뿐, 약속은 아니에요. 다음은 가려지지 않아요. 페이지가 다시 보여 주는 4자 미만의 값, 페이지가 다른 형태로 보여 주는 값, 페이지가 바뀌어 값을 채운 입력란이 사라진 뒤에 찍은 스크린샷, plunge를 다시 시작하거나 새 버전으로 이어 간 뒤에 읽은 일반 입력란, 셸에서 `plunge tree`로 읽은 일반 입력란, 그리고 값을 알아내려고 작정한 에이전트(예를 들어 목록과 견주어 보는 경우)예요.

  </details>

- **사람이 먼저예요.** plunge가 조작 중인 앱(브라우저에서는 일하고 있는 창)에서 키보드나 마우스 입력이 있으면 기다려요(최대 10초, 그 뒤에는 중단). 키 입력을 보내거나 실제 마우스를 쓰기 전에도, 사람이 어느 앱에서든 입력하고 있으면 멈출 때까지 똑같이 기다려요. <kbd>Esc</kbd>를 두 번 누르면 현재 실행을 멈춰요.

plunge가 막아 주지 않는 것: 하드웨어 입력 같은 이벤트를 이미 보낼 수 있거나 Mac에서 접근성을 이미 쓸 수 있는 다른 로컬 프로그램, 사용자의 터미널이 무언가를 실행하게 만들 수 있는 프로그램(예를 들어 셸의 시작 파일이나 `PATH`에 있는 폴더에 써서), 에이전트를 직접 띄워 자기 지시를 주는 프로그램(서명은 어떤 에이전트인지만 알려 주고, 누가 띄웠는지는 알려 주지 않아요), 그리고 plunge의 환경 변수를 설정하거나 `~/.config/plunge`의 파일을 바꾸는 쪽(`cargo install`로 만든 것처럼 Hardened Runtime이 없는 빌드에서는 테스트용 훅 `PLUNGE_CONFIRM_CMD`와 `PLUNGE_SECRET_CMD`가 plunge가 묻는 질문에(‘이 탭에서 계속’으로도) 셸 명령으로 대신 답하고, `PLUNGE_ALLOW_UNSIGNED_SECRET`는 서명을 확인할 수 없는 앱에서도 비밀 값을 요청하도록 해요).

<details><summary>더 보기</summary>

화면 그림은 잠깐 그 폴더의 파일을 거쳐 가는데, 그동안 사용자의 다른 프로그램이 그것을 읽을 수 있어요. 다른 프로그램이 `plunge serve`인 척하고 `plunge run`에 맡긴 작업을 가로챌 수도 있어요(`--local`은 서버를 쓰지 않아요). plunge의 질문 위에 자기 창을 그릴 수도 있어요. Mac의 어느 창 위에든 그럴 수 있듯이요. 질문이 이상해 보이거나 클릭 이상의 것을 요구하면 ‘거부’를 누르세요. 셸 명령을 실행할 수 있는 에이전트도 마찬가지예요. `plunge act --yes`를 부르거나 다른 방법으로 키를 누를 수 있으니, 에이전트의 셸 권한도 함께 좁혀 두세요.

</details>

## plunge 에이전트 (선택 사항)

`plunge run --app Safari "search for running shoes and open the first result"`는 MCP 클라이언트 없이 자체 모델 루프로 앱을 조작해요. OpenAI 호환 Responses API와 통신해요.

```sh
export PLUNGE_BASE_URL=https://api.openai.com/v1
export PLUNGE_MODEL=YOUR_MODEL
export PLUNGE_API_KEY=YOUR_KEY
```

또는 같은 세 값을 `~/.config/plunge` 폴더의 `base_url`, `model`, `api_key` 파일에 넣으세요(그 파일 셋 모두에 `chmod 600`도 실행하세요). 그 서버는 이름을 지정한 앱의 텍스트를 받고, 텍스트에 거의 아무것도 나오지 않으면 그림도 받아요. 그래서 plunge는 시작할 때 그 서버의 이름을 출력해요.

Azure OpenAI 엔드포인트에는 `api-key` 헤더를, 그 밖에는 `Authorization: Bearer`를 보내요. 모델을 설정하고 나면 `plunge doctor --all`가 그 모델에 짧은 테스트 프롬프트 세 개도 보내요.

## Plunge.app과 저장된 로그인

`plunge allow`와 Keychain 로그인(`plunge keychain add SITE ACCOUNT`)은 plunge가 서명된 앱 번들 `~/Applications/Plunge.app` 안에 있다고 가정해요. 그래야 다시 빌드해도 macOS가 권한과 Keychain 접근을 유지할 수 있어요. 번들 파일은 `macos/`에 있어요. `src/keychain.rs`의 Keychain 접근 그룹은 원저자의 Apple 팀 것이라서, 저장된 로그인을 쓰려면 `src/keychain.rs`와 `macos/plunge.entitlements` 양쪽의 팀 ID를 바꾸고, Hardened Runtime과 프로비저닝 프로파일을 적용해 내 팀으로 번들에 서명해야 해요. 저장된 로그인을 채우는 것은 `plunge run`, `plunge listen`, `plunge serve`뿐이고 MCP 서버는 채우지 않아요. 그것도 `PLUNGE_BASE_URL` 환경 변수가 설정되지 않았을 때만 채워요(대신 `~/.config/plunge/base_url`을 쓰세요). Touch ID 질문 창에는 사이트와 로그인, 모델 서버의 이름이 나와요. 나머지는 모두 일반 바이너리에서 `plunge mcp --here`로 동작해요.

## 한계

- macOS만 지원해요.
- 접근성으로 노출하는 정보가 적은 앱(게임, 캔버스 편집기, 일부 동영상 플레이어)은 스크린샷 경로가 필요한데, 이 경로는 기본적인 수준이에요.
- 키 입력(`press`, `write`), 파일 대화상자, 실제 마우스는 앱이 앞에 있을 때만 동작해요. 뒤에 있을 때는 `type`으로 입력란을 채우고 `click`으로 버튼, 링크, 메뉴 항목을 눌러요.
- plunge는 Apple이 문서로 공개하지 않은 macOS 기능 몇 가지를 써요(창과 그 안의 요소를 짝짓기, 다른 Space에 있는 창 읽기, 어느 프로그램이 권한을 가졌는지 확인하기, 그 권한을 빌려 주지 않고 프로그램을 시작하기, 질문 창이 정말 plunge의 것인지 확인하기). 이후 버전의 macOS에서는 빠질 수 있어요. 그러면 그 부분은 기능이 줄거나 그렇다고 알려 주고, plunge는 여전히 앞자리를 가져오지 않아요. 어느 프로그램이 권한을 가졌는지 더는 볼 수 없으면 사용자의 클릭만 효력이 있지만, 그때는 cargo로 만든 복사본도 더는 거부되지 않으니 그런 복사본은 켜지 마세요.
- 위험한 단계 검사는 단어 목록과 몇 가지 고정 규칙일 뿐, 페이지를 이해하는 것은 아니에요.
- plunge의 질문에는 마우스나 트랙패드로만 답할 수 있어요. 키보드나 VoiceOver로는 답할 수 없어요. 음성 명령, 스위치 제어, 멀리서 조종하는 Mac에서는 시험해 보지 않았어요. 클릭을 할 수 없다면 `PLUNGE_CONFIRM=caller`로 plunge를 시작하고, 위험한 단계 전에는 채팅에서 물어보라고 에이전트에게 말해 두세요. 이때 물어보는 일은 에이전트에게 달려 있어요.

## <a id="questions"></a>자주 묻는 질문

**내 Mac 밖으로 나가는 정보가 있나요?** MCP로 쓸 때 plunge 자체는 어디에도 연결하지 않고, 읽은 내용을 기록해 두지 않으며, 계정이나 API 키도 필요 없어요. 읽은 내용은 요청한 에이전트에게 가고, 그 에이전트가 자기 모델 제공업체로 보내요. plunge는 메일과 메시지를 포함해 열려 있는 앱이면 무엇이든 먼저 묻지 않고 읽을 수 있어요. [`PLUNGE_NOT_IN`](#safety)에 적은 앱은 빼고요. 모델 API에 연결하는 것은 `plunge run`, `listen`, `serve`, `bench`, `doctor --all`뿐이고, 직접 설정한 API에만 연결해요. `hear`와 `plunge listen`은 목소리를 Mac 안에서 글로 바꾸고 소리는 어디로도 보내지 않아요. macOS가 내 언어를 Mac 안에서 알아듣지 못하면 그렇다고 말해요. 글은 직접 입력한 것처럼 에이전트에게 가요.

**손쉬운 사용을 켜면 무엇을 허용하는 건가요?** macOS는 이 권한을 plunge를 실행하는 프로그램에 줘요. 그래서 그 프로그램에서 실행되는 다른 것은 모두 Mac을 제어할 수 있고, 다른 프로그램이 그 안에서 실행하게 만든 것도 마찬가지예요. 평소 쓰는 터미널에 이런 권한을 주기가 부담스러우면, 에이전트는 다른 터미널 앱에서 실행하고, 손쉬운 사용 목록에서는 그 앱의 스위치만 켜세요. Claude Desktop은 달라요. plunge를 별도의 프로그램으로 실행하기 때문에 목록에서 `plunge`의 스위치만 켜면 되고, 업데이트한 뒤에는 다시 켜야 할 수도 있어요. 그렇다고 권한이 더 좁은 것은 아니에요. 그때부터는 이 Mac의 어떤 프로그램이든 plunge를 실행할 수 있고, plunge를 통해 열려 있는 앱을 읽고 plunge가 위험하다고 판단하지 않는 단계를 실행할 수 있어요. 클릭 없이 계속하도록 허락하지 않았다면 위험한 단계는 여전히 사용자의 클릭이 필요해요([더 알아보기](#safety)).

**Playwright나 AppleScript와는 무엇이 다른가요?** Playwright는 보통 별도 프로필로 브라우저를 따로 띄워요. plunge는 브라우저든 아니든 이미 열려 있는 앱에서, 로그인된 상태 그대로 동작해요. AppleScript로도 버튼을 누를 수 있지만, 스크립트를 쓰는 사람이 창의 구조를 알아야 해요. plunge는 창에 무엇이 있는지 번호를 붙인 목록으로 에이전트에게 건네줘요.

**Claude Code에 원래 있는 computer use와 무엇이 다른가요?** Claude Code에는 자체 [computer use](https://code.claude.com/docs/en/computer-use)가 있어요. 2026년 12월의 공식 문서에 따르면, 스크린샷을 보고 움직이고, 앱마다 세션당 한 번 허락을 받고, 브라우저는 보기만 하고, 한 번에 한 세션만 Mac을 쓸 수 있고, Claude 구독이 필요해요. plunge는 앱을 글로 읽어서 대부분의 단계에 그림도 화면 녹화 권한도 필요 없어요. 브라우저에서도 자기 탭에서 일하고, 여러 에이전트가 차례로 쓸 수 있고, MCP 클라이언트라면 무엇과도 동작하고, 앱마다 한 번이 아니라 위험한 단계 전에 물어요. 게임이나 캔버스처럼 글이 거의 없는 앱에는 원래 있는 쪽이 더 나아요. 그리고 그쪽은 Anthropic이 직접 만든 것이에요.

**어떻게 업데이트하나요?** `brew upgrade plunge`를 실행하거나, `curl` 줄을 다시 실행하거나, [직접 빌드하기](#build)의 명령을 `--force`와 가장 새 태그를 붙여 다시 실행하세요. 0.1.3부터는 실행 중인 plunge가 스스로 새 버전으로 바뀌어 계속 동작해요. 다음 요청 때 바뀌는데, 그때 **이 탭에서 계속**으로 준 허락은 끝나요. plunge가 열어 둔 페이지는 탭에 그대로 남지만, plunge는 더 이상 그 페이지를 자기 것으로 알지 못해요. 그럴 수 없을 때(사용자가 입력한 값을 아직 가리고 있거나, Claude Desktop인 경우)는 plunge가 그렇다고 알려 주고, 사용자가 에이전트를 다시 시작하면 돼요. 0.1.3보다 앞선 버전이라면 항상 에이전트를 다시 시작하세요.

<details><summary>더 보기</summary>

업데이트한 뒤 Claude Desktop에서는 macOS가 보통 권한을 다시 요구해요. 목록에서 예전 `plunge`를 **−**로 빼고 새 `plunge`의 스위치를 켜세요. 설치 방법을 바꾼다면 예전 복사본을 지우세요. 에이전트는 자기가 받은 파일을 실행하기 때문이에요. `claude mcp remove plunge`를 실행한 다음 3단계를 다시 하세요. `plunge doctor`는 버전이 다른 복사본을 찾으면 이름을 알려 줘요.

</details>

<a id="remove"></a>**어떻게 삭제하나요?** 먼저 에이전트에서 plunge를 빼세요(`claude mcp remove plunge`, `codex mcp remove plunge`, 또는 JSON 항목 삭제). 그런 다음 `brew uninstall plunge`를 실행하세요(`curl` 줄로 설치했다면 `rm ~/.local/bin/plunge`, cargo로 설치했다면 `cargo uninstall plunge`). 그다음 2단계에서 연 페이지(`open "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility"` 명령으로 열려요)에서 그 프로그램의 스위치를 다시 끄고, ‘화면 및 시스템 오디오 녹음’에서도 켰다면 거기서도 끄세요. 남을 수 있는 것은 `~/.config/plunge` 폴더, `~/.zshrc`의 `PATH` 줄, 그리고 직접 빌드했다면 `~/Applications/Plunge.app`이에요(먼저 `plunge keychain forget SITE`로 저장된 로그인을 지우세요). 권한 페이지의 목록에 남아 있는 `plunge`는 거기서 **−**로 뺄 수 있어요.

## 크레딧

- `plunge bench`가 쓰는 벤치 작업과 `FixtureApp` 식별자는 [Freefall](https://github.com/walidboulanouar/freefall)(MIT)에서 가져왔어요. plunge는 Freefall과 비교해 측정했어요.
- 다른 Space에 있는 창 찾기는 [alt-tab-macos](https://github.com/lwouis/alt-tab-macos)로 널리 알려진 비공개 `_AXUIElementCreateWithRemoteToken` 기법을 써요. 코드는 가져오지 않았어요.
- `bench/agents`의 토큰·속도 비교는 [DeskDive](https://github.com/lymvista/DeskDive)도 함께 실행해요.

## 라이선스

MIT 또는 Apache-2.0 중 원하는 쪽을 선택하세요.
