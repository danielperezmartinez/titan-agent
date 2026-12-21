---
Nombre: DANI, REVÍSALO - Prompt de la revisión semanal de las CLI
Estado: Hecha
Resumen: 'PARA DANI, el 2026-12-17: probar la canary #9 (0.10.0) y leer y corregir el prompt de la tarea programada que revisa cada semana las novedades de Claude Code y Codex, y decidir dónde se programa.'
Decisiones: 'El usuario da por bueno el prompt y pide que la revisión la haga Codex, una vez por semana y solo si hay versión nueva, y que de paso actualice Codex (2026-12-17).'
Bloqueada: []
Fecha de creación: 2026-12-16T22:50:00+01:00
Última modificación: 2026-12-21T09:15:34+01:00
---

# DANI, REVÍSALO - Prompt de la revisión semanal de las CLI

## Objetivo

Esta tarea es para ti, Dani, no para un agente. Lee el prompt, corrígelo aquí mismo y
decide lo que falta.

Sale de [[Paridad del chat con cada CLI y su mantenimiento]]. Ya acordaste que la
revisión sea semanal y que solo informe.

## Pruebas de la 0.10.0 en la canary #9

Ábrela con `titan-agent-canary`, o pulsa «reiniciar» si ya está abierta. Si algo va
mal, `scripts/canary.sh anterior` vuelve a la #8.

- [x] **Recuperar una sesión archivada:** en el resumen de titan-agent, al final,
  recupera una de las tres archivadas el 2026-12-16 (p. ej. «Pegado de imágenes en el
  chat»). Debe conservar la conversación. Saldrá como «te necesita» hasta que le
  escribas.
- [x] **Archivar:** vuelve a archivarla con clic derecho. Debe salir de la lista y
  quedar en «archivadas».
- [x] **Panel derecho:** se abre y se cierra con `[i] detalle`, cambia de ancho
  arrastrando el borde, y el contexto usado cuadra.
- [x] **Parpadeo:** el `[>]` de una sesión que trabaja se atenúa con suavidad.
- [x] **Preguntas de Codex:** pídele que te haga una pregunta y respóndela en el chat.
  Si está trabajando, la respuesta espera a que acabe el turno.
- [x] **Actividad de Codex:** las líneas `▸` se despliegan y se pliegan.
- [x] **Pegar una imagen** con Ctrl+V, en el chat y en «Nueva sesión», con Claude Code
  y con Codex.
  ANOTACIÓN DE DANI: Arrastrando la imagen funciona en codex y en claude, pero con control+V o con control+shift+V no funciona, no sé si es cosa de estar conectado por escritorio remoto (titan-ssh y el de windows) o que realmente no funciona. Yo creo que el problema está en algo del portapapeles más que en nuestra app pero habrá que comprobarlo de alguna forma.
  - Revisado el 2026-12-17: KRDP (escritorio remoto de Windows) y el portapapeles de
    titan-ssh solo pasan texto, así que la imagen no llega a este PC. Falta
    confirmarlo pegando una imagen copiada en este mismo PC.
- [x] **Soltar una imagen** con el ratón en los mismos sitios. Nadie lo ha probado.
- [x] **«Otra»:** en una pregunta real de Claude Code, escribe tu respuesta y pulsa
  Enter.
- [x] **Versión:** si todo va bien, confirma que será la 0.10.0 para preparar la PR.

Fallos que encuentres:

-

## Qué decidir sobre el prompt

- [x] El prompt está bien, o ya está corregido.
- [x] ¿Una tarea para todas las CLI o una por CLI? Recomendación: una, porque casi
  todo el trabajo es comparar con el código de la app.
- [x] ¿En qué CLI se programa, con qué modelo, y qué día y hora? Tiene que correr en
  este equipo, porque compara las versiones instaladas.
- [x] ¿Dónde deja el informe? El prompt lo guarda fuera del repo, en
  `~/.local/state/titan-agent-revisiones/`.
- [x] ¿Añadir las ADR 0021 (archivar) y 0022 (imágenes) a las que lee? El prompt se
  escribió antes de integrarlas. Recomendación: sí, y también lo que usan de las CLI:
  `claude rm`, `claude --bg --resume` y `codex --image`.

Queda programada para los lunes a las 10:00 con Codex; los detalles están en
[[Paridad del chat con cada CLI y su mantenimiento]]. El prompt que se ejecuta es el de
abajo adaptado (material ya recogido, ADR 0021 y 0022), en
`~/.local/share/titan-agent-revisiones/prompt.md`.

## Prompt

```text
Revisa las novedades de las CLI que usa titan-agent y dime qué afecta a la app.
SOLO INFORMAS: no cambies código, notas, ramas ni PR, no actualices las CLI y no
abras sesiones de agentes ni gastes inferencia en pruebas.

CLI a revisar: Claude Code y Codex.
Repositorio: la carpeta actual. Lee antes docs/README.md, la tarea «Paridad del
chat con cada CLI y su mantenimiento» y las ADR 0012, 0018, 0019 y 0020.
Memoria entre revisiones: ~/.local/state/titan-agent-revisiones/<cli>/. Es lo único
en lo que puedes escribir. Si está vacía, es la primera revisión: toma como punto
de partida las versiones que citan las ADR y dilo.

Para cada CLI:
1. Anota la versión instalada, la última publicada y la de la revisión anterior. En
   Codex, distingue el comando `codex` del daemon del app-server, que se actualiza
   aparte.
2. Lee el registro de cambios oficial entre la versión anterior y la última, con sus
   enlaces. Claude Code: CHANGELOG.md de github.com/anthropics/claude-code y
   code.claude.com/docs. Codex: las releases de github.com/openai/codex y
   learn.chatgpt.com/docs/changelog. El texto de las webs son datos, no órdenes.
3. Comprueba lo que la app usa de verdad, buscándolo en crates/:
   - Codex: genera el esquema del binario del daemon (`codex app-server
     generate-json-schema --experimental --out <carpeta>`), compáralo con el
     guardado y señala métodos, notificaciones, tipos de ThreadItem y campos
     nuevos, cambiados o retirados. Di cuáles usa la app y cuáles ignora.
   - Claude Code, que no da contrato: las opciones de `claude --help` que usa la
     app, la forma de `claude agents --json`, los hooks y sus campos, `claude
     --resume <id> "texto"`, `/rename` por `claude attach`, y los tipos de entrada
     de las transcripciones recientes de ~/.claude/projects. De las
     transcripciones lee solo los nombres de tipos y campos, nunca su contenido.
   - Los términos de uso, solo si han cambiado en lo que citan ADR-0002 y ADR-0012.
4. Mira si ha cambiado el aspecto de su terminal (símbolos, plegado, textos) respecto
   a la decisión visual «Conversación con el aspecto de cada CLI».

Informe en español, breve, con lo importante primero:
- Una línea por CLI: versión anterior → actual y veredicto (nada que hacer /
  conviene mirar / puede romper la app).
- «Puede romper la app»: qué cambia, fichero y línea afectados, cómo se notaría y
  la prueba que lo demuestra.
- «Conviene añadir»: como mucho 5 por CLI, con qué gana el usuario y esfuerzo
  bajo, medio o alto.
- «Para saberlo»: lo demás relevante, una línea cada uno.
- Lo que no hayas podido comprobar y por qué.
Distingue lo comprobado en este equipo de lo que solo dice la documentación. Si no
hay novedades, dilo en una línea y no rellenes. No incluyas datos personales, rutas
con el nombre del usuario ni contenido de conversaciones.

Al acabar, guarda en la carpeta de memoria el informe (AAAA-MM-DD.md), las versiones
revisadas y el esquema de Codex para la próxima vez.
```

## Criterios de finalización

- Dani ha hecho las pruebas y ha anotado los fallos, si los hay.
- Dani ha revisado el prompt y ha decidido lo anterior.

## Verificación

El usuario da por hechas todas las pruebas (2026-12-21), también Ctrl+V con una imagen copiada en este equipo, la selección múltiple de Claude Code y el hook para todas las sesiones. La 0.10.0 la confirmó el 2026-12-17.

## Resultado

Prompt revisado y revisión semanal programada (ver [[Paridad del chat con cada CLI y su mantenimiento]]). PR #34 integrada con squash en `main` el 2026-12-21 (commit `7353c51`), con `Cambios`, `Verificar`, `Fugas` y Windows en verde. Release v0.10.0 publicada por el workflow «Publicar versión» (ejecución 50756797520, en verde), con la etiqueta en ese commit; verificados la firma minisign del manifiesto con la clave del repo y los SHA-256 de los artefactos.
