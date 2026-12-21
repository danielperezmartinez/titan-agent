---
Nombre: Paridad del chat con cada CLI y su mantenimiento
Estado: En curso
Resumen: 'Que el chat ofrezca las funciones propias de cada CLI (primero, Codex) y que un mantenimiento periódico por CLI, con tareas programadas, detecte sus novedades y cambios para adaptar la app poco a poco.'
Decisiones: 'El usuario decide el 2026-12-16: cada CLI se reconoce «como su terminal» ([[Conversación con el aspecto de cada CLI]], propuesta hasta que la pruebe); en la primera tanda, las preguntas y la actividad completa de Codex; revisión semanal que solo informa. La hace Codex, en una sola tarea y solo si hay versiones nuevas (2026-12-17).'
Bloqueada: []
Fecha de creación: 2026-12-16T18:47:55+01:00
Última modificación: 2026-12-21T09:15:34+01:00
---

# Paridad del chat con cada CLI y su mantenimiento

## Objetivo

1. **Funciones del chat según la CLI.** Terminar las de Codex, y que cada CLI
   muestre las suyas, no las de otra.
2. **Mantenimiento por CLI.** Comprobar cada cierto tiempo qué mejoras y cambios
   trae cada una (Claude Code, Codex y, si se integra, agy), para adaptar la app
   progresivamente.

## Punto de partida

- **Las preguntas de Codex no funcionan en el chat** (probado por el usuario el
  2026-12-16). Pista sin comprobar: en esa prueba, Codex preguntó con la
  herramienta `request_user_input_async`.
- Renombrar una sesión de Codex sí funciona (probado por el usuario).
- **Informe de Codex sobre sus funciones.** El usuario se lo pidió a una sesión de
  Codex llamada «Informe de codex», con id
  `01a27fd3-b23e-7b41-bf67-a8ac517d1989`. **Hay que mirarlo al empezar.** Claude
  puede leerlo: está en `~/.codex/sessions/2026/12/16/`, en el fichero que acaba
  en ese id. El detalle que guardó Codex está en
  [[Chat de sesión con Codex y Claude Code]], apartado «Investigación de paridad
  con Codex»; son posibilidades, no un acuerdo.

## Acordado con el usuario (2026-12-16)

- **Aspecto**: como el terminal de cada CLI
  ([[Conversación con el aspecto de cada CLI]]).
- **Primera tanda de Codex**: preguntas y actividad completa. La salida en directo
  y el cambio de esfuerzo no entran. El contexto usado lo lleva otra sesión, en el
  panel derecho.
- **Revisión**: semanal y solo informa. Las implementaciones las hace casi siempre
  Claude.

## Causa de las preguntas sin responder

`request_user_input_async` no manda una petición (`item/tool/requestUserInput`):
llega como un `agentMessage` con `delivery: "async"` y `questions`, y el adaptador
descartaba ese campo. Codex no espera: sigue trabajando y toma como respuesta el
siguiente mensaje del usuario. Por eso:

- la respuesta sale por la cola oficial, como cualquier mensaje. Con un turno en
  curso llega al acabarlo, porque
  [[ADR-0012 Chat de sesión sobre las vías oficiales de cada CLI|ADR-0012]] no
  dirige turnos;
- la pregunta deja de esperar cuando el usuario escribe cualquier cosa;
- no pone la sesión en «te necesita», porque no detiene nada.

## Revisión semanal

En marcha desde el 2026-12-17. El usuario decide que la haga Codex, para guardar la
cuota de Claude para las implementaciones. Vive en el equipo del usuario, fuera del repo:

- **Cuándo**: `titan-agent-revision.timer` (systemd de usuario), los lunes a las 10:00
  o al volver a iniciar sesión si el equipo estaba apagado.
- **Qué hace** `~/.local/share/titan-agent-revisiones/revisar.sh`: compara la última
  versión publicada de cada CLI con la última revisada. Actualiza Codex con pnpm si
  hace falta. Sin versiones nuevas termina sin llamar a ningún modelo; si las hay,
  `codex exec` revisa solo las CLI que cambian, sobre una copia de `origin/main`.
- **Límites**: Codex solo puede escribir en la carpeta de las revisiones.
- **Informes**: `~/.local/state/titan-agent-revisiones/informes/AAAA-MM-DD.md`. Los lee
  el usuario y decide qué se implementa.
- **Prompt**: `prompt.md`, junto al script. El texto que revisó el usuario está en
  [[DANI, REVÍSALO - Prompt de la revisión semanal de las CLI]].

Probado el 2026-12-17 con Luna y un encargo mínimo: actualiza Codex, deja el informe,
no puede escribir fuera y una segunda pasada termina sin revisar. Falta el primer
informe real.

## Preguntas de Claude Code en el chat (2026-12-18)

Tres fallos que vio el usuario probando la canary, arreglados en `feat/v0.10.0`:

- **Varias preguntas salían todas seguidas.** Ahora van en pestañas, como en el
  terminal de Claude Code: una pregunta a la vez, `[x]` en las respondidas, y una
  última pestaña «enviar» con cada respuesta (o «sin responder») y el botón.
  Elegir una opción pasa a la siguiente pregunta.
- **El texto largo se cortaba**, en el título, en las descripciones y en el campo
  de «otra». Ahora salta de línea, y el campo crece hasta 8 líneas.
- **Selección múltiple (`multiSelect`).** No se tenía en cuenta: se elegía una
  sola opción. Ahora se marcan varias (`[x]`) y la respuesta son sus etiquetas
  unidas por `, `, más el texto de «otra» si lo hay. En el protocolo, el campo
  `multi` solo aparece si es cierto, así que no cambia el formato de antes.
- **Una sesión «te necesita» con mensajes en cola y sin pregunta en el chat.** No
  era que la cola tapara la pregunta. La sesión («portapapeles: arrastrar») la
  había lanzado otra sesión con `claude --bg`, así que no llevaba los hooks de
  titan-agent y su pregunta no llegó al daemon (Claude Code tampoco la escribe en
  la transcripción hasta que se responde). Los mensajes de otras sesiones esperan
  en la cola de Claude Code hasta que se responde el diálogo. Ahora el chat lo
  explica en un bloque «te espera en el terminal», con el botón
  «[t] responder en el terminal» y, si hay cola, el aviso de que llegará al
  responder.

El usuario decide el mismo día (2026-12-18, ver
[[Decisiones/ADR-0024 Sesiones que lanza otra sesión de Claude Code|ADR-0024]]):

- **Hook para todas las sesiones, opcional.** «Recibir en el chat las preguntas de
  todas las sesiones», en la configuración, pone o quita el hook de titan-agent en
  `~/.claude/settings.json` sin tocar lo demás.
- **Árbol de sesiones lanzadas por otra**, como en Claude Code desktop y con el
  aspecto de los equipos. La sesión madre se lee solo de
  `~/.claude/daemon/roster.json`. Con los datos reales de ese día salen bien las
  cuatro sesiones «portapapeles» colgando de «Soporte de imágenes en el
  portapapeles».

## Criterios de finalización

- Las preguntas de Codex se responden en el chat.
- Las funciones de Codex acordadas están en la app.
- Hay una revisión periódica en marcha por CLI, y la primera ha dejado su
  resultado en la bóveda.

## Verificación

- `cargo fmt --check`, clippy y todos los tests en verde en la rama
  `feat/aspecto-cli` (2026-12-16). Tests nuevos del adaptador, del plegado y del
  daemon.
- Con Codex real (Luna, esfuerzo bajo; hilo borrado): hace una pregunta sin espera,
  se responde por el daemon, la respuesta entra en la cola y Codex la recibe. La
  lectura de un fichero y la duración del turno llegan bien.
- Ventana con datos inventados: escenas `codex`, `codex-desplegado` y
  `codex-respuesta` de `scripts/demo/demo.sh`. Claude Code queda igual
  (`chat-claude`).
- Sin ver con Codex real: herramientas MCP, subagentes, búsquedas web e imágenes
  (tests escritos con el esquema de la 0.178.0).
- Pendiente: la prueba del usuario, la PR y el CI.

- Preguntas de Claude Code (2026-12-18): `cargo fmt --check`, clippy y todos los
  tests en verde; tests nuevos del modelo (`Pick`, pestañas) y de `multiSelect`.
  Ventana con datos inventados: escenas `chat-preguntas`, `chat-preguntas-varias`,
  `chat-preguntas-revisar`, `chat-espera` y `chat-otra` (con texto largo). Sin
  probar con Claude Code real: que acepte la respuesta de varias opciones unida
  por `, `.
- ADR-0024 (2026-12-18): fmt, clippy y todos los tests en verde; tests nuevos de
  la lectura del registro, del hook global (poner, quitar, sin tocar lo demás y
  conservando el orden) y de una pregunta que llega por dos hooks. Ventana con
  datos inventados: escenas `inicio` (una sesión de Claude Code colgando de otra),
  `ajustes` y `ajustes-hook`. Sin probar con Claude Code real: el hook global y una
  sesión nieta.

- El usuario prueba con Claude Code real la respuesta de varias opciones, el hook para todas las sesiones y una sesión lanzada por otra (2026-12-21).
- PR #34 integrada con squash en `main` el 2026-12-21 (commit `7353c51`), con `Cambios`, `Verificar`, `Fugas` y Windows en verde. Release v0.10.0 publicada por el workflow «Publicar versión» (ejecución 50756797520, en verde), con la etiqueta en ese commit; verificados la firma minisign del manifiesto con la clave del repo y los SHA-256 de los artefactos.
- Falta el primer informe real de la revisión semanal.

## Resultado

Primera tanda publicada en la 0.10.0. Sigue abierta hasta el primer informe real de la revisión semanal.
De paso se corrige un fallo anterior: con el equipo cargado, abrir un chat de Codex
podía fallar con «Interrupted handshake», porque la negociación solo esperaba
10 ms.
