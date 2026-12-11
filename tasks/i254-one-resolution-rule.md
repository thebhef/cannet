---
n: 254
title: 'Task 92: One Resolution Rule, Not Eleven Copies'
status: done
sev: un
src: history
kind: Task 92 · completed
area: Task history
released: v0.10.0
created: '2026-08-20'
updated: '2026-08-27'
found: Reconstructed from the git history of doc-closeout-2 (c09c27c)
ref: plans/tasks/0092-one-resolution-rule.md @ aaa1e77^
prs:
- number: 357
  title: A signal's enum labels come from the database that defines it
  state: merged
  merged: '2026-08-24'
- number: 358
  title: A decode model can say whether a message carries a per-signal pick
  state: merged
  merged: '2026-08-24'
- number: 359
  title: A signal's labels and its message's calculated fields come from the database the pick names
  state: merged
  merged: '2026-08-24'
- number: 360
  title: Repoint three stale first_dbc_on_bus citations at their real referents
  state: merged
  merged: '2026-08-24'
---

Opened 2026-08-23.

> **Status 2026-08-23 — code-complete, awaiting acceptance.** All three
> phases landed 2026-08-21 on the chain (nothing has merged). The five
> exit criteria are walked in phase 3's entry, all met; Shape D stays open
> by owner ruling (owner-review-queue 2.1). Findings still owed a verdict:
> owner-review-queue 1.2, 1.3, 3.1, 3.2.

Opened by owner instruction 2026-08-20 ("sweep, with findings as
cleanup task"), immediately after
[ADR 0054](../docs/adr/0054-a-decoded-value-has-one-definition.md)
was written. The ADR states that a decoded CAN signal value has exactly

…

Removed from the roadmap on 2026-08-23 (`265c397`); the task file was deleted on 2026-08-27 (`aaa1e77`) and lives in git history.

Last version: `plans/tasks/0092-one-resolution-rule.md` at `aaa1e77^`
