---
Nombre: Abrir una sesión desde fuera de la ventana
Estado: Planificando
Resumen: 'Una vía genérica para que otra herramienta pida a titan-agent abrir su ventana con una sesión concreta ya elegida. La necesita la notificación del móvil (al tocarla, ir a la sesión que te necesita), pero sirve igual en el PC: un enlace, un script o un aviso del escritorio. Es el supuesto F16 de la ADR-0026.'
Decisiones: 'Creada a petición del usuario el 2026-12-30 a partir del reparto de [[ADR-0026 Frontera con titan-ssh en el uso desde el móvil]]: titan-agent no sabe que está en un móvil, así que la vía es genérica y no propia del plugin de titan-ssh.'
Bloqueada: []
Fecha de creación: 2026-12-30T22:25:00+01:00
Última modificación: 2026-12-30T22:25:00+01:00
---

# Abrir una sesión desde fuera de la ventana

## Objetivo

Que algo de fuera de la ventana pueda decir «abre titan-agent en esta sesión».
El primer uso es el plugin de notificaciones de titan-ssh («titan-ssh:
Tareas/Plugin de notificaciones de titan-agent»): al tocar un aviso de «te
necesita», la ventana se abre como aplicación remota y va a esa sesión
([[Decisiones/ADR-0026 Frontera con titan-ssh en el uso desde el móvil|ADR-0026]],
F15 y F16).

La vía no sabe nada del móvil: también sirve en el PC.

## Por decidir

Se decide en una ADR antes de implementar.

- **Forma de la petición**: un argumento al arrancar la interfaz (p. ej.
  `titan-agent --session <id>`), una petición al daemon por su protocolo
  ([[Decisiones/ADR-0007 Protocolo local de titan-agentd en NDJSON versionado|ADR-0007]]),
  o las dos.
- **Con la ventana ya abierta**: si se reutiliza esa ventana y se trae al
  frente, sin abrir otra.
- **Si la sesión no existe** o está archivada: qué se enseña.
- **Qué vista abre**: la conversación de la sesión o, si la sesión te necesita,
  directamente su petición.
- **Seguridad**: solo se aceptan ids de sesiones que el daemon conoce; nunca
  lanza procesos ni envía nada a la sesión
  ([[Decisiones/ADR-0001 Torre de control y no orquestador|ADR-0001]]).

## Criterios de finalización

- Hay una ADR aceptada con la forma de la petición.
- Pedir una sesión abre la ventana (o trae al frente la que ya estaba) con esa
  sesión elegida, en la ventana ancha y en la estrecha.
- Una sesión desconocida no rompe nada y se dice en la ventana.
- La superficie nueva tiene su test.
- titan-ssh sabe cómo usarla para su plugin.

## Verificación

## Resultado
