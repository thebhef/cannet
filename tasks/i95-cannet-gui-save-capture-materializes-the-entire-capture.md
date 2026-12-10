---
n: 95
title: '`cannet-gui` `save_capture` **materializes the entire capture in RAM**'
status: done
sev: un
src: backlog
kind: '[perf]'
area: Host crates, wire, and sidecar
released: Unreleased
created: '2026-07-10'
updated: '2026-12-10'
found: Imported from plans/backlog.md at doc-closeout-2 (c09c27c)
---

(`capture.rs`: `state.trace_store.slice(0, len())` into one
`Vec`, handed whole to `write_capture`), under a comment saying "which
we'll revisit when disk-spill lands" — disk-spill has landed (ADR
0002; windowed-ring eviction shipped), so saving a large spilled
capture now defeats the spill. Stream the write in chunks off the
store's paged read path instead. (2026-07-02 audit.)

## Status log

- 2026-12-10 — status audit: done — a BLF export walks the store in chunks on a background thread instead of snapshotting it (642d802, #486).
