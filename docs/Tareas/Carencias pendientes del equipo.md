---
Nombre: Carencias pendientes del equipo
Estado: Pendiente
Resumen: 'Carencias del equipo (titan-team, skill `equipo`, configuración de [[Equipo v7]]) que quedan sin hacer al dejar la línea en pausa el 2026-12-11: códigos de salida de memoria en contratos, checks en frío de 700 s, espera del workflow sin test, turnos largos desacoplados, Luna en ediciones largas, efectos tras una petición fallida, firmas de memoria, esqueleto sin formatear y evaluador sin la previa renderizada.'
Decisiones: 'Anotadas al cerrar la línea en [[Cerrar la línea del equipo antes de la pausa]] (0.8.1). No se hacen mientras el usuario no retome el equipo.'
Bloqueada: []
Fecha de creación: 2026-12-11T09:45:00+01:00
Última modificación: 2026-12-11T09:45:00+01:00
---

# Carencias pendientes del equipo

## Objetivo

Que, si el usuario retoma la línea del equipo, encuentre aquí lo que quedó por
corregir. **La línea está en pausa desde el 2026-12-11**
([[Cerrar la línea del equipo antes de la pausa]]): estas carencias no se
hacen hasta entonces. Las dos baratas (`pin` sin `check` y `build` sin clippy)
se corrigieron en la 0.8.1.

## Carencias

Tal como las dio la sesión de control al cerrar; la *idea* de cada una es un
punto de partida, sin contrastar.

1. **Códigos de salida dados de memoria en los contratos.** *Idea*: que el
   contrato cite el código o
   [[Decisiones/ADR-0010 Formato de team.toml y de los eventos del equipo|ADR-0010]]
   en vez de escribirlos de memoria.
2. **Checks en frío de 700 s.** Las comprobaciones de un turno en un worktree
   recién creado tardan unos 700 s. *Idea*: averiguar qué no reaprovecha la
   carpeta de compilación del equipo.
3. **La espera del workflow sin test.** La espera de «Publicar versión» al CI
   de `main` ([[Equipo v7]], A7) no tiene test.
4. **Turnos largos desacoplados.** Carencia 2 de
   [[Chat de sesión con Codex y Claude Code]] → «Carencias del equipo
   (PR 1)»: se lanzaron a mano con `setsid nohup` y un monitor; falta decirlo
   en la skill (o que lo haga la herramienta).
5. **La entrada de Luna en ediciones largas.** Carencia 3 de esa nota (3,3 M
   de entrada en dos turnos para cinco ficheros de tests).
6. **Contratos sin decir qué efectos quedan si falla una petición
   posterior.** Carencia 4 de esa nota (el turno del usuario contado dos
   veces con `busy`). *Idea*: un apartado obligatorio en esos contratos.
7. **Firmas copiadas de memoria.** *Idea*: que la skill pida copiarlas del
   código.
8. **Esqueleto sin formatear.** *Idea*: `cargo fmt --all` antes del commit
   del esqueleto, o que titan-team lo compruebe antes de lanzar a Sol.
9. **El evaluador sin la vista previa renderizada.** *Idea*: capturas de la
   previa renderizada en `design/preview/` para el evaluador visual.

También quedó a la vista, al cerrar la 0.8.1, que
`a_server_that_never_stops_writing_still_times_out_and_is_not_waited_twice`
(`crates/titan-team/tests/appserver.rs`) depende del tiempo (tope de 20 s) y
falló una vez con la máquina cargada; pasó al repetirlo.

## Criterios de finalización

- Cada carencia corregida, descartada con su motivo o movida a otra tarea, si
  el usuario retoma la línea del equipo.

## Verificación

<Se rellena al completar.>

## Resultado

<Se rellena al completar.>
