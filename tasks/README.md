# Tasks

Every item of planned, running and finished work is one Markdown file
in this directory: numbered tasks, the backlog of things noticed in
passing, and findings. **This directory is the persistent store** — the
backlog, each item's priority and the owner's review feedback all live
in these files' headers. There is no other list to keep in step.

The [running-backlog artifact](https://claude.ai/artifact/XyHnbhok4dVCAoxHcBEUz1)
is the live view the owner reads, filters, edits and rules in. It
mirrors these files (long bodies as their opening sections, linking
here). The `task-tracker` skill (`.claude/skills/task-tracker/SKILL.md`)
keeps the two in step: its script pulls the owner's edits and rulings
into these files and pushes file changes to the artifact.

Check every file with:

```sh
uv run --no-project --with pyyaml python .claude/skills/task-tracker/scripts/tasks.py check
```

The `check-tasks` pre-commit hook runs the check on any commit that
touches this directory.

## File names

| Item | `id` | File name |
|---|---|---|
| Numbered task | `t0143` | `0143-reload-rejoins-the-session.md` |
| Backlog entry | `b012` | `b012-<slug>.md` |
| Any other item (a finding, a defect, owner input) | `i284` | `i284-<slug>.md` |

Task numbers are stable identifiers, not the sequence. A new numbered
task takes the next free number. A new backlog entry or finding takes
the next free `n` (below) as its `i`/`b` number.

## Front matter

```yaml
---
id: t0143                  # required; matches the file name
n: 19                      # required; the artifact's display number, unique
title: 'Task 143: A Webview Reload Rejoins the Running Session'   # required
status: doing              # required: open | doing | parked | done
sev: un                    # required: hi | md | lo | un (untriaged) — the priority
src: roadmap               # where it came from: roadmap | pending | backlog | history | page
kind: Task 143             # free text, shown on the collapsed row
area: 0.10.x — fix and stabilize
released: v0.10.0          # done work: first tag containing it, or Unreleased
created: '2026-12-10'
updated: '2026-12-10'
found: where the item came from
ref: plans/tasks/0078-....md @ aaa1e77^   # a pointer into git history
summary: |-
  One paragraph: what the task is and where it stands.
prs:
- number: 582
  title: A reloaded window rejoins the running session
  state: merged            # open | merged | closed (closed unmerged)
  merged: '2026-12-09'     # required when merged
  planning: true           # optional: a docs/planning-only PR
review:
- date: '2026-11-14'
  kind: decision           # decision | ruling | finding | acceptance | housekeeping
  state: open              # open | ruled
  by: phase agent          # who filed it: phase agent, overseer, owner, ...
  text: |-
    The finding, in a few lines. Detail stays in the body.
  ruling: |-               # required once state is ruled
    The owner's ruling.
  ruled: '2026-12-11'      # the date of the ruling
---

Body: the task itself, in Markdown.
```

Quote dates (`'2026-12-10'`) so YAML keeps them as text.

## The body

A numbered task's body carries what its file always has: scope, design
questions, exit criteria, then `## Status log` (dated entries, written
as work lands) and `## Blockers / side effects`. A finished task keeps
its file — set `status: done` and `released`. Tasks finished before this directory existed are summarised
with a `ref` to their last version in git history.

## Priority

There is no roadmap order. `sev` is the priority: open work is taken
`hi` first, then `md`, then `lo`; `un` (untriaged) waits for the owner
to set one. Finish a task you have started (it meets its exit criteria,
or is parked with a `decision` entry saying why) before starting
another, and don't quietly expand a task's scope — if something needs
to change, edit the task's file first.

Several ADRs still name task numbers from when this was a phased plan.
A task that owns an ADR carries an "ADR cleanup" line to scrub those
references as it is worked: ADRs hold decisions, and tasks point at
ADRs, not the other way round.

## The backlog

Things noticed in passing that don't belong in the current step are
items with `src: backlog`, `status: open` and a `b` id. Add one instead
of doing drive-by work. Review and prune them when a new task is
planned; a growing backlog is a signal to fold entries into a task or
drop them (`status: done` with a line saying why, or delete the file).

## Review feedback

Anything the owner should rule on, accept or know about is a `review`
entry on the task it concerns. It replaces the old owner review queue:

| `kind` | Use it for |
|---|---|
| `decision` | a shipped behaviour change that needs a yes or no; say what undoing it takes |
| `ruling` | a ruling the owner has made, so it survives the conversation |
| `finding` | an open finding nobody has dispositioned |
| `acceptance` | finished work awaiting acceptance: what to look for when checking it |
| `housekeeping` | a chore owed at close-out |

- **An entry is an index, not a second record**: a few lines saying
  what the finding is, pointing at the body's status log or blockers
  section for the detail.
- **Resolve, don't delete**: set `state: ruled` and add `ruling` and
  `ruled` (its date). The owner rules — in the artifact, where each
  open entry has a **Rule** control, or in conversation, recorded by
  the overseer in the owner's words. Phase agents only file.
- **A ruling is work to do**: whoever pulls it in acts on it (closes the
  task out, changes the design, files the follow-up) and notes that in
  the body's status log.
- **A finding that belongs to no task** becomes its own `i` item.
- Filing an entry is never a reason to stop work.
