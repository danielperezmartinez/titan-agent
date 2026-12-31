---
Nombre: Versión 0.11.1 - Dependencias
Estado: Hecha
Resumen: 'Las 5 PR abiertas de Dependabot reunidas en una sola con versión 0.11.1, como en la 0.8.2. El único cambio de fondo es ureq 3.6, que pasa el cifrado de ring a aws-lc-rs.'
Decisiones: 'Una PR conjunta y versión 0.11.1, pedidas por el usuario el 2026-12-31. Se acepta el proveedor por defecto de ureq (aws-lc-rs) en vez de mantener ring con código y una dependencia propios.'
Bloqueada: []
Fecha de creación: 2026-12-31T09:28:27+01:00
Última modificación: 2026-12-31T10:04:46+01:00
---

# Versión 0.11.1 - Dependencias

## Objetivo

Poner al día las dependencias que propone Dependabot (#29, #30, #31, #35 y #36).
Sus PR fallan en `Verificar` porque no suben la versión del proyecto. Sigue a
[[Mantenimiento de dependencias, worktrees y ramas]].

| Dependencia | Cambio | Riesgo revisado |
| --- | --- | --- |
| `serde` | 1.0.229 → 1.0.230 | Parche |
| `serde_json` | 1.0.154 → 1.0.158 | Parche |
| `tar` | 0.4.46 → 0.4.47 | Parche |
| `minisign-verify` | 0.3.0 → 0.3.2 | Verifica la firma de las actualizaciones: comprobado con la release real |
| `ureq` | 3.5.2 → 3.6.1 | Cambia `ring` por `aws-lc-rs` (código en C). Compila sin CMake en Linux. Es el HTTP del actualizador: comprobado con la release real |

## Criterios de finalización

- PR integrada con `Cambios`, `Verificar`, `Fugas` y `Windows` en verde, y las de
  Dependabot cerradas.
- Release v0.11.1 publicada y verificada.

## Verificación

- En local, el 2026-12-31: `cargo fmt --all --check`, `cargo clippy --workspace
  --all-targets -- -D warnings` y los 407 tests del workspace en verde.
- Prueba temporal, sin subir: el código del actualizador, con estas versiones,
  descargó la v0.11.0 de GitHub por HTTPS y verificó la firma del manifiesto y el
  tamaño y el SHA-256 de los artefactos de Linux y Windows.
- PR #40 integrada con squash en `main` el 2026-12-31 (commit `2c03637`), con
  `Cambios`, `Verificar`, `Fugas` y `Windows` en verde en la PR y en `main`.
- Release v0.11.1 publicada por el workflow «Publicar versión» (ejecución
  52934608038, en verde), con la etiqueta en ese commit; verificados la firma
  minisign del manifiesto con la clave del repo y los SHA-256 de los artefactos.

## Resultado

Las cinco dependencias, al día en la 0.11.1, y las PR de Dependabot cerradas.
