---
Nombre: Sesiones que lanza otra sesión de Claude Code
Número: 24
Estado: Aceptada
Resumen: 'Las sesiones que lanza otra sesión de Claude Code (con `claude --bg`) cuelgan de ella en el árbol, como los equipos. El dato sale del registro interno del daemon de Claude Code, del que solo se lee el id de cada sesión y el de su sesión madre. Y sus permisos, preguntas y planes pueden llegar al chat con un ajuste opcional que pone el hook de titan-agent en los ajustes de usuario de Claude Code.'
Decisión: El daemon lee de `~/.claude/daemon/roster.json` solo la sesión madre de cada sesión, y la configuración ofrece poner o quitar el hook de titan-agent en `~/.claude/settings.json`.
Consecuencias: El árbol depende de un fichero interno que puede cambiar (si cambia, las sesiones dejan de anidarse y nada falla). La app edita los ajustes de Claude Code, pero solo cuando el usuario lo activa y solo su propia entrada. Solo una instalación (estable o canary) tiene el hook a la vez.
Reemplaza: []
Reemplazada por: []
Fecha de creación: 2026-12-18T15:40:00+01:00
Última modificación: 2026-12-18T15:40:00+01:00
---

# ADR-0024 · Sesiones que lanza otra sesión de Claude Code

Cambia un punto de
[[ADR-0012 Chat de sesión sobre las vías oficiales de cada CLI|ADR-0012]] §3: que
la app no editaba nunca los ajustes de Claude Code.

## Contexto

El 2026-12-18 el usuario ve en la canary una sesión que «te necesita», con mensajes
de otras sesiones en cola y sin pregunta en el chat. La sesión
(«portapapeles: arrastrar») la había lanzado otra con `claude --bg`, y:

- **No llevaba el hook de titan-agent.** Las sesiones que lanza la app lo llevan en
  su `--settings`, pero Claude Code no lo pasa a las sesiones que lanzan ellas. Su
  pregunta no llegó al daemon, y Claude Code tampoco la escribe en la transcripción
  hasta que se responde. Los mensajes de otras sesiones esperan en la cola de Claude
  Code hasta que se responde el diálogo.
- **Salía suelta en el árbol.** El usuario quiere que las sesiones lanzadas por otra
  cuelguen de ella, como en Claude Code desktop y como ya se pintan los equipos.

Comprobado con Claude Code 2.1.352:

| Dónde | Qué dice de la sesión madre |
| --- | --- |
| `claude agents --json` | Nada |
| Transcripción de la hija | Nada |
| Entorno del proceso | Nada: el proceso es un «spare» que el daemon de Claude Code arrancó antes, y la variable no queda en el entorno de las órdenes de la sesión |
| `~/.claude/daemon/roster.json` | `workers.<id>.dispatch.env.CLAUDE_CODE_LAUNCHED_BY_SESSION_IDS`: el id de la sesión madre, o `,` si no la tiene. Solo las sesiones en marcha. El fichero guarda también las claves de los sockets de cada sesión |

## Decisión

1. **Árbol.** El daemon lee `roster.json` en cada lectura de las sesiones de Claude
   Code y toma **solo** el id de cada sesión y el de su sesión madre: la lectura usa
   tipos que no conocen ningún otro campo, así que las claves de los sockets se
   saltan sin guardarse ni pasar a nadie. Recuerda las madres ya vistas, porque el
   registro solo lista las sesiones en marcha. Con varios ids en la variable toma el
   último (solo se ha visto uno). La sesión hija cuelga de su madre si son del mismo
   proyecto (la regla del árbol de siempre), con el rol «lanzada por otra sesión».
2. **Hook para todas las sesiones**, opcional. En la configuración, «recibir en el
   chat las preguntas de todas las sesiones» pide al daemon (orden `claude_hook`)
   que ponga o quite el hook de titan-agent en `~/.claude/settings.json`:
   - solo toca sus entradas (las órdenes `titan-agentd … hook --socket …`), y deja
     el resto del fichero igual, también el orden de las claves. Escribe en un
     fichero aparte y lo pone en su sitio, así que nunca queda a medias; si el
     fichero es un enlace, cambia el fichero al que apunta;
   - la orden del hook nombra el enlace `current` de la instalación, para que sirva
     después de actualizar;
   - solo una instalación lo tiene a la vez: activarlo en la estable quita el de la
     canary y al revés, y la configuración avisa si lo tiene la otra;
   - una sesión lanzada desde la app lleva su hook y el global: es el mismo diálogo
     por dos hooks, y el daemon lo junta en una sola petición que responde a los
     dos;
   - sin la app abierta, el hook termina al momento sin decidir (como hasta ahora) y
     Claude Code pregunta en su terminal.
3. Si una sesión espera algo que no llegó al chat, el chat lo dice («te espera en
   el terminal») con el botón del terminal y el aviso de que la cola espera a esa
   respuesta.

## Alternativas consideradas

- **Pedir en CLAUDE.md que las sesiones se lancen con el hook**
  (`--settings "$(titan-agentd --print-hook-settings)"`) — descartada por el
  usuario: depende de que cada agente lo cumpla, y de una ruta fija.
- **Esperar a que Claude Code dé la sesión madre por una vía oficial** — descartada
  por el usuario: el árbol se queda sin ese dato mientras tanto. La revisión semanal
  de las CLI puede avisar si aparece, y entonces se cambia a ella.
- **Leer la sesión madre del entorno del proceso** — no se puede (ver la tabla), y
  ese entorno guarda el token de mensajería de la sesión.
- **Leer la pregunta de la pantalla del terminal** — frágil, y responderla sería
  teclear en él.

## Consecuencias

- Positivas: las sesiones lanzadas por otra se ven en su sitio, y con el ajuste sus
  preguntas se responden desde el chat; también las de otros terminales.
- Negativas / compromisos: el árbol depende de un fichero interno sin documentar.
  Por primera vez la app edita los ajustes de una CLI, aunque solo a petición del
  usuario y solo su entrada. No se ha visto aún una sesión nieta ni el formato con
  varios ids.
