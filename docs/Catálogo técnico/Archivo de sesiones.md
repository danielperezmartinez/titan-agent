---
Nombre: "Archivo de sesiones"
Tipo: "Modelo de datos"
Área: "Núcleo"
Feature: "Sesiones"
Estado: "Vigente"
Ámbito: "Compartido"
Fuente: "crates/titan-agent-core/src/archive.rs"
Entrada pública: "titan_agent_core::archive::{ArchivedSession, parse_archive, render_archive, settle_archive, ARCHIVE_FILE}"
Resumen: "Lista de sesiones archivadas desde titan-agent (archived.json v1, en la carpeta de ajustes) y su cruce con lo que listan las CLI: settle_archive oculta las recién archivadas durante un margen corto y da por recuperadas las que vuelven a salir después. Funciones puras, sin E/S; quien habla con las CLI es hub/archive.rs del daemon."
Última modificación: "2026-12-16T21:23:22+01:00"
---

# Archivo de sesiones

Después de descubrir esta pieza en el catálogo, consulta [su implementación](../../crates/titan-agent-core/src/archive.rs)
como fuente de verdad de su contrato detallado. Decisión en
[[Decisiones/ADR-0021 Archivar sesiones por la vía de cada CLI]]. Tests: en el
mismo fichero y, de punta a punta, `crates/titan-agentd/tests/archive.rs`.
