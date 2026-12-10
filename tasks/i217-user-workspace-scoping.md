---
n: 217
title: 'Task 47: The Project Directory'
status: done
sev: un
src: history
kind: Task 47 · completed
area: Task history
released: v0.6.0
created: '2026-08-04'
updated: '2026-08-04'
found: Reconstructed from the git history of doc-closeout-2 (c09c27c)
ref: plans/tasks/0047-user-workspace-scoping.md @ ab400d8^
prs:
- number: 134
  title: 'feat(gui): root every session in a project directory'
  state: merged
  merged: '2026-08-04'
- number: 135
  title: 'feat(gui): route persisted writes by declared scope (#47)'
  state: merged
  merged: '2026-08-04'
- number: 138
  title: 'feat(project): a registry of project directories, and the reclaim actions'
  state: merged
  merged: '2026-08-04'
---

Opened 2026-08-04.

**Decision: cannet always has a project directory to work in.** Every
session is rooted in one, whether the user chose the location or cannet
created it. Workspace settings, project-scoped state, and the data
cache all live inside it, under `.cannet/`.

This task is **the directory concept and nothing else** — where it is,
what goes in it, how it is created, and how a user manages the ones
that accumulate. What *fields* live at which scope, and the UI for
editing them, belong to Tasks 45 and 46; see "Not in this task".

Removed from the roadmap on 2026-08-04 (`ab400d8`); the task file was deleted on 2026-08-04 (`ab400d8`) and lives in git history.

Last version: `plans/tasks/0047-user-workspace-scoping.md` at `ab400d8^`
