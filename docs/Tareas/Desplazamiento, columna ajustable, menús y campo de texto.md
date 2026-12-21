---
Nombre: Desplazamiento, columna ajustable, menús y campo de texto
Estado: Hecha
Resumen: 'Segunda tanda de ajustes sobre la canary: barras de desplazamiento, columna de proyectos ajustable con una pieza reutilizable, menú contextual en sesiones y proyectos con renombrar, y las funciones básicas de edición en el campo de texto. Reúne en una rama los trabajos que irán en la misma PR.'
Decisiones: '[[ADR-0019 Renombrar sesiones por la vía de cada CLI]] y [[Barras, divisor, menú contextual y markdown en el campo]], aceptadas tras la prueba del usuario, igual que [[ADR-0020 Permisos y preguntas de Claude Code que esperan en el chat]]. El usuario pide reunirlo todo sin subirlo todavía (2026-12-16).'
Bloqueada: []
Fecha de creación: 2026-12-16T18:16:25+01:00
Última modificación: 2026-12-21T09:15:34+01:00
---

# Desplazamiento, columna ajustable, menús y campo de texto

## Objetivo

Peticiones del usuario del 2026-12-16 sobre la canary. Va en la misma PR que
[[Orden manual de proyectos y menos texto en la ventana]],
[[Chat útil durante toda la sesión]] y
[[Títulos automáticos de las sesiones de Claude Code]].

## Criterios de finalización

- El árbol y la conversación se desplazan con rueda, barra y, la conversación,
  con Re Pág y Av Pág.
- La columna de proyectos cambia de ancho arrastrando y lo recuerda.
- Clic derecho en una sesión o un proyecto ofrece sus acciones, y una sesión se
  puede renombrar sin ir al terminal.
- El campo deshace, rehace y muestra las listas.
- Los permisos y preguntas de Claude Code esperan en el chat de su sesión aunque
  se mire otra.
- El usuario lo da por bueno en la canary, y la PR queda integrada.

## Verificación

- 2026-12-16, en local: clippy con `-D warnings` y los 340 tests del workspace en
  verde. Escenas nuevas del kit de demo: `rueda-arbol`, `rueda-chat`,
  `barra-chat`, `ancho`, `menu-sesion`, `menu-proyecto`, `renombrar`,
  `campo-markdown` y `campo-deshacer`.
- Con Claude Code 2.1.348 real y sesiones desechables: renombrar una sesión en
  marcha por el daemon. La vía de una sesión en pausa (`--bg --resume` con
  `/rename`) se ha probado con el CLI, y en el daemon con un CLI simulado.
- El usuario prueba el renombrado con Codex real, y funciona (2026-12-16).
- Todo, código y bóveda, está en la rama `feat/v0.10.0`, subida sin PR por
  decisión del usuario (2026-12-16). La canary lleva el mismo código (build 8).
- El usuario prueba la build 6 y la da por buena (2026-12-16).
- Permisos y preguntas en espera: tests del daemon, escenas `chat-plan` y
  `chat-pregunta`, y con Claude Code real una pregunta en modo auto, un permiso
  con el daemon reiniciado a mitad y otro respondido en el terminal.
- El usuario responde en la canary #7 a una pregunta de Claude Code, que sale a la
  vez en el chat y en el terminal (2026-12-16).
- En esa prueba el usuario ve que «otra» no admite escribir la respuesta. Ahora abre
  su propio campo en la pregunta, y Enter la envía (escenas `chat-otra` y
  `chat-otra-enviada`, canary #8). Falta que lo pruebe.
- 2026-12-16, por la noche: integradas en local en `feat/v0.10.0` las ramas
  `feat/archivar-y-panel`, `feat/aspecto-cli` y `feat/pegar-imagenes`
  ([[Archivar sesiones, panel de detalle y parpadeo]],
  [[Paridad del chat con cada CLI y su mantenimiento]] y
  [[Pegar imágenes en el chat]]). Con todo junto, clippy con `-D warnings` y los
  378 tests en verde, y miradas las escenas `codex`, `chat-imagenes-enviadas` y
  `archivada`. La canary #9 lleva el mismo
  código que la rama.
- Falta: que el usuario pruebe esas tres en la canary, confirmar la versión (propuesta, 0.10.0) y ponerla, la PR y su CI.

- El usuario prueba «otra», las imágenes y el archivado en la canary y confirma la 0.10.0 (2026-12-17 a 2026-12-21).
- PR #34 integrada con squash en `main` el 2026-12-21 (commit `7353c51`), con `Cambios`, `Verificar`, `Fugas` y Windows en verde. Release v0.10.0 publicada por el workflow «Publicar versión» (ejecución 50756797520, en verde), con la etiqueta en ese commit; verificados la firma minisign del manifiesto con la clave del repo y los SHA-256 de los artefactos.

## Resultado

Barras de desplazamiento, columna ajustable, menús contextuales con renombrar, edición en el campo y permisos y preguntas que esperan en el chat, publicados en la 0.10.0 junto con las demás ramas de esa versión.
