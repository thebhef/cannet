---
n: 190
title: 'Task 12: DBC View, Drag/Drop, Filter-Defined Plot Areas'
status: done
sev: un
src: history
kind: Task 12 · Phase 12 of the original plan
area: Task history
released: v0.2.0
created: '2026-06-10'
updated: '2026-06-10'
found: Reconstructed from the git history of doc-closeout-2 (c09c27c)
ref: plans/phased-implementation.md @ 8015748^
prs:
- number: 22
  title: dbc view + drag and drop to plot and tx
  state: merged
  merged: '2026-06-10'
---

Status: **shipped.** Made the DBC database first-class as a
*discovery* surface and let the user move signals around the GUI by
dragging. The project panel's existing DBC inventory section stays
untouched — that's the add / remove / per-bus-scope list, an
ADR-0012 file-IO+inventory role. This phase is the spatial / search
counterpart.

What lands:

- **New `kind: "dbc"` dockview panel — singleton.** Tree-with-
  search: DBC file → messages → signals. Default-rendered as a
  tree; typing in the search box filters the tree, expanding

…

Planned as Phase 12 in `plans/phased-implementation.md` (removed in `8015748`, 10 Jun 2026); phases 1–13 are tasks 1–13.

Landed with phases 10–13 before the plan moved to task files.
