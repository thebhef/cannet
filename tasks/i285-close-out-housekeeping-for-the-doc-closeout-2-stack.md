---
n: 285
title: Close-out housekeeping for the doc-closeout-2 stack
status: open
sev: un
src: page
kind: Housekeeping
area: Close-out
created: '2026-09-06'
updated: '2026-12-06'
found: Moved from the owner review queue § 5
review:
- date: '2026-10-03'
  kind: housekeeping
  state: open
  by: review queue
  text: |-
    Perf reports at the tip (2026-10-03, `60ee06cf`, four 60 s ev-zonal
    captures in `docs/performance-measurements/frontend/`): warm runs
    green on all 31 gated metrics; `tx_late_ms_max` sits at 33–59 ms vs
    a 15 ms stored baseline, but the same-day `main` control reads 31–35,
    so it is the machine, not the stack. Fold into `baseline.json` or
    delete at close-out; never promote without the owner.
- date: '2026-10-03'
  kind: housekeeping
  state: open
  by: review queue
  text: |-
    Perf reports at the new tip (2026-10-03, `e04f9087`, four 60 s
    ev-zonal captures, same files): all 31 gated metrics green on all
    four. Two shifts worth reading, both from 121 (the wire writes the
    Tx row): `tx_late_ms_max` **fell** 33–72 → 4–5 ms and `flush_ms_max`
    13–65 → 8 ms (the scheduler thread no longer appends a row per
    frame); `lag_ms_max` **rose** 2–6 → 7–17 ms warm (limit 40.8) and the
    host now ingests twice the frames (`hardware-peak ingest_fps`
    999 → 1999: each transmit comes back as an echo row). Memory flat
    (host 65 MB, renderer ~325 MB, tree ~750 MB). `tx_fps` 1603–1606
    measured from echoes — the PEAK echo arrives at full rate. Below the
    owner's stop threshold (not >10 ms across all runs); recorded, not
    acted on.
- date: '2026-09-06'
  kind: housekeeping
  state: open
  by: review queue
  text: |-
    Perf series review + baseline fold-in (owner ruling 2026-09-06:
    collect during the campaign, never gate; judge the series at
    close-out). Watch `tx_late_ms_max` in that read: it straddles its
    55.7 ms limit on an unchanged 139-6 build (six runs, 9.5–85 ms)
    the diff can't reach.
- date: '2026-09-06'
  kind: housekeeping
  state: open
  by: review queue
  text: |-
    **Review the tiered-verification scheme** (owner, 2026-09-06): the
    `implement-phase` § 3 rewrite — scoped per-phase checks, full
    matrix once per task — gets reviewed at this campaign's close-out:
    did anything slip through a scoped phase to the task-final run, and
    is the tier split right?
- date: '2026-12-06'
  kind: housekeeping
  state: open
  by: review queue
  text: |-
    **Re-apply the parked ev-zonal layout autosave** on the stack tip:
    `git apply <scratchpad>/ev-zonal-autosave.patch` (a full copy of the
    file is beside it). Overseer holds the path; it is the owner's
    undispositioned edit, not part of any branch.
- date: '2026-09-20'
  kind: housekeeping
  state: open
  by: review queue
  text: |-
    **Dispose of the tip perf report**
    `docs/performance-measurements/frontend/2026-09-20-25ffdf9e-feedback-tip-run1.json`
    (fold into the series review above or delete).
---

Perf-report disposal, baseline review and other chores owed when the doc-closeout-2 stack closes out. Each one is a housekeeping review entry on this item.
