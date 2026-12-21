---
Nombre: Worktree que sigue en disco al archivar una sesión
Estado: Pendiente
Resumen: 'Al archivar una sesión de Claude Code, la app avisa de que se puede borrar su worktree, pero en tres casos del 2026-12-16 siguió en disco. Causa sin investigar; en las pruebas del 2026-12-17 sí se borró.'
Decisiones: 'Sale de [[Archivar sesiones, panel de detalle y parpadeo]]; no frenó la 0.10.0.'
Bloqueada: []
Fecha de creación: 2026-12-21T09:15:34+01:00
Última modificación: 2026-12-21T09:15:34+01:00
---

# Worktree que sigue en disco al archivar una sesión

## Objetivo

Que archivar una sesión desde la app deje el disco como lo deja `claude rm`, o que el
aviso diga la verdad cuando el worktree se queda. Ver
[[Decisiones/ADR-0021 Archivar sesiones por la vía de cada CLI|ADR-0021]].

Lo vio la sesión que integró la rama de archivar el 2026-12-16: tres sesiones
archivadas conservaron su worktree. En las pruebas con sesiones desechables del
2026-12-17 sí se borró.

## Criterios de finalización

- Se reproduce o se descarta con Claude Code real y sesiones desechables.
- Si se reproduce, está corregido o el aviso lo explica, con su test.

## Verificación

## Resultado
