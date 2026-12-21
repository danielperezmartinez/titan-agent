---
Nombre: Conversación con el aspecto de cada CLI
Estado: Propuesta
Ámbito: Componente
Resumen: 'Cada sesión se reconoce por su CLI: mismas letras, tamaños y colores de titan, pero con los símbolos y la forma de contar la actividad de su terminal. Claude Code sigue como estaba (`❯`, `●`, `⎿`, todos los pasos a la vista). Codex usa `›` y `•`, pliega su actividad en una línea `▸` y, al acabar, el turno entero en «▸ Trabajó 4m 8s».'
Decisión: Estructura y tokens comunes, y un `Look` por CLI con sus símbolos y su manera de plegar la actividad.
Reemplaza: ["[[Conversación con el aspecto de Claude Code]]"]
Reemplazada por: []
Fecha de creación: 2026-12-16T21:30:00+01:00
Última modificación: 2026-12-16T21:30:00+01:00
---

# Conversación con el aspecto de cada CLI

## Contexto

[[Conversación con el aspecto de Claude Code]] pintaba igual los dos agentes. El
2026-12-16 el usuario pide que, según la CLI que haya por debajo, la conversación
tenga algo reconocible de ella, y elige «como su terminal» frente a «solo un
toque» y «réplica completa».

El aspecto de Codex sale de su terminal 0.178.0 real, abierto con una copia de una
conversación y sin hacer inferencia. Traducido al español.

## Decisión

### Común

Ritmo, banda del usuario, markdown, selección, desplazamiento, diffs y peticiones
al usuario siguen como en [[Conversación con el aspecto de Claude Code]]. Los
colores son los de titan, no los de cada CLI.

### Símbolos

| | Claude Code | Codex |
| --- | --- | --- |
| Usuario | `❯` | `›` |
| Agente | `●` | `•` |
| Salida | `⎿` | sangrada, sin símbolo |
| Trabajando | `✻ trabajando…` | `• Trabajando (12s)` |
| Orden | `● Bash(orden)` | `$ orden`, su salida y `✓ • 186ms` o `✗ código 1 • 2.1s` |
| Cambio | `● Edita(fichero)` | `• Editó fichero` |

### Codex

- **Actividad plegada**: entre dos mensajes, `▸ 3 acciones · <la última>`, con
  «falló» si falló. Al pulsar se despliega en su sitio, sangrada.
- **Turno acabado**: lo anterior a la respuesta queda en `▸ Trabajó 4m 8s · 5
  acciones · editó 1 fichero · hace 21 min`. No se pliega un turno que se
  interrumpió, falló o hizo una pregunta.
- **Cambios de ficheros**: a la vista mientras el turno trabaja. El terminal los
  pliega también; aquí no, porque es lo que más se revisa.
- **Lo demás que hace**, con su verbo: «Leyó», «Buscó», «Buscó en la web»,
  «Abrió», «Usó servidor.herramienta(…)», «Lanzó un subagente», «Vio la imagen»,
  «Resumió la conversación»… Su resultado se despliega.
- **Pregunta sin espera**: mientras espera, el bloque `[?]` de siempre; después,
  `? pregunta` y sus opciones con `•`.

## Alternativas consideradas

- **Solo un toque** (símbolos y color): descartada por el usuario.
- **Réplica completa** (paleta, barra y cabecera de cada CLI): descartada; se
  aparta de [[Lenguaje visual heredado de titan-ssh]].

## Consecuencias

- Una CLI nueva es un `Look` nuevo en `crates/titan-agent/src/chat_look.rs`.
- Si una CLI cambia su terminal, lo detecta la revisión periódica de
  [[Tareas/Paridad del chat con cada CLI y su mantenimiento]].
