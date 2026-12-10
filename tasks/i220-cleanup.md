---
n: 220
title: 'Task 50: Cleanup and Usage Fixes'
status: done
sev: un
src: history
kind: Task 50 · completed
area: Task history
released: v0.8.1
created: '2026-08-05'
updated: '2026-08-06'
found: Reconstructed from the git history of doc-closeout-2 (c09c27c)
ref: plans/tasks/0050-cleanup.md @ 02e12cb^
prs:
- number: 160
  title: 'docs(plans): retire task 48, open task 50 with the next round of findings'
  state: merged
  merged: '2026-08-05'
  planning: true
- number: 161
  title: 'test(gui): stop the shared-x-window test racing the post-mount rebuild'
  state: merged
  merged: '2026-08-05'
- number: 162
  title: 'fix(plot): a constant signal''s axis reads the value it holds'
  state: merged
  merged: '2026-08-05'
- number: 163
  title: 'feat(gui): rename a panel from its own tab'
  state: merged
  merged: '2026-08-05'
- number: 164
  title: 'feat(gui): name the project, the capture and the version in the title bar'
  state: merged
  merged: '2026-08-05'
- number: 165
  title: 'feat(gui): fold the project panel''s sections, and group its elements by type'
  state: merged
  merged: '2026-08-05'
- number: 166
  title: 'docs(task-50): add items 12-14 from usage findings'
  state: merged
  merged: '2026-08-05'
  planning: true
- number: 167
  title: 'docs(task-50): item 12 repro detail, add item 15'
  state: merged
  merged: '2026-08-05'
  planning: true
- number: 168
  title: 'feat(dbc): compute the decimal precision a signal''s factor implies'
  state: merged
  merged: '2026-08-05'
- number: 169
  title: 'feat(plot): a per-axis manual y range and log flag in panel config'
  state: merged
  merged: '2026-08-05'
- number: 170
  title: 'fix(plot): recolor a live series instead of only its swatch'
  state: merged
  merged: '2026-08-05'
- number: 171
  title: 'feat(gui): rename a panel in the palette''s second stage'
  state: merged
  merged: '2026-08-05'
- number: 172
  title: 'fix(gui): commit an enum value cell on the pick, not on blur'
  state: merged
  merged: '2026-08-05'
- number: 173
  title: 'docs(task-50): settle item 15''s collapse unit and record the signals-view blocker'
  state: merged
  merged: '2026-08-05'
  planning: true
- number: 174
  title: 'build(pre-commit): scope the test gate to what a commit touches'
  state: merged
  merged: '2026-08-05'
- number: 175
  title: 'fix(trace): let the chronological view scroll to its last rows'
  state: merged
  merged: '2026-08-05'
- number: 176
  title: 'revert(gui): drop the tab rename affordance, leaving the palette prompt'
  state: merged
  merged: '2026-08-05'
- number: 177
  title: 'docs(task-50): item 15 was misread; specify item 16, named signal sections'
  state: merged
  merged: '2026-08-05'
  planning: true
- number: 178
  title: 'docs(task-50): reopen items 7 and 16, add items 17-19 from usage feedback'
  state: merged
  merged: '2026-08-05'
  planning: true
- number: 179
  title: 'fix(trace): feed row expansion into the chronological view''s scroll geometry'
  state: merged
  merged: '2026-08-05'
- number: 180
  title: 'fix(gui): pick enum signal values from the shared combobox'
  state: merged
  merged: '2026-08-05'
- number: 181
  title: 'fix(trace): drop the by-id caret; the row is the disclosure'
  state: merged
  merged: '2026-08-05'
- number: 182
  title: 'fix(gui): grant set-title, and stop swallowing the rejection'
  state: merged
  merged: '2026-08-05'
---

Opened 2026-08-05.

Loose ends carried out of task 48, plus a further round of defects and
small features found by using the app.

They share no design and gate nothing. Land them independently, one
commit each, and strike each as it goes.

Removed from the roadmap on 2026-08-06 (`02e12cb`); the task file was deleted on 2026-08-06 (`02e12cb`) and lives in git history.

Last version: `plans/tasks/0050-cleanup.md` at `02e12cb^`
