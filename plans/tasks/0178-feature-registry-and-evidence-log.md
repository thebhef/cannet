# Task 178 — Feature Registry and Evidence Log

> Opened by owner instruction 2026-12-06, from the feature-maturity
> concept raised the same day. The storage, granularity, location and
> file shape are owner rulings of that date. **Needs grilling** on the
> open questions below before phase 2; phase 1 does not depend on them.

## Problem

cannet ships features faster than a human exercises or reviews them,
and nothing records which is which. A user cannot tell where to be
cautious, and neither the owner nor an LLM can answer "has a person
ever tried this?" without reconstructing it from memory.

The goal is a health indication per feature: ship fast, and show
plainly what has and has not been tested by a human.

## Design (owner rulings, 2026-12-06)

- **The database is plain JSONL in the repository.** No server. The
  app, LLMs and humans all read and write the same files.
- **Top-level features are the UI elements and the actions a user can
  take.** Concretely: every command id in `apps/gui/src/commands.ts`
  (about 50) and every panel kind in its `FOCUSED_PANEL_KINDS` (19).
  No grouping to start; group later only if the indicators get noisy.
- **It lives in a top-level `features/` directory**, outside `plans/`,
  because the app reads it at build time and source may not reference
  plan documents.
- **Two files, because they change differently:**
  - `features/registry.jsonl` — one line per feature: `id`, `kind`
    (`command` or `view`), `title`, `source` (the file that defines
    it). Generated from source; never hand-edited.
  - `features/evidence.jsonl` — append-only, one line per event:
    `feature`, `date`, `version` (the build it was observed on, or
    null), `actor`, `kind`, optional `note`. Humans and LLMs only add
    lines.
- **Status is computed from the two files and never stored**, so an
  indicator cannot disagree with its evidence.
- **Seeding**: the registry from source, and the rest from an
  interview with the owner, whose recollection is expected to seed a
  good portion of it.
- **Staleness is handled by upkeep, not by expiry.** A change that
  alters a feature's behaviour appends an evidence line saying so, in
  the same commit, and that line is what returns the feature to
  untested. Nothing is inferred from which files a commit touched.
- **Dates are noted at capture.** Every evidence line carries the date
  it was written. Nothing is derived from git history into either
  file.

## Phases

1. **Registry.** A generator that imports the command registry (pure
   data, ADR 0018) and writes `features/registry.jsonl`, plus a test
   that fails when a command id or panel kind has no registry line or
   a registry line names one that no longer exists. That test is what
   keeps the registry from rotting.
2. **Evidence log and the seed interview.** Fix the evidence line's
   vocabulary (`actor`, `kind`), add a test that every line parses and
   names a registered feature, then interview the owner feature by
   feature and append what they recall. Recollections are recorded as
   recalled on the interview date, not attributed to a version.
   `CLAUDE.md` gains the upkeep rule: a behavioural change to a
   feature lands with its evidence line.

## Open questions

1. **Actor vocabulary.** The concept separates AI runs, developer runs
   and anonymous end-user runs. Which values the `actor` field takes,
   and whether owner and other developers are distinguished.
2. **Features with no command id.** Direct-manipulation gestures (drag
   to zoom a plot, column resize, drop targets) are not discoverable
   from source. Whether they are hand-listed in a second registry
   file, folded into their view's entry, or left out for now.
3. **Human code review as evidence.** The concept tracks review in the
   same store. Whether a review attaches to a feature, a commit, or
   both.

## Out of scope — the wider concept, no tasks opened

Recorded so it is not lost; each needs its own task when the owner
places it.

- In-app indicators for features no human has tested, and in-app
  documentation keyed by the same feature ids.
- A central logging server for diagnostics and statistics, including
  per-feature usage. Feature usage is for internal runs; what
  anonymous end users report is unsettled.
- Feedback dialogs on specific features.
- Release lifecycle: update server, application signing on Windows and
  macOS, Homebrew and winget distribution, human-directed semver that
  an LLM may propose, and a web-to-dev-to-release feedback pipeline.
- A website with a landing page and maintenance information.

## Exit criteria

- `features/registry.jsonl` lists every command id and panel kind, and
  the coverage test fails on a missing or orphaned entry.
- `features/evidence.jsonl` exists, every line parses and names a
  registered feature, enforced by a test.
- The owner interview has been held and its answers appended.
- `CLAUDE.md` states the upkeep rule.
- README names the `features/` directory and what its two files are.
