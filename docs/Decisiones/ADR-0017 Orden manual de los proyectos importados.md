---
Nombre: Orden manual de los proyectos importados
Número: 17
Estado: Aceptada
Resumen: 'Los proyectos importados dejan de ordenarse por actividad: el orden es el de la lista de projects.json y solo lo cambia el usuario, arrastrando. El daemon lo guarda con la petición nueva project_move {root, before}, así que lo comparten todos los clientes. Un proyecto nuevo entra al final. El resto de ADR-0014 no cambia.'
Decisión: El orden de los proyectos es el de projects.json y se cambia con project_move; la actividad no mueve nada.
Consecuencias: projects.json no cambia de formato. Ampliación compatible del protocolo, sin subir PROTOCOL_VERSION. Al actualizar, los proyectos pasan una vez del orden por actividad al orden en que se importaron.
Reemplaza: ["[[ADR-0014 Proyectos importados en el daemon]]"]
Reemplazada por: []
Fecha de creación: 2026-12-16T16:24:47+01:00
Última modificación: 2026-12-16T16:24:47+01:00
---

# ADR-0017 · Orden manual de los proyectos importados

## Contexto

[[ADR-0014 Proyectos importados en el daemon|ADR-0014]] ordenaba los proyectos
por su última actividad y aplazaba el orden a mano. Al usarlo, los proyectos
cambian de sitio mientras se trabaja. El 2026-12-16 el usuario pidió que no se
muevan y poder ordenarlos arrastrando.

## Decisión

Lo que no se nombra aquí no cambia respecto a ADR-0014.

- **Orden**: el de la lista `projects` de `projects.json`. La actividad no lo
  cambia. Un proyecto importado entra al final.
- **`project_move {root, before?}`** → `{}`: pone el proyecto justo antes de
  `before`, o el último sin `before`. Errores: `unknown_project` (alguno de los
  dos ya no está en la lista) y `config_error`. El orden nuevo llega a todos
  los clientes en el evento `sessions`.
- **«otras carpetas»** sigue al final y por nombre: no se guarda y no se
  reordena.
- Las sesiones dentro de un proyecto se ordenan como antes (vivas primero, más
  recientes arriba).

## Alternativas consideradas

- **Enviar la lista entera en su nuevo orden**: descartada. Con dos clientes, o
  con el árbol filtrado, podría perder o resucitar proyectos.
- **Guardar el orden en la interfaz**: descartada, por lo mismo que la lista en
  ADR-0014.

## Consecuencias

- Positivas: cada proyecto está siempre en el mismo sitio, en todos los
  clientes.
- Negativas / compromisos: al actualizar, el orden cambia una vez, al de
  importación. Con un daemon anterior, mover un proyecto da un error.
