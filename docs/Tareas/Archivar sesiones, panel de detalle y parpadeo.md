---
Nombre: Archivar sesiones, panel de detalle y parpadeo
Estado: Hecha
Resumen: 'Archivar y recuperar sesiones de Claude Code y Codex desde la app, panel de detalle también en el chat, ajustable y con el contexto usado, y parpadeo suave de las sesiones que trabajan. Va en la PR de la 0.10.0.'
Decisiones: '[[ADR-0021 Archivar sesiones por la vía de cada CLI]] y [[Panel de detalle, parpadeo y sesiones archivadas]], aceptadas tras la prueba del usuario (2026-12-21). Los límites de uso quedan fuera del panel por decisión del usuario.'
Bloqueada: []
Fecha de creación: 2026-12-16T19:23:00+01:00
Última modificación: 2026-12-21T09:15:34+01:00
---

# Archivar sesiones, panel de detalle y parpadeo

## Objetivo

Peticiones del usuario del 2026-12-16 para la 0.10.0, junto a
[[Desplazamiento, columna ajustable, menús y campo de texto]].

## Criterios de finalización

- Una sesión de Claude Code y otra de Codex se archivan con el menú contextual y se
  recuperan desde el resumen de su proyecto.
- El panel de detalle sale en el chat y en el terminal, cambia de ancho arrastrando
  y muestra el contexto usado.
- El `[>]` de las sesiones que trabajan parpadea con suavidad.
- El usuario lo da por bueno, y la PR queda integrada.

## Verificación

2026-12-16, en la rama `feat/archivar-y-panel`, que sale de `feat/v0.10.0`:

- `cargo test --workspace` y `cargo clippy --workspace --all-targets` sin fallos.
- Con las CLI reales y sesiones de prueba, ya borradas: archivar y recuperar una de
  Claude Code (también con su worktree borrado) y una de Codex, esta con un turno en
  marcha, que se interrumpe. El contexto usado llega de las dos.
- Capturas del kit de demo, miradas una a una: `menu-sesion`, `archivar`,
  `archivada`, `recuperada`, `detalle-ancho`, `detalle-cerrado`, `terminal`,
  `chat-cola` y `chat-estrecho`.
- Corregido de paso: el saludo inicial con Codex fallaba a veces si tardaba más de
  10 ms en responder.
- Falta la prueba del usuario.

Corregido el 2026-12-17, a petición del usuario: si `claude rm` se negaba a archivar,
la sesión desaparecía de la app y no se podía reintentar. Claude Code la deja parada
y `claude agents --json` ya no la incluye (solo con `--all`). Ahora el daemon la
conserva en la lista. Comprobado con Claude Code 2.1.351 y sesiones desechables: con
un commit sin subir y con cambios sin commit, tras reiniciar el daemon, al
reintentarlo y al borrarla desde el terminal.

Fallo conocido, encontrado el 2026-12-16 por la sesión que integró la rama y sin
corregir:

- La app avisa de que se puede borrar el worktree, pero al archivar tres sesiones
  sus worktrees siguieron en disco. Causa sin investigar; en las
  pruebas del 2026-12-17 sí se borró.

- El usuario da por buenas todas las pruebas en la canary (2026-12-21).
- PR #34 integrada con squash en `main` el 2026-12-21 (commit `7353c51`), con `Cambios`, `Verificar`, `Fugas` y Windows en verde. Release v0.10.0 publicada por el workflow «Publicar versión» (ejecución 50756797520, en verde), con la etiqueta en ese commit; verificados la firma minisign del manifiesto con la clave del repo y los SHA-256 de los artefactos.

## Resultado

Archivar y recuperar sesiones, panel de detalle ajustable con el contexto usado y parpadeo suave, publicados en la 0.10.0. El fallo del worktree que sigue en disco al archivar pasa a [[Worktree que sigue en disco al archivar una sesión]].
