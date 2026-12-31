---
Nombre: Fase 4 - Interfaz adaptable para usarla desde el móvil
Estado: En curso
Resumen: 'Adaptar la ventana de titan-agent a pantallas estrechas y al dedo, para usarla desde el móvil con las aplicaciones remotas de titan-ssh. Sustituye al plugin que iba a repetir la interfaz en Android. Se hace después de la 0.10.0.'
Decisiones: '[[ADR-0023 Rust con GPUI y móvil por las apps remotas de titan-ssh]], aceptada por el usuario el 2026-12-17. Diseño: la opción B, elegida por el usuario el 2026-12-21, en [[Ventana estrecha con pestañas abajo y bandeja de peticiones]] (Propuesta). Reparto con titan-ssh: [[ADR-0026 Frontera con titan-ssh en el uso desde el móvil]] (Propuesta). Las notificaciones van aparte: «titan-ssh: Tareas/Plugin de notificaciones de titan-agent», que sustituye a [[Plugin de titan-ssh para las notificaciones]] (archivada).'
Bloqueada: []
Fecha de creación: 2026-11-14T15:28:51+01:00
Última modificación: 2026-12-31T09:13:03+01:00
---

# Fase 4 - Interfaz adaptable para usarla desde el móvil

## Objetivo

Usar titan-agent desde el móvil abriendo su ventana con las aplicaciones remotas
de titan-ssh ([[Decisiones/ADR-0023 Rust con GPUI y móvil por las apps remotas de titan-ssh|ADR-0023]]).
En el emulador de titan-ssh, esa ventana mide unos 450 px de ancho.

Hasta el 2026-12-17 esta tarea era un plugin de titan-ssh con el árbol, el
terminal y el monitor.

Se desbloquea el 2026-12-21, al publicarse la 0.10.0, que tocaba las mismas vistas.

## Antes de diseñar

Con titan-agent tal como está, desde el móvil:

- [ ] **Deslizar desplaza** la lista y la conversación. En el móvil, deslizar se
  envía como rueda, y GPUI ignoraba la rueda que inyectaba el agente de titan-ssh.
  El arreglo está en el `main` de titan-ssh desde el 2026-12-16, pendiente de la
  prueba del usuario, y necesita el agente actualizado en el equipo.
- [ ] **Escribir** en el campo con el teclado del móvil, con acentos. Sin móvil,
  con `titan-appsprobe` (texto compuesto «Árbol ñandú ¿qué tal? €»), llega bien
  al editor estrecho (2026-12-21); falta el teclado de Android de verdad.
- [ ] **Fluidez**, por Wi-Fi y con datos móviles.

## Propuesta de partida

Mirada sobre el código de la 0.10.0. El diseño acordado está en
[[Decisiones visuales/Ventana estrecha con pestañas abajo y bandeja de peticiones]],
que recoge y amplía estos puntos.

1. **Una vista cada vez** por debajo de unos 700 px: lista → conversación →
   detalle, con un botón para volver. Hoy la lista ocupa al menos 240 px.
2. **Sin anchos fijos que no quepan**: peticiones del chat (560 px), nueva sesión
   (420), monitor (440) y las columnas del resumen.
3. **Para el dedo**: zonas de toque más grandes y nada que solo aparezca al pasar
   el ratón, como los botones de la lista.
4. **Monitor**: el grafo y los carriles, solo en pantallas anchas; en el móvil, una
   vista simple.

## Diseño

El 2026-12-21 se dibujaron tres propuestas (A pila, B pestañas abajo y bandeja,
C conversación delante con hojas) en un lienzo fuera del repo, con siete
pantallas cada una. El usuario eligió la **B**:
[[Decisiones visuales/Ventana estrecha con pestañas abajo y bandeja de peticiones]],
en `Propuesta` hasta que la acepte. Antes de aceptarla quedan por confirmar el
umbral de 700 px, Enter como salto de línea en el editor, el texto a 15 px y el
monitor global en «equipos».

## Reparto con titan-ssh

**Principio** (acordado con el usuario el 2026-12-21): titan-agent sigue siendo
una app de PC y nunca sabe que está en un móvil; solo reacciona al ancho de su
ventana y a la entrada que recibe. Los supuestos de frontera, con quién cumple
cada uno, están en
[[Decisiones/ADR-0026 Frontera con titan-ssh en el uso desde el móvil|ADR-0026]].

- **titan-agent** (esta tarea): la disposición estrecha, las zonas de toque, nada
  que dependa del ratón, Esc en cada vista, adaptarse a cualquier alto y cambiar
  de disposición en vivo (F4, F6, F8 y F13 de ADR-0026, en su parte de
  titan-agent).
- **Fuera de esta tarea, en titan-agent**: la vía genérica para abrir una sesión
  desde fuera (F16), en [[Tareas/Abrir una sesión desde fuera de la ventana]].
- **titan-ssh** (se hace allí; se cita como texto porque los wikilinks no cruzan
  bóvedas). Tareas publicadas en el `main` de titan-ssh el 2026-12-30:
  - F1, F2, F13 y el resumen de F1–F16: «titan-ssh: Tareas/titan-agent desde el
    móvil con las aplicaciones remotas» (paraguas, con las comprobaciones de F1,
    F2 y F13). F13 se apoya también en «titan-ssh: Tareas/Nitidez y escalado
    HiDPI en las aplicaciones remotas» y en «titan-ssh: Tareas/Tamaño de una
    ventana remota abierta en dos equipos».
  - F3: «titan-ssh: Tareas/Rueda con origen en el escritorio y las apps remotas
    de KDE».
  - F5 y F12: «titan-ssh: Tareas/Atrás y controles de la ventana en las
    aplicaciones remotas de Android». Hoy atrás sale de la app remota y no llega
    nada al equipo; qué hace atrás lo decide el usuario.
  - F6, F7 y F8: «titan-ssh: Tareas/Teclado del móvil en las aplicaciones
    remotas». Hoy el teclado solo se abre con `[kbd]`; F8 ya se cumple en
    principio, porque la ventana se vuelve a pedir con el alto que queda.
  - F9: «titan-ssh: Tareas/Portapapeles de texto en las aplicaciones remotas» e
    «titan-ssh: Tareas/Imágenes en el portapapeles de las aplicaciones remotas»
    (hechas, por probar).
  - F10 y F11: «titan-ssh: Tareas/Diálogos, carpetas y enlaces que abre una
    aplicación remota». Hoy el selector de ficheros, el gestor de archivos y el
    navegador salen en el monitor del equipo, no en el móvil.
  - F14: «titan-ssh: Tareas/Consumo de datos y fluidez de las aplicaciones
    remotas en el móvil».
  - F15: «titan-ssh: Tareas/Plugin de notificaciones de titan-agent», bloqueada
    por «titan-ssh: Tareas/Sistema de plugins». Sustituye a
    [[Plugin de titan-ssh para las notificaciones]].
  - F4: titan-ssh no cambia nada.

Las comprobaciones de «Antes de diseñar» dependen de F3, F7 y F14.

**Probar sin móvil**: `titan-appsprobe`, una herramienta de desarrollo del
agente de titan-ssh, recorre un guion con el tamaño y la densidad del móvil,
toques, deslizamientos, texto compuesto, teclas, portapapeles y capturas en PNG,
contra un KWin anidado o contra el agente canary. Cómo usarla y lo que aún le
falta: la sección «Probar titan-agent de punta a punta sin móvil» de «titan-ssh:
Tareas/titan-agent desde el móvil con las aplicaciones remotas».

## Implementación en titan-agent

Rama `feat/ventana-estrecha`. Iba a ser la 0.10.1 (PR #38), pero el usuario
decidió el 2026-12-31 publicarla en la 0.11.0 (PR #39, commit `25b4e21`), junto
al historial de sesiones:
[[Versión 0.11.0 - Historial y ventana estrecha]]. Hecha con el equipo v7 (`.claude/skills/equipo`).

- **Modelos puros** en `crates/titan-agent/src/narrow.rs` (`titan_agent::narrow`):
  umbral y valores por confirmar como constantes, navegación (`NarrowNav`), fichas,
  filas de tres líneas, bandeja, respuestas recientes, tarjetas de equipos y
  `tool_insert`. `composer::edit_key_in` con `EnterMode`. `markdown::parse_narrow`
  pinta cada fila de una tabla como una ficha.
- **Vistas** en `crates/titan-agent/src/app/narrow.rs` y `app/narrow/`
  (`sessions`, `conversation` con el detalle, `editor`, `inbox`, `teams`, `new`).
  La ventana ancha no cambia: el chat ancho solo recibe un parámetro `narrow` y
  las peticiones del chat apilan sus botones con él.
- **Daemon**: evento `requests` (`Event::Requests`, `PendingRequest`) con todas
  las peticiones que esperan, de hooks de Claude Code y de chats abiertos
  (`crates/titan-agentd/src/hub/inbox.rs`); `chat_answer` responde a un hook sin
  tener el chat abierto. Las aprobaciones de Codex solo se conocen con su chat
  abierto (acordado con la decisión visual).
- **Los cuatro valores por confirmar** están en `narrow.rs`: `NARROW_BELOW`
  (700), `EDITOR_ENTER` (salto de línea; Ctrl+Enter envía), `NARROW_CHAT_TEXT` y
  `NARROW_CHAT_LINE` (15/22) y `TEAMS_SCOPE` (todos los equipos). Cambiar uno es
  cambiar su constante.
- **Kit de demo**: 14 escenas `estrecho-*` a 450 px; `TITAN_AGENT_DEMO_NARROW`
  abre una pestaña o capa; `DEMO_HOOK` admite varias peticiones; el tamaño mínimo
  de la ventana de demo baja a 320×320.

## Contrato

**Disposición y valores por confirmar** (`titan_agent::narrow`)

- **C1. Umbral.** `layout_for(w)` devuelve `Layout::Narrow` si `w < NARROW_BELOW`
  y `Layout::Wide` si `w >= NARROW_BELOW`. `NARROW_BELOW == 700.0`. Así,
  `layout_for(699.9) == Narrow`, `layout_for(700.0) == Wide`,
  `layout_for(450.0) == Narrow`, `layout_for(1440.0) == Wide`. Las constantes por
  confirmar valen: `NARROW_CHAT_TEXT == 15.0`, `NARROW_CHAT_LINE == 22.0`,
  `EDITOR_ENTER == EnterMode::Newline`, `TEAMS_SCOPE == TeamsScope::All`,
  `TOUCH_MIN == 44.0`.

**Navegación estrecha** (`titan_agent::narrow::NarrowNav`)

- **C2. Pestañas y conversación.** `NarrowNav::default()` es
  `{ tab: Tab::Sessions, screen: Screen::Root, editor: None }`.
  `open_tab(t)` deja `tab = t`, `screen = Root`, `editor = None` (también si ya
  estaba en `t`). `open_session(k)` deja `screen = Conversation(k)` y
  `editor = None`, sin cambiar `tab`. `open_detail()`: desde `Conversation(k)`
  pasa a `Detail(k)` y devuelve `true`; desde cualquier otra pantalla no cambia
  nada y devuelve `false`. `open_editor(k)` deja `editor = Some(k)` sin cambiar
  `tab` ni `screen` (el editor se pone encima de la pantalla actual: de una
  conversación, o de la bandeja para responder «otra…»). `session()` devuelve la
  clave de `Conversation(k)` o `Detail(k)`, y `None` en `Root` (no mira
  `editor`).
- **C3. Esc.** `escape(menu_open)` hace un paso y dice cuál, en este orden:
  1. `menu_open == true` → no cambia nada y devuelve `Back::Menu`;
  2. `editor == Some(_)` → `editor = None` (la pantalla de debajo se queda) y
     devuelve `Back::Editor`;
  3. `Detail(k)` → `Conversation(k)`, devuelve `Back::Detail`;
  4. `Conversation(_)` → `Root` (misma pestaña), devuelve `Back::Conversation`;
  5. `Root` sin editor → no cambia nada y devuelve `Back::Nothing`.
- **C4. Barra de pestañas visible.** `tabs_visible(field_focused)` es `false` si
  hay editor (`editor.is_some()`) o si `field_focused` es `true`; si no, `true`
  (también en `Conversation` y `Detail`).
- **C5. Cambio de disposición en vivo.** Al pasar a estrecha,
  `NarrowNav::entering(selected_session, new_open)`:
  `Some(k)` → `{ tab: Sessions, screen: Conversation(k), editor: None }` (aunque
  `new_open` sea `true`); `None` con `new_open == true` →
  `{ tab: New, screen: Root, editor: None }`; `None` con `false` → `default()`.
  Al pasar a ancha, `wide()` devuelve: `WideTarget::Session(k)` si `session()` es
  `Some(k)`; si no, `WideTarget::Session(k)` si `editor == Some(k)`; si no,
  `WideTarget::New` si `tab == New`; si no, `WideTarget::Keep`.

**Editor** (`titan_agent::composer`)

- **C6. Enter según el modo.** `edit_key_in(keystroke, EnterMode::Send)` devuelve
  exactamente lo mismo que `edit_key(keystroke)` (la función de hoy: ver firmas).
  Con `EnterMode::Newline`: `enter` sin modificadores → `Some(EditKey::ShiftEnter)`
  (salto de línea); `ctrl-enter` → `Some(EditKey::Enter)` (enviar);
  `shift-enter` → `Some(EditKey::ShiftEnter)`; `alt-enter` → `None`; cualquier
  otra tecla, lo mismo que `edit_key`.

**Sesiones** (`titan_agent::narrow`)

- **C7. Fichas de filtro.** `chip_counts(sessions)` cuenta: `all` = todas;
  `working` = estado `Working`; `needs_you` = `NeedsYou`; `waiting` = `Waiting`
  (las `Finished` solo cuentan en `all`). `chip_keeps(chip, state)`: `All` →
  siempre `true`; `Working`/`NeedsYou`/`Waiting` → solo su estado.
- **C8. Fila de sesión.** `row_lines(session, sessions, requests, team_size,
  now_ms)` da las líneas 1 a 3 de la fila (el nombre y el marcador los pone la
  vista):
  - `since`: `titan_agent_core::time::ago(t, now_ms)` con
    `t = session.state_since_ms` o, si falta, `session.started_at_ms`; cadena
    vacía si faltan los dos.
  - `context`, por orden: estado `Finished { failed: false }` → `"terminada"`;
    `Finished { failed: true }` → `"falló"`; `team_size == Some(n)` →
    `"equipo de {n}"`; `session.parent == Some(p)` y `p` está en `sessions` →
    `"de {nombre de p}"`; si no, el modelo (`session.model`) o `""` si no se sabe.
  - `third`: si hay en `requests` alguna petición con `session == session.key`,
    `Third::Asks(request_summary(&la_más_antigua.request.kind))` (la de menor
    `since_ms`); si no, si el estado es `NeedsYou`, `Third::Asks("te necesita")`;
    si no, `Third::Plain(x)` con `x` = el último componente de `session.cwd`
    (la carpeta) y, si `session.facts.branch == Some(b)`, `"{carpeta} · {b}"`.
- **C9. Resumen de una petición.** `request_summary(kind)`:
  `Command { command, .. }` → `"$ "` + la primera línea de `command`;
  `Files { paths, .. }` → con un fichero, `"editar {nombre}"` (último componente
  de la ruta); con varios, `"editar {n} ficheros"`;
  `Question { questions }` → la primera línea de `questions[0].question`
  (`"pregunta"` si no hay preguntas); `Elicitation { server, message }` →
  `"{server}: {primera línea de message}"`; `Plan { .. }` → `"aprobar un plan"`.

**Te necesita** (`titan_agent::narrow`)

- **C10. Bandeja.** `inbox(requests)` devuelve las peticiones ordenadas por
  `since_ms` ascendente (la más antigua primero) y, a igual `since_ms`, por
  `session` y luego por `request.id`; no quita ninguna.
  `answer_word(answer)`: `Allow { session: false }` → `"permitido"`;
  `Allow { session: true }` → `"permitido en esta sesión"`; `Deny` →
  `"denegado"`; `Cancel` → `"cancelado"`; `Answers { answers }` →
  `"respondido: "` + los valores unidos por `", "` en el orden de las claves;
  `Reject { .. }` → `"rechazado"`; `Terminal` → `"al terminal"`.
  `remember_answer(list, item)` pone `item` el primero y deja como mucho
  `ANSWERED_KEPT == 5` (quita las más antiguas, que son las del final).

**Equipos** (`titan_agent::narrow`)

- **C11. Tarjetas.** `team_cards(teams, sessions, scope, project, now_ms)` da una
  `TeamCard` por encargo **abierto** (`titan_agent_core::monitor::run_of(task)`
  es `Some(run)` con `run.closed == false`; los que dan `None` o están cerrados
  no salen), ordenadas por `run.last_ts_ms` descendente. Con
  `TeamsScope::Project`, solo las de `task.project_root == project` (ninguna si
  `project` es `None`); con `TeamsScope::All`, todas. Cada tarjeta lleva
  `id = TaskId::of(task)`, `project_root = task.project_root`,
  `project = team_project(task)`, `director` = la clave de
  `director_of(task, &run, sessions)` (o `None`), `director_name` = su `name`, y
  `board = board(task, &run, sessions, now_ms)` (funciones del núcleo: ver
  firmas). `now_line(&board, now_ms)`: `None` si `board.messages` está vacío; si
  no, el mensaje con mayor `at_ms` como `NowLine { from, to, text, live }` con
  `live = now_ms - at_ms <= MESSAGE_LIVE_MS` (6000 ms, constante del núcleo).

**Daemon** (`titan-agentd`, protocolo NDJSON)

- **C12. Evento `requests`.** El daemon manda a cada cliente **suscrito**
  (`subscribe`) el evento
  `{"event":"requests","params":{"requests":[ … ]}}`, cuyos elementos son
  `PendingRequest`: `{"session":"cl:<id>","request":{<ChatRequest>},"since_ms":<i64>}`
  (`ChatRequest` en el cable: `{"id","turn","kind":"command"|"files"|"question"|"elicitation"|"plan", …sus campos}`).
  Lo manda una vez justo después de responder a `subscribe` (tras la foto de
  sesiones, aunque la lista esté vacía) y otra cada vez que la lista cambia. La
  lista tiene **todas las peticiones que esperan**: las de los hooks de Claude
  Code de cualquier sesión, tenga su chat abierto o no, y las del último estado
  de cada chat abierto en el daemon (sin repetir una petición con la misma
  sesión e id). Orden: `since_ms` ascendente; `since_ms` es la hora (ms Unix) en
  que el daemon vio la petición por primera vez. Una petición respondida por
  cualquier vía, o que deja de esperar, sale de la lista en el siguiente evento.
- **C13. Responder sin el chat abierto.** `chat_answer`
  (`{"session","request","answer"}`) de un cliente que **no** tiene abierto el
  chat de esa sesión: si otro cliente lo tiene abierto, la respuesta va a ese
  chat como si fuera suyo; si nadie lo tiene abierto y `request` es una petición
  de hook que espera en esa sesión, se responde (resultado `{}`) y el hook recibe
  la decisión (la misma salida que si se respondiera con el chat abierto); si no,
  el error de hoy, código `chat_closed`. Con el chat abierto por ese cliente, todo
  sigue como hoy.

**No probados por tests** (vistas; los mira el evaluador visual y la prueba a
mano): las vistas pintan según estos modelos; zonas de toque ≥ `TOUCH_MIN`; nada
aparece solo al pasar el ratón, no hay menú contextual ni arrastre en estrecho;
el campo enfocado usa la vía estándar de entrada de texto de GPUI (ya la usa);
cualquier alto (todo se desplaza en vertical); la ventana ancha no cambia.

## Criterios visuales

Frente a la decisión visual «Ventana estrecha con pestañas abajo y bandeja de
peticiones», los tokens de `design/preview/` y
capturas del kit de demo a **450 px de ancho**:

1. **Estructura de una vista cada vez.** Barra superior de 48–56 px con el título
   y sus botones; contenido en medio; barra de pestañas de 64 px abajo con cuatro
   pestañas del mismo ancho, marcador encima del nombre en 12 px, la activa en
   `accent` con una raya `accent` de 2 px arriba y las demás en `mute`; el número
   de «te necesita» en `warning`; el `[*]` de equipos en `success` con un equipo
   vivo. La barra no sale en el editor. Nada cortado ni más ancho que la ventana.
2. **Para el dedo.** Toda zona pulsable mide al menos 44 × 44 px; filas de 52–64
   px; fichas de filtro de 44 px; botones de las peticiones apilados a todo el
   ancho y de 52 px; el `+` de cada proyecto visible sin pasar el ratón.
3. **Tipografía y color.** Chat a 15 px con 22 px de línea; el resto con la escala
   de la ventana ancha; marcadores ASCII; disciplina de color del lenguaje
   heredado: `warning` solo para lo que te necesita, `accent` para lo activo o
   elegido, `danger` para denegar, `mute` para lo secundario.
4. **Cada vista como en la decisión.** Sesiones: fichas bajo la barra, proyectos
   con su cabecera de 48 px, filas de tres líneas (estado, nombre y hace cuánto;
   pastilla del agente y contexto; qué pide en `warning` o la carpeta en `mute`).
   Bandeja: tarjetas con borde `hairline`, raya superior `warning` de 2 px y radio
   4 px, cabecera con la sesión y «abrir», permitir/denegar en dos columnas.
   Editor: a pantalla completa con `[x]`, destino y `[ok] enviar`, y cuatro botones
   del mismo ancho abajo. Nueva: encargo de 200 px y rejilla de ajustes de dos
   columnas de 64 px. Equipos: tarjetas con la franja «ahora» en `terminal-bg` y
   una fila de 52 px por agente.
5. **La ventana ancha no cambia.** A 1440 px, las escenas de siempre (inicio,
   chat, nueva, monitor) se ven igual que en `main`.

## Criterios de finalización

- Las comprobaciones previas están hechas.
- Hay una decisión visual aceptada para la ventana estrecha.
- A 450 px de ancho se puede elegir una sesión, leerla, escribir, responder
  permisos y preguntas, y lanzar una sesión nueva, sin nada cortado.
- La ventana ancha no cambia.
- El kit de demo tiene escenas a ese ancho.
- El usuario lo da por bueno en su móvil.

## Verificación

**Compuerta** (2026-12-30, sobre `main` con 8646601): `cargo fmt --all --check`,
`cargo clippy --workspace --all-targets -- -D warnings` y `cargo test --workspace`
en verde. Tests de aceptación de Sol (sin tocar): 7 en
`crates/titan-agent/tests/narrow_acceptance.rs` y 1 en
`crates/titan-agentd/tests/narrow_requests_acceptance.rs`, uno por apartado
C1–C13. Propios: 3 en `crates/titan-agent/tests/narrow_models.rs` y 1 unitario
del daemon (`hub::chat::tests`). `tests/demo_acceptance.rs` cambia sus límites
de tamaño a 320.

**Revisión** (revisor, una ronda, `changes_requested`, 8 hallazgos):

1. [aceptado] chat.rs: las peticiones del primer estado de un chat (historial de Codex) no entraban en `requests` hasta otro cambio. Ahora `snapshot_requests` las registra al abrir; test unitario `the_requests_of_a_chat_s_first_state_reach_the_inbox`.
2. [aceptado] inbox.rs: la respuesta de la bandeja se daba por hecha antes de que la daemon contestara. Ahora la tarjeta se oculta mientras va (`sending`), pasa a «respondidas» solo con éxito y, si la daemon la rechaza, vuelve con el error encima de la lista.
3. [aceptado] narrow.rs: al ensanchar con el editor de una respuesta abierto se perdía la sesión destino. El destino (`nav.wide()`) se calcula antes de cerrar el editor.
4. [aceptado] editor.rs: cancelar el editor de «otra…» o del motivo de rechazo perdía el texto. Se guarda por (sesión, finalidad) y se borra al confirmarse la respuesta.
5. [aplazado] sessions.rs: el filtro no usa la entrada estándar de GPUI (IME). Es el mismo campo y manejador que la ventana ancha (`filter_key`); cambiarlo a un campo estándar afecta a las dos y queda como tarea aparte.
6. [aceptado] app.rs: con el encargo enfocado y un menú abierto, Esc solo quitaba el foco. Ahora el Esc que consume un campo en estrecho hace también un paso atrás (cierra el menú o el editor) en el siguiente fotograma.
7. [aceptado] chat_requests.rs: en estrecho, «rechazar» un plan desde la conversación leía el campo ancho, oculto. Ahora abre el editor del motivo.
8. [aceptado en parte] La decisión de dónde escriben los botones del editor pasa a `titan_agent::narrow::tool_insert` con test. El resto (enrutado de foco y de envío en `settle_layout`/`editor_send`) se queda en la vista: aplica efectos del modelo `NarrowNav`, ya probado.

**Evaluador visual** (subagente Opus nuevo por ronda, capturas del kit a 450 px y
escenas anchas de la rama frente a las de `main`):

- Ronda 1: 4, 4, 3, 4 y 5 (la ventana ancha, idéntica a `main` salvo la hora y
  el parpadeo). Corregido: filas de 64 px y `[*]` en `success` tras el nombre;
  «nueva» no coge el foco al entrar; raya `warning` como borde superior de la
  tarjeta; fichero, `+n −m` y `[v] diff` en una fila; opciones sin elegir en
  `mute`; plan en texto plano; nombres de agente en «ahora»; título del detalle.
  Descartado: el número de «te necesita» en la escena del filtro (esa escena no
  tiene peticiones) y el orden de la bandeja (va por la antigüedad de la
  petición, no de la sesión).
- Ronda 2: 4, 5, 4 y 4. Corregido: fichas que cuentan lo filtrado y `[x]` en el
  filtro; agente como `cl`/`cx` en la barra de la conversación; «—» sin tiempo en
  equipos; «respondidas» en una línea; `[!]` en «carpeta borrada». Descartado:
  pintar en `accent` las opciones sin elegir (la ronda 1 pidió lo contrario y
  manda la disciplina de color).

**Punta a punta sin móvil** (2026-12-21) con `titan-appsprobe` en un KWin
anidado, `screen:@last,450,900,360` (densidad 3): el paso de ancha a estrecha en
vivo, toques en pestañas y filas, deslizar la lista, texto compuesto con acentos
y «€», Enter como salto de línea, Esc cierra el editor y conserva el borrador,
Ctrl+Enter envía, y una orden permitida desde «te necesita» llega al hook y pasa
a «respondidas» (escena `estrecho-respondida`). Trampas de la sonda, apuntadas en
titan-ssh: `wait` antes de `screen`, `focus:@last` antes de las teclas, la
ventana vuelve a su tamaño al acabar cada guion, y `demo.sh ui` necesita
`TITAN_DEMO_DIR` si cambia `XDG_RUNTIME_DIR`.

**Prueba a mano** (lo que no ven las capturas: toques, foco, scroll y el cambio
en vivo). `scripts/demo/demo.sh probar chat-pregunta` abre la ventana ancha con
una pregunta pendiente:

1. Estrecha la ventana por debajo de 700 px → pasa a una vista con cuatro
   pestañas abajo y la conversación de «maqueta del editor» abierta, con la
   pregunta y sus botones a todo el ancho.
2. Pulsa «te necesita» → sale la tarjeta de la pregunta con su raya `warning`;
   el número de la pestaña va en `warning`.
3. Elige «Izquierda» → la tarjeta se va y aparece en «RESPONDIDAS», en `mute`.
4. Pulsa «sesiones», desliza la lista y toca «sincronizar hosts» → se abre su
   conversación a 15 px; las tablas salen como fichas «cabecera: valor».
5. Toca «escribe…» → el editor ocupa la ventana sin pestañas. Escribe dos líneas
   con Enter → Enter salta de línea.
6. Pulsa Esc → vuelve a la conversación y el botón muestra el borrador; vuelve a
   abrir el editor → el texto sigue ahí.
7. Toca `[/] comandos` → sale el menú de comandos encima de los botones; Esc lo
   cierra sin cerrar el editor.
8. Pulsa Ctrl+Enter → se envía y vuelve a la conversación.
9. Toca `[i]` → el detalle a pantalla completa con renombrar, archivar, abrir
   carpeta y detener; `[<]` o Esc vuelve.
10. Pulsa «equipos» → tarjetas por encargo con la franja «ahora» y una fila por
    agente; tocar una fila abre su sesión.
11. Pulsa «nueva» → encargo arriba y la rejilla de ajustes; las pestañas siguen
    visibles hasta tocar el encargo. Abre «modelo» → menú de filas de 48 px.
12. Ensancha la ventana por encima de 700 px → vuelve la ventana ancha con la
    sesión que estaba abierta y el borrador intacto.

**Métricas**: Sol (`disenador_tests`) 1 turno, 227 s, 499 k tokens de entrada
(460 k en caché) y 6,7 k de salida; revisor 1 turno, 145 s, 1,19 M de entrada
(1,08 M en caché) y 5,5 k de salida. Luna no se usó. Evaluador visual: 2 rondas
(113 k y 111 k tokens).

**Carencias del equipo**:

- La skill pide copiar el contrato a la nota antes de lanzar a Sol, pero la
  nota de la tarea no estaba en `main` y el usuario pidió no copiarla a la rama.
  El contrato quedó solo en la especificación hasta el rebase. Propuesta: que la
  skill admita dejarlo en la especificación del encargo
  (`.agents/state/<id>/encargo.md`) cuando la nota no se puede tocar.
- `find -newermt` no funciona con el `find` del sistema (bfs): la comprobación
  de «más de 24 h» de la regla de disco dio un falso «nada reciente». Hay que
  usar `-mmin -1440`.
- Los criterios de los dos evaluadores se contradijeron en un punto (color de
  las opciones sin elegir). Propuesta: que la ronda 2 reciba lo descartado en la
  ronda 1 con su motivo.

**Pendiente**: que el usuario confirme los cuatro valores con la canary delante
y lo pruebe en su móvil; con eso, la decisión visual y la ADR-0026 pasan a
Aceptada. El filtro de sesiones aún no usa la entrada estándar de texto de GPUI
(hallazgo 5 de la revisión, igual que en la ventana ancha).

## Resultado
