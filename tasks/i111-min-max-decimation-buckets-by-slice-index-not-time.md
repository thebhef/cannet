---
n: 111
title: Min/max decimation buckets by slice index, not time
status: done
sev: un
src: backlog
kind: '[cannet-gui]'
area: Packaging and naming
released: Unreleased
created: '2026-07-28'
updated: '2026-12-10'
found: Imported from plans/backlog.md at doc-closeout-2 (c09c27c)
---

`decimate_min_max` splits the fetched slice into
`n.div_ceil(max_buckets)` index runs
([`apps/gui/src-tauri/src/signal_sampler.rs`](../apps/gui/src-tauri/src/signal_sampler.rs)),
so every fetch re-buckets: `n` changes and slice element 0 moves as the
window slides, shifting every bucket boundary at once and re-picking
each bucket's argmin/argmax. The rendered envelope therefore redraws
differently each fetch even where the underlying data is unchanged.
Investigated 2026-07-28 as a suspect for leading-edge flicker and
*ruled out* for that symptom (the flicker scaled with pixels-per-sample
and survived below the decimation threshold), but the re-bucketing is
real and would show as interior shimmer. Fix is time-anchored buckets:
bucket `k` = `[from + k·Δ, from + (k+1)·Δ)` with `from` quantised to a
multiple of `Δ`, so a sample always lands in the same bucket.

## Status log

- 2026-12-10 — status audit: done — decimated plots bin on a shared time-anchored column grid (5fb7e03, 'Decimated plots share their columns'; `signal_sampler.rs`).
