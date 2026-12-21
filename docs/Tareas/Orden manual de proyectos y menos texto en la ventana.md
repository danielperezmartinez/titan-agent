---
Nombre: Orden manual de proyectos y menos texto en la ventana
Estado: Hecha
Resumen: 'Cuatro ajustes pedidos al usar la 0.9.0: los proyectos dejan de moverse por actividad y se reordenan arrastrando (con un componente reutilizable), se quita la leyenda, se quita el comando del borrador y los botones de esfuerzo y permisos muestran solo su valor.'
Decisiones: 'ADR-0016 (sin comando en el borrador), ADR-0017 (orden manual en el daemon) y la decisión visual «Proyectos en orden manual y borrador sin comando».'
Bloqueada: []
Fecha de creación: 2026-12-16T16:24:47+01:00
Última modificación: 2026-12-21T09:15:34+01:00
---

# Orden manual de proyectos y menos texto en la ventana

## Objetivo

Que la ventana no se mueva sola ni repita lo que ya se ve. Decisiones:
[[Decisiones/ADR-0016 Lanzar sesiones sin mostrar el comando|ADR-0016]],
[[Decisiones/ADR-0017 Orden manual de los proyectos importados|ADR-0017]] y
[[Decisiones visuales/Proyectos en orden manual y borrador sin comando]].

## Criterios de finalización

- La actividad no cambia el orden de los proyectos.
- Arrastrar un proyecto lo cambia de sitio, y el orden sobrevive a un reinicio.
- El arrastre es una pieza reutilizable, en el catálogo.
- No hay leyenda; los avisos de una fuente que falla se conservan.
- El borrador no muestra el comando.
- Los botones de esfuerzo y permisos muestran solo el valor.

## Verificación

En local, en la rama `feat/reordenar-proyectos`: `cargo fmt`, clippy y los tests
del workspace en verde, con tests nuevos del orden (núcleo, daemon y reglas del
arrastre). En la ventana real con el kit de demo: escenas `arrastrar`,
`arrastrado` y `nueva`, y Escape a medio arrastre. El desplazamiento automático
en los bordes no se ha probado en la ventana.

Pendiente: acordar la versión, PR y CI.

Probado por el usuario en la canary. PR #34 integrada con squash en `main` el 2026-12-21 (commit `7353c51`), con `Cambios`, `Verificar`, `Fugas` y Windows en verde. Release v0.10.0 publicada por el workflow «Publicar versión» (ejecución 50756797520, en verde), con la etiqueta en ese commit; verificados la firma minisign del manifiesto con la clave del repo y los SHA-256 de los artefactos.

## Resultado

Proyectos en orden manual por arrastre, sin leyenda y borrador sin comando, publicados en la 0.10.0.
