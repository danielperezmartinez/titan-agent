---
Nombre: Versión 0.11.0 - Historial y ventana estrecha
Estado: En curso
Resumen: 'Una sola PR con el historial de sesiones por proyecto (PR #37) y la ventana estrecha para el móvil (PR #38). Reúne también lo que el usuario tiene pendiente de probar y aceptar, para hacerlo en las próximas sesiones.'
Decisiones: 'El usuario fija la versión 0.11.0 el 2026-12-31. Las decisiones en Propuesta se integran sin aceptar: las prueba, corrige y acepta después.'
Bloqueada: []
Fecha de creación: 2026-12-31T08:41:37+01:00
Última modificación: 2026-12-31T08:41:37+01:00
---

# Versión 0.11.0 - Historial y ventana estrecha

## Objetivo

Llevar a `main` el trabajo terminado que seguía en ramas, sin esperar a las
pruebas del usuario:

- [[Historial de sesiones por proyecto]].
- [[Fase 4 - Interfaz adaptable para usarla desde el móvil]].
- La previa `design/preview/Proyectos.dc.html` de la 0.7.0, que solo estaba en la
  rama `feat/v0.7-proyectos`.
- Los tests de `login_env.rs` fallaban a veces con «Text file busy»: otro test
  heredaba abierto el script que iban a ejecutar. Ahora lo escribe otro proceso.

## Criterios de finalización

- PR integrada con `Cambios`, `Verificar`, `Fugas` y `Windows` en verde.
- Release v0.11.0 publicada y verificada, cuando el usuario la autorice.

## Pendiente de probar y aceptar

Decisiones en `Propuesta`:

- [ ] [[ADR-0022 Imágenes adjuntas por la vía de cada CLI]] y
  [[Imágenes en el campo y en el mensaje]] (publicadas en la 0.10.0).
- [ ] [[Conversación con el aspecto de cada CLI]] (publicada en la 0.10.0).
- [ ] [[ADR-0025 Historial de sesiones con la lista completa de cada CLI]] y
  [[Historial en el resumen del proyecto]].
- [ ] [[ADR-0026 Frontera con titan-ssh en el uso desde el móvil]] y
  [[Ventana estrecha con pestañas abajo y bandeja de peticiones]]. Antes hay que
  confirmar cuatro valores: umbral de 700 px, Enter como salto de línea en el
  editor, texto del chat a 15/22 px y equipos de todos los proyectos.

Pruebas a mano más antiguas:

- [ ] [[Acentos y teclas muertas en el terminal integrado]].
- [ ] [[Abrir los hilos del equipo en solo lectura desde la app]].

## Verificación

- El código de `crates/` es el mismo que el de la canary (build 15), salvo el
  arreglo de los tests de `login_env.rs`.
- En local, el 2026-12-31: `cargo fmt --all --check`, `cargo clippy --workspace
  --all-targets -- -D warnings` y los 407 tests del workspace en verde.

## Resultado
