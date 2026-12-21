---
Nombre: Barras, divisor, menú contextual y markdown en el campo
Estado: Aceptada
Ámbito: Componente
Resumen: 'Barra de desplazamiento visible en el árbol y en la conversación, columna de proyectos que se ensancha arrastrando su borde, menú contextual común con clic derecho y campo de texto que muestra el markdown con su aspecto sin cambiar lo escrito.'
Decisión: Piezas comunes para desplazar, cambiar de tamaño y actuar con el clic derecho, y markdown visible en el campo.
Reemplaza: []
Reemplazada por: []
Fecha de creación: 2026-12-16T18:16:25+01:00
Última modificación: 2026-12-16T21:25:00+01:00
---

# Barras, divisor, menú contextual y markdown en el campo

## Contexto

Petición del usuario del 2026-12-16, al probar la canary con el chat nuevo.
Completa [[Conversación de sesión y campo de texto común]].

## Decisión

- **Barra**: 6 px, `hairline-strong`, y `mute` al pasar o arrastrar. Solo cuando
  algo no cabe.
- **Divisor**: invisible hasta que el puntero está encima; entonces, una línea de
  2 px en `accent`. La columna va de 240 a 720 px, 340 de partida, y la
  conversación conserva al menos 480.
- **Menú contextual**: `surface-elevated` con borde `hairline-strong`, título en
  `mute`, marcador `[x]` de cada acción y, si la hay, su tecla. Lo que quita algo
  va tras una línea y en `danger`. Solo se ofrece lo que se puede hacer.
- **Renombrar**: en la propia fila, con el nombre seleccionado.
- **Campo**: el guion de una lista se ve como un punto, y el texto largo de un
  elemento se alinea con su comienzo. Las marcas (`**`, `#`, `1.`) se ven en
  `stone`, el código en `accent` y la cita en `mute`. La cursiva lleva un
  subrayado fino, porque la fuente de la app no tiene cursiva.

## Alternativas consideradas

- **Editor con formato, que oculta las marcas**: descartada. El campo envía
  exactamente lo que se escribió, y así se ve.

## Consecuencias

- Claude Code Desktop no documenta la edición de su campo y no está instalado
  en el equipo: las teclas son las habituales de un editor, no una copia
  comprobada.
- No se pueden adjuntar ficheros; `@` sigue citándolos. Las imágenes sí, desde
  [[Imágenes en el campo y en el mensaje]].
