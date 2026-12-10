---
n: 65
title: 'Calc-field overrides vs the DBC: suppression and no-op edits'
status: open
sev: un
src: backlog
kind: '[model]'
area: GUI chrome and cross-cutting
created: '2026-08-27'
updated: '2026-10-08'
found: Imported from plans/backlog.md at doc-closeout-2 (c09c27c)
---

Two halves of one gap, backlogged together by owner
ruling 2026-08-26 (owner-review-queue 3.7, 3.50): *"it's a similar
thing: the DBC says something, but we've customized it in an unusual
way."* (a) A DBC-declared calculated field cannot be suppressed —
`merge_calc_override` is `o.counter.or(default)`, so unchecking a
section showing a DBC default writes nothing and the field returns on
reopen; expressing suppression is an ADR 0027 / `.cannet_rbs` change.
(b) The calc-field editor should write an override only when Apply's
value actually differs — *"when editing is complete, if the value
isn't changed from before, nothing should happen"* — while an
override that merely coincides with the DBC (e.g. a DBC reload landed
on the same value) is legitimate and remains.
