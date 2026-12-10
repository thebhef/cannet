---
id: b038
n: 114
title: A keyboard edit right after a drag can amend the drag's coalesced undo step
status: open
sev: un
src: backlog
kind: '[bug]'
area: GUI chrome and cross-cutting
updated: '2026-12-10'
found: Imported from plans/backlog.md at doc-closeout-2 (c09c27c)
---

The stale-gesture close is the next pointer
press, so the one path still open is a drag whose `pointerup` went
missing (released off-window) followed by an element edit made
without touching the pointer at all — pressing `l` over a plot
(`plot.followLive.enable`, which persists) is the reachable example.
That edit amends the drag's step instead of making its own. Closing
it needs a second rule keyed on the keyboard, which has to know not
to close the rename gesture the user is typing into.
