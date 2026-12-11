---
n: 260
title: 'Task 98: Signals Render Wrong on a Common Scale'
status: done
sev: un
src: history
kind: Task 98 · completed
area: Task history
released: v0.10.0
created: '2026-08-20'
updated: '2026-08-31'
found: Reconstructed from the git history of doc-closeout-2 (c09c27c)
ref: plans/tasks/0098-common-scale-wrong.md @ aaa1e77^
prs:
- number: 363
  title: An axis draws one scale, so no series is drawn at an amplitude the axis does not state
  state: merged
  merged: '2026-08-24'
- number: 448
  title: Furnish task 98's defect as a file
  state: merged
  merged: '2026-08-31'
---

Opened 2026-08-23.

> **Status 2026-08-23 — code-complete, awaiting acceptance.** Landed
> 2026-08-21 on the chain (nothing has merged), investigation-first as
> instructed: one hypothesis confirmed, three refuted. The four exit
> criteria are walked in the status log, all met. Findings still owed a
> verdict: owner-review-queue 1.1 (the fix reverses an ADR 0026 decision)
> and 3.4.

Opened by owner instruction 2026-08-20, from 0.9.0 usage feedback:

> 0.9.0 still has signals not showing up on common scale correctly;
> observed a signal valued at -200A to 0 rendered as like, -1.5 to 0.

…

Removed from the roadmap on 2026-08-23 (`265c397`); the task file was deleted on 2026-08-27 (`aaa1e77`) and lives in git history.

Last version: `plans/tasks/0098-common-scale-wrong.md` at `aaa1e77^`
