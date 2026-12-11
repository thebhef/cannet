---
n: 192
title: 'Task 14: Rest-of-Bus Simulation + CRC / Sequence-Count Fields'
status: done
sev: un
src: history
kind: Task 14 · completed
area: Task history
released: v0.2.0
created: '2026-06-10'
updated: '2026-06-10'
found: Reconstructed from the git history of doc-closeout-2 (c09c27c)
ref: plans/tasks/0014-rest-of-bus-simulation-crc-sequence.md @ b2e8752^
prs:
- number: 27
  title: plan and implement rbs
  state: merged
  merged: '2026-06-10'
  planning: true
---

Opened 2026-06-10.

Two transmit-side features that share one mechanism: **host-computed
signal fields on messages this GUI sends.** Rest-of-bus simulation
(RBS) is the surface that sends a configured set of messages on a
cadence with live, editable signal values; CRC and sequence-count are
*auto-fields* layered onto those messages — signals whose value the
host recomputes on every send (a counter that increments and rolls
over; a CRC computed over a data range of the just-encoded payload).
Both build on the transmit encoder from Tasks 5 / 11

…

Removed from the roadmap on 2026-06-10 (`b2e8752`); the task file was deleted on 2026-06-10 (`b2e8752`) and lives in git history.

Last version: `plans/tasks/0014-rest-of-bus-simulation-crc-sequence.md` at `b2e8752^`
