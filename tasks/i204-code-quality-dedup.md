---
n: 204
title: 'Task 30: Code-Quality Debt: Deduplication & God-File Split'
status: done
sev: un
src: history
kind: Task 30 · completed
area: Task history
released: v0.2.0
created: '2026-07-01'
updated: '2026-07-28'
found: Reconstructed from the git history of doc-closeout-2 (c09c27c)
ref: plans/tasks/0030-code-quality-dedup.md @ 6914c10^
prs:
- number: 97
  title: 'test(cannet-blf): add cross-struct CAN-id extraction regression test'
  state: merged
  merged: '2026-07-27'
- number: 98
  title: 'dbc: unify the bit-walker duplicated across decode/encode/calc'
  state: merged
  merged: '2026-07-27'
- number: 99
  title: 'spill: share geometric segment-chain capacity/locate/push-grow'
  state: merged
  merged: '2026-07-27'
- number: 100
  title: 'blf: add decode_framed shared object-decode preamble helper'
  state: merged
  merged: '2026-07-27'
- number: 101
  title: 'cannet-blf: move frame_to_object_bytes construction into format::can'
  state: merged
  merged: '2026-07-27'
- number: 102
  title: Route settings.rs and state.rs through the shared persistence helper
  state: merged
  merged: '2026-07-27'
- number: 103
  title: 'gui: cover signal-catalog usage in TransmitPanel/SignalsPanel tests'
  state: merged
  merged: '2026-07-27'
- number: 104
  title: 'test(transmit): cover EnumValueCell''s list_value_tables fetch'
  state: merged
  merged: '2026-07-27'
- number: 105
  title: Add useElementPanel + useElementSources hooks (item 15 step 1)
  state: merged
  merged: '2026-07-27'
- number: 106
  title: Share DecodedSignalCell + viewport scaffolding (TraceView/ByIdTable)
  state: merged
  merged: '2026-07-27'
- number: 107
  title: 'Dedup #6: evaluate filters over the (id,bus,decoded) view, not a fake frame'
  state: merged
  merged: '2026-07-27'
- number: 108
  title: 'Split PlotPanel: extract plotPanelConfig.ts (types + parse/format helpers)'
  state: merged
  merged: '2026-07-27'
- number: 109
  title: 'dbc: extract in-memory model into model.rs'
  state: merged
  merged: '2026-07-27'
- number: 110
  title: 'gui: collapse six add*Panel handlers into addPanel(kind)'
  state: merged
  merged: '2026-07-27'
- number: 111
  title: 'Refactor: trace_store.rs -> trace_store/ directory module'
  state: merged
  merged: '2026-07-27'
- number: 112
  title: 'rbs: split file model into rbs/file_model.rs'
  state: merged
  merged: '2026-07-27'
- number: 113
  title: 'Split TransmitPanel: extract transmitFrameConfig data module'
  state: merged
  merged: '2026-07-27'
- number: 114
  title: 'Split ProjectPanel: extract connection-management UI'
  state: merged
  merged: '2026-07-27'
- number: 115
  title: 'Item #22: delete dead WatchInterfaces re-publish apparatus'
  state: merged
  merged: '2026-07-27'
- number: 116
  title: '#10 cannet-wire: delete dead batch.rs stream adapters, fix false doc'
  state: merged
  merged: '2026-07-27'
- number: 117
  title: 'plans: close out task 30, split gated item #9 into task 40'
  state: merged
  merged: '2026-07-27'
  planning: true
- number: 118
  title: 'test(cannet-blf): add cross-struct CAN-id extraction regression test'
  state: merged
  merged: '2026-07-28'
---

Opened 2026-07-01.

A standing-back quality probe of the codebase. First run 2026-06-28
(automated probe); **refined 2026-07-02 by a multi-agent audit** — 11
scoped reviewers (per-subsystem, duplication hunters, architecture)
each followed by an adversarial verifier that re-checked every claim
against the code. 81 findings survived verification, 0 were refuted;
verifier corrections are folded into the items below. The structure is
mostly healthy — the problems concentrate in a short tail of god-files
plus copy-pasted hot-path machinery.

This is **cleanup debt, not new behaviour**: every item lands under a

…

Removed from the roadmap on 2026-07-26 (`6914c10`); the task file was deleted on 2026-07-26 (`6914c10`) and lives in git history.

Last version: `plans/tasks/0030-code-quality-dedup.md` at `6914c10^`
