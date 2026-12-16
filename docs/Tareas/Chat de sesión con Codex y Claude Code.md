---
Nombre: Chat de sesión con Codex y Claude Code
Estado: En curso
Resumen: 'Versión 0.8.0, después de la 0.7.0 (que trae la vista «conversación» y el campo de texto común): llenar la conversación con el chat, con menú `/` y `@`, en tres PR (titan-team por el app-server, chat de Codex, chat de Claude Code). En Codex, por el app-server compartido, con titan-team ejecutando sus turnos en el mismo app-server para que no haya dos escritores. En Claude Code, envío con `claude --resume` en un PTY del daemon, lectura de la transcripción y hooks al lanzar para responder permisos, preguntas y planes. Empieza con un spike con los CLI reales. La hace el equipo v7 (configuración de [[Equipo v7]]).'
Decisiones: 'Investigación y diseño con el usuario el 2026-11-17 (sesión «chat-sesion», lanzada desde control-3b): Codex y Claude a la vez; titan-team con cliente JSON-RPC propio (ADR-0013); rol ocupado → cola oficial; previa y decisión visual; ADR-0012 y ADR-0013 aceptadas por el usuario el mismo día; decisión visual aceptada tras revisar la previa; un solo campo de texto para «Nueva sesión» y el chat; menú `/`; diffs, permisos, preguntas y planes en el chat. Al diseñar la 0.7.0 (mismo día) el usuario decidió que el chat va en la 0.8.0, sobre la estructura de la 0.7.0. La versión se acuerda en cada PR.'
Bloqueada: []
Fecha de creación: 2026-11-17T23:30:00+01:00
Última modificación: 2026-12-16T18:47:55+01:00
---

# Chat de sesión con Codex y Claude Code

## Objetivo

Que el usuario hable con cualquier sesión desde un chat, sin romper la
comunicación del equipo y con un protocolo que sirva luego a Android:

- **Arquitectura**:
  [[Decisiones/ADR-0012 Chat de sesión sobre las vías oficiales de cada CLI|ADR-0012]].
- **Turnos de titan-team**:
  [[Decisiones/ADR-0013 Turnos de titan-team por el app-server de Codex|ADR-0013]].
- **Aspecto**:
  [[Decisiones visuales/Conversación de sesión y campo de texto común]].

Sustituye la vista de solo lectura y «tomar el control» de
[[Abrir los hilos del equipo en solo lectura desde la app]] y resuelve sus
hallazgos de la prueba manual.

**Cómo se trabaja**:

- con el equipo vigente, el v7 de [[Equipo v7]] (skill `equipo`), en la
  rama `feat/chat-sesion`, que ya trae la previa
  `design/preview/Conversacion.dc.html`. Lo que cambia la v7 para estas PR:
  - la especificación de cada PR lleva los títulos «Contrato», «Firmas» y
    «Criterios visuales» (la de la PR 1, «Sin interfaz»), o titan-team no
    lanza a Sol; los criterios visuales de las PR 2 y 3 salen de la
    decisión visual y de la previa, antes de implementar;
  - antes de Sol, un esqueleto con las firmas del contrato y cuerpos
    `todo!()` que compile (tipos de la conversación, variantes del
    protocolo…): sus tests deben compilar y, si no, su turno sale en rojo;
  - ningún apartado remite a otra regla («como el monitor», «la misma regla
    que X») sin dar su firma, y las rutas se describen por su significado
    («ruta absoluta»), no por su forma en Linux;
  - la PR 1 cambia titan-team: se dirige con titan-team fijado
    (`bin/team pin origin/main`) y, si añade claves a `team.toml`, se fija
    el commit propio en verde antes de la revisión (`bin/team pin HEAD`);
  - la prueba a mano de cada PR va completa en el mensaje al usuario (la
    orden, los pasos numerados y el resultado esperado), no solo en esta
    nota;
- **va después de la
  [[Versión 0.7.0 - Proyectos importados y monitor por sesión directora|0.7.0]]**,
  que deja hecha la vista «conversación» (borrador y sesión con terminal),
  el campo de texto común y el monitor por sesión directora; la rama hace
  rebase sobre `main` antes de empezar;
- el spike (parte 0) se puede hacer antes, porque no toca código de la app;
- **tres PR, en este orden**, con la versión que se acuerde en cada una:
  1. titan-team por el app-server (parte 1), que es independiente de la
     interfaz y deja un solo escritor por hilo;
  2. chat de Codex (partes 2 a 4 y 6 para Codex);
  3. chat de Claude Code (partes 2, 3, 5 y 6 para Claude).

## Investigación de paridad con Codex (2026-12-16)

El usuario pide investigar qué elementos del CLI y del escritorio de Codex
se pueden llevar al chat, siguiendo las mejoras recientes para Claude Code.
Esta sección recoge posibilidades, no un acuerdo de implementación ni un
cambio de las decisiones aceptadas.

### Alcance y evidencia

- Lectura del código de `main` y de la rama local `feat/chat-y-proyectos`
  (commit `58d8a50`), que incorpora el chat continuo, el aspecto de Claude
  Code y la selección de texto. `main` aún no contiene esas mejoras.
- Documentación oficial del app-server, CLI, revisiones, subagentes,
  worktrees y trabajo prolongado; changelog hasta Codex CLI 0.178.0,
  publicado el 2026-12-15.
- Binario local: `codex-cli 0.175.0`. Se generaron sus esquemas JSON con y
  sin `--experimental`, en temporales fuera del repositorio. Confirman la
  superficie del protocolo de esa versión; no garantizan la disponibilidad
  de una función para la cuenta, el modelo o el daemon que esté corriendo.
- No se iniciaron turnos de inferencia ni se tocaron sesiones existentes.
  Las posibilidades nuevas no tienen todavía prueba funcional en titan-agent.

### Base que ya existe en la rama reciente

El chat y su selección de texto se comparten entre agentes. El adaptador de
Codex ya convierte mensajes, resúmenes de razonamiento, comandos, cambios de
archivos, plan de pasos y diff de turno. Atiende permisos de comandos y
archivos, preguntas y elicitaciones MCP. El menú descubre modelos, modos,
perfiles de permisos y skills; ofrece compactar. Las búsquedas `@` usan
`fuzzyFileSearch` y las skills se envían como entradas estructuradas.
Los mensajes pasan por la cola oficial y se pueden retirar.

### Ampliaciones posibles

| Capacidad | Qué habría que añadir |
| --- | --- |
| Actividad nativa de Codex | Usar `commandActions`, estado, duración y carpeta del comando para mostrar lecturas, búsquedas y ejecución con etiquetas propias de Codex. El pintado actual usa convenciones de Claude Code para los dos agentes. |
| Salida de comandos en vivo | Consumir `item/commandExecution/outputDelta`; hoy se recoge `aggregatedOutput` en los elementos, pero no esos deltas. Plegado, copiar salida y estado final reutilizan la vista común. |
| Herramientas y búsquedas | Convertir `mcpToolCall`, `dynamicToolCall`, `webSearch` y `imageView`, ignorados por el adaptador actual. Mostrar herramienta, progreso, resultado y enlaces cuando los haya. |
| Subagentes | Convertir `collabAgentToolCall` y `subAgentActivity`; mostrar relación con el hilo principal, estado y acceso al hilo. Son subagentes de Codex, independientes de los roles de titan-team. |
| Imágenes | Ampliar el envío, hoy texto y skills, con `image`/`localImage`, y representar imágenes de entrada y elementos `imageGeneration` cuando el modelo y la cuenta los produzcan. |
| Planificación | Además del plan de pasos, representar el elemento textual `plan` y `item/plan/delta`. Separar comentarios de progreso y respuesta final mediante `agentMessage.phase`. |
| Contexto y uso | Consumir `thread/tokenUsage/updated`: última llamada, acumulado y `modelContextWindow`; mostrar estimación de ocupación, uso y compactaciones. La cuota de cuenta ya se consulta por `account/rateLimits/read`; no equivale al uso del hilo. |
| Modelo y esfuerzo | Completar el selector con `supportedReasoningEfforts` y el esfuerzo efectivo; respetar lo que devuelve el catálogo para el proveedor y la cuenta. |
| Revisión y Git | Exponer `review/start` para cambios sin commit, rama base, commit o instrucciones propias. Representar sus elementos de entrada/salida de revisión. Un panel Git con selección de archivos y comentarios por línea exige trabajo de producto adicional. |
| Historial | Renombrar, archivar, buscar y bifurcar desde un turno. `thread/fork.lastTurnId` copia el contexto hasta ese punto; no crea por sí solo un worktree ni aísla los archivos. `thread/revert` recorta conversación, no revierte código; `thread/rollback` ya no es la API vigente. |
| Cola | Añadir edición y reordenación con `thread/queue/update` y `thread/queue/reorder`. Mantener la regla aceptada de no dirigir el turno activo. |
| Procesos en segundo plano | Listar y terminar procesos individuales con `thread/backgroundTerminals/list` y `terminate` (experimentales). La presencia de estos métodos no sustituye una prueba con el daemon real. |
| Worktrees | Añadir un flujo explícito de sesión en worktree y gestión Git en el daemon. El CLI documenta `--worktree`; el flujo de Handoff del escritorio no se obtiene solo con `thread/fork`. |
| MCP y plugins | Mostrar servidores, herramientas, conexión y autenticación por las vías oficiales. El esquema incluye metadatos de interfaces MCP, pero renderizarlas requiere un host de UI adicional. La guía actual desaconseja usar `plugin/list`, `read`, `install` y `uninstall` en clientes de producción mientras siguen en desarrollo. |

### Prioridad propuesta y límites

1. Actividad completa y salida en vivo; resúmenes y respuesta final bien
   diferenciados; selector de esfuerzo; contexto y cuota en la barra inferior.
2. Imágenes, plan textual, subagentes y revisión con panel de cambios.
3. Historial avanzado, cola editable, procesos y sesiones en worktrees.

El protocolo ya permite dirigir un turno con `turn/steer`, pero ADR-0012
lo excluye por decisión del usuario: no se propone activarlo por defecto.
Objetivos persistentes y automatizaciones existen en Codex, pero su adopción
requiere diseñar su encaje con las salvaguardas de ADR-0001/0002/0012.
La novedad `/persistent` de 0.178.0 depende del modelo y no se da por
disponible en el binario local 0.175.0.

La implementación deberá comprobar capacidades y versión del servidor real,
mantener un respaldo legible para elementos desconocidos y distinguir métodos
estables, experimentales y en desarrollo. No hace falta leer credenciales
ni extraer la pantalla del TUI para estas ampliaciones.

### Fuentes

- [App-server oficial](https://learn.chatgpt.com/docs/app-server).
- [CLI de Codex](https://learn.chatgpt.com/docs/codex/cli).
- [Comandos del CLI](https://learn.chatgpt.com/docs/developer-commands?surface=cli).
- [Revisión de código](https://learn.chatgpt.com/docs/code-review?surface=cli).
- [Subagentes](https://learn.chatgpt.com/docs/agent-configuration/subagents).
- [Worktrees](https://learn.chatgpt.com/docs/environments/git-worktrees).
- [Trabajo prolongado y Persistent](https://learn.chatgpt.com/docs/long-running-work).
- [Tareas programadas](https://learn.chatgpt.com/docs/automations).
- [Changelog](https://learn.chatgpt.com/docs/changelog).
- [Notas del app-server de 0.175.0](https://raw.githubusercontent.com/openai/codex/rust-v0.175.0/codex-rs/app-server/README.md).

## Parte 0. Spike con los CLI reales (antes del contrato)

**Reglas**:

- datos inventados, un `CODEX_HOME` y una carpeta de proyecto de prueba
  cuando se pueda, y sesiones de Claude creadas para el spike;
- nada de sesiones reales del usuario;
- resultados anotados en esta nota, en «Spike»;
- **lo que el spike contradiga de las ADR se decide con el usuario antes de
  seguir.**

**Codex 0.169**:

1. `thread/queue/add` con el hilo libre (¿arranca ya?) y con un turno en
   curso (arranca al acabar, sin dirigirlo). `thread/queue/delete` y
   `thread/queue/changed`.
2. Dos clientes del mismo app-server sobre un hilo: los dos reciben las
   notificaciones; una aprobación la responde el primero y el otro recibe
   `serverRequest/resolved`.
3. Los parámetros exactos de `thread/start`, `thread/resume` y `turn/start`
   (sandbox, configuración, esfuerzo, `outputSchema`), y las formas de
   `thread/turns/list`, `item/tool/requestUserInput`, `collaborationMode`
   y `skills/list`.
4. Que un turno lanzado así por titan-team (prototipo) da el mismo
   resultado que `codex exec`: respuesta, informe con esquema, uso y
   actividad.

**Claude Code 2.1.x**:

5. `claude --resume <id> "texto"` en un PTY contra una sesión `--bg`:
   - libre y con un turno en curso (¿lo encola?);
   - cuándo se puede cerrar el PTY;
   - que cerrarlo no detiene la sesión.
6. Hooks puestos con `--settings`:
   - que la decisión de `PermissionRequest` evita el diálogo del TUI;
   - `PreToolUse` sobre `AskUserQuestion` con `updatedInput.answers`;
   - `ExitPlanMode`: aprobar y rechazar;
   - que el hook que termina sin decidir deja el diálogo;
   - el tope de espera.
7. La transcripción de una sesión de prueba: qué tipos de entrada hay para
   mensajes, razonamiento, herramientas (`Edit`, `Write`, `Bash`) y
   resultados. Con eso se escriben las fixtures a mano.
8. Escribir `/compact` en el PTY de `claude attach` sin Enter: queda escrito
   y el usuario lo lanza.

## Partes (el contrato numerado lo cierra el director tras el spike)

**Reglas comunes**:

- cada parte lleva sus firmas y al menos un test de aceptación de Sol;
- los nombres de abajo son la propuesta de las ADR, y el director los fija.

**1. titan-team por el app-server** (ADR-0013):

- cliente JSON-RPC con conexión al daemon compartido o servidor propio
  por stdio;
- turno nuevo y continuación, mapeo de notificaciones a `activity`,
  respuesta, esquema, uso, tiempo límite y `busy`;
- detección de turnos del usuario, commit y evento `user_turn`;
- `--dry-run`, y `FORMAT.md` y la skill `equipo` actualizados;
- tests con un app-server falso, reutilizando el de los tests del daemon.

**2. Núcleo**:

- tipos de la conversación: elementos (ampliar `TranscriptItem` o un tipo
  nuevo, con diff, plan y petición), estado del chat y cola;
- conversión de las notificaciones de Codex;
- parser tolerante de la transcripción de Claude, con «formato no
  reconocido» explícito;
- tipos de las peticiones al usuario y sus respuestas;
- el menú `/`: entradas por agente y la lista fija de comandos del CLI de
  Claude;
- el monitor lee el evento `user_turn`.

**3. Protocolo**, como ampliación compatible de ADR-0007:

- peticiones `chat_open`, `chat_close`, `chat_send`, `chat_unqueue`,
  `chat_interrupt`, `chat_answer`, `chat_menu` y `chat_command`;
- eventos `chat_item`, `chat_state` y `chat_request`;
- errores y su comportamiento con varios clientes;
- se anota en ADR-0007 en el mismo cambio.

**4. Daemon, Codex**:

- suscripción por chat abierto;
- `turn/start` o `thread/queue/add` según el estado, sin dirigir nunca un
  turno en curso;
- aprobaciones, preguntas, plan y elicitaciones;
- el menú (`model/list`, `skills/list`, `permissionProfile/list`…) y los
  comandos con método;
- `@` con `fuzzyFileSearch`.

**5. Daemon, Claude Code**:

- envío con `claude --resume` en un PTY propio;
- seguimiento de la transcripción;
- estado y `waitingFor` de `claude agents --json`;
- el subcomando `titan-agentd hook`: pregunta por el socket, espera solo
  si el chat de esa sesión está abierto, y si no, termina sin decidir;
- el `--settings` de los hooks en los lanzamientos de la app, visible en el
  comando exacto;
- el fragmento para los ajustes del usuario en la configuración, sin
  editarlos nunca.

**6. Interfaz**:

- el campo de texto y la vista «conversación» ya vienen de la 0.7.0; aquí
  se añade el menú `/` y `@` del campo;
- el cuerpo de la sesión pasa del terminal a la conversación, y sustituye a
  `thread_view.rs`;
- las peticiones al usuario, la cola, la línea de estado y `[t] terminal`;
- el clic en un rol del monitor o en una sesión del árbol abre la
  conversación.

## Criterios de finalización

**Con Codex**:

- con un rol del equipo libre y con el chat abierto, `titan-team ask` a ese
  rol funciona sin `busy`;
- un mensaje del usuario mientras el rol trabaja queda en cola y arranca al
  acabar el turno;
- el siguiente `ask` del director informa del turno del usuario
  (`user_turn`), con su commit.

**Con Claude Code**:

- un mensaje a una sesión `--bg` llega como turno del usuario y su
  respuesta aparece en el chat;
- con los hooks, un permiso y una pregunta se responden desde el chat;
- sin el chat abierto, el diálogo sale en el terminal.

**En la interfaz**:

- el menú `/` funciona en las dos sesiones;
- tras lanzar desde el borrador, el cuerpo de la sesión muestra la
  conversación y no el terminal;
- con una transcripción de formato desconocido, el chat lo dice y ofrece el
  terminal.

**Proceso**:

- revisión de Sol y evaluación visual del equipo v7;
- prueba manual del usuario con pasos numerados y el resultado esperado de
  cada uno;
- comprobaciones de «Comprobaciones y compuerta de "Hecha"» en verde;
- PR integrada con la versión acordada.

## PR 3 · Resultado (rama `feat/chat-claude`, versión 0.8.4)

La hizo la sesión «titan-agent: chat 0.8» sola (el usuario dejó en pausa la
línea del equipo el 2026-12-11), siguiendo ADR-0012 §3 y las decisiones del
usuario del 2026-11-19.

**Hecho**:
- **Núcleo**: `chat/claude.rs` convierte la transcripción local en elementos
  del chat. Es tolerante: solo lee `user`, `assistant` y
  `system/turn_duration`, salta las entradas `isMeta`, y dice «no
  reconocida» si no hay ninguna entrada conocida. `chat/claude/hooks.rs`
  traduce los hooks a peticiones y las respuestas a la salida del hook, y
  construye el `--settings` y el menú `/` (comandos del CLI al terminal,
  skills como mensaje sin barra). Tipos nuevos: `RequestKind::Plan` y las
  respuestas `Reject {reason}` y `Terminal`.
- **Daemon**: `hub/chat/claude.rs` sigue la transcripción (los últimos 4 MB
  al abrir y luego cada 250 ms). Para enviar ejecuta `claude --resume <id>
  "<texto>"` en un PTY propio y lo suelta con Ctrl+Z cuando el mensaje ya
  está en la transcripción. Solo envía a sesiones en segundo plano y
  libres: con la sesión trabajando o esperando responde `busy`, y los
  textos con `/` o `!` van al terminal. El estado sale de `claude agents`
  y de los hooks pendientes.
- **Hooks**: el subcomando `titan-agentd hook` pregunta al daemon (petición
  `hook`) y espera solo si el chat de esa sesión está abierto; si no,
  termina sin decidir. Se atienden `PermissionRequest` (orden o ficheros con
  su diff), `PreToolUse` sobre `AskUserQuestion` (respuestas por texto de
  la pregunta) y sobre `ExitPlanMode` (solo rechazar con motivo; «[t]
  aprobar en el terminal» deja el diálogo al TUI). `Elicitation` no se pone
  porque no se pudo probar en el spike.
- **Lanzamientos**: las sesiones de Claude que lanza la app llevan
  `--settings` con los hooks, y se ve en el comando exacto. El daemon solo
  acepta sus propios ajustes. La configuración muestra el fragmento, con
  `[c] copiar`, para quien quiera añadirlo a sus ajustes; la app no los
  edita nunca.
- **Interfaz**:
  - las sesiones de Claude abren en el chat;
  - mientras trabaja: «trabajando · espera a que acabe», Enter no envía y
    el borrador se conserva;
  - sin `[x] detener`;
  - el bloque del plan;
  - los comandos `/` del CLI se escriben en el terminal sin Enter.
- **Demo**: transcripciones inventadas, `--resume` simulado
  (`responder.py`) y las escenas `chat-claude` y `chat-plan` (un hook real
  de `titan-agentd hook` con un plan inventado).
- **Protocolo**: anotado en ADR-0007.

**Tests**:
- `titan-agent-core/tests/claude_chat.rs` (7): transcripción, resultado de
  órdenes, formato no reconocido, permisos, preguntas, plan, ajustes y
  menú;
- `titan-agentd/tests/claude_chat.rs` (4), con un `claude` falso: chat desde
  la transcripción y envío por `--resume`, nada mientras trabaja, hooks
  que esperan la respuesta (y quedan sin decisión al cerrar el chat), y
  `titan-agentd hook` sin chat abierto.

**Aplazado**: `Elicitation` (falta un servidor MCP de prueba); responder
desde el chat a sesiones interactivas (se leen pero no se escriben, como
dice la ADR).

### Prueba a mano (PR 3)

**A. Datos inventados**: `scripts/demo/demo.sh probar chat-plan`. Pasos en
el mensaje de la sesión al usuario.

**B. Claude Code real, daemon aparte**: `scripts/demo/chat-claude-real.sh`.
Pasos en el mensaje de la sesión al usuario.

**Verificación** (2026-12-11): fmt, clippy `-D warnings` y `cargo test
--workspace` en verde en local (290 tests); gitleaks en cada commit;
capturas de `chat-claude` y `chat-plan`; el usuario pasó las pruebas A y
B (esta con el Claude Code real).

## PR 2 · Contrato (chat de Codex)

Fijado por el director antes de los tests de Sol (encargo `v08-pr2`,
especificación completa en `.agents/state/v08-pr2/encargo.md`).
Desviación de ADR-0012 §2 acordada aquí: **cada envío va por la cola oficial
(`thread/queue/add`)**, también con el hilo libre (el spike comprobó que
entonces arranca ya), así que la app no usa nunca `turn/start` y no puede
dirigir un turno que empiece entre leer el estado y enviar. Los comandos
de modelo, modo y permisos van por `thread/settings/update`.

**C1. Tipos de la conversación** (`titan_agent_core::chat`, firmas abajo).
Forma en el protocolo (serde):
- `ChatItem` = `{"id", "turn", "done", "kind": "<tipo>", …campos del tipo}`
  con `kind` ∈ `user {text}`, `agent {text}`, `reasoning {text}`, `command
  {command, exit_code?}`, `file_change {paths, diff}`, `plan {steps: [{text,
  status: pending|in_progress|completed}]}`, `turn_diff {diff}`, `note
  {text}`.
- `ChatState` = `{"session", "status", "queue": [{id, text}], "requests":
  [ChatRequest], "detail"?}`, `status` ∈ `idle`, `working`, `waiting`,
  `read_only`, `unreadable`.
- `ChatRequest` = `{"id", "turn", "kind", …}` con `kind` ∈ `command
  {command, cwd?, reason?}`, `files {paths, diff, reason?}`, `question
  {questions: [{id, header, question, options: [{label, description}],
  other}]}`, `elicitation {server, message}`.
- `ChatAnswer` = `{"kind": "allow", "session": bool}` · `{"kind": "deny"}` ·
  `{"kind": "cancel"}` · `{"kind": "answers", "answers": {id: texto}}`.
- `MenuEntry` = `{"label", "description", "group", "action"}`, `action` =
  `{"kind": "insert", "text"}` · `{"kind": "command", "command", "args":
  {clave: valor}}` · `{"kind": "terminal", "text"}`.
- `clip_text(t)`: `t` si tiene como mucho `CHAT_TEXT_MAX` (20 000)
  caracteres; si no, sus primeros 19 999 caracteres y `…`.

**C2. Conversión de Codex** (`CodexChat`, puro). Para el hilo `T`:
- Se ignora todo mensaje cuyo `params.threadId` no sea `T`.
- `load_turns(data)`: `data` es la lista de turnos de `thread/turns/list`
  (**del más reciente al más antiguo**), cada uno `{id, items}`; deja los
  ítems de todos, **del más antiguo al más reciente** y en el orden de cada
  turno, convertidos con la tabla de abajo y `done = true`.
- Ítems (`params.item` de `item/started` y `item/completed`, y los de
  `load_turns`), con `id` = `item.id` y `turn` = `params.turnId` (o el `id`
  del turno):
  - `userMessage` → `user`, `text` = los `content[].text` de tipo `text`
    unidos con `\n`;
  - `agentMessage` → `agent`, `text` = `item.text`;
  - `reasoning` → `reasoning`, `text` = `item.summary` (lista de cadenas)
    unida con `\n`;
  - `commandExecution` → `command`, `command` = `unwrap_shell(item.command)`,
    `exit_code` = `item.exitCode`;
  - `fileChange` → `file_change`, `paths` = `changes[].path`, `diff` = los
    `changes[].diff` unidos con `\n`;
  - cualquier otro tipo: nada.
  `item/started` da `done = false`; `item/completed`, `done = true`. Una
  versión nueva de un ítem conserva su `id` y su sitio en la lista.
- `item/agentMessage/delta {itemId, delta}` y
  `item/reasoning/summaryTextDelta {itemId, delta}` añaden `delta` al texto
  del ítem `itemId` (si existe) y lo devuelven (`done = false`).
- `turn/plan/updated {turnId, plan: [{step, status}]}` → ítem `plan` con id
  `plan-<turnId>` (`status`: `pending`, `inProgress` → `in_progress`,
  `completed`), `done` = todos completados.
- `turn/diff/updated {turnId, diff}` se guarda; al llegar el
  `turn/completed` de ese turno se añade un ítem `turn_diff` con id
  `diff-<turnId>`, `done = true`, **al final**.
- Textos y diffs pasan por `clip_text`. Se guardan como mucho `CHAT_ITEMS`
  (300) ítems: al pasar, se quitan los más antiguos.
- Estado: `turn/started` → turno en curso = `params.turn.id`;
  `turn/completed` → ninguno. `set_status({"type": "active", …})` → turno en
  curso (id desconocido, `""`); `idle` u otro → ninguno. `status` =
  `waiting` si hay peticiones; si no, `working` con turno en curso; si no,
  `idle`. `set_queue(result)`: `queue` = `result.data[]` → `{id, text}` con
  `text` = los `input[].text` de tipo `text` unidos con `\n`.
- **Peticiones del servidor** (mensajes con `id` y `method`); el `id` de la
  `ChatRequest` es el `id` JSON-RPC como texto (número → sus cifras; cadena
  → ella misma), `turn` = `params.turnId`:
  - `item/commandExecution/requestApproval` → `command` (`command` =
    `unwrap_shell(params.command)`, `cwd`, `reason`);
  - `item/fileChange/requestApproval` → `files`, con `paths` y `diff` del
    ítem `file_change` de id `params.itemId` (vacíos si no está), `reason`;
  - `item/tool/requestUserInput` → `question` (`questions[]`: `id`,
    `header`, `question`, `options[]` `{label, description}`, `other` =
    `isOther`);
  - `mcpServer/elicitation/request` → `elicitation` (`server` =
    `serverName`, `message` = `message`, o `description`, o `""`);
  - otro método: nada (no se responde).
- `serverRequest/resolved {requestId}` de una petición que espera: sale de
  `requests` y se añade un ítem `note` con id `note-<id>`, texto
  `respondida en otra pantalla`, `done = true`.
- `apply` devuelve lo que cambió, en orden: `Item` por cada ítem nuevo o
  cambiado, `Request` por cada petición nueva y `State` cuando cambió el
  estado (status, cola o peticiones). Una petición nueva da `Request` y
  `State`.
- `answer(id, respuesta)`: la petición sale de `requests`; devuelve (el
  `id` JSON-RPC original, el resultado de `codex_answer`, un ítem `note` de
  id `note-<id>`, `done = true`, texto `answer_note(respuesta)`). Error si
  la petición no espera o la respuesta no encaja (y entonces sigue
  esperando).

**C3. Respuestas** (`codex_answer`, `answer_note`):

| Petición | Respuesta | Resultado JSON-RPC |
| --- | --- | --- |
| `command`, `files` | `allow {session: false}` | `{"decision": "accept"}` |
| `command`, `files` | `allow {session: true}` | `{"decision": "acceptForSession"}` |
| `command`, `files` | `deny` | `{"decision": "decline"}` |
| `command`, `files` | `cancel` | `{"decision": "cancel"}` |
| `question` | `answers {id: texto}` | `{"answers": {id: {"answers": [texto]}}}` (una por pregunta respondida) |
| `elicitation` | `allow` | `{"action": "accept", "content": {}}` |
| `elicitation` | `deny` | `{"action": "decline"}` |
| `elicitation` | `cancel` | `{"action": "cancel"}` |

Cualquier otra combinación es un error. `answer_note`: `respondiste
«permitir»`, `respondiste «permitir en esta sesión»`, `respondiste
«denegar»`, `respondiste «cancelar el turno»`, y para `answers`, `respondiste
«<textos en el orden de sus ids, unidos con ", ">»`.

**C4. Menú `/` de Codex** (`codex_menu(models, modes, profiles, skills)`,
con los `result` de `model/list`, `collaborationMode/list`,
`permissionProfile/list` y `skills/list`), en este orden y grupo:
1. `comandos`: `/compact` («resumir la conversación») → `command
   "compact"`, sin argumentos;
2. `modos`: por cada `data[]` de modos, `/<mode>` (descripción `name`) →
   `command "mode" {"mode": <mode>}`;
3. `modelos`: por cada `data[]` con `hidden` distinto de `true`, `/model
   <id>` (descripción `displayName`) → `command "model" {"model": <id>}`;
4. `permisos`: por cada `data[]` con `allowed` distinto de `false`,
   `/permisos <id sin «:» inicial>` (descripción `""`) → `command
   "permissions" {"profile": <id>}`;
5. `skills`: por cada skill de cada `data[].skills[]` (sin repetir nombre),
   `$<name>` (descripción `description`) → `insert "$<name> "`.

`skill_inputs(texto, skills)`: por cada palabra `$<name>` del texto (separada
por espacios) que sea una skill de `skills`, `{"type": "skill", "name",
"path"}` (su `path` de `skills/list`), una vez por skill y en orden.
`unwrap_shell`: si el programa (sin su ruta) es `sh`, `bash` o `zsh` seguido
de `-lc ` o `-c `, el guion sin unas comillas simples o dobles exteriores; si
no, la orden tal cual.

**C5. Protocolo** (ampliación compatible de ADR-0007; `PROTOCOL_VERSION`
sigue en 1). Peticiones y respuestas:

| Método | Params | Resultado |
| --- | --- | --- |
| `chat_open` | `{session}` | `ChatSnapshot {session, items, state}` |
| `chat_close` | `{session}` | `{}` |
| `chat_send` | `{session, text}` | `ChatSendResult {outcome: started \| queued, id}` |
| `chat_unqueue` | `{session, id}` | `{}` |
| `chat_interrupt` | `{session}` | `{}` |
| `chat_answer` | `{session, request, answer: ChatAnswer}` | `{}` |
| `chat_menu` | `{session}` | `ChatMenuResult {entries}` |
| `chat_command` | `{session, command, args}` | `{}` |
| `chat_files` | `{session, query}` | `ChatFilesResult {files}` |

Eventos (solo a los clientes que tienen ese chat abierto): `chat_item
{session, item}`, `chat_state` (el `ChatState`, con su `session`) y
`chat_request {session, request}`. Errores (`{"code", "message"}`):
- `not_found`: la sesión no existe;
- `unsupported`: no es una sesión de Codex (en esta PR, también Claude
  Code);
- `chat_closed`: ese cliente no tiene abierto el chat (todos menos
  `chat_open` y `chat_close`);
- `bad_request`: `text` vacío o solo espacios en `chat_send`; `command`
  desconocido en `chat_command`;
- `request_gone`: `chat_answer` a una petición que no espera, o con una
  respuesta que no encaja;
- `codex`: Codex no está disponible o respondió un error (el mensaje lo
  dice).

**C6. Abrir y cerrar** (daemon, Codex). `chat_open` de `cx:<T>`:
- conecta al app-server compartido (el socket de `codex app-server daemon
  version`), `initialize` con `experimentalApi: true`, y luego
  `thread/resume {threadId: T}`, `thread/turns/list {threadId: T, limit:
  20}` y `thread/queue/list {threadId: T}`;
- responde el `ChatSnapshot` con los ítems del historial (C2,
  `load_turns`), el estado de `thread.status` del resume y la cola;
- **una sola conexión por sesión**, aunque la abran varios clientes;
  `chat_close` del último (o su desconexión) hace `thread/unsubscribe
  {threadId: T}` y cierra la conexión;
- cada mensaje del servidor pasa por `CodexChat::apply` y sus cambios se
  envían como `chat_item`, `chat_request` y `chat_state` a todos los
  clientes que lo tienen abierto.

**C7. Enviar, quitar y detener.**
- `chat_send`: **siempre** `thread/queue/add {threadId: T,
  clientUserMessageId: <uuid nuevo>, input: [{"type": "text", "text"},
  …skill_inputs(text, skills de la carpeta)]}`; luego `thread/queue/list`.
  Si el mensaje ya no está en la cola, `outcome = started`; si está,
  `queued`. `id` = `queuedSubmission.id`. Nunca `turn/start` ni
  `turn/steer`. Después se envía el `chat_state` con la cola.
- `chat_unqueue {id}`: `thread/queue/delete {threadId: T,
  queuedSubmissionId: id}`, luego `thread/queue/list` y `chat_state`.
- `thread/queue/changed {threadId: T}`: `thread/queue/list` y `chat_state`
  si cambió.
- `chat_interrupt`: `turn/interrupt {threadId: T, turnId: <turno en
  curso>}`; sin turno en curso conocido, no envía nada y responde `{}`.

**C8. Peticiones al usuario.** `chat_answer {request, answer}`: con
`CodexChat::answer`, envía al app-server la respuesta JSON-RPC (`{"id": <id
original>, "result": …}`), y emite el ítem `note` y el `chat_state` sin la
petición. Si otro cliente (o el terminal) respondió antes, llega
`serverRequest/resolved` y la petición desaparece (C2). La app nunca
responde sola.

**C9. Menú, comandos y `@`.**
- `chat_menu`: `model/list {}`, `collaborationMode/list {}`,
  `permissionProfile/list {cwd}`, `skills/list {cwds: [cwd]}` (cwd = la
  carpeta de la sesión) → `codex_menu`.
- `chat_command`: `compact` → `thread/compact/start {threadId: T}`; `model
  {model}` → `thread/settings/update {threadId: T, model}`; `mode {mode}`
  → `thread/settings/update {threadId: T, collaborationMode: {mode,
  settings: {model: <modelo del hilo>}}}`; `permissions {profile}` →
  `thread/settings/update {threadId: T, permissions: profile}`.
- `chat_files {query}`: `fuzzyFileSearch {query, roots: [cwd]}` → `files` =
  los `path` de `result.files`, como mucho 20, en su orden.

**C10. Modelo del chat en la interfaz** (`titan_agent::chat`, puro).
- `ChatView::from_snapshot` guarda sesión, ítems y estado.
- `apply(evento)`: `chat_item` de su sesión añade el ítem o sustituye **en
  su sitio** al de su `id`; `chat_state` de su sesión sustituye el estado;
  `chat_request` de su sesión añade la petición a `state.requests` si su
  `id` no está; devuelve `true`. De otra sesión u otro evento: no cambia
  nada y devuelve `false`.
- `status_line`: `idle` → `libre · se envía ya`; `working` → `trabajando ·
  irá a la cola`; `waiting` → `te necesita · responde arriba`;
  `read_only` → `solo lectura: sesión interactiva en otro terminal`;
  `unreadable` → `no se puede leer la conversación con esta versión: usa el
  terminal`.
- `prefix`: `user` → `tú ›`; `agent` → `cx <modelo> ›` (Codex) o `cl
  <modelo> ›` (Claude Code); el resto, `None`.
- `diff_lines`: cada línea con su clase: empieza por `diff --git`,
  `index `, `--- ` o `+++ ` → `Header`; por `@@` → `Hunk`; por `+` →
  `Added`; por `-` → `Removed`; el resto → `Context`.
- `plan_marker`: `pending` → `[ ]`, `in_progress` → `[>]`, `completed` →
  `[ok]`.

**C11. Menú del campo de texto** (`titan_agent::composer_menu`, puro).
- `trigger(texto, cursor)` (offsets en bytes):
  - `Slash` si el texto empieza por `/`, el cursor está después de él y no
    hay espacio ni salto de línea entre ambos; `start = 0`, `query` = lo que
    hay entre `/` y el cursor;
  - `At` si la palabra que acaba en el cursor (desde el último espacio,
    tabulador o salto de línea anterior, o el principio) empieza por `@`;
    `start` = su `@`, `query` = lo que sigue hasta el cursor;
  - si no, `None`. `/` en medio del texto no abre nada.
- `filter(etiquetas, query)`: sin distinguir mayúsculas, primero las que,
  quitando un `/`, `$` o `@` inicial, empiezan por la query, y luego las
  que la contienen, cada grupo en su orden; query vacía → todas.
- `Selection`: `new(len)` en 0; `down` avanza y del último vuelve al 0;
  `up` retrocede y del 0 va al último; con `len = 0` no cambia.
- `accept(trigger, cursor, acción)`: `insert` → `Replace {start..cursor,
  text}`; `command` → `Command {command, args, start..cursor}`; `terminal`
  → `Terminal {text, start..cursor}`.

**C12. Cuerpo de la sesión** (`titan_agent::conversation`, puro).
- `default_body(Codex)` = `Chat`; `default_body(ClaudeCode)` = `Terminal`.
- `toggle_terminal(cuerpo, agente)`: `Chat` → `Terminal`; `Terminal` →
  `default_body(agente)`; `Monitor` → `Terminal`.
- `toggle_monitor` (ya existe) también pasa de `Chat` al monitor de la
  tarea más reciente cuando la sesión dirige alguna.

**C13. Monitor**: `TeamRun::from_events` convierte cada `user_turn {role,
text}` en un mensaje del feed de `tú` a `role` con ese `text`
(`FeedItem {from: Some("tú"), to: Some(role), text}`).

### Criterios visuales (PR 2)

Frente a `design/preview/Conversacion.dc.html` (estados 2, 3, 5 y el menú
de 4) y la decisión visual «Conversación de sesión y campo de texto común»:

1. **Bloques planos, sin burbujas**: cada bloque separado por un hairline,
   con su prefijo de autor en su color (`tú ›` en `ink`, `cx <modelo> ›` en
   cian); el texto del agente en `body`; razonamiento plegado en una línea
   `mute` («pensando…»); órdenes como `$ orden · código N` con el `$` verde
   o rojo.
2. **Cambios y diffs**: `edita a, b` con `[v]` que despliega el diff sobre
   `terminal-bg`, `+` en `success`, `-` en `danger`, cabeceras en `stone`;
   el plan con `[ ]`, `[>]`, `[ok]`.
3. **Peticiones**: bloque con borde izquierdo `warning` de 2 px y `[?]`,
   qué pide (orden, o ficheros con su diff, o pregunta con sus opciones) y
   los botones (`[ok] permitir` como primario, `permitir en esta sesión`,
   `denegar`, `cancelar el turno`); respondida, queda una línea `mute`.
4. **Cola y línea de estado**: mensajes en cola en `mute` con `[+] en cola`
   y `[x] quitar`, bajo la conversación; la línea de estado sobre el campo
   con el texto de C10 (y `[x] detener` cuando trabaja).
5. **Campo y menú**: el campo común abajo (fondo `surface`, borde
   `hairline`, `accent` con foco, radio 4 px, ayuda en `stone`); el menú `/`
   flota sobre el campo en `surface-elevated` con `hairline-strong`, filas
   con nombre y descripción `mute`, títulos de grupo, la fila elegida
   marcada con la barra `accent`.

## PR 2 · Resultado (rama `feat/chat-codex`, versión 0.8.3; la 0.8.1 fue la PR #26 y la 0.8.2 la #25)

**Hecho**: chat de las sesiones de Codex. El núcleo tiene los tipos y la
conversión (`chat.rs`, `chat/codex.rs`) y el protocolo `chat_*` (anotado en
ADR-0007). El daemon abre una conexión suscrita por chat abierto
(`hub/chat.rs`, `hub/chat/worker.rs`), y **cada envío va por la cola
oficial**. La interfaz tiene modelos puros (`titan_agent::chat`,
`composer_menu`, `conversation`) y la vista (`app/chat_view.rs`,
`app/chat_blocks.rs`), que sustituye a `thread_view.rs`: el clic en un rol
del monitor abre su chat. Los turnos del usuario salen en el feed del
monitor. La previa `Conversacion.dc.html` va integrada. El kit de demo trae
las escenas del chat, y `scripts/demo/chat-real.sh` sirve para probarlo con
el Codex real.

**Tests**: 12 de aceptación de Sol en los `chat_acceptance.rs` del núcleo,
del daemon y de la interfaz (turnos 1 y 2; el 2 añadió C13). Además, tests
propios: unitarios del convertidor, 4 del daemon (`tests/chat.rs`: el falso,
desconexión, hilo desconocido y dos aperturas simultáneas) y 4 de modelos
puros (`tests/chat_models.rs`). El app-server falso programable está en
`crates/titan-agentd/tests/support/mod.rs`.

**Revisión de Sol** (high, `--gate`): `changes_requested`, 7 mayores y 5
menores. Decisiones:

| Hallazgo | Decisión |
| --- | --- |
| Dos aperturas a la vez crean dos conexiones | Aceptado: reserva atómica de la entrada; test de dos aperturas simultáneas |
| Eventos posteriores al snapshot perdidos | Aceptado: la ventana guarda los que llegan antes de la respuesta y los aplica sobre el snapshot |
| Un chat cuya conexión cae queda inservible | Aceptado: la entrada se retira (solo la del propio hilo) y los clientes reciben `chat_state` `unreadable` con el motivo |
| Un Codex que no para de escribir bloquea los comandos | Aceptado: lotes de 200 mensajes entre comandos |
| El menú aceptado con el cursor fuera de su disparador provoca un pánico | Aceptado: `still_open` antes de aceptar, con test |
| `[t]` de un rol no listado no abre terminal | Aceptado: se crea y adjunta el terminal al pulsar `[t]` |
| Lógica de la vista sin modelo puro | Aceptado en parte: `question_answers`, `window`, `still_open` y `field_hint` puros y probados; el mapeo de teclas del campo sigue en `composer.rs` (cinco teclas) |
| Menú de más de 9 filas | Aceptado: la ventana de filas sigue a la selección |
| `clip_text` en órdenes, plan y notas | Aceptado |
| Error de `skills/list` ignorado al enviar | Aceptado: sale como error `codex` |
| Modelo local cambiado antes de la respuesta | Aceptado |
| Error de transporte tratado como `not_found` | Aceptado: sale como `codex` |

**Evaluador visual** (subagente de Opus nuevo, 2 rondas). Notas de la ronda 1:
3, 3, 4, 3, 4. Notas de la ronda 2: 3, 4, 4, 4, 4. Corregido:
- líneas compactas para la actividad del agente;
- marcadores de la línea de estado y `[x] detener` a la derecha;
- ayuda del campo según el estado y en stone;
- teclas del menú en la línea de estado, y el menú ya no la tapa;
- un solo «pensando…» por tramo;
- botones secundarios sobre canvas;
- texto de la cola en body;
- la fila elegida del menú no desplaza el texto;
- ruta de `edita` en body.

**Aplazado** (anotado para la PR 3 o siguiente):
- cursor de bloque;
- `[^]` en el diff de la petición;
- escenas de plan y de petición respondida (el app-server falso no emite
  `turn/plan/updated` ni la nota de la respuesta: necesitan clics o
  notificaciones en vivo).

**Cerrado antes de integrar** (2026-12-11, sesión «titan-agent: chat 0.8»):
- un solo bloque por turno con un único prefijo (`titan_agent::chat::rows`,
  puro y probado en `tests/chat_layout.rs`);
- markdown del texto del agente (`titan_agent::markdown`: títulos, listas,
  citas, código cercado, `código`, **negrita** y *cursiva*; vista en
  `app/chat_markdown.rs`);
- `[>]` junto al prefijo del turno que trabaja;
- escena `chat-desplegado` (razonamiento y diff desplegados, con markdown),
  con `TITAN_AGENT_DEMO_EXPAND=1`.

**Verificación** (local, 2026-11-19):
- fmt, clippy `-D warnings` y `cargo test --workspace` en verde, 272 tests;
- gitleaks en cada commit;
- capturas del kit de demo (7 escenas, PID comprobado);
- prueba con el Codex real en un daemon aparte (socket y configuración
  propios, hilo de prueba de luna borrado): abrir con historial, enviar
  (sale `started` y arranca ya por la cola), respuesta en streaming,
  `working` → `idle`, menú (84 entradas reales) y `@`.
- 2026-12-11: el evaluador cerró bloques por turno, markdown y la escena
  `chat-desplegado`. El usuario pasó las pruebas A y B, y la PR #27 se
  integró con squash (`fb12ee0`, versión 0.8.3, CI en verde). GitHub
  rechazó el correo noreply, así que el squash lleva el correo principal.

**Métricas PR 2** (de 21:10 a 23:40, con una pausa por el límite de uso):
- **Claude (Opus)**: unas 130 respuestas, 180 k de salida y 73 M de lectura
  de caché; 2 subagentes evaluadores (85 k y 80 k).
- **Codex**: Sol tests, 2 turnos (567 k y 778 k de entrada, casi todo en
  caché; 15 k y 16 k de salida); revisión high, 1,7 M de entrada (1,57 M en
  caché) y 12 k de salida.

### Carencias del equipo (PR 2)

1. **Una firma copiada de memoria**: el contrato dio `from_events ->
   TeamRun` y es `Option<TeamRun>`. Sol lo preguntó y costó un turno.
   *Ajuste*: copiar del código también las firmas de lo que ya existe
   (la skill ya lo dice; no lo hice).
2. **Esqueleto sin formatear**: el `fmt` de Sol reformateó código de
   producción y saltó el aviso de `allowed_paths`. *Propuesta*: `cargo fmt`
   antes del commit del esqueleto (añadirlo a la skill).
3. **Una carrera en los tests del daemon** (abrir el chat antes de que el
   daemon descubra la sesión) destapó un caso real: los hilos no listados de
   los roles. *Propuesta*: ninguna; fue útil.
4. **El evaluador no puede ver la previa renderizada** (Firefox headless no
   generó el PNG) y compara con los estilos del HTML. *Propuesta*: guardar
   capturas de la previa junto a ella en `design/preview/`.

### Prueba a mano (PR 2)

**A. Interacción con datos inventados**: `scripts/demo/demo.sh probar hilo`

1. Se abre el chat del rol de tests (Sol) → la conversación tiene
   `[v] pensando…`, una orden `$ … · código 0` con el `$` verde y
   `edita … [v]`; abajo, `[+] libre · se envía ya` y el campo con el foco y
   la ayuda `escribe a tests · sftp-renombrar… · / comandos…`.
2. Clic en `[v]` de `edita` → se despliega el diff (`+` verde, `-` rojo);
   otro clic lo pliega.
3. Escribe `/m` → el menú flota sobre el campo con modelos, comandos y
   permisos; ↑↓ mueven la barra; Esc lo cierra sin borrar el texto.
4. Borra y escribe `Mira @sync` → el menú `@` muestra dos ficheros; Enter
   inserta `@src/sync/resume.rs ` en el texto.
5. Clic en «estilos del editor» del árbol → una petición `[?] quiere editar
   src/editor/sidebar.css` con su diff y cuatro botones; la línea de estado
   dice `[?] te necesita · responde arriba`.
6. Clic en `denegar` → la petición desaparece y queda la línea `[ok]
   respondiste «denegar»`.
7. Clic en «revisor» → `[+] en cola · Cuando acabes…` con `[x] quitar`, y
   `[>] trabajando · irá a la cola` con `[x] detener` a la derecha.
8. `[t] terminal` → se ve el terminal; otro `[t]` vuelve al chat.
9. Cierra la ventana → la demo se para sola.

**B. Codex real, daemon aparte** (unas pocas llamadas de luna):

1. `scripts/demo/chat-real.sh up` → `Hilo de prueba: <id>`.
2. `scripts/demo/chat-real.sh abrir` → se abre una ventana aparte; en
   «otras carpetas», la sesión `prueba-chat` (cx luna). Ábrela → su chat
   tiene «Di solo: listo para la prueba del chat» y la respuesta.
3. Escribe `Di solo: hola` y Enter → `trabajando`, la respuesta aparece y
   vuelve a `libre`.
4. Escribe `Ejecuta sleep 20 y responde ok` y Enter. Mientras trabaja,
   `Di solo: después` y Enter → sale `[+] en cola`; al acabar el primero,
   arranca solo (sin interrumpirlo).
5. Escribe `/` → modelos, modos y permisos reales; `@not` → `notas.txt`.
6. Cierra la ventana y `scripts/demo/chat-real.sh down` → borra el hilo y la
   carpeta.

## PR 1 · Contrato (titan-team por el app-server)

Fijado por el director tras el spike, antes de los tests de Sol (encargo
`v08-pr1`, especificación completa en `.agents/state/v08-pr1/encargo.md`).
Sin interfaz.

**C1. Conexión.**
- El ejecutable es el de siempre: `TITAN_TEAM_CODEX` o `codex` del PATH.
- Antes del turno, titan-team ejecuta, sin shell,
  `<codex> app-server daemon version`. Si su salida estándar es un objeto
  JSON con `"status": "running"` y una cadena `socketPath`, y la plataforma
  admite sockets de dominio Unix, se conecta a ese socket (WebSocket sobre
  el socket, un mensaje de texto por petición o respuesta).
- En cualquier otro caso (otro `status`, salida que no es JSON, la orden
  falla, o no se puede conectar al socket) lanza `<codex> app-server` sin
  shell, con la carpeta de trabajo en el worktree del encargo, la entrada y
  la salida estándar por tuberías y el mismo entorno que hoy recibía `codex
  exec` (incluido `CARGO_TARGET_DIR` para un rol `workspace-write` con
  `project.target_dir`). Por stdio se intercambia **un objeto JSON por
  línea**. Ese servidor solo vive durante el turno: al acabar se cierra (y
  se mata su grupo de procesos si no sale).
- Si `<codex>` no se puede ejecutar, `ask` sale con 2 como hoy (mensaje que
  contiene `no está disponible`), sin escribir eventos.

**C2. Forma de las peticiones.** Cada petición es **un objeto JSON compacto
en una línea**, que empieza exactamente por `{"id":<n>,"method":"<método>"`
(luego `,"params":{…}}`), con `id` entero que empieza en 1 y crece de uno
en uno por conexión. Las notificaciones de titan-team no llevan `id`. Ningún
texto lleva saltos de línea sin escapar.

**C3. Saludo.** Primera petición: `initialize` con `params`
`{"clientInfo": {"name": "titan-team", "version": "<versión de titan-team>"},
"capabilities": {"experimentalApi": true}}`; tras su respuesta, la
notificación `{"method":"initialized"}`.

**C4. Hilo nuevo** (primer turno del rol en el encargo, o `--new`):
`thread/start` con `params`:
- `cwd`: la ruta absoluta del worktree del encargo;
- `model`: el `model` del rol; `sandbox`: el `sandbox` del rol;
  `approvalPolicy`: `"never"`;
- `config`: un objeto con
  - `model_reasoning_effort`: el `effort` del rol (solo si lo tiene);
  - cada par `clave=valor` de `[codex].config` y luego del `config` del rol:
    la clave tal cual (con sus puntos) y el valor leído como valor TOML
    (`"high"` → `"high"`, `5` → `5`, `true` → `true`, `["a"]` → `["a"]`); si
    no es TOML válido, la cadena tal cual. Un par posterior con la misma
    clave sustituye al anterior;
  - para un rol `workspace-write` con `project.target_dir`:
    `sandbox_workspace_write.writable_roots`: `[<ruta absoluta de
    target_dir>]` y `shell_environment_policy.set`: `{"CARGO_TARGET_DIR":
    "<ruta absoluta de target_dir>"}`.
- El hilo del rol es `result.thread.id`.

**C5. Hilo que continúa** (el rol ya tiene `thread_id` y no hay `--new`):
1. `thread/read {"threadId": <id>}`: si `result.thread.status.type` es
   `"active"`, el turno es **`busy`** (C9) y no se envía nada más;
2. `thread/turns/list {"threadId": <id>, "limit": 50}` (para C8);
3. `thread/resume` con `threadId` y los mismos `model`, `sandbox`,
   `approvalPolicy` y `config` de C4 (sin `cwd`).
- Si `thread/resume` o `turn/start` responden un error JSON-RPC cuyo
  `message` contiene `already has an active writer` (sin distinguir
  mayúsculas), el turno es **`busy`** (C9).
- Cualquier otro error JSON-RPC en `initialize`, `thread/start`,
  `thread/read`, `thread/turns/list`, `thread/resume` o `turn/start` deja el
  turno en `error`, con el mensaje del error en el `.stderr` del turno.

**C6. El turno.**
- `turn/start` con `params` `{"threadId": <id>, "input": [{"type": "text",
  "text": <prompt>}]}` y, si el rol tiene `output_schema`, `"outputSchema":
  <el contenido JSON de ese fichero>`. El turno es `result.turn.id`.
- Solo cuentan las notificaciones (mensajes con `method` y sin `id`) cuyo
  `params.threadId` es el del hilo y cuyo `params.turnId` (o
  `params.turn.id`) es el del turno:
  - `item/started` produce un evento `activity` (como mucho 200 por turno,
    texto de 200 caracteres como mucho) según `params.item.type`:
    - `commandExecution` → `$ <command>`, quitando la envoltura de shell
      (`/usr/bin/bash -lc 'cargo test'` → `$ cargo test`; la regla de hoy:
      si el programa es `sh`, `bash` o `zsh` con `-lc` o `-c`, se toma el
      guion y se le quitan unas comillas simples o dobles exteriores);
    - `fileChange` → `edita <rutas>`: las `path` de `item.changes`, unidas
      por `, `, relativas al worktree cuando están dentro;
    - `mcpToolCall` → `mcp_tool_call`; `webSearch` → `web_search`;
    - cualquier otro tipo no produce evento;
  - `item/completed` con `item.type = "agentMessage"`: su `item.text` es la
    respuesta del turno (gana el último);
  - `thread/tokenUsage/updated`: el `usage` del turno es la **suma** de
    `tokenUsage.last` de todas las del turno (`inputTokens` →
    `input_tokens`, `cachedInputTokens` → `cached_input_tokens`,
    `outputTokens` → `output_tokens`);
  - `turn/completed` cierra el turno: `turn.status = "completed"` → `ok`;
    cualquier otro (`failed`, `interrupted`) → `error`, con
    `turn.error.message` (si lo hay) en el `.stderr` del turno.
- Si la conexión se cierra (o el servidor propio sale) antes de
  `turn/completed`, el turno es `error`.
- **Peticiones del servidor** (mensajes con `id` y `method`, p. ej.
  aprobaciones o preguntas): titan-team **no las responde** ni las rechaza.
- La respuesta se guarda como hoy: `NN-<rol>.md`, o `NN-<rol>.json` si el
  rol tiene `output_schema` (y entonces se interpreta como hoy para
  `report`).

**C7. Tiempo límite y cierre.**
- Si el turno no completa en `timeout_s` del rol: `turn/interrupt
  {"threadId", "turnId"}`, se espera como mucho 10 s a su `turn/completed` y
  el estado es `timeout` (aunque llegue `interrupted`). Salida 1, como hoy.
- Al acabar (bien, mal o por tiempo), si hubo hilo: `thread/unsubscribe
  {"threadId"}` y se cierra la conexión; el servidor propio se cierra.
- **Salidas del turno** en `<state_dir>/<encargo>/`:
  - `NN-<rol>.jsonl`: cada mensaje recibido del servidor que lleva
    `method` (notificaciones y peticiones del servidor) y cuyo
    `params.threadId`, si lo tiene, es el del hilo, uno por línea, en orden
    de llegada;
  - `NN-<rol>.stderr`: el stderr del servidor propio (vacío con el daemon)
    y los mensajes de error de C5 y C6.

**C8. Turnos del usuario con un rol.**
- El historial (`<state_dir>/<encargo>.json`, `history[]`) guarda en cada
  entrada un campo nuevo **`turn_id`**: el `turn.id` de Codex del turno, o
  `null` si no llegó a empezar (p. ej. `busy`). Las entradas antiguas no lo
  tienen y valen `null`.
- Al continuar un hilo (C5, paso 2), con los turnos de `thread/turns/list`
  (`result.data`, **del más reciente al más antiguo**): se recorren desde el
  más reciente hasta el primero cuyo `id` sea el `turn_id` de alguna entrada
  del historial de ese rol; los recorridos antes de él son **turnos del
  usuario**. Si ninguno coincide (historial sin `turn_id`), no hay turnos del
  usuario.
- Si hay alguno, **antes** de `brief_sent`:
  - si `project.autocommit` es `true` y el rol es `workspace-write`, se hace
    commit de todo lo que haya sin confirmar en el worktree (como el commit
    de un turno: `git add -A`, y nada si no hay cambios) con el mensaje
    exacto `team: turnos del usuario con <rol>`;
  - se escribe el evento **`user_turn`** con `role`, `thread_id`, `turns`
    (cuántos), `text` (el texto del primer elemento `userMessage` del turno
    del usuario **más antiguo**: la concatenación de sus `content[]` de
    `type = "text"`, cortada a 200 caracteres con `…`), `commit` (el hash
    corto, o `null`) y `changed_files` (las rutas del commit, o `[]`);
  - la salida de `ask` lo cuenta **antes** de la respuesta: en texto, una
    línea que empieza por `Turnos del usuario con <rol>: <N>`; con `--json`,
    el campo `user_turns`: `{"turns": N, "text": …, "commit": …}`. Sin turnos
    del usuario, la línea no sale y `user_turns` es `null`.
- `user_turn` es un tipo nuevo del log de eventos v1 (`v` sigue en 1).

**C9. Hilo ocupado (`busy`).** Mismo contrato que hoy, con textos nuevos:
salida 4, nada se ejecuta (ni `checks` ni commit), el rol conserva su
`thread_id` y su número de turnos, la ronda de revisión no se gasta, no hay
reintentos ni hilo nuevo, y `turn_finished` sale con `status = "busy"` y
`text = "hilo de <rol> ocupado"`. En stderr, una línea que empieza por
`El hilo de <rol> está ocupado`. Ocurre por C5 (estado `active` o «active
writer»).

**C10. `--dry-run`.** No ejecuta `<codex>` (tampoco `daemon version`) ni se
conecta. Imprime en stdout:
- una línea `Peticiones JSON-RPC:` y, debajo, una línea por petición que se
  enviaría con la forma de C2: `initialize`, luego `thread/start` (hilo
  nuevo) o `thread/resume` (hilo que continúa; sin `thread/read` ni
  `thread/turns/list`), y `turn/start` con el prompt completo;
- después, como hoy, `--- prompt ---` y el prompt.
Sigue sin efectos: ni eventos, ni historial, ni `checks`.

**C11. Documentación.** `titan-team doc` (imprime
`crates/titan-team/FORMAT.md`) nombra `app-server`, `user_turn` y `turn_id`,
y ya no dice que el turno se ejecuta con `codex exec`.

## PR 1 · Resultado (rama `feat/v0.8.0`, versión 0.8.0)

**Hecho**: titan-team ejecuta los turnos por el app-server (`crates/titan-team/src/appserver.rs`,
`codex.rs`, `user_turns.rs`), turnos del usuario con commit y evento
`user_turn`, `turn_id` en el historial, `FORMAT.md` y la skill `equipo`
actualizados, y el kit `scripts/demo/equipo-appserver.sh` para probarlo con
el Codex real. El monitor ignora `user_turn` hasta la PR 2.

**Tests**: 8 de aceptación de Sol en `crates/titan-team/tests/appserver_acceptance.rs`
(turno 1, commit `d17fda2`; turno 2 solo cambió un `.last()` que clippy
rechazaba), 10 propios en `tests/appserver.rs` (el falso, el daemon por
WebSocket, la suma de `usage`, `busy` sin turnos del usuario repetidos y las
regresiones de la revisión) y unitarios en `codex/tests.rs`, `user_turns.rs`
y `appserver.rs`. El app-server falso compartido es `tests/support/mod.rs`.
Los tests antiguos (`cli.rs`, `equipo_v5/v6/v7`, `phase3`) los pasó Luna al
falso nuevo (2 turnos).

**Revisión de Sol** (high, `--gate`, hilo nuevo): `changes_requested`, 8
mayores y 2 menores. Decisiones del director:

| Hallazgo | Decisión |
| --- | --- |
| El plazo no vence con un servidor que no para de escribir | Aceptado: se comprueba antes de cada lectura; bandeja de mensajes acotada (10 000) |
| `initialize` fallido deja vivo el servidor propio | Aceptado: se cierra y su stderr va al error |
| `--gate` se ejecuta con el hilo ocupado | Aceptado: con `busy` no se ejecuta nada |
| `busy` en `turn/start` tras registrar los turnos del usuario | Aceptado en parte: `thread/resume` va antes de anunciar el turno (así `busy` por «active writer» no registra nada) y, con `--gate`, se relee el estado justo antes de `turn/start` para no dirigir un turno del usuario que empiece durante la compuerta. Queda una ventana de milisegundos sin cubrir |
| Un Codex no ejecutable escribe eventos | Aceptado: salida 2, «no está disponible», sin eventos |
| La interrupción podía esperar 20 s | Aceptado: un solo plazo de 10 s; `thread/unsubscribe` como mucho 3 s |
| Si falla el commit de los turnos del usuario, se sigue | Aceptado: el turno se detiene (salida 2) para no mezclar sus cambios con los del rol |
| El servidor propio que sale con un hijo vivo no se detecta | Aceptado: se vigila su salida mientras se espera |
| El `.jsonl` pierde mensajes de la preparación y del cierre | Aceptado: se vuelcan al cerrar |
| `daemon version` con salida ≠ 0 | Aceptado |

**Hallado en la prueba con el Codex real** (antes de la revisión): un turno
del usuario se registraba aunque luego el hilo saliera `busy`, y se habría
contado dos veces. Corregido (resume antes de anunciar) y con test.

**Integrada**: PR #16, squash `21e5e07` en `main` con autorización del
usuario tras su prueba a mano (los 8 pasos, bien), CI en verde (`Cambios`,
`Fugas`, `Verificar`, `Windows`). GitHub rechazó `--author-email` con el
correo noreply y se integró sin él. Versión 0.8.0, sin Release.

**Verificación** (local, 2026-11-19): `cargo fmt --all --check`, `cargo
clippy --workspace --all-targets -- -D warnings` y `cargo test --workspace`
en verde (250 tests). Con el Codex real (daemon compartido 0.170, `gpt-6-luna`
low, repo de prueba, hilos borrados al acabar): turno nuevo por el daemon con
`CARGO_TARGET_DIR` en las órdenes del rol; turno del usuario por el mismo
daemon → el siguiente `ask` lo cuenta, hace commit y escribe `user_turn`;
turno del usuario en curso → `ask` sale con 4 sin ejecutar nada.

**Métricas (spike + PR 1)**: de 20:05 a 21:10, unos 65 min. Claude (esta
sesión, Opus): 176 respuestas, 178 llamadas, 169 k de salida, 0,38 M de
escritura en caché y 47 M de lectura. Codex:

| Encargo | Rol | Entrada (caché) | Salida | Tiempo |
| --- | --- | --- | --- | --- |
| spike | luna low, 9 turnos cortos | ~18 k c/u | — | — |
| `v08-pr1` t1 | Sol, tests | 276 k (234 k) | 9,8 k | 238 s |
| `v08-pr1` t2 | Sol, lint | 555 k (507 k) | 10,4 k | 36 s |
| `v08-pr1-tests` t1 | Luna, tests antiguos | 1,02 M (0,98 M) | 4,3 k | 198 s |
| `v08-pr1-tests` t2 | Luna, tests antiguos | 2,32 M (2,25 M) | 9,0 k | 181 s |
| `v08-pr1-revision` | Sol, revisión high | 796 k (698 k) | 7,4 k | 219 s |

Claude del spike: unos 12 turnos de haiku.

### Carencias del equipo (PR 1)

1. **El primer turno de Luna se quedó a medias** (3 de 5 ficheros, 1 M de
   entrada): paró al ver que la compuerta fallaba por un lint en un test de
   Sol que no podía tocar. *Causa*: la comprobación `build` de Sol compila
   pero no pasa clippy, así que el lint llegó a la compuerta de Luna.
   *Propuesta*: que `build_cmd` del equipo sea `cargo clippy --workspace
   --all-targets -- -D warnings` (compila los tests y además pasa los
   lints).
2. **Orden en segundo plano con tope**: Sol se lanzó con un tope de 10 min
   en la orden de fondo, menor que su `timeout_s` más las comprobaciones.
   Salió bien por poco. *Ajuste aplicado*: los turnos largos se lanzan
   desacoplados (`setsid nohup`) y se espera con un monitor. *Propuesta*:
   decirlo en la skill.
3. **Luna gasta mucha entrada en ediciones repetitivas largas** (3,3 M en
   dos turnos para 5 ficheros de tests). Aun así ahorra cuota de Claude.
   *Propuesta*: nada por ahora; anotarlo si se repite.
4. **Un fallo de diseño solo salió con el CLI real** (turno del usuario
   contado dos veces con `busy`): el contrato fijaba el orden de las
   peticiones pero no qué pasa con lo ya registrado si después sale
   `busy`. *Propuesta*: en contratos con efectos antes de una petición que
   puede fallar, un apartado que diga qué efectos quedan.

### Prueba a mano (PR 1)

Sin ventana: se prueba con el Codex real (unas pocas llamadas cortas de
luna). Desde la carpeta del repo:

1. `scripts/demo/equipo-appserver.sh up` → compila titan-team, crea un repo
   de prueba y el primer turno del rol `escritor` sale `estado: ok`, con la
   respuesta `hecho` y un commit con `cometa.txt`; al final, `Hilo del rol:
   <id>`.
2. `scripts/demo/equipo-appserver.sh hilo` → imprime `cd … && codex resume
   <id>`. Ejecútala en otro terminal → se abre el terminal de Codex con el
   hilo del rol.
3. En ese terminal escribe «Crea el fichero usuario.txt con el texto hola» y
   espera a que acabe → Codex crea el fichero.
4. Con el terminal de Codex abierto, `scripts/demo/equipo-appserver.sh
   siguiente` → primero `Turnos del usuario con escritor: 1 («Crea el
   fichero usuario.txt…»), commit <hash>` y luego el turno 2 `ok`. **No sale
   «active writer».**
5. En el terminal de Codex pide algo largo («Ejecuta sleep 30 y responde
   ok») y, mientras trabaja, `… siguiente` → sale con 4 y `El hilo de
   escritor está ocupado…`; no se ejecuta nada.
6. Cuando acabe, `… siguiente` → cuenta 1 turno del usuario (el del paso 5)
   y el turno sale `ok`.
7. `scripts/demo/equipo-appserver.sh eventos` → cada `user_turn` va antes de
   su `brief_sent`.
8. Sal del terminal de Codex y `scripts/demo/equipo-appserver.sh down` →
   borra el hilo de prueba en Codex y la carpeta.

## Spike

Hecho el 2026-11-19 por la sesión de la 0.8.0 (Opus), con Codex CLI 0.169.0
(el daemon compartido corría la **0.170.0**) y Claude Code **2.1.328**.
Modelos baratos (Codex `gpt-6-luna` con esfuerzo `low`, Claude `haiku`),
una carpeta de proyecto de prueba con datos inventados, y hilos y sesiones
propios, **borrados al acabar** (5 hilos de Codex con `thread/delete`; 3
sesiones de Claude paradas y sus ficheros borrados). Ninguna sesión del
usuario tocada.

### Codex (app-server, WebSocket sobre el socket del daemon compartido)

1. **Cola** (`thread/queue/*`, pide `experimentalApi: true` en
   `initialize.capabilities`):
   - `thread/queue/add {threadId, clientUserMessageId, input}` →
     `{queuedSubmission: {id, input, clientUserMessageId}}`;
   - con el hilo **libre** arranca ya (`thread/queue/changed` ×2 y
     `turn/started`); con un turno en curso **espera** y arranca como turno
     nuevo al acabar, sin dirigirlo;
   - `thread/queue/list {threadId}` → `{data: [QueuedSubmission]}`;
     `thread/queue/delete {threadId, queuedSubmissionId}` → `{deleted: true}`;
   - `thread/queue/changed {threadId}` no trae la cola: hay que pedir
     `list`.
   - El `userMessage` del turno que sale de la cola lleva
     `clientId = clientUserMessageId`.
2. **Dos clientes** del mismo app-server: tras `thread/resume`, los dos
   reciben todas las notificaciones del hilo y **las dos peticiones** del
   servidor (mismo `id`). Responde el primero y el otro recibe
   `serverRequest/resolved {threadId, requestId}`; una respuesta tardía del
   segundo no rompe nada. `thread/unsubscribe` → `{status: "unsubscribed"}`.
   **Un hilo sin turnos no se puede reanudar** desde otro cliente («no
   rollout found»).
3. **Parámetros (0.169/0.170)**:
   - `thread/start {cwd, model, sandbox: "read-only"|"workspace-write",
     approvalPolicy: "never"|"on-request"|"untrusted", config: {clave:
     valor}}` (el esfuerzo va como `config.model_reasoning_effort` o
     `turn/start.effort`) → `{thread: {id, path, status…}}`;
   - `thread/resume {threadId, model?, sandbox?, approvalPolicy?, config?,
     cwd?}`; con el hilo cargado en otro proceso responde el error
     `thread <id> already has an active writer` (comprobado con un
     `codex app-server` por stdio frente al daemon);
   - `turn/start {threadId, input: [{type: "text", text}], effort?,
     outputSchema?, collaborationMode?}` → `{turn: {id, status:
     "inProgress"}}`;
   - `thread/turns/list {threadId, limit?, cursor?, sortDirection?}` →
     `{data: [Turn], nextCursor}`, **del más reciente al más antiguo**; cada
     `Turn {id, status, items (resumen: userMessage y agentMessage),
     startedAt, completedAt}`;
   - `item/tool/requestUserInput` (servidor → cliente, en modo plan):
     `{threadId, turnId, itemId, questions: [{id, header, question, isOther,
     isSecret, options: [{label, description}]}], isBlocking}`; respuesta
     `{answers: {<id>: {answers: ["…"]}}}`. Funcionó.
   - `collaborationMode/list` → `{data: [{name, mode: "plan"|"default",
     model, reasoning_effort}]}`; en `turn/start`, `collaborationMode: {mode,
     settings: {model, reasoning_effort}}`.
   - `skills/list {cwds}` → `{data: [{cwd, skills: [{name, description…}]}]}`;
     `model/list` → `{data: [{id, displayName, description,
     supportedReasoningEfforts…}]}`; `permissionProfile/list {cwd}` →
     `{data: [{id: ":read-only"…}]}`; `fuzzyFileSearch {query, roots}` →
     `{files: [{root, path, file_name, score}]}`.
   - Aprobación de ficheros: `item/fileChange/requestApproval {threadId,
     turnId, itemId, reason, grantRoot}`; el diff está en el `fileChange`
     del `item/started` previo (`changes[].diff`, `kind.type`), y
     `turn/diff/updated {diff}` trae el del turno. Respuesta `{decision:
     "accept"|"acceptForSession"|"decline"|"cancel"}`.
4. **Un turno por el app-server da lo mismo que `codex exec`**: respuesta
   (último `agentMessage` con `phase: "final_answer"`), esquema (con
   `outputSchema` el texto es el JSON), uso (`thread/tokenUsage/updated
   {tokenUsage: {total, last: {inputTokens, cachedInputTokens,
   outputTokens…}}}`) y actividad (`item/started` con `commandExecution
   {command, commandActions}`, `fileChange`…). `turn/completed {turn:
   {status: "completed"|"failed"|"interrupted", error}}`. `codex
   app-server` por stdio habla JSON por líneas.

### Claude Code 2.1.328

5. **`claude --resume <sessionId> "texto"` en un PTY** contra una sesión
   `--bg`:
   - **necesita el `sessionId` completo** (el id corto de `claude agents`
     abre el selector «No sessions match»);
   - con la sesión **libre**, la transcripción recibe en ~1 s una entrada
     `user` con `promptSource: "queued"` y `origin.kind: "human"`, y empieza
     el turno;
   - con un turno **en curso**, la transcripción recibe `queue-operation
     {operation: "enqueue", content}` y luego un adjunto `queued_command`; el
     mensaje **se absorbe a mitad del turno** (`queue-operation remove`,
     `reason: "absorbed_mid_turn"`): Claude lo lee junto al siguiente
     resultado de herramienta, como cuando el usuario escribe en el TUI con
     el turno en marcha. **No hay cola de turnos: dirige el turno en curso.**
   - El PTY se puede soltar en cuanto aparece la entrada (Ctrl+Z, que
     desconecta y sale con 0, o cerrar el maestro): la sesión sigue en
     segundo plano (mismo PID, `idle`).
6. **Hooks con `--settings`**:
   - `PermissionRequest` con `{"hookSpecificOutput": {"hookEventName":
     "PermissionRequest", "decision": {"behavior": "allow"}}}` evita el
     diálogo (Write y Bash); con `"deny"` y `message`, la herramienta falla
     con ese mensaje («Denied by PermissionRequest hook»). Entrada:
     `{session_id, cwd, permission_mode, hook_event_name, tool_name,
     tool_input, permission_suggestions}`.
   - `PreToolUse` sobre `AskUserQuestion` con `permissionDecision: "allow"` y
     `updatedInput` = la entrada más `answers: {<pregunta>: <etiqueta>}`:
     responde sin diálogo («Your questions have been answered…»).
   - `ExitPlanMode`: **rechazar funciona** (`PreToolUse` con
     `permissionDecision: "deny"` y el motivo, que Claude recibe). **Aprobar
     no**: `PreToolUse allow` pasa a un `PermissionRequest`, y ni `allow` ni
     `allow` con `updatedPermissions: [{type: "setMode"…}]` quitan el diálogo
     del plan, que sigue en el TUI (`waiting` · `permission prompt`).
   - Un hook que acaba sin salida deja el diálogo: `claude agents --json`
     pasa a `status: "waiting"`, `waitingFor: "permission prompt"`.
   - **Tope de espera**: el `timeout` del propio hook en los ajustes (en
     segundos). Al agotarse, sigue el flujo normal (diálogo; en
     `ExitPlanMode`, el `PermissionRequest`).
   - `Elicitation`: **no probado** (no había un servidor MCP de prueba).
7. **Transcripción** (`~/.claude/projects/<carpeta>/<sessionId>.jsonl`):
   - mensajes: `type: "user"` con `message.content` texto (prompt) o lista
     con `tool_result {tool_use_id, content, is_error}`; `type: "assistant"`
     con `message.content` lista de `text`, `thinking` (texto vacío y firma)
     y `tool_use {id, name, input}` (`Write {file_path, content}`, `Bash
     {command, description}`, `AskUserQuestion {questions}`, `ExitPlanMode
     {plan, planFilePath}`);
   - fin de turno: `type: "system", subtype: "turn_duration"`;
   - la cola: `queue-operation` y `attachment.type = "queued_command"`;
   - **mucho más que no es conversación** y no se lee nunca: `attachment`
     con el prompt de sistema, instrucciones, el correo y la organización
     del usuario, `api-request*`, `session-owner`, `file-history-snapshot`…
     El parser solo toma `user`, `assistant`, `system/turn_duration` y la
     cola; las fixtures se escriben a mano.
8. **`/compact` en el PTY de `claude attach` sin Enter**: queda escrito en el
   campo con su menú de comandos abierto, sin lanzarse.

### Lo que contradice o precisa las ADR (a decidir con el usuario)

- **Claude con un turno en curso**: `claude --resume` no encola un turno
  nuevo, dirige el turno en marcha (ADR-0012 solo prohíbe dirigir en Codex).
- **Aprobar un plan de Claude** desde el chat no es posible con hooks
  (ADR-0012 §3 lo daba por hecho); rechazarlo sí.
- Detalle sin decisión: el envío necesita el `sessionId` completo (lo da
  `claude agents --json`).

### Decisiones del usuario (2026-11-19)

- **Claude con un turno en curso**: el chat **no envía** hasta que acabe
  (línea de estado «trabajando · espera a que acabe»; el borrador se
  conserva), por coherencia con «nunca dirigir» de Codex.
- **Plan de Claude (`ExitPlanMode`)**: el chat muestra el plan, permite
  **rechazarlo con un motivo** escrito por el usuario y **aprobarlo en el
  terminal** (`[t]` abre el terminal con el diálogo). El usuario preguntó si
  de verdad no se puede todo en el chat: con hooks no (probado de tres
  formas en 2.1.328) y escribir en el TUI está descartado por ADR-0012.

## Verificación

## Resultado
