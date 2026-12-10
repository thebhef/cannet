---
n: 205
title: 'Task 32: Plot Vertical Layout: Fit-to-Panel Weights, Splitters, Enum Lanes'
status: done
sev: un
src: history
kind: Task 32 · completed
area: Task history
released: v0.2.0
created: '2026-07-11'
updated: '2026-07-26'
found: Reconstructed from the git history of doc-closeout-2 (c09c27c)
ref: plans/tasks/0032-plot-vertical-layout-enum-lanes.md @ a9625f5^
prs:
- number: 70
  title: Usability fixes
  state: merged
  merged: '2026-07-11'
- number: 87
  title: improve plot vertical sizing and add drag splitters
  state: merged
  merged: '2026-07-26'
- number: 89
  title: Drop completed Task 32 from roadmap
  state: merged
  merged: '2026-07-26'
  planning: true
---

Opened 2026-07-11.

Three coupled vertical-space problems in the plot panel
(`apps/gui/src/PlotPanel.tsx`, governed by ADR 0026). Today every
derived axis gets `flex: 1 1 0; min-height: 90px` and
`.plot-panel-areas` scrolls once N × 90 px exceeds the panel — so
per-unit / individual modes turn the panel into a scroll list.
There is no way to trade height between areas. And enums are
vertically expensive: ADR 0026's per-unit design gives *each* enum
its own axis (and even that `isEnum` slot is unwired —
`PlotPanel.tsx` calls `deriveAxesForArea` without the predicate, so

…

Removed from the roadmap on 2026-07-25 (`a9625f5`); the task file was deleted on 2026-07-25 (`a9625f5`) and lives in git history.

Last version: `plans/tasks/0032-plot-vertical-layout-enum-lanes.md` at `a9625f5^`
