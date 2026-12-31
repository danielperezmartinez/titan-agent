---
Nombre: Historial de sesiones por proyecto
Estado: En curso
Resumen: 'El resumen de cada proyecto muestra todas sus sesiones, no solo las vivas: primero las activas y, tras el separador ANTERIORES, las detenidas, terminadas y archivadas, con un buscador. Las de Claude Code salen de `claude agents --json --all` y los hilos de Codex, de `thread/list`. La 0.10.0 salió sin él: va en la 0.11.0.'
Decisiones: '[[ADR-0025 Historial de sesiones con la lista completa de cada CLI]] y [[Historial en el resumen del proyecto]]. El usuario aprobó la propuesta de /design el 2026-12-19: entra en la 0.10.0, con los hilos de Codex, en el árbol solo la línea «[…] N anteriores» y sin las sesiones interactivas de terminal. Tras probarlo en la canary, el usuario pidió quitar esa línea del árbol y mostrar las anteriores de 25 en 25 por el lag con muchas sesiones. La 0.10.0 se publicó el 2026-12-21 antes de integrarlo, así que la rama pasó a salir de main y va en la 0.11.0, junto a la ventana estrecha.'
Bloqueada: []
Fecha de creación: 2026-12-19T08:30:00+01:00
Última modificación: 2026-12-31T09:13:03+01:00
---

# Historial de sesiones por proyecto

## Objetivo

Petición del usuario del 2026-12-19. Al actualizar la canary creyó haber perdido
sesiones, pero no se había borrado nada: el daemon solo pedía las activas
(`claude agents --json`). Una sesión detenida desde la app, o que Claude Code
retira tras horas parada, desaparecía de la ventana aunque su conversación
siguiera guardada. Ocurrió, por ejemplo, con las sesiones de un proyecto que se
detuvieron el 2026-12-18 desde la canary.

El usuario pide tres cosas:

1. El historial completo de las sesiones de cada proyecto, no solo las vivas.
2. Un buscador en ese historial.
3. Primero las activas y, debajo y tras un separador, las que no lo están.

La propuesta, con la ventana dibujada con datos inventados y las preguntas, se
presentó con /design y el usuario la aprobó el mismo día.

## Criterios de finalización

- El resumen de un proyecto muestra las activas, el separador ANTERIORES y las
  detenidas, terminadas y archivadas de Claude Code y de Codex, de la más
  reciente a la más antigua.
- El buscador filtra a la vez las activas y las anteriores por nombre, encargo,
  carpeta, rama, CLI, estado y fecha, y dice cuántas coinciden.
- Una anterior se abre para leerla y se reanuda: con «reanudar» o escribiendo
  en el chat. Las archivadas se recuperan como hasta ahora.
- Con cientos de anteriores, el resumen se abre y se desplaza sin lag: se
  dibujan 25 y «mostrar más» añade otras 25. El árbol solo muestra las activas.
- fmt, clippy y tests en verde, con capturas del kit de demo. El usuario lo prueba
  en la canary, y su PR queda integrada en main.

## Verificación

- 2026-12-19, en la rama `feat/historial-sesiones` (entonces sobre `feat/v0.10.0`;
  desde el 2026-12-21, sobre main):
  `cargo fmt`, `cargo clippy --workspace --all-targets` sin avisos y
  `cargo test --workspace` en verde. Tests nuevos: el reparto de
  `claude agents --all` en activas y anteriores, el historial que mezcla Claude
  Code y Codex con el orden, el encargo y la fecha, el buscador (sin acentos, todas
  las palabras), las fechas locales, abrir una anterior y despertarla, reanudar
  (también sin carpeta) y archivar desde el historial una sesión que `claude rm`
  no quitó.
- Capturas del kit de demo con datos inventados (escenas `resumen`,
  `historial-busqueda`, `historial-fecha`, `historial-abierta`,
  `historial-reanudada` y `recuperada`): el resumen con 4 activas y 7 anteriores
  (Claude Code detenidas y terminadas, un hilo de Codex, una archivada y una en un
  worktree borrado), la búsqueda «clippy» y «ayer detenida», una anterior abierta
  con su conversación y «en pausa: un mensaje la despierta», y la reanudada de
  vuelta en el árbol.
- Ajuste tras la primera prueba en la canary (2026-12-19): el usuario notó lag al
  abrir y desplazar el resumen de un proyecto con muchas sesiones y pidió quitar
  la línea «[…] N anteriores» del árbol. Las anteriores se dibujan de 25 en 25
  con «[+] mostrar N más», y se filtran, se preparan para la búsqueda y se
  comprueba si existe su carpeta una vez por proyecto y respuesta del daemon, no
  en cada fotograma (antes, cada fotograma consultaba el disco por cada
  anterior y el árbol recorría el historial de todos los proyectos). Escena
  `historial-mas` del kit, con 47 anteriores inventadas: 25 y el botón, y tras
  pulsarlo las 47 sin botón. fmt, clippy y tests en verde.
- 2026-12-31: va a `main` en la PR conjunta de la 0.11.0 ([[Versión 0.11.0 - Historial y ventana estrecha]]), que sustituye a la #37.
- Integrada (PR #39, commit `25b4e21`) y publicada en la v0.11.0 el 2026-12-31.
- Pendiente: que el usuario acepte la ADR-0025 y la decisión visual.

## Resultado

<Se rellena al completar.>
