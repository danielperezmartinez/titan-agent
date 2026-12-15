#!/bin/sh
# The local canary (docs/Decisiones/ADR-0015): a second titan-agent installed
# next to the stable one and updated from this machine, without a PR.
#
# Every session that works on the canary has its own branch and worktree.
# The local branch `canary` gathers the changes of all of them; it is built
# in its own worktree (shared by every session, so builds are incremental)
# and installed as a numbered build. One publish at a time: a lock queues the
# rest. Nothing here pushes, tags or opens a PR.
#
# Usage: scripts/canary.sh <orden>
#   empezar             put this session's branch on top of `canary`
#   publicar [--comprobar]
#                       add this branch's commits to `canary`, build and
#                       install (--comprobar also runs clippy and the tests)
#   estado              what `canary` has and which build is installed
#   anterior            go back to the previous installed build
#   preparar-pr <rama>  create <rama> from `canary` for the stable PR
#   sincronizar         put `canary` back on origin/main (after that PR)
set -eu

die() { echo "canary: $*" >&2; exit 1; }
say() { echo "canary: $*"; }

git rev-parse --git-dir >/dev/null 2>&1 || die "no estás en el repositorio de titan-agent"
state="${XDG_STATE_HOME:-$HOME/.local/state}/titan-agent-canary"
src="$state/src"
data="${XDG_DATA_HOME:-$HOME/.local/share}"
case $data in /*) ;; *) data="$HOME/.local/share" ;; esac
root="$data/titan-agent-canary"
bins="titan-agent titan-agentd titan-team titan-agent-launcher"

short() { git rev-parse --short "$1"; }

# Waits for any other publish (or sync) of the canary to finish.
take_lock() {
  mkdir -p "$state"
  exec 9>"$state/lock"
  if ! flock -n 9; then
    say "otra sesión está publicando en la canary; esperando…"
    flock 9
  fi
}

# The `canary` branch, created from origin/main the first time.
ensure_branch() {
  git rev-parse -q --verify refs/heads/canary >/dev/null && return
  base=origin/main
  git rev-parse -q --verify "$base" >/dev/null || base=main
  git branch canary "$base"
  say "rama canary creada desde $base"
}

# The worktree where `canary` is built, shared by every session.
ensure_worktree() {
  if [ -d "$src/.git" ] || [ -f "$src/.git" ]; then
    return
  fi
  git worktree prune
  mkdir -p "$state"
  git worktree add -q "$src" canary
  say "carpeta de compilación de la canary creada en $src"
}

# This session's branch, clean and not `canary` itself.
session_branch() {
  branch=$(git symbolic-ref -q --short HEAD) || die "HEAD no está en una rama"
  [ "$branch" != canary ] || die "trabaja en una rama propia, no en canary"
  if ! git diff --quiet || ! git diff --cached --quiet; then
    die "hay cambios sin commitear: haz commit (local, sin push) y repite"
  fi
}

# Moves this branch's own commits on top of `canary`. A branch made from
# origin/main (a fresh session worktree) brings only the commits that are
# not in origin/main; one made from `canary` is rebased as it is.
onto_canary() {
  git fetch -q origin main 2>/dev/null || say "sin red: uso el origin/main que ya hay"
  all=$(git rev-list --count HEAD ^canary)
  own=$(git rev-list --count HEAD ^canary ^origin/main)
  if [ "$all" -ne "$own" ]; then
    git rebase -q --onto canary origin/main || {
      git rebase --abort
      die "hay conflictos con canary: resuélvelos con 'git rebase --onto canary origin/main' y repite"
    }
  else
    git rebase -q canary || {
      git rebase --abort
      die "hay conflictos con canary: resuélvelos con 'git rebase canary' y repite"
    }
  fi
  if git diff --name-only canary HEAD -- docs | grep -q .; then
    die "la canary no lleva cambios de docs/: la bóveda va a main en un commit propio (docs/README.md, Publicación)"
  fi
}

# Builds `canary` in its worktree and installs it. On a failed build,
# `canary` goes back to $1 so the next session starts from code that builds.
build_and_install() {
  previous=$1 branch=$2 check=$3
  cd "$src"
  free=$(df -P . | awk 'NR == 2 { gsub(/%/, "", $5); print 100 - $5 }')
  if [ "$free" -lt 15 ]; then
    say "aviso: solo queda un $free % libre en el disco"
  fi
  if [ "$check" = yes ]; then
    say "comprobando (clippy y tests)…"
    if ! cargo clippy -q --workspace --all-targets -- -D warnings || ! cargo test -q --workspace; then
      git reset -q --hard "$previous"
      die "las comprobaciones fallan; canary vuelve a $(short "$previous")"
    fi
  fi
  say "compilando $(short HEAD)…"
  if ! TITAN_AGENT_CHANNEL=canary cargo build -q --profile canary \
    -p titan-agent -p titan-agentd -p titan-team -p titan-agent-launcher; then
    git reset -q --hard "$previous"
    die "no compila; canary vuelve a $(short "$previous")"
  fi
  stage=$(mktemp -d)
  trap 'rm -rf "$stage"' EXIT
  mkdir -p "$stage/bin"
  for b in $bins; do
    cp "target/canary/$b" "$stage/bin/$b"
  done
  subject=$(git log -1 --format=%s | sed 's/\\/\\\\/g; s/"/\\"/g')
  printf '{"build":0,"commit":"%s","branch":"%s","subject":"%s","built_at":"%s"}\n' \
    "$(git rev-parse HEAD)" "$branch" "$subject" "$(date -Iseconds)" >"$stage/build.json"
  "$stage/bin/titan-agent-launcher" install
  say "si la canary está abierta, su cabecera ofrece «reiniciar»; si no, ábrela con titan-agent-canary"
}

publish() {
  check=no
  [ "${1:-}" = --comprobar ] && check=yes
  session_branch
  ensure_branch
  take_lock
  ensure_worktree
  previous=$(git rev-parse canary)
  onto_canary
  head=$(git rev-parse HEAD)
  (cd "$src" && git merge -q --ff-only "$head") ||
    die "no se pudo avanzar canary a $(short "$head")"
  if [ "$head" = "$previous" ]; then
    say "canary ya tenía estos commits; vuelvo a compilarla"
  else
    say "canary avanza de $(short "$previous") a $(short "$head") con:"
    git log --format='  %h %s' "$previous..$head"
  fi
  build_and_install "$previous" "$branch" "$check"
}

start() {
  session_branch
  ensure_branch
  onto_canary
  say "rama $branch sobre canary ($(short canary)); publica con scripts/canary.sh publicar"
}

status() {
  ensure_branch
  say "rama canary: $(git log -1 --format='%h %s' canary)"
  git rev-parse -q --verify origin/main >/dev/null &&
    git log --format='  %h %s' origin/main..canary
  if [ -L "$root/current" ]; then
    current=$(readlink "$root/current")
    say "instalada: build ${current#builds/}"
    cat "$root/current/build.json" 2>/dev/null || true
  else
    say "la canary no está instalada"
  fi
}

previous_build() {
  [ -x "$root/titan-agent-launcher" ] || die "la canary no está instalada"
  "$root/titan-agent-launcher" anterior
}

prepare_pr() {
  [ $# -eq 1 ] || die "uso: scripts/canary.sh preparar-pr <rama>"
  ensure_branch
  take_lock
  git branch "$1" canary
  git update-ref refs/canary/pr canary
  say "rama $1 creada en $(short canary)"
  say "sube la versión en ella, abre la PR y, cuando esté integrada, ejecuta scripts/canary.sh sincronizar"
}

sync() {
  ensure_branch
  take_lock
  ensure_worktree
  git fetch -q origin main
  previous=$(git rev-parse canary)
  cd "$src"
  if git rev-parse -q --verify refs/canary/pr >/dev/null; then
    # The commits up to refs/canary/pr are already in main (squashed): only
    # the ones published after preparar-pr stay on top.
    git rebase -q --onto origin/main refs/canary/pr || {
      git rebase --abort
      die "no se pudo poner canary sobre origin/main; resuélvelo en $src"
    }
  else
    git rebase -q origin/main || {
      git rebase --abort
      die "no se pudo poner canary sobre origin/main; resuélvelo en $src"
    }
  fi
  say "canary sobre origin/main: $(git log -1 --format='%h %s')"
  build_and_install "$previous" canary no
  git update-ref -d refs/canary/pr 2>/dev/null || true
}

command=${1:-}
[ $# -gt 0 ] && shift
case $command in
  empezar) start ;;
  publicar) publish "$@" ;;
  estado) status ;;
  anterior) previous_build ;;
  preparar-pr) prepare_pr "$@" ;;
  sincronizar) sync ;;
  -h | --help | "") sed -n '2,/^set -eu/p' "$0" | sed '$d; s/^# \{0,1\}//' ;;
  *) die "orden desconocida: $command (--help)" ;;
esac
