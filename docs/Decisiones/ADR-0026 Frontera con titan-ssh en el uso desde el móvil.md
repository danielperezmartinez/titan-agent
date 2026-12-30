---
Nombre: Frontera con titan-ssh en el uso desde el móvil
Número: 26
Estado: Propuesta
Resumen: 'titan-agent nunca sabe que está en un móvil: solo reacciona al ancho de su ventana y a la entrada que recibe. Esta nota fija lo que da por hecho de titan-ssh cuando su ventana se usa con las aplicaciones remotas (tamaño y densidad, toques como clics, deslizar como rueda, atrás como Esc, teclado al enfocar un campo, portapapeles, diálogos, enlaces y notificaciones), con quién cumple cada supuesto.'
Decisión: titan-agent no detecta el móvil ni tiene código para él; cada necesidad del móvil es un supuesto de frontera que cumple titan-ssh o una función genérica de titan-agent que también sirve en el PC.
Consecuencias: El trabajo del lado del móvil vive en titan-ssh, con sus tareas en su bóveda. Si un supuesto no se cumple, se arregla en titan-ssh o se añade a titan-agent una función genérica, nunca un modo «móvil».
Reemplaza: []
Reemplazada por: []
Fecha de creación: 2026-12-21T14:55:00+01:00
Última modificación: 2026-12-30T22:25:00+01:00
---

# ADR-0026 · Frontera con titan-ssh en el uso desde el móvil

## Contexto

[[ADR-0023 Rust con GPUI y móvil por las apps remotas de titan-ssh|ADR-0023]]
lleva el uso desde el móvil a la propia ventana, con las aplicaciones remotas de
titan-ssh. Al diseñar la ventana estrecha
([[Decisiones visuales/Ventana estrecha con pestañas abajo y bandeja de peticiones]])
salen preguntas de «cosas del móvil»: gestos, teclado, botón atrás, fotos… Hace
falta decir de quién es cada una para que ninguna se resuelva dos veces o en el
sitio equivocado.

Se apunta como una ADR aparte, y no como una sección de ADR-0023, porque es una
decisión propia (la app no conoce el móvil) y porque la lista de supuestos irá
cambiando a medida que titan-ssh los cumpla.

## Decisión

**Principio, acordado con el usuario el 2026-12-21:** titan-agent sigue siendo
una app de PC y **nunca sabe que está en un móvil**. Solo reacciona al ancho de
su ventana y a la entrada que recibe. Cada pregunta va a uno de tres sitios:

1. **titan-agent**: qué hace la app según su ancho y su entrada (disposición,
   zonas de toque, nada que dependa del ratón, qué hace Esc en cada vista). Se
   decide en esta bóveda.
2. **Frontera**: lo que titan-agent da por hecho que hace titan-ssh. Son los
   supuestos de abajo.
3. **titan-ssh**: cómo llega el móvil a la ventana. Se decide y se hace en
   titan-ssh, con sus tareas en su bóveda.

### Supuestos de frontera

| # | titan-agent da por hecho que… | Quién lo cumple |
| --- | --- | --- |
| F1 | la ventana recibe el tamaño de la pantalla del móvil (unos 450 px lógicos de ancho) y una escala con la que 44 px son una zona de toque cómoda y el texto de 12 px se lee | titan-ssh |
| F2 | un toque llega como clic izquierdo en ese punto, sin necesitar antes un «pasar por encima» | titan-ssh |
| F3 | deslizar en vertical llega como rueda en la posición del dedo, con desplazamiento en píxeles | titan-ssh |
| F4 | no hacen falta gestos laterales, pulsación larga, clic derecho, arrastrar ni pasar el ratón: la ventana estrecha no los usa | titan-agent |
| F5 | el botón o gesto atrás de Android llega como la tecla Esc | titan-ssh |
| F6 | el teclado del móvil se abre al enfocar un campo de texto y se cierra al quitarle el foco; titan-agent avisa del foco por la vía estándar de entrada de texto de GPUI en Wayland | titan-ssh (abre y cierra); titan-agent (vía estándar) |
| F7 | lo que se escribe con el teclado del móvil (acentos, emojis, autocorrección, dictado) llega como texto ya compuesto, y Enter, Retroceso, flechas y Ctrl+tecla, como teclas | titan-ssh |
| F8 | con el teclado abierto, la ventana se encoge al alto visible, o al menos el campo enfocado queda a la vista; titan-agent se adapta a cualquier alto | titan-ssh (alto); titan-agent (adaptarse) |
| F9 | pegar (Ctrl+V) lee el portapapeles del equipo; si se quiere pegar texto o imágenes del móvil, titan-ssh los pasa a ese portapapeles, y lo copiado en la ventana llega al del móvil | titan-ssh |
| F10 | los diálogos del sistema que abre titan-agent (selector de ficheros para `[imagen]` e «importar», abrir carpeta) se ven en el móvil, o titan-ssh ofrece otra vía, como elegir una foto del móvil y dejarla en una carpeta del equipo | titan-ssh |
| F11 | abrir un enlace (notas de la versión) abre el navegador del equipo; si debe abrirse en el móvil, lo decide titan-ssh | titan-ssh |
| F12 | la decoración de la ventana (título, cerrar, maximizar) la pone el sistema; titan-agent no dibuja controles propios | titan-ssh (qué enseña en el móvil) |
| F13 | la misma ventana pasa del monitor al móvil y vuelve; titan-agent solo ve un cambio de tamaño y cambia de disposición en vivo | titan-ssh (mover); titan-agent (cambio en vivo) |
| F14 | la animación de estado (repintado a 10 por segundo mientras alguna sesión trabaja) no es un problema de datos: titan-ssh limita lo que envía | titan-ssh |
| F15 | el aviso de «te necesita» sale del daemon por una vía que no depende de la ventana, y al tocar la notificación titan-ssh abre titan-agent como aplicación remota | titan-ssh (plugin); titan-agent (exponer el aviso) |
| F16 | si la notificación debe abrir una sesión concreta, titan-agent ofrece una vía genérica para abrir una sesión desde fuera, que también sirve en el PC | titan-agent: [[Tareas/Abrir una sesión desde fuera de la ventana]] |

## Alternativas consideradas

- **Detectar el móvil** (por la aplicación remota o por el tamaño de la pantalla)
  y tener un modo propio: descartada por el usuario. Mezclaría las dos apps y el
  modo estrecho no serviría con la ventana a media pantalla.
- **Supuestos como sección de ADR-0023**: descartada. ADR-0023 está aceptada y la
  lista cambiará a medida que titan-ssh cumpla supuestos.

## Consecuencias

- Positivas: titan-agent no tiene código del móvil, y lo que se haga para la
  ventana estrecha sirve igual en el PC.
- Negativas / compromisos:
  - la experiencia en el móvil depende de que titan-ssh cumpla estos supuestos;
    mientras no lo haga, ese punto falla y no se arregla en titan-agent;
  - F6, F7 y F8 están sin comprobar y son los que más pesan al escribir;
  - F16 es una superficie nueva de titan-agent, con su tarea en
    [[Tareas/Abrir una sesión desde fuera de la ventana]].
- El trabajo de titan-ssh se apunta en su bóveda y desde aquí se cita como texto
  («titan-ssh: Tareas/…»), porque los wikilinks no cruzan bóvedas. El reparto
  está en [[Tareas/Fase 4 - Interfaz adaptable para usarla desde el móvil]].
