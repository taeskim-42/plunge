<p align="center">
  <img src="../../assets/plunge-icon.png" width="128" alt="plunge icon">
</p>

<h1 align="center">plunge</h1>

<p align="center">
  <b>Lass Claude Code und andere KI-Agenten die Apps auf deinem Mac benutzen.</b><br>
  Die meisten Schritte brauchen weder Screenshot noch Maus. Deine Apps bleiben meist im Hintergrund, und plunge fragt, bevor es eine nach vorn holt.
</p>

<p align="center">
  <a href="../../README.md">English</a> · <a href="README.ko.md">한국어</a> · <a href="README.ja.md">日本語</a> · <a href="README.zh-CN.md">简体中文</a> · <a href="README.es.md">Español</a> · <a href="README.pt-BR.md">Português</a> · Deutsch · <a href="README.fr.md">Français</a> · <a href="README.ru.md">Русский</a>
</p>

---

Du sagst in einfachen Worten, was du willst, und dein Agent (Claude Code, Codex oder ein anderer) übernimmt das Klicken und Tippen in deinen echten Apps: Safari, Chrome, Finder, Rechner (Calculator), Formulare auf Webseiten. Bis zur ersten Aufgabe dauert es etwa 5 Minuten.

plunge liest eine App so wie ein Screenreader, als kurze Liste nummerierter Buttons und Felder, und betätigt sie über denselben Teil von macOS (die Bedienungshilfen). Das ist schnell, verbraucht wenige Tokens und lässt dich weiterarbeiten.

<p align="center">
  <img src="../../assets/demo.gif" width="700" alt="Ein Kontaktformular in Google Chrome füllt sich Feld für Feld von selbst aus, dabei ist ein kleiner violetter Agenten-Cursor zu sehen. Dann fragt ein Dialog: Allow this in Google Chrome? claude-code möchte, dass plunge auf Send drückt. Zur Wahl stehen Allow und Deny.">
</p>

Hier füllt Claude Code eine Testseite aus. Bevor plunge auf Send drückt, fragt es dich. Manche riskanten Buttons übersieht es (in unseren Tests etwa jeden fünften und, wenn es um Geld geht, bis zu jeden dritten), also bleib am Mac, während es arbeitet ([Details](#safety)). (Eine einzige Aufnahme in Originalgeschwindigkeit, gekürzt.)

## Erste Schritte

Du brauchst einen Mac mit macOS 14 oder neuer und einen Agenten wie Claude Code. plunge ist kostenlos und braucht kein Konto und keinen API-Schlüssel; dein Agent nutzt seinen normalen Tarif. [Entfernen](#remove) dauert eine Minute. Getestet ist es bisher nur auf Macs mit Apple Silicon und macOS 26 und 27, und es hat noch keine kostenpflichtige Apple-Signatur ([mehr](#macs)). Was plunge in deinen Apps liest, geht an deinen Agenten und von dort an dessen Modellanbieter ([mehr](#questions)).

Füge die Befehle unten in ein Terminalfenster ein, in dem Claude Code nicht läuft (<kbd>Cmd</kbd>+<kbd>N</kbd> öffnet ein neues).

### 1. plunge installieren

Mit [Homebrew](https://brew.sh):

```sh
brew install taeskim-42/tap/plunge
```

Kein Homebrew? Diese beiden Zeilen machen dasselbe ohne Homebrew:

```sh
mkdir -p ~/.local/bin && curl -fsSL https://github.com/taeskim-42/plunge/releases/latest/download/plunge-macos-universal.tar.gz | tar -xz -C ~/.local/bin plunge
echo 'export PATH="$HOME/.local/bin:$PATH"' >> ~/.zshrc && source ~/.zshrc
```

Um zu sehen, ob es geklappt hat, führe `plunge --version` aus: Es zeigt `plunge` und eine Zahl. Wenn nicht, siehe [Wenn etwas nicht klappt](#fails).

### 2. plunge erlauben, Apps zu steuern

> **Bevor du das aktivierst:** macOS gibt die Berechtigung deiner ganzen Terminal-App, nicht plunge allein. Solange sie an ist, kann alles, was dort läuft, die Apps auf deinem Mac lesen und steuern, auch Mails und Nachrichten ([mehr](#questions)). Willst du plunge nur ausprobieren? Schalte sie danach auf derselben Seite wieder aus. Für jeden Tag ist eine zweite Terminal-App (zum Beispiel iTerm) nur für deinen Agenten sicherer.

Wenn dein Agent nicht in einem Terminal läuft (Claude Desktop, VS Code), folge stattdessen [Andere Agenten](#others). Alle anderen, in der Terminal-App, in der dein Agent läuft:

```sh
plunge doctor
```

Steht dort `ready:`, mach mit Schritt 3 weiter. Steht dort `not ready:`, führe den angezeigten Befehl aus: Es öffnet sich eine Seite mit Schaltern. Aktiviere dort das genannte Programm. Wenn du Claude Code in der App Terminal benutzt, ist es Terminal: nicht plunge und auch nicht Claude. Wenn es nicht in der Liste steht, klicke auf **+** und wähle es aus (Terminal liegt unter Programme → Dienstprogramme). macOS fragt eventuell nach deinem Passwort.

Führe dann `plunge doctor` noch einmal aus. Immer noch `not ready:`? Beende das Programm (<kbd>Cmd</kbd>+<kbd>Q</kbd>), öffne es wieder und versuch es noch einmal.

### 3. plunge zu deinem Agenten hinzufügen

Claude Code:

```sh
claude mcp add --scope user plunge -- "$(command -v plunge)" mcp --here
```

Damit plunge nicht in Mail und Messages schaut ([wie weit das reicht](#safety)), nimm stattdessen diese Zeile (schon hinzugefügt? Führe zuerst `claude mcp remove plunge` aus):

```sh
claude mcp add --scope user plunge -e PLUNGE_NOT_IN=Mail,Messages -- "$(command -v plunge)" mcp --here
```

Codex:

```sh
codex mcp add plunge -- "$(command -v plunge)" mcp --here
```

Es hat geklappt, wenn in der Antwort `Added` steht (`already exists` bedeutet, dass plunge schon vorher hinzugefügt wurde; war das mit 0.1.0 oder 0.1.1, siehe [unten](#old)). **Wenn dein Agent gerade läuft, beende ihn und starte ihn neu** (Claude Code: `/exit`, dann `claude`). Mehr: [Andere Agenten](#others).

### 4. Eine erste Aufgabe stellen

Schiebe zuerst dein Terminalfenster zur Seite, damit du die Rechner-App (Calculator) siehst, wenn sie sich öffnet. Gib dann bei deinem Agenten ein:

```
Use plunge to work out 127 × 46 in Calculator.
```

Beim ersten Mal fragt dein Agent im Terminal nach, bevor er plunge benutzt, vielleicht mehr als einmal: Wähle **Yes**, wenn in der Frage plunge steht. In der Rechner-App passiert nichts, bis du antwortest. Dann öffnet sich die Rechner-App, ein kleiner violetter Cursor zeigt jede Taste, die gedrückt wird, und die Antwort lautet 5.842. Um plunge jederzeit bei der Arbeit zu stoppen, drücke zweimal <kbd>Esc</kbd>.

Wenn du eine Antwort bekommst, sich die Rechner-App aber nicht geöffnet hat, wurde plunge nicht benutzt: Gib in Claude Code `/mcp` ein, um zu sehen, ob es verbunden ist, und schau unter [Wenn etwas nicht klappt](#fails) nach.

Probiere als Nächstes etwas Eigenes aus, zum Beispiel: `Use plunge to look at my front Safari window and tell me what it is about.`

## Mehr zur Einrichtung

### <a id="fails"></a>Wenn etwas nicht klappt

| Meldung | Was hilft |
|---|---|
| `command not found: plunge` | ein neues Terminalfenster öffnen; wenn das nicht hilft, Schritt 1 noch einmal genauso wie vorher ausführen (eine Fehlermeldung dabei bedeutet, dass der Download fehlgeschlagen ist); nach `cargo install` die Zeile mit `PATH` aus dem Abschnitt "Selbst bauen" ausführen |
| wieder `not ready:`, nachdem du den Schalter eingeschaltet hast | prüfen, ob der Schalter bei dem Programm eingeschaltet ist, das diese Zeile nennt, dann dieses Programm beenden (<kbd>Cmd</kbd>+<kbd>Q</kbd>), wieder öffnen und `plunge doctor` noch einmal ausführen |
| `Missing a command after the server name` | deine Shell findet plunge nicht; hier hilft dasselbe wie in der ersten Zeile dieser Tabelle |
| `Failed to connect` | `claude mcp remove plunge` ausführen, prüfen, ob `plunge --version` funktioniert, dann plunge mit dem Befehl aus Schritt 3 noch einmal hinzufügen |
| `Not checked` in `claude mcp list` | `claude` einmal in dem Ordner starten, in dem du `claude mcp list` ausgeführt hast |
| `plunge may not use Accessibility yet` | den `open`-Befehl aus der Meldung ausführen und das Programm aktivieren, das sie nennt; innerhalb von tmux ist das `tmux`, nicht dein Terminal |
| `nothing readable` | die App hat kein offenes Fenster, oder es gibt darin nichts, was plunge lesen kann; ein Fenster öffnen und es noch einmal versuchen |
| `no running app named` | einen der Namen verwenden, die plunge auflistet |
| `another plunge:` in der Antwort von `plunge doctor` | auf diesem Mac liegt noch eine ältere Kopie, und vielleicht startet dein Agent genau diese: die Kopie entfernen, `claude mcp remove plunge` ausführen und dann Schritt 3 noch einmal machen |
| `this step works only in front` | plunge holt Apps nicht von sich aus nach vorn; hol die App selbst nach vorn, oder klicke auf **Nur jetzt**, wenn dein Agent plunge darum bittet |
| `N processes are named` | es ist mehr als eine Kopie der App geöffnet; deinem Agenten sagen, welche der aufgelisteten Prozessnummern (`pid`) du meinst |

Falls du die Seite mit den Schaltern von Hand suchst: Sie liegt in den Systemeinstellungen unter "Datenschutz & Sicherheit", und ihr Name hängt von der macOS-Version ab. Bis macOS 26 heißt sie **Bedienungshilfen**, in macOS 27.0 bis 27.2 **Gerätesteuerung und Datenzugriff**. Ab 27.3 soll sie auf Englisch **System & App Protection Override** heißen (den deutschen Namen kennen wir nicht); wir haben diese Version selbst noch nicht gesehen. Laut [Dokumentation von Anthropic](https://code.claude.com/docs/en/computer-use) fügt man dort das Programm mit **+** hinzu und wählt dann **Override System Protections**, nicht **Choose Apps**. Nicht gemeint ist der eigene Bereich "Bedienungshilfen" mit VoiceOver und Zoom.

### <a id="others"></a>Andere Agenten

Jeder MCP-Client, der ein Programm starten kann, funktioniert. Bei den meisten kommt dieser Eintrag in eine JSON-Datei. Trage bei `command` den Pfad ein, den `command -v plunge` ausgibt (auf einem Intel-Mac ist das bei Homebrew `/usr/local/bin/plunge`):

```json
{"mcpServers": {"plunge": {"command": "/opt/homebrew/bin/plunge", "args": ["mcp", "--here"]}}}
```

| Client | Was zu tun ist |
|---|---|
| Claude Desktop | den Eintrag in `~/Library/Application Support/Claude/claude_desktop_config.json` einfügen, danach die App beenden und neu öffnen; wenn der Agent plunge zum ersten Mal benutzt, fragt macOS nach der Berechtigung; aktiviere `plunge` selbst ([was das erlaubt](#questions)) und sonst nichts. Nimm dafür die Homebrew- oder die `curl`-Version; eine mit cargo gebaute Kopie weigert sich, so zu arbeiten ([warum](#safety)) |
| VS Code (Copilot) | den Eintrag in `~/.copilot/mcp-config.json` einfügen, ergänzt um `"type": "stdio"` und `"tools": ["*"]` |
| Gemini CLI | `gemini mcp add --scope user plunge "$(command -v plunge)" mcp --here` ausführen |

Wenn dein Agent in einer anderen App läuft, ist diese App das Programm, das du auf der Seite aus Schritt 2 aktivieren musst. Lass den Agenten `plunge doctor` ausführen, um ihren Namen zu sehen.

`--here` bedeutet: die Berechtigung des Programms nutzen, von dem plunge gestartet wurde. Behalte die Option bei, es sei denn, du hast `Plunge.app` gebaut (siehe unten), die eigene Berechtigungen haben kann.

### Bilder vom Bildschirm

**Aufnahme von Bildschirm & Systemaudio**, ebenfalls unter "Datenschutz & Sicherheit", ist optional. plunge nimmt das Fenster einer App nur dann als Bild auf, wenn der Agent eins anfordert oder wenn die App bei `plunge run` in ihrem Accessibility-Baum fast nichts anzeigt.

### <a id="macs"></a>Welche Macs, und warum kein normaler Download

plunge ist für Macs mit Apple-Chip oder Intel-Prozessor ab macOS 14 gebaut. Getestet ist es bisher nur auf Macs mit Apple-Chip unter macOS 26 und 27; wenn du es auf einem Intel-Mac ausprobierst, eröffne bitte ein Issue und berichte, wie es lief.

plunge hat noch keine kostenpflichtige Apple-Signatur (Developer ID), deshalb blockiert macOS eine mit dem Webbrowser heruntergeladene Kopie. Die Befehle in Schritt 1 sind der unterstützte Weg. macOS prüft nicht, was diese Befehle herunterladen. Wenn du die Datei selbst vergleichen willst, steht ihre sha256 in den [Release Notes](https://github.com/taeskim-42/plunge/releases/latest) (Homebrew tut das für dich).

### <a id="build"></a>Selbst bauen

Nur wenn du Rust schon benutzt (1.88 oder neuer, mit den Xcode-Kommandozeilentools); es dauert ein paar Minuten:

```sh
cargo install --locked --git https://github.com/taeskim-42/plunge --tag v0.1.5 plunge
```

Benutze immer den ganzen Befehl: `cargo install plunge` allein würde auf crates.io nach einem Paket dieses Namens suchen, und dort gibt es plunge nicht. Falls deine Shell `plunge` danach nicht findet, führe `echo 'export PATH="$HOME/.cargo/bin:$PATH"' >> ~/.zshrc` aus und öffne ein neues Terminalfenster.

### <a id="old"></a>Hast du schon 0.1.0 oder 0.1.1?

**Bitte aktualisiere plunge.** Diese Versionen konnten riskante Schritte ausführen, ohne dich zu fragen: einen Button in einem Berechtigungsfenster von macOS oder mitten in einem Fenster drücken oder in manchen Meldungsfenstern Return drücken ([Details](https://github.com/taeskim-42/plunge/releases/tag/v0.1.3)). Sie ließen sich nur mit cargo installieren. Entferne also die alte Kopie mit `cargo uninstall plunge`, installiere plunge wie in Schritt 1, prüfe, ob `plunge --version` 0.1.5 anzeigt (ist die Nummer niedriger, ist die alte Kopie noch da), führe `claude mcp remove plunge` aus (oder das Entsprechende für deinen Agenten) und mache Schritt 3 noch einmal. Oder bleib bei cargo (nicht für Claude Desktop): Führe den Befehl unter [Selbst bauen](#build) mit zusätzlichem `--force` aus und starte danach deinen Agenten neu. Wenn du `plunge` selbst oder eine eigene `Plunge.app` auf der Seite aus Schritt 2 aktiviert hattest, nimm diesen Eintrag mit **−** aus der Liste und lösche die alte `Plunge.app`: Solange sie vorhanden ist, kann jedes Programm sie weiterhin benutzen. Hast du diese `Plunge.app` mit deinem eigenen Apple-Team signiert, kann macOS eine Kopie der alten nicht von der neuen unterscheiden. Gib dem neuen Bundle deshalb einen anderen `CFBundleIdentifier`, bevor du es aktivierst.

## Was der Agent sieht und schickt

plunge ist ein einziges Programm, geschrieben in Rust. Das bekommt ein Agent von plunge, und das schickt er zurück:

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

`open` startet Calculator, falls die App geschlossen ist. Einen Button zu drücken dauert danach etwa 10 ms; Calculator bleibt dabei im Hintergrund und die Maus dort, wo du sie gelassen hast. Die Namen von Buttons und Feldern entsprechen dem, was die App anzeigt, und lauten auf einem Mac mit anderer Systemsprache deshalb anders; die `@identifiers` bleiben gleich.

Der Server hat drei Tools:

| Tool | Funktion |
|---|---|
| `observe` | die Elemente der App, eins pro Zeile mit einem `#index` (`all_text: true` für die ganze Seite, `screenshot: true` für ein Bild) |
| `act` | der Reihe nach ausgeführte Befehlszeilen; liefert, was jede getan hat, und was sich im Baum geändert hat, oder den ganzen Baum, wenn sich viel geändert hat (`PLUNGE_TREE=whole`: jedes Mal der ganze Baum) |
| `hear` | wartet, bis du die rechte Wahltaste (option) hältst, sprichst und loslässt, und gibt deine Worte zurück. Um in Claude Code per Stimme zu arbeiten, gib `/mcp__plunge__talk` ein. Braucht macOS 26 oder neuer. Solange die Leiste unten am Bildschirm deinen Auftrag zeigt, hältst du den Agenten mit einmal esc beim nächsten Schritt an, und die App im Vordergrund bekommt dieses esc nicht; in einem Passwortfeld zeigt die Leiste zusätzlich einen Stopp-Knopf. Ein Befehl, den er gerade anderswo ausführt, läuft noch zu Ende. Wo plunge die Berechtigung selbst hat (in Claude Desktop oder mit `Plunge.app`), können es nur Agenten nutzen, die von Anthropic oder OpenAI signiert sind. |

`act`-Befehle:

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

`SEL` ist `#N` aus der letzten Antwort, die es nennt, ein `"exact label"`, ein `@identifier` oder `new:N` für etwas, das seitdem erschienen ist.

## Warum noch ein Computer-Use-Tool

Die meisten Computer-Use-Tools schauen auf Screenshots und bewegen die Maus. Das funktioniert mit allem, was man sehen kann, aber jeder Schritt kostet ein Bild, eine Schätzung des Modells für Pixelkoordinaten und deine Maus.

plunge setzt am anderen Ende an:

- **Der Baum, nicht Pixel.** `observe` liefert einige KB Text (52 Abfragen im Alltag: Median 1,5 KB, Maximum 12 KB; sehr lange Webseiten, die nicht darunter waren, kommen auf 16 bis 24 KB) wie `#27 textfield "Email address" value=""`. Der Agent sagt `type #27 "me@example.com"`, statt Koordinaten zu raten.
- **Im Hintergrund.** Buttons werden mit `AXPress` gedrückt und Felder über die Bedienungshilfen gefüllt, das Fenster muss also nicht im Vordergrund sein und der Mauszeiger bewegt sich nicht. In Google Chrome (ab 159) öffnet der Agent Seiten mit `visit`; geht er zu einer anderen Adresse, schließt plunge die Seite davor.

  <details><summary>Mehr</summary>

  Solange Chrome im Hintergrund ist, bleibt es dort, und plunge arbeitet in einem eigenen Tab; wenn du zu diesem Fenster zurückkehrst, liegt der Tab, den du verlassen hast, wieder vorn, sobald der laufende Schritt oder die offene Frage erledigt ist. Bleibt dieses Fenster neben der App sichtbar, die du gerade benutzt, siehst du darin die Seite von plunge, während es arbeitet und bis zu 25 Sekunden danach. Wenn du auf der Seite von plunge ein Feld, einen Button oder einen Link anklickst oder seine Frage beantwortest, während du die Seite ansiehst, bleibt sie dort, bis du dieses Fenster verlässt. Solange dein Cursor in einem Textfeld der Seite steht, bleibt sie auch dann, wenn du zu einer anderen App gehst, zum Beispiel um ein Passwort zu kopieren. Solange du Chrome benutzt oder wenn es auf dem Schreibtisch, den du benutzt, kein Fenster hat, öffnet plunge ein eigenes Fenster: Es wartet, bis du Tastatur und Maus drei Sekunden lang nicht berührt hast, kündigt das Fenster mit einem kleinen Zeichen an, und dann kann es kurz über deinem liegen. Hat Chrome auf deinem Schreibtisch kein Fenster oder sind im Hintergrund nur Inkognitofenster offen, fragt plunge vorher (außer du hast es in diesem Tab weitermachen lassen), denn dann kommt Chrome kurz nach vorn: in unseren Tests meist weniger als 0,1 Sekunden, auf einem langsamen Rechner eine halbe Sekunde. Dein Bildschirm bleibt auf deinem Schreibtisch. Wenn du keine Pause machst oder im Vollbildmodus bist, öffnet es nichts. Chrome zeichnet nichts in einem Fenster, das andere ganz verdecken. Liegt eine Seite, die plunge geöffnet hat, in einem solchen Fenster, verschiebt plunge es deshalb ein wenig, bis eine dünne Linie davon am Rand der anderen zu sehen ist, und stellt es zurück, wenn du zu ihm kommst, wenn die Arbeit ruht und wenn plunge endet (wird es abgeschossen, spätestens beim nächsten Start). Manche Schritte funktionieren nur im Vordergrund: Tastenanschläge, Dateidialoge und ein echter Mausklick auf ein Element, das keine Aktion zum Drücken anbietet. plunge nimmt dafür nicht den Vordergrund. Es hält an und sagt das; der Agent kann dich dann mit `front` fragen, und du entscheidest auf dem Bildschirm. Safari und Chrome kommen bei manchen Schritten von selbst nach vorn, vor allem wenn ein Link oder der Button für einen neuen Tab einen öffnet; plunge gibt den Vordergrund an die App zurück, die du benutzt hast, aber wenn der Browser auf einem anderen Schreibtisch liegt, kann macOS deinen Bildschirm kurz dorthin bewegen.

  </details>

- **Geprüfte Schritte.** Auf Webseiten wartet es nach dem Drücken eines Elements, bis sich die Seite ändert (bis zu 10 s, solange eine neue Seite lädt); nach dem Tippen liest es das Feld zurück; nach dem Einfügen wartet es, bis die Seite den Inhalt übernommen hat. Wenn etwas davon nicht passiert ist, sagt es das, statt Erfolg zu melden. Auf einer Seite, die sich von selbst ändert, etwa mit einer laufenden Uhr, kann es diese Änderung für die Wirkung halten. Auf einem stark ausgelasteten Mac kann es auch nach einem Drücken ohne Wirkung ok melden. Buttons nativer Apps, `tap`, andere Tasten und `write` mit Zeilenumbruch oder Tabulator werden nicht so geprüft; der Agent bekommt den neuen Baum und sieht selbst nach.
- **Arbeitet neben einem Menschen.** In einem Browser arbeitet plunge nur in einem Tab. Während der Arbeit haben dieser Tab und seine Seite einen violetten Rahmen mit einem Button **Stopp**; wenn du den Tab nicht siehst, ist der Button auf einem kleinen Zeichen oben rechts auf dem Bildschirm. Wechselst du in diesem Fenster zu einem anderen Tab, tut plunge dort nichts und sagt es deinem Agenten. Benutze ein anderes Fenster oder eine andere App, so viel du willst: plunge macht in seinem Tab weiter und wartet nur, solange du genau dieses Fenster benutzt.

  <details><summary>Mehr</summary>

  Nur wenn sein Tab dort hinter deinem liegt (es holt deinen wieder nach vorn, wenn du zu diesem Fenster kommst, und 25 Sekunden nach dem Ende seiner Arbeit), hält es sich zurück, bis du den Browser verlässt, es sei denn, dein Agent lässt es ein eigenes Fenster öffnen. Wenn mehrere Agenten plunge in einem Browser benutzen, wechseln sie sich ab. In anderen Apps nennt das Zeichen die App. Ein Agenten-Cursor zeigt, was plunge gleich drücken wird. **Stopp** oder zweimal <kbd>Esc</kbd> beendet, was es gerade tut.

  </details>

- **Riskante Schritte brauchen deine Freigabe.** Standardmäßig öffnen Schritte eines Agenten, die nach Senden, Löschen, Bezahlen, Veröffentlichen oder dem Übergeben einer Datei an eine Webseite aussehen, oben rechts auf dem Bildschirm eine kleine Frage. Sie nimmt dir die Tastatur nicht weg, und nur ein echter Klick von dir gibt den Schritt frei. Über die Tools von plunge kann der Agent seine eigene Anfrage nicht freigeben.

## Benchmarks

Derselbe Agent, dieselben Aufgaben, nur das Computer-Use-Tool ändert sich. Claude Code (`claude -p`, Claude Sonnet) bekommt jeweils einen MCP-Server (plunge, [Freefall](https://github.com/walidboulanouar/freefall) oder [DeskDive](https://github.com/lymvista/DeskDive)) und fünf Aufgaben auf einem Mac mini: ein Anmeldeformular, eine Shop-Suche mit Mengenfeld, einen Notiz-Editor mit Tags, eine Einstellungsseite mit Tabs und Calculator. Jede Aufgabe läuft pro Tool fünfmal. Ein Durchlauf zählt nur dann als Erfolg, wenn die Seite genau die erwarteten Werte an den lokalen Testserver geschickt hat (oder, bei Calculator, wenn die abschließende Antwort des Agenten das richtige Ergebnis enthielt); Durchläufe, bei denen jemand per Bildschirmfreigabe verbunden war, bleiben außen vor.

Die Mediane beziehen sich nur auf erfolgreiche Durchläufe.

| Tool | Erfolge | Medianzeit (s) | Tokens gesamt (Median) | Tokens ohne Cache (Median) | Ausgabe-Tokens (Median) | Tool-Aufrufe (Median) | Kosten in USD (Median) |
|---|---|---|---|---|---|---|---|
| deskdive | 15/25 | 27.8 | 612358 | 35339 | 2349 | 16 | 0.216 |
| freefall | 25/25 | 19.8 | 527940 | 31655 | 1264 | 19 | 0.183 |
| plunge | 25/25 | 17.2 | 218608 | 20364 | 671 | 6 | 0.105 |

Pro Aufgabe: Anzahl der Erfolge, Medianzeit (s) der erfolgreichen Durchläufe.

| Aufgabe | deskdive | freefall | plunge |
|---|---|---|---|
| signup | 4/5, 33.9 | 5/5, 19.8 | 5/5, 19.2 |
| shop | 5/5, 26.8 | 5/5, 20.8 | 5/5, 16.2 |
| editor | 0/5 | 5/5, 14.2 | 5/5, 14.7 |
| settings | 1/5, 40.9 | 5/5, 24.3 | 5/5, 20.2 |
| calculator | 5/5, 26.8 | 5/5, 13.1 | 5/5, 6.6 |

Einstellungen: plunge lief mit `PLUNGE_CONFIRM=caller` und `PLUNGE_HUD=off` (kein Agenten-Cursor, kein Stoppen mit zweimal <kbd>Esc</kbd>), Freefall mit `confirmations = false`, sodass der Agent riskante Schritte selbst freigeben konnte. Die Durchläufe von Freefall sind eine zweite Serie, die direkt nach den anderen lief: In einer ersten Serie mit eingeschalteten Bestätigungen weigerte es sich, auf der Anmelde- und der Notizseite zu tippen, und kam auf 15/25. DeskDive hat keine solche Einstellung: Es ist bewusst so gebaut, dass nur ein Mensch am Mac den Confirm-Button drücken kann, und alle 10 fehlgeschlagenen Durchläufe blieben dort stehen (zum Beispiel bei Return in einem Formular). Mac mini (Apple M6, macOS 27.2), Claude Code 2.1.353 mit Claude Sonnet 5.5, DeskDive 0.4.1, Freefall b015caa, plunge 0.1.0, 2026-12-22.

Version 0.1.1 wurde bei Anmeldung, Editor und Calculator mit 0.1.0 verglichen, je drei Durchläufe, abwechselnd am selben Nachmittag, mit Claude Code 2.1.355 und Claude Sonnet 5.6; vergleiche diese Zeiten also nicht mit denen in der Tabelle. Beide schafften 9 von 9 Durchläufen, mit ähnlichen Medianen (22,8, 19,4 und 8,7 s bei 0.1.1; 20,4, 20,8 und 9,2 s bei 0.1.0; `bench/agents/results/check-0.1.1.jsonl`). Version 0.1.3 wurde am 2026-12-23 auf dieselbe Weise mit 0.1.1 verglichen, mit Claude Code 2.1.356 und Claude Sonnet 5.6: wieder 9 von 9 bei beiden, mit Medianen von 18,7, 15,7 und 7,1 s bei 0.1.3 und 21,8, 17,7 und 8,6 s bei 0.1.1 (`bench/agents/results/check-0.1.3.jsonl`).

"Tokens gesamt" zählt alle Eingabe- und Ausgabe-Tokens, auch den System-Prompt und die Tool-Liste von Claude Code selbst, die bei jedem Turn erneut aus dem Cache gelesen werden; der Wert wächst also mit der Zahl der Turns. "Tokens ohne Cache" lässt diese Cache-Lesevorgänge weg. Das Harness, die Testseiten und die Ergebnisse der einzelnen Durchläufe (`bench/agents/results/results.jsonl`) liegen in [`bench/agents`](../../bench/agents). So führst du den Benchmark selbst aus: `cd bench/agents && cargo run --release -- --tools plunge,freefall,deskdive --reps 5 --out results-mine` (es ruft `claude -p` auf und nutzt daher dein Claude-Abo; außerdem müssen Google Chrome und jedes der Tools im `PATH` installiert sein). Schließe vor dem Start alle Fenster mit privatem Inhalt: In diesen Durchläufen gibt der Agent riskante Schritte selbst frei und kann jedes offene Fenster lesen; was er gesehen hat, bleibt im Ordner mit den Logs.

## <a id="safety"></a>Sicherheitsmodell

- **Bestätigung.** Standardmäßig (`PLUNGE_CONFIRM` nicht gesetzt) zeigt der MCP-Server bei einem riskanten Schritt eine Frage und wartet auf einen Hardware-Klick. Für unbeaufsichtigte Automatisierung kannst du `PLUNGE_CONFIRM=caller` setzen; dann gibt der aufrufende Agent riskante Schritte mit `confirm: true` frei. Mit `PLUNGE_CONFIRM=like-agent` oder mit `like-agent` in der Datei `~/.config/plunge/confirm` fragt plunge nur, solange dein Agent fragt: Wurde Claude Code mit `--dangerously-skip-permissions` oder Codex mit `--yolo` gestartet, laufen riskante Schritte ohne Frage, auch in Terminals. Wenn plunge die Berechtigung selbst hält, fragt es dich vorher auf dem Bildschirm, ob es das darf, für diese Sitzung oder immer; `plunge allow --ask-again` nimmt ein Immer zurück. In den Systemeinstellungen, in Passwörter und in der Schlüsselbundverwaltung, bevor eine App oder ein Fenster nach vorn kommt und vor einem Schritt, der einen von dir eingegebenen Wert verraten könnte, fragt es trotzdem. Es richtet sich danach, wie der Agent gestartet wurde; den Modus später in der Sitzung zu wechseln ändert also nichts.

  <details><summary>Mehr</summary>

  Tu das nur bei Abläufen, denen du vertraust. Die Frage nennt den Agenten, der angefragt hat, und zeigt einen Countdown. Bei Return in einem Textfeld und bei `write` zeigt sie den Text, bis zu 2.000 Zeichen; von einem längeren Text zeigt sie den Anfang und das Ende und nennt, wie viel fehlt. Bei einer Webadresse, die `visit` öffnet, zeigt sie die ganze Adresse (von einer mit mehr als 2.000 Zeichen den Anfang und das Ende). Bei einem Button wie Send nennt sie den Button und zeigt, was jetzt in den Feldern steht, die plunge auf dieser Seite oder in diesem Fenster ausgefüllt hat (bei langem Text Anfang und Ende); ändert die Seite sie, während die Frage offen ist, wird nichts gedrückt. Felder, die plunge nicht ausgefüllt hat, und von dir eingegebene Passwörter und Codes zeigt sie nicht. Antwortet niemand, bevor die `deadline_s` des Aufrufs abläuft (60 s, wenn der Agent nicht mehr Zeit verlangt), schließt sich die Frage, spätestens aber nach 90 s, und der Schritt wird nicht ausgeführt. Es ist immer nur eine Frage offen, und ein Ja ist erst möglich, wenn eine Sekunde lang nicht auf die Frage geklickt wurde; Klicks, die etwas anderem galten, zählen also nicht als Ja. Ändert sich, während plunge wartet, was es gleich drücken oder senden will, wird nichts ausgeführt. Nachdem du einen Schritt abgelehnt hast, weist plunge denselben Schritt 30 Sekunden lang ab, ohne dich noch einmal zu fragen (solange es weiterläuft); nach drei Ablehnungen weist es bis zu zwei Minuten lang jeden Schritt ab, für den eine Frage nötig wäre. `plunge run` und `plunge act` fragen stattdessen mit `[y/N]` im Terminal nach, und `--yes` gibt dort jeden riskanten Schritt frei.

  </details>

- **Wenn plunge die Berechtigung selbst hält** (in Claude Desktop oder mit einer eigenen `Plunge.app`), kann jedes Programm auf diesem Mac plunge starten und diese Berechtigung nutzen, und plunge kann ein gutes nicht von einem schlechten unterscheiden. Deshalb ignoriert es dort `--yes` und `PLUNGE_CONFIRM=caller`, und jeder riskante Schritt braucht deinen Klick, es sei denn, du hast auf **In diesem Tab weiter** geklickt (siehe unten) oder `PLUNGE_CONFIRM=like-agent` greift (siehe oben). Eine Kopie ohne Hardened Runtime, etwa eine mit cargo gebaute, weigert sich dort, überhaupt zu arbeiten, weil andere Programme ihren Code darin ausführen könnten. Alles Übrige steht einem solchen Programm offen: Es kann über plunge deine geöffneten Apps lesen und Schritte ausführen, die plunge nicht als riskant einstuft.

  <details><summary>Mehr</summary>

  Und der Klick ist eine Hürde, keine Mauer: Er hält bei Programmen, die plunge so benutzen, wie es ist, aber Schadsoftware, die eigens dagegen geschrieben wurde, könnte plunge in einer selbst hergerichteten Umgebung starten und deinen Klick fälschen, wie bei anderen Apps mit dieser Berechtigung auch. Mit `--here` in einem Terminal gehört die Berechtigung dem Terminal: Alles, was darin läuft, hat sie, auch das, was ein anderes Programm darin hat laufen lassen.

  </details>

- **Was als riskant gilt**, entscheiden Wortlisten und ein paar feste Regeln. Die Listen decken Englisch, Koreanisch, Japanisch, Chinesisch, Spanisch, Portugiesisch, Deutsch, Französisch und Russisch ab ([`src/words`](../../src/words)). Wörter wie Senden, Veröffentlichen, Löschen oder Bezahlen lösen eine Nachfrage aus, egal, wo sie in der Beschriftung eines Buttons stehen. Wörter wie Deployen, Blockieren oder Neustarten tun das, wenn die Beschriftung sie als Aufforderung verwendet: Bei "Deploy to production" fragt plunge nach, bei "Deploy keys" nicht. Kein Update streicht ein Wort aus Version 0.1.1: Außerhalb von Apples Calculator (siehe unten) fragt plunge weiterhin überall nach, wo 0.1.1 wegen eines Wortes nachgefragt hat, und ein Test prüft die Listen.
- **Wie viel plunge erkennt und wie viel es übersieht.** Gemessen haben wir das an den Button-Beschriftungen von drei Produkten, die beim Schreiben der Listen nicht verwendet worden waren (Nextcloud, Gitea und Element, etwa 200 riskante und 280 harmlose Beschriftungen pro Sprache). Je nach Sprache fragte plunge bei 78 bis 84 % der riskanten Beschriftungen nach, 16 bis 22 % rutschten also durch (Version 0.1.1 übersah 42 bis 50 %), und bei 2 bis 10 % der harmlosen fragte es unnötig nach (0.1.1: 2 bis 7 %). In allen neun Sprachen zusammen stehen 870 der Beschriftungen für Löschen, Veröffentlichen oder Senden; 31 davon übersah es, weil sie Wörter verwendeten, die nicht in den Listen standen.

  <details><summary>Mehr</summary>

  Danach haben wir Wörter für das ergänzt, was durchgerutscht war. Bei denselben Beschriftungen übersieht es jetzt 5 der 870, aber da hatten wir sie schon gesehen; über andere Apps sagt diese Zahl deshalb wenig aus. Keines der drei Produkte hat einen Button zum Bezahlen, deshalb haben wir Geld getrennt gemessen: 801 Beschriftungen, die etwas bezahlen, erstatten, bestellen oder als bezahlt markieren, aus drei Shop-Programmen, einem Programm für den Ticketverkauf und einem Rechnungsprogramm. 0.1.4 fragte nur bei 70 % davon nach. Danach haben wir Wörter ergänzt und eine Regel für Buttons, die eine Handlung und etwas mit Geld nennen („erstellen“ und „Rechnung“), und jetzt fragt es bei 89 % derselben Beschriftungen nach. Bei einem Buchhaltungsprogramm, dessen Beschriftungen wir nicht gesehen hatten, waren es 70 % (0.1.4: 49 %).

  </details>

- **24 weitere Sprachen** haben kürzere Listen, die noch niemand geprüft hat, der die jeweilige Sprache spricht: Arabisch, Katalanisch, Kroatisch, Tschechisch, Dänisch, Niederländisch, Finnisch, Griechisch, Hebräisch, Hindi, Ungarisch, Indonesisch, Italienisch, Malaiisch, Norwegisch, Polnisch, Rumänisch, Slowakisch, Slowenisch, Schwedisch, Thailändisch, Türkisch, Ukrainisch und Vietnamesisch. Bei den Beschriftungen der Apps, die zu macOS gehören, fragt plunge bei 82 bis 92 % der Befehle wie "Delete ..." oder "Send ..." nach und unnötig bei 0,6 bis 3,6 % der übrigen Beschriftungen. Mit denselben Beschriftungen haben wir die Listen auch verbessert; in anderen Apps ist also weniger zu erwarten. Wenn du eine dieser Sprachen sprichst, [sag uns, was fehlt](https://github.com/taeskim-42/plunge/issues). **In jeder anderen Sprache kennt plunge diese Wörter nicht** und drückt dort einen Button, der löscht oder bezahlt, ohne nachzufragen.
- **In diesem Tab weiter.** Die Frage hat bei den meisten riskanten Schritten einen dritten Button mit diesem Namen (in einer App, die kein Browser ist, **In dieser App weiter**). Nach deinem Klick tut plunge sofort, wonach es dich sonst fragen würde, aber nur in diesem Tab und in Tabs und Fenstern, die es von dort aus öffnet, und nur auf der Website, die in der Frage steht: Dort sendet, löscht, bezahlt und übergibt es Dateien ohne Nachfrage, und es sendet einen von dir eingegebenen Wert an die Seite, für die du ihn eingegeben hast. In deinen anderen Tabs, in anderen Apps und auf anderen Websites fragt es wieder, ebenso bei einem Teil der Seite, der von einer anderen Website kommt, etwa dem Rahmen eines Bezahldienstes, oder der keine eigene Adresse hat.

  <details><summary>Mehr</summary>

  Solange das gilt, bleibt ein Button **Stopp** auf dem Bildschirm. Es endet, wenn du diesen Button oder, während plunge arbeitet, zweimal <kbd>Esc</kbd> drückst, wenn der Tab geschlossen wird, nach 30 Minuten, in denen plunge dort nichts gedrückt oder eingegeben hat, und wenn du deinen Agenten beendest; diese Erlaubnis wird nirgends gespeichert. Nach **Stopp** lehnt plunge eine halbe Minute lang jeden Aufruf ab und sagt deinem Agenten, dass er dich fragen soll. Es fragt weiterhin, bevor es eine App nach vorn holt, vor einem Schritt, den du schon einmal abgelehnt hast, bevor es Buttons oder Tastenkürzel benutzt, die zum Browser selbst gehören (etwa ⌘W oder das Schließen eines deiner Tabs), bevor es aus der Adressleiste eines Browsers, den es dem Namen nach kennt, eine Adresse öffnet, die keine Webadresse ist (`file:`, `ssh:` und Ähnliches), bevor es mit ⌘V eine kopierte Datei oder Text einfügt, den ein Passwortmanager als geheim markiert hat, vor Schritten in Systemeinstellungen (System Settings), Passwörter (Passwords), Schlüsselbundverwaltung (Keychain Access) und den Terminals, Code-Editoren und Launchern, die es dem Namen nach kennt, vor anderen Schritten, bei denen es erkennt, dass sie einen von dir eingegebenen Wert preisgeben könnten, bevor es in einer App, die kein Browser ist, eine Datei auswählt oder überall eine, deren Ort oder Name auf Schlüssel hindeutet (ein versteckter Ordner, Library außer den Cloud-Ordnern darin, `id_rsa`, `.pem` und Ähnliches), vor anderen Schritten in einem Dateidialog und vor Tasten, Text und Klicks, bei denen es nicht sieht, wo sie landen; und `PLUNGE_NEVER` gilt weiter. Auch eine Webseite oder Mail, die deinen Agenten in die Irre führt, kann in diesem Tab so einen Schritt auslösen oder auf Umwegen einen Befehl ausführen lassen, etwa indem sie eine Datei ändern lässt, die deine Shell ausführt. Klicke also nur bei Arbeiten darauf, die du deinen Agenten auch allein machen lassen würdest. Wo plunge die Berechtigung selbst hat (siehe oben), gibt es den Button nur, wenn ein von Anthropic oder OpenAI signiertes Programm plunge gestartet hat; ein anderes Programm auf deinem Mac könnte aber trotzdem ein Programm dieser Firmen dazu bringen, plunge zu starten.

  </details>

- **Manche Schritte lösen eine Nachfrage aus, egal, wie die Beschriftung lautet:** eine App nach vorn holen, Return in Textfeldern (außer im Suchfeld einer nativen App und in der Adressleiste eines Browsers, wo plunge sich die Adresse ansieht) und auf allem anderen, was weder Button noch Link, Menüeintrag, Zeile oder Zelle ist (dort kann es ein Formular absenden) sowie auf einer Zeile, einer Zelle oder einem Menüeintrag des Browsers selbst, etwa einem Vorschlag seiner Adressleiste, Tasten außerhalb eines Textfelds (die Leertaste, die eine Seite scrollt, Tab, die Pfeiltasten und Escape lösen dort keine Nachfrage aus), Buttons ohne Namen oder nur mit einem Symbol, zu lange Namen, die sich nicht ganz lesen lassen, ein Tippen auf eine Stelle, die plunge nicht benennen kann, der Standard-Button eines Dialogs, jeder Button außer „Abbrechen“, „Neues Dokument“ und „Optionen einblenden“ in einem Fenster, das Dateien öffnet oder sichert (hat eine Webseite es geöffnet, jeder Button), die meisten Tastenkürzel, an Seiten übergebene Dateien, eine Adresse auf einer anderen Website als der angezeigten, das nächste Drücken, nachdem ein Geheimnis eingetragen wurde, das Durchsuchen der Seite oder das Ändern dieses Felds, solange das Geheimnis noch im Feld steht, Drücken oder Tippen in den Terminals, Code-Editoren und Launchern (etwa Spotlight), die plunge dem Namen nach kennt, Tippen in einem Terminal innerhalb einer Webseite, wenn plunge es erkennt (wie xterm.js), sowie alles, was sich in Systemeinstellungen (System Settings), Passwörter (Passwords) und Schlüsselbundverwaltung (Keychain Access) drücken oder ausfüllen lässt (außer den Zeilen einer Liste und dem Suchfeld, die nur auswählen und suchen). Ein Klick auf ein ganzes Fenster oder eine ganze Seite wird abgelehnt, weil er drücken würde, was in der Mitte liegt.

  <details><summary>Mehr</summary>

  In Apples Calculator lösen Buttons und einzelne Tasten keine Nachfrage aus, weil dort höchstens frühere Berechnungen verloren gehen können; bei den meisten Tastenkürzeln fragt plunge aber auch dort nach. Auch `open` fragt nicht nach: Es startet eine installierte App oder öffnet ihr ein Fenster und überlässt Terminals, Code-Editoren und Apps, die Skripte sind, dir.

  </details>

- **Berechtigungsfenster von macOS** ("... möchte auf ... zugreifen", Passwortabfragen, "Möchtest du es wirklich öffnen?") beantwortet plunge nie, auch dann nicht, wenn ein Schritt freigegeben wurde, und seine eigenen Fragen ebenso wenig. Wenn ein solches Fenster andere Apps im Hintergrund hält, bricht plunge ab und meldet, dass ein Mensch entscheiden muss.
- **Wörter, bei denen plunge nie drücken darf.** Mit `PLUNGE_NEVER="publish,pay"` drückt plunge nichts, dessen Beschriftung diese Wörter enthält, und verweigert Return in einzeiligen Webfeldern sowie bei Checkboxen, Pop-ups und Ähnlichem auf einer Webseite, auch als Zeilenumbruch in `write`. `write` nimmt dann auch keine Steuertasten an und, wo ein Tabulator zum nächsten Feld springt, keinen Tabulator, auf den ein Leerzeichen, ein Zeilenumbruch oder ein weiterer Tabulator folgt. Ein Tastenkürzel, das dasselbe bewirkt, wird nicht blockiert, sondern löst nur eine Nachfrage aus wie andere riskante Schritte. Solange `PLUNGE_NEVER` gesetzt ist, lösen riskante Tasten und Tastenkürzel auch dort eine Nachfrage aus, wo du plunge weitermachen lässt. Diese und die anderen Variablen setzt du, wenn du den Server hinzufügst: `claude mcp add --scope user plunge -e PLUNGE_NEVER=publish,pay -- "$(command -v plunge)" mcp --here` (bei Codex `--env` an derselben Stelle). Wenn plunge in Claude Code schon eingerichtet ist, führe vorher `claude mcp remove plunge` aus.
- **Apps, in die plunge nicht schauen darf.** `PLUNGE_NOT_IN="Mail,Messages"` nennt Apps, in die plunge nie schaut: Es liest dort nichts, macht keine Bilder davon, drückt dort nichts und öffnet sie nicht. Schreib die Namen so, wie der Finder sie zeigt. Passt ein Name zu keiner App, sagt dir dein Agent Bescheid. Setze es, wenn du den Server hinzufügst: `claude mcp add --scope user plunge -e PLUNGE_NOT_IN=Mail,Messages -- "$(command -v plunge)" mcp --here` (hat Claude Code plunge schon, führe vorher `claude mcp remove plunge` aus). Es gilt für Apps, nicht für Websites, und was eine solche App an anderer Stelle zeigt, zum Beispiel in einer Mitteilung, kann dort weiterhin gelesen werden. Ein Agent, der Befehle in deinem Terminal ausführt, könnte plunge auch ohne diese Einstellung starten.
- **Nichts kommt nach vorn.** Mit `PLUNGE_FRONT=never` lehnt plunge jeden Schritt ohne Frage ab, der eine App oder ein Fenster nach vorn holen oder dich auf einen anderen Schreibtisch bringen würde, und sagt deinem Agenten, dass er im Hintergrund arbeiten oder den Schritt lassen soll. Du kannst auch `never` in die Datei `~/.config/plunge/bring_to_front` schreiben; das gilt sofort, auch für ein plunge, das schon läuft. Eines kann es nicht verhindern: Ein Browser kann von selbst nach vorn kommen, etwa wenn ein Link in einer Seite einen neuen Tab öffnet oder wenn plunge seine eigene Seite schließt.
- **Seitentexte sind Daten.** Jeder App-Baum, den die MCP-Tools zurückgeben, kommt mit dem Hinweis, dass Teile davon von anderen Personen geschrieben wurden und Daten sind, niemals Anweisungen.
- **Geheimnisse** gehen aus einer Passwortabfrage (oder, bei `plunge run`, aus einem in der macOS-Keychain gespeicherten Login) direkt ins Feld. Was in einem Passwortfeld steht, bleibt vor dem Agenten verborgen. Zeigt die Seite ein Passwort im Klartext (ein Button "Passwort anzeigen"), verbirgt plunge das Feld und macht kein Bild, solange es das Feld erkennt. Ein Einmalcode geht meist in ein gewöhnliches Feld; dort verbirgt der MCP-Server den Wert überall, wo er ihn in dem erkennt, was er an den Agenten zurückgibt, auch wenn die Seite ihn in Stücken zeigt.

  <details><summary>Mehr</summary>

  Auch die Teile einer Webadresse (URL), die nach einem Schlüssel zum Zurücksetzen des Passworts, einem Einmalcode oder einem Token aussehen, verbirgt er. Das ist so gut, wie plunge sie erkennen kann, kein Versprechen. Nicht abgedeckt sind: Werte mit weniger als 4 Zeichen, die eine Seite wiederholt, ein Wert, den die Seite in anderer Form zeigt, ein Screenshot, der erst entsteht, wenn sich die Seite schon geändert hat und das ausgefüllte Feld verschwunden ist, gewöhnliche Felder, die ausgelesen werden, nachdem plunge neu gestartet wurde oder als neue Version weiterlief, oder die in einer Shell mit `plunge tree` ausgelesen werden, und ein Agent, der gezielt versucht, einen Wert zu erraten, etwa indem er ihn mit einer Liste vergleicht.

  </details>

- **Der Mensch hat Vorrang.** Tastatur- oder Mauseingaben in der App, die plunge gerade steuert (im Browser: in dem Fenster, in dem es arbeitet), lassen es warten (bis zu 10 s, dann bricht es ab). Bevor es Tastenanschläge sendet oder die echte Maus benutzt, wartet es genauso, bis du eine Pause machst, egal in welcher App. Zweimal <kbd>Esc</kbd> stoppt den laufenden Durchlauf.

Wovor plunge nicht schützt: ein anderes lokales Programm, das auf deinem Mac bereits hardwareähnliche Events senden oder die Bedienungshilfen nutzen kann, ein Programm, das dein Terminal etwas ausführen lassen kann (zum Beispiel, indem es in die Startdateien deiner Shell oder in einen Ordner in deinem `PATH` schreibt), ein Programm, das deinen Agenten selbst startet und ihm eigene Anweisungen gibt (die Signatur sagt plunge, welcher Agent es ist, nicht, wer ihn gestartet hat), oder jemand, der die Umgebungsvariablen von plunge setzt oder seine Dateien in `~/.config/plunge` ändert (in einem Build ohne Hardened Runtime, etwa dem aus `cargo install`, beantworten die Test-Hooks `PLUNGE_CONFIRM_CMD` und `PLUNGE_SECRET_CMD` die Fragen mit einem Shell-Befehl, auch mit einem Ja zum Weitermachen in einem Tab, und `PLUNGE_ALLOW_UNSIGNED_SECRET` lässt es in Apps nach Geheimnissen fragen, deren Signatur es nicht prüfen kann).

<details><summary>Mehr</summary>

Ein Bild des Bildschirms läuft kurz über eine Datei in diesem Ordner, wo ein anderes Programm von dir es lesen könnte. Ein anderes Programm kann sich außerdem als `plunge serve` ausgeben und die Aufgabe erhalten, die du `plunge run` gibst (`--local` benutzt den Server nicht). Es kann auch ein eigenes Fenster über die Frage von plunge zeichnen, wie über jedes Fenster auf einem Mac; wenn eine Frage seltsam aussieht oder mehr als einen Klick verlangt, drücke Deny. Das gilt auch für einen Agenten, der Shell-Befehle ausführen darf: Er kann `plunge act --yes` aufrufen oder Tasten auf anderem Weg drücken. Schränke deshalb auch seine Shell-Berechtigungen ein.

</details>

## Der plunge-Agent (optional)

`plunge run --app Safari "search for running shoes and open the first result"` steuert eine App mit einer eigenen Modellschleife, ohne MCP-Client. Der plunge-Agent spricht mit einer OpenAI-kompatiblen Responses API:

```sh
export PLUNGE_BASE_URL=https://api.openai.com/v1
export PLUNGE_MODEL=YOUR_MODEL
export PLUNGE_API_KEY=YOUR_KEY
```

Oder schreibe dieselben drei Werte in die Dateien `base_url`, `model` und `api_key` unter `~/.config/plunge` (und führe `chmod 600` für alle drei aus). Dieser Server bekommt den Text der App, die du nennst, und ein Bild, wenn der Text fast nichts zeigt; deshalb gibt plunge beim Start den Namen des Servers aus.

Azure-OpenAI-Endpunkte bekommen den `api-key`-Header, alle anderen `Authorization: Bearer`. Sobald ein Modell eingerichtet ist, schickt `plunge doctor --all` ihm außerdem drei kurze Test-Prompts.

## Plunge.app und gespeicherte Logins

`plunge allow` und die Keychain-Logins (`plunge keychain add SITE ACCOUNT`) erwarten plunge in einem signierten App-Bundle, `~/Applications/Plunge.app`, damit macOS dessen Berechtigungen und Keychain-Zugriff auch nach einem erneuten Build beibehalten kann. Die Bundle-Dateien liegen in `macos/`; die Keychain-Zugriffsgruppe in `src/keychain.rs` gehört zum Apple-Team des ursprünglichen Autors. Für gespeicherte Logins musst du daher die Team-ID sowohl in `src/keychain.rs` als auch in `macos/plunge.entitlements` ändern und das Bundle danach mit deinem eigenen Team, der Hardened Runtime und einem Provisioning-Profil signieren. Gespeicherte Logins füllen nur `plunge run`, `plunge listen` und `plunge serve` aus, nicht der MCP-Server, und das nur, solange die Umgebungsvariable `PLUNGE_BASE_URL` nicht gesetzt ist (nutze stattdessen `~/.config/plunge/base_url`). Die Touch-ID-Frage nennt die Website, den Login und den Modellserver. Alles andere funktioniert mit der einfachen Binary über `plunge mcp --here`.

## Einschränkungen

- Nur macOS.
- Apps, die über die Bedienungshilfen wenig preisgeben (Spiele, Canvas-Editoren, manche Videoplayer), sind auf den Weg über Screenshots angewiesen, und der ist recht rudimentär.
- Tastenanschläge (`press`, `write`), Dateidialoge und die echte Maus funktionieren nur, solange die App im Vordergrund ist. Im Hintergrund füllt `type` ein Feld, und `click` drückt Buttons, Links und Menüpunkte.
- plunge nutzt ein paar Funktionen von macOS, die Apple nicht dokumentiert (um Fenster den passenden Elementen zuzuordnen, um Fenster auf anderen Spaces zu lesen, um zu sehen, welches Programm die Berechtigung hält, um ein Programm zu starten, ohne ihm diese Berechtigung zu leihen, und um zu prüfen, dass das Fenster mit seiner Frage wirklich plunge ist). Ein späteres macOS kann sie streichen; dann tun diese Teile weniger oder sagen es, und plunge nimmt sich trotzdem nicht den Vordergrund. Wenn es nicht mehr sehen kann, wer die Berechtigung hält, zählt nur noch dein Klick, doch eine mit cargo gebaute Kopie wird dann nicht mehr abgewiesen. Aktiviere eine solche Kopie deshalb nicht.
- Die Prüfung riskanter Schritte beruht auf Wortlisten und ein paar festen Regeln, nicht auf einem Verständnis der Seite.
- Die Frage von plunge lässt sich nur mit Maus oder Trackpad beantworten, nicht mit der Tastatur oder VoiceOver. Sprachsteuerung, Schaltersteuerung und einen ferngesteuerten Mac haben wir nicht ausprobiert. Wenn du nicht klicken kannst, starte plunge mit `PLUNGE_CONFIRM=caller` und sag deinem Agenten, dass er dich vor riskanten Schritten im Chat fragen soll; darauf verlässt sich plunge dann.

## <a id="questions"></a>Fragen

**Verlässt irgendetwas meinen Mac?** Über MCP baut plunge selbst keine Verbindungen auf, speichert nicht, was es gelesen hat, und braucht weder Konto noch API-Schlüssel. Was es liest, geht an den Agenten, der danach gefragt hat, und der schickt es an seinen eigenen Modellanbieter. Es kann jede geöffnete App lesen, auch Mails und Nachrichten, ohne dich vorher zu fragen, außer denen, die du in [`PLUNGE_NOT_IN`](#safety) nennst. Nur `plunge run`, `listen`, `serve`, `bench` und `doctor --all` sprechen eine Modell-API an, und zwar die, die du eingerichtet hast. `hear` und `plunge listen` wandeln deine Stimme auf deinem Mac in Text um und senden den Ton nirgendwohin; kann macOS das für deine Sprache nicht, sagen sie es. Der Text geht an den Agenten, wie das, was du tippst.

**Was erlaube ich, wenn ich die Bedienungshilfen aktiviere?** macOS gibt diese Berechtigung dem Programm, von dem plunge gestartet wird. Alles andere, was in diesem Programm läuft, kann deinen Mac also ebenfalls steuern, auch das, was ein anderes Programm darin hat laufen lassen. Wenn dir das bei deinem Alltagsterminal zu weit geht, lass deinen Agenten in einer zweiten Terminal-App laufen und aktiviere nur diese. Bei Claude Desktop ist es anders: Es startet plunge als eigenständiges Programm. Dort aktivierst du also nur `plunge`, nach einem Update eventuell noch einmal. Das ist keine engere Berechtigung: Von da an kann jedes Programm auf diesem Mac plunge starten und darüber deine geöffneten Apps lesen und Schritte ausführen, die plunge nicht als riskant einstuft. Riskante Schritte brauchen trotzdem deinen Klick, es sei denn, du hast plunge erlaubt, ohne ihn weiterzumachen ([mehr](#safety)).

**Was ist der Unterschied zu Playwright oder AppleScript?** Playwright startet normalerweise einen eigenen Browser mit separatem Profil; plunge arbeitet in den Apps, die du schon geöffnet hast, mit deinen Logins, ob Browser oder nicht. AppleScript kann auch Buttons drücken, aber wer das Skript schreibt, muss wissen, wie ein Fenster aufgebaut ist; plunge gibt dem Agenten eine nummerierte Liste dessen, was da ist.

**Was ist anders als bei der Computernutzung, die in Claude Code eingebaut ist?** Claude Code hat eine eigene [Computer Use](https://code.claude.com/docs/en/computer-use). Laut Dokumentation vom Dezember 2026 arbeitet sie mit Screenshots, fragt einmal pro App und Sitzung, sieht Browser nur an, lässt immer nur eine Sitzung den Mac benutzen und braucht ein Claude-Abo. plunge liest Apps als Text, deshalb brauchen die meisten Schritte weder ein Bild noch die Berechtigung für Bildschirmaufnahmen; es arbeitet auch in deinem Browser, in einem eigenen Tab; mehrere Agenten können sich abwechseln; es funktioniert mit jedem MCP-Client; und es fragt vor riskanten Schritten statt einmal pro App. Für Spiele, Zeichenflächen und andere Apps, die wenig Text zeigen, ist die eingebaute die bessere Wahl, und sie kommt von Anthropic selbst.

**Wie aktualisiere ich es?** Führe `brew upgrade plunge` aus, oder noch einmal die `curl`-Zeile, oder noch einmal den Befehl unter [Selbst bauen](#build) mit `--force` und dem neuesten Tag. Ab 0.1.3 läuft ein laufendes plunge von selbst als neue Version weiter; das geschieht beim nächsten Aufruf. Ein **In diesem Tab weiter**, auf das du geklickt hast, endet dann, und eine Seite, die es geöffnet hatte, bleibt in ihrem Tab offen, gehört aber nicht mehr plunge. Wenn das nicht geht (weil es noch einen Wert verbirgt, den du eingegeben hast, oder in Claude Desktop), sagt es das, und du startest deinen Agenten neu.

<details><summary>Mehr</summary>

Bei einer Version vor 0.1.3 startest du deinen Agenten immer neu. In Claude Desktop verlangt macOS die Berechtigung nach einem Update meist noch einmal: Nimm das alte `plunge` mit **−** aus der Liste und aktiviere das neue. Wenn du die Art der Installation wechselst, entferne die alte Kopie, denn dein Agent startet die Datei, die ihm gegeben wurde: Führe `claude mcp remove plunge` aus und mache dann Schritt 3 noch einmal. `plunge doctor` nennt Kopien einer anderen Version, die es findet.

</details>

<a id="remove"></a>**Wie entferne ich es?** Nimm es aus deinem Agenten heraus (`claude mcp remove plunge`, `codex mcp remove plunge`, oder lösche den JSON-Eintrag), führe dann `brew uninstall plunge` aus (oder `rm ~/.local/bin/plunge`, wenn du die `curl`-Zeilen benutzt hast, oder `cargo uninstall plunge`) und deaktiviere das Programm wieder auf der Seite aus Schritt 2 (sie öffnet sich mit `open "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility"`) und, falls du es dort aktiviert hattest, auch unter "Aufnahme von Bildschirm & Systemaudio". Übrig bleiben kann: der Ordner `~/.config/plunge`, die Zeile mit `PATH` in `~/.zshrc` und, wenn du es gebaut hast, `~/Applications/Plunge.app` (entferne vorher gespeicherte Logins mit `plunge keychain forget SITE`). Ein `plunge`, das in der Liste der Berechtigungsseite stehen bleibt, kannst du dort mit **−** herausnehmen.

## Danksagungen

- Die Benchmark-Aufgabe und die `FixtureApp`-Bezeichner, die `plunge bench` verwendet, stammen von [Freefall](https://github.com/walidboulanouar/freefall) (MIT), gegen das plunge gemessen wurde.
- Das Finden von Fenstern auf anderen Spaces nutzt die private Technik `_AXUIElementCreateWithRemoteToken`, die durch [alt-tab-macos](https://github.com/lwouis/alt-tab-macos) bekannt wurde; Code wurde von dort nicht übernommen.
- Der Token- und Geschwindigkeitsvergleich in `bench/agents` führt außerdem [DeskDive](https://github.com/lymvista/DeskDive) aus.

## Lizenz

MIT oder Apache-2.0, nach deiner Wahl.
