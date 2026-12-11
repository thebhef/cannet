---
n: 203
title: 'Task 29: TX Timing Robustness'
status: done
sev: un
src: history
kind: Task 29 · completed
area: Task history
released: v0.2.0
created: '2026-07-01'
updated: '2026-07-26'
found: Reconstructed from the git history of doc-closeout-2 (c09c27c)
ref: plans/tasks/0029-tx-timing-robustness-counter.md @ c707dc5^
prs:
- number: 90
  title: 'TX: advance the rolling counter per wire frame, not per tick'
  state: merged
  merged: '2026-07-26'
- number: 94
  title: 'Perf: gate on-wire rx cadence (worst per-id gap ratio + short-gap frac)'
  state: merged
  merged: '2026-07-26'
---

Opened 2026-07-01.

One defect remains: **emission cadence driven by OS timer wakes, not
the nominal period.** Second suspected defect (counter not 1:1 with
wire) resolved as **not-a-defect** — see Status.

Where: scheduler driver in `apps/gui/src-tauri/src/lib.rs`
(`take_due` → `fire_info` → transmit → `reschedule`); schedule in
`transmit_scheduler.rs`; counter/CRC fire path in `transmit_frames.rs`
(`Entry::prepare_send`, ADR 0027; seeding ADR 0028).

Removed from the roadmap on 2026-07-25 (`c707dc5`); the task file was deleted on 2026-07-25 (`c707dc5`) and lives in git history.

Last version: `plans/tasks/0029-tx-timing-robustness-counter.md` at `c707dc5^`
