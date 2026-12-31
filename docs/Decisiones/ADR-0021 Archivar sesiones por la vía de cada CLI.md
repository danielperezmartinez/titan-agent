---
Nombre: Archivar sesiones por la vía de cada CLI
Número: 21
Estado: Reemplazada
Resumen: 'Archivar una sesión la quita de las listas pidiéndoselo a su CLI: `claude rm` en Claude Code y `thread/archive` en Codex. La conversación se conserva y se recupera desde el resumen del proyecto. El daemon guarda la lista de archivadas, porque Claude Code no la tiene.'
Decisión: Archivar con `claude rm` o `thread/archive`, recuperar con `claude --bg --resume` o `thread/unarchive`, y guardar la lista en `archived.json`.
Consecuencias: Lo archivado también sale de `claude agents` y de Codex. En Claude Code puede borrar el worktree que creó para la sesión, y por eso se avisa antes.
Reemplaza: []
Reemplazada por: ["[[ADR-0025 Historial de sesiones con la lista completa de cada CLI]]"]
Fecha de creación: 2026-12-16T19:23:00+01:00
Última modificación: 2026-12-19T12:00:00+01:00
---

# ADR-0021 · Archivar sesiones por la vía de cada CLI

Sigue el criterio de [[ADR-0019 Renombrar sesiones por la vía de cada CLI|ADR-0019]]:
el cambio lo hace la CLI, no la app por su cuenta.

## Contexto

El 2026-12-16 el usuario pide archivar sesiones desde el menú contextual, como en
Claude Code Desktop, con Claude Code y con Codex. Comprobado con Claude Code
2.1.348, Codex 0.178 y sesiones de prueba:

| CLI | Archivar | Recuperar | Eliminar del todo |
| --- | --- | --- | --- |
| Claude Code | No existe con ese nombre. `claude rm <id>` detiene la sesión y la quita de la lista; la conversación se conserva | `claude --bg --resume <id de sesión>`, con el mismo id y nombre, también si su worktree ya no está | No hay orden por sesión |
| Codex | `codex archive` / `thread/archive`, también con el hilo cargado | `codex unarchive` / `thread/unarchive`; vuelve a salir como reciente | `codex delete` / `thread/delete` |

- `claude rm` borra también el worktree que Claude Code creó para la sesión, con lo
  que git ignora. Si hay cambios sin commit o commits sin subir, no borra nada ni
  quita la sesión, **pero ya la ha detenido**. Desde entonces `claude agents --json`
  no la incluye, solo con `--all`, y `claude rm` se puede repetir.
- El estado «archivada» de Claude Code Desktop es de esa aplicación; la CLI no lo
  ve.

## Decisión

1. «archivar» está en el menú contextual de las sesiones que la CLI deja manejar
   (las mismas que se renombran). No en las interactivas de otro terminal.
2. Se archiva al momento. Solo se confirma antes si la sesión está trabajando, que
   se detiene, o si está en un worktree de Claude Code, que se puede borrar.
3. El daemon rechaza archivar una que trabaja si la ventana no confirma que se
   detiene.
4. La lista de archivadas es `archived.json`, en la carpeta de ajustes: id, nombre,
   carpeta y fecha. Solo tiene lo archivado desde titan-agent.
5. Si una archivada vuelve a salir en su CLI (por ejemplo, por `claude --resume`),
   deja de estar archivada.
6. Las archivadas se ven en el resumen de su proyecto, con «recuperar». Recuperar
   no gasta un turno.
7. Si `claude rm` se niega, la sesión sigue en la lista como terminada y se puede
   archivar otra vez. El daemon la guarda en `archived.json` (`kept`) hasta que se
   archiva, Claude Code vuelve a listarla o deja de estar en `--all`, que se mira
   cada 30 s solo mientras haya alguna.
8. Eliminar una conversación no entra en esta decisión.

## Alternativas consideradas

- **Ocultarla solo en titan-agent**: descartada. Seguiría en marcha y en
  `claude agents`.
- **`claude stop` y ocultarla**: conserva siempre el worktree, pero la sesión sigue
  en la lista de la CLI.

## Consecuencias

- Positivas: la misma lista en la app y en el terminal; nada de la conversación se
  pierde.
- Negativas / compromisos:
  - los ficheros ignorados por git de un worktree de Claude Code se pierden;
  - al recuperarla, Claude Code da la sesión por `blocked` hasta el siguiente
    mensaje, y sale como «te necesita»;
  - si su worktree ya no está, la sesión vuelve en la carpeta del proyecto, y su
    transcripción se sigue leyendo de la carpeta antigua;
  - el motivo de un rechazo se deduce del texto de `claude rm`.
