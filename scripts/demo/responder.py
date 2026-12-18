"""A message to a Claude session of the demo kit (`claude --resume <id> <text>`).

Appends the prompt and an invented answer to the session's transcript,
as Claude Code would: never a real model. Arguments: HOME, session id, text.
"""
import glob
import json
import os
import sys

home, sid, text = sys.argv[1], sys.argv[2], sys.argv[3]
paths = glob.glob(os.path.join(home, ".claude", "projects", "*", sid + ".jsonl"))
if not paths:
    sys.exit(1)


def line(entry):
    return json.dumps(entry, ensure_ascii=False, separators=(",", ":"))


# Without the mentions of the attached images.
said = text.split("\n\n@\"")[0]
n = sum(1 for _ in open(paths[0], encoding="utf-8"))
with open(paths[0], "a", encoding="utf-8") as f:
    f.write(line({"type": "user", "uuid": f"r{n}", "message": {"role": "user", "content": text}}) + "\n")
    f.write(line({"type": "assistant", "uuid": f"r{n}a", "message": {
        "model": "claude-opus-5-5",
        "content": [{"type": "text", "text": f"(demo) Recibido: **{said}**"}]}}) + "\n")
    f.write(line({"type": "system", "subtype": "turn_duration", "durationMs": 900}) + "\n")
