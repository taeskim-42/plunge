<p align="center">
  <img src="../../assets/plunge-icon.png" width="128" alt="plunge icon">
</p>

<h1 align="center">plunge</h1>

<p align="center">
  <b>Deixe o Claude Code e outros agentes de IA usarem os apps do seu Mac.</b><br>
  A maioria dos passos não precisa de screenshot nem encosta no seu mouse. Os seus apps quase sempre ficam atrás, e o plunge pergunta antes de trazer um para a frente.
</p>

<p align="center">
  <a href="../../README.md">English</a> · <a href="README.ko.md">한국어</a> · <a href="README.ja.md">日本語</a> · <a href="README.zh-CN.md">简体中文</a> · <a href="README.es.md">Español</a> · Português · <a href="README.de.md">Deutsch</a> · <a href="README.fr.md">Français</a> · <a href="README.ru.md">Русский</a>
</p>

---

Você pede com palavras simples, e o seu agente (Claude Code, Codex ou outro) clica e digita nos seus apps de verdade: Safari, Chrome, Finder, Calculadora, formulários em páginas web. A primeira tarefa está a cerca de 5 minutos daqui.

O plunge lê um app como um leitor de tela faz, na forma de uma lista curta de botões e campos numerados, e os aciona pela mesma parte do macOS (a acessibilidade). Por isso é rápido, gasta poucos tokens e deixa você continuar trabalhando.

<p align="center">
  <img src="../../assets/demo.gif" width="700" alt="Um formulário de contato no Google Chrome se preenche sozinho, campo por campo, com um pequeno cursor de agente na cor roxa. Depois, uma caixa de diálogo pergunta: Allow this in Google Chrome? O claude-code quer que o plunge acione o botão Send. Allow ou Deny.">
</p>

Aqui, o Claude Code preenche uma página de teste. Antes de acionar o botão Send, o plunge pergunta a você. Alguns botões arriscados escapam (nos nossos testes, cerca de um em cada cinco e, quando há dinheiro envolvido, até um em cada três), então fique diante do Mac enquanto ele trabalha ([detalhes](#safety)). (Uma única gravação, na velocidade real, com partes cortadas.)

## Primeiros passos

Você precisa de um Mac com macOS 14 ou superior e de um agente como o Claude Code. O plunge é gratuito e não precisa de conta nem de chave de API; o seu agente usa o plano de sempre. [Remover](#remove) leva um minuto. Até agora ele só foi testado em Macs com Apple Silicon e macOS 26 e 27, e ainda não tem uma assinatura paga da Apple ([saiba mais](#macs)). O que ele lê nos seus apps vai para o seu agente e, de lá, para o provedor de modelo do agente ([saiba mais](#questions)).

Cole os comandos abaixo em uma janela do Terminal em que o Claude Code não esteja em execução (<kbd>Cmd</kbd>+<kbd>N</kbd> abre uma nova).

### 1. Instale o plunge

Com o [Homebrew](https://brew.sh):

```sh
brew install taeskim-42/tap/plunge
```

Não tem o Homebrew? Estas duas linhas fazem o mesmo sem ele:

```sh
mkdir -p ~/.local/bin && curl -fsSL https://github.com/taeskim-42/plunge/releases/latest/download/plunge-macos-universal.tar.gz | tar -xz -C ~/.local/bin plunge
echo 'export PATH="$HOME/.local/bin:$PATH"' >> ~/.zshrc && source ~/.zshrc
```

Para ver se deu certo, execute `plunge --version`: ele mostra `plunge` e um número. Se não mostrar, veja [Se algo falhar](#fails).

### 2. Permita que ele controle apps

> **Antes de ativar:** o macOS dá a permissão ao seu app de terminal inteiro, não só ao plunge. Enquanto ela estiver ativada, tudo o que for executado nele pode ler e controlar os apps do seu Mac, inclusive e-mails e mensagens ([saiba mais](#questions)). Só quer experimentar o plunge? Desative na mesma página quando terminar. Para o dia a dia, é mais seguro ter um segundo app de terminal (por exemplo, o iTerm) só para o seu agente.

Se o seu agente não roda em um terminal (Claude Desktop, VS Code), siga [Outros agentes](#others). Para todos os demais, no app de terminal em que o seu agente roda:

```sh
plunge doctor
```

Se aparecer `ready:`, vá para o passo 3. Se aparecer `not ready:`, execute o comando que ele mostra: abre-se uma página com interruptores. Ative ali o programa indicado. Se você usa o Claude Code no Terminal, é o Terminal: não é o plunge nem o Claude. Se ele não estiver na lista, clique em **+** e escolha-o (o Terminal fica em Aplicativos → Utilitários). O macOS pode pedir a sua senha.

Depois, execute `plunge doctor` de novo. Ainda aparece `not ready:`? Encerre o programa (<kbd>Cmd</kbd>+<kbd>Q</kbd>), abra-o de novo e tente mais uma vez.

### 3. Adicione o plunge ao seu agente

Claude Code:

```sh
claude mcp add --scope user plunge -- "$(command -v plunge)" mcp --here
```

Para que o plunge não olhe o Mail nem o Messages ([até onde isso vai](#safety)), use esta linha no lugar (já adicionou? Execute antes `claude mcp remove plunge`):

```sh
claude mcp add --scope user plunge -e PLUNGE_NOT_IN=Mail,Messages -- "$(command -v plunge)" mcp --here
```

Codex:

```sh
codex mcp add plunge -- "$(command -v plunge)" mcp --here
```

Deu certo se a resposta mostrar `Added` (`already exists` significa que ele já tinha sido adicionado antes; se foi com a 0.1.0 ou a 0.1.1, veja [abaixo](#old)). **Se o seu agente estiver em execução, encerre-o e inicie-o de novo** (Claude Code: `/exit` e depois `claude`). Mais: [Outros agentes](#others).

### 4. Dê a ele uma primeira tarefa

Primeiro, mova o terminal para um lado da tela, para que você possa ver a Calculadora quando ela abrir. Depois, peça ao seu agente:

```
Use plunge to work out 127 × 46 in Calculator.
```

Na primeira vez, o agente pede permissão no terminal antes de usar o plunge, talvez mais de uma vez: escolha **Yes** se a pergunta citar o plunge. Nada acontece na Calculadora até você responder. Depois, a Calculadora abre, um pequeno cursor roxo mostra cada tecla sendo pressionada, e a resposta é 5.842. Para parar o plunge a qualquer momento enquanto ele trabalha, pressione <kbd>Esc</kbd> duas vezes.

Se você receber uma resposta sem que a Calculadora tenha aberto, o plunge não foi usado: digite `/mcp` no Claude Code para ver se ele está conectado e consulte [Se algo falhar](#fails).

Depois, experimente um pedido seu, por exemplo: `Use plunge to look at my front Safari window and tell me what it is about.`

## Mais sobre a configuração

### <a id="fails"></a>Se algo falhar

| se aparecer | faça isto |
|---|---|
| `command not found: plunge` | abra uma nova janela do terminal; se isso não resolver, refaça o passo 1 do mesmo jeito que antes (um erro ali significa que o download falhou); se você usou o `cargo install`, execute a linha com `PATH` da seção "Compile você mesmo" |
| `not ready:` de novo depois que você ativou o interruptor | confira se o interruptor está ativado para o programa que essa linha indica; depois, encerre esse programa (<kbd>Cmd</kbd>+<kbd>Q</kbd>), abra-o de novo e execute `plunge doctor` mais uma vez |
| `Missing a command after the server name` | o seu shell não encontra o plunge; faça o mesmo que na primeira linha desta tabela |
| `Failed to connect` | execute `claude mcp remove plunge`, confira se `plunge --version` funciona e depois adicione o plunge de novo com o comando do passo 3 |
| `Not checked` em `claude mcp list` | inicie o `claude` uma vez na pasta em que você executou `claude mcp list` |
| `plunge may not use Accessibility yet` | execute o comando `open` que aparece na mensagem e ative o programa que ela indica; dentro do tmux, é o `tmux`, não o seu terminal |
| `nothing readable` | o app não tem nenhuma janela aberta ou não tem nada que o plunge consiga ler; abra uma janela e tente de novo |
| `no running app named` | use um dos nomes que a mensagem lista |
| `another plunge:` na resposta do `plunge doctor` | ainda há uma cópia mais antiga neste Mac, e pode ser o seu agente que a inicia: remova essa cópia, execute `claude mcp remove plunge` e faça o passo 3 de novo |
| `this step works only in front` | o plunge não traz apps para a frente por conta própria; traga você mesmo o app para a frente, ou clique em **Só desta vez** quando o seu agente pedir ao plunge que faça isso |
| `N processes are named` | há mais de uma cópia aberta; diga ao seu agente qual dos números de processo (`pid`) listados é o da que você quer usar |

Se você for procurar por conta própria a página com os interruptores: ela fica nos Ajustes do Sistema, em Privacidade e Segurança, e o nome depende da versão do macOS. Ela se chama **Acessibilidade** até o macOS 26 e **Controle do Dispositivo e Acesso a Dados** do macOS 27.0 ao 27.2. A partir do 27.3, dizem que ela se chama **System & App Protection Override** (nome em inglês; não sabemos como ficou em português); nós mesmos ainda não vimos essa versão. Segundo a [documentação da Anthropic](https://code.claude.com/docs/en/computer-use), ali é preciso adicionar o programa com **+** e depois escolher **Override System Protections**, não **Choose Apps**. Não confunda com a seção separada Acessibilidade, onde ficam o VoiceOver e o Zoom.

### <a id="others"></a>Outros agentes

Qualquer cliente MCP que consiga iniciar um programa funciona. A maioria aceita esta entrada em um arquivo JSON. Em `command`, escreva o caminho que `command -v plunge` mostra (em um Mac com Intel, o Homebrew usa `/usr/local/bin/plunge`):

```json
{"mcpServers": {"plunge": {"command": "/opt/homebrew/bin/plunge", "args": ["mcp", "--here"]}}}
```

| cliente | o que fazer |
|---|---|
| Claude Desktop | coloque a entrada em `~/Library/Application Support/Claude/claude_desktop_config.json`; depois, encerre o app e abra-o de novo; quando o agente usar o plunge pela primeira vez, o macOS pede a permissão; ative o próprio `plunge` ([o que isso permite](#questions)) e mais nada. Use para isso a versão do Homebrew ou do `curl`; uma cópia compilada com o cargo se recusa a funcionar assim ([por quê](#safety)) |
| VS Code (Copilot) | coloque a entrada em `~/.copilot/mcp-config.json`, acrescentando `"type": "stdio"` e `"tools": ["*"]` |
| Gemini CLI | execute `gemini mcp add --scope user plunge "$(command -v plunge)" mcp --here` |

Se o seu agente roda dentro de outro app, o programa a ativar é esse app, na página do passo 2. Deixe que o agente execute `plunge doctor` para ver o nome desse app.

`--here` significa: usar a permissão do programa que iniciou o plunge. Mantenha essa opção, a menos que você tenha compilado o `Plunge.app` (veja abaixo), que pode ter permissões próprias.

### Imagens da tela

**Gravação do Áudio do Sistema e da Tela**, também em Privacidade e Segurança, é opcional. O plunge só captura a janela de um app quando o agente pede ou, no `plunge run`, quando o app não mostra quase nada na árvore de acessibilidade.

### <a id="macs"></a>Quais Macs, e por que não um download normal

Ele é compilado para Macs com Apple Silicon ou Intel e macOS 14 ou superior. Até agora, só foi testado em Apple Silicon com macOS 26 e 27; se você testar em um Mac com Intel, abra uma issue e conte como foi.

O plunge ainda não tem uma assinatura paga da Apple (Developer ID), então o macOS bloqueia cópias baixadas pelo navegador. Os comandos do passo 1 são a forma de instalação com suporte. O macOS não verifica o que esses comandos baixam. Se você quiser comparar o arquivo por conta própria, o sha256 dele está nas [notas da versão](https://github.com/taeskim-42/plunge/releases/latest) (o Homebrew faz isso por você).

### <a id="build"></a>Compile você mesmo

Só se você já usa o Rust (1.88 ou superior, com as ferramentas de linha de comando do Xcode); leva alguns minutos:

```sh
cargo install --locked --git https://github.com/taeskim-42/plunge --tag v0.1.5 plunge
```

Use sempre o comando inteiro: `cargo install plunge` sozinho procuraria um pacote com esse nome no crates.io, e o plunge não está lá. Se depois o shell não encontrar `plunge`, execute `echo 'export PATH="$HOME/.cargo/bin:$PATH"' >> ~/.zshrc` e abra uma nova janela do terminal.

### <a id="old"></a>Já tem a versão 0.1.0 ou 0.1.1?

**Por favor, atualize.** Essas versões podiam executar passos arriscados sem perguntar a você: acionar um botão em uma janela de permissão do macOS ou no meio de uma janela, ou apertar Return em algumas caixas de mensagem ([detalhes](https://github.com/taeskim-42/plunge/releases/tag/v0.1.3)). Elas só podiam ser instaladas com o cargo, então remova a cópia antiga com `cargo uninstall plunge`, instale o plunge como no passo 1, confira se `plunge --version` mostra 0.1.5 (se mostrar menos, a cópia antiga ainda está lá), execute `claude mcp remove plunge` (ou o mesmo no seu agente) e faça o passo 3 de novo. Ou continue com o cargo (não vale para o Claude Desktop): execute o comando da seção [Compile você mesmo](#build) com `--force` acrescentado e depois reinicie o seu agente. Se você tinha ativado o próprio `plunge` ou um `Plunge.app` seu na página do passo 2, tire essa entrada da lista com **−** e apague o `Plunge.app` antigo: enquanto ele estiver lá, qualquer programa ainda pode usá-lo. Se você tinha assinado esse `Plunge.app` com a sua própria equipe Apple (Apple team), o macOS não consegue distinguir uma cópia do antigo do novo; por isso, dê ao novo bundle outro `CFBundleIdentifier` antes de ativá-lo.

## O que o agente vê e envia

O plunge é um único programa, escrito em Rust. Isto é o que um agente recebe dele e o que envia de volta:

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

`open` abre a Calculadora se ela estiver fechada. Depois disso, cada acionamento leva cerca de 10 ms, com a Calculadora em segundo plano e o mouse onde você o deixou. Os nomes de botões e campos são os que o app mostra, então mudam se o Mac estiver em outro idioma; os `@identifiers` continuam os mesmos.

O servidor tem três ferramentas:

| ferramenta | o que faz |
|---|---|
| `observe` | os elementos do app, um por linha, com um `#index` (`all_text: true` para a página inteira, `screenshot: true` para uma imagem) |
| `act` | linhas de comando executadas em ordem; devolve o que cada uma fez e o que mudou na árvore, ou a árvore inteira quando muito mudou (`PLUNGE_TREE=whole`: a árvore inteira a cada vez) |
| `hear` | espera você segurar a tecla option direita, falar e soltar, e devolve suas palavras. Para trabalhar por voz no Claude Code, digite `/mcp__plunge__talk`. Precisa do macOS 26 ou mais recente. Enquanto a faixa na parte de baixo da tela mostra sua tarefa, apertar esc uma vez para o agente no próximo passo, e o app que está na frente não recebe esse esc; em um campo de senha, a faixa mostra também um botão de parar. Um comando que ele esteja executando em outro lugar nesse momento ainda vai até o fim. Onde o próprio plunge tem a permissão (no Claude Desktop ou com `Plunge.app`), só agentes assinados pela Anthropic ou pela OpenAI podem usá-lo. |

Comandos do `act`:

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

`SEL` é o `#N` da última resposta que o mostrou, um `"exact label"`, um `@identifier` ou `new:N` para algo que apareceu depois.

## Por que mais uma ferramenta de computer use

A maioria das ferramentas de computer use olha screenshots e move o mouse. Isso funciona com tudo que você consegue ver, mas cada passo custa uma imagem, um palpite do modelo sobre coordenadas de pixel e o seu mouse.

O plunge parte do outro lado:

- **A árvore, não os pixels.** `observe` devolve alguns KB de texto (52 leituras no uso diário: mediana 1,5 KB, máximo 12 KB; páginas web muito longas, que não estavam entre elas, chegam a ocupar de 16 a 24 KB), como `#27 textfield "Email address" value=""`. O agente diz `type #27 "me@example.com"` em vez de chutar coordenadas.
- **Em segundo plano.** Os botões são acionados com `AXPress` e os campos são preenchidos pela acessibilidade, então a janela não precisa estar na frente e o ponteiro não se move. No Google Chrome (159 ou mais recente), o agente abre páginas com `visit`; quando passa a outro endereço, o plunge fecha a página que tinha.

  <details><summary>Mais</summary>

  Enquanto o Chrome está atrás, ele continua ali, e o plunge trabalha em uma aba própria; quando você volta a essa janela, a aba que deixou está de novo na frente assim que termina o passo ou a pergunta em andamento. Se essa janela continuar à vista ao lado do app que você está usando, você vê nela a página do plunge enquanto ele trabalha e por até 25 segundos depois. Se você clicar em um campo, um botão ou um link na página do plunge, ou responder à pergunta dele enquanto olha para a página, ela fica ali até você deixar essa janela. Enquanto o cursor estiver em um campo de texto da página, ela também fica quando você vai para outro app, por exemplo para copiar uma senha. Enquanto você usa o Chrome, ou quando ele não tem nenhuma janela na mesa que você está usando, o plunge abre uma janela própria: espera até você passar três segundos sem tocar no teclado nem no mouse, avisa com um pequeno sinal, e então a janela pode ficar por cima da sua por um instante. Se o Chrome não tiver nenhuma janela na sua mesa, ou estiver atrás e só tiver janelas anônimas abertas, o plunge pergunta antes (a menos que você o tenha deixado continuar naquela aba), porque então o Chrome vem para a frente por um instante: nos nossos testes, quase sempre menos de 0,1 segundo, e meio segundo em uma máquina lenta. A tela continua na sua mesa. Se você não fizer uma pausa, ou se estiver em tela cheia, ele não abre nada. O Chrome não desenha nada em uma janela totalmente coberta por outras, então, quando uma página que o plunge abriu está em uma janela assim, ele a move um pouco, até que uma linha fina dela apareça na borda das outras, e a devolve ao lugar quando você volta a ela, quando o trabalho descansa e quando o plunge termina (se for encerrado à força, no mais tardar quando ele iniciar de novo). Alguns passos só funcionam com o app na frente: toques de tecla, caixas de diálogo de arquivo e um clique real do mouse em algo que não oferece nenhuma ação de acionamento. O plunge não toma a frente para eles. Ele para e avisa; o agente pode então perguntar a você com `front`, e você decide na tela. O Safari e o Chrome vêm para a frente sozinhos em alguns passos, principalmente quando um link ou o botão de nova aba abre uma; o plunge devolve o primeiro plano ao app que você estava usando, mas, se o navegador estiver em outra mesa, o macOS pode levar sua tela para lá por um instante.

  </details>

- **Passos verificados.** Em páginas web, depois de acionar um elemento, o plunge espera a página mudar (por até 10 s se uma nova página estiver carregando); depois de digitar, relê o campo; depois de colar, espera a página aceitar o conteúdo. Quando alguma dessas coisas não acontece, o plunge avisa em vez de relatar sucesso. Em uma página que muda sozinha, por exemplo com um relógio em andamento, ele pode confundir essa mudança com o efeito. Em um Mac muito ocupado, ele também pode dizer ok depois de um acionamento que não fez nada. Botões de apps nativos, `tap`, outras teclas e `write` com quebra de linha ou tabulação não são verificados assim; o agente recebe a nova árvore e confere por conta própria.
- **Trabalha ao lado de uma pessoa.** Em um navegador, o plunge trabalha em uma única aba. Enquanto trabalha, essa aba e a página dela têm uma moldura roxa com um botão **Parar**; quando você não vê a aba, o botão fica em um pequeno sinal no canto superior direito da tela. Se você for para outra aba dessa janela, o plunge não faz nada ali e avisa o seu agente. Use outra janela ou outro app à vontade: o plunge continua na aba dele e só espera enquanto você usa justamente aquela janela. Só quando a aba dele está ali atrás da sua (ele põe a sua de novo na frente quando você vai para essa janela e 25 segundos depois de terminar o trabalho) é que ele se mantém afastado até você deixar o navegador, a menos que o seu agente o faça abrir uma janela própria.

  <details><summary>Mais</summary>

  Se vários agentes usarem o plunge no mesmo navegador, eles se revezam. Nos outros apps, o sinal mostra o nome do app. Um cursor do agente mostra o que o plunge está prestes a pressionar. **Parar**, ou <kbd>Esc</kbd> duas vezes, encerra o que ele está fazendo.

  </details>

- **Passos arriscados dependem de você.** Por padrão, os passos de um agente que parecem enviar, apagar, pagar, publicar ou entregar um arquivo a uma página web abrem uma pequena pergunta no canto superior direito da tela. Ela não toma o seu teclado, e só um clique real seu aprova o passo. O agente não consegue aprovar o próprio pedido pelas ferramentas do plunge.

## Benchmarks

Mesmo agente, mesmas tarefas; só a ferramenta de computer use muda. O Claude Code (`claude -p`, Claude Sonnet) recebe um servidor MCP por vez (plunge, [Freefall](https://github.com/walidboulanouar/freefall) ou [DeskDive](https://github.com/lymvista/DeskDive)) e cinco tarefas em um Mac mini: um formulário de cadastro, uma busca em loja com campo de quantidade, um editor de notas com tags, uma página de configurações com abas e a Calculadora. Cada tarefa roda cinco vezes por ferramenta. Uma execução só conta como sucesso se a página enviou exatamente os valores esperados ao servidor de teste local (ou, no caso da Calculadora, se a resposta final do agente continha o resultado certo); execuções em que alguém estava conectado por compartilhamento de tela ficam de fora.

As medianas consideram apenas as execuções com sucesso.

| ferramenta | sucessos | tempo mediano (s) | mediana de tokens totais | mediana de tokens novos | mediana de tokens de saída | mediana de chamadas de ferramenta | custo mediano (USD) |
|---|---|---|---|---|---|---|---|
| deskdive | 15/25 | 27.8 | 612358 | 35339 | 2349 | 16 | 0.216 |
| freefall | 25/25 | 19.8 | 527940 | 31655 | 1264 | 19 | 0.183 |
| plunge | 25/25 | 17.2 | 218608 | 20364 | 671 | 6 | 0.105 |

Por tarefa: sucessos, tempo mediano (s) das execuções com sucesso.

| tarefa | deskdive | freefall | plunge |
|---|---|---|---|
| signup | 4/5, 33.9 | 5/5, 19.8 | 5/5, 19.2 |
| shop | 5/5, 26.8 | 5/5, 20.8 | 5/5, 16.2 |
| editor | 0/5 | 5/5, 14.2 | 5/5, 14.7 |
| settings | 1/5, 40.9 | 5/5, 24.3 | 5/5, 20.2 |
| calculator | 5/5, 26.8 | 5/5, 13.1 | 5/5, 6.6 |

Configuração: o plunge rodou com `PLUNGE_CONFIRM=caller` e `PLUNGE_HUD=off` (sem cursor de agente e sem a opção de interrompê-lo pressionando <kbd>Esc</kbd> duas vezes), e o Freefall com `confirmations = false`, então o próprio agente podia aprovar passos arriscados. As execuções do Freefall são de uma segunda rodada, feita logo depois das demais: em uma primeira rodada, com as confirmações ativadas, ele se recusou a digitar nas páginas de cadastro e de notas e terminou com 15/25. O DeskDive não tem essa opção: por design, só uma pessoa diante do Mac pode apertar o botão Confirm, e todas as suas 10 execuções com falha pararam ali (por exemplo, ao pressionar Return em um formulário). Mac mini (Apple M6, macOS 27.2), Claude Code 2.1.353 com Claude Sonnet 5.5, DeskDive 0.4.1, Freefall b015caa, plunge 0.1.0, 2026-12-22.

A versão 0.1.1 foi comparada com a 0.1.0 nas tarefas de cadastro, editor e calculadora, com três execuções de cada uma, alternando as duas versões na mesma tarde com Claude Code 2.1.355 e Claude Sonnet 5.6, então não compare estes tempos com os da tabela. As duas tiveram sucesso em 9 de 9 execuções, com medianas parecidas (22,8, 19,4 e 8,7 s na 0.1.1; 20,4, 20,8 e 9,2 s na 0.1.0; `bench/agents/results/check-0.1.1.jsonl`). A versão 0.1.3 foi comparada com a 0.1.1 da mesma forma em 2026-12-23, com Claude Code 2.1.356 e Claude Sonnet 5.6: de novo 9 de 9 nas duas, com medianas de 18,7, 15,7 e 7,1 s na 0.1.3 e 21,8, 17,7 e 8,6 s na 0.1.1 (`bench/agents/results/check-0.1.3.jsonl`).

Os "tokens totais" contam todos os tokens de entrada e saída, inclusive o prompt de sistema e a lista de ferramentas do próprio Claude Code, que são lidos de novo do cache a cada turno, então o número cresce com a quantidade de turnos. Os "tokens novos" deixam de fora essas leituras de cache. O harness, as páginas de teste e os resultados de cada execução (`bench/agents/results/results.jsonl`) estão em [`bench/agents`](../../bench/agents). Para rodar você mesmo: `cd bench/agents && cargo run --release -- --tools plunge,freefall,deskdive --reps 5 --out results-mine` (ele chama `claude -p`, então usa o seu plano do Claude, e exige o Google Chrome, além de cada ferramenta instalada no `PATH`). Antes de iniciar, feche todas as janelas com conteúdo privado: nessas execuções o agente aprova sozinho os passos arriscados e pode ler todas as janelas abertas, e o que ele viu fica guardado na pasta de logs.

## <a id="safety"></a>Modelo de segurança

- **Confirmação.** Por padrão (`PLUNGE_CONFIRM` não definida), o servidor MCP mostra uma pergunta quando um passo é arriscado e espera um clique de hardware. Para automação sem supervisão, você pode definir `PLUNGE_CONFIRM=caller`; aí quem aprova os passos arriscados é o agente que faz a chamada, com `confirm: true`. Com `PLUNGE_CONFIRM=like-agent`, ou com `like-agent` no arquivo `~/.config/plunge/confirm`, o plunge só pergunta enquanto o seu agente perguntar: se o Claude Code foi iniciado com `--dangerously-skip-permissions` ou o Codex com `--yolo`, os passos arriscados são executados sem pergunta, também nos terminais. Quando o próprio plunge tem a permissão, ele primeiro pergunta na tela se pode fazer isso, nesta sessão ou sempre; `plunge allow --ask-again` desfaz um sempre. Ele ainda pergunta nos Ajustes do Sistema, no app Senhas e no Acesso às Chaves, antes de um app ou uma janela vir para a frente e antes de um passo que possa revelar um valor que você digitou. Ele se baseia em como o agente foi iniciado, então trocar de modo durante a sessão não muda nada.

  <details><summary>Mais</summary>

  Faça isso só em fluxos em que você confia. A pergunta informa qual agente fez o pedido e mostra uma contagem regressiva. Para Return em um campo de texto e para `write`, ela mostra o texto, até 2.000 caracteres; de um texto mais longo, mostra o início e o fim e diz quanto falta. Para um endereço da web que o `visit` abre, ela mostra o endereço inteiro (de um com mais de 2.000 caracteres, o início e o fim). Para um botão como Send, ela informa o nome do botão e mostra o que contêm agora os campos que o plunge preencheu nessa página ou janela (de um texto longo, o começo e o fim); se a página os mudar enquanto a pergunta está aberta, nada é acionado. Ela não mostra campos que o plunge não preencheu nem as senhas e os códigos que você digitou. Se ninguém responder antes que o prazo `deadline_s` da chamada se esgote (60 s, a menos que o agente peça mais), e no máximo após 90 s, ela se fecha e o passo não é executado. Só uma pergunta fica aberta por vez, e um sim só funciona depois de um segundo sem nenhum clique na pergunta; assim, cliques destinados a outra coisa não valem como um sim. Se aquilo que o plunge está prestes a acionar ou enviar mudar enquanto ele espera, nada é feito. Durante 30 segundos depois que você recusa um passo, o plunge recusa esse mesmo passo sem perguntar de novo (enquanto ele continuar em execução); depois de três recusas, ele recusa todo passo que precisaria de uma pergunta, por até dois minutos. Já `plunge run` e `plunge act` perguntam `[y/N]` no terminal, e ali `--yes` aprova todos os passos arriscados.

  </details>

- **Quando o próprio plunge tem a permissão** (no Claude Desktop, ou com um `Plunge.app` seu), qualquer programa neste Mac pode iniciar o plunge e usar essa permissão, e o plunge não consegue distinguir um programa bom de um ruim. Por isso, nesse caso ele ignora `--yes` e `PLUNGE_CONFIRM=caller`, e todo passo arriscado precisa do seu clique, a menos que você tenha clicado em **Continuar nesta aba** (veja abaixo) ou que `PLUNGE_CONFIRM=like-agent` se aplique (veja acima). Uma compilação sem o hardened runtime, como uma feita com o cargo, se recusa por completo a funcionar ali, porque outros programas poderiam executar o código deles dentro dela. O resto fica aberto a um programa assim: por meio do plunge, ele pode ler os seus apps abertos e executar passos que o plunge não julga arriscados.

  <details><summary>Mais</summary>

  E o clique é um obstáculo, não um muro: ele vale para programas que usam o plunge como ele é, mas um malware escrito para atacá-lo poderia iniciar o plunge em um ambiente montado por ele mesmo e falsificar o seu clique, como poderia fazer com outros apps que têm essa permissão. Com `--here` em um terminal, a permissão pertence ao terminal: tudo o que é executado nele a tem, inclusive aquilo que outro programa fez com que ele executasse.

  </details>

- **O que conta como arriscado** é decidido por listas de palavras e algumas regras fixas. As listas abrangem inglês, coreano, japonês, chinês, espanhol, português, alemão, francês e russo ([`src/words`](../../src/words)). Palavras como enviar, publicar, apagar ou pagar fazem o plunge pedir confirmação onde quer que apareçam no rótulo de um botão. Já palavras como deploy, bloquear ou reiniciar só fazem isso quando o rótulo as usa como um comando: "Deploy to production" (fazer deploy em produção) pede confirmação; "Deploy keys" (chaves de deploy), não. Nenhuma atualização retira palavras da versão 0.1.1: fora da Calculadora da Apple (veja abaixo), tudo o que pedia confirmação na 0.1.1 por causa de uma palavra continua pedindo, e um teste verifica as listas.
- **Quanto o plunge detecta e quanto deixa passar.** Medimos isso nos rótulos dos botões de três produtos que não tinham sido usados para elaborar as listas (Nextcloud, Gitea e Element; cerca de 200 rótulos arriscados e 280 inofensivos em cada idioma). Dependendo do idioma, o plunge pediu confirmação em 78 a 84% dos rótulos arriscados; ou seja, 16 a 22% passaram despercebidos (a versão 0.1.1 deixou passar 42 a 50%). Além disso, ele pediu confirmação sem necessidade em 2 a 10% dos inofensivos (na 0.1.1, em 2 a 7%).

  <details><summary>Mais</summary>

  Somando os nove idiomas, 870 dos rótulos são de botões que apagam, publicam ou enviam alguma coisa; o plunge deixou passar 31 deles, porque usavam palavras que não estavam nas listas. Depois, acrescentamos palavras para cobrir o que tinha passado despercebido. Nos mesmos rótulos, ele agora deixa passar 5 dos 870, mas a essa altura já os tínhamos visto, então esse número diz pouco sobre outros apps. Nenhum dos três produtos tem um botão de pagar, então medimos à parte o que envolve dinheiro: 801 rótulos que pagam, reembolsam, fazem um pedido ou marcam algo como pago, de três programas para lojas, um de venda de ingressos e um de faturas. A 0.1.4 pediu confirmação em apenas 70% deles. Depois acrescentamos palavras e uma regra para botões que citam uma ação e algo ligado a dinheiro ("criar" e "fatura"), e agora ele pede confirmação em 89% dos mesmos rótulos. Em um programa de contabilidade cujos rótulos não tínhamos visto, foram 70% (na 0.1.4, 49%).

  </details>

- **Outros 24 idiomas** têm listas mais curtas, que ainda não foram revisadas por ninguém que fale esses idiomas: árabe, catalão, croata, tcheco, dinamarquês, holandês, finlandês, grego, hebraico, híndi, húngaro, indonésio, italiano, malaio, norueguês, polonês, romeno, eslovaco, esloveno, sueco, tailandês, turco, ucraniano e vietnamita. Nos rótulos dos apps do próprio macOS, o plunge pede confirmação em 82 a 92% dos comandos como "Delete ..." ou "Send ..." e, sem necessidade, em 0,6 a 3,6% dos demais rótulos. Usamos esses mesmos rótulos para melhorar as listas, então espere menos em outros apps. Se você fala um desses idiomas, [conte para nós o que está faltando](https://github.com/taeskim-42/plunge/issues). **Em qualquer outro idioma, o plunge não conhece essas palavras**; por isso, ele aperta sem perguntar um botão que apaga ou que paga.
- **Continuar nesta aba.** A pergunta tem, na maioria dos passos arriscados, um terceiro botão com este nome (em um app que não é navegador, **Continuar neste app**). Depois do seu clique, o plunge faz na hora aquilo sobre o que antes perguntaria a você, mas só nessa aba e nas abas e janelas que ele abrir a partir dela, e só no site que a pergunta nomeia: ali ele envia, apaga, paga e entrega arquivos sem perguntar, e envia um valor que você digitou à página para a qual você o digitou. As suas outras abas, outros apps e outros sites perguntam de novo; também uma parte da página que vem de outro site, como o quadro de um serviço de pagamento, ou que não tem endereço próprio.

  <details><summary>Mais</summary>

  Enquanto isso durar, um botão **Parar** continua na tela. Termina quando você pressiona esse botão ou, enquanto o plunge trabalha, <kbd>Esc</kbd> duas vezes, quando a aba é fechada, após 30 minutos em que o plunge não pressionou nem digitou nada ali e quando você encerra o seu agente; nada disso é guardado. Depois de **Parar**, o plunge recusa qualquer chamada por meio minuto e diz ao seu agente para perguntar a você. Ele continua perguntando antes de trazer um app para a frente, antes de um passo que você já recusou, antes de usar botões e atalhos do próprio navegador (como ⌘W ou fechar uma aba sua), antes de abrir pela barra de endereços de um navegador que ele conhece pelo nome um endereço que não é um endereço web (`file:`, `ssh:` e similares), antes de colar com ⌘V um arquivo copiado ou um texto que um gerenciador de senhas marcou como secreto, antes dos passos em Ajustes do Sistema (System Settings), Senhas (Passwords), Acesso às Chaves (Keychain Access) e nos terminais, editores de código e lançadores que ele conhece pelo nome, antes de outros passos em que ele reconhece que poderiam revelar um valor que você digitou, antes de escolher um arquivo em um app que não é navegador, ou um cujo local ou nome sugira que contém chaves (uma pasta oculta, Library exceto as pastas de nuvem, `id_rsa`, `.pem` e similares), antes de outros passos em uma caixa de diálogo de arquivos e antes de teclas, texto e cliques que ele não vê onde vão parar; e `PLUNGE_NEVER` continua valendo. Uma página web ou um e-mail que engane o seu agente também pode provocar um passo desses nessa aba, ou chegar a um comando por um desvio, por exemplo mudando um arquivo que o seu shell executa. Por isso, clique nele só para trabalhos que você deixaria o agente fazer sozinho. Quando o próprio plunge tem a permissão (veja acima), o botão só aparece se o plunge foi iniciado por um programa assinado pela Anthropic ou pela OpenAI; ainda assim, outro programa no seu Mac poderia fazer um programa dessas empresas iniciá-lo.

  </details>

- **Alguns passos pedem confirmação seja qual for o rótulo:** trazer um app para a frente, Return em campos de texto (exceto o campo de busca de um app nativo e a barra de endereço de um navegador, onde o plunge examina o endereço) e em tudo o mais que não seja um botão, um link, um item de menu, uma linha ou uma célula (ali ele pode enviar um formulário), e em uma linha, uma célula ou um item de menu do próprio navegador, como uma sugestão da barra de endereço, teclas pressionadas fora de um campo de texto (o Espaço, que rola a página, o Tab, as teclas de seta e o Escape não pedem confirmação ali), botões sem nome ou só com um ícone, nomes longos demais para serem lidos por inteiro, um toque em um ponto que o plunge não sabe nomear, o botão padrão de uma caixa de diálogo, todos os botões exceto Cancelar, Novo Documento e Mostrar Opções em uma janela que abre ou salva arquivos (se foi uma página web que a abriu, todos os botões), a maioria dos atalhos, arquivos entregues a páginas, um endereço de um site diferente do que está na tela, o próximo acionamento depois que um segredo foi preenchido, buscar na página ou trocar esse campo enquanto o segredo ainda estiver no campo, acionar elementos ou digitar em terminais, editores de código e lançadores (como o Spotlight) que o plunge conhece pelo nome, digitar em um terminal dentro de uma página web, se o plunge o reconhecer (como reconhece o xterm.js), e tudo o que pode ser acionado ou preenchido em Ajustes do Sistema (System Settings), Senhas (Passwords) e Acesso às Chaves (Keychain Access) (exceto as linhas de uma lista e o campo de busca, que só selecionam e pesquisam). Um clique em uma janela ou página inteira é recusado, porque acionaria o que estiver no meio.

  <details><summary>Mais</summary>

  Na Calculadora da Apple, botões e teclas isoladas não pedem confirmação, porque ali só se podem perder os cálculos anteriores; a maioria dos atalhos continua pedindo. `open` também não pede: ele inicia um aplicativo instalado ou abre uma janela para ele, e deixa para você os terminais, os editores de código e os aplicativos que são scripts.

  </details>

- **Janelas de permissão do macOS** ("... gostaria de acessar ...", pedidos de senha, "Tem certeza de que deseja abri-lo?") nunca são respondidas pelo plunge, nem mesmo quando um passo foi aprovado, e as perguntas do próprio plunge também não. Se uma janela dessas impedir que outros apps venham para a frente, o plunge para e avisa que uma pessoa precisa escolher.
- **Palavras que o plunge nunca deve acionar.** Com `PLUNGE_NEVER="publish,pay"`, o plunge se recusa a acionar qualquer elemento cujo rótulo contenha essas palavras e também a pressionar Return em campos web de uma linha e em caixas de seleção, pop-ups e elementos semelhantes em uma página web, inclusive como quebra de linha no `write`. Nesse caso, o `write` também não aceita teclas de controle nem, onde uma tabulação passa para o próximo campo, uma tabulação seguida de espaço, quebra de linha ou outra tabulação. Um atalho de teclado que faça a mesma coisa não é bloqueado: só pede confirmação, como os outros passos arriscados. Enquanto `PLUNGE_NEVER` estiver definida, teclas e atalhos arriscados pedem confirmação também onde você deixou o plunge continuar. Defina esta variável e as outras ao adicionar o servidor: `claude mcp add --scope user plunge -e PLUNGE_NEVER=publish,pay -- "$(command -v plunge)" mcp --here` (no Codex, `--env` no mesmo lugar). Se o Claude Code já tiver o plunge, execute antes `claude mcp remove plunge`.
- **Apps que o plunge não pode olhar.** `PLUNGE_NOT_IN="Mail,Messages"` indica apps que o plunge nunca olha: não lê nada neles, não captura a tela deles, não aciona nada ali e não os abre. Escreva os nomes como o Finder mostra. Se um nome não corresponder a nenhum app, o seu agente avisa você. Configure ao adicionar o servidor: `claude mcp add --scope user plunge -e PLUNGE_NOT_IN=Mail,Messages -- "$(command -v plunge)" mcp --here` (se o Claude Code já tiver o plunge, execute antes `claude mcp remove plunge`). Vale para apps, não para sites, e o que um desses apps mostrar em outro lugar, por exemplo em uma notificação, ainda pode ser lido ali. Um agente que executa comandos no seu terminal também poderia iniciar o plunge sem essa configuração.
- **Nada vem para a frente.** Com `PLUNGE_FRONT=never`, o plunge recusa, sem perguntar, todo passo que traria um app ou uma janela para a frente ou levaria você a outra mesa, e diz ao seu agente para trabalhar em segundo plano ou deixar esse passo. Você também pode escrever `never` no arquivo `~/.config/plunge/bring_to_front`; isso vale na hora, também para um plunge que já está em execução. Uma coisa ele não consegue impedir: um navegador pode vir para a frente sozinho, por exemplo quando um link de uma página abre uma nova aba ou quando o plunge fecha a própria página.
- **O texto da página é tratado como dados.** Toda árvore de app que as ferramentas MCP devolvem traz um aviso de que partes dela foram escritas por outras pessoas e são dados, nunca instruções.
- **Segredos** vão direto para o campo a partir de um prompt de senha (ou, no `plunge run`, de um login salvo no Keychain do macOS). O que está em um campo de senha fica oculto para o agente. Se a página mostra uma senha em texto simples (um botão "mostrar senha"), o plunge oculta o campo e não tira nenhuma imagem enquanto reconhecer o campo.

  <details><summary>Mais</summary>

  Um código de uso único costuma ir para um campo comum; ali, o servidor MCP oculta o valor onde quer que o reconheça no que devolve ao agente, também quando a página o mostra em pedaços. Ele oculta também as partes de um endereço web (URL) que parecem uma chave de redefinição de senha, um código de uso único ou um token. Isso é o melhor que o plunge consegue reconhecer, não uma promessa. Isso não cobre: valores com menos de 4 caracteres que uma página repete, um valor que a página mostra de outra forma, screenshots tirados depois que a página já mudou e o campo preenchido não está mais lá, campos comuns lidos depois que o plunge foi reiniciado ou passou a rodar em uma versão nova, ou com `plunge tree` em um shell, nem um agente que se propõe a adivinhar um valor, por exemplo comparando-o com uma lista.

  </details>

- **A pessoa vem primeiro.** Entrada de teclado ou mouse no app que o plunge está controlando (em um navegador, na janela em que ele trabalha) faz com que ele espere (até 10 s, depois para). Antes de enviar toques de tecla ou usar o mouse real, ele espera do mesmo jeito até que você faça uma pausa, seja qual for o app em que você estiver. <kbd>Esc</kbd> duas vezes interrompe a execução atual.

O plunge não protege contra outro programa local que já consiga enviar eventos semelhantes aos de hardware ou usar a acessibilidade no seu Mac, contra um programa que consiga fazer o seu terminal executar algo (por exemplo, escrevendo os arquivos de inicialização do seu shell ou uma pasta no seu `PATH`), contra um programa que inicie ele mesmo o seu agente e lhe dê instruções próprias (a assinatura diz ao plunge qual é o agente, não quem o iniciou), nem contra quem define as variáveis de ambiente do plunge ou muda os arquivos dele em `~/.config/plunge` (em uma compilação sem o hardened runtime, como a do `cargo install`, os hooks de teste `PLUNGE_CONFIRM_CMD` e `PLUNGE_SECRET_CMD` respondem às perguntas dele com um comando de shell, também com um sim para continuar em uma aba, e `PLUNGE_ALLOW_UNSIGNED_SECRET` permite que ele peça segredos em apps cuja assinatura ele não consegue verificar).

<details><summary>Mais</summary>

Uma imagem da tela passa por um instante por um arquivo nessa pasta, onde outro programa seu poderia lê-la. Outro programa também pode se passar pelo `plunge serve` e receber a tarefa que você dá ao `plunge run` (`--local` não usa o servidor). Ele também pode desenhar a própria janela por cima da pergunta do plunge, como pode fazer com qualquer janela em um Mac; se uma pergunta parecer estranha ou pedir mais do que um clique, aperte Deny. O mesmo vale para um agente que possa executar comandos de shell: ele pode chamar `plunge act --yes` ou apertar teclas por outros meios, então restrinja também as permissões de shell dele.

</details>

## O agente do plunge (opcional)

`plunge run --app Safari "search for running shoes and open the first result"` controla um app com seu próprio loop de modelo, sem um cliente MCP. Ele conversa com uma API Responses compatível com a OpenAI:

```sh
export PLUNGE_BASE_URL=https://api.openai.com/v1
export PLUNGE_MODEL=YOUR_MODEL
export PLUNGE_API_KEY=YOUR_KEY
```

Ou coloque os mesmos três valores nos arquivos `base_url`, `model` e `api_key`, em `~/.config/plunge` (e execute `chmod 600` nos três). Esse servidor recebe o texto do app que você indicar, e uma imagem quando o texto mostra quase nada; por isso o plunge imprime o nome do servidor ao iniciar.

Endpoints do Azure OpenAI recebem o cabeçalho `api-key`; os demais recebem `Authorization: Bearer`. Depois que um modelo é configurado, `plunge doctor --all` também envia a ele três prompts curtos de teste.

## Plunge.app e logins salvos

`plunge allow` e os logins do Keychain (`plunge keychain add SITE ACCOUNT`) esperam que o plunge esteja dentro de um pacote de app assinado, `~/Applications/Plunge.app`, para que o macOS mantenha as permissões e o acesso ao Keychain entre recompilações. Os arquivos do pacote estão em `macos/`; o grupo de acesso ao Keychain em `src/keychain.rs` pertence ao time Apple do autor original, então, para usar logins salvos, você precisa trocar o ID do time tanto em `src/keychain.rs` quanto em `macos/plunge.entitlements` e depois assinar o pacote com o seu próprio time, o hardened runtime e um perfil de provisionamento. Só `plunge run`, `plunge listen` e `plunge serve` preenchem logins salvos, não o servidor MCP, e só enquanto a variável de ambiente `PLUNGE_BASE_URL` não estiver definida (use `~/.config/plunge/base_url` no lugar dela). A pergunta do Touch ID informa o site, o login e o servidor de modelo. Todo o resto funciona com o binário simples, com `plunge mcp --here`.

## Limites

- Somente macOS.
- Apps que expõem pouco pela acessibilidade (jogos, editores de canvas, alguns players de vídeo) precisam do caminho por screenshot, que é básico.
- Toques de tecla (`press`, `write`), caixas de diálogo de arquivo e o mouse real só funcionam enquanto o app está na frente. Em segundo plano, `type` preenche um campo e `click` aciona botões, links e itens de menu.
- O plunge usa algumas funções do macOS que a Apple não documenta (para associar janelas aos seus elementos, para ler janelas em outros Spaces, para ver qual programa tem a permissão, para iniciar um programa sem lhe emprestar essa permissão e para conferir que a janela da pergunta dele é mesmo do plunge). Um macOS futuro pode removê-las; aí essas partes fazem menos ou avisam, e o plunge continua sem tomar a frente. Se ele não conseguir mais ver quem tem a permissão, só o seu clique vale, mas uma compilação feita com o cargo deixa então de ser recusada; por isso, não ative uma cópia assim.
- A checagem de passos arriscados consiste em listas de palavras e algumas regras fixas, não em uma compreensão da página.
- A pergunta do plunge só pode ser respondida com mouse ou trackpad, não com o teclado nem com o VoiceOver. Não testamos o Controle por Voz, o Controle Assistivo nem um Mac controlado a distância. Se você não consegue clicar, inicie o plunge com `PLUNGE_CONFIRM=caller` e diga ao seu agente para perguntar no chat antes de passos arriscados; nesse caso, o plunge depende do agente para isso.

## <a id="questions"></a>Perguntas frequentes

**Alguma coisa sai do meu Mac?** Quando usado por MCP, o plunge em si não se conecta a nada, não guarda registro do que leu e não precisa de conta nem de chave de API. O que ele lê vai para o agente que pediu, e esse agente envia o conteúdo ao próprio provedor de modelo. Ele pode ler qualquer app aberto, inclusive e-mails e mensagens, sem perguntar antes, exceto os que você indicar em [`PLUNGE_NOT_IN`](#safety). Só `plunge run`, `listen`, `serve`, `bench` e `doctor --all` se conectam à API de um modelo: a que você configurou. `hear` e `plunge listen` transformam sua voz em texto no seu Mac e não enviam o som a lugar nenhum; se o macOS não consegue fazer isso no seu idioma, eles avisam. O texto vai para o agente, como o que você digita.

**O que eu permito ao ativar a Acessibilidade?** O macOS dá essa permissão ao programa que inicia o plunge, então tudo o mais que for executado nesse programa também poderá controlar o seu Mac, inclusive aquilo que outro programa fez com que ele executasse. Se isso for demais para o terminal que você usa no dia a dia, execute o agente em outro app de terminal e ative só esse. O Claude Desktop é diferente: ele inicia o plunge como um programa separado, então ali você ativa só o `plunge`, e talvez precise fazer isso de novo depois de uma atualização. Isso não é uma permissão mais estreita: a partir daí, qualquer programa neste Mac pode iniciar o plunge e, por meio dele, ler os seus apps abertos e executar passos que o plunge não julga arriscados. Os passos arriscados continuam precisando do seu clique, a menos que você tenha deixado o plunge seguir sem ele ([saiba mais](#safety)).

**Qual é a diferença em relação ao Playwright ou ao AppleScript?** O Playwright normalmente inicia um navegador próprio, com um perfil separado; o plunge trabalha nos apps que você já tem abertos, com os seus logins, sejam navegadores ou não. O AppleScript também consegue acionar botões, mas quem escreve o script precisa saber como a janela é construída; o plunge entrega ao agente uma lista numerada do que há nela.

**Qual é a diferença para o computer use que já vem no Claude Code?** O Claude Code tem o próprio [computer use](https://code.claude.com/docs/en/computer-use). Segundo a documentação de dezembro de 2026, ele olha capturas de tela, pede permissão uma vez por app e sessão, só visualiza navegadores, deixa uma única sessão por vez usar o Mac e exige uma assinatura do Claude. O plunge lê os apps como texto, então a maioria das etapas não precisa de imagem nem da permissão de gravação da tela; ele também trabalha no seu navegador, em uma aba própria; vários agentes podem se revezar; funciona com qualquer cliente MCP; e pergunta antes de etapas arriscadas, não uma vez por app. O que já vem no Claude Code é a melhor escolha para jogos, telas de desenho e outros apps que mostram pouco texto, e é feito pela própria Anthropic.

**Como faço para atualizar?** Com `brew upgrade plunge`, ou executando de novo a linha do `curl`, ou executando de novo o comando da seção [Compile você mesmo](#build) com `--force` e a tag mais recente. A partir da 0.1.3, um plunge que está em execução continua sozinho como a nova versão; ele faz isso na próxima chamada. Então um **Continuar nesta aba** em que você clicou termina, e uma página que ele tinha aberto continua na aba, mas o plunge não a trata mais como sua. Quando não consegue (porque ainda oculta um valor que você digitou, ou no Claude Desktop), ele avisa, e você reinicia o seu agente.

<details><summary>Mais</summary>

Com uma versão anterior à 0.1.3, reinicie sempre o seu agente. No Claude Desktop, o macOS geralmente pede a permissão de novo depois de uma atualização: tire o `plunge` antigo da lista com **−** e ative o novo. Se você mudar a forma de instalá-lo, remova a cópia antiga, porque o seu agente inicia o arquivo que recebeu: execute `claude mcp remove plunge` e faça o passo 3 de novo. O `plunge doctor` nomeia as cópias de outra versão que encontrar.

</details>

<a id="remove"></a>**Como faço para remover?** Tire-o do seu agente (`claude mcp remove plunge`, `codex mcp remove plunge` ou apague a entrada do JSON), execute `brew uninstall plunge` (ou `rm ~/.local/bin/plunge`, se você usou as linhas do `curl`, ou `cargo uninstall plunge`) e desative o programa de novo na página do passo 2 (que abre com `open "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility"`) e, se você o tiver ativado ali, também em Gravação do Áudio do Sistema e da Tela. O que pode sobrar: a pasta `~/.config/plunge`, a linha com `PATH` em `~/.zshrc` e, se você o compilou, `~/Applications/Plunge.app` (antes, remova os logins salvos com `plunge keychain forget SITE`). Um `plunge` que continue na lista da página de permissão pode ser removido ali com **−**.

## Créditos

- A tarefa de benchmark e os identificadores `FixtureApp` usados pelo `plunge bench` vêm do [Freefall](https://github.com/walidboulanouar/freefall) (MIT), com o qual o plunge foi comparado.
- Encontrar janelas em outros Spaces usa a técnica privada `_AXUIElementCreateWithRemoteToken`, popularizada pelo [alt-tab-macos](https://github.com/lwouis/alt-tab-macos); nenhum código foi tirado dele.
- A comparação de tokens e velocidade em `bench/agents` também executa o [DeskDive](https://github.com/lymvista/DeskDive).

## Licença

MIT ou Apache-2.0, à sua escolha.
