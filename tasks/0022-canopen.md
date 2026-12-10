---
id: t0022
n: 28
title: 'Task 22: CANopen'
status: open
sev: un
src: roadmap
kind: 'Later #9 · task 22'
area: Beyond 0.10.x — feature rework and architecture
milestone: later
order: 9
updated: '2026-12-10'
found: plans/tasks at doc-closeout-2 (9923a4c)
summary: EDS ingestion and SDO / PDO decoding.
---

EDS ingestion (CANopen Electronic Data Sheet — library TBD when this
task becomes current) and SDO / PDO decoding on top of the Task 5
value-table machinery.

**Shared protocol concept:** task 132 (J1939) carries the open
question of one protocol-decoder abstraction serving both protocols —
whichever of the two grooms first designs it.

**ADR cleanup:** scrub task-number references out of
[ADR 0021](../docs/adr/0021-virtual-bus-server.md) (its CANopen
"participant vs. node" note) and the CANopen mention in
[ADR 0017](../docs/adr/0017-transmit-signal-encoder-and-bytes-source-of-truth.md)
— ADRs describe what *is*; task tracking lives here, not in the ADR.
