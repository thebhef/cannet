---
n: 244
title: 'Task 76: Per-Signal Cache Validity + Retention'
status: done
sev: un
src: history
kind: Task 76 · completed
area: Task history
released: v0.9.0
created: '2026-08-14'
updated: '2026-08-16'
found: Reconstructed from the git history of doc-closeout-2 (c09c27c)
ref: plans/tasks/0076-per-signal-cache-validity.md @ 292f305^
prs:
- number: 320
  title: 'docs(task76): the decode-input audit for the per-signal fingerprint'
  state: merged
  merged: '2026-08-16'
  planning: true
- number: 321
  title: 'feat(gui): restore judges each signal''s pyramid alone'
  state: merged
  merged: '2026-08-16'
- number: 322
  title: 'docs(plans): record the label-box ruling and the 73/78 grooming'
  state: merged
  merged: '2026-08-16'
  planning: true
---

Opened 2026-08-16.

Opened by owner ruling 2026-08-14 (grooming dialogue for the 71–75
cycle): "mtime is not enough; if the encoding for a given signal
hasn't changed, we should not require a rebuild of that signal's
cache," and "be conservative about dropping signals from the disk
cache; it's expensive to build them in bulk … maybe keeping a
bounded MRU collection of unreferenced signal caches."

Today ([`signal_cache.rs`] `PyramidValidity`, ADR 0047) one global
stamp — capture id, whole-DBC-set fingerprint (path + bus scoping +
load order + file size + mtime), low-water mark — gates the entire

…

Removed from the roadmap on 2026-08-16 (`292f305`); the task file was deleted on 2026-08-16 (`292f305`) and lives in git history.

Last version: `plans/tasks/0076-per-signal-cache-validity.md` at `292f305^`
