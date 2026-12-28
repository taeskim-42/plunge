<p align="center">
  <img src="../../assets/plunge-icon.png" width="128" alt="plunge icon">
</p>

<h1 align="center">plunge</h1>

<p align="center">
  <b>Laissez Claude Code et d'autres agents IA utiliser les applications de votre Mac.</b><br>
  La plupart des étapes se font sans capture d'écran et sans toucher à votre souris. Vos applications restent le plus souvent en arrière-plan, et plunge vous demande avant d'en mettre une au premier plan.
</p>

<p align="center">
  <a href="../../README.md">English</a> · <a href="README.ko.md">한국어</a> · <a href="README.ja.md">日本語</a> · <a href="README.zh-CN.md">简体中文</a> · <a href="README.es.md">Español</a> · <a href="README.pt-BR.md">Português</a> · <a href="README.de.md">Deutsch</a> · Français · <a href="README.ru.md">Русский</a>
</p>

---

Vous faites votre demande en langage courant, et votre agent (Claude Code, Codex ou un autre) se charge des clics et de la saisie dans vos vraies applications : Safari, Chrome, Finder, Calculatrice (Calculator), formulaires de pages web. La première tâche est à environ 5 minutes.

plunge lit une application comme le fait un lecteur d'écran, sous la forme d'une courte liste de boutons et de champs numérotés, et les actionne en passant par la même partie de macOS (l'accessibilité). C'est rapide, cela consomme peu de tokens et vous pouvez continuer à travailler.

<p align="center">
  <img src="../../assets/demo.gif" width="700" alt="Un formulaire de contact se remplit tout seul dans Google Chrome, champ par champ, avec le petit curseur violet de l'agent. Une boîte de dialogue demande ensuite : « Allow this in Google Chrome? » claude-code veut que plunge appuie sur Send. Allow ou Deny.">
</p>

Ici, Claude Code remplit une page de test. Avant d'appuyer sur Send, plunge vous demande votre accord. Certains boutons risqués lui échappent (dans nos tests, environ un sur cinq, et jusqu'à un sur trois quand il s'agit d'argent) : restez donc devant votre Mac pendant qu'il travaille ([détails](#safety)). (Un seul enregistrement à vitesse réelle, avec des coupes.)

## Pour commencer

Il vous faut un Mac sous macOS 14 ou version ultérieure et un agent comme Claude Code. plunge est gratuit et ne demande ni compte ni clé d'API ; votre agent utilise son forfait habituel. [Le supprimer](#remove) prend une minute. Pour l'instant, il n'a été testé que sur des Mac Apple Silicon sous macOS 26 et 27, et il n'a pas encore de signature Apple payante ([en savoir plus](#macs)). Ce qu'il lit dans vos applications va à votre agent, puis au fournisseur de modèle de cet agent ([en savoir plus](#questions)).

Collez les commandes ci-dessous dans une fenêtre de Terminal où Claude Code n'est pas en cours d'exécution (<kbd>Cmd</kbd>+<kbd>N</kbd> en ouvre une nouvelle).

### 1. Installer plunge

Avec [Homebrew](https://brew.sh) :

```sh
brew install taeskim-42/tap/plunge
```

Vous n'avez pas Homebrew ? Ces deux lignes font la même chose sans lui :

```sh
mkdir -p ~/.local/bin && curl -fsSL https://github.com/taeskim-42/plunge/releases/latest/download/plunge-macos-universal.tar.gz | tar -xz -C ~/.local/bin plunge
echo 'export PATH="$HOME/.local/bin:$PATH"' >> ~/.zshrc && source ~/.zshrc
```

Pour voir si cela a fonctionné, lancez `plunge --version` : il affiche `plunge` et un numéro. Sinon, consultez [En cas de problème](#fails).

### 2. L'autoriser à contrôler les applications

> **Avant d'activer cette permission :** macOS la donne à toute votre application de terminal, pas à plunge seul. Tant qu'elle est activée, tout ce qui s'exécute dans ce terminal peut lire et contrôler les applications de votre Mac, y compris vos e-mails et vos messages ([en savoir plus](#questions)). Vous voulez juste essayer plunge ? Désactivez-la sur la même page quand vous avez fini. Pour un usage quotidien, une deuxième application de terminal (par exemple iTerm) réservée à votre agent est plus sûre.

Si votre agent ne s'exécute pas dans un terminal (Claude Desktop, VS Code), suivez plutôt [Autres agents](#others). Pour tous les autres, dans l'application de terminal où s'exécute votre agent :

```sh
plunge doctor
```

S'il affiche `ready:`, passez à l'étape 3. S'il affiche `not ready:`, lancez la commande qu'il indique : une page avec des interrupteurs s'ouvre. Activez-y le programme indiqué. Si vous utilisez Claude Code dans Terminal, c'est Terminal : pas plunge, et pas Claude. S'il n'est pas dans la liste, cliquez sur **+** et choisissez-le (Terminal se trouve dans Applications → Utilitaires). macOS peut vous demander votre mot de passe.

Relancez ensuite `plunge doctor`. Toujours `not ready:` ? Quittez le programme (<kbd>Cmd</kbd>+<kbd>Q</kbd>), rouvrez-le et réessayez.

### 3. L'ajouter à votre agent

Claude Code :

```sh
claude mcp add --scope user plunge -- "$(command -v plunge)" mcp --here
```

Pour que plunge ne regarde ni dans Mail ni dans Messages ([jusqu'où cela va](#safety)), utilisez plutôt cette ligne (déjà ajouté ? Lancez d'abord `claude mcp remove plunge`) :

```sh
claude mcp add --scope user plunge -e PLUNGE_NOT_IN=Mail,Messages -- "$(command -v plunge)" mcp --here
```

Codex :

```sh
codex mcp add plunge -- "$(command -v plunge)" mcp --here
```

Cela a fonctionné si la réponse indique `Added` (`already exists` signifie que plunge avait déjà été ajouté ; si c'était avec la 0.1.0 ou la 0.1.1, voyez [plus bas](#old)). **Si votre agent est en cours d'exécution, quittez-le et relancez-le** (Claude Code : `/exit`, puis `claude`). Plus : [Autres agents](#others).

### 4. Lui confier une première tâche

Déplacez d'abord votre terminal sur le côté, afin de voir Calculatrice (Calculator) quand elle s'ouvrira. Demandez ensuite à votre agent :

```
Use plunge to work out 127 × 46 in Calculator.
```

La première fois, votre agent demande votre accord dans le terminal avant d'utiliser plunge, peut-être plusieurs fois : choisissez **Yes** si la question mentionne plunge. Rien ne se passe dans Calculatrice tant que vous n'avez pas répondu. Ensuite, Calculatrice s'ouvre, un petit curseur violet montre chaque touche actionnée, et la réponse est 5,842 (notation anglaise : cinq mille huit cent quarante-deux). Pour arrêter plunge à tout moment pendant qu'il travaille, appuyez deux fois sur <kbd>Esc</kbd>.

Si vous obtenez une réponse alors que Calculatrice ne s'est pas ouverte, plunge n'a pas été utilisé : tapez `/mcp` dans Claude Code pour voir s'il est connecté, et consultez [En cas de problème](#fails).

Essayez ensuite avec votre propre demande, par exemple : `Use plunge to look at my front Safari window and tell me what it is about.`

## Plus de détails sur la mise en place

### <a id="fails"></a>En cas de problème

| message | que faire |
|---|---|
| `command not found: plunge` | ouvrez une nouvelle fenêtre de terminal ; si cela ne suffit pas, refaites l'étape 1 de la même façon qu'avant (une erreur à ce stade signifie que le téléchargement a échoué) ; après `cargo install`, exécutez la ligne avec `PATH` de la section « Compiler plunge vous-même » |
| toujours `not ready:` après avoir activé l'interrupteur | vérifiez que l'interrupteur est activé pour le programme que cette ligne indique, puis quittez ce programme (<kbd>Cmd</kbd>+<kbd>Q</kbd>), rouvrez-le et exécutez encore une fois `plunge doctor` |
| `Missing a command after the server name` | votre shell ne trouve pas plunge ; même solution qu'à la première ligne de ce tableau |
| `Failed to connect` | exécutez `claude mcp remove plunge`, vérifiez que `plunge --version` fonctionne, puis ajoutez de nouveau plunge avec la commande de l'étape 3 |
| `Not checked` dans `claude mcp list` | lancez `claude` une fois dans le dossier où vous avez exécuté `claude mcp list` |
| `plunge may not use Accessibility yet` | exécutez la commande `open` donnée dans le message et activez le programme qu'il indique ; dans tmux, c'est `tmux`, pas votre terminal |
| `nothing readable` | l'application n'a aucune fenêtre ouverte, ou sa fenêtre ne contient rien que plunge puisse lire ; ouvrez une fenêtre et réessayez |
| `no running app named` | utilisez l'un des noms que plunge énumère |
| `another plunge:` dans la réponse de `plunge doctor` | une copie plus ancienne est encore sur ce Mac, et c'est peut-être votre agent qui la lance : supprimez cette copie, exécutez `claude mcp remove plunge`, puis refaites l'étape 3 |
| `this step works only in front` | plunge ne met pas les applications au premier plan de lui-même ; mettez l'application au premier plan vous-même, ou cliquez sur **Cette fois** quand votre agent demande à plunge de le faire |
| `N processes are named` | plusieurs copies de l'application sont ouvertes ; dites à votre agent lequel des numéros de processus (`pid`) affichés est le bon |

Si vous cherchez à la main la page avec les interrupteurs : elle se trouve dans Réglages Système, sous Confidentialité et sécurité, et son nom dépend de la version de macOS. Elle s'appelle **Accessibilité** jusqu'à macOS 26 et **Contrôle de l’appareil et accès aux données** de macOS 27.0 à 27.2. À partir de la version 27.3, elle s'appellerait **System & App Protection Override** (nom anglais ; nous ne connaissons pas le nom français) ; nous n'avons pas vu cette version nous-mêmes. D'après la [documentation d'Anthropic](https://code.claude.com/docs/en/computer-use), il faut y ajouter le programme avec **+**, puis choisir **Override System Protections**, et non **Choose Apps**. Ne la confondez pas avec l'autre section Accessibilité de Réglages Système, celle qui contient VoiceOver et Zoom.

### <a id="others"></a>Autres agents

Tout client MCP capable de lancer un programme fonctionne. Pour la plupart, cette entrée va dans un fichier JSON. Pour `command`, indiquez le chemin affiché par `command -v plunge` (sur un Mac Intel, Homebrew utilise `/usr/local/bin/plunge`) :

```json
{"mcpServers": {"plunge": {"command": "/opt/homebrew/bin/plunge", "args": ["mcp", "--here"]}}}
```

| client | que faire |
|---|---|
| Claude Desktop | mettez l'entrée dans `~/Library/Application Support/Claude/claude_desktop_config.json`, puis quittez l'application et rouvrez-la ; lorsque l'agent utilise plunge pour la première fois, macOS demande la permission ; activez `plunge` lui-même ([ce que cela autorise](#questions)), et rien d'autre. Utilisez pour cela la version Homebrew ou `curl` ; une copie compilée avec cargo refuse de fonctionner ainsi ([pourquoi](#safety)) |
| VS Code (Copilot) | mettez l'entrée dans `~/.copilot/mcp-config.json`, en ajoutant `"type": "stdio"` et `"tools": ["*"]` |
| Gemini CLI | exécutez `gemini mcp add --scope user plunge "$(command -v plunge)" mcp --here` |

Si votre agent tourne dans une autre application, c'est cette application qu'il faut activer, sur la page de l'étape 2. Demandez à l'agent d'exécuter `plunge doctor` pour en connaître le nom.

`--here` signifie : utiliser la permission du programme qui a lancé plunge. Gardez cette option, sauf si vous avez créé `Plunge.app` (voir plus bas), qui peut avoir ses propres permissions.

### Captures d'écran

**Enregistrement de l’écran et des sons du système**, également dans Confidentialité et sécurité, est facultatif. plunge ne capture la fenêtre d'une application que si l'agent le demande ou, avec `plunge run`, si l'application n'expose presque rien dans son arbre d'accessibilité.

### <a id="macs"></a>Quels Mac, et pourquoi pas un téléchargement classique

plunge est compilé pour les Mac avec puce Apple et les Mac Intel, sous macOS 14 ou version ultérieure. Pour l'instant, il n'a été testé que sur des Mac avec puce Apple, sous macOS 26 et 27 ; si vous l'essayez sur un Mac Intel, merci d'ouvrir un ticket (« issue ») sur GitHub pour dire comment cela s'est passé.

plunge n'a pas encore de signature Apple payante (Developer ID) : macOS bloque donc une copie téléchargée avec un navigateur web. Les commandes de l'étape 1 sont la méthode prise en charge. macOS ne vérifie pas ce que ces commandes téléchargent. Si vous voulez comparer le fichier vous-même, son sha256 figure dans les [notes de version](https://github.com/taeskim-42/plunge/releases/latest) (Homebrew le fait pour vous).

### <a id="build"></a>Compiler plunge vous-même

Seulement si vous utilisez déjà Rust (1.88 ou plus récent, avec les outils en ligne de commande Xcode) ; cela prend quelques minutes :

```sh
cargo install --locked --git https://github.com/taeskim-42/plunge --tag v0.1.5 plunge
```

Utilisez toujours la commande entière : `cargo install plunge` seul chercherait sur crates.io un paquet de ce nom, et plunge n'y est pas. Si votre shell ne trouve pas `plunge` ensuite, exécutez `echo 'export PATH="$HOME/.cargo/bin:$PATH"' >> ~/.zshrc` et ouvrez une nouvelle fenêtre de terminal.

### <a id="old"></a>Vous avez déjà la version 0.1.0 ou 0.1.1 ?

**Faites la mise à jour.** Ces versions pouvaient effectuer des étapes risquées sans vous demander votre accord : appuyer sur un bouton dans une fenêtre d'autorisation de macOS ou au milieu d'une fenêtre, ou appuyer sur Return dans certaines boîtes de message ([détails](https://github.com/taeskim-42/plunge/releases/tag/v0.1.3)). Elles ne pouvaient être installées qu'avec cargo : supprimez donc l'ancienne copie avec `cargo uninstall plunge`, installez plunge comme à l'étape 1, vérifiez que `plunge --version` affiche 0.1.5 (si le numéro est plus petit, l'ancienne copie est encore là), exécutez `claude mcp remove plunge` (ou la commande équivalente pour votre agent), puis refaites l'étape 3. Ou restez avec cargo (pas pour Claude Desktop) : exécutez la commande de la section [Compiler plunge vous-même](#build) en ajoutant `--force`, puis redémarrez votre agent. Si vous aviez activé `plunge` lui-même ou une `Plunge.app` à vous sur la page de l'étape 2, retirez cette entrée de la liste avec **−** et supprimez l'ancienne `Plunge.app` : tant qu'elle est là, n'importe quel programme peut encore l'utiliser. Si vous aviez signé cette `Plunge.app` avec votre propre équipe Apple, macOS ne sait pas distinguer une copie de l'ancienne de la nouvelle : donnez donc un autre `CFBundleIdentifier` au nouveau bundle avant de l'activer.

## Ce que l'agent voit et envoie

plunge est un seul programme, écrit en Rust. Voici ce qu'un agent en reçoit et ce qu'il lui envoie en retour :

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

`open` lance Calculator si l'application est fermée. Ensuite, un appui prend environ 10 ms, avec Calculator en arrière-plan et la souris là où vous l'avez laissée. Les noms des boutons et des champs sont ceux que l'application affiche : ils changent donc sur un Mac réglé dans une autre langue que l'anglais, alors que les `@identifiers` restent les mêmes.

Le serveur expose trois outils :

| outil | rôle |
|---|---|
| `observe` | les éléments de l'application, un par ligne avec un `#index` (`all_text: true` pour toute la page, `screenshot: true` pour une image) |
| `act` | des lignes de commandes exécutées dans l'ordre ; renvoie ce que chacune a fait et ce qui a changé dans l'arbre, ou l'arbre entier quand beaucoup a changé (`PLUNGE_TREE=whole` : l'arbre entier à chaque fois) |
| `hear` | attend que vous mainteniez la touche option de droite, parliez et la relâchiez, puis renvoie vos paroles. Pour travailler à la voix dans Claude Code, tapez `/mcp__plunge__talk`. Demande macOS 26 ou plus récent. Tant que le bandeau en bas de l'écran affiche votre tâche, appuyer une fois sur esc arrête l'agent à sa prochaine étape, et l'app au premier plan ne reçoit pas cet esc ; dans un champ de mot de passe, le bandeau affiche en plus un bouton d'arrêt. Une commande qu'il exécute ailleurs à ce moment-là va quand même jusqu'au bout. Là où plunge détient lui-même l'autorisation (dans Claude Desktop ou avec `Plunge.app`), seuls les agents signés par Anthropic ou OpenAI peuvent l'utiliser. |

Commandes de `act` :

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

`SEL` est le `#N` de la dernière réponse qui le nomme, un `"exact label"`, un `@identifier`, ou `new:N` pour quelque chose apparu depuis.

## Pourquoi un outil de computer use de plus

La plupart des outils de computer use regardent des captures d'écran et déplacent la souris. Cela fonctionne avec tout ce que vous voyez, mais chaque étape coûte une image, une estimation de coordonnées en pixels par le modèle, et votre souris.

plunge prend le problème par l'autre bout :

- **L'arbre, pas les pixels.** `observe` renvoie quelques Ko de texte (52 lectures en usage quotidien : médiane 1,5 Ko, maximum 12 Ko ; les très longues pages web, qui n'en faisaient pas partie, atteignent 16 à 24 Ko), comme `#27 textfield "Email address" value=""`. L'agent dit `type #27 "me@example.com"` au lieu de deviner des coordonnées.
- **En arrière-plan.** Les boutons sont actionnés avec `AXPress` et les champs sont remplis par l'accessibilité : la fenêtre n'a donc pas besoin d'être au premier plan et le pointeur ne bouge pas. Dans Google Chrome (159 ou plus récent), l'agent ouvre les pages avec `visit` ; quand il passe à une autre adresse, plunge ferme la page précédente.

  <details><summary>En savoir plus</summary>

  Tant que Chrome est en arrière-plan, il y reste, et plunge travaille dans son propre onglet ; quand vous revenez à cette fenêtre, l'onglet que vous aviez quitté est de nouveau devant, dès que l'étape ou la question en cours est terminée. Si cette fenêtre reste visible à côté de l'application que vous utilisez, vous y voyez la page de plunge pendant qu'il travaille et jusqu'à 25 secondes après. Si vous cliquez sur un champ, un bouton ou un lien de la page de plunge, ou si vous répondez à sa question en regardant cette page, elle reste là jusqu'à ce que vous quittiez cette fenêtre. Tant que votre curseur est dans un champ de texte de la page, elle reste aussi quand vous passez à une autre application, par exemple pour copier un mot de passe. Tant que vous utilisez Chrome, ou quand il n'a aucune fenêtre sur le bureau que vous utilisez, plunge ouvre sa propre fenêtre : il attend que vous n'ayez touché ni au clavier ni à la souris pendant trois secondes, l'annonce par un petit indicateur, puis cette fenêtre peut recouvrir la vôtre un instant. Si Chrome n'a aucune fenêtre sur votre bureau, ou s'il est en arrière-plan avec seulement des fenêtres de navigation privée, plunge vous demande d'abord (sauf si vous l'avez laissé continuer dans cet onglet), car Chrome passe alors un instant au premier plan : dans nos tests, le plus souvent moins de 0,1 seconde, et une demi-seconde sur une machine lente. Votre écran reste sur votre bureau. Si vous ne faites pas de pause, ou si vous êtes en plein écran, il n'ouvre rien. Chrome ne dessine rien dans une fenêtre que d'autres recouvrent entièrement ; quand une page que plunge a ouverte se trouve dans une telle fenêtre, plunge la déplace donc un peu, jusqu'à ce qu'une fine ligne en dépasse au bord des autres, et la remet à sa place quand vous y revenez, quand le travail fait une pause et quand plunge se termine (s'il est arrêté de force, au plus tard à son prochain démarrage). Certaines étapes ne fonctionnent qu'au premier plan : les frappes au clavier, les boîtes de dialogue de fichiers et un vrai clic de souris sur un élément qui ne propose aucune action d'appui. plunge ne prend pas le premier plan pour elles. Il s'arrête et le dit ; l'agent peut alors vous le demander avec `front`, et vous décidez à l'écran. Safari et Chrome passent d'eux-mêmes au premier plan à certaines étapes, surtout quand un lien ou le bouton de nouvel onglet en ouvre un ; plunge rend le premier plan à l'application que vous utilisiez, mais si le navigateur est sur un autre bureau, macOS peut y déplacer votre écran un instant.

  </details>

- **Des étapes vérifiées.** Dans les pages web, après un appui, il attend que la page change, jusqu'à 10 s pendant le chargement d'une nouvelle page ; après une saisie, il relit le champ ; après un collage, il attend que la page l'ait pris en compte. Quand l'un de ces effets ne s'est pas produit, il le dit au lieu d'annoncer un succès. Sur une page qui change d'elle-même, par exemple avec une horloge, il peut prendre ce changement pour l'effet de l'appui. Sur un Mac très occupé, il peut aussi répondre ok après un appui resté sans effet. Les boutons des applications natives, `tap`, les autres touches et `write` avec un saut de ligne ou une tabulation ne sont pas vérifiés ainsi ; l'agent reçoit le nouvel arbre et regarde lui-même.
- **Travaille à côté d'une personne.** Dans un navigateur, plunge ne travaille que dans un seul onglet. Pendant qu'il travaille, cet onglet et sa page ont un cadre violet avec un bouton **Arrêter** ; quand vous ne voyez pas l'onglet, le bouton se trouve sur un petit indicateur en haut à droite de l'écran. Si vous passez à un autre onglet de cette fenêtre, plunge n'y fait rien et le dit à votre agent. Utilisez une autre fenêtre ou une autre application autant que vous voulez : plunge continue dans son onglet et n'attend que pendant que vous utilisez précisément cette fenêtre.

  <details><summary>En savoir plus</summary>

  C'est seulement quand son onglet s'y trouve derrière le vôtre (il remet le vôtre devant quand vous passez à cette fenêtre, et 25 secondes après la fin de son travail) qu'il se tient en retrait jusqu'à ce que vous n'utilisiez plus le navigateur, sauf si votre agent lui fait ouvrir sa propre fenêtre. Si plusieurs agents utilisent plunge dans le même navigateur, ils travaillent à tour de rôle. Dans les autres applications, l'indicateur donne le nom de l'application. Un curseur d'agent montre ce que plunge est sur le point de presser. **Arrêter**, ou <kbd>Esc</kbd> deux fois, met fin à ce qu'il fait.

  </details>

- **Les étapes risquées exigent votre accord.** Par défaut, les étapes d'un agent qui ressemblent à un envoi, une suppression, un paiement, une publication ou la remise d'un fichier à une page web ouvrent une petite question en haut à droite de l'écran. Elle ne prend pas votre clavier, et seul un vrai clic de votre part approuve l'étape. L'agent ne peut pas approuver sa propre demande avec les outils de plunge.

## Benchmarks

Même agent, mêmes tâches, seul l'outil de computer use change. Claude Code (`claude -p`, Claude Sonnet) reçoit un serveur MCP à la fois (plunge, [Freefall](https://github.com/walidboulanouar/freefall) ou [DeskDive](https://github.com/lymvista/DeskDive)) et cinq tâches sur un Mac mini : un formulaire d'inscription, une recherche en boutique avec un champ de quantité, un éditeur de notes avec des tags, une page de réglages avec des onglets, et Calculator. Chaque tâche est exécutée cinq fois par outil. Une exécution ne compte comme un succès que si la page a envoyé exactement les valeurs attendues au serveur de test local (ou, pour Calculator, si la réponse finale de l'agent contenait le bon résultat) ; les exécutions pendant lesquelles quelqu'un était connecté par partage d'écran sont écartées.

Les médianes portent sur les exécutions réussies.

| outil | réussites | temps médian (s) | total de tokens (médiane) | tokens hors cache (médiane) | tokens de sortie (médiane) | appels d'outils (médiane) | coût en USD (médiane) |
|---|---|---|---|---|---|---|---|
| deskdive | 15/25 | 27.8 | 612358 | 35339 | 2349 | 16 | 0.216 |
| freefall | 25/25 | 19.8 | 527940 | 31655 | 1264 | 19 | 0.183 |
| plunge | 25/25 | 17.2 | 218608 | 20364 | 671 | 6 | 0.105 |

Par tâche : réussites, temps médian (s) des exécutions réussies.

| tâche | deskdive | freefall | plunge |
|---|---|---|---|
| signup | 4/5, 33.9 | 5/5, 19.8 | 5/5, 19.2 |
| shop | 5/5, 26.8 | 5/5, 20.8 | 5/5, 16.2 |
| editor | 0/5 | 5/5, 14.2 | 5/5, 14.7 |
| settings | 1/5, 40.9 | 5/5, 24.3 | 5/5, 20.2 |
| calculator | 5/5, 26.8 | 5/5, 13.1 | 5/5, 6.6 |

Réglages : plunge a tourné avec `PLUNGE_CONFIRM=caller` et `PLUNGE_HUD=off` (pas de curseur d'agent, pas d'arrêt en appuyant deux fois sur <kbd>Esc</kbd>), et Freefall avec `confirmations = false` ; l'agent pouvait donc approuver lui-même les étapes risquées. Les exécutions de Freefall forment une deuxième série, réalisée juste après les autres : dans une première série, avec ses confirmations activées, il a refusé de saisir du texte sur les pages d'inscription et de notes et a terminé à 15/25. DeskDive n'a pas ce réglage : par conception, seule une personne devant le Mac peut cliquer sur son bouton Confirm, et ses 10 exécutions en échec se sont toutes arrêtées là (par exemple sur Return dans un formulaire). Mac mini (Apple M6, macOS 27.2), Claude Code 2.1.353 avec Claude Sonnet 5.5, DeskDive 0.4.1, Freefall b015caa, plunge 0.1.0, 2026-12-22.

La version 0.1.1 a été comparée à la 0.1.0 sur l'inscription, l'éditeur et Calculator, trois exécutions chacune, en alternance le même après-midi, avec Claude Code 2.1.355 et Claude Sonnet 5.6 ; ne comparez donc pas ces temps à ceux du tableau. Les deux ont réussi 9 fois sur 9, avec des médianes proches (22,8, 19,4 et 8,7 s pour 0.1.1 ; 20,4, 20,8 et 9,2 s pour 0.1.0 ; `bench/agents/results/check-0.1.1.jsonl`). La version 0.1.3 a été comparée à la 0.1.1 de la même façon le 2026-12-23, avec Claude Code 2.1.356 et Claude Sonnet 5.6 : de nouveau 9 sur 9 pour les deux, avec des médianes de 18,7, 15,7 et 7,1 s pour 0.1.3 et de 21,8, 17,7 et 8,6 s pour 0.1.1 (`bench/agents/results/check-0.1.3.jsonl`).

« Total de tokens » compte tous les tokens d'entrée et de sortie, y compris le prompt système et la liste d'outils de Claude Code lui-même, relus depuis le cache à chaque tour ; il augmente donc avec le nombre de tours. « Tokens hors cache » exclut ces lectures de cache. Le harnais, les pages de test et les résultats de chaque exécution (`bench/agents/results/results.jsonl`) se trouvent dans [`bench/agents`](../../bench/agents). Pour le lancer vous-même : `cd bench/agents && cargo run --release -- --tools plunge,freefall,deskdive --reps 5 --out results-mine` (il appelle `claude -p`, donc il utilise votre abonnement Claude, et Google Chrome ainsi que chaque outil doivent être installés, les outils dans le `PATH`). Avant de le lancer, fermez toutes les fenêtres au contenu privé : dans ces exécutions, l'agent approuve lui-même les étapes risquées et peut lire toutes les fenêtres ouvertes, et ce qu'il a vu est conservé dans le dossier des journaux.

## <a id="safety"></a>Modèle de sécurité

- **Confirmation.** Par défaut (`PLUNGE_CONFIRM` non défini), le serveur MCP affiche une question pour chaque étape risquée et attend un clic d'origine matérielle. Pour l'automatisation sans surveillance, vous pouvez définir `PLUNGE_CONFIRM=caller` ; l'agent appelant approuve alors les étapes risquées avec `confirm: true`. Avec `PLUNGE_CONFIRM=like-agent`, ou avec `like-agent` dans le fichier `~/.config/plunge/confirm`, plunge ne demande que tant que votre agent demande : si Claude Code a été lancé avec `--dangerously-skip-permissions` ou Codex avec `--yolo`, les étapes risquées s'exécutent sans question, y compris dans les terminaux. Quand plunge détient lui-même la permission, il vous demande d'abord à l'écran s'il peut le faire, pour cette session ou toujours ; `plunge allow --ask-again` annule un toujours. Il demande toujours dans Réglages Système, Mots de passe et Trousseaux d'accès, avant qu'une app ou une fenêtre passe au premier plan et avant une étape qui pourrait révéler une valeur que vous avez saisie. Il se fie à la façon dont l'agent a été lancé : changer de mode en cours de session ne change donc rien.

  <details><summary>En savoir plus</summary>

  Ne le faites que pour des workflows auxquels vous faites confiance. La question nomme l'agent qui a fait la demande et affiche un compte à rebours. Pour Return dans un champ de texte et pour `write`, elle affiche le texte, jusqu'à 2 000 caractères ; si le texte est plus long, elle en montre le début et la fin et indique combien il en manque. Pour une adresse web ouverte par `visit`, elle affiche l'adresse entière (si elle dépasse 2 000 caractères, le début et la fin). Pour un bouton comme Send, elle nomme le bouton et montre ce que contiennent maintenant les champs que plunge a remplis dans cette page ou cette fenêtre (d'un long texte, le début et la fin) ; si la page les modifie pendant que la question est ouverte, rien n'est actionné. Elle ne montre ni les champs que plunge n'a pas remplis, ni les mots de passe et codes que vous avez saisis. Si personne ne répond avant la fin du délai `deadline_s` de l'appel (60 s, sauf si l'agent demande plus), et au plus tard au bout de 90 s, elle se ferme et l'étape n'est pas exécutée. Une seule question est ouverte à la fois et un oui n'est possible qu'après une seconde sans clic sur la question : des clics destinés à autre chose ne valent donc pas un oui. Si ce que plunge s'apprête à actionner ou à envoyer change pendant qu'il attend, rien n'est fait. Pendant 30 secondes après un refus, plunge refuse la même étape sans vous reposer la question (tant qu'il reste en marche) ; après trois refus, il refuse toute étape qui exigerait une question, pendant deux minutes au plus. `plunge run` et `plunge act` posent plutôt la question `[y/N]` dans le terminal, et `--yes` y approuve toutes les étapes risquées.

  </details>

- **Quand plunge détient lui-même la permission** (dans Claude Desktop, ou avec une `Plunge.app` à vous), n'importe quel programme de ce Mac peut lancer plunge et utiliser cette permission, et plunge ne sait pas distinguer un bon programme d'un mauvais. Il ignore donc dans ce cas `--yes` et `PLUNGE_CONFIRM=caller`, et chaque étape risquée exige votre clic, sauf si vous avez cliqué sur **Continuer dans l'onglet** (voir plus bas) ou si `PLUNGE_CONFIRM=like-agent` s'applique (voir plus haut). Une copie sans hardened runtime, comme celle compilée avec cargo, refuse purement et simplement de fonctionner dans ce cas, car d'autres programmes pourraient exécuter leur code à l'intérieur. Le reste est ouvert à un tel programme : via plunge, il peut lire vos applications ouvertes et effectuer des étapes que plunge ne juge pas risquées.

  <details><summary>En savoir plus</summary>

  Et le clic est un obstacle, pas un mur : il vaut pour les programmes qui utilisent plunge tel quel, mais un logiciel malveillant écrit pour l'attaquer pourrait lancer plunge dans un environnement préparé par ses soins et simuler votre clic, comme il le pourrait avec d'autres applications qui ont cette autorisation. Avec `--here` dans un terminal, la permission appartient au terminal : tout ce qui s'y exécute la détient, y compris ce qu'un autre programme lui a fait exécuter.

  </details>

- **Ce qui est jugé risqué** est décidé par des listes de mots et quelques règles fixes. Les listes couvrent l'anglais, le coréen, le japonais, le chinois, l'espagnol, le portugais, l'allemand, le français et le russe ([`src/words`](../../src/words)). Des mots comme envoyer, publier, supprimer ou payer déclenchent une demande de confirmation quelle que soit leur place dans le libellé d'un bouton. Des mots comme déployer, bloquer ou redémarrer le font quand le libellé les emploie comme un ordre : « Deploy to production » déclenche une demande de confirmation, « Deploy keys » non. Aucune mise à jour ne retire un mot de la version 0.1.1 : en dehors de l'application Calculator d'Apple (voir plus bas), tout ce qui déclenchait une demande dans la version 0.1.1 à cause d'un mot en déclenche toujours une, et un test vérifie les listes.
- **Ce que plunge repère et ce qu'il laisse passer.** Nous l'avons mesuré sur les libellés de boutons de trois produits qui n'avaient pas servi à écrire les listes (Nextcloud, Gitea et Element, environ 200 libellés risqués et 280 inoffensifs par langue). Selon la langue, plunge a demandé confirmation pour 78 à 84 % des libellés risqués : 16 à 22 % sont donc passés entre les mailles du filet (la version 0.1.1 en laissait passer 42 à 50 %). Il a aussi demandé confirmation inutilement pour 2 à 10 % des libellés inoffensifs (0.1.1 : 2 à 7 %). Dans les neuf langues réunies, 870 des libellés servent à supprimer, publier ou envoyer quelque chose ; plunge en a laissé passer 31, parce qu'ils employaient des mots absents des listes.

  <details><summary>En savoir plus</summary>

  Nous avons ensuite ajouté des mots pour ce qui était passé entre les mailles du filet. Sur les mêmes libellés, il en laisse maintenant passer 5 sur 870, mais nous les avions alors déjà vus : ce chiffre ne dit donc pas grand-chose des autres applications. Aucun des trois produits n'a de bouton de paiement : nous avons donc mesuré l'argent à part, sur 801 libellés qui paient, remboursent, commandent ou marquent quelque chose comme payé, tirés de trois logiciels de boutique, d'un logiciel de billetterie et d'un logiciel de facturation. La version 0.1.4 n'a demandé confirmation que pour 70 % d'entre eux. Nous avons ensuite ajouté des mots et une règle pour les boutons qui nomment une action et quelque chose lié à l'argent (« créer » et « facture »), et plunge demande maintenant confirmation pour 89 % des mêmes libellés. Pour un logiciel de comptabilité dont nous n'avions pas vu les libellés, c'était 70 % (0.1.4 : 49 %).

  </details>

- **24 autres langues** ont des listes plus courtes, que personne parlant ces langues n'a encore relues : arabe, catalan, croate, tchèque, danois, néerlandais, finnois, grec, hébreu, hindi, hongrois, indonésien, italien, malais, norvégien, polonais, roumain, slovaque, slovène, suédois, thaï, turc, ukrainien et vietnamien. Sur les libellés des applications livrées avec macOS, plunge demande confirmation pour 82 à 92 % des commandes comme « Delete ... » ou « Send ... », et inutilement pour 0,6 à 3,6 % des autres libellés. Nous avons utilisé ces mêmes libellés pour améliorer les listes : attendez-vous donc à moins bien dans d'autres applications. Si vous parlez l'une de ces langues, [dites-nous ce qui manque](https://github.com/taeskim-42/plunge/issues). **Dans toute autre langue, plunge ne connaît pas ces mots** : il y appuie sans rien demander sur un bouton qui supprime ou qui paie.
- **Continuer dans l'onglet.** La question comporte, pour la plupart des étapes risquées, un troisième bouton de ce nom (dans une application qui n'est pas un navigateur, **Continuer dans l'app**). Après votre clic, plunge fait aussitôt ce pour quoi il vous aurait posé la question, mais seulement dans cet onglet et dans les onglets et fenêtres qu'il ouvre à partir de là, et seulement sur le site que la question nomme : il y envoie, supprime, paie et transmet des fichiers sans demander, et il envoie une valeur que vous avez saisie à la page pour laquelle vous l'avez saisie. Vos autres onglets, les autres applications et les autres sites font de nouveau poser la question ; de même une partie de la page qui vient d'un autre site, comme le cadre d'un service de paiement, ou qui n'a pas d'adresse propre.

  <details><summary>En savoir plus</summary>

  Tant que cela dure, un bouton **Arrêter** reste à l'écran. Cela prend fin quand vous appuyez sur ce bouton ou, pendant que plunge travaille, deux fois sur <kbd>Esc</kbd>, quand l'onglet est fermé, après 30 minutes pendant lesquelles plunge n'y a rien pressé ni saisi, et quand vous quittez votre agent ; cette autorisation n'est enregistrée nulle part. Après **Arrêter**, plunge refuse tout appel pendant une demi-minute et dit à votre agent de vous demander. Il continue de demander avant d'amener une application au premier plan, avant une étape que vous avez déjà refusée, avant d'utiliser des boutons et des raccourcis du navigateur lui-même (comme ⌘W ou la fermeture d'un de vos onglets), avant d'ouvrir depuis la barre d'adresse d'un navigateur qu'il connaît par son nom une adresse qui n'est pas une adresse web (`file:`, `ssh:` et autres), avant de coller avec ⌘V un fichier copié ou un texte qu'un gestionnaire de mots de passe a marqué comme secret, avant les étapes dans Réglages Système (System Settings), Mots de passe (Passwords), Trousseaux d'accès (Keychain Access) et les terminaux, éditeurs de code et lanceurs qu'il connaît par leur nom, avant d'autres étapes dont il reconnaît qu'elles pourraient divulguer une valeur que vous avez saisie, avant de choisir un fichier dans une application qui n'est pas un navigateur, ou un fichier dont l'emplacement ou le nom laisse penser qu'il contient des clés (un dossier masqué, Library sauf ses dossiers cloud, `id_rsa`, `.pem` et autres), avant les autres étapes dans une boîte de dialogue de fichiers, et avant des touches, du texte et des clics dont il ne voit pas où ils arrivent ; et `PLUNGE_NEVER` reste valable. Une page web ou un e-mail qui trompe votre agent peut lui aussi provoquer une telle étape dans cet onglet, ou atteindre une commande par un détour, par exemple en faisant modifier un fichier que votre shell exécute : ne cliquez donc dessus que pour un travail que vous laisseriez votre agent faire seul. Là où plunge détient lui-même l'autorisation (voir plus haut), le bouton n'apparaît que si plunge a été lancé par un programme signé par Anthropic ou OpenAI ; un autre programme de votre Mac pourrait malgré tout amener un programme de ces entreprises à lancer plunge.

  </details>

- **Certaines étapes déclenchent une demande de confirmation quel que soit le libellé :** amener une application au premier plan, Return dans les champs de texte (sauf le champ de recherche d'une application native et la barre d'adresse d'un navigateur, où plunge examine l'adresse) et sur tout le reste qui n'est ni un bouton, ni un lien, ni un élément de menu, ni une ligne, ni une cellule (Return peut y envoyer un formulaire), ainsi que sur une ligne, une cellule ou un élément de menu du navigateur lui-même, comme une suggestion de sa barre d'adresse, touches tapées hors d'un champ de texte (la barre d'espace, qui fait défiler une page, Tab, les touches fléchées et Escape ne déclenchent pas de demande dans ce cas), boutons sans nom ou avec seulement une icône, noms trop longs pour être lus en entier, appui sur un endroit que plunge ne sait pas nommer, bouton par défaut d'une boîte de dialogue, tout bouton sauf Annuler, Nouveau document et Afficher les options dans une fenêtre qui ouvre ou enregistre des fichiers (si une page web l'a ouverte, tout bouton), la plupart des raccourcis, fichiers remis à des pages, adresse d'un autre site que celui à l'écran, premier appui après la saisie d'un secret, recherche dans la page ou modification de ce champ tant que le secret s'y trouve encore, appuis et saisies dans les terminaux, les éditeurs de code et les lanceurs (comme Spotlight) que plunge connaît par leur nom, saisie dans un terminal à l'intérieur d'une page web si plunge le reconnaît (comme il reconnaît xterm.js), et tout ce sur quoi l'on peut appuyer ou que l'on peut remplir dans Réglages Système (System Settings), Mots de passe (Passwords) et Trousseaux d'accès (Keychain Access) (sauf les lignes d'une liste et le champ de recherche, qui ne font que sélectionner et chercher). Un clic sur une fenêtre ou une page entière est refusé, car il actionnerait ce qui se trouve au milieu.

  <details><summary>En savoir plus</summary>

  Dans l'application Calculator d'Apple, les boutons et les touches seules ne déclenchent pas de demande, car seuls les calculs passés peuvent y être perdus ; la plupart des raccourcis en déclenchent toujours une. `open` n'en déclenche pas non plus : il lance une application installée ou lui ouvre une fenêtre, et vous laisse le soin d'ouvrir les terminaux, les éditeurs de code et les applications qui sont des scripts.

  </details>

- **Les fenêtres d'autorisation de macOS** (« ... souhaite accéder à ... », demandes de mot de passe, « Voulez-vous vraiment l'ouvrir ? ») ne reçoivent jamais de réponse de plunge, même quand une étape a été approuvée, et il en va de même pour ses propres questions. Si une telle fenêtre maintient les autres applications à l'arrière-plan, plunge s'arrête et indique que c'est à une personne de choisir.
- **Les mots sur lesquels plunge ne doit jamais appuyer.** Avec `PLUNGE_NEVER="publish,pay"`, plunge refuse d'actionner tout élément dont le libellé contient ces mots, et refuse Return dans les champs web d'une seule ligne ainsi que sur les cases à cocher, les menus déroulants et autres éléments de ce genre dans une page web, y compris comme saut de ligne dans `write`. Dans ce cas, `write` n'accepte pas non plus les touches de contrôle ni, là où une tabulation passe au champ suivant, une tabulation suivie d'une espace, d'un saut de ligne ou d'une autre tabulation. Un raccourci clavier qui fait la même chose n'est pas bloqué, il demande seulement une confirmation comme les autres étapes risquées. Tant que `PLUNGE_NEVER` est définie, les touches et raccourcis risqués demandent une confirmation même là où vous avez laissé plunge continuer. Définissez cette variable et les autres au moment d'ajouter le serveur : `claude mcp add --scope user plunge -e PLUNGE_NEVER=publish,pay -- "$(command -v plunge)" mcp --here` (dans Codex, `--env` au même endroit). Si plunge est déjà ajouté à Claude Code, exécutez d'abord `claude mcp remove plunge`.
- **Les applications où plunge ne doit pas regarder.** `PLUNGE_NOT_IN="Mail,Messages"` nomme des applications où plunge ne regarde jamais : il n'y lit rien, n'en prend aucune image, n'y appuie sur rien et ne les ouvre pas. Écrivez les noms tels que le Finder les affiche. Si un nom ne correspond à aucune application, votre agent vous le dit. Définissez-le en ajoutant le serveur : `claude mcp add --scope user plunge -e PLUNGE_NOT_IN=Mail,Messages -- "$(command -v plunge)" mcp --here` (si Claude Code a déjà plunge, exécutez d'abord `claude mcp remove plunge`). Cela vaut pour les applications, pas pour les sites web, et ce qu'une telle application affiche ailleurs, par exemple dans une notification, peut toujours y être lu. Un agent qui exécute des commandes dans votre terminal pourrait aussi lancer plunge sans ce réglage.
- **Rien ne passe au premier plan.** Avec `PLUNGE_FRONT=never`, plunge refuse, sans vous demander, toute étape qui ferait passer une app ou une fenêtre au premier plan ou vous emmènerait sur un autre bureau, et dit à votre agent de travailler en arrière-plan ou de laisser cette étape. Vous pouvez aussi écrire `never` dans le fichier `~/.config/plunge/bring_to_front` ; cela vaut aussitôt, même pour un plunge déjà lancé. Il y a une chose qu'il ne peut pas empêcher : un navigateur peut passer de lui-même au premier plan, par exemple quand un lien d'une page ouvre un nouvel onglet ou quand plunge ferme sa propre page.
- **Le texte de la page, ce sont des données.** Chaque arbre d'application renvoyé par les outils MCP est accompagné d'une note : certaines parties ont été écrites par d'autres personnes et sont des données, jamais des instructions.
- **Les secrets** vont d'une invite de mot de passe (ou, avec `plunge run`, d'identifiants enregistrés dans le Keychain de macOS) directement dans le champ. Ce qui se trouve dans un champ de mot de passe reste caché à l'agent. Si la page affiche un mot de passe en clair (bouton « afficher le mot de passe »), plunge masque le champ et ne prend aucune image tant qu'il reconnaît le champ.

  <details><summary>En savoir plus</summary>

  Un code à usage unique va le plus souvent dans un champ ordinaire ; là, le serveur MCP masque la valeur partout où il la reconnaît dans ce qu'il renvoie à l'agent, y compris quand la page l'affiche en morceaux. Il masque aussi les parties d'une adresse web (URL) qui ressemblent à une clé de réinitialisation de mot de passe, à un code à usage unique ou à un jeton. Cela dépend de ce que plunge sait reconnaître ; ce n'est pas une promesse. Ne sont pas couverts : les valeurs de moins de 4 caractères qu'une page répète, une valeur que la page affiche sous une autre forme, une capture d'écran prise une fois que la page a changé et que le champ rempli a disparu, les champs ordinaires lus après un redémarrage de plunge ou après son passage à une nouvelle version, ou avec `plunge tree` dans un shell, et un agent qui cherche délibérément à deviner une valeur, par exemple en la comparant à une liste.

  </details>

- **La personne passe d'abord.** Toute action au clavier ou à la souris dans l'application que plunge pilote (dans un navigateur : dans la fenêtre où il travaille) le fait attendre (jusqu'à 10 s, puis il s'arrête). Avant d'envoyer des frappes ou d'utiliser la vraie souris, il attend de la même façon que vous fassiez une pause, quelle que soit l'application. <kbd>Esc</kbd> deux fois arrête l'exécution en cours.

Ce contre quoi plunge ne protège pas : un autre programme local qui peut déjà envoyer des événements de type matériel ou utiliser l'accessibilité sur votre Mac, un programme capable de faire exécuter quelque chose à votre terminal (par exemple en écrivant dans les fichiers de démarrage de votre shell ou dans un dossier de votre `PATH`), un programme qui lance lui-même votre agent et lui donne ses propres instructions (la signature indique à plunge de quel agent il s'agit, pas qui l'a lancé), ou quiconque définit les variables d'environnement de plunge ou modifie ses fichiers dans `~/.config/plunge` (dans un build sans hardened runtime, comme celui de `cargo install`, les hooks de test `PLUNGE_CONFIRM_CMD` et `PLUNGE_SECRET_CMD` répondent à ses questions par une commande shell, y compris par un oui à continuer dans un onglet, et `PLUNGE_ALLOW_UNSIGNED_SECRET` lui permet de demander des secrets dans des applications dont il ne peut pas vérifier la signature).

<details><summary>En savoir plus</summary>

Une image de l'écran passe un instant par un fichier de ce dossier, où un autre de vos programmes pourrait la lire. Un autre programme peut aussi se faire passer pour `plunge serve` et recevoir la tâche que vous confiez à `plunge run` (`--local` n'utilise pas le serveur). Il peut aussi dessiner sa propre fenêtre par-dessus la question de plunge, comme par-dessus n'importe quelle fenêtre sur un Mac ; si une question vous paraît étrange ou demande plus qu'un clic, appuyez sur Deny. Il en va de même pour un agent qui peut exécuter des commandes shell : il peut appeler `plunge act --yes` ou appuyer sur des touches autrement ; limitez donc aussi ses permissions shell.

</details>

## L'agent plunge (facultatif)

`plunge run --app Safari "search for running shoes and open the first result"` pilote une application avec sa propre boucle de modèle, sans client MCP. Il communique avec une API Responses compatible OpenAI :

```sh
export PLUNGE_BASE_URL=https://api.openai.com/v1
export PLUNGE_MODEL=YOUR_MODEL
export PLUNGE_API_KEY=YOUR_KEY
```

Vous pouvez aussi mettre ces trois mêmes valeurs dans les fichiers `base_url`, `model` et `api_key` de `~/.config/plunge` (et exécuter `chmod 600` sur les trois). Ce serveur reçoit le texte de l'application que vous nommez, et une image quand le texte ne montre presque rien ; plunge affiche donc le nom du serveur au démarrage.

Les endpoints Azure OpenAI reçoivent l'en-tête `api-key` ; les autres reçoivent `Authorization: Bearer`. Une fois un modèle configuré, `plunge doctor --all` lui envoie aussi trois courts prompts de test.

## Plunge.app et identifiants enregistrés

`plunge allow` et les identifiants du Keychain (`plunge keychain add SITE ACCOUNT`) supposent que plunge se trouve dans un bundle d'application signé, `~/Applications/Plunge.app`, afin que macOS conserve ses permissions et son accès au Keychain d'une recompilation à l'autre. Les fichiers du bundle sont dans `macos/` ; le groupe d'accès au Keychain dans `src/keychain.rs` appartient à l'équipe Apple de l'auteur d'origine : pour utiliser des identifiants enregistrés, il faut donc changer le Team ID à la fois dans `src/keychain.rs` et dans `macos/plunge.entitlements`, puis signer le bundle avec votre propre équipe, le hardened runtime et un profil de provisionnement. Seuls `plunge run`, `plunge listen` et `plunge serve` remplissent les identifiants enregistrés, pas le serveur MCP, et seulement tant que la variable d'environnement `PLUNGE_BASE_URL` n'est pas définie (utilisez plutôt `~/.config/plunge/base_url`). La question Touch ID nomme le site, l'identifiant et le serveur de modèle. Tout le reste fonctionne avec le binaire seul, via `plunge mcp --here`.

## Limites

- macOS uniquement.
- Les applications qui exposent peu de choses via l'accessibilité (jeux, éditeurs basés sur un canvas, certains lecteurs vidéo) doivent passer par les captures d'écran, un mode qui reste basique.
- Les frappes au clavier (`press`, `write`), les boîtes de dialogue de fichiers et la vraie souris ne fonctionnent que lorsque l'application est au premier plan. En arrière-plan, `type` remplit un champ et `click` actionne les boutons, les liens et les éléments de menu.
- plunge utilise quelques fonctions de macOS qu'Apple ne documente pas (pour associer les fenêtres à leurs éléments, pour lire les fenêtres des autres Spaces, pour voir quel programme détient la permission, pour lancer un programme sans lui prêter cette permission, et pour vérifier que sa fenêtre de question est bien celle de plunge). Un macOS ultérieur peut les supprimer ; ces parties feront alors moins de choses ou le diront, et plunge ne prendra toujours pas le premier plan. S'il ne peut plus voir qui détient la permission, seul votre clic compte, mais une copie compilée avec cargo n'est alors plus refusée : n'activez donc pas une telle copie.
- La vérification des étapes risquées repose sur des listes de mots et quelques règles fixes, pas sur une compréhension de la page.
- On ne peut répondre à la question de plunge qu'avec une souris ou un trackpad, pas au clavier ni avec VoiceOver. Nous n'avons essayé ni Contrôle vocal, ni Contrôle de sélection, ni un Mac contrôlé à distance. Si vous ne pouvez pas cliquer, lancez plunge avec `PLUNGE_CONFIRM=caller` et dites à votre agent de vous demander dans la discussion avant les étapes risquées ; plunge s'en remet alors à l'agent.

## <a id="questions"></a>Questions

**Des données quittent-elles mon Mac ?** Via MCP, plunge lui-même ne se connecte à rien, ne garde aucune trace de ce qu'il a lu et ne demande ni compte ni clé d'API. Ce qu'il lit va à l'agent qui l'a demandé, et cet agent l'envoie à son propre fournisseur de modèle. Il peut lire toute application ouverte, y compris vos e-mails et vos messages, sans vous demander votre accord au préalable, sauf celles que vous nommez dans [`PLUNGE_NOT_IN`](#safety). Seuls `plunge run`, `listen`, `serve`, `bench` et `doctor --all` contactent une API de modèle, celle que vous avez configurée. `hear` et `plunge listen` transforment votre voix en texte sur votre Mac et n'envoient le son nulle part ; si macOS ne sait pas le faire pour votre langue, ils le disent. Le texte va à l'agent, comme ce que vous tapez.

**Qu'est-ce que j'autorise en activant Accessibilité ?** macOS donne cette permission au programme qui lance plunge ; tout ce qui s'exécute d'autre dans ce programme peut donc aussi contrôler votre Mac, y compris ce qu'un autre programme lui a fait exécuter. Si c'est trop pour votre terminal de tous les jours, faites tourner votre agent dans une deuxième application de terminal et n'activez que celle-là. Claude Desktop est un cas à part : il lance plunge comme un programme indépendant ; vous n'activez donc que `plunge`, et il faudra peut-être le refaire après une mise à jour. Ce n'est pas une permission plus étroite : à partir de là, n'importe quel programme de ce Mac peut lancer plunge et, grâce à lui, lire vos applications ouvertes et effectuer des étapes que plunge ne juge pas risquées. Les étapes risquées exigent toujours votre clic, sauf si vous avez laissé plunge continuer sans lui ([en savoir plus](#safety)).

**Quelle différence avec Playwright ou AppleScript ?** Playwright lance normalement son propre navigateur, avec un profil séparé ; plunge travaille dans les applications que vous avez déjà ouvertes, avec vos comptes déjà connectés, qu'il s'agisse de navigateurs ou non. AppleScript peut aussi actionner des boutons, mais l'auteur du script doit savoir comment une fenêtre est construite ; plunge donne à l'agent une liste numérotée de ce qui s'y trouve.

**Quelle différence avec l'utilisation de l'ordinateur intégrée à Claude Code ?** Claude Code a son propre [computer use](https://code.claude.com/docs/en/computer-use). D'après sa documentation de décembre 2026, il regarde des captures d'écran, vous demande l'autorisation une fois par application et par session, ne fait que consulter les navigateurs, ne laisse qu'une session à la fois utiliser le Mac et exige un abonnement Claude. plunge lit les applications sous forme de texte : la plupart des étapes n'ont besoin ni d'image ni de la permission d'enregistrement de l'écran ; il travaille aussi dans votre navigateur, dans un onglet à lui ; plusieurs agents peuvent se relayer ; il fonctionne avec n'importe quel client MCP ; et il demande avant les étapes risquées, pas une fois par application. L'outil intégré est un meilleur choix pour les jeux, les zones de dessin et les autres applications qui affichent peu de texte, et il vient d'Anthropic.

**Comment le mettre à jour ?** Lancez `brew upgrade plunge`, ou relancez la ligne `curl`, ou relancez la commande de la section [Compiler plunge vous-même](#build) avec `--force` et le tag le plus récent. À partir de la version 0.1.3, un plunge en cours d'exécution continue de lui-même avec la nouvelle version ; il le fait au prochain appel. Un **Continuer dans l'onglet** sur lequel vous aviez cliqué prend alors fin, et une page qu'il avait ouverte reste dans son onglet, mais plunge ne la considère plus comme la sienne. Quand il ne le peut pas (parce qu'il masque encore une valeur que vous avez saisie, ou dans Claude Desktop), il le dit, et vous redémarrez votre agent.

<details><summary>En savoir plus</summary>

Avec une version antérieure à 0.1.3, redémarrez toujours votre agent. Dans Claude Desktop, macOS redemande généralement la permission après une mise à jour : retirez l'ancien `plunge` de la liste avec **−** et activez le nouveau. Si vous changez de mode d'installation, supprimez l'ancienne copie, car votre agent lance le fichier qu'on lui a donné : exécutez `claude mcp remove plunge`, puis refaites l'étape 3. `plunge doctor` nomme les copies d'une autre version qu'il trouve.

</details>

<a id="remove"></a>**Comment le supprimer ?** Retirez-le de votre agent (`claude mcp remove plunge`, `codex mcp remove plunge`, ou supprimez l'entrée JSON), puis lancez `brew uninstall plunge` (ou `rm ~/.local/bin/plunge` si vous avez utilisé les lignes `curl`, ou `cargo uninstall plunge`), et désactivez le programme sur la page de l'étape 2 (elle s'ouvre avec `open "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility"`) et, si vous l'y aviez activé, dans « Enregistrement de l’écran et des sons du système ». Ce qui peut rester : le dossier `~/.config/plunge`, la ligne avec `PATH` dans `~/.zshrc` et, si vous l'avez compilé, `~/Applications/Plunge.app` (supprimez d'abord les identifiants enregistrés avec `plunge keychain forget SITE`). Un `plunge` qui reste dans la liste de la page des permissions peut en être retiré avec **−**.

## Crédits

- La tâche de benchmark et les identifiants `FixtureApp` utilisés par `plunge bench` viennent de [Freefall](https://github.com/walidboulanouar/freefall) (MIT), par rapport auquel plunge a été mesuré.
- La recherche de fenêtres sur d'autres Spaces utilise la technique privée `_AXUIElementCreateWithRemoteToken` popularisée par [alt-tab-macos](https://github.com/lwouis/alt-tab-macos) ; aucun code n'en a été repris.
- La comparaison de tokens et de vitesse dans `bench/agents` exécute aussi [DeskDive](https://github.com/lymvista/DeskDive).

## Licence

MIT ou Apache-2.0, à votre choix.
