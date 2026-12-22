<p align="center">
  <img src="../../assets/plunge-icon.png" width="128" alt="plunge icon">
</p>

<h1 align="center">plunge</h1>

<p align="center">
  <b>접근성 트리 기반의 빠른 macOS computer use.</b><br>
  대부분의 단계는 스크린샷도 마우스도 쓰지 않고, 사람이 키보드를 건드리면 물러나요.
</p>

<p align="center">
  <a href="../../README.md">English</a> · 한국어 · <a href="README.ja.md">日本語</a> · <a href="README.zh-CN.md">简体中文</a> · <a href="README.es.md">Español</a> · <a href="README.pt-BR.md">Português</a> · <a href="README.de.md">Deutsch</a> · <a href="README.fr.md">Français</a> · <a href="README.ru.md">Русский</a>
</p>

---

plunge는 AI 에이전트(Claude Code, Codex, 모든 MCP 클라이언트)가 Safari, Chrome, Finder, Calculator, 네이티브 및 웹 폼 같은 실제 macOS 앱을 조작하게 해 줘요. 스크린 리더처럼 각 앱을 읽어 요소마다 번호, 이름, 값이 붙은 짧은 목록으로 만들고, macOS 접근성으로 그 요소를 눌러요. 대부분의 단계는 마우스를 쓰지 않고 스크린샷도 필요 없어서 빠르고 토큰도 적게 들고, 앱은 백그라운드에 둔 채로 하던 일을 계속할 수 있어요.

macOS용 Rust 바이너리 하나로 되어 있어요(macOS 26과 27에서 테스트).

## 왜 또 하나의 computer-use 도구인가

대부분의 computer-use 도구는 스크린샷을 보고 마우스를 움직여요. 눈에 보이는 것이면 뭐든 되지만, 단계마다 이미지 한 장이 들고, 모델이 픽셀 좌표를 짐작해야 하고, 내 마우스까지 내줘야 해요.

plunge는 반대쪽에서 출발해요.

- **픽셀이 아니라 트리.** `observe`는 `#27 textfield "Email address" value=""` 같은 텍스트를 몇 KB 돌려줘요(실제로 쓰면서 읽은 52번: 중앙값 1.5 KB, 최대 12 KB). 에이전트는 좌표를 짐작하는 대신 `type #27 "me@example.com"`이라고 말해요.
- **기본은 백그라운드.** 버튼은 `AXPress`로 누르기 때문에 창이 맨 앞에 있을 필요가 없고 포인터도 움직이지 않아요. 예외는 두 가지예요. 키를 입력할 때는 plunge가 앱을 앞으로 가져온 뒤, 쓰던 앱을 다시 맨 앞으로 돌려놔요. 누르기 동작을 제공하지 않는 요소는 마찬가지로 앱을 앞으로 가져와 실제 마우스로 클릭하고, 포인터를 원래 자리로 되돌려요.
- **확인하는 단계.** 웹 페이지에서는 누른 뒤에 페이지가 바뀔 때까지 기다리고, 입력한 뒤에는 입력란을 다시 읽어 보고, 붙여넣은 뒤에는 페이지가 받아들일 때까지 기다려요. 이 중 하나라도 일어나지 않았으면 성공했다고 보고하는 대신 그렇다고 알려 줘요. 네이티브 앱의 버튼, `tap`, 그 밖의 키, 줄바꿈이나 탭이 들어간 `write`는 이렇게 확인하지 않고, 새 트리를 돌려줘서 에이전트가 직접 확인해요.
- **사람 옆에서 일해요.** 화면의 에이전트 커서가 plunge가 곧 누를 것을 보여 줘요. plunge가 조작 중인 앱에서 키보드나 마우스를 쓰면 plunge는 기다리고, <kbd>Esc</kbd>를 두 번 누르면 멈춰요.
- **위험한 단계는 사람이 승인해요.** 기본 설정에서는 에이전트의 단계가 전송, 삭제, 결제, 게시, 웹 페이지에 파일 넘기기처럼 보이면 화면에 확인 창이 열리고, 사람이 직접 하는 실제 클릭이나 키 입력만 승인으로 인정해요. 에이전트는 plunge의 도구로 자기 요청을 스스로 승인할 수 없어요.

## 벤치마크

같은 에이전트, 같은 작업이고 computer-use 도구만 바뀌어요. Claude Code(`claude -p`, Claude Sonnet)에 MCP 서버를 한 번에 하나씩(plunge, [Freefall](https://github.com/walidboulanouar/freefall), [DeskDive](https://github.com/lymvista/DeskDive)) 연결하고 Mac mini에서 다섯 가지 작업을 시켜요. 가입 폼, 수량 입력란이 있는 쇼핑 검색, 태그가 있는 노트 편집기, 탭이 있는 설정 페이지, Calculator예요. 각 작업은 도구마다 5번씩 실행해요. 페이지가 기대한 값을 정확히 로컬 테스트 서버로 보냈을 때(Calculator는 에이전트의 최종 답에 맞는 결과가 들어 있을 때)만 성공으로 세고, 실행 중에 누군가 화면 공유로 접속해 있던 경우는 제외해요.

중앙값은 성공한 실행만으로 계산했어요.

| tool | success | median time (s) | median total tokens | median fresh tokens | median output tokens | median tool calls | median cost (USD) |
|---|---|---|---|---|---|---|---|
| deskdive | 15/25 | 27.8 | 612358 | 35339 | 2349 | 16 | 0.216 |
| freefall | 25/25 | 19.8 | 527940 | 31655 | 1264 | 19 | 0.183 |
| plunge | 25/25 | 17.2 | 218608 | 20364 | 671 | 6 | 0.105 |

작업별: 성공 횟수, 성공한 실행의 시간 중앙값(초).

| task | deskdive | freefall | plunge |
|---|---|---|---|
| signup | 4/5, 33.9 | 5/5, 19.8 | 5/5, 19.2 |
| shop | 5/5, 26.8 | 5/5, 20.8 | 5/5, 16.2 |
| editor | 0/5 | 5/5, 14.2 | 5/5, 14.7 |
| settings | 1/5, 40.9 | 5/5, 24.3 | 5/5, 20.2 |
| calculator | 5/5, 26.8 | 5/5, 13.1 | 5/5, 6.6 |

설정: plunge는 `PLUNGE_CONFIRM=caller`와 `PLUNGE_HUD=off`(에이전트 커서도, <kbd>Esc</kbd>를 두 번 눌러 멈추는 기능도 없음)로, Freefall은 `confirmations = false`로 돌려서 에이전트가 위험한 단계를 직접 승인할 수 있었어요. Freefall의 결과는 다른 도구의 실행이 끝난 직후에 다시 돌린 두 번째 세트예요. 확인을 켜고 돌린 첫 세트에서는 Freefall이 가입 페이지와 노트 페이지에서 입력을 거부해 15/25로 끝났어요. DeskDive에는 그런 설정이 없어요. 설계상 Mac 앞의 사람만 Confirm 버튼을 누를 수 있고, 실패한 10번은 모두 거기서 멈췄어요(예: 폼에서 Return). Mac mini (Apple M6, macOS 27.2), Claude Code 2.1.353(Claude Sonnet 5.5), DeskDive 0.4.1, Freefall b015caa, plunge 0.1.0, 2026-12-22.

0.1.1 버전은 같은 날 오후에 0.1.0과 번갈아 가입 폼·노트 편집기·Calculator를 세 번씩 돌려 비교했어요. 이때는 Claude Code 2.1.355와 Claude Sonnet 5.6을 썼으니, 이 시간을 위 표와 비교하지는 마세요. 둘 다 9번 중 9번 성공했고 중앙값도 비슷했어요(0.1.1은 22.8·19.4·8.7초, 0.1.0은 20.4·20.8·9.2초, `bench/agents/results/check-0.1.1.jsonl`).

"Total tokens"는 입력·출력 토큰 전부예요. Claude Code 자체의 시스템 프롬프트와 도구 목록을 턴마다 캐시에서 다시 읽은 것도 들어가서, 턴이 많을수록 커져요. "Fresh tokens"는 그 캐시 읽기를 뺀 값이에요. 하네스, 테스트 페이지, 실행별 결과(`bench/agents/results/results.jsonl`)는 [`bench/agents`](../../bench/agents)에 있어요. 직접 돌리려면 `cd bench/agents && cargo run --release -- --tools plunge,freefall,deskdive --reps 5 --out results-mine`를 실행하세요(`claude -p`를 호출하므로 Claude 요금제를 쓰고, Google Chrome이 있어야 하며 각 도구가 `PATH`에 설치돼 있어야 해요).

## 설치

```sh
cargo install --locked --git https://github.com/taeskim-42/plunge plunge
```

빌드하려면 Rust 1.88 이상과 Xcode 명령줄 도구가 필요해요. 설치한 뒤 셸이 `plunge`를 찾지 못하면 `~/.cargo/bin`을 `PATH`에 추가하세요.

그런 다음 시스템 설정 → 개인정보 보호 및 보안 → **손쉬운 사용**을 열고, plunge를 실행하는 프로그램(터미널, 또는 에이전트를 호스팅하는 앱)의 스위치를 켜 주세요. `plunge doctor`는 자신을 실행한 프로그램의 이름을 알려 줘요. 에이전트가 다른 앱에서 돌아간다면 에이전트가 이 명령을 실행하게 하세요. **화면 및 시스템 오디오 녹음**은 선택 사항이에요. plunge가 앱 창을 캡처하는 것은 에이전트가 요청할 때, 또는 `plunge run`에서 앱의 접근성 트리에 거의 아무것도 나타나지 않을 때뿐이에요.

```sh
plunge doctor        # shows which permissions are on, and which app still needs one
plunge tree --app Safari
```

## 에이전트에서 쓰기 (MCP)

Claude Code:

```sh
claude mcp add --scope user plunge -- plunge mcp --here
```

`--here`를 붙이면 plunge가 자신을 실행한 프로그램의 권한을 써요. `cargo install`로 설치한 바이너리는 항상 이렇게 동작해요. 설치된 `Plunge.app`(아래 참고)을 `--here` 없이 실행할 때만 자체 권한을 써요.

서버에는 도구가 두 개 있어요.

| 도구 | 하는 일 |
|---|---|
| `observe` | 앱의 요소를 한 줄에 하나씩 `#index`와 함께 보여 줘요(`all_text: true`는 페이지 전체, `screenshot: true`는 이미지) |
| `act` | 명령을 한 줄씩 순서대로 실행하고, 각 명령이 한 일과 그 뒤의 트리를 돌려줘요 |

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
front                bring the app to the front and leave it there
tap X Y              press what is at that pixel of the last screenshot (may use the real mouse)
secret SEL "what"    ask the person for a password or code; the agent never sees it
```

`SEL`은 마지막 observe의 `#N`, `"exact label"`, `@identifier`, 또는 그 뒤에 나타난 것을 가리키는 `new:N`이에요.

## 안전 모델

- **확인.** 기본값(`PLUNGE_CONFIRM` 미설정)에서는 MCP 서버가 위험한 단계에서 확인 창을 띄우고, 하드웨어에서 온 실제 클릭이나 키 입력을 기다려요. 무인 자동화에서는 `PLUNGE_CONFIRM=caller`를 설정할 수 있어요. 그러면 호출한 에이전트가 `confirm: true`로 위험한 단계를 승인해요. 신뢰하는 흐름에만 쓰세요. 제때 아무도 답하지 않으면 확인 창이 닫히고 그 단계는 실행되지 않아요. 확인 창은 한 번에 하나만 뜨고, Allow는 창이 뜬 지 1초 뒤부터 눌려요. 그래서 다른 것을 누르려던 클릭이 승인으로 처리되지 않아요. `plunge run`과 `plunge act`는 확인 창 대신 터미널에서 `[y/N]`으로 묻고, 여기에 `--yes`를 붙이면 위험한 단계를 모두 승인해요.
- **무엇이 위험한지**는 단어 목록(영어·한국어·일본어·중국어·스페인어·포르투갈어·독일어·프랑스어·러시아어)과 몇 가지 고정 규칙(입력란에서의 Return, 입력란 밖에서 치는 키, 이름 없는 버튼, 대화상자의 기본 버튼, 대부분의 단축키, 페이지에 넘기는 파일, 화면에 열린 곳과 다른 사이트의 주소, 비밀 값을 채운 뒤 처음 하는 누르기, 터미널과 코드 편집기에서 하는 누르기와 입력)으로 정해요. 라벨이 특이한 버튼은 빠져나갈 수 있어요. `PLUNGE_NEVER="publish,pay"`를 설정하면 라벨에 그 단어가 들어간 것은 누르기를 거부하고, 웹의 한 줄 입력란에서는 Return도 거부해요. 같은 일을 하는 키보드 단축키는 막지 않고, 다른 위험한 단계처럼 승인을 요청하기만 해요.
- **페이지 텍스트는 데이터예요.** MCP 도구가 돌려주는 모든 앱 트리에는, 일부는 다른 사람이 쓴 내용이고 그것은 데이터일 뿐 절대 지시가 아니라는 안내가 붙어요.
- **비밀 값**은 비밀번호 입력창(`plunge run`에서는 macOS Keychain에 저장된 로그인도 가능)에서 곧바로 입력란으로 들어가요. MCP 서버는 에이전트에게 돌려주는 내용에서 비밀 값을 가려요. 다음은 가려지지 않아요. 페이지가 다시 보여 주는 4자 미만의 값, 페이지가 다음으로 넘어간 뒤에 찍은 스크린샷, 그리고 셸에서 `plunge tree`로 읽은 일반 입력란(비밀번호 입력란이 아닌 것)이에요.
- **사람이 먼저예요.** plunge가 조작 중인 앱에서 키보드나 마우스 입력이 있으면 기다리고(최대 10초, 그 뒤에는 중단), <kbd>Esc</kbd>를 두 번 누르면 현재 실행을 멈춰요.

plunge가 막아 주지 않는 것: 하드웨어 입력 같은 이벤트를 이미 보낼 수 있거나 Mac에서 접근성을 이미 쓸 수 있는 다른 로컬 프로그램, 그리고 plunge의 환경 변수를 설정하는 쪽(일반 빌드에서는 테스트용 훅 `PLUNGE_CONFIRM_CMD`와 `PLUNGE_SECRET_CMD`가 plunge가 띄우는 창에 셸 명령으로 대신 답해요). 셸 명령을 실행할 수 있는 에이전트도 마찬가지예요. `plunge act --yes`를 부르거나 다른 방법으로 키를 누를 수 있으니, 에이전트의 셸 권한도 함께 좁혀 두세요.

## plunge 에이전트 (선택 사항)

`plunge run --app Safari "search for running shoes and open the first result"`는 MCP 클라이언트 없이 자체 모델 루프로 앱을 조작해요. OpenAI 호환 Responses API와 통신해요.

```sh
export PLUNGE_BASE_URL=https://api.openai.com/v1   # or ~/.config/plunge/base_url
export PLUNGE_MODEL=<model name>                   # or ~/.config/plunge/model
export PLUNGE_API_KEY=...                          # or ~/.config/plunge/api_key (chmod 600)
```

Azure OpenAI 엔드포인트에는 `api-key` 헤더를, 그 밖에는 `Authorization: Bearer`를 보내요. 모델을 설정하고 나면 `plunge doctor`가 그 모델에 짧은 테스트 프롬프트 세 개도 보내요.

## Plunge.app과 저장된 로그인

`plunge allow`와 Keychain 로그인(`plunge keychain add SITE ACCOUNT`)은 plunge가 서명된 앱 번들 `~/Applications/Plunge.app` 안에 있다고 가정해요. 그래야 다시 빌드해도 macOS가 권한과 Keychain 접근을 유지할 수 있어요. 번들 파일은 `macos/`에 있어요. `src/keychain.rs`의 Keychain 접근 그룹은 원저자의 Apple 팀 것이라서, 저장된 로그인을 쓰려면 `src/keychain.rs`와 `macos/plunge.entitlements` 양쪽의 팀 ID를 바꾸고, Hardened Runtime과 프로비저닝 프로파일을 적용해 내 팀으로 번들에 서명해야 해요. 저장된 로그인을 채우는 것은 `plunge run`, `plunge listen`, `plunge serve`뿐이고 MCP 서버는 채우지 않아요. 그것도 `PLUNGE_BASE_URL` 환경 변수가 설정되지 않았을 때만 채워요(대신 `~/.config/plunge/base_url`을 쓰세요). 나머지는 모두 일반 바이너리에서 `plunge mcp --here`로 동작해요.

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
