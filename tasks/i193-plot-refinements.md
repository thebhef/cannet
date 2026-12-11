---
n: 193
title: 'Task 15: Plot Refinements'
status: done
sev: un
src: history
kind: Task 15 · completed
area: Task history
released: v0.2.0
created: '2026-06-10'
updated: '2026-06-10'
found: Reconstructed from the git history of doc-closeout-2 (c09c27c)
ref: plans/tasks/0015-plot-refinements.md @ 01d49cd^
prs:
- number: 25
  title: 'task 15: show-points tri-state on the plot toolbar'
  state: merged
  merged: '2026-06-10'
---

Opened 2026-06-10.

Plot-panel ergonomics: rendering points on the plot (a tri-state
"show points" toggle) plus a cluster of plot-area / axis improvements.
Vocabulary follows
[ADR 0026](../docs/adr/0026-plot-areas-compose-axes-configure.md):
a **plot panel** holds **plot areas** (curated signal groups); each
area lays its **series** across one or more **axes** per its **y-axis
mode**; an axis has a y **scale** driven by its **primary signal**.

What lands:

- **Show-points control** — a tri-state toggle on the plot panel
  toolbar (next to "fit data" / "fit y" / "follow live"):

…

Removed from the roadmap on 2026-06-10 (`01d49cd`); the task file was deleted on 2026-06-10 (`01d49cd`) and lives in git history.

Last version: `plans/tasks/0015-plot-refinements.md` at `01d49cd^`
