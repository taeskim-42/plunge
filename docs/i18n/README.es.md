<p align="center">
  <img src="../../assets/plunge-icon.png" width="128" alt="plunge icon">
</p>

<h1 align="center">plunge</h1>

<p align="center">
  <b>Deja que Claude Code y otros agentes de IA usen las aplicaciones de tu Mac.</b><br>
  La mayoría de los pasos no necesitan capturas de pantalla ni tocan tu ratón. Tus aplicaciones casi siempre se quedan detrás, y plunge pregunta antes de traer una al frente.
</p>

<p align="center">
  <a href="../../README.md">English</a> · <a href="README.ko.md">한국어</a> · <a href="README.ja.md">日本語</a> · <a href="README.zh-CN.md">简体中文</a> · Español · <a href="README.pt-BR.md">Português</a> · <a href="README.de.md">Deutsch</a> · <a href="README.fr.md">Français</a> · <a href="README.ru.md">Русский</a>
</p>

---

Tú lo pides con palabras sencillas y tu agente (Claude Code, Codex u otro) se encarga de hacer clic y de escribir en tus aplicaciones reales: Safari, Chrome, Finder, Calculadora, formularios de páginas web. La primera tarea está a unos 5 minutos.

plunge lee una aplicación igual que un lector de pantalla, como una lista corta de botones y campos numerados, y los pulsa a través de la misma parte de macOS (la accesibilidad). Así es rápido, gasta pocos tokens y te deja seguir trabajando.

<p align="center">
  <img src="../../assets/demo.gif" width="700" alt="Un formulario de contacto en Google Chrome se rellena solo, campo por campo, con un pequeño cursor de agente de color morado. Después, un diálogo pregunta: Allow this in Google Chrome? claude-code quiere que plunge pulse Send. Allow o Deny.">
</p>

Aquí, Claude Code rellena el formulario de una página de prueba. Antes de pulsar Send, plunge te pregunta. Algunos botones arriesgados se le escapan (en nuestras pruebas, aproximadamente uno de cada cinco, y hasta uno de cada tres cuando hay dinero de por medio), así que quédate frente al Mac mientras trabaja ([detalles](#safety)). (Una sola grabación a velocidad real, con partes recortadas.)

## Primeros pasos

Necesitas un Mac con macOS 14 o posterior y un agente como Claude Code. plunge es gratis y no necesita cuenta ni clave de API; tu agente usa su plan de siempre. [Desinstalarlo](#remove) lleva un minuto. Hasta ahora solo se ha probado en Macs con Apple Silicon y macOS 26 y 27, y todavía no tiene una firma de pago de Apple ([más información](#macs)). Lo que lee en tus aplicaciones va a tu agente y, de ahí, al proveedor de modelos del agente ([más información](#questions)).

Pega los comandos de abajo en una ventana de Terminal en la que no esté abierto Claude Code (<kbd>Cmd</kbd>+<kbd>N</kbd> abre una nueva).

### 1. Instala plunge

Con [Homebrew](https://brew.sh):

```sh
brew install taeskim-42/tap/plunge
```

¿No tienes Homebrew? Estas dos líneas hacen lo mismo sin él:

```sh
mkdir -p ~/.local/bin && curl -fsSL https://github.com/taeskim-42/plunge/releases/latest/download/plunge-macos-universal.tar.gz | tar -xz -C ~/.local/bin plunge
echo 'export PATH="$HOME/.local/bin:$PATH"' >> ~/.zshrc && source ~/.zshrc
```

Para ver si ha funcionado, ejecuta `plunge --version`: muestra `plunge` y un número. Si no, consulta [Si algo falla](#fails).

### 2. Permite que controle las aplicaciones

> **Antes de activar este permiso:** macOS se lo da a toda tu aplicación de terminal, no solo a plunge. Mientras esté activado, todo lo que se ejecute en ella puede leer y controlar las aplicaciones de tu Mac, incluidos el correo y los mensajes ([más información](#questions)). ¿Solo quieres probar plunge? Desactívalo en la misma página cuando termines. Para el uso diario, es más seguro tener una segunda aplicación de terminal (por ejemplo, iTerm) solo para tu agente.

Si tu agente no se ejecuta en una terminal (Claude Desktop, VS Code), sigue [Otros agentes](#others). Todos los demás, en la aplicación de terminal en la que se ejecuta tu agente:

```sh
plunge doctor
```

Si dice `ready:`, sigue con el paso 3. Si dice `not ready:`, ejecuta el comando que muestra: se abre una página con interruptores. Activa ahí el programa que nombra. Si usas Claude Code en Terminal, es Terminal, no plunge ni Claude. Si no aparece en la lista, haz clic en **+** y elígelo (Terminal está en Aplicaciones → Utilidades). Es posible que macOS te pida la contraseña.

Después ejecuta `plunge doctor` otra vez. ¿Sigue diciendo `not ready:`? Cierra el programa (<kbd>Cmd</kbd>+<kbd>Q</kbd>), ábrelo de nuevo e inténtalo una vez más.

### 3. Añádelo a tu agente

Claude Code:

```sh
claude mcp add --scope user plunge -- "$(command -v plunge)" mcp --here
```

Para que plunge no mire en Mail ni en Messages ([hasta dónde llega](#safety)), usa esta línea en su lugar (¿ya lo habías añadido? Ejecuta antes `claude mcp remove plunge`):

```sh
claude mcp add --scope user plunge -e PLUNGE_NOT_IN=Mail,Messages -- "$(command -v plunge)" mcp --here
```

Codex:

```sh
codex mcp add plunge -- "$(command -v plunge)" mcp --here
```

Ha funcionado si la respuesta dice `Added` (`already exists` significa que ya se había añadido antes; si fue con la 0.1.0 o la 0.1.1, consulta [más abajo](#old)). **Si tu agente está abierto, ciérralo y vuelve a abrirlo** (Claude Code: `/exit` y luego `claude`). Más: [Otros agentes](#others).

### 4. Dale una primera tarea

Primero, mueve la ventana de tu terminal a un lado para poder ver la Calculadora cuando se abra. Después, pídele esto a tu agente:

```
Use plunge to work out 127 × 46 in Calculator.
```

La primera vez, tu agente te pregunta en la terminal antes de usar plunge, quizá más de una vez: elige **Yes** si la pregunta nombra a plunge. En la Calculadora no pasa nada hasta que respondas. Después se abre la Calculadora, un pequeño cursor morado muestra cada tecla que se va pulsando y el resultado es 5.842. Para detener plunge en cualquier momento mientras trabaja, pulsa <kbd>Esc</kbd> dos veces.

Si recibes una respuesta pero no se ha abierto la Calculadora, es que no se ha usado plunge: escribe `/mcp` en Claude Code para ver si está conectado y consulta [Si algo falla](#fails).

Después, prueba con algo tuyo, por ejemplo: `Use plunge to look at my front Safari window and tell me what it is about.`

## Más sobre la puesta en marcha

### <a id="fails"></a>Si algo falla

| si ves | haz esto |
|---|---|
| `command not found: plunge` | abre una ventana nueva de la terminal; si eso no lo soluciona, repite el paso 1 de la misma forma que antes (un error ahí significa que la descarga ha fallado); si usaste `cargo install`, ejecuta la línea de `PATH` que se indica en «Compílalo tú mismo» |
| `not ready:` otra vez después de activar el interruptor | comprueba que está activado el interruptor del programa que indica esa línea; después, sal de ese programa (<kbd>Cmd</kbd>+<kbd>Q</kbd>), vuelve a abrirlo y ejecuta `plunge doctor` una vez más |
| `Missing a command after the server name` | tu terminal no encuentra plunge; haz lo mismo que en la primera fila de esta tabla |
| `Failed to connect` | ejecuta `claude mcp remove plunge`, comprueba que `plunge --version` funciona y después vuelve a añadirlo con el comando del paso 3 |
| `Not checked` en `claude mcp list` | inicia `claude` una vez en la carpeta en la que ejecutaste `claude mcp list` |
| `plunge may not use Accessibility yet` | ejecuta el comando `open` que aparece en el mensaje y activa el programa que se indica en él; dentro de tmux es `tmux`, no tu terminal |
| `nothing readable` | la aplicación no tiene ninguna ventana abierta o no contiene nada que plunge pueda leer; abre una ventana y vuelve a intentarlo |
| `no running app named` | usa uno de los nombres que aparecen en el mensaje |
| `another plunge:` en la respuesta de `plunge doctor` | todavía hay una copia más antigua en este Mac, y puede que tu agente sea quien la inicia: quita esa copia, ejecuta `claude mcp remove plunge` y repite el paso 3 |
| `this step works only in front` | plunge no trae las aplicaciones al frente por sí solo; trae tú la aplicación al frente o haz clic en **Solo ahora** cuando tu agente le pida a plunge que lo haga |
| `N processes are named` | hay más de una copia abierta; dile a tu agente a cuál de los números de proceso (`pid`) de la lista te refieres |

Si prefieres buscar a mano la página de los interruptores: está en Ajustes del Sistema, en Privacidad y seguridad, y su nombre depende de la versión de macOS. Se llama **Accesibilidad** hasta macOS 26 y **Control de dispositivos y acceso a datos** en macOS 27.0 a 27.2. A partir de la 27.3, al parecer se llama **System & App Protection Override** (es el nombre en inglés; no sabemos cuál es en español); nosotros no hemos visto esa versión. Según la [documentación de Anthropic](https://code.claude.com/docs/en/computer-use), ahí hay que añadir el programa con **+** y elegir después **Override System Protections**, no **Choose Apps**. No es la sección independiente Accesibilidad, donde están VoiceOver y Zoom.

### <a id="others"></a>Otros agentes

Sirve cualquier cliente MCP que pueda iniciar un programa. La mayoría acepta esta entrada en un archivo JSON. En `command`, escribe la ruta que muestra `command -v plunge` (en un Mac con Intel, Homebrew usa `/usr/local/bin/plunge`):

```json
{"mcpServers": {"plunge": {"command": "/opt/homebrew/bin/plunge", "args": ["mcp", "--here"]}}}
```

| cliente | qué hacer |
|---|---|
| Claude Desktop | pon la entrada en `~/Library/Application Support/Claude/claude_desktop_config.json`; después, sal de la aplicación y vuelve a abrirla; cuando el agente use plunge por primera vez, macOS pide el permiso; activa el propio `plunge` ([qué permite eso](#questions)) y nada más. Usa para esto la versión de Homebrew o de `curl`; una copia compilada con cargo se niega a funcionar así ([por qué](#safety)) |
| VS Code (Copilot) | ponla en `~/.copilot/mcp-config.json`, añadiendo `"type": "stdio"` y `"tools": ["*"]` |
| Gemini CLI | ejecuta `gemini mcp add --scope user plunge "$(command -v plunge)" mcp --here` |

Si tu agente se ejecuta dentro de otra aplicación, esa aplicación es el programa que tienes que activar, en la página del paso 2. Para ver su nombre, deja que el agente ejecute `plunge doctor`.

`--here` significa: usa el permiso del programa que inició plunge. No lo quites, salvo que hayas compilado `Plunge.app` (ver más abajo), que puede tener permisos propios.

### Imágenes de la pantalla

**Grabación de pantalla y del audio del sistema**, también en Privacidad y seguridad, es opcional. plunge solo captura la ventana de una aplicación cuando el agente lo pide o, en `plunge run`, cuando la aplicación no muestra casi nada en su árbol de accesibilidad.

### <a id="macs"></a>En qué Mac funciona y por qué no hay una descarga normal

Está compilado para Mac con Apple Silicon o Intel y macOS 14 o posterior. Por ahora solo se ha probado en Apple Silicon con macOS 26 y 27; si lo pruebas en un Mac con Intel, abre un issue y cuenta cómo te ha ido.

plunge todavía no tiene una firma de pago de Apple (Developer ID), así que macOS bloquea las copias descargadas con un navegador web. Los comandos del paso 1 son el método de instalación admitido. macOS no comprueba lo que descargan estos comandos. Si quieres compararlo tú mismo, el sha256 del archivo está en las [notas de la versión](https://github.com/taeskim-42/plunge/releases/latest) (Homebrew lo hace por ti).

### <a id="build"></a>Compílalo tú mismo

Solo si ya usas Rust (1.88 o posterior, con las herramientas de línea de comandos de Xcode); tarda unos minutos:

```sh
cargo install --locked --git https://github.com/taeskim-42/plunge --tag v0.1.5 plunge
```

Usa siempre el comando completo: `cargo install plunge` a secas buscaría en crates.io un paquete con ese nombre, y plunge no está allí. Si después tu shell no encuentra `plunge`, ejecuta `echo 'export PATH="$HOME/.cargo/bin:$PATH"' >> ~/.zshrc` y abre una ventana nueva de la terminal.

### <a id="old"></a>¿Ya tienes la versión 0.1.0 o la 0.1.1?

**Actualízala, por favor.** Esas versiones podían hacer pasos arriesgados sin preguntarte: pulsar un botón en una ventana de permisos de macOS o en medio de una ventana, o pulsar Return en algunos cuadros de mensaje ([detalles](https://github.com/taeskim-42/plunge/releases/tag/v0.1.3)). Solo se podían instalar con cargo, así que quita la copia antigua con `cargo uninstall plunge`, instala plunge como en el paso 1, comprueba que `plunge --version` indica 0.1.5 (si indica menos, la copia antigua sigue ahí), ejecuta `claude mcp remove plunge` (o lo equivalente para tu agente) y repite el paso 3. O sigue con cargo (no para Claude Desktop): ejecuta el comando de [Compílalo tú mismo](#build) con `--force` añadido y después reinicia tu agente. Si habías activado el propio `plunge` o una `Plunge.app` tuya en la página del paso 2, quita esa entrada de la lista con **−** y borra la `Plunge.app` antigua: mientras siga ahí, cualquier programa puede seguir usándola. Si habías firmado esa `Plunge.app` con tu propio equipo de Apple, macOS no puede distinguir una copia de la antigua de la nueva, así que dale al paquete nuevo otro `CFBundleIdentifier` antes de activarlo.

## Qué ve el agente y qué envía

plunge es un solo programa, escrito en Rust. Esto es lo que un agente recibe de él y lo que le envía de vuelta:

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

`open` inicia Calculadora si está cerrada. A partir de ahí, cada pulsación tarda unos 10 ms, con Calculadora en segundo plano y el ratón donde lo dejaste. Los nombres de los botones y los campos son los que muestra la aplicación, así que en un Mac configurado en otro idioma son distintos; los `@identifiers` no cambian.

El servidor tiene tres herramientas:

| herramienta | qué hace |
|---|---|
| `observe` | los elementos de la aplicación, uno por línea con un `#index` (`all_text: true` para la página entera, `screenshot: true` para una imagen) |
| `act` | líneas de comandos ejecutadas en orden; devuelve lo que hizo cada una y lo que cambió en el árbol, o el árbol entero si cambió mucho (`PLUNGE_TREE=whole`: el árbol entero cada vez) |
| `hear` | espera a que mantengas pulsada la tecla option derecha, hables y la sueltes, y devuelve tus palabras. Para trabajar con la voz en Claude Code, escribe `/mcp__plunge__talk`. Necesita macOS 26 o posterior. Mientras la banda de la parte inferior de la pantalla muestra tu tarea, con pulsar esc una vez detienes al agente en su siguiente paso, y la app que está delante no recibe ese esc; en un campo de contraseña, la banda muestra además un botón para detenerlo. Una orden que esté ejecutando en otro sitio en ese momento llega hasta el final. Donde plunge tiene el permiso por sí mismo (en Claude Desktop o con `Plunge.app`), solo pueden usarlo los agentes firmados por Anthropic u OpenAI. |

Comandos de `act`:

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

`SEL` es el `#N` de la última respuesta que lo nombra, una `"exact label"`, un `@identifier`, o `new:N` para algo que apareció después.

## Por qué otra herramienta de computer use

La mayoría de las herramientas de computer use miran capturas de pantalla y mueven el ratón. Funciona con cualquier cosa que puedas ver, pero cada paso cuesta una imagen, una estimación del modelo sobre coordenadas de píxeles y tu ratón.

plunge parte del otro extremo:

- **El árbol, no los píxeles.** `observe` devuelve unos pocos KB de texto (52 lecturas en uso diario: mediana 1,5 KB, máximo 12 KB; las páginas web muy largas, que no estaban entre esas lecturas, llegan a ocupar entre 16 y 24 KB) como `#27 textfield "Email address" value=""`. El agente dice `type #27 "me@example.com"` en lugar de adivinar coordenadas.
- **En segundo plano.** Los botones se pulsan con `AXPress` y los campos se rellenan a través de la accesibilidad, así que la ventana no tiene que estar al frente y el puntero no se mueve. En Google Chrome (159 o posterior) el agente abre páginas con `visit`; cuando pasa a otra dirección, plunge cierra la página que tenía.

  <details><summary>Más</summary>

  Mientras Chrome está detrás, se queda ahí, y plunge trabaja en una pestaña propia; cuando vuelves a esa ventana, la pestaña que dejaste está otra vez delante en cuanto termina el paso o la pregunta en curso. Si esa ventana sigue a la vista junto a la aplicación que usas, ves en ella la página de plunge mientras este trabaja y hasta 25 segundos después. Si haces clic en un campo, un botón o un enlace de la página de plunge, o respondes a su pregunta mientras miras la página, esta se queda ahí hasta que dejes esa ventana. Mientras tu cursor esté en un campo de texto de la página, esta se queda también si vas a otra aplicación, por ejemplo para copiar una contraseña. Mientras usas Chrome, o cuando no tiene ninguna ventana en el escritorio que usas, plunge abre una ventana propia: espera a que lleves tres segundos sin tocar el teclado ni el ratón, avisa con una pequeña señal, y entonces la ventana puede quedar por un momento encima de la tuya. Si Chrome no tiene ninguna ventana en tu escritorio, o está detrás y solo tiene abiertas ventanas de Incógnito, plunge te pregunta antes (salvo que le hayas dejado continuar en esa pestaña), porque Chrome pasa entonces al frente por un momento: en nuestras pruebas casi siempre menos de 0,1 segundos, y medio segundo en una máquina lenta. Tu pantalla sigue en tu escritorio. Si no haces una pausa, o si estás a pantalla completa, no abre nada. Chrome no dibuja nada en una ventana que otras tapan por completo, así que, cuando una página que abrió plunge está en una ventana así, plunge la mueve un poco, hasta que una línea fina de ella asoma por el borde de las demás, y la devuelve a su sitio cuando vuelves a ella, cuando el trabajo descansa y cuando plunge termina (si se cierra a la fuerza, a más tardar cuando vuelve a arrancar). Algunos pasos solo funcionan con la aplicación al frente: las pulsaciones de teclas, los diálogos de archivos y un clic real del ratón sobre algo que no ofrece ninguna acción de pulsación. plunge no toma el primer plano para ellos. Se detiene y lo dice; el agente puede entonces preguntarte con `front`, y tú decides en la pantalla. Safari y Chrome pasan al frente por sí solos en algunos pasos, sobre todo cuando un enlace o el botón de pestaña nueva abre una; plunge devuelve el primer plano a la aplicación que estabas usando, pero si el navegador está en otro escritorio, macOS puede mover tu pantalla allí por un momento.

  </details>

- **Pasos verificados.** En páginas web, tras una pulsación espera a que la página cambie (hasta 10 s si se está cargando una página nueva); tras escribir, vuelve a leer el campo; tras pegar, espera a que la página lo acepte. Si algo de esto no ocurrió, lo dice en lugar de informar de un éxito. En una página que cambia por sí sola, por ejemplo con un reloj en marcha, puede tomar ese cambio por el efecto. En un Mac muy ocupado también puede decir ok tras una pulsación que no hizo nada. Los botones de las aplicaciones nativas, `tap`, las demás teclas y `write` con un salto de línea o un tabulador no se comprueban así; el agente recibe el árbol nuevo y comprueba el resultado por sí mismo.
- **Trabaja junto a una persona.** En un navegador, plunge trabaja en una sola pestaña. Mientras trabaja, esa pestaña y su página tienen un marco morado con un botón **Detener**; si no ves la pestaña, el botón está en una pequeña señal arriba a la derecha de la pantalla. Si pasas a otra pestaña de esa ventana, plunge no hace nada allí y avisa a tu agente. Usa otra ventana u otra aplicación cuanto quieras: plunge sigue en su pestaña y solo espera mientras usas justo esa ventana. Solo cuando su pestaña está allí detrás de la tuya (vuelve a poner la tuya delante cuando vas a esa ventana y 25 segundos después de terminar su trabajo) se mantiene al margen hasta que dejes el navegador, salvo que tu agente le haga abrir una ventana propia.

  <details><summary>Más</summary>

  Si varios agentes usan plunge en el mismo navegador, se turnan. En las demás aplicaciones, la señal dice el nombre de la aplicación. Un cursor del agente muestra lo que plunge está a punto de pulsar. **Detener**, o <kbd>Esc</kbd> dos veces, termina lo que está haciendo.

  </details>

- **Los pasos arriesgados te necesitan a ti.** Por defecto, los pasos de un agente que parecen enviar, borrar, pagar, publicar o entregar un archivo a una página web abren una pequeña pregunta en la esquina superior derecha de la pantalla. No te quita el teclado, y solo un clic real tuyo aprueba el paso. El agente no puede aprobar su propia solicitud con las herramientas de plunge.

## Benchmarks

Mismo agente, mismas tareas; solo cambia la herramienta de computer use. Claude Code (`claude -p`, Claude Sonnet) recibe un solo servidor MCP a la vez (plunge, [Freefall](https://github.com/walidboulanouar/freefall) o [DeskDive](https://github.com/lymvista/DeskDive)) y cinco tareas en un Mac mini: un formulario de registro, una búsqueda en una tienda con un campo de cantidad, un editor de notas con etiquetas, una página de ajustes con pestañas y Calculadora. Cada tarea se ejecuta cinco veces por herramienta. Una ejecución cuenta como éxito solo si la página envió al servidor de pruebas local exactamente los valores esperados (o, en el caso de Calculadora, si la respuesta final del agente contenía el resultado correcto); se descartan las ejecuciones durante las cuales alguien estaba conectado por pantalla compartida.

Las medianas se calculan sobre las ejecuciones con éxito.

| herramienta | éxitos | mediana del tiempo (s) | mediana de tokens totales | mediana de tokens nuevos | mediana de tokens de salida | mediana de llamadas a herramientas | mediana del coste (USD) |
|---|---|---|---|---|---|---|---|
| deskdive | 15/25 | 27.8 | 612358 | 35339 | 2349 | 16 | 0.216 |
| freefall | 25/25 | 19.8 | 527940 | 31655 | 1264 | 19 | 0.183 |
| plunge | 25/25 | 17.2 | 218608 | 20364 | 671 | 6 | 0.105 |

Por tarea: éxitos, mediana del tiempo (s) de las ejecuciones con éxito.

| tarea | deskdive | freefall | plunge |
|---|---|---|---|
| signup | 4/5, 33.9 | 5/5, 19.8 | 5/5, 19.2 |
| shop | 5/5, 26.8 | 5/5, 20.8 | 5/5, 16.2 |
| editor | 0/5 | 5/5, 14.2 | 5/5, 14.7 |
| settings | 1/5, 40.9 | 5/5, 24.3 | 5/5, 20.2 |
| calculator | 5/5, 26.8 | 5/5, 13.1 | 5/5, 6.6 |

Configuración: plunge se ejecutó con `PLUNGE_CONFIRM=caller` y `PLUNGE_HUD=off` (sin cursor de agente y sin la opción de detenerlo pulsando <kbd>Esc</kbd> dos veces), y Freefall con `confirmations = false`, así que el propio agente podía aprobar los pasos arriesgados. Las ejecuciones de Freefall son de una segunda tanda, hecha justo después de las demás: en una primera tanda, con sus confirmaciones activadas, se negó a escribir en las páginas de registro y de notas y terminó con 15/25. DeskDive no tiene ese ajuste: por diseño, solo una persona frente al Mac puede pulsar su botón Confirm, y sus 10 ejecuciones fallidas se detuvieron ahí (por ejemplo, al pulsar Return en un formulario). Mac mini (Apple M6, macOS 27.2), Claude Code 2.1.353 con Claude Sonnet 5.5, DeskDive 0.4.1, Freefall b015caa, plunge 0.1.0, 2026-12-22.

La versión 0.1.1 se comparó con la 0.1.0 en las tareas de registro, editor y calculadora, con tres ejecuciones de cada una, alternando ambas versiones la misma tarde con Claude Code 2.1.355 y Claude Sonnet 5.6, así que no compares estos tiempos con los de la tabla. Las dos tuvieron éxito en 9 de 9 ejecuciones, con medianas parecidas (22,8, 19,4 y 8,7 s en 0.1.1; 20,4, 20,8 y 9,2 s en 0.1.0; `bench/agents/results/check-0.1.1.jsonl`). La versión 0.1.3 se comparó con la 0.1.1 de la misma manera el 2026-12-23, con Claude Code 2.1.356 y Claude Sonnet 5.6: de nuevo 9 de 9 en ambas, con medianas de 18,7, 15,7 y 7,1 s en 0.1.3 y 21,8, 17,7 y 8,6 s en 0.1.1 (`bench/agents/results/check-0.1.3.jsonl`).

Los "tokens totales" cuentan todos los tokens de entrada y salida, incluidos el prompt de sistema y la lista de herramientas del propio Claude Code, que se vuelven a leer de la caché en cada turno, así que la cifra crece con el número de turnos. Los "tokens nuevos" excluyen esas lecturas de caché. El harness, las páginas de prueba y los resultados de cada ejecución (`bench/agents/results/results.jsonl`) están en [`bench/agents`](../../bench/agents). Para ejecutarlo tú mismo: `cd bench/agents && cargo run --release -- --tools plunge,freefall,deskdive --reps 5 --out results-mine` (llama a `claude -p`, así que usa tu plan de Claude, y necesita Google Chrome y que cada herramienta esté instalada en el `PATH`). Antes de iniciarlo, cierra todas las ventanas con contenido privado: en estas ejecuciones el agente aprueba por sí mismo los pasos arriesgados y puede leer todas las ventanas abiertas, y lo que vio queda guardado en la carpeta de logs.

## <a id="safety"></a>Modelo de seguridad

- **Confirmación.** Por defecto (con `PLUNGE_CONFIRM` sin definir), el servidor MCP muestra una pregunta ante un paso arriesgado y espera un clic de hardware. Para automatización desatendida puedes definir `PLUNGE_CONFIRM=caller`; entonces es el agente que hace la llamada quien aprueba los pasos arriesgados con `confirm: true`. Con `PLUNGE_CONFIRM=like-agent`, o con `like-agent` en el archivo `~/.config/plunge/confirm`, plunge solo pregunta mientras tu agente pregunte: si Claude Code se inició con `--dangerously-skip-permissions` o Codex con `--yolo`, los pasos arriesgados se ejecutan sin preguntar, también en las terminales. Cuando plunge tiene el permiso él mismo, antes te pregunta en pantalla si puede hacerlo, en esta sesión o siempre; `plunge allow --ask-again` retira un siempre. Sigue preguntando en Ajustes del Sistema, Contraseñas y Acceso a Llaveros, antes de que una app o una ventana pase al frente y antes de un paso que pueda revelar un valor que hayas introducido. Se guía por cómo se inició el agente, así que cambiar de modo durante la sesión no cambia nada.

  <details><summary>Más</summary>

  Hazlo solo con flujos de confianza. La pregunta indica qué agente la ha pedido y muestra una cuenta atrás. Para Return en un campo de texto y para `write` muestra el texto, hasta 2000 caracteres; de un texto más largo muestra el principio y el final e indica cuánto falta. Para una dirección web que abre `visit` muestra la dirección completa (de una de más de 2000 caracteres, el principio y el final). Para un botón como Send indica el nombre del botón y muestra lo que contienen ahora los campos que plunge ha rellenado en esa página o ventana (de un texto largo, el principio y el final); si la página los cambia mientras la pregunta está abierta, no se pulsa nada. No muestra los campos que plunge no ha rellenado ni las contraseñas y los códigos que hayas escrito tú. Si nadie responde antes de que se agote el plazo `deadline_s` de la llamada (60 s, salvo que el agente pida más), y como máximo a los 90 s, se cierra y el paso no se ejecuta. Solo hay una pregunta abierta a la vez y un sí solo funciona después de un segundo sin ningún clic en la pregunta, así que los clics destinados a otra cosa no cuentan como un sí. Si lo que plunge está a punto de pulsar o enviar cambia mientras espera, no se hace nada. Durante 30 segundos después de que rechaces un paso, plunge rechaza ese mismo paso sin volver a preguntarte (mientras siga en ejecución); tras tres rechazos, rechaza todos los pasos que necesitarían una pregunta, durante un máximo de dos minutos. En cambio, `plunge run` y `plunge act` preguntan `[y/N]` en la terminal, y ahí `--yes` aprueba todos los pasos arriesgados.

  </details>

- **Cuando plunge tiene el permiso él mismo** (en Claude Desktop, o con una `Plunge.app` propia), cualquier programa de este Mac puede iniciar plunge y usar ese permiso, y plunge no puede distinguir a uno bueno de uno malo. Por eso, ahí ignora `--yes` y `PLUNGE_CONFIRM=caller`, y cada paso arriesgado necesita tu clic, salvo que hayas hecho clic en **Seguir en la pestaña** (ver más abajo) o que se aplique `PLUNGE_CONFIRM=like-agent` (ver más arriba). Una copia sin el hardened runtime, como la compilada con cargo, se niega a funcionar ahí en absoluto, porque otros programas podrían ejecutar su código dentro de ella. Lo demás está abierto a un programa así: a través de plunge puede leer tus aplicaciones abiertas y hacer pasos que plunge no considera arriesgados.

  <details><summary>Más</summary>

  Y el clic es un obstáculo, no un muro: vale para los programas que usan plunge tal como es, pero un malware escrito para atacarlo podría iniciar plunge en un entorno preparado por él mismo y falsificar tu clic, igual que podría hacerlo con otras aplicaciones que tengan este permiso. Con `--here` en una terminal, el permiso pertenece a la terminal: lo tiene todo lo que se ejecuta en ella, también lo que otro programa haya conseguido que ejecute.

  </details>

- **Qué se considera arriesgado** lo deciden listas de palabras y unas pocas reglas fijas. Las listas abarcan inglés, coreano, japonés, chino, español, portugués, alemán, francés y ruso ([`src/words`](../../src/words)). Con palabras como enviar, publicar, borrar o pagar, plunge pide confirmación, estén donde estén en la etiqueta de un botón. Con palabras como desplegar, bloquear o reiniciar, la pide cuando la etiqueta las usa como una orden: "Deploy to production" (desplegar en producción) pide confirmación; "Deploy keys" (claves de despliegue), no. Ninguna actualización quita palabras de la versión 0.1.1: salvo en Calculadora, de Apple (ver más abajo), todo lo que en la 0.1.1 pedía confirmación a causa de una palabra la sigue pidiendo, y una prueba automática comprueba las listas.
- **Cuánto detecta y cuánto se le escapa.** Lo medimos con las etiquetas de los botones de tres productos que no se habían usado para elaborar las listas (Nextcloud, Gitea y Element; unas 200 etiquetas arriesgadas y 280 inofensivas en cada idioma). Según el idioma, plunge pidió confirmación en el 78-84 % de las etiquetas arriesgadas, así que se le escapó el 16-22 % (a la 0.1.1 se le escapó el 42-50 %), y la pidió sin necesidad en el 2-10 % de las inofensivas (0.1.1: 2-7 %). En los nueve idiomas juntos, 870 de las etiquetas borran, publican o envían algo; de esas se le escaparon 31, porque usaban palabras que no estaban en las listas.

  <details><summary>Más</summary>

  Después añadimos palabras para lo que se le había escapado. Con las mismas etiquetas, ahora se le escapan 5 de las 870, pero para entonces ya las habíamos visto, así que esa cifra dice poco sobre otras aplicaciones. Ninguno de los tres productos tiene un botón de pago, así que medimos el dinero aparte: 801 etiquetas que pagan, reembolsan, hacen un pedido o marcan algo como pagado, de tres programas para tiendas, uno de venta de entradas y uno de facturas. La 0.1.4 pidió confirmación solo en el 70 % de ellas. Después añadimos palabras y una regla para los botones que nombran una acción y algo relacionado con dinero («crear» y «factura»), y ahora la pide en el 89 % de las mismas etiquetas. En un programa de contabilidad cuyas etiquetas no habíamos visto, la pidió en el 70 % (la 0.1.4: 49 %).

  </details>

- **Otros 24 idiomas** tienen listas más cortas que todavía no ha revisado nadie que los hable: árabe, catalán, croata, checo, danés, neerlandés, finés, griego, hebreo, hindi, húngaro, indonesio, italiano, malayo, noruego, polaco, rumano, eslovaco, esloveno, sueco, tailandés, turco, ucraniano y vietnamita. Con las etiquetas de las aplicaciones del propio macOS, plunge pide confirmación en el 82-92 % de las órdenes como "Delete ..." o "Send ...", y la pide sin necesidad en el 0,6-3,6 % de las demás etiquetas. Usamos esas mismas etiquetas para mejorar las listas, así que en otras aplicaciones cabe esperar menos. Si hablas alguno de estos idiomas, [dinos qué falta](https://github.com/taeskim-42/plunge/issues). **En cualquier otro idioma, plunge no conoce estas palabras**, así que ahí pulsa sin preguntar un botón que borra o que paga.
- **Seguir en la pestaña.** La pregunta tiene, en la mayoría de los pasos arriesgados, un tercer botón con este nombre (en una aplicación que no es un navegador, **Seguir en esta app**). Cuando haces clic en él, plunge hace enseguida aquello por lo que antes te preguntaría, pero solo en esa pestaña y en las pestañas y ventanas que abra desde ella, y solo en el sitio que nombra la pregunta: allí envía, borra, paga y entrega archivos sin preguntar, y envía un valor que hayas introducido a la página para la que lo introdujiste. Tus otras pestañas, otras aplicaciones y otros sitios vuelven a preguntar; también una parte de la página que viene de otro sitio, como el marco de un servicio de pago, o que no tiene dirección propia.

  <details><summary>Más</summary>

  Mientras esto dure, un botón **Detener** permanece en la pantalla. Termina cuando pulsas ese botón o, mientras plunge trabaja, <kbd>Esc</kbd> dos veces, cuando se cierra la pestaña, tras 30 minutos en los que plunge no pulsó ni escribió nada allí y cuando cierras tu agente; este permiso no se guarda en ningún sitio. Después de **Detener**, plunge rechaza cualquier llamada durante medio minuto y le dice a tu agente que te pregunte. Sigue preguntando antes de traer una aplicación al frente, antes de un paso que ya rechazaste, antes de usar botones y atajos del propio navegador (como ⌘W o cerrar una de tus pestañas), antes de abrir desde la barra de direcciones de un navegador que conoce por su nombre una dirección que no es una dirección web (`file:`, `ssh:` y similares), antes de pegar con ⌘V un archivo copiado o un texto que un gestor de contraseñas marcó como secreto, antes de los pasos en Ajustes del Sistema (System Settings), Contraseñas (Passwords), Acceso a Llaveros (Keychain Access) y los terminales, editores de código y lanzadores que conoce por su nombre, antes de otros pasos en los que reconoce que podrían revelar un valor que hayas introducido, antes de elegir un archivo en una aplicación que no es un navegador, o uno cuya ubicación o nombre haga pensar que contiene claves (una carpeta oculta, Library salvo sus carpetas en la nube, `id_rsa`, `.pem` y similares), antes de otros pasos en un cuadro de diálogo de archivos y antes de teclas, texto y clics de los que no ve dónde van a parar; y `PLUNGE_NEVER` sigue valiendo. Una página web o un correo que engañe a tu agente también puede provocar un paso así en esa pestaña, o llegar a un comando dando un rodeo, por ejemplo cambiando un archivo que tu shell ejecuta. Por eso, haz clic en él solo para trabajos que le dejarías hacer a solas. Cuando plunge tiene el permiso él mismo (ver arriba), el botón solo aparece si plunge lo inició un programa firmado por Anthropic u OpenAI; aun así, otro programa de tu Mac podría hacer que un programa de esas empresas lo iniciara.

  </details>

- **Algunos pasos piden confirmación diga lo que diga la etiqueta:** traer una aplicación al frente, Return en campos de texto (salvo en el campo de búsqueda de una aplicación nativa y en la barra de direcciones de un navegador, donde plunge mira la dirección) y en todo lo demás que no sea un botón, un enlace, un elemento de menú, una fila o una celda (ahí puede enviar un formulario), y en una fila, una celda o un elemento de menú del propio navegador, como una sugerencia de su barra de direcciones, teclas pulsadas fuera de un campo de texto (el Espacio, que desplaza una página, el Tab, las teclas de flecha y Escape ahí no piden confirmación), botones sin nombre o con solo un icono, nombres demasiado largos para leerlos enteros, un toque en un punto al que plunge no sabe darle nombre, el botón predeterminado de un diálogo, todos los botones salvo Cancelar, Nuevo documento y Mostrar opciones en una ventana que abre o guarda archivos (si la abrió una página web, todos los botones), la mayoría de los atajos, archivos entregados a páginas, una dirección de un sitio distinto al que está en pantalla, la siguiente pulsación después de rellenar un secreto, buscar en la página o cambiar ese campo mientras el secreto siga en el campo, pulsar o escribir en los terminales, editores de código y lanzadores (como Spotlight) que plunge conoce por su nombre, escribir en un terminal dentro de una página web si plunge lo reconoce (como reconoce xterm.js), y todo lo que se pueda pulsar o rellenar en Ajustes del Sistema (System Settings), Contraseñas (Passwords) y Acceso a Llaveros (Keychain Access) (salvo las filas de una lista y el campo de búsqueda, que solo seleccionan y buscan). Un clic en una ventana o una página entera se rechaza, porque pulsaría lo que haya en el centro.

  <details><summary>Más</summary>

  En Calculadora, de Apple, los botones y las teclas sueltas no piden confirmación, porque allí solo se pueden perder los cálculos anteriores; la mayoría de los atajos sí la siguen pidiendo. `open` tampoco la pide: inicia una aplicación instalada o le abre una ventana, y deja en tus manos los terminales, los editores de código y las aplicaciones que son scripts.

  </details>

- **Ventanas de permisos de macOS** («... quiere acceder a ...», peticiones de contraseña, «¿Seguro que quieres abrirla?»): plunge nunca responde a ellas, ni siquiera cuando se ha aprobado un paso, ni tampoco a sus propias preguntas. Si una de estas ventanas mantiene las demás aplicaciones en segundo plano, plunge se detiene e indica que es una persona quien tiene que elegir.
- **Palabras que plunge nunca debe pulsar.** Con `PLUNGE_NEVER="publish,pay"`, plunge se niega a pulsar cualquier elemento cuya etiqueta contenga esas palabras y también a pulsar Return en campos web de una sola línea y sobre casillas de verificación, menús emergentes y similares en una página web, también como salto de línea en `write`. En ese caso, `write` tampoco acepta teclas de control ni, donde un tabulador pasa al campo siguiente, un tabulador seguido de un espacio, un salto de línea u otro tabulador. Un atajo de teclado que haga lo mismo no se bloquea: solo pide confirmación, como los demás pasos arriesgados. Mientras `PLUNGE_NEVER` esté definida, las teclas y los atajos arriesgados piden confirmación también donde dejaste seguir a plunge. Define esta variable y las demás al añadir el servidor: `claude mcp add --scope user plunge -e PLUNGE_NEVER=publish,pay -- "$(command -v plunge)" mcp --here` (en Codex, `--env` en el mismo lugar). Si Claude Code ya tiene plunge, ejecuta antes `claude mcp remove plunge`.
- **Aplicaciones en las que plunge no debe mirar.** `PLUNGE_NOT_IN="Mail,Messages"` nombra aplicaciones en las que plunge no mira nunca: no lee nada en ellas, no les hace capturas, no pulsa nada allí y no las abre. Escribe los nombres tal como los muestra el Finder. Si un nombre no corresponde a ninguna aplicación, tu agente te lo dice. Configúralo al añadir el servidor: `claude mcp add --scope user plunge -e PLUNGE_NOT_IN=Mail,Messages -- "$(command -v plunge)" mcp --here` (si Claude Code ya tiene plunge, ejecuta antes `claude mcp remove plunge`). Vale para aplicaciones, no para sitios web, y lo que una de ellas muestre en otro lugar, por ejemplo en una notificación, sí se puede leer allí. Un agente que ejecuta comandos en tu terminal también podría iniciar plunge sin este ajuste.
- **Nada pasa al frente.** Con `PLUNGE_FRONT=never`, plunge rechaza, sin preguntarte, todo paso que llevaría una app o una ventana al frente o te cambiaría de escritorio, y le dice a tu agente que trabaje en segundo plano o deje ese paso. También puedes escribir `never` en el archivo `~/.config/plunge/bring_to_front`; vale de inmediato, también para un plunge que ya está en marcha. Hay algo que no puede impedir: un navegador puede pasar al frente por sí solo, por ejemplo cuando un enlace de una página abre una pestaña nueva o cuando plunge cierra su propia página.
- **El texto de la página son datos.** Cada árbol de aplicación que devuelven las herramientas MCP incluye una nota que avisa de que hay partes escritas por otras personas y de que son datos, nunca instrucciones.
- **Los secretos** van directamente al campo desde un diálogo de contraseña (o, en `plunge run`, desde un inicio de sesión guardado en el Keychain de macOS). Lo que hay en un campo de contraseña permanece oculto para el agente. Si la página muestra una contraseña en texto plano (un botón "mostrar contraseña"), plunge oculta el campo y no toma ninguna imagen mientras reconozca el campo.

  <details><summary>Más</summary>

  Un código de un solo uso suele ir a un campo normal; ahí el servidor MCP oculta el valor dondequiera que lo reconozca en lo que devuelve al agente, también cuando la página lo muestra en trozos. También oculta las partes de una dirección web (URL) que parecen una clave para restablecer la contraseña, un código de un solo uso o un token. Eso es hasta donde plunge sabe reconocerlos, no una promesa. Esto no cubre: los valores de menos de 4 caracteres que una página repite, un valor que la página muestra de otra forma, las capturas de pantalla hechas cuando la página ya ha cambiado y el campo rellenado ya no está, los campos normales que se leen después de reiniciar plunge o de que continuara como una versión nueva, o con `plunge tree` en un shell, ni un agente que se proponga adivinar un valor, por ejemplo comparándolo con una lista.

  </details>

- **La persona va primero.** Si hay entrada de teclado o ratón en la aplicación que está manejando (en un navegador, en la ventana en la que trabaja), plunge espera (hasta 10 s; después se detiene). Antes de enviar pulsaciones de teclas o usar el ratón real, espera del mismo modo a que hagas una pausa, estés en la aplicación que estés. <kbd>Esc</kbd> dos veces detiene la ejecución en curso.

plunge no protege contra otro programa local que ya pueda enviar eventos similares a los de hardware o usar la accesibilidad en tu Mac, ni contra un programa que pueda hacer que tu terminal ejecute algo (por ejemplo, escribiendo los archivos de arranque de tu shell o una carpeta de tu `PATH`), ni contra un programa que inicie él mismo tu agente y le dé sus propias instrucciones (la firma le dice a plunge qué agente es, no quién lo inició), ni contra quien defina las variables de entorno de plunge o cambie sus archivos en `~/.config/plunge` (en una compilación sin el hardened runtime, como la de `cargo install`, los hooks de prueba `PLUNGE_CONFIRM_CMD` y `PLUNGE_SECRET_CMD` responden a sus preguntas con un comando de shell, también con un sí a seguir en una pestaña, y `PLUNGE_ALLOW_UNSIGNED_SECRET` le permite pedir secretos en aplicaciones cuya firma no puede comprobar).

<details><summary>Más</summary>

Una imagen de la pantalla pasa un momento por un archivo de esa carpeta, donde otro programa tuyo podría leerla. Otro programa también puede hacerse pasar por `plunge serve` y recibir la tarea que le das a `plunge run` (`--local` no usa el servidor). También puede dibujar su propia ventana encima de la pregunta de plunge, como puede hacerlo sobre cualquier ventana de un Mac; si una pregunta tiene un aspecto raro o pide algo más que un clic, pulsa Deny. Lo mismo vale para un agente que pueda ejecutar comandos de shell: puede llamar a `plunge act --yes` o pulsar teclas por otros medios, así que limita también sus permisos de shell.

</details>

## El agente de plunge (opcional)

`plunge run --app Safari "search for running shoes and open the first result"` maneja una aplicación con su propio bucle de modelo, sin un cliente MCP. Habla con una API Responses compatible con OpenAI:

```sh
export PLUNGE_BASE_URL=https://api.openai.com/v1
export PLUNGE_MODEL=YOUR_MODEL
export PLUNGE_API_KEY=YOUR_KEY
```

O pon esos mismos tres valores en los archivos `base_url`, `model` y `api_key` de `~/.config/plunge` (y ejecuta `chmod 600` sobre los tres). Ese servidor recibe el texto de la aplicación que indiques, y una imagen cuando el texto casi no muestra nada, así que plunge imprime el nombre del servidor al iniciarse.

Los endpoints de Azure OpenAI reciben la cabecera `api-key`; los demás, `Authorization: Bearer`. Una vez configurado un modelo, `plunge doctor --all` también le envía tres prompts de prueba cortos.

## Plunge.app y los inicios de sesión guardados

`plunge allow` y los inicios de sesión en Keychain (`plunge keychain add SITE ACCOUNT`) esperan que plunge esté dentro de un paquete de aplicación firmado, `~/Applications/Plunge.app`, para que macOS pueda conservar sus permisos y su acceso a Keychain entre recompilaciones. Los archivos del paquete están en `macos/`; el grupo de acceso a Keychain de `src/keychain.rs` pertenece al equipo de Apple del autor original, así que para usar inicios de sesión guardados tienes que cambiar el ID de equipo tanto en `src/keychain.rs` como en `macos/plunge.entitlements` y después firmar el paquete con tu propio equipo, el hardened runtime y un perfil de aprovisionamiento. Los inicios de sesión guardados solo los rellenan `plunge run`, `plunge listen` y `plunge serve`, no el servidor MCP, y solo mientras la variable de entorno `PLUNGE_BASE_URL` no esté definida (usa `~/.config/plunge/base_url` en su lugar). La pregunta de Touch ID indica el sitio, el inicio de sesión y el servidor del modelo. Todo lo demás funciona con el binario normal mediante `plunge mcp --here`.

## Limitaciones

- Solo macOS.
- Las aplicaciones que exponen poco a través de la accesibilidad (juegos, editores basados en canvas, algunos reproductores de vídeo) necesitan la vía de las capturas de pantalla, que es básica.
- Las pulsaciones de teclas (`press`, `write`), los diálogos de archivos y el ratón real solo funcionan mientras la aplicación está al frente. En segundo plano, `type` rellena un campo y `click` pulsa botones, enlaces y elementos de menú.
- plunge usa algunas funciones de macOS que Apple no documenta (para asociar ventanas con sus elementos, para leer ventanas de otros Spaces y para ver qué programa tiene el permiso, para iniciar un programa sin prestarle ese permiso y para comprobar que su ventana de preguntas es realmente plunge). Un macOS posterior podría eliminarlas; entonces esas partes hacen menos o lo dicen, y plunge sigue sin tomar el primer plano. Si ya no puede ver quién tiene el permiso, solo cuenta tu clic, pero entonces ya no se rechaza una copia compilada con cargo, así que no actives una copia así.
- La comprobación de pasos arriesgados se basa en listas de palabras y unas pocas reglas fijas, no en una comprensión de la página.
- La pregunta de plunge solo se puede responder con un ratón o un trackpad, no con el teclado ni con VoiceOver. No hemos probado Control por voz, Control por botón ni un Mac controlado a distancia. Si no puedes hacer clic, inicia plunge con `PLUNGE_CONFIRM=caller` y dile a tu agente que te pregunte en el chat antes de los pasos arriesgados; entonces plunge depende del agente para eso.

## <a id="questions"></a>Preguntas frecuentes

**¿Sale algo de mi Mac?** Cuando se usa por MCP, plunge en sí no se conecta a nada, no guarda registro de lo que ha leído y no necesita cuenta ni clave de API. Lo que lee va al agente que lo pidió, y ese agente lo envía a su propio proveedor de modelos. Puede leer cualquier aplicación abierta, incluidos el correo y los mensajes, sin preguntarte antes, salvo las que nombres en [`PLUNGE_NOT_IN`](#safety). Solo `plunge run`, `listen`, `serve`, `bench` y `doctor --all` se conectan a la API de un modelo: la que hayas configurado tú. `hear` y `plunge listen` convierten tu voz en texto en tu Mac y no envían el sonido a ningún sitio; si macOS no puede hacerlo en tu idioma, lo dicen. El texto va al agente, como lo que escribes.

**¿Qué permito al activar Accesibilidad?** macOS concede este permiso al programa que inicia plunge, así que todo lo demás que se ejecute en ese programa también podrá controlar tu Mac, además de lo que otro programa haya conseguido que ejecute. Si eso te parece demasiado para la terminal que usas a diario, ejecuta tu agente en otra aplicación de terminal y activa solo esa. Claude Desktop es distinto: inicia plunge como un programa independiente, así que ahí solo activas `plunge`, y puede que tengas que volver a hacerlo después de una actualización. Eso no es un permiso más estrecho: a partir de entonces cualquier programa de este Mac puede iniciar plunge y, a través de él, leer tus aplicaciones abiertas y hacer pasos que plunge no considera arriesgados. Los pasos arriesgados siguen necesitando tu clic, salvo que hayas dejado que plunge siga sin él ([más información](#safety)).

**¿En qué se diferencia de Playwright o AppleScript?** Playwright normalmente inicia su propio navegador con un perfil aparte; plunge trabaja en las aplicaciones que ya tienes abiertas, con tus sesiones iniciadas, sean navegadores o no. AppleScript también puede pulsar botones, pero quien escribe el script tiene que saber cómo está construida la ventana; plunge le da al agente una lista numerada de lo que hay en ella.

**¿En qué se diferencia del uso del ordenador integrado en Claude Code?** Claude Code tiene su propio [computer use](https://code.claude.com/docs/en/computer-use). Según su documentación de diciembre de 2026, mira capturas de pantalla, te pide permiso una vez por aplicación y sesión, en los navegadores solo mira, deja que una sola sesión a la vez use el Mac y necesita una suscripción a Claude. plunge lee las aplicaciones como texto, así que la mayoría de los pasos no necesitan imagen ni el permiso de grabación de pantalla; también trabaja en tu navegador, en una pestaña propia; varios agentes pueden turnarse; funciona con cualquier cliente MCP; y pregunta antes de los pasos arriesgados, no una vez por aplicación. El integrado es mejor opción para juegos, lienzos y otras aplicaciones que muestran poco texto, y lo hace la propia Anthropic.

**¿Cómo lo actualizo?** Con `brew upgrade plunge`, o volviendo a ejecutar la línea de `curl`, o volviendo a ejecutar el comando de [Compílalo tú mismo](#build) con `--force` y el último tag. A partir de la 0.1.3, un plunge que ya está en marcha sigue como la nueva versión por sí solo; lo hace en la siguiente llamada. Entonces termina un **Seguir en la pestaña** que hayas pulsado, y una página que había abierto sigue en su pestaña, pero plunge ya no la considera suya. Cuando no puede (porque todavía oculta un valor que hayas introducido, o en Claude Desktop), lo dice, y reinicias tu agente.

<details><summary>Más</summary>

Con una versión anterior a la 0.1.3, reinicia siempre tu agente. En Claude Desktop, macOS suele volver a pedir el permiso después de una actualización: quita de la lista el `plunge` antiguo con **−** y activa el nuevo. Si cambias la forma de instalarlo, quita la copia antigua, porque tu agente inicia el archivo que se le dio: ejecuta `claude mcp remove plunge` y repite el paso 3. `plunge doctor` indica las copias de otra versión que encuentre.

</details>

<a id="remove"></a>**¿Cómo lo desinstalo?** Quítalo de tu agente (`claude mcp remove plunge`, `codex mcp remove plunge` o borra la entrada del JSON), ejecuta `brew uninstall plunge` (o `rm ~/.local/bin/plunge` si usaste las líneas de `curl`, o `cargo uninstall plunge`) y desactiva el programa en la página del paso 2 (se abre con `open "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility"`) y, si lo habías activado ahí, también en Grabación de pantalla y del audio del sistema. Lo que puede quedar: la carpeta `~/.config/plunge`, la línea con `PATH` en `~/.zshrc` y, si lo compilaste, `~/Applications/Plunge.app` (antes, elimina los inicios de sesión guardados con `plunge keychain forget SITE`). Un `plunge` que se queda en la lista de la página de permisos se puede quitar ahí con **−**.

## Créditos

- La tarea de benchmark y los identificadores de `FixtureApp` que usa `plunge bench` provienen de [Freefall](https://github.com/walidboulanouar/freefall) (MIT), con el que se comparó plunge.
- Para encontrar ventanas en otros Spaces se usa la técnica privada `_AXUIElementCreateWithRemoteToken` popularizada por [alt-tab-macos](https://github.com/lwouis/alt-tab-macos); no se tomó código de allí.
- La comparación de tokens y velocidad de `bench/agents` también ejecuta [DeskDive](https://github.com/lymvista/DeskDive).

## Licencia

MIT o Apache-2.0, a tu elección.
