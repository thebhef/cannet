---
n: 199
title: 'Task 21: Performance Profiling Baseline'
status: done
sev: un
src: history
kind: Task 21 · completed
area: Task history
released: v0.2.0
created: '2026-06-10'
updated: '2026-07-01'
found: Reconstructed from the git history of doc-closeout-2 (c09c27c)
ref: plans/tasks/0021-performance-profiling-baseline.md @ 1b6a182^
prs:
- number: 36
  title: add backend performance measurement tools
  state: merged
  merged: '2026-07-01'
---

Opened 2026-06-10.

Profiling procedure that covers all three tiers — client (GUI),
server, and the wire between them. Metrics (frame throughput,
end-to-end latency from server ingest to GUI render, per-frame CPU
cost on each side, memory growth under sustained replay,
dropped-frame counts), instrumentation (in-process counters / timers,
sampling profiler hooks), and a reproducible workload (likely a
standard BLF replay at a known rate). Baseline numbers checked in
against the Task 8 build for each supported source (BLF replay + at
least one hardware vendor). Pulls in the perf backlog items the

…

Removed from the roadmap on 2026-07-01 (`1b6a182`); the task file was deleted on 2026-07-01 (`1b6a182`) and lives in git history.

Last version: `plans/tasks/0021-performance-profiling-baseline.md` at `1b6a182^`
