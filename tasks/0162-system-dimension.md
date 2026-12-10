---
id: t0162
n: 35
title: 'Task 162: System Dimension'
status: open
sev: un
src: roadmap
kind: 'Later #16 · task 162'
area: Beyond 0.10.x — feature rework and architecture
milestone: later
order: 16
updated: '2026-12-10'
found: plans/tasks at doc-closeout-2 (9923a4c)
summary: |-
  Signals carry a system dimension (e.g. string- vs cell-level vs LV
  supply voltage); the per-unit view groups each dimension separately.
  Ungroomed.
---

Opened 2026-10-03 by owner request. **Ungroomed** — captures the idea
only; scope, design questions and exit criteria come at grooming.

## Why

An application's signals live at different levels of the system, and
the same unit means very different magnitudes at each. Owner's
example: in one application, **string-level**, **cell-level** and
**LV supply** voltages are all volts, but they are different
*dimensions* of the system.

## Idea

Give signals a system **dimension** (e.g. string / cell / LV supply).
In the plot's **per-unit** view, signals of the same unit but different
dimensions are **grouped separately** rather than sharing one lane/axis.

## Open questions

To be raised at grooming.
