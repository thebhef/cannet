---
n: 181
title: 'Task 3: Panel Layouts and Projects'
status: done
sev: un
src: history
kind: Task 3 · Phase 3 of the original plan
area: Task history
released: v0.2.0
created: '2026-06-10'
updated: '2026-06-10'
found: Reconstructed from the git history of doc-closeout-2 (c09c27c)
ref: plans/phased-implementation.md @ 8015748^
prs:
- number: 5
  title: 'Phase 3: transmit, multi-panel docking, projects (+ Phase 4 plotting plan)'
  state: merged
  merged: '2026-06-10'
---

Round out the GUI's window-management story before vendor drivers
complicate the data path: multiple dockable panels and projects that
persist a workspace. Doing this on top of the Phase 2 client/server
split means panel state and bus configuration flow through the same
wire protocol from the start, rather than being retrofitted later.
(Transmit — the other half of "round out the GUI" — became its own
phase, Phase 5, once the writable-target question got sorted; see that
section.)

Land it in small, independently demoable steps, each leaving the app

…

Planned as Phase 3 in `plans/phased-implementation.md` (removed in `8015748`, 10 Jun 2026); phases 1–13 are tasks 1–13.

Landed in `f8967e2` on 2026-06-10.
