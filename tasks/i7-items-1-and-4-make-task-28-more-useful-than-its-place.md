---
n: 7
title: Items 1 and 4 make task 28 more useful than its place suggests
status: done
sev: lo
kind: Ordering note
area: plans, examples
released: Unreleased
created: '2026-12-10'
updated: '2026-12-10'
found: 10 Dec 2026, roadmap pass; rechecked on doc-closeout-2 (c09c27c)
---

Task 28 (RBS external value-source binding) sits at #13 of 16 in "Beyond 0.10.x" on doc-closeout-2. It is the clean answer to item 4: an external drive-cycle source feeding RBS on a virtual bus gives moving signals with no hardware and no BLF replay, so it doesn't depend on item 1.

Not a defect; worth a look when the roadmap is next reordered. The cheaper stopgap is still to fix item 1 and commit the generator and a demo BLF under `examples/`.

## Status log

- 2026-12-10 — closed: the roadmap order it refers to no longer exists; its substance is now a `finding` review entry on item 42.
