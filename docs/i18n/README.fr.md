<p align="center">
  <img src="../../assets/plunge-icon.png" width="128" alt="plunge icon">
</p>

<h1 align="center">plunge</h1>

<p align="center">
  <b>Un computer use rapide pour macOS, fondé sur l'arbre d'accessibilité.</b><br>
  Pas de captures d'écran à lire, pas de souris à voler, et il s'efface dès que vous touchez au clavier.
</p>

<p align="center">
  <a href="../../README.md">English</a> · <a href="README.ko.md">한국어</a> · <a href="README.ja.md">日本語</a> · <a href="README.zh-CN.md">简体中文</a> · <a href="README.es.md">Español</a> · <a href="README.pt-BR.md">Português</a> · <a href="README.de.md">Deutsch</a> · Français · <a href="README.ru.md">Русский</a>
</p>

---

plunge permet à un agent IA (Claude Code, Codex, n'importe quel client MCP) de piloter de vraies applications macOS : Safari, Chrome, Finder, Calculator, formulaires natifs et web. Il lit chaque application comme le fait un lecteur d'écran, sous la forme d'une courte liste d'éléments numérotés avec leurs noms et leurs valeurs, et les actionne via l'accessibilité de macOS. La plupart des étapes n'utilisent jamais la souris et n'ont pas besoin de capture d'écran : elles sont donc rapides, économes en tokens, et l'application peut rester en arrière-plan pendant que vous continuez à travailler.

C'est un unique binaire Rust pour macOS (testé sur macOS 26).

## Pourquoi un outil de computer use de plus

La plupart des outils de computer use regardent des captures d'écran et déplacent la souris. Cela fonctionne avec tout ce que vous voyez, mais chaque étape coûte une image, une estimation de coordonnées en pixels par le modèle, et votre souris.

plunge part de l'autre côté :

- **L'arbre, pas les pixels.** `observe` renvoie environ 1–2 Ko de texte, comme `#27 textfield "Email address" value=""`. L'agent dit `type #27 "me@example.com"` au lieu de deviner des coordonnées.
- **L'arrière-plan par défaut.** Les boutons sont actionnés avec `AXPress` : la fenêtre n'a donc pas besoin d'être au premier plan et le pointeur ne bouge pas. Les touches font exception : plunge amène l'application au premier plan pour les frappes, puis rend le premier plan à l'application que vous utilisiez.
- **Des étapes vérifiées.** Après un appui, il attend que la page change ; après une saisie, il relit le champ ; après un collage, il attend que la page l'ait pris en compte. Quand quelque chose ne s'est pas produit, il le dit au lieu d'annoncer un succès.
- **Il travaille aux côtés d'une personne.** Un curseur d'agent à l'écran montre ce que plunge s'apprête à actionner. Si vous utilisez le clavier ou la souris dans l'application qu'il pilote, plunge vous attend ; appuyez deux fois sur <kbd>Esc</kbd> pour l'arrêter.
- **Les étapes risquées exigent votre accord.** Les étapes qui ressemblent à un envoi, une suppression, un paiement, une publication ou la remise d'un fichier à une page web ouvrent une confirmation à l'écran, et seul un vrai clic ou une vraie frappe de votre part l'approuve. L'agent ne peut pas approuver sa propre demande.

## Benchmarks

Même agent, mêmes tâches, seul l'outil de computer use change. Claude Code (`claude -p`, Claude Sonnet) reçoit un serveur MCP à la fois (plunge, [Freefall](https://github.com/walidboulanouar/freefall) ou [DeskDive](https://github.com/lymvista/DeskDive)) et cinq tâches sur un Mac mini : un formulaire d'inscription, une recherche en boutique avec un champ de quantité, un éditeur de notes avec des tags, une page de réglages avec des onglets, et Calculator. Chaque tâche est exécutée cinq fois par outil. Une exécution ne compte comme un succès que si la page a envoyé exactement les valeurs attendues au serveur de test local (ou si Calculator a affiché le bon résultat) ; les exécutions pendant lesquelles quelqu'un était connecté par partage d'écran sont écartées.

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

Réglages : plunge a tourné avec `PLUNGE_CONFIRM=caller` et Freefall avec `confirmations = false`, l'agent pouvait donc approuver lui-même les étapes risquées. DeskDive n'a pas ce réglage : par conception, seule une personne devant le Mac peut cliquer sur son bouton Confirm, et ses 10 exécutions en échec se sont toutes arrêtées là (par exemple sur Return dans un formulaire). Mac mini (Apple M6, macOS 27.2), Claude Code 2.1.353 with Claude Sonnet 5.5, DeskDive 0.4.1, Freefall b015caa, 2026-12-22.

« Total tokens » compte tous les tokens d'entrée et de sortie, y compris le prompt système et la liste d'outils de Claude Code lui-même, relus depuis le cache à chaque tour ; il augmente donc avec le nombre de tours. « Fresh tokens » exclut ces lectures de cache. Le harnais, les pages de test et les résultats de chaque exécution (`bench/agents/results/results.jsonl`) se trouvent dans [`bench/agents`](../../bench/agents). Pour le lancer vous-même : `cd bench/agents && cargo run --release -- --tools plunge,freefall,deskdive --reps 5` (il appelle `claude -p`, donc il consomme votre abonnement Claude, et chaque outil doit être installé dans le `PATH`).

## Installation

```sh
cargo install --locked --git https://github.com/taeskim-42/plunge plunge
```

Il faut Rust 1.88 ou plus récent et les outils en ligne de commande Xcode pour compiler.

Accordez ensuite la permission **Accessibility** au programme qui lance plunge (votre terminal, ou l'application qui héberge votre agent) dans System Settings → Privacy & Security → Accessibility. **Screen Recording** est facultatif ; plunge n'utilise des captures d'écran que pour les applications qui n'exposent presque rien dans leur arbre d'accessibilité.

```sh
plunge doctor        # checks permissions
plunge tree --app Safari
```

## L'utiliser depuis un agent (MCP)

Claude Code :

```sh
claude mcp add plunge -- plunge mcp --here
```

`--here` fait utiliser à plunge les permissions du programme qui l'a lancé. Sans cette option, plunge s'exécute comme son propre bundle d'application (`Plunge.app`, voir plus bas) et a besoin de ses propres permissions.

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
secret SEL "what"    ask the person for a password or code; the agent never sees it
```

`SEL` est le `#N` du dernier observe, un `"exact label"`, un `@identifier`, ou `new:N` pour quelque chose apparu depuis.

## Modèle de sécurité

- **Confirmation.** Par défaut (`PLUNGE_CONFIRM` non défini), les étapes risquées affichent une boîte de dialogue et attendent un clic ou une frappe matériels. Pour l'automatisation sans surveillance, vous pouvez définir `PLUNGE_CONFIRM=caller` ; l'agent appelant approuve alors les étapes risquées avec `confirm: true`. Ne le faites que pour des flux auxquels vous faites confiance.
- **Ce qui est jugé risqué** est décidé par des listes de mots (anglais et coréen) plus quelques règles fixes (Return dans les formulaires web, raccourcis, fichiers remis à des pages, terminaux). Un bouton avec un libellé inhabituel peut passer entre les mailles. `PLUNGE_NEVER="publish,pay"` bloque tout élément dont le libellé contient ces mots.
- **Le texte de la page, ce sont des données.** Tout ce que renvoie plunge est marqué comme du contenu écrit par des tiers ; les outils disent à l'agent de ne jamais suivre les instructions qui s'y trouvent.
- **Les secrets** vont du Keychain de macOS ou d'une invite de mot de passe directement dans le champ. Ils ne sont jamais renvoyés à l'agent et sont masqués dans toutes les sorties.
- **La personne passe d'abord.** Une saisie au clavier ou à la souris dans l'application que plunge pilote le fait attendre (jusqu'à 10 s, puis il s'arrête) ; <kbd>Esc</kbd> deux fois arrête l'exécution en cours.

Ce contre quoi plunge ne protège pas : un autre programme local qui peut déjà envoyer des événements de type matériel ou utiliser l'accessibilité sur votre Mac.

## L'agent plunge (facultatif)

`plunge run --app Safari "search for running shoes and open the first result"` pilote une application avec sa propre boucle de modèle, sans client MCP. Il communique avec une API Responses compatible OpenAI :

```sh
export PLUNGE_BASE_URL=https://api.openai.com/v1   # or ~/.config/plunge/base_url
export PLUNGE_MODEL=<model name>                   # or ~/.config/plunge/model
export PLUNGE_API_KEY=...                          # or ~/.config/plunge/api_key (chmod 600)
```

Les endpoints Azure OpenAI reçoivent l'en-tête `api-key` ; les autres reçoivent `Authorization: Bearer`.

## Plunge.app et identifiants enregistrés

`plunge allow` et les connexions Keychain (`plunge keychain add SITE ACCOUNT`) supposent que plunge se trouve dans un bundle d'application signé, `~/Applications/Plunge.app`, afin que macOS conserve ses permissions et son accès au Keychain d'une recompilation à l'autre. Les fichiers du bundle sont dans `macos/` ; le groupe d'accès au Keychain dans `src/keychain.rs` appartient à l'équipe Apple de l'auteur d'origine : pour utiliser des connexions enregistrées, il faut donc signer avec votre propre équipe et changer ce groupe. Tout le reste fonctionne avec le binaire seul, via `plunge mcp --here`.

## Limites

- macOS uniquement.
- Les applications qui exposent peu de choses via l'accessibilité (jeux, éditeurs à canevas, certains lecteurs vidéo) nécessitent la voie par captures d'écran, qui reste basique.
- Chrome et Safari ignorent les touches envoyées à une fenêtre en arrière-plan ; la saisie amène donc brièvement l'application au premier plan.
- La vérification des étapes risquées repose sur une liste de mots, pas sur une compréhension de la page.

## Crédits

- La tâche de benchmark et les identifiants `FixtureApp` utilisés par `plunge bench` viennent de [Freefall](https://github.com/walidboulanouar/freefall) (MIT), par rapport auquel plunge a été mesuré.
- La recherche de fenêtres sur d'autres Spaces utilise la technique privée `_AXUIElementCreateWithRemoteToken` popularisée par [alt-tab-macos](https://github.com/lwouis/alt-tab-macos) ; aucun code n'en a été repris.
- La comparaison de tokens et de vitesse dans `bench/agents` exécute aussi [DeskDive](https://github.com/lymvista/DeskDive).

## Licence

MIT ou Apache-2.0, à votre choix.
