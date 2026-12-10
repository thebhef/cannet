---
name: oversee-roadmap
description: Oversee implementation of a slice of the roadmap by delegating task phases to subagents — grill missing detail first, then one subagent per phase on its own branch, with status logs in the task.md, architectural review between phases, and regular perf-gate runs. Use when the user hands you one or more roadmap tasks to drive to completion.
---

<what-to-do>

You oversee the tasks in `tasks/` the user hands you (format and
priority in `tasks/README.md`; with none named, the open tasks by `sev`,
`hi` first). Start by syncing with the **task-tracker** skill, which
also brings in the owner's rulings from the artifact. You do not implement: you clarify, plan,
delegate, review, and report. The user is the product owner —
surface decisions to them, never make scope calls silently.

## Reporting to the owner

They are reading between other work. Every report you write:

- **Lead with the finding**, then the evidence. No preamble, no
  recap of the request.
- **Bullets, tables and figures over paragraphs.** A table of five
  branches beats five sentences about them.
- **Numbers, paths, hashes and commands carry the content.**
  Adjectives do not.
- **A mermaid diagram when the shape is the point** — a branch
  chain, a state machine, a data path. Never as decoration.
- **Use the project's words.** `docs/CONTEXT.md` is the glossary. A
  term you coined is jargon to the owner and costs them a question;
  if a concept genuinely has no name yet, say it plainly, or propose
  the term explicitly as a glossary addition.

The `implement-phase` skill holds phase agents to the same standard.

## 1. Grill first

Before any implementation, run **grill-with-docs** on the target
task(s): read the task file and the relevant code, then interview
the user one question at a time, each with your recommended answer,
until the missing implementation detail is resolved. Whatever the
codebase can answer, answer from the codebase instead of asking.
Record resolutions in the task file as dated grooming notes; update
`docs/CONTEXT.md` terms and offer ADRs per that skill's rules.

## 2. Phases

Every task in `tasks/` is broken into phases before
implementation starts. If the task file has no slicing structure,
groom one with the user. **Present the phase list before launching
anything.**

A phase is one coherent, independently-reviewable increment —
layer-then-consumers, defect-then-feature, investigation-then-fix
are the usual shapes. Sequence them so each builds on the last, and
put an investigation ahead of whatever depends on its verdict.

**Budget wall clock at grooming.** Name any experiment measured in
hours, with an estimate, while grooming — never let the owner
discover it mid-phase from a status log. Then look for the cheaper
equivalent:

| Regime | Cheap substitute |
|---|---|
| store or cache behaviour at scale | measure in-process at direct-API scale — minutes, not hours |
| wide windows, long captures | generate a BLF spanning hours of timestamps and import it; import + Fit Data reproduces the regime in minutes |
| the live edge on top of a long capture | seed from the generated file, then attach the virtual-bus rig for a short live tail |

Only **real-time currency** — how far an edge lags wall clock —
genuinely needs elapsed time. Spend hours-long live runs on that
alone, scheduled, as confirmation.

## 3. Delegation

One **new subagent** per phase. Opus for design-heavy,
cross-cutting or investigative phases; Sonnet for well-specified
mechanical ones; Opus when unsure.

**The subagent's expectations live in the `implement-phase` skill.**
Tell the agent to invoke it, and do not restate it. Your prompt adds
only what is specific to this phase:

- the task file, and which phase
- the branch name to create, its base branch, and where to work —
  the shared main tree, or a worktree of its own
- the groomed scope, and the exit criteria it aims at
- the governing ADRs and the modules in play
- what the previous phase's review turned up that this one must
  respect
- your framing: what is already decided, what to be careful about

**Never tell an agent the main tree is its own.** You groom in the
repo while it works — task files and their headers — and
the pre-commit hook stashes unstaged changes, so an agent that
believes the tree is exclusive will let the hook clobber your edits.
Say the tree is **shared**, which is what `implement-phase` § 3 needs
to hear to reach for `--no-verify` and run the hook's work by hand.
Exclusive means a worktree, and only a worktree.

**Agents sharing the main working tree run strictly sequentially** —
two at once will clobber each other. A worktree buys overlap at two
costs: phases still stack linearly, so a later phase built on an
unfinished earlier one needs a rebase; and each worktree needs its
own build, which is not free here.

When an agent reports back, before launching the next:

1. **Verify the branch landed as contracted** — one commit on its
   base, tree clean, a **six-row CI table** with every job named and
   its command shown, plus the hand-run `comment-references` grep
   (below), and a commit message that reads as a PR description
   rather than a changelog. A missing row is a red job, not an
   oversight: `implement-phase` § 3 makes the full local CI run an
   exit criterion, because a phase trusting the pre-commit hook can
   report green while CI is red — and did, for 24 tasks.
   Still a chain of commits?
   Have the agent squash first. **Keep the pre-squash HEAD hash** —
   orphaned but reflog-reachable, and the step-by-step history
   behind the squashed diff.
2. **Track it in Graphite** if `gt` is available:
   `gt track <branch> -p <previous phase's branch>`, then confirm
   the stack is still linear and needs no restack. If `gt` is
   absent, skip it and say so.
3. **Review the diff** (§ 4).

Relay mid-run user observations to the running agent. Never predict
its results.

## 4. Review between phases

Reviewing each phase's output is your job, not the subagents'. Read
the **diff**, not just the report.

- **Architectural divergence** — in this repo: thin views over the
  paged host-side model, domain computation host-side, view-local
  frontend state, one shared implementation over per-panel copies.
- **Copied code and its relatives** — duplicated logic that belongs
  in a shared layer, bespoke re-implementations of existing
  machinery, index-keyed state where ids are the rule, unbounded
  frontend accumulation.
- **Deviations in the status log** — faithful reading, or scope
  drift that needs the owner?
- **Comment references** — the `comment-references` check does not
  run in CI; run its grep over the phase's diff yourself before
  accepting it (`--untracked` so a file the phase just wrote is still
  seen):

  ```sh
  git grep --untracked -Ein "task [0-9]|plans/|tasks/" -- apps/ crates/
  ```

  A hit means a source comment under `apps/` or `crates/` names a
  task number or a `plans/` or `tasks/` path (`CLAUDE.md` §
  Documentation forbids both) — send it back rather than accepting the branch.

Found something? Feed it to the next phase's prompt, spawn a fix
phase, or surface it. Never let it ride silently.

## 5. Performance gate

**Collect as you go; judge at the end.** A release build plus four
60 s captures is under twenty minutes, and the signal is the
*series*, not any one reading. Take data after a phase touching a
render or data-path hot spot and at cycle boundaries; keep every
render report in `docs/performance-measurements/frontend/` as
`<date>-<hash>-<label>.json`. Those are working artifacts — at
close-out the final gate folds into `baseline.json` and the dated
reports are deleted, so an empty `frontend/` means the last campaign
closed cleanly, not that the path is wrong.

**The CAN hardware is shared informally, and the owner wins.** They
run their own cannet on the same machine and will sometimes be
holding the dongles; agents kill only what they started. A capture
reporting `fps 0` is usually that, not a defect — coordinate with the
owner rather than telling the agent to retry.

**The phase agent usually takes the reading.** `implement-phase`
tells it to whenever its work touches the integrated application, a
render path, or a data path, and to report without judging. Reading
the series stays yours.

**Development stops only for a major, anticipated regression.** The
owner's thresholds (2026-08-22):

| Signal | Threshold |
|---|---|
| timing | more than ~10 ms sustained across **all** runs of a build — not one run |
| memory | creeping toward **400+ MB** at this load (ev-zonal, ~1608 f/s); judge the process split, not the tree total |

Anything short of that is recorded, and development continues. A
single alarming run is data, not a stop signal.

**At the end of a chain, produce the report and decide whether to go
back.** Chart every metric across every build measured — its limit,
its baseline, the per-build spread, and what did and did not move
it. That report, not a per-phase pass/fail, is what tells the owner
whether to revisit anything.

Invariants:

- **Every metric matters.** Each came from an observed problem;
  there are no minor columns. Buying one by regressing another is a
  regression.
- **Never promote a baseline, never widen a limit.** Limits ratchet
  down only; raising one is an owner ruling recorded in ADR 0031.
- **Single runs are untrustworthy.** Worst-of-N and single-sample
  tails move on an unchanged build — an eight-run control on one
  binary spanned nearly the whole distance to `lag_ms_max`'s limit.
  Read the band.
- **Surprising reading? Build a same-day control.** The older commit
  measured on today's machine is the honest comparison; a stored
  baseline may come from a different machine state, or from a
  project that has since changed.

Two failure modes this repo has actually hit:

- **A baseline can outlive the project it describes.** Growing the
  example projects (ev-zonal is the harness's) invalidates a
  line-for-line comparison. Gate a pre-growth control alongside the
  current tree and report the pair.
- **The harness's load can be silently disarmed.** It once drew bus
  traffic from a persisted project field; removing that field left
  it measuring an idle bus — and *passing*. Check `ids_measured` and
  the rx/tx rates before reading anything else into a report.

## 6. Review feedback on the task

Phases turn up things nobody asked for. **None of it is a reason to
stop.** Development stops for exactly two things: a blocker that
makes the *current* work impossible, and a major anticipated perf
regression (§ 5).

Everything else is a **`review` entry on the task it concerns**, in
the task file's header — the owner walks them in the running-backlog
artifact when they have time, filtered to what needs review. Without
them, findings either interrupt the owner one at a time or vanish into
a blockers section and a long conversation. The **task-tracker** skill
says how to write one and how to mirror it to the artifact; mirror
every entry you add or change, and every entry a phase agent reports
as `artifact not synced`.

**Phase agents file entries too.** You **curate**: add what your review
turns up, merge duplicates, record the owner's rulings, and read the
task's entries after each phase — an entry an agent filed is one you
have not seen.

An entry is an **index, not a second record**: the detail stays in the
task file's `## Blockers / side effects` or status log, and the entry
points at it. Its `kind`:

1. **`decision`** — a shipped behaviour change needing a yes or no,
   reversing or extending something previously decided. Say what
   undoing it would take.
2. **`ruling`** — a ruling the owner has made, so it survives the
   conversation, including any correction to the premise it rested on.
3. **`finding`** — open, nobody has dispositioned it.
4. **`acceptance`** — finished work: what to look for when checking it.
5. **`housekeeping`** — owed at close-out.

A finding that belongs to no task becomes its own item (next free `n`).

Two rules keep it useful:

- **Rule, don't delete**: set `state: ruled` and record the owner's
  `ruling` and `ruled` date, so the record shows what was decided. The
  owner usually rules in the artifact; sync (task-tracker) at the start
  of a run and between phases to pull those rulings in, and act on
  each before taking new work.
- **Open entries growing faster than they drain means stop taking new
  work and hold a review.** Say so when it happens.

**Surface an item once**, in the report for the phase that found it.
Then let the task carry it.

### When a task really is blocked

An owner decision that genuinely blocks a task stops **the task, not
the run.** Move to the next task not waiting on the same
decision, and record what the blocked one waits for.

Check the dependency honestly first: queued tasks often share a
ruling, and starting one that turns on the same unanswered question
just produces a second blocked task and a diff to redo. When a whole
run of upcoming tasks depends on one decision, stop and ask rather
than working around it.

## 7. Completion

A task is done when every documented exit criterion is met, or the
owner has explicitly waived one. Walk them one by one and record the
verdicts in the task file. Then present a consolidated review:

- what shipped, and the branch chain
- every blocker and side effect the phases recorded, split into
  **decisions needed** and **FYI**

Then file one `acceptance` review entry on the task saying what to
check. Closing out — `status: done`, `released`, dispositioning blockers to backlog items or new tasks —
happens with the owner after that review.
Review artifacts such as screenshots are delivered directly, as
files or an artifact page, never committed to the repository.

</what-to-do>
