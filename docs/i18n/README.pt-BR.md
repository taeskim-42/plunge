<p align="center">
  <img src="../../assets/plunge-icon.png" width="128" alt="plunge icon">
</p>

<h1 align="center">plunge</h1>

<p align="center">
  <b>Computer use rápido para macOS, baseado na árvore de acessibilidade.</b><br>
  A maioria dos passos não precisa de screenshot nem encosta no seu mouse, e o plunge sai da frente quando você encosta no teclado.
</p>

<p align="center">
  <a href="../../README.md">English</a> · <a href="README.ko.md">한국어</a> · <a href="README.ja.md">日本語</a> · <a href="README.zh-CN.md">简体中文</a> · <a href="README.es.md">Español</a> · Português · <a href="README.de.md">Deutsch</a> · <a href="README.fr.md">Français</a> · <a href="README.ru.md">Русский</a>
</p>

---

O plunge permite que um agente de IA (Claude Code, Codex, qualquer cliente MCP) opere apps reais do macOS: Safari, Chrome, Finder, Calculator, formulários nativos e da web. Ele lê cada app como um leitor de tela faz, como uma lista curta de elementos numerados com seus nomes e valores, e os aciona pela acessibilidade do macOS. A maioria dos passos nunca encosta no mouse nem precisa de screenshot, então são rápidos, gastam poucos tokens e o app pode ficar em segundo plano enquanto você continua trabalhando.

É um único binário Rust para macOS (testado no macOS 26 e 27).

## Por que mais uma ferramenta de computer use

A maioria das ferramentas de computer use olha screenshots e move o mouse. Isso funciona com tudo que você consegue ver, mas cada passo custa uma imagem, um palpite do modelo sobre coordenadas de pixel e o seu mouse.

O plunge parte do outro lado:

- **A árvore, não os pixels.** `observe` devolve alguns KB de texto (52 leituras no uso diário: mediana 1,5 KB, máximo 12 KB), como `#27 textfield "Email address" value=""`. O agente diz `type #27 "me@example.com"` em vez de chutar coordenadas.
- **Segundo plano por padrão.** Os botões são acionados com `AXPress`, então a janela não precisa estar na frente e o ponteiro não se move. Há duas exceções. Para os toques de tecla, o plunge traz o app para a frente e depois devolve o primeiro plano ao app que você estava usando. Um elemento que não oferece nenhuma ação de acionamento recebe um clique real do mouse, também com o app na frente, e depois o ponteiro volta para onde estava.
- **Passos verificados.** Em páginas web, depois de acionar um elemento, o plunge espera a página mudar; depois de digitar, relê o campo; depois de colar, espera a página aceitar o conteúdo. Quando alguma dessas coisas não acontece, o plunge avisa em vez de relatar sucesso. Botões de apps nativos, `tap`, outras teclas e `write` com quebra de linha ou tabulação não são verificados assim; o agente recebe a nova árvore e confere por conta própria.
- **Trabalha ao lado de uma pessoa.** Um cursor de agente na tela mostra o que o plunge está prestes a acionar. Se você usar o teclado ou o mouse no app que ele está controlando, o plunge espera por você; pressione <kbd>Esc</kbd> duas vezes para interrompê-lo.
- **Passos arriscados dependem de você.** Por padrão, os passos de um agente que parecem enviar, apagar, pagar, publicar ou entregar um arquivo a uma página web abrem uma confirmação na tela, e só um clique ou toque de tecla real seu a aprova. O agente não consegue aprovar o próprio pedido pelas ferramentas do plunge.

## Benchmarks

Mesmo agente, mesmas tarefas; só a ferramenta de computer use muda. O Claude Code (`claude -p`, Claude Sonnet) recebe um servidor MCP por vez (plunge, [Freefall](https://github.com/walidboulanouar/freefall) ou [DeskDive](https://github.com/lymvista/DeskDive)) e cinco tarefas em um Mac mini: um formulário de cadastro, uma busca em loja com campo de quantidade, um editor de notas com tags, uma página de configurações com abas e o Calculator. Cada tarefa roda cinco vezes por ferramenta. Uma execução só conta como sucesso se a página enviou exatamente os valores esperados ao servidor de teste local (ou, no caso do Calculator, se a resposta final do agente continha o resultado certo); execuções em que alguém estava conectado por compartilhamento de tela ficam de fora.

As medianas consideram apenas as execuções com sucesso.

| tool | success | median time (s) | median total tokens | median fresh tokens | median output tokens | median tool calls | median cost (USD) |
|---|---|---|---|---|---|---|---|
| deskdive | 15/25 | 27.8 | 612358 | 35339 | 2349 | 16 | 0.216 |
| freefall | 25/25 | 19.8 | 527940 | 31655 | 1264 | 19 | 0.183 |
| plunge | 25/25 | 17.2 | 218608 | 20364 | 671 | 6 | 0.105 |

Por tarefa: sucessos, tempo mediano (s) das execuções com sucesso.

| task | deskdive | freefall | plunge |
|---|---|---|---|
| signup | 4/5, 33.9 | 5/5, 19.8 | 5/5, 19.2 |
| shop | 5/5, 26.8 | 5/5, 20.8 | 5/5, 16.2 |
| editor | 0/5 | 5/5, 14.2 | 5/5, 14.7 |
| settings | 1/5, 40.9 | 5/5, 24.3 | 5/5, 20.2 |
| calculator | 5/5, 26.8 | 5/5, 13.1 | 5/5, 6.6 |

Configuração: o plunge rodou com `PLUNGE_CONFIRM=caller` e `PLUNGE_HUD=off` (sem cursor de agente e sem a opção de interrompê-lo pressionando <kbd>Esc</kbd> duas vezes), e o Freefall com `confirmations = false`, então o próprio agente podia aprovar passos arriscados. As execuções do Freefall são de uma segunda rodada, feita logo depois das demais: em uma primeira rodada, com as confirmações ativadas, ele se recusou a digitar nas páginas de cadastro e de notas e terminou com 15/25. O DeskDive não tem essa opção: por design, só uma pessoa diante do Mac pode apertar o botão Confirm, e todas as suas 10 execuções com falha pararam ali (por exemplo, ao pressionar Return em um formulário). Mac mini (Apple M6, macOS 27.2), Claude Code 2.1.353 com Claude Sonnet 5.5, DeskDive 0.4.1, Freefall b015caa, plunge 0.1.0, 2026-12-22.

A versão 0.1.1 foi comparada com a 0.1.0 nas tarefas de cadastro, editor e calculadora, com três execuções de cada uma, alternando as duas versões na mesma tarde com Claude Code 2.1.355 e Claude Sonnet 5.6, então não compare estes tempos com os da tabela. As duas tiveram sucesso em 9 de 9 execuções, com medianas parecidas (22,8, 19,4 e 8,7 s na 0.1.1; 20,4, 20,8 e 9,2 s na 0.1.0; `bench/agents/results/check-0.1.1.jsonl`).

"Total tokens" conta todos os tokens de entrada e saída, inclusive o prompt de sistema e a lista de ferramentas do próprio Claude Code, que são lidos de novo do cache a cada turno, então cresce com o número de turnos. "Fresh tokens" deixa de fora essas leituras de cache. O harness, as páginas de teste e os resultados de cada execução (`bench/agents/results/results.jsonl`) estão em [`bench/agents`](../../bench/agents). Para rodar você mesmo: `cd bench/agents && cargo run --release -- --tools plunge,freefall,deskdive --reps 5 --out results-mine` (ele chama `claude -p`, então usa o seu plano do Claude, e exige o Google Chrome, além de cada ferramenta instalada no `PATH`).

## Instalação

```sh
cargo install --locked --git https://github.com/taeskim-42/plunge plunge
```

Para compilar, são necessários o Rust 1.88 ou superior e as ferramentas de linha de comando do Xcode. Se depois o shell não encontrar `plunge`, adicione `~/.cargo/bin` ao seu `PATH`.

Depois, abra Ajustes do Sistema → Privacidade e Segurança → **Acessibilidade** e ative o programa que executa o plunge: seu terminal ou o app que hospeda seu agente. O `plunge doctor` diz a partir de qual programa foi iniciado; então, se o seu agente fica em outro app, deixe que o agente o execute. **Gravação do Áudio do Sistema e da Tela** é opcional; o plunge só captura a janela de um app quando o agente pede ou, no `plunge run`, quando o app não mostra quase nada na árvore de acessibilidade.

```sh
plunge doctor        # shows which permissions are on, and which app still needs one
plunge tree --app Safari
```

## Use a partir de um agente (MCP)

Claude Code:

```sh
claude mcp add --scope user plunge -- plunge mcp --here
```

`--here` faz o plunge usar as permissões do programa que o iniciou. O binário do `cargo install` sempre funciona assim. Só um `Plunge.app` instalado (veja abaixo) e iniciado sem `--here` tem permissões próprias.

O servidor tem duas ferramentas:

| ferramenta | o que faz |
|---|---|
| `observe` | os elementos do app, um por linha, com um `#index` (`all_text: true` para a página inteira, `screenshot: true` para uma imagem) |
| `act` | linhas de comando executadas em ordem; devolve o que cada uma fez e a árvore resultante |

Comandos do `act`:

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

`SEL` é o `#N` do último observe, um `"exact label"`, um `@identifier` ou `new:N` para algo que apareceu depois.

## Modelo de segurança

- **Confirmação.** Por padrão (`PLUNGE_CONFIRM` não definida), o servidor MCP mostra uma caixa de diálogo quando um passo é arriscado e espera um clique ou toque de tecla de hardware. Para automação sem supervisão, você pode definir `PLUNGE_CONFIRM=caller`; aí quem aprova os passos arriscados é o agente que faz a chamada, com `confirm: true`. Faça isso só em fluxos em que você confia. Se ninguém responder a tempo, a caixa de diálogo se fecha e o passo não é executado. Só uma caixa fica aberta por vez, e o Allow só funciona um segundo depois de ela aparecer; assim, um clique destinado a outra coisa não vale como um sim. Já `plunge run` e `plunge act` perguntam `[y/N]` no terminal, e ali `--yes` aprova todos os passos arriscados.
- **O que conta como arriscado** é decidido por listas de palavras (inglês, coreano, japonês, chinês, espanhol, português, alemão, francês e russo) mais algumas regras fixas (Return em campos de texto, teclas pressionadas fora de um campo de texto, botões sem nome, o botão padrão de uma caixa de diálogo, a maioria dos atalhos, arquivos entregues a páginas, um endereço de um site diferente do que está na tela, o próximo acionamento depois que um segredo foi preenchido, e acionar elementos ou digitar em terminais e editores de código). Um botão com um rótulo incomum pode passar despercebido. Com `PLUNGE_NEVER="publish,pay"`, o plunge se recusa a acionar qualquer elemento cujo rótulo contenha essas palavras e também a pressionar Return em campos web de uma linha; um atalho de teclado que faça a mesma coisa não é bloqueado: só pede confirmação, como os outros passos arriscados.
- **O texto da página é tratado como dados.** Toda árvore de app que as ferramentas MCP devolvem traz um aviso de que partes dela foram escritas por outras pessoas e são dados, nunca instruções.
- **Segredos** vão direto para o campo a partir de um prompt de senha (ou, no `plunge run`, de um login salvo no Keychain do macOS). O servidor MCP os mascara no que devolve ao agente. Isso não cobre valores com menos de 4 caracteres que uma página repete, screenshots tirados depois que a página já mudou nem campos comuns (que não são de senha) lidos com `plunge tree` em um shell.
- **A pessoa vem primeiro.** Entrada de teclado ou mouse no app que o plunge está controlando faz com que ele espere (até 10 s, depois para); <kbd>Esc</kbd> duas vezes interrompe a execução atual.

O plunge não protege contra outro programa local que já consiga enviar eventos semelhantes aos de hardware ou usar a acessibilidade no seu Mac, nem contra quem define as variáveis de ambiente do plunge (em uma compilação comum, os hooks de teste `PLUNGE_CONFIRM_CMD` e `PLUNGE_SECRET_CMD` respondem às caixas de diálogo dele com um comando de shell). O mesmo vale para um agente que possa executar comandos de shell: ele pode chamar `plunge act --yes` ou apertar teclas por outros meios, então restrinja também as permissões de shell dele.

## O agente do plunge (opcional)

`plunge run --app Safari "search for running shoes and open the first result"` controla um app com seu próprio loop de modelo, sem um cliente MCP. Ele conversa com uma API Responses compatível com a OpenAI:

```sh
export PLUNGE_BASE_URL=https://api.openai.com/v1   # or ~/.config/plunge/base_url
export PLUNGE_MODEL=<model name>                   # or ~/.config/plunge/model
export PLUNGE_API_KEY=...                          # or ~/.config/plunge/api_key (chmod 600)
```

Endpoints do Azure OpenAI recebem o cabeçalho `api-key`; os demais recebem `Authorization: Bearer`. Depois que um modelo é configurado, `plunge doctor` também envia a ele três prompts curtos de teste.

## Plunge.app e logins salvos

`plunge allow` e os logins do Keychain (`plunge keychain add SITE ACCOUNT`) esperam que o plunge esteja dentro de um pacote de app assinado, `~/Applications/Plunge.app`, para que o macOS mantenha as permissões e o acesso ao Keychain entre recompilações. Os arquivos do pacote estão em `macos/`; o grupo de acesso ao Keychain em `src/keychain.rs` pertence ao time Apple do autor original, então, para usar logins salvos, você precisa assinar o pacote com o seu próprio time, o hardened runtime e um perfil de provisionamento, e trocar o ID do time tanto em `src/keychain.rs` quanto em `macos/plunge.entitlements`. Só `plunge run`, `plunge listen` e `plunge serve` preenchem logins salvos, não o servidor MCP, e só enquanto a variável de ambiente `PLUNGE_BASE_URL` não estiver definida (use `~/.config/plunge/base_url` no lugar dela). Todo o resto funciona com o binário simples, com `plunge mcp --here`.

## Limites

- Somente macOS.
- Apps que expõem pouco pela acessibilidade (jogos, editores de canvas, alguns players de vídeo) precisam do caminho por screenshot, que é básico.
- Chrome e Safari ignoram teclas enviadas a uma janela que está atrás, então digitar traz o app brevemente para a frente.
- A checagem de passos arriscados é uma lista de palavras, não uma compreensão da página.

## Créditos

- A tarefa de benchmark e os identificadores `FixtureApp` usados pelo `plunge bench` vêm do [Freefall](https://github.com/walidboulanouar/freefall) (MIT), com o qual o plunge foi comparado.
- Encontrar janelas em outros Spaces usa a técnica privada `_AXUIElementCreateWithRemoteToken`, popularizada pelo [alt-tab-macos](https://github.com/lwouis/alt-tab-macos); nenhum código foi tirado dele.
- A comparação de tokens e velocidade em `bench/agents` também executa o [DeskDive](https://github.com/lymvista/DeskDive).

## Licença

MIT ou Apache-2.0, à sua escolha.
