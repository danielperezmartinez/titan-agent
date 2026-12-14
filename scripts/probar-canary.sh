#!/bin/sh
# Test the git flow of scripts/canary.sh (docs/Decisiones/ADR-0015, §2 and
# §7) in a throwaway repository, with a fake cargo and launcher: sessions one
# after another and in parallel, a conflict, changes in docs/, a build that
# fails, and the stable PR followed by `sincronizar`. It builds nothing and
# never touches the real repository or the installed canary.
# Usage: scripts/probar-canary.sh
set -eu
canary=$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd)/canary.sh
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
fail() { echo "FALLO: $*" >&2; exit 1; }
export XDG_STATE_HOME="$work/state" XDG_DATA_HOME="$work/data"
export GIT_AUTHOR_NAME=prueba GIT_AUTHOR_EMAIL=prueba@example.invalid
export GIT_COMMITTER_NAME=prueba GIT_COMMITTER_EMAIL=prueba@example.invalid
export GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_NOSYSTEM=1

# A cargo that "builds" stubs (and fails if the tree has ROMPE), and a
# launcher stub that records each install.
mkdir -p "$work/fake" "$work/installs"
cat >"$work/fake/cargo" <<EOF
#!/bin/sh
[ -e ROMPE ] && exit 101
mkdir -p target/canary
for b in titan-agent titan-agentd titan-team; do : >"target/canary/\$b"; done
cat >target/canary/titan-agent-launcher <<'L'
#!/bin/sh
n=\$(ls "$work/installs" | wc -l)
cp "\$(dirname "\$0")/../build.json" "$work/installs/\$((n + 1)).json"
L
chmod +x target/canary/titan-agent-launcher
EOF
chmod +x "$work/fake/cargo"
export PATH="$work/fake:$PATH"

# origin with a main branch, and the user's clone.
git init -q -b main "$work/origin"
(cd "$work/origin" && mkdir docs && echo base >base.txt && echo nota >docs/nota.md &&
  git add . && git commit -q -m base)
git clone -q "$work/origin" "$work/repo"
cd "$work/repo"

# A session: its own worktree from origin/main, one commit.
session() {
  git worktree add -q -b "$1" "$work/$1" origin/main
  (cd "$work/$1" && printf '%s\n' "$3" >"$2" && git add "$2" && git commit -q -m "$1: $2")
}
publish() { (cd "$work/$1" && sh "$canary" publicar) >"$work/$1.log" 2>&1; }
installs() { ls "$work/installs" | wc -l | tr -d ' '; }
has() { git -C "$work/repo" cat-file -e "canary:$1" 2>/dev/null; }

# 1. One session publishes: canary is created, built and installed.
session a a.txt uno
publish a || fail "la sesión a no publicó: $(cat "$work/a.log")"
has a.txt || fail "canary no tiene a.txt"
[ "$(installs)" = 1 ] || fail "esperaba 1 instalación"
grep -q '"branch":"a"' "$work/installs/1.json" || fail "build.json sin la rama a"

# 2. Two sessions in parallel: both land, the last build has both.
session b b.txt dos
session c c.txt tres
publish b & pb=$!
publish c & pc=$!
wait $pb || fail "la sesión b no publicó: $(cat "$work/b.log")"
wait $pc || fail "la sesión c no publicó: $(cat "$work/c.log")"
has a.txt && has b.txt && has c.txt || fail "canary no junta a, b y c"
[ "$(installs)" = 3 ] || fail "esperaba 3 instalaciones"
last=$(sed 's/.*"commit":"\([0-9a-f]*\)".*/\1/' "$work/installs/3.json")
[ "$last" = "$(git rev-parse canary)" ] || fail "la última build no es canary"

# 3. A conflict is cancelled and canary does not move.
before=$(git rev-parse canary)
session d a.txt otro
publish d && fail "la sesión d publicó pese al conflicto"
grep -q conflictos "$work/d.log" || fail "sin mensaje de conflicto"
[ "$(git rev-parse canary)" = "$before" ] || fail "canary se movió con el conflicto"
[ -z "$(git -C "$work/d" status --porcelain)" ] || fail "la rebase de d quedó a medias"

# 4. Changes in docs/ are refused.
session e docs/nueva.md bóveda
publish e && fail "la sesión e publicó cambios de docs/"
grep -q "no lleva cambios de docs/" "$work/e.log" || fail "sin mensaje de docs/: $(cat "$work/e.log")"
[ "$(git rev-parse canary)" = "$before" ] || fail "canary se movió con docs/"

# 5. A build that fails puts canary back.
session f ROMPE x
publish f && fail "la sesión f publicó una build rota"
grep -q "no compila" "$work/f.log" || fail "sin mensaje de build rota: $(cat "$work/f.log")"
[ "$(git rev-parse canary)" = "$before" ] || fail "canary no volvió tras la build rota"
[ "$(installs)" = 3 ] || fail "una build rota se instaló"

# 5b. `empezar` puts a fresh session on top of canary.
git worktree add -q -b h "$work/h" origin/main
(cd "$work/h" && sh "$canary" empezar) >"$work/h.log" 2>&1 || fail "empezar falló: $(cat "$work/h.log")"
[ "$(git -C "$work/h" rev-parse HEAD)" = "$(git rev-parse canary)" ] || fail "empezar no dejó h en canary"

# 6. The stable PR: prepared from canary, squashed into main; a session
# publishes meanwhile, and `sincronizar` keeps only that one on top.
sh "$canary" preparar-pr feat/estable >/dev/null
(cd "$work/origin" && git -c advice.detachedHead=false checkout -q main &&
  git --git-dir="$work/repo/.git" diff main feat/estable | git apply &&
  git add . && git commit -q -m "estable (squash)")
session g g.txt cuatro
publish g || fail "la sesión g no publicó: $(cat "$work/g.log")"
sh "$canary" sincronizar >"$work/sync.log" 2>&1 || fail "sincronizar falló: $(cat "$work/sync.log")"
git fetch -q origin
[ "$(git rev-list --count origin/main..canary)" = 1 ] || fail "tras sincronizar, canary no tiene solo g encima de main"
has g.txt && has c.txt || fail "tras sincronizar falta contenido"
git rev-parse -q --verify refs/canary/pr >/dev/null && fail "refs/canary/pr sigue ahí"

echo "OK: canary.sh junta sesiones seguidas y en paralelo, rechaza conflictos, docs/ y builds rotas, y se sincroniza tras la PR"
