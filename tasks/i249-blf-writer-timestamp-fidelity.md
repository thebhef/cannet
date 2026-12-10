---
n: 249
title: 'Task 87: BLF Writer Timestamp Fidelity'
status: done
sev: un
src: history
kind: Task 87 · completed
area: Task history
released: v0.10.0
created: '2026-08-19'
updated: '2026-08-27'
found: Reconstructed from the git history of doc-closeout-2 (c09c27c)
ref: plans/tasks/0087-blf-writer-timestamp-fidelity.md @ aaa1e77^
prs:
- number: 339
  title: A BLF's objects need not climb, and our reader never assumed they did
  state: merged
  merged: '2026-08-22'
- number: 340
  title: A BLF's start time is declared by the caller, not latched from the first frame
  state: merged
  merged: '2026-08-22'
---

Opened 2026-08-22.

> **Status 2026-08-23 — code-complete, awaiting acceptance.** Both phases
> landed 2026-08-19 on the chain (nothing has merged). The four exit
> criteria are walked in phase 2's entry, all met. Finding still owed a
> verdict: owner-review-queue **3.49** — no Vector tool has been watched
> reading a cannet BLF that carries a descending object timestamp, which
> this task's fix makes more likely to occur.

Opened by owner ruling 2026-08-19, from a side finding of task 86
phase 1. `BlfCaptureWriter` **silently clamps a frame that precedes the

…

Removed from the roadmap on 2026-08-23 (`265c397`); the task file was deleted on 2026-08-27 (`aaa1e77`) and lives in git history.

Last version: `plans/tasks/0087-blf-writer-timestamp-fidelity.md` at `aaa1e77^`
