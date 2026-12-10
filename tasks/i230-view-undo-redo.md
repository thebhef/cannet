---
n: 230
title: 'Task 60: Undo/Redo for View Changes'
status: done
sev: un
src: history
kind: Task 60 · completed
area: Task history
released: v0.9.0
created: '2026-08-11'
updated: '2026-08-11'
found: Reconstructed from the git history of doc-closeout-2 (c09c27c)
ref: plans/tasks/0060-view-undo-redo.md @ 6c10b38^
prs:
- number: 231
  title: 'docs(plans): pin the task-60 phase plan'
  state: merged
  merged: '2026-08-11'
  planning: true
- number: 232
  title: 'docs(adr): undo covers view state only, never the bus'
  state: merged
  merged: '2026-08-11'
  planning: true
- number: 233
  title: 'feat(gui): let one gesture own an entry in the undo order log'
  state: merged
  merged: '2026-08-11'
- number: 234
  title: 'feat(gui): coalesce a typed rename into one undo step'
  state: merged
  merged: '2026-08-11'
---

Opened 2026-08-11.

Groomed 2026-08-08. Extend the existing view history (`Mod+Z`/`Mod+Y`
already undo panel add/close/move via the dockview-layout stack,
`viewHistory.ts`, ADR 0018 bindings) to cover the rest of what a user
does to their views: "anything the user might want to go back on"
(owner) — signals added/removed/reordered in any view, plot areas
dragged within and between panels, filters added/removed, predicate
and sources edits, solo, visibility, collapse, colors, columns,
sections, renames.

An exploration map (2026-08-08) produced the mutation inventory

…

Removed from the roadmap on 2026-08-11 (`12ad37e`); the task file was deleted on 2026-08-11 (`6c10b38`) and lives in git history.

Last version: `plans/tasks/0060-view-undo-redo.md` at `6c10b38^`
