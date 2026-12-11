---
n: 93
title: '`cannet-local-sidecar` / upstream: **PEAK macOS PCBUSB hands python-can garbage classic-CAN timestamps**'
status: open
sev: un
src: backlog
kind: '[bug]'
area: Host crates, wire, and sidecar
created: '2026-09-18'
updated: '2026-10-08'
found: Imported from plans/backlog.md at doc-closeout-2 (c09c27c)
---

— observed 2026-07-13: a
hardware frame carried `msg.timestamp ≈ 239723374713.5 s`
(~year 9570), deterministically on every connect (python-can 4.6.1,
PCAN-USB on macOS). The sidecar now sanitizes at the driver boundary
(`_TS_PLAUSIBLE_SLACK_S` in driver_python_can.py) so this no longer
kills the frame stream, but the upstream cause is uncharacterized —
likely python-can's `TPCANTimestamp` struct math vs what PCBUSB
actually returns (the magnitude suggests garbage in
`millis_overflow`). With hardware attached, dump raw
`millis`/`millis_overflow`/`micros` per frame, identify the
mechanism, and file against python-can and/or mac-can PCBUSB.
