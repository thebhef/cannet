---
n: 46
title: Guard the checked-in Python proto gencode against drift
status: open
sev: un
src: backlog
kind: '[ci]'
area: CI / checks
created: '2026-07-10'
updated: '2026-10-08'
found: Imported from plans/backlog.md at doc-closeout-2 (c09c27c)
---

`libs/cannet-python-wire/cannet_python_wire/_proto/cannet_pb2.py` is
committed but nothing in CI regenerates it from the canonical
`cannet.proto` and diffs — a proto change that skips the manual regen
ships a silently stale sidecar. Add a CI step (or test) that runs the
generator and fails on diff. (Surfaced by the 2026-07-02 quality
audit, task 30.)
