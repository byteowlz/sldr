# /// script
# requires-python = ">=3.11"
# ///
"""Suggest each deck's category and audience with a decision model.

An agent-side tool (ADR-0004: sldr itself calls no model). It reads
`sldr playlist overview --json`, asks a TypeSafe System One decision model
(dcsnmkr D3 by default, through eavs) two fixed-choice questions per deck,
and files the confident answers as proposals with `sldr proposal add`.
Nothing changes in the library until a person keeps a proposal in the
Studio's Review panel or with `sldr proposal keep <id>`.

Sent to the model per deck: title, description, slide topics/tags, languages
and any [about] facts already set. Configure only an endpoint you are allowed
to send that to (the default is a dcsnmkr service on this machine).

Usage:
  uv run tools/deck-facts/suggest.py [--deck FILE] [--dry-run] [--all] [--config PATH]
Config: $XDG_CONFIG_HOME/sldr/deck-facts.toml (created with defaults on first run).
"""
from __future__ import annotations

import argparse
import json
import os
import subprocess
import sys
import tomllib
import urllib.request
from pathlib import Path

DEFAULT_CONFIG = """\
# sldr deck-facts suggester (tools/deck-facts/suggest.py)
# The endpoint receives deck titles, descriptions and slide topics.

[model]
# TypeSafe System One endpoint: a dcsnmkr service (`POST /v1/systemone`), or a
# gateway route to one. Point it at hardware you are allowed to send decks to.
url = "http://127.0.0.1:8010/v1/systemone"
model = "vllm-sr/d3-lite"
# Bearer key, read from this environment variable (never stored here).
key_env = "SLDR_D3_KEY"
timeout_seconds = 60

[suggest]
# Only answers at least this sure become proposals.
min_confidence = 0.6
sldr = "sldr"

# Choices the model picks from: name = what it means. Edit freely.
[categories]
"Research talk" = "Presents research results, methods or findings to an expert audience"
"Teaching" = "A lecture, course unit or training that explains a topic step by step"
"Workshop" = "An interactive session with exercises, discussion or co-creation"
"Project meeting" = "Status, milestones or work packages of a funded or internal project"
"Partner presentation" = "Pitches or reports for an industry or customer partner"
"Public talk" = "A keynote or talk for a broad, non-specialist audience"
"Internal" = "Team-internal updates, planning or announcements"

[audiences]
"Researchers" = "Scientists and domain experts"
"Students" = "Learners in a course or training"
"Industry partners" = "Companies, customers or partners outside the organisation"
"Management" = "Decision makers and leadership"
"General public" = "Non-specialists"
"Colleagues" = "The presenter's own team or organisation"
"""


def config_path(arg: str | None) -> Path:
    if arg:
        return Path(arg)
    base = Path(os.environ.get("XDG_CONFIG_HOME") or Path.home() / ".config")
    return base / "sldr" / "deck-facts.toml"


def load_config(path: Path) -> dict:
    if not path.exists():
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(DEFAULT_CONFIG)
        print(f"wrote default config {path}", file=sys.stderr)
    return tomllib.loads(path.read_text())


def overview(sldr: str, deck: str | None) -> list[dict]:
    args = [sldr, "playlist", "overview", "--json"] + ([deck] if deck else [])
    out = subprocess.run(args, capture_output=True, text=True)
    if out.returncode != 0:
        sys.exit(f"`{' '.join(args)}` failed (needs an sldr with `playlist overview`; set [suggest] sldr):\n{out.stderr.strip()}")
    return json.loads(out.stdout)


def state_of(d: dict) -> dict:
    about = {k: v for k, v in d.get("about", {}).items() if k not in ("category", "audience")}
    return {
        "title": d.get("title") or d["name"],
        "description": d.get("description") or "",
        "slide_topics": ", ".join(t["name"] for t in d.get("topics", [])),
        "languages": ", ".join(l["language"] for l in d.get("languages", [])),
        "slides": d.get("slides", 0),
        **about,
    }


def ask(cfg: dict, state: dict, questions: dict) -> dict:
    key = os.environ.get(cfg["model"].get("key_env", ""), "")
    body = json.dumps({"model": cfg["model"]["model"], "state": state, "questions": questions}).encode()
    req = urllib.request.Request(cfg["model"]["url"], data=body, method="POST", headers={"Content-Type": "application/json"})
    if key:
        req.add_header("Authorization", f"Bearer {key}")
    with urllib.request.urlopen(req, timeout=cfg["model"].get("timeout_seconds", 60)) as resp:
        return json.loads(resp.read())["answers"]


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("--deck", help="one deck (playlist file name); all decks when omitted")
    ap.add_argument("--all", action="store_true", help="also suggest for fields that are already set")
    ap.add_argument("--dry-run", action="store_true", help="print suggestions, file nothing")
    ap.add_argument("--config")
    args = ap.parse_args()
    cfg = load_config(config_path(args.config))
    sldr = cfg.get("suggest", {}).get("sldr", "sldr")
    threshold = float(cfg.get("suggest", {}).get("min_confidence", 0.6))
    choices = {"category": cfg.get("categories", {}), "audience": cfg.get("audiences", {})}
    filed = 0
    for d in overview(sldr, args.deck):
        wanted = {f: c for f, c in choices.items() if c and (args.all or not d.get("about", {}).get(f))}
        if not wanted:
            continue
        questions = {
            f: {"type": "choice", "instructions": f"Which {f} fits this presentation best?", "criteria": c}
            for f, c in wanted.items()
        }
        try:
            answers = ask(cfg, state_of(d), questions)
        except Exception as e:  # one deck failing must not stop the others
            print(f"{d['file']}: model call failed: {e}", file=sys.stderr)
            continue
        picked = {f: a for f, a in answers.items() if a.get("confidence", 0) >= threshold}
        line = ", ".join(f"{f}={a['choice']} ({a['confidence']:.0%})" for f, a in answers.items())
        print(f"{d['file']}: {line}{'' if picked else ' · nothing confident enough'}")
        if not picked or args.dry_run:
            continue
        proposal = {
            "actor": f"deck facts · {cfg['model']['model']}",
            "reason": "Picked from your configured choices using the title, description and slide topics",
            "confidence": round(min(a["confidence"] for a in picked.values()), 3),
            "kind": "deck_about",
            "deck": d["file"],
            "set": {f: a["choice"] for f, a in picked.items()},
        }
        subprocess.run([sldr, "proposal", "add"], input=json.dumps(proposal), text=True, check=True, capture_output=True)
        filed += 1
    if not args.dry_run:
        print(f"filed {filed} proposal(s); review them in the Studio or with `sldr proposal ls`")
    return 0


if __name__ == "__main__":
    sys.exit(main())
