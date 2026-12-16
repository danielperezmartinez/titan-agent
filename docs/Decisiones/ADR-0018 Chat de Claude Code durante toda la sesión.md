---
Nombre: Chat de Claude Code durante toda la sesión
Número: 18
Estado: Aceptada
Resumen: 'El chat de una sesión en segundo plano de Claude Code admite mensajes en cualquier momento: libre, a mitad de turno (Claude lo recoge sin parar, como al teclear en su terminal) y sin proceso (`claude --bg --resume` la despierta). También detiene el turno, con un Esc en un `claude attach` propio. Cambia dos puntos de ADR-0012: que con un turno en curso no se enviaba, y que `done` o `blocked` contaban como el fin de la sesión.'
Decisión: Enviar siempre por `claude --resume`, salvo con un diálogo abierto o en sesiones interactivas de otro terminal; despertar con `claude --bg --resume`; detener con Esc por `claude attach`.
Consecuencias: Un mensaje a mitad de turno dirige el turno en curso, como en el terminal. Las sesiones interactivas de otro terminal siguen siendo de solo lectura. Aprobar un plan y responder un diálogo abierto antes que el chat siguen en el terminal.
Reemplaza: []
Reemplazada por: []
Fecha de creación: 2026-12-16T17:00:00+01:00
Última modificación: 2026-12-16T18:36:22+01:00
---

# ADR-0018 · Chat de Claude Code durante toda la sesión

Precisa
[[ADR-0012 Chat de sesión sobre las vías oficiales de cada CLI|ADR-0012]], que
sigue vigente en todo lo demás.

## Contexto

El 2026-12-16 el usuario cuenta que el chat solo le sirve para empezar: después
queda en solo lectura. Lo quiere útil durante toda la sesión, con el terminal
como opción. Había dos causas:

- **Un fallo.** `claude agents --json` da `state: done` o `blocked` después de
  cada turno, aunque la sesión siga viva y libre (`status: idle`). El daemon lo
  leía como «terminada» o «te necesita», y el chat se cerraba.
- **Una decisión** del 2026-11-19: no enviar con un turno en curso. El usuario
  dice que entonces no entendió lo que suponía.

Comprobado con Claude Code 2.1.348 y sesiones de prueba:

| Sesión | Comando | Resultado |
| --- | --- | --- |
| Libre (`done`, `blocked`) | `claude --resume <id> "texto"` en un PTY | Empieza un turno |
| Trabajando | el mismo | Entra en la cola de Claude, que lo recoge en el mismo turno |
| Con un diálogo (`status: waiting`) | el mismo | No entra; sale con error |
| Sin proceso | el mismo | Se abre como interactiva, atada al PTY: no sirve |
| Sin proceso | `claude --bg --resume <id> -- "texto"` | Sigue en segundo plano, con su id y sus opciones |
| Trabajando | Esc en `claude attach <id>` | El turno se detiene y la sesión queda libre |

Además, cuando una sesión entra en un worktree, Claude Code mueve su
transcripción a otra carpeta, y un chat abierto la perdía.

## Decisión

1. Lo que cuenta es `status`, no `state`: solo `waiting` es un diálogo abierto
   (`Session.dialog`).
2. El chat envía con la sesión libre, trabajando o sin proceso. Los mensajes que
   Claude aún no ha recogido se ven «en cola»; no se pueden quitar.
3. `[x] detener` manda **un solo** Esc, y solo si la sesión trabaja: en un
   diálogo, Esc lo respondería.
4. Si un mensaje no llega, vuelve al campo. No se reintenta solo.
5. El daemon busca la transcripción por el id de la sesión cuando ya no está
   donde estaba.

Las salvaguardas de ADR-0012 §4 no cambian: cada envío sale de una acción del
usuario y usa el binario oficial.

## Alternativas consideradas

- **Guardar el mensaje en la app y enviarlo al acabar el turno**: descartada.
  Sería un envío disparado por un evento, que las salvaguardas no permiten.
- **Escribir el mensaje en el TUI de `claude attach`**: descartada en ADR-0012 y
  sigue así. Esc es la única tecla que se manda.

## Consecuencias

- Positivas: se puede trabajar desde el chat toda la sesión.
- Negativas / compromisos:
  - un mensaje a mitad de turno puede cambiar lo que Claude está haciendo;
  - los permisos y preguntas que salen con el chat de esa sesión cerrado se
    siguen respondiendo en el terminal (resuelto en
    [[ADR-0020 Permisos y preguntas de Claude Code que esperan en el chat|ADR-0020]]);
  - depende de más formatos internos (`queue-operation`, `queued_command`).
