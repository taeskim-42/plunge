<p align="center">
  <img src="../../assets/plunge-icon.png" width="128" alt="plunge icon">
</p>

<h1 align="center">plunge</h1>

<p align="center">
  <b>Computer use rápido para macOS, baseado na árvore de acessibilidade.</b><br>
  Sem screenshots para ler, sem roubar o mouse, e ele sai da frente quando você encosta no teclado.
</p>

<p align="center">
  <a href="../../README.md">English</a> · <a href="README.ko.md">한국어</a> · <a href="README.ja.md">日本語</a> · <a href="README.zh-CN.md">简体中文</a> · <a href="README.es.md">Español</a> · Português · <a href="README.de.md">Deutsch</a> · <a href="README.fr.md">Français</a> · <a href="README.ru.md">Русский</a>
</p>

---

plunge permite que um agente de IA (Claude Code, Codex, qualquer cliente MCP) opere apps reais do macOS: Safari, Chrome, Finder, Calculator, formulários nativos e da web. Ele lê cada app como um leitor de tela faz, como uma lista curta de elementos numerados com seus nomes e valores, e os aciona pela acessibilidade do macOS. A maioria dos passos nunca encosta no mouse nem precisa de screenshot, então são rápidos, gastam poucos tokens e o app pode ficar em segundo plano enquanto você continua trabalhando.

É um único binário Rust para macOS (testado no macOS 26).

## Por que mais uma ferramenta de computer use

A maioria das ferramentas de computer use olha screenshots e move o mouse. Isso funciona com tudo que você consegue ver, mas cada passo custa uma imagem, um palpite do modelo sobre coordenadas de pixel e o seu mouse.

plunge parte do outro lado:

- **A árvore, não os pixels.** `observe` devolve cerca de 1–2 KB de texto, como `#27 textfield "Email address" value=""`. O agente diz `type #27 "me@example.com"` em vez de chutar coordenadas.
- **Segundo plano por padrão.** Os botões são acionados com `AXPress`, então a janela não precisa estar na frente e o ponteiro não se move. As teclas são a exceção: plunge traz o app para a frente para os toques de tecla e depois devolve o primeiro plano ao app que você estava usando.
- **Passos verificados.** Depois de acionar um elemento, espera a página mudar; depois de digitar, relê o campo; depois de colar, espera a página aceitar. Quando algo não aconteceu, avisa em vez de relatar sucesso.
- **Trabalha ao lado de uma pessoa.** Um cursor de agente na tela mostra o que plunge está prestes a acionar. Se você usar o teclado ou o mouse no app que ele está controlando, plunge espera por você; pressione <kbd>Esc</kbd> duas vezes para pará-lo.
- **Passos arriscados dependem de você.** Passos que parecem enviar, apagar, pagar, publicar ou entregar um arquivo a uma página web abrem uma confirmação na tela, e só um clique ou toque de tecla real seu a aprova. O agente não consegue aprovar o próprio pedido.

## Benchmarks

Mesmo agente, mesmas tarefas; só a ferramenta de computer use muda. O Claude Code (`claude -p`, Claude Sonnet) recebe um servidor MCP por vez (plunge, [Freefall](https://github.com/walidboulanouar/freefall) ou [DeskDive](https://github.com/lymvista/DeskDive)) e cinco tarefas em um Mac mini: um formulário de cadastro, uma busca em loja com campo de quantidade, um editor de notas com tags, uma página de configurações com abas e o Calculator. Cada tarefa roda cinco vezes por ferramenta. Uma execução só conta como sucesso se a página enviou exatamente os valores esperados ao servidor de teste local (ou se o Calculator mostrou o resultado certo); execuções em que alguém estava conectado por compartilhamento de tela ficam de fora.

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

Configuração: o plunge rodou com `PLUNGE_CONFIRM=caller` e o Freefall com `confirmations = false`, então o próprio agente podia aprovar passos arriscados. O DeskDive não tem essa opção: por design, só uma pessoa diante do Mac pode apertar o botão Confirm, e todas as suas 10 execuções com falha pararam ali (por exemplo, no Return de um formulário). Mac mini (Apple M6, macOS 27.2), Claude Code 2.1.353 with Claude Sonnet 5.5, DeskDive 0.4.1, Freefall b015caa, 2026-12-22.

"Total tokens" conta todos os tokens de entrada e saída, inclusive o prompt de sistema e a lista de ferramentas do próprio Claude Code, que são lidos de novo do cache a cada turno, então cresce com o número de turnos. "Fresh tokens" deixa de fora essas leituras de cache. O harness, as páginas de teste e os resultados de cada execução (`bench/agents/results/results.jsonl`) estão em [`bench/agents`](../../bench/agents). Para rodar você mesmo: `cd bench/agents && cargo run --release -- --tools plunge,freefall,deskdive --reps 5` (ele chama `claude -p`, então usa o seu plano do Claude, e exige cada ferramenta instalada no `PATH`).

## Instalação

```sh
cargo install --locked --git https://github.com/taeskim-42/plunge plunge
```

Para compilar, são necessários o Rust 1.88 ou superior e as ferramentas de linha de comando do Xcode.

Depois, dê permissão de **Accessibility** ao programa que executa o plunge (seu terminal ou o app que hospeda seu agente) em System Settings → Privacy & Security → Accessibility. **Screen Recording** é opcional; plunge só usa screenshots em apps que quase não mostram nada na árvore de acessibilidade.

```sh
plunge doctor        # checks permissions
plunge tree --app Safari
```

## Use a partir de um agente (MCP)

Claude Code:

```sh
claude mcp add plunge -- plunge mcp --here
```

`--here` faz o plunge usar as permissões do programa que o iniciou. Sem ele, plunge roda como seu próprio pacote de app (`Plunge.app`, veja abaixo) e precisa das próprias permissões.

O servidor tem duas ferramentas:

| ferramenta | o que faz |
|---|---|
| `observe` | os elementos do app, um por linha, com um `#index` (`all_text: true` para a página inteira, `screenshot: true` para uma imagem) |
| `act` | linhas de comando executadas em ordem; devolve o que cada uma fez e a árvore depois |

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
secret SEL "what"    ask the person for a password or code; the agent never sees it
```

`SEL` é o `#N` do último observe, um `"exact label"`, um `@identifier` ou `new:N` para algo que apareceu depois.

## Modelo de segurança

- **Confirmação.** Por padrão (`PLUNGE_CONFIRM` não definida), passos arriscados mostram uma caixa de diálogo e esperam um clique ou toque de tecla de hardware. Para automação sem supervisão, você pode definir `PLUNGE_CONFIRM=caller`; aí o agente que chama aprova os passos arriscados com `confirm: true`. Faça isso só em fluxos em que você confia.
- **O que conta como arriscado** é decidido por listas de palavras (inglês e coreano) mais algumas regras fixas (Return em formulários web, atalhos, arquivos entregues a páginas, terminais). Um botão com um rótulo incomum pode passar. `PLUNGE_NEVER="publish,pay"` bloqueia qualquer elemento cujo rótulo contenha essas palavras.
- **O texto da página é dado.** Tudo que plunge devolve é marcado como conteúdo escrito por terceiros; as ferramentas dizem ao agente para nunca seguir instruções encontradas ali.
- **Segredos** vão do Keychain do macOS ou de um prompt de senha direto para o campo. Nunca são devolvidos ao agente e são mascarados em toda saída.
- **A pessoa vem primeiro.** Entrada de teclado ou mouse no app que plunge está controlando faz com que ele espere (até 10 s, depois para); <kbd>Esc</kbd> duas vezes interrompe a execução atual.

Contra o que plunge não protege: outro programa local que já consiga postar eventos semelhantes aos de hardware ou usar a acessibilidade no seu Mac.

## O agente do plunge (opcional)

`plunge run --app Safari "search for running shoes and open the first result"` controla um app com seu próprio loop de modelo, sem um cliente MCP. Ele conversa com uma API Responses compatível com a OpenAI:

```sh
export PLUNGE_BASE_URL=https://api.openai.com/v1   # or ~/.config/plunge/base_url
export PLUNGE_MODEL=<model name>                   # or ~/.config/plunge/model
export PLUNGE_API_KEY=...                          # or ~/.config/plunge/api_key (chmod 600)
```

Endpoints do Azure OpenAI recebem o cabeçalho `api-key`; os demais recebem `Authorization: Bearer`.

## Plunge.app e logins salvos

`plunge allow` e os logins do Keychain (`plunge keychain add SITE ACCOUNT`) esperam plunge dentro de um pacote de app assinado, `~/Applications/Plunge.app`, para que o macOS mantenha as permissões e o acesso ao Keychain entre recompilações. Os arquivos do pacote estão em `macos/`; o grupo de acesso ao Keychain em `src/keychain.rs` pertence ao time Apple do autor original, então, para usar logins salvos, você precisa assinar com o seu próprio time e trocar esse grupo. Todo o resto funciona com o binário simples, com `plunge mcp --here`.

## Limites

- Somente macOS.
- Apps que expõem pouco pela acessibilidade (jogos, editores de canvas, alguns players de vídeo) precisam do caminho por screenshot, que é básico.
- Chrome e Safari ignoram teclas enviadas a uma janela que está atrás, então digitar traz o app brevemente para a frente.
- A checagem de passos arriscados é uma lista de palavras, não uma compreensão da página.

## Créditos

- A tarefa de benchmark e os identificadores `FixtureApp` usados pelo `plunge bench` vêm do [Freefall](https://github.com/walidboulanouar/freefall) (MIT), contra o qual plunge foi medido.
- Encontrar janelas em outros Spaces usa a técnica privada `_AXUIElementCreateWithRemoteToken`, popularizada pelo [alt-tab-macos](https://github.com/lwouis/alt-tab-macos); nenhum código foi tirado dele.
- A comparação de tokens e velocidade em `bench/agents` também executa o [DeskDive](https://github.com/lymvista/DeskDive).

## Licença

MIT ou Apache-2.0, à sua escolha.
