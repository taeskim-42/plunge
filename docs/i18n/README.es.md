<p align="center">
  <img src="../../assets/plunge-icon.png" width="128" alt="plunge icon">
</p>

<h1 align="center">plunge</h1>

<p align="center">
  <b>Computer use rápido para macOS, basado en el árbol de accesibilidad.</b><br>
  La mayoría de los pasos no necesitan capturas de pantalla ni tocan tu ratón, y plunge se aparta cuando tocas el teclado.
</p>

<p align="center">
  <a href="../../README.md">English</a> · <a href="README.ko.md">한국어</a> · <a href="README.ja.md">日本語</a> · <a href="README.zh-CN.md">简体中文</a> · Español · <a href="README.pt-BR.md">Português</a> · <a href="README.de.md">Deutsch</a> · <a href="README.fr.md">Français</a> · <a href="README.ru.md">Русский</a>
</p>

---

plunge permite que un agente de IA (Claude Code, Codex o cualquier cliente MCP) maneje aplicaciones reales de macOS: Safari, Chrome, Finder, Calculator, formularios nativos y web. Lee cada aplicación como lo hace un lector de pantalla, como una lista corta de elementos numerados con sus nombres y valores, y los pulsa a través de la accesibilidad de macOS. La mayoría de los pasos nunca tocan el ratón ni necesitan una captura de pantalla, así que son rápidos, gastan pocos tokens y la aplicación puede quedarse en segundo plano mientras sigues trabajando.

Es un único binario de Rust para macOS (probado en macOS 26 y 27).

## Por qué otra herramienta de computer use

La mayoría de las herramientas de computer use miran capturas de pantalla y mueven el ratón. Funciona con cualquier cosa que puedas ver, pero cada paso cuesta una imagen, una estimación del modelo sobre coordenadas de píxeles y tu ratón.

plunge parte del otro extremo:

- **El árbol, no los píxeles.** `observe` devuelve unos pocos KB de texto (52 lecturas en uso diario: mediana 1,5 KB, máximo 12 KB) como `#27 textfield "Email address" value=""`. El agente dice `type #27 "me@example.com"` en lugar de adivinar coordenadas.
- **Segundo plano por defecto.** Los botones se pulsan con `AXPress`, así que la ventana no tiene que estar al frente y el puntero no se mueve. Hay dos excepciones. Para las pulsaciones de teclas, plunge trae la aplicación al frente y luego devuelve el primer plano a la que estabas usando. Un elemento que no ofrece ninguna acción de pulsación recibe un clic real del ratón, también con la aplicación al frente, y después el puntero vuelve a donde estaba.
- **Pasos verificados.** En páginas web, tras una pulsación espera a que la página cambie; tras escribir, vuelve a leer el campo; tras pegar, espera a que la página lo acepte. Si algo de esto no ocurrió, lo dice en lugar de informar de un éxito. Los botones de las aplicaciones nativas, `tap`, las demás teclas y `write` con un salto de línea o un tabulador no se comprueban así; el agente recibe el árbol nuevo y comprueba el resultado por sí mismo.
- **Trabaja junto a una persona.** Un cursor de agente en pantalla muestra lo que plunge está a punto de pulsar. Si usas el teclado o el ratón en la aplicación que está manejando, plunge te espera; pulsa <kbd>Esc</kbd> dos veces para detenerlo.
- **Los pasos arriesgados te necesitan a ti.** Por defecto, los pasos de un agente que parecen enviar, borrar, pagar, publicar o entregar un archivo a una página web abren una confirmación en pantalla, y solo se aprueba con un clic o una pulsación de tecla reales, hechos por ti. El agente no puede aprobar su propia solicitud con las herramientas de plunge.

## Benchmarks

Mismo agente, mismas tareas; solo cambia la herramienta de computer use. Claude Code (`claude -p`, Claude Sonnet) recibe un solo servidor MCP a la vez (plunge, [Freefall](https://github.com/walidboulanouar/freefall) o [DeskDive](https://github.com/lymvista/DeskDive)) y cinco tareas en un Mac mini: un formulario de registro, una búsqueda en una tienda con un campo de cantidad, un editor de notas con etiquetas, una página de ajustes con pestañas y Calculator. Cada tarea se ejecuta cinco veces por herramienta. Una ejecución cuenta como éxito solo si la página envió al servidor de pruebas local exactamente los valores esperados (o, en el caso de Calculator, si la respuesta final del agente contenía el resultado correcto); se descartan las ejecuciones durante las cuales alguien estaba conectado por pantalla compartida.

Las medianas se calculan sobre las ejecuciones con éxito.

| tool | success | median time (s) | median total tokens | median fresh tokens | median output tokens | median tool calls | median cost (USD) |
|---|---|---|---|---|---|---|---|
| deskdive | 15/25 | 27.8 | 612358 | 35339 | 2349 | 16 | 0.216 |
| freefall | 25/25 | 19.8 | 527940 | 31655 | 1264 | 19 | 0.183 |
| plunge | 25/25 | 17.2 | 218608 | 20364 | 671 | 6 | 0.105 |

Por tarea: éxitos, mediana del tiempo (s) de las ejecuciones con éxito.

| task | deskdive | freefall | plunge |
|---|---|---|---|
| signup | 4/5, 33.9 | 5/5, 19.8 | 5/5, 19.2 |
| shop | 5/5, 26.8 | 5/5, 20.8 | 5/5, 16.2 |
| editor | 0/5 | 5/5, 14.2 | 5/5, 14.7 |
| settings | 1/5, 40.9 | 5/5, 24.3 | 5/5, 20.2 |
| calculator | 5/5, 26.8 | 5/5, 13.1 | 5/5, 6.6 |

Configuración: plunge se ejecutó con `PLUNGE_CONFIRM=caller` y `PLUNGE_HUD=off` (sin cursor de agente y sin la opción de detenerlo pulsando <kbd>Esc</kbd> dos veces), y Freefall con `confirmations = false`, así que el propio agente podía aprobar los pasos arriesgados. Las ejecuciones de Freefall son de una segunda tanda, hecha justo después de las demás: en una primera tanda, con sus confirmaciones activadas, se negó a escribir en las páginas de registro y de notas y terminó con 15/25. DeskDive no tiene ese ajuste: por diseño, solo una persona frente al Mac puede pulsar su botón Confirm, y sus 10 ejecuciones fallidas se detuvieron ahí (por ejemplo, al pulsar Return en un formulario). Mac mini (Apple M6, macOS 27.2), Claude Code 2.1.353 con Claude Sonnet 5.5, DeskDive 0.4.1, Freefall b015caa, plunge 0.1.0, 2026-12-22.

La versión 0.1.1 se comparó con la 0.1.0 en las tareas de registro, editor y calculadora, con tres ejecuciones de cada una, alternando ambas versiones la misma tarde con Claude Code 2.1.355 y Claude Sonnet 5.6, así que no compares estos tiempos con los de la tabla. Las dos tuvieron éxito en 9 de 9 ejecuciones, con medianas parecidas (22,8, 19,4 y 8,7 s en 0.1.1; 20,4, 20,8 y 9,2 s en 0.1.0; `bench/agents/results/check-0.1.1.jsonl`).

"Total tokens" cuenta todos los tokens de entrada y salida, incluidos el prompt de sistema y la lista de herramientas del propio Claude Code, que se vuelven a leer de la caché en cada turno, así que crece con el número de turnos. "Fresh tokens" excluye esas lecturas de caché. El harness, las páginas de prueba y los resultados de cada ejecución (`bench/agents/results/results.jsonl`) están en [`bench/agents`](../../bench/agents). Para ejecutarlo tú mismo: `cd bench/agents && cargo run --release -- --tools plunge,freefall,deskdive --reps 5 --out results-mine` (llama a `claude -p`, así que usa tu plan de Claude, y necesita Google Chrome y que cada herramienta esté instalada en el `PATH`).

## Instalación

```sh
cargo install --locked --git https://github.com/taeskim-42/plunge plunge
```

Para compilar hacen falta Rust 1.88 o posterior y las herramientas de línea de comandos de Xcode. Si después tu shell no encuentra `plunge`, añade `~/.cargo/bin` a tu `PATH`.

Después, abre Ajustes del Sistema → Privacidad y seguridad → **Accesibilidad** y activa el programa que ejecuta plunge: tu terminal o la aplicación que aloja a tu agente. `plunge doctor` te dice desde qué programa se inició, así que, si tu agente está en otra aplicación, deja que lo ejecute el agente. **Grabación de pantalla y del audio del sistema** es opcional; plunge solo captura la ventana de una aplicación cuando el agente lo pide o, en `plunge run`, cuando la aplicación no muestra casi nada en su árbol de accesibilidad.

```sh
plunge doctor        # shows which permissions are on, and which app still needs one
plunge tree --app Safari
```

## Úsalo desde un agente (MCP)

Claude Code:

```sh
claude mcp add --scope user plunge -- plunge mcp --here
```

`--here` hace que plunge use los permisos del programa que lo inició. El binario de `cargo install` siempre funciona así. Solo una `Plunge.app` instalada (ver más abajo) e iniciada sin `--here` tiene permisos propios.

El servidor tiene dos herramientas:

| herramienta | qué hace |
|---|---|
| `observe` | los elementos de la aplicación, uno por línea con un `#index` (`all_text: true` para la página entera, `screenshot: true` para una imagen) |
| `act` | líneas de comandos ejecutadas en orden; devuelve lo que hizo cada una y el árbol resultante |

Comandos de `act`:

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

`SEL` es el `#N` del último observe, una `"exact label"`, un `@identifier`, o `new:N` para algo que apareció después.

## Modelo de seguridad

- **Confirmación.** Por defecto (con `PLUNGE_CONFIRM` sin definir), el servidor MCP muestra un diálogo ante un paso arriesgado y espera un clic o una pulsación de tecla de hardware. Para automatización desatendida puedes definir `PLUNGE_CONFIRM=caller`; entonces es el agente que hace la llamada quien aprueba los pasos arriesgados con `confirm: true`. Hazlo solo con flujos de confianza. Si nadie responde a tiempo, el diálogo se cierra y el paso no se ejecuta. Solo hay un diálogo abierto a la vez y Allow no funciona hasta un segundo después de aparecer, así que un clic destinado a otra cosa no cuenta como un sí. En cambio, `plunge run` y `plunge act` preguntan `[y/N]` en la terminal, y ahí `--yes` aprueba todos los pasos arriesgados.
- **Qué se considera arriesgado** lo deciden listas de palabras (en inglés, coreano, japonés, chino, español, portugués, alemán, francés y ruso) más algunas reglas fijas (Return en campos de texto, teclas pulsadas fuera de un campo de texto, botones sin nombre, el botón predeterminado de un diálogo, la mayoría de los atajos, archivos entregados a páginas, una dirección de un sitio distinto al que está en pantalla, la siguiente pulsación después de rellenar un secreto, y pulsar o escribir en terminales y editores de código). Un botón con una etiqueta poco habitual puede pasar inadvertido. Con `PLUNGE_NEVER="publish,pay"`, plunge se niega a pulsar cualquier elemento cuya etiqueta contenga esas palabras y también a pulsar Return en campos web de una sola línea; un atajo de teclado que haga lo mismo no se bloquea: solo pide confirmación, como los demás pasos arriesgados.
- **El texto de la página son datos.** Cada árbol de aplicación que devuelven las herramientas MCP incluye una nota que avisa de que hay partes escritas por otras personas y de que son datos, nunca instrucciones.
- **Los secretos** van directamente al campo desde un diálogo de contraseña (o, en `plunge run`, desde un inicio de sesión guardado en el Keychain de macOS). El servidor MCP los enmascara en lo que devuelve al agente. Esto no cubre los valores de menos de 4 caracteres que una página repite, las capturas de pantalla hechas cuando la página ya ha cambiado ni los campos normales (no de contraseña) leídos con `plunge tree` en un shell.
- **La persona va primero.** Si hay entrada de teclado o ratón en la aplicación que está manejando, plunge espera (hasta 10 s; después se detiene); <kbd>Esc</kbd> dos veces detiene la ejecución en curso.

plunge no protege contra otro programa local que ya pueda enviar eventos similares a los de hardware o usar la accesibilidad en tu Mac, ni contra quien defina las variables de entorno de plunge (en una compilación normal, los hooks de prueba `PLUNGE_CONFIRM_CMD` y `PLUNGE_SECRET_CMD` responden a sus diálogos con un comando de shell). Lo mismo vale para un agente que pueda ejecutar comandos de shell: puede llamar a `plunge act --yes` o pulsar teclas por otros medios, así que limita también sus permisos de shell.

## El agente de plunge (opcional)

`plunge run --app Safari "search for running shoes and open the first result"` maneja una aplicación con su propio bucle de modelo, sin un cliente MCP. Habla con una API Responses compatible con OpenAI:

```sh
export PLUNGE_BASE_URL=https://api.openai.com/v1   # or ~/.config/plunge/base_url
export PLUNGE_MODEL=<model name>                   # or ~/.config/plunge/model
export PLUNGE_API_KEY=...                          # or ~/.config/plunge/api_key (chmod 600)
```

Los endpoints de Azure OpenAI reciben la cabecera `api-key`; los demás, `Authorization: Bearer`. Una vez configurado un modelo, `plunge doctor` también le envía tres prompts de prueba cortos.

## Plunge.app y los inicios de sesión guardados

`plunge allow` y los inicios de sesión en Keychain (`plunge keychain add SITE ACCOUNT`) esperan que plunge esté dentro de un paquete de aplicación firmado, `~/Applications/Plunge.app`, para que macOS pueda conservar sus permisos y su acceso a Keychain entre recompilaciones. Los archivos del paquete están en `macos/`; el grupo de acceso a Keychain de `src/keychain.rs` pertenece al equipo de Apple del autor original, así que para usar inicios de sesión guardados tienes que firmar el paquete con tu propio equipo, el hardened runtime y un perfil de aprovisionamiento, y cambiar el ID de equipo tanto en `src/keychain.rs` como en `macos/plunge.entitlements`. Los inicios de sesión guardados solo los rellenan `plunge run`, `plunge listen` y `plunge serve`, no el servidor MCP, y solo mientras la variable de entorno `PLUNGE_BASE_URL` no esté definida (usa `~/.config/plunge/base_url` en su lugar). Todo lo demás funciona con el binario normal mediante `plunge mcp --here`.

## Limitaciones

- Solo macOS.
- Las aplicaciones que exponen poco a través de la accesibilidad (juegos, editores basados en canvas, algunos reproductores de vídeo) necesitan la vía de las capturas de pantalla, que es básica.
- Chrome y Safari ignoran las teclas enviadas a una ventana en segundo plano, así que al escribir se trae brevemente la aplicación al frente.
- La comprobación de pasos arriesgados es una lista de palabras, no una comprensión de la página.

## Créditos

- La tarea de benchmark y los identificadores de `FixtureApp` que usa `plunge bench` provienen de [Freefall](https://github.com/walidboulanouar/freefall) (MIT), con el que se comparó plunge.
- Para encontrar ventanas en otros Spaces se usa la técnica privada `_AXUIElementCreateWithRemoteToken` popularizada por [alt-tab-macos](https://github.com/lwouis/alt-tab-macos); no se tomó código de allí.
- La comparación de tokens y velocidad de `bench/agents` también ejecuta [DeskDive](https://github.com/lymvista/DeskDive).

## Licencia

MIT o Apache-2.0, a tu elección.
