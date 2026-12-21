<p align="center">
  <img src="../../assets/plunge-icon.png" width="128" alt="plunge icon">
</p>

<h1 align="center">plunge</h1>

<p align="center">
  <b>アクセシビリティツリーを土台にした、macOS 向けの高速な computer use。</b><br>
  スクリーンショットを読まず、マウスを奪わず、キーボードに触れると身を引きます。
</p>

<p align="center">
  <a href="../../README.md">English</a> · <a href="README.ko.md">한국어</a> · 日本語 · <a href="README.zh-CN.md">简体中文</a> · <a href="README.es.md">Español</a> · <a href="README.pt-BR.md">Português</a> · <a href="README.de.md">Deutsch</a> · <a href="README.fr.md">Français</a> · <a href="README.ru.md">Русский</a>
</p>

---

plunge は、AI エージェント(Claude Code、Codex、あらゆる MCP クライアント)が実際の macOS アプリ(Safari、Chrome、Finder、Calculator、ネイティブやウェブのフォーム)を操作できるようにします。スクリーンリーダーと同じように各アプリを読み取り、名前と値の付いた番号付き要素の短いリストとして扱い、macOS のアクセシビリティ経由でそれらを押します。ほとんどのステップはマウスに触れず、スクリーンショットも必要としないので、高速でトークンも少なく済み、アプリをバックグラウンドに置いたまま作業を続けられます。

macOS 向けの単一の Rust バイナリです(macOS 26 でテスト済み)。

## なぜ、もうひとつの computer use ツールなのか

多くの computer use ツールはスクリーンショットを見てマウスを動かします。目に見えるものなら何にでも通用しますが、1 ステップごとに画像 1 枚、モデルによるピクセル座標の推測、そしてあなたのマウスが必要になります。

plunge は逆の側から始めます。

- **ピクセルではなくツリー。** `observe` は `#27 textfield "Email address" value=""` のような約 1–2 KB のテキストを返します。エージェントは座標を推測する代わりに `type #27 "me@example.com"` と指示します。
- **デフォルトはバックグラウンド。** ボタンは `AXPress` で押すので、ウィンドウが最前面にある必要はなく、ポインターも動きません。キーだけは例外で、plunge はキー入力のためにアプリを前面に出し、終わったら使っていたアプリに前面を戻します。
- **確認付きのステップ。** 押したらページが変わるのを待ち、入力したらフィールドを読み戻し、貼り付けたらページが受け取るのを待ちます。何かが起きなかったときは、成功を報告せずにそう伝えます。
- **人の隣で動く。** 画面上のエージェントカーソルが、plunge がこれから押すものを示します。操作中のアプリでキーボードやマウスを使うと plunge は待機し、<kbd>Esc</kbd> を 2 回押すと停止します。
- **危険なステップは人の承認が必要。** 送信、削除、支払い、公開、ウェブページへのファイル受け渡しに見えるステップは、画面上に確認ダイアログを開き、あなた自身による実際のクリックまたはキー入力だけが承認になります。エージェントが自分のリクエストを承認することはできません。

## ベンチマーク

同じエージェント、同じタスクで、変えるのは computer use ツールだけです。Claude Code(`claude -p`、Claude Sonnet)に MCP サーバーを一度に 1 つ(plunge、[Freefall](https://github.com/walidboulanouar/freefall)、[DeskDive](https://github.com/lymvista/DeskDive))だけ渡し、Mac mini で 5 つのタスクを実行します。サインアップフォーム、数量欄のあるショップ検索、タグ付きのメモエディター、タブのある設定ページ、そして Calculator です。各タスクをツールごとに 5 回実行します。ページが期待どおりの値をそのままローカルのテストサーバーに送った場合(または Calculator が正しい結果を表示した場合)にだけ成功と数え、実行中に誰かが画面共有で接続していた回は除外しています。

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

設定: plunge は `PLUNGE_CONFIRM=caller`、Freefall は `confirmations = false` で実行し、危険な操作をエージェント自身が承認できるようにしました。DeskDive にはこの設定がありません。設計上 Confirm ボタンを押せるのは Mac の前にいる人だけで、失敗した 10 回はすべてそこで止まっています（例: フォームでの Return）。Mac mini (Apple M6, macOS 27.2), Claude Code 2.1.353 with Claude Sonnet 5.5, DeskDive 0.4.1, Freefall b015caa, 2026-12-22.

"Total tokens" は入出力トークンの合計で、Claude Code 自身のシステムプロンプトとツール一覧をターンごとにキャッシュから読み直した分も含むため、ターン数が多いほど増えます。"Fresh tokens" はそのキャッシュ読み込みを除いた値です。ハーネス、テストページ、実行ごとの結果(`bench/agents/results/results.jsonl`)は [`bench/agents`](../../bench/agents) にあります。自分で実行するには `cd bench/agents && cargo run --release -- --tools plunge,freefall,deskdive --reps 5` を使います(`claude -p` を呼び出すので Claude のプランを消費し、各ツールが `PATH` 上にインストールされている必要があります)。

## インストール

```sh
cargo install --locked --git https://github.com/taeskim-42/plunge plunge
```

ビルドには Rust 1.88 以降と Xcode コマンドラインツールが必要です。

その後、plunge を実行するプログラム(ターミナル、またはエージェントをホストするアプリ)に、System Settings → Privacy & Security → Accessibility で **Accessibility** 権限を与えます。**Screen Recording** は任意で、plunge がスクリーンショットを使うのは、アクセシビリティツリーにほとんど何も出てこないアプリに対してだけです。

```sh
plunge doctor        # checks permissions
plunge tree --app Safari
```

## エージェントから使う(MCP)

Claude Code:

```sh
claude mcp add plunge -- plunge mcp --here
```

`--here` を付けると、plunge は起動したプログラムの権限を使います。付けない場合、plunge は独自のアプリバンドル(`Plunge.app`、後述)として動作し、専用の権限が必要です。

サーバーには 2 つのツールがあります。

| ツール | 内容 |
|---|---|
| `observe` | アプリの要素を 1 行に 1 つ、`#index` 付きで返します(`all_text: true` でページ全体、`screenshot: true` で画像) |
| `act` | コマンド行を順に実行し、各コマンドの結果と実行後のツリーを返します |

`act` のコマンド:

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

`SEL` は、直前の observe の `#N`、`"exact label"`、`@identifier`、またはその後に現れた要素を指す `new:N` のいずれかです。

## 安全モデル

- **確認。** デフォルト(`PLUNGE_CONFIRM` 未設定)では、危険なステップはダイアログを表示し、ハードウェアからのクリックまたはキー入力を待ちます。無人の自動化では `PLUNGE_CONFIRM=caller` を設定できます。その場合、呼び出し側のエージェントが `confirm: true` で危険なステップを承認します。信頼できるフローにだけ使ってください。
- **何を危険とみなすか** は、単語リスト(英語と韓国語)と、いくつかの固定ルール(ウェブフォームでの Return、ショートカット、ページに渡すファイル、ターミナル)で決まります。ラベルが変わったボタンはすり抜けることがあります。`PLUNGE_NEVER="publish,pay"` を設定すると、ラベルにそれらの単語を含む要素をすべてブロックします。
- **ページのテキストはデータ。** plunge が返すものはすべて、他者が書いた内容として印が付けられ、ツールはエージェントに、そこにある指示には決して従わないよう伝えます。
- **シークレット** は macOS Keychain またはパスワード入力プロンプトから、そのままフィールドに入ります。エージェントには返されず、すべての出力でマスクされます。
- **人が最優先。** plunge が操作中のアプリでキーボードやマウスの入力があると待機し(最長 10 秒、その後は停止)、<kbd>Esc</kbd> を 2 回押すと実行中の処理を止めます。

plunge が防げないもの: すでにハードウェア相当のイベントを送れる、またはあなたの Mac でアクセシビリティを使える、別のローカルプログラム。

## plunge エージェント(任意)

`plunge run --app Safari "search for running shoes and open the first result"` は、MCP クライアントなしで、独自のモデルループによりアプリを操作します。OpenAI 互換の Responses API と通信します。

```sh
export PLUNGE_BASE_URL=https://api.openai.com/v1   # or ~/.config/plunge/base_url
export PLUNGE_MODEL=<model name>                   # or ~/.config/plunge/model
export PLUNGE_API_KEY=...                          # or ~/.config/plunge/api_key (chmod 600)
```

Azure OpenAI のエンドポイントには `api-key` ヘッダーを、それ以外には `Authorization: Bearer` を付けます。

## Plunge.app と保存済みログイン

`plunge allow` と Keychain ログイン(`plunge keychain add SITE ACCOUNT`)は、署名済みのアプリバンドル `~/Applications/Plunge.app` の中で plunge が動くことを前提としています。こうすることで、再ビルドしても macOS が権限と Keychain へのアクセスを保持できます。バンドルのファイルは `macos/` にあります。`src/keychain.rs` 内の Keychain アクセスグループは元の作者の Apple チームのものなので、保存済みログインを使うには自分のチームで署名し、そのグループを変更する必要があります。それ以外はすべて、素のバイナリで `plunge mcp --here` を使えば動作します。

## 制限事項

- macOS のみ。
- アクセシビリティ経由でほとんど情報を出さないアプリ(ゲーム、キャンバス系エディター、一部の動画プレイヤー)にはスクリーンショット経由の方法が必要ですが、これは基本的なものです。
- Chrome と Safari は背面のウィンドウに送られたキーを無視するため、入力時には一時的にアプリを前面に出します。
- 危険なステップの判定は単語リストによるもので、ページを理解しているわけではありません。

## クレジット

- `plunge bench` が使うベンチのタスクと `FixtureApp` の識別子は [Freefall](https://github.com/walidboulanouar/freefall)(MIT)に由来します。plunge は Freefall と比較して計測されました。
- 他の Space にあるウィンドウの検出には、[alt-tab-macos](https://github.com/lwouis/alt-tab-macos) で広まった非公開の `_AXUIElementCreateWithRemoteToken` の手法を使っています。コードは一切取り込んでいません。
- `bench/agents` のトークン・速度比較では [DeskDive](https://github.com/lymvista/DeskDive) も実行しています。

## ライセンス

MIT または Apache-2.0 のいずれかを選べます。
