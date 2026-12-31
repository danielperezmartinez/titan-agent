#!/usr/bin/env python3
"""The fake `claude rm` and `claude --bg --resume` of the demo kit.

Usage: python3 -I archivar.py <agents.json> rm|resume <id>

`rm` moves a session from agents.json to removed.json, next to it, and
`resume` brings it back (its full id, as the daemon gives it). A stopped or
finished session of agents.json (ADR-0025) is woken where it is: Claude
Code gives it a process and leaves it blocked until the next message.
"""

import json
import os
import sys

AGENTS, ORDER, ID = sys.argv[1:4]
REMOVED = os.path.join(os.path.dirname(AGENTS), "removed.json")


def read(path):
    try:
        with open(path, encoding="utf-8") as f:
            return json.load(f)
    except FileNotFoundError:
        return []


def write(path, entries):
    with open(path + ".tmp", "w", encoding="utf-8") as f:
        json.dump(entries, f, ensure_ascii=False)
    os.replace(path + ".tmp", path)


if ORDER == "resume":
    listed = read(AGENTS)
    asleep = [e for e in listed if ID in (e.get("id"), e.get("sessionId")) and "pid" not in e]
    if asleep:
        for e in asleep:
            e.update(pid=1, state="blocked", status="idle")
        write(AGENTS, listed)
        print(f"backgrounded · {asleep[0]['id']} (idle — send a prompt to start)")
        sys.exit(0)

source, target = (AGENTS, REMOVED) if ORDER == "rm" else (REMOVED, AGENTS)
entries = read(source)
moved = [e for e in entries if ID in (e.get("id"), e.get("sessionId"))]
if not moved:
    sys.exit(f"No job matching '{ID}'")
write(target, read(target) + moved)
write(source, [e for e in entries if e not in moved])
short = moved[0]["id"]
print(f"removed {short}" if ORDER == "rm" else f"backgrounded · {short} (idle — send a prompt to start)")
