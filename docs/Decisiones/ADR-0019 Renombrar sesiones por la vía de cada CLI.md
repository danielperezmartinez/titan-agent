---
Nombre: Renombrar sesiones por la vía de cada CLI
Número: 19
Estado: Propuesta
Resumen: 'La app renombra una sesión pidiéndoselo a su CLI, que guarda el nombre: `/rename` en Claude Code y `thread/name/set` en Codex. Con una sesión de Claude Code en marcha, el daemon teclea el comando en un `claude attach` propio, una excepción a ADR-0018, donde Esc era la única tecla que se mandaba.'
Decisión: Renombrar con `/rename` o `thread/name/set`; en una sesión de Claude Code en marcha, tecleándolo en un `claude attach` propio.
Consecuencias: El nombre es el mismo en la app y en el terminal. Un borrador a medio escribir en el terminal de esa sesión se quita del campo. Depende de cómo pinta Claude Code su terminal.
Reemplaza: []
Reemplazada por: []
Fecha de creación: 2026-12-16T18:17:00+01:00
Última modificación: 2026-12-16T18:17:00+01:00
---

# ADR-0019 · Renombrar sesiones por la vía de cada CLI

Precisa [[ADR-0018 Chat de Claude Code durante toda la sesión|ADR-0018]] en un
punto: además de Esc, por `claude attach` se puede teclear `/rename <nombre>`.

## Contexto

El 2026-12-16 el usuario pide renombrar desde la app, porque tenía que ir al
terminal. Comprobado con Claude Code 2.1.348 y sesiones de prueba:

| Sesión | Vía | Resultado |
| --- | --- | --- |
| En marcha | `claude --resume <id> "/rename X"` | La CLI lo rechaza |
| En marcha | `claude --bg --resume <id>` | Crea una copia de la sesión |
| En marcha | `/rename X` en `claude attach` | Cambia el nombre, también a mitad de turno |
| Sin proceso | `claude --bg --resume <id> -- "/rename X"` | La despierta y cambia el nombre |

`/rename` es un comando local: no gasta un turno del modelo.

## Decisión

1. El nombre lo guarda la CLI. La app no lleva nombres propios.
2. Solo a petición del usuario: menú contextual, F2 o `/rename` en el chat. Por
   `attach` solo se teclea ese comando, nunca un mensaje.
3. El nombre va en una línea, sin caracteres de control y con 80 caracteres como
   máximo, para que no pueda llevar otras teclas.
4. Con un diálogo abierto no se teclea nada, porque lo respondería.
5. Antes se manda Ctrl+U, para que un borrador del terminal no se envíe con el
   comando. Ctrl+Y lo recupera allí.
6. Se da por hecho cuando la lista de sesiones muestra el nombre nuevo. Si no
   llega en 15 segundos, se avisa.
7. Las sesiones interactivas de otro terminal no se renombran desde la app.

## Alternativas consideradas

- **Un nombre propio de titan-agent**: descartada. Sería distinto del que se ve
  en el terminal y en `claude agents`.
- **Escribir en los ficheros de Claude Code**: descartada. La app no toca los
  datos internos de las CLI.

## Consecuencias

- Positivas: un solo nombre en todas partes.
- Negativas / compromisos:
  - si Claude Code cambia su terminal, el renombrado en marcha puede fallar;
  - renombrar una sesión en pausa la despierta;
  - `thread/name/set` no se ha probado con Codex real.
