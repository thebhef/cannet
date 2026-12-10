---
n: 257
title: 'Task 95: Clicking Grid Content Collapses the Row It Belongs To'
status: done
sev: un
src: history
kind: Task 95 · completed
area: Task history
released: v0.10.0
created: '2026-08-20'
updated: '2026-08-27'
found: Reconstructed from the git history of doc-closeout-2 (c09c27c)
ref: plans/tasks/0095-grid-content-click-collapses.md @ aaa1e77^
prs:
- number: 364
  title: A row's disclosed content is rows of the row space, not a blob inside one row
  state: merged
  merged: '2026-08-24'
---

Opened 2026-08-23.

> **Status 2026-08-23 — code-complete, awaiting acceptance.** All three
> phases landed 2026-08-21 on the chain (nothing has merged). The four
> exit criteria are walked in the status log, all met. Findings still owed
> a verdict: owner-review-queue 1.5 and 1.6.

Opened by owner instruction 2026-08-20, from 0.9.0 usage feedback:

> gridview; in trace view, clicking on signals collapses the message.
> It should require a click on the message to collapse it. This is true
> for other gridviews as well; expected behavior is to select rows in
> the content grid, not to collapse the gridview.

Removed from the roadmap on 2026-08-23 (`265c397`); the task file was deleted on 2026-08-27 (`aaa1e77`) and lives in git history.

Last version: `plans/tasks/0095-grid-content-click-collapses.md` at `aaa1e77^`
