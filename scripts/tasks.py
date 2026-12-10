#!/usr/bin/env python3
"""Check and export the task files in ``tasks/``.

Every item of planned or past work — a numbered task, a backlog entry, a
finding — is one Markdown file in ``tasks/`` with a YAML front-matter
header. ``tasks/README.md`` defines the format; this script enforces it
and converts a file to the document shape the running-backlog artifact
stores, so the two can be kept in step.

    python scripts/tasks.py check            # validate every file (pre-commit)
    python scripts/tasks.py order            # the roadmap: open tasks in order
    python scripts/tasks.py doc FILE...      # artifact documents, one JSON per line
    python scripts/tasks.py sync DUMP        # db_write ops bringing the artifact up to the files

Needs PyYAML: ``uv run --no-project --with pyyaml python scripts/tasks.py ...``.
"""

from __future__ import annotations

import json
import re
import sys
from pathlib import Path

import yaml

ROOT = Path(__file__).resolve().parent.parent
TASKS = ROOT / "tasks"

STATUS = {"open", "doing", "parked", "done"}
SEV = {"hi", "md", "lo", "un"}
SRC = {"roadmap", "pending", "backlog", "history", "page"}
MILESTONE = {"0.10.x", "later"}
PR_STATE = {"open", "merged", "closed"}
REVIEW_KIND = {"decision", "ruling", "finding", "acceptance", "housekeeping"}
REVIEW_STATE = {"open", "ruled"}
KEYS = [
    "id", "n", "title", "status", "sev", "src", "kind", "area", "milestone", "order",
    "released", "created", "updated", "found", "ref", "summary", "prs", "review",
]
ID = re.compile(r"^(t\d{4}|[bi]\d+)$")
DATE = re.compile(r"^\d{4}-\d{2}-\d{2}$")


def parse(path: Path) -> tuple[dict, str]:
    text = path.read_text(encoding="utf-8")
    m = re.match(r"\A---\n(.*?)\n---\n\n?(.*)\Z", text, re.DOTALL)
    if not m:
        raise ValueError("no front matter (the file must start with a --- block)")
    meta = yaml.safe_load(m.group(1))
    if not isinstance(meta, dict):
        raise ValueError("front matter is not a mapping")
    return meta, m.group(2)


def expected_prefix(item_id: str) -> str:
    return item_id[1:] + "-" if item_id.startswith("t") else item_id + "-"


def problems(path: Path, meta: dict) -> list[str]:
    out = []
    req = ["id", "n", "title", "status", "sev"]
    out += [f"missing {k}" for k in req if k not in meta]
    out += [f"unknown key {k}" for k in meta if k not in KEYS]
    i = str(meta.get("id", ""))
    if not ID.match(i):
        out.append(f"id {i!r} is not tNNNN, bN or iN")
    elif not path.name.startswith(expected_prefix(i)):
        out.append(f"file name must start with {expected_prefix(i)!r}")
    if not isinstance(meta.get("n"), int):
        out.append("n must be an integer")
    for key, allowed in (("status", STATUS), ("sev", SEV), ("src", SRC), ("milestone", MILESTONE)):
        if key in meta and meta[key] not in allowed:
            out.append(f"{key} {meta[key]!r} not in {sorted(allowed)}")
    if ("milestone" in meta) != ("order" in meta):
        out.append("milestone and order go together")
    for key in ("created", "updated"):
        if key in meta and not DATE.match(str(meta[key])):
            out.append(f"{key} must be YYYY-MM-DD")
    for p in meta.get("prs") or []:
        if not isinstance(p, dict) or not isinstance(p.get("number"), int) or p.get("state") not in PR_STATE:
            out.append(f"bad prs entry {p!r}: needs number and state {sorted(PR_STATE)}")
        elif p.get("state") == "merged" and not DATE.match(str(p.get("merged", ""))):
            out.append(f"PR #{p['number']} is merged but has no merged: YYYY-MM-DD")
    for r in meta.get("review") or []:
        if not isinstance(r, dict):
            out.append(f"bad review entry {r!r}")
            continue
        if r.get("kind") not in REVIEW_KIND:
            out.append(f"review kind {r.get('kind')!r} not in {sorted(REVIEW_KIND)}")
        if r.get("state") not in REVIEW_STATE:
            out.append(f"review state {r.get('state')!r} not in {sorted(REVIEW_STATE)}")
        if not DATE.match(str(r.get("date", ""))):
            out.append("review date must be YYYY-MM-DD")
        if not str(r.get("text", "")).strip():
            out.append("review entry has no text")
        if r.get("state") == "ruled" and not str(r.get("ruling", "")).strip():
            out.append("a ruled review entry carries its ruling")
    return out


def files() -> list[Path]:
    return sorted(p for p in TASKS.glob("*.md") if p.name != "README.md")


def check() -> int:
    bad = 0
    seen_id: dict[str, Path] = {}
    seen_n: dict[int, Path] = {}
    seen_order: dict[tuple, Path] = {}
    for path in files():
        try:
            meta, _ = parse(path)
        except (ValueError, yaml.YAMLError) as e:
            print(f"{path.relative_to(ROOT)}: {e}")
            bad += 1
            continue
        errs = problems(path, meta)
        for key, seen in (("id", seen_id), ("n", seen_n)):
            v = meta.get(key)
            if v in seen:
                errs.append(f"{key} {v!r} also used by {seen[v].name}")
            seen[v] = path
        if "milestone" in meta:
            k = (meta["milestone"], meta.get("order"))
            if k in seen_order:
                errs.append(f"order {k} also used by {seen_order[k].name}")
            seen_order[k] = path
        for e in errs:
            print(f"{path.relative_to(ROOT)}: {e}")
        bad += len(errs)
    return 1 if bad else 0


def order() -> int:
    rows = []
    for path in files():
        meta, _ = parse(path)
        if "milestone" in meta:
            rows.append((sorted(MILESTONE).index(meta["milestone"]), meta["order"], meta, path))
    for _, o, meta, path in sorted(rows, key=lambda r: r[:2]):
        print(f"{meta['milestone']:7} {o:3}  {meta['status']:6} {meta['title']}  ({path.name})")
    return 0


def doc(paths: list[str]) -> int:
    for p in paths:
        if Path(p).name == "README.md":
            continue
        i, data = artifact_data(Path(p))
        print(json.dumps({"path": f"items/{i}", "data": data}, ensure_ascii=False))
    return 0


BODY_MAX = 2500


def excerpt(body: str) -> str | None:
    """The head of a body too long for the artifact: whole sections (or,
    failing that, paragraphs) up to BODY_MAX characters. None if it fits."""
    if len(body) <= BODY_MAX:
        return None
    k = body.rfind("\n## ", 0, BODY_MAX)
    if k < BODY_MAX // 3:
        k = body.rfind("\n\n", 0, BODY_MAX)
    return body[: k if k > 0 else BODY_MAX].rstrip()


def artifact_data(path: Path) -> tuple[str, dict]:
    """A file as its artifact document: the header minus ``id``, ``file``
    (the file name) and ``body`` — the Markdown below the header, or its
    head with ``excerpt: true`` when the whole is over BODY_MAX."""
    meta, body = parse(path)
    body = body.rstrip("\n")
    data = {k: v for k, v in meta.items() if k != "id"}
    data["file"] = path.name
    head = excerpt(body)
    data["body"] = body if head is None else head
    if head is not None:
        data["excerpt"] = True
    return meta["id"], json.loads(json.dumps(data, default=str))


MONTHS = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"]


def iso(d: object) -> str:
    """A date as YYYY-MM-DD; also reads the page's older "9 Dec 2026" form."""
    m = re.match(r"(\d{1,2}) (\w{3}) (\d{4})$", str(d or ""))
    if m and m.group(2) in MONTHS:
        return f"{m.group(3)}-{MONTHS.index(m.group(2)) + 1:02d}-{int(m.group(1)):02d}"
    return str(d or "")


def sync(dump: str) -> int:
    """Compare the files with an artifact dump (one JSON document per line,
    as the artifact's db_list writes it) and print the db_write ops that
    bring the artifact up to the files. Items whose artifact copy was
    edited after the file are reported, not overwritten."""
    remote = {}
    for line in Path(dump).read_text(encoding="utf-8").splitlines():
        if line.strip():
            d = json.loads(line)
            remote[d["id"]] = d
    local = dict(artifact_data(p) for p in files())
    ops, newer = [], []
    for i, data in sorted(local.items()):
        r = remote.get(i)
        if r is None:
            ops.append({"op": "set", "path": f"items/{i}", "data": data})
            continue
        rd = r["data"]
        if iso(rd.get("updated")) > iso(data.get("updated")):
            newer.append(i)
            continue
        changed = {k: v for k, v in data.items() if rd.get(k) != v}
        changed.update({k: {"__delete__": True} for k in rd if k not in data})
        if changed:
            ops.append({"op": "update", "path": f"items/{i}", "ifVersion": r["version"], "data": changed})
    for i in sorted(set(remote) - set(local)):
        print(f"# only in the artifact: {i} ({remote[i]['data'].get('title')})", file=sys.stderr)
    for i in newer:
        print(f"# edited in the artifact after the file: {i} — carry it into the file first", file=sys.stderr)
    for op in ops:
        print(json.dumps(op, ensure_ascii=False))
    return 0


def main(argv: list[str]) -> int:
    if not argv or argv[0] not in ("check", "order", "doc", "sync"):
        print(__doc__)
        return 2
    if argv[0] == "check":
        return check()
    if argv[0] == "order":
        return order()
    if argv[0] == "sync":
        return sync(argv[1])
    return doc(argv[1:])


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
