---
Nombre: Paridad del chat con cada CLI y su mantenimiento
Estado: Pendiente
Resumen: 'Que el chat ofrezca las funciones propias de cada CLI (primero, Codex) y que un mantenimiento periódico por CLI, con tareas programadas, detecte sus novedades y cambios para adaptar la app poco a poco.'
Decisiones: 'Petición del usuario del 2026-12-16, para la siguiente sesión. El diseño del mantenimiento está por acordar.'
Bloqueada: []
Fecha de creación: 2026-12-16T18:47:55+01:00
Última modificación: 2026-12-16T18:47:55+01:00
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

## Por decidir con el usuario

- Qué funciones de Codex van primero. El informe propone actividad completa,
  salida de comandos en directo y barra de contexto.
- Cada cuánto se revisa cada CLI, dónde corre la tarea programada y con qué modelo.
- Qué entrega cada revisión: por ejemplo, una nota por CLI con la última versión
  revisada, lo que cambia, lo que puede romper la app y lo que conviene añadir.
- Qué se comprueba solo. Candidatos: el registro de cambios, el esquema del
  app-server de Codex, y lo que la app usa de Claude Code sin contrato (la
  transcripción, `claude agents --json`, los hooks y `/rename` por `attach`).

## Criterios de finalización

- Las preguntas de Codex se responden en el chat.
- Las funciones de Codex acordadas están en la app.
- Hay una revisión periódica en marcha por CLI, y la primera ha dejado su
  resultado en la bóveda.

## Verificación

Pendiente.

## Resultado

Pendiente.
