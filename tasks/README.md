# Tasks

Every item of planned, running and finished work is one Markdown file
in this directory: numbered tasks, the backlog of things noticed in
passing, and findings. **This directory is the persistent store** — the
roadmap, the backlog and the owner's review feedback all live in these
files' headers. There is no other list to keep in step.

The [running-backlog artifact](https://claude.ai/artifact/XyHnbhok4dVCAoxHcBEUz1)
is the live view the owner reads, filters and comments on. It mirrors
these files (long bodies as their opening sections, linking here); when the two disagree, the file wins unless the owner's
change in the artifact is newer — see the `task-tracker` skill
(`.claude/skills/task-tracker/SKILL.md`) for how to keep them in step.

Check every file with:

```sh
uv run --no-project --with pyyaml python scripts/tasks.py check
```

and print the roadmap (open work in order) with `... tasks.py order`.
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
sev: un                    # required: hi | md | lo | un (untriaged)
src: roadmap               # roadmap | pending | backlog | history | page
kind: '0.10.x #12 · task 143'   # free text, shown on the collapsed row
area: 0.10.x — fix and stabilize
milestone: 0.10.x          # 0.10.x | later — with order, the roadmap slot
order: 12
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
    The owner's ruling, with its date.
---

Body: the task itself, in Markdown.
```

Quote dates (`'2026-12-10'`) so YAML keeps them as text.

## The body

A numbered task's body carries what its file always has: scope, design
questions, exit criteria, then `## Status log` (dated entries, written
as work lands) and `## Blockers / side effects`. A finished task keeps
its file — set `status: done` and `released`, drop `milestone` and
`order`. Tasks finished before this directory existed are summarised
with a `ref` to their last version in git history.

## The roadmap

The roadmap is the set of files with a `milestone` and `order`, read in
that order: `0.10.x` first, then `later`. Reorder by editing `order`;
never renumber a task. A task keeps its slot while it is `doing` and
leaves the roadmap when it is `done`. Don't start a later task before
the current one meets its exit criteria, and don't quietly expand a
task's scope — if something needs to move, edit the task's file (and
its order) first.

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
- **Resolve, don't delete**: set `state: ruled` and add `ruling` with
  its date. The owner (or the overseer recording the owner's words)
  rules; phase agents only file.
- **A finding that belongs to no task** becomes its own `i` item.
- Filing an entry is never a reason to stop work.
