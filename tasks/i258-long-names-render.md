---
n: 258
title: 'Task 96: Long Signal and Enum Names Do Not Render Correctly'
status: done
sev: un
src: history
kind: Task 96 · completed
area: Task history
released: v0.10.0
created: '2026-08-20'
updated: '2026-08-27'
found: Reconstructed from the git history of doc-closeout-2 (c09c27c)
ref: plans/tasks/0096-long-names-render.md @ aaa1e77^
prs:
- number: 366
  title: Both example projects carry the DBC long-name extension
  state: merged
  merged: '2026-08-24'
---

Opened 2026-08-23.

> **Status 2026-08-23 — code-complete, awaiting acceptance.** Landed
> 2026-08-21 on the chain (nothing has merged); sixteen surfaces fixed,
> each with a test. The three exit criteria are walked in the status log,
> all met. The perf gate was not run in-task; owner-review-queue 1.7
> records that the baseline was re-measured against the grown `ev-zonal`
> on 2026-08-22, which closes it. No finding of this task is left
> undispositioned.

Opened by owner instruction 2026-08-20, from 0.9.0 usage feedback:

> signal/_VAL names aren't rendered correctly if they're too long.

…

Removed from the roadmap on 2026-08-23 (`265c397`); the task file was deleted on 2026-08-27 (`aaa1e77`) and lives in git history.

Last version: `plans/tasks/0096-long-names-render.md` at `aaa1e77^`
