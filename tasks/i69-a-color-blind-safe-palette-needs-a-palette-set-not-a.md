---
n: 69
title: A color-blind-safe palette needs a palette set, not a setting
status: open
sev: un
src: backlog
kind: '[feat]'
area: GUI chrome and cross-cutting
created: '2026-08-04'
updated: '2026-10-08'
found: Imported from plans/backlog.md at doc-closeout-2 (c09c27c)
---

Task 45 Stage 5's palettes item says it outright: *there
is no global remedy for a color-blind user — per-signal overrides
only*. Promoting a chooser is blocked on the thing being chosen from:
- **There is one palette to pick, and it is two palettes, per
  theme.** The wheels moved into the theme layer: each theme in
  `theme.ts` carries a 16-entry `signalWheel` (read through
  `palette.ts`'s `signalWheel()`) and an 8-entry `busWheel` (read
  through `busColor.ts`). A user with a CVD needs both replaced, they
  are sized and used differently, and today the only thing that
  selects a wheel pair is the `theme` setting.
- **Sixteen distinguishable CVD-safe colors is a design problem, not
  a table.** The canonical safe set (Okabe–Ito) is eight, and
  `palette.test.ts` additionally requires every entry to hold WCAG-AA
  ≥ 4.5:1 against the app background. Whoever picks the set owes both
  properties, verified.
- **Switching wheels recolors existing work.** `stableSignalColor`
  hashes a signal key onto a wheel slot, and its test pins two known
  keys precisely because *"changing the hash silently recolors every
  non-overridden signal"*. A palette switch is the same event by
  another route, and the per-signal overrides in `signal_colors`
  (project-scoped) do *not* follow it — so a user who has overridden
  anything ends up with a mixture of the two palettes. That
  interaction rule is the design question, and it has to be answered
  before a field is added.
