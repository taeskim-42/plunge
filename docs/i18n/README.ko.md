<p align="center">
  <img src="../../assets/plunge-icon.png" width="128" alt="plunge icon">
</p>

<h1 align="center">plunge</h1>

<p align="center">
  <b>접근성 트리 기반의 빠른 macOS computer use.</b><br>
  스크린샷을 읽을 필요도, 마우스를 빼앗을 일도 없고, 키보드를 건드리면 물러나요.
</p>

<p align="center">
  <a href="../../README.md">English</a> · 한국어 · <a href="README.ja.md">日本語</a> · <a href="README.zh-CN.md">简体中文</a> · <a href="README.es.md">Español</a> · <a href="README.pt-BR.md">Português</a> · <a href="README.de.md">Deutsch</a> · <a href="README.fr.md">Français</a> · <a href="README.ru.md">Русский</a>
</p>

---

plunge는 AI 에이전트(Claude Code, Codex, 모든 MCP 클라이언트)가 Safari, Chrome, Finder, Calculator, 네이티브 및 웹 폼 같은 실제 macOS 앱을 조작하게 해 줘요. 스크린 리더처럼 각 앱을 읽어서, 이름과 값이 붙은 번호 매긴 요소의 짧은 목록으로 만들고, macOS 접근성으로 그 요소를 눌러요. 대부분의 단계는 마우스를 쓰지 않고 스크린샷도 필요 없어서 빠르고 토큰도 적게 들고, 앱은 백그라운드에 둔 채로 하던 일을 계속할 수 있어요.

macOS용 Rust 바이너리 하나로 되어 있어요(macOS 26에서 테스트).

## 왜 또 하나의 computer-use 도구인가

대부분의 computer-use 도구는 스크린샷을 보고 마우스를 움직여요. 눈에 보이는 것이면 뭐든 되지만, 단계마다 이미지 한 장, 모델이 픽셀 좌표를 짐작하는 일, 그리고 내 마우스가 들어요.

plunge는 반대쪽에서 출발해요.

- **픽셀이 아니라 트리.** `observe`는 `#27 textfield "Email address" value=""` 같은 약 1–2 KB의 텍스트를 돌려줘요. 에이전트는 좌표를 짐작하는 대신 `type #27 "me@example.com"`이라고 말해요.
- **기본은 백그라운드.** 버튼은 `AXPress`로 누르기 때문에 창이 맨 앞에 있을 필요가 없고 포인터도 움직이지 않아요. 키 입력은 예외예요. plunge는 키 입력을 위해 앱을 앞으로 가져온 뒤, 쓰던 앱에 맨 앞자리를 돌려줘요.
- **확인하는 단계.** 누른 뒤에는 페이지가 바뀔 때까지 기다리고, 입력한 뒤에는 필드를 다시 읽어 보고, 붙여넣은 뒤에는 페이지가 받아들일 때까지 기다려요. 뭔가 일어나지 않았으면 성공했다고 보고하는 대신 그렇다고 알려 줘요.
- **사람 옆에서 일해요.** 화면의 에이전트 커서가 plunge가 곧 누를 것을 보여 줘요. plunge가 조작 중인 앱에서 키보드나 마우스를 쓰면 plunge는 기다리고, <kbd>Esc</kbd>를 두 번 누르면 멈춰요.
- **위험한 단계는 사람이 승인해요.** 전송, 삭제, 결제, 게시, 웹 페이지에 파일 넘기기처럼 보이는 단계는 화면에 확인 창을 열고, 사람이 직접 하는 실제 클릭이나 키 입력만 승인으로 인정해요. 에이전트는 자기 요청을 스스로 승인할 수 없어요.

## 벤치마크

같은 에이전트, 같은 작업이고 computer-use 도구만 바뀌어요. Claude Code(`claude -p`, Claude Sonnet)에 MCP 서버를 한 번에 하나씩(plunge, [Freefall](https://github.com/walidboulanouar/freefall), [DeskDive](https://github.com/lymvista/DeskDive)) 연결하고 Mac mini에서 다섯 가지 작업을 시켜요. 가입 폼, 수량 입력란이 있는 쇼핑 검색, 태그가 있는 노트 편집기, 탭이 있는 설정 페이지, Calculator예요. 각 작업은 도구마다 5번씩 실행해요. 페이지가 기대한 값을 정확히 로컬 테스트 서버로 보냈을 때(또는 Calculator가 맞는 결과를 보여 줬을 때)만 성공으로 세고, 실행 중에 누군가 화면 공유로 접속해 있던 경우는 제외해요.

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

설정: plunge는 `PLUNGE_CONFIRM=caller`, Freefall은 `confirmations = false`로 돌려서 에이전트가 위험한 단계를 직접 승인할 수 있었어요. DeskDive에는 그런 설정이 없어요. 설계상 맥 앞의 사람만 Confirm 버튼을 누를 수 있고, 실패한 10번은 모두 거기서 멈췄어요(예: 폼에서 Return). Mac mini (Apple M6, macOS 27.2), Claude Code 2.1.353 with Claude Sonnet 5.5, DeskDive 0.4.1, Freefall b015caa, 2026-12-22.

"Total tokens"는 입력·출력 토큰 전부예요. Claude Code 자체의 시스템 프롬프트와 도구 목록을 턴마다 캐시에서 다시 읽은 것도 들어가서, 턴이 많을수록 커져요. "Fresh tokens"는 그 캐시 읽기를 뺀 값이에요. 하네스, 테스트 페이지, 실행별 결과(`bench/agents/results/results.jsonl`)는 [`bench/agents`](../../bench/agents)에 있어요. 직접 돌리려면 `cd bench/agents && cargo run --release -- --tools plunge,freefall,deskdive --reps 5`를 실행하세요(`claude -p`를 호출하므로 Claude 요금제를 쓰고, 각 도구가 `PATH`에 설치돼 있어야 해요).

## 설치

```sh
cargo install --locked --git https://github.com/taeskim-42/plunge plunge
```

빌드하려면 Rust 1.88 이상과 Xcode 명령줄 도구가 필요해요.

그런 다음 plunge를 실행하는 프로그램(터미널, 또는 에이전트를 호스팅하는 앱)에 System Settings → Privacy & Security → Accessibility에서 **Accessibility** 권한을 주세요. **Screen Recording**은 선택 사항이에요. plunge는 접근성 트리에 거의 아무것도 나타나지 않는 앱에만 스크린샷을 써요.

```sh
plunge doctor        # checks permissions
plunge tree --app Safari
```

## 에이전트에서 쓰기 (MCP)

Claude Code:

```sh
claude mcp add plunge -- plunge mcp --here
```

`--here`를 붙이면 plunge가 자신을 실행한 프로그램의 권한을 써요. 붙이지 않으면 plunge는 자체 앱 번들(`Plunge.app`, 아래 참고)로 실행되고, 자체 권한이 필요해요.

서버에는 도구가 두 개 있어요.

| 도구 | 하는 일 |
|---|---|
| `observe` | 앱의 요소를 한 줄에 하나씩 `#index`와 함께 보여 줘요(`all_text: true`는 페이지 전체, `screenshot: true`는 이미지) |
| `act` | 명령 줄을 순서대로 실행하고, 각 명령이 한 일과 그 뒤의 트리를 돌려줘요 |

`act` 명령:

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

`SEL`은 마지막 observe의 `#N`, `"exact label"`, `@identifier`, 또는 그 뒤에 나타난 것을 가리키는 `new:N`이에요.

## 안전 모델

- **확인.** 기본값(`PLUNGE_CONFIRM` 미설정)에서는 위험한 단계가 대화상자를 띄우고, 하드웨어에서 온 실제 클릭이나 키 입력을 기다려요. 무인 자동화에서는 `PLUNGE_CONFIRM=caller`를 설정할 수 있어요. 그러면 호출한 에이전트가 `confirm: true`로 위험한 단계를 승인해요. 신뢰하는 흐름에만 쓰세요.
- **무엇이 위험한지**는 단어 목록(영어와 한국어)과 몇 가지 고정 규칙(웹 폼에서의 Return, 단축키, 페이지에 넘기는 파일, 터미널)으로 정해요. 라벨이 특이한 버튼은 빠져나갈 수 있어요. `PLUNGE_NEVER="publish,pay"`를 설정하면 라벨에 그 단어가 들어간 요소를 모두 막아요.
- **페이지 텍스트는 데이터예요.** plunge가 돌려주는 모든 내용은 다른 사람이 쓴 콘텐츠로 표시되고, 도구는 에이전트에게 거기서 발견한 지시를 절대 따르지 말라고 알려요.
- **비밀 값**은 macOS Keychain이나 비밀번호 입력창에서 곧바로 필드로 들어가요. 에이전트에게는 돌려주지 않고, 모든 출력에서 가려져요.
- **사람이 먼저예요.** plunge가 조작 중인 앱에서 키보드나 마우스 입력이 있으면 기다리고(최대 10초, 그 뒤에는 중단), <kbd>Esc</kbd>를 두 번 누르면 현재 실행을 멈춰요.

plunge가 막아 주지 않는 것: 이미 하드웨어와 비슷한 이벤트를 보내거나 Mac에서 접근성을 쓸 수 있는 다른 로컬 프로그램.

## plunge 에이전트 (선택 사항)

`plunge run --app Safari "search for running shoes and open the first result"`는 MCP 클라이언트 없이 자체 모델 루프로 앱을 조작해요. OpenAI 호환 Responses API와 통신해요.

```sh
export PLUNGE_BASE_URL=https://api.openai.com/v1   # or ~/.config/plunge/base_url
export PLUNGE_MODEL=<model name>                   # or ~/.config/plunge/model
export PLUNGE_API_KEY=...                          # or ~/.config/plunge/api_key (chmod 600)
```

Azure OpenAI 엔드포인트에는 `api-key` 헤더를, 그 밖에는 `Authorization: Bearer`를 보내요.

## Plunge.app과 저장된 로그인

`plunge allow`와 Keychain 로그인(`plunge keychain add SITE ACCOUNT`)은 plunge가 서명된 앱 번들 `~/Applications/Plunge.app` 안에 있다고 가정해요. 그래야 macOS가 다시 빌드해도 권한과 Keychain 접근을 유지할 수 있어요. 번들 파일은 `macos/`에 있어요. `src/keychain.rs`의 Keychain 접근 그룹은 원저자의 Apple 팀 것이라서, 저장된 로그인을 쓰려면 내 팀으로 서명하고 그 그룹을 바꿔야 해요. 나머지는 모두 일반 바이너리에서 `plunge mcp --here`로 동작해요.

## 한계

- macOS만 지원해요.
- 접근성으로 노출하는 정보가 적은 앱(게임, 캔버스 편집기, 일부 동영상 플레이어)은 스크린샷 경로가 필요한데, 이 경로는 기본적인 수준이에요.
- Chrome과 Safari는 뒤쪽 창으로 보낸 키를 무시해서, 입력할 때는 잠깐 앱을 앞으로 가져와요.
- 위험한 단계 검사는 단어 목록일 뿐, 페이지를 이해하는 것은 아니에요.

## 크레딧

- `plunge bench`가 쓰는 벤치 작업과 `FixtureApp` 식별자는 [Freefall](https://github.com/walidboulanouar/freefall)(MIT)에서 가져왔어요. plunge는 Freefall과 비교해 측정했어요.
- 다른 Space에 있는 창 찾기는 [alt-tab-macos](https://github.com/lwouis/alt-tab-macos)로 널리 알려진 비공개 `_AXUIElementCreateWithRemoteToken` 기법을 써요. 코드는 가져오지 않았어요.
- `bench/agents`의 토큰·속도 비교는 [DeskDive](https://github.com/lymvista/DeskDive)도 함께 실행해요.

## 라이선스

MIT 또는 Apache-2.0 중 원하는 쪽을 선택하세요.
