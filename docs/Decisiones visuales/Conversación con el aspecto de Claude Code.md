---
Nombre: Conversación con el aspecto de Claude Code
Estado: Propuesta
Ámbito: Componente
Resumen: 'La conversación se lee como en el terminal de Claude Code: una línea vacía entre bloques, los saltos de línea del agente tal cual, los mensajes del usuario en una banda tras `❯`, el texto y las herramientas tras `●`, y la salida bajo `⎿`, plegada a unas líneas. Todo el texto se puede seleccionar y copiar.'
Decisión: Aspecto del terminal de Claude Code para la conversación de los dos agentes, con texto seleccionable.
Reemplaza: []
Reemplazada por: []
Fecha de creación: 2026-12-16T17:00:00+01:00
Última modificación: 2026-12-16T17:00:00+01:00
---

# Conversación con el aspecto de Claude Code

## Contexto

El 2026-12-16 el usuario dice que la conversación sale compacta, cuesta de leer,
no respeta los saltos de línea y no deja seleccionar texto. Quiere que se vea
como en el terminal de Claude Code. Cambia solo el apartado «Conversación» de
[[Conversación de sesión y campo de texto común]].

## Decisión

- **Ritmo**: texto de 13 px, líneas de 20 px y una línea vacía entre bloques. Las
  líneas vacías del agente ocupan una línea entera.
- **Usuario**: banda `surface` con `❯` en `mute` y el texto en `ink`.
- **Agente**: `●` en `ink` y el texto con su markdown. Las tablas se dibujan con
  sus líneas y, si no caben, se desplazan de lado.
- **Herramientas**: `●` en `success`, `danger` o `mute` según el resultado, y
  `Nombre(qué hace)`. Debajo, tras `⎿`, las primeras 4 líneas de la salida y
  `… +N líneas [v]`. De un fichero leído solo se dice cuántas líneas tiene.
- **Cambios**: `Edita(fichero)`, `+n -m` y el diff, plegado a 14 líneas.
- **Trabajando**: `✻ trabajando…` al final, en el color del agente.
- **Sin prefijo de autor**: el agente y el modelo ya están en la barra.
- **Selección**: se arrastra entre bloques; doble clic, una palabra; triple clic,
  el párrafo; Ctrl+C copia con saltos, viñetas y tablas. En Linux también queda
  en la selección primaria.
- **Desplazamiento**: lo nuevo solo baja la vista si ya estaba al final.

## Alternativas consideradas

- **Subir solo el interlineado**: descartada; seguiría sin parecerse al terminal.

## Consecuencias

- Todo texto de la conversación se pinta con `Painter` (`app/chat_select.rs`):
  lo que no pase por él no se puede seleccionar.
