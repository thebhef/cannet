---
n: 232
title: 'Task 63: Group Multiplexed Signals by Mux Arm in the DBC Panel'
status: done
sev: un
src: history
kind: Task 63 · completed
area: Task history
released: v0.9.0
created: '2026-08-11'
updated: '2026-08-30'
found: Reconstructed from the git history of doc-closeout-2 (c09c27c)
ref: plans/tasks/0063-dbc-panel-mux-grouping.md @ c30ebd8^
prs:
- number: 241
  title: Add support for DBC signal muxes for UI elements
  state: merged
  merged: '2026-08-27'
- number: 281
  title: 'docs(task66): log the exit-criteria walk and the close-out perf report'
  state: merged
  merged: '2026-08-15'
  planning: true
- number: 282
  title: 'feat(gui): serve categorical signals by runs, not by extremes'
  state: merged
  merged: '2026-08-15'
- number: 283
  title: 'feat(gui): add the shared DisclosureToggle component'
  state: merged
  merged: '2026-08-15'
- number: 284
  title: 'feat(gui): add the per-axis collapsed store beside the axis weights'
  state: merged
  merged: '2026-08-15'
- number: 285
  title: 'feat(gui): hidden signal rows compact to swatch + name'
  state: merged
  merged: '2026-08-15'
- number: 286
  title: 'fix(gui): the follow-live window''s width comes from the user, not from its own last slide'
  state: merged
  merged: '2026-08-15'
---

Opened 2026-08-11.

The DBC discovery panel renders a message's signals in `SG_` declared
order. For a multiplexed message that interleaves the arms: a real BMS
event message with one multiplexor and nine arms (46 signals) reads as
one flat list in start-bit order, `m3, m9, m5, m3, m2, …`. The arm a
signal belongs to is only visible with the panel's **details** toggle
on, and then only as a bare selector number (`mux arm m5`) with no
connection to the multiplexor's `VAL_` label.

Consequences: you cannot see which signals belong together, and the

…

Removed from the roadmap on 2026-08-14 (`68252eb`); the task file was deleted on 2026-08-30 (`c30ebd8`) and lives in git history.

Last version: `plans/tasks/0063-dbc-panel-mux-grouping.md` at `c30ebd8^`
