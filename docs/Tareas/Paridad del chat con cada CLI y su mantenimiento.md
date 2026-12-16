---
Nombre: Paridad del chat con cada CLI y su mantenimiento
Estado: En curso
Resumen: 'Que el chat ofrezca las funciones propias de cada CLI (primero, Codex) y que un mantenimiento periódico por CLI, con tareas programadas, detecte sus novedades y cambios para adaptar la app poco a poco.'
Decisiones: 'El usuario decide el 2026-12-16: cada CLI se reconoce «como su terminal» ([[Conversación con el aspecto de cada CLI]], propuesta hasta que la pruebe); en la primera tanda, las preguntas y la actividad completa de Codex; revisión semanal que solo informa. Sin decidir: dónde se programa y si es una tarea o una por CLI.'
Bloqueada: []
Fecha de creación: 2026-12-16T18:47:55+01:00
Última modificación: 2026-12-16T22:50:00+01:00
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

## Por decidir con el usuario

- En qué CLI se programa la revisión, y si es una tarea o una por CLI.
- Dónde corre y dónde deja su informe.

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

## Prompt de la revisión semanal

Pendiente de que lo revise el usuario, en [[DANI, REVÍSALO - Prompt de la revisión semanal de las CLI]].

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

## Resultado

Primera tanda hecha, integrada en la rama `feat/v0.10.0`.
De paso se corrige un fallo anterior: con el equipo cargado, abrir un chat de Codex
podía fallar con «Interrupted handshake», porque la negociación solo esperaba
10 ms.
