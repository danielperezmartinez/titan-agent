#!/usr/bin/env python3
"""Invented data for the titan-agent demo kit (scripts/demo/demo.sh).

Usage: python3 -I datos.py <dir>

Writes, under <dir>, everything the private daemon reads, with timestamps
relative to now so the "working" states look live:

- casa/: a fake HOME with the Claude Code transcripts that give each
  session its model, and the demo projects under casa/dev/. Not "home/":
  a path ending in home/dev reads as a personal folder to gitleaks.
- agents.json: what the fake `claude agents --json` prints.
- codex.json: threads, items and quota served by the fake app-server.
- casa/dev/titan-ssh/.agents/: a team.toml and the events of three team
  runs: two directed by "sftp renombrar" (one in progress, one waiting on the
  user) and one by "sincronizar hosts", a second director in a worktree of
  the same project (two teams in one project).
- imagenes/: two drawn "captures" for the scenes with attached images.
- config/projects.json: the imported projects (ADR-0014, read by the daemon
  through TITAN_AGENT_CONFIG_DIR): titan-ssh, recetas (no sessions, but a
  team task with no director session: the daemon finds it because recetas
  is imported) and borrado (its folder is gone); web-notas is left out, so
  its sessions go to "otras carpetas".

Every name, path, message and number here is made up: never put real
sessions, users, hosts or paths in it.
"""

import json
import os
import struct
import sys
import time
import zlib

if len(sys.argv) != 2:
    sys.exit("usage: datos.py <dir>")
DIR = os.path.abspath(sys.argv[1])
HOME = os.path.join(DIR, "casa")
DEV = os.path.join(HOME, "dev")
SSH = os.path.join(DEV, "titan-ssh")
WEB = os.path.join(DEV, "web-notas")
RECETAS = os.path.join(DEV, "recetas")
# A Claude Code worktree of titan-ssh: its sessions fold into the project.
SYNC = os.path.join(SSH, ".claude", "worktrees", "sincronizar")
NOW_MS = int(time.time() * 1000)
NOW_S = NOW_MS // 1000


def write(path, text):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w", encoding="utf-8") as f:
        f.write(text)


def escaped(cwd):
    return "".join("-" if c in "/.\\:" else c for c in cwd)


# --- Claude Code sessions (fake `claude agents --json`) --------------------

CLAUDE = [
    # id, sessionId, cwd, kind, status, state, name, minutes ago, model
    ("d1r3c70r", "00000000-0000-4000-8000-0000000000d1", SSH, "background", "busy", None,
     "titan-ssh: sftp renombrar", 25, "claude-opus-5-5"),
    ("r3v1s4r0", "00000000-0000-4000-8000-0000000000d2", SSH, "interactive", "waiting", "blocked",
     "repasar el changelog", 80, "claude-sonnet-5-5"),
    ("w3bn0t45", "00000000-0000-4000-8000-0000000000d3", WEB, "background", "waiting", "blocked",
     "web-notas: maqueta del editor", 12, "claude-opus-5-5"),
    ("5yncd1r3", "00000000-0000-4000-8000-0000000000d4", SYNC, "background", "idle", None,
     "titan-ssh: sincronizar hosts", 40, "claude-opus-5-5"),
]


def cl(entry):
    """One line of a Claude Code transcript (compact JSON, as Claude writes it)."""
    return json.dumps(entry, ensure_ascii=False, separators=(",", ":"))


def cl_user(uuid, text):
    return cl({"type": "user", "uuid": uuid, "message": {"role": "user", "content": text}})


# Tokens in the context of the session being written.
CONTEXT = [0]


def cl_assistant(uuid, model, parts):
    return cl({"type": "assistant", "uuid": uuid, "effort": "high",
               "message": {"model": model, "content": parts,
                           "usage": {"input_tokens": 2, "cache_read_input_tokens": CONTEXT[0],
                                     "cache_creation_input_tokens": 998}}})


def cl_result(uuid, tool, text, error=False):
    return cl({"type": "user", "uuid": uuid, "message": {"role": "user", "content": [
        {"type": "tool_result", "tool_use_id": tool, "content": text, "is_error": error}]}})


def cl_conversation(sid, model):
    """An invented conversation for the chat of each Claude session."""
    end = cl({"type": "system", "subtype": "turn_duration", "durationMs": 41000})
    if sid.endswith("d4"):
        return [
            cl_user("s1", "Sincroniza la lista de hosts con el fichero del equipo y dime qué cambia."),
            cl_assistant("s2", model, [{"type": "thinking", "thinking": "", "signature": "demo"}]),
            cl_assistant("s3", model, [{"type": "tool_use", "id": "st1", "name": "Bash",
                                        "input": {"command": "cargo test -p shared hosts",
                                                  "description": "Tests de hosts"}}]),
            cl_result("s4", "st1", "running 12 tests\ntest hosts::carga ... ok\n"
                      "test hosts::duplicados ... ok\ntest hosts::orden ... ok\n"
                      "test hosts::maximo ... ok\ntest hosts::vacio ... ok\n\n"
                      "test result: ok. 12 passed"),
            cl_assistant("s5", model, [{"type": "tool_use", "id": "st2", "name": "Edit",
                                        "input": {"file_path": "crates/shared/src/hosts.rs",
                                                  "old_string": "const MAX: usize = 32;",
                                                  "new_string": "const MAX: usize = 64;"}}]),
            cl_result("s6", "st2", "ok"),
            cl_assistant("s7", model, [{"type": "tool_use", "id": "st3", "name": "TodoWrite",
                                        "input": {"todos": [
                                            {"content": "Leer el fichero del equipo", "status": "completed"},
                                            {"content": "Fusionar sin duplicados", "status": "completed"},
                                            {"content": "Probar con 64 hosts", "status": "in_progress"}]}}]),
            cl_assistant("s8", model, [{"type": "text", "text":
                "## Hosts sincronizados\n\n- **3 nuevos**: `nas`, `rpi-salon`, `vps-2`\n"
                "- 1 renombrado: `old-vps` → `vps-1`\n\nSubo el máximo a 64 en `hosts.rs`."}]),
            cl_user("s9", "Compara las dos opciones para los duplicados.\n\n"
                          "Ten en cuenta:\n- el orden de la lista\n- los alias"),
            cl_assistant("s10", model, [{"type": "text", "text":
                "Las dos quitan los duplicados, pero no conservan lo mismo.\n\n"
                "La primera recorre la lista una vez.\nLa segunda la ordena antes, y por eso pierde el "
                "orden que le dio el usuario.\n\n"
                "| Opción | Orden | Alias |\n|---|---|---|\n"
                "| Conjunto de vistos | se conserva | gana el primero |\n"
                "| Ordenar y comparar | se pierde | gana el último |\n\n"
                "```rust\nlet mut vistos = HashSet::new();\n"
                "hosts.retain(|h| vistos.insert(h.nombre.clone()));\n```\n\n"
                "1. Uso la primera.\n2. Añado un test con alias repetidos."}]),
            end,
        ]
    if sid.endswith("d3"):
        return [
            cl_user("w1", "Maqueta el editor con la barra lateral a la izquierda."),
            cl_assistant("w2", model, [{"type": "text", "text": "Preparo la maqueta en `src/editor/`."}]),
            cl_assistant("w3", model, [{"type": "tool_use", "id": "wt1", "name": "Write",
                                        "input": {"file_path": "src/editor/layout.css",
                                                  "content": ".editor { display: grid; }"}}]),
        ]
    return [
        cl_user("d1", "Dirige el encargo sftp-renombrar con el equipo."),
        cl_assistant("d2", model, [{"type": "tool_use", "id": "dt1", "name": "Bash",
                                    "input": {"command": "bin/team ask revisor sftp-renombrar --gate"}}]),
    ]

os.makedirs(SYNC, exist_ok=True)
agents = []
for short, sid, cwd, kind, status, state, name, ago, model in CLAUDE:
    entry = {"id": short, "pid": 1, "cwd": cwd, "kind": kind, "status": status,
             "startedAt": NOW_MS - ago * 60_000, "sessionId": sid, "name": name}
    if state:
        entry["state"] = state
    agents.append(entry)
    transcript = os.path.join(HOME, ".claude", "projects", escaped(cwd), sid + ".jsonl")
    # Compact JSON: the daemon looks for `"model":"claude-…"` in the tail.
    CONTEXT[0] = {"d1r3c70r": 742_000, "5yncd1r3": 181_000}.get(short, 63_000)
    mode = cl({"type": "permission-mode", "permissionMode": "auto"})
    write(transcript, "\n".join(cl_conversation(sid, model) + [mode]) + "\n")
# Past sessions of titan-ssh (ADR-0025): `claude agents --json --all` gives
# them without a process, stopped or done; their transcripts are as old as
# their last activity. One's worktree is gone.
PAST = [
    # id, sessionId, cwd, state, name, hours ago, first message
    ("r3c0n3c7", "00000000-0000-4000-8000-0000000000e1", SYNC, "stopped",
     "titan-ssh: reconexión al despertar", 15, "Reconecta las sesiones SSH al volver de la suspensión."),
    ("h014h014", "00000000-0000-4000-8000-0000000000e2", SSH, "stopped", "HOLA", 15.2, "hola"),
    ("p4r4p3r7", "00000000-0000-4000-8000-0000000000e3",
     os.path.join(SSH, ".claude", "worktrees", "puertos"), "done",
     "titan-ssh: reenvío de puertos", 50, "Añade el reenvío de puertos local con su test."),
    ("73m405cu", "00000000-0000-4000-8000-0000000000e4", SSH, "done",
     "titan-ssh: tema oscuro", 74, "Revisa los colores del tema oscuro en la lista de hosts."),
]
# Many older ones, as in a project used for months: the summary draws the
# first 25 and «mostrar más» the rest (scenes historial-largo*).
TOPICS = ["claves", "túneles", "alias", "copias", "registro", "proxy", "agente", "sftp",
          "terminal", "colores", "atajos", "hosts"]
for n in range(40):
    topic = TOPICS[n % len(TOPICS)]
    PAST.append((f"o1d{n:05d}", f"00000000-0000-4000-8000-0000000010{n:02d}", SSH,
                 "done", f"titan-ssh: {topic} {n // len(TOPICS) + 1}", 100 + 30 * n,
                 f"Repasa {topic} en la versión {n // len(TOPICS) + 1}."))
for short, sid, cwd, state, name, hours, first in PAST:
    at = NOW_MS - int(hours * 3_600_000)
    agents.append({"id": short, "cwd": cwd, "kind": "background", "state": state,
                   "startedAt": at - 1_800_000, "sessionId": sid, "name": name})
    transcript = os.path.join(HOME, ".claude", "projects", escaped(cwd), sid + ".jsonl")
    write(transcript, "\n".join([
        cl_user(sid[-2:] + "1", first),
        cl_assistant(sid[-2:] + "2", "claude-sonnet-5-5", [{"type": "text", "text": "Hecho."}]),
    ]) + "\n")
    os.utime(transcript, (at / 1000, at / 1000))
write(os.path.join(DIR, "agents.json"), json.dumps(agents))
# The roster of Claude Code's daemon: «sincronizar hosts» was launched by
# «sftp renombrar» and hangs from it in the tree (ADR-0024). Invented keys.
write(os.path.join(HOME, ".claude", "daemon", "roster.json"), json.dumps({"proto": 1, "workers": {
    "5yncd1r3": {"sessionId": "00000000-0000-4000-8000-0000000000d4", "rvAuth": "demo",
                 "dispatch": {"env": {"CLAUDE_CODE_LAUNCHED_BY_SESSION_IDS":
                                      "00000000-0000-4000-8000-0000000000d1"}}},
    "d1r3c70r": {"sessionId": "00000000-0000-4000-8000-0000000000d1",
                 "dispatch": {"env": {"CLAUDE_CODE_LAUNCHED_BY_SESSION_IDS": ","}}}}}))

# The inputs of Claude Code's hook: a plan and a question (scenes chat-plan and
# chat-pregunta).
write(os.path.join(DIR, "hook-pregunta.json"), json.dumps({
    "session_id": "00000000-0000-4000-8000-0000000000d3", "cwd": WEB,
    "hook_event_name": "PermissionRequest", "tool_name": "AskUserQuestion",
    "tool_input": {"questions": [{"question": "¿Dónde pongo la barra lateral?", "header": "Barra",
        "multiSelect": False, "options": [
            {"label": "Izquierda", "description": "como en la maqueta"},
            {"label": "Derecha", "description": "junto a la vista previa"}]}]}}, ensure_ascii=False))
# Several questions, one of several options and one long (scenes
# chat-preguntas*).
write(os.path.join(DIR, "hook-preguntas.json"), json.dumps({
    "session_id": "00000000-0000-4000-8000-0000000000d3", "cwd": WEB,
    "hook_event_name": "PermissionRequest", "tool_name": "AskUserQuestion",
    "tool_input": {"questions": [
        {"question": "¿Dónde pongo la barra lateral?", "header": "Barra", "multiSelect": False,
         "options": [{"label": "Izquierda", "description": "como en la maqueta"},
                     {"label": "Derecha", "description": "junto a la vista previa"}]},
        {"question": "¿Qué paneles entran en la primera versión del editor?", "header": "Paneles",
         "multiSelect": True,
         "options": [{"label": "Esquema", "description": "los títulos del documento, para saltar entre ellos"},
                     {"label": "Vista previa", "description": "el resultado a la derecha mientras se escribe, "
                      "con el mismo estilo que la página publicada y desplazándose a la vez que el texto"},
                     {"label": "Historial", "description": "las versiones guardadas"}]},
        {"question": "Las notas sueltas de la maqueta, las capturas viejas y los dos ficheros de estilos "
                     "que ya no se usan siguen en la carpeta del editor: ¿los borro ahora en este mismo "
                     "cambio o los dejo para una tarea aparte cuando el editor esté terminado?",
         "header": "Limpieza", "multiSelect": False,
         "options": [{"label": "Borrarlos ahora", "description": "un cambio más grande, pero la carpeta queda limpia"},
                     {"label": "Tarea aparte", "description": "este cambio solo trae el editor"}]}]}},
    ensure_ascii=False))
write(os.path.join(DIR, "hook-plan.json"), json.dumps({
    "session_id": "00000000-0000-4000-8000-0000000000d3", "cwd": WEB,
    "hook_event_name": "PermissionRequest", "tool_name": "ExitPlanMode",
    "tool_input": {"plan": "## Plan\n\n1. Leer `hosts.toml` del equipo\n2. Fusionar sin duplicados\n"
                            "3. Subir el máximo a 64 y probarlo"}}, ensure_ascii=False))

# More requests at once, of other sessions, for the narrow window's inbox
# (scenes estrecho-*): a command of «repasar el changelog», which waits, and
# an edit of «maqueta del editor». A hook of a session without a dialog is
# taken as answered in the terminal (settle).
write(os.path.join(DIR, "hook-orden.json"), json.dumps({
    "session_id": "00000000-0000-4000-8000-0000000000d2", "cwd": SSH,
    "hook_event_name": "PermissionRequest", "tool_name": "Bash",
    "tool_input": {"command": "git log --oneline v0.6.0..HEAD", "description": "Lista los cambios desde la 0.6.0"}},
    ensure_ascii=False))
write(os.path.join(DIR, "hook-edicion.json"), json.dumps({
    "session_id": "00000000-0000-4000-8000-0000000000d3", "cwd": WEB,
    "hook_event_name": "PermissionRequest", "tool_name": "Edit",
    "tool_input": {"file_path": os.path.join(WEB, "src", "editor", "barra.css"),
                   "old_string": ".barra {\n  width: 240px;\n}\n",
                   "new_string": ".barra {\n  width: 280px;\n  border-right: 1px solid var(--linea);\n}\n"}},
    ensure_ascii=False))

# --- Team of titan-ssh: team.toml and events --------------------------------

write(os.path.join(SSH, ".agents", "team.toml"),
      'version = 1\nname = "titan-ssh"\nstate_dir = ".agents/state"\n')
ROLES = [
    {"name": "director", "cli": "claude", "model": "opus", "effort": None, "sandbox": None},
    {"name": "disenador_tests", "cli": "codex", "model": "gpt-6.1-sol", "effort": "medium",
     "sandbox": "workspace-write"},
    {"name": "mecanico", "cli": "codex", "model": "gpt-6-luna", "effort": "medium",
     "sandbox": "workspace-write"},
    {"name": "revisor", "cli": "codex", "model": "gpt-6.1-sol", "effort": "high",
     "sandbox": "read-only"},
]
DIRECTOR = "00000000-0000-4000-8000-0000000000d1"


def run(task, steps, director=DIRECTOR, folder=SSH):
    """Events of one task; each step is (seconds ago, type, fields)."""
    team = {"name": "titan-ssh", "director": "director", "roles": ROLES,
            "steps": ["disenador_tests", "revisor"], "review_role": "revisor",
            "max_review_rounds": 1}
    events = [{"v": 1, "ts_ms": NOW_MS - steps[0][0] * 1000 - 5000, "task": task,
               "type": "task_created", "director_session": director, "base": "main",
               "base_commit": "a1b2c3d", "branch": "encargo/" + task,
               "worktree": ".agents/worktrees/" + task, "team": team}]
    for ago, kind, fields in steps:
        events.append({"v": 1, "ts_ms": NOW_MS - ago * 1000, "task": task, "type": kind,
                       "director_session": director, **fields})
    path = os.path.join(folder, ".agents", "state", task, "events.jsonl")
    write(path, "".join(json.dumps(e, ensure_ascii=False) + "\n" for e in events))


def started(role, turn, model, thread=None, round_=None):
    return {"role": role, "turn": turn, "cli": "codex", "model": model,
            "effort": "high" if role == "revisor" else "medium",
            "sandbox": "read-only" if role == "revisor" else "workspace-write",
            "thread_id": thread, "review_round": round_}


def finished(role, turn, thread, text, inp, out, secs, files=(), warnings=(), status="ok"):
    return {"role": role, "turn": turn, "status": status, "duration_ms": secs * 1000,
            "thread_id": thread, "commit": "c0ffee1" if files else None,
            "usage": {"input_tokens": inp, "cached_input_tokens": inp * 9 // 10,
                      "output_tokens": out},
            "changed_files": list(files), "warnings": list(warnings), "text": text}


def brief(to, turn, text, resumed=False):
    return {"from": "director", "to": to, "turn": turn, "resumed": resumed, "text": text}


def act(role, turn, text):
    return {"role": role, "turn": turn, "text": text}


# In progress: tests and Luna done (with their checks), the reviewer working.
run("sftp-renombrar", [
    (1150, "brief_sent", brief("disenador_tests", 1, "encargo inicial")),
    (1149, "turn_started", started("disenador_tests", 1, "gpt-6.1-sol")),
    (1100, "activity", act("disenador_tests", 1, "edita crates/shared/tests/sftp_rename_acceptance.rs")),
    (1040, "activity", act("disenador_tests", 1, "$ cargo fmt --all")),
    (1000, "activity", act("disenador_tests", 1, "$ cargo test --workspace")),
    (990, "turn_finished", finished("disenador_tests", 1, "th-tests", "6 tests de aceptación (C1–C4)",
                                     98_000, 7_400, 209, ["crates/shared/tests/sftp_rename_acceptance.rs"],
                                     ["comprobación test falló (exit 101)"])),
    (950, "decision", {"by": "director", "text": "Acepto los 6 tests de Sol; fallan por falta de implementación."}),
    (900, "brief_sent", brief("mecanico", 1, "renombra los helpers de sftp.rs según la lista")),
    (899, "turn_started", started("mecanico", 1, "gpt-6-luna")),
    (860, "activity", act("mecanico", 1, "edita crates/shared/src/sftp.rs")),
    (800, "activity", act("mecanico", 1, "$ cargo fmt --all")),
    (760, "activity", act("mecanico", 1, "$ cargo fmt --all --check && cargo clippy … && cargo test …")),
    (700, "turn_finished", finished("mecanico", 1, "th-mec", "4 helpers renombrados; compuerta en verde",
                                    150_000, 12_000, 199, ["crates/shared/src/sftp.rs"])),
    (240, "brief_sent", brief("revisor", 1, "El diff a revisar es git diff a1b2c3d..HEAD")),
    (239, "turn_started", started("revisor", 1, "gpt-6.1-sol", None, 1)),
    (200, "activity", act("revisor", 1, "$ git diff a1b2c3d..HEAD --stat")),
    (60, "activity", act("revisor", 1, "$ sed -n 1,200p crates/shared/src/sftp.rs")),
])

# Waiting on the user: the reviewer's thread is open in titan-agent (busy).
run("sftp-enlaces", [
    (5400, "brief_sent", brief("disenador_tests", 1, "encargo inicial")),
    (5399, "turn_started", started("disenador_tests", 1, "gpt-6.1-sol")),
    (5250, "turn_finished", finished("disenador_tests", 1, "th-links-tests", "3 tests de aceptación",
                                     70_000, 5_100, 149, ["crates/shared/tests/symlink_acceptance.rs"])),
    (3000, "brief_sent", brief("revisor", 1, "El diff a revisar es git diff 9f8e7d6..HEAD")),
    (2999, "turn_started", started("revisor", 1, "gpt-6.1-sol", None, 1)),
    (2998, "turn_finished", finished("revisor", 1, None, "hilo de revisor abierto en titan-agent",
                                     0, 0, 1, status="busy")),
])

# A second team in the same project, directed by another session.
run("sincronizar-hosts", [
    (600, "brief_sent", brief("disenador_tests", 1, "encargo inicial")),
    (599, "turn_started", started("disenador_tests", 1, "gpt-6.1-sol")),
    (300, "activity", act("disenador_tests", 1, "edita crates/sync/tests/resume_acceptance.rs")),
    (20, "activity", act("disenador_tests", 1, "$ cargo test --workspace")),
], director="00000000-0000-4000-8000-0000000000d4")

# --- Codex threads (fake app-server) ----------------------------------------

WT = os.path.join(SSH, ".agents", "worktrees")
TESTS_PROMPT = ("Eres el DISEÑADOR DE TESTS DE ACEPTACIÓN de un equipo. El director (otro agente) "
                "implementará después la especificación de abajo.\n\n# Encargo\n\n"
                "Renombrar un fichero remoto por SFTP desde el explorador: orden `rename` del "
                "agente, error claro si el destino existe.")


def user(text):
    return {"type": "userMessage", "content": [{"type": "text", "text": text}]}


def agent(text):
    return {"type": "agentMessage", "text": text}


def cmd(command, code=0):
    return {"type": "commandExecution", "command": "/usr/bin/bash -lc '" + command + "'",
            "exitCode": code}


def mechanic_items():
    """A long finished thread (Luna): the read-only view must open at its end."""
    items = [("m1", user("Eres el AYUDANTE MECÁNICO de un equipo.\n\n"
                         "Renombra los helpers de sftp.rs según la lista del encargo."))]
    helpers = ["open_dir", "stat_entry", "rename_entry", "remove_entry", "read_link"]
    for n in range(1, 31):
        name = helpers[n % len(helpers)]
        items.append(("m1", cmd(f"rg -n {name} crates/shared/src")))
        items.append(("m1", {"type": "reasoning", "summary": [
            f"Paso {n}: cambiar las llamadas a {name} en el sitio {n}."], "content": []}))
    items.append(("m1", {"type": "fileChange", "changes": [{"path": "crates/shared/src/sftp.rs"}]}))
    items.append(("m1", cmd("cargo test -p shared sftp")))
    items.append(("m1", agent("Renombrados 4 helpers en sftp.rs; 8/8 tests pasan.")))
    return items


threads = {
    "th-tests": {"cwd": os.path.join(WT, "sftp-renombrar"), "source": "exec",
                 "preview": TESTS_PROMPT, "updated": NOW_S - 990, "model": "gpt-6.1-sol",
                 "items": [
                     ("t1", user(TESTS_PROMPT)),
                     ("t1", agent("Escribo pocos tests de integración desde el contrato, sin leer "
                                  "código de producción.")),
                     ("t1", {"type": "reasoning", "summary": [
                         "Leo el contrato: cuatro apartados, uno por test."]}),
                     ("t1", cmd("cargo test -p shared --test sftp_rename_acceptance --no-run")),
                     ("t1", {"type": "fileChange", "changes": [
                         {"path": "crates/shared/tests/sftp_rename_acceptance.rs",
                          "kind": {"type": "add"},
                          "diff": "@@ -0,0 +1,6 @@\n+#[test]\n+fn rename_in_same_folder() {\n"
                                  "+    let f = Fixture::new();\n+    f.rename(\"a\", \"b\").unwrap();\n"
                                  "+    assert!(f.exists(\"b\"));\n+}"}]}),
                     ("t1", agent("## Tests de aceptación\n\nCreado `sftp_rename_acceptance.rs` "
                                  "con **4 tests**, uno por apartado:\n\n"
                                  "- C1 `rename_in_same_folder`\n- C2 `existing_target_is_refused`\n"
                                  "- C3 `outside_root_is_refused`\n- C4 `progress_events_in_order`\n\n"
                                  "Para ejecutarlos:\n\n```\ncargo test -p shared "
                                  "--test sftp_rename_acceptance\n```\n\n"
                                  "> Compilan; *fallan* hasta que exista la implementación.")),
                 ]},
    "th-mec": {"cwd": os.path.join(WT, "sftp-renombrar"), "source": "exec",
               "preview": "Eres el AYUDANTE MECÁNICO de un equipo.", "updated": NOW_S - 700,
               "model": "gpt-6-luna",
               "items": mechanic_items()},
    "th-rev": {"cwd": os.path.join(WT, "sftp-renombrar"), "source": "exec", "active": True,
               "preview": "Eres el REVISOR de un equipo.", "updated": NOW_S - 60,
               "model": "gpt-6.1-sol",
               "items": [("r1", user("Eres el REVISOR de un equipo.\n\n# Compuerta (exit 0)\n\n"
                                     "test result: ok. 214 passed")),
                         ("r1", cmd("git diff a1b2c3d..HEAD --stat")),
                         ("r1", agent("Leyendo los tests de aceptación: cubren C1–C4."))],
               "queue": [{"id": "q-demo", "text": "Cuando acabes, añade un test con dos "
                                                  "observadores."}]},
    "th-links-tests": {"cwd": os.path.join(WT, "sftp-enlaces"), "source": "exec",
                       "preview": "Eres el DISEÑADOR DE TESTS DE ACEPTACIÓN de un equipo.",
                       "updated": NOW_S - 5250, "model": "gpt-6.1-sol",
                       "items": [("l1", agent("3 tests de aceptación para los enlaces simbólicos."))]},
    "th-web": {"cwd": WEB, "source": "cli", "active": True, "name": "estilos del editor",
               "preview": "ajusta los estilos del editor", "updated": NOW_S - 30, "model": "gpt-6.1-sol",
               "items": [("w1", user("Sube el margen de la barra lateral a 12 px y documenta por qué.")),
                         ("w1", agent("Cambio la constante y añado el comentario.")),
                         ("w1", {"type": "fileChange", "id": "fc-web", "changes": [
                             {"path": "src/editor/sidebar.css", "kind": {"type": "update"},
                              "diff": "@@ -12,3 +12,4 @@\n .sidebar {\n-  padding: 8px;\n"
                                      "+  /* 12 px: the icons no longer touch the border. */\n"
                                      "+  padding: 12px;\n }"}]})],
               "request": {"id": 900, "method": "item/fileChange/requestApproval",
                           "params": {"threadId": "th-web", "turnId": "w1", "itemId": "fc-web",
                                      "startedAtMs": 0}}},
}
# A Codex thread of titan-ssh at rest for two days: only in the history.
threads["th-clippy"] = {"cwd": SSH, "source": "cli", "name": "avisos de clippy",
                        "preview": "Quita los avisos de clippy del agente en Go y Rust",
                        "updated": NOW_S - 2 * 86_400 - 3_000, "model": "gpt-6.1-sol",
                        "items": [("c1", user("Quita los avisos de clippy del agente en Go y Rust")),
                                  ("c1", agent("Quitados los 7 avisos."))]}
# A Codex session with every kind of activity: a finished turn (folded) and
# one that runs and asks without waiting (scenes codex*).
def ran(command, out="", ms=186, code=0, actions=None):
    return dict(cmd(command, code), aggregatedOutput=out, durationMs=ms,
                commandActions=actions or [{"type": "unknown", "command": command}])


PARSER = [{"type": "read", "command": "cat", "name": "parser.rs", "path": "src/parser.rs"}]
FIND = [{"type": "search", "command": "rg", "query": "quantity", "path": "src"}]
threads["th-codex"] = {
    "cwd": RECETAS, "source": "cli", "active": True, "name": "cantidades con fracciones",
    "preview": "acepta fracciones en las cantidades", "updated": NOW_S - 20, "model": "gpt-6.1-sol",
    "ended": {"k1": {"status": "completed", "startedAt": NOW_S - 1500, "completedAt": NOW_S - 1252,
                     "durationMs": 248_000}},
    "started": NOW_S - 42,
    "items": [
        ("k1", user("Haz que las recetas acepten cantidades como «1/2 taza».")),
        ("k1", agent("Miro primero cómo se leen hoy las cantidades.")),
        ("k1", ran("cat src/parser.rs", "pub fn quantity(text: &str) -> Option<f64> {\n    text.parse().ok()\n}",
                   12, 0, PARSER)),
        ("k1", ran("rg quantity src", "src/parser.rs:1:pub fn quantity\nsrc/shop.rs:40:quantity(", 9, 0, FIND)),
        ("k1", {"type": "webSearch", "query": "unicode vulgar fractions",
                "action": {"type": "search", "queries": ["unicode vulgar fractions"]},
                "results": [{"title": "Number Forms", "url": "https://example.org/number-forms"}]}),
        ("k1", {"type": "fileChange", "changes": [{"path": "src/parser.rs", "kind": {"type": "update"},
                "diff": "@@ -1,3 +1,6 @@\n pub fn quantity(text: &str) -> Option<f64> {\n-    text.parse().ok()\n"
                        "+    if let Some((top, bottom)) = text.split_once('/') {\n"
                        "+        return Some(top.parse::<f64>().ok()? / bottom.parse::<f64>().ok()?);\n"
                        "+    }\n+    text.parse().ok()\n }"}]}),
        ("k1", ran("cargo test parser", "running 6 tests\ntest parser::half ... ok\ntest parser::third ... ok\n"
                   "test parser::plain ... ok\ntest parser::empty ... ok\ntest result: ok. 6 passed", 2140)),
        ("k1", agent("Las cantidades aceptan fracciones como `1/2`.\n\n- `quantity` divide las dos partes.\n"
                     "- Los **6 tests** del lector pasan.")),
        ("k2", user("Ahora la lista de la compra, y que sume medias tazas.")),
        ("k2", agent("Reviso cómo suma la lista y qué dice la guía de medidas.")),
        ("k2", ran("cat src/shop.rs", "pub fn total() {}", 8, 0,
                   [{"type": "read", "command": "cat", "name": "shop.rs", "path": "src/shop.rs"}])),
        ("k2", {"type": "mcpToolCall", "server": "guia", "tool": "buscar", "arguments": {"texto": "taza"},
                "status": "completed", "result": {"content": [{"type": "text", "text": "1 taza = 240 ml"}]}}),
        ("k2", ran("cargo test shop", "test shop::sum_halves ... FAILED", 3300, 101)),
        ("k2", {"type": "agentMessage", "id": "ask-demo", "delivery": "async",
                "text": "¿Cómo muestro las sumas?",
                "questions": [{"title": "¿Cómo muestro las sumas en la lista?",
                               "options": ["Como fracción: 1 1/2", "Con decimales: 1,5"]}]}),
        ("k2", {"type": "collabAgentToolCall", "tool": "spawnAgent", "status": "completed",
                "prompt": "Busca recetas con medias tazas para los tests", "agentsStates": {}}),
        ("k2", agent("Mientras decides, preparo la suma en mililitros.")),
    ]}
quota = {"rateLimits": {"limitId": "codex",
                        "primary": {"usedPercent": 22, "windowDurationMins": 300,
                                    "resetsAt": NOW_S + 3 * 3600},
                        "secondary": {"usedPercent": 41, "windowDurationMins": 10080,
                                      "resetsAt": NOW_S + 4 * 86400}}}
write(os.path.join(DIR, "codex.json"), json.dumps({"threads": threads, "quota": quota},
                                                  ensure_ascii=False))

# --- Images to attach (ADR-0022) --------------------------------------------


def png(path, width, height, boxes):
    """A plain drawing: `boxes` (x, y, w, h, colour), the last one on top."""
    rows = [[(24, 24, 28)] * width for _ in range(height)]
    for x, y, w, h, colour in boxes:
        for row in rows[y:y + h]:
            row[x:x + w] = [colour] * w
    raw = b"".join(b"\0" + bytes(c for pixel in row for c in pixel) for row in rows)

    def chunk(kind, data):
        return (struct.pack(">I", len(data)) + kind + data
                + struct.pack(">I", zlib.crc32(kind + data)))

    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "wb") as f:
        f.write(b"\x89PNG\r\n\x1a\n"
                + chunk(b"IHDR", struct.pack(">IIBBBBB", width, height, 8, 2, 0, 0, 0))
                + chunk(b"IDAT", zlib.compress(raw)) + chunk(b"IEND", b""))


GREY, LIGHT, GREEN, AMBER = (52, 52, 60), (190, 190, 200), (60, 160, 110), (220, 160, 50)
png(os.path.join(DIR, "imagenes", "ventana.png"), 960, 600,
    [(0, 0, 960, 48, GREY), (0, 48, 220, 552, (36, 36, 42))]
    + [(24, 80 + 44 * n, 150, 14, LIGHT) for n in range(8)]
    + [(260, 90 + 36 * n, 600 - 70 * (n % 3), 12, LIGHT) for n in range(9)]
    + [(700, 500, 200, 60, GREEN), (640, 470, 290, 50, AMBER)])
png(os.path.join(DIR, "imagenes", "movil.png"), 360, 720,
    [(0, 0, 360, 64, GREY)] + [(24, 100 + 90 * n, 312, 66, GREY) for n in range(5)]
    + [(40, 120 + 90 * n, 180, 12, LIGHT) for n in range(5)] + [(40, 620, 280, 56, GREEN)])

# --- Imported projects (ADR-0014, projects.json v1) -------------------------

write(os.path.join(RECETAS, "README.md"), "# recetas\n\nUn proyecto inventado sin sesiones.\n")
# A team task of recetas with no live director session (it ran from a
# terminal that is closed now): its [m] opens the monitor in the summary.
write(os.path.join(RECETAS, ".agents", "team.toml"),
      'version = 1\nname = "recetas"\nstate_dir = ".agents/state"\n')
run("limpieza-docs", [
    (9000, "brief_sent", brief("revisor", 1, "El diff a revisar es git diff 3c4d5e6..HEAD")),
    (8999, "turn_started", started("revisor", 1, "gpt-6.1-sol", None, 1)),
    (8700, "turn_finished", finished("revisor", 1, "th-docs", "2 menores; sin bloqueantes",
                                     60_000, 3_000, 299)),
    (8600, "decision", {"by": "director", "text": "Acepto los 2 menores; los corrijo yo."}),
], director="00000000-0000-4000-8000-0000000000ff", folder=RECETAS)
projects = [
    {"root": SSH, "added_ms": NOW_MS - 9 * 86_400_000},
    {"root": RECETAS, "added_ms": NOW_MS - 2 * 86_400_000},
    # A folder that no longer exists: the tree marks it as not found.
    {"root": os.path.join(DEV, "borrado"), "added_ms": NOW_MS - 30 * 86_400_000},
]
write(os.path.join(DIR, "config", "projects.json"),
      json.dumps({"version": 1, "projects": projects}, ensure_ascii=False))
# What the daemon reads of git: the branch of each folder.
for folder, branch in ((SSH, "main"), (SYNC, "feat/sincronizar-hosts"), (WEB, "feat/editor")):
    write(os.path.join(folder, ".git", "HEAD"), f"ref: refs/heads/{branch}\n")
# A session archived some days ago (ADR-0021), for the summary.
old = {"id": "4rch1v4d", "sessionId": "00000000-0000-4000-8000-0000000000d9", "cwd": SSH,
       "kind": "background", "status": "idle", "name": "titan-ssh: claves ed25519",
       "startedAt": NOW_MS - 9 * 86_400_000}
CONTEXT[0] = 38_000
write(os.path.join(HOME, ".claude", "projects", escaped(SSH), old["sessionId"] + ".jsonl"), "\n".join([
    cl_user("k1", "¿Aceptamos claves ed25519?"),
    cl_assistant("k2", "claude-sonnet-5-5", [{"type": "text", "text": "Sí: ya se aceptan al importar."}]),
]) + "\n")
write(os.path.join(DIR, "removed.json"), json.dumps([old]))
write(os.path.join(DIR, "config", "archived.json"), json.dumps({"version": 1, "sessions": [
    {"key": "cl:" + old["sessionId"], "agent": "claude_code", "cli_id": old["id"],
     "name": old["name"], "cwd": SSH, "project_root": SSH, "project": "titan-ssh",
     "archived_ms": NOW_MS - 2 * 86_400_000}]}))
print(DIR)
