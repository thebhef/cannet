---
id: t0124
n: 25
title: 'Task 124: One Toolbar'
status: open
sev: un
src: roadmap
kind: 'Later #6 · task 124'
area: Beyond 0.10.x — feature rework and architecture
milestone: later
order: 6
updated: '2026-12-10'
found: plans/tasks at doc-closeout-2 (9923a4c)
summary: |-
  The app-level toolbar and the ten panel toolbars wear one button style
  but remain hand-laid flex rows; converge them on a shared toolbar
  control that owns layout and wrap-vs-overflow, settling
  `useToolbarFit`'s one-consumer question. Opened from queue finding 3.21;
  owner-placed later, definitely not immediate scope.
---

> **Opened 2026-08-26** by owner ruling on queue finding 3.21: *"feels
> like it's for the common 'toolbar' abstraction if we don't already
> have it. The app-level toolbar and the individual panel toolbars
> should be just about ready to converge. Maybe a new task for that
> later, definitely not immediate scope."*

Task 108 gave every bar the same button style, so the app-level
toolbar and the ten panel toolbars now *look* converged while still
being hand-laid flex rows, each deciding wrap/overflow for itself. The
convergence they are "just about ready" for is structural: one shared
toolbar control that owns layout, wrap-vs-overflow, and fit.

## Scope (to be groomed when scheduled)

- Extract a shared toolbar component the app bar and the panel bars
  both render through, owning the row layout the bars currently
  hand-write.
- `useToolbarFit` (shipped in task 108 with `StatusBar` as its only
  consumer) either gains its consumers here or the convergence decides
  wrap is the rule and it goes — one answer, not per-bar answers. The
  top toolbar's wrap-vs-overflow question (queue 3.21) is settled by
  whichever this task picks.
- No visual change is the goal: the button style already matches;
  this is the layout layer beneath it.
- **Say "button", not "chip"** (owner ruling 2026-08-31): "chip" is
  retired for pressable controls — the prose docs already say button.
  This task carries the vocabulary into the code it is already
  rewriting: `ChipButton`, `ChipSegment`, the `chip-button` /
  `status-chip` CSS family and their test kits rename to button terms,
  and ADR 0055 is amended to match. "Chip" survives only for
  non-interactive indicator tags (the load-progress/status chips,
  event subject chips, pattern chips).
- **One filter control** (queue 3.24, ruled 2026-08-26): the RBS
  Signals and View Signals status-filter buttons hand-write
  `<button className="status-chip chip-button">` for a per-status tall
  swatch the owner ruled unnecessary — *"I'm not sure they actually
  need to be a different control. The tall color swatch doesn't seem
  necessary."* And the swatch-bearing checkbox rows of
  `EventKindFilter` (the notes/diagnostics filters in the events,
  trace and plot panels) — *"those can all be the same control I
  think."* Converge all of them onto the shared button control; the
  per-status colour survives as whatever indicator that one control
  offers, not as bespoke markup per bar.
- Avoid GUI bouncing - in 0.9.0 GUI bouncing was observed when labels/buttons
  changed size. It is expected that nothing was done to avoid this in the 0.10.0
  effort and that it will still be reproducible. Attempt to reproduce and 
  add a mitigation.

## Not immediate scope

Owner-placed at the back of the current cluster: nothing blocks on it,
and it should not start before the queue's chrome findings are
dispositioned (they touch the same files).

## Exit criteria

Groomed when scheduled; at minimum: every toolbar renders through the
shared control, `useToolbarFit` has either real consumers or no
callers, and no bar's controls or visual output change (pinned by the
existing per-bar tests staying green unmodified).
