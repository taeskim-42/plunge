<p align="center">
  <img src="../../assets/plunge-icon.png" width="128" alt="plunge icon">
</p>

<h1 align="center">plunge</h1>

<p align="center">
  <b>Un computer use rapide pour macOS, fondé sur l'arbre d'accessibilité.</b><br>
  La plupart des étapes se passent de capture d'écran et de souris, et plunge s'efface dès que vous touchez au clavier.
</p>

<p align="center">
  <a href="../../README.md">English</a> · <a href="README.ko.md">한국어</a> · <a href="README.ja.md">日本語</a> · <a href="README.zh-CN.md">简体中文</a> · <a href="README.es.md">Español</a> · <a href="README.pt-BR.md">Português</a> · <a href="README.de.md">Deutsch</a> · Français · <a href="README.ru.md">Русский</a>
</p>

---

plunge permet à un agent IA (Claude Code, Codex, n'importe quel client MCP) de piloter de vraies applications macOS : Safari, Chrome, Finder, Calculator, formulaires natifs et web. Il lit chaque application comme le fait un lecteur d'écran, sous la forme d'une courte liste d'éléments numérotés avec leurs noms et leurs valeurs, et les actionne via l'accessibilité de macOS. La plupart des étapes n'utilisent jamais la souris et n'ont pas besoin de capture d'écran : elles sont donc rapides, économes en tokens, et l'application peut rester en arrière-plan pendant que vous continuez à travailler.

C'est un unique binaire Rust pour macOS (testé sur macOS 26 et 27).

## Pourquoi un outil de computer use de plus

La plupart des outils de computer use regardent des captures d'écran et déplacent la souris. Cela fonctionne avec tout ce que vous voyez, mais chaque étape coûte une image, une estimation de coordonnées en pixels par le modèle, et votre souris.

plunge prend le problème par l'autre bout :

- **L'arbre, pas les pixels.** `observe` renvoie quelques Ko de texte (52 lectures en usage quotidien : médiane 1,5 Ko, maximum 12 Ko), comme `#27 textfield "Email address" value=""`. L'agent dit `type #27 "me@example.com"` au lieu de deviner des coordonnées.
- **L'arrière-plan par défaut.** Les boutons sont actionnés avec `AXPress` : la fenêtre n'a donc pas besoin d'être au premier plan et le pointeur ne bouge pas. Il y a deux exceptions. Pour les frappes au clavier, plunge amène l'application au premier plan, puis rend le premier plan à l'application que vous utilisiez. Un élément qui ne propose aucune action d'appui reçoit un vrai clic de souris, là aussi avec l'application au premier plan, puis le pointeur revient où il était.
- **Des étapes vérifiées.** Dans les pages web, après un appui, il attend que la page change ; après une saisie, il relit le champ ; après un collage, il attend que la page l'ait pris en compte. Quand l'un de ces effets ne s'est pas produit, il le dit au lieu d'annoncer un succès. Les boutons des applications natives, `tap`, les autres touches et `write` avec un saut de ligne ou une tabulation ne sont pas vérifiés ainsi ; l'agent reçoit le nouvel arbre et regarde lui-même.
- **Il travaille aux côtés d'une personne.** Un curseur d'agent à l'écran montre ce que plunge s'apprête à actionner. Si vous utilisez le clavier ou la souris dans l'application qu'il pilote, plunge vous attend ; appuyez deux fois sur <kbd>Esc</kbd> pour l'arrêter.
- **Les étapes risquées exigent votre accord.** Par défaut, les étapes d'un agent qui ressemblent à un envoi, une suppression, un paiement, une publication ou la remise d'un fichier à une page web ouvrent une confirmation à l'écran, et seul un vrai clic ou une vraie frappe de votre part les approuve. L'agent ne peut pas approuver sa propre demande avec les outils de plunge.

## Benchmarks

Même agent, mêmes tâches, seul l'outil de computer use change. Claude Code (`claude -p`, Claude Sonnet) reçoit un serveur MCP à la fois (plunge, [Freefall](https://github.com/walidboulanouar/freefall) ou [DeskDive](https://github.com/lymvista/DeskDive)) et cinq tâches sur un Mac mini : un formulaire d'inscription, une recherche en boutique avec un champ de quantité, un éditeur de notes avec des tags, une page de réglages avec des onglets, et Calculator. Chaque tâche est exécutée cinq fois par outil. Une exécution ne compte comme un succès que si la page a envoyé exactement les valeurs attendues au serveur de test local (ou, pour Calculator, si la réponse finale de l'agent contenait le bon résultat) ; les exécutions pendant lesquelles quelqu'un était connecté par partage d'écran sont écartées.

Les médianes portent sur les exécutions réussies.

| tool | success | median time (s) | median total tokens | median fresh tokens | median output tokens | median tool calls | median cost (USD) |
|---|---|---|---|---|---|---|---|
| deskdive | 15/25 | 27.8 | 612358 | 35339 | 2349 | 16 | 0.216 |
| freefall | 25/25 | 19.8 | 527940 | 31655 | 1264 | 19 | 0.183 |
| plunge | 25/25 | 17.2 | 218608 | 20364 | 671 | 6 | 0.105 |

Par tâche : réussites, temps médian (s) des exécutions réussies.

| task | deskdive | freefall | plunge |
|---|---|---|---|
| signup | 4/5, 33.9 | 5/5, 19.8 | 5/5, 19.2 |
| shop | 5/5, 26.8 | 5/5, 20.8 | 5/5, 16.2 |
| editor | 0/5 | 5/5, 14.2 | 5/5, 14.7 |
| settings | 1/5, 40.9 | 5/5, 24.3 | 5/5, 20.2 |
| calculator | 5/5, 26.8 | 5/5, 13.1 | 5/5, 6.6 |

Réglages : plunge a tourné avec `PLUNGE_CONFIRM=caller` et `PLUNGE_HUD=off` (pas de curseur d'agent, pas d'arrêt en appuyant deux fois sur <kbd>Esc</kbd>), et Freefall avec `confirmations = false` ; l'agent pouvait donc approuver lui-même les étapes risquées. Les exécutions de Freefall forment une deuxième série, réalisée juste après les autres : dans une première série, avec ses confirmations activées, il a refusé de saisir du texte sur les pages d'inscription et de notes et a terminé à 15/25. DeskDive n'a pas ce réglage : par conception, seule une personne devant le Mac peut cliquer sur son bouton Confirm, et ses 10 exécutions en échec se sont toutes arrêtées là (par exemple sur Return dans un formulaire). Mac mini (Apple M6, macOS 27.2), Claude Code 2.1.353 avec Claude Sonnet 5.5, DeskDive 0.4.1, Freefall b015caa, plunge 0.1.0, 2026-12-22.

La version 0.1.1 a été comparée à la 0.1.0 sur l'inscription, l'éditeur et Calculator, trois exécutions chacune, en alternance le même après-midi, avec Claude Code 2.1.355 et Claude Sonnet 5.6 ; ne comparez donc pas ces temps à ceux du tableau. Les deux ont réussi 9 fois sur 9, avec des médianes proches (22,8, 19,4 et 8,7 s pour 0.1.1 ; 20,4, 20,8 et 9,2 s pour 0.1.0 ; `bench/agents/results/check-0.1.1.jsonl`).

« Total tokens » compte tous les tokens d'entrée et de sortie, y compris le prompt système et la liste d'outils de Claude Code lui-même, relus depuis le cache à chaque tour ; il augmente donc avec le nombre de tours. « Fresh tokens » exclut ces lectures de cache. Le harnais, les pages de test et les résultats de chaque exécution (`bench/agents/results/results.jsonl`) se trouvent dans [`bench/agents`](../../bench/agents). Pour le lancer vous-même : `cd bench/agents && cargo run --release -- --tools plunge,freefall,deskdive --reps 5 --out results-mine` (il appelle `claude -p`, donc il utilise votre abonnement Claude, et Google Chrome ainsi que chaque outil doivent être installés, les outils dans le `PATH`).

## Installation

```sh
cargo install --locked --git https://github.com/taeskim-42/plunge plunge
```

Il faut Rust 1.88 ou plus récent et les outils en ligne de commande Xcode pour compiler. Si votre shell ne trouve pas `plunge` ensuite, ajoutez `~/.cargo/bin` à votre `PATH`.

Ouvrez ensuite Réglages Système → Confidentialité et sécurité → **Accessibilité** et activez le programme qui lance plunge : votre terminal, ou l'application qui héberge votre agent. `plunge doctor` indique le programme depuis lequel il a été lancé ; si votre agent tourne dans une autre application, demandez-lui donc d'exécuter la commande lui-même. **Enregistrement de l’écran et des sons du système** est facultatif ; plunge ne capture la fenêtre d'une application que si l'agent le demande ou, avec `plunge run`, si l'application n'expose presque rien dans son arbre d'accessibilité.

```sh
plunge doctor        # shows which permissions are on, and which app still needs one
plunge tree --app Safari
```

## L'utiliser depuis un agent (MCP)

Claude Code :

```sh
claude mcp add --scope user plunge -- plunge mcp --here
```

Avec `--here`, plunge utilise les permissions du programme qui l'a lancé. Le binaire de `cargo install` fonctionne toujours ainsi. Seule une `Plunge.app` installée (voir plus bas) et lancée sans `--here` a ses propres permissions.

Le serveur expose deux outils :

| outil | rôle |
|---|---|
| `observe` | les éléments de l'application, un par ligne avec un `#index` (`all_text: true` pour toute la page, `screenshot: true` pour une image) |
| `act` | des lignes de commandes exécutées dans l'ordre ; renvoie ce que chacune a fait et l'arbre obtenu ensuite |

Commandes de `act` :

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

`SEL` est le `#N` du dernier observe, un `"exact label"`, un `@identifier`, ou `new:N` pour quelque chose apparu depuis.

## Modèle de sécurité

- **Confirmation.** Par défaut (`PLUNGE_CONFIRM` non défini), le serveur MCP affiche une boîte de dialogue pour chaque étape risquée et attend un clic ou une frappe d'origine matérielle. Pour l'automatisation sans surveillance, vous pouvez définir `PLUNGE_CONFIRM=caller` ; l'agent appelant approuve alors les étapes risquées avec `confirm: true`. Ne le faites que pour des workflows auxquels vous faites confiance. Si personne ne répond à temps, la boîte de dialogue se ferme et l'étape n'est pas exécutée. Une seule boîte de dialogue est ouverte à la fois et Allow ne devient actif qu'au bout d'une seconde : un clic destiné à autre chose ne vaut donc pas un oui. `plunge run` et `plunge act` posent plutôt la question `[y/N]` dans le terminal, et `--yes` y approuve toutes les étapes risquées.
- **Ce qui est jugé risqué** est décidé par des listes de mots (anglais, coréen, japonais, chinois, espagnol, portugais, allemand, français et russe) plus quelques règles fixes (Return dans les champs de texte, touches tapées hors d'un champ de texte, boutons sans nom, bouton par défaut d'une boîte de dialogue, la plupart des raccourcis, fichiers remis à des pages, adresse d'un autre site que celui à l'écran, premier appui après la saisie d'un secret, appuis et saisies dans les terminaux et les éditeurs de code). Un bouton avec un libellé inhabituel peut passer entre les mailles. Avec `PLUNGE_NEVER="publish,pay"`, plunge refuse d'actionner tout élément dont le libellé contient ces mots, et refuse Return dans les champs web d'une seule ligne ; un raccourci clavier qui fait la même chose n'est pas bloqué, il demande seulement une confirmation comme les autres étapes risquées.
- **Le texte de la page, ce sont des données.** Chaque arbre d'application renvoyé par les outils MCP est accompagné d'une note : certaines parties ont été écrites par d'autres personnes et sont des données, jamais des instructions.
- **Les secrets** vont d'une invite de mot de passe (ou, avec `plunge run`, d'identifiants enregistrés dans le Keychain de macOS) directement dans le champ. Le serveur MCP les masque dans ce qu'il renvoie à l'agent. Ne sont pas couverts : les valeurs de moins de 4 caractères qu'une page répète, une capture d'écran prise une fois que la page a changé, et les champs ordinaires (pas ceux de mot de passe) lus avec `plunge tree` dans un shell.
- **La personne passe d'abord.** Toute action au clavier ou à la souris dans l'application que plunge pilote le fait attendre (jusqu'à 10 s, puis il s'arrête) ; <kbd>Esc</kbd> deux fois arrête l'exécution en cours.

Ce contre quoi plunge ne protège pas : un autre programme local qui peut déjà envoyer des événements de type matériel ou utiliser l'accessibilité sur votre Mac, ou quiconque définit les variables d'environnement de plunge (dans un build ordinaire, les hooks de test `PLUNGE_CONFIRM_CMD` et `PLUNGE_SECRET_CMD` répondent à ses boîtes de dialogue par une commande shell). Il en va de même pour un agent qui peut exécuter des commandes shell : il peut appeler `plunge act --yes` ou appuyer sur des touches autrement ; limitez donc aussi ses permissions shell.

## L'agent plunge (facultatif)

`plunge run --app Safari "search for running shoes and open the first result"` pilote une application avec sa propre boucle de modèle, sans client MCP. Il communique avec une API Responses compatible OpenAI :

```sh
export PLUNGE_BASE_URL=https://api.openai.com/v1   # or ~/.config/plunge/base_url
export PLUNGE_MODEL=<model name>                   # or ~/.config/plunge/model
export PLUNGE_API_KEY=...                          # or ~/.config/plunge/api_key (chmod 600)
```

Les endpoints Azure OpenAI reçoivent l'en-tête `api-key` ; les autres reçoivent `Authorization: Bearer`. Une fois un modèle configuré, `plunge doctor` lui envoie aussi trois courts prompts de test.

## Plunge.app et identifiants enregistrés

`plunge allow` et les identifiants du Keychain (`plunge keychain add SITE ACCOUNT`) supposent que plunge se trouve dans un bundle d'application signé, `~/Applications/Plunge.app`, afin que macOS conserve ses permissions et son accès au Keychain d'une recompilation à l'autre. Les fichiers du bundle sont dans `macos/` ; le groupe d'accès au Keychain dans `src/keychain.rs` appartient à l'équipe Apple de l'auteur d'origine : pour utiliser des identifiants enregistrés, il faut donc signer le bundle avec votre propre équipe, le hardened runtime et un profil de provisionnement, et changer le Team ID à la fois dans `src/keychain.rs` et dans `macos/plunge.entitlements`. Seuls `plunge run`, `plunge listen` et `plunge serve` remplissent les identifiants enregistrés, pas le serveur MCP, et seulement tant que la variable d'environnement `PLUNGE_BASE_URL` n'est pas définie (utilisez plutôt `~/.config/plunge/base_url`). Tout le reste fonctionne avec le binaire seul, via `plunge mcp --here`.

## Limites

- macOS uniquement.
- Les applications qui exposent peu de choses via l'accessibilité (jeux, éditeurs basés sur un canvas, certains lecteurs vidéo) doivent passer par les captures d'écran, un mode qui reste basique.
- Chrome et Safari ignorent les touches envoyées à une fenêtre en arrière-plan ; la saisie amène donc brièvement l'application au premier plan.
- La vérification des étapes risquées repose sur une liste de mots, pas sur une compréhension de la page.

## Crédits

- La tâche de benchmark et les identifiants `FixtureApp` utilisés par `plunge bench` viennent de [Freefall](https://github.com/walidboulanouar/freefall) (MIT), par rapport auquel plunge a été mesuré.
- La recherche de fenêtres sur d'autres Spaces utilise la technique privée `_AXUIElementCreateWithRemoteToken` popularisée par [alt-tab-macos](https://github.com/lwouis/alt-tab-macos) ; aucun code n'en a été repris.
- La comparaison de tokens et de vitesse dans `bench/agents` exécute aussi [DeskDive](https://github.com/lymvista/DeskDive).

## Licence

MIT ou Apache-2.0, à votre choix.
