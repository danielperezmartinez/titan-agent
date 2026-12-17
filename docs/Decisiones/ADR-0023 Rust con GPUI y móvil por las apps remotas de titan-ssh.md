---
Nombre: Rust con GPUI y móvil por las apps remotas de titan-ssh
Número: 23
Estado: Aceptada
Resumen: 'Se mantienen Rust y GPUI para la app de escritorio (Linux y Windows). Desde el móvil ya no se controla con un plugin de titan-ssh que repita la interfaz: se usa la propia ventana de titan-agent con las aplicaciones remotas de titan-ssh, y para eso la interfaz se adapta a pantallas estrechas. Del plugin solo queda uno pequeño, para recibir en el móvil las notificaciones. Aceptada por el usuario el 2026-12-17.'
Decisión: Rust + GPUI en escritorio; desde el móvil, la misma ventana adaptada a pantallas estrechas a través de las aplicaciones remotas de titan-ssh, y un plugin mínimo de titan-ssh solo para notificaciones.
Consecuencias: Una sola interfaz que mantener. El uso desde el móvil depende de los sistemas que cubran las aplicaciones remotas de titan-ssh (hoy solo KDE Plasma en Wayland, con el plan de llegar a todos) y de tener abierta la sesión gráfica del equipo. Viaja imagen en lugar de datos, con un consumo aún sin medir.
Reemplaza: ["[[ADR-0003 Rust con GPUI en escritorio y Android dentro de titan-ssh]]"]
Reemplazada por: []
Fecha de creación: 2026-12-17T09:20:00+01:00
Última modificación: 2026-12-17T09:20:00+01:00
---

# ADR-0023 · Rust con GPUI y móvil por las apps remotas de titan-ssh

## Contexto

[[ADR-0003 Rust con GPUI en escritorio y Android dentro de titan-ssh|ADR-0003]] dejaba
el acceso desde Android para un plugin de titan-ssh que hablaría con el daemon y
volvería a hacer en Kotlin el árbol, el chat y el monitor.

Desde diciembre de 2026, titan-ssh tiene **aplicaciones remotas** (sus ADR-0034 a
0037, de momento en su canary): enseña en el cliente la ventana de una app del
equipo. En Android, cada ventana es una pantalla propia, con acceso directo en el
inicio. La ventana se dibuja en una pantalla invisible con el tamaño y la
densidad del móvil, así que titan-agent recibe una ventana estrecha de verdad y
el texto sale nítido.

## Decisión

- **Rust y GPUI en escritorio** (Linux y Windows), como en ADR-0003.
- **Móvil: la misma interfaz**, a través de las aplicaciones remotas de
  titan-ssh. titan-agent se adapta a ventanas estrechas y al dedo
  ([[Tareas/Fase 4 - Interfaz adaptable para usarla desde el móvil]]).
- **Plugin de titan-ssh solo para notificaciones**
  ([[Tareas/Plugin de titan-ssh para las notificaciones]]). No muestra sesiones ni permite
  responder.
- Se hace **después de la 0.10.0**, que toca las mismas vistas.

## Alternativas consideradas

- **Plugin completo en titan-ssh** (ADR-0003) — descartado: repite toda la
  interfaz en Kotlin y habría que llevarla a la par en cada versión.
- **Solo las aplicaciones remotas, sin plugin** — descartado: se perderían las
  notificaciones en el móvil, que el usuario quiere conservar.
- **App propia de Android** — descartada, como en ADR-0003.

## Consecuencias

- Positivas: una sola interfaz; lo nuevo llega al móvil sin trabajo aparte; el
  diseño estrecho también sirve en el escritorio con la ventana a media pantalla.
- Negativas / compromisos:
  - solo funciona donde lleguen las aplicaciones remotas de titan-ssh. Hoy es KDE
    Plasma en Wayland; el plan de titan-ssh es cubrir todos los sistemas, y el
    usuario acepta la espera;
  - hace falta la sesión gráfica abierta en el equipo;
  - mientras se usa en el móvil, la ventana no está en el monitor;
  - el consumo con datos móviles está sin medir.
- El protocolo del daemon
  ([[ADR-0007 Protocolo local de titan-agentd en NDJSON versionado|ADR-0007]]) no
  cambia. Lo que otras notas dicen de usarlo desde titan-ssh queda reducido a las
  notificaciones, si el plugin las toma de ahí.
