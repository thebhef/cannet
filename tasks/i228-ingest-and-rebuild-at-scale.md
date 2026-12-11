---
n: 228
title: 'Task 58: Ingest & Rebuild at Scale'
status: done
sev: un
src: history
kind: Task 58 · completed
area: Task history
released: v0.9.0
created: '2026-08-11'
updated: '2026-08-11'
found: Reconstructed from the git history of doc-closeout-2 (c09c27c)
ref: plans/tasks/0058-ingest-and-rebuild-at-scale.md @ 6c10b38^
prs:
- number: 218
  title: 'docs(plans): groom tasks 58-60 and reorder the roadmap'
  state: merged
  merged: '2026-08-11'
  planning: true
- number: 219
  title: 'feat(core): add a windowed CanFrameSource for import time ranges'
  state: merged
  merged: '2026-08-11'
- number: 220
  title: 'feat(spill): reopen a persisted sample sequence from its length alone'
  state: merged
  merged: '2026-08-11'
- number: 221
  title: 'test(gui): pin the per-signal decode semantics of a catch-up'
  state: merged
  merged: '2026-08-11'
- number: 222
  title: 'test(gui): drive the catch-up''s fetch seam through the cache store'
  state: merged
  merged: '2026-08-11'
- number: 223
  title: 'docs(task58): attribute the exit-flush amendment to orchestrator routing'
  state: merged
  merged: '2026-08-11'
  planning: true
---

Opened 2026-08-11.

Groomed 2026-08-08 from a real user workload (details kept out of the
repo by owner instruction; shape: a ~348 MiB-uncompressed BLF, 6.53 M
frames over 5400 s, plotted through a view resolving ~96
pattern-derived signals across 7 areas, the cell-style messages each
carrying ~16 of those signals). Observed on that workload:

- BLF import took 121 s (~54 k frames/s) — ~45× real-time for a local
  file read.
- After import (and again after every relaunch), all plots sat on the
  indeterminate `building…` placeholder for multiple minutes (dev

…

Removed from the roadmap on 2026-08-11 (`12ad37e`); the task file was deleted on 2026-08-11 (`6c10b38`) and lives in git history.

Last version: `plans/tasks/0058-ingest-and-rebuild-at-scale.md` at `6c10b38^`
