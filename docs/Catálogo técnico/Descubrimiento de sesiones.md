---
Nombre: "Descubrimiento de sesiones"
Tipo: "Servicio"
Área: "Núcleo"
Feature: "Sesiones"
Estado: "Vigente"
Ámbito: "Interno"
Fuente: "crates/titan-agent-core/src/discovery.rs"
Entrada pública: "titan_agent_core::discovery::{parse_claude_agents, codex_session, link_sessions, last_model_in_transcript}; titan_agent_core::facts::{transcript_facts, codex_context, ContextUse, tokens}; titan_agent_core::project::{project_root, project_name, team_worktree, tilde}"
Resumen: "Traduce lo que dicen los CLI oficiales a Session: la salida de claude agents --json, los Thread de codex app-server y la cola de un transcript de Claude (modelo). facts::transcript_facts saca de esa cola también el esfuerzo, los permisos y el contexto usado, y facts::codex_context el de una notificación de Codex. link_sessions quita duplicados, anida por parentThreadId y por worktree del equipo (.agents/worktrees/<encargo> bajo la carpeta del director) y rellena el rol. project agrupa por proyecto plegando los worktrees. Funciones puras, sin E/S."
Última modificación: "2026-12-16T21:23:22+01:00"
---

# Descubrimiento de sesiones

Después de descubrir esta pieza en el catálogo, consulta [su implementación](../../crates/titan-agent-core/src/discovery.rs)
como fuente de verdad de su contrato detallado. Mapeo de estados y reglas de
anidado en [[Decisiones/ADR-0009 Descubrimiento de sesiones y jerarquía lanzada por]].
Tests: `crates/titan-agent-core/tests/discovery.rs` (datos inventados).
