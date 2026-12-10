---
n: 279
title: 'Task 125: The Suite Is Green'
status: done
sev: un
src: history
kind: Task 125 · completed
area: Task history
released: v0.10.0
created: '2026-08-26'
updated: '2026-08-30'
found: Reconstructed from the git history of doc-closeout-2 (c09c27c)
ref: plans/tasks/0125-the-suite-is-green.md @ c30ebd8^
prs:
- number: 424
  title: Drain the plot panel's mount-time re-samples before counting renders
  state: merged
  merged: '2026-08-30'
---

Opened 2026-08-27.

> **Opened 2026-08-26** by owner ruling on queue finding 3.63:
> *"re-run/fix."* The frontend suite is not reliably green, and
> `implement-phase` makes a green `frontend` job an exit criterion of
> every phase — so either phases have been reporting a flake as green,
> or the flake is recent. Both readings end the same way: the flake is
> found and fixed, not retried around.

Removed from the roadmap on 2026-08-30 (`05d7d5f`); the task file was deleted on 2026-08-30 (`c30ebd8`) and lives in git history.

Last version: `plans/tasks/0125-the-suite-is-green.md` at `c30ebd8^`
