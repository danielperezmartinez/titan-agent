#!/bin/sh
# Prueba del chat de Codex con el Codex real (docs/Decisiones/ADR-0012), en
# un daemon y una ventana aparte: socket y configuración propios en una
# carpeta temporal, sin tocar la app instalada ni su daemon. Crea un hilo de
# prueba barato (gpt-6-luna, esfuerzo bajo, solo lectura) en una carpeta de
# prueba y lo borra al acabar. El árbol muestra también tus sesiones reales:
# la prueba solo escribe en el hilo de prueba.
#
# Uso: scripts/demo/chat-real.sh <orden>
#   up      compila, crea la carpeta y el hilo de prueba e imprime su nombre
#   abrir   arranca el daemon aparte y abre la ventana; al cerrarla, para el
#           daemon
#   down    borra el hilo de prueba en Codex y la carpeta
#
# Variable: TITAN_CHAT_DIR (carpeta, por defecto en /tmp, una por checkout).
set -eu

KIT=$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd)
ROOT=$(CDPATH='' cd -- "$KIT/../.." && pwd)
DIR=${TITAN_CHAT_DIR:-${TMPDIR:-/tmp}/titan-agent-chat-$(printf %s "$ROOT" | cksum | cut -d' ' -f1)}
BIN="$ROOT/target/debug"

case "${1:-}" in
up)
    (cd "$ROOT" && cargo build -q -p titan-agent -p titan-agentd)
    rm -rf "$DIR"
    mkdir -p "$DIR/prueba-chat" "$DIR/config"
    printf 'lista de la compra: pan, leche\n' > "$DIR/prueba-chat/notas.txt"
    codex exec --json --skip-git-repo-check -m gpt-6-luna -c model_reasoning_effort=low -s read-only \
        -C "$DIR/prueba-chat" "Di solo: listo para la prueba del chat" < /dev/null \
        | sed -n 's/.*"thread_id":"\([^"]*\)".*/\1/p' | head -n 1 > "$DIR/thread"
    [ -s "$DIR/thread" ] || { echo "no se pudo crear el hilo de prueba" >&2; exit 1; }
    printf 'Hilo de prueba: %s (carpeta prueba-chat, «Di solo: listo…»)\n' "$(cat "$DIR/thread")"
    ;;
abrir)
    [ -s "$DIR/thread" ] || { echo "falta: scripts/demo/chat-real.sh up" >&2; exit 2; }
    export TITAN_AGENTD_SOCKET="$DIR/agentd.sock" TITAN_AGENT_CONFIG_DIR="$DIR/config"
    "$BIN/titan-agentd" > "$DIR/daemon.log" 2>&1 &
    daemon=$!
    trap 'kill "$daemon" 2>/dev/null || true' EXIT INT TERM
    sleep 1
    "$BIN/titan-agent" || true
    ;;
down)
    if [ -s "$DIR/thread" ]; then codex delete --force "$(cat "$DIR/thread")" || true; fi
    rm -rf "$DIR"
    ;;
*)
    sed -n '2,16p' "$0"
    exit 2
    ;;
esac
