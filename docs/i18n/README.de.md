<p align="center">
  <img src="../../assets/plunge-icon.png" width="128" alt="plunge icon">
</p>

<h1 align="center">plunge</h1>

<p align="center">
  <b>Schnelles Computer Use für macOS, auf Basis des Accessibility-Baums.</b><br>
  Die meisten Schritte brauchen weder Screenshot noch Maus, und plunge tritt zurück, sobald du die Tastatur anfasst.
</p>

<p align="center">
  <a href="../../README.md">English</a> · <a href="README.ko.md">한국어</a> · <a href="README.ja.md">日本語</a> · <a href="README.zh-CN.md">简体中文</a> · <a href="README.es.md">Español</a> · <a href="README.pt-BR.md">Português</a> · Deutsch · <a href="README.fr.md">Français</a> · <a href="README.ru.md">Русский</a>
</p>

---

plunge lässt einen KI-Agenten (Claude Code, Codex, jeden MCP-Client) echte macOS-Apps bedienen: Safari, Chrome, Finder, Calculator, native und Web-Formulare. Es liest jede App so wie ein Screenreader, als kurze Liste nummerierter Elemente mit Namen und Werten, und betätigt sie über die Bedienungshilfen von macOS. Die meisten Schritte kommen ohne Maus und ohne Screenshot aus, sind also schnell und sparsam bei Tokens, und die App kann im Hintergrund bleiben, während du weiterarbeitest.

Es ist eine einzelne Rust-Binary für macOS (getestet unter macOS 26 und 27).

## Warum noch ein Computer-Use-Tool

Die meisten Computer-Use-Tools schauen auf Screenshots und bewegen die Maus. Das funktioniert mit allem, was man sehen kann, aber jeder Schritt kostet ein Bild, eine Schätzung des Modells für Pixelkoordinaten und deine Maus.

plunge setzt am anderen Ende an:

- **Der Baum, nicht Pixel.** `observe` liefert einige KB Text (52 Abfragen im Alltag: Median 1,5 KB, Maximum 12 KB) wie `#27 textfield "Email address" value=""`. Der Agent sagt `type #27 "me@example.com"`, statt Koordinaten zu raten.
- **Standardmäßig im Hintergrund.** Buttons werden mit `AXPress` gedrückt, das Fenster muss also nicht im Vordergrund sein und der Mauszeiger bewegt sich nicht. Es gibt zwei Ausnahmen. Für Tastenanschläge holt plunge die App nach vorn und gibt den Vordergrund danach an die App zurück, die du benutzt hast. Elemente, die sich nicht über die Bedienungshilfen drücken lassen, bekommen einen echten Mausklick, ebenfalls mit der App im Vordergrund; danach springt der Mauszeiger an seine vorherige Position zurück.
- **Geprüfte Schritte.** Auf Webseiten wartet es nach dem Drücken eines Elements, bis sich die Seite ändert; nach dem Tippen liest es das Feld zurück; nach dem Einfügen wartet es, bis die Seite den Inhalt übernommen hat. Wenn etwas davon nicht passiert ist, sagt es das, statt Erfolg zu melden. Buttons nativer Apps, `tap`, andere Tasten und `write` mit Zeilenumbruch oder Tabulator werden nicht so geprüft; der Agent bekommt den neuen Baum und sieht selbst nach.
- **Arbeitet neben einem Menschen.** Ein Agenten-Cursor auf dem Bildschirm zeigt, was plunge gleich drücken wird. Wenn du in der gesteuerten App Tastatur oder Maus benutzt, wartet plunge auf dich; drücke zweimal <kbd>Esc</kbd>, um es zu stoppen.
- **Riskante Schritte brauchen deine Freigabe.** Standardmäßig öffnen Schritte eines Agenten, die nach Senden, Löschen, Bezahlen, Veröffentlichen oder dem Übergeben einer Datei an eine Webseite aussehen, eine Bestätigung auf dem Bildschirm, und nur ein echter Klick oder Tastendruck von dir gibt sie frei. Über die Tools von plunge kann der Agent seine eigene Anfrage nicht freigeben.

## Benchmarks

Derselbe Agent, dieselben Aufgaben, nur das Computer-Use-Tool ändert sich. Claude Code (`claude -p`, Claude Sonnet) bekommt jeweils einen MCP-Server (plunge, [Freefall](https://github.com/walidboulanouar/freefall) oder [DeskDive](https://github.com/lymvista/DeskDive)) und fünf Aufgaben auf einem Mac mini: ein Anmeldeformular, eine Shop-Suche mit Mengenfeld, einen Notiz-Editor mit Tags, eine Einstellungsseite mit Tabs und Calculator. Jede Aufgabe läuft pro Tool fünfmal. Ein Durchlauf zählt nur dann als Erfolg, wenn die Seite genau die erwarteten Werte an den lokalen Testserver geschickt hat (oder, bei Calculator, wenn die abschließende Antwort des Agenten das richtige Ergebnis enthielt); Durchläufe, bei denen jemand per Bildschirmfreigabe verbunden war, bleiben außen vor.

Die Mediane beziehen sich nur auf erfolgreiche Durchläufe.

| tool | success | median time (s) | median total tokens | median fresh tokens | median output tokens | median tool calls | median cost (USD) |
|---|---|---|---|---|---|---|---|
| deskdive | 15/25 | 27.8 | 612358 | 35339 | 2349 | 16 | 0.216 |
| freefall | 25/25 | 19.8 | 527940 | 31655 | 1264 | 19 | 0.183 |
| plunge | 25/25 | 17.2 | 218608 | 20364 | 671 | 6 | 0.105 |

Pro Aufgabe: Anzahl der Erfolge, Medianzeit (s) der erfolgreichen Durchläufe.

| task | deskdive | freefall | plunge |
|---|---|---|---|
| signup | 4/5, 33.9 | 5/5, 19.8 | 5/5, 19.2 |
| shop | 5/5, 26.8 | 5/5, 20.8 | 5/5, 16.2 |
| editor | 0/5 | 5/5, 14.2 | 5/5, 14.7 |
| settings | 1/5, 40.9 | 5/5, 24.3 | 5/5, 20.2 |
| calculator | 5/5, 26.8 | 5/5, 13.1 | 5/5, 6.6 |

Einstellungen: plunge lief mit `PLUNGE_CONFIRM=caller` und `PLUNGE_HUD=off` (kein Agenten-Cursor, kein Stoppen mit zweimal <kbd>Esc</kbd>), Freefall mit `confirmations = false`, sodass der Agent riskante Schritte selbst freigeben konnte. Die Durchläufe von Freefall sind eine zweite Serie, die direkt nach den anderen lief: In einer ersten Serie mit eingeschalteten Bestätigungen weigerte es sich, auf der Anmelde- und der Notizseite zu tippen, und kam auf 15/25. DeskDive hat keine solche Einstellung: Es ist bewusst so gebaut, dass nur ein Mensch am Mac den Confirm-Button drücken kann, und alle 10 fehlgeschlagenen Durchläufe blieben dort stehen (zum Beispiel bei Return in einem Formular). Mac mini (Apple M6, macOS 27.2), Claude Code 2.1.353 mit Claude Sonnet 5.5, DeskDive 0.4.1, Freefall b015caa, plunge 0.1.0, 2026-12-22.

Version 0.1.1 wurde bei Anmeldung, Editor und Calculator mit 0.1.0 verglichen, je drei Durchläufe, abwechselnd am selben Nachmittag, mit Claude Code 2.1.355 und Claude Sonnet 5.6; vergleiche diese Zeiten also nicht mit denen in der Tabelle. Beide schafften 9 von 9 Durchläufen, mit ähnlichen Medianen (22,8, 19,4 und 8,7 s bei 0.1.1; 20,4, 20,8 und 9,2 s bei 0.1.0; `bench/agents/results/check-0.1.1.jsonl`).

"Total tokens" zählt alle Eingabe- und Ausgabe-Tokens, auch den System-Prompt und die Tool-Liste von Claude Code selbst, die bei jedem Turn erneut aus dem Cache gelesen werden; der Wert wächst also mit der Zahl der Turns. "Fresh tokens" lässt diese Cache-Lesevorgänge weg. Das Harness, die Testseiten und die Ergebnisse der einzelnen Durchläufe (`bench/agents/results/results.jsonl`) liegen in [`bench/agents`](../../bench/agents). So führst du den Benchmark selbst aus: `cd bench/agents && cargo run --release -- --tools plunge,freefall,deskdive --reps 5 --out results-mine` (es ruft `claude -p` auf und nutzt daher dein Claude-Abo; außerdem müssen Google Chrome und jedes der Tools im `PATH` installiert sein).

## Installation

```sh
cargo install --locked --git https://github.com/taeskim-42/plunge plunge
```

Zum Bauen werden Rust 1.88 oder neuer und die Xcode-Kommandozeilentools benötigt. Falls deine Shell `plunge` danach nicht findet, nimm `~/.cargo/bin` in deinen `PATH` auf.

Öffne dann Systemeinstellungen → Datenschutz & Sicherheit → **Bedienungshilfen** und aktiviere das Programm, das plunge ausführt: dein Terminal oder die App, die deinen Agenten hostet. `plunge doctor` nennt das Programm, von dem es gestartet wurde; läuft dein Agent in einer anderen App, lass ihn den Befehl selbst ausführen. **Aufnahme von Bildschirm & Systemaudio** ist optional; plunge nimmt das Fenster einer App nur dann als Bild auf, wenn der Agent eins anfordert oder wenn die App bei `plunge run` in ihrem Accessibility-Baum fast nichts anzeigt.

```sh
plunge doctor        # shows which permissions are on, and which app still needs one
plunge tree --app Safari
```

## Aus einem Agenten nutzen (MCP)

Claude Code:

```sh
claude mcp add --scope user plunge -- plunge mcp --here
```

`--here` sorgt dafür, dass plunge die Berechtigungen des Programms nutzt, das es gestartet hat. Die Binary aus `cargo install` arbeitet immer so. Nur eine installierte `Plunge.app` (siehe unten), die ohne `--here` gestartet wird, hat eigene Berechtigungen.

Der Server hat zwei Tools:

| Tool | Funktion |
|---|---|
| `observe` | die Elemente der App, eins pro Zeile mit einem `#index` (`all_text: true` für die ganze Seite, `screenshot: true` für ein Bild) |
| `act` | der Reihe nach ausgeführte Befehlszeilen; liefert, was jede getan hat, und den Baum danach |

`act`-Befehle:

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

`SEL` ist `#N` aus dem letzten observe, ein `"exact label"`, ein `@identifier` oder `new:N` für etwas, das seitdem erschienen ist.

## Sicherheitsmodell

- **Bestätigung.** Standardmäßig (`PLUNGE_CONFIRM` nicht gesetzt) zeigt der MCP-Server bei einem riskanten Schritt einen Dialog und wartet auf einen Hardware-Klick oder Tastendruck. Für unbeaufsichtigte Automatisierung kannst du `PLUNGE_CONFIRM=caller` setzen; dann gibt der aufrufende Agent riskante Schritte mit `confirm: true` frei. Tu das nur bei Abläufen, denen du vertraust. Antwortet niemand rechtzeitig, schließt sich der Dialog und der Schritt wird nicht ausgeführt. Es ist immer nur ein Dialog offen, und Allow funktioniert erst eine Sekunde nach dem Erscheinen; ein Klick, der etwas anderem galt, zählt also nicht als Ja. `plunge run` und `plunge act` fragen stattdessen mit `[y/N]` im Terminal nach, und `--yes` gibt dort jeden riskanten Schritt frei.
- **Was als riskant gilt**, entscheiden Wortlisten (Englisch, Koreanisch, Japanisch, Chinesisch, Spanisch, Portugiesisch, Deutsch, Französisch und Russisch) plus einige feste Regeln (Return in Textfeldern, Tasten außerhalb eines Textfelds, Buttons ohne Namen, der Standard-Button eines Dialogs, die meisten Tastenkürzel, an Seiten übergebene Dateien, eine Adresse auf einer anderen Website als der angezeigten, das nächste Drücken, nachdem ein Geheimnis eingetragen wurde, sowie Drücken oder Tippen in Terminals und Code-Editoren). Ein Button mit ungewöhnlicher Beschriftung kann durchrutschen. Mit `PLUNGE_NEVER="publish,pay"` drückt plunge nichts, dessen Beschriftung diese Wörter enthält, und verweigert Return in einzeiligen Webfeldern; ein Tastenkürzel, das dasselbe bewirkt, wird nicht blockiert, sondern löst nur eine Nachfrage aus wie andere riskante Schritte.
- **Seitentexte sind Daten.** Jeder App-Baum, den die MCP-Tools zurückgeben, kommt mit dem Hinweis, dass Teile davon von anderen Personen geschrieben wurden und Daten sind, niemals Anweisungen.
- **Geheimnisse** gehen aus einer Passwortabfrage (oder, bei `plunge run`, aus einem in der macOS-Keychain gespeicherten Login) direkt ins Feld. Der MCP-Server maskiert sie in dem, was er an den Agenten zurückgibt. Nicht abgedeckt sind Werte mit weniger als 4 Zeichen, die eine Seite wiederholt, ein Screenshot, der erst entsteht, wenn sich die Seite schon geändert hat, und gewöhnliche Felder (keine Passwortfelder), die in einer Shell mit `plunge tree` ausgelesen werden.
- **Der Mensch hat Vorrang.** Tastatur- oder Mauseingaben in der App, die plunge gerade steuert, lassen es warten (bis zu 10 s, dann bricht es ab); zweimal <kbd>Esc</kbd> stoppt den laufenden Durchlauf.

Wovor plunge nicht schützt: ein anderes lokales Programm, das auf deinem Mac bereits hardwareähnliche Events senden oder die Bedienungshilfen nutzen kann, oder jemand, der die Umgebungsvariablen von plunge setzt (in einem einfachen Build beantworten die Test-Hooks `PLUNGE_CONFIRM_CMD` und `PLUNGE_SECRET_CMD` die Dialoge mit einem Shell-Befehl). Das gilt auch für einen Agenten, der Shell-Befehle ausführen darf: Er kann `plunge act --yes` aufrufen oder Tasten auf anderem Weg drücken. Schränke deshalb auch seine Shell-Berechtigungen ein.

## Der plunge-Agent (optional)

`plunge run --app Safari "search for running shoes and open the first result"` steuert eine App mit einer eigenen Modellschleife, ohne MCP-Client. Der plunge-Agent spricht mit einer OpenAI-kompatiblen Responses API:

```sh
export PLUNGE_BASE_URL=https://api.openai.com/v1   # or ~/.config/plunge/base_url
export PLUNGE_MODEL=<model name>                   # or ~/.config/plunge/model
export PLUNGE_API_KEY=...                          # or ~/.config/plunge/api_key (chmod 600)
```

Azure-OpenAI-Endpunkte bekommen den `api-key`-Header, alle anderen `Authorization: Bearer`. Sobald ein Modell eingerichtet ist, schickt `plunge doctor` ihm außerdem drei kurze Test-Prompts.

## Plunge.app und gespeicherte Logins

`plunge allow` und die Keychain-Logins (`plunge keychain add SITE ACCOUNT`) erwarten plunge in einem signierten App-Bundle, `~/Applications/Plunge.app`, damit macOS dessen Berechtigungen und Keychain-Zugriff auch nach einem erneuten Build beibehalten kann. Die Bundle-Dateien liegen in `macos/`; die Keychain-Zugriffsgruppe in `src/keychain.rs` gehört zum Apple-Team des ursprünglichen Autors. Für gespeicherte Logins musst du das Bundle daher mit deinem eigenen Team, der Hardened Runtime und einem Provisioning-Profil signieren und die Team-ID sowohl in `src/keychain.rs` als auch in `macos/plunge.entitlements` ändern. Gespeicherte Logins füllen nur `plunge run`, `plunge listen` und `plunge serve` aus, nicht der MCP-Server, und das nur, solange die Umgebungsvariable `PLUNGE_BASE_URL` nicht gesetzt ist (nutze stattdessen `~/.config/plunge/base_url`). Alles andere funktioniert mit der einfachen Binary über `plunge mcp --here`.

## Einschränkungen

- Nur macOS.
- Apps, die über die Bedienungshilfen wenig preisgeben (Spiele, Canvas-Editoren, manche Videoplayer), sind auf den Weg über Screenshots angewiesen, und der ist recht rudimentär.
- Chrome und Safari ignorieren Tasten, die an ein Fenster im Hintergrund gesendet werden; beim Tippen kommt die App deshalb kurz in den Vordergrund.
- Die Prüfung riskanter Schritte beruht auf einer Wortliste, nicht auf einem Verständnis der Seite.

## Danksagungen

- Die Benchmark-Aufgabe und die `FixtureApp`-Bezeichner, die `plunge bench` verwendet, stammen von [Freefall](https://github.com/walidboulanouar/freefall) (MIT), gegen das plunge gemessen wurde.
- Das Finden von Fenstern auf anderen Spaces nutzt die private Technik `_AXUIElementCreateWithRemoteToken`, die durch [alt-tab-macos](https://github.com/lwouis/alt-tab-macos) bekannt wurde; Code wurde von dort nicht übernommen.
- Der Token- und Geschwindigkeitsvergleich in `bench/agents` führt außerdem [DeskDive](https://github.com/lymvista/DeskDive) aus.

## Lizenz

MIT oder Apache-2.0, nach deiner Wahl.
