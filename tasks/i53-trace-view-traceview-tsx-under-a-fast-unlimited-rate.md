---
n: 53
title: 'trace view (`TraceView.tsx`): under a fast (unlimited-rate) stream, scrolling up doesn''t reliably leave auto-scroll and …'
status: open
sev: un
src: backlog
kind: '[ui]'
area: Trace view
created: '2026-06-10'
updated: '2026-10-08'
found: Imported from plans/backlog.md at doc-closeout-2 (c09c27c)
---

trace view (`TraceView.tsx`): under a fast (unlimited-rate)
stream, scrolling up doesn't reliably leave auto-scroll and a parked
panel can be yanked back to the live tail — the auto-scroll re-pin
effect races the async `onAutoScrollDisabled`. (Surfaced during
Windows stress testing; macOS at moderate rates is fine.) The
originally-proposed fix — a synchronous "user took control" ref — is
*not* what the file carries: `TraceView.tsx` instead holds the stored
anchor inert while `autoScroll` is still true (`const anchor =
autoScroll ? null : anchoredRow`) plus a `programmaticScrollRef`, so
the first step when picking this up is re-running the fast-stream
stress case to see whether the symptom survives that mitigation.
