#!/usr/bin/env python3
"""Check the task files in ``tasks/`` and move them to and from the
running-backlog artifact's database.

Every item of planned or past work — a numbered task, a backlog entry, a
finding — is one Markdown file in ``tasks/`` with a YAML front-matter
header. ``tasks/README.md`` defines the format; this script enforces it
and converts between a file and the document the artifact stores
(collection ``items``, document ``items/<id>``).

The artifact's database is reached only through the claude-artifacts
tools, so the script works on files: a dump that ``db_list`` wrote
(``as_file: true``), and batches of ops for ``db_write`` to send.

    tasks.py check                 validate every file (the pre-commit hook)
    tasks.py doc FILE...           artifact documents, one JSON per line
    tasks.py pull DUMP             bring owner edits and rulings into the files
    tasks.py push DUMP [OUTDIR]    db_write ops bringing the artifact up to the
                                   files; with OUTDIR, batch files of 50 ops

Run it as ``uv run --no-project --with pyyaml python
.claude/skills/task-tracker/scripts/tasks.py ...``.
"""

from __future__ import annotations

import json
import re
import sys
from pathlib import Path

import yaml

ROOT = Path(__file__).resolve().parents[4]
TASKS = ROOT / "tasks"

STATUS = {"open", "doing", "parked", "done"}
SEV = {"hi", "md", "lo", "un"}
SRC = {"roadmap", "pending", "backlog", "history", "page"}
PR_STATE = {"open", "merged", "closed"}
REVIEW_KIND = {"decision", "ruling", "finding", "acceptance", "housekeeping"}
REVIEW_STATE = {"open", "ruled"}
KEYS = [
    "id", "n", "title", "status", "sev", "src", "kind", "area",
    "released", "created", "updated", "found", "ref", "summary", "prs", "review",
]
# Document fields that are not header keys: the file's name and its body.
DOC_ONLY = {"file", "body", "excerpt"}
ID = re.compile(r"^(t\d{4}|[bi]\d+)$")
DATE = re.compile(r"^\d{4}-\d{2}-\d{2}$")
BODY_MAX = 2500
BATCH = 50


# --- files ----------------------------------------------------------------

def parse(path: Path) -> tuple[dict, str]:
    text = path.read_text(encoding="utf-8")
    m = re.match(r"\A---\n(.*?)\n---\n\n?(.*)\Z", text, re.DOTALL)
    if not m:
        raise ValueError("no front matter (the file must start with a --- block)")
    meta = yaml.safe_load(m.group(1))
    if not isinstance(meta, dict):
        raise ValueError("front matter is not a mapping")
    return meta, m.group(2)


class _Dumper(yaml.SafeDumper):
    pass


def _str(d: yaml.SafeDumper, v: str) -> yaml.Node:
    return d.represent_scalar("tag:yaml.org,2002:str", v, style="|" if "\n" in v else None)


_Dumper.add_representer(str, _str)


def write(path: Path, meta: dict, body: str) -> None:
    """Write a task file: the header in KEYS order, then the body. The
    files in the repository are in exactly this form, so a rewrite
    changes only what changed."""
    ordered = {k: meta[k] for k in KEYS if k in meta}
    head = yaml.dump(ordered, Dumper=_Dumper, sort_keys=False, allow_unicode=True, width=100000)
    path.write_text(f"---\n{head}---\n\n{body.rstrip(chr(10))}\n", encoding="utf-8")


def files() -> list[Path]:
    return sorted(p for p in TASKS.glob("*.md") if p.name != "README.md")


def by_id() -> dict[str, Path]:
    return {parse(p)[0]["id"]: p for p in files()}


def expected_prefix(item_id: str) -> str:
    return item_id[1:] + "-" if item_id.startswith("t") else item_id + "-"


# --- check ----------------------------------------------------------------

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
    for key, allowed in (("status", STATUS), ("sev", SEV), ("src", SRC)):
        if key in meta and meta[key] not in allowed:
            out.append(f"{key} {meta[key]!r} not in {sorted(allowed)}")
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
        if r.get("state") == "ruled":
            if not str(r.get("ruling", "")).strip():
                out.append("a ruled review entry carries its ruling")
        if "ruled" in r and not DATE.match(str(r["ruled"])):
            out.append("review ruled must be YYYY-MM-DD")
    return out


def check() -> int:
    bad = 0
    seen_id: dict[str, Path] = {}
    seen_n: dict[int, Path] = {}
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
        for e in errs:
            print(f"{path.relative_to(ROOT)}: {e}")
        bad += len(errs)
    return 1 if bad else 0


# --- file -> document -----------------------------------------------------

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


def doc(paths: list[str]) -> int:
    for p in paths:
        if Path(p).name == "README.md":
            continue
        i, data = artifact_data(Path(p))
        print(json.dumps({"path": f"items/{i}", "data": data}, ensure_ascii=False))
    return 0


# --- the dump -------------------------------------------------------------

MONTHS = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"]


def iso(d: object) -> str:
    """A date as YYYY-MM-DD; also reads the page's older "9 Dec 2026" form."""
    m = re.match(r"(\d{1,2}) (\w{3}) (\d{4})$", str(d or ""))
    if m and m.group(2) in MONTHS:
        return f"{m.group(3)}-{MONTHS.index(m.group(2)) + 1:02d}-{int(m.group(1)):02d}"
    return str(d or "")


def load_dump(dump: str) -> dict[str, dict]:
    """A db_list dump: one JSON document per line, each perhaps behind a
    notice the tool prefixes, so read from the first ``{``."""
    out = {}
    for line in Path(dump).read_text(encoding="utf-8").splitlines():
        if "{" in line:
            d = json.loads(line[line.index("{"):])
            out[d["id"].split("/")[-1]] = d
    return out


def review_key(r: dict) -> tuple:
    return (str(r.get("date")), str(r.get("text", "")).strip())


def new_rulings(local: list, remote: list) -> list[dict]:
    """The file's review list with every ruling the artifact holds and the
    file does not, matched entry by entry on date and text."""
    ruled = {review_key(r): r for r in remote or [] if isinstance(r, dict) and r.get("state") == "ruled"}
    out = []
    for r in local or []:
        rr = ruled.get(review_key(r))
        if r.get("state") != "ruled" and rr:
            r = {**r, "state": "ruled", "ruling": rr.get("ruling", ""), "ruled": iso(rr.get("ruled") or rr.get("date"))}
        out.append(r)
    return out


def slug(title: str) -> str:
    s = re.sub(r"[^a-z0-9]+", "-", title.lower()).strip("-")
    return "-".join(s.split("-")[:8]) or "item"


# --- pull: artifact -> files ----------------------------------------------

def pull(dump: str) -> int:
    """Bring into the files what the owner changed in the artifact:

    - a ruling the artifact holds and the file does not, always;
    - every header field (and a whole, not excerpt, body) of an item the
      artifact edited on a later date than the file;
    - an item made in the artifact, as a new file.

    Items whose artifact copy differs on the file's own date are listed:
    either side may have moved, so they are carried by hand."""
    remote = load_dump(dump)
    paths = by_id()
    changed, same_day = [], []
    for i, r in sorted(remote.items()):
        rd = r["data"]
        if i not in paths:
            meta = {"id": i, **{k: v for k, v in rd.items() if k in KEYS}}
            for k in ("created", "updated"):
                if k in meta:
                    meta[k] = iso(meta[k])
            path = TASKS / f"{expected_prefix(i)}{slug(str(rd.get('title', '')))}.md"
            write(path, meta, str(rd.get("body", "")))
            changed.append(f"{i} new: {path.name}")
            continue
        path = paths[i]
        meta, body = parse(path)
        _, mine = artifact_data(path)
        new_meta, new_body = dict(meta), body
        reviews = new_rulings(meta.get("review"), rd.get("review"))
        if reviews != (meta.get("review") or []):
            new_meta["review"] = reviews
        if iso(rd.get("updated")) > iso(meta.get("updated")):
            for k in KEYS:
                if k in ("id", "review"):
                    continue
                if k in rd:
                    new_meta[k] = iso(rd[k]) if k in ("created", "updated") else rd[k]
                else:
                    new_meta.pop(k, None)
            if not rd.get("excerpt") and "body" in rd:
                new_body = str(rd["body"])
        elif iso(rd.get("updated")) == iso(meta.get("updated")) and (
            any(rd.get(k) != v for k, v in mine.items() if k != "review") or set(rd) - set(mine)
        ):
            same_day.append(i)
        if new_meta != meta or new_body.rstrip("\n") != body.rstrip("\n"):
            new_meta["updated"] = max(iso(new_meta.get("updated")), iso(rd.get("updated")))
            write(path, new_meta, new_body)
            changed.append(f"{i} updated: {path.name}")
    for i in sorted(set(paths) - set(remote)):
        print(f"# only in the files: {i} — push it", file=sys.stderr)
    for i in same_day:
        print(f"# differs on the same date: {i} ({paths[i].name}) — compare and carry by hand", file=sys.stderr)
    for c in changed:
        print(c)
    return 0


# --- push: files -> artifact ----------------------------------------------

def push(dump: str, outdir: str | None) -> int:
    """The db_write ops that bring the artifact up to the files, one JSON
    per line, or with OUTDIR as batch files of at most 50 ops. Items the
    artifact edited later than the file are skipped: pull first."""
    remote = load_dump(dump)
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
        print(f"# only in the artifact: {i} ({remote[i]['data'].get('title')}) — pull it", file=sys.stderr)
    for i in newer:
        print(f"# edited in the artifact after the file: {i} — pull first", file=sys.stderr)
    if outdir is None:
        for op in ops:
            print(json.dumps(op, ensure_ascii=False))
        return 0
    out = Path(outdir)
    out.mkdir(parents=True, exist_ok=True)
    for old in out.glob("batch*.json"):
        old.unlink()
    for b in range(0, len(ops), BATCH):
        p = out / f"batch{b // BATCH}.json"
        p.write_text(json.dumps(ops[b : b + BATCH], ensure_ascii=False), encoding="utf-8")
        print(f"{p}  {len(ops[b : b + BATCH])} ops")
    if not ops:
        print("nothing to push")
    return 0


def main(argv: list[str]) -> int:
    cmd = argv[0] if argv else ""
    if cmd == "check":
        return check()
    if cmd == "doc":
        return doc(argv[1:])
    if cmd == "pull" and len(argv) == 2:
        return pull(argv[1])
    if cmd == "push" and len(argv) in (2, 3):
        return push(argv[1], argv[2] if len(argv) == 3 else None)
    print(__doc__)
    return 2


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
