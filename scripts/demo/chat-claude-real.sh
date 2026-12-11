#!/bin/sh
# Prueba del chat de Claude Code con el Claude Code real (ADR-0012 §3).
# En un daemon y una ventana aparte: socket y configuración propios en una
# carpeta temporal, sin tocar la app instalada ni su daemon. Crea una sesión
# de prueba barata en segundo plano (haiku, esfuerzo bajo) en una carpeta de
# prueba, con los hooks de este daemon, y la para y la borra al acabar. El
# árbol muestra también tus sesiones reales: la prueba solo escribe en la
# sesión de prueba.
#
# Uso: scripts/demo/chat-claude-real.sh <orden>
#   up      compila, crea la carpeta y la sesión de prueba e imprime su id
#   abrir   arranca el daemon aparte y abre la ventana; al cerrarla, para el
#           daemon
#   down    para y borra la sesión de prueba (claude stop y rm) y la carpeta
#
# Variable: TITAN_CHAT_DIR (carpeta, por defecto en /tmp, una por checkout).
set -eu

KIT=$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd)
ROOT=$(CDPATH='' cd -- "$KIT/../.." && pwd)
DIR=${TITAN_CHAT_DIR:-${TMPDIR:-/tmp}/titan-agent-chat-claude-$(printf %s "$ROOT" | cksum | cut -d' ' -f1)}
BIN="$ROOT/target/debug"

case "${1:-}" in
up)
    (cd "$ROOT" && cargo build -q -p titan-agent -p titan-agentd)
    rm -rf "$DIR"
    mkdir -p "$DIR/prueba-claude" "$DIR/config"
    printf 'lista de la compra: pan, leche\n' > "$DIR/prueba-claude/notas.txt"
    settings=$("$BIN/titan-agentd" --socket "$DIR/agentd.sock" --print-hook-settings)
    out=$(cd "$DIR/prueba-claude" && claude --bg -n "prueba-chat-claude" --model haiku --effort low \
        --settings "$settings" -- "Di solo: listo para la prueba del chat" < /dev/null)
    printf '%s\n' "$out" | sed -n 's/.*backgrounded · \([^ ]*\) · .*/\1/p' | head -n 1 > "$DIR/session"
    [ -s "$DIR/session" ] || { printf '%s\n' "$out" >&2; echo "no se pudo crear la sesión de prueba" >&2; exit 1; }
    printf 'Sesión de prueba: %s (carpeta prueba-claude, «Di solo: listo…»)\n' "$(cat "$DIR/session")"
    ;;
abrir)
    [ -s "$DIR/session" ] || { echo "falta: scripts/demo/chat-claude-real.sh up" >&2; exit 2; }
    export TITAN_AGENTD_SOCKET="$DIR/agentd.sock" TITAN_AGENT_CONFIG_DIR="$DIR/config"
    "$BIN/titan-agentd" > "$DIR/daemon.log" 2>&1 &
    daemon=$!
    trap 'kill "$daemon" 2>/dev/null || true' EXIT INT TERM
    sleep 1
    "$BIN/titan-agent" || true
    ;;
down)
    if [ -s "$DIR/session" ]; then
        claude stop "$(cat "$DIR/session")" || true
        claude rm "$(cat "$DIR/session")" || true
    fi
    rm -rf "$DIR"
    ;;
*)
    sed -n '2,17p' "$0"
    exit 2
    ;;
esac
