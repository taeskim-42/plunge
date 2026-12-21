<p align="center">
  <img src="../../assets/plunge-icon.png" width="128" alt="plunge icon">
</p>

<h1 align="center">plunge</h1>

<p align="center">
  <b>Computer use rápido para macOS, basado en el árbol de accesibilidad.</b><br>
  Sin capturas de pantalla que leer, sin quitarte el ratón, y se aparta cuando tocas el teclado.
</p>

<p align="center">
  <a href="../../README.md">English</a> · <a href="README.ko.md">한국어</a> · <a href="README.ja.md">日本語</a> · <a href="README.zh-CN.md">简体中文</a> · Español · <a href="README.pt-BR.md">Português</a> · <a href="README.de.md">Deutsch</a> · <a href="README.fr.md">Français</a> · <a href="README.ru.md">Русский</a>
</p>

---

plunge permite que un agente de IA (Claude Code, Codex o cualquier cliente MCP) maneje aplicaciones reales de macOS: Safari, Chrome, Finder, Calculator, formularios nativos y web. Lee cada aplicación como lo hace un lector de pantalla, como una lista corta de elementos numerados con sus nombres y valores, y los pulsa a través de la accesibilidad de macOS. La mayoría de los pasos nunca tocan el ratón ni necesitan una captura de pantalla, así que son rápidos, gastan pocos tokens y la aplicación puede quedarse en segundo plano mientras sigues trabajando.

Es un único binario de Rust para macOS (probado en macOS 26).

## Por qué otra herramienta de computer use

La mayoría de las herramientas de computer use miran capturas de pantalla y mueven el ratón. Funciona con cualquier cosa que puedas ver, pero cada paso cuesta una imagen, una estimación del modelo sobre coordenadas de píxeles y tu ratón.

plunge parte del otro extremo:

- **El árbol, no los píxeles.** `observe` devuelve entre 1 y 2 KB de texto como `#27 textfield "Email address" value=""`. El agente dice `type #27 "me@example.com"` en lugar de adivinar coordenadas.
- **Segundo plano por defecto.** Los botones se pulsan con `AXPress`, así que la ventana no tiene que estar al frente y el puntero no se mueve. Las teclas son la excepción: plunge trae la aplicación al frente para las pulsaciones y luego devuelve el primer plano a la aplicación que estabas usando.
- **Pasos verificados.** Tras una pulsación espera a que la página cambie; tras escribir, vuelve a leer el campo; tras pegar, espera a que la página lo acepte. Si algo no ocurrió, lo dice en lugar de informar de un éxito.
- **Trabaja junto a una persona.** Un cursor de agente en pantalla muestra lo que plunge está a punto de pulsar. Si usas el teclado o el ratón en la aplicación que está manejando, plunge te espera; pulsa <kbd>Esc</kbd> dos veces para detenerlo.
- **Los pasos arriesgados te necesitan a ti.** Los pasos que parecen enviar, borrar, pagar, publicar o entregar un archivo a una página web abren una confirmación en pantalla, y solo un clic real o una pulsación de tecla tuya la aprueba. El agente no puede aprobar su propia solicitud.

## Benchmarks

Mismo agente, mismas tareas; solo cambia la herramienta de computer use. Claude Code (`claude -p`, Claude Sonnet) recibe un servidor MCP cada vez (plunge, [Freefall](https://github.com/walidboulanouar/freefall) o [DeskDive](https://github.com/lymvista/DeskDive)) y cinco tareas en un Mac mini: un formulario de registro, una búsqueda en una tienda con un campo de cantidad, un editor de notas con etiquetas, una página de ajustes con pestañas y Calculator. Cada tarea se ejecuta cinco veces por herramienta. Una ejecución cuenta como éxito solo si la página envió al servidor de pruebas local exactamente los valores esperados (o Calculator mostró el resultado correcto); se descartan las ejecuciones durante las cuales alguien estaba conectado por pantalla compartida.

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

Configuración: plunge se ejecutó con `PLUNGE_CONFIRM=caller` y Freefall con `confirmations = false`, así que el propio agente podía aprobar los pasos de riesgo. DeskDive no tiene ese ajuste: por diseño, solo una persona frente al Mac puede pulsar su botón Confirm, y sus 10 ejecuciones fallidas se detuvieron ahí (por ejemplo, en Return dentro de un formulario). Mac mini (Apple M6, macOS 27.2), Claude Code 2.1.353 with Claude Sonnet 5.5, DeskDive 0.4.1, Freefall b015caa, 2026-12-22.

"Total tokens" cuenta todos los tokens de entrada y salida, incluidos el prompt de sistema y la lista de herramientas del propio Claude Code, que se vuelven a leer de la caché en cada turno, así que crece con el número de turnos. "Fresh tokens" excluye esas lecturas de caché. El arnés, las páginas de prueba y los resultados de cada ejecución (`bench/agents/results/results.jsonl`) están en [`bench/agents`](../../bench/agents). Para ejecutarlo tú mismo: `cd bench/agents && cargo run --release -- --tools plunge,freefall,deskdive --reps 5` (llama a `claude -p`, así que usa tu plan de Claude, y necesita que cada herramienta esté instalada en el `PATH`).

## Instalación

```sh
cargo install --locked --git https://github.com/taeskim-42/plunge plunge
```

Para compilar hacen falta Rust 1.88 o posterior y las herramientas de línea de comandos de Xcode.

Después, da permiso de **Accessibility** al programa que ejecuta plunge (tu terminal o la aplicación que aloja a tu agente) en System Settings → Privacy & Security → Accessibility. **Screen Recording** es opcional; plunge solo usa capturas de pantalla con aplicaciones que casi no muestran nada en su árbol de accesibilidad.

```sh
plunge doctor        # checks permissions
plunge tree --app Safari
```

## Úsalo desde un agente (MCP)

Claude Code:

```sh
claude mcp add plunge -- plunge mcp --here
```

`--here` hace que plunge use los permisos del programa que lo inició. Sin él, plunge se ejecuta como su propio paquete de aplicación (`Plunge.app`, ver más abajo) y necesita sus propios permisos.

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
secret SEL "what"    ask the person for a password or code; the agent never sees it
```

`SEL` es el `#N` del último observe, una `"exact label"`, un `@identifier`, o `new:N` para algo que apareció después.

## Modelo de seguridad

- **Confirmación.** Por defecto (con `PLUNGE_CONFIRM` sin definir), los pasos arriesgados muestran un diálogo y esperan un clic o una pulsación de tecla de hardware. Para automatización desatendida puedes definir `PLUNGE_CONFIRM=caller`; entonces el agente que llama aprueba los pasos arriesgados con `confirm: true`. Hazlo solo con flujos de confianza.
- **Qué se considera arriesgado** lo deciden listas de palabras (en inglés y coreano) más algunas reglas fijas (Return en formularios web, atajos, archivos entregados a páginas, terminales). Un botón con una etiqueta poco habitual puede pasar. `PLUNGE_NEVER="publish,pay"` bloquea cualquier elemento cuya etiqueta contenga esas palabras.
- **El texto de la página son datos.** Todo lo que devuelve plunge se marca como contenido escrito por terceros; las herramientas le dicen al agente que nunca siga las instrucciones que encuentre ahí.
- **Los secretos** van del Keychain de macOS o de un aviso de contraseña directamente al campo. Nunca se devuelven al agente y se enmascaran en toda la salida.
- **La persona va primero.** Si hay entrada de teclado o ratón en la aplicación que plunge está manejando, espera (hasta 10 s; después se detiene); <kbd>Esc</kbd> dos veces detiene la ejecución en curso.

Contra lo que plunge no protege: otro programa local que ya pueda publicar eventos similares a los de hardware o usar la accesibilidad en tu Mac.

## El agente de plunge (opcional)

`plunge run --app Safari "search for running shoes and open the first result"` maneja una aplicación con su propio bucle de modelo, sin un cliente MCP. Habla con una API Responses compatible con OpenAI:

```sh
export PLUNGE_BASE_URL=https://api.openai.com/v1   # or ~/.config/plunge/base_url
export PLUNGE_MODEL=<model name>                   # or ~/.config/plunge/model
export PLUNGE_API_KEY=...                          # or ~/.config/plunge/api_key (chmod 600)
```

Los endpoints de Azure OpenAI reciben la cabecera `api-key`; los demás, `Authorization: Bearer`.

## Plunge.app y los inicios de sesión guardados

`plunge allow` y los inicios de sesión en Keychain (`plunge keychain add SITE ACCOUNT`) esperan que plunge esté dentro de un paquete de aplicación firmado, `~/Applications/Plunge.app`, para que macOS pueda conservar sus permisos y su acceso a Keychain entre recompilaciones. Los archivos del paquete están en `macos/`; el grupo de acceso a Keychain de `src/keychain.rs` pertenece al equipo de Apple del autor original, así que para usar inicios de sesión guardados tienes que firmar con tu propio equipo y cambiar ese grupo. Todo lo demás funciona con el binario normal mediante `plunge mcp --here`.

## Limitaciones

- Solo macOS.
- Las aplicaciones que exponen poco a través de la accesibilidad (juegos, editores de lienzo, algunos reproductores de vídeo) necesitan la vía de las capturas de pantalla, que es básica.
- Chrome y Safari ignoran las teclas enviadas a una ventana en segundo plano, así que al escribir se trae brevemente la aplicación al frente.
- La comprobación de pasos arriesgados es una lista de palabras, no una comprensión de la página.

## Créditos

- La tarea de benchmark y los identificadores de `FixtureApp` que usa `plunge bench` provienen de [Freefall](https://github.com/walidboulanouar/freefall) (MIT), con el que se midió plunge.
- Para encontrar ventanas en otros Spaces se usa la técnica privada `_AXUIElementCreateWithRemoteToken` popularizada por [alt-tab-macos](https://github.com/lwouis/alt-tab-macos); no se tomó código de allí.
- La comparación de tokens y velocidad de `bench/agents` también ejecuta [DeskDive](https://github.com/lymvista/DeskDive).

## Licencia

MIT o Apache-2.0, a tu elección.
