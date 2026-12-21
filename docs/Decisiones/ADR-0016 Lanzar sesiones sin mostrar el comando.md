---
Nombre: Lanzar sesiones sin mostrar el comando
Número: 16
Estado: Aceptada
Resumen: 'titan-agent sigue lanzando sesiones con los CLI oficiales y las salvaguardas de ADR-0002, salvo una: el borrador ya no muestra el comando exacto. El usuario ve lo que se lanza en los botones de ajustes (agente, modelo, esfuerzo, permisos o sandbox y proyecto) y en el campo con su encargo. El daemon sigue comprobando que la línea recibida es la que corresponde al spec.'
Decisión: Quitar el comando exacto del borrador; las otras cuatro salvaguardas de ADR-0002 siguen iguales.
Consecuencias: El `--settings` de los hooks de Claude Code (ADR-0012) deja de verse antes de lanzar. La comprobación `command_mismatch` del daemon se mantiene.
Reemplaza: ["[[ADR-0002 Lanzar sesiones desde la app con salvaguardas]]"]
Reemplazada por: []
Fecha de creación: 2026-12-16T16:24:47+01:00
Última modificación: 2026-12-16T16:24:47+01:00
---

# ADR-0016 · Lanzar sesiones sin mostrar el comando

## Contexto

La salvaguarda 4 de [[ADR-0002 Lanzar sesiones desde la app con salvaguardas|ADR-0002]]
pedía mostrar el comando exacto antes de lanzar. Con encargos largos esa línea
ocupa mucho y casi todo lo que repite es el encargo que el usuario está
escribiendo justo debajo. El usuario pidió quitarla el 2026-12-16.

## Decisión

Lo que no se nombra aquí no cambia respecto a ADR-0002. Las salvaguardas
obligatorias quedan así:

1. **El texto lo escribe siempre el usuario.** La app no genera ni completa
   encargos con plantillas.
2. **Cada lanzamiento sale de un acto explícito del usuario** (Enter en el
   borrador). Nada de lanzamientos programados, en bucle, con reintentos
   automáticos ni disparados por eventos.
3. **Ni credenciales ni binario.** La app nunca lee los ficheros de login de
   las CLI y no modifica los CLI.
4. **El usuario ve lo que elige, no la línea de órdenes.** Los botones del
   borrador muestran agente, modelo, esfuerzo, permisos o sandbox y proyecto, y
   el campo muestra el encargo entero. La app no añade nada al encargo.
5. **Codex va por su vía oficial**, con las mismas reglas.

La petición `launch` sigue llevando `command`, y el daemon la rechaza con
`command_mismatch` si no es la línea del `spec`.

## Alternativas consideradas

- **Mostrar el comando sin el encargo, o plegado**: descartada. Lo que queda ya
  está en los botones.

## Consecuencias

- Positivas: el borrador no crece con encargos largos.
- Negativas / compromisos: el `--settings` de los hooks que la app añade con
  Claude Code ([[ADR-0012 Chat de sesión sobre las vías oficiales de cada CLI|ADR-0012]])
  ya no se ve antes de lanzar. El riesgo residual de los términos §3.7 es el
  mismo de ADR-0002.
