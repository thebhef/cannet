---
n: 247
title: 'Task 81: Bus-Scoped Decode Identity'
status: done
sev: un
src: history
kind: Task 81 · completed
area: Task history
released: v0.10.0
created: '2026-08-15'
updated: '2026-08-27'
found: Reconstructed from the git history of doc-closeout-2 (c09c27c)
ref: plans/tasks/0081-bus-scoped-decode.md @ aaa1e77^
prs:
- number: 330
  title: The pyramid decode path ignored DBC bus scoping, so a series on one bus could be decoded by a databa
  state: merged
  merged: '2026-08-22'
- number: 331
  title: list_value_tables resolves per bus
  state: merged
  merged: '2026-08-22'
- number: 333
  title: Re-gate rx_gap_short_frac_worst at a regression-sized limit
  state: merged
  merged: '2026-08-22'
---

Opened 2026-08-16.

Opened by owner ruling 2026-08-15 on Task 76 phase 1's recorded
divergence: "this seems probably wrong; if a signal is on two busses
it's not necessarily expected to be the same thing, could be a
different instance of same ECU, for example."

Removed from the roadmap on 2026-08-22 (`7f8aa5e`); the task file was deleted on 2026-08-27 (`aaa1e77`) and lives in git history.

Last version: `plans/tasks/0081-bus-scoped-decode.md` at `aaa1e77^`
