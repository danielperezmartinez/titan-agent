---
Nombre: Títulos automáticos de las sesiones de Claude Code
Estado: Hecha
Resumen: 'Las sesiones lanzadas desde la app llevan el título que escribe Claude Code, en lugar de «<carpeta>: <inicio del encargo>», y la ventana no repite el proyecto en cada nombre.'
Decisiones: 'No se pasa `-n` a `claude --bg`. Hasta que llega el título se ve el inicio del encargo (60 caracteres). El prefijo «<proyecto>: » se oculta al pintar, también en las sesiones antiguas y en las nombradas a mano.'
Bloqueada: []
Fecha de creación: 2026-12-16T17:05:00+01:00
Última modificación: 2026-12-21T09:15:34+01:00
---

# Títulos automáticos de las sesiones de Claude Code

## Objetivo

Petición del usuario del 2026-12-16: en el árbol, todas las sesiones de un
proyecto empezaban por su nombre. El prefijo lo ponía la app con `-n`, y con un
nombre puesto Claude Code no escribe su propio título.

## Criterios de finalización

- `claude --bg` se lanza sin `-n` y el árbol muestra el título del CLI.
- Antes del título se ve el inicio del encargo, en una línea.
- El árbol, el resumen, la barra de la sesión y la pista del campo de texto no
  repiten el proyecto.
- El usuario lo prueba en la canary y la PR queda integrada.

## Verificación

- Con Claude Code 2.1.348: sin `-n`, el nombre es el encargo entero durante unos
  segundos y después el título. Al reanudar una sesión parada con
  `--bg --resume <id>` se conserva.
- fmt, clippy y tests del workspace en verde en local sobre `canary`, y capturas
  de la demo (`directora`, `lanzar`).
- Canary build 5 (rama local `feat/titulos-sesion`), junto con el orden manual
  de proyectos y el chat continuo.
- El usuario lo prueba en la canary y lo da por bueno (2026-12-16).
- Falta: la PR y su CI.

- PR #34 integrada con squash en `main` el 2026-12-21 (commit `7353c51`), con `Cambios`, `Verificar`, `Fugas` y Windows en verde. Release v0.10.0 publicada por el workflow «Publicar versión» (ejecución 50756797520, en verde), con la etiqueta en ese commit; verificados la firma minisign del manifiesto con la clave del repo y los SHA-256 de los artefactos.

## Resultado

Las sesiones lanzadas desde la app llevan el título de Claude Code; publicado en la 0.10.0.
