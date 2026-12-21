---
Nombre: Chat útil durante toda la sesión
Estado: Hecha
Resumen: Que se pueda trabajar desde el chat toda la sesión, que la conversación se lea como en el terminal de Claude Code y que su texto se pueda seleccionar y copiar.
Decisiones: '[[ADR-0018 Chat de Claude Code durante toda la sesión]] y [[Conversación con el aspecto de Claude Code]], aceptadas tras la prueba del usuario en la canary.'
Bloqueada: []
Fecha de creación: 2026-12-16T17:00:00+01:00
Última modificación: 2026-12-21T09:15:34+01:00
---

# Chat útil durante toda la sesión

## Objetivo

Petición del usuario del 2026-12-16. Sigue a
[[Chat de sesión con Codex y Claude Code]]. Se prueba en la canary junto con el
orden manual de proyectos, que hace otra sesión en paralelo.

## Criterios de finalización

- Se puede escribir a una sesión de Claude Code después de cada turno, a mitad de
  uno y cuando está en pausa, y detener un turno.
- La conversación conserva los saltos de línea y se lee como en el terminal.
- El texto se selecciona y se copia.
- El usuario lo da por bueno en la canary, y la PR queda integrada.

## Verificación

- 2026-12-16, en local (rama `feat/chat-continuo`): clippy con `-D warnings` y
  `cargo test --workspace` en verde; capturas del kit de demo.
- Con Claude Code 2.1.348 real y una sesión desechable: mensajes con la sesión
  libre, a mitad de turno y en pausa, y un turno detenido.
- El usuario lo prueba en la canary y lo da por bueno (2026-12-16).
- Falta: la PR y su CI.

- PR #34 integrada con squash en `main` el 2026-12-21 (commit `7353c51`), con `Cambios`, `Verificar`, `Fugas` y Windows en verde. Release v0.10.0 publicada por el workflow «Publicar versión» (ejecución 50756797520, en verde), con la etiqueta en ese commit; verificados la firma minisign del manifiesto con la clave del repo y los SHA-256 de los artefactos.

## Resultado

Chat utilizable durante toda la sesión, con el aspecto del terminal y texto seleccionable, publicado en la 0.10.0.
