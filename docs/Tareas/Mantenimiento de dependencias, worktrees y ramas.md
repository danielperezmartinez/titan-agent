---
Nombre: Mantenimiento de dependencias, worktrees y ramas
Estado: Hecha
Resumen: 'Ronda de mantenimiento de diciembre de 2026: las 8 PR abiertas de Dependabot reunidas en una sola PR con versión 0.8.2 (las de Dependabot fallaban en `Verificar` solo porque no suben la versión), y limpieza de los worktrees y ramas locales ya integrados.'
Decisiones: 'Una PR conjunta en vez de integrar las de Dependabot una a una (8 subidas de versión con un rebase cada una); se añaden `download-artifact` v8 (pareja de `upload-artifact` v7), `upload-pages-artifact` v5 y `deploy-pages` v5. Se conservan las ramas `feat/chat-sesion` y `feat/v0.7-proyectos` (fuente de las previas `Conversacion.dc.html` y `Proyectos.dc.html`, que no están en `main`) y las `experimento/*`.'
Bloqueada: []
Fecha de creación: 2026-12-11T10:00:00+01:00
Última modificación: 2026-12-13T13:45:00+01:00
---

# Mantenimiento de dependencias, worktrees y ramas

## Objetivo

Poner al día las dependencias que propone Dependabot sin romper la regla de
versión de [[README#Publicación]], y quitar los worktrees y ramas locales de
rondas ya integradas.

## Criterios de finalización

- PR conjunta integrada con `Cambios`, `Verificar`, `Fugas` y `Windows` en
  verde, y las PR de Dependabot cerradas.
- Worktrees y ramas integrados eliminados; los datos ignorados por git que
  deban conservarse, copiados fuera del repo antes de quitarlos.

## Dependencias

| Dependencia | Cambio | Riesgo revisado |
| --- | --- | --- |
| `sha2` | 0.10.9 → 0.11.3 | Solo se usa `digest`/`update`/`finalize` como `&[u8]`; la 0.10 sigue entrando por otras dependencias |
| `base64` | 0.22.1 → 0.23.1 | Solo `STANDARD.encode/decode` |
| `toml` | 1.2.1 → 1.2.3 | Parche |
| `actions/checkout` | v4 → v7 | Node 24; v7 bloquea forks en `pull_request_target`, que no se usa |
| `actions/cache` | v4 → v6 | Node 24, ESM |
| `actions/upload-artifact` / `download-artifact` | v4 → v7 / v8 | Node 24; v8 falla si el hash no coincide |
| `actions/attest-build-provenance` | v2 → v4 | Ahora envuelve a `actions/attest` |
| `actions/configure-pages`, `upload-pages-artifact`, `deploy-pages` | v5→v6, v4→v5, v4→v5 | Node 24 |

Todas piden runner ≥ 2.327.1 (los de GitHub van por la 2.338). Los cambios en
`release.yml` y `pages.yml` solo se comprueban del todo en la próxima ejecución
de «Publicar versión» y de `Pages`.

## Worktrees y ramas

Quitados el 2026-12-11 (todo su trabajo estaba en `origin`, en `main` o en la
cabeza de su PR): `chat-sesion`, `equipo-v5`, `equipo-v6`, `equipo-v7`,
`v052`, `v06` y `v07`, con sus worktrees anidados, y 25 ramas locales de esas
rondas. Los `.agents/state` y `.previa` se copiaron antes a la carpeta local
de datos del experimento (fuera del repo). El único commit sin subir (el
registro de la PR #11 y la release v0.6.0, en
[[Versión 0.6.0 - Instalador y actualización automática]]) se llevó a `main`.

Se quedan, por estar en uso: `adr-distribucion`, `fase-3-equipo-v4` (un daemon
de desarrollo sigue corriendo desde su build) y `v05-equipo-v4`.

## Verificación

- En local, con las tres dependencias de Cargo: `cargo test`, `cargo clippy
  --all-targets -D warnings` y `cargo fmt --check` de `titan-agent-core`,
  `titan-agentd` y `titan-team` en verde.
- PR #25 integrada por squash con autorización del usuario: commit
  `f13cc74` en `main`, versión 0.8.2 (la #26 se había quedado la 0.8.1).
  `Cambios`, `Verificar`, `Fugas` y `Windows` en verde en la PR y `CI` en
  verde en `main`. GitHub volvió a rechazar `--author-email` con el noreply.
- Cerradas las PR de Dependabot #2, #3, #17, #18, #19, #20, #23 y #24.
- **`Pages` falló** en `f13cc74` (ejecución `48757958060`):
  `upload-pages-artifact@v5` subió el artefacto `github-pages`, pero
  `deploy-pages@v5` no lo encontró («Fetching artifact metadata failed» /
  «No artifacts named "github-pages"»). El sitio sigue sirviendo el
  despliegue del 2026-11-16, con el mismo contenido.
- Relanzada con autorización del usuario el 2026-12-13: el segundo intento
  de esa ejecución terminó en verde, con el despliegue `github-pages` sobre
  `f13cc74` y la página respondiendo 200. El fallo fue pasajero; las acciones
  v5 de Pages se quedan.

## Resultado

Dependencias actualizadas en 0.8.2, `Pages` desplegado con las acciones nuevas
y limpieza de worktrees y ramas hecha.
