---
n: 48
title: Vendor python-can BLF fixtures under `crates/cannet-blf/tests/fixtures/python-can/`
status: open
sev: un
src: backlog
kind: '[test-fixtures]'
area: CI / checks
created: '2026-06-10'
updated: '2026-10-08'
found: Imported from plans/backlog.md at doc-closeout-2 (c09c27c)
---

Phase 10 Step 1
listed this as the first of four test sources but
deferred actual vendoring; today the step's coverage is
synthetic-bytes per-module tests + the vector_blf oracle
cross-check (gated behind `vector-blf-oracle`). Adding the
python-can-written files would give us a third-party-writer
cross-check that runs without C++ toolchain. ~30 KB binary
per file, expect ~5 files covering classic / FD / error / mixed
channels / big payloads.
