---
n: 186
title: 'Task 8: Vendor Drivers (Vector, Kvaser, PEAK)'
status: done
sev: un
src: history
kind: Task 8 · Phase 8 of the original plan
area: Task history
released: v0.2.0
created: '2026-06-10'
updated: '2026-06-10'
found: Reconstructed from the git history of doc-closeout-2 (c09c27c)
ref: plans/phased-implementation.md @ 8015748^
prs:
- number: 10
  title: 'Phase 8: vendor drivers (Vector, Kvaser, PEAK)'
  state: merged
  merged: '2026-06-10'
---

Status: **shipped.** A single `python-can`-backed sidecar process
wraps Vector, Kvaser, and PEAK drivers; the GUI auto-launches it;
its channels appear in the Phase-6 graph view bindable to logical
buses; transmit on hardware uses Phase 5's wire TX path unchanged.
The sidecar coexists with the BLF replay test fixture and starts
cleanly even with zero hardware / `python-can` absent (yields zero
interfaces + an info-level log).

What shipped:

- **Sidecar at `servers/cannet-python-can/`** — a standalone Python
  package (`cannet_python_can`) speaking the same tonic-defined gRPC

…

Planned as Phase 8 in `plans/phased-implementation.md` (removed in `8015748`, 10 Jun 2026); phases 1–13 are tasks 1–13.

Landed in `daab32b` on 2026-06-10.
