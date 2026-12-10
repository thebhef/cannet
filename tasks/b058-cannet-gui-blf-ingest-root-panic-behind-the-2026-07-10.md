---
id: b058
n: 135
title: '`cannet-gui` BLF ingest: **root panic behind the 2026-07-10 poisoned-mutex crash is still unidentified**'
status: open
sev: un
src: backlog
kind: '[bug]'
area: Host crates, wire, and sidecar
updated: '2026-12-10'
found: Imported from plans/backlog.md at doc-closeout-2 (c09c27c)
---

A third-party
(TSMaster-written) BLF panicked the ingest path mid-append (file not
available for repro). The mitigation shipped (former Task 34):
`trace_store.rs` recovers poisoned mutexes, and the BLF pump wraps
`run_pump` in `catch_unwind` so the next hostile BLF surfaces "load
failed: \<panic message\>" in the UI and lands the message + backtrace
in `cannet.log`. When that log appears, file the repro/fix follow-up
against the named panic site.
