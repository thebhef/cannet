---
n: 184
title: 'Task 6: Logical Buses, Filtering & Project Graph'
status: done
sev: un
src: history
kind: Task 6 · Phase 6 of the original plan
area: Task history
released: v0.2.0
created: '2026-06-10'
updated: '2026-06-10'
found: Reconstructed from the git history of doc-closeout-2 (c09c27c)
ref: plans/phased-implementation.md @ 8015748^
prs:
- number: 8
  title: 'Phase 6: logical buses, filtering & project graph'
  state: merged
  merged: '2026-06-10'
---

Status: **shipped.** Logical buses + interfaces, BLF as a client-side
import feature, per-bus DBC scoping, the filter element, and the
project graph view all landed. Phase 6.5 (below) closed the
consumer-side wiring gaps the original Phase 6 plan deferred.

What shipped:

- **Logical buses + interface bindings** in the project schema
  (`Project.buses`, `Project.interface_bindings`). A bus carries
  `{id, name, speed_bps?, fd?}`; an interface binding maps a
  `(server, interface)` pair onto a `bus_id`. The project panel surfaces

…

Planned as Phase 6 in `plans/phased-implementation.md` (removed in `8015748`, 10 Jun 2026); phases 1–13 are tasks 1–13.

Landed in `379fad0` on 2026-06-10.
