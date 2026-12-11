---
n: 99
title: '`cannet-gui` host: bridge wire-level `LogMessage` envelopes from an active sidecar Session stream into the System Messages bus'
status: open
sev: un
src: backlog
kind: '[feat]'
area: Host crates, wire, and sidecar
created: '2026-06-10'
updated: '2026-10-08'
found: Imported from plans/backlog.md at doc-closeout-2 (c09c27c)
---

Only the process-level bridge is live (stdout / stderr / exit-code →
System Messages tagged `sidecar:python-can`); in-band `LogMessage`
envelopes never arrive, so a vendor SDK warning surfaced mid-session
reaches the user only if the sidecar also `print`s it. Both ends of
the wiring exist and neither is connected: the sidecar emits them,
and the host has `system_log.rs`'s `bridge_wire_log` — which has no
production caller, because `cannet-client`'s rx loop drops
`Body::Log(_)` on the floor "for the GUI host to bridge". Picking
this up is surfacing the log body out of the client and calling the
function that is already written and tested.
