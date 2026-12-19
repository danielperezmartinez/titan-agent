---
Nombre: Historial en el resumen del proyecto
Estado: Propuesta
Ámbito: Componente
Resumen: 'En el resumen del proyecto, la sección SESIONES tiene un buscador, primero las activas y, tras el separador ANTERIORES, las detenidas, terminadas y archivadas, de la más reciente a la más antigua. En el árbol, cada proyecto acaba con «[…] N anteriores». Reemplaza a «Panel de detalle, parpadeo y sesiones archivadas» y mantiene sin cambios lo del panel y el parpadeo.'
Decisión: Una sola lista de sesiones por proyecto, con las activas primero, las anteriores tras un separador y un buscador común.
Reemplaza: ["[[Panel de detalle, parpadeo y sesiones archivadas]]"]
Reemplazada por: []
Fecha de creación: 2026-12-19T12:00:00+01:00
Última modificación: 2026-12-19T12:00:00+01:00
---

# Historial en el resumen del proyecto

## Contexto

Petición del usuario del 2026-12-19
([[Historial de sesiones por proyecto]], [[ADR-0025 Historial de sesiones con la lista completa de cada CLI|ADR-0025]]).
Se presentó con /design, con la ventana dibujada con datos inventados, y el
usuario la aprobó el mismo día. Completa
[[Ventana principal con proyectos importados y monitor por sesión directora]].

## Decisión

- **Panel de detalle**, sin cambios respecto a la decisión que esta reemplaza: a
  la derecha del chat y del terminal, no del monitor. De 240 a 560 px, 300 de
  partida; la conversación conserva al menos 480 y, si no cabe, el panel se oculta.
  `[i] detalle`, en la barra, lo abre y lo cierra, y se recuerda.
  - **Orden**: contexto; sesión (estado y desde cuándo, modelo y esfuerzo,
    permisos, rol, quién la lanzó, cuándo empezó); carpeta (proyecto, rama, ruta);
    con quién habla, si habla con alguien. Abajo, abrir carpeta y detener.
  - **Contexto**: tokens, tamaño de la ventana, porcentaje y barra. En `accent`;
    desde el 70 %, en `warning`; desde el 90 %, en `danger`. Sin tamaño conocido,
    solo los tokens. Los límites de uso no van aquí.
- **Parpadeo**, sin cambios: el marcador `[>]` baja al 35 % de opacidad y vuelve
  en 2 s, sin saltos y todos a la vez. Los demás estados quedan fijos.
- **SESIONES** en el resumen del proyecto:
  - La cabecera dice cuántas activas hay («3 activas») y, al buscar, cuántas
    coinciden del total («4 de 12»). A su lado va el buscador: `[/] buscar:
    nombre, encargo, carpeta, rama, CLI o fecha`, en `surface` con borde
    `hairline`, y en `accent` con el foco. `/` lleva a él desde el resumen y
    `Esc` lo vacía.
  - **Activas**, en el orden del árbol: marcador de estado, nombre en `ink` y,
    debajo, en 11 px y `mute`, la rama o la carpeta; píldora del CLI; estado y
    desde cuándo.
  - **Separador** `ANTERIORES · N sesiones` en `mute`, seguido de una línea de
    1 px en `hairline-strong` que llega al final de la columna.
  - **Anteriores**, de la más reciente a la más antigua, en `mute`: `[x]`; nombre
    en `body` y, debajo, la rama o la carpeta y el encargo entre comillas
    angulares, o «worktree borrado» si su carpeta ya no existe; píldora del CLI;
    estado y día («detenida · ayer 18:40», «terminada · 16 dic», «archivada ·
    15 dic»). A la derecha, `[<] reanudar` en las de Claude Code detenidas o
    terminadas y `[<] recuperar` en las archivadas. Mientras trabaja,
    «reanudando…» o «recuperando…». Los hilos de Codex no llevan botón.
  - Pulsar una fila abre su conversación. El botón derecho abre un menú con
    reanudar o recuperar, y archivar.
  - Al buscar sin resultados: «ninguna activa coincide» y «ninguna anterior
    coincide».
- **Árbol**: después de las sesiones de cada proyecto importado, una línea
  `[…] N anteriores` en 12 px y `mute` (en `body` al pasar el ratón) que abre
  el resumen del proyecto. Las anteriores no se despliegan en el árbol.
- Las fechas son locales: «hoy 18:40», «ayer 09:05», «16 dic» o, de otro año,
  «16 dic 2025».

## Alternativas consideradas

- **Animación a la frecuencia de la pantalla** para el parpadeo: descartada,
  porque obliga a repintar la ventana entera en cada cuadro. Con 10 pasos por
  segundo se ve suave.
- **Las anteriores desplegables en el árbol**: descartada por el usuario. El
  árbol sigue siendo la torre de control de lo que está en marcha.
- **Una sección ARCHIVADAS aparte**, como hasta ahora: descartada. Las archivadas
  se mezclan con las anteriores, con su etiqueta, para buscarlas en un solo
  sitio.

## Consecuencias

- Mientras alguna sesión trabaja, la ventana se repinta 10 veces por segundo:
  4,4 % de un núcleo, medido en release.
- El tamaño de la ventana de contexto de Claude se deduce del modelo, porque la
  transcripción no lo dice.
- La lista de anteriores crece con el tiempo y no está paginada. Si llegara a ser
  larga, el buscador es la forma de encontrar una.
