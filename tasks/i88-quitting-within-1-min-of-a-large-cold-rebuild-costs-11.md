---
n: 88
title: Quitting within ~1 min of a large cold rebuild costs ~11 s of synchronous pyramid flush
status: open
sev: un
src: backlog
kind: '[perf]'
area: Host crates, wire, and sidecar
created: '2026-08-11'
updated: '2026-10-08'
found: Imported from plans/backlog.md at doc-closeout-2 (c09c27c)
---

(drains to ~2.5 s once the
cadence has idled). Levers identified: raise the idle
cadence-flush budget, or harden pages as the rebuild writes them.
Current behavior stands per the owner's shutdown-flush ruling —
revisit if it bites. (The general exit hang this grew out of was
fixed — the rebuild no longer holds the model lock, ADR 0048.)
