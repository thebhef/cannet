---
n: 89
title: Sweep task-step-number comments (`6d`, `Step 3`, …) out of source
status: doing
sev: un
src: backlog
kind: '[cleanup]'
area: Host crates, wire, and sidecar
created: '2026-07-26'
updated: '2026-12-10'
found: Imported from plans/backlog.md at doc-closeout-2 (c09c27c)
---

~14 sites remain across `cannet-spill` (`filter_index`,
`byid`, `disk`, `sample_seq`) and host files (`signal_cache`,
`emitters`, `trace_store`'s flush module), plus a few in
`cannet-perf-measurement` and two `cannet-blf` `Cargo.toml` headers,
citing plan-step numbers in comments — the no-plan-refs rule
(CLAUDE.md § Documentation: source cites ADRs, never `plans/`).
Most survivors now hang off a stable ADR clause (`ADR 0002 DS-8 /
6d`), so the sweep is mostly dropping the trailing step number rather
than reconstructing rationale. One commit, so it doesn't drag.
A 2026-08-14 re-sweep (task 70, all pre-existing) named more
phase-number / `plans/` references to fold into the same pass:
`crates/cannet-blf/Cargo.toml:12,21`,
`crates/cannet-dbc/src/calc.rs:25`, `crates/cannet-mdf/Cargo.toml:13`,
`crates/cannet-server/src/auth.rs:42`,
`apps/gui/src/index.css:1136,3992`,
`apps/gui/src/DatabasePanel.tsx:263`,
`apps/gui/src-tauri/src/tests.rs:1907`, and several under
`servers/cannet-local-sidecar/`.

## Status log

- 2026-12-10 — status audit: in progress — d97cb36 swept the GUI and the 2026-08-14 sites are clean. Left: the `6c-*`/`6d`/`Step N` tags in cannet-spill, `signal_cache.rs` and `trace_store/flush.rs`.
