---
Nombre: Sesiones lanzadas con el entorno de la shell de login
Estado: Hecha
Resumen: 'Las sesiones de Claude Code lanzadas desde titan-agent mostraban varias veces «SessionStart: startup hook failed»: la app se abre desde el menú del escritorio, el daemon hereda ese entorno sin pasar por la shell del usuario y los hooks de los plugins no encuentran `node` (instalado con mise). Al arrancar, el daemon lee una vez el entorno de la shell de login y se relanza con él, como hace VS Code. Versión 0.8.5 (patch).'
Decisiones: 'El usuario pidió el arreglo en la app y no en el entorno del escritorio (2026-12-14), tras el diagnóstico de la sesión «En las sesiones que inicio con claude de…». Se adopta el entorno relanzando el daemon (`exec`) y no con `set_var`, porque el workspace deniega `unsafe_code`; así lo heredan todos los procesos que lanza. Solo lo pide la interfaz (`TITAN_AGENTD_LOGIN_ENV=1`), de modo que un daemon lanzado a mano o por los tests no cambia de entorno.'
Bloqueada: []
Fecha de creación: 2026-12-14T19:50:00+01:00
Última modificación: 2026-12-14T22:00:00+01:00
---

# Sesiones lanzadas con el entorno de la shell de login

## Objetivo

Que una sesión lanzada desde titan-agent arranque como si se abriera en el
terminal del usuario. Hoy el daemon ejecuta `claude` directamente en un PTY,
con el entorno que hereda de la app. Si la app se abrió desde el menú del
escritorio, a ese entorno le falta lo que prepara la shell del usuario (mise,
y con él `node`). Los hooks `SessionStart` de los plugins que ejecutan `node`
fallan y salen en rojo.

## Diseño

- La interfaz lanza el daemon con `TITAN_AGENTD_LOGIN_ENV=1`.
- Al arrancar, antes de crear hilos o sockets, el daemon ejecuta `$SHELL -l -i
  -c` con un guion que imprime `env -0` entre dos marcadores. Lo que impriman
  los ficheros de arranque fuera de los marcadores se descarta.
- Se descartan las variables propias del proceso de la shell (`PWD`, `SHLVL`,
  `TERM`…) y las `TITAN_AGENT*`, que manda quien lanza el daemon.
- El daemon se relanza (`exec`) con los mismos argumentos, ese entorno y
  `TITAN_AGENTD_LOGIN_ENV=adopted`, para no repetirlo. Terminales,
  `claude --bg`, el chat y el resto de procesos lo heredan.
- Si la shell falla, no da los marcadores o tarda más de 5 s, se mata su grupo
  de procesos y el daemon sigue con su entorno, dejando el motivo en su log.
- Solo en Unix. En Windows no hace nada.

Código: `crates/titan-agentd/src/login_env.rs`, la llamada en `main.rs` y el
lanzamiento del daemon en `crates/titan-agent/src/client.rs`.

## Criterios de finalización

- Una sesión de Claude Code lanzada desde la app abierta desde el menú no
  muestra «SessionStart: startup hook failed».
- Tests de la lectura del entorno y del daemon con una shell falsa.
- PR integrada y versión publicada y verificada.

## Verificación

- Local (2026-12-14): `cargo fmt --all --check`, `cargo clippy --workspace
  --all-targets -- -D warnings` y `cargo test --workspace` en verde. Tests
  nuevos: 6 unitarios en `login_env.rs` (marcadores, variables descartadas,
  shell que se cuelga, shell que no informa) y 2 de integración en
  `crates/titan-agentd/tests/login_env.rs`. En estos, una shell falsa es la
  única que pone el `claude` falso en el `PATH`, y el terminal recibe sus
  variables.
- A mano con fish real, con un daemon de debug en un socket temporal: el
  `PATH` del daemon relanzado incluye los shims de mise y el `node` de mise.
- **PR #32** integrada por squash con autorización del usuario: commit
  `344a061` en `main`. `Cambios`, `Verificar`, `Fugas` y `Windows` están en
  verde en la PR, y el CI de `main` sobre ese commit también. GitHub rechazó
  otra vez `--author-email` con el noreply y se integró sin él.
- **Release `v0.8.5`** publicada por «Publicar versión» con autorización del
  usuario (ejecución `49384657876`: Preparar, Linux, Windows y Publicar en
  verde). Verificada:
  - publicada, inmutable y no pre-release, sobre `344a061`, con el tar.gz
    (17,5 MB), el zip (7,9 MB), el manifiesto, su `.minisig` y
    `SHA256SUMS`;
  - `minisign -V` con `packaging/minisign.pub` verifica, con el comentario
    `titan-agent-update format=1 version=0.8.5`;
  - `SHA256SUMS` y los hashes y tamaños del manifiesto coinciden;
  - `gh attestation verify` es correcto para el tar.gz y el zip (firmados por
    `release.yml@refs/heads/main`);
  - las URL `releases/latest/download/…` devuelven esos mismos ficheros;
  - `scripts/probar-instalacion.sh` sobre el tar.gz publicado: correcto.
- Prueba del usuario (2026-12-14) con la app actualizada a la 0.8.5 y abierta
  desde el menú: las sesiones de Claude Code lanzadas desde la app ya no
  muestran «SessionStart: startup hook failed».

## Resultado

El daemon, cuando lo lanza la interfaz, adopta el entorno de la shell de login
del usuario al arrancar y se relanza con él. Las sesiones, terminales y el chat
que lanza encuentran las herramientas que prepara esa shell (mise y su
`node`), y los hooks `SessionStart` de los plugins ya no fallan. Publicado en
la v0.8.5.
