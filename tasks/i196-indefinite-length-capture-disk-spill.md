---
n: 196
title: 'Task 18: Indefinite-Length Capture (Disk-Spill)'
status: done
sev: un
src: history
kind: Task 18 · completed
area: Task history
released: v0.2.0
created: '2026-06-10'
updated: '2026-07-01'
found: Reconstructed from the git history of doc-closeout-2 (c09c27c)
ref: plans/tasks/0018-indefinite-length-capture-disk-spill.md @ 81178fb^
prs:
- number: 46
  title: add mmap disk spill store crate
  state: merged
  merged: '2026-07-01'
- number: 47
  title: add disk-spilling frame id index
  state: merged
  merged: '2026-07-01'
- number: 48
  title: add disk-spill perf test
  state: merged
  merged: '2026-07-01'
- number: 49
  title: add disk-spilled by-id index and hook it up to host perf test
  state: merged
  merged: '2026-07-01'
- number: 50
  title: add signal disk-spill cache hook it up to host perf test
  state: merged
  merged: '2026-07-01'
- number: 51
  title: cut over to mmap'd trace store
  state: merged
  merged: '2026-07-01'
- number: 52
  title: implement filtered trace view against disk-spilled trace store
  state: merged
  merged: '2026-07-01'
- number: 53
  title: persist a manifest to support reopening flushed disk store
  state: merged
  merged: '2026-07-01'
- number: 54
  title: add project uuid field
  state: merged
  merged: '2026-07-01'
- number: 55
  title: reload trace buffer from last run
  state: merged
  merged: '2026-07-01'
- number: 56
  title: wire up signal cache mmap, thin plot points, add frontend memory usage to perf check
  state: merged
  merged: '2026-07-01'
- number: 57
  title: settings for disk spilling, some planning
  state: merged
  merged: '2026-07-01'
- number: 58
  title: add events to disk spill
  state: merged
  merged: '2026-07-01'
- number: 59
  title: add settings panel, exit palette commands
  state: merged
  merged: '2026-07-01'
- number: 60
  title: add support for low-water-mark in disk spill
  state: merged
  merged: '2026-07-01'
- number: 61
  title: evict and drop messages above cache size cap
  state: merged
  merged: '2026-07-01'
- number: 62
  title: some rework of notes/event markers, and add marker at trace truncation
  state: merged
  merged: '2026-07-01'
- number: 63
  title: bugfixes, close out disk spill task, perf  baseline
  state: merged
  merged: '2026-07-01'
  planning: true
---

Opened 2026-06-10.

Capture indefinite-length (10^7–10^9 frames, multi-hour→multi-day): spill raw
frame store to disk, every historical row still addressable. Req
[ADR 0001](../docs/adr/0001-indefinite-length-capture.md) (random-access,
loss-free); on-disk format + I/O **normative**
[ADR 0002](../docs/adr/0002-disk-spill-store.md). Model-side twin of the
frontend windowed-source: 2nd impl of `RowPage`/`DecimatedRange`
([ADR 0025](../docs/adr/0025-frontend-windowed-source-contract.md)) — no
contract/view change. Disk-spill store = live working store (ephemeral

…

Removed from the roadmap on 2026-07-01 (`81178fb`); the task file was deleted on 2026-07-01 (`81178fb`) and lives in git history.

Last version: `plans/tasks/0018-indefinite-length-capture-disk-spill.md` at `81178fb^`
