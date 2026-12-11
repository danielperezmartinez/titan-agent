---
Nombre: Cerrar la línea del equipo antes de la pausa
Estado: Hecha
Resumen: 'PR pequeña de titan-team (0.8.1) antes de dejar en pausa la línea del equipo (2026-12-11): `bin/team pin` ejecuta `check` con el binario fijado, y la comprobación `build` obligatoria tras el turno de Sol pasa a ser el clippy del CI. El resto de carencias queda sin hacer en [[Carencias pendientes del equipo]].'
Decisiones: 'Encargo de la sesión de control del 2026-12-11: el usuario deja en pausa titan-team y centra titan-agent en organizar proyectos con cualquier CLI. Versión 0.8.1 (patch, la siguiente libre). Hecha a mano, sin el equipo.'
Bloqueada: []
Fecha de creación: 2026-12-11T09:45:00+01:00
Última modificación: 2026-12-11T10:10:00+01:00
---

# Cerrar la línea del equipo antes de la pausa

## Objetivo

El 2026-12-11 el usuario deja **en pausa la línea del equipo** (titan-team, la
skill `equipo` y la configuración de [[Equipo v7]], con los turnos por el
app-server de la 0.8.0, [[Decisiones/ADR-0013 Turnos de titan-team por el app-server de Codex|ADR-0013]]).
titan-agent se centra en organizar proyectos como Claude Code Desktop, pero con
cualquier CLI. Antes de pausarla se cierran dos carencias baratas; el resto
queda anotado, sin hacer, en [[Carencias pendientes del equipo]].

La herramienta sigue funcionando y sus tests siguen en el CI: «en pausa»
significa que no se desarrolla ni se usa para las tareas nuevas mientras el
usuario no la retome.

## Cambios (0.8.1)

1. **`bin/team pin` comprueba `team.toml`.** Tras fijar el binario ejecuta
   `titan-team check` con él, desde la raíz del checkout. Si el binario fijado
   no acepta `.agents/team.toml` (p. ej. claves nuevas que su versión no
   conoce), lo dice y sale con 1; el binario queda fijado. Antes, el fallo
   salía en el primer `ask`, no al fijar.
2. **La comprobación `build` es el clippy del CI.** `project.build_cmd` pasa
   de `cargo test --workspace --no-run` a `cargo clippy --workspace
   --all-targets -- -D warnings`: lo que deja Sol en su turno pasa también los
   lints del CI (carencia 1 de [[Chat de sesión con Codex y Claude Code]] →
   «Carencias del equipo (PR 1)»). El esqueleto del director debe pasarlo
   antes de lanzar a Sol; la skill y el prompt de Sol lo dicen.

## Criterios de finalización

- `bin/team pin` ejecuta `check` y sale con 1 si falla, con test.
- `build_cmd` de `.agents/team.toml` es el clippy del CI, con test.
- Nota de pausa y carencias pendientes en la bóveda.
- PR integrada con los checks en verde.

## Verificación

En local (worktree `equipo-cierre`): `cargo fmt --all --check`, `cargo clippy
--workspace --all-targets -- -D warnings` y `cargo test --workspace` en verde.
Tests nuevos: `bin_team_pin_checks_team_toml_with_the_pinned_tool`
(`crates/titan-team/tests/cli.rs`) y `this_repos_build_check_is_the_ci_clippy`
(`crates/titan-team/src/config/tests.rs`).

PR #26 integrada con squash en `main` (`c6e2468`), con los checks `Cambios`,
`Fugas`, `Verificar` y `Windows` en verde; gitleaks pasó en cada commit y
push. Sin versión publicada: «Publicar versión» de la 0.8.1 no se lanzó.

## Resultado

`bin/team pin` comprueba `team.toml` con el binario fijado y la comprobación
`build` del equipo es el clippy del CI. La línea del equipo queda en pausa;
lo que falta está en [[Carencias pendientes del equipo]].
