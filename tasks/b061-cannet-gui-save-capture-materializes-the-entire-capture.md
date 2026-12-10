---
id: b061
n: 138
title: '`cannet-gui` `save_capture` **materializes the entire capture in RAM**'
status: open
sev: un
src: backlog
kind: '[perf]'
area: Host crates, wire, and sidecar
updated: '2026-12-10'
found: Imported from plans/backlog.md at doc-closeout-2 (c09c27c)
---

(`capture.rs`: `state.trace_store.slice(0, len())` into one
`Vec`, handed whole to `write_capture`), under a comment saying "which
we'll revisit when disk-spill lands" — disk-spill has landed (ADR
0002; windowed-ring eviction shipped), so saving a large spilled
capture now defeats the spill. Stream the write in chunks off the
store's paged read path instead. (2026-07-02 audit.)
