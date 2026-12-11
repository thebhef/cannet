---
n: 195
title: 'Task 17: Windowed-Model Convergence'
status: done
sev: un
src: history
kind: Task 17 · completed
area: Task history
released: v0.2.0
created: '2026-06-10'
updated: '2026-07-01'
found: Reconstructed from the git history of doc-closeout-2 (c09c27c)
ref: plans/tasks/0017-windowed-model-convergence.md @ 1fe0737^
prs:
- number: 40
  title: implement first part of 0017
  state: merged
  merged: '2026-07-01'
- number: 41
  title: implement fetch_filtered_trace delta fix; update perf baseline
  state: merged
  merged: '2026-07-01'
- number: 42
  title: by-id panel - common windowed-source behavior,virtualize table view, fetch by page
  state: merged
  merged: '2026-07-01'
- number: 43
  title: add expected message counts to instrumentation, fix perf
  state: merged
  merged: '2026-07-01'
- number: 44
  title: move per-plot signal y-extent host side, retire traceRangesRef
  state: merged
  merged: '2026-07-01'
  planning: true
- number: 45
  title: remove plot areacache, resample on useDecimatedRange
  state: merged
  merged: '2026-07-01'
---

Opened 2026-06-10.

Converge the GUI's four hand-rolled view caches — raw chronological
trace, filtered trace, by-ID table, and plot — onto the single
windowed-source contract defined in
[ADR 0025](../docs/adr/0025-frontend-windowed-source-contract.md):
one frontend primitive and one set of host accessor signatures
(`RowPage`, `DecimatedRange`) in place of four bespoke caches.

The principle this serves — thin views over a host-side model — is
[ADR 0003](../docs/adr/0003-tauri-shell-react-frontend.md) and
CLAUDE.md § GUI architecture; the indefinite-length model the contract
is designed against is

…

Removed from the roadmap on 2026-07-01 (`1fe0737`); the task file was deleted on 2026-07-01 (`1fe0737`) and lives in git history.

Last version: `plans/tasks/0017-windowed-model-convergence.md` at `1fe0737^`
