---
n: 54
title: 'trace panel (`TracePanel.tsx` / `TraceView.tsx`): the scaled-scrollbar virtualizer''s interaction model needs a rework — …'
status: open
sev: un
src: backlog
kind: '[ui]'
area: Trace view
created: '2026-06-10'
updated: '2026-10-08'
found: Imported from plans/backlog.md at doc-closeout-2 (c09c27c)
---

trace panel (`TracePanel.tsx` / `TraceView.tsx`): the
scaled-scrollbar virtualizer's interaction model needs a rework — the
per-pixel resolution gets coarse on huge traces, the wheel-notch
handling is fiddly, and the auto-scroll re-pin race (separate entry
above) is a symptom. Decide between a real windowed virtualizer with a
synthetic-height spacer vs. the current scaled approach, and settle the
scroll/auto-scroll ownership story, before piling more on it. (Flagged
while planning Phase 4; doesn't block plotting.)
