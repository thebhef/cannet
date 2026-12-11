---
n: 221
title: 'Task 51: Shared gridview interaction layer'
status: done
sev: un
src: history
kind: Task 51 · completed
area: Task history
released: v0.8.1
created: '2026-08-06'
updated: '2026-08-06'
found: Reconstructed from the git history of doc-closeout-2 (c09c27c)
ref: plans/tasks/0051-gridview.md @ 6293bc3^
prs:
- number: 184
  title: 'feat(gridview): the row space and the cursor arithmetic'
  state: merged
  merged: '2026-08-06'
- number: 185
  title: 'feat(signals): the signal view navigates and selects on the gridview'
  state: merged
  merged: '2026-08-06'
- number: 186
  title: 'feat(trace): the by-id view navigates, selects and drags on the gridview'
  state: merged
  merged: '2026-08-06'
- number: 187
  title: 'feat(gridview): the shared filter slot (#183)'
  state: merged
  merged: '2026-08-06'
- number: 188
  title: 'docs(signals): cite the ADR, not a plan item (#183)'
  state: merged
  merged: '2026-08-06'
  planning: true
- number: 189
  title: 'perf(rbs): intern the tree''s row identity, don''t rebuild it per refresh (#183)'
  state: merged
  merged: '2026-08-06'
- number: 190
  title: 'plan: D4 assigns plain Shift+click — replace-with-range'
  state: merged
  merged: '2026-08-06'
  planning: true
---

Opened 2026-08-06.

**Status: implementation complete, pending human review (2026-08-05).**
Slices A–D are landed and the exit criteria are walked at the foot of
the status log. **One criterion is not met** — the ADR 0031 render-tier
perf gate reports a reproducible JS-heap regression against a same-day
pre-gridview control (see "D.4 perf gate"). Whether that blocks the
task or becomes its own slice is a review decision.
Supersedes task 50 items 17 (keyboard
nav) and 18 (selection / multiselect / drag-and-drop), which grew
into one architectural effort: a shared tree/grid interaction layer

…

Removed from the roadmap on 2026-08-06 (`6293bc3`); the task file was deleted on 2026-08-06 (`6293bc3`) and lives in git history.

Last version: `plans/tasks/0051-gridview.md` at `6293bc3^`
