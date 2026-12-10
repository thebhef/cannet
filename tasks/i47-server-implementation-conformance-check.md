---
n: 47
title: Server-implementation conformance check
status: open
sev: un
src: backlog
kind: '[ci]'
area: CI / checks
created: '2026-06-10'
updated: '2026-10-08'
found: Imported from plans/backlog.md at doc-closeout-2 (c09c27c)
---

Every server
that speaks `cannet-wire` (today: `cannet-server`'s BLF replay and
virtual-bus modes, `cannet-local-sidecar`; tomorrow: other vendor
sidecars) is expected to honour the same envelope semantics —
`ConfigureBus` on the bus / interface they own, exhaustive matches
on the full envelope set, error-frame round-trip, the response
shapes `ListInterfaces` / `WatchInterfaces` promise, etc. Today
this is policed by reading code and remembering. Want a single
conformance suite (Rust integration test using `cannet-client`)
that drives a generic checklist against any server endpoint —
spin the suite against each shipping server in CI so a divergence
shows up as a test failure rather than at runtime in the GUI.
