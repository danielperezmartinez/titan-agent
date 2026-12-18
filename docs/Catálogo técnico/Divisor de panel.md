---
Nombre: "Divisor de panel"
Tipo: "Componente UI"
Área: "Interfaz"
Feature: "Base"
Estado: "Vigente"
Ámbito: "Interno"
Fuente: "crates/titan-agent/src/app/splitter.rs"
Entrada pública: "app::splitter::{splitter, SplitHost}; titan_agent::panes::{Pane, Edge, PaneSizes}"
Resumen: "El borde de un panel que cambia su tamaño al arrastrarlo, por cualquiera de los cuatro lados. Cada panel declara nombre, tamaño normal, mínimo, máximo y lo que deja al resto. Doble clic vuelve al tamaño normal. La vista implementa SplitHost y los tamaños se guardan en panes.json de la carpeta de configuración. Primer uso: la columna de proyectos."
Última modificación: "2026-12-16T21:23:22+01:00"
---

# Divisor de panel

Después de descubrir esta pieza en el catálogo, consulta [su implementación](../../crates/titan-agent/src/app/splitter.rs)
como fuente de verdad de su contrato detallado. Los límites y el fichero, con tests, están en `crates/titan-agent/src/panes.rs`, y el arrastre en `app/strip.rs`, que comparte con [[Catálogo técnico/Barra de desplazamiento]]. Aspecto en
[[Decisiones visuales/Barras, divisor, menú contextual y markdown en el campo]].

Desde la 0.10.0 lo usa también el panel de detalle, por su borde izquierdo.
`PaneSizes` guarda además si el usuario lo cerró (`toggle`, `closed`) y dice si
cabe en la ventana (`fits`).
