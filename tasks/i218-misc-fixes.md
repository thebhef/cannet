---
n: 218
title: 'Task 48: Miscellaneous Fixes'
status: done
sev: un
src: history
kind: Task 48 · completed
area: Task history
released: v0.7.0
created: '2026-08-04'
updated: '2026-08-05'
found: Reconstructed from the git history of doc-closeout-2 (c09c27c)
ref: plans/tasks/0048-misc-fixes.md @ 8161aa9^
prs:
- number: 144
  title: usage feedback
  state: merged
  merged: '2026-08-04'
- number: 145
  title: 'build(pre-commit): drop the full test suites from the commit gate'
  state: merged
  merged: '2026-08-04'
- number: 146
  title: 'fix(signals): render raw bit fields in hex, never integers as exponents'
  state: merged
  merged: '2026-08-04'
- number: 147
  title: 'refactor(dbc): one "raw field" predicate, on the model'
  state: merged
  merged: '2026-08-04'
- number: 148
  title: 'fix(signals): render a signal''s unit as its own element, not part of the value'
  state: merged
  merged: '2026-08-04'
- number: 149
  title: 'fix(gui): bound the project panel to its dock group so it scrolls'
  state: merged
  merged: '2026-08-04'
- number: 150
  title: 'fix(gui): scroll the color-map panel and the trace table''s columns'
  state: merged
  merged: '2026-08-04'
- number: 151
  title: 'fix(transmit): keep the calculated-fields editor alive mid-edit (#48.7)'
  state: merged
  merged: '2026-08-04'
- number: 152
  title: 'fix(plot): hidden enum lanes drop out of the lane layout'
  state: merged
  merged: '2026-08-04'
- number: 153
  title: 'fix(gui): edit a signal pattern in place instead of remove-and-retype (#125)'
  state: merged
  merged: '2026-08-04'
- number: 154
  title: 'fix(plot): bound a plot area''s share of the UI thread'
  state: merged
  merged: '2026-08-04'
- number: 155
  title: 'feat(plot): read the free cursor''s time out on the x-axis label'
  state: merged
  merged: '2026-08-04'
- number: 156
  title: 'feat(plot): drag-reorder a panel''s plot areas'
  state: merged
  merged: '2026-08-04'
- number: 157
  title: name the frozen sidecar in a Windows process list
  state: merged
  merged: '2026-08-04'
- number: 158
  title: 'feat(trace): hover a row''s time for its local date and time'
  state: merged
  merged: '2026-08-04'
- number: 159
  title: 'fix(gui): scroll the system messages view sideways to the longest message'
  state: merged
  merged: '2026-08-04'
---

Opened 2026-08-04.

A collection of independent defects found by using the app. They share
no design and gate nothing; they are grouped so they get scheduled at
all rather than living in the backlog until they rot.

**Each item is independently shippable.** Land them in whatever order
suits, one commit each, and strike them from this list as they go. Fix
bugs by writing the failing test first — several of these are timing or
layout bugs whose reproduction is the hard half.

Removed from the roadmap on 2026-08-05 (`8161aa9`); the task file was deleted on 2026-08-05 (`8161aa9`) and lives in git history.

Last version: `plans/tasks/0048-misc-fixes.md` at `8161aa9^`
