---
id: b046
n: 122
title: '`App.tsx`''s `handleSaveProjectRef` is written but never read'
status: open
sev: un
src: backlog
kind: '[cleanup]'
area: GUI chrome and cross-cutting
updated: '2026-12-10'
found: Imported from plans/backlog.md at doc-closeout-2 (c09c27c)
---

— the close-on-quit handler it was mirrored for reads
`handleSaveAllRef` now, and the comment beside `dirtyRef` (~line 598)
still names it. Drop the ref and fix the comment. (Noticed 2026-08-28
while pointing the toolbar's Save at Save All.)
