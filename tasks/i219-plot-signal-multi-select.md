---
n: 219
title: 'Task 49: Multi-Select Signals in the Plot Panel'
status: done
sev: un
src: history
kind: Task 49 · completed
area: Task history
released: v0.9.0
created: '2026-08-04'
updated: '2026-08-11'
found: Reconstructed from the git history of doc-closeout-2 (c09c27c)
ref: plans/tasks/0049-plot-signal-multi-select.md @ 6c10b38^
prs:
- number: 205
  title: 'feat(gui): a per-area signal selection reducer for the plot panel'
  state: merged
  merged: '2026-08-11'
- number: 206
  title: 'docs(perf): post-49a mid-slice gate reports'
  state: merged
  merged: '2026-08-11'
  planning: true
---

Opened 2026-08-04.

Act on several of a plot area's signals at once — hide/show, remove,
recolor, and add — instead of one row at a time. Split out of task 48
item 14, which was conditional on staying small.

**It is not small, and this is why.** Task 48's own test for the item
was "does a selection model have to be threaded through the signal
list, the plot areas, and the persisted per-area config?" All three:

- **The row's click is already spoken for.** A signal row's plain click
  promotes that signal to the area's primary (the one driving the
  y-axis labels/units), and the color swatch's left-click toggles

…

Removed from the roadmap on 2026-08-11 (`a244bef`); the task file was deleted on 2026-08-11 (`6c10b38`) and lives in git history.

Last version: `plans/tasks/0049-plot-signal-multi-select.md` at `6c10b38^`
