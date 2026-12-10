---
n: 250
title: 'Task 88: Bus Assignment Governs Decode'
status: done
sev: un
src: history
kind: Task 88 · completed
area: Task history
released: v0.10.0
created: '2026-08-19'
updated: '2026-08-27'
found: Reconstructed from the git history of doc-closeout-2 (c09c27c)
ref: plans/tasks/0088-bus-assignment-governs-decode.md @ aaa1e77^
prs:
- number: 342
  title: An unmapped import channel is dropped, not stored bus-less
  state: merged
  merged: '2026-08-22'
- number: 343
  title: The signal bench decodes through the project's real bus assignments
  state: merged
  merged: '2026-08-22'
- number: 344
  title: A pyramid built this session parks like any other
  state: merged
  merged: '2026-08-22'
- number: 345
  title: Unassigning a database stops the periodics it was driving
  state: merged
  merged: '2026-08-22'
- number: 346
  title: Host-side detection of a duplicate id across two databases on one bus
  state: merged
  merged: '2026-08-22'
- number: 347
  title: Add ColorChip, the one shared colour-picking/identity control
  state: merged
  merged: '2026-08-22'
- number: 353
  title: A time-range import reads to EOF instead of stopping at the first out-of-range frame
  state: merged
  merged: '2026-08-23'
- number: 354
  title: Record task 88 phase 7 and specify phase 8
  state: merged
  merged: '2026-08-23'
  planning: true
- number: 355
  title: The encoding fingerprint identifies the definition that decoded the value
  state: merged
  merged: '2026-08-23'
- number: 356
  title: Walk task 88's last five criteria, and carry its one open finding to 92
  state: merged
  merged: '2026-08-23'
---

Opened 2026-08-22.

> **Status 2026-08-23 — code-complete, awaiting acceptance.** All eight
> phases landed 2026-08-19 to 2026-08-21 on the chain (nothing has
> merged). Fifteen exit criteria are walked across two walk sections, all
> met, and the ADR-0031 gate the task owed was run and passed four for
> four. Findings still owed a verdict: owner-review-queue 1.4, **1.32**,
> **1.33**, **1.34**, 2.1 (ruled), 3.1, 3.2, **3.48**.

Opened by owner ruling 2026-08-19, from task 86 phase 3's finding that
a replacement DBC inherits neither the bus scoping nor the priority

…

Removed from the roadmap on 2026-08-23 (`265c397`); the task file was deleted on 2026-08-27 (`aaa1e77`) and lives in git history.

Last version: `plans/tasks/0088-bus-assignment-governs-decode.md` at `aaa1e77^`
