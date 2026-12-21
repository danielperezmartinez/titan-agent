---
Nombre: "Menú contextual"
Tipo: "Componente UI"
Área: "Interfaz"
Feature: "Base"
Estado: "Vigente"
Ámbito: "Interno"
Fuente: "crates/titan-agent/src/app/context_menu.rs"
Entrada pública: "MainView::open_context_menu(at, title, Vec<ContextAction>); ContextAction::{new, hint, danger}"
Resumen: "Menú de clic derecho para cualquier cosa de la ventana. Quien lo abre da un título y sus acciones; la ventana lo pinta encima de todo, junto al puntero y sin salirse. Flechas y Enter, y se cierra con Escape o un clic fuera. Las acciones que quitan algo van aparte y en rojo. Primeros usos: sesiones y proyectos del árbol."
Última modificación: "2026-12-16T21:23:22+01:00"
---

# Menú contextual

Después de descubrir esta pieza en el catálogo, consulta [su implementación](../../crates/titan-agent/src/app/context_menu.rs)
como fuente de verdad de su contrato detallado. Lo que ofrece el árbol está en `app/tree_menus.rs`, y el renombrado en la fila en `app/rename.rs`. Aspecto en
[[Decisiones visuales/Barras, divisor, menú contextual y markdown en el campo]].

`context_menu_note` pone un aviso bajo el título del menú recién abierto: lo usa
la confirmación de archivar
([[Decisiones/ADR-0021 Archivar sesiones por la vía de cada CLI]]).
