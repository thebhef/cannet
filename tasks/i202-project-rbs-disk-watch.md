---
n: 202
title: 'Task 27: Live Disk-Watch for Project & RBS Files'
status: done
sev: un
src: history
kind: Task 27 · completed
area: Task history
released: v0.10.0
created: '2026-07-01'
updated: '2026-08-27'
found: Reconstructed from the git history of doc-closeout-2 (c09c27c)
ref: plans/tasks/0027-project-rbs-disk-watch.md @ aaa1e77^
prs:
- number: 336
  title: 'Write down the reload contract: when a disk change applies, and what it tells'
  state: merged
  merged: '2026-08-22'
- number: 337
  title: The open project file rides on the DBC watch set, and says when it changed
  state: merged
  merged: '2026-08-22'
- number: 338
  title: Extract the record that tells cannet's own write from someone else's
  state: merged
  merged: '2026-08-22'
  planning: true
---

Opened 2026-07-01.

> **Status 2026-08-23 — code-complete, awaiting acceptance.** All three
> phases landed 2026-08-19 on the chain (nothing has merged). The exit
> criteria are walked at the end of the status log: five met and **one
> (criterion 4) only partially met** — the host functions that stitch the
> two watches together are covered by inspection, not by tests, because
> Tauri's mock runtime will not load on Windows. Nothing in this task was
> verified by driving the GUI. Findings still owed a verdict:
> owner-review-queue 3.44, 3.45.


…

Removed from the roadmap on 2026-08-23 (`265c397`); the task file was deleted on 2026-08-27 (`aaa1e77`) and lives in git history.

Last version: `plans/tasks/0027-project-rbs-disk-watch.md` at `aaa1e77^`
