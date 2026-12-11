---
n: 278
title: 'Task 122: A File Keeps What You Wrote'
status: done
sev: un
src: history
kind: Task 122 · completed
area: Task history
released: v0.10.0
created: '2026-08-26'
updated: '2026-08-30'
found: Reconstructed from the git history of doc-closeout-2 (c09c27c)
ref: plans/tasks/0122-a-file-keeps-what-you-wrote.md @ c30ebd8^
prs:
- number: 418
  title: Reshape the review queue around the reader, and walk its first section
  state: closed
- number: 428
  title: 'Keep what a capture file was given: colour, clock, order, unknown keys'
  state: merged
  merged: '2026-08-30'
---

Opened 2026-08-27.

> **Opened 2026-08-26** from the owner's walk of
> [`owner-review-queue.md`](README.md) § 3A — findings
> **3.9, 3.15, 3.30, 3.59** plus one consistency ruling from the same
> conversation. All five are ruled; there are no open questions. One
> phase, one branch, each fix test-first.

Five small fixes in the capture-format layer. The common thread: a file
cannet writes or reads should carry exactly what the user put in it —
no colour quietly dropped, no wall clock lost to a kill, no future
build's keys discarded, no foreign file's disorder trusted into a wrong
plot.

Removed from the roadmap on 2026-08-30 (`05d7d5f`); the task file was deleted on 2026-08-30 (`c30ebd8`) and lives in git history.

Last version: `plans/tasks/0122-a-file-keeps-what-you-wrote.md` at `c30ebd8^`
