---
Nombre: Imágenes en el campo y en el mensaje
Estado: Propuesta
Ámbito: Componente
Resumen: 'Las imágenes adjuntas se ven como miniaturas dentro del campo de texto, encima de lo escrito, cada una con su `[x]`; al enviarlas, quedan como miniaturas mayores bajo el texto del mensaje.'
Decisión: Miniaturas dentro del campo y bajo el texto del mensaje.
Reemplaza: []
Reemplazada por: []
Fecha de creación: 2026-12-16T21:25:00+01:00
Última modificación: 2026-12-16T21:25:00+01:00
---

# Imágenes en el campo y en el mensaje

## Contexto

Completa [[Conversación de sesión y campo de texto común]] y cambia lo que
[[Barras, divisor, menú contextual y markdown en el campo]] dejaba fuera. Cómo
viajan: [[ADR-0022 Imágenes adjuntas por la vía de cada CLI]].

## Decisión

- **Adjuntar**: Ctrl+V con una imagen copiada, o soltar ficheros de imagen sobre
  el campo, que marca su borde en `accent`.
- **En el campo**: una fila de miniaturas de 54 px de alto, con borde `hairline`,
  encima del texto. `[x]` quita una, y Retroceso con el campo vacío, la última.
  Atenuada mientras el daemon no la tiene.
- **En el mensaje**: hasta 240 × 160 px, bajo el texto. Si no está disponible,
  `[imagen]` en `mute`.
- **En la cola**: el texto con `[imagen]` o `[2 imágenes]` detrás.
- Enter envía también sin texto. «Nueva sesión» sí pide un encargo escrito.

## Alternativas consideradas

- **Marcas `[imagen 1]` dentro del texto**, como el terminal de Claude Code:
  descartada. El campo solo contiene lo que se escribe.

## Consecuencias

- Una miniatura no se puede ampliar todavía.
