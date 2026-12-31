#!/bin/sh
# Demo kit of titan-agent: the real window with invented data, for
# screenshots, the visual evaluator and the user's hand tests. Linux with
# KDE Plasma on Wayland (KWin, spectacle, qdbus6, journalctl).
#
# Usage: scripts/demo/demo.sh <command> [args]
#   up                  invented data, fake Codex app-server and a private daemon
#   escenas             list the scenes
#   ui <escena>         open the window in that scene (closes the previous one)
#   shot <escena> [png] capture the scene; only if KWin confirms our window
#                       (retried when another window had the focus)
#   shots [escena...]   one capture per scene (all of them by default)
#   probar [escena]     open the window for the user to click by hand and wait
#                       until it is closed
#   flujos              list the end-to-end kits (real flows, not fixed states)
#   down                close the window, the daemon and the app-server
#
# shot, shots and probar start the demo themselves when it is not running
# and then stop it on the way out (also on Ctrl+C): nothing stays alive.
# Only an explicit `up` leaves it running, until `down`.
#
# Environment: TITAN_DEMO_DIR (invented data, default under
# $XDG_RUNTIME_DIR, one per checkout), TITAN_DEMO_SHOTS
# (captures, default <repo>/.previa/demo), TITAN_DEMO_BIN (binaries, default
# <repo>/target/debug), TITAN_DEMO_WAIT (seconds before a capture, default 6),
# TITAN_DEMO_SIZE (window size of the scenes that do not set their own,
# default 1440x900), TITAN_DEMO_RETRIES (new tries of a capture refused
# because another window had the focus, default 2) and TITAN_DEMO_RETRY_WAIT
# (seconds before each, default 15).
#
# A scene may set, besides the window's own variables, TITAN_AGENT_DEMO_SIZE
# (its window size, WxH) and TITAN_AGENT_DEMO_KEYS (keys the window applies
# 1.5 s after opening: text, {enter}, {shift-enter}, {ctrl-n}, {pause 500},
# {down X Y}, {drag X Y} and {up X Y} for the mouse;
# syntax in crates/titan-agent/src/demo.rs). The invented config folder has
# a projects.json (ADR-0014) with an imported project without sessions, one
# whose folder is gone and web-notas left out (its sessions go to "otras
# carpetas").
#
# The daemon listens on its own socket and the window never connects to the
# user's daemon: no real session is ever shown. Build first with
# `cargo build -p titan-agent -p titan-agentd`.
set -eu

KIT=$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd)
ROOT=$(CDPATH='' cd -- "$KIT/../.." && pwd)
RUNTIME=${XDG_RUNTIME_DIR:-/run/user/$(id -u)}
# The data lives outside the repo and outside HOME: inside a worktree
# (.claude/worktrees/, .agents/worktrees/) every demo project would group
# under this repo, and a path under HOME would show the user's name in the
# captures (a session's bar prints its folder). It is
# rewritten on every `up`.
DIR=${TITAN_DEMO_DIR:-$RUNTIME/titan-agent-demo-$(printf %s "$ROOT" | cksum | cut -d' ' -f1)}
SHOTS=${TITAN_DEMO_SHOTS:-$ROOT/.previa/demo}
BIN=${TITAN_DEMO_BIN:-$ROOT/target/debug}
WAIT=${TITAN_DEMO_WAIT:-6}
SIZE=${TITAN_DEMO_SIZE:-1440x900}
RETRIES=${TITAN_DEMO_RETRIES:-2}
RETRY_WAIT=${TITAN_DEMO_RETRY_WAIT:-15}
# Pids and sockets (a Unix socket path has at most 108 bytes: keep it short).
RUN="$DIR/run"
export TITAN_DEMO_DIR="$DIR" TITAN_DEMO_RUN="$RUN"

die() { echo "demo: $*" >&2; exit 1; }

alive() { [ -f "$RUN/$1.pid" ] && kill -0 "$(cat "$RUN/$1.pid")" 2>/dev/null; }

stop() {
  if alive "$1"; then kill "$(cat "$RUN/$1.pid")" 2>/dev/null || true; fi
  rm -f "$RUN/$1.pid"
}

# Scenes: name, description and the variables the window reads. Each scene
# sets its own variables here, so a capture never depends on the caller's
# shell splitting words.
SCENES="inicio arrastrar arrastrado rueda-arbol rueda-chat barra-chat ancho menu-sesion menu-proyecto archivar archivada recuperada detalle-ancho detalle-cerrado renombrar campo-markdown campo-deshacer terminal filtro nueva nueva-teclas nueva-estrecho nueva-menu nueva-error lanzar directora directora-monitor directora-encargos dos-equipos resumen historial-busqueda historial-fecha historial-abierta historial-reanudada historial-mas resumen-sin-directora monitor-sin-directora borrador-proyecto proyectos-estrecho ajustes ajustes-hook grafo carriles mesa hilo hilo-largo chat-cola chat-aprobacion chat-menu chat-ficheros chat-estrecho chat-desplegado chat-claude chat-plan chat-pregunta chat-preguntas chat-preguntas-varias chat-preguntas-revisar chat-espera chat-otra chat-otra-enviada chat-seleccion chat-imagenes chat-imagenes-enviadas nueva-imagen codex codex-desplegado codex-respuesta act-lista act-estrecho act-descarga act-confirmar act-aplicando act-fallo act-atras act-daemon act-ajustes estrecho-sesiones estrecho-filtro estrecho-bajo estrecho-bandeja estrecho-plan estrecho-equipos estrecho-nueva estrecho-nueva-menu estrecho-conversacion estrecho-pregunta estrecho-editor estrecho-editor-menu estrecho-detalle estrecho-respondida"

# From the header of recetas to the upper half of titan-ssh (1440x900).
# The pause lets the sessions arrive: before, the header is elsewhere.
DRAG_RECETAS="{pause 3000}{down 120 458}{drag 120 440}{drag 120 300}{drag 120 190}"

describe() {
  case "$1" in
    inicio) echo "árbol de proyectos importados (uno sin sesiones, uno borrado) y otras carpetas" ;;
    arrastrar) echo "árbol con recetas a medio arrastrar sobre titan-ssh: línea de destino y etiqueta" ;;
    arrastrado) echo "árbol tras soltar recetas encima de titan-ssh" ;;
    rueda-arbol) echo "árbol más alto que la ventana, bajado con la rueda" ;;
    rueda-chat) echo "chat largo subido con la rueda desde el final" ;;
    barra-chat) echo "chat movido arrastrando su barra de desplazamiento" ;;
    ancho) echo "columna de proyectos ensanchada arrastrando su borde" ;;
    menu-sesion) echo "menú contextual de una sesión de Claude Code" ;;
    menu-proyecto) echo "menú contextual de un proyecto importado" ;;
    archivar) echo "menú de archivar una sesión de un worktree: pide confirmación" ;;
    archivada) echo "la misma, archivada: resumen del proyecto con sus archivadas" ;;
    recuperada) echo "una sesión archivada, de vuelta en el árbol y abierta" ;;
    detalle-ancho) echo "panel de detalle ensanchado arrastrando su borde" ;;
    detalle-cerrado) echo "chat con el panel de detalle cerrado con [i]" ;;
    renombrar) echo "nombre de una sesión en edición en su fila (F2)" ;;
    campo-markdown) echo "campo con listas, números, cita, código y negrita" ;;
    campo-deshacer) echo "campo tras escribir dos palabras y pegar, y deshacer una" ;;
    terminal) echo "terminal de la sesión del director (claude attach falso)" ;;
    filtro) echo "árbol filtrado por «sftp»" ;;
    nueva) echo "nueva sesión con un encargo escrito" ;;
    nueva-teclas) echo "borrador con un encargo, una lista y un elemento sangrado escritos por el guion de teclas" ;;
    nueva-estrecho) echo "borrador con el encargo escrito en una ventana estrecha (1000x800)" ;;
    lanzar) echo "borrador: el guion escribe un encargo y pulsa Enter; la vista pasa a la sesión lanzada" ;;
    directora) echo "sesión directora (sftp renombrar): barra con [m] monitor, [*] en el árbol" ;;
    directora-monitor) echo "[m] de la directora: su monitor en lugar del terminal, con la miga y el selector" ;;
    directora-encargos) echo "monitor de la directora con el selector de sus dos encargos abierto" ;;
    dos-equipos) echo "segunda directora del mismo proyecto (sincronizar hosts) con su propio monitor" ;;
    resumen) echo "resumen de titan-ssh: acciones, sus tres equipos (dos directoras), sus sesiones activas y las anteriores" ;;
    historial-busqueda) echo "resumen de titan-ssh con «clippy» en el buscador: una anterior de Codex" ;;
    historial-fecha) echo "resumen de titan-ssh con «ayer detenida» en el buscador" ;;
    historial-abierta) echo "una sesión anterior (HOLA, detenida) abierta desde el resumen: su conversación" ;;
    historial-reanudada) echo "[<] reanudar de «tema oscuro»: vuelve a las activas y se abre" ;;
    historial-mas) echo "resumen de titan-ssh tras [+] mostrar 25 más, desplazado hasta el final" ;;
    resumen-sin-directora) echo "resumen de recetas (importado, sin sesiones): un equipo sin sesión directora" ;;
    monitor-sin-directora) echo "[m] del equipo sin directora: el monitor en el resumen, con [<] resumen" ;;
    borrador-proyecto) echo "el + de recetas: borrador con ese proyecto puesto" ;;
    proyectos-estrecho) echo "árbol con importados, sin sesiones, carpeta borrada y otras carpetas a 1000x800" ;;
    nueva-menu) echo "nueva sesión con el menú de modelo abierto" ;;
    nueva-error) echo "nueva sesión con un lanzamiento rechazado" ;;
    ajustes) echo "ajustes por defecto de nueva sesión" ;;
    ajustes-hook) echo "ajustes con el hook de Claude Code puesto para todas las sesiones" ;;
    grafo) echo "monitor de la directora sftp renombrar, vista grafo (revisor trabajando)" ;;
    carriles) echo "monitor de la directora sftp renombrar, vista carriles" ;;
    mesa) echo "monitor de la directora sftp renombrar, vista mesa" ;;
    hilo) echo "chat del rol de tests (Sol), libre" ;;
    hilo-largo) echo "chat largo de Luna (terminado): debe abrir abajo" ;;
    chat-cola) echo "chat del revisor trabajando, con un mensaje en cola" ;;
    chat-aprobacion) echo "chat con una aprobación de ficheros y su diff" ;;
    chat-menu) echo "chat con el menú / abierto" ;;
    chat-ficheros) echo "chat con el menú @ de ficheros" ;;
    chat-estrecho) echo "chat de la aprobación en una ventana estrecha" ;;
    chat-desplegado) echo "chat de Sol con el razonamiento y el diff desplegados (markdown)" ;;
    chat-claude) echo "chat de una sesión de Claude Code libre (transcripción inventada)" ;;
    chat-imagenes) echo "campo del chat con dos imágenes adjuntas y texto" ;;
    chat-imagenes-enviadas) echo "las mismas imágenes, enviadas: miniaturas en el mensaje" ;;
    nueva-imagen) echo "borrador de sesión nueva con una imagen adjunta" ;;
    chat-seleccion) echo "chat con texto seleccionado de varios bloques" ;;
    codex) echo "chat de Codex con su aspecto: turno acabado plegado, actividad y pregunta sin espera" ;;
    codex-desplegado) echo "la misma sesión de Codex con toda su actividad desplegada" ;;
    codex-respuesta) echo "la pregunta de Codex con una respuesta propia escrita" ;;
    chat-otra-enviada) echo "la misma respuesta, enviada con Enter" ;;
    chat-otra) echo "respuesta propia escrita dentro de la pregunta («otra»)" ;;
    chat-pregunta) echo "pregunta de Claude Code que llegó con su chat cerrado" ;;
    chat-preguntas) echo "tres preguntas de Claude Code en pestañas: la primera" ;;
    chat-preguntas-varias) echo "la segunda, de varias opciones, tras elegir en la primera" ;;
    chat-preguntas-revisar) echo "la pestaña enviar, con una pregunta sin responder" ;;
    chat-espera) echo "sesión que espera en el terminal una respuesta que no llegó al chat" ;;
    chat-plan) echo "chat de Claude Code con un plan que espera que llegó con su chat cerrado" ;;
    act-lista) echo "aviso [^] con una versión nueva lista (actualizar)" ;;
    act-estrecho) echo "aviso [^] con una versión lista en una ventana estrecha (1000x800)" ;;
    act-descarga) echo "aviso [^] descargando la versión nueva" ;;
    act-confirmar) echo "aviso [^] con la confirmación en línea (2 sesiones trabajando)" ;;
    act-aplicando) echo "aviso [^] actualizando" ;;
    act-fallo) echo "aviso [^] de una versión que no se pudo verificar" ;;
    act-atras) echo "aviso [^] de vuelta atrás reciente, con [x]" ;;
    act-daemon) echo "aviso [^] de daemon de otra versión (reiniciar)" ;;
    act-ajustes) echo "Configuración con el bloque ACTUALIZACIONES y una versión lista" ;;
    estrecho-sesiones) echo "ventana estrecha (450x900): pestaña sesiones con peticiones de varias sesiones" ;;
    estrecho-filtro) echo "ventana estrecha: sesiones filtradas por «sftp»" ;;
    estrecho-bajo) echo "ventana estrecha y baja (450x500): sesiones" ;;
    estrecho-bandeja) echo "ventana estrecha: «te necesita» con preguntas, una orden y una edición" ;;
    estrecho-plan) echo "ventana estrecha: «te necesita» con un plan plegado" ;;
    estrecho-equipos) echo "ventana estrecha: «equipos» con los encargos abiertos" ;;
    estrecho-nueva) echo "ventana estrecha: «nueva» con el encargo escrito" ;;
    estrecho-nueva-menu) echo "ventana estrecha: «nueva» con el menú de modelo abierto" ;;
    estrecho-conversacion) echo "ventana estrecha: conversación de Claude Code a 15 px" ;;
    estrecho-pregunta) echo "ventana estrecha: conversación con una pregunta, botones apilados" ;;
    estrecho-editor) echo "ventana estrecha: editor a pantalla completa con texto de varias líneas" ;;
    estrecho-editor-menu) echo "ventana estrecha: editor con el menú de comandos /" ;;
    estrecho-detalle) echo "ventana estrecha: detalle de una sesión a pantalla completa" ;;
    estrecho-respondida) echo "ventana estrecha: una orden permitida desde «te necesita», en «respondidas»" ;;
    *) return 1 ;;
  esac
}

scene_env() {
  case "$1" in
    inicio) ;;
    arrastrar) export TITAN_AGENT_DEMO_KEYS="$DRAG_RECETAS" ;;
    arrastrado) export TITAN_AGENT_DEMO_KEYS="$DRAG_RECETAS{up 120 190}" ;;
    rueda-arbol) export TITAN_AGENT_DEMO_SIZE=1100x560 TITAN_AGENT_DEMO_KEYS="{pause 3000}{wheel 120 400 9}" ;;
    rueda-chat) scene_env chat-claude; export TITAN_AGENT_DEMO_SIZE=1100x640 TITAN_AGENT_DEMO_KEYS="{pause 3000}{wheel 700 300 -12}" ;;
    barra-chat) scene_env chat-claude; export TITAN_AGENT_DEMO_SIZE=1100x640 TITAN_AGENT_DEMO_KEYS="{pause 3000}{down 1094 500}{drag 1094 400}{drag 1094 200}" ;;
    ancho) export TITAN_AGENT_DEMO_KEYS="{pause 3000}{down 340 400}{drag 400 400}{drag 520 400}" ;;
    menu-sesion) scene_env chat-claude; export TITAN_AGENT_DEMO_KEYS="{pause 3000}{right 120 380}{down}" ;;
    menu-proyecto) export TITAN_AGENT_DEMO_KEYS="{pause 3000}{right 120 202}" ;;
    archivar) scene_env chat-claude; export TITAN_AGENT_DEMO_KEYS="{pause 3000}{right 120 380}{up}{up}{enter}" ;;
    archivada) scene_env archivar; export TITAN_AGENT_DEMO_KEYS="$TITAN_AGENT_DEMO_KEYS{up}{enter}{pause 2500}" ;;
    recuperada) scene_env resumen; export TITAN_AGENT_DEMO_KEYS="{pause 3000}{down 1135 732}{up 1135 732}{pause 2500}" ;;
    detalle-ancho) scene_env chat-claude; export TITAN_AGENT_DEMO_KEYS="{pause 3000}{down 1140 400}{drag 1100 400}{drag 980 400}" ;;
    detalle-cerrado) scene_env chat-claude; export TITAN_AGENT_DEMO_KEYS="{pause 3000}{down 1251 67}{up 1251 67}" ;;
    renombrar) scene_env chat-claude; export TITAN_AGENT_DEMO_KEYS="{pause 3000}{f2}hosts de casa" ;;
    campo-markdown) scene_env chat-claude; export TITAN_AGENT_DEMO_KEYS="{pause 3000}Cambia **solo esto** en \`hosts.rs\`:{shift-enter}- el orden de la lista, que ahora depende de cómo se guardó el fichero la última vez y por eso baila{shift-enter}{tab}los alias{shift-enter}{shift-tab}el máximo{shift-enter}{shift-enter}1. primero los tests{shift-enter}luego el código{shift-enter}{shift-enter}> sin tocar el servidor" ;;
    campo-deshacer) scene_env chat-claude; export TITAN_AGENT_DEMO_KEYS="{pause 3000}uno dos tres{ctrl-z}{ctrl-z}{ctrl-shift-z}" ;;
    terminal) export TITAN_AGENT_SELECT="sftp renombrar" TITAN_AGENT_DEMO_KEYS="{pause 3000}{down 1382 67}{up 1382 67}" ;;
    filtro) export TITAN_AGENT_FILTER="sftp" ;;
    nueva) export TITAN_AGENT_NEW=1 TITAN_AGENT_DEMO_BRIEF="Añade la orden rename al explorador SFTP.\nSi el destino existe, error claro sin tocar nada." ;;
    nueva-teclas)
      export TITAN_AGENT_NEW=1
      export TITAN_AGENT_DEMO_KEYS="Añade la orden rename al explorador SFTP.{shift-enter}{shift-enter}- Si el destino existe, error claro.{shift-enter}{tab}con el nombre del fichero{shift-enter}{shift-tab}Sin tocar nada en el servidor."
      ;;
    nueva-estrecho) scene_env nueva-teclas; export TITAN_AGENT_DEMO_SIZE=1000x800 ;;
    lanzar) export TITAN_AGENT_NEW=1 TITAN_AGENT_DEMO_KEYS="Revisa el changelog de la 0.7.0{enter}" ;;
    directora) export TITAN_AGENT_SELECT="sftp renombrar" ;;
    directora-monitor) scene_env directora; export TITAN_AGENT_BODY=monitor ;;
    directora-encargos) scene_env directora-monitor; export TITAN_AGENT_DEMO_MENU=task ;;
    dos-equipos) export TITAN_AGENT_SELECT="sincronizar hosts" TITAN_AGENT_BODY=monitor ;;
    nueva-menu) scene_env nueva; export TITAN_AGENT_DEMO_MENU=model ;;
    nueva-error) scene_env nueva; export TITAN_AGENT_DEMO_ERROR="La carpeta no existe: ~/dev/titan-sh" ;;
    ajustes) export TITAN_AGENT_SETTINGS=1 ;;
    ajustes-hook) export TITAN_AGENT_SETTINGS=1 TITAN_AGENT_DEMO_KEYS="{pause 2500}{down 600 567}{up 600 567}" ;;
    grafo | carriles | mesa) export TITAN_AGENT_SELECT="sftp renombrar" TITAN_AGENT_BODY=monitor TITAN_AGENT_MONITOR="$1" ;;
    resumen) export TITAN_AGENT_PROJECT=titan-ssh ;;
    historial-mas) scene_env resumen; export TITAN_AGENT_DEMO_KEYS="{pause 3000}{wheel 780 600 60}{pause 800}{down 441 864}{up 441 864}{pause 800}{wheel 780 600 60}{pause 800}" ;;
    historial-busqueda) scene_env resumen; export TITAN_AGENT_DEMO_KEYS="{pause 3000}{down 860 331}{up 860 331}clippy" ;;
    historial-fecha) scene_env resumen; export TITAN_AGENT_DEMO_KEYS="{pause 3000}{down 860 331}{up 860 331}ayer detenida" ;;
    historial-abierta) scene_env resumen; export TITAN_AGENT_DEMO_KEYS="{pause 3000}{down 520 688}{up 520 688}{pause 2000}" ;;
    historial-reanudada) scene_env resumen; export TITAN_AGENT_DEMO_KEYS="{pause 3000}{down 1135 864}{up 1135 864}{pause 3500}" ;;
    resumen-sin-directora) export TITAN_AGENT_PROJECT=recetas ;;
    monitor-sin-directora) export TITAN_AGENT_PROJECT=recetas TITAN_AGENT_BODY=monitor ;;
    borrador-proyecto) export TITAN_AGENT_NEW=1 TITAN_AGENT_FOLDER="$DIR/casa/dev/recetas" ;;
    proyectos-estrecho) export TITAN_AGENT_DEMO_SIZE=1000x800 ;;
    hilo) scene_env grafo; export TITAN_AGENT_THREAD=disenador_tests ;;
    hilo-largo) scene_env grafo; export TITAN_AGENT_THREAD=mecanico ;;
    chat-cola) export TITAN_AGENT_SELECT="revisor" ;;
    chat-aprobacion) export TITAN_AGENT_SELECT="estilos del editor" ;;
    chat-menu) scene_env hilo; export TITAN_AGENT_DEMO_KEYS="{pause 1500}/m" ;;
    chat-ficheros) scene_env hilo; export TITAN_AGENT_DEMO_KEYS="{pause 1500}Mira @sync" ;;
    chat-estrecho) scene_env chat-aprobacion; export TITAN_AGENT_DEMO_SIZE=1000x800 ;;
    chat-desplegado) scene_env hilo; export TITAN_AGENT_DEMO_EXPAND=1 ;;
    chat-claude) export TITAN_AGENT_SELECT="sincronizar hosts" ;;
    codex) export TITAN_AGENT_SELECT="cantidades con fracciones" ;;
    codex-desplegado) scene_env codex; export TITAN_AGENT_DEMO_EXPAND=1 TITAN_AGENT_DEMO_SIZE=1440x1700 ;;
    codex-respuesta) scene_env codex; export TITAN_AGENT_DEMO_KEYS="{pause 3000}{down 600 613}{up 600 613}{pause 300}En mililitros" ;;
    chat-seleccion) scene_env chat-claude; export TITAN_AGENT_DEMO_KEYS="{pause 2500}{down 440 216}{drag 440 300}{drag 560 480}{drag 440 640}{up 440 640}" ;;
    chat-imagenes) scene_env chat-claude; export TITAN_AGENT_DEMO_IMAGES="$DIR/imagenes/ventana.png:$DIR/imagenes/movil.png" TITAN_AGENT_DEMO_KEYS="{pause 2500}El aviso tapa el botón, ¿lo subes?" ;;
    chat-imagenes-enviadas) scene_env chat-imagenes; TITAN_AGENT_DEMO_KEYS="$TITAN_AGENT_DEMO_KEYS{pause 300}{enter}" ;;
    nueva-imagen) scene_env nueva; export TITAN_AGENT_DEMO_IMAGES="$DIR/imagenes/ventana.png" ;;
    # The hook is sent before the window has the chat open (ui).
    chat-plan) export TITAN_AGENT_SELECT="maqueta del editor"; DEMO_HOOK=plan ;;
    chat-otra-enviada) scene_env chat-otra; TITAN_AGENT_DEMO_KEYS="$TITAN_AGENT_DEMO_KEYS{enter}" ;;
    chat-otra) scene_env chat-pregunta; export TITAN_AGENT_DEMO_KEYS="{pause 3000}{down 600 388}{up 600 388}{pause 300}Arriba, en horizontal, pero solo en pantallas anchas: en las estrechas prefiero que se pliegue detrás de un botón y que recuerde si estaba abierta" ;;
    chat-pregunta) export TITAN_AGENT_SELECT="maqueta del editor"; DEMO_HOOK=pregunta ;;
    chat-preguntas) export TITAN_AGENT_SELECT="maqueta del editor"; DEMO_HOOK=preguntas ;;
    chat-preguntas-varias) scene_env chat-preguntas; export TITAN_AGENT_DEMO_KEYS="{pause 3000}{down 600 342}{up 600 342}{pause 300}{down 600 400}{up 600 400}" ;;
    chat-preguntas-revisar) scene_env chat-preguntas-varias; TITAN_AGENT_DEMO_KEYS="$TITAN_AGENT_DEMO_KEYS{pause 300}{down 704 278}{up 704 278}" ;;
    # Its status says it waits, and no hook came: as a session that
    # titan-agent did not launch.
    chat-espera) export TITAN_AGENT_SELECT="maqueta del editor" ;;
    # The updater of the demo daemon is off (a build tree): the window shows
    # a fixed state of the notice instead.
    act-lista) export TITAN_AGENT_DEMO_UPDATE=ready ;;
    act-estrecho) export TITAN_AGENT_DEMO_UPDATE=ready TITAN_AGENT_DEMO_SIZE=1000x800 ;;
    act-descarga) export TITAN_AGENT_DEMO_UPDATE=downloading ;;
    act-confirmar) export TITAN_AGENT_DEMO_UPDATE=confirm ;;
    act-aplicando) export TITAN_AGENT_DEMO_UPDATE=applying ;;
    act-fallo) export TITAN_AGENT_DEMO_UPDATE=failed ;;
    act-atras) export TITAN_AGENT_DEMO_UPDATE=rollback ;;
    act-daemon) export TITAN_AGENT_DEMO_UPDATE=daemon ;;
    act-ajustes) export TITAN_AGENT_SETTINGS=1 TITAN_AGENT_DEMO_UPDATE=ready ;;
    # The narrow window (Fase 4): TITAN_AGENT_DEMO_NARROW opens a tab or a
    # layer once the window is narrow.
    estrecho-sesiones) export TITAN_AGENT_DEMO_SIZE=450x900; DEMO_HOOK="pregunta orden edicion" ;;
    estrecho-filtro) export TITAN_AGENT_DEMO_SIZE=450x900 TITAN_AGENT_FILTER="sftp" ;;
    estrecho-bajo) scene_env estrecho-sesiones; export TITAN_AGENT_DEMO_SIZE=450x500 ;;
    estrecho-bandeja) export TITAN_AGENT_DEMO_SIZE=450x900 TITAN_AGENT_DEMO_NARROW=inbox; DEMO_HOOK="preguntas orden edicion" ;;
    estrecho-plan) export TITAN_AGENT_DEMO_SIZE=450x900 TITAN_AGENT_DEMO_NARROW=inbox; DEMO_HOOK=plan ;;
    estrecho-equipos) export TITAN_AGENT_DEMO_SIZE=450x900 TITAN_AGENT_DEMO_NARROW=teams ;;
    estrecho-nueva) scene_env nueva; export TITAN_AGENT_DEMO_SIZE=450x900 ;;
    estrecho-nueva-menu) scene_env nueva-menu; export TITAN_AGENT_DEMO_SIZE=450x900 ;;
    estrecho-conversacion) scene_env chat-claude; export TITAN_AGENT_DEMO_SIZE=450x900 ;;
    estrecho-pregunta) scene_env chat-pregunta; export TITAN_AGENT_DEMO_SIZE=450x900 ;;
    estrecho-editor) scene_env chat-claude; export TITAN_AGENT_DEMO_SIZE=450x900 TITAN_AGENT_DEMO_NARROW=editor TITAN_AGENT_DEMO_KEYS="{pause 3000}Cambia solo el orden de la lista:{enter}{enter}- primero los tests{enter}luego el código{enter}{enter}{enter}Sin tocar el servidor." ;;
    estrecho-editor-menu) scene_env chat-claude; export TITAN_AGENT_DEMO_SIZE=450x900 TITAN_AGENT_DEMO_NARROW=editor TITAN_AGENT_DEMO_KEYS="{pause 3000}/m" ;;
    estrecho-respondida) export TITAN_AGENT_DEMO_SIZE=450x900 TITAN_AGENT_DEMO_NARROW=inbox TITAN_AGENT_DEMO_KEYS="{pause 3000}{down 122 243}{up 122 243}{pause 1500}"; DEMO_HOOK=orden ;;
    estrecho-detalle) scene_env chat-claude; export TITAN_AGENT_DEMO_SIZE=450x900 TITAN_AGENT_DEMO_NARROW=detail ;;
    *) die "escena desconocida: $1 (demo.sh escenas)" ;;
  esac
}

display_env() {
  export WAYLAND_DISPLAY="${WAYLAND_DISPLAY:-wayland-1}" XDG_RUNTIME_DIR="$RUNTIME"
  export DBUS_SESSION_BUS_ADDRESS="${DBUS_SESSION_BUS_ADDRESS:-unix:path=$RUNTIME/bus}"
}

up() {
  [ -x "$BIN/titan-agentd" ] || die "falta $BIN/titan-agentd (cargo build -p titan-agent -p titan-agentd)"
  down >/dev/null
  mkdir -p "$RUN" "$DIR"
  python3 -I "$KIT/datos.py" "$DIR" >/dev/null
  nohup python3 -I "$KIT/appserver.py" "$RUN/codex.sock" "$DIR/codex.json" >"$DIR/appserver.log" 2>&1 &
  echo $! >"$RUN/appserver.pid"
  HOME="$DIR/casa" TITAN_AGENTD_SOCKET="$RUN/agentd.sock" TITAN_AGENTD_CLAUDE="$KIT/bin/claude" \
    TITAN_AGENTD_CODEX="$KIT/bin/codex" TITAN_AGENTD_POLL_MS=1000 TITAN_AGENT_CONFIG_DIR="$DIR/config" \
    nohup "$BIN/titan-agentd" >"$DIR/daemon.log" 2>&1 &
  echo $! >"$RUN/daemon.pid"
  sleep 1
  alive daemon || die "el daemon no arrancó: $DIR/daemon.log"
  echo "demo en marcha: datos en $DIR, daemon privado en $RUN/agentd.sock"
}

down() {
  stop ui
  stop daemon
  stop appserver
  echo "demo parada"
}

# Drops the TITAN_AGENT_* variables inherited from the caller's shell, so a
# variable left over from a hand test never changes a scene (the daemon's
# TITAN_AGENTD_* are set explicitly where they are used).
clean_env() {
  for var in $(env | sed -n 's/^\(TITAN_AGENT_[A-Za-z0-9_]*\)=.*/\1/p'); do
    unset "$var"
  done
}

ui() {
  [ $# -eq 1 ] || die "uso: demo.sh ui <escena>"
  describe "$1" >/dev/null || die "escena desconocida: $1 (demo.sh escenas)"
  [ -x "$BIN/titan-agent" ] || die "falta $BIN/titan-agent (cargo build -p titan-agent)"
  alive daemon || die "la demo no está en marcha (demo.sh up)"
  stop ui
  # The size of the panes that a scene before left.
  rm -f "$DIR/config/panes.json" "$DIR"/config/*/panes.json
  (
    display_env
    clean_env
    # shot turns the hover styles off (NOHOVER), probar keeps them.
    [ -z "${NOHOVER:-}" ] || export TITAN_AGENT_DEMO_NO_HOVER=1
    export TITAN_AGENT_DEMO_SIZE="$SIZE"
    scene_env "$1"
    export HOME="$DIR/casa" TITAN_AGENTD_SOCKET="$RUN/agentd.sock" TITAN_AGENT_CONFIG_DIR="$DIR/config"
    # If the private daemon dies, the window starts another one with its
    # own environment: it must also get the fake CLIs, never the real ones.
    export TITAN_AGENTD_CLAUDE="$KIT/bin/claude" TITAN_AGENTD_CODEX="$KIT/bin/codex" TITAN_AGENTD_POLL_MS=1000
    nohup "$BIN/titan-agent" >"$DIR/ui.log" 2>&1 &
    echo $! >"$RUN/ui.pid"
    # A Claude Code hook as the session would send it (titan-agentd hook):
    # it waits until it is answered.
    # The one of the scene before goes away first.
    # shellcheck disable=SC2046
    [ ! -f "$RUN/hook.pid" ] || kill $(cat "$RUN/hook.pid") 2>/dev/null || true
    rm -f "$RUN/hook.pid"
    # DEMO_HOOK may name several, separated by spaces.
    for hook in ${DEMO_HOOK:-}; do
      "$BIN/titan-agentd" hook --socket "$RUN/agentd.sock" \
        <"$DIR/hook-$hook.json" >>"$DIR/hook.log" 2>&1 &
      echo $! >>"$RUN/hook.pid"
    done
  )
}

# Runs a KWin script and prints what it printed (journal lines with $2).
kwin() {
  js="$RUN/kwin-$2.js"
  printf '%s\n' "$1" >"$js"
  since=$(date '+%Y-%m-%d %H:%M:%S')
  qdbus6 org.kde.KWin /Scripting org.kde.kwin.Scripting.loadScript "$js" "$2" >/dev/null
  qdbus6 org.kde.KWin /Scripting org.kde.kwin.Scripting.start >/dev/null
  sleep 0.5
  qdbus6 org.kde.KWin /Scripting org.kde.kwin.Scripting.unloadScript "$2" >/dev/null 2>&1 || true
  journalctl --user --since "$since" 2>/dev/null | grep "$2 pid " | tail -1 | sed 's/.* pid //'
  rm -f "$js"
}

active_pid() {
  kwin "const a = workspace.activeWindow; print(\"$1 pid \" + (a ? a.pid : -1));" "$1"
}

focus() {
  kwin "const ws = workspace.windowList ? workspace.windowList() : workspace.clientList();
for (const w of ws) { if (w.pid === $1 && w.normalWindow) { workspace.activeWindow = w; } }
const a = workspace.activeWindow; print(\"$2 pid \" + (a ? a.pid : -1));" "$2"
}

# Starts the demo for this command if it is not running, and stops it when
# the command ends, however it ends.
session() {
  alive daemon && return 0
  trap 'down >/dev/null' EXIT
  trap 'exit 130' INT TERM HUP
  up
}

# Exit status of shot when the capture was refused because another window
# had the focus (the user is using the desktop): worth another try.
FOCUS=3

shot() {
  [ $# -ge 1 ] && [ $# -le 2 ] || die "uso: demo.sh shot <escena> [fichero.png]"
  # A failed capture returns 1 (or FOCUS) instead of exiting, so shots goes on.
  miss() { echo "demo: $*" >&2; return 1; }
  out=${2:-$SHOTS/$1.png}
  # The size the scene asks for (scene_env runs in a subshell: no leak).
  want=$(clean_env; TITAN_AGENT_DEMO_SIZE="$SIZE"; scene_env "$1"; printf %s "$TITAN_AGENT_DEMO_SIZE")
  mkdir -p "$(dirname "$out")"
  # An old capture with this name must not survive a failed one.
  rm -f "$out"
  # The window opens under the pointer: without hover styles a capture does
  # not depend on where it was left (probar keeps them, for the user).
  NOHOVER=1
  ui "$1"
  # A key script types for a while after the window opens: give it time.
  keys=$(clean_env; scene_env "$1"; printf %s "${TITAN_AGENT_DEMO_KEYS:-}")
  sleep "$WAIT"
  if [ -n "$keys" ]; then
    # The window says when its key script is done (20 s at most).
    n=0
    while [ "$n" -lt 40 ] && ! grep -q "guion de teclas terminado" "$DIR/ui.log" 2>/dev/null; do
      sleep 0.5
      n=$((n + 1))
    done
    sleep 1
  fi
  display_env
  pid=$(cat "$RUN/ui.pid")
  alive ui || { miss "SIN CAPTURA de $1: la ventana se cerró: $(tail -n 2 "$DIR/ui.log")"; return 1; }
  tag="titandemo$$"
  got=$(focus "$pid" "$tag")
  if [ "$got" != "$pid" ]; then
    # A window that died (a panic) also loses the focus: say which.
    alive ui || { miss "SIN CAPTURA de $1: la ventana se cerró: $(tail -n 2 "$DIR/ui.log")"; return 1; }
    stop ui
    miss "SIN CAPTURA de $1: la ventana activa es el PID '$got', no la nuestra ($pid)"
    return "$FOCUS"
  fi
  rm -f "$out"
  spectacle -b -n -a -e -o "$out" >/dev/null 2>&1 || true
  # Checked again after capturing: if another window took the focus in
  # between, the file may show it and is deleted.
  after=$(active_pid "${tag}b")
  closed=0
  alive ui || closed=1
  stop ui
  if [ "$after" != "$pid" ]; then
    rm -f "$out"
    [ "$closed" = 0 ] || { miss "SIN CAPTURA de $1: la ventana se cerró: $(tail -n 2 "$DIR/ui.log")"; return 1; }
    miss "SIN CAPTURA de $1: el foco pasó al PID '$after' durante la captura"
    return "$FOCUS"
  fi
  [ -f "$out" ] || { miss "SIN CAPTURA de $1: spectacle no escribió $out"; return 1; }
  size=$(magick identify -format '%wx%h' "$out" 2>/dev/null || echo "?")
  if [ "$size" != "$want" ]; then
    rm -f "$out"
    miss "SIN CAPTURA de $1: mide $size y se esperaba $want"
    return 1
  fi
  echo "$1 → $out"
}

# shot, tried again (RETRIES times, RETRY_WAIT seconds apart) while the
# capture is refused only because another window had the focus. Any other
# failure is final.
shot_retry() {
  try=0
  while :; do
    status=0
    shot "$@" || status=$?
    [ "$status" -eq "$FOCUS" ] && [ "$try" -lt "$RETRIES" ] || break
    try=$((try + 1))
    echo "demo: otra ventana tenía el foco; nuevo intento de $1 en ${RETRY_WAIT} s ($try de $RETRIES)" >&2
    sleep "$RETRY_WAIT"
  done
  [ "$status" -eq 0 ] || return 1
}

case "${1:-}" in
  up) up ;;
  down) down ;;
  escenas) for s in $SCENES; do printf '%-15s %s\n' "$s" "$(describe "$s")"; done ;;
  flujos)
    # Kits that drive a real flow end to end (a service, an update…),
    # next to this one: their second line says what they test.
    for kit in "$KIT"/*.sh; do
      [ "$kit" = "$KIT/demo.sh" ] && continue
      printf '%-18s %s\n' "$(basename "$kit")" "$(sed -n '2s/^# *//p' "$kit")"
    done
    ;;
  ui) shift; ui "$@"; echo "ventana abierta (PID $(cat "$RUN/ui.pid"))" ;;
  shot) shift; session; shot_retry "$@" ;;
  shots)
    shift
    session
    failed=0
    for s in ${*:-$SCENES}; do shot_retry "$s" || failed=1; done
    exit "$failed"
    ;;
  probar)
    session
    ui "${2:-inicio}"
    echo "ventana abierta para probar a mano (PID $(cat "$RUN/ui.pid")); datos inventados."
    echo "Sigue los pasos de la nota de la tarea. Al cerrar la ventana se para todo."
    while alive ui; do sleep 1; done
    ;;
  *) sed -n '2,/^set -eu/p' "$0" | sed '$d; s/^# \{0,1\}//'; exit 2 ;;
esac
