---
Nombre: Fase 4 - Interfaz adaptable para usarla desde el móvil
Estado: Planificando
Resumen: 'Adaptar la ventana de titan-agent a pantallas estrechas y al dedo, para usarla desde el móvil con las aplicaciones remotas de titan-ssh. Sustituye al plugin que iba a repetir la interfaz en Android. Se hace después de la 0.10.0.'
Decisiones: '[[ADR-0023 Rust con GPUI y móvil por las apps remotas de titan-ssh]], aceptada por el usuario el 2026-12-17. Diseño: la opción B, elegida por el usuario el 2026-12-21, en [[Ventana estrecha con pestañas abajo y bandeja de peticiones]] (Propuesta). Reparto con titan-ssh: [[ADR-0026 Frontera con titan-ssh en el uso desde el móvil]] (Propuesta). Las notificaciones van aparte: «titan-ssh: Tareas/Plugin de notificaciones de titan-agent», que sustituye a [[Plugin de titan-ssh para las notificaciones]] (archivada).'
Bloqueada: []
Fecha de creación: 2026-11-14T15:28:51+01:00
Última modificación: 2026-12-30T22:40:00+01:00
---

# Fase 4 - Interfaz adaptable para usarla desde el móvil

## Objetivo

Usar titan-agent desde el móvil abriendo su ventana con las aplicaciones remotas
de titan-ssh ([[Decisiones/ADR-0023 Rust con GPUI y móvil por las apps remotas de titan-ssh|ADR-0023]]).
En el emulador de titan-ssh, esa ventana mide unos 450 px de ancho.

Hasta el 2026-12-17 esta tarea era un plugin de titan-ssh con el árbol, el
terminal y el monitor.

Se desbloquea el 2026-12-21, al publicarse la 0.10.0, que tocaba las mismas vistas.

## Antes de diseñar

Con titan-agent tal como está, desde el móvil:

- [ ] **Deslizar desplaza** la lista y la conversación. En el móvil, deslizar se
  envía como rueda, y GPUI ignoraba la rueda que inyectaba el agente de titan-ssh.
  El arreglo está en el `main` de titan-ssh desde el 2026-12-16, pendiente de la
  prueba del usuario, y necesita el agente actualizado en el equipo.
- [ ] **Escribir** en el campo con el teclado del móvil, con acentos.
- [ ] **Fluidez**, por Wi-Fi y con datos móviles.

## Propuesta de partida

Mirada sobre el código de la 0.10.0. El diseño acordado está en
[[Decisiones visuales/Ventana estrecha con pestañas abajo y bandeja de peticiones]],
que recoge y amplía estos puntos.

1. **Una vista cada vez** por debajo de unos 700 px: lista → conversación →
   detalle, con un botón para volver. Hoy la lista ocupa al menos 240 px.
2. **Sin anchos fijos que no quepan**: peticiones del chat (560 px), nueva sesión
   (420), monitor (440) y las columnas del resumen.
3. **Para el dedo**: zonas de toque más grandes y nada que solo aparezca al pasar
   el ratón, como los botones de la lista.
4. **Monitor**: el grafo y los carriles, solo en pantallas anchas; en el móvil, una
   vista simple.

## Diseño

El 2026-12-21 se dibujaron tres propuestas (A pila, B pestañas abajo y bandeja,
C conversación delante con hojas) en un lienzo fuera del repo, con siete
pantallas cada una. El usuario eligió la **B**:
[[Decisiones visuales/Ventana estrecha con pestañas abajo y bandeja de peticiones]],
en `Propuesta` hasta que la acepte. Antes de aceptarla quedan por confirmar el
umbral de 700 px, Enter como salto de línea en el editor, el texto a 15 px y el
monitor global en «equipos».

## Reparto con titan-ssh

**Principio** (acordado con el usuario el 2026-12-21): titan-agent sigue siendo
una app de PC y nunca sabe que está en un móvil; solo reacciona al ancho de su
ventana y a la entrada que recibe. Los supuestos de frontera, con quién cumple
cada uno, están en
[[Decisiones/ADR-0026 Frontera con titan-ssh en el uso desde el móvil|ADR-0026]].

- **titan-agent** (esta tarea): la disposición estrecha, las zonas de toque, nada
  que dependa del ratón, Esc en cada vista, adaptarse a cualquier alto y cambiar
  de disposición en vivo (F4, F6, F8 y F13 de ADR-0026, en su parte de
  titan-agent).
- **Fuera de esta tarea, en titan-agent**: la vía genérica para abrir una sesión
  desde fuera (F16), en [[Tareas/Abrir una sesión desde fuera de la ventana]].
- **titan-ssh** (se hace allí; se cita como texto porque los wikilinks no cruzan
  bóvedas). Tareas publicadas en el `main` de titan-ssh el 2026-12-30:
  - F1, F2, F13 y el resumen de F1–F16: «titan-ssh: Tareas/titan-agent desde el
    móvil con las aplicaciones remotas» (paraguas, con las comprobaciones de F1,
    F2 y F13). F13 se apoya también en «titan-ssh: Tareas/Nitidez y escalado
    HiDPI en las aplicaciones remotas» y en «titan-ssh: Tareas/Tamaño de una
    ventana remota abierta en dos equipos».
  - F3: «titan-ssh: Tareas/Rueda con origen en el escritorio y las apps remotas
    de KDE».
  - F5 y F12: «titan-ssh: Tareas/Atrás y controles de la ventana en las
    aplicaciones remotas de Android». Hoy atrás sale de la app remota y no llega
    nada al equipo; qué hace atrás lo decide el usuario.
  - F6, F7 y F8: «titan-ssh: Tareas/Teclado del móvil en las aplicaciones
    remotas». Hoy el teclado solo se abre con `[kbd]`; F8 ya se cumple en
    principio, porque la ventana se vuelve a pedir con el alto que queda.
  - F9: «titan-ssh: Tareas/Portapapeles de texto en las aplicaciones remotas» e
    «titan-ssh: Tareas/Imágenes en el portapapeles de las aplicaciones remotas»
    (hechas, por probar).
  - F10 y F11: «titan-ssh: Tareas/Diálogos, carpetas y enlaces que abre una
    aplicación remota». Hoy el selector de ficheros, el gestor de archivos y el
    navegador salen en el monitor del equipo, no en el móvil.
  - F14: «titan-ssh: Tareas/Consumo de datos y fluidez de las aplicaciones
    remotas en el móvil».
  - F15: «titan-ssh: Tareas/Plugin de notificaciones de titan-agent», bloqueada
    por «titan-ssh: Tareas/Sistema de plugins». Sustituye a
    [[Plugin de titan-ssh para las notificaciones]].
  - F4: titan-ssh no cambia nada.

Las comprobaciones de «Antes de diseñar» dependen de F3, F7 y F14.

**Probar sin móvil**: `titan-appsprobe`, una herramienta de desarrollo del
agente de titan-ssh, recorre un guion con el tamaño y la densidad del móvil,
toques, deslizamientos, texto compuesto, teclas, portapapeles y capturas en PNG,
contra un KWin anidado o contra el agente canary. Cómo usarla y lo que aún le
falta: la sección «Probar titan-agent de punta a punta sin móvil» de «titan-ssh:
Tareas/titan-agent desde el móvil con las aplicaciones remotas».

## Criterios de finalización

- Las comprobaciones previas están hechas.
- Hay una decisión visual aceptada para la ventana estrecha.
- A 450 px de ancho se puede elegir una sesión, leerla, escribir, responder
  permisos y preguntas, y lanzar una sesión nueva, sin nada cortado.
- La ventana ancha no cambia.
- El kit de demo tiene escenas a ese ancho.
- El usuario lo da por bueno en su móvil.

## Verificación

## Resultado
