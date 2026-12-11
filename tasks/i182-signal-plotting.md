---
n: 182
title: 'Task 4: Signal Plotting'
status: done
sev: un
src: history
kind: Task 4 · Phase 4 of the original plan
area: Task history
released: v0.2.0
created: '2026-06-10'
updated: '2026-06-10'
found: Reconstructed from the git history of doc-closeout-2 (c09c27c)
ref: plans/phased-implementation.md @ 8015748^
prs:
- number: 6
  title: 'Phase 4: signal plotting — data path + uPlot plot panel'
  state: merged
  merged: '2026-06-10'
---

A plotting view in the spirit of vSignalyzer / CANape — and, more
loosely, a software oscilloscope: pick decoded signals and watch them
over time, live and historical, in one or more plot panels docked
alongside the trace panels in the Phase 3 layout. The "oscilloscope"
framing is deliberate: there's effectively no ceiling on features here
(time-base controls, multiple y-axes, cursors and delta measurement,
triggers, math channels, export, …), so the scope below is split into a
**Phase 4 MVP** that has to land and a **later passes** list the MVP
must not paint into a corner.


…

Planned as Phase 4 in `plans/phased-implementation.md` (removed in `8015748`, 10 Jun 2026); phases 1–13 are tasks 1–13.

Landed in `ed91ae6` on 2026-06-10.
