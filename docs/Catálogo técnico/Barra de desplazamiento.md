---
Nombre: "Barra de desplazamiento"
Tipo: "Componente UI"
Área: "Interfaz"
Feature: "Base"
Estado: "Vigente"
Ámbito: "Interno"
Fuente: "crates/titan-agent/src/app/scrollbar.rs"
Entrada pública: "app::scrollbar::scrollbar(id, &ScrollHandle)"
Resumen: "Barra vertical para cualquier contenedor con ScrollHandle. Se pone junto a él, dentro de un padre relative, y solo aparece si algo no cabe. Se arrastra, y un clic en la pista lleva allí. Deja pasar la rueda. Primeros usos: el árbol y la conversación."
Última modificación: "2026-12-16T18:16:25+01:00"
---

# Barra de desplazamiento

Después de descubrir esta pieza en el catálogo, consulta [su implementación](../../crates/titan-agent/src/app/scrollbar.rs)
como fuente de verdad de su contrato detallado. La geometría, con tests, está en `crates/titan-agent/src/scrollbar.rs`, y el arrastre en `app/strip.rs`, que comparte con [[Catálogo técnico/Divisor de panel]]. Aspecto en
[[Decisiones visuales/Barras, divisor, menú contextual y markdown en el campo]].
