---
n: 52
title: '`cannet-gui`: **bitfield message visualizer**'
status: open
sev: un
src: backlog
kind: '[ui]'
area: Trace view
created: '2026-06-10'
updated: '2026-10-08'
found: Imported from plans/backlog.md at doc-closeout-2 (c09c27c)
---

Render a CAN
message as its raw bits laid out as a grid (8×N cells, one per bit),
colored / lit by current value, with DBC-derived signal overlays
showing which bits belong to which signal and named flag labels for
single-bit booleans. Most natural as a row-expansion mode in the
trace view (toggle between the decoded-signal lines and a bit grid),
or as a small standalone panel for watching one ID's status flags.
Useful for messages that pack many flags into a byte where the bare
decoded-signal list is harder to read at a glance.
