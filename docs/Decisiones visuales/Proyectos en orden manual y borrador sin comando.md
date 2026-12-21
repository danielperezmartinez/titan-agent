---
Nombre: Proyectos en orden manual y borrador sin comando
Estado: Aceptada
Ámbito: Layout
Resumen: 'Cuatro ajustes sobre la ventana principal y la conversación: los proyectos se quedan donde el usuario los pone y se reordenan arrastrando su cabecera; desaparece la leyenda del pie de la columna izquierda; el borrador de «Nueva sesión» ya no muestra el comando; y los botones de esfuerzo y permisos muestran solo su valor (`high`, `auto`). Fija también el aspecto común de cualquier lista reordenable.'
Decisión: Orden manual por arrastre, sin leyenda, sin comando en el borrador y botones de ajustes con solo el valor.
Reemplaza: ["[[Ventana principal con proyectos importados y monitor por sesión directora]]", "[[Conversación de sesión y campo de texto común]]"]
Reemplazada por: []
Fecha de creación: 2026-12-16T16:24:47+01:00
Última modificación: 2026-12-16T16:24:47+01:00
---

# Proyectos en orden manual y borrador sin comando

## Contexto

Peticiones del usuario del 2026-12-16, al usar la 0.9.0. Todas quitan algo que
se mueve solo o que repite lo que ya se ve.

## Decisión

Lo que no se nombra aquí no cambia respecto a [[Ventana principal con proyectos importados y monitor por sesión directora]]
y [[Conversación de sesión y campo de texto común]], que siguen describiendo el resto
de la ventana.

### Columna izquierda

- **Orden**: el que decide el usuario
  ([[Decisiones/ADR-0017 Orden manual de los proyectos importados|ADR-0017]]). Los
  proyectos importados se arrastran por su cabecera; «otras carpetas», no.
- **Sin leyenda.** El pie solo aparece si una fuente falla, con
  `[x] cl: <motivo>`.

### Reordenar arrastrando (cualquier lista)

- Se arrastra por la cabecera del elemento, y el clic sigue funcionando.
- El elemento de origen queda atenuado (opacidad 0,4) y su nombre viaja junto al
  puntero en una etiqueta `surface-elevated` con borde `accent`.
- Una línea `accent` de 2 px marca dónde caerá. No aparece donde soltar no
  cambiaría nada. Los elementos no se mueven hasta soltar.
- Soltar por debajo del último lo deja al final. Cerca de los bordes, la lista
  se desplaza sola.
- `Esc`, o soltar fuera de la lista, cancela.

### Borrador

- Sin la línea del comando ([[Decisiones/ADR-0016 Lanzar sesiones sin mostrar el comando|ADR-0016]]).
- Los botones de esfuerzo y de permisos o sandbox muestran solo el valor. El
  título del menú que abren dice qué ajuste es, como ya hacía Configuración.

## Alternativas consideradas

- **Un asa visible (`::`) en cada cabecera**: descartada. Añade un icono más a
  cada fila y la cabecera ya es fácil de agarrar.
- **Que los elementos se aparten durante el arrastre**: descartada. Los bloques
  de proyecto son altos y el árbol saltaría.

## Consecuencias

- Una lista nueva que se pueda ordenar usa la pieza
  [[Catálogo técnico/Reordenar arrastrando]], no otra propia.
