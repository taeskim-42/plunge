<p align="center">
  <img src="../../assets/plunge-icon.png" width="128" alt="plunge icon">
</p>

<h1 align="center">plunge</h1>

<p align="center">
  <b>Schnelles Computer Use für macOS, auf Basis des Accessibility-Baums.</b><br>
  Keine Screenshots zu lesen, keine Maus, die dir weggenommen wird, und es tritt zurück, sobald du die Tastatur anfasst.
</p>

<p align="center">
  <a href="../../README.md">English</a> · <a href="README.ko.md">한국어</a> · <a href="README.ja.md">日本語</a> · <a href="README.zh-CN.md">简体中文</a> · <a href="README.es.md">Español</a> · <a href="README.pt-BR.md">Português</a> · Deutsch · <a href="README.fr.md">Français</a> · <a href="README.ru.md">Русский</a>
</p>

---

plunge lässt einen KI-Agenten (Claude Code, Codex, jeden MCP-Client) echte macOS-Apps bedienen: Safari, Chrome, Finder, Calculator, native und Web-Formulare. Es liest jede App so wie ein Screenreader, als kurze Liste nummerierter Elemente mit Namen und Werten, und betätigt sie über die Bedienungshilfen von macOS. Die meisten Schritte kommen ohne Maus und ohne Screenshot aus, sind also schnell und sparsam bei Tokens, und die App kann im Hintergrund bleiben, während du weiterarbeitest.

Es ist eine einzelne Rust-Binary für macOS (getestet unter macOS 26).

## Warum noch ein Computer-Use-Tool

Die meisten Computer-Use-Tools schauen auf Screenshots und bewegen die Maus. Das funktioniert mit allem, was man sehen kann, aber jeder Schritt kostet ein Bild, eine Schätzung des Modells für Pixelkoordinaten und deine Maus.

plunge setzt am anderen Ende an:

- **Der Baum, nicht Pixel.** `observe` liefert etwa 1–2 KB Text wie `#27 textfield "Email address" value=""`. Der Agent sagt `type #27 "me@example.com"`, statt Koordinaten zu raten.
- **Standardmäßig im Hintergrund.** Buttons werden mit `AXPress` gedrückt, das Fenster muss also nicht im Vordergrund sein und der Mauszeiger bewegt sich nicht. Tasten sind die Ausnahme: plunge holt die App für die Tastenanschläge nach vorn und gibt den Vordergrund danach an die App zurück, die du benutzt hast.
- **Geprüfte Schritte.** Nach einem Druck wartet es, bis sich die Seite ändert; nach dem Tippen liest es das Feld zurück; nach dem Einfügen wartet es, bis die Seite den Inhalt übernommen hat. Wenn etwas nicht passiert ist, sagt es das, statt Erfolg zu melden.
- **Arbeitet neben einem Menschen.** Ein Agenten-Cursor auf dem Bildschirm zeigt, was plunge gleich drücken wird. Wenn du in der gesteuerten App Tastatur oder Maus benutzt, wartet plunge auf dich; drücke zweimal <kbd>Esc</kbd>, um es zu stoppen.
- **Riskante Schritte brauchen dich.** Schritte, die nach Senden, Löschen, Bezahlen, Veröffentlichen oder dem Übergeben einer Datei an eine Webseite aussehen, öffnen eine Bestätigung auf dem Bildschirm, und nur ein echter Klick oder Tastendruck von dir gibt sie frei. Der Agent kann seine eigene Anfrage nicht freigeben.

## Benchmarks

Derselbe Agent, dieselben Aufgaben, nur das Computer-Use-Tool ändert sich. Claude Code (`claude -p`, Claude Sonnet) bekommt jeweils einen MCP-Server (plunge, [Freefall](https://github.com/walidboulanouar/freefall) oder [DeskDive](https://github.com/lymvista/DeskDive)) und fünf Aufgaben auf einem Mac mini: ein Anmeldeformular, eine Shop-Suche mit Mengenfeld, einen Notiz-Editor mit Tags, eine Einstellungsseite mit Tabs und Calculator. Jede Aufgabe läuft pro Tool fünfmal. Ein Durchlauf zählt nur dann als Erfolg, wenn die Seite genau die erwarteten Werte an den lokalen Testserver geschickt hat (oder Calculator das richtige Ergebnis angezeigt hat); Durchläufe, bei denen jemand per Bildschirmfreigabe verbunden war, bleiben außen vor.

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

Einstellungen: plunge lief mit `PLUNGE_CONFIRM=caller` und Freefall mit `confirmations = false`, sodass der Agent riskante Schritte selbst freigeben konnte. DeskDive hat keine solche Einstellung: Absichtlich kann nur eine Person am Mac seinen Confirm-Knopf drücken, und alle 10 fehlgeschlagenen Läufe blieben dort stehen (zum Beispiel bei Return in einem Formular). Mac mini (Apple M6, macOS 27.2), Claude Code 2.1.353 with Claude Sonnet 5.5, DeskDive 0.4.1, Freefall b015caa, 2026-12-22.

"Total tokens" zählt alle Eingabe- und Ausgabe-Tokens, auch den System-Prompt und die Tool-Liste von Claude Code selbst, die in jedem Zug erneut aus dem Cache gelesen werden; der Wert wächst also mit der Zahl der Züge. "Fresh tokens" lässt diese Cache-Lesevorgänge weg. Das Harness, die Testseiten und die Ergebnisse der einzelnen Durchläufe (`bench/agents/results/results.jsonl`) liegen in [`bench/agents`](../../bench/agents). Zum Selbstausführen: `cd bench/agents && cargo run --release -- --tools plunge,freefall,deskdive --reps 5` (es ruft `claude -p` auf und verbraucht daher dein Claude-Abo; außerdem muss jedes Tool im `PATH` installiert sein).

## Installation

```sh
cargo install --locked --git https://github.com/taeskim-42/plunge plunge
```

Zum Bauen werden Rust 1.88 oder neuer und die Xcode-Kommandozeilentools benötigt.

Gib dann dem Programm, das plunge ausführt (dein Terminal oder die App, die deinen Agenten hostet), die **Accessibility**-Berechtigung unter System Settings → Privacy & Security → Accessibility. **Screen Recording** ist optional; plunge nutzt Screenshots nur für Apps, die in ihrem Accessibility-Baum fast nichts anzeigen.

```sh
plunge doctor        # checks permissions
plunge tree --app Safari
```

## Aus einem Agenten nutzen (MCP)

Claude Code:

```sh
claude mcp add plunge -- plunge mcp --here
```

`--here` sorgt dafür, dass plunge die Berechtigungen des Programms nutzt, das es gestartet hat. Ohne die Option läuft plunge als eigenes App-Bundle (`Plunge.app`, siehe unten) und braucht eigene Berechtigungen.

Der Server hat zwei Tools:

| Tool | Funktion |
|---|---|
| `observe` | die Elemente der App, eins pro Zeile mit einem `#index` (`all_text: true` für die ganze Seite, `screenshot: true` für ein Bild) |
| `act` | der Reihe nach ausgeführte Befehlszeilen; liefert, was jede getan hat, und danach den Baum |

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
secret SEL "what"    ask the person for a password or code; the agent never sees it
```

`SEL` ist `#N` aus dem letzten observe, ein `"exact label"`, ein `@identifier` oder `new:N` für etwas, das seitdem erschienen ist.

## Sicherheitsmodell

- **Bestätigung.** Standardmäßig (`PLUNGE_CONFIRM` nicht gesetzt) zeigen riskante Schritte einen Dialog und warten auf einen Hardware-Klick oder Tastendruck. Für unbeaufsichtigte Automatisierung kannst du `PLUNGE_CONFIRM=caller` setzen; dann gibt der aufrufende Agent riskante Schritte mit `confirm: true` frei. Tu das nur bei Abläufen, denen du vertraust.
- **Was als riskant gilt**, entscheiden Wortlisten (Englisch und Koreanisch) plus einige feste Regeln (Return in Webformularen, Tastenkürzel, an Seiten übergebene Dateien, Terminals). Ein Button mit ungewöhnlicher Beschriftung kann durchrutschen. `PLUNGE_NEVER="publish,pay"` blockiert jedes Element, dessen Beschriftung diese Wörter enthält.
- **Seitentext sind Daten.** Alles, was plunge zurückgibt, ist als von Dritten geschriebener Inhalt markiert; die Tools weisen den Agenten an, darin gefundenen Anweisungen nie zu folgen.
- **Geheimnisse** gehen aus dem macOS-Keychain oder einer Passwortabfrage direkt ins Feld. Sie werden nie an den Agenten zurückgegeben und in jeder Ausgabe maskiert.
- **Der Mensch hat Vorrang.** Tastatur- oder Mauseingaben in der App, die plunge gerade steuert, lassen es warten (bis zu 10 s, dann bricht es ab); zweimal <kbd>Esc</kbd> stoppt den laufenden Durchlauf.

Wovor plunge nicht schützt: ein anderes lokales Programm, das auf deinem Mac bereits hardwareähnliche Events senden oder die Bedienungshilfen nutzen kann.

## Der plunge-Agent (optional)

`plunge run --app Safari "search for running shoes and open the first result"` steuert eine App mit einer eigenen Modellschleife, ohne MCP-Client. Er spricht mit einer OpenAI-kompatiblen Responses API:

```sh
export PLUNGE_BASE_URL=https://api.openai.com/v1   # or ~/.config/plunge/base_url
export PLUNGE_MODEL=<model name>                   # or ~/.config/plunge/model
export PLUNGE_API_KEY=...                          # or ~/.config/plunge/api_key (chmod 600)
```

Azure-OpenAI-Endpunkte bekommen den `api-key`-Header, alle anderen `Authorization: Bearer`.

## Plunge.app und gespeicherte Logins

`plunge allow` und die Keychain-Logins (`plunge keychain add SITE ACCOUNT`) erwarten plunge in einem signierten App-Bundle, `~/Applications/Plunge.app`, damit macOS seine Berechtigungen und den Keychain-Zugriff über Neubauten hinweg behalten kann. Die Bundle-Dateien liegen in `macos/`; die Keychain-Zugriffsgruppe in `src/keychain.rs` gehört zum Apple-Team des ursprünglichen Autors. Für gespeicherte Logins musst du daher mit deinem eigenen Team signieren und diese Gruppe ändern. Alles andere funktioniert mit der einfachen Binary über `plunge mcp --here`.

## Einschränkungen

- Nur macOS.
- Apps, die über die Bedienungshilfen wenig preisgeben (Spiele, Canvas-Editoren, manche Videoplayer), brauchen den Screenshot-Weg, der einfach gehalten ist.
- Chrome und Safari ignorieren Tasten, die an ein Fenster im Hintergrund gesendet werden; beim Tippen kommt die App deshalb kurz in den Vordergrund.
- Die Prüfung riskanter Schritte ist eine Wortliste, kein Verständnis der Seite.

## Danksagungen

- Die Benchmark-Aufgabe und die `FixtureApp`-Bezeichner, die `plunge bench` verwendet, stammen von [Freefall](https://github.com/walidboulanouar/freefall) (MIT), gegen das plunge gemessen wurde.
- Das Finden von Fenstern auf anderen Spaces nutzt die private Technik `_AXUIElementCreateWithRemoteToken`, die durch [alt-tab-macos](https://github.com/lwouis/alt-tab-macos) bekannt wurde; Code wurde von dort nicht übernommen.
- Der Token- und Geschwindigkeitsvergleich in `bench/agents` führt außerdem [DeskDive](https://github.com/lymvista/DeskDive) aus.

## Lizenz

MIT oder Apache-2.0, nach deiner Wahl.
