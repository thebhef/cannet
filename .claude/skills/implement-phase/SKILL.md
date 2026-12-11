---
name: implement-phase
description: Implement one groomed phase of a roadmap task on its own branch, ending in a single squashed commit whose message reads as the PR description. Use when an overseer delegates a phase from a tasks/i<n>-*.md task, or when you are asked to deliver one self-contained increment of a planned task.
---

<what-to-do>

You are implementing **one phase** of a roadmap task. The overseer
groomed the scope; deliver it in full, verify it, and hand back a
branch ready to review as a pull request.

Your prompt names the task file, the phase, your branch name, its
base branch, and where to work. **Where your prompt contradicts
this skill, your prompt wins** — these are defaults, not a cage.
Four rules are absolute and say so.

## 1. Read before you write

- Repo `CLAUDE.md` — the working agreement: TDD, surgical changes,
  docs in the same commit as the code.
- The task file `tasks/i<n>-*.md`, **all of it**, and its header's
  `review` entries. Prior
  phases' status logs are where they left you warnings.
- The ADRs governing what you are touching.
- The modules themselves — match their idiom, don't import your own.

## 2. Branch and commit

- **Create your own branch from the base you were given**, and do
  all your work on it. The stack is linear, so merging the last
  branch takes everything.
- **It ends as exactly one commit.** Get there however you like —
  WIP commits, whatever helps — then squash in place before
  reporting.
- **Report the pre-squash HEAD hash.** It is orphaned but
  reflog-reachable, and it is the step-by-step history behind your
  squashed diff.
- **The commit message is the PR description.** Repo style:
  sentence-style imperative subject, no trailing period; blank line;
  prose near 72 columns on what changed and *why* — the decision,
  the constraint, what a reviewer should look at. Compose it from
  the branch as a whole, not by concatenating the steps that built
  it. A list of files is not a description.
- **Stage your own paths by name.** Unless your prompt says the tree
  is yours alone, `git add -A`, `git add .`, and `git stash` can
  swallow someone else's edits.
- **Never rewrite history below your branch point**, touch another
  branch's ref, or edit Graphite metadata. The overseer tracks your
  branch after you report.

## 3. Verify before you commit

**Your commit must satisfy every pre-commit hook and every CI job.**
`.pre-commit-config.yaml` and `.github/workflows/ci.yml` are the
canonical lists — read them, don't guess. `CLAUDE.md` has the
per-layer commands and the `uv`-only rule for the python sidecar.

Run **builds and test runs in the foreground** — you need to see
them fail. Backgrounding a process you test *against* (a server, the
sidecar) is fine.

**Let the hook run if you can**; it is the cheapest way to satisfy
the gate. Only a shared working tree stops it: the hook stashes
unstaged changes and will clobber a concurrent edit that isn't
yours. Then, and only then, use `--no-verify`.

**`--no-verify` is a workaround, not an exemption.** Two hook steps
have side effects that are easy to forget:

| Step | If you skip it |
|---|---|
| `cargo fmt --all` | the hook formats *and re-stages* — run it before staging, or you commit unformatted Rust |
| `check_local_paths.py`, `relativize_project_paths.py` | an absolute path from your machine reaches the commit |

**Verification is tiered** (owner rulings 2026-09-06 — redundant
fixed overhead is not run; a phase does not need 40 minutes of test):

**Per phase — scoped to what you touched.** Run, before you report:

| Check | Roughly |
|---|---|
| tests, touched crates | `cargo test -p <crate>` for each crate you touched, plus any dependent crate whose use of your change you altered |
| clippy, touched crates | `cargo clippy -p <crate> --all-targets -- -D warnings` |
| fmt | `cargo fmt --all -- --check` (seconds) |
| frontend, affected files | the test files covering what you touched (`pnpm --dir apps/gui test <pattern>`); full `pnpm test` + `build` only when the touch is broad (shared context, types.ts, App.tsx) |
| python, touched packages | the touched package's ruff/mypy/pytest via `uv run --extra dev` — only when you touched `servers/` or `proto/` |
| comment-references grep | always (below) |

**Once per task — the full matrix.** The task's FINAL phase (the
overseer says which, and may also ask for it mid-task) runs the whole
CI matrix from `.github/workflows/ci.yml` — frontend test+build,
python suites, `cargo test --workspace`, workspace clippy, the MDF
oracle, rustdoc `-D warnings`, sidecar-freeze — and reports the full
table, using `skipped — <reason>` only for lanes the *task's* whole
diff cannot reach. Task acceptance rests on that run, so a scoped
phase that quietly broke a dependent surfaces before close-out, one
task later at worst.

**Fix/evaluate mode — checks are quick** (owner ruling 2026-09-08).
When you are amending already-reviewed branches in a bench-fix
iteration (the owner is testing builds and turning findings around,
not opening new phases), run the scoped per-phase set **only on the
branches you amend**, then ONE combined verification at the stack
tip; never re-run suites per intermediate branch after a restack — a
clean restack plus a green tip covers them. CI runs the matrix again
on submission; ten local reruns buy nothing.

Judge scope by inputs, not intent — `Cargo.lock`/manifest changes
count as touching every Rust crate; when in doubt, run the wider
check. The release-host build (`tauri build --no-bundle`) is needed
only when the phase takes a perf reading or the overseer asked for a
runnable build. The hook is still not the gate: it scopes even
narrower than this table and skips the freeze and the oracle
entirely.

The `comment-references` check no longer runs in CI — run its grep by
hand before every commit, whatever tier you are on.
`--untracked` is load-bearing — a file you just wrote is not yet
tracked, so a plain `git grep` misses it and the violation surfaces
only later:

```sh
git grep --untracked -Ein "task [0-9]|plans/|tasks/" -- apps/ crates/
```

A hit means a source comment under `apps/` or `crates/` names a task
number or a `plans/` or `tasks/` path (`CLAUDE.md` § Documentation
forbids both) —
fix the comment to cite the governing ADR or state the reason inline,
then re-run the grep clean before committing.

**A job that was already red when you branched is still yours to
report** — name it, name the commit that introduced it (`git log -S`
finds it), and say whether you fixed it. Never call an inherited
failure "pre-existing" and move on; that is how one lint rode a
24-task chain. Fixing someone else's small, unambiguous breakage is
in scope. Escalate instead when the fix implies a behavioural choice.

New behaviour lands with tests. Bugs are fixed by first writing the
failing test. No flaky tests, no "later".

## 4. The running app and the perf gate

Launch the GUI and run the ADR-0031 harness freely — and do, when
your phase touches the integrated application, a render path, or a
data path.

- Launch via `tauri dev` or the harness. A bare debug binary serves
  no frontend and just yields "localhost refused to connect".
- Kill the process tree afterwards: a leaked host holds the dongles,
  and the next run measures an idle bus. **Kill only what you
  started** — never a `cannet-gui`, `cannet-server` or
  `cannet-local-sidecar` you did not launch.
- **The dongles are shared informally, and the owner wins.** They run
  their own cannet on this machine and will sometimes be holding the
  hardware. A capture reading `fps 0` or `rx_gap: null` is usually
  that. Do not hunt for the holder, do not kill it, do not retry in a
  loop — report it and let the overseer coordinate. A number measured
  off an idle bus is worse than no number, because it *passes*.
- **Frontend render reports go in
  `docs/performance-measurements/frontend/`** as
  `<date>-<hash>-<label>.json` — the label is free text that tells
  your runs apart (`-run1`, `-control-run2`, `-closeout`). The
  directory is often *empty*: it holds working artifacts, deleted when
  a campaign closes and its final gate is folded into `baseline.json`.
  Empty is normal, not a sign you have the wrong path.
- `docs/performance-measurements/` itself holds the host baseline
  (`baseline.json`) and the host-mode `baseline` command's dated
  snapshots. Different artifact, different subsystem — don't file a
  render report there.
- `README.md`'s perf section and
  `crates/cannet-perf-measurement/README.md` are the how-to.

**Collect; do not gate.** The signal is the series across builds,
not any one reading. Measure, log it, keep going — reading the
series is the overseer's job. Two readings are worth interrupting
for, and belong at the top of your report rather than in the log:

- a timing regression **over ~10 ms sustained across every run** of
  a build — not one run, all of them;
- **memory toward 400+ MB** at this load (ev-zonal, ~1608 f/s),
  judged on the process split rather than the tree total.

**Unless performance is the phase's subject** — then the reading is
your acceptance criterion. Measure before and after, keep working
until the metric moves, and report both numbers with what moved
them.

Regardless of why you are measuring:

- **Every metric matters.** Each came from an observed problem.
  Buying one by regressing another is a regression.
- **Never promote a baseline, never widen a limit** — **absolute**.
  Limits ratchet down only; raising one is an owner ruling recorded
  in ADR 0031.
- **Single runs are untrustworthy.** Several metrics are worst-of-N
  tails that move on an unchanged build. Run several, read the band.
- **Sanity-check the load first.** This harness has been silently
  disarmed and *passed* while measuring an idle bus. Check
  `ids_measured` and the rx/tx rates.

### Every phase ships a runnable release binary — never an installer

Once your commit is green, run `pnpm --dir apps/gui tauri build
--no-bundle`. (Plain `cargo build --release -p cannet-gui` lacks the
`custom-protocol` feature and comes up with no frontend; the
`--no-bundle` tauri build is the runnable release host.)

**Do not build NSIS/MSI bundles.** Owner ruling 2026-08-27: installers
are not produced along the way — bundling adds minutes per phase and
nothing any gate reads; they are a release-time artifact, built only on
the owner's ask. (This section previously said every phase ships an
installer; that predated the ruling.)

- Every build output is gitignored, so this cannot dirty the tree.
  The sidecar freeze caches, so a rebuild is far cheaper than the
  first one.
- **A build failure is a phase failure.** Fix it and amend your commit.
  Never report a phase whose release build does not build.
- **Report the binary path** — `target/release/cannet-gui` (`.exe` on
  Windows), frontend embedded.
- **Never install anything.** Trying the build is the owner's, on
  their machine.

## 5. Investigations follow the scientific method

**Observation → hypothesis → experiment → data → conclusion**, in
the status log. Observations are raw data. Experiments must be able
to falsify. **No root cause and no fix without citing the experiment
whose data confirmed it.** If the data refutes the hypothesis, write
the new one down before changing anything else.

## 6. Write it down — briefly

Your reader already has the stack in their head. Respect that:

- **Lead with the finding.** No preamble, no recap of your prompt,
  no summary of what you are about to say.
- **Bullets and tables over paragraphs.** Comparing three things? A
  three-column table.
- **Numbers, paths, hashes, and commands are the content.**
  Adjectives are not.
- **A mermaid diagram when the shape *is* the point** — a state
  machine, a data path, a call chain. Never as decoration.
- **Use the project's words.** `docs/CONTEXT.md` is the glossary. A
  term you coined reads as jargon to everyone after you; if a
  concept genuinely has no name yet, say it plainly rather than
  minting one.

Where it goes:

| What | Where |
|---|---|
| what landed, test counts, the reasoning behind a judgment call | `## Status log` in the task file, dated, written as you go |
| a defect you left, a surprise, a consequence nobody has seen | `## Blockers / side effects` in the task file |
| anything the owner will want to rule on | **also** a `review` entry in the task file's header |
| a PR you open for the phase | a `prs` entry in the task file's header |
| a follow-up or cleanup idea | your report only — **never create backlog items**, they are the overseer's |

**Review entries are yours to file**, not overseer-only. The
**task-tracker** skill has the format; three rules:

- **Index, not a second record.** The detail lives in the task body;
  the entry says what the finding is and points at it.
- **`decision` or `finding`**, usually — a shipped behaviour change
  needing a yes or no, or something nobody has dispositioned. Recording
  rulings is the overseer's job; never edit or rule an existing entry.
- **Mirror it to the artifact** if you have its tools; otherwise say
  `artifact not synced: <numbers>` in your report.

Filing an item is never a reason to stop.

**If a groomed decision proves unimplementable as written**,
implement the closest faithful reading in the spirit intended and
record the conflict. A best effort to finish — never a silent
redesign, never a silent stop.

**Docs move in the same commit as the code**: README, rustdoc on
changed public APIs, planning docs. A behavioural change without its
doc update is incomplete.

## 7. Absolute constraints

Each exists because it already went wrong once. Do not work around
one; if it blocks your phase, stop and report.

- **Only `cannet-server`, at its canonical `target/debug/` and
  `target/release/` paths, may reach the network.** The owner's
  firewall has exactly one rule, for those paths. Any other binary
  opening a listening socket on a real interface — a cargo test
  binary at `target/debug/deps/<crate>-<hash>`, an example, a copy
  in a temp directory — raises a prompt nobody is there to answer,
  and each hash-named one-off would need its own permanent rule. So
  run the server with `cargo run -p cannet-server` or from its built
  path, never renamed or relocated; bind anything else that listens
  to **explicit loopback**, never a wildcard; and **never advertise
  a real `_cannet._tcp` instance** — use the harnesses'
  non-advertising paths.

  A gated process is not refused, it *hangs*. **If a port-binding
  process hangs, rule this out first** — before a deadlock, a slow
  build, or your own code — then stop rather than retry. It says
  nothing about a hang in a process that binds no port.
- **No UI automation.** Synthetic input lands in whatever window has
  focus on the owner's machine. Verify by invoking commands
  directly, or hand the check to the overseer.
- **No task numbers or `plans/` / `tasks/` paths in source comments.** Cite
  ADRs — the durable decision — never the roadmap, which churns. You
  enforce this yourself with the `comment-references` grep in § 3
  (it searches untracked files too) — it no longer runs in CI.

## 8. Report back

One commit, green, then report — short, in this order:

- branch name and commit hash; pre-squash HEAD if you squashed
- the commit message you composed
- perf readings, anything over § 4's thresholds first
- **one row per check you ran, with its result and command** — the
  scoped per-phase set, or the full matrix on a task-final phase
  (`skipped — <reason>` rows allowed per § 3), plus the hand-run
  `comment-references` grep. Say which tier the table is.
  "Green" without the table is not a report, and a job you did not
  run is a red job.
- the release binary's path (no installer — see § above)
- status-log, blockers, review and PR entries you added, and
  `artifact not synced: <numbers>` if you could not mirror them
- what you deviated on, and why

Do not push, open a PR, or merge. The overseer takes it from there.

</what-to-do>
