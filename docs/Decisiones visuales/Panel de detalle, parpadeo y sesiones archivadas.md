---
Nombre: Panel de detalle, parpadeo y sesiones archivadas
Estado: Reemplazada
Ámbito: Componente
Resumen: 'El panel de detalle acompaña al chat y al terminal, se ensancha por su borde izquierdo, se cierra con [i] y empieza por el contexto usado. El [>] de las sesiones que trabajan parpadea con suavidad. Las archivadas van al final del resumen del proyecto.'
Decisión: Un panel de detalle común al chat y al terminal, con el contexto primero, y un parpadeo suave para lo que trabaja.
Reemplaza: []
Reemplazada por: ["[[Historial en el resumen del proyecto]]"]
Fecha de creación: 2026-12-16T19:23:00+01:00
Última modificación: 2026-12-19T12:00:00+01:00
---

# Panel de detalle, parpadeo y sesiones archivadas

## Contexto

Peticiones del usuario del 2026-12-16. Completa
[[Barras, divisor, menú contextual y markdown en el campo]].

## Decisión

- **Panel de detalle**: a la derecha del chat y del terminal, no del monitor. De 240
  a 560 px, 300 de partida; la conversación conserva al menos 480 y, si no cabe, el
  panel se oculta. `[i] detalle`, en la barra, lo abre y lo cierra, y se recuerda.
- **Orden**: contexto; sesión (estado y desde cuándo, modelo y esfuerzo, permisos, rol, quién la
  lanzó, cuándo empezó); carpeta (proyecto, rama, ruta); con quién habla, si habla
  con alguien. Abajo, abrir carpeta y detener.
- **Contexto**: tokens, tamaño de la ventana, porcentaje y barra. En `accent`; desde
  el 70 %, en `warning`; desde el 90 %, en `danger`. Sin tamaño conocido, solo los
  tokens.
- **Los límites de uso no van aquí**: el usuario los llevará a otra parte.
- **Parpadeo**: el marcador `[>]` baja al 35 % de opacidad y vuelve en 2 s, sin
  saltos y todos a la vez. Los demás estados quedan fijos.
- **Archivadas**: última sección del resumen del proyecto, en `mute`, con
  `[<] recuperar`.

## Alternativas consideradas

- **Animación a la frecuencia de la pantalla**: descartada. Obliga a repintar la
  ventana entera en cada cuadro; con 10 pasos por segundo se ve suave.

## Consecuencias

- Mientras alguna sesión trabaja, la ventana se repinta 10 veces por segundo:
  4,4 % de un núcleo, medido en release.
- El tamaño de la ventana de contexto de Claude se deduce del modelo, porque la
  transcripción no lo dice.
