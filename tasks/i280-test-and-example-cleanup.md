---
n: 280
title: 'Task 126: Test and Example Cleanup'
status: done
sev: un
src: history
kind: Task 126 · completed
area: Task history
released: v0.10.0
created: '2026-08-26'
updated: '2026-08-31'
found: Reconstructed from the git history of doc-closeout-2 (c09c27c)
ref: plans/tasks/0126-test-and-example-cleanup.md @ c30ebd8^
prs:
- number: 431
  title: Make the perf harness say when it measured nothing
  state: merged
  merged: '2026-08-30'
- number: 432
  title: Furnish the example files the verification walk needs, in Git LFS
  state: merged
  merged: '2026-08-30'
- number: 433
  title: Walk the owed exit criteria, and stop the suite pinning rules nobody chose
  state: merged
  merged: '2026-08-30'
- number: 443
  title: Write a capture where the user asked for it, from the first byte
  state: merged
  merged: '2026-08-31'
---

Opened 2026-08-27.

> **Opened 2026-08-26** by owner ruling on queue findings 3.45 and all
> of § 3F: *"those and everything in 3F seem to me like they merit a new
> 'test & example cleanup' task that will basically: resolve
> regressions/rot in our perf test; furnish example files for everything
> we want to demo in the frontend (use LFS, keep files small)."*
>
> This task gates the chain's close-out: the render-tier gate must not
> run until the harness stops lying (§ 1), and the verification
> checklist's acceptance rows must not claim walks that never happened
> (§ 3).

Removed from the roadmap on 2026-08-30 (`05d7d5f`); the task file was deleted on 2026-08-30 (`c30ebd8`) and lives in git history.

Last version: `plans/tasks/0126-test-and-example-cleanup.md` at `c30ebd8^`
