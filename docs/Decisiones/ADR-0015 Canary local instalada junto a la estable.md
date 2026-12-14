---
Nombre: Canary local instalada junto a la estable
Número: 15
Estado: Aceptada
Resumen: 'Aceptada por el usuario el 2026-12-14, a petición suya: quiere iterar sobre la app real sin esperar a una PR y una release por cada cambio. La canary es otra app instalada junto a la estable, con sus propias carpetas de instalación, configuración y socket, su id de aplicación y sus órdenes con -canary, y por tanto su propio daemon. A diferencia de la de titan-ssh (ADR-0027 de aquel repo), no la compila el CI ni hay un Release canary: se compila e instala en el PC del usuario con scripts/canary.sh. Varias sesiones, seguidas o en paralelo, juntan sus commits en la rama local canary, que se compila en una carpeta compartida y se instala como build numerada. La canary avisa en la cabecera de que hay una build nueva y se reinicia en ella. Cuando todo está listo, una sola PR lleva los cambios a la estable con su versión.'
Decisión: 'Canal fijado al compilar (TITAN_AGENT_CHANNEL=canary) del que salen todos los nombres. La rama local canary junta los commits de las sesiones. scripts/canary.sh los publica de uno en uno, compila con el perfil canary en una worktree compartida e instala builds/<n>. El daemon de la canary vigila current y reinicia con el aviso de actualización. La configuración se copia de la estable solo en el primer arranque y solo en ese sentido.'
Consecuencias: 'Ni el CI ni GitHub intervienen: la canary solo existe en el PC del usuario y nunca se sube. La rama canary es local y se rehace sobre main después de cada PR estable. Los cambios de la bóveda no pasan por canary: siguen yendo a main. La interfaz lee build.json de su propia instalación para mostrar la build. Reiniciar la canary corta los terminales que tenga su daemon, igual que al actualizar la estable.'
Reemplaza: []
Reemplazada por: []
Fecha de creación: 2026-12-14T22:30:00+01:00
Última modificación: 2026-12-14T22:30:00+01:00
---

# ADR-0015 · Canary local instalada junto a la estable

## Contexto

El 2026-12-14 el usuario pide una canary de titan-agent como la de titan-ssh,
pero con otro flujo. Quiere tenerla instalada en su PC y que se actualice en
local, sin PR ni release, para ir pidiendo cambios a las sesiones y probar
cada iteración en la propia app. Hoy, cada cambio que quiere ver en la app
instalada pasa por una PR con sus checks, la integración y el workflow
«Publicar versión». Eso tarda demasiado para iterar. Cuando todo esté bien en
la canary, una sola PR lo lleva a la estable con su versión.

Además, el usuario puede abrir una sesión para un cambio, cerrarla y abrir
otra para el siguiente, o tener varias **en paralelo**. Todas deben acabar en
la misma canary sin pisarse.

Lo que hay en el código y condiciona la decisión:

- [[ADR-0011 Distribución en GitHub Releases con instalación por usuario y actualización firmada|ADR-0011]]
  instala por usuario en `~/.local/share/titan-agent` (una carpeta por
  versión y el enlace `current`), con `titan-agent-launcher`, y el daemon
  aplica una versión con `exec`. La cabecera ya tiene un aviso `[^]` que
  dice «lista · actualizar» y reinicia daemon y ventana.
- Daemon e interfaz se encuentran por un socket en
  `$XDG_RUNTIME_DIR/titan-agent/`. Las builds de debug ya usan otro
  (`agentd-dev.sock`) para no sustituir al instalado.
- La configuración (`defaults.json`, `projects.json`, `update.json`) vive en
  `~/.config/titan-agent`.
- La versión es estricta `X.Y.Z` (`Version::parse`) y cada PR de código la
  sube: no hay número libre para builds intermedias.

## Decisión

### 1. La canary es otra app

Un único valor, el **canal** (`stable` o `canary`), se fija al compilar con
`TITAN_AGENT_CHANNEL=canary`. Si no se fija, la build es la estable. Vive en
`titan_agent_core::channel` y de él salen todos los nombres, que no se escriben
a mano en ningún otro sitio:

| | Estable | Canary |
| --- | --- | --- |
| Instalación | `~/.local/share/titan-agent` | `~/.local/share/titan-agent-canary` |
| Configuración | `~/.config/titan-agent` | `~/.config/titan-agent-canary` |
| Socket | `$XDG_RUNTIME_DIR/titan-agent/` | `$XDG_RUNTIME_DIR/titan-agent-canary/` |
| Id de aplicación | `io.github.danielperezmartinez.titanagent` | `…titanagent.canary` |
| Nombre visible | titan-agent | titan-agent canary |
| Órdenes en `~/.local/bin` | `titan-agent`, `titan-team` | `titan-agent-canary`, `titan-team-canary` |

Cada una tiene, por tanto, su propio daemon, y pueden estar abiertas a la vez.
Las dos leen las mismas sesiones de las CLI, pero solo las leen
([[ADR-0001 Torre de control y no orquestador|ADR-0001]]). Los terminales y las
sesiones que lanza cada una son de su daemon.

Por ahora solo hay canary en Linux, porque Windows aún no tiene daemon. No
tiene icono propio: usa el genérico hasta que el usuario apruebe uno.

### 2. La rama local `canary` junta el trabajo de todas las sesiones

- `canary` es una rama **local**. Nunca se sube, ni se etiqueta ni abre PR.
  Se crea desde `origin/main`.
- Cada sesión trabaja en su propia rama y worktree, como siempre. Hace commits
  locales y, cuando quiere que el usuario pruebe, ejecuta
  `scripts/canary.sh publicar`.
- `publicar` pone los commits propios de la rama encima de `canary`. Si la
  rama salió de `origin/main` (una worktree recién creada), se queda solo
  con los commits que no están en main. Después avanza `canary` hasta ellos
  (*fast-forward*). Si hay conflictos con lo que otra sesión ya publicó, se
  cancela y la sesión los resuelve en su worktree. Una publicación con
  cambios en `docs/` se rechaza: la bóveda sigue yendo a main
  ([[README#Publicación]]).
- `canary` se compila en una **worktree propia y compartida**, en
  `$XDG_STATE_HOME/titan-agent-canary/src`, con el perfil de Cargo `canary`.
  Ese perfil es release, pero incremental y con más unidades de compilación.
  Al ser una sola carpeta para todas las sesiones, cada publicación recompila
  solo lo que cambió.
- **Una publicación cada vez**: un cerrojo (`flock`) pone en cola a las demás.
  Así varias sesiones en paralelo publican sin pisarse, y cada build contiene
  todo lo publicado hasta ese momento.
- Si la build falla, `canary` vuelve al commit anterior, para que la siguiente
  sesión parta de código que compila. `--comprobar` añade clippy y los tests.

### 3. Builds numeradas

- El lanzador de la canary (`titan-agent-launcher install`) instala cada
  build en `builds/<n>`, numeradas 1, 2, 3… por orden de instalación. Mueve
  `current` de una vez y conserva las tres más recientes.
- Cada build lleva `build.json`: número, commit, rama de la sesión que la
  publicó, asunto del commit y hora. La interfaz lo lee de su propia
  instalación para mostrar la build en la cabecera.
- `scripts/canary.sh anterior` vuelve a la build anterior.
- La versión `X.Y.Z` no cambia entre builds. La que vale es la de main, y la
  sube la PR estable.

### 4. Configuración: copia en un solo sentido

En el primer arranque, cuando aún no existe `~/.config/titan-agent-canary`,
el lanzador copia `defaults.json` y `projects.json` de la estable. No copia
`update.json`, porque la canary no tiene actualizador por red. Después, cada
app tiene su configuración y la canary nunca escribe en la de la estable.

### 5. Aviso y reinicio

- La canary nunca consulta GitHub. Su daemon mira `current` cada 2 s y,
  cuando apunta a otra build, usa el mismo aviso de
  [[Decisiones visuales/Aviso de actualización en la cabecera]] con el texto
  de la canary: `[^] #13 · 1a2b3c4 · reiniciar`.
- Reinicia igual que se aplica una versión estable. Puede hacerlo por el
  clic, con la misma confirmación si hay sesiones trabajando con terminal en
  él. También se reinicia solo al cerrar la ventana, si es seguro. Con varias
  sesiones publicando, el usuario decide cuándo reiniciar y la app no se le
  cierra a mitad de una prueba.

### 6. Marca en la cabecera

Detrás del título, en color `warning`, aparece `canary #13 · 1a2b3c4`, o
`canary · build local` si se ejecuta fuera de una instalación. Con eso el
usuario sabe qué build está probando. La ventana se titula «titan-agent
canary».

### 7. Llevarlo a la estable

1. `scripts/canary.sh preparar-pr <rama>` crea la rama desde `canary` y
   marca hasta dónde llega (`refs/canary/pr`).
2. En esa rama se sube la versión y se sigue [[README#Publicación]] como
   cualquier PR de código.
3. Tras integrarla, `scripts/canary.sh sincronizar` rehace `canary` sobre
   `origin/main`. Lo que se publicó después de preparar la PR queda encima.

## Alternativas consideradas

- **Como en titan-ssh: el CI compila la canary en cada push a `main` y la
  publica en un Release `canary`.** Se descarta porque exige la PR que
  precisamente se quiere evitar.
- **Que cada sesión compile e instale desde su propia worktree.** Se descarta
  porque, con sesiones en paralelo, cada build pisaría los cambios de las
  demás, y cada worktree recompilaría GPUI entera.
- **Reiniciar la canary automáticamente después de cada publicación.** Se
  descarta porque, con varias sesiones publicando, la app se cerraría mientras
  el usuario prueba otra cosa. Se queda el aviso con «reiniciar» y el
  reinicio al cerrar la ventana.
- **Usar versiones `X.Y.Z-canary.N` en `versions/`.** Se descarta porque
  obligaría a ampliar `Version` y el actualizador firmado, la parte más
  delicada del código, para algo que nunca sale del PC.

## Consecuencias

- Positivas:
  - Iterar cuesta un commit local y una build incremental.
  - La estable no cambia de comportamiento: sin canal fijado, todos los
    nombres son los de siempre.
  - Las sesiones en paralelo se coordinan solas por la rama y el cerrojo.
- Negativas / compromisos:
  - `canary` hay que rehacerla sobre main después de cada PR estable.
  - Una sesión que olvida publicar deja sus cambios fuera de la canary.
  - Los tests del núcleo suponen el canal estable: se ejecutan sin
    `TITAN_AGENT_CHANNEL`, como en el CI.
  - Reiniciar la canary corta los terminales de su daemon, aunque las
    sesiones siguen vivas en su CLI.
