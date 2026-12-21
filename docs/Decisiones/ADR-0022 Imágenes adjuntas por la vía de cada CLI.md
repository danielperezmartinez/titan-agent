---
Nombre: Imágenes adjuntas por la vía de cada CLI
Número: 22
Estado: Propuesta
Resumen: 'Las imágenes que el usuario pega o suelta en el campo las guarda el daemon, con un nombre por contenido, y salen con el mensaje: en Codex, como `localImage` en la cola oficial (`--image` al lanzar); en Claude Code, que no tiene un argumento para ellas, como menciones `@"ruta"` al final del texto. A mitad de turno, Claude Code solo recibe la ruta y abre la imagen con Read, que en modo manual pide permiso.'
Decisión: Guardar la imagen en el daemon y entregarla por la vía oficial de cada CLI; en Claude Code, con una mención del fichero.
Consecuencias: La app añade al mensaje de Claude Code la mención de cada imagen que el usuario adjuntó. Las miniaturas duran lo que el fichero (30 días desde la última vez que se adjuntó); la conversación de la CLI conserva la imagen.
Reemplaza: []
Reemplazada por: []
Fecha de creación: 2026-12-16T21:25:00+01:00
Última modificación: 2026-12-16T21:25:00+01:00
---

# ADR-0022 · Imágenes adjuntas por la vía de cada CLI

## Contexto

El usuario pide pegar imágenes en el chat, como en Claude Code Desktop. Completa
[[ADR-0012 Chat de sesión sobre las vías oficiales de cada CLI|ADR-0012]] y
[[ADR-0018 Chat de Claude Code durante toda la sesión|ADR-0018]].

Comprobado el 2026-12-16 con Claude Code 2.1.348 y Codex 0.175.0 (app-server
0.175.0 y 0.178.0), con sesiones de prueba:

| Vía | Resultado |
| --- | --- |
| `claude --resume <id> "texto @\"ruta\""`, sesión libre | La imagen entra en el mensaje |
| `claude --bg --resume <id> -- "…"`, sesión sin proceso | Igual |
| El mismo envío a mitad de turno | Entra solo el texto; Claude abre la ruta con `Read`, y en modo `manual` pide permiso |
| Codex, `thread/queue/add` con `localImage` | Codex lee el fichero al recibirlo y guarda la imagen; vale sin texto |
| `codex --remote unix:// --image <ruta> -- "…"` | La imagen entra en el primer mensaje |

## Decisión

1. La ventana sube la imagen al daemon al adjuntarla (`image_add`). El daemon la
   guarda en `images/`, en la carpeta de configuración de titan-agent, como
   `<sha256>.<ext>`, con permisos solo para el usuario.
2. `chat_send` y el lanzamiento nombran imágenes ya guardadas. El daemon rechaza
   cualquier otro nombre o ruta: la CLI leería el fichero que se le diera.
3. En Claude Code, la mención va al final del texto y el chat la oculta: muestra
   la miniatura en su lugar.
4. Se admiten PNG, JPEG, GIF y WebP, hasta 10 MB y 10 por mensaje. Un mapa de
   bits o un TIFF del portapapeles se convierte a PNG.
5. El daemon borra los ficheros que nadie adjunta en 30 días.

Las salvaguardas de ADR-0012 §4 no cambian. La mención no es texto inventado:
dice qué fichero adjuntó el usuario.

## Alternativas consideradas

- **Pegar la imagen en el TUI de `claude attach`**: descartada, como escribir
  mensajes en él (ADR-0018).
- **Permitir `Read` en la carpeta de imágenes con `--settings`**: no se hace por
  ahora. Evitaría el permiso a mitad de turno, pero amplía los permisos de la
  sesión y lo decide el usuario.
- **Enviar los bytes dentro de `chat_send`**: descartada. Un error (formato,
  tamaño) se vería al enviar y no al pegar.

## Consecuencias

- Positivas: funciona igual en las dos CLI y al lanzar; el protocolo sirve a
  titan-ssh, porque la imagen viaja por el socket.
- Negativas / compromisos:
  - a mitad de turno, Claude Code puede pedir permiso para leer la imagen;
  - de las imágenes pegadas en el terminal, el chat solo muestra la marca
    `[imagen]`.
