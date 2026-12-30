---
Nombre: Plugin de titan-ssh para las notificaciones
Estado: Archivada
Resumen: 'Archivada el 2026-12-30: el trabajo sigue en «titan-ssh: Tareas/Plugin de notificaciones de titan-agent». Plugin pequeño de titan-ssh que avisa en el móvil cuando una sesión de titan-agent necesita al usuario. Solo notifica: para ver y responder se usa la ventana de titan-agent con las aplicaciones remotas. Se planifica con titan-ssh después de la 0.10.0.'
Decisiones: '[[ADR-0023 Rust con GPUI y móvil por las apps remotas de titan-ssh]]: el usuario quiere conservar las notificaciones en el móvil en un plugin pequeño, y solo eso (2026-12-17).'
Bloqueada: []
Fecha de creación: 2026-12-17T09:20:00+01:00
Última modificación: 2026-12-30T22:40:00+01:00
---

# Plugin de titan-ssh para las notificaciones

> **Pasa a titan-ssh** (2026-12-21): es trabajo de titan-ssh según el reparto de
> [[Decisiones/ADR-0026 Frontera con titan-ssh en el uso desde el móvil|ADR-0026]]
> (F15). Su sustituta es «titan-ssh: Tareas/Plugin de notificaciones de
> titan-agent», bloqueada por «titan-ssh: Tareas/Sistema de plugins»,
> publicada en titan-ssh el 2026-12-30. Esta nota queda archivada. Abrir una sesión
> concreta al tocar el aviso depende de F16, que es de titan-agent:
> [[Tareas/Abrir una sesión desde fuera de la ventana]].

## Objetivo

Recibir en el móvil las notificaciones de titan-agent sin tener su ventana
abierta. Es lo único que no dan las aplicaciones remotas
([[Decisiones/ADR-0023 Rust con GPUI y móvil por las apps remotas de titan-ssh|ADR-0023]]).

Fuera de alcance: mostrar sesiones, responder desde el plugin o lanzar agentes.

## Por decidir

- **Qué avisa.** Propuesta: cuando una sesión pasa a «te necesita»; quizá también
  al terminar o fallar.
- **Cómo llega al móvil** con titan-ssh en segundo plano, sin un servidor de
  terceros y sin gastar batería. Es lo que más condiciona el diseño.
- **De dónde sale el aviso**: del protocolo del daemon por SSH
  ([[Decisiones/ADR-0007 Protocolo local de titan-agentd en NDJSON versionado|ADR-0007]])
  o de otra vía.
- **Qué texto enseña**, que se vería en la pantalla bloqueada.
- **Al tocarlo**: propuesta, abrir titan-agent como aplicación remota, a ser
  posible en esa sesión.

## Criterios de finalización

- El plugin tiene su tarea y su decisión en la bóveda de titan-ssh, donde se hace
  el trabajo.
- Un aviso real llega al móvil con titan-ssh en segundo plano, y al tocarlo se abre
  titan-agent.

## Verificación

## Resultado

Archivada el 2026-12-30 sin trabajo hecho aquí: la tarea pasa a la bóveda de
titan-ssh como «titan-ssh: Tareas/Plugin de notificaciones de titan-agent», con
el contenido de esta nota adaptado. Lo que toca a titan-agent (abrir una sesión
concreta al tocar el aviso) está en
[[Tareas/Abrir una sesión desde fuera de la ventana]].
