---
n: 49
title: '`apps/gui/src/plotSolo.ts` is committed with CRLF line endings'
status: open
sev: un
src: backlog
kind: '[cleanup]'
area: CI / checks
created: '2026-08-16'
updated: '2026-10-08'
found: Imported from plans/backlog.md at doc-closeout-2 (c09c27c)
---

— the only tracked file whose blob is CRLF (`git ls-files
--eol` → `i/crlf`); everything else is LF. Benign today (git skips
renormalizing blobs that already contain CRLF), but it's an
inconsistency and a trap for tooling that assumes LF. Renormalize to
LF in a commit of its own; consider a `.gitattributes` (`* text=auto`)
in the same pass. Noticed 2026-08-16 while root-causing the release
`-dirty` version stamp (which turned out to be unrelated).
