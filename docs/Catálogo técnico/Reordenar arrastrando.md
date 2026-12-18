---
Nombre: "Reordenar arrastrando"
Tipo: "Componente UI"
Área: "Interfaz"
Feature: "Base"
Estado: "Vigente"
Ámbito: "Interno"
Fuente: "crates/titan-agent/src/app/reorder.rs"
Entrada pública: "app::reorder::{Reorder, ReorderHost, Dragged, handle, item, area}; titan_agent::reorder::{side, slot, landing, Slot, Move}"
Resumen: "Reordenar una lista vertical arrastrando, para cualquier vista. La vista guarda un Reorder e implementa ReorderHost; handle marca lo que se agarra, item cada elemento entero (dibuja la línea de destino y atenúa el origen) y area el contenedor con desplazamiento, que entrega la clave y el hueco al soltar. landing lo convierte en «poner X antes de Y» sobre la lista completa, también con un filtro puesto. Cada lista tiene un nombre y no acepta elementos de otra. Solo listas verticales. Primer uso: los proyectos del árbol (app/nav.rs)."
Última modificación: "2026-12-16T16:24:47+01:00"
---

# Reordenar arrastrando

Después de descubrir esta pieza en el catálogo, consulta [su implementación](../../crates/titan-agent/src/app/reorder.rs)
como fuente de verdad de su contrato detallado; las reglas, sin ventana y con
sus tests, están en `crates/titan-agent/src/reorder.rs`. Aspecto en
[[Decisiones visuales/Proyectos en orden manual y borrador sin comando]].
