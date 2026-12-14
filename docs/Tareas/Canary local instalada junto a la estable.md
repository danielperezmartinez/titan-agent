---
Nombre: Canary local instalada junto a la estable
Estado: En curso
Resumen: 'Implementar ADR-0015. Se trata de una segunda app, titan-agent canary, instalada en el PC del usuario y actualizada en local con scripts/canary.sh, sin PR ni release, para iterar rápido. Varias sesiones, seguidas o en paralelo, juntan sus commits en la rama local canary. Cuando todo está listo, una sola PR lleva los cambios a la estable. La propia infraestructura llega a main por la PR de la versión 0.9.0.'
Decisiones: '[[Decisiones/ADR-0015 Canary local instalada junto a la estable]]. Versión 0.9.0 (minor), propuesta y aceptada por el usuario el 2026-12-14 («me parece bien»). Las sesiones en paralelo son un requisito deseable del usuario y se cumple. Se reinicia con el aviso de la cabecera y no automáticamente, para que una publicación de otra sesión no cierre la app a mitad de una prueba. La configuración se copia de la estable solo en el primer arranque; el botón para volver a copiarla queda para más adelante, si se echa de menos.'
Bloqueada: []
Fecha de creación: 2026-12-14T22:30:00+01:00
Última modificación: 2026-12-14T22:30:00+01:00
---

# Canary local instalada junto a la estable

## Objetivo

Reducir el tiempo entre pedir un cambio y verlo en la app real. Lo fija
[[Decisiones/ADR-0015 Canary local instalada junto a la estable|ADR-0015]]:
una canary instalada junto a la estable que se actualiza desde el PC del
usuario. Las sesiones publican en ella sin PR, y la estable recibe todo de
una vez con una PR y su versión.

## Criterios de finalización

- La estable no cambia: sin `TITAN_AGENT_CHANNEL`, los nombres de carpetas,
  socket, id de aplicación y órdenes son los de siempre, y los tests del CI
  pasan.
- `scripts/canary.sh publicar` lleva los commits de una sesión a `canary`, la
  compila con el perfil `canary` en la carpeta compartida y la instala como
  `builds/<n>` en la carpeta de la canary.
- Dos sesiones pueden publicar en paralelo: la segunda espera al cerrojo y su
  build incluye lo de las dos. Un conflicto se cancela sin tocar `canary`.
- Una build que no compila deja `canary` como estaba.
- La canary abierta muestra `[^] #n · <commit> · reiniciar` al instalarse una
  build nueva y se reinicia en ella. La cabecera muestra la build que corre.
- La canary arranca la primera vez con los proyectos importados y los valores
  por defecto de la estable.
- PR de la 0.9.0 integrada con los checks en verde, release publicada y
  verificada. Después, `scripts/canary.sh sincronizar` deja `canary` sobre
  main.

## Verificación

En curso. Hecho hasta ahora en la rama `feat/canary-local`:

- `cargo fmt`, `cargo clippy --workspace --all-targets -D warnings` y
  `cargo test --workspace` en verde, en local. Un test ajeno,
  `login_env::tests::capture_gives_up_on_a_shell_that_hangs`, falló una vez
  con «Text file busy» (carrera al ejecutar un fichero recién escrito con
  los tests en paralelo) y pasó al repetirlo tres veces.
- Hooks de gitleaks en verde en el commit.

## Resultado

Pendiente.
