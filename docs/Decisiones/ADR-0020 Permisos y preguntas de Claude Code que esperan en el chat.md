---
Nombre: Permisos y preguntas de Claude Code que esperan en el chat
Número: 20
Estado: Propuesta
Resumen: 'Los permisos, preguntas y planes de Claude Code esperan en el chat de su sesión aunque se esté mirando otra o la ventana esté cerrada. Llegan todos por el hook `PermissionRequest`, que corre a la vez que el diálogo del terminal: vale la primera respuesta, dé donde dé.'
Decisión: El daemon guarda las peticiones de los hooks por sesión hasta que alguien responde, y solo se usa `PermissionRequest`.
Consecuencias: Se puede responder en el chat o en el terminal. Una petición respondida en el terminal tarda unos segundos en irse del chat. Aprobar un plan sigue en el terminal.
Reemplaza: []
Reemplazada por: []
Fecha de creación: 2026-12-16T18:36:22+01:00
Última modificación: 2026-12-16T18:36:22+01:00
---

# ADR-0020 · Permisos y preguntas de Claude Code que esperan en el chat

Cambia un punto de
[[ADR-0012 Chat de sesión sobre las vías oficiales de cada CLI|ADR-0012]] §3: que
el hook terminaba sin decidir si el chat de esa sesión no estaba abierto.

## Contexto

Solo se podía responder en el chat si era el que estaba en pantalla cuando llegaba
la petición. El 2026-12-16 el usuario pide que espere siempre. Comprobado con
Claude Code 2.1.348, sesiones en segundo plano y Haiku:

| Caso | Resultado |
| --- | --- |
| `PermissionRequest` sin responder | El diálogo sale en el terminal a la vez, y la lista dice `waiting` |
| Se responde en el terminal | Claude sigue, pero **no** termina el hook |
| `AskUserQuestion` por `PermissionRequest`, con `updatedInput.answers` | Claude recibe la respuesta |
| `ExitPlanMode` por `PermissionRequest`, denegado con un motivo | Claude recibe el motivo |
| `ExitPlanMode` por `PermissionRequest`, permitido | No basta: el diálogo sigue abierto |

## Decisión

1. El daemon guarda cada petición con su sesión, con el chat abierto o cerrado y
   aunque no haya ventana.
2. Todo va por `PermissionRequest`. `PreToolUse` corre antes del diálogo y lo
   taparía mientras espera. Las sesiones lanzadas antes lo llevan puesto: termina
   al momento, y la petición llega igual por `PermissionRequest`.
3. Una petición con más de 5 segundos se retira, sin decidir, cuando la lista de
   sesiones dice que su diálogo ya no está.
4. Si el daemon se reinicia, el hook vuelve a preguntar durante un minuto.
5. El hook espera hasta 24 horas (antes, 10 minutos).
6. Nada decide solo: sin respuesta, queda el diálogo del terminal.

## Alternativas consideradas

- **Abrir el chat de todas las sesiones en el daemon**: descartada. Leería todas
  las transcripciones para guardar unas pocas peticiones.

## Consecuencias

- Positivas: se responde sin ir al terminal, aunque la petición llegara mirando
  otra sesión.
- Negativas / compromisos:
  - si en el terminal se responde a un diálogo y sale otro enseguida, la petición
    vieja sigue en el chat hasta que se responda el último; contestarla no hace
    nada;
  - aprobar un plan sigue en el terminal.
