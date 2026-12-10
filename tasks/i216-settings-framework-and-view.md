---
n: 216
title: 'Task 46: Settings Framework & View'
status: done
sev: un
src: history
kind: Task 46 · completed
area: Task history
released: v0.6.0
created: '2026-08-04'
updated: '2026-08-04'
found: Reconstructed from the git history of doc-closeout-2 (c09c27c)
ref: plans/tasks/0046-settings-framework-and-view.md @ ab400d8^
prs:
- number: 136
  title: 'settings: a host-side descriptor for every setting'
  state: merged
  merged: '2026-08-04'
---

Opened 2026-08-04.

[Task 45](0045-settings-store-consolidation.md) takes `settings.json`
from three fields past twenty-five. A flat hand-rolled panel was the
right call at three ([ADR 0034](../docs/adr/0034-settings-vs-state-and-custom-settings-panel.md)
§2, and it says so explicitly); at twenty-five it is a wall of
controls. This task builds the surface that makes a settings store that
size usable: **tagged settings, fuzzy search, a grouped tree, and
developer settings hidden by default.**

It also settles the design question Task 45 raises. ADR 0034 rejected a

…

Removed from the roadmap on 2026-08-04 (`ab400d8`); the task file was deleted on 2026-08-04 (`ab400d8`) and lives in git history.

Last version: `plans/tasks/0046-settings-framework-and-view.md` at `ab400d8^`
