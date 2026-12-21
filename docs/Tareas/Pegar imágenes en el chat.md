---
Nombre: Pegar imágenes en el chat
Estado: Hecha
Resumen: 'Pegar o soltar imágenes en el campo de texto, en el chat y en «Nueva sesión», con Claude Code y con Codex, y verlas en la conversación.'
Decisiones: '[[ADR-0022 Imágenes adjuntas por la vía de cada CLI]] y [[Imágenes en el campo y en el mensaje]], aceptadas tras la prueba del usuario (2026-12-21).'
Bloqueada: []
Fecha de creación: 2026-12-16T21:25:00+01:00
Última modificación: 2026-12-21T09:15:34+01:00
---

# Pegar imágenes en el chat

## Objetivo

Petición del usuario del 2026-12-16: acercar el campo a la caja de texto de
Claude Code Desktop. Va en la 0.10.0, con
[[Desplazamiento, columna ajustable, menús y campo de texto]].

## Criterios de finalización

- Ctrl+V pega una imagen copiada, en el chat y en «Nueva sesión».
- Claude Code y Codex la reciben.
- La conversación muestra las imágenes enviadas.
- El usuario lo da por bueno en la canary, y la PR de la 0.10.0 queda integrada.

## Verificación

- 2026-12-16, en local, en la rama `feat/pegar-imagenes`: clippy con
  `-D warnings` y los tests del workspace en verde.
- Escenas nuevas del kit de demo: `chat-imagenes`, `chat-imagenes-enviadas` y
  `nueva-imagen`.
- Ctrl+V con el portapapeles real de Wayland, en un KWin virtual: un PNG y un mapa
  de bits, que llega como PNG.
- Con los CLI reales y sesiones desechables, las vías de envío de la ADR-0022, sin
  pasar por la ventana.
- Falta: soltar ficheros con el ratón, que solo está compilado, y la prueba del
  usuario en la canary.

## Ideas para acercar más el campo

Propuestas, sin acordar:

1. Ampliar una miniatura al pulsarla.
2. Adjuntar otros ficheros (PDF, texto) al soltarlos, y un botón `[+]` que abra el
   selector.
3. Un texto pegado muy largo, plegado como adjunto.
4. Modelo, esfuerzo y modo de permisos a la vista bajo el campo, también con la
   sesión en marcha.
5. Recorrer con ↑ y ↓ todos los mensajes enviados, no solo el último.
6. Conservar los borradores al cerrar la ventana.

- El usuario prueba pegar con Ctrl+V una imagen copiada en este equipo y soltarla con el ratón, con Claude Code y con Codex (2026-12-21). Por escritorio remoto (KRDP o titan-ssh) no llega porque esos portapapeles solo pasan texto.
- PR #34 integrada con squash en `main` el 2026-12-21 (commit `7353c51`), con `Cambios`, `Verificar`, `Fugas` y Windows en verde. Release v0.10.0 publicada por el workflow «Publicar versión» (ejecución 50756797520, en verde), con la etiqueta en ese commit; verificados la firma minisign del manifiesto con la clave del repo y los SHA-256 de los artefactos.

## Resultado

Imágenes pegadas o soltadas en el campo, enviadas a Claude Code y Codex y mostradas en la conversación, publicadas en la 0.10.0.
