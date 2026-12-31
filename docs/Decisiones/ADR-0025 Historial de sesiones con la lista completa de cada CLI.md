---
Nombre: Historial de sesiones con la lista completa de cada CLI
Número: 25
Estado: Propuesta
Resumen: 'Cada proyecto muestra también sus sesiones anteriores. Las de Claude Code salen de `claude agents --json --all`, que se pide en cada sondeo en lugar de la lista corta. Los hilos de Codex salen de `thread/list`, página a página, cuando la ventana los pide. Una anterior se abre para leerla y se reanuda por la vía oficial. Reemplaza a ADR-0021: mantiene lo que decía sobre archivar, y las sesiones que `claude rm` se niega a quitar pasan a ser anteriores.'
Decisión: El daemon pide `claude agents --json --all` en cada sondeo y separa las activas de las anteriores (`done` o `stopped` sin proceso). Da las anteriores de las dos CLI con `session_history`, y reanuda las de Claude Code con `claude --bg --resume`.
Consecuencias: Las sesiones detenidas ya no desaparecen de la app. El historial depende de lo que guarda cada CLI. Las sesiones interactivas de un terminal no entran, porque `--all` no las da. Leer los hilos de Codex cuesta una página de `thread/list` cada 100 hilos, como mucho cada 30 s.
Reemplaza: ["[[ADR-0021 Archivar sesiones por la vía de cada CLI]]"]
Reemplazada por: []
Fecha de creación: 2026-12-19T12:00:00+01:00
Última modificación: 2026-12-19T12:00:00+01:00
---

# ADR-0025 · Historial de sesiones con la lista completa de cada CLI

Sigue el criterio de [[ADR-0012 Chat de sesión sobre las vías oficiales de cada CLI|ADR-0012]]
y de [[ADR-0019 Renombrar sesiones por la vía de cada CLI|ADR-0019]]: los datos y
los cambios salen de la CLI, no de la app por su cuenta. Tarea:
[[Historial de sesiones por proyecto]].

## Contexto

El 2026-12-19 el usuario creyó haber perdido sesiones al actualizar la canary. No
se había borrado nada: el daemon solo pedía `claude agents --json`, que devuelve
las sesiones activas. Las sesiones detenidas, desde la app o desde un terminal, o
retiradas por Claude Code tras horas paradas desaparecían de la ventana aunque su
conversación siguiera guardada. El usuario pide el historial completo de cada
proyecto, con un buscador, y primero las activas.

Comprobado con Claude Code 2.1.353 y Codex 0.178:

- `claude agents --json --all` añade las sesiones `done` y `stopped`, sin `pid`.
  Con 51 sesiones tarda 71 ms y ocupa 14 KB, frente a 72 ms y 3 KB de la lista
  corta. Contar como anteriores las `done` o `stopped` sin proceso reparte las
  sesiones igual que la lista corta: las `blocked` sin proceso siguen activas.
- `--all` solo da sesiones de segundo plano. Las interactivas de un terminal
  terminado solo están en `~/.claude/projects`, que la app no recorre
  ([[ADR-0001 Torre de control y no orquestador|ADR-0001]] y
  [[ADR-0024 Sesiones que lanza otra sesión de Claude Code|ADR-0024]]).
- `thread/list` de Codex pagina con `cursor`, filtra por `cwd` exacto y por
  título, y da de cada hilo `preview` (su primer mensaje) y `updatedAt`.

## Decisión

### Archivar (lo que decidía ADR-0021)

1. «archivar» está en el menú contextual de las sesiones que la CLI deja manejar
   (las mismas que se renombran) y en el de las anteriores. No en las
   interactivas de otro terminal.
2. Se archiva con `claude rm` o `thread/archive`, al momento. Solo se confirma
   antes si la sesión está trabajando, porque se detiene, o si está en un
   worktree de Claude Code, que se puede borrar. El daemon rechaza archivar una
   que trabaja si la ventana no confirma que se detiene.
3. La lista de archivadas es `archived.json`, en la carpeta de ajustes: id,
   nombre, carpeta y fecha. Solo tiene lo archivado desde titan-agent. Si una
   archivada vuelve a salir en su CLI, deja de estar archivada.
4. Se recupera con `claude --bg --resume` o `thread/unarchive`, sin gastar un
   turno. Eliminar una conversación no entra en esta decisión.

### Historial

5. El daemon pide `claude agents --json --all` en cada sondeo, en lugar de la
   lista corta. Son anteriores las sesiones `done` o `stopped` sin proceso. De
   cada una lee una vez el principio de su transcripción (16 KB) para sacar el
   encargo, y toma como última actividad la fecha de modificación de esa
   transcripción. Solo vuelve a leerla cuando cambia.
6. Los hilos de Codex anteriores son los que da `thread/list` (sin archivar,
   página a página de 100, hasta 2000) que no están cargados ni son recientes.
   Se piden solo cuando una ventana pide el historial y la lista tiene más de
   30 s.
7. La petición `session_history` da las anteriores de todos los proyectos, sin
   las activas ni las archivadas, que ya van en el snapshot. La ventana la pide
   al arrancar, cada 30 s y cuando cambian las activas, porque la que deja de
   estar activa pasa al historial.
8. Una sesión que `claude rm` detiene y no quita, por tener trabajo en su
   worktree, aparece en el historial como detenida y se puede archivar desde ahí.
   Ya no hay una lista aparte (`kept`): un `archived.json` que la tenga se sigue
   leyendo y la pierde al guardarse.
9. Una anterior se abre como cualquier sesión, con su conversación. Un mensaje la
   despierta por la vía de [[ADR-0018 Chat de Claude Code durante toda la sesión|ADR-0018]]
   (`claude --bg --resume <id> -- <texto>`) o, en Codex, con `thread/resume`.
   `session_resume` la despierta sin turno (`claude --bg --resume <id>`) en su
   carpeta, o en la del proyecto si su worktree ya no existe. Los hilos de Codex
   no se detienen, así que no tienen «reanudar»: se escribe en su chat.
10. Fuera del historial: las sesiones interactivas de un terminal. Incluirlas
    exige otra decisión que permita leer la carpeta de proyectos de Claude Code.

## Alternativas consideradas

- **Pedir `--all` aparte, cada 30 s**: descartada, porque cuesta lo mismo que la
  lista corta y así hay una sola llamada.
- **Mandar el historial en el snapshot**: descartada. El snapshot va a cada
  ventana en cada cambio y el historial crece. Se pide aparte.
- **Recorrer `~/.claude/projects` para tener también las interactivas**:
  descartada por ADR-0001; el usuario prefirió dejarlas fuera.
- **Mantener la lista `kept` de ADR-0021**: sobra, porque `--all` ya da esas
  sesiones como detenidas.

## Consecuencias

- Positivas: ninguna sesión de segundo plano desaparece de la app al detenerse;
  la misma lista que `claude agents --all` y que Codex; el archivo de archivadas
  se simplifica.
- Negativas / compromisos:
  - si Claude Code deja de dar las sesiones terminadas en `--all`, el historial
    de Claude Code se queda en las archivadas;
  - cada sondeo procesa todas las sesiones de Claude Code: con 500, unos 140 KB
    cada 2 s. Si llegara a pesar, `--all` se pediría con menos frecuencia;
  - en el historial entran también los hilos de los roles del equipo en Codex,
    con su encargo de rol como primer mensaje;
  - la fecha de Claude Code es la de su transcripción: cualquier escritura de
    Claude Code en ella la cambia.
