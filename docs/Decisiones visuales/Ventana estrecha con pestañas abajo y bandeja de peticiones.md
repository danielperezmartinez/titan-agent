---
Nombre: Ventana estrecha con pestañas abajo y bandeja de peticiones
Estado: Propuesta
Ámbito: Layout
Resumen: 'Por debajo de unos 700 px de ancho, la ventana pasa a una vista cada vez con cuatro pestañas abajo (sesiones, te necesita, equipos y nueva), pensada para el dedo y sin nada que dependa del ratón. «Te necesita» reúne los permisos y preguntas de todas las sesiones; escribir abre un editor a pantalla completa; «equipos» es un monitor simple de todos los equipos vivos. La ventana ancha no cambia. Es la opción B del lienzo del 2026-12-21, elegida por el usuario.'
Decisión: Modo estrecho por el ancho de la ventana, con pestañas abajo, bandeja de peticiones, editor a pantalla completa y monitor simple global; la ventana ancha sigue igual.
Reemplaza: []
Reemplazada por: []
Fecha de creación: 2026-12-21T14:55:00+01:00
Última modificación: 2026-12-21T16:30:00+01:00
---

# Ventana estrecha con pestañas abajo y bandeja de peticiones

## Contexto

[[Tareas/Fase 4 - Interfaz adaptable para usarla desde el móvil]]: usar la ventana
desde el móvil con las aplicaciones remotas de titan-ssh
([[Decisiones/ADR-0023 Rust con GPUI y móvil por las apps remotas de titan-ssh|ADR-0023]]),
que le dan unos 450 px de ancho.

El 2026-12-21 se dibujaron tres propuestas, con siete pantallas cada una, en un
lienzo fuera del repo: A «pila», B «pestañas abajo y bandeja» y C «conversación
delante con hojas». El usuario eligió la **B** ese mismo día.

**Principio, acordado con el usuario:** titan-agent sigue siendo una app de PC y
nunca sabe que está en un móvil. Solo reacciona al **ancho de su ventana** y a la
**entrada que recibe**, así que el modo estrecho también sirve con la ventana a
media pantalla en el PC. Lo que la app da por hecho de titan-ssh está en
[[Decisiones/ADR-0026 Frontera con titan-ssh en el uso desde el móvil|ADR-0026]].

Tokens, marcadores y aspecto de la conversación son los de
[[Lenguaje visual heredado de titan-ssh]],
[[Conversación con el aspecto de Claude Code]] y
[[Conversación con el aspecto de cada CLI]]. Lo que no se nombra aquí no cambia.

## Decisión

### Cuándo

- **Modo estrecho** cuando la ventana mide menos de unos **700 px** de ancho; el
  valor exacto se fija al implementar. Por encima, la ventana ancha de siempre,
  sin ningún cambio.
- El cambio es en vivo: al ensanchar o estrechar la ventana se pasa de un modo a
  otro sin perder la sesión elegida, el borrador ni el desplazamiento.

### Estructura

- **Una vista cada vez**: arriba, una barra de 48–56 px con el título de la vista
  y sus botones; en medio, el contenido; abajo, la **barra de pestañas**.
- **Barra de pestañas** de 64 px, cuatro pestañas del mismo ancho, con el
  marcador encima del nombre en 12 px:
  - `[#] sesiones`;
  - `[?] N te necesita`, con el número en `warning` (sin número si no hay nada);
  - `[*] equipos`, el `[*]` en `success` si hay algún equipo en vivo;
  - `[+] nueva`.
  - La activa, en `accent` con una raya `accent` de 2 px arriba; las demás, en
    `mute`.
  - Se oculta en el editor (abajo) y mientras un campo tiene el foco.
- **Volver**: `[<]` arriba a la izquierda en las vistas que se abren desde otra
  (conversación desde la lista, detalle desde la conversación). Esc hace lo mismo
  (ver «Teclas»).

### Sesiones

- Barra: título `sesiones`, `[/]` filtrar y `[*]` configuración. Si hay
  actualización, el marcador `[^]` va aquí, solo, y abre la confirmación de
  [[Aviso de actualización en la cabecera]].
- **Fichas de filtro** de 44 px bajo la barra: `todas N`, `[>] N`, `[?] N`,
  `[+] N`. La elegida, fondo `surface` y borde `accent`. Sustituyen a los
  contadores de la cabecera ancha.
- **Proyectos** como en la ventana ancha (importados, «otras carpetas»,
  archivadas en su resumen), con la cabecera de 48 px y su `+` **siempre
  visible**, no solo al pasar el ratón.
- **Fila de sesión** de tres líneas, a todo el ancho:
  1. marcador de estado, nombre (con `[*]` si dirige un equipo) y, a la derecha,
     desde cuándo, en `mute`;
  2. pastilla del agente en su color y contexto (`equipo de 3`,
     `de interfaz móvil`, `terminada`);
  3. si la sesión te necesita, qué pide, en `warning`; si no, `carpeta · rama`
     en `mute`, cortado con «…». No se enseña el último mensaje: el daemon solo
     lo tiene de los chats abiertos, y traerlo de todas las sesiones obligaría a
     leer todas las transcripciones en cada foto.
  - Las sesiones lanzadas por otra van sangradas bajo ella.
- Pulsar una fila abre su conversación.
- **La cabecera de un proyecto no navega** en estrecho: solo su `+` hace algo
  (abre «nueva» con el proyecto puesto). El resumen del proyecto tiene columnas
  fijas y está cambiando con el historial de sesiones; mientras no se adapte, sus
  acciones (quitar, abrir carpeta, recuperar archivadas) solo están en la ventana
  ancha.

### Conversación

- Barra de 56 px: `[<]`, el nombre y debajo `estado · agente · proyecto`, y
  `[i] detalle`. En una sesión directora, también `[m]`, que abre «equipos» en su
  encargo.
- El chat, como en la ventana ancha, con el texto a **15 px y 22 px de línea**.
  Las tablas y los diffs se ajustan al ancho: no hay desplazamiento lateral.
- Las peticiones de la sesión siguen en su chat, con los botones apilados a todo
  el ancho y 52 px de alto.
- Abajo, sobre las pestañas, el botón «escribe…» de 48 px, que abre el editor, con
  la línea de estado dentro («irá a la cola»…). Junto a él, `[x] detener` mientras
  la sesión trabaja.
- **Detalle** (`[i]`): ocupa la pantalla, con `[<]` para volver. Además de lo de
  [[Panel de detalle, parpadeo y sesiones archivadas]], lleva las acciones del
  menú contextual: renombrar, archivar, abrir carpeta y detener.

### Editor

- Ocupa la pantalla y oculta las pestañas.
- Barra: `[x]` cancela, `a <sesión>` con su estado debajo, y `[ok] enviar`, a la
  derecha. Cancelar conserva el borrador de esa sesión.
- El campo llena el resto, a 15 px. Debajo, cuatro botones del mismo ancho:
  `[/]` comandos, `[@]` ficheros, `- lista` y `[imagen]`.
- Los menús de `/` y `@` salen encima de esa fila, con filas de 48 px.
- **Enter hace un salto de línea**, como en un correo; se envía con `[ok]` o con
  Ctrl+Enter. Es propio de esta vista: el campo de la ventana ancha sigue
  enviando con Enter.
- `[imagen]` abre el selector de ficheros; pegar una imagen sigue funcionando
  como en la ventana ancha.

### Te necesita

- Una **bandeja** con las peticiones pendientes que conoce el daemon, la más
  antigua arriba: las de Claude Code de cualquier sesión (los hooks de
  [[Decisiones/ADR-0020 Permisos y preguntas de Claude Code que esperan en el chat|ADR-0020]])
  y las de los chats abiertos en el daemon, también las aprobaciones de Codex.
  Una aprobación de Codex de una sesión sin chat abierto no llega al daemon (va a
  quien lanzó el turno) y no sale en la bandeja.
- **Una tarjeta por petición**: borde `hairline`, raya superior `warning` de
  2 px y radio 4 px.
  - Cabecera pulsable de 48 px: la sesión, `agente · proyecto · hace cuánto` y
    «abrir», que lleva a su conversación.
  - Qué pide, como en el chat: la orden en `terminal-bg`; los ficheros con
    `+n -m` y `[v] diff` para desplegarlo.
  - **Permiso**: `[ok] permitir` y `denegar` (en `danger`) en dos columnas de
    52 px; debajo, «permitir en esta sesión» a todo el ancho.
  - **Pregunta**: una opción por fila de 56 px con su descripción en `mute`. Con
    varias respuestas, `[x]` y `[ ]` delante y `[ok] responder (N)` al final.
    «otra…», con borde discontinuo, abre el editor.
  - **Plan** de Claude Code: el plan, plegado a unas líneas con `[v]`;
    «rechazar» abre el editor para escribir el motivo, y «aprobar en el
    terminal» abre su conversación con el terminal.
- **Respondidas**: al final, en `mute`, una línea por respuesta reciente. En el
  chat de la sesión queda la línea de siempre.
- Responder aquí o en el chat es lo mismo; vale la primera respuesta
  ([[Decisiones/ADR-0020 Permisos y preguntas de Claude Code que esperan en el chat|ADR-0020]]).

### Nueva

- Barra: `nueva sesión` y `borrador`.
- **El encargo primero**: un campo de 200 px a 15 px.
- **Ajustes** debajo, en una rejilla de dos columnas de 64 px: proyecto a todo el
  ancho; agente, modelo, esfuerzo y permisos. Cada casilla lleva el nombre del
  ajuste en `mute` y su valor; al pulsarla abre su menú, con filas de 48 px.
- Abajo, `[ok] lanzar en <proyecto>`, de 52 px. Se mantienen las salvaguardas
  de [[Decisiones/ADR-0016 Lanzar sesiones sin mostrar el comando|ADR-0016]].
- El `+` de un proyecto abre esta pestaña con el proyecto puesto.

### Equipos (monitor simple)

- Barra: `equipos` y `[*] N en vivo`.
- **Una tarjeta por encargo abierto**, de todos los proyectos:
  - cabecera pulsable: encargo y ronda, y debajo `[#] proyecto › directora`; lleva
    a la conversación de la directora;
  - franja «ahora» en `terminal-bg`: la línea ASCII de quien habla
    (`opus ----*---> sol`), en el color de cada agente, y qué pasa;
  - una fila de 52 px por agente: spinner ASCII o marcador de estado, el nombre
    en su color, `rol · acción` y el tiempo en el estado. Lleva a su sesión, o a
    la bandeja si te necesita.
- Un proyecto sin equipo trabajando: una línea `mute` con sus sesiones sueltas.
- Al final, `ÚLTIMOS`: los últimos mensajes entre agentes.
- El grafo, los carriles y la mesa de control
  ([[Monitor del proyecto en tres vistas]]) solo están en la ventana ancha.

### Para el dedo

- Toda zona de toque mide al menos **44 × 44 px**; las filas, de 52 a 64 px.
- **Nada depende del ratón**: nada aparece solo al pasar por encima, no hay menú
  contextual (sus acciones están en el detalle) y no se arrastra (el orden de los
  proyectos se cambia en la ventana ancha).
- **Solo desplazamiento vertical**: ningún gesto lateral ni contenido más ancho
  que la ventana. Desaparecen los anchos fijos de hoy (peticiones 560 px, borrador
  420, monitor 440, columnas del resumen).
- **Seleccionar texto** con el dedo: pulsar dos veces selecciona una palabra y
  tres el párrafo, como ya hace el chat.

### Teclas

Esc vuelve un paso, en este orden: cierra el menú abierto; en el editor, cancela
y guarda el borrador; en el detalle, vuelve a la conversación; en la conversación,
vuelve a su pestaña. En una pestaña no hace nada.

## Alternativas consideradas

- **A · Pila** (lista → conversación → detalle, sin pestañas, peticiones solo en el
  chat): no elegida. Es la más cercana a la ventana ancha, pero las peticiones de
  otras sesiones quedan a varios toques.
- **C · Conversación delante con hojas** (sesiones, nueva y monitor suben desde
  abajo; las peticiones saltan solas sobre el campo): no elegida. Interrumpe al
  leer y apila hojas sobre el chat.
- **Monitor por sesión directora también en estrecho**: no elegido. En el móvil
  interesa ver todos los equipos de un vistazo; la directora sigue llevando a su
  encargo con `[m]`.

## Consecuencias

- Dos disposiciones que mantener: cada vista nueva tiene que decir cómo se ve por
  debajo de 700 px.
- La bandeja necesita del daemon un evento con las peticiones que esperan, de
  todas las sesiones y no solo de la que se mira. Las aprobaciones de Codex sin
  chat abierto quedan fuera; esa sesión sigue marcando `[?]` en la lista.
- Mientras el resumen del proyecto no se adapte, quitar un proyecto, abrir su
  carpeta y recuperar archivadas solo se hacen en la ventana ancha.
- El kit de demo necesita escenas a 450 px de cada pestaña, del editor y de una
  pregunta con varias respuestas.
- La previa versionada se dibuja en `design/preview/` al implementarla, a partir
  del lienzo.
- **Por confirmar con el usuario** antes de aceptarla: el umbral de 700 px; Enter
  como salto de línea en el editor; el texto a 15 px; y el monitor global en
  «equipos». Al implementar van como constantes en un solo módulo, para
  cambiarlos sin tocar las vistas.
