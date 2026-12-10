---
n: 215
title: 'Task 45: Settings-Store Consolidation'
status: done
sev: un
src: history
kind: Task 45 · completed
area: Task history
released: v0.6.0
created: '2026-08-04'
updated: '2026-08-04'
found: Reconstructed from the git history of doc-closeout-2 (c09c27c)
ref: plans/tasks/0045-settings-store-consolidation.md @ ab400d8^
prs:
- number: 133
  title: 'fix(gui): re-read settings before merging a panel edit'
  state: merged
  merged: '2026-08-04'
- number: 137
  title: 'task 45 stage 2: move the system-log level into settings, type showValues'
  state: merged
  merged: '2026-08-04'
- number: 139
  title: 'settings: a malformed value costs its field, not the whole document'
  state: merged
  merged: '2026-08-04'
- number: 140
  title: 'settings: promote the trace view''s creation defaults (task 45 stage 5)'
  state: merged
  merged: '2026-08-04'
- number: 141
  title: 'settings: promote startup behaviour (task 45 stage 5)'
  state: merged
  merged: '2026-08-04'
---

Opened 2026-08-04.

`settings.json` should be the single place every app-level knob lives.
Today it holds three fields, while a few dozen decisions a user might
reasonably want to change live as module constants, per-panel layout
blobs, or environment variables. This task closes that gap — and fixes
the store's own defects first, because growing a store with a
lost-update race in it just multiplies the race.

Removed from the roadmap on 2026-08-04 (`ab400d8`); the task file was deleted on 2026-08-04 (`ab400d8`) and lives in git history.

Last version: `plans/tasks/0045-settings-store-consolidation.md` at `ab400d8^`
