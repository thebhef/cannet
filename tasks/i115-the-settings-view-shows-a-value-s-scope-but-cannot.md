---
n: 115
title: The settings view shows a value's scope but cannot change it
status: open
sev: un
src: backlog
kind: '[cannet-gui]'
area: Packaging and naming
created: '2026-08-04'
updated: '2026-10-08'
found: Imported from plans/backlog.md at doc-closeout-2 (c09c27c)
---

Task 46's panel marks a setting the open project
overrides (`get_settings_overrides`) so the scope of every value is
visible, but there is no way to *move* a value between the user and
workspace files — the design prototype's scope tabs and its "Set for
this project…" action. That needs per-scope read and write commands,
and it changes the premise `persisted_json::Scope::UserOverridable`
was built on ("there is no UI for choosing a scope, so leave the value
where it already is"). Worth doing once projects have settings worth
moving — i.e. alongside Task 45's promotions — rather than now, when
three keys are overridable and none is by default.
