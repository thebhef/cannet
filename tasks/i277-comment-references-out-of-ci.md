---
n: 277
title: 'Task 118: The `comment-references` Check Leaves CI'
status: done
sev: un
src: history
kind: Task 118 · completed
area: Task history
released: v0.10.0
created: '2026-08-25'
updated: '2026-08-30'
found: Reconstructed from the git history of doc-closeout-2 (c09c27c)
ref: plans/tasks/0118-comment-references-out-of-ci.md @ c30ebd8^
prs:
- number: 437
  title: Move the comment-references check out of CI, into the skills
  state: merged
  merged: '2026-08-30'
---

Opened 2026-08-27.

> **Opened 2026-08-25** from queue item **1.35**, out of the 2026-08-24
> owner walk of [`owner-review-queue.md`](README.md) § 1.
> Not product work — process.

**Ruled:** *"this is probably a necessary check but we can put it in our
subagent skill."* Then, on where exactly, and on CI:

> *"Put it in the subagent and overseer. this is a dumb check to put in
> CI IMO."*

**The check stays; its home changes.** It enforces `CLAUDE.md`
§ Documentation — source comments may cite an ADR but must not name a task
number or a `plans/` path.

Removed from the roadmap on 2026-08-30 (`05d7d5f`); the task file was deleted on 2026-08-30 (`c30ebd8`) and lives in git history.

Last version: `plans/tasks/0118-comment-references-out-of-ci.md` at `c30ebd8^`
