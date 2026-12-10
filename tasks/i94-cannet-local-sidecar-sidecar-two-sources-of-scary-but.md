---
n: 94
title: '`cannet-local-sidecar` sidecar: **two sources of scary-but-benign log noise**'
status: open
sev: un
src: backlog
kind: '[ui]'
area: Host crates, wire, and sidecar
created: '2026-09-18'
updated: '2026-10-08'
found: Imported from plans/backlog.md at doc-closeout-2 (c09c27c)
---

(1) Closing a Vector channel while `_rx_pump` is blocked
in `ch.recv` logs a WARN `xlReceive failed (XL_ERROR)` System Message
on every disconnect — teardown, not a fault; detect the closing state
(or close the channel only after the pump exits). (2) Startup
enumeration imports every python-can hardware backend, and each
missing vendor lib logs a WARNING that trips the panel's default Warn
filter (`vxlapi64 not found`, `Kvaser canlib is unavailable`) — add a
`logging.Filter` on the root handler demoting `can.interfaces.vector`
/ `.kvaser` import noise to INFO so the breadcrumb survives below the
panel's default filter. Test with synthesized `LogRecord`s.
