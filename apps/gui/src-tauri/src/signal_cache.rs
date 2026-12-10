//! Per-signal cache of decoded sample points, extended incrementally
//! as the trace store grows so `sample_signals` doesn't re-decode the
//! same matching frames on every call.
//!
//! Each decoded signal gets its own `SignalCache`: a **resolution
//! pyramid** of its decoded samples plus the next trace-store frame
//! index to scan from. The pyramid is a property of the signal, not of
//! any one consumer — a plot fitting all data is the consumer today,
//! but the multi-resolution view is the signal's. Level 0 is the raw
//! decoded series in capture order; each higher level holds, per bucket
//! of `PYRAMID_BRANCH` points of the level below, that bucket's min-
//! and max-value points — so the pyramid is geometrically smaller going
//! up and per-bucket extrema mean spikes survive (ADR 0002 DS-5). A
//! call to [`SignalCacheStore::slice`] catches the cache up to the
//! store's tip (decoding any new matching frames against the loaded
//! DBCs), then serves a `[from_seconds, to_seconds)` range at a point
//! budget by reading the coarsest pyramid level that still has more than
//! `max_points` points in the range. So a whole-span serve over a
//! 10^8-frame capture reads `O(max_points)` points instead of
//! materializing and decimating the whole raw series on every request.
//!
//! Coupled with the existing per-id index behind
//! [`TraceStore::latest_in_window`],
//! catch-up is `O(Σ new matches)`: at high rate the per-tick work
//! is bounded by how much capture arrived since the last call, not by
//! the total capture length — which is the whole point. The pyramid is
//! built incrementally on the same catch-up (each new sample is folded
//! into each higher level at most once), so first-plot build is
//! `O(that id's occurrences)` and steady-state serve is `O(max_points)`.
//! Every pyramid level is an mmap'd [`SampleSeq`] under the disk-spill
//! scratch (ADR 0002 DS-5/DS-7), so the resident set is only the segment
//! handles plus whatever windows the serve path has recently touched — the
//! kernel pages cold history out under pressure. A pyramid **outlives the
//! session that built it**: [`SignalCacheStore::persist`] records what is
//! on disk and the [`PyramidValidity`] it may be reused against, and
//! [`SignalCacheStore::restore`] adopts it on the next launch over the same
//! capture instead of re-decoding the whole history (ADR 0047).
//! [`SignalCacheStore::clear`] (on `clear_trace_store`, and every other
//! start of a new capture) still drops the caches and wipes their files;
//! the next serve then rebuilds the pyramid on disk by re-decoding the raw
//! frames, which remain the source of truth.
//!
//! **Decode provenance decides the fill, and only the fill.** A
//! *DBC-backed* series is decoded from the frames of its `(message, bus)`,
//! incrementally, for as long as frames keep arriving. A *file-backed*
//! series (CONTEXT: "File-backed signal") was imported from a capture file
//! as an already-decoded value series: no message carries it, no DBC
//! produces it, and [`SignalCacheStore::fill_file_backed`] fills it once,
//! completely, at import. Everything downstream is the same store, the
//! same pyramid, the same paged serve and the same persistence — the
//! differences all follow from the fill: a file-backed series is never
//! caught up, is complete the moment it exists, survives a DBC-set change
//! ([`SignalCacheStore::invalidate_dbcs`]) and the raw store's ring
//! eviction ([`SignalCacheStore::evict_below`]), and comes back from disk
//! on any relaunch over the same capture whatever the DBC set has become
//! ([`SignalCacheStore::restore`]).
//!
//! **A bus's error series** is a third provenance, and the one detector
//! output this store serves (ADR 0035). It is **filled by the sidecar's
//! bus-error episode reports** (ADR 0060), not by the frames: only the
//! first few error frames of each episode are trace rows, so the rows
//! cannot say how many there were. Each report contributes the bus's
//! running error total at its first and latest error
//! ([`SignalCacheStore::record_bus_errors`], fed by
//! `crate::bus_error_episodes::BusErrorReports`), so the series is
//! non-decreasing, and the min/max fold keeps every bucket's first and
//! last sample: every point a serve returns, at whatever level, is a real
//! sample carrying the exact total at its time. Two consecutive served
//! points are therefore an exact count and span, and a busy window is
//! thinned by pyramid level rather than merged by a rule
//! ([`SignalCacheStore::bus_error_windows`]). No frame fills it, so like
//! a file-backed series it is never caught up and is complete as it
//! stands, and it comes back from disk on any relaunch over the same
//! capture; past that it is the same pyramid, the same paged serve, the
//! same persistence, front-trim and sweep. Beside it the series keeps
//! what the running total cannot say — each reported episode's kinds,
//! directions and counters
//! (`SignalCacheStore::record_bus_error_episode`) — in its manifest
//! row, so a restored capture's episodes read as they did live. No DBC bears on it, so a
//! DBC-set change leaves it alone, and no signal listing offers it.
//!
//! A batch of queries ([`SignalCacheStore::slice_many`],
//! [`SignalCacheStore::min_max_many`] — what a plot fetch sends) is
//! caught up **one decode pass per message**: the queries sharing a
//! `(message_id, extended)` fetch that message's frames once between
//! them and decode each frame once, then take their own signal's value
//! out of the result. Bus scoping, decode provenance and the decode
//! cursor stay per series through it
//! (`SignalCacheStore::catch_up_keys`). The batch's groups advance
//! **together**, a chunk each per round, so what the serve's budget buys
//! does not divide by how many messages the batch covers.
//!
//! A serve is also **bounded in time** (ADR 0049): it catches up for at most
//! `CATCH_UP_SERVE_BUDGET` and then answers with what has decoded,
//! saying so through [`ServedWindows::complete`]. So the first use of a
//! signal over a long capture returns a growing prefix every time it is
//! asked instead of one finished series minutes later, and the caller
//! that wants the whole series asks again until the model says it is
//! caught up.
//!
//! Concurrency and residency: one global mutex around the (small)
//! `HashMap`, but **never held across a rebuild** (ADR 0048). The
//! catch-up scans the unread frame range in `CATCH_UP_CHUNK_FRAMES`
//! chunks, and each chunk is planned under the lock, fetched and decoded
//! off it, then appended under it again — so the longest uninterrupted
//! hold is one chunk's appends, not the minutes a cold rebuild takes.
//! Another area's serve, the flusher's eviction, the manifest write and
//! the exit path slot in between chunks, and two cold areas decode in
//! parallel. It holds the trace-store lock only for a chunk's clone (the
//! pump isn't starved by a long catch-up) and the frames it has
//! materialized at any moment are bounded by the chunk, not by the
//! capture length. That matters most on the first use of a signal over a
//! *restored* capture (ADR 0002 DS-7), where the unread range is the
//! whole history.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use cannet_dbc::Database;
use cannet_spill::{lower_bound, SampleSeq, SAMPLE_ENTRY_BYTES};
use serde::{Deserialize, Serialize};

use crate::bus_error_episodes::{self, Episode, EpisodeList, ReportedEpisode};
use crate::math_kernels::{self, MathCarry};
use crate::math_signals::{MathFunction, MathModel, MathOperandRef, ResolvedMath};
use crate::signal_fingerprint::{self, DecodeModel};
use crate::signal_sampler::{self, SamplePoint};
use crate::trace_store::{read_json, write_json, RawTraceFrame, TraceStore};

/// Min/max bucket branching factor: each pyramid level merges this many
/// consecutive points of the level below into one bucket, emitting that
/// bucket's min- and max-value points (so spikes survive). 8 keeps 2
/// points per 8, a ~4× point reduction per level, so a handful of levels
/// span 10^7+ samples and a wide-window serve reads a small coarse level.
const PYRAMID_BRANCH: usize = 8;

/// How many store frames one catch-up scan chunk covers. The catch-up asks
/// the trace store for the matching frames of one chunk at a time, so the
/// frames it materializes at once are bounded by this — not by the capture
/// length. It bounds two things that both matter on a first-use rebuild
/// over restored history: the allocation spike (a materialized frame costs
/// ~116 B resident, so a chunk is a couple of MB no matter how long the
/// capture is) and the trace-store lock hold (the fetch takes the lock, the
/// decode below runs off it — at the measured ~0.3 µs per materialized
/// frame a chunk holds the lock for single-digit milliseconds, so a rebuild
/// never starves the RX append path). Chunking costs one extra `by-id`
/// range lookup per chunk, which is `O(log occurrences)` — negligible
/// beside the per-frame decode.
const CATCH_UP_CHUNK_FRAMES: usize = 16_384;

/// How long one serve may spend catching its caches up before it answers
/// with what has decoded so far, [`ServedWindows::complete`] `== false`
/// (ADR 0049).
///
/// Chunking the catch-up (ADR 0048) bounded the *lock hold*; it did not
/// bound the *call*, which still ran chunk after chunk until the cursor
/// reached the tip — minutes on a first use over a long capture, with the
/// caller holding a blank plot the whole time. A serve now stops at this
/// deadline and reports that it stopped, so the caller can draw the
/// prefix and come back for the rest.
///
/// A **time** budget rather than a chunk count, because a chunk's cost
/// varies by more than an order of magnitude with how much of the capture
/// is the plotted message: a chunk of a rare message decodes almost
/// nothing, and a fixed chunk budget would make such a rebuild take
/// hundreds of round-trips to advance through a capture it could scan in
/// seconds. The deadline is checked *between rounds* — one chunk for each
/// message group the serve carries — so a serve overruns it by at most a
/// round and always makes progress on every group it touched. A round
/// materializes about one chunk of capture, since the groups' frames are
/// disjoint slices of the same span.
///
/// 150 ms is about a plot's resample period: short enough that the first
/// points appear promptly and the picture visibly grows, long enough that
/// the per-serve overhead (one lock round-trip and one window read per
/// signal) stays negligible against the decoding.
const CATCH_UP_SERVE_BUDGET: Duration = Duration::from_millis(150);

/// How many level-0 samples of a bus's error series one step of the
/// episode derivation folds under the cache lock
/// ([`SignalCacheStore::with_episodes`], ADR 0048). A fold is a read
/// of a 16-byte sample and one comparison, so a step is well under a
/// millisecond; a rebuild over a long fault is many steps, each giving
/// the lock back.
const EPISODE_CHUNK_SAMPLES: usize = 16_384;

/// How many typical raw sample intervals a gap between two consecutive
/// samples may span before the stretch between them is **extrapolation**
/// rather than data (ADR 0026).
///
/// A held value is only evidence of the signal's state for as long as the
/// signal keeps arriving; once it has been silent for an order of
/// magnitude longer than its own cadence, the line or tile drawn across
/// that stretch is the renderer's guess, not a reading. Ten is the
/// owner's ruling — loose enough that ordinary jitter, a missed frame or
/// a bus-load spike never trips it, tight enough that a stall reads as
/// one.
const EXTRAPOLATION_GAP_FACTOR: f64 = 10.0;

/// What a **file-backed** series is, beyond its samples: which signal
/// channel group of the imported capture file it was read from and the
/// metadata that group carried. Held beside the pyramid and persisted
/// with it, so a restored session can list and label the signal without
/// re-opening the source file.
///
/// DBC-backed series have no counterpart here — everything a view needs
/// to label one is in the loaded DBCs.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct FileSignalInfo {
    /// Path of the capture file the series was read from — the branch a
    /// catalog surface files it under (ADR 0052). Not part of the
    /// series' identity (the group index and name are), so re-importing
    /// the same file to a different path replaces the series rather
    /// than adding one. `#[serde(default)]` so a manifest written
    /// before the path was recorded still restores, as series with no
    /// named source.
    #[serde(default)]
    pub source_path: String,
    /// Signal-channel-group index in the source file. Plays the part a
    /// message id plays for a DBC-backed signal: it is what keeps two
    /// groups' same-named signals apart.
    pub group: u32,
    /// The group's acquisition name, when it has one.
    pub group_name: Option<String>,
    /// Channel name, verbatim from the file.
    pub name: String,
    /// Engineering unit, verbatim from the file (empty when it has none).
    pub unit: String,
    /// The channel's value→text table, when it carries one — a coded
    /// channel's enumerators, read from its conversion block at import.
    /// This is the file-backed counterpart of a DBC signal's `VAL_`
    /// table, and it is served as one (`crate::ipc::ValueTableEntryRecord`),
    /// so a view labels either kind the same way. Empty for a plain
    /// numeric series. `#[serde(default)]` so a manifest written before
    /// the table was carried still restores.
    #[serde(default)]
    pub value_table: Vec<crate::ipc::ValueTableEntryRecord>,
}

impl FileSignalInfo {
    /// The label a view shows where a DBC-backed signal shows its
    /// message name: the group's own name, or its index when the file
    /// left it unnamed.
    #[must_use]
    pub fn group_label(&self) -> String {
        self.group_name
            .clone()
            .unwrap_or_else(|| format!("group {}", self.group))
    }
}

/// One file-backed series as a view lists it: what it is, how many
/// samples it holds, its newest sample, and the average sample rate over
/// its span. Every number is read off the pyramid here rather than
/// re-derived by a caller — statistics are the model's job.
pub struct FileSignalEntry {
    pub info: FileSignalInfo,
    pub sample_count: u64,
    /// Time and value of the newest sample, `None` for an empty series.
    pub latest: Option<SamplePoint>,
    /// Samples per second over the series' own span, `None` when fewer
    /// than two samples (or a zero-length span) make it undefined.
    pub rate: Option<f64>,
}

/// One **math** series as a signal view's row reads it
/// ([`SignalCacheStore::math_latest`]): its newest sample and the two
/// statistics beside it. Read off the filled pyramid here rather than
/// re-derived by a caller — statistics are the model's job (ADR 0025),
/// as they already are for the file-backed [`FileSignalEntry`].
#[derive(Clone, Copy)]
pub struct MathLatest {
    /// Time and value of the newest sample.
    pub newest: SamplePoint,
    /// How many samples the series holds.
    pub count: usize,
    /// Samples per second over the series' own span: the cadence its
    /// operands gave it, since the fold lays every computed sample on
    /// the union of the operands' timelines.
    ///
    /// `None` where there is no cadence to report — fewer than two
    /// samples, or a **capture-constant** (an `hline`, a `statistic`),
    /// which is two points spanning the capture rather than a series
    /// sampled over it.
    pub rate: Option<f64>,
}

/// One signal's decoded samples as a min/max resolution pyramid, plus
/// the next trace-store frame index to scan from on the next catch-up.
struct SignalCache {
    /// Scratch directory the level [`SampleSeq`]s are rooted in, and the
    /// per-signal file-name base under it — held so [`Self::fold`] can mint
    /// a new level's sequence when the one below first overflows a bucket.
    dir: PathBuf,
    base: String,
    /// Resolution pyramid. `levels[0]` is the raw decoded series in
    /// capture (frame-index) order; `levels[n]` (n ≥ 1) holds, for each
    /// bucket of [`PYRAMID_BRANCH`] consecutive `levels[n-1]` points,
    /// that bucket's min- and max-value points in time order. Every
    /// level is non-decreasing in `t_seconds`, so the serve path
    /// binary-searches each by `t_seconds`. Each level is an mmap'd
    /// [`SampleSeq`], so the pyramid's residency is bounded (the module
    /// docs); only the small per-level segment directories stay in RAM.
    levels: Vec<SampleSeq>,
    /// `folded[n]` = how many of `levels[n]`'s points have already been
    /// folded into complete buckets in `levels[n+1]`. Lets catch-up
    /// extend the pyramid incrementally: only the buckets that just
    /// became complete are folded, so per-call work is `O(new matches)`.
    folded: Vec<usize>,
    /// Next trace-store frame index to start the next catch-up scan
    /// from. Advances to `TraceStore::len()` after each catch-up.
    next_index: usize,
    /// Running all-time value extent over every decoded sample —
    /// widen-only, maintained as samples are pushed. This is the
    /// host-owned y-extent the plot's auto-normalisation reads (ADR
    /// 0025: a scalar model fact, not a windowed accessor), so the
    /// frontend no longer latches it in a React ref. `lo > hi` (the
    /// empty sentinel) means nothing has decoded yet.
    lo: f64,
    hi: f64,
    /// Set for a **math** series: what its fill has consumed of its
    /// operands, and the state its kernel carries between rounds.
    /// `None` for every other provenance.
    math: Option<MathFill>,
    /// Set for a **file-backed** series: what it was read from. `None`
    /// is a DBC-backed series, whose samples come from decoding frames.
    /// This is the decode provenance the ruling turns on — it decides
    /// whether catch-up fills the series at all, whether a DBC-set
    /// change discards it, and how views label it.
    file: Option<FileSignalInfo>,
    /// Set when this cache was **reopened** from disk by
    /// [`SignalCacheStore::restore`] rather than built here. Its cursor
    /// therefore already sits where the prior session left it, which is no
    /// evidence about the signals that same restore judged *out* — so
    /// [`SignalCacheStore::rebuilding`] leaves it out of the answer.
    restored: bool,
    /// Fingerprint of the encoding these samples were decoded under
    /// ([`crate::signal_fingerprint`]). Stamped where the cache is
    /// **created**, against the set that is about to decode it
    /// ([`ensure_caches`], [`SignalCacheStore::fill_file_backed`]),
    /// re-stamped by [`SignalCacheStore::persist`], and carried in from
    /// the matching manifest row by [`Self::from_levels`].
    ///
    /// It is what lets a *DBC-set change* judge this cache without the
    /// set it was decoded against: that set is gone by the time
    /// [`SignalCacheStore::invalidate_dbcs`] runs, and this is the only
    /// record of what it said. A live cache's encoding cannot move
    /// under it — every change to the loaded set runs that function —
    /// so the stamp is current for as long as the cache lives.
    ///
    /// Stamping at creation rather than at the next manifest write is
    /// what makes a pyramid built in *this* session park like any other:
    /// an unstamped cache is unjudgeable, and unjudgeable is discarded.
    /// `None` therefore survives only for a manifest row written before
    /// fingerprints existed, which [`SignalCacheStore::restore`] judges
    /// by provenance.
    encoding: Option<String>,
    /// Whether **this session** has served anything out of this cache.
    /// A pyramid that came back off disk and is never asked for anything
    /// is disk that has not earned its keep, which
    /// [`SignalCacheStore::usage`] reports so it is visible in a log
    /// rather than merely true. Per session by construction: it is not
    /// persisted, because the question is about this run.
    read: bool,
    /// Set for a bus's **error series** once something has asked for its
    /// episodes ([`SignalCacheStore::with_episodes`]): the episode
    /// list at the gap last asked for, folded incrementally off level 0.
    /// Held in memory only — bounded by capture time ÷ gap, and rebuilt
    /// from level 0 (a sequential read of 16-byte samples, no decoding)
    /// more cheaply than a manifest could carry it. It goes with the
    /// cache, so a clear drops it and a restore starts without it.
    episodes: Option<EpisodeList>,
    /// For a bus's **error series**, the episodes the sidecar reported on
    /// that bus, oldest first, each as of its newest report
    /// ([`SignalCacheStore::record_bus_error_episode`]). Unlike `episodes`
    /// these cannot be rebuilt from level 0 — the series holds only the
    /// running total, not the kinds, directions or counters — so they ride
    /// the series' manifest row and come back with it (ADR 0047, ADR 0060
    /// rule 2). Bounded as the series is: one per second of capture at
    /// most, front-trimmed with it. Empty for every other series.
    reported: Vec<ReportedEpisode>,
}

impl SignalCache {
    /// A fresh cache whose level-0 sequence is rooted at `dir` with file
    /// base `base` (`{base}.l0`, `{base}.l1`, … minted per level by
    /// [`Self::fold`]). `file` carries the source metadata of a
    /// file-backed series; `None` makes it DBC-backed.
    fn new(dir: &Path, base: &str, file: Option<FileSignalInfo>) -> Self {
        Self {
            dir: dir.to_path_buf(),
            base: base.to_string(),
            levels: vec![SampleSeq::new(dir, format!("{base}.l0"))],
            folded: vec![0],
            next_index: 0,
            lo: f64::INFINITY,
            hi: f64::NEG_INFINITY,
            math: None,
            file,
            restored: false,
            encoding: None,
            read: false,
            episodes: None,
            reported: Vec::new(),
        }
    }

    /// How many samples the raw (level-0) series holds — its live slots,
    /// so a front-trimmed series counts what it still has.
    fn sample_count(&self) -> usize {
        self.levels[0].live_len()
    }

    /// Bytes of samples this pyramid holds, every level counted — what
    /// keeping it costs, and what re-decoding it would have to produce
    /// again. Live slots only, so a front-trimmed pyramid is charged for
    /// what it kept.
    fn bytes(&self) -> u64 {
        self.levels
            .iter()
            .map(|level| level.live_bytes() as u64)
            .sum()
    }

    /// The newest level-0 sample, or `None` for an empty series.
    ///
    /// Reads the last live slot directly rather than searching for it,
    /// which is only the newest sample because level 0 is non-decreasing
    /// in `t_seconds` — see [`partition_by_t`] for why that holds for
    /// every level of every series this cache can hold.
    fn latest(&self) -> Option<SamplePoint> {
        let level = &self.levels[0];
        (level.live_len() > 0).then(|| {
            let (t_seconds, value) = level.get(level.len() - 1);
            SamplePoint { t_seconds, value }
        })
    }

    /// Average samples per second across the series' own span, or `None`
    /// when fewer than two live samples (or a zero-length span) leave it
    /// undefined.
    ///
    /// Takes the first and last live slot as the span's bounds without
    /// searching for the extremes — sound because level 0 is
    /// non-decreasing in `t_seconds` ([`partition_by_t`]'s rationale).
    #[allow(clippy::cast_precision_loss)]
    fn rate(&self) -> Option<f64> {
        let level = &self.levels[0];
        let n = level.live_len();
        if n < 2 {
            return None;
        }
        let first = level.get(level.first_slot()).0;
        let last = level.get(level.len() - 1).0;
        let span = last - first;
        (span > 0.0).then(|| (n - 1) as f64 / span)
    }

    /// All-time value extent, or `None` if nothing has decoded yet.
    fn extent(&self) -> Option<(f64, f64)> {
        (self.lo <= self.hi).then_some((self.lo, self.hi))
    }

    /// For a bus's error series, how many error frames it has counted so
    /// far: its all-time maximum, since the series is its own running
    /// total. Read off the widen-only extent rather than the newest
    /// level-0 sample because the extent survives a front-trim that
    /// empties level 0 ([`Self::evict_below`]) and rides the manifest
    /// ([`Self::row`]), so the count never restarts
    /// ([`SignalCacheStore::bus_error_total`]).
    fn error_count(&self) -> f64 {
        self.extent().map_or(0.0, |(_, hi)| hi)
    }

    /// The series' own first and last sample times (absolute seconds),
    /// or `None` for an empty series.
    ///
    /// The first and last live slot **are** the series' earliest and
    /// latest sample, with no search needed, because level 0 is
    /// non-decreasing in `t_seconds` ([`partition_by_t`]'s rationale).
    fn time_span(&self) -> Option<(f64, f64)> {
        let level = &self.levels[0];
        (level.live_len() > 0).then(|| {
            (
                level.get(level.first_slot()).0,
                level.get(level.len() - 1).0,
            )
        })
    }

    /// Append one decoded sample, widening the all-time `[lo, hi]`
    /// extent with it.
    fn push_sample(&mut self, t_seconds: f64, value: f64) {
        if value < self.lo {
            self.lo = value;
        }
        if value > self.hi {
            self.hi = value;
        }
        self.levels[0].push(t_seconds, value);
    }

    /// Replace everything this series holds with `points`.
    ///
    /// The one provenance that needs it is a **capture-constant** math
    /// series — an `hline` or a `statistic`. Such a series is one
    /// horizontal line whose *whole* description moves as the capture
    /// grows: the statistic over what has decoded changes, and the span
    /// both stretch across widens. Appending each round's answer would
    /// leave every earlier, partial one in the pyramid, so the line
    /// would draw as the staircase that produced it rather than as the
    /// line it is. A constant is two points, so rewriting is two
    /// pushes.
    ///
    /// The level chain is minted fresh (the same append-only
    /// [`SampleSeq`]s, starting over at the same file base — no files
    /// are touched until the first push, so the old maps are dropped
    /// before the new run opens a segment), and so is the widen-only
    /// `[lo, hi]` extent: leaving it would leave the plot
    /// auto-normalising against a value the series no longer holds.
    fn rewrite(&mut self, points: &[SamplePoint]) {
        self.levels = vec![SampleSeq::new(&self.dir, format!("{}.l0", self.base))];
        self.folded = vec![0];
        self.lo = f64::INFINITY;
        self.hi = f64::NEG_INFINITY;
        for point in points {
            self.push_sample(point.t_seconds, point.value);
        }
        self.fold();
    }

    /// Propagate newly-appended `levels[0]` points up the pyramid: for
    /// each level, fold every bucket of [`PYRAMID_BRANCH`] points that
    /// became complete since the last call into the level above, emitting
    /// that bucket's min- and max-value points in time order. Amortized
    /// `O(new points)` — a point is folded into each higher level at most
    /// once — and it creates the next level only when the one below has a
    /// full bucket to give it, so the pyramid is exactly as tall as the
    /// data warrants (the top level always holds `< PYRAMID_BRANCH` points).
    fn fold(&mut self) {
        let mut src = 0;
        loop {
            let start = self.folded[src];
            let complete = (self.levels[src].len() - start) / PYRAMID_BRANCH;
            if complete == 0 {
                break;
            }
            if self.levels.len() == src + 1 {
                let n = self.levels.len();
                self.levels
                    .push(SampleSeq::new(&self.dir, format!("{}.l{n}", self.base)));
                self.folded.push(0);
            }
            for b in 0..complete {
                let s = start + b * PYRAMID_BRANCH;
                // Copy the bucket out of `levels[src]` first (releasing its
                // immutable borrow) so the `levels[src + 1]` push below can
                // mutably borrow `levels`.
                let mut bucket = [(0.0f64, 0.0f64); PYRAMID_BRANCH];
                for (j, slot) in bucket.iter_mut().enumerate() {
                    *slot = self.levels[src].get(s + j);
                }
                let mut lo = 0;
                let mut hi = 0;
                for (i, &(_, v)) in bucket.iter().enumerate() {
                    if v < bucket[lo].1 {
                        lo = i;
                    }
                    if v > bucket[hi].1 {
                        hi = i;
                    }
                }
                // Emit in time (index) order; collapse to one when the
                // bucket's min and max are the same point (flat bucket).
                let (a, c) = (lo.min(hi), lo.max(hi));
                let (tmin, vmin) = bucket[a];
                self.levels[src + 1].push(tmin, vmin);
                if a != c {
                    let (tmax, vmax) = bucket[c];
                    self.levels[src + 1].push(tmax, vmax);
                }
            }
            self.folded[src] = start + complete * PYRAMID_BRANCH;
            src += 1;
        }
    }

    /// Every live level-0 sample, in time order — the series entire,
    /// with no window and no decimation. Used where the consumer is a
    /// file rather than a viewport.
    ///
    /// "In time order" holds because level 0 itself is non-decreasing in
    /// `t_seconds` ([`partition_by_t`]'s rationale); this just walks it
    /// slot by slot rather than searching it.
    fn all_samples(&self) -> Vec<SamplePoint> {
        let level = &self.levels[0];
        (level.first_slot()..level.len())
            .map(|k| {
                let (t_seconds, value) = level.get(k);
                SamplePoint { t_seconds, value }
            })
            .collect()
    }

    /// Serve a `[from, to)` window decimated to about `max_points` points.
    /// Reads the coarsest pyramid level whose in-window point count still
    /// exceeds `max_points` (so the next coarser level would drop below
    /// it), slices that level to the window with two boundary points on
    /// each side, refines every gap in it wider than one served column
    /// from the finer levels ([`Self::refine_gaps`]), and clamps to
    /// `max_points` time columns via [`signal_sampler::decimate_min_max`],
    /// which keeps each column's first and last point beside its min and
    /// max — so the answer holds at most `4 * max_points` points. The
    /// chosen level holds at most `~PYRAMID_BRANCH × max_points` points in
    /// the window, and the refinement adds a bounded number per column,
    /// so this is `O(max_points)` regardless of capture length.
    /// `max_points == 0` disables decimation and returns the raw level-0
    /// window slice.
    ///
    /// **What survives, stated in served columns** (one column is
    /// `(to - from) / max_points`, one canvas pixel — ADR 0026):
    ///
    /// - a run of equal values held for **at least one column** is
    ///   served with at least one point carrying its value, at every
    ///   alignment and at every level the serve reads — which is what
    ///   lets an enum lane read this one serve rather than a categorical
    ///   one of its own;
    /// - a **narrower** run may lose its value, but not the fact that the
    ///   value changed: the serve changes value in that column or the one
    ///   beside it. A min/max fold keeps two different values of any
    ///   bucket that changed, so the change stays — but as the bucket's
    ///   extremes, each at its own timestamp from anywhere in the bucket,
    ///   which is the one column of placement the guarantee allows.
    ///
    /// The slice comes through [`Self::level_points`], so a read off a
    /// coarse level still reaches the series' newest sample rather than
    /// stopping at the last bucket that has folded upward — the tail a
    /// level is always missing is worth seconds once the capture is long
    /// enough to push the read several folds up, and a live plot that
    /// ends seconds short of the live edge is the symptom. The splice
    /// costs fewer than [`PYRAMID_BRANCH`] points per level below the one
    /// read, and the decimation keeps its last column's final point, so
    /// the live edge survives it.
    #[cfg(test)]
    fn window(&self, from: f64, to: f64, max_points: usize) -> Vec<SamplePoint> {
        self.window_served(from, to, max_points).0
    }

    /// [`Self::window`], and whether the answer was decimated — `false`
    /// when the window fit the budget and is served at the series' own
    /// sample times, which a caller placing points on a shared column
    /// grid must leave exact.
    fn window_served(&self, from: f64, to: f64, max_points: usize) -> (Vec<SamplePoint>, bool) {
        if self.levels[0].live_len() == 0 {
            return (Vec::new(), false);
        }
        let level = self.serve_level(from, to, max_points);
        let slice = self.level_points(level, from, to);
        if max_points == 0 {
            return (slice, false);
        }
        let (Some(first), Some(last)) = (slice.first(), slice.last()) else {
            return (slice, false);
        };
        // The column the decimation will bin into: the window's shared
        // grid, or — over an unbounded range — the same clamp to the
        // series' own span it applies.
        #[allow(clippy::cast_precision_loss)]
        let column = signal_sampler::ColumnGrid::new(from, to, max_points).map_or_else(
            || (to.min(last.t_seconds) - from.max(first.t_seconds)) / max_points as f64,
            |grid| grid.width(),
        );
        let slice = self.refine_gaps(slice, level, column);
        let decimated = slice.len() > max_points;
        (
            signal_sampler::decimate_min_max(&slice, from, to, max_points),
            decimated,
        )
    }

    /// Splice finer-level points into every gap of `slice` (read off
    /// `level`) wider than `column`, one level at a time down to level 0,
    /// until no gap is wider than a column or level 0 is reached.
    ///
    /// Every pyramid point is a real sample, so a run of equal raw values
    /// that holds no point of the slice lies strictly inside one gap; a
    /// run held for a column or longer therefore cannot hide in a gap no
    /// wider than a column, and once it holds a point the time-column
    /// decimation keeps one of its points. A level's in-window count says
    /// only that its points are *on average* closer than a column: a
    /// level folds a flat bucket to one point and a busy one to two, so
    /// beside a burst of changes the gaps can run to several columns, and
    /// a held run in one was lost at 2.2 columns wide on a level-3 read.
    ///
    /// The cost is bounded per gap, not per window. A gap at level `j + 1`
    /// spans at most two of its buckets, which is sixteen level-`j`
    /// points, so each refined gap adds at most that many per level; and a
    /// gap is refined only while it is wider than a column, so a long flat
    /// stretch stops refining at the level whose spacing first drops under
    /// a column rather than descending to its raw samples.
    fn refine_gaps(
        &self,
        mut slice: Vec<SamplePoint>,
        level: usize,
        column: f64,
    ) -> Vec<SamplePoint> {
        if column.is_nan() || column <= 0.0 {
            return slice;
        }
        for finer in (0..level).rev() {
            if !slice
                .windows(2)
                .any(|w| w[1].t_seconds - w[0].t_seconds > column)
            {
                break;
            }
            let seq = &self.levels[finer];
            let mut out = Vec::with_capacity(slice.len());
            for (i, &p) in slice.iter().enumerate() {
                out.push(p);
                let Some(next) = slice.get(i + 1) else { break };
                if next.t_seconds - p.t_seconds <= column {
                    continue;
                }
                for k in partition_by_t(seq, p.t_seconds)..partition_by_t(seq, next.t_seconds) {
                    let (t_seconds, value) = seq.get(k);
                    if t_seconds > p.t_seconds {
                        out.push(SamplePoint { t_seconds, value });
                    }
                }
            }
            slice = out;
        }
        slice
    }

    /// The level [`Self::window`] reads `[from, to)` off at `max_points`:
    /// the coarsest one still holding more than `max_points` points in the
    /// window. Counts shrink monotonically as levels coarsen, so this
    /// walks up while the count stays above the budget. Level 0 for
    /// `max_points == 0`.
    fn serve_level(&self, from: f64, to: f64, max_points: usize) -> usize {
        let mut chosen = 0;
        if max_points > 0 {
            for (n, level) in self.levels.iter().enumerate() {
                if window_count(level, from, to) > max_points {
                    chosen = n;
                } else {
                    break;
                }
            }
        }
        chosen
    }

    /// The `[from, to)` window read off level `level`, extended to the
    /// series' live edge from the finer levels below it.
    ///
    /// [`Self::fold`] only promotes *complete* buckets, so a level stops
    /// short of the newest samples — by up to [`PYRAMID_BRANCH`] of its
    /// own points per level below it. In wall-clock that is the level's
    /// bucket span, which grows with capture length: measured on 90
    /// minutes of a 100 Hz series it is 20 s of missing tail at the
    /// narrowest point budget the plot asks for. A lane of held states
    /// reads that as the signal having stopped; a line ends short of the
    /// live edge. Both reductions therefore read through here. Each
    /// level `j < level`
    /// contributes its own points newer than everything emitted so far —
    /// fewer than [`PYRAMID_BRANCH`] each, because anything older has
    /// already folded upward — so the splice is bounded however deep the
    /// pyramid is, and the newest samples are served at full resolution.
    fn level_points(&self, level: usize, from: f64, to: f64) -> Vec<SamplePoint> {
        let mut out = window_slice(&self.levels[level], from, to);
        for finer in (0..level).rev() {
            let seq = &self.levels[finer];
            let after = out.last().map_or(from, |p| p.t_seconds);
            let lo = partition_by_t(seq, after);
            // The same two-point widening past the right edge that
            // `window_slice` applies, so the last tile reaches off-canvas.
            let hi = std::cmp::min(seq.len(), partition_by_t(seq, to).saturating_add(2));
            for k in lo..hi {
                let (t_seconds, value) = seq.get(k);
                if t_seconds > after {
                    out.push(SamplePoint { t_seconds, value });
                }
            }
        }
        out
    }

    /// Which stretches of `served` — the window this cache just answered
    /// with, over `[from, to)` — the renderer is about to draw without
    /// data behind them (ADR 0026). Ascending in time, non-overlapping.
    ///
    /// Two rules, and they are the owner's:
    ///
    /// 1. **A stretch not bounded by a sample on each side is
    ///    extrapolation.** That is the run before the window's first
    ///    sample, the run after its last — the tail a lane draws to its
    ///    axis's last merged column, and the hold a line carries past its
    ///    own data — and, for a series holding exactly one sample, both
    ///    wings of the horizontal line it is drawn as.
    /// 2. **A gap longer than [`EXTRAPOLATION_GAP_FACTOR`] × the series'
    ///    typical raw sample interval is extrapolation even between two
    ///    samples.** A held value is a reading only while the signal keeps
    ///    arriving.
    ///
    /// **Rule 2 is measured against the raw series, never against the
    /// serve.** A decimated serve's points sit a bucket span apart at
    /// coarse levels, so comparing *its* spacing to a raw cadence would
    /// paint every zoomed-out window as extrapolation. So a candidate gap
    /// is confirmed by asking level 0 whether it really holds no samples
    /// in there ([`window_count`] — every served point's timestamp is a
    /// real raw sample time, at whatever level it was read from, so a
    /// count above one means decimation dropped points the series has).
    /// A raw sample sharing a timestamp with the gap's left end counts as
    /// an intervening sample, which errs toward calling a stretch data —
    /// the conservative direction.
    ///
    /// The typical interval is the reciprocal of [`Self::rate`]: the
    /// whole series' raw cadence, which the cache holds as two reads and
    /// a subtraction. Whole-series rather than in-window on purpose — the
    /// window this matters most in is the one that is *mostly* gap, where
    /// an in-window mean is dragged up by the very gap it is being asked
    /// to judge. A series whose cadence changes over a long capture is
    /// judged against its average; that is the cost, and it is the
    /// reading the ruling names ("the series' typical sample interval").
    ///
    /// Cost is `O(served points)` plus one `O(log n)` confirmation per
    /// *candidate* gap — none at all on a window served at raw
    /// resolution, since a raw window's gaps are the series' own.
    fn extrapolated_spans(
        &self,
        served: &[SamplePoint],
        from: f64,
        to: f64,
    ) -> Vec<ExtrapolatedSpan> {
        // A user-authored constant is data. An `hline` and a
        // `statistic` are two points spanning the capture, and rule 1
        // would dash both of their wings as a held horizontal line —
        // but holding the value across the axis is not an inference
        // here, it is what the user asked for. So it draws solid
        // (ADR 0026, as this provenance settles its one-sample case).
        if self.math.as_ref().is_some_and(|m| m.constant) {
            return Vec::new();
        }
        let (Some(first), Some(last)) = (served.first(), served.last()) else {
            // Nothing was served, so nothing is drawn — an empty series
            // is not extrapolated across the window, it is absent from
            // it.
            return Vec::new();
        };
        let mut out = Vec::new();
        if first.t_seconds > from {
            out.push(ExtrapolatedSpan {
                from_seconds: from,
                to_seconds: first.t_seconds,
            });
        }
        if let Some(rate) = self.rate() {
            let threshold = EXTRAPOLATION_GAP_FACTOR / rate;
            for pair in served.windows(2) {
                let (a, b) = (pair[0].t_seconds, pair[1].t_seconds);
                if b - a <= threshold {
                    continue;
                }
                if window_count(&self.levels[0], a, b) > 1 {
                    continue;
                }
                out.push(ExtrapolatedSpan {
                    from_seconds: a,
                    to_seconds: b,
                });
            }
        }
        if last.t_seconds < to {
            out.push(ExtrapolatedSpan {
                from_seconds: last.t_seconds,
                to_seconds: to,
            });
        }
        out
    }

    /// Snapshot this cache's manifest row: the key it is filed under plus
    /// the two numbers per level ([`SampleSeq::reopen`] needs `len` and
    /// `first_slot`), the fold cursors, the decode cursor, the all-time
    /// extent, and the fingerprint of the encoding these samples were
    /// decoded under. Everything else is in the level files already.
    ///
    /// The fingerprint is taken **here**, against the set `dbcs` names,
    /// because here is where the samples are declared to be on disk: it
    /// records what they were decoded from, not what is loaded when they
    /// are read back.
    ///
    /// The fingerprint is also **kept** on the cache
    /// ([`Self::encoding`]): it is the only record of what this pyramid
    /// was decoded with once the set moves on, and a DBC-set change has
    /// to judge the cache after that has happened.
    #[allow(clippy::cast_possible_truncation)]
    fn snapshot(&mut self, key: &SignalKey, dbcs: &DecodeModel<'_>) -> PersistedSignal {
        let encoding = match (&self.file, &key.bus_id) {
            (Some(file), _) => signal_fingerprint::file_source(file),
            (None, Some(bus_id)) if key.is_bus_errors() => signal_fingerprint::bus_errors(bus_id),
            (None, _) => signal_fingerprint::dbc_encoding(
                dbcs,
                key.bus_id.as_deref(),
                key.slot,
                key.extended,
                &key.signal,
            ),
        };
        self.encoding = Some(encoding.clone());
        self.row(key, Some(encoding))
    }

    /// This cache's manifest row **against the fingerprint it already
    /// carries** — what parking one needs, since by then the set it was
    /// decoded against is no longer loaded. `None` when it carries none,
    /// which is exactly the case that cannot be parked.
    fn parked_row(&self, key: &SignalKey) -> Option<PersistedSignal> {
        Some(self.row(key, Some(self.encoding.clone()?)))
    }

    /// The manifest row's fields that are facts about the pyramid on
    /// disk, with `encoding` supplied by the caller (which is what
    /// decides *which* model the row claims to have been decoded under).
    #[allow(clippy::cast_possible_truncation)]
    fn row(&self, key: &SignalKey, encoding: Option<String>) -> PersistedSignal {
        PersistedSignal {
            bus_id: key.bus_id.clone(),
            message_id: key.slot,
            extended: key.extended,
            signal: key.signal.clone(),
            file: self.file.clone(),
            bus_errors: key.is_bus_errors(),
            reported: self.reported.clone(),
            encoding,
            next_index: self.next_index as u64,
            extent: self.extent().map(|(lo, hi)| [lo, hi]),
            levels: self
                .levels
                .iter()
                .zip(&self.folded)
                .map(|(level, folded)| PersistedLevel {
                    len: level.len() as u64,
                    first_slot: level.first_slot() as u64,
                    folded: *folded as u64,
                })
                .collect(),
        }
    }

    /// Wait for the device to take this signal's level pages, so a
    /// persisted manifest never describes bytes the disk has not been
    /// given (ADR 0047). `harden` decides how much: [`Harden::Sealed`]
    /// takes only what has come to rest, [`Harden::All`] takes the hot
    /// tails too. Best-effort per level, like every other scratch
    /// durability point (ADR 0002 DS-2).
    fn flush_levels(&mut self, harden: Harden, budget: &mut usize) {
        for level in &mut self.levels {
            let _ = match harden {
                Harden::Sealed { .. } => level.flush_sealed(budget),
                Harden::All => level.flush(),
            };
        }
    }

    /// Entries across every level still owed to the device — the work a
    /// flush from here would do.
    #[cfg(test)]
    fn unflushed(&self) -> usize {
        self.levels.iter().map(SampleSeq::unflushed).sum()
    }

    /// The `(prefix, len, first_slot)` runs a manifest row's levels reopen
    /// from — see [`SampleSeq::reopen_many`], which the whole restore goes
    /// through in **one** batch so its thousands of segment files are
    /// mapped with the parallel open at full width.
    fn reopen_runs(base: &str, p: &PersistedSignal) -> Option<Vec<(String, usize, usize)>> {
        if p.levels.is_empty() {
            return None;
        }
        p.levels
            .iter()
            .enumerate()
            .map(|(n, level)| {
                Some((
                    format!("{base}.l{n}"),
                    usize::try_from(level.len).ok()?,
                    usize::try_from(level.first_slot).ok()?,
                ))
            })
            .collect()
    }

    /// Rebuild a cache around levels already mapped by
    /// [`Self::reopen_runs`]'s batch.
    fn from_levels(dir: &Path, base: &str, p: &PersistedSignal, levels: Vec<SampleSeq>) -> Self {
        let (lo, hi) = p
            .extent
            .map_or((f64::INFINITY, f64::NEG_INFINITY), |[lo, hi]| (lo, hi));
        Self {
            dir: dir.to_path_buf(),
            base: base.to_string(),
            levels,
            folded: p
                .levels
                .iter()
                .map(|l| usize::try_from(l.folded).unwrap_or(0))
                .collect(),
            next_index: usize::try_from(p.next_index).unwrap_or(usize::MAX),
            lo,
            hi,
            // A math pyramid is never persisted, so a restored row is
            // never one ([`SignalCacheStore::persist`]).
            math: None,
            file: p.file.clone(),
            restored: true,
            // The row was only adopted because its fingerprint answered
            // to the loaded set, so it is this cache's stamp too.
            encoding: p.encoding.clone(),
            read: false,
            // Never persisted: the first episode serve rebuilds it from
            // the restored level 0.
            episodes: None,
            reported: p.reported.clone(),
        }
    }

    /// Front-trim every level to the truncation time `ts_seconds` (ADR 0002
    /// DS-8 / 6d): drop the points (and their leading segment files) older
    /// than the live window, so the pyramid's footprint follows the raw
    /// store's. Each level is non-decreasing in `t_seconds`, so the floor is
    /// the time partition point. `folded` is bumped to the floor so the next
    /// [`Self::fold`] never reads an evicted slot — old points evict only
    /// after they have long since folded upward, so this is normally a no-op
    /// on `folded`, but it makes the rare evict-outran-fold case safe.
    fn evict_below(&mut self, ts_seconds: f64) {
        for n in 0..self.levels.len() {
            let floor = partition_by_t(&self.levels[n], ts_seconds);
            self.levels[n].evict_below(floor);
            self.folded[n] = self.folded[n].max(floor);
        }
        if let Some(list) = &mut self.episodes {
            list.trim_below(ts_seconds);
        }
        // An episode is trimmed once its last error is, as the series'
        // own points are.
        #[allow(clippy::cast_precision_loss)]
        let ended = self
            .reported
            .partition_point(|e| (e.last_ns as f64) / 1e9 < ts_seconds);
        self.reported.drain(..ended);
    }
}

/// The signal name every bus's error series is keyed under. Fixed,
/// because the series is a fact about the bus rather than about any
/// definition; and never offered by a signal listing, which reads the
/// loaded DBCs and file-backed series, not this store's keys.
pub const BUS_ERROR_SIGNAL: &str = "bus errors";

/// What one catch-up group scans — the unit a single pass over the trace
/// store serves, shared by every series it fills: the frames of one
/// message, which the store's by-id index finds without touching
/// anything else.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
enum ScanUnit {
    /// The frames of one `(message_id, extended)`, off the by-id index.
    Message { message_id: u32, extended: bool },
}

/// One member of a shared catch-up: the facts that stay **per series**
/// when several series of one message are caught up in a single pass —
/// the bus its query is scoped to, the signal it decodes, and its decode
/// cursor.
///
/// The cursor is a *snapshot*, read under the cache lock when a chunk is
/// planned. The scan runs off that lock (ADR 0048), so the authoritative
/// cursor is re-read — and the same gate re-applied — when the chunk's
/// samples are appended.
struct GroupTarget<'a> {
    bus_id: &'a str,
    signal_name: &'a str,
    next_index: usize,
}

/// One [`ScanUnit`]'s place in a batched catch-up: the series it covers,
/// their cursors as last applied, the scratch its chunks decode into, and
/// how far the group has been scanned.
///
/// A serve's batch holds one of these per group and advances them a chunk
/// at a time in rotation, so the whole batch moves at one group's pace
/// rather than the first group's ([`SignalCacheStore::catch_up_keys`]).
struct GroupCatchUp<'a> {
    unit: ScanUnit,
    keys: Vec<&'a SignalKey>,
    targets: Vec<GroupTarget<'a>>,
    /// Scratch, index-parallel with `keys`, reused across rounds so the
    /// rotation allocates nothing per chunk.
    samples: Vec<Vec<ChunkSample>>,
    /// Next store frame index this group's scan starts at.
    cursor: usize,
}

/// One decoded sample waiting for the cache lock: the store frame index
/// it came from, so the append can re-apply the per-target cursor gate
/// against the cursor as it stands *then*, and the point itself.
struct ChunkSample {
    index: usize,
    t_seconds: f64,
    value: f64,
}

/// Fetch and decode one chunk `[from, to)` of a [`ScanUnit`]'s frames for
/// every target at once — **holding no cache lock** (ADR 0048). One `fetch` of the chunk and one decode of each frame
/// answers all of `targets`, so a message carrying sixteen plotted
/// signals costs one scan rather than sixteen.
///
/// What stays per target, and how:
///
/// - **Decode provenance.** [`signal_sampler::sample_shared`] resolves
///   each signal name against the first loaded database that yields
///   *that name*, so two signals of one message may come from two
///   different databases exactly as they did when each was decoded on
///   its own. Where the model records a per-signal database pick
///   ([`DecodeModel::picked_index`]), that target takes its value from
///   the chosen database and from no other — resolved once per bus
///   turnover, alongside the eligible set it indexes into.
/// - **Bus scoping**, which is two questions with two different
///   answers. *Which frames a target takes* is the target's own filter,
///   not the group's: two series on one message id can be scoped to
///   different buses, so that test runs per target. *Which databases may decode a frame* is the frame's:
///   [`filter::dbc_applies`] judges each database's scoping against the
///   bus the frame arrived on, so a database scoped to bus B never
///   supplies a value for a frame on bus A, however the target that
///   wants it is scoped.
/// - **Cursors.** A target already past a frame is skipped, so a series
///   joining a message that is already plotted can read the whole
///   history in the same pass that appends nothing to the incumbents.
///
/// `out` is index-parallel with `targets` and cleared here, so the
/// caller reuses one set of buffers across the whole scan.
///
/// Returns how many store frames the chunk cost — what the scan spent,
/// and so what a serve's budget is charged ([`ServeLimit`]): the frames
/// the by-id index materialized.
fn scan_chunk(
    unit: ScanUnit,
    targets: &[GroupTarget<'_>],
    chunk: std::ops::Range<usize>,
    dbs: &DecodeModel<'_>,
    fetch: &impl Fn(ScanUnit, usize, usize) -> Vec<(usize, RawTraceFrame)>,
    out: &mut [Vec<ChunkSample>],
) -> usize {
    for samples in out.iter_mut() {
        samples.clear();
    }
    let ScanUnit::Message {
        message_id,
        extended,
    } = unit;
    let mut scanned = 0;
    // Scratch reused across frames so the per-frame loop allocates
    // nothing: which targets want a value from the frame in hand, the
    // names to decode for them, and the values that came back.
    let mut pending: Vec<usize> = Vec::with_capacity(targets.len());
    let mut wanted: Vec<&str> = Vec::with_capacity(targets.len());
    let mut wanted_picks: Vec<Option<usize>> = Vec::with_capacity(targets.len());
    let mut values: Vec<Option<f64>> = Vec::with_capacity(targets.len());
    // The databases eligible for the frame in hand, and the bus they
    // were selected for. Frames of one message overwhelmingly arrive on
    // one bus, so the list is rebuilt only when the bus turns over —
    // and never for the common set where nothing is scoped.
    let mut eligible: Vec<&Database> = Vec::with_capacity(dbs.len());
    let mut eligible_for: Option<Option<String>> = None;
    // Per target, the index into `eligible` of the database a pick names
    // for it — resolved with `eligible` itself, since it indexes into
    // it. Left empty in a project with no picks at all, which is what
    // keeps the ordinary decode exactly as costly as it was.
    let has_picks = !dbs.picks().is_empty();
    let mut picks: Vec<Option<usize>> = Vec::new();
    for (index, frame) in fetch(unit, chunk.start, chunk.end) {
        scanned += 1;
        pending.clear();
        wanted.clear();
        for (i, t) in targets.iter().enumerate() {
            // A target already past this frame must not re-append it.
            if index < t.next_index {
                continue;
            }
            // Bus filter: a target takes the frames of its own bus and
            // no others. There is no "any bus" arm — a DBC-backed
            // target always names a bus ([`SignalKey::dbc`]), because a
            // decoded value has exactly one definition, on one bus
            // (ADR 0054).
            if frame.bus_id.as_deref() != Some(t.bus_id) {
                continue;
            }
            pending.push(i);
            wanted.push(t.signal_name);
        }
        if pending.is_empty() {
            continue;
        }
        // Which databases may decode *this* frame: the shared
        // eligibility scan (`DecodeModel::eligible`), judged against the
        // frame's own bus. A database scoped to bus B never supplies a
        // value for a frame on bus A, however the series that wants it
        // is scoped.
        if eligible_for.as_ref().map(Option::as_deref) != Some(frame.bus_id.as_deref()) {
            eligible.clear();
            eligible.extend(dbs.eligible(frame.bus_id.as_deref()).map(|d| d.db));
            // Which database a pick pins each target to, as an index
            // into the `eligible` list just built. A target whose bus
            // is not this frame's never reaches `pending`, so resolving
            // against the frame's bus is resolving against its own.
            if has_picks {
                picks.clear();
                picks.extend(targets.iter().map(|t| {
                    dbs.picked_index(Some(t.bus_id), message_id, extended, t.signal_name)
                }));
            }
            eligible_for = Some(frame.bus_id.clone());
        }
        wanted_picks.clear();
        if has_picks {
            wanted_picks.extend(pending.iter().map(|&i| picks[i]));
        }
        signal_sampler::sample_shared(
            &frame,
            &eligible,
            message_id,
            extended,
            &wanted,
            &wanted_picks,
            &mut values,
        );
        #[allow(clippy::cast_precision_loss)]
        let t_seconds = (frame.timestamp_ns as f64) / 1e9;
        for (&i, value) in pending.iter().zip(&values) {
            if let Some(value) = *value {
                out[i].push(ChunkSample {
                    index,
                    t_seconds,
                    value,
                });
            }
        }
    }
    scanned
}

/// Smallest live slot `k` in `[first_slot, level.len())` whose `t_seconds`
/// is `>= target` — the partition point of the `t_seconds` order, by
/// binary search over [`SampleSeq::get`]. The lower bound starts at the
/// level's low-water mark, so an evicted (front-trimmed) slot is never
/// read.
///
/// **Why the order is non-decreasing**, rather than merely assumed to
/// be. A binary search over a sequence that dips walks past an exact
/// match, so this is a precondition the module has to enforce, not
/// hope for:
///
/// - A *DBC-backed* series is scoped to one bus ([`SignalKey::dbc`]),
///   and [`scan_chunk`] admits only that bus's frames. One bus's frames
///   arrive in order; the dip
///   [ADR 0024](../../../docs/adr/0024-trace-like-view-timing.md)
///   measures is *between* buses — interleaved deliveries from separate
///   adapters — and no series can mix two. A series naming no bus, which
///   could, is unrepresentable rather than unused.
/// - A *file-backed* series is filled once, completely, from one signal
///   channel group ([`SignalCacheStore::fill_file_backed`]) and follows
///   that group's own order. No frame, and so no bus, bears on it.
/// - Every level above the base folds the level below in slot order and
///   emits each bucket's extrema in time order, so a non-decreasing base
///   makes every level non-decreasing.
fn partition_by_t(level: &SampleSeq, target: f64) -> usize {
    lower_bound(level.first_slot(), level.len(), target, |k| level.get(k).0)
}

/// Count of `level` points whose `t_seconds` lies in `[from, to)`.
/// `level` is non-decreasing in `t_seconds`, so this is two binary
/// searches.
fn window_count(level: &SampleSeq, from: f64, to: f64) -> usize {
    partition_by_t(level, to) - partition_by_t(level, from)
}

/// Slice `level` to `[from, to)`, widened by two boundary points on each
/// side. The extra points give a line renderer a segment running off each
/// range edge, so a consumer drawing the series doesn't go blank or end a
/// bin early at the range boundary (see [`SignalCacheStore::slice`]). The
/// chosen level holds `O(max_points)` points in the window, so this
/// materializes a bounded run out of the mmap'd sequence.
fn window_slice(level: &SampleSeq, from: f64, to: f64) -> Vec<SamplePoint> {
    let lo = partition_by_t(level, from);
    let hi = partition_by_t(level, to);
    // Widen by two boundary points each side, but never below the level's
    // low-water mark — a slot under it has been front-trimmed.
    let lo_inclusive = lo.saturating_sub(2).max(level.first_slot());
    let hi_inclusive = std::cmp::min(level.len(), hi.saturating_add(2));
    (lo_inclusive..hi_inclusive)
        .map(|k| {
            let (t_seconds, value) = level.get(k);
            SamplePoint { t_seconds, value }
        })
        .collect()
}

/// Cache key — one bucket per cached series, and the place a series'
/// **decode provenance** is recorded.
///
/// A *DBC-backed* series is one bucket per `(bus, message, signal)`
/// triple, so the same arbitration id on two different buses (with
/// different DBC scopes) decodes into two independent series. It always
/// names a bus: a decoded value has exactly one definition, on one bus
/// ([ADR 0054](../../../docs/adr/0054-a-decoded-value-has-one-definition.md)),
/// and bus assignment is what admits a database to decode at all — no
/// assignment can contain "no bus". [`SignalKey::dbc`] therefore takes
/// the bus by value, so a series that names none has no key and
/// resolves nothing rather than quietly taking every frame.
///
/// A *file-backed* series has no bus and no message — nothing on the
/// wire carries it and no DBC decodes it — so `slot` carries the source
/// file's signal-channel-group index instead of a message id and
/// `extended` is meaningless. Provenance is part of the key rather than
/// a field beside it because the two namespaces must not alias: a group
/// index and a message id are unrelated numbers that would otherwise
/// collide.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
struct SignalKey {
    /// DBC-backed: the bus the series decodes from, always present.
    /// File-backed and math: `None` — nothing on the wire carries the
    /// series, so it has no bus to name.
    bus_id: Option<String>,
    /// DBC-backed: the message id. File-backed: the source file's
    /// signal-channel-group index. Math: zero, and meaningless.
    slot: u32,
    /// DBC-backed: whether `slot` is a 29-bit extended id. Always
    /// `false` otherwise.
    extended: bool,
    /// The signal name — or, for a math series, the definition's stable
    /// id, which is what makes it unique.
    signal: String,
    origin: SignalOrigin,
}

/// Where a cached series' samples come from — its **decode
/// provenance**, and the one thing that decides its fill.
///
/// Part of the key rather than a field beside it because the three
/// namespaces must not alias: a channel-group index, a message id and a
/// definition id are unrelated identifiers that would otherwise
/// collide. The frontend spells the same distinction in the series
/// key's flag slot, `s|x|f|m` (`plotData.ts`'s `signalKey`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
enum SignalOrigin {
    /// Decoded from the frames of a `(message, bus)`, incrementally,
    /// for as long as frames keep arriving.
    Dbc,
    /// Imported from a capture file as an already-decoded value series,
    /// filled once and complete forever.
    File,
    /// Computed from other series by a math definition
    /// ([`crate::math_signals`]), filled incrementally from its
    /// operands' level-0 samples.
    Math,
    /// A bus's **error series**: one sample per error frame on the bus,
    /// carrying the running count of error frames on that bus so far.
    /// Filled incrementally from the frames like a decoded series, but
    /// no DBC decodes it — an error frame has no payload — and no signal
    /// catalog lists it ([`BUS_ERROR_SIGNAL`]).
    BusErrors,
}

impl SignalKey {
    /// The key of a DBC-backed series on `bus_id`.
    ///
    /// The bus is **not** optional here, which is what makes the
    /// any-bus series unrepresentable: it is the one shape whose
    /// samples could mix two buses, and so the one shape that could
    /// break the non-decreasing `t_seconds` order [`partition_by_t`]
    /// searches. `SignalKey::bus_id` stays an `Option` all the same,
    /// because a *file-backed* series genuinely has none.
    fn dbc(bus_id: String, message_id: u32, extended: bool, signal: String) -> Self {
        Self {
            bus_id: Some(bus_id),
            slot: message_id,
            extended,
            signal,
            origin: SignalOrigin::Dbc,
        }
    }

    /// The key of a file-backed series in signal channel group `group`.
    fn file(group: u32, signal: String) -> Self {
        Self {
            bus_id: None,
            slot: group,
            extended: false,
            signal,
            origin: SignalOrigin::File,
        }
    }

    /// The key of the math series definition `id` computes.
    fn math(id: String) -> Self {
        Self {
            bus_id: None,
            slot: 0,
            extended: false,
            signal: id,
            origin: SignalOrigin::Math,
        }
    }

    /// The key of `bus_id`'s error series. Like a decoded series it
    /// always names its bus — one bus's frames arrive in order, so the
    /// series stays non-decreasing in time ([`partition_by_t`]) — and
    /// its signal name is the fixed [`BUS_ERROR_SIGNAL`].
    fn bus_errors(bus_id: String) -> Self {
        Self {
            bus_id: Some(bus_id),
            slot: 0,
            extended: false,
            signal: BUS_ERROR_SIGNAL.to_string(),
            origin: SignalOrigin::BusErrors,
        }
    }

    /// Whether this series is imported rather than decoded.
    fn is_file_backed(&self) -> bool {
        self.origin == SignalOrigin::File
    }

    /// Whether this series is computed rather than decoded.
    fn is_math(&self) -> bool {
        self.origin == SignalOrigin::Math
    }

    /// Whether frames decode this series against a DBC.
    fn is_dbc(&self) -> bool {
        self.origin == SignalOrigin::Dbc
    }

    /// Whether this is a bus's error series.
    fn is_bus_errors(&self) -> bool {
        self.origin == SignalOrigin::BusErrors
    }

    /// Where a catch-up reads this series' frames from — `None` for a
    /// series no frame fills (file-backed, math). This is the question
    /// every path that scans the trace store asks.
    fn scan_unit(&self) -> Option<ScanUnit> {
        match self.origin {
            SignalOrigin::Dbc => Some(ScanUnit::Message {
                message_id: self.slot,
                extended: self.extended,
            }),
            // A bus's error series is filled by the episode reports,
            // never by the frames (ADR 0060).
            SignalOrigin::BusErrors | SignalOrigin::File | SignalOrigin::Math => None,
        }
    }

    /// The math definition this key names, or `None` when it names a
    /// signal rather than a math series.
    fn math_id(&self) -> Option<&str> {
        self.is_math().then_some(self.signal.as_str())
    }
}

/// Segment files one periodic [`SignalCacheStore::persist`] may wait on
/// the device for **while frames are arriving**. Sealing is bursty —
/// signals sharing a bus rate cross a segment boundary on the same tick —
/// and each wait is a device barrier that everything else on the volume
/// queues behind, so an unbounded tick lands as one long stall in the
/// middle of a live capture. Two keeps a tick inside the band the raw
/// store's own periodic flush already occupies (ADR 0031's `flush_ms`,
/// ~4 ms mean / ~10 ms max), and the sealed segments it defers cannot
/// change while they wait.
const LIVE_FLUSH_BUDGET: usize = 2;

/// The same budget once **nothing is arriving** — a stopped capture, a
/// finished import, a restored session being plotted. There is no
/// receive cadence left to disturb, so the only reason to hold back is
/// gone, and the backlog a rebuild just created is worth draining before
/// the user quits rather than making them wait for it then.
const IDLE_FLUSH_BUDGET: usize = 64;

/// How much of a pyramid a [`SignalCacheStore::persist`] waits on the
/// device for (ADR 0047).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Harden {
    /// Up to `budget` segments that have come to rest — the periodic
    /// cadence. A sealed segment's pages can never be dirtied again, so
    /// each file is waited on exactly once ever, and a live capture's hot
    /// tail is left alone instead of being re-flushed on every tick. The
    /// caller sets the budget because the caller is what knows whether
    /// there is a receive cadence to protect: [`Harden::live_budget`] /
    /// [`Harden::idle_budget`].
    Sealed { budget: usize },
    /// Every page, hot tails included — the shutdown path. Bounded by
    /// what the cadence left behind.
    All,
}

impl Harden {
    /// The periodic flavour for a tick during which frames arrived.
    pub fn live_budget() -> Self {
        Self::Sealed {
            budget: LIVE_FLUSH_BUDGET,
        }
    }

    /// The periodic flavour for a tick during which none did.
    pub fn idle_budget() -> Self {
        Self::Sealed {
            budget: IDLE_FLUSH_BUDGET,
        }
    }
}

/// A stable, filesystem-safe file-name base for a signal's pyramid levels:
/// `sig.{s|e|f|m|b}{id:08x}.{hash:016x}`. The id and provenance are encoded
/// literally (debuggable); the variable-length bus/signal text is folded
/// into an FNV-1a hash so the name is bounded and contains no path-hostile
/// characters. Deterministic in the key, so the same signal always maps to
/// the same files within a session.
fn key_prefix(key: &SignalKey) -> String {
    // FNV-1a over a canonical encoding of the whole key, separators
    // included so `(Some("a"), "b")` and `(Some("ab"), "")` can't alias.
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    let mut mix = |bytes: &[u8]| {
        for &b in bytes {
            h ^= u64::from(b);
            h = h.wrapping_mul(0x0000_0100_0000_01b3);
        }
    };
    mix(key.bus_id.as_deref().unwrap_or("").as_bytes());
    mix(&[0]);
    mix(&key.slot.to_le_bytes());
    // Provenance is mixed as its own discriminant byte, not as a flag
    // beside `extended`: four origins do not fit in a bool, and two
    // series of different provenance must not be able to hash alike.
    let (discriminant, kind) = match (key.origin, key.extended) {
        (SignalOrigin::File, _) => (2u8, 'f'),
        (SignalOrigin::Math, _) => (3, 'm'),
        (SignalOrigin::BusErrors, _) => (4, 'b'),
        (SignalOrigin::Dbc, true) => (1, 'e'),
        (SignalOrigin::Dbc, false) => (0, 's'),
    };
    mix(&[u8::from(key.extended), discriminant]);
    mix(key.signal.as_bytes());
    let slot = key.slot;
    format!("sig.{kind}{slot:08x}.{h:016x}")
}

/// The scratch subdirectory the per-signal decimation pyramids spill into
/// (ADR 0002 DS-5/DS-7). Named here because this module owns the pyramid
/// files; the host roots the cache at `<scratch>/`[`PYRAMID_SUBDIR`] and the
/// scratch-footprint diagnostic identifies the pyramid family by it.
pub const PYRAMID_SUBDIR: &str = "signals";

/// On-disk `(bytes, files, deepest-pyramid-level-count)` of the pyramid
/// scratch under `dir` (the [`PYRAMID_SUBDIR`] tree). The depth is parsed
/// from this module's own `….l{n}.{seg}` level-file naming, so the
/// scratch-footprint diagnostic (ADR 0002 DS-8) doesn't reverse-engineer
/// it. Best-effort: an unreadable entry counts zero.
#[must_use]
pub fn pyramid_scratch_usage(dir: &Path) -> (u64, u64, u64) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return (0, 0, 0);
    };
    let (mut bytes, mut files, mut depth) = (0, 0, 0);
    for entry in entries.flatten() {
        let Ok(m) = entry.metadata() else { continue };
        if m.is_dir() {
            let (b, f, d) = pyramid_scratch_usage(&entry.path());
            bytes += b;
            files += f;
            depth = depth.max(d);
        } else {
            bytes += m.len();
            files += 1;
            if let Some(level) = pyramid_level(&entry.file_name().to_string_lossy()) {
                depth = depth.max(level + 1);
            }
        }
    }
    (bytes, files, depth)
}

/// The level index `n` in a pyramid segment file name `….l{n}.{seg}`
/// (`{base}.l0.0000`, `{base}.l2.0003`, …), or `None` if it doesn't match.
/// The `.l{n}` suffix is appended by this module when it grows a pyramid
/// level, so the parse lives beside the naming it inverts.
fn pyramid_level(name: &str) -> Option<u64> {
    let after = &name[name.rfind(".l")? + 2..];
    let digits: String = after.chars().take_while(char::is_ascii_digit).collect();
    if digits.is_empty() {
        return None;
    }
    digits.parse().ok()
}

/// Remove every file directly under `dir` (the pyramid scratch). Called
/// after the mappings have been dropped, so Windows allows the removal.
/// Best-effort: a missing dir or an unremovable file is ignored — the
/// pyramid is derived state that rebuilds regardless.
fn wipe_dir(dir: &Path) {
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

/// Remove one series' level files — every entry under `dir` whose name
/// starts with its [`key_prefix`]. Call only after that series' mappings
/// have been dropped. Best-effort, like [`wipe_dir`].
fn wipe_prefix(dir: &Path, base: &str) {
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            if entry.file_name().to_string_lossy().starts_with(base) {
                let _ = std::fs::remove_file(entry.path());
            }
        }
    }
}

/// Rename every level file under `dir` from one file-name base to
/// another — how a pyramid moves between the live name
/// ([`key_prefix`]) and a parked one ([`parked_base`]) without a byte of
/// it being copied.
///
/// Call only once the pyramid's mappings have been dropped: on Windows a
/// mapped file cannot be renamed. Returns whether anything moved; `false`
/// means the caller's assumption about what is on disk was wrong, and
/// the caller wipes rather than record a pool entry that maps nothing.
fn rename_prefix(dir: &Path, from: &str, to: &str) -> bool {
    let mut moved = false;
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            let Some(rest) = name.strip_prefix(from) else {
                continue;
            };
            if std::fs::rename(entry.path(), dir.join(format!("{to}{rest}"))).is_ok() {
                moved = true;
            }
        }
    }
    moved
}

/// [`wipe_dir`], but leaving the level files whose name starts with one
/// of `keep` (and the manifest itself) where they are. This is what lets
/// a DBC-set change drop the live *decoded* state without touching a
/// staged set's files — pre-empting its own validity check — the
/// file-backed series a DBC change has no bearing on, or the retention
/// pool's parked pyramids. See [`SignalCacheStore::invalidate_dbcs`].
fn wipe_dir_except(dir: &Path, keep: &[String]) {
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if name == MANIFEST_FILE || keep.iter().any(|k| name.starts_with(k.as_str())) {
                continue;
            }
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

/// File in the pyramid scratch describing what is persisted there and what
/// it is only valid against ([`PyramidManifest`]).
const MANIFEST_FILE: &str = "pyramids.json";

/// What a persisted pyramid set is provably a pyramid *of*, **for the
/// whole set**: the two facts that say whether the frames underneath it
/// are the same frames. A mismatch in either means no pyramid on disk
/// describes anything this session holds, so the set is discarded whole
/// (ADR 0047).
///
/// - **`capture_id`** — capture identity. Minted whenever a capture starts
///   (`TraceStore::write_scratch_identity`, beside the project identity
///   that already gates the raw reload, ADR 0002 DS-7) and recorded in the
///   scratch, so it survives a relaunch of the *same* capture and differs
///   for any other. Frame indices, and therefore the pyramid's decode
///   cursor, are only meaningful within one capture.
/// - **`low_water`** — the raw store's windowed-ring eviction mark (ADR
///   0002 DS-8). The pyramid is front-trimmed to follow it, so a pyramid
///   trimmed to one mark does not describe a capture retained to another.
///
/// What a pyramid was *decoded with* is **not** here: that is a per-signal
/// fact, carried by each `PersistedSignal`'s encoding fingerprint
/// ([`crate::signal_fingerprint`]) and judged row by row on restore. A
/// whole-set DBC stamp used to sit beside these two and discard every
/// pyramid whenever any database's file metadata moved — a copy, a
/// checkout, a backup tool rewriting a modification time — for decodes
/// that had not changed by a bit.
#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
pub struct PyramidValidity {
    /// Identity of the capture the pyramids were decoded from.
    pub capture_id: String,
    /// Raw-store windowed-ring low-water mark they were trimmed to.
    pub low_water: u64,
}

/// What a [`SignalCacheStore::restore`] did with the set it was offered:
/// how many pyramids came back off disk, and how many the session now owes
/// a rebuild of. The two together are the restore's reuse — the fact the
/// launch log reports, and the phase-1 half of ADR 0047's
/// "saving time or wasting disk" accounting.
///
/// `rebuilt` counts only DBC-backed rows: they are the ones a decode can
/// reproduce. A file-backed row that is not reopened is simply gone (its
/// capture is), and nothing will rebuild it.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct RestoreOutcome {
    /// Signals whose persisted pyramid was adopted, both provenances —
    /// `revived` included, since a revival is a reopen that happened to
    /// come out of the retention pool.
    pub reopened: usize,
    /// DBC-backed signals whose pyramid was discarded, to be decoded again
    /// from the raw frames on the next serve.
    pub rebuilt: usize,
    /// Of `reopened`, how many came back out of the **retention pool** —
    /// a definition that had disappeared and returned unchanged. The
    /// pool's payoff, and the only number that says whether keeping the
    /// bytes was worth it.
    pub revived: usize,
    /// Bytes of samples the reopened pyramids hold — the decoding this
    /// restore did *not* have to pay for.
    pub reused_bytes: u64,
    /// Bytes of samples the discarded rows held — the decoding it will
    /// pay for, one plotted signal at a time. A parked row counts here
    /// too: its samples are kept for a later session, not served to this
    /// one.
    pub rebuilt_bytes: u64,
}

/// What the pyramid cache is doing with the disk it holds, right now —
/// the ongoing half of ADR 0047's "are we saving time or wasting disk"
/// accounting, surfaced through the health sample.
///
/// [`RestoreOutcome`] answers the question for one launch; this answers
/// it for a session as it runs.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct CacheUsage {
    /// Signals with a live pyramid.
    pub live: usize,
    /// Of them, how many this session has never served anything out of.
    pub unread: usize,
    /// Bytes those unread pyramids hold — disk that has not earned its
    /// keep.
    pub unread_bytes: u64,
    /// Pyramids parked in the retention pool, and their bytes.
    pub retained: usize,
    pub retained_bytes: u64,
    /// The pool's byte bound, so a reader can tell a pool that is idling
    /// from one that is thrashing against its budget.
    pub retention_cap_bytes: u64,
    /// Session-lifetime pool outcomes: pyramids handed back to a
    /// returning definition, and pyramids the bound gave up on.
    pub revivals: u64,
    pub evictions: u64,
}

/// One persisted pyramid level: the two numbers [`SampleSeq::reopen`]
/// needs, plus this level's fold cursor into the level above.
#[derive(Serialize, Deserialize)]
struct PersistedLevel {
    len: u64,
    first_slot: u64,
    folded: u64,
}

/// One persisted signal: its cache key, its decode cursor and all-time
/// extent, and its levels. The samples themselves stay in the mmap'd level
/// files — this only says how to find and interpret them.
#[derive(Serialize, Deserialize)]
struct PersistedSignal {
    bus_id: Option<String>,
    /// The message id of a DBC-backed series; the source file's signal
    /// channel group index when `file` is set.
    message_id: u32,
    extended: bool,
    signal: String,
    /// Present only for a file-backed series. `#[serde(default)]` so a
    /// manifest written before file-backed signals existed still reads,
    /// as the DBC-backed set it describes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    file: Option<FileSignalInfo>,
    /// Set for a bus's error series ([`SignalOrigin::BusErrors`]).
    /// `#[serde(default)]` so a manifest written before the series
    /// existed still reads, as the set it describes.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    bus_errors: bool,
    /// A bus's error series' reported episodes — what the series alone
    /// cannot say about each: its kinds, directions and counters
    /// ([`ReportedEpisode`]). `#[serde(default)]` so a manifest written
    /// before they were kept still reads, as the series alone.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    reported: Vec<ReportedEpisode>,
    /// Fingerprint of the encoding these samples were decoded under
    /// ([`crate::signal_fingerprint`]) — for a DBC-backed row the
    /// definition that decoded it, for a file-backed one the source it
    /// was imported from. This is what
    /// [`SignalCacheStore::restore`] judges the row by, alone.
    ///
    /// `#[serde(default)]` so a manifest written before fingerprints
    /// existed still reads. Such a DBC-backed row cannot be judged — the
    /// model it was decoded against is not in the row — so it rebuilds; a
    /// file-backed one is judged by its own fields either way, so the
    /// absence costs it nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    encoding: Option<String>,
    next_index: u64,
    extent: Option<[f64; 2]>,
    levels: Vec<PersistedLevel>,
}

impl PersistedSignal {
    /// Bytes of samples this row's levels hold, from the two numbers the
    /// row carries per level — the same figure [`SignalCache::bytes`]
    /// reports for a mapped pyramid, for one nothing has mapped.
    fn bytes(&self) -> u64 {
        self.levels
            .iter()
            .map(|l| l.len.saturating_sub(l.first_slot))
            .sum::<u64>()
            * SAMPLE_ENTRY_BYTES as u64
    }

    /// The fingerprint the model `dbcs` would stamp this frame-filled row
    /// with now — what [`SignalCacheStore::restore`] compares the row's
    /// own against. A DBC-backed row answers to the definition that would
    /// decode it; a bus's error series to its bus and the rule that
    /// builds it, which no DBC moves. `None` for an error series naming
    /// no bus, which no fingerprint can vouch for.
    fn encoding_now(&self, dbcs: &DecodeModel<'_>) -> Option<String> {
        if self.bus_errors {
            return self.bus_id.as_deref().map(signal_fingerprint::bus_errors);
        }
        Some(signal_fingerprint::dbc_encoding(
            dbcs,
            self.bus_id.as_deref(),
            self.message_id,
            self.extended,
            &self.signal,
        ))
    }

    /// The cache key this row restores into, or `None` for a DBC-backed
    /// row that names no bus — a series written before bus assignment
    /// governed decode, which resolves nothing now and so has no bucket
    /// to come back to ([`SignalKey::dbc`]). [`SignalCacheStore::restore`]
    /// drops such a row rather than offering it, so the rows the rest of
    /// the module handles all answer `Some`.
    fn key(&self) -> Option<SignalKey> {
        match &self.file {
            Some(f) => Some(SignalKey::file(f.group, self.signal.clone())),
            None if self.bus_errors => Some(SignalKey::bus_errors(self.bus_id.clone()?)),
            None => Some(SignalKey::dbc(
                self.bus_id.clone()?,
                self.message_id,
                self.extended,
                self.signal.clone(),
            )),
        }
    }
}

/// Map every level of every signal in `manifest` back, in **one** batched
/// parallel open ([`SampleSeq::reopen_many`]). Mapping a segment file is
/// latency-bound, and a restore is thousands of them across dozens of
/// pyramids — opening them a level at a time runs the parallel open at a
/// width of about four and turns the restore into the slow half of a
/// launch. `None` if any run doesn't answer to its manifest row.
fn reopen_set(root: &Path, signals: &[PersistedSignal]) -> Option<Vec<(SignalKey, SignalCache)>> {
    map_set(root, signals, plan_set(signals)?, &|_| {})
}

/// What [`reopen_set`] will map: each signal's key and file prefix, how
/// many level runs it has, and every run.
struct SetPlan {
    keys: Vec<(SignalKey, String)>,
    per_signal: Vec<usize>,
    runs: Vec<(String, usize, usize)>,
}

impl SetPlan {
    /// Segment files mapping this set opens — the restore's progress total.
    fn files(&self) -> usize {
        self.runs
            .iter()
            .map(|(_, len, first)| SampleSeq::reopen_file_count(*len, *first))
            .sum()
    }
}

/// The first half of [`reopen_set`], without touching the disk. `None`
/// if a row doesn't plan.
fn plan_set(signals: &[PersistedSignal]) -> Option<SetPlan> {
    let keys: Vec<(SignalKey, String)> = signals
        .iter()
        .map(|s| {
            let key = s.key()?;
            let base = key_prefix(&key);
            Some((key, base))
        })
        .collect::<Option<_>>()?;
    let mut runs = Vec::new();
    let mut per_signal = Vec::with_capacity(signals.len());
    for (s, (_, base)) in signals.iter().zip(&keys) {
        let levels = SignalCache::reopen_runs(base, s)?;
        per_signal.push(levels.len());
        runs.extend(levels);
    }
    Some(SetPlan {
        keys,
        per_signal,
        runs,
    })
}

/// The second half of [`reopen_set`]: map `plan`'s files in one batched
/// open, `on_file` seeing the running count (see
/// [`SampleSeq::reopen_many_reporting`]).
fn map_set(
    root: &Path,
    signals: &[PersistedSignal],
    plan: SetPlan,
    on_file: &(dyn Fn(usize) + Sync),
) -> Option<Vec<(SignalKey, SignalCache)>> {
    if signals.is_empty() {
        return Some(Vec::new());
    }
    let SetPlan {
        keys,
        per_signal,
        runs,
    } = plan;
    let mut mapped = SampleSeq::reopen_many_reporting(root, &runs, on_file)
        .ok()
        .flatten()?
        .into_iter();
    Some(
        signals
            .iter()
            .zip(keys)
            .zip(per_signal)
            .map(|((s, (key, base)), n)| {
                let levels = mapped.by_ref().take(n).collect();
                (key, SignalCache::from_levels(root, &base, s, levels))
            })
            .collect(),
    )
}

/// [`MANIFEST_FILE`]'s contents: the validity key the whole set is reusable
/// against, and one row per cached signal. Small (bounded by the number of
/// plotted signals × pyramid depth, plus each bus error series' reported
/// episodes — about 150 bytes each, at most one per second of capture),
/// rewritten whole whenever the pyramids have moved.
#[derive(Serialize, Deserialize)]
struct PyramidManifest {
    validity: PyramidValidity,
    signals: Vec<PersistedSignal>,
    /// The retention pool, oldest park first ([`RetainedPyramid`]).
    /// `#[serde(default)]` so a manifest written before the pool existed
    /// still reads, as a set with nothing parked.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    retained: Vec<RetainedPyramid>,
}

/// One pyramid **parked**: no live cache references it, but it is kept
/// against the definition coming back (ADR 0047).
///
/// The level files are not deleted, they are *renamed* — a parked
/// pyramid must not sit under the file-name base a rebuild of the same
/// signal would append into. `base` is where they went, and a revival
/// renames them back before mapping them.
///
/// The pool is DBC-backed by construction: a file-backed series is never
/// unreferenced by a model change (no DBC bears on it), and nothing but
/// a capture change — which discards the pool whole — can take one away.
#[derive(Serialize, Deserialize)]
struct RetainedPyramid {
    /// File-name base the level files were renamed to when parked.
    base: String,
    /// The manifest row, carrying the fingerprint a revival is judged by.
    signal: PersistedSignal,
    /// Bytes of samples it holds, against the pool's byte bound. Recorded
    /// rather than recomputed so the bound is charged what was measured
    /// when the pyramid was still mapped.
    bytes: u64,
}

/// The retention pool's byte bound when `settings.json` does not say
/// otherwise (`pyramid_retention_bytes`): **16 GiB**.
///
/// The unit of parking is not one signal but a whole session's worth of
/// them — unloading a DBC unreferences every pyramid it decoded at once —
/// and a full session's pyramid set runs to ~1.6 GB on the reference
/// workload. A default that holds only one such set would evict the
/// previous one every time a set is parked, which is the case the pool
/// exists for. Sixteen holds several, so unloading a database, working,
/// and loading it back still finds its samples.
///
/// Zero is a legal value and means "park nothing": every unreferenced
/// pyramid is deleted, which is what this cache did before the pool.
pub const DEFAULT_RETENTION_BYTES: u64 = 16 * 1024 * 1024 * 1024;

/// Prefix of a parked pyramid's file-name base. Distinct from the live
/// [`key_prefix`] naming (`sig.…`), so a rebuild of a parked signal opens
/// empty files rather than appending into the samples that were kept.
const PARK_PREFIX: &str = "park.";

/// Where a parked pyramid's level files go: `park.{seq}.{live base}`.
///
/// The sequence number keeps two parks of the *same* signal apart — a
/// definition that changed twice leaves two candidates, and either may be
/// the one that comes back — and it makes the name unique without the
/// pool having to search for a free one. The live base is kept inside it
/// so the files are still identifiable by eye, and so the
/// scratch-footprint walk's `….l{n}.{seg}` parse still finds the level.
fn parked_base(seq: u64, live_base: &str) -> String {
    format!("{PARK_PREFIX}{seq:08x}.{live_base}")
}

/// The serial in a [`parked_base`], so a restored pool can carry on
/// minting names above the ones the prior session used. `None` for a
/// base this module did not write.
fn parked_seq(base: &str) -> Option<u64> {
    let rest = base.strip_prefix(PARK_PREFIX)?;
    u64::from_str_radix(rest.split('.').next()?, 16).ok()
}

/// How many level-0 samples of one operand a single math fold round
/// reads.
///
/// The math fill runs under the cache lock — it reads its operands'
/// pyramids and appends to its own, and both live in the same map — so
/// what bounds the lock hold is what bounds one round (ADR 0048). At
/// this chunk a round's work is a few hundred microseconds of
/// arithmetic over a couple of hundred kilobytes, which is the band the
/// decode path's own chunk already occupies.
const MATH_CHUNK_SAMPLES: usize = 16_384;

/// How deep a chain of math-on-math a fingerprint follows before it
/// gives up.
///
/// A cycle is refused when a definition is written
/// ([`crate::math_signals::MathRegistry`]), so this can only be reached
/// by a project file someone edited by hand. It bounds the recursion
/// rather than trusting that guarantee, because the cost of being wrong
/// is a stack overflow inside a serve.
const MATH_MAX_DEPTH: usize = 32;

/// What a math series' fill has consumed of its operands, and what its
/// kernel carries between rounds.
///
/// The fill is **incremental**, like the decode path and unlike the
/// file-backed one: a math series over a live capture grows as its
/// operands do, so each round reads only the operand samples that have
/// arrived since the last and appends only the output rows they
/// produce. That is what makes the state here necessary — an
/// exponential filter's running output, an integrator's accumulator and
/// a trailing window's running sums all have to survive from one round
/// to the next, or the series would restart on every serve.
struct MathFill {
    /// The operand series this fill reads, in the definition's resolved
    /// order. Fixed for the life of the cache: a membership change
    /// moves the fingerprint, which parks this pyramid and mints a new
    /// one (ADR 0047).
    operands: Vec<SignalKey>,
    /// Each operand's effective affine, index-parallel with
    /// [`Self::operands`] — filtered alongside them, so an operand
    /// reference that names no cache takes its factor out with it.
    /// Fixed for the life of the cache for the same reason: a changed
    /// factor moves the fingerprint.
    affines: Vec<crate::units::Affine>,
    /// The level-0 slot each operand has been read through — an
    /// **absolute** slot index, so it stays valid across the front
    /// trimming eviction does.
    cursors: Vec<usize>,
    /// Each operand's last value, held between rounds — the state
    /// [`math_kernels::merge_hold`] carries.
    held: Vec<Option<f64>>,
    carry: MathCarry,
    /// True while the operands hold samples this fill has not consumed.
    /// A serve over a math series is incomplete while this is set, even
    /// when every operand has itself caught up (ADR 0049).
    pending: bool,
    /// This series is a **constant the user authored** — an `hline`, or
    /// a `statistic` over the capture — rather than a series sampled
    /// over time.
    ///
    /// It decides two things, both of which a constant needs to draw as
    /// the one line it is (ADR 0026).
    ///
    /// **What the series holds.** A round returns the whole line and
    /// *replaces* what is there ([`SignalCache::rewrite`]). A capture
    /// reaches a serve in pieces, so a statistic's answer over what has
    /// decoded moves round to round; appending would leave the partial
    /// answers under the line as a staircase.
    ///
    /// **How it is styled.** Two points spanning the capture is exactly
    /// the shape ADR 0026's first rule dashes on both wings, as a
    /// horizontal line held past its own data. The ruling for this
    /// provenance runs the other way — a user-authored constant *is*
    /// the data, and holding it across the axis is what it means — so
    /// [`SignalCache::extrapolated_spans`] reports none and it draws
    /// solid.
    constant: bool,
}

/// The cache key an operand reference names, or `None` for a DBC-backed
/// reference that names no bus — which resolves nothing, the same way a
/// busless query does ([`CacheQuery::key`]).
fn operand_key(reference: &MathOperandRef) -> Option<SignalKey> {
    if reference.math {
        Some(SignalKey::math(reference.signal_name.clone()))
    } else if reference.file_backed {
        Some(SignalKey::file(
            reference.message_id,
            reference.signal_name.clone(),
        ))
    } else {
        Some(SignalKey::dbc(
            reference.bus_id.clone()?,
            reference.message_id,
            reference.extended,
            reference.signal_name.clone(),
        ))
    }
}

/// Every math definition the batch's keys reach, **dependencies first**
/// — the order a fold must run in, since a series computed from another
/// has to read a level-0 series that is already up to date.
fn math_ids(keys: &[Option<SignalKey>], model: &MathModel) -> Vec<String> {
    if model.is_empty() {
        return Vec::new();
    }
    let named: Vec<String> = keys
        .iter()
        .flatten()
        .filter_map(|k| k.math_id().map(str::to_string))
        .collect();
    model.dependency_order(&named)
}

/// The operand keys of `ids` — what the decode pass has to catch up
/// before the fold can read them.
///
/// Math operands are in the list too, harmlessly: [`group_keys`] leaves
/// every non-DBC key out of the decode groups, and the fold covers them
/// itself, in dependency order.
fn math_operand_keys(ids: &[String], model: &MathModel) -> Vec<Option<SignalKey>> {
    ids.iter()
        .filter_map(|id| model.get(id))
        .flat_map(|resolved| resolved.operands.iter().map(operand_key))
        .collect()
}

/// The compositional fingerprint of math definition `id`
/// ([`signal_fingerprint::math_encoding`]): its function, its
/// parameters, its resolved operands, and each operand's own
/// fingerprint.
///
/// The recursion is what makes a change deep in a chain reach every
/// series above it. A file-backed operand's fingerprint comes from the
/// cache the import filled, because that is where its
/// [`FileSignalInfo`] is; an operand nothing has imported contributes
/// the empty stamp, which moves — correctly — once something has.
fn math_stamp(caches: &Caches, dbcs: &DecodeModel<'_>, id: &str, depth: usize) -> String {
    let Some(resolved) = dbcs.math().get(id) else {
        return String::new();
    };
    if depth >= MATH_MAX_DEPTH {
        return String::new();
    }
    let stamps: Vec<String> = resolved
        .operands
        .iter()
        .map(|reference| {
            if let Some(operand) = reference.math_id() {
                return math_stamp(caches, dbcs, operand, depth + 1);
            }
            if reference.file_backed {
                let key = SignalKey::file(reference.message_id, reference.signal_name.clone());
                return caches
                    .by_key
                    .get(&key)
                    .and_then(|c| c.file.as_ref())
                    .map_or_else(String::new, signal_fingerprint::file_source);
            }
            signal_fingerprint::dbc_encoding(
                dbcs,
                reference.bus_id.as_deref(),
                reference.message_id,
                reference.extended,
                &reference.signal_name,
            )
        })
        .collect();
    let borrowed: Vec<&str> = stamps.iter().map(String::as_str).collect();
    signal_fingerprint::math_encoding(resolved, &borrowed)
}

/// Create the cache for math definition `id` if it has none, and the
/// caches its fill will read.
///
/// A DBC-backed operand gets a cache here for the same reason a plotted
/// signal does — it is about to be decoded, and its fingerprint is
/// stamped against the set that will decode it. A file-backed operand
/// gets none: nothing decodes it, so an empty cache minted here could
/// only ever stay empty ([`ensure_caches`]).
fn ensure_math(caches: &mut Caches, dbcs: &DecodeModel<'_>, id: &str) {
    let Some(resolved) = dbcs.math().get(id) else {
        return;
    };
    let (operands, affines): (Vec<SignalKey>, Vec<crate::units::Affine>) = resolved
        .operands
        .iter()
        .enumerate()
        .filter_map(|(i, reference)| {
            let key = operand_key(reference)?;
            let affine = resolved
                .operand_affines
                .get(i)
                .copied()
                .unwrap_or(crate::units::Affine::IDENTITY);
            Some((key, affine))
        })
        .unzip();
    let root = caches.root.clone();
    for key in &operands {
        if !key.is_dbc() {
            continue;
        }
        caches.by_key.entry(key.clone()).or_insert_with(|| {
            let mut cache = SignalCache::new(&root, &key_prefix(key), None);
            cache.encoding = Some(signal_fingerprint::dbc_encoding(
                dbcs,
                key.bus_id.as_deref(),
                key.slot,
                key.extended,
                &key.signal,
            ));
            cache
        });
    }
    let key = SignalKey::math(id.to_string());
    if caches.by_key.contains_key(&key) {
        return;
    }
    // Stamped at creation, against the model that is about to compute
    // it — the rule a decoded series follows (ADR 0047), and what lets
    // a math pyramid built this session park rather than be discarded.
    let stamp = math_stamp(caches, dbcs, id, 0);
    let mut cache = SignalCache::new(&root, &key_prefix(&key), None);
    cache.math = Some(MathFill {
        cursors: vec![0; operands.len()],
        held: vec![None; operands.len()],
        operands,
        affines,
        carry: MathCarry::new(),
        // Nothing has been read yet, so a serve answering off this
        // cache before its first fold is answering off a prefix.
        pending: true,
        constant: matches!(
            resolved.definition.function,
            MathFunction::HLine { .. } | MathFunction::Statistic { .. }
        ),
    });
    cache.encoding = Some(stamp);
    caches.by_key.insert(key, cache);
}

/// One operand's contribution to a fold round: the samples it has that
/// the fill has not read, capped at [`MATH_CHUNK_SAMPLES`], plus the
/// newest time the operand has ever produced.
struct OperandChunk {
    samples: Vec<SamplePoint>,
    /// The operand's newest sample time, whether or not it is in
    /// `samples` — the watermark [`math_kernels::merge_hold`] needs to
    /// know how far a quiet operand has actually got.
    newest: Option<f64>,
    /// The slot `samples` starts at — the cursor clamped up to the
    /// level's first live slot, so an operand whose front has been
    /// evicted skips what is gone rather than reading past the map.
    read_from: usize,
    /// The slot the chunk read through.
    cursor: usize,
    /// Whether the operand still holds samples beyond `cursor`.
    more: bool,
    /// The operand's decode has scanned the whole store the serve read
    /// (or nothing will ever fill it — a file-backed series no import
    /// has minted). With `newest` still `None`, the operand is *absent*:
    /// the capture has never carried it, and the merge must not hold
    /// the set's other members for it ([`math_kernels::merge_hold`]).
    caught_up: bool,
}

/// Read one round's worth of each operand's unread level-0 samples.
///
/// The cursor is clamped up to the level's first live slot, so an
/// operand whose front has been evicted skips the samples that are gone
/// rather than reading past the end of the map.
fn read_operands(
    caches: &Caches,
    operands: &[SignalKey],
    cursors: &[usize],
    store_len: usize,
) -> Vec<OperandChunk> {
    operands
        .iter()
        .zip(cursors)
        .map(|(key, cursor)| {
            let Some(cache) = caches.by_key.get(key) else {
                // No cache at all: nothing decodes this operand, so
                // there is nothing to wait for. (A later import minting
                // one moves the definition's fingerprint, which parks
                // this pyramid and starts a fresh fill — so a stale
                // "absent" can't linger past the operand appearing.)
                return OperandChunk {
                    samples: Vec::new(),
                    newest: None,
                    read_from: *cursor,
                    cursor: *cursor,
                    more: false,
                    caught_up: true,
                };
            };
            let level = &cache.levels[0];
            let from = (*cursor).max(level.first_slot());
            let to = level.len().min(from.saturating_add(MATH_CHUNK_SAMPLES));
            let samples = (from..to)
                .map(|k| {
                    let (t_seconds, value) = level.get(k);
                    SamplePoint { t_seconds, value }
                })
                .collect();
            OperandChunk {
                samples,
                newest: cache.latest().map(|s| s.t_seconds),
                read_from: from,
                cursor: to.max(from),
                more: to < level.len(),
                // A file-backed cache is filled whole by its import,
                // never by a scan, so existing at all is caught up.
                caught_up: cache.file.is_some() || cache.next_index >= store_len,
            }
        })
        .collect()
}

/// One signal a batch of queries names: the cache key's fields,
/// borrowed. A plot panel asks about many at once, and the ones sharing
/// a `(message_id, extended)` are caught up in a single decode pass.
pub struct CacheQuery<'a> {
    /// Bus the series is scoped to. `None` on a DBC-backed query names
    /// no bus, which resolves nothing: bus assignment governs decode and
    /// no assignment can contain "no bus" (ADR 0054), so the query has
    /// no key and is answered empty. Always `None` for a file-backed
    /// signal, which has no bus.
    pub bus_id: Option<&'a str>,
    /// The message id, or — when `file_backed` — the source file's
    /// signal channel group index.
    pub message_id: u32,
    pub extended: bool,
    pub signal_name: &'a str,
    /// Names a **file-backed** signal rather than a DBC-backed one.
    /// A file-backed query only ever serves an entry the import already
    /// filled: nothing decodes such a signal, so there is no series to
    /// create on demand.
    pub file_backed: bool,
    /// Names a **math** signal ([`crate::math_signals`]), in which case
    /// `signal_name` is its definition's stable id and every other
    /// field is meaningless. Wins over `file_backed`, which the wire
    /// shape lets a caller set alongside it but nothing ever does.
    pub math: bool,
}

impl CacheQuery<'_> {
    /// The series this query names, or `None` when it names none: a
    /// DBC-backed query with no bus. Such a reference is kept — the
    /// signal mapping panel reports it and is where the user re-points
    /// it at a bus — but it resolves to no series here, so every serve
    /// answers it empty.
    fn key(&self) -> Option<SignalKey> {
        if self.math {
            Some(SignalKey::math(self.signal_name.to_string()))
        } else if self.file_backed {
            Some(SignalKey::file(
                self.message_id,
                self.signal_name.to_string(),
            ))
        } else {
            Some(SignalKey::dbc(
                self.bus_id?.to_owned(),
                self.message_id,
                self.extended,
                self.signal_name.to_string(),
            ))
        }
    }
}

/// Create a cache for every DBC-backed query that doesn't have one yet,
/// and return the queries' keys in request order (duplicates included —
/// the result of a batch is index-parallel with it, `None` where the
/// query names no series).
///
/// A **file-backed** query creates nothing: its series is filled once by
/// the import that read it ([`SignalCacheStore::fill_file_backed`]) and
/// there is no decode that could fill an empty one, so minting a cache
/// here would only leave an empty series in the store — and in the
/// manifest — for a signal this capture does not have.
///
/// A **busless DBC-backed** query creates nothing either, for the
/// mirror-image reason: nothing decodes it ([`CacheQuery::key`]), so a
/// cache minted for it could only ever stay empty.
fn ensure_caches(
    caches: &mut Caches,
    queries: &[CacheQuery<'_>],
    dbcs: &DecodeModel<'_>,
) -> Vec<Option<SignalKey>> {
    // A **math** query creates a cache, and so does every DBC-backed
    // operand its fill will read — the operands have to be decoding
    // before there is anything to compute from. Done first, and in
    // dependency order, so a series computed from another finds it.
    let named: Vec<Option<SignalKey>> = queries.iter().map(CacheQuery::key).collect();
    for id in math_ids(&named, dbcs.math()) {
        ensure_math(caches, dbcs, &id);
    }
    let Caches { root, by_key, .. } = caches;
    queries
        .iter()
        .map(|q| {
            let key = q.key()?;
            if key.is_dbc() {
                by_key.entry(key.clone()).or_insert_with(|| {
                    let mut cache = SignalCache::new(root, &key_prefix(&key), None);
                    // Stamped here, because here is where the samples
                    // start being decoded and `dbcs` is what will decode
                    // them (ADR 0047): a cache whose fingerprint is
                    // recorded only at the next manifest write cannot be
                    // judged before then, so a DBC-set change discards it
                    // instead of parking it — which is exactly the
                    // just-plotted signal a park is worth most for.
                    cache.encoding = Some(signal_fingerprint::dbc_encoding(
                        dbcs,
                        key.bus_id.as_deref(),
                        key.slot,
                        key.extended,
                        &key.signal,
                    ));
                    cache
                });
            }
            Some(key)
        })
        .collect()
}

/// The batch's frame-filled keys grouped by [`ScanUnit`] — the unit one
/// pass covers — with repeats collapsed, since a query asked twice is one
/// series and must be caught up once. File-backed and math keys are left
/// out: no frame fills them.
fn group_keys(keys: &[Option<SignalKey>]) -> HashMap<ScanUnit, Vec<&SignalKey>> {
    let mut seen: std::collections::HashSet<&SignalKey> = std::collections::HashSet::new();
    let mut groups: HashMap<ScanUnit, Vec<&SignalKey>> = HashMap::new();
    for key in keys.iter().flatten() {
        let Some(unit) = key.scan_unit() else {
            continue;
        };
        if seen.insert(key) {
            groups.entry(unit).or_default().push(key);
        }
    }
    groups
}

/// What stops one serve's catch-up (ADR 0049), charged between rounds of
/// scanning.
///
/// Production is a wall clock — the budget is *time*, not work, because a
/// chunk of a rare message decodes almost nothing and a work budget would
/// make such a rebuild take hundreds of round-trips (see
/// [`CATCH_UP_SERVE_BUDGET`]). `None` is the unbounded catch-up, i.e. a
/// budget longer than the clock can express.
///
/// A test may instead cap the **frames the scan materializes**, which is
/// the quantity the wall clock is measuring (fetching and decoding a frame
/// is what a chunk spends its time on) and is deterministic — so an
/// assertion about how far a serve gets doesn't race the machine.
enum ServeLimit {
    Deadline(Option<Instant>),
    #[cfg(test)]
    Frames(std::cell::Cell<usize>),
}

impl ServeLimit {
    /// Charge `frames` of scanning against the budget and report whether
    /// the serve has run out of it.
    fn spend(&self, frames: usize) -> bool {
        match self {
            Self::Deadline(deadline) => {
                let _ = frames;
                deadline.is_some_and(|d| Instant::now() >= d)
            }
            #[cfg(test)]
            Self::Frames(left) => {
                left.set(left.get().saturating_sub(frames));
                left.get() == 0
            }
        }
    }
}

/// Read one chunk of a [`ScanUnit`]'s frames out of the trace store — the
/// production form of [`scan_chunk`]'s `fetch` seam: a message's frames,
/// off the by-id index.
fn store_fetch(
    store: &TraceStore,
) -> impl Fn(ScanUnit, usize, usize) -> Vec<(usize, RawTraceFrame)> + '_ {
    |unit, from, to| {
        let ScanUnit::Message {
            message_id,
            extended,
        } = unit;
        store.matching_frames_indexed(message_id, extended, from, to)
    }
}

/// Process-wide collection of per-signal caches. The pyramid levels spill
/// to mmap'd files under `root` (a `signals/` subdir of the disk-spill
/// scratch), so the resident set stays bounded (ADR 0002 DS-5/DS-7).
pub struct SignalCacheStore {
    caches: Arc<Mutex<Caches>>,
    /// Single-flight gate for the unreferenced-file sweep
    /// ([`Self::sweep_unreferenced`]): one sweeper thread at a time, and
    /// a request that arrives while one is running is drained by it
    /// rather than starting a second.
    sweep: Arc<Mutex<SweepGate>>,
    /// How long one serve may catch up before it answers with a partial
    /// series ([`CATCH_UP_SERVE_BUDGET`]). A field rather than a constant
    /// read at the call site so a test can serve deterministically —
    /// either one chunk at a time or the whole capture in one call —
    /// instead of racing a wall clock.
    serve_budget: Duration,
}

/// Whether a sweeper thread is running, and whether one is owed.
#[derive(Default)]
struct SweepGate {
    running: bool,
    pending: bool,
}

/// The store's interior: where the pyramids spill, the live caches rooted
/// there, and the set a prior session left behind. One lock over all of
/// them, so re-rooting the store ([`SignalCacheStore::reroot`]) cannot
/// interleave with a cache being created under the root it is replacing.
struct Caches {
    root: PathBuf,
    by_key: HashMap<SignalKey, SignalCache>,
    /// Bumped whenever the whole set is replaced — [`SignalCacheStore::clear`],
    /// [`SignalCacheStore::invalidate_dbcs`], [`SignalCacheStore::reroot`],
    /// [`SignalCacheStore::restore`]. A catch-up decodes off this lock
    /// (ADR 0048), so it reads the generation when it plans a chunk and
    /// drops the chunk's samples if it no longer matches: they describe
    /// caches that no longer exist, and appending them to whatever took
    /// their key would mix two captures' samples into one pyramid.
    generation: u64,
    /// The pyramid set found under `root` at open, neither adopted nor
    /// rejected yet — the boot sequence loads the project's DBCs before it
    /// restores the capture, and the set can only be judged once both are
    /// known ([`SignalCacheStore::restore`]).
    staged: Option<PyramidManifest>,
    /// Whether the live caches have moved since the manifest was last
    /// written. Keeps the flush cadence from rewriting an unchanged
    /// manifest every tick for the life of a stopped session.
    dirty: bool,
    /// Set by [`SignalCacheStore::restore`] when a persisted set was
    /// **discarded** over a capture that came back: the samples it held
    /// have to be decoded again from frame zero, which is minutes on a
    /// large session and was previously silent. [`SignalCacheStore::
    /// rebuilding`] turns it into the fact the frontend announces, and
    /// clears it once the caches have caught up.
    rebuild_pending: bool,
    /// Bumped whenever a bus's episode list changes — an error folded in,
    /// a list started afresh at another gap, a trim. With `generation`
    /// (a whole-set replacement drops every list) it is
    /// [`SignalCacheStore::episodes_version`].
    episode_revision: u64,
    /// The **retention pool**: pyramids nothing references any more,
    /// kept against their definition returning. Oldest park first, which
    /// is the order [`evict_retained`] gives them up in.
    retained: Vec<RetainedPyramid>,
    /// Bytes `retained` holds, maintained with it rather than summed on
    /// demand — the bound is checked on every park.
    retained_bytes: u64,
    /// The pool's byte bound, from `settings.json`
    /// ([`SignalCacheStore::set_retention_cap`]).
    retention_cap: u64,
    /// Serial for [`parked_base`], so two parks never collide on a name.
    park_seq: u64,
    /// Session-lifetime pool outcomes, reported by
    /// [`SignalCacheStore::usage`].
    revivals: u64,
    evictions: u64,
}

/// Prepare `root` as a pyramid scratch: create it, and stage whatever a
/// prior session left there. Level files with no manifest to vouch for them
/// are wiped — nothing can establish what they decode, and a fresh cache
/// must not append into them.
fn open_root(root: PathBuf) -> Caches {
    let _ = std::fs::create_dir_all(&root);
    let staged = read_json::<PyramidManifest>(&root.join(MANIFEST_FILE));
    if staged.is_none() {
        wipe_dir(&root);
    }
    Caches {
        root,
        by_key: HashMap::new(),
        generation: 0,
        staged,
        dirty: false,
        rebuild_pending: false,
        episode_revision: 0,
        retained: Vec::new(),
        retained_bytes: 0,
        retention_cap: DEFAULT_RETENTION_BYTES,
        park_seq: 0,
        revivals: 0,
        evictions: 0,
    }
}

/// Move one pyramid into the retention pool: rename its level files out
/// of the way of a rebuild and record the row a revival is judged by.
///
/// Call only after the cache has been dropped — the files are mapped
/// until then. A row holding no samples is not worth a pool slot, and a
/// rename that moves nothing means the files are not what the row says,
/// so both wipe instead.
fn park(caches: &mut Caches, key: &SignalKey, row: PersistedSignal) {
    let live_base = key_prefix(key);
    let bytes = row.bytes();
    // A pyramid that is not parked leaves its level files where they
    // are. Nothing refers to them once the key is out of the map, so
    // they fall out of `keep_bases` and are taken by the caller's sweep
    // — which, for a DBC-set change, is the background
    // `sweep_unreferenced` (ADR 0048). Unlinking here instead would put
    // a directory walk per retired signal under the gesture that
    // retired it.
    if bytes == 0 || caches.retention_cap == 0 {
        return;
    }
    caches.park_seq += 1;
    let base = parked_base(caches.park_seq, &live_base);
    if !rename_prefix(&caches.root, &live_base, &base) {
        return;
    }
    caches.retained_bytes += bytes;
    caches.retained.push(RetainedPyramid {
        base,
        signal: row,
        bytes,
    });
}

/// Hand back every parked pyramid whose recorded fingerprint answers to
/// `dbcs` — the definition returned, so the samples are reusable exactly
/// as a restore would have found them reusable. Returns how many.
///
/// A key that is already live is left parked rather than revived: the
/// live cache is the current decode of that signal, and two pyramids
/// cannot share one key (or one set of level files).
fn revive_retained(caches: &mut Caches, dbcs: &DecodeModel<'_>) -> usize {
    let mut revived = 0;
    let mut i = 0;
    while i < caches.retained.len() {
        let entry = &caches.retained[i];
        let Some(key) = entry.signal.key() else {
            i += 1;
            continue;
        };
        let now = signal_fingerprint::dbc_encoding(
            dbcs,
            key.bus_id.as_deref(),
            key.slot,
            key.extended,
            &key.signal,
        );
        if caches.by_key.contains_key(&key)
            || entry.signal.encoding.as_deref() != Some(now.as_str())
        {
            i += 1;
            continue;
        }
        let entry = caches.retained.remove(i);
        caches.retained_bytes = caches.retained_bytes.saturating_sub(entry.bytes);
        let live_base = key_prefix(&key);
        if rename_prefix(&caches.root, &entry.base, &live_base) {
            if let Some(mapped) = reopen_set(&caches.root, std::slice::from_ref(&entry.signal)) {
                caches.by_key.extend(mapped);
                revived += 1;
                continue;
            }
            // The files did not answer to the row after all, and they now
            // sit under the live name where a rebuild would append into
            // them. Reject is always the safe direction (ADR 0047).
            wipe_prefix(&caches.root, &live_base);
        } else {
            wipe_prefix(&caches.root, &entry.base);
        }
    }
    caches.revivals += revived as u64;
    revived
}

/// Give up the oldest parks until the pool fits its byte bound, wiping
/// each one's level files. Returns how many went.
///
/// Oldest-first because the pool is a bet on a definition returning, and
/// the longer a park has gone unclaimed the worse that bet looks.
fn evict_retained(caches: &mut Caches) -> usize {
    let mut evicted = 0;
    while caches.retained_bytes > caches.retention_cap && !caches.retained.is_empty() {
        let entry = caches.retained.remove(0);
        caches.retained_bytes = caches.retained_bytes.saturating_sub(entry.bytes);
        wipe_prefix(&caches.root, &entry.base);
        evicted += 1;
    }
    caches.evictions += evicted as u64;
    evicted
}

/// Every file-name base the pyramid scratch must keep: the live caches',
/// and the retention pool's.
fn keep_bases(caches: &Caches) -> Vec<String> {
    caches
        .by_key
        .keys()
        .map(key_prefix)
        .chain(caches.retained.iter().map(|r| r.base.clone()))
        .collect()
}

/// [`keep_bases`] plus whatever a staged set claims — an unjudged
/// candidate's own files, which no sweep may take because the manifest
/// describing them is the only thing that says what they are.
fn keep_bases_with_staged(caches: &Caches) -> Vec<String> {
    let mut keep = keep_bases(caches);
    if let Some(manifest) = &caches.staged {
        keep.extend(
            manifest
                .signals
                .iter()
                .filter_map(|s| Some(key_prefix(&s.key()?))),
        );
        keep.extend(manifest.retained.iter().map(|r| r.base.clone()));
    }
    keep
}

/// How far the cold pyramid rebuild a restore forced (ADR 0047) has
/// got, and whether it is still running.
///
/// `decoded` / `total` are frames across the pyramids being rebuilt —
/// see [`SignalCacheStore::rebuild_progress`] for why frames and not
/// pyramids. `total` is zero while there is nothing yet to measure.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RebuildProgress {
    pub rebuilding: bool,
    pub decoded: u64,
    pub total: u64,
}

impl SignalCacheStore {
    /// Root the per-signal pyramids at `root`, staging any set a prior
    /// session persisted there for [`Self::restore`] to judge.
    pub fn new(root: impl AsRef<Path>) -> Self {
        Self::rooted(root, CATCH_UP_SERVE_BUDGET)
    }

    fn rooted(root: impl AsRef<Path>, serve_budget: Duration) -> Self {
        Self {
            caches: Arc::new(Mutex::new(open_root(root.as_ref().to_path_buf()))),
            sweep: Arc::new(Mutex::new(SweepGate::default())),
            serve_budget,
        }
    }

    /// A store whose serves catch up **exactly one chunk per message
    /// group** before answering, so a test can observe a partial serve
    /// and its convergence without depending on how fast the machine
    /// decodes.
    #[cfg(test)]
    pub(crate) fn new_chunk_at_a_time(root: impl AsRef<Path>) -> Self {
        Self::rooted(root, Duration::ZERO)
    }

    /// A store that catches up to the tip however long it takes, i.e. the
    /// pre-budget behaviour. For tests that assert on a *finished* series
    /// over a capture spanning several chunks; the bounded serve is what
    /// production does and is pinned on its own.
    #[cfg(test)]
    pub(crate) fn new_unbounded(root: impl AsRef<Path>) -> Self {
        Self::rooted(root, Duration::MAX)
    }

    /// Drop every cached series and wipe its files — call when the capture
    /// they decode is discarded (`clear_trace_store`, and every other start
    /// of a new capture): the frame indices and samples no longer
    /// correspond to anything, and neither does anything a prior session
    /// staged. Dropping the map unmaps the segments first, so the files can
    /// then be removed (Windows forbids removing a mapped file).
    pub fn clear(&self) {
        let mut caches = self.caches.lock().expect("signal cache mutex poisoned");
        caches.by_key = HashMap::new();
        caches.generation += 1;
        caches.staged = None;
        caches.dirty = false;
        // Nothing is left to rebuild, so a cold rebuild announced by a
        // restore stops being announced — this is the offramp's own
        // exit as much as the exit path's.
        caches.rebuild_pending = false;
        // The retention pool goes too. A parked pyramid is a pyramid of
        // the capture that is being discarded — capture identity is a
        // hard gate, and parking is not a way around it.
        caches.retained = Vec::new();
        caches.retained_bytes = 0;
        wipe_dir(&caches.root);
    }

    /// Bound the retention pool at `bytes`, giving up the oldest parks
    /// immediately if the new bound is below what is held (ADR 0047).
    /// `0` disables retention: an unreferenced pyramid is deleted, as it
    /// was before the pool existed.
    pub fn set_retention_cap(&self, bytes: u64) {
        let mut caches = self.caches.lock().expect("signal cache mutex poisoned");
        caches.retention_cap = bytes;
        if evict_retained(&mut caches) > 0 {
            caches.dirty = true;
        }
    }

    /// What this cache is doing with the disk it holds ([`CacheUsage`]) —
    /// the health sample's pyramid accounting.
    pub fn usage(&self) -> CacheUsage {
        let caches = self.caches.lock().expect("signal cache mutex poisoned");
        let unread: Vec<&SignalCache> = caches.by_key.values().filter(|c| !c.read).collect();
        CacheUsage {
            live: caches.by_key.len(),
            unread: unread.len(),
            unread_bytes: unread.iter().map(|c| c.bytes()).sum(),
            retained: caches.retained.len(),
            retained_bytes: caches.retained_bytes,
            retention_cap_bytes: caches.retention_cap,
            revivals: caches.revivals,
            evictions: caches.evictions,
        }
    }

    /// The signal names in the retention pool, oldest park first.
    #[cfg(test)]
    fn retained_signals(&self) -> Vec<String> {
        let caches = self.caches.lock().expect("signal cache mutex poisoned");
        caches
            .retained
            .iter()
            .map(|r| r.signal.signal.clone())
            .collect()
    }

    /// Re-judge the live decoded state against a DBC set that has just
    /// changed (ADR 0033), the same way [`Self::restore`] judges a
    /// persisted one: `dbcs` is the **new** loaded set, in load order.
    ///
    /// Three outcomes per DBC-backed cache, and they are the per-signal
    /// judgement applied in-session:
    ///
    /// - **Its definition has not moved** — the new set decodes it
    ///   exactly as the old one did, so it keeps decoding. (A whole-set
    ///   drop used to discard it here, which is the same waste, one
    ///   session earlier, that the touched-DBC case was.)
    /// - **It moved** — the samples were decoded against a model that no
    ///   longer applies, so the cache goes; but the pyramid is *parked*
    ///   (`park`) rather than deleted, against the definition coming
    ///   back. Which it then does, in the same call: anything in the pool
    ///   the new set decodes the way it was decoded is revived
    ///   (`revive_retained`).
    /// - **It carries no fingerprint** — created since the last manifest
    ///   write, so what it was decoded with was never recorded and cannot
    ///   be judged. It is discarded, which is the safe direction and the
    ///   behaviour every cache had before.
    ///
    /// **File-backed series survive.** Their samples were read from a
    /// capture file, not decoded from frames — no DBC produced them and
    /// no DBC change can invalidate them — so they and their level files
    /// stay exactly where they are.
    ///
    /// A *staged* set is likewise left where it is. It is not decoded
    /// state yet — it is a candidate whose own recorded fingerprints are
    /// part of the check [`Self::restore`] is about to make — and the boot
    /// sequence loads a project's DBCs before it restores that project's
    /// capture, so wiping here would mean no persisted pyramid could ever
    /// be reused.
    pub fn invalidate_dbcs(&self, dbcs: &DecodeModel<'_>) {
        let mut caches = self.caches.lock().expect("signal cache mutex poisoned");
        let mut park_keys: Vec<SignalKey> = Vec::new();
        let mut drop_keys: Vec<SignalKey> = Vec::new();
        for (key, cache) in &caches.by_key {
            // No DBC bears on a file-backed series or a bus's error
            // series, so no change to the set can invalidate either.
            if key.is_file_backed() || key.is_bus_errors() {
                continue;
            }
            // A **math** series is judged by its compositional stamp,
            // which covers its operands' encodings — so a DBC edit
            // under an operand, or a redefinition anywhere below it,
            // parks the derived pyramid exactly as it parks a decoded
            // one whose definition moved (ADR 0047, ADR 0054).
            let now = match key.math_id() {
                Some(id) => math_stamp(&caches, dbcs, id, 0),
                None => signal_fingerprint::dbc_encoding(
                    dbcs,
                    key.bus_id.as_deref(),
                    key.slot,
                    key.extended,
                    &key.signal,
                ),
            };
            match cache.encoding.as_deref() {
                Some(stamp) if stamp == now => {}
                // **A math series is dropped rather than parked.** A
                // park is a bet that the samples will be wanted again
                // unchanged, and a revived pyramid is reopened from its
                // level files alone — which for a math series would
                // leave it with no fill state (its operand cursors, its
                // held values, its kernel's carry), so it could never
                // be extended again. Recomputing one costs a pass over
                // samples that are already decoded, which is a fraction
                // of what a park saves a decoded series (ADR 0047).
                Some(_) if key.is_math() => drop_keys.push(key.clone()),
                Some(_) => park_keys.push(key.clone()),
                None => drop_keys.push(key.clone()),
            }
        }
        let changed = !park_keys.is_empty() || !drop_keys.is_empty();
        if changed {
            // A catch-up planned against the set that is going must not
            // apply its samples to what replaces it.
            caches.generation += 1;
        }
        for key in park_keys {
            // Remove first: the levels are mapped files, and on Windows a
            // mapped file cannot be renamed.
            let Some(cache) = caches.by_key.remove(&key) else {
                continue;
            };
            let row = cache.parked_row(&key);
            drop(cache);
            // A row that cannot be parked leaves its level files behind
            // for the sweep, which is what takes them: nothing refers to
            // them once the key is out of the map.
            if let Some(row) = row {
                park(&mut caches, &key, row);
            }
        }
        for key in drop_keys {
            caches.by_key.remove(&key);
        }
        let revived = revive_retained(&mut caches, dbcs);
        let evicted = evict_retained(&mut caches);
        caches.dirty |= changed || revived > 0 || evicted > 0;
        if keep_bases_with_staged(&caches).is_empty() {
            // Nothing to preserve — the sweep takes the manifest with the
            // files, so the directory doesn't describe pyramids that are
            // gone.
            caches.dirty = false;
        }
    }

    /// Unlink every file under the pyramid root that no live cache, no
    /// parked pyramid and no staged manifest row refers to.
    ///
    /// Split out of [`Self::invalidate_dbcs`] so a DBC-set change — a
    /// gesture, answered by a synchronous command — returns as soon as
    /// the in-memory judgement is made. What is left is a directory walk
    /// and an unlink per orphaned level file, bounded by what the session
    /// has cached rather than by the gesture, and ADR 0048's rule is that
    /// work of that shape does not run where a view is waiting on it.
    ///
    /// The keep list is recomputed **here**, under the lock, off the live
    /// set — never off the set the invalidation planned against. A series
    /// decoded again between the invalidation and the sweep is live by
    /// then, so its files are kept; a new pyramid's segment files are
    /// created truncating, so nothing the sweep is late to remove can be
    /// read as the new series' own.
    pub fn sweep_unreferenced(&self) {
        let mut caches = self.caches.lock().expect("signal cache mutex poisoned");
        let keep = keep_bases_with_staged(&caches);
        if keep.is_empty() {
            caches.dirty = false;
            wipe_dir(&caches.root);
        } else {
            wipe_dir_except(&caches.root, &keep);
        }
    }

    /// Run [`Self::sweep_unreferenced`] on a thread of its own, one at a
    /// time. This is what a *command* calls after an invalidation
    /// (`app_state::invalidate_derived_caches`): the gesture returns on
    /// the in-memory judgement alone.
    ///
    /// A request that lands while a sweeper is running is drained by that
    /// sweeper instead of starting a second one — the sweep reads live
    /// state, so one late pass answers for any number of requests.
    pub fn sweep_unreferenced_in_background(&self) {
        {
            let mut gate = self.sweep.lock().expect("pyramid sweep mutex poisoned");
            gate.pending = true;
            if gate.running {
                return;
            }
            gate.running = true;
        }
        let caches = Arc::clone(&self.caches);
        let gate = Arc::clone(&self.sweep);
        let budget = self.serve_budget;
        std::thread::spawn(move || {
            let store = SignalCacheStore {
                caches,
                sweep: Arc::clone(&gate),
                serve_budget: budget,
            };
            loop {
                {
                    let mut g = gate.lock().expect("pyramid sweep mutex poisoned");
                    if !g.pending {
                        g.running = false;
                        return;
                    }
                    g.pending = false;
                }
                store.sweep_unreferenced();
            }
        });
    }

    /// Move the pyramids to `root` — the cache directory of a project
    /// directory the session has switched to (ADR 0042).
    ///
    /// Every cached series is dropped first: its levels are mmap'd files
    /// under the *old* root, and on Windows a mapped file cannot even be
    /// removed. Nothing is carried across, because the destination's own
    /// pyramids are what belong there — the new root is prepared exactly as
    /// [`Self::new`] prepares one, staging whatever the project it belongs
    /// to persisted.
    pub fn reroot(&self, root: impl AsRef<Path>) {
        let mut caches = self.caches.lock().expect("signal cache mutex poisoned");
        // Unmap before the new root is prepared — the levels are mapped
        // files, and a re-root onto the directory already open would
        // otherwise ask the OS to remove files this process still maps.
        caches.by_key = HashMap::new();
        caches.staged = None;
        // The generation is the store's, not the root's: it only has to
        // keep rising, so a catch-up planned before the move can tell that
        // its samples belong to a set that is gone. The retention bound
        // and its lifetime counters are the store's too — the budget came
        // from settings, and the counters describe this session, not this
        // directory. The pool's *contents* are not carried across: they
        // are pyramids of the project being left.
        let generation = caches.generation + 1;
        let (cap, revivals, evictions) = (caches.retention_cap, caches.revivals, caches.evictions);
        *caches = open_root(root.as_ref().to_path_buf());
        caches.generation = generation;
        caches.retention_cap = cap;
        caches.revivals = revivals;
        caches.evictions = evictions;
    }

    /// Write the manifest describing the live pyramids and the
    /// [`PyramidValidity`] they may be reused against, so the next launch
    /// over the same capture serves them instead of re-decoding the whole
    /// history. A no-op when nothing has moved since the last write.
    ///
    /// The level pages are flushed **first**, so the manifest never
    /// describes bytes the disk has not been given (ADR 0047). How much
    /// is waited on is `harden`'s: the periodic caller takes the sealed
    /// segments, which is what leaves the shutdown caller a residue of
    /// one tail segment per level instead of a whole pyramid.
    ///
    /// Also a no-op while a set is still **staged**: an unjudged candidate
    /// is never overwritten, because the manifest is the only thing that
    /// says what its files are. [`Self::restore`] resolves the staging
    /// within a moment of launch, and every path that abandons the staging
    /// ([`Self::clear`], [`Self::reroot`]) drops the files with it.
    ///
    /// Whether [`Self::persist`] would write anything — the cheap check the
    /// periodic caller makes before assembling a [`PyramidValidity`], which
    /// costs a directory read and one `stat` per loaded DBC.
    pub fn needs_persist(&self) -> bool {
        let caches = self.caches.lock().expect("signal cache mutex poisoned");
        caches.dirty && caches.staged.is_none()
    }

    /// Level entries across every cached signal still owed to the device.
    #[cfg(test)]
    fn unflushed(&self) -> usize {
        let caches = self.caches.lock().expect("signal cache mutex poisoned");
        caches.by_key.values().map(SignalCache::unflushed).sum()
    }

    /// `dbcs` is the loaded set, in load order — what each DBC-backed
    /// row's encoding fingerprint is taken against.
    ///
    /// Returns whether a manifest was written.
    pub fn persist(
        &self,
        validity: &PyramidValidity,
        dbcs: &DecodeModel<'_>,
        harden: Harden,
    ) -> bool {
        self.persist_reporting(validity, dbcs, harden, &mut |_, _| {})
    }

    /// [`Self::persist`], calling `progress(done, total)` as each held
    /// signal's level pages are flushed — `total` is the number of signals
    /// held, `done` how many are through. The flush is the long part of an
    /// exit-time persist, so this is what lets the closing window say how
    /// far along it is (ADR 0002 DS-7). Nothing is reported when there is
    /// nothing to write.
    pub fn persist_reporting(
        &self,
        validity: &PyramidValidity,
        dbcs: &DecodeModel<'_>,
        harden: Harden,
        progress: &mut dyn FnMut(usize, usize),
    ) -> bool {
        let mut caches = self.caches.lock().expect("signal cache mutex poisoned");
        if !caches.dirty || caches.staged.is_some() {
            return false;
        }
        // The cadence spends a bounded number of device waits per call,
        // whoever needs them; a signal whose backlog it clears stops
        // asking, so the next call reaches the ones behind it and the
        // whole set drains without any of them being starved. The
        // shutdown flavour has no budget — it must leave nothing.
        let mut budget = match harden {
            Harden::Sealed { budget } => budget,
            Harden::All => usize::MAX,
        };
        let total = caches.by_key.len();
        for (done, cache) in caches.by_key.values_mut().enumerate() {
            cache.flush_levels(harden, &mut budget);
            progress(done + 1, total);
        }
        // **A math series is session-scoped.** Its fill carries state
        // the samples do not — a filter's running output, an
        // integrator's accumulator, a trailing window's running sums —
        // so a persisted pyramid could not be resumed without
        // persisting all of that beside it. Recomputing one from
        // operand pyramids that *are* restored costs a pass over
        // already-decoded samples, which is a fraction of the decode a
        // persisted pyramid exists to avoid, so the trade is the other
        // way round here than it is for a decoded series (ADR 0047).
        let signals: Vec<PersistedSignal> = caches
            .by_key
            .iter_mut()
            .filter(|(key, _)| !key.is_math())
            .map(|(key, cache)| cache.snapshot(key, dbcs))
            .collect();
        let manifest = PyramidManifest {
            validity: validity.clone(),
            signals,
            // The pool's rows are as they were parked: their fingerprints
            // record the model their samples were decoded under, which is
            // not the one loaded now — that is the whole point of them.
            retained: std::mem::take(&mut caches.retained),
        };
        let written = write_json(&caches.root.join(MANIFEST_FILE), &manifest);
        caches.retained = manifest.retained;
        match written {
            Ok(()) => {
                caches.dirty = false;
                true
            }
            Err(e) => {
                tracing::warn!(error = %e, "writing the signal-pyramid manifest failed");
                false
            }
        }
    }

    /// Adopt what the staged pyramid set can prove about itself, **one
    /// signal at a time**, and discard the rest. `dbcs` is the loaded set,
    /// in load order — what each DBC-backed row's encoding fingerprint is
    /// judged against.
    ///
    /// Two gates stay whole-set, because they are facts about the *frames*
    /// and no signal can be right about them on its own: the
    /// [`PyramidValidity`] pair, `capture_id` and `low_water`. A mismatch
    /// in either discards everything.
    ///
    /// Past them, each row answers for itself:
    ///
    /// - **A DBC-backed row** carries the fingerprint of the encoding its
    ///   samples were decoded under ([`crate::signal_fingerprint`]). It is
    ///   recomputed here against the model now loaded, and the row is
    ///   reopened only if it matches — so a DBC edit that re-encodes one
    ///   signal rebuilds that signal, and a DBC that was merely copied,
    ///   checked out or touched rebuilds nothing. A row with no
    ///   fingerprint at all (a manifest written before they existed)
    ///   cannot be judged: the model it was decoded against is not in the
    ///   row, so it rebuilds.
    /// - **A file-backed row** holds samples read out of a capture file at
    ///   import, so no DBC bears on it — its fingerprint is over the
    ///   source it came from, every field of which the row itself carries.
    ///   Capture identity is the only thing that was ever external to it,
    ///   and that is the global gate above. So a DBC-set change leaves it
    ///   where it is, exactly as a DBC change within one session does —
    ///   and it must, because nothing rebuilds one: the samples were read
    ///   once, from a file that may be long gone.
    ///
    /// One bound is checked rather than keyed, per row: no cache may have
    /// read *past* `store_len`. The pyramids are persisted on their own
    /// cadence, so a crash between the raw store's last flush and the
    /// pyramid's can leave a decode cursor ahead of the frames the store
    /// comes back with — and a cursor ahead of the tip never revisits the
    /// frames it skipped. File-backed rows have no cursor into the store.
    ///
    /// **Reopening**, as against judging, stays all-or-nothing within a
    /// provenance: a level file that doesn't answer to its manifest row
    /// means the directory is not what the manifest says, and trusting the
    /// rest of it on that evidence would be guessing.
    ///
    /// What the invalidated subset then costs is one shared scan, not one
    /// per signal: the rebuilt caches come back empty, so the next serve
    /// over their message groups walks each group's frames once for all of
    /// them, and the reopened caches sitting at the tip are skipped frame
    /// by frame (`scan_chunk`).
    pub fn restore(
        &self,
        validity: &PyramidValidity,
        dbcs: &DecodeModel<'_>,
        store_len: usize,
    ) -> RestoreOutcome {
        self.restore_reporting(validity, dbcs, store_len, &|_, _| {})
    }

    /// [`Self::restore`] reporting the reopen's segment files as they map
    /// (ADR 0002 DS-7, ADR 0047): `progress(0, total)` once the rows to
    /// reopen are judged and before the first file maps — `total` being
    /// every file of every row to reopen, DBC-backed and file-backed
    /// together — then `progress(opened, total)` once per file mapped.
    /// Nothing is reported when there is no set to reopen.
    ///
    /// `progress` runs on the mapping threads while this holds the cache
    /// lock, so it must not touch the caches.
    pub fn restore_reporting(
        &self,
        validity: &PyramidValidity,
        dbcs: &DecodeModel<'_>,
        store_len: usize,
        progress: &(dyn Fn(usize, usize) + Sync),
    ) -> RestoreOutcome {
        let mut caches = self.caches.lock().expect("signal cache mutex poisoned");
        let Some(manifest) = caches.staged.take() else {
            return RestoreOutcome::default();
        };
        let same_capture = manifest.validity.capture_id == validity.capture_id;
        let same_window = manifest.validity.low_water == validity.low_water;
        // The two whole-set gates. Past them a row answers for itself;
        // short of them nothing on disk describes this capture, and the
        // retention pool is no exception — parking is not a way around a
        // hard gate.
        let same_frames = same_capture && same_window;
        let offered = manifest.signals.len();
        let mut dbc_rows: Vec<PersistedSignal> = Vec::new();
        let mut file_rows: Vec<PersistedSignal> = Vec::new();
        let mut park_rows: Vec<PersistedSignal> = Vec::new();
        let mut rebuilt = 0usize;
        let mut rebuilt_bytes = 0u64;
        for row in manifest.signals {
            // A file-backed series and a bus's error series were filled
            // from outside the frames — a file, the episode reports — so
            // they answer to the capture, not to the frames' window or to
            // any DBC, and nothing could rebuild them.
            if row.file.is_some() || row.bus_errors {
                if same_capture {
                    file_rows.push(row);
                }
                continue;
            }
            if row.bus_id.is_none() {
                // A DBC-backed series naming no bus resolves nothing
                // (ADR 0054), so no decode will ever add to this pyramid
                // and no returning definition can validate it. Dropped
                // with its files rather than restored, parked or counted
                // as owed a rebuild. Only a manifest written before bus
                // assignment governed decode carries such a row.
                continue;
            }
            if !same_frames || row.next_index > store_len as u64 {
                // Not a judgement about the encoding: the frames
                // underneath are not the frames these samples describe.
                // Keeping such a pyramid would be keeping something no
                // returning definition could make valid again.
                rebuilt += 1;
                rebuilt_bytes += row.bytes();
                continue;
            }
            if row.encoding.is_some() && row.encoding == row.encoding_now(dbcs) {
                dbc_rows.push(row);
            } else {
                // The definition was edited away, or is gone entirely.
                // This session owes the decode either way — but the
                // samples are worth keeping against its return.
                rebuilt += 1;
                rebuilt_bytes += row.bytes();
                park_rows.push(row);
            }
        }
        // Plan both sets before mapping either, so the progress total is
        // known before the first file maps.
        let dbc_plan = plan_set(&dbc_rows);
        let file_plan = plan_set(&file_rows);
        let dbc_files = dbc_plan.as_ref().map_or(0, SetPlan::files);
        let total = dbc_files + file_plan.as_ref().map_or(0, SetPlan::files);
        if total > 0 {
            progress(0, total);
        }
        let restored_dbc = dbc_plan
            .and_then(|plan| map_set(&caches.root, &dbc_rows, plan, &|n| progress(n, total)));
        let restored_file = file_plan.and_then(|plan| {
            map_set(&caches.root, &file_rows, plan, &|n| {
                progress(dbc_files + n, total);
            })
        });
        if restored_dbc.is_none() {
            // The batch reopen failed, so every row it covered is owed a
            // rebuild after all.
            rebuilt += dbc_rows.len();
            rebuilt_bytes += dbc_rows.iter().map(PersistedSignal::bytes).sum::<u64>();
        }
        // A DBC-backed row that was offered and not taken is the cold
        // rebuild this session is about to pay for, one plotted signal
        // at a time. Recorded here because this is the only place that
        // knows a set *existed* — the wipe below leaves no trace of it.
        // Frames have to have come back for there to be anything to
        // decode: over an empty store there is no rebuild.
        caches.rebuild_pending = rebuilt > 0 && store_len > 0;
        caches.generation += 1;
        let mut by_key: HashMap<SignalKey, SignalCache> = HashMap::new();
        by_key.extend(restored_dbc.into_iter().flatten());
        by_key.extend(restored_file.into_iter().flatten());
        caches.by_key = by_key;
        // The pool the prior session left, then this restore's own parks.
        // Both are conditional on the whole-set gates; short of them the
        // parked files are simply not in the keep list below.
        if same_frames {
            // A parked row naming no bus goes the same way a live one
            // does: nothing can revive it, so it is not carried into the
            // pool and its files fall out of the keep list below.
            let retained: Vec<RetainedPyramid> = manifest
                .retained
                .into_iter()
                .filter(|r| r.signal.key().is_some())
                .collect();
            caches.retained_bytes = retained.iter().map(|r| r.bytes).sum();
            // Keep minting names above every one already in use, so a
            // park this session makes cannot land on a prior session's.
            caches.park_seq = retained
                .iter()
                .filter_map(|r| parked_seq(&r.base))
                .fold(caches.park_seq, u64::max);
            caches.retained = retained;
        }
        let parked_now = park_rows.len();
        for row in park_rows {
            let Some(key) = row.key() else { continue };
            park(&mut caches, &key, row);
        }
        let revived = revive_retained(&mut caches, dbcs);
        let evicted = evict_retained(&mut caches);
        let reopened = caches.by_key.len();
        let reused_bytes = caches.by_key.values().map(SignalCache::bytes).sum();
        let keep = keep_bases(&caches);
        if keep.is_empty() {
            caches.dirty = false;
            wipe_dir(&caches.root);
        } else {
            // A rejected row leaves the manifest describing pyramids that
            // are no longer live, and a park, revival or eviction moves
            // the pool it also describes — any of them owes a rewrite. A
            // clean restore owes nothing.
            caches.dirty = reopened < offered || parked_now > 0 || revived > 0 || evicted > 0;
            wipe_dir_except(&caches.root, &keep);
        }
        RestoreOutcome {
            reopened,
            rebuilt,
            revived,
            reused_bytes,
            rebuilt_bytes,
        }
    }

    /// Whether the restored capture is still owed a **cold rebuild** of
    /// its signal pyramids — the fact the frontend announces while it
    /// runs, and the reason it offers to drop the capture instead.
    ///
    /// True from the moment [`Self::restore`] discards part or all of a
    /// persisted set until the DBC-backed caches that replace it have
    /// decoded up to `store_len`. Before any plot has served there are no
    /// such caches at all, which is still "owed": the samples are gone and
    /// the first serve over any of them re-decodes the capture.
    ///
    /// The pyramids the same restore *reopened* are not evidence either
    /// way — their cursors came back at the tip, and answering with them
    /// would say a rebuild had finished before it started — so they are
    /// left out.
    ///
    /// The answer is latched off, not recomputed: once the caches have
    /// caught up the session is no longer rebuilding anything, and a
    /// later cold signal is ordinary first-use cost (ADR 0049), not the
    /// loss this announces. A restore that reused its set, or had none
    /// to reuse, never sets the latch in the first place.
    pub fn rebuilding(&self, store_len: usize) -> bool {
        self.rebuild_progress(store_len).rebuilding
    }

    /// [`Self::rebuilding`], with how far the rebuild has got.
    ///
    /// The measure is **frames decoded across the pyramids being
    /// rebuilt**, not pyramids finished. Every one of them re-decodes
    /// the same raw store from its own cursor to `store_len`, so the
    /// work is the same size for each and the aggregate moves smoothly;
    /// counting finished pyramids instead would sit still and then jump,
    /// and would be at the mercy of which one happens to be served next.
    ///
    /// `total` is zero when there is nothing to measure — a rebuild is
    /// owed but no plot has served yet, so no cache exists to have a
    /// cursor. That is a real state, not an error, and the caller shows
    /// an indeterminate wait for it rather than inventing a fraction.
    pub fn rebuild_progress(&self, store_len: usize) -> RebuildProgress {
        let mut caches = self.caches.lock().expect("signal cache mutex poisoned");
        if !caches.rebuild_pending {
            return RebuildProgress::default();
        }
        let mut any = false;
        let mut behind = false;
        let mut series = 0u64;
        let mut decoded = 0u64;
        for (key, cache) in &caches.by_key {
            if key.scan_unit().is_none() || cache.restored {
                continue;
            }
            any = true;
            behind |= cache.next_index < store_len;
            series += 1;
            decoded += cache.next_index.min(store_len) as u64;
        }
        if any && !behind {
            caches.rebuild_pending = false;
        }
        RebuildProgress {
            rebuilding: caches.rebuild_pending,
            decoded,
            total: series * store_len as u64,
        }
    }

    /// Front-trim every cached pyramid to the truncation time `ts_seconds`
    /// (ADR 0002 DS-8 / 6d) so the signal cache's footprint follows the raw
    /// store's windowed-ring eviction. The host calls this with the timestamp
    /// of the raw low-water mark whenever eviction advances it; signals with
    /// no points that old are unaffected.
    ///
    /// File-backed series are left alone. The mark is a fact about the
    /// *raw store's* ring, and a file-backed series is not decoded from
    /// it: front-trimming one would drop imported samples nothing can
    /// re-derive, since the frames that rebuild a DBC-backed pyramid
    /// never carried it.
    ///
    /// **Math** series are trimmed like decoded ones. They are computed
    /// from series the mark does trim, so keeping their history would
    /// keep a curve whose inputs are gone — and their fill cursors are
    /// absolute slot indices, so trimming a front does not disturb what
    /// has been consumed.
    pub fn evict_below(&self, ts_seconds: f64) {
        let mut caches = self.caches.lock().expect("signal cache mutex poisoned");
        let mut touched = false;
        let mut episodes = false;
        for (key, cache) in &mut caches.by_key {
            if key.is_file_backed() {
                continue;
            }
            cache.evict_below(ts_seconds);
            touched = true;
            episodes |= cache.episodes.is_some();
        }
        caches.dirty |= touched;
        caches.episode_revision += u64::from(episodes);
    }

    /// Moves whenever any bus's episode list may have changed: an error
    /// folded in, a list started afresh at another gap, a trim, or the
    /// whole set replaced (a clear, a restore, a re-root, a database
    /// change). Read by the Events panel's page
    /// (`events_page`), whose version it is half of.
    pub fn episodes_version(&self) -> u64 {
        let caches = self.caches.lock().expect("signal cache mutex poisoned");
        caches.generation + caches.episode_revision
    }

    /// Fill a **file-backed** series in one pass: an entry keyed by its
    /// source channel group and channel name, holding `points` as its
    /// level-0 series with the pyramid folded over it.
    ///
    /// This is the file-backed half of the provenance rule. A DBC-backed
    /// series fills lazily and incrementally, because the frames behind
    /// it keep arriving; a file-backed one is read out of a capture file
    /// that has already ended, so it fills once and is then complete
    /// forever. Everything downstream is identical — the same store, the
    /// same pyramid, the same paged serve, the same persistence.
    ///
    /// `points` are `(absolute nanoseconds, physical value)` in
    /// non-decreasing time order (ADR 0024 — a series' timestamps are
    /// absolute), which is the order the reader yields them in and the
    /// order every pyramid level is searched by (`partition_by_t`).
    /// Unlike a DBC-backed series' frames, nothing here interleaves two
    /// sources: one channel group is one continuously-sampled channel of
    /// one file, so there is no second stream whose deliveries could
    /// race it the way two CAN adapters do, and no call here re-sorts the
    /// points — this cache trusts the reader's own record order.
    /// Re-filling a group and name that already has a series replaces
    /// it, so a re-import is not an append.
    pub fn fill_file_backed(&self, info: &FileSignalInfo, points: &[(u64, f64)]) {
        let key = SignalKey::file(info.group, info.name.clone());
        let mut caches = self.caches.lock().expect("signal cache mutex poisoned");
        let base = key_prefix(&key);
        // Drop any incumbent *first*, so its level files are unmapped
        // before the replacement opens files of the same names — Windows
        // refuses to touch a file this process still maps. Its old levels
        // go with it: a re-fill is a replacement, and a shallower pyramid
        // must not inherit the tail of a taller one.
        if caches.by_key.remove(&key).is_some() {
            wipe_prefix(&caches.root, &base);
        }
        let mut cache = SignalCache::new(&caches.root, &base, Some(info.clone()));
        // Stamped at creation like a decoded one, so a live cache always
        // carries the fingerprint of what built it.
        cache.encoding = Some(signal_fingerprint::file_source(info));
        #[allow(clippy::cast_precision_loss)]
        for &(ts_ns, value) in points {
            cache.push_sample((ts_ns as f64) / 1e9, value);
        }
        cache.fold();
        caches.by_key.insert(key, cache);
        caches.generation += 1;
        caches.dirty = true;
    }

    /// Every file-backed series this capture holds, with the statistics a
    /// series-shaped view lists it by. The catalog, the signal grid and
    /// the BLF-save warning all read this — file-backed signals are model
    /// state, so what exists and how much of it there is are answered
    /// here rather than re-derived per surface.
    ///
    /// Ordered by `(group, name)` so the listing is stable across calls
    /// (the store itself is a hash map).
    pub fn file_signals(&self) -> Vec<FileSignalEntry> {
        let caches = self.caches.lock().expect("signal cache mutex poisoned");
        let mut out: Vec<FileSignalEntry> = caches
            .by_key
            .values()
            .filter_map(|cache| {
                let info = cache.file.clone()?;
                Some(FileSignalEntry {
                    info,
                    sample_count: cache.sample_count() as u64,
                    latest: cache.latest(),
                    rate: cache.rate(),
                })
            })
            .collect();
        out.sort_by(|a, b| (a.info.group, &a.info.name).cmp(&(b.info.group, &b.info.name)));
        out
    }

    /// The queried series' combined time span — the earliest first-sample
    /// and latest last-sample second across the batch's non-empty caches,
    /// or `None` when every queried cache is absent or empty. A query
    /// nothing answers to contributes nothing rather than voiding the
    /// batch.
    ///
    /// This is the x-anchor fallback for a capture that has no frames (a
    /// signals-only import — ADR 0024: its signals are then the capture's
    /// timeline). `sample_signals` reports the frame window's timestamps
    /// when the store has them, and this span when it does not, so a plot
    /// over file-backed series alone still has a window floor and a data
    /// edge to fit and follow.
    pub fn time_span(&self, queries: &[CacheQuery<'_>]) -> Option<(f64, f64)> {
        let caches = self.caches.lock().expect("signal cache mutex poisoned");
        let mut span: Option<(f64, f64)> = None;
        for query in queries {
            let Some(cache) = query.key().and_then(|k| caches.by_key.get(&k)) else {
                continue;
            };
            let Some((first, last)) = cache.time_span() else {
                continue;
            };
            span = Some(span.map_or((first, last), |(lo, hi): (f64, f64)| {
                (lo.min(first), hi.max(last))
            }));
        }
        span
    }

    /// One file-backed series' value table, empty when it has none or
    /// when nothing here answers to `(group, name)`.
    ///
    /// The file-backed counterpart of
    /// [`cannet_dbc::Database::value_table_for_signal`], and the reason
    /// the labels of a coded channel reach a view through the same
    /// command a DBC signal's `VAL_` rows do. The group index and a
    /// message id are unrelated numbers, so a caller has to say which
    /// namespace it is asking in — that is what the file-backed flag on
    /// the request is for.
    pub fn file_signal_value_table(
        &self,
        group: u32,
        name: &str,
    ) -> Vec<crate::ipc::ValueTableEntryRecord> {
        let caches = self.caches.lock().expect("signal cache mutex poisoned");
        caches
            .by_key
            .values()
            .filter_map(|cache| cache.file.as_ref())
            .find(|info| info.group == group && info.name == name)
            .map(|info| info.value_table.clone())
            .unwrap_or_default()
    }

    /// Every file-backed series **with its samples** — what a save that
    /// can carry them (MDF) writes out.
    ///
    /// Whole series, undecimated: a saved file is not a viewport, so the
    /// decimating [`Self::slice`] serve path is the wrong one here. These
    /// series are the short ones by construction (a signal channel group
    /// is read once and is then complete), so materializing them costs
    /// what the import that filled them already cost.
    ///
    /// Same `(group, name)` order as [`Self::file_signals`].
    pub fn file_signal_series(&self) -> Vec<(FileSignalInfo, Vec<SamplePoint>)> {
        let caches = self.caches.lock().expect("signal cache mutex poisoned");
        let mut out: Vec<(FileSignalInfo, Vec<SamplePoint>)> = caches
            .by_key
            .values()
            .filter_map(|cache| Some((cache.file.clone()?, cache.all_samples())))
            .collect();
        out.sort_by(|a, b| (a.0.group, &a.0.name).cmp(&(b.0.group, &b.0.name)));
        out
    }

    /// Create a cache for every query that doesn't have one yet, stamped
    /// with the encoding `dbcs` is about to decode it under, and return
    /// the queries' keys in request order (duplicates included — the
    /// result of a batch is index-parallel with it). One short hold of
    /// the lock, taken and released before any decoding starts.
    fn ensure_caches(
        &self,
        queries: &[CacheQuery<'_>],
        dbcs: &DecodeModel<'_>,
    ) -> Vec<Option<SignalKey>> {
        let mut caches = self.caches.lock().expect("signal cache mutex poisoned");
        ensure_caches(&mut caches, queries, dbcs)
    }

    /// Catch every cache named by `keys` up to `store_len`, one decode
    /// pass per `(message_id, extended)` group. `store_len` is the tip
    /// read once for the whole batch, so every series in it observes the
    /// same capture length; `fetch` is the seam each group's chunks are
    /// materialized through.
    ///
    /// **The batch advances as one.** The serve's budget (`limit`,
    /// [`CATCH_UP_SERVE_BUDGET`]) is spent in *rounds*: every group that
    /// is still behind the tip scans one [`CATCH_UP_CHUNK_FRAMES`] chunk,
    /// and only then is the budget checked. So a batch's per-group
    /// catch-up throughput does not divide by its group count — a serve
    /// carrying sixteen message groups walks each of them as many chunks
    /// as a serve carrying one, because the frames a round materializes
    /// are the frames of that chunk of capture however many groups they
    /// are shared between (each group's `fetch` is index-driven, so it
    /// touches only its own message's frames, and the groups' frames are
    /// disjoint). Spending the budget group by group instead — letting
    /// the first group run chunks until the deadline — left every group
    /// after the one that spent it advancing a single chunk per serve,
    /// which a capture growing by more than a chunk between two serves
    /// outruns forever: the caller sees ADR 0049's incomplete answer on
    /// every serve and a viewer sees a series whose newest sample is a
    /// growing fraction of the window old.
    ///
    /// Groups sitting at different cursors — a signal added to a panel
    /// whose other signals have been decoding for a while — each scan
    /// from their own cursor, so the straggler is not held back by the
    /// frontier and the frontier is not dragged back to the straggler.
    /// A group that reaches `store_len` drops out of the rotation, which
    /// hands the rest of the serve's budget to whoever is still behind.
    ///
    /// Rounds rather than chunks cost one extra `by-id` range lookup and
    /// one lock round-trip per group per round, both `O(log n)` or less
    /// beside the chunk's decoding.
    fn catch_up_keys(
        &self,
        keys: &[Option<SignalKey>],
        store_len: usize,
        dbs: &DecodeModel<'_>,
        fetch: &impl Fn(ScanUnit, usize, usize) -> Vec<(usize, RawTraceFrame)>,
        limit: &ServeLimit,
    ) {
        let (generation, mut batch) = self.plan_batch(keys);
        loop {
            let mut scanned = 0;
            let mut advanced = false;
            for group in &mut batch {
                if group.cursor >= store_len {
                    continue;
                }
                let Some(frames) = self.advance_group(group, store_len, dbs, fetch, generation)
                else {
                    return;
                };
                scanned += frames;
                advanced = true;
            }
            if !advanced || limit.spend(scanned) {
                return;
            }
        }
    }

    /// Read the batch's per-group decode state under **one** hold of the
    /// cache lock: the generation the cursors belong to, and one
    /// [`GroupCatchUp`] per `(message_id, extended)` group in a stable
    /// order (the groups come out of a hash map, and a serve that is the
    /// same work in a different order is harder to reason about than one
    /// that isn't).
    ///
    /// A group whose caches have gone from under the batch is left out:
    /// it is the same mid-serve `clear` seen a moment later, and the rest
    /// of the batch still has a serve to answer.
    fn plan_batch<'a>(&self, keys: &'a [Option<SignalKey>]) -> (u64, Vec<GroupCatchUp<'a>>) {
        let caches = self.caches.lock().expect("signal cache mutex poisoned");
        let mut groups: Vec<(ScanUnit, Vec<&SignalKey>)> = group_keys(keys).into_iter().collect();
        groups.sort_unstable_by_key(|(unit, _)| *unit);
        let mut batch = Vec::with_capacity(groups.len());
        for (unit, keys) in groups {
            let mut targets = Vec::with_capacity(keys.len());
            for key in &keys {
                // The bus reads back as the invariant it is rather than
                // as a case: `group_keys` yields frame-filled keys only,
                // and every one of those names a bus ([`SignalKey::dbc`]).
                let (Some(bus_id), Some(cache)) = (key.bus_id.as_deref(), caches.by_key.get(*key))
                else {
                    targets.clear();
                    break;
                };
                targets.push(GroupTarget {
                    bus_id,
                    signal_name: key.signal.as_str(),
                    next_index: cache.next_index,
                });
            }
            // The group scans from its *minimum* cursor, so a series
            // joining a message that is already plotted reads the whole
            // history in the same pass.
            let Some(cursor) = targets.iter().map(|t| t.next_index).min() else {
                continue;
            };
            batch.push(GroupCatchUp {
                unit,
                samples: (0..keys.len()).map(|_| Vec::new()).collect(),
                keys,
                targets,
                cursor,
            });
        }
        (caches.generation, batch)
    }

    /// The budget one serve's catch-up may spend ([`ServeLimit`]): the
    /// configured wall-clock deadline, or `None` when that budget is
    /// longer than the clock can express (the unbounded catch-up the tests
    /// that assert on a finished series use).
    fn serve_limit(&self) -> ServeLimit {
        ServeLimit::Deadline(Instant::now().checked_add(self.serve_budget))
    }

    /// Scan **one** chunk of one `(message_id, extended)` group, taking
    /// the cache lock only to apply it (ADR 0048):
    ///
    /// 1. *plan* — the group's cursors, read under the lock when the
    ///    batch was planned ([`Self::plan_batch`]) and refreshed by every
    ///    apply since;
    /// 2. *scan* — off the lock, fetch the chunk's frames and decode them
    ///    once for the whole group ([`scan_chunk`]);
    /// 3. *apply* — under the lock, append what decoded, advance the
    ///    cursors and fold the pyramids.
    ///
    /// So the longest uninterrupted hold is one chunk's appends rather
    /// than a whole rebuild: another area's serve, the flusher's
    /// [`Self::evict_below`], the manifest write and the exit path all
    /// slot in between chunks instead of waiting for the rebuild to end.
    /// Two cold areas now decode in parallel, because the decode — the
    /// expensive part — holds nothing.
    ///
    /// The cursor from step 1 is only a hint by step 3, so the append
    /// re-applies the gate against the live cursor: a sample whose frame
    /// index another pass has already covered is dropped rather than
    /// appended twice. A generation change between the two means the
    /// caches were replaced (cleared, re-rooted, restored) and the whole
    /// serve is abandoned — its samples describe a set that is gone —
    /// which is what `None` reports.
    ///
    /// Returns the frames the chunk materialized, which is what the
    /// serve's budget is charged.
    fn advance_group(
        &self,
        group: &mut GroupCatchUp<'_>,
        store_len: usize,
        dbs: &DecodeModel<'_>,
        fetch: &impl Fn(ScanUnit, usize, usize) -> Vec<(usize, RawTraceFrame)>,
        generation: u64,
    ) -> Option<usize> {
        let to = group
            .cursor
            .saturating_add(CATCH_UP_CHUNK_FRAMES)
            .min(store_len);
        let scanned = scan_chunk(
            group.unit,
            &group.targets,
            group.cursor..to,
            dbs,
            fetch,
            &mut group.samples,
        );
        let mut caches = self.caches.lock().expect("signal cache mutex poisoned");
        if caches.generation != generation {
            return None;
        }
        for (i, key) in group.keys.iter().enumerate() {
            let Some(cache) = caches.by_key.get_mut(*key) else {
                continue;
            };
            for s in &group.samples[i] {
                if s.index < cache.next_index {
                    continue;
                }
                cache.push_sample(s.t_seconds, s.value);
            }
            // Never *lower* a cursor that started ahead of the group's.
            cache.next_index = cache.next_index.max(to);
            cache.fold();
            group.targets[i].next_index = cache.next_index;
        }
        caches.dirty = true;
        drop(caches);
        group.cursor = to;
        Some(scanned)
    }

    /// Catch the signal's cache up to the trace store's current tip,
    /// then return the samples whose `t_seconds` lies in
    /// `[from_seconds, to_seconds)`, decimated to about `max_points`
    /// points by reading the coarsest pyramid level that still has more
    /// than `max_points` points in the window (ADR 0002 DS-5).
    /// `max_points == 0` disables decimation and returns the raw
    /// level-0 window slice. Empty if no DBC decodes the signal or no
    /// matching frames have been seen yet.
    ///
    /// Slicing by time rather than by trace-store frame index matters
    /// when the caller derives a range from "visible x-axis seconds"
    /// via an average-rate (`fps`) estimate: under non-uniform per-id
    /// rates the index drift is tens of seconds, and the user sees the
    /// returned samples starting well inside the requested left edge
    /// (the "fencepost" effect on zoomed-in panels). The cache stores
    /// `t_seconds` per sample anyway, so partitioning by it directly
    /// removes the conversion entirely.
    ///
    /// The catch-up is `O(new matches since last call)` — fast in
    /// steady state; only the first call on a fresh cache pays for the
    /// backlog. The decimated serve is `O(max_points)`, independent of
    /// capture length. Loaded-DBC iteration mirrors the rest of the
    /// host's "first DBC that decodes wins" semantics — among the
    /// databases whose bus scoping admits the frame in hand. `bus_id`
    /// scopes the catch-up to frames tagged with that bus; `None` names
    /// no series and serves nothing (`CacheQuery::key`).
    #[allow(clippy::too_many_arguments)]
    pub fn slice(
        &self,
        bus_id: Option<&str>,
        message_id: u32,
        extended: bool,
        signal_name: &str,
        from_seconds: f64,
        to_seconds: f64,
        max_points: usize,
        store: &TraceStore,
        dbs: &DecodeModel<'_>,
    ) -> Vec<SamplePoint> {
        let query = CacheQuery {
            bus_id,
            message_id,
            extended,
            signal_name,
            file_backed: false,
            math: false,
        };
        self.slice_many(
            std::slice::from_ref(&query),
            from_seconds,
            to_seconds,
            max_points,
            store,
            dbs,
        )
        .series
        .pop()
        .unwrap_or_default()
    }

    /// [`Self::slice`] over a whole batch of signals, one window each,
    /// returned index-parallel with `queries`.
    ///
    /// This is the form a plot fetch uses, and the reason it exists is
    /// the catch-up rather than the serve: the queries sharing a
    /// `(message_id, extended)` are caught up in **one** pass over that
    /// message's frames, decoding each frame once for all of them
    /// (`Self::catch_up_keys`). Sampling sixteen signals of one
    /// message one at a time re-fetched and re-decoded the same frames
    /// sixteen times, throwing away fifteen values each pass.
    ///
    /// The catch-up is bounded by `CATCH_UP_SERVE_BUDGET`, so this
    /// returns in about that long however cold the caches are, and says
    /// through [`ServedWindows::complete`] whether the windows are the
    /// whole answer or a prefix of it. The bound is on the *serve*, not
    /// on each message it covers: the batch's groups share the budget by
    /// taking a chunk each in turn, so an area carrying many messages
    /// keeps up with the capture as well as one carrying a single
    /// message.
    ///
    /// The reduction is the same whatever the requesting view draws: a
    /// window is served as each column's first, last, min and max, which
    /// keeps a spike for a line and a held run for an enum lane (ADR
    /// 0026). The host is told the window and the point budget, never a
    /// render mode.
    pub fn slice_many(
        &self,
        queries: &[CacheQuery<'_>],
        from_seconds: f64,
        to_seconds: f64,
        max_points: usize,
        store: &TraceStore,
        dbs: &DecodeModel<'_>,
    ) -> ServedWindows {
        let keys = self.ensure_caches(queries, dbs);
        self.serve_keys(&keys, from_seconds, to_seconds, max_points, store, dbs)
    }

    /// Serve each bus in `buses` its **error series** over
    /// `[from_seconds, to_seconds)` at `max_points`, index-parallel with
    /// `buses` — the whole of what a view needs to draw a bus's error
    /// markers, and to list them, for one window.
    ///
    /// A bus's error series holds `(time, running count of error frames on
    /// the bus so far)` at each reported episode's first and latest error
    /// ([`Self::record_bus_errors`]), and is served like any other
    /// series: read off the coarsest pyramid level still above the
    /// budget, persisted and restored with the others (ADR 0047). Nothing
    /// catches it up — the reports fill it as they arrive — so it is
    /// always [`ServedWindows::complete`].
    ///
    /// **The delta property.** The series is non-decreasing, so the
    /// pyramid's min/max fold keeps each bucket's first and last sample
    /// and every point served — at whatever level the window chose — is
    /// a real sample carrying the exact total at its own time. So any
    /// two consecutive served points `a`, `b` say exactly how many error
    /// frames the bus had in `(a.t, b.t]` — `b.value - a.value` — and
    /// over how long — `b.t - a.t`. A view labels a marker with that
    /// count, that span and their ratio; it never counts anything
    /// itself. A window's points are bounded by `2 × max_points` (the
    /// reduction keeps a column's first, last, min and max, and for a
    /// non-decreasing series the first is the min and the last the
    /// max).
    ///
    /// A bus with no error frames serves an empty window.
    pub fn bus_error_windows(
        &self,
        buses: &[&str],
        from_seconds: f64,
        to_seconds: f64,
        max_points: usize,
        store: &TraceStore,
    ) -> ServedWindows {
        let keys = self.ensure_bus_error_caches(buses);
        // No database decodes an error frame; the model is empty so the
        // catch-up has nothing to consult.
        let dbs = DecodeModel::plain(Vec::new());
        self.serve_keys(&keys, from_seconds, to_seconds, max_points, store, &dbs)
    }

    /// Append `points` — `(seconds, the bus's running error total)`, as
    /// `crate::bus_error_episodes::BusErrorReports::apply` produces them
    /// — to `bus`'s error series, creating it on first use (ADR 0060).
    ///
    /// The series is non-decreasing in both time and value, which every
    /// search over it relies on (`partition_by_t`); a point that would
    /// step back in either is held at the series' last one instead. The
    /// fold above level 0 runs here, so a serve never pays for it, and the
    /// episode list beside the series is caught up at its next read.
    pub fn record_bus_errors(&self, bus: &str, points: &[(f64, f64)]) {
        if points.is_empty() {
            return;
        }
        let key = self.ensure_bus_error_caches(&[bus]).remove(0);
        let Some(key) = key else { return };
        let mut caches = self.caches.lock().expect("signal cache mutex poisoned");
        let Some(cache) = caches.by_key.get_mut(&key) else {
            return;
        };
        let (mut t_floor, mut v_floor) = cache
            .latest()
            .map_or((f64::NEG_INFINITY, f64::NEG_INFINITY), |p| {
                (p.t_seconds, p.value)
            });
        v_floor = v_floor.max(cache.error_count());
        for &(t, v) in points {
            t_floor = t_floor.max(t);
            v_floor = v_floor.max(v);
            cache.push_sample(t_floor, v_floor);
        }
        cache.fold();
        caches.dirty = true;
        caches.episode_revision += 1;
    }

    /// Keep `episode` — a reported episode on `bus`, as of its newest
    /// report — beside `bus`'s error series, so it persists and restores
    /// with the series (ADR 0047). An episode the series already holds
    /// (the same `base`) is replaced, so a republish updates it; any other
    /// is the bus's next. A record that moved nothing writes nothing.
    pub(crate) fn record_bus_error_episode(&self, bus: &str, episode: &ReportedEpisode) {
        let key = self.ensure_bus_error_caches(&[bus]).remove(0);
        let Some(key) = key else { return };
        let mut caches = self.caches.lock().expect("signal cache mutex poisoned");
        let Some(cache) = caches.by_key.get_mut(&key) else {
            return;
        };
        match cache.reported.last_mut() {
            Some(last) if last.base == episode.base => {
                if last == episode {
                    return;
                }
                *last = episode.clone();
            }
            Some(last) if last.base > episode.base => return,
            _ => cache.reported.push(episode.clone()),
        }
        caches.dirty = true;
    }

    /// Every bus whose error series this store holds, with the total it
    /// has counted and the reported episodes kept beside it
    /// ([`Self::record_bus_error_episode`]) — what a report store starts
    /// from over a restored capture. A series restored from a manifest
    /// written before the episodes were kept comes with none.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    pub(crate) fn bus_error_reports(&self) -> Vec<(String, u64, Vec<ReportedEpisode>)> {
        let caches = self.caches.lock().expect("signal cache mutex poisoned");
        let mut out: Vec<(String, u64, Vec<ReportedEpisode>)> = caches
            .by_key
            .iter()
            .filter(|(key, _)| key.is_bus_errors())
            .filter_map(|(key, cache)| {
                Some((
                    key.bus_id.clone()?,
                    cache.error_count() as u64,
                    cache.reported.clone(),
                ))
            })
            .collect();
        out.sort_by(|a, b| a.0.cmp(&b.0));
        out
    }

    /// Every error frame `bus`'s series has counted, or `0` for a bus with
    /// none — what a fresh report store continues from over a restored
    /// capture, so the series never steps back.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    pub fn bus_error_total(&self, bus: &str) -> u64 {
        let caches = self.caches.lock().expect("signal cache mutex poisoned");
        caches
            .by_key
            .get(&SignalKey::bus_errors(bus.to_string()))
            .map_or(0, |c| c.error_count() as u64)
    }

    /// The episodes of `buses` at `gap_seconds` that intersect
    /// `[from_seconds, to_seconds]`, at most `max_markers` of them — what
    /// a plot draws one marker each for.
    ///
    /// Read off the same per-bus episode list the Events panel's page
    /// merges ([`Self::with_episodes`]), folded the same way (so the
    /// list is never rebuilt for asking at the same gap). The window is a binary search on each
    /// bus's chronological list; when more episodes intersect it than
    /// `max_markers`, the gap doubles and the slice merges at it until
    /// they fit (`bus_error_episodes::fit_window`) — a long window reads
    /// as fewer, longer episodes, never a cap. The gap the answer is
    /// folded at comes back with it.
    ///
    /// `complete` as [`Self::with_episodes`]' (ADR 0049); the fit runs
    /// under the one hold of the cache lock that reads the lists (ADR
    /// 0048).
    pub fn bus_error_episodes_in_window(
        &self,
        buses: &[&str],
        from_seconds: f64,
        to_seconds: f64,
        gap_seconds: f64,
        max_markers: usize,
    ) -> EpisodeWindow {
        self.with_episodes(buses, gap_seconds, |lists, complete| {
            let fitted = bus_error_episodes::fit_window(
                lists,
                gap_seconds,
                from_seconds,
                to_seconds,
                max_markers,
            );
            EpisodeWindow {
                error_count: fitted.episodes.iter().map(|(_, e)| e.count()).sum(),
                episodes: fitted.episodes,
                gap_seconds: fitted.gap,
                complete,
            }
        })
    }

    /// Fold `buses`' episode lists at `gap_seconds` up to their error
    /// series within one serve's budget, then hand `read` each bus's list
    /// (in `buses` order, oldest first) and whether every one had reached
    /// the end of its series — under one hold of the cache lock.
    ///
    /// An episode is a burst of errors on one bus in which each error
    /// follows the last by less than the gap; a silence of at least the
    /// gap ends it ([`crate::bus_error_episodes`]). Each carries its first
    /// and last error's time and ordinal, so its count, span and rate —
    /// and an id, the last error's ordinal, that names a real sample of
    /// the series.
    ///
    /// The episodes are derived from the bus's error series
    /// ([`Self::bus_error_windows`]'s), which the episode reports fill
    /// as they arrive ([`Self::record_bus_errors`]). Each bus's list is
    /// folded **incrementally** from level 0: a
    /// cursor at the next unfolded slot means the live edge appends
    /// without a rescan. A list that does not exist yet — the first ask,
    /// a restore (the list is never persisted), a clear — or that was
    /// derived at another gap is rebuilt from level 0 in bounded steps,
    /// each under one short hold of the cache lock, until the budget runs
    /// out; the `bool` handed to `read` says whether it got to the end.
    ///
    /// `gap_seconds` must be positive; the commands bound it by the
    /// setting's limits.
    pub fn with_episodes<R>(
        &self,
        buses: &[&str],
        gap_seconds: f64,
        read: impl FnOnce(&[&[Episode]], bool) -> R,
    ) -> R {
        let keys = self.ensure_bus_error_caches(buses);
        let budget = self.serve_limit();
        // At least one step per serve, so a serve whose budget is already
        // spent still makes progress on the episodes.
        loop {
            let (folded, done) = self.fold_episodes(&keys, gap_seconds);
            if done || budget.spend(folded) {
                break;
            }
        }
        let caches = self.caches.lock().expect("signal cache mutex poisoned");
        let mut folded_all = true;
        let lists: Vec<&[Episode]> = keys
            .iter()
            .map(|key| {
                let cache = key.as_ref().and_then(|k| caches.by_key.get(k));
                if let Some((cache, list)) = cache.and_then(|c| Some((c, c.episodes.as_ref()?))) {
                    folded_all &= list.next_slot >= cache.levels[0].len();
                    list.episodes()
                } else {
                    folded_all = false;
                    &[]
                }
            })
            .collect();
        read(&lists, folded_all)
    }

    /// One bounded step of [`Self::with_episodes`]' derivation: under
    /// one hold of the cache lock, fold at most [`EPISODE_CHUNK_SAMPLES`]
    /// level-0 samples into each key's episode list at `gap_seconds`,
    /// starting it afresh when it is missing or at another gap. Returns
    /// how many samples it folded and whether every list has reached the
    /// end of its series.
    ///
    /// The hold is one chunk per bus (ADR 0048): reading 16-byte samples
    /// off level 0 and comparing each against the gap, no decoding.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    fn fold_episodes(&self, keys: &[Option<SignalKey>], gap_seconds: f64) -> (usize, bool) {
        let mut caches = self.caches.lock().expect("signal cache mutex poisoned");
        let mut folded = 0;
        let mut done = true;
        let mut revised = false;
        for key in keys.iter().flatten() {
            let Some(cache) = caches.by_key.get_mut(key) else {
                continue;
            };
            let level = &cache.levels[0];
            let list = cache
                .episodes
                .get_or_insert_with(|| EpisodeList::new(gap_seconds));
            if list.gap().to_bits() != gap_seconds.to_bits() {
                *list = EpisodeList::new(gap_seconds);
                revised = true;
            }
            // A front-trim may have taken slots never folded; they are
            // gone from the series, so the fold carries on from what is
            // left.
            let from = list.next_slot.max(level.first_slot());
            let to = level.len().min(from + EPISODE_CHUNK_SAMPLES);
            revised |= to > from;
            for slot in from..to {
                let (t, n) = level.get(slot);
                // The value is the error's ordinal: a whole count.
                list.push(t, n as u64);
            }
            list.next_slot = to;
            folded += to - from;
            done &= to >= level.len();
        }
        caches.episode_revision += u64::from(revised);
        (folded, done)
    }

    /// Create an error-series cache for every bus in `buses` that has
    /// none, stamped with its fingerprint (ADR 0047), and return their
    /// keys in `buses` order.
    fn ensure_bus_error_caches(&self, buses: &[&str]) -> Vec<Option<SignalKey>> {
        let mut caches = self.caches.lock().expect("signal cache mutex poisoned");
        let Caches { root, by_key, .. } = &mut *caches;
        buses
            .iter()
            .map(|bus| {
                let key = SignalKey::bus_errors((*bus).to_string());
                by_key.entry(key.clone()).or_insert_with(|| {
                    let mut cache = SignalCache::new(root, &key_prefix(&key), None);
                    cache.encoding = Some(signal_fingerprint::bus_errors(bus));
                    cache
                });
                Some(key)
            })
            .collect()
    }

    /// Catch `keys` up within the serve's budget and read each one's
    /// window — the half of [`Self::slice_many`] that does not depend on
    /// how the keys were named.
    fn serve_keys(
        &self,
        keys: &[Option<SignalKey>],
        from_seconds: f64,
        to_seconds: f64,
        max_points: usize,
        store: &TraceStore,
        dbs: &DecodeModel<'_>,
    ) -> ServedWindows {
        // One tip for the whole batch, and the same one completeness is
        // judged against — so "complete" means "caught up to the capture
        // this serve read", not to a tip that moved under it.
        let store_len = store.len();
        let limit = self.serve_limit();
        let math = math_ids(keys, dbs.math());
        // A math series' operands are caught up with the batch, in the
        // same decode pass, and then folded — so one round trip answers
        // the whole batch however deep the math goes.
        let mut decode = keys.to_vec();
        decode.extend(math_operand_keys(&math, dbs.math()));
        self.catch_up_keys(&decode, store_len, dbs, &store_fetch(store), &limit);
        if !math.is_empty() {
            self.fold_math(&math, dbs, capture_span(store), store_len, &limit);
        }
        let mut caches = self.caches.lock().expect("signal cache mutex poisoned");
        let mut series = Vec::with_capacity(keys.len());
        let mut extrapolated = Vec::with_capacity(keys.len());
        let mut decimated = Vec::with_capacity(keys.len());
        for key in keys {
            // A query that names no series (a busless DBC-backed one) and
            // one whose cache has gone are answered the same way: an
            // empty window in its own slot, so the answer stays
            // index-parallel with the batch.
            let Some(cache) = key.as_ref().and_then(|k| caches.by_key.get_mut(k)) else {
                series.push(Vec::new());
                extrapolated.push(Vec::new());
                decimated.push(false);
                continue;
            };
            // Something asked this pyramid for samples, so it has earned
            // its disk this session ([`CacheUsage`]).
            cache.read = true;
            let (window, reduced) = cache.window_served(from_seconds, to_seconds, max_points);
            decimated.push(reduced);
            // Classified here rather than in the reducer: which
            // stretches of a window have no data behind them is a fact
            // about the series, not about the serve that asked.
            extrapolated.push(cache.extrapolated_spans(&window, from_seconds, to_seconds));
            series.push(window);
        }
        ServedWindows {
            series,
            extrapolated,
            decimated,
            complete: caught_up(&caches, keys, store_len),
        }
    }

    /// Every math series the model defines, whole and undecimated —
    /// `(id, display name, unit, samples)`, in the registry's order.
    ///
    /// The export analogue of [`Self::file_signal_series`], and the
    /// reason it cannot be that function's shape: a file-backed series
    /// is already in the cache the moment its capture is imported,
    /// while a math series is computed by a serve and its pyramid is
    /// session-scoped — so this has to *drive the fill* rather than
    /// read what happens to be there. A math signal nobody has plotted
    /// still exports.
    pub fn math_series(
        &self,
        store: &TraceStore,
        dbs: &DecodeModel<'_>,
    ) -> Vec<(String, String, String, Vec<SamplePoint>)> {
        let resolved: Vec<_> = dbs.math().iter().collect();
        if resolved.is_empty() {
            return Vec::new();
        }
        let queries: Vec<CacheQuery<'_>> = resolved
            .iter()
            .map(|r| CacheQuery {
                bus_id: None,
                message_id: 0,
                extended: false,
                signal_name: &r.definition.id,
                file_backed: false,
                math: true,
            })
            .collect();
        let keys = self.ensure_caches(&queries, dbs);
        let store_len = store.len();
        let limit = self.serve_limit();
        let math = math_ids(&keys, dbs.math());
        let mut decode = keys.clone();
        decode.extend(math_operand_keys(&math, dbs.math()));
        self.catch_up_keys(&decode, store_len, dbs, &store_fetch(store), &limit);
        if !math.is_empty() {
            self.fold_math(&math, dbs, capture_span(store), store_len, &limit);
        }
        let caches = self.caches.lock().expect("signal cache mutex poisoned");
        resolved
            .iter()
            .zip(&keys)
            .filter_map(|(r, key)| {
                let cache = key.as_ref().and_then(|k| caches.by_key.get(k))?;
                let samples = cache.all_samples();
                if samples.is_empty() {
                    return None;
                }
                Some((
                    r.definition.id.clone(),
                    r.definition.name.clone(),
                    r.unit.clone(),
                    samples,
                ))
            })
            .collect()
    }

    /// What a *row* of a signal view needs about each math series in
    /// `queries` ([`MathLatest`]), as against the window a plot asks
    /// for.
    ///
    /// Runs the same prologue [`Self::slice_many`] does — catch the
    /// operands up, fold the math — because a math pyramid is
    /// session-scoped and materialises only on a serve (it is not
    /// persisted; rebuilding it reads samples that are already
    /// decoded). A view that never asked for one has nothing to read.
    /// The fill is incremental with a watermark, so a second call over
    /// a grown capture pays for the tail alone.
    ///
    /// Every query must name a math series; anything else answers
    /// `None` in its own slot, so the result stays index-parallel with
    /// the batch.
    pub fn math_latest(
        &self,
        queries: &[CacheQuery<'_>],
        store: &TraceStore,
        dbs: &DecodeModel<'_>,
    ) -> Vec<Option<MathLatest>> {
        if queries.is_empty() {
            return Vec::new();
        }
        let keys = self.ensure_caches(queries, dbs);
        let store_len = store.len();
        let limit = self.serve_limit();
        let math = math_ids(&keys, dbs.math());
        let mut decode = keys.clone();
        decode.extend(math_operand_keys(&math, dbs.math()));
        self.catch_up_keys(&decode, store_len, dbs, &store_fetch(store), &limit);
        if !math.is_empty() {
            self.fold_math(&math, dbs, capture_span(store), store_len, &limit);
        }
        let mut caches = self.caches.lock().expect("signal cache mutex poisoned");
        keys.iter()
            .map(|key| {
                let cache = key.as_ref().and_then(|k| caches.by_key.get_mut(k))?;
                cache.read = true;
                let newest = cache.latest()?;
                // A user-authored constant is two points spanning the
                // capture, not a series sampled at `2/span` Hz.
                let constant = cache.math.as_ref().is_some_and(|m| m.constant);
                Some(MathLatest {
                    newest,
                    count: cache.sample_count(),
                    rate: if constant { None } else { cache.rate() },
                })
            })
            .collect()
    }

    /// The signal's all-time value extent `(lo, hi)` over every decoded
    /// sample, catching the cache up to the store's tip first. `None`
    /// when no matching frame has decoded yet. This is the host-owned
    /// y-extent the plot's auto-normalisation reads — a scalar model
    /// fact (ADR 0025), so the frontend reads it instead of latching a
    /// widen-only range in a React ref. `bus_id` scoping matches
    /// [`Self::slice`].
    pub fn min_max(
        &self,
        bus_id: Option<&str>,
        message_id: u32,
        extended: bool,
        signal_name: &str,
        store: &TraceStore,
        dbs: &DecodeModel<'_>,
    ) -> Option<(f64, f64)> {
        let query = CacheQuery {
            bus_id,
            message_id,
            extended,
            signal_name,
            file_backed: false,
            math: false,
        };
        self.min_max_many(std::slice::from_ref(&query), store, dbs)
            .pop()
            .flatten()
    }

    /// [`Self::min_max`] over a whole batch, index-parallel with
    /// `queries` — and, like [`Self::slice_many`], one catch-up pass per
    /// message rather than one per signal, bounded by
    /// `CATCH_UP_SERVE_BUDGET`.
    ///
    /// The extent of a series still catching up is the extent of what has
    /// decoded so far — it widens as the rebuild advances, exactly as it
    /// does while a live capture grows. It carries no completeness of its
    /// own: this rides the same round-trip as [`Self::slice_many`] over
    /// the same caches, and that is where the caller reads whether the
    /// answer is settled.
    pub fn min_max_many(
        &self,
        queries: &[CacheQuery<'_>],
        store: &TraceStore,
        dbs: &DecodeModel<'_>,
    ) -> Vec<Option<(f64, f64)>> {
        let keys = self.ensure_caches(queries, dbs);
        let limit = self.serve_limit();
        let math = math_ids(&keys, dbs.math());
        let mut decode = keys.clone();
        decode.extend(math_operand_keys(&math, dbs.math()));
        let store_len = store.len();
        self.catch_up_keys(&decode, store_len, dbs, &store_fetch(store), &limit);
        if !math.is_empty() {
            self.fold_math(&math, dbs, capture_span(store), store_len, &limit);
        }
        let mut caches = self.caches.lock().expect("signal cache mutex poisoned");
        keys.iter()
            .map(|key| {
                let cache = caches.by_key.get_mut(key.as_ref()?)?;
                cache.read = true;
                cache.extent()
            })
            .collect()
    }

    /// Bring every math series in `ids` up to date with its operands,
    /// in dependency order, within the serve's remaining budget.
    ///
    /// This is the math half of the provenance rule. A DBC-backed
    /// series fills from frames and a file-backed one from an import; a
    /// math series fills from **its operands' level-0 samples** — the
    /// raw series, never a pyramid level, because the stateful
    /// functions would otherwise give a different answer at every zoom.
    /// Everything downstream is the same store, the same pyramid, the
    /// same paged serve.
    ///
    /// `ids` must be dependency-ordered ([`math_ids`]), so a series
    /// computed from another reads one this same call has already
    /// advanced.
    ///
    /// `capture_span` is the capture's `(first, live edge)` in seconds,
    /// which only the zero-operand [`MathFunction::HLine`] reads — it
    /// has no operand timeline of its own to follow.
    fn fold_math(
        &self,
        ids: &[String],
        dbcs: &DecodeModel<'_>,
        capture_span: Option<(f64, f64)>,
        store_len: usize,
        limit: &ServeLimit,
    ) {
        for id in ids {
            let Some(resolved) = dbcs.math().get(id) else {
                continue;
            };
            let key = SignalKey::math(id.clone());
            // Round after round until the series has read everything
            // its operands hold, or the serve runs out of budget and
            // answers with the prefix (ADR 0049).
            while let Some(progress) = self.fold_math_round(&key, resolved, capture_span, store_len)
            {
                if progress == 0 || limit.spend(progress) {
                    break;
                }
            }
        }
    }

    /// One round of one math series' fill: read a chunk of each
    /// operand, compute, append. Returns how much the round moved —
    /// rows appended plus operand samples consumed — or `None` when the
    /// series has gone from under the serve.
    ///
    /// Unlike the decode path, the inputs here are pyramids in this
    /// very map, so reading them *is* holding the lock and there is no
    /// off-lock phase to move the arithmetic into. What bounds the hold
    /// instead is the round: [`MATH_CHUNK_SAMPLES`] per operand, with
    /// the lock released and the budget charged between rounds (ADR
    /// 0048).
    fn fold_math_round(
        &self,
        key: &SignalKey,
        resolved: &ResolvedMath,
        capture_span: Option<(f64, f64)>,
        store_len: usize,
    ) -> Option<usize> {
        let mut caches = self.caches.lock().expect("signal cache mutex poisoned");
        // Taken out rather than cloned: a trailing window's running
        // sums are the largest thing here, and a round must not pay to
        // copy them. Nothing can remove the entry while the lock is
        // held, so it always goes back.
        let mut fill = caches.by_key.get_mut(key)?.math.take()?;
        let mine_last = caches.by_key.get(key).and_then(SignalCache::latest);

        let (mut points, consumed) = match &resolved.definition.function {
            // Neither of these is a function of the operands' samples
            // over time, and neither reads a chunk.
            MathFunction::HLine { value } => (
                hline_points(*value, mine_last.map(|s| s.t_seconds), capture_span),
                0,
            ),
            MathFunction::Statistic {
                statistic,
                percentile,
            } => statistic_round(&caches, &mut fill, *statistic, *percentile),
            function => streaming_round(&caches, &mut fill, function, store_len),
        };
        // The output scaling runs here rather than inside each round, so
        // every function gets it once and none can forget it — a
        // constant series is scaled exactly like a computed one.
        if !resolved.output_affine.is_identity() {
            for point in &mut points {
                point.value = resolved.output_affine.apply(point.value);
            }
        }

        let cache = caches.by_key.get_mut(key).expect("held across the lock");
        if !points.is_empty() {
            if fill.constant {
                // A capture-constant series is one line and the round
                // returned the whole of it, so it replaces what is
                // there rather than leaving a staircase of the partial
                // answers behind it ([`SignalCache::rewrite`], which
                // folds its own).
                cache.rewrite(&points);
            } else {
                for point in &points {
                    cache.push_sample(point.t_seconds, point.value);
                }
                cache.fold();
            }
            caches.dirty = true;
        }
        let progress = points.len() + consumed;
        caches
            .by_key
            .get_mut(key)
            .expect("held across the lock")
            .math = Some(fill);
        Some(progress)
    }
}

/// One streaming round: merge the operands' unread samples onto the
/// shared timeline and run the kernel over the block.
///
/// The cursor advances by what the **merge** consumed, not by what the
/// chunk held: a merge stops at the slowest operand's newest sample, so
/// samples past that watermark are read again next round, once the
/// slowest has caught up ([`math_kernels::merge_hold`]).
fn streaming_round(
    caches: &Caches,
    fill: &mut MathFill,
    function: &MathFunction,
    store_len: usize,
) -> (Vec<SamplePoint>, usize) {
    let chunks = read_operands(caches, &fill.operands, &fill.cursors, store_len);
    let slices: Vec<&[SamplePoint]> = chunks.iter().map(|c| c.samples.as_slice()).collect();
    let newest: Vec<Option<f64>> = chunks.iter().map(|c| c.newest).collect();
    // A **set**'s membership is the pattern's whole catalog match, and
    // a real catalog holds far more signals than any capture carries:
    // a member whose decode is caught up and has still produced nothing
    // is absent, and must not hold the fold at "no rows ever" (the
    // strict rule would). A pair or single operand stays strict — the
    // function is meaningless without it.
    let lenient = function.arity() == crate::math_signals::Arity::Set;
    let absent: Vec<bool> = chunks
        .iter()
        .map(|c| lenient && c.newest.is_none() && c.caught_up)
        .collect();
    let mut merged = math_kernels::merge_hold(&slices, &mut fill.held, &newest, &absent);
    // Each operand into the definition's target unit (and through
    // whatever the user typed by hand) **before** the function sees it —
    // which is what lets one set hold milliamps beside amps. An
    // identity affine costs one comparison per column and no multiply.
    for (column, affine) in merged.block.columns.iter_mut().zip(&fill.affines) {
        math_kernels::scale(column, *affine);
    }
    let values = math_kernels::apply(function, &merged.block, &mut fill.carry);
    let points: Vec<SamplePoint> = merged
        .block
        .t
        .iter()
        .zip(&values)
        .map(|(t_seconds, value)| SamplePoint {
            t_seconds: *t_seconds,
            value: *value,
        })
        .collect();
    let mut consumed = 0;
    for ((chunk, cursor), took) in chunks.iter().zip(&mut fill.cursors).zip(&merged.consumed) {
        *cursor = chunk.read_from + took;
        consumed += took;
    }
    // Still owed whatever the chunks left behind, and whatever the
    // watermark held back.
    fill.pending = chunks
        .iter()
        .zip(&fill.cursors)
        .any(|(chunk, cursor)| chunk.more || *cursor < chunk.cursor);
    (points, consumed)
}

/// One round of a capture-constant statistic.
///
/// The statistic is over **every sample the operand has decoded**, so
/// it is recomputed whenever the operand has grown — which is what the
/// cursor tracks here, rather than a consumption point. A round returns
/// the **whole line** at the answer it has now, spanning the operand,
/// and its caller *replaces* the series with it
/// ([`SignalCache::rewrite`]): a capture reaches a serve in pieces, so
/// the earlier rounds' answers are partial statistics that must not
/// survive as a staircase under the line. Empty means the operand has
/// not grown, so the answer cannot have moved.
fn statistic_round(
    caches: &Caches,
    fill: &mut MathFill,
    statistic: crate::math_signals::Statistic,
    percentile: f64,
) -> (Vec<SamplePoint>, usize) {
    fill.pending = false;
    let (Some(key), Some(cursor)) = (fill.operands.first(), fill.cursors.first().copied()) else {
        return (Vec::new(), 0);
    };
    let Some(cache) = caches.by_key.get(key) else {
        return (Vec::new(), 0);
    };
    let level = &cache.levels[0];
    // Nothing new to reduce over: the answer cannot have moved.
    if level.len() <= cursor || level.live_len() == 0 {
        return (Vec::new(), 0);
    }
    let mut values: Vec<f64> = (level.first_slot()..level.len())
        .map(|k| level.get(k).1)
        .collect();
    // The same pre-function operand scaling the streaming path applies,
    // on the one path that does not go through a merged block.
    math_kernels::scale(
        &mut values,
        fill.affines
            .first()
            .copied()
            .unwrap_or(crate::units::Affine::IDENTITY),
    );
    let read = values.len();
    let Some(value) = math_kernels::statistic(values, statistic, percentile) else {
        return (Vec::new(), 0);
    };
    let (first, last) = cache.time_span().unwrap_or((0.0, 0.0));
    fill.cursors[0] = level.len();
    // The line starts where the operand does and ends at its newest
    // sample — the whole line, because the caller replaces rather than
    // appends.
    (constant_line(value, first, last), read)
}

/// The two points a capture-constant series is: `value` held from
/// `first` to `last`, collapsing to one point on a span of no width
/// (a capture of a single frame).
fn constant_line(value: f64, first: f64, last: f64) -> Vec<SamplePoint> {
    let mut points = vec![SamplePoint {
        t_seconds: first,
        value,
    }];
    if last > first {
        points.push(SamplePoint {
            t_seconds: last,
            value,
        });
    }
    points
}

/// The whole line a horizontal line is this round, or empty when the
/// capture has not grown past what the series already spans.
///
/// An `hline` has no operands, so it has no timeline of its own to
/// follow: it takes the capture's, anchored at the capture's start and
/// extended to the live edge. Like a statistic's, the line is returned
/// whole and *replaces* the series ([`SignalCache::rewrite`]) rather
/// than being appended to it, so a live capture leaves two points
/// behind rather than one per serve.
fn hline_points(
    value: f64,
    mine_last: Option<f64>,
    capture_span: Option<(f64, f64)>,
) -> Vec<SamplePoint> {
    let Some((first, last)) = capture_span else {
        return Vec::new();
    };
    if mine_last.is_some_and(|held| last <= held) {
        return Vec::new();
    }
    constant_line(value, first, last)
}

/// One stretch of a served window across which the renderer draws
/// something the data does not support — `SignalCache::extrapolated_spans`
/// computes them, and ADR 0026 says how they render.
///
/// Half-open in intent but reported as a closed `[from, to]` interval in
/// seconds, because what a renderer needs is the two x positions to style
/// between. A span's ends are either a real sample time or a window edge.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ExtrapolatedSpan {
    pub from_seconds: f64,
    pub to_seconds: f64,
}

/// What [`SignalCacheStore::bus_error_episodes_in_window`] answers.
#[derive(Debug, Clone, PartialEq)]
pub struct EpisodeWindow {
    /// The episodes intersecting the window, chronological by first time:
    /// `(index into the requested buses, episode)`.
    pub episodes: Vec<(usize, Episode)>,
    /// The gap they are folded at — the one asked for, or that doubled
    /// as often as it took to fit the marker budget.
    pub gap_seconds: f64,
    /// The error frames those episodes hold, summed — what a view says
    /// the window's bus errors number, without counting anything itself.
    pub error_count: u64,
    /// `false` while any bus's error series, or its episode list, is
    /// still behind the capture (ADR 0049).
    pub complete: bool,
}

/// One batch serve: the windows, and whether the caches behind them had
/// finished catching up when it answered (ADR 0049).
pub struct ServedWindows {
    /// One window per query, index-parallel with the batch.
    pub series: Vec<Vec<SamplePoint>>,
    /// One list of extrapolated stretches per query, index-parallel with
    /// [`Self::series`] and in ascending time order. The model's answer
    /// to "which parts of this window is the view about to draw without
    /// data behind them" — see `SignalCache::extrapolated_spans`.
    pub extrapolated: Vec<Vec<ExtrapolatedSpan>>,
    /// Whether each window was decimated, index-parallel with
    /// [`Self::series`]. `false` is a window served at its series' own
    /// sample times — it fit the budget, or none was set.
    pub decimated: Vec<bool>,
    /// `true` when every queried signal's decode cursor reached the store
    /// tip this serve read — the windows are the whole answer for their
    /// range. `false` when the serve ran out of budget first: the windows
    /// hold the prefix decoded so far and a further serve continues from
    /// there.
    ///
    /// This is the token that makes a partial serve first-class (ADR
    /// 0049). Since a catch-up runs off the lock (ADR 0048) a caller can
    /// observe a series mid-rebuild, so a non-empty window has never been
    /// evidence that the series is finished; asking the model is.
    pub complete: bool,
}

/// Whether every cache named by `keys` has decoded through `store_len`.
/// A key with no cache counts as not caught up — the only way a
/// DBC-backed one is missing is a clear between the catch-up and this
/// read, and the caller asking again is right.
///
/// A **file-backed** key is complete as soon as its series exists: the
/// import filled it in one pass that ran to the end of the channel
/// group, so there is never a prefix to come back for. A file-backed key
/// with no cache is a signal this capture doesn't have, which is also a
/// settled answer.
fn caught_up(caches: &Caches, keys: &[Option<SignalKey>], store_len: usize) -> bool {
    keys.iter()
        .flatten()
        .all(|key| key_caught_up(caches, key, store_len, 0))
}

/// One key's completeness, following a math series into its operands.
///
/// A **math** key is caught up when its fill has consumed everything
/// its operands hold *and* every one of those operands is itself caught
/// up — so a serve over a math series whose input is still decoding
/// reports the partial answer ADR 0049 asks for, rather than a
/// finished-looking curve over half a capture. The walk is bounded by
/// [`MATH_MAX_DEPTH`] against a hand-edited cycle, exactly as the
/// fingerprint's is.
fn key_caught_up(caches: &Caches, key: &SignalKey, store_len: usize, depth: usize) -> bool {
    // Neither a file-backed series nor a bus's error series is filled by
    // a catch-up: each is complete as it stands.
    if key.is_file_backed() || key.is_bus_errors() {
        return true;
    }
    let Some(cache) = caches.by_key.get(key) else {
        return false;
    };
    let Some(fill) = &cache.math else {
        return cache.next_index >= store_len;
    };
    if fill.pending || depth >= MATH_MAX_DEPTH {
        return false;
    }
    fill.operands
        .iter()
        .all(|operand| key_caught_up(caches, operand, store_len, depth + 1))
}

/// The capture's `(first, live edge)` in seconds — the timeline a
/// zero-operand [`MathFunction::HLine`] spans, since it has none of its
/// own. `None` for a capture with no frames.
#[allow(clippy::cast_precision_loss)]
fn capture_span(store: &TraceStore) -> Option<(f64, f64)> {
    let snapshot = store.status_snapshot();
    let first = snapshot.first_index_ts_ns?;
    let anchors = store.window_anchors(snapshot.first_index);
    let last = anchors.live_edge_ns.unwrap_or(first).max(first);
    Some((first as f64 / 1e9, last as f64 / 1e9))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::signal_fingerprint::DbcScope;
    use crate::trace_store::RawTraceFrame;
    use cannet_core::{CanFramePayload, Direction};
    use tempfile::TempDir;

    #[test]
    fn pyramid_scratch_usage_sums_bytes_files_and_depth() {
        // The scratch-footprint diagnostic (ADR 0002 DS-8) reads this
        // module's own pyramid accounting: total bytes, file count, and the
        // deepest level parsed from the `.l{n}` names it writes. Nested dirs
        // recurse; a non-level file still counts toward bytes/files but not
        // depth.
        let dir = TempDir::new().unwrap();
        let d = dir.path();
        std::fs::write(d.join("sig.s00000100.dead.l0.0000"), vec![0u8; 300]).unwrap();
        std::fs::write(d.join("sig.s00000100.dead.l1.0000"), vec![0u8; 150]).unwrap();
        std::fs::write(d.join("sig.s00000100.dead.l2.0000"), vec![0u8; 70]).unwrap();
        std::fs::write(d.join("not-a-level"), vec![0u8; 5]).unwrap();
        let (bytes, files, depth) = pyramid_scratch_usage(d);
        assert_eq!(bytes, 525); // 300 + 150 + 70 + 5
        assert_eq!(files, 4);
        assert_eq!(depth, 3); // levels l0, l1, l2 → depth 3
                              // A missing dir reads as empty, not a panic.
        assert_eq!(pyramid_scratch_usage(&d.join("absent")), (0, 0, 0));
    }

    /// The bus test frames arrive on unless a test says otherwise. The
    /// store holds no bus-less frame, so every test frame names one;
    /// the tests that care which bus use `ab_frame_on`.
    const TEST_BUS: &str = "bus0";

    fn dummy(ts_ns: u64, id: u32, payload: Vec<u8>) -> RawTraceFrame {
        RawTraceFrame {
            timestamp_ns: ts_ns,
            channel: 0,
            id,
            extended: false,
            direction: Direction::Rx,
            payload: CanFramePayload::Classic(payload),
            bus_id: Some(TEST_BUS.to_string()),
        }
    }

    const TEST_DBC: &str = "VERSION \"\"\n\nNS_ :\n\nBS_:\n\nBU_:\n\nBO_ 256 Msg: 8 Vector__XXX\n SG_ X : 0|16@1+ (1,0) [0|0] \"\" Vector__XXX\n\n";

    fn load_dbc() -> Database {
        Database::parse(TEST_DBC).unwrap()
    }

    /// One second in nanoseconds — keeps the test data using
    /// whole-second timestamps so the seconds-based slice bounds read
    /// naturally.
    const S: u64 = 1_000_000_000;

    #[test]
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    fn slice_decodes_lazily_and_returns_only_the_requested_range() {
        let store = TraceStore::new();
        // Mix of id 256 (decodes via the DBC) and id 999 (doesn't).
        // Id-256 samples land at t = 0, 2, 3, 5 seconds.
        store.append(dummy(0, 256, vec![1, 0, 0, 0, 0, 0, 0, 0]));
        store.append(dummy(S, 999, vec![0, 0, 0, 0, 0, 0, 0, 0]));
        store.append(dummy(2 * S, 256, vec![2, 0, 0, 0, 0, 0, 0, 0]));
        store.append(dummy(3 * S, 256, vec![3, 0, 0, 0, 0, 0, 0, 0]));
        store.append(dummy(4 * S, 999, vec![0, 0, 0, 0, 0, 0, 0, 0]));
        store.append(dummy(5 * S, 256, vec![4, 0, 0, 0, 0, 0, 0, 0]));
        let db = load_dbc();
        let dbs = &on_test_bus(&[&db]);
        let tmp = TempDir::new().unwrap();
        let cache = SignalCacheStore::new(tmp.path());

        // Full time range — all four id-256 samples. `max_points = 0`
        // disables decimation, so the raw level-0 window comes back.
        let all = cache.slice(Some(TEST_BUS), 256, false, "X", 0.0, 10.0, 0, &store, dbs);
        assert_eq!(
            all.iter().map(|p| p.value as u32).collect::<Vec<_>>(),
            vec![1, 2, 3, 4]
        );

        // Narrow time range [2.5, 4.5): only the id-256 sample at t = 3
        // is in range. The ±2 boundary widening also pulls in samples
        // at t = 0 / 2 (just before) and t = 5 (just after), giving
        // uPlot the last-known-coming-in value and the next-going-out
        // value to draw a line across.
        let mid = cache.slice(Some(TEST_BUS), 256, false, "X", 2.5, 4.5, 0, &store, dbs);
        assert_eq!(
            mid.iter().map(|p| p.value as u32).collect::<Vec<_>>(),
            vec![1, 2, 3, 4]
        );

        // Very narrow zoom that contains zero matches: the slice still
        // returns the boundary samples on each side, so the plot draws
        // a line across the canvas instead of going blank.
        let narrow = cache.slice(Some(TEST_BUS), 256, false, "X", 0.5, 1.5, 0, &store, dbs);
        assert_eq!(
            narrow.iter().map(|p| p.value as u32).collect::<Vec<_>>(),
            vec![1, 2, 3]
        );

        // Append a new sample — catch-up extends the cached series.
        store.append(dummy(6 * S, 256, vec![5, 0, 0, 0, 0, 0, 0, 0]));
        let all2 = cache.slice(Some(TEST_BUS), 256, false, "X", 0.0, 10.0, 0, &store, dbs);
        assert_eq!(
            all2.iter().map(|p| p.value as u32).collect::<Vec<_>>(),
            vec![1, 2, 3, 4, 5]
        );

        // Clear drops the cache; the next slice rebuilds it.
        cache.clear();
        let after = cache.slice(Some(TEST_BUS), 256, false, "X", 0.0, 10.0, 0, &store, dbs);
        assert_eq!(after.len(), 5);
    }

    #[test]
    fn min_max_tracks_all_time_extent_and_catches_up() {
        // The per-signal min/max latch is the host-owned y-extent the
        // plot's auto-normalisation reads (ADR 0025: a scalar model
        // fact, not a windowed accessor). It is all-time and widen-only:
        // a later in-range sample never shrinks it, a new extreme grows
        // it, and a fresh append is caught up on the next call.
        let store = TraceStore::new();
        store.append(dummy(0, 256, vec![3, 0, 0, 0, 0, 0, 0, 0]));
        store.append(dummy(S, 256, vec![1, 0, 0, 0, 0, 0, 0, 0]));
        store.append(dummy(2 * S, 256, vec![5, 0, 0, 0, 0, 0, 0, 0]));
        let db = load_dbc();
        let dbs = &on_test_bus(&[&db]);
        let tmp = TempDir::new().unwrap();
        let cache = SignalCacheStore::new(tmp.path());

        assert_eq!(
            cache.min_max(Some(TEST_BUS), 256, false, "X", &store, dbs),
            Some((1.0, 5.0))
        );
        // A later sample inside the latch doesn't shrink it.
        store.append(dummy(3 * S, 256, vec![2, 0, 0, 0, 0, 0, 0, 0]));
        assert_eq!(
            cache.min_max(Some(TEST_BUS), 256, false, "X", &store, dbs),
            Some((1.0, 5.0))
        );
        // A new extreme widens it.
        store.append(dummy(4 * S, 256, vec![9, 0, 0, 0, 0, 0, 0, 0]));
        assert_eq!(
            cache.min_max(Some(TEST_BUS), 256, false, "X", &store, dbs),
            Some((1.0, 9.0))
        );
    }

    #[test]
    fn min_max_is_none_for_a_signal_nothing_has_decoded() {
        let store = TraceStore::new();
        store.append(dummy(0, 256, vec![1, 0, 0, 0, 0, 0, 0, 0]));
        let db = load_dbc();
        let dbs = &on_test_bus(&[&db]);
        let tmp = TempDir::new().unwrap();
        let cache = SignalCacheStore::new(tmp.path());
        // Unknown id and unknown signal both have no decoded samples.
        assert!(cache
            .min_max(Some(TEST_BUS), 999, false, "X", &store, dbs)
            .is_none());
        assert!(cache
            .min_max(Some(TEST_BUS), 256, false, "Nope", &store, dbs)
            .is_none());
    }

    #[test]
    fn unknown_signal_returns_empty_and_doesnt_panic() {
        let store = TraceStore::new();
        store.append(dummy(0, 256, vec![0; 8]));
        let db = load_dbc();
        let dbs = &on_test_bus(&[&db]);
        let tmp = TempDir::new().unwrap();
        let cache = SignalCacheStore::new(tmp.path());
        let nope = cache.slice(Some(TEST_BUS), 256, false, "Nope", 0.0, 1.0, 0, &store, dbs);
        assert!(nope.is_empty());
        let no_id = cache.slice(Some(TEST_BUS), 42, false, "X", 0.0, 1.0, 0, &store, dbs);
        assert!(no_id.is_empty());
    }

    #[test]
    fn bus_id_scoping_keeps_per_bus_series_independent() {
        // Two frames sharing wire channel 0 and the same arbitration
        // id but tagged with different buses get sliced into two
        // independent cached series.
        let store = TraceStore::new();
        let mut a = dummy(0, 256, vec![1, 0, 0, 0, 0, 0, 0, 0]);
        a.bus_id = Some("p".into());
        let mut b = dummy(S, 256, vec![2, 0, 0, 0, 0, 0, 0, 0]);
        b.bus_id = Some("c".into());
        let mut c2 = dummy(2 * S, 256, vec![3, 0, 0, 0, 0, 0, 0, 0]);
        c2.bus_id = Some("p".into());
        store.append(a);
        store.append(b);
        store.append(c2);
        let db = load_dbc();
        let pc = bus_set(&["p", "c"]);
        let dbs = &assigned_to(&[&db], &pc);
        let tmp = TempDir::new().unwrap();
        let cache = SignalCacheStore::new(tmp.path());
        let on_p = cache.slice(Some("p"), 256, false, "X", 0.0, 10.0, 0, &store, dbs);
        assert_eq!(
            on_p.iter().map(|p| p.value).collect::<Vec<_>>(),
            vec![1.0, 3.0]
        );
        let on_c = cache.slice(Some("c"), 256, false, "X", 0.0, 10.0, 0, &store, dbs);
        assert_eq!(on_c.iter().map(|p| p.value).collect::<Vec<_>>(), vec![2.0]);
        // A query naming no bus resolves nothing. This assertion used
        // to read the other way — `None` was the legacy "any bus" path
        // and took every frame regardless of tag, so one series mixed
        // two buses' samples. A decoded value has exactly one
        // definition, on one bus (ADR 0054), and no assignment can
        // contain "no bus", so a DBC-backed series that names none has
        // nothing to decode.
        let any = cache.slice(None, 256, false, "X", 0.0, 10.0, 0, &store, dbs);
        assert!(any.is_empty(), "a series naming no bus decoded something");
    }

    /// A 16-bit LE value packed into the low two payload bytes — the
    /// `X` signal of `TEST_DBC` (`0|16@1+`). Lets the pyramid tests drive
    /// specific decoded values, including a spike.
    fn val_frame(ts_ns: u64, v: u16) -> RawTraceFrame {
        let [b0, b1] = v.to_le_bytes();
        dummy(ts_ns, 256, vec![b0, b1, 0, 0, 0, 0, 0, 0])
    }

    // ---- Semantics one decode pass per message must preserve ---------
    //
    // A cached series is defined by *which* database decodes its signal,
    // which frames its bus scoping admits, and where its decode cursor
    // sits — all three are per-signal facts even when several signals
    // ride the same message. These pin them from the outside (through
    // `slice`), so they hold whoever does the decoding underneath.

    const DBC_HEADER: &str = "VERSION \"\"\n\nNS_ :\n\nBS_:\n\nBU_:\n";

    /// [`TEST_BUS`] as an assignment set, borrowable for any lifetime —
    /// a `DbcScope` names the buses a database is assigned to, and every
    /// test frame arrives on this one.
    static TEST_BUS_SCOPE: std::sync::LazyLock<Vec<String>> =
        std::sync::LazyLock::new(|| vec![TEST_BUS.to_string()]);

    /// The loaded set assigned to the bus the test frames arrive on —
    /// what a test that isn't about scoping wants, now that a database
    /// assigned to no bus decodes nothing.
    fn on_test_bus<'a>(dbs: &[&'a Database]) -> DecodeModel<'a> {
        assigned_to(dbs, &TEST_BUS_SCOPE)
    }

    /// An empty loaded set — for the tests that persist or invalidate
    /// with no database in play at all.
    fn no_dbcs<'a>() -> DecodeModel<'a> {
        DecodeModel::plain(Vec::new())
    }

    /// Stand-in loaded paths for the hand-built test sets. A
    /// [`DbcScope`] carries the identity a per-signal pick names, so
    /// every set needs one per database — positional, so `dbs[0]` is
    /// always `a.dbc`.
    const TEST_DBC_PATHS: [&str; 4] = ["a.dbc", "b.dbc", "c.dbc", "d.dbc"];

    /// The loaded set assigned to `buses`, as scopes.
    fn scope_list<'a>(dbs: &[&'a Database], buses: &'a [String]) -> Vec<DbcScope<'a>> {
        dbs.iter()
            .enumerate()
            .map(|(i, db)| DbcScope {
                path: TEST_DBC_PATHS[i],
                db,
                buses,
            })
            .collect()
    }

    /// The loaded set assigned to `buses` — for the tests that name the
    /// buses their frames arrive on rather than using [`TEST_BUS`].
    fn assigned_to<'a>(dbs: &[&'a Database], buses: &'a [String]) -> DecodeModel<'a> {
        DecodeModel::plain(scope_list(dbs, buses))
    }

    /// The [`TEST_BUS`] set with `signal` of message 256 pinned to the
    /// database loaded under `path` — one user-made ambiguity pick.
    fn picked_on_test_bus<'a>(dbs: &[&'a Database], signal: &str, path: &str) -> DecodeModel<'a> {
        let mut picks = crate::signal_fingerprint::SignalDbcPicks::new();
        picks.insert(
            crate::signal_snapshot::signal_identity(Some(TEST_BUS), 256, false, signal, false),
            path.to_owned(),
        );
        DecodeModel::new(scope_list(dbs, &TEST_BUS_SCOPE), std::sync::Arc::new(picks))
    }

    /// `buses` as an assignment set.
    fn bus_set(buses: &[&str]) -> Vec<String> {
        buses.iter().map(|b| (*b).to_string()).collect()
    }

    /// Defines message 256 with **only** `A`, at unit scale.
    fn dbc_a_only() -> Database {
        Database::parse(&format!(
            "{DBC_HEADER}\nBO_ 256 Msg: 8 Vector__XXX\n \
             SG_ A : 0|16@1+ (1,0) [0|0] \"\" Vector__XXX\n"
        ))
        .unwrap()
    }

    /// Defines the same message 256 with `A` at ten times the scale, and
    /// with a second signal `B` the other database doesn't have.
    fn dbc_a_and_b() -> Database {
        Database::parse(&format!(
            "{DBC_HEADER}\nBO_ 256 Msg: 8 Vector__XXX\n \
             SG_ A : 0|16@1+ (10,0) [0|0] \"\" Vector__XXX\n \
             SG_ B : 16|16@1+ (1,0) [0|0] \"\" Vector__XXX\n"
        ))
        .unwrap()
    }

    /// A frame of message 256 carrying `A` in bytes 0-1 and `B` in 2-3.
    fn ab_frame(ts_ns: u64, a: u16, b: u16) -> RawTraceFrame {
        let ([a0, a1], [b0, b1]) = (a.to_le_bytes(), b.to_le_bytes());
        dummy(ts_ns, 256, vec![a0, a1, b0, b1, 0, 0, 0, 0])
    }

    #[test]
    #[allow(clippy::float_cmp)]
    fn first_dbc_wins_per_signal_not_per_message() {
        // Decode provenance is resolved **per signal**: each signal
        // takes the first loaded database that yields *it*, not
        // the first that happens to define the message. Here the first
        // database defines the message but only signal `A`, so `A` comes
        // from it (unit scale, not the second database's ×10) while `B`
        // — which it cannot produce — falls through to the second.
        // Deciding provenance once per message would silently rescale
        // `A` or lose `B` entirely.
        let store = TraceStore::new();
        store.append(ab_frame(0, 3, 100));
        store.append(ab_frame(S, 4, 200));
        let (first, second) = (dbc_a_only(), dbc_a_and_b());
        let tmp = TempDir::new().unwrap();
        let cache = SignalCacheStore::new(tmp.path());
        let dbs = &on_test_bus(&[&first, &second]);
        let a = cache.slice(
            Some(TEST_BUS),
            256,
            false,
            "A",
            f64::MIN,
            f64::MAX,
            0,
            &store,
            dbs,
        );
        let b = cache.slice(
            Some(TEST_BUS),
            256,
            false,
            "B",
            f64::MIN,
            f64::MAX,
            0,
            &store,
            dbs,
        );
        assert_eq!(
            a.iter().map(|p| p.value).collect::<Vec<_>>(),
            vec![3.0, 4.0]
        );
        assert_eq!(
            b.iter().map(|p| p.value).collect::<Vec<_>>(),
            vec![100.0, 200.0]
        );

        // Load priority is the whole rule: reverse it and `A` takes the
        // ×10 scaling from what is now the first database.
        let tmp2 = TempDir::new().unwrap();
        let cache2 = SignalCacheStore::new(tmp2.path());
        let dbs = &on_test_bus(&[&second, &first]);
        let a = cache2.slice(
            Some(TEST_BUS),
            256,
            false,
            "A",
            f64::MIN,
            f64::MAX,
            0,
            &store,
            dbs,
        );
        assert_eq!(
            a.iter().map(|p| p.value).collect::<Vec<_>>(),
            vec![30.0, 40.0]
        );
    }

    #[test]
    #[allow(clippy::float_cmp)]
    fn a_signals_database_pick_outranks_load_order() {
        // The ambiguity pick: both databases define `A` in message 256,
        // the first at unit scale and the second ×10, and load order
        // would settle it silently for the first. A pick naming the
        // second is what the user's choice means — that database
        // decodes this signal — so the samples are the second's.
        let store = TraceStore::new();
        store.append(ab_frame(0, 3, 100));
        store.append(ab_frame(S, 4, 200));
        let (first, second) = (dbc_a_only(), dbc_a_and_b());
        let tmp = TempDir::new().unwrap();
        let cache = SignalCacheStore::new(tmp.path());
        let picked = &picked_on_test_bus(&[&first, &second], "A", "b.dbc");
        let a = cache.slice(
            Some(TEST_BUS),
            256,
            false,
            "A",
            f64::MIN,
            f64::MAX,
            0,
            &store,
            picked,
        );
        assert_eq!(
            a.iter().map(|p| p.value).collect::<Vec<_>>(),
            vec![30.0, 40.0],
            "the picked database's scaling, not load order's"
        );

        // A pick is per signal, not per message: `B` rides the same
        // message and takes the load-order answer as it always did.
        let b = cache.slice(
            Some(TEST_BUS),
            256,
            false,
            "B",
            f64::MIN,
            f64::MAX,
            0,
            &store,
            picked,
        );
        assert_eq!(
            b.iter().map(|p| p.value).collect::<Vec<_>>(),
            vec![100.0, 200.0]
        );
    }

    #[test]
    #[allow(clippy::float_cmp)]
    fn a_pick_naming_a_database_that_does_not_define_the_signal_is_ignored() {
        // A pick can go stale — the database it names is unassigned,
        // removed, or edited until it no longer defines the signal. It
        // must fall back to the load-order default, never silence a
        // signal something still decodes.
        let store = TraceStore::new();
        store.append(ab_frame(0, 3, 100));
        let (first, second) = (dbc_a_only(), dbc_a_and_b());
        let tmp = TempDir::new().unwrap();
        let cache = SignalCacheStore::new(tmp.path());
        // `a.dbc` (the first) defines `A` but not `B`, so a pick of it
        // for `B` names a database that cannot answer.
        let picked = &picked_on_test_bus(&[&first, &second], "B", "a.dbc");
        let b = cache.slice(
            Some(TEST_BUS),
            256,
            false,
            "B",
            f64::MIN,
            f64::MAX,
            0,
            &store,
            picked,
        );
        assert_eq!(b.iter().map(|p| p.value).collect::<Vec<_>>(), vec![100.0]);
    }

    #[test]
    #[allow(clippy::float_cmp)]
    fn a_pick_retires_the_pyramid_the_other_database_decoded() {
        // The cache half of the pick, and the one that would be a
        // silent wrong answer if it were missed: a pyramid already
        // built under the load-order default holds the *other*
        // database's samples. The pick changes the encoding
        // fingerprint, so `invalidate_dbcs` retires that pyramid and the
        // next serve rebuilds it — no sample of the old scaling
        // survives the change.
        let store = TraceStore::new();
        store.append(ab_frame(0, 3, 100));
        store.append(ab_frame(S, 4, 200));
        let (first, second) = (dbc_a_only(), dbc_a_and_b());
        let tmp = TempDir::new().unwrap();
        let cache = SignalCacheStore::new(tmp.path());
        let serve = |model: &DecodeModel<'_>| {
            cache
                .slice(
                    Some(TEST_BUS),
                    256,
                    false,
                    "A",
                    f64::MIN,
                    f64::MAX,
                    0,
                    &store,
                    model,
                )
                .iter()
                .map(|p| p.value)
                .collect::<Vec<_>>()
        };

        let plain = on_test_bus(&[&first, &second]);
        assert_eq!(serve(&plain), vec![3.0, 4.0], "load order decodes first");

        let picked = picked_on_test_bus(&[&first, &second], "A", "b.dbc");
        cache.invalidate_dbcs(&picked);
        assert_eq!(
            serve(&picked),
            vec![30.0, 40.0],
            "a stale pyramid served the retired database's samples"
        );

        // And back: reverting to the default restores the encoding the
        // parked pyramid was decoded under, so it revives rather than
        // re-decoding into a third answer.
        cache.invalidate_dbcs(&plain);
        assert_eq!(serve(&plain), vec![3.0, 4.0]);
    }

    /// The same `ab_frame` payload, carried on a named bus.
    fn ab_frame_on(bus: &str, ts_ns: u64, a: u16, b: u16) -> RawTraceFrame {
        RawTraceFrame {
            bus_id: Some(bus.to_string()),
            ..ab_frame(ts_ns, a, b)
        }
    }

    #[test]
    #[allow(clippy::float_cmp)]
    fn a_scoped_database_never_decodes_another_bus() {
        // Load priority does not outrank bus scoping. Both databases
        // define `A` in message 256 — the first at unit scale, the
        // second ×10 — and each is scoped to one bus, so the same
        // message id names a *different* signal instance per bus (two
        // copies of one ECU is the case this exists for). The series on
        // `powertrain` must read the first database and the series on
        // `chassis` the second, rather than both taking whichever
        // database loaded first.
        let store = TraceStore::new();
        store.append(ab_frame_on("powertrain", 0, 3, 100));
        store.append(ab_frame_on("chassis", S, 4, 200));
        let (first, second) = (dbc_a_only(), dbc_a_and_b());
        let (pt, ch) = (vec!["powertrain".to_string()], vec!["chassis".to_string()]);
        let dbs = &DecodeModel::plain(vec![
            DbcScope {
                path: TEST_DBC_PATHS[0],
                db: &first,
                buses: &pt,
            },
            DbcScope {
                path: TEST_DBC_PATHS[1],
                db: &second,
                buses: &ch,
            },
        ]);
        let tmp = TempDir::new().unwrap();
        let cache = SignalCacheStore::new(tmp.path());
        let pt_a = cache.slice(
            Some("powertrain"),
            256,
            false,
            "A",
            f64::MIN,
            f64::MAX,
            0,
            &store,
            dbs,
        );
        let ch_a = cache.slice(
            Some("chassis"),
            256,
            false,
            "A",
            f64::MIN,
            f64::MAX,
            0,
            &store,
            dbs,
        );
        assert_eq!(pt_a.iter().map(|p| p.value).collect::<Vec<_>>(), vec![3.0]);
        assert_eq!(ch_a.iter().map(|p| p.value).collect::<Vec<_>>(), vec![40.0]);

        // `B` exists only in the chassis-scoped database, so a
        // powertrain series never resolves it — the scoping decides
        // what the signal *is*, not just what it scales to.
        let pt_b = cache.slice(
            Some("powertrain"),
            256,
            false,
            "B",
            f64::MIN,
            f64::MAX,
            0,
            &store,
            dbs,
        );
        assert!(pt_b.is_empty(), "chassis-only signal decoded on powertrain");
    }

    #[test]
    fn a_series_naming_no_bus_decodes_nothing() {
        // **This test used to assert the opposite.** It was
        // `an_unscoped_series_decodes_each_frame_by_its_own_bus`, and it
        // pinned the legacy "any bus" path: a series with `bus_id: None`
        // took frames from every bus and each was decoded by the
        // databases assigned to the bus it arrived on, so one series
        // carried unit-scale samples from `powertrain` and ×10 samples
        // from `chassis`.
        //
        // That contradicted two things at once. A decoded value has
        // exactly one definition — one signal, one message, one
        // database, one bus (ADR 0054) — and such a series had several;
        // and the samples were unreachable by the fingerprint, which
        // already reports no definition at all for a busless series, so
        // no DBC edit could invalidate them. Bus assignment governs
        // decode and no assignment can contain "no bus", so the series
        // resolves nothing. It is kept and reported, not deleted: the
        // signal mapping panel shows it as Not Decoded and is where the
        // user re-points it at a bus.
        let store = TraceStore::new();
        store.append(ab_frame_on("powertrain", 0, 3, 100));
        store.append(ab_frame_on("chassis", S, 4, 200));
        let (first, second) = (dbc_a_only(), dbc_a_and_b());
        let (pt, ch) = (vec!["powertrain".to_string()], vec!["chassis".to_string()]);
        let dbs = &DecodeModel::plain(vec![
            DbcScope {
                path: TEST_DBC_PATHS[0],
                db: &first,
                buses: &pt,
            },
            DbcScope {
                path: TEST_DBC_PATHS[1],
                db: &second,
                buses: &ch,
            },
        ]);
        let tmp = TempDir::new().unwrap();
        let cache = SignalCacheStore::new(tmp.path());
        let a = cache.slice(None, 256, false, "A", f64::MIN, f64::MAX, 0, &store, dbs);
        assert!(a.is_empty(), "a series naming no bus decoded something");
    }

    #[test]
    fn a_scoped_database_ignores_frames_from_outside_its_scope() {
        // `dbc_applies`'s other half: a database scoped to one bus does
        // not decode a frame that arrived on another. Nothing else in
        // the set defines the message, so the series stays empty rather
        // than falling back to a database whose scope the frame is
        // outside of.
        //
        // This used to be stated with a bus-less frame; the store no
        // longer holds one, so the case it guards is now a frame on a
        // *different* bus.
        let store = TraceStore::new();
        store.append(ab_frame_on("chassis", 0, 3, 100));
        let db = dbc_a_only();
        let pt = vec!["powertrain".to_string()];
        let dbs = &DecodeModel::plain(vec![DbcScope {
            path: TEST_DBC_PATHS[0],
            db: &db,
            buses: &pt,
        }]);
        let tmp = TempDir::new().unwrap();
        let cache = SignalCacheStore::new(tmp.path());
        let a = cache.slice(
            Some(TEST_BUS),
            256,
            false,
            "A",
            f64::MIN,
            f64::MAX,
            0,
            &store,
            dbs,
        );
        assert!(a.is_empty(), "a scoped DBC decoded another bus's frame");
    }

    /// One multiplexed message: a selector plus two signals that decode
    /// only in their own selector group.
    fn dbc_muxed() -> Database {
        Database::parse(&format!(
            "{DBC_HEADER}\nBO_ 512 MuxMsg: 8 Vector__XXX\n \
             SG_ Sel M : 0|8@1+ (1,0) [0|0] \"\" Vector__XXX\n \
             SG_ M0 m0 : 8|16@1+ (1,0) [0|0] \"\" Vector__XXX\n \
             SG_ M1 m1 : 8|16@1+ (1,0) [0|0] \"\" Vector__XXX\n"
        ))
        .unwrap()
    }

    fn mux_frame(ts_ns: u64, selector: u8, v: u16) -> RawTraceFrame {
        let [b0, b1] = v.to_le_bytes();
        RawTraceFrame {
            id: 512,
            ..dummy(ts_ns, 512, vec![selector, b0, b1, 0, 0, 0, 0, 0])
        }
    }

    #[test]
    #[allow(clippy::float_cmp)]
    fn a_muxed_signal_only_takes_the_frames_of_its_selector_group() {
        // Two signals of one message whose frame sets are disjoint: the
        // multiplexor gates each to its own selector group, so neither
        // series may pick up the other's frames.
        let store = TraceStore::new();
        store.append(mux_frame(0, 0, 10));
        store.append(mux_frame(S, 1, 11));
        store.append(mux_frame(2 * S, 0, 12));
        store.append(mux_frame(3 * S, 1, 13));
        let db = dbc_muxed();
        let dbs = &on_test_bus(&[&db]);
        let tmp = TempDir::new().unwrap();
        let cache = SignalCacheStore::new(tmp.path());
        let m0 = cache.slice(
            Some(TEST_BUS),
            512,
            false,
            "M0",
            f64::MIN,
            f64::MAX,
            0,
            &store,
            dbs,
        );
        let m1 = cache.slice(
            Some(TEST_BUS),
            512,
            false,
            "M1",
            f64::MIN,
            f64::MAX,
            0,
            &store,
            dbs,
        );
        assert_eq!(
            m0.iter()
                .map(|p| (p.t_seconds, p.value))
                .collect::<Vec<_>>(),
            vec![(0.0, 10.0), (2.0, 12.0)]
        );
        assert_eq!(
            m1.iter()
                .map(|p| (p.t_seconds, p.value))
                .collect::<Vec<_>>(),
            vec![(1.0, 11.0), (3.0, 13.0)]
        );
        // The selector itself is a plain signal of the same message and
        // takes every frame.
        let sel = cache.slice(
            Some(TEST_BUS),
            512,
            false,
            "Sel",
            f64::MIN,
            f64::MAX,
            0,
            &store,
            dbs,
        );
        assert_eq!(sel.len(), 4);
    }

    #[test]
    #[allow(clippy::float_cmp)]
    fn a_standard_and_an_extended_id_are_separate_series() {
        // The same raw arbitration id on a standard and an extended
        // frame are different messages, decoded by different `BO_`
        // entries. They must never share a series.
        let db = Database::parse(&format!(
            "{DBC_HEADER}\nBO_ 256 StdMsg: 8 Vector__XXX\n \
             SG_ X : 0|16@1+ (1,0) [0|0] \"\" Vector__XXX\n\
             \nBO_ 2147483904 ExtMsg: 8 Vector__XXX\n \
             SG_ X : 0|16@1+ (100,0) [0|0] \"\" Vector__XXX\n"
        ))
        .unwrap();
        let dbs = &on_test_bus(&[&db]);
        let store = TraceStore::new();
        store.append(val_frame(0, 1));
        store.append(RawTraceFrame {
            extended: true,
            ..val_frame(S, 2)
        });
        store.append(val_frame(2 * S, 3));
        let tmp = TempDir::new().unwrap();
        let cache = SignalCacheStore::new(tmp.path());
        let std_series = cache.slice(
            Some(TEST_BUS),
            256,
            false,
            "X",
            f64::MIN,
            f64::MAX,
            0,
            &store,
            dbs,
        );
        let ext_series = cache.slice(
            Some(TEST_BUS),
            256,
            true,
            "X",
            f64::MIN,
            f64::MAX,
            0,
            &store,
            dbs,
        );
        assert_eq!(
            std_series.iter().map(|p| p.value).collect::<Vec<_>>(),
            vec![1.0, 3.0]
        );
        assert_eq!(
            ext_series.iter().map(|p| p.value).collect::<Vec<_>>(),
            vec![200.0]
        );
    }

    #[test]
    #[allow(clippy::float_cmp, clippy::cast_possible_truncation)]
    fn a_signal_first_asked_for_mid_capture_still_reads_from_frame_zero() {
        // Two signals of one message whose decode cursors are far apart:
        // the first was plotted from the start, the second is added once
        // the capture is already running. The newcomer must read the
        // whole history, and the incumbent must not re-read the frames
        // it has already folded into its pyramid.
        let store = TraceStore::new();
        for i in 0..100u64 {
            store.append(ab_frame(i * S, i as u16, 1000 + i as u16));
        }
        let (first, second) = (dbc_a_only(), dbc_a_and_b());
        let dbs = &on_test_bus(&[&first, &second]);
        let tmp = TempDir::new().unwrap();
        let cache = SignalCacheStore::new(tmp.path());
        let a = cache.slice(
            Some(TEST_BUS),
            256,
            false,
            "A",
            f64::MIN,
            f64::MAX,
            0,
            &store,
            dbs,
        );
        assert_eq!(a.len(), 100);

        for i in 100..150u64 {
            store.append(ab_frame(i * S, i as u16, 1000 + i as u16));
        }
        // `B` joins here, 100 frames behind `A`.
        let b = cache.slice(
            Some(TEST_BUS),
            256,
            false,
            "B",
            f64::MIN,
            f64::MAX,
            0,
            &store,
            dbs,
        );
        assert_eq!(
            b.iter().map(|p| p.value).collect::<Vec<_>>(),
            (0..150).map(|i| f64::from(1000 + i)).collect::<Vec<_>>(),
        );
        let a = cache.slice(
            Some(TEST_BUS),
            256,
            false,
            "A",
            f64::MIN,
            f64::MAX,
            0,
            &store,
            dbs,
        );
        assert_eq!(
            a.iter().map(|p| p.value).collect::<Vec<_>>(),
            (0..150).map(f64::from).collect::<Vec<_>>(),
            "no frame decoded twice and none skipped",
        );
    }

    #[test]
    #[allow(clippy::cast_possible_truncation)]
    fn fit_data_over_large_capture_returns_bounded_points() {
        // Far more samples than the canvas budget: a "fit data" serve
        // must read a coarse pyramid level and return O(max_points), not
        // re-materialize the whole raw series.
        let store = TraceStore::new();
        let n = 50_000u64;
        for i in 0..n {
            store.append(val_frame(i * S, (i % 1000) as u16));
        }
        let db = load_dbc();
        let dbs = &on_test_bus(&[&db]);
        let tmp = TempDir::new().unwrap();
        // Unbounded: under the default `CATCH_UP_SERVE_BUDGET` (150 ms)
        // this serve races the catch-up decode, so the point count — and
        // whether the assertion below holds — depends on how much of the
        // 50,000 samples the runner managed to decode before the deadline
        // rather than on the code. Serving with no deadline makes the
        // catch-up run to completion before answering, so the count is a
        // deterministic function of the data.
        let cache = SignalCacheStore::new_unbounded(tmp.path());

        let max_points = 200;
        let fit = cache.slice(
            Some(TEST_BUS),
            256,
            false,
            "X",
            f64::MIN,
            f64::MAX,
            max_points,
            &store,
            dbs,
        );
        // decimate_min_max keeps up to four points per bucket (first,
        // min, max, last — see its rustdoc), bounding output to
        // 4*max_buckets, not 2*max_buckets + 2.
        assert!(
            fit.len() <= 4 * max_points,
            "fit returned {} points, expected ≤ {}",
            fit.len(),
            4 * max_points,
        );
        // And far fewer than the raw series — the whole point.
        assert!(fit.len() < n as usize / 10);
    }

    #[test]
    #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
    fn decimation_preserves_spikes() {
        // One extreme sample buried in a flat series must survive a
        // coarse fit-data serve — per-bucket min/max keeps the argmax.
        let store = TraceStore::new();
        let n = 20_000u64;
        let spike_at = 12_345u64;
        for i in 0..n {
            let v = if i == spike_at { 60_000 } else { 1 };
            store.append(val_frame(i * S, v));
        }
        let db = load_dbc();
        let dbs = &on_test_bus(&[&db]);
        let tmp = TempDir::new().unwrap();
        let cache = SignalCacheStore::new(tmp.path());

        let fit = cache.slice(
            Some(TEST_BUS),
            256,
            false,
            "X",
            f64::MIN,
            f64::MAX,
            100,
            &store,
            dbs,
        );
        assert!(
            fit.iter().any(|p| (p.value - 60_000.0).abs() < 0.5),
            "spike (60000) lost during decimation; got max {:?}",
            fit.iter().map(|p| p.value).fold(f64::MIN, f64::max),
        );
        // The spike's timestamp is preserved too (not snapped to a bucket
        // edge): its bucket's argmax is the spike sample itself.
        assert!(fit
            .iter()
            .any(|p| (p.t_seconds - (spike_at * S) as f64 / 1e9).abs() < 0.5),);
    }

    /// Build a 100 Hz series of `values` sample by sample, folding as a
    /// live catch-up does, and serve it whole at `max_points` — the
    /// shape every held-code test below reads. Returns the serve and the
    /// window's upper edge (one second past the newest sample, so the
    /// window is padded the way the plot pads it).
    #[allow(clippy::cast_precision_loss)]
    fn serve_codes(
        dir: &Path,
        base: &str,
        values: &[f64],
        max_points: usize,
    ) -> (Vec<SamplePoint>, f64) {
        let mut cache = SignalCache::new(dir, base, None);
        for (i, &v) in values.iter().enumerate() {
            cache.push_sample(i as f64 / 100.0, v);
            cache.fold();
        }
        let to = cache.latest().expect("series has samples").t_seconds + 1.0;
        (cache.window(0.0, to, max_points), to)
    }

    /// A **held** code that spans one served column survives the serve
    /// with its code, at every alignment of the run against the column
    /// grid and at every pyramid depth the serve reads — the guarantee
    /// an enum lane and the single-enum ribbon rest on (ADR 0026).
    ///
    /// The scenario is the one the categorical serve was introduced
    /// against: a 100 Hz code series cycling `0..=5` on every sample,
    /// with one held run of code 3 in the middle. Code 3 is the
    /// adversarial value — strictly between the codes its neighbours
    /// carry, so neither a bucket's argmin nor its argmax, which is
    /// exactly what a min/max envelope discards.
    ///
    /// `max_points` is one point per canvas pixel column, and the fetch
    /// window is padded by the same fraction the budget is, so
    /// `window / max_points` is one served column. Two depths:
    ///
    /// - **301.3 s at 2248 points** (one column is 13.4 samples), served
    ///   off pyramid level 1. Decimating by point index rather than by
    ///   time column lost a run up to 1.49 columns wide here.
    /// - **80 s at 75 points** (one column is 108 samples), served off
    ///   level 3, where a level point's gap to its neighbour can exceed a
    ///   column. Without refining those gaps from the finer levels a run
    ///   of 2.2 columns vanished.
    #[test]
    #[allow(
        clippy::float_cmp,
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss
    )]
    fn a_held_code_one_served_column_wide_survives_the_serve_at_every_alignment() {
        // (samples, budget, hold lengths, offsets swept, offset step)
        type Case = (
            usize,
            usize,
            &'static [usize],
            std::ops::Range<usize>,
            usize,
        );
        const HELD_CODE: f64 = 3.0;
        let dir = TempDir::new().unwrap();
        let cases: [Case; 2] = [
            (30_130, 2248, &[14, 21, 28, 43], 0..48, 1),
            (8000, 75, &[109, 130], 0..130, 2),
        ];
        for (n, max_points, holds, offsets, step) in cases {
            let control: Vec<f64> = (0..n).map(|i| (i % 6) as f64).collect();
            let (control_serve, to) =
                serve_codes(dir.path(), &format!("c{n}"), &control, max_points);
            let column = to / max_points as f64;
            // Served decimated, and bounded by the reduction's four points
            // per column.
            assert!(control_serve.len() > max_points);
            assert!(
                control_serve.len() <= 4 * max_points,
                "{}",
                control_serve.len()
            );
            for &hold in holds {
                assert!(
                    hold as f64 / 100.0 >= column,
                    "hold {hold} is under a column"
                );
                for offset in offsets.clone().step_by(step) {
                    let start = n / 2 + offset;
                    let values: Vec<f64> = (0..n)
                        .map(|i| {
                            if (start..start + hold).contains(&i) {
                                HELD_CODE
                            } else {
                                (i % 6) as f64
                            }
                        })
                        .collect();
                    let (served, _) = serve_codes(
                        dir.path(),
                        &format!("n{n}h{hold}o{offset}"),
                        &values,
                        max_points,
                    );
                    let (from, until) = (start as f64 / 100.0, (start + hold) as f64 / 100.0);
                    assert!(
                        served.iter().any(|p| p.value == HELD_CODE
                            && p.t_seconds >= from
                            && p.t_seconds < until),
                        "a {:.2}-column hold at {max_points} points was dropped at offset {offset}",
                        (until - from) / column,
                    );
                }
            }
        }
    }

    /// Where the code is too narrow to survive, **the change still
    /// does**: every served column in which the raw series changed value
    /// has a served value change in that column or the one beside it, so
    /// no zoom level draws an enum as holding one value across a stretch
    /// where it did not (ADR 0026). And every run spanning a column
    /// keeps its code, over data that is not adversarial by construction.
    ///
    /// Random held codes `0..=5` of up to three columns each, every one
    /// followed by a blip narrower than a column, at the two depths of
    /// the test above. A served change can land one column off because
    /// a pyramid point is a bucket's extreme, carrying that sample's own
    /// timestamp from anywhere in its bucket; closing that last column
    /// needs a level-0 read at every column edge, which is the full
    /// capture at a wide zoom.
    #[test]
    #[allow(
        clippy::float_cmp,
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss
    )]
    fn every_raw_change_shows_as_a_served_change_within_a_column() {
        let dir = TempDir::new().unwrap();
        for (n, max_points) in [(30_130usize, 2248usize), (8000, 75)] {
            for seed in 0..6u64 {
                let mut x = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
                let mut rnd = move || {
                    x ^= x << 13;
                    x ^= x >> 7;
                    x ^= x << 17;
                    x
                };
                let column_samples = (n + 100) as u64 / max_points as u64;
                let mut values = Vec::with_capacity(n);
                while values.len() < n {
                    let hold = 1 + rnd() % (3 * column_samples);
                    let code = (rnd() % 6) as f64;
                    values.extend(std::iter::repeat_n(code, hold as usize));
                    let blip = 1 + rnd() % (column_samples - 1);
                    let code = (rnd() % 6) as f64;
                    values.extend(std::iter::repeat_n(code, blip as usize));
                }
                values.truncate(n);
                let (served, to) = serve_codes(
                    dir.path(),
                    &format!("r{max_points}s{seed}"),
                    &values,
                    max_points,
                );
                let column = to / max_points as f64;
                let column_of = |t: f64| (t / column).floor() as i64;
                let served_changes: std::collections::BTreeSet<i64> = served
                    .windows(2)
                    .filter(|w| w[1].value != w[0].value)
                    .map(|w| column_of(w[1].t_seconds))
                    .collect();
                for i in 1..n {
                    if values[i] == values[i - 1] {
                        continue;
                    }
                    let c = column_of(i as f64 / 100.0);
                    assert!(
                        (c - 1..=c + 1).any(|k| served_changes.contains(&k)),
                        "seed {seed} at {max_points} points: column {c} changed but the serve holds",
                    );
                }
                // Runs whose hold spans a column keep their code.
                let mut start = 0;
                for i in 1..=n {
                    if i < n && values[i] == values[start] {
                        continue;
                    }
                    let (from, until) = (start as f64 / 100.0, i as f64 / 100.0);
                    if until - from >= column {
                        assert!(
                            served.iter().any(|p| p.value == values[start]
                                && p.t_seconds >= from
                                && p.t_seconds < until),
                            "seed {seed} at {max_points} points: a {:.2}-column run lost its code",
                            (until - from) / column,
                        );
                    }
                    start = i;
                }
            }
        }
    }

    /// The serve answers to the series' newest sample, at any point
    /// budget and at the length a long live session reaches.
    ///
    /// [`SignalCache::fold`] only promotes *complete* buckets, so a read
    /// off a coarse level stops short of the capture by up to that
    /// level's bucket span — a quantity that grows with capture length.
    /// A view drawing held states reads the gap as the signal having
    /// stopped; a line renderer draws a live plot that ends short of the
    /// live edge. [`SignalCache::level_points`] is what closes it, for
    /// both: a lane and a line over the same capture read the same
    /// serve, so their leading edges agree by construction.
    #[test]
    #[allow(
        clippy::float_cmp,
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss
    )]
    fn a_served_window_reaches_the_newest_sample_at_long_capture_length() {
        // 90 minutes of capture — deep enough that the whole-capture
        // window is read off a level several folds up (ten levels for the
        // 100 Hz series), which is where the un-folded tail is worth
        // seconds rather than milliseconds.
        const SPAN_SECONDS: f64 = 5400.0;
        let dir = TempDir::new().unwrap();
        let build = |base: &str, hz: f64, value: &dyn Fn(usize) -> f64| {
            let mut cache = SignalCache::new(dir.path(), base, None);
            for i in 0..(SPAN_SECONDS * hz) as usize {
                cache.push_sample(i as f64 / hz, value(i));
                cache.fold();
            }
            cache
        };
        // A fast varying series (two points per folded bucket, so the
        // pyramid is at its shallowest per sample) and a slow one held in
        // long runs (one point per bucket) — the two shapes a mixed plot
        // puts on its axes.
        let varying = build("varying", 100.0, &|i| (i as f64 / 500.0).sin());
        let held = build("held", 10.0, &|i| ((i / 4_000) % 4) as f64);

        for (name, cache) in [("varying", &varying), ("held", &held)] {
            let tip = cache.latest().expect("series has samples").t_seconds;
            // From the narrowest budget the plot ever asks for to a
            // full-width canvas: the coarser the read, the longer the
            // tail that has not folded yet.
            for max_points in [200usize, 720, 2248] {
                let envelope = cache.window(0.0, tip + 1.0, max_points);
                assert_eq!(
                    envelope.last().expect("non-empty").t_seconds,
                    tip,
                    "{name}: min/max serve stopped short at max_points {max_points}",
                );
            }
        }
    }

    #[test]
    #[allow(clippy::cast_possible_truncation)]
    fn zoom_in_reads_a_finer_level_than_fit_data() {
        // A narrow window over the same capture should serve more detail
        // (finer level) than the whole-capture fit — the level choice is
        // window-relative, not capture-relative.
        let store = TraceStore::new();
        let n = 40_000u64;
        for i in 0..n {
            store.append(val_frame(i * S, (i % 500) as u16));
        }
        let db = load_dbc();
        let dbs = &on_test_bus(&[&db]);
        let tmp = TempDir::new().unwrap();
        let cache = SignalCacheStore::new(tmp.path());

        let max_points = 100;
        // Whole capture.
        let fit = cache.slice(
            Some(TEST_BUS),
            256,
            false,
            "X",
            f64::MIN,
            f64::MAX,
            max_points,
            &store,
            dbs,
        );
        // A 500-sample-wide window (well under the level-0 count but over
        // max_points): served from a fine level, so every in-window raw
        // sample is representable.
        let from = 1000.0;
        let to = 1500.0;
        let zoom = cache.slice(
            Some(TEST_BUS),
            256,
            false,
            "X",
            from,
            to,
            max_points,
            &store,
            dbs,
        );
        // Both honour the budget — four points per served column at most
        // (first, last, min, max)…
        assert!(fit.len() <= 4 * max_points, "{}", fit.len());
        assert!(zoom.len() <= 4 * max_points, "{}", zoom.len());
        // …and the zoomed window's samples all fall in range (plus the ±2
        // boundary), confirming it's a window slice, not the whole series.
        let in_range = zoom
            .iter()
            .filter(|p| p.t_seconds >= from && p.t_seconds < to)
            .count();
        assert!(in_range > 0 && in_range <= 504);
    }

    // ---- Extrapolation classification (ADR 0026) ---------------------
    //
    // The owner's two tests for what counts as an extrapolated stretch,
    // each pinned at the serve seam, plus the coarse-zoom case that a
    // classification reading the *serve's* spacing instead of the raw
    // series' would get wrong.

    /// Serve one window and return its extrapolated spans as `(from, to)`
    /// pairs, rounded to milliseconds so the assertions read as times.
    fn extrapolated_serve(
        cache: &SignalCacheStore,
        from: f64,
        to: f64,
        max_points: usize,
        store: &TraceStore,
        dbs: &DecodeModel<'_>,
    ) -> Vec<(f64, f64)> {
        cache
            .slice_many(&[query_on(256, "X")], from, to, max_points, store, dbs)
            .extrapolated
            .pop()
            .unwrap_or_default()
            .into_iter()
            .map(|s| {
                (
                    (s.from_seconds * 1000.0).round() / 1000.0,
                    (s.to_seconds * 1000.0).round() / 1000.0,
                )
            })
            .collect()
    }

    /// A capture of `n` samples every `step_ns`, starting at `start_ns`,
    /// appended to `store`.
    fn append_cadence(store: &TraceStore, start_ns: u64, step_ns: u64, n: u64) {
        for i in 0..n {
            store.append(val_frame(start_ns + i * step_ns, (i % 7) as u16));
        }
    }

    /// Owner's test 1, the case the extent overdraw lands in: a lane or a
    /// line is held to its axis's last merged column, which is past its
    /// own last sample whenever a faster series shares the axis. The
    /// stretch from the series' last sample to the window's end is not
    /// bounded by a sample on its right, so it is extrapolation.
    #[test]
    fn the_stretch_past_a_series_last_sample_is_extrapolated() {
        let store = TraceStore::new();
        // 100 samples at 10 ms: the series ends at 0.99 s.
        append_cadence(&store, 0, S / 100, 100);
        let db = load_dbc();
        let dbs = &on_test_bus(&[&db]);
        let tmp = TempDir::new().unwrap();
        let cache = SignalCacheStore::new_unbounded(tmp.path());

        // A window running four seconds past the newest sample — what a
        // follow-live panel asks for when a faster signal is still
        // arriving.
        assert_eq!(
            extrapolated_serve(&cache, 0.0, 5.0, 600, &store, dbs),
            vec![(0.99, 5.0)],
            "the hold past the last sample is not labelled extrapolation",
        );
        // A window ending on the data has nothing past it to label, and
        // the dense cadence inside it holds no gap worth flagging.
        assert_eq!(
            extrapolated_serve(&cache, 0.0, 0.99, 600, &store, dbs),
            Vec::<(f64, f64)>::new(),
        );
    }

    /// Owner's test 1 again, at its other end: a series holding exactly
    /// one sample is drawn as a horizontal line across the whole window
    /// (`mergeSeries`), and *neither* wing is bounded by a second sample.
    /// Both are extrapolation.
    #[test]
    fn a_one_sample_series_is_extrapolated_on_both_sides() {
        let store = TraceStore::new();
        store.append(val_frame(S, 3));
        let db = load_dbc();
        let dbs = &on_test_bus(&[&db]);
        let tmp = TempDir::new().unwrap();
        let cache = SignalCacheStore::new_unbounded(tmp.path());

        assert_eq!(
            extrapolated_serve(&cache, 0.0, 5.0, 600, &store, dbs),
            vec![(0.0, 1.0), (1.0, 5.0)],
            "a one-sample series' two wings are both drawn without data",
        );
    }

    /// Owner's test 2: a gap longer than ten typical raw intervals is
    /// extrapolation even though a sample bounds it on each side. The
    /// held value across a stall is the renderer's guess, not a reading.
    #[test]
    fn an_interior_gap_beyond_ten_typical_intervals_is_extrapolated() {
        let store = TraceStore::new();
        // 100 samples at 10 ms (0 .. 0.99 s), five seconds of silence,
        // then 100 more at 10 ms (6.00 .. 6.99 s). Typical interval over
        // the series is 6.99 / 199 ≈ 35 ms, so the threshold is ~351 ms
        // and the 5.01 s stall is an order of magnitude past it.
        append_cadence(&store, 0, S / 100, 100);
        append_cadence(&store, 6 * S, S / 100, 100);
        let db = load_dbc();
        let dbs = &on_test_bus(&[&db]);
        let tmp = TempDir::new().unwrap();
        let cache = SignalCacheStore::new_unbounded(tmp.path());

        assert_eq!(
            extrapolated_serve(&cache, 0.0, 6.99, 600, &store, dbs),
            vec![(0.99, 6.0)],
            "the stall between two samples is not labelled extrapolation",
        );
    }

    /// The negative that the design constraint exists for: **a decimated
    /// serve's own spacing must not be read as the series' cadence.**
    ///
    /// Zoomed out, the serve answers off a coarse pyramid level, so its
    /// points sit a bucket span apart — hundreds of raw intervals. A
    /// classification comparing that spacing to the raw cadence would
    /// call every gap in every zoomed-out window extrapolation, striping
    /// the whole plot. The raw series is what decides: each of those
    /// gaps is full of samples the decimation dropped.
    #[test]
    fn a_coarse_zoom_serve_does_not_read_its_own_decimation_as_gaps() {
        let store = TraceStore::new();
        // 20 000 samples at 1 ms — a uniform 1 kHz series with no gap in
        // it at all, over 20 s.
        append_cadence(&store, 0, S / 1000, 20_000);
        let db = load_dbc();
        let dbs = &on_test_bus(&[&db]);
        let tmp = TempDir::new().unwrap();
        let cache = SignalCacheStore::new_unbounded(tmp.path());

        // Served at a 200-point budget over the whole capture: two orders
        // of magnitude of decimation, so consecutive served points are
        // ~50 ms apart against a 1 ms raw interval — every one of them
        // fifty times the threshold if the serve's spacing were trusted.
        let served = cache.slice_many(&[query_on(256, "X")], 0.0, 19.999, 200, &store, dbs);
        let points = &served.series[0];
        let widest = points
            .windows(2)
            .map(|w| w[1].t_seconds - w[0].t_seconds)
            .fold(0.0f64, f64::max);
        assert!(
            widest > 10.0 * (1.0 / 1000.0),
            "the fixture did not decimate: widest served gap {widest} s is inside the threshold, \
             so this test would pass without classifying anything",
        );
        assert_eq!(
            served.extrapolated[0],
            Vec::new(),
            "a decimated window's bucket spacing was read as gaps in the series",
        );
    }

    /// A serve says whether it decimated, so the plot's serve knows which
    /// windows it may place on the shared column grid and which are at
    /// the series' own sample times and must stay exact.
    #[test]
    fn a_serve_says_which_windows_it_decimated() {
        let store = TraceStore::new();
        append_cadence(&store, 0, S / 1000, 20_000);
        let db = load_dbc();
        let dbs = &on_test_bus(&[&db]);
        let tmp = TempDir::new().unwrap();
        let cache = SignalCacheStore::new_unbounded(tmp.path());
        let q = [query_on(256, "X")];

        let zoomed_out = cache.slice_many(&q, 0.0, 19.999, 200, &store, dbs);
        assert_eq!(zoomed_out.decimated, vec![true]);
        // 100 ms is 100 samples: under a 200-point budget, served raw.
        let zoomed_in = cache.slice_many(&q, 5.0, 5.1, 200, &store, dbs);
        assert_eq!(zoomed_in.decimated, vec![false]);
        assert!(zoomed_in.series[0]
            .iter()
            .all(|p| (p.t_seconds * 1000.0 - (p.t_seconds * 1000.0).round()).abs() < 1e-6));
        let unbudgeted = cache.slice_many(&q, 0.0, 19.999, 0, &store, dbs);
        assert_eq!(unbudgeted.decimated, vec![false]);
    }

    /// The shipped screenshot fixture (`examples/extrapolation/`) exists
    /// for one reason: to put every ruled extrapolated shape on one plot
    /// at once, so the sign-off captures show what they claim to. The
    /// pictures are eyeballed, not diffed, so nothing else in the build
    /// would notice a fixture that quietly stopped exhibiting one of
    /// them — and a capture of a plot with no dashes in it looks exactly
    /// like a capture of a renderer that draws none.
    ///
    /// This reads the committed BLF through the real reader, decodes it
    /// against the committed DBC, and asserts each series' classified
    /// spans over the window the capture step photographs. Frame
    /// timestamps are re-based on the first frame so the assertions read
    /// as the fixture's own times.
    #[test]
    fn the_screenshot_fixture_exhibits_every_ruled_extrapolated_shape() {
        use cannet_core::CanFrameSource as _;

        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../examples/extrapolation");
        let db = Database::parse(
            &std::fs::read_to_string(dir.join("extrapolation.dbc")).expect("fixture DBC"),
        )
        .expect("fixture DBC must parse");
        let dbs = &on_test_bus(&[&db]);

        let store = TraceStore::new();
        let mut src = cannet_blf::BlfCanFrameSource::open(dir.join("extrapolation.blf"))
            .expect("fixture BLF");
        let mut origin_ns = None;
        while let Some(frame) = src.next_frame().expect("fixture BLF reads") {
            let mut raw = RawTraceFrame::from(frame);
            // The fixture BLF states channels, not buses; the store holds
            // no bus-less frame, so the replay routes them all onto one.
            raw.bus_id = Some(TEST_BUS.to_string());
            let origin = *origin_ns.get_or_insert(raw.timestamp_ns);
            raw.timestamp_ns -= origin;
            store.append(raw);
        }

        let tmp = TempDir::new().unwrap();
        let cache = SignalCacheStore::new_unbounded(tmp.path());
        // 1600 points is the order the capture's viewport asks for, and
        // it is well past every series' sample count — so the window is
        // served raw and the classification sees the fixture's own gaps.
        let spans = |message_id: u32, signal: &str| {
            cache
                .slice_many(
                    &[query_on(message_id, signal)],
                    0.0,
                    20.0,
                    1600,
                    &store,
                    dbs,
                )
                .extrapolated
                .pop()
                .unwrap_or_default()
                .into_iter()
                .map(|s| {
                    (
                        (s.from_seconds * 1000.0).round() / 1000.0,
                        (s.to_seconds * 1000.0).round() / 1000.0,
                    )
                })
                .collect::<Vec<_>>()
        };
        let none = Vec::<(f64, f64)>::new();

        // The numeric axis.
        assert_eq!(
            spans(256, "RefLevel"),
            none,
            "RefLevel arrives throughout — it is the series that carries the window's right edge, \
             and nothing about it may be labelled a guess",
        );
        assert_eq!(
            spans(257, "StoppedLevel"),
            vec![(8.0, 20.0)],
            "the dashed tail",
        );
        assert_eq!(
            spans(258, "StalledLevel"),
            vec![(6.0, 13.0)],
            "the dashed interior stretch",
        );
        assert_eq!(
            spans(259, "OneShotLevel"),
            vec![(0.0, 10.0), (10.0, 20.0)],
            "both wings of the one-sample hline",
        );

        // The shared enum-lanes axis — served through the same path
        // (ADR 0026), so the classification is the same one.
        assert_eq!(
            spans(512, "DenseMode"),
            none,
            "the dense lane is the solid-tile control, and the lane whose markers show the cadence",
        );
        assert_eq!(
            spans(513, "StoppedMode"),
            vec![(6.0, 20.0)],
            "the striped tail past a lane's last sample",
        );
        assert_eq!(
            spans(514, "StalledMode"),
            vec![(7.0, 15.0)],
            "the stale sub-stretch inside one held tile — the partially striped tile",
        );
    }

    #[test]
    #[allow(clippy::cast_possible_truncation)]
    fn catch_up_never_materializes_more_than_one_chunk_at_a_time() {
        // The property that keeps a first-use rebuild over restored history
        // from spiking: the scan asks for one bounded chunk at a time and
        // the chunks tile the unscanned range exactly. Driven through the
        // fetch seam so a multi-million-frame span costs the test nothing.
        let db = load_dbc();
        let dbs = &on_test_bus(&[&db]);
        let tmp = TempDir::new().unwrap();
        let cache = SignalCacheStore::new_unbounded(tmp.path());
        let store_len = 5 * CATCH_UP_CHUNK_FRAMES + 7;
        let asked = std::cell::RefCell::new(Vec::new());
        let key = catch_up_through(
            &cache,
            &[CacheQuery {
                bus_id: Some(TEST_BUS),
                message_id: 256,
                extended: false,
                signal_name: "X",
                file_backed: false,
                math: false,
            }],
            store_len,
            dbs,
            |_, from, to| {
                asked.borrow_mut().push((from, to));
                // Every fourth frame in the chunk carries the decodable id.
                (from..to)
                    .step_by(4)
                    .map(|i| (i, val_frame(i as u64 * S, (i % 251) as u16)))
                    .collect()
            },
        )
        .remove(0);

        let asked = asked.into_inner();
        assert!(asked.len() >= 5, "expected several chunks, got {asked:?}");
        assert!(
            asked
                .iter()
                .all(|&(from, to)| to - from <= CATCH_UP_CHUNK_FRAMES),
            "a chunk exceeded the cap: {asked:?}",
        );
        // Tiling: starts at 0, ends at the tip, no gap and no overlap.
        assert_eq!(asked.first().map(|c| c.0), Some(0));
        assert_eq!(asked.last().map(|c| c.1), Some(store_len));
        assert!(asked.windows(2).all(|w| w[0].1 == w[1].0), "{asked:?}");
        // And every matching frame in the span decoded exactly once.
        with_cache(&cache, &key, |c| {
            assert_eq!(c.levels[0].len(), store_len.div_ceil(4));
            assert_eq!(c.next_index, store_len);
        });
    }

    #[test]
    #[allow(clippy::cast_possible_truncation)]
    fn catch_up_decodes_a_capture_longer_than_one_scan_chunk() {
        // Equivalence pin for the first-use rebuild: a capture spanning
        // several scan chunks must decode to exactly the samples a
        // single-shot scan would produce, in capture order, and a later
        // catch-up must resume at the tip (no gap, no duplicate) even when
        // the resume point falls inside a chunk.
        let store = TraceStore::new();
        let n = 2 * CATCH_UP_CHUNK_FRAMES + 1234;
        for i in 0..n {
            // Every third frame carries the decodable id; the rest don't.
            if i % 3 == 0 {
                store.append(val_frame(i as u64 * S, (i % 977) as u16));
            } else {
                store.append(dummy(i as u64 * S, 999, vec![0; 8]));
            }
        }
        let db = load_dbc();
        let dbs = &on_test_bus(&[&db]);
        let tmp = TempDir::new().unwrap();
        let cache = SignalCacheStore::new_unbounded(tmp.path());

        let expect: Vec<f64> = (0..n)
            .filter(|i| i % 3 == 0)
            .map(|i| f64::from((i % 977) as u16))
            .collect();
        let all = cache.slice(
            Some(TEST_BUS),
            256,
            false,
            "X",
            f64::MIN,
            f64::MAX,
            0,
            &store,
            dbs,
        );
        assert_eq!(all.len(), expect.len());
        assert_eq!(all.iter().map(|p| p.value).collect::<Vec<_>>(), expect);
        assert_eq!(all.first().map(|p| p.t_seconds), Some(0.0));

        // Extend past the tip and catch up again: only the new matches
        // land, appended after the ones already decoded.
        for i in n..n + 600 {
            if i % 3 == 0 {
                store.append(val_frame(i as u64 * S, (i % 977) as u16));
            } else {
                store.append(dummy(i as u64 * S, 999, vec![0; 8]));
            }
        }
        let expect2: Vec<f64> = (0..n + 600)
            .filter(|i| i % 3 == 0)
            .map(|i| f64::from((i % 977) as u16))
            .collect();
        let all2 = cache.slice(
            Some(TEST_BUS),
            256,
            false,
            "X",
            f64::MIN,
            f64::MAX,
            0,
            &store,
            dbs,
        );
        assert_eq!(all2.iter().map(|p| p.value).collect::<Vec<_>>(), expect2);
    }

    // ---- A bounded serve, and the token that admits it ----------------
    //
    // Chunking the catch-up bounded the lock hold (ADR 0048); it did not
    // bound the *call*. These pin the second half: a serve stops at its
    // budget, answers with the prefix it decoded, says it is not finished,
    // and converges on exactly the series an unbounded serve returns.
    // Driven through a store built one chunk at a time, so the assertions
    // are about the rule and not about how fast the machine decodes.

    /// A capture of `frames` frames, every one of them message 256 with a
    /// strictly increasing `X` — so a prefix of the series is
    /// distinguishable from the whole of it by its length *and* by its
    /// extent.
    #[allow(clippy::cast_possible_truncation)]
    fn rising_capture(frames: usize) -> TraceStore {
        let store = TraceStore::new();
        for i in 0..frames {
            store.append(val_frame(i as u64 * S, i as u16));
        }
        store
    }

    fn query_on(message_id: u32, signal_name: &str) -> CacheQuery<'_> {
        CacheQuery {
            bus_id: Some(TEST_BUS),
            message_id,
            extended: false,
            signal_name,
            file_backed: false,
            math: false,
        }
    }

    #[test]
    fn a_serve_out_of_budget_answers_with_its_prefix_and_says_it_is_partial() {
        let store = rising_capture(3 * CATCH_UP_CHUNK_FRAMES);
        let db = load_dbc();
        let dbs = &on_test_bus(&[&db]);
        let tmp = TempDir::new().unwrap();
        let cache = SignalCacheStore::new_chunk_at_a_time(tmp.path());
        let queries = [query_on(256, "X")];
        let serve = || cache.slice_many(&queries, f64::MIN, f64::MAX, 0, &store, dbs);

        // One chunk in, the serve returns rather than finishing the
        // rebuild — with points to draw, and honest about there being
        // more.
        let first = serve();
        assert!(
            !first.complete,
            "a serve that stopped a chunk in must not claim the series is finished",
        );
        assert_eq!(first.series[0].len(), CATCH_UP_CHUNK_FRAMES);

        // Asking again continues where it left off, and the third serve
        // reaches the tip — no gap, no duplicate, and the same series an
        // unbounded serve builds in one call.
        let mut served = serve();
        let mut round_trips = 2;
        while !served.complete {
            assert!(
                round_trips < 10,
                "the rebuild is not converging: {round_trips} serves",
            );
            served = serve();
            round_trips += 1;
        }
        assert_eq!(round_trips, 3);
        let other = TempDir::new().unwrap();
        let whole = SignalCacheStore::new_unbounded(other.path()).slice_many(
            &queries,
            f64::MIN,
            f64::MAX,
            0,
            &store,
            dbs,
        );
        assert!(whole.complete);
        assert_eq!(served.series[0], whole.series[0]);
        assert_eq!(served.series[0].len(), 3 * CATCH_UP_CHUNK_FRAMES);
    }

    #[test]
    fn a_serve_that_reached_the_tip_says_so_even_with_nothing_to_show() {
        // Completeness is about the catch-up, not about the points: a
        // capture with no frames, and a capture no database decodes, are
        // both *finished* answers. A caller that re-asked until the
        // window was non-empty would spin forever on either.
        let db = load_dbc();
        let dbs = &on_test_bus(&[&db]);
        let tmp = TempDir::new().unwrap();
        let cache = SignalCacheStore::new_chunk_at_a_time(tmp.path());
        let queries = [query_on(256, "X")];

        let empty = cache.slice_many(&queries, f64::MIN, f64::MAX, 0, &TraceStore::new(), dbs);
        assert!(empty.complete);
        assert!(empty.series[0].is_empty());

        let undecodable = undecodable_store(CATCH_UP_CHUNK_FRAMES);
        let served = cache.slice_many(&queries, f64::MIN, f64::MAX, 0, &undecodable, dbs);
        assert!(served.complete);
        assert!(served.series[0].is_empty());
    }

    #[test]
    fn an_exhausted_budget_still_advances_every_message_group() {
        // The budget is spent by whichever group is caught up first, so a
        // signal listed behind an expensive one would never move if the
        // deadline could stop a group before its first chunk. Every group
        // scans one chunk regardless.
        let store = TraceStore::new();
        let n = 4 * CATCH_UP_CHUNK_FRAMES;
        for i in 0..n {
            #[allow(clippy::cast_possible_truncation)]
            let mut frame = val_frame(i as u64 * S, i as u16);
            // Two messages, alternating — so the batch is two groups and
            // the second one is behind the deadline the first spent.
            if i % 2 == 1 {
                frame.id = 512;
            }
            store.append(frame);
        }
        let db = dbc_two_areas();
        let dbs = &on_test_bus(&[&db]);
        let tmp = TempDir::new().unwrap();
        let cache = SignalCacheStore::new_chunk_at_a_time(tmp.path());
        let queries = [query_on(256, "X"), query_on(512, "Y")];
        let served = cache.slice_many(&queries, f64::MIN, f64::MAX, 0, &store, dbs);
        assert!(!served.complete);
        // Half the chunk's frames are each group's, so both groups
        // scanned one chunk of the same span — neither starved.
        assert_eq!(served.series[0].len(), CATCH_UP_CHUNK_FRAMES / 2);
        assert_eq!(served.series[1].len(), CATCH_UP_CHUNK_FRAMES / 2);
    }

    /// A DBC defining signal `X` on each of `ids` — one plotted signal per
    /// message, i.e. one catch-up group per message.
    fn dbc_with_messages(ids: &[u32]) -> Database {
        use std::fmt::Write as _;
        let mut text = String::from(DBC_HEADER);
        for id in ids {
            write!(
                text,
                "\nBO_ {id} Msg{id}: 8 Vector__XXX\n \
                 SG_ X : 0|16@1+ (1,0) [0|0] \"\" Vector__XXX\n"
            )
            .expect("writing to a String cannot fail");
        }
        Database::parse(&text).unwrap()
    }

    /// The message a synthetic capture's frame `i` carries in the
    /// many-group fixture below: one **dense** message on every second
    /// frame, seven **sparse** ones sharing a slot 128 frames apart, and
    /// traffic nothing plots in between.
    fn many_group_message_at(i: usize) -> Option<u32> {
        if i.is_multiple_of(2) {
            return Some(MANY_GROUP_DENSE_ID);
        }
        let slot = (i / 2) % 128;
        #[allow(clippy::cast_possible_truncation)]
        (slot < MANY_GROUP_SPARSE).then(|| 512 + slot as u32)
    }

    const MANY_GROUP_DENSE_ID: u32 = 256;
    const MANY_GROUP_SPARSE: usize = 7;

    #[test]
    #[allow(clippy::cast_possible_truncation)]
    fn a_many_group_batch_converges_on_a_capture_growing_faster_than_a_chunk() {
        // The lag an operator sees as enum lanes drawn a growing fraction
        // of the window stale: per-unit mode pulls every enum onto **one**
        // lanes axis, so that area's serve carries many message groups —
        // and a serve's budget is one area's.
        //
        // The capture grows by more than one [`CATCH_UP_CHUNK_FRAMES`]
        // chunk between two serves of the area (a fast bus, and the panel's
        // most expensive area gets the longest idle time between serves).
        // Whatever the budget buys, it has to buy it for *every* group:
        // a batch whose groups each advance one chunk per serve loses
        // `growth − chunk` frames per group per serve, forever.
        //
        // Deterministic by construction: the budget is a count of frames
        // the scan may materialize, which is what the shipping wall-clock
        // budget is spending, so the arithmetic below is exact and nothing
        // here depends on how fast the machine decodes.
        let ids: Vec<u32> = std::iter::once(MANY_GROUP_DENSE_ID)
            .chain((0..MANY_GROUP_SPARSE).map(|k| 512 + k as u32))
            .collect();
        let db = dbc_with_messages(&ids);
        let dbs = &on_test_bus(&[&db]);
        let queries: Vec<CacheQuery<'_>> = ids.iter().map(|id| query_on(*id, "X")).collect();
        let fetch = |unit: ScanUnit, from: usize, to: usize| {
            let ScanUnit::Message { message_id: id, .. } = unit;
            (from..to)
                .filter(|&i| many_group_message_at(i) == Some(id))
                .map(|i| {
                    (
                        i,
                        dummy(i as u64 * S, id, vec![(i % 251) as u8, 0, 0, 0, 0, 0, 0, 0]),
                    )
                })
                .collect::<Vec<_>>()
        };

        // One round of the batch materializes one chunk's worth of the
        // capture: 8192 dense frames plus 64 of each sparse message.
        let per_round =
            CATCH_UP_CHUNK_FRAMES / 2 + MANY_GROUP_SPARSE * (CATCH_UP_CHUNK_FRAMES / 256);
        // A budget of two rounds, against a capture growing by one and a
        // half chunks per serve — so a batch that shares the budget gains
        // half a chunk on the tip each serve and a batch that gives each
        // group one chunk loses half a chunk.
        let budget = 2 * per_round;
        let growth = CATCH_UP_CHUNK_FRAMES + CATCH_UP_CHUNK_FRAMES / 2;
        let mut store_len = 2 * CATCH_UP_CHUNK_FRAMES;

        let tmp = TempDir::new().unwrap();
        let cache = SignalCacheStore::new(tmp.path());
        let keys = cache.ensure_caches(&queries, dbs);
        let mut lags = Vec::new();
        for _ in 0..4 {
            store_len += growth;
            cache.catch_up_keys(
                &keys,
                store_len,
                dbs,
                &fetch,
                &ServeLimit::Frames(std::cell::Cell::new(budget)),
            );
            let cursors: Vec<usize> = keys
                .iter()
                .map(|k| with_cache(&cache, named(k.as_ref()), |c| c.next_index))
                .collect();
            assert!(
                cursors.iter().all(|c| *c == cursors[0]),
                "the groups advanced by different amounts: {cursors:?}",
            );
            lags.push(store_len - cursors.iter().min().unwrap());
        }

        assert!(
            lags.windows(2).all(|w| w[1] < w[0]),
            "the batch is not converging on the tip: {lags:?}",
        );
        assert_eq!(
            lags.last(),
            Some(&0),
            "the batch never reached the tip: {lags:?}",
        );
    }

    #[test]
    #[allow(clippy::cast_possible_truncation)]
    fn a_straggler_takes_the_budget_the_caught_up_groups_no_longer_need() {
        // The other half of the rotation: a signal added to a panel whose
        // other signals have been decoding for a while starts at frame
        // zero while they sit at the tip. It scans from its own cursor —
        // the rotation is not a common frontier that would drag them back
        // — and, because a group that has reached the tip drops out of the
        // rotation, it gets the whole serve rather than one chunk of it.
        let ids: [u32; 4] = [256, 512, 513, 514];
        let db = dbc_with_messages(&[256, 512, 513, 514, 515]);
        let dbs = &on_test_bus(&[&db]);
        let asked = std::cell::RefCell::new(Vec::new());
        let fetch = |unit: ScanUnit, from: usize, to: usize| {
            let ScanUnit::Message { message_id: id, .. } = unit;
            asked.borrow_mut().push(id);
            // Four incumbent messages round-robin over the capture, and
            // the newcomer's rides the same cadence in the fifth slot.
            (from..to)
                .filter(|&i| i % 5 == (id as usize % 5))
                .map(|i| {
                    (
                        i,
                        dummy(i as u64 * S, id, vec![(i % 251) as u8, 0, 0, 0, 0, 0, 0, 0]),
                    )
                })
                .collect::<Vec<_>>()
        };

        let tmp = TempDir::new().unwrap();
        let cache = SignalCacheStore::new(tmp.path());
        let store_len = 4 * CATCH_UP_CHUNK_FRAMES;
        let incumbents: Vec<CacheQuery<'_>> = ids.iter().map(|id| query_on(*id, "X")).collect();
        let settled = cache.ensure_caches(&incumbents, dbs);
        cache.catch_up_keys(
            &settled,
            store_len,
            dbs,
            &fetch,
            &ServeLimit::Deadline(None),
        );

        // A fifth signal joins the area. One round costs the newcomer its
        // own fifth of a chunk, and nothing else — so a three-round budget
        // buys three chunks of *its* history.
        let per_round = CATCH_UP_CHUNK_FRAMES / 5;
        asked.borrow_mut().clear();
        let joined = cache.ensure_caches(&[query_on(515, "X")], dbs);
        cache.catch_up_keys(
            &joined
                .iter()
                .chain(settled.iter())
                .cloned()
                .collect::<Vec<_>>(),
            store_len,
            dbs,
            &fetch,
            &ServeLimit::Frames(std::cell::Cell::new(3 * per_round)),
        );

        assert_eq!(
            with_cache(&cache, named(joined[0].as_ref()), |c| c.next_index),
            3 * CATCH_UP_CHUNK_FRAMES,
            "the straggler should have had the whole serve, not one chunk of it",
        );
        for key in &settled {
            assert_eq!(
                with_cache(&cache, named(key.as_ref()), |c| c.next_index),
                store_len,
                "a caught-up group must keep its place",
            );
        }
        assert_eq!(
            asked.into_inner(),
            vec![515, 515, 515],
            "only the group that is behind should be scanned",
        );
    }

    #[test]
    #[allow(clippy::cast_possible_truncation)]
    fn a_serve_stays_bounded_while_the_capture_is_still_growing() {
        // The freeze-during-import shape: a plot samples while the pump
        // is still appending, so the tip the catch-up is chasing moves
        // under it. Each serve does its budget's worth against the tip it
        // read and says it is behind — it never runs to a moving target.
        let store = rising_capture(2 * CATCH_UP_CHUNK_FRAMES);
        let db = load_dbc();
        let dbs = &on_test_bus(&[&db]);
        let tmp = TempDir::new().unwrap();
        let cache = SignalCacheStore::new_chunk_at_a_time(tmp.path());
        let queries = [query_on(256, "X")];

        let first = cache.slice_many(&queries, f64::MIN, f64::MAX, 0, &store, dbs);
        assert!(!first.complete);
        assert_eq!(first.series[0].len(), CATCH_UP_CHUNK_FRAMES);

        // The import runs on: two more chunks of capture land before the
        // next tick.
        for i in 2 * CATCH_UP_CHUNK_FRAMES..4 * CATCH_UP_CHUNK_FRAMES {
            store.append(val_frame(i as u64 * S, i as u16));
        }
        let second = cache.slice_many(&queries, f64::MIN, f64::MAX, 0, &store, dbs);
        assert!(!second.complete);
        assert_eq!(second.series[0].len(), 2 * CATCH_UP_CHUNK_FRAMES);
    }

    #[test]
    fn an_extent_serve_is_bounded_too_and_widens_as_the_rebuild_advances() {
        // The y-extent sidecar rides the same round-trip and catches up
        // the same caches, so it has to stop at the same budget — an
        // unbounded one would hold the plot's fetch for the whole rebuild
        // however promptly the samples came back. Its answer is the
        // extent of what has decoded, which widens exactly as it does
        // while a live capture grows.
        let store = rising_capture(3 * CATCH_UP_CHUNK_FRAMES);
        let db = load_dbc();
        let dbs = &on_test_bus(&[&db]);
        let tmp = TempDir::new().unwrap();
        let cache = SignalCacheStore::new_chunk_at_a_time(tmp.path());
        let queries = [query_on(256, "X")];

        let first = cache.min_max_many(&queries, &store, dbs);
        #[allow(clippy::cast_precision_loss)]
        let chunk_hi = (CATCH_UP_CHUNK_FRAMES - 1) as f64;
        assert_eq!(first[0], Some((0.0, chunk_hi)));

        while !cache
            .slice_many(&queries, f64::MIN, f64::MAX, 0, &store, dbs)
            .complete
        {}
        #[allow(clippy::cast_precision_loss)]
        let all_hi = (3 * CATCH_UP_CHUNK_FRAMES - 1) as f64;
        assert_eq!(
            cache.min_max_many(&queries, &store, dbs)[0],
            Some((0.0, all_hi)),
        );
    }

    #[test]
    fn pyramid_levels_spill_to_disk_and_clear_wipes_them() {
        // Enough samples to fold at least one higher level (200 / 8 = 25
        // level-1 points), so more than level 0 lands on disk.
        let store = TraceStore::new();
        for i in 0..200u64 {
            store.append(val_frame(i * S, (i % 50) as u16));
        }
        let db = load_dbc();
        let dbs = &on_test_bus(&[&db]);
        let tmp = TempDir::new().unwrap();
        let cache = SignalCacheStore::new(tmp.path());

        // Serving catches the pyramid up; its level files land under root.
        let _ = cache.slice(
            Some(TEST_BUS),
            256,
            false,
            "X",
            0.0,
            1000.0,
            100,
            &store,
            dbs,
        );
        let names: Vec<String> = std::fs::read_dir(tmp.path())
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        assert!(
            names.iter().any(|n| n.contains(".l0.")),
            "expected a level-0 segment file, got {names:?}",
        );
        assert!(
            names.iter().any(|n| n.contains(".l1.")),
            "expected a folded level-1 segment file, got {names:?}",
        );

        // Clear drops the caches (unmapping) and wipes the files.
        cache.clear();
        let after = std::fs::read_dir(tmp.path()).unwrap().flatten().count();
        assert_eq!(after, 0, "clear must wipe the pyramid files");

        // A subsequent serve rebuilds the pyramid from the raw store.
        let rebuilt = cache.slice(Some(TEST_BUS), 256, false, "X", 0.0, 1000.0, 0, &store, dbs);
        assert_eq!(rebuilt.len(), 200);
    }

    #[test]
    fn rerooting_unmaps_the_old_pyramids_and_spills_into_the_new_root() {
        // Re-rooting the session (ADR 0042) has to leave the old cache
        // directory's files unmapped — on Windows a mapped file cannot even
        // be removed, and the trace store is about to move its own files
        // out from beside them. Nothing is carried: a pyramid rebuilds from
        // the raw frames on the next serve.
        let store = TraceStore::new();
        for i in 0..200u64 {
            store.append(val_frame(i * S, (i % 50) as u16));
        }
        let db = load_dbc();
        let dbs = &on_test_bus(&[&db]);
        let a = TempDir::new().unwrap();
        let b = TempDir::new().unwrap();
        let cache = SignalCacheStore::new(a.path());
        let _ = cache.slice(
            Some(TEST_BUS),
            256,
            false,
            "X",
            0.0,
            1000.0,
            100,
            &store,
            dbs,
        );
        assert!(std::fs::read_dir(a.path()).unwrap().flatten().count() > 0);

        cache.reroot(b.path());

        // Unmapped: the old root's files can now be removed, which is the
        // operational form of "nothing holds them any more".
        for entry in std::fs::read_dir(a.path()).unwrap().flatten() {
            std::fs::remove_file(entry.path()).expect("the old pyramids must be unmapped");
        }
        assert_eq!(std::fs::read_dir(b.path()).unwrap().flatten().count(), 0);

        let rebuilt = cache.slice(Some(TEST_BUS), 256, false, "X", 0.0, 1000.0, 0, &store, dbs);
        assert_eq!(rebuilt.len(), 200, "the pyramid rebuilds on demand");
        assert!(
            std::fs::read_dir(b.path()).unwrap().flatten().count() > 0,
            "and it spills into the new root"
        );
    }

    #[test]
    fn serve_skips_an_evicted_pyramid_front_without_panicking() {
        // The evicted-read contract for the signal cache (ADR 0002): once a
        // pyramid level is front-trimmed to honor the scratch cap, the serve
        // path must read only the live tail and never touch a slot below the
        // level's low-water mark. (Step 6d raises the mark when it drops the
        // segment files; here we raise it directly to assert the read path
        // already tolerates it.)
        let dir = TempDir::new().unwrap();
        let mut cache = SignalCache::new(dir.path(), "sig", None);
        for i in 0..100u32 {
            cache.levels[0].push(f64::from(i), f64::from(i));
        }
        cache.levels[0].evict_below(40); // drop the oldest 40 (t = 0..40)
        assert_eq!(cache.levels[0].first_slot(), 40);

        // A whole-span serve returns only the live tail, in order, no panic.
        let pts = cache.window(0.0, 1000.0, 0);
        assert_eq!(pts.len(), 60);
        assert_eq!(pts.first().map(|p| p.t_seconds), Some(40.0));
        assert_eq!(pts.last().map(|p| p.t_seconds), Some(99.0));
        // A window straddling the floor never reads below it (the ±2
        // boundary widening clamps to the mark, not to slot 38/39).
        let straddle = cache.window(0.0, 50.0, 0);
        assert!(straddle.iter().all(|p| p.t_seconds >= 40.0));
        // A fully-evicted level serves empty rather than reading a dead slot.
        cache.levels[0].evict_below(100);
        assert!(cache.window(0.0, 1000.0, 0).is_empty());
    }

    #[test]
    fn evict_below_trims_the_pyramid_by_time_and_reclaims_disk() {
        // 6d: front-trim the whole pyramid to a truncation timestamp — every
        // level drops the points (and leading segment files) older than it,
        // keeping the serve aligned with the raw store's live window.
        let dir = TempDir::new().unwrap();
        let mut cache = SignalCache::new(dir.path(), "0x100.sig", None);
        for i in 0..200u32 {
            cache.levels[0].push(f64::from(i), f64::from(i)); // t = value = i seconds
        }
        cache.fold(); // build the higher levels
        let before = std::fs::read_dir(dir.path()).unwrap().count();
        cache.evict_below(100.0);
        assert_eq!(
            cache.levels[0].first_slot(),
            100,
            "level-0 floor rose to t=100"
        );
        let pts = cache.window(0.0, 200.0, 0);
        assert!(!pts.is_empty());
        assert!(
            pts.iter().all(|p| p.t_seconds >= 100.0),
            "no point below the truncation time survives",
        );
        let after = std::fs::read_dir(dir.path()).unwrap().count();
        assert!(after < before, "pyramid disk reclaimed: {after} < {before}");
    }

    // ---- One decode pass per message ---------------------------------

    /// Catch `queries` up through the same seam the production path uses,
    /// with `fetch` standing in for the trace store — so a scan over a span
    /// no fixture could hold, or one that blocks mid-chunk, is drivable.
    /// Returns the batch's keys in request order.
    fn catch_up_through(
        store: &SignalCacheStore,
        queries: &[CacheQuery<'_>],
        store_len: usize,
        dbs: &DecodeModel<'_>,
        fetch: impl Fn(ScanUnit, usize, usize) -> Vec<(usize, RawTraceFrame)>,
    ) -> Vec<SignalKey> {
        let keys = store.ensure_caches(queries, dbs);
        store.catch_up_keys(&keys, store_len, dbs, &fetch, &store.serve_limit());
        keys.iter().map(|k| named(k.as_ref()).clone()).collect()
    }

    /// The series a batch slot names. Every query these tests send names
    /// one; a query that does not (a DBC-backed one with no bus) is
    /// asserted on through the serve paths, which answer it empty.
    fn named(key: Option<&SignalKey>) -> &SignalKey {
        key.expect("the query names a series")
    }

    /// Read one cached series' interior — the pyramid levels, cursors and
    /// extent the tests assert on.
    fn with_cache<T>(
        store: &SignalCacheStore,
        key: &SignalKey,
        f: impl FnOnce(&SignalCache) -> T,
    ) -> T {
        let caches = store.caches.lock().unwrap();
        f(caches.by_key.get(key).expect("cache missing for key"))
    }

    /// Everything a built pyramid *is*: the decode cursor, the all-time
    /// extent, the fold cursors, and every live slot of every level.
    /// Two ways of building the same series must agree on all of it, so
    /// this is what the equivalence check compares.
    type PyramidDump = Vec<(SignalKey, usize, f64, f64, Vec<usize>, Vec<Vec<(f64, f64)>>)>;

    fn dump_pyramids(store: &SignalCacheStore) -> PyramidDump {
        let caches = store.caches.lock().unwrap();
        let mut rows: PyramidDump = caches
            .by_key
            .iter()
            .map(|(key, cache)| {
                let levels = cache
                    .levels
                    .iter()
                    .map(|l| (l.first_slot()..l.len()).map(|k| l.get(k)).collect())
                    .collect();
                (
                    key.clone(),
                    cache.next_index,
                    cache.lo,
                    cache.hi,
                    cache.folded.clone(),
                    levels,
                )
            })
            .collect();
        rows.sort_by(|a, b| a.0.cmp(&b.0));
        rows
    }

    /// A capture with everything a shared pass has to keep apart on one
    /// message: two signals of message 256 that resolve to *different*
    /// databases, a third series scoped to one bus, a multiplexed
    /// message whose two signals see disjoint frames, an extended frame
    /// of the same raw id as a standard one, and frames no database
    /// decodes. Longer than one scan chunk, so the chunk boundary is in
    /// the comparison too.
    #[allow(clippy::cast_possible_truncation)]
    fn mixed_capture() -> TraceStore {
        let store = TraceStore::new();
        let n = CATCH_UP_CHUNK_FRAMES + 500;
        for i in 0..n {
            let t = i as u64 * 1_000_000;
            let frame = match i % 5 {
                0 => {
                    let mut f = ab_frame(t, (i % 977) as u16, 2000 + (i % 311) as u16);
                    f.bus_id = Some(if i % 10 == 0 { "p" } else { "c" }.into());
                    f
                }
                1 => mux_frame(t, (i % 2) as u8, (i % 641) as u16),
                2 => RawTraceFrame {
                    extended: true,
                    ..val_frame(t, (i % 101) as u16)
                },
                3 => val_frame(t, (i % 53) as u16),
                _ => dummy(t, 999, vec![0; 8]),
            };
            store.append(frame);
        }
        store
    }

    /// The three buses `mixed_capture` spreads its frames over. Every
    /// query names one of them: a DBC-backed series always does
    /// ([`SignalKey::dbc`]).
    fn mixed_bus_set() -> Vec<String> {
        bus_set(&[TEST_BUS, "p", "c"])
    }

    /// The queries `mixed_capture` is built for — several per message,
    /// several buses, two message ids that differ only in `extended`.
    fn mixed_queries<'a>() -> Vec<CacheQuery<'a>> {
        vec![
            CacheQuery {
                bus_id: Some("c"),
                message_id: 256,
                extended: false,
                signal_name: "A",
                file_backed: false,
                math: false,
            },
            CacheQuery {
                bus_id: Some("p"),
                message_id: 256,
                extended: false,
                signal_name: "B",
                file_backed: false,
                math: false,
            },
            CacheQuery {
                bus_id: Some("p"),
                message_id: 256,
                extended: false,
                signal_name: "A",
                file_backed: false,
                math: false,
            },
            CacheQuery {
                bus_id: Some("c"),
                message_id: 256,
                extended: false,
                signal_name: "B",
                file_backed: false,
                math: false,
            },
            CacheQuery {
                bus_id: Some(TEST_BUS),
                message_id: 512,
                extended: false,
                signal_name: "M0",
                file_backed: false,
                math: false,
            },
            CacheQuery {
                bus_id: Some(TEST_BUS),
                message_id: 512,
                extended: false,
                signal_name: "M1",
                file_backed: false,
                math: false,
            },
            CacheQuery {
                bus_id: Some(TEST_BUS),
                message_id: 512,
                extended: false,
                signal_name: "Sel",
                file_backed: false,
                math: false,
            },
            CacheQuery {
                bus_id: Some(TEST_BUS),
                message_id: 256,
                extended: true,
                signal_name: "X",
                file_backed: false,
                math: false,
            },
            CacheQuery {
                bus_id: Some(TEST_BUS),
                message_id: 777,
                extended: false,
                signal_name: "Nothing",
                file_backed: false,
                math: false,
            },
        ]
    }

    /// The four databases `mixed_capture` is decoded against, in load
    /// order — the first two overlap on message 256 so provenance is
    /// resolved per signal.
    fn mixed_dbs() -> Vec<Database> {
        let ext = Database::parse(&format!(
            "{DBC_HEADER}\nBO_ 2147483904 ExtMsg: 8 Vector__XXX\n \
             SG_ X : 0|16@1+ (100,0) [0|0] \"\" Vector__XXX\n"
        ))
        .unwrap();
        vec![dbc_a_only(), dbc_a_and_b(), dbc_muxed(), ext]
    }

    #[test]
    #[allow(clippy::float_cmp)]
    fn a_shared_pass_builds_the_same_pyramids_as_a_per_signal_one() {
        // The equivalence bar: catching a message's signals up together
        // must produce exactly what catching each up on its own did —
        // same samples, same cursors, same extents, same pyramid levels
        // slot for slot. Everything else in this phase is an
        // optimisation *of* this.
        let store = mixed_capture();
        let owned = mixed_dbs();
        // `mixed_capture` spreads its frames over three buses, so the
        // databases are assigned to all three.
        let all = mixed_bus_set();
        let dbs = assigned_to(&owned.iter().collect::<Vec<_>>(), &all);
        let queries = mixed_queries();

        // Per signal: each `slice` is its own one-member group, which
        // is what the catch-up did before the sharing.
        let one_at_a_time = TempDir::new().unwrap();
        let per_signal = SignalCacheStore::new_unbounded(one_at_a_time.path());
        let separate: Vec<Vec<SamplePoint>> = queries
            .iter()
            .map(|q| {
                per_signal.slice(
                    q.bus_id,
                    q.message_id,
                    q.extended,
                    q.signal_name,
                    f64::MIN,
                    f64::MAX,
                    0,
                    &store,
                    &dbs,
                )
            })
            .collect();

        // Shared: one pass per message for the whole batch.
        let together = TempDir::new().unwrap();
        let grouped = SignalCacheStore::new_unbounded(together.path());
        let shared = grouped.slice_many(&queries, f64::MIN, f64::MAX, 0, &store, &dbs);

        assert!(shared.complete);
        let shared = shared.series;
        assert_eq!(shared, separate, "the served windows must be identical");
        assert_eq!(
            dump_pyramids(&grouped),
            dump_pyramids(&per_signal),
            "the pyramids must be identical",
        );
        // And the fixture must actually exercise the thing: several
        // messages, several signals each, all non-empty but the one
        // deliberately undecodable query.
        assert!(shared[..8].iter().all(|s| !s.is_empty()));
        assert!(shared[8].is_empty());
        // Provenance really is split across databases here: `A` stayed
        // on the first database's unit scale (the raws run below 977,
        // so the ×10 database would have put values above it), and `B`
        // — which only the second database defines — came through.
        assert!(shared[0].iter().all(|p| p.value < 977.0));
        assert_eq!(shared[1][0].value, 2000.0);
    }

    #[test]
    #[allow(clippy::float_cmp)]
    fn the_extents_of_a_shared_pass_match_a_per_signal_one() {
        // `min_max_many` shares the same catch-up, so the host-owned
        // y-extent (ADR 0025) has to come out of it unchanged too.
        let store = mixed_capture();
        let owned = mixed_dbs();
        let all = mixed_bus_set();
        let dbs = assigned_to(&owned.iter().collect::<Vec<_>>(), &all);
        let queries = mixed_queries();

        let a = TempDir::new().unwrap();
        let per_signal = SignalCacheStore::new_unbounded(a.path());
        let separate: Vec<Option<(f64, f64)>> = queries
            .iter()
            .map(|q| {
                per_signal.min_max(
                    q.bus_id,
                    q.message_id,
                    q.extended,
                    q.signal_name,
                    &store,
                    &dbs,
                )
            })
            .collect();
        let b = TempDir::new().unwrap();
        let grouped = SignalCacheStore::new_unbounded(b.path());
        assert_eq!(grouped.min_max_many(&queries, &store, &dbs), separate);
        assert!(separate[0].is_some() && separate[8].is_none());
    }

    #[test]
    #[allow(clippy::cast_possible_truncation)]
    fn one_group_fetches_each_chunk_once_for_all_its_signals() {
        // The work that disappears: N series of one message used to
        // fetch (and decode) the same frames N times. Driven through
        // the fetch seam, so the count is observable — three series,
        // one walk.
        let owned = [dbc_a_only(), dbc_a_and_b()];
        let pc = bus_set(&["p", "c"]);
        let dbs = assigned_to(&owned.iter().collect::<Vec<_>>(), &pc);
        let tmp = TempDir::new().unwrap();
        let cache = SignalCacheStore::new_unbounded(tmp.path());
        let queries = [
            CacheQuery {
                bus_id: Some("c"),
                message_id: 256,
                extended: false,
                signal_name: "A",
                file_backed: false,
                math: false,
            },
            CacheQuery {
                bus_id: Some("p"),
                message_id: 256,
                extended: false,
                signal_name: "A",
                file_backed: false,
                math: false,
            },
            CacheQuery {
                bus_id: Some("c"),
                message_id: 256,
                extended: false,
                signal_name: "B",
                file_backed: false,
                math: false,
            },
        ];
        let store_len = 2 * CATCH_UP_CHUNK_FRAMES + 7;
        let fetches = std::cell::Cell::new(0usize);
        let keys = catch_up_through(&cache, &queries, store_len, &dbs, |_, from, to| {
            fetches.set(fetches.get() + 1);
            (from..to)
                .map(|i| {
                    let mut f = ab_frame(i as u64 * 1_000_000, (i % 97) as u16, (i % 89) as u16);
                    f.bus_id = Some(if i % 3 == 0 { "p" } else { "c" }.into());
                    (i, f)
                })
                .collect()
        });

        assert_eq!(
            fetches.get(),
            store_len.div_ceil(CATCH_UP_CHUNK_FRAMES),
            "one walk of the message, not one per signal",
        );
        // Each series still got exactly its own frames.
        let lens: Vec<usize> = keys
            .iter()
            .map(|k| with_cache(&cache, k, |c| c.levels[0].len()))
            .collect();
        let on_p = store_len.div_ceil(3);
        assert_eq!(lens, vec![store_len - on_p, on_p, store_len - on_p]);
        for key in &keys {
            assert_eq!(with_cache(&cache, key, |c| c.next_index), store_len);
        }
    }

    #[test]
    #[allow(clippy::float_cmp, clippy::cast_possible_truncation)]
    fn a_group_scans_from_its_furthest_behind_cursor_without_re_reading() {
        // Heterogeneous cursors: one series has been plotted since the
        // capture started, another is added now. The shared scan starts
        // at the minimum cursor — so the newcomer reads the whole
        // history — while the frame index gates the incumbent, which
        // must not append a frame it already has.
        let store = TraceStore::new();
        for i in 0..100u64 {
            store.append(ab_frame(i * S, i as u16, 1000 + i as u16));
        }
        let owned = [dbc_a_only(), dbc_a_and_b()];
        let dbs = on_test_bus(&owned.iter().collect::<Vec<_>>());
        let tmp = TempDir::new().unwrap();
        let cache = SignalCacheStore::new(tmp.path());
        let a = CacheQuery {
            bus_id: Some(TEST_BUS),
            message_id: 256,
            extended: false,
            signal_name: "A",
            file_backed: false,
            math: false,
        };
        let b = CacheQuery {
            bus_id: Some(TEST_BUS),
            message_id: 256,
            extended: false,
            signal_name: "B",
            file_backed: false,
            math: false,
        };
        // `A` alone first, then more capture, then both together.
        assert_eq!(
            cache
                .slice_many(
                    std::slice::from_ref(&a),
                    f64::MIN,
                    f64::MAX,
                    0,
                    &store,
                    &dbs
                )
                .series[0]
                .len(),
            100
        );
        for i in 100..150u64 {
            store.append(ab_frame(i * S, i as u16, 1000 + i as u16));
        }
        let both = cache
            .slice_many(&[a, b], f64::MIN, f64::MAX, 0, &store, &dbs)
            .series;
        assert_eq!(
            both[0].iter().map(|p| p.value).collect::<Vec<_>>(),
            (0..150).map(f64::from).collect::<Vec<_>>(),
            "the incumbent appended each frame exactly once",
        );
        assert_eq!(
            both[1].iter().map(|p| p.value).collect::<Vec<_>>(),
            (0..150).map(|i| f64::from(1000 + i)).collect::<Vec<_>>(),
            "the newcomer read the whole history",
        );
    }

    #[test]
    fn a_batch_answers_in_request_order_including_repeats() {
        // The index-parallel contract the callers rely on: one result
        // per query, in the order asked, however the batch was grouped
        // internally — and a repeated query answers twice, identically.
        let store = mixed_capture();
        let owned = mixed_dbs();
        let all = mixed_bus_set();
        let dbs = assigned_to(&owned.iter().collect::<Vec<_>>(), &all);
        let tmp = TempDir::new().unwrap();
        let cache = SignalCacheStore::new(tmp.path());
        let mut queries = mixed_queries();
        let repeat = CacheQuery {
            bus_id: Some("c"),
            message_id: 256,
            extended: false,
            signal_name: "A",
            file_backed: false,
            math: false,
        };
        queries.push(repeat);
        let out = cache
            .slice_many(&queries, f64::MIN, f64::MAX, 0, &store, &dbs)
            .series;
        assert_eq!(out.len(), queries.len());
        assert_eq!(out[0], out[queries.len() - 1]);
        // An empty batch is a no-op, not a panic — and trivially
        // complete, since it named nothing that could still be catching
        // up.
        let none = cache.slice_many(&[], f64::MIN, f64::MAX, 0, &store, &dbs);
        assert!(none.series.is_empty() && none.complete);
        assert!(cache.min_max_many(&[], &store, &dbs).is_empty());
    }

    // ---- Lock granularity (ADR 0048) ---------------------------------
    //
    // A cold rebuild is minutes of fetching and decoding. These pin that
    // it holds nothing while it does that: the probes below run *while* a
    // rebuild sits blocked inside its chunk fetch, and each one has to
    // finish on its own rather than behind the rebuild. Written as
    // would-block probes — the main thread waits on a channel with a
    // timeout and releases the rebuild either way, so a regression fails
    // the assertion instead of hanging the suite.

    /// How long a probe may take before it counts as blocked. Generous:
    /// every operation it covers is microseconds of real work, so the
    /// only way to spend this long is waiting on the rebuild.
    const PROBE_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(30);

    /// Message 256 signal `X` and message 512 signal `Y` — one plotted
    /// signal in each of two plot areas.
    fn dbc_two_areas() -> Database {
        Database::parse(&format!(
            "{DBC_HEADER}\nBO_ 256 MsgA: 8 Vector__XXX\n \
             SG_ X : 0|16@1+ (1,0) [0|0] \"\" Vector__XXX\n\
             \nBO_ 512 MsgB: 8 Vector__XXX\n \
             SG_ Y : 0|16@1+ (1,0) [0|0] \"\" Vector__XXX\n"
        ))
        .unwrap()
    }

    fn query_x<'a>() -> CacheQuery<'a> {
        CacheQuery {
            bus_id: Some(TEST_BUS),
            message_id: 256,
            extended: false,
            signal_name: "X",
            file_backed: false,
            math: false,
        }
    }

    fn key_x() -> SignalKey {
        SignalKey::dbc(TEST_BUS.to_string(), 256, false, "X".to_string())
    }

    /// Run `probe` while a cold catch-up of message 256 sits blocked
    /// inside its first chunk fetch, and report whether it finished
    /// within [`PROBE_TIMEOUT`]. The rebuild is released either way, so
    /// both threads always join.
    fn while_a_cold_rebuild_runs(
        cache: &SignalCacheStore,
        dbs: &DecodeModel<'_>,
        store_len: usize,
        probe: impl FnOnce() + Send,
    ) -> bool {
        use std::sync::atomic::{AtomicBool, Ordering};
        use std::sync::mpsc;
        let (reached_tx, reached_rx) = mpsc::channel();
        let (release_tx, release_rx) = mpsc::channel();
        let (done_tx, done_rx) = mpsc::channel();
        std::thread::scope(|scope| {
            scope.spawn(move || {
                let first = AtomicBool::new(true);
                catch_up_through(cache, &[query_x()], store_len, dbs, |_, from, to| {
                    if first.swap(false, Ordering::SeqCst) {
                        // Inside the chunk fetch: cursors planned, nothing
                        // decoded, and — the property under test — no lock
                        // held.
                        reached_tx.send(()).unwrap();
                        release_rx.recv().unwrap();
                    }
                    #[allow(clippy::cast_possible_truncation)]
                    (from..to)
                        .map(|i| (i, val_frame(i as u64 * 1_000_000, (i % 251) as u16)))
                        .collect()
                });
            });
            reached_rx.recv().unwrap();
            scope.spawn(move || {
                probe();
                done_tx.send(()).unwrap();
            });
            let finished = done_rx.recv_timeout(PROBE_TIMEOUT).is_ok();
            release_tx.send(()).unwrap();
            finished
        })
    }

    #[test]
    fn a_cold_rebuild_in_one_area_does_not_block_another() {
        // The motivating defect: one area's first-use rebuild held the
        // whole signal-cache mutex, so every other plot's serve, every
        // min/max sidecar and the flusher's eviction queued behind it.
        let store = TraceStore::new();
        for i in 0..200u64 {
            store.append(dummy(
                i * S,
                512,
                vec![(i % 251) as u8, 0, 0, 0, 0, 0, 0, 0],
            ));
        }
        let db = dbc_two_areas();
        let dbs = &on_test_bus(&[&db]);
        let tmp = TempDir::new().unwrap();
        let cache = SignalCacheStore::new_unbounded(tmp.path());
        let store_len = 3 * CATCH_UP_CHUNK_FRAMES;

        let finished = while_a_cold_rebuild_runs(&cache, dbs, store_len, || {
            // The other area's serve, its y-extent, and the flusher's
            // front-trim — the three the item names.
            let points = cache.slice(
                Some(TEST_BUS),
                512,
                false,
                "Y",
                f64::MIN,
                f64::MAX,
                0,
                &store,
                dbs,
            );
            assert_eq!(points.len(), 200);
            assert!(cache
                .min_max(Some(TEST_BUS), 512, false, "Y", &store, dbs)
                .is_some());
            cache.evict_below(50.0);
        });
        assert!(
            finished,
            "another area's sampling, min/max and eviction waited for the rebuild",
        );

        // And the rebuild itself still completed, whole.
        with_cache(&cache, &key_x(), |c| {
            assert_eq!(c.next_index, store_len);
            assert_eq!(c.levels[0].len(), store_len);
        });
    }

    #[test]
    fn the_exit_path_does_not_wait_for_a_cold_rebuild() {
        // The exit contract. Closing the window runs the pyramid manifest
        // write, and — with clear-scratch-on-exit — the whole-cache clear.
        // Both used to park behind a rebuild, which is why the window
        // could not be closed while the plots were building.
        let store = TraceStore::new();
        for i in 0..200u64 {
            store.append(dummy(
                i * S,
                512,
                vec![(i % 251) as u8, 0, 0, 0, 0, 0, 0, 0],
            ));
        }
        let db = dbc_two_areas();
        let dbs = &on_test_bus(&[&db]);
        let tmp = TempDir::new().unwrap();
        let cache = SignalCacheStore::new_unbounded(tmp.path());
        // Something already built, so the manifest write has work to do.
        let _ = cache.slice(
            Some(TEST_BUS),
            512,
            false,
            "Y",
            f64::MIN,
            f64::MAX,
            0,
            &store,
            dbs,
        );
        let v = validity("cap", 0);
        let store_len = 3 * CATCH_UP_CHUNK_FRAMES;

        let finished = while_a_cold_rebuild_runs(&cache, dbs, store_len, || {
            assert!(cache.needs_persist());
            assert!(cache.persist(&v, &no_dbcs(), Harden::All));
            cache.clear();
        });
        assert!(finished, "the exit path waited for the rebuild");

        // The clear won: the abandoned rebuild appended nothing to a set
        // that no longer exists, and left no file behind it.
        let caches = cache.caches.lock().unwrap();
        assert!(caches.by_key.is_empty());
        assert_eq!(std::fs::read_dir(tmp.path()).unwrap().count(), 0);
    }

    // ---- Persistence across restore ---------------------------------

    /// The **global** gates a persisted pyramid set is reused against,
    /// with each component nameable so a test can change exactly one.
    fn validity(capture: &str, low_water: u64) -> PyramidValidity {
        PyramidValidity {
            capture_id: capture.to_string(),
            low_water,
        }
    }

    /// The loaded set as the per-signal fingerprints see it: `db`
    /// alone, assigned to [`TEST_BUS`].
    fn scopes(db: &Database) -> DecodeModel<'_> {
        DecodeModel::plain(vec![DbcScope {
            path: TEST_DBC_PATHS[0],
            db,
            buses: &TEST_BUS_SCOPE,
        }])
    }

    /// A restore's three counts, for the tests that assert on the split
    /// rather than on the bytes beside it.
    fn counts(outcome: RestoreOutcome) -> (usize, usize, usize) {
        (outcome.reopened, outcome.rebuilt, outcome.revived)
    }

    /// Message 256 with two signals — `A` in bytes 0-1 at unit scale and
    /// `B` in bytes 2-3 at `b_factor`, the one input the re-encoding tests
    /// move.
    fn dbc_ab_text(b_factor: u32) -> String {
        dbc_ab_scaled_text(1, b_factor)
    }

    /// [`dbc_ab_text`] with **both** factors nameable, so a test can
    /// re-encode one signal at a time in a chosen order.
    fn dbc_ab_scaled_text(a_factor: u32, b_factor: u32) -> String {
        format!(
            "{DBC_HEADER}\nBO_ 256 Msg: 8 Vector__XXX\n \
             SG_ A : 0|16@1+ ({a_factor},0) [0|0] \"\" Vector__XXX\n \
             SG_ B : 16|16@1+ ({b_factor},0) [0|0] \"\" Vector__XXX\n"
        )
    }

    fn dbc_ab(b_factor: u32) -> Database {
        Database::parse(&dbc_ab_text(b_factor)).unwrap()
    }

    fn dbc_ab_scaled(a_factor: u32, b_factor: u32) -> Database {
        Database::parse(&dbc_ab_scaled_text(a_factor, b_factor)).unwrap()
    }

    /// Build pyramids for both signals of [`dbc_ab`] over an `n`-frame
    /// capture and persist them against `v`, decoded against `db`.
    /// Returns the store length they are consistent with.
    #[allow(clippy::cast_possible_truncation)]
    fn build_and_persist_ab(root: &Path, v: &PyramidValidity, db: &Database, n: usize) -> usize {
        let store = TraceStore::new();
        for i in 0..n {
            store.append(ab_frame(i as u64 * S, (i % 50) as u16, (i % 40) as u16));
        }
        let dbs = &on_test_bus(&[db]);
        let cache = SignalCacheStore::new_unbounded(root);
        for signal in ["A", "B"] {
            let built = cache.slice(
                Some(TEST_BUS),
                256,
                false,
                signal,
                f64::MIN,
                f64::MAX,
                0,
                &store,
                dbs,
            );
            assert_eq!(built.len(), n, "{signal} built");
        }
        assert!(cache.persist(v, &scopes(db), Harden::All));
        store.len()
    }

    /// A store of `n` frames that **no** DBC decodes, so anything a serve
    /// returns over it came from a persisted pyramid rather than a rebuild.
    fn undecodable_store(n: usize) -> TraceStore {
        let store = TraceStore::new();
        for i in 0..n {
            store.append(dummy(i as u64 * S, 999, vec![0; 8]));
        }
        store
    }

    /// Build a 200-point pyramid under `root` and persist it against
    /// `validity`, returning the store length it was consistent with.
    fn build_and_persist(root: &Path, v: &PyramidValidity) -> usize {
        let store = TraceStore::new();
        for i in 0..200u64 {
            store.append(val_frame(i * S, (i % 50) as u16));
        }
        let db = load_dbc();
        let dbs = &on_test_bus(&[&db]);
        let cache = SignalCacheStore::new(root);
        let built = cache.slice(
            Some(TEST_BUS),
            256,
            false,
            "X",
            f64::MIN,
            f64::MAX,
            0,
            &store,
            dbs,
        );
        assert_eq!(built.len(), 200);
        cache.persist(v, &scopes(&db), Harden::All);
        store.len()
    }

    #[test]
    fn a_persisted_signal_records_the_encoding_it_was_decoded_under() {
        // The manifest row says what the samples were decoded *from*, per
        // signal — a DBC-backed row the definition that decoded it, a
        // file-backed one the source it was imported from.
        let store = TraceStore::new();
        for i in 0..50u64 {
            store.append(val_frame(i * S, (i % 50) as u16));
        }
        let db = load_dbc();
        let dbs = &on_test_bus(&[&db]);
        let root = TempDir::new().unwrap();
        let cache = SignalCacheStore::new(root.path());
        let _ = cache.slice(
            Some(TEST_BUS),
            256,
            false,
            "X",
            f64::MIN,
            f64::MAX,
            0,
            &store,
            dbs,
        );
        cache.fill_file_backed(&file_info(7, "Speed"), &ramp(10));

        let scopes = DecodeModel::plain(vec![DbcScope {
            path: TEST_DBC_PATHS[0],
            db: &db,
            buses: &[],
        }]);
        assert!(cache.persist(&validity("capture-a", 0), &scopes, Harden::All));

        let manifest: PyramidManifest =
            read_json(&root.path().join(MANIFEST_FILE)).expect("manifest reads back");
        let row = |signal: &str| {
            manifest
                .signals
                .iter()
                .find(|s| s.signal == signal)
                .unwrap_or_else(|| panic!("{signal} is in the manifest"))
        };
        assert_eq!(
            row("X").encoding.as_deref(),
            Some(
                signal_fingerprint::dbc_encoding(&scopes, Some(TEST_BUS), 256, false, "X").as_str()
            ),
            "the DBC-backed row carries its definition's fingerprint"
        );
        assert_eq!(
            row("Speed").encoding.as_deref(),
            Some(signal_fingerprint::file_source(&file_info(7, "Speed")).as_str()),
            "the file-backed row carries its source's"
        );
        assert_ne!(
            row("X").encoding,
            row("Speed").encoding,
            "the two provenances are fingerprinted against different things"
        );
    }

    #[test]
    fn a_relaunch_reports_the_three_restore_phases_in_order_with_their_file_totals() {
        // The relaunch path's reporting, end to end over a generated disk
        // scratch and a persisted pyramid set, wired as the restore
        // command wires it.
        use crate::capture::{RestorePhase, RestoreProgress, RestoreReporter};
        let db = Database::parse(&dbc_ab_text(1)).unwrap();
        let root = TempDir::new().unwrap();
        let v = validity("capture-a", 0);
        let len = build_and_persist_ab(root.path(), &v, &db, 2000);
        let pyramid_files = std::fs::read_dir(root.path())
            .unwrap()
            .filter_map(Result::ok)
            .filter(|e| e.file_name() != MANIFEST_FILE)
            .count();

        let scratch = TempDir::new().unwrap();
        let pid = uuid::Uuid::new_v4();
        {
            let store = TraceStore::new_disk(scratch.path()).unwrap();
            store.write_scratch_identity(Some(pid));
            for i in 0..len {
                store.append(ab_frame(i as u64 * S, 1, 2));
            }
            store.flush().unwrap();
        }
        let count_prefixed = |prefixes: &[&str]| {
            std::fs::read_dir(scratch.path())
                .unwrap()
                .filter_map(Result::ok)
                .filter(|e| {
                    let name = e.file_name().to_string_lossy().into_owned();
                    prefixes.iter().any(|p| name.starts_with(p))
                })
                .count()
        };
        let index_files = count_prefixed(&["byid."]);
        let frame_files = count_prefixed(&["meta.", "payload."]);

        let out = std::sync::Mutex::new(Vec::new());
        let reporter = RestoreReporter::new(|p| out.lock().unwrap().push(p));
        let booted = TraceStore::new_disk(scratch.path()).unwrap();
        assert!(booted
            .try_reload_reporting(pid, &|p| reporter.capture(p))
            .is_some());
        reporter.end_phase();
        let caches = SignalCacheStore::new(root.path());
        let outcome = caches.restore_reporting(&v, &scopes(&db), len, &|opened, total| {
            reporter.signal_caches(opened, total);
        });
        reporter.end_phase();
        assert_eq!(counts(outcome), (2, 0, 0));

        let out = out.into_inner().unwrap();
        let ends: Vec<RestoreProgress> = out
            .iter()
            .copied()
            .filter(|p| p.files_opened == 0 || p.files_opened == p.total_files)
            .collect();
        let report = |phase, files_opened, total_files| RestoreProgress {
            phase,
            files_opened,
            total_files,
        };
        // The frames phase opens at the metadata count and closes at
        // metadata plus payload.
        let meta_files = count_prefixed(&["meta."]);
        assert_eq!(
            ends,
            [
                report(RestorePhase::CaptureIndex, 0, index_files),
                report(RestorePhase::CaptureIndex, index_files, index_files),
                report(RestorePhase::CaptureFrames, 0, meta_files),
                report(RestorePhase::CaptureFrames, frame_files, frame_files),
                report(RestorePhase::SignalCaches, 0, pyramid_files),
                report(RestorePhase::SignalCaches, pyramid_files, pyramid_files),
            ]
        );
        assert!(index_files > 0 && meta_files > 0 && pyramid_files > 1);
    }

    #[test]
    fn a_touched_but_unchanged_dbc_reopens_every_pyramid() {
        // The case the per-signal fingerprint exists for: a copy, a
        // checkout or a backup tool rewrites a DBC's modification time
        // without changing a byte of it. Nothing it decodes moved, so
        // nothing rebuilds — where the whole-set stamp this replaced
        // discarded every pyramid on exactly this evidence.
        let dbc_dir = TempDir::new().unwrap();
        let path = dbc_dir.path().join("a.dbc");
        std::fs::write(&path, dbc_ab_text(1)).unwrap();
        let read_back = || Database::parse(&std::fs::read_to_string(&path).unwrap()).unwrap();

        let root = TempDir::new().unwrap();
        let v = validity("capture-a", 0);
        let len = build_and_persist_ab(root.path(), &v, &read_back(), 200);

        let before = std::fs::metadata(&path).unwrap().modified().unwrap();
        let touched = before + std::time::Duration::from_hours(1);
        std::fs::File::options()
            .write(true)
            .open(&path)
            .unwrap()
            .set_modified(touched)
            .unwrap();
        assert!(
            std::fs::metadata(&path).unwrap().modified().unwrap() > before,
            "the fixture really did touch the file"
        );

        let reloaded = read_back();
        let reopened = SignalCacheStore::new(root.path());
        assert_eq!(
            counts(reopened.restore(&v, &scopes(&reloaded), len)),
            (2, 0, 0),
        );
        assert!(!reopened.rebuilding(len), "and nothing is announced");
        // Every sample came off disk: these frames decode to nothing.
        let cold = undecodable_store(len);
        let dbs = &on_test_bus(&[&reloaded]);
        for signal in ["A", "B"] {
            let served = reopened.slice(
                Some(TEST_BUS),
                256,
                false,
                signal,
                f64::MIN,
                f64::MAX,
                0,
                &cold,
                dbs,
            );
            assert_eq!(served.len(), 200, "{signal} served from disk");
        }
    }

    #[test]
    #[allow(clippy::float_cmp)]
    fn an_encoding_change_rebuilds_that_signal_and_reopens_the_rest() {
        // Each row is judged alone: `B` is re-encoded (its factor doubles)
        // and `A` is not, so `B`'s pyramid is discarded and `A`'s comes
        // back. Which is which is provable over a store whose frames
        // decode to nothing — `A`'s samples are on disk, `B`'s would have
        // to be decoded again.
        let root = TempDir::new().unwrap();
        let v = validity("capture-a", 0);
        let len = build_and_persist_ab(root.path(), &v, &dbc_ab(1), 200);

        let after = dbc_ab(2);
        let reopened = SignalCacheStore::new(root.path());
        assert_eq!(
            counts(reopened.restore(&v, &scopes(&after), len)),
            (1, 1, 0),
        );
        assert!(
            reopened.rebuilding(len),
            "one signal is owed a rebuild, and that is announced"
        );

        let cold = undecodable_store(len);
        let dbs = &on_test_bus(&[&after]);
        let a = reopened.slice(
            Some(TEST_BUS),
            256,
            false,
            "A",
            f64::MIN,
            f64::MAX,
            0,
            &cold,
            dbs,
        );
        assert_eq!(a.len(), 200, "A came back off disk");
        assert_eq!(a[7].value, 7.0);
        assert_eq!(
            reopened
                .slice(
                    Some(TEST_BUS),
                    256,
                    false,
                    "B",
                    f64::MIN,
                    f64::MAX,
                    0,
                    &cold,
                    dbs
                )
                .len(),
            0,
            "B's pyramid was discarded",
        );
        // …and its level files are no longer where a rebuild of `B` would
        // append: they were parked ([`RetainedPyramid`]), so nothing
        // stale is left under the live name.
        let live: Vec<String> = std::fs::read_dir(root.path())
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        let kept = key_prefix(&SignalKey::dbc(
            TEST_BUS.to_string(),
            256,
            false,
            "A".into(),
        ));
        let dropped = key_prefix(&SignalKey::dbc(
            TEST_BUS.to_string(),
            256,
            false,
            "B".into(),
        ));
        assert!(
            live.iter().any(|n| n.starts_with(&kept)),
            "A's levels: {live:?}"
        );
        assert!(
            !live.iter().any(|n| n.starts_with(&dropped)),
            "B's levels are not under the live name: {live:?}",
        );
        assert_eq!(reopened.retained_signals(), vec!["B".to_string()]);
    }

    // ---- Bounded retention of unreferenced pyramids ------------------

    #[test]
    fn an_unreferenced_pyramid_is_parked_and_revived_when_its_definition_returns() {
        // The pool's whole reason to exist: a signal whose definition was
        // edited away is expensive to have built and cheap to keep, so it
        // is parked rather than deleted — and when the definition comes
        // back unchanged, the samples come back with it.
        let root = TempDir::new().unwrap();
        let v = validity("capture-a", 0);
        let len = build_and_persist_ab(root.path(), &v, &dbc_ab(1), 200);

        let after = dbc_ab(2);
        let session2 = SignalCacheStore::new(root.path());
        let out = session2.restore(&v, &scopes(&after), len);
        assert_eq!(
            (out.reopened, out.rebuilt, out.revived),
            (1, 1, 0),
            "B no longer decodes as its samples were decoded",
        );
        let parked = session2.usage();
        assert_eq!(parked.retained, 1, "…so it is parked, not deleted");
        assert!(parked.retained_bytes > 0, "and its bytes are accounted");
        // The park has to reach the manifest for the next launch to find it.
        assert!(session2.persist(&v, &scopes(&after), Harden::All));
        drop(session2);

        // The edit is undone. `B` now decodes exactly as the parked
        // samples were decoded.
        let back = dbc_ab(1);
        let session3 = SignalCacheStore::new(root.path());
        let out = session3.restore(&v, &scopes(&back), len);
        assert_eq!(
            (out.reopened, out.rebuilt, out.revived),
            (2, 0, 1),
            "A reopened; B came back out of the retention pool",
        );
        assert!(!session3.rebuilding(len), "so nothing is owed a rebuild");
        let usage = session3.usage();
        assert_eq!(usage.retained, 0, "the pool gave its entry back");
        assert_eq!(usage.revivals, 1);

        // Proof the samples are the parked ones: these frames decode to
        // nothing, so anything served came off disk.
        let cold = undecodable_store(len);
        let dbs = &on_test_bus(&[&back]);
        for signal in ["A", "B"] {
            assert_eq!(
                session3
                    .slice(
                        Some(TEST_BUS),
                        256,
                        false,
                        signal,
                        f64::MIN,
                        f64::MAX,
                        0,
                        &cold,
                        dbs
                    )
                    .len(),
                200,
                "{signal} served from disk",
            );
        }
    }

    /// Every file under the pyramid root, by name.
    #[cfg(test)]
    fn files_under(root: &std::path::Path) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(root)
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    #[test]
    #[allow(clippy::cast_possible_truncation)]
    fn a_dbc_change_unlinks_nothing_and_the_sweep_does_it_afterwards() {
        // ADR 0048: the invalidation is the in-memory judgement and
        // nothing else. A DBC edit is a gesture answered by a
        // synchronous command, so the unlinking of the level files it
        // orphans — a directory walk plus one unlink per file — is the
        // sweep's, on a thread of its own.
        let root = TempDir::new().unwrap();
        let store = TraceStore::new();
        for i in 0..200usize {
            store.append(ab_frame(i as u64 * S, (i % 50) as u16, (i % 40) as u16));
        }
        let db = dbc_ab_scaled(1, 1);
        // No retention: a pyramid whose definition moved is dropped
        // outright, which is the case that leaves files behind.
        let cache = SignalCacheStore::new_unbounded(root.path());
        cache.set_retention_cap(0);
        for signal in ["A", "B"] {
            let _ = cache.slice(
                Some(TEST_BUS),
                256,
                false,
                signal,
                f64::MIN,
                f64::MAX,
                0,
                &store,
                &on_test_bus(&[&db]),
            );
        }
        let before = files_under(root.path());
        assert!(
            before.len() >= 2,
            "two pyramids left level files: {before:?}"
        );

        cache.invalidate_dbcs(&no_dbcs());
        assert_eq!(cache.usage().live, 0, "both series left the live set");
        assert_eq!(
            files_under(root.path()),
            before,
            "the invalidation itself unlinked nothing",
        );

        cache.sweep_unreferenced();
        assert!(
            files_under(root.path()).is_empty(),
            "the sweep took the orphaned level files",
        );
    }

    #[test]
    #[allow(clippy::cast_possible_truncation)]
    fn the_sweep_keeps_what_is_live_and_takes_only_the_rest() {
        // The keep list is recomputed from live state at sweep time, so
        // a series decoded again between the invalidation and the sweep
        // keeps its files — the sweep can be arbitrarily late without
        // ever taking a live pyramid's levels.
        let root = TempDir::new().unwrap();
        let store = TraceStore::new();
        for i in 0..200usize {
            store.append(ab_frame(i as u64 * S, (i % 50) as u16, (i % 40) as u16));
        }
        let db = dbc_ab_scaled(1, 1);
        let cache = SignalCacheStore::new_unbounded(root.path());
        cache.set_retention_cap(0);
        for signal in ["A", "B"] {
            let _ = cache.slice(
                Some(TEST_BUS),
                256,
                false,
                signal,
                f64::MIN,
                f64::MAX,
                0,
                &store,
                &on_test_bus(&[&db]),
            );
        }
        cache.invalidate_dbcs(&no_dbcs());
        // Decoded again before the sweep gets a turn.
        let _ = cache.slice(
            Some(TEST_BUS),
            256,
            false,
            "A",
            f64::MIN,
            f64::MAX,
            0,
            &store,
            &on_test_bus(&[&db]),
        );
        cache.sweep_unreferenced();

        assert_eq!(cache.usage().live, 1);
        let left = files_under(root.path());
        assert!(!left.is_empty(), "the live series kept its levels");
        assert_eq!(
            cache
                .slice(
                    Some(TEST_BUS),
                    256,
                    false,
                    "A",
                    f64::MIN,
                    f64::MAX,
                    0,
                    &undecodable_store(200),
                    &on_test_bus(&[&db]),
                )
                .len(),
            200,
            "and they still serve",
        );
    }

    #[test]
    #[allow(clippy::cast_possible_truncation)]
    fn the_background_sweep_drains_what_an_invalidation_left() {
        // The production path: the command requests the sweep and
        // returns; a thread of its own does the unlinking.
        let root = TempDir::new().unwrap();
        let store = TraceStore::new();
        for i in 0..200usize {
            store.append(ab_frame(i as u64 * S, (i % 50) as u16, (i % 40) as u16));
        }
        let db = dbc_ab_scaled(1, 1);
        let cache = SignalCacheStore::new_unbounded(root.path());
        cache.set_retention_cap(0);
        let _ = cache.slice(
            Some(TEST_BUS),
            256,
            false,
            "A",
            f64::MIN,
            f64::MAX,
            0,
            &store,
            &on_test_bus(&[&db]),
        );
        assert!(!files_under(root.path()).is_empty());

        cache.invalidate_dbcs(&no_dbcs());
        cache.sweep_unreferenced_in_background();
        // Several requests in a row are drained by one sweeper, not by
        // one thread each.
        cache.sweep_unreferenced_in_background();
        cache.sweep_unreferenced_in_background();

        let deadline = std::time::Instant::now() + Duration::from_secs(10);
        while !files_under(root.path()).is_empty() {
            assert!(
                std::time::Instant::now() < deadline,
                "the background sweep never took the orphaned files",
            );
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    #[allow(clippy::cast_possible_truncation)]
    fn the_retention_pool_evicts_the_oldest_park_at_its_byte_bound() {
        // The pool is bounded by bytes and gives up its oldest entry
        // first: what was parked longest ago is what a returning
        // definition is least likely to be waiting for.
        let root = TempDir::new().unwrap();
        let store = TraceStore::new();
        for i in 0..200usize {
            store.append(ab_frame(i as u64 * S, (i % 50) as u16, (i % 40) as u16));
        }
        let first = dbc_ab_scaled(1, 1);
        let cache = SignalCacheStore::new_unbounded(root.path());
        let dbs = &on_test_bus(&[&first]);
        for signal in ["A", "B"] {
            let _ = cache.slice(
                Some(TEST_BUS),
                256,
                false,
                signal,
                f64::MIN,
                f64::MAX,
                0,
                &store,
                dbs,
            );
        }
        let v = validity("capture-a", 0);
        assert!(cache.persist(&v, &scopes(&first), Harden::All));

        // A is re-encoded and parks; B's chain has not moved, so it stays.
        let a_moved = dbc_ab_scaled(2, 1);
        cache.invalidate_dbcs(&scopes(&a_moved));
        assert_eq!(cache.retained_signals(), vec!["A".to_string()]);
        let one = cache.usage().retained_bytes;
        assert!(one > 0);

        // Bound the pool at exactly what one park costs, then park B too.
        cache.set_retention_cap(one);
        assert!(cache.persist(&v, &scopes(&a_moved), Harden::All));
        let both_moved = dbc_ab_scaled(2, 2);
        cache.invalidate_dbcs(&scopes(&both_moved));

        let usage = cache.usage();
        assert_eq!(
            cache.retained_signals(),
            vec!["B".to_string()],
            "oldest out"
        );
        assert_eq!(usage.retained, 1);
        assert_eq!(usage.evictions, 1);
        assert_eq!(usage.retained_bytes, one, "the pool sits inside its bound");
        assert_eq!(usage.retention_cap_bytes, one);
    }

    #[test]
    fn the_retention_pool_never_survives_a_capture_or_low_water_change() {
        // The two whole-set gates stay hard. A parked pyramid is still a
        // pyramid of *these* frames trimmed to *this* mark; neither is a
        // fact one signal can be right about on its own, so a change in
        // either discards the pool rather than parking through it.
        let park_one = |root: &Path| {
            let v = validity("capture-a", 0);
            let len = build_and_persist_ab(root, &v, &dbc_ab(1), 200);
            let session = SignalCacheStore::new(root);
            assert_eq!(session.restore(&v, &scopes(&dbc_ab(2)), len).revived, 0);
            assert_eq!(session.usage().retained, 1);
            assert!(session.persist(&v, &scopes(&dbc_ab(2)), Harden::All));
            len
        };
        let back = dbc_ab(1);
        for (label, v) in [
            ("another capture", validity("capture-b", 0)),
            ("another eviction mark", validity("capture-a", 5)),
        ] {
            let root = TempDir::new().unwrap();
            let len = park_one(root.path());
            let session = SignalCacheStore::new(root.path());
            let out = session.restore(&v, &scopes(&back), len);
            assert_eq!(out.revived, 0, "{label}: nothing is resurrected");
            assert_eq!(out.reopened, 0, "{label}: and nothing is reopened");
            assert_eq!(session.usage().retained, 0, "{label}: the pool is gone");
            assert_eq!(
                std::fs::read_dir(root.path()).unwrap().count(),
                0,
                "{label}: its files with it",
            );
        }
    }

    #[test]
    #[allow(clippy::cast_possible_truncation)]
    fn a_dbc_change_parks_what_it_re_encoded_and_leaves_the_rest_live() {
        // The in-session half. A DBC-set change used to drop every
        // DBC-backed pyramid; each is now judged by the same fingerprint
        // a restore judges it by, so one whose candidate chain did not
        // move keeps decoding, and one whose did is parked for its
        // definition's return rather than deleted.
        let root = TempDir::new().unwrap();
        let store = TraceStore::new();
        for i in 0..200usize {
            store.append(ab_frame(i as u64 * S, (i % 50) as u16, (i % 40) as u16));
        }
        let before = dbc_ab(1);
        let cache = SignalCacheStore::new_unbounded(root.path());
        let dbs = &on_test_bus(&[&before]);
        for signal in ["A", "B"] {
            let _ = cache.slice(
                Some(TEST_BUS),
                256,
                false,
                signal,
                f64::MIN,
                f64::MAX,
                0,
                &store,
                dbs,
            );
        }
        assert!(cache.persist(&validity("capture-a", 0), &scopes(&before), Harden::All));

        let after = dbc_ab(2);
        cache.invalidate_dbcs(&scopes(&after));
        assert_eq!(cache.usage().live, 1, "A still decodes what it decoded");
        assert_eq!(cache.retained_signals(), vec!["B".to_string()]);

        // …and putting the definition back brings the samples back, with
        // no frame re-read: these frames decode to nothing.
        cache.invalidate_dbcs(&scopes(&before));
        assert_eq!(cache.usage().retained, 0);
        assert_eq!(cache.usage().revivals, 1);
        let cold = undecodable_store(200);
        let cold_dbs = &on_test_bus(&[&before]);
        assert_eq!(
            cache
                .slice(
                    Some(TEST_BUS),
                    256,
                    false,
                    "B",
                    f64::MIN,
                    f64::MAX,
                    0,
                    &cold,
                    cold_dbs
                )
                .len(),
            200,
            "B is the pyramid it was, not a rebuild",
        );
    }

    #[test]
    #[allow(clippy::cast_possible_truncation)]
    fn one_signal_on_two_buses_parks_as_two_independent_entries() {
        // The retention pool is keyed by the *whole* series identity,
        // not by signal name: `SignalKey` carries `bus_id`, so the same
        // name on two buses is two caches — and when the definition
        // under them moves, two parks with their own level files. No
        // code change made this so; it is what the key already said,
        // and this pins it against a future "one park per signal".
        let root = TempDir::new().unwrap();
        let store = TraceStore::new();
        for i in 0..200usize {
            let t = i as u64 * 2 * S;
            store.append(ab_frame_on("pt", t, (i % 50) as u16, 0));
            store.append(ab_frame_on("ch", t + S, (i % 40) as u16, 0));
        }
        let before = dbc_ab_scaled(1, 1);
        let cache = SignalCacheStore::new_unbounded(root.path());
        let two = bus_set(&["pt", "ch"]);
        let dbs = &assigned_to(&[&before], &two);
        for bus in ["pt", "ch"] {
            let built = cache.slice(
                Some(bus),
                256,
                false,
                "A",
                f64::MIN,
                f64::MAX,
                0,
                &store,
                dbs,
            );
            assert_eq!(built.len(), 200, "{bus} built");
        }
        assert!(cache.persist(
            &validity("capture-a", 0),
            &assigned_to(&[&before], &two),
            Harden::All
        ));

        // One edit, under both series at once — the database is
        // assigned to both buses, so it is a candidate for either.
        let after = dbc_ab_scaled(2, 1);
        cache.invalidate_dbcs(&assigned_to(&[&after], &two));
        assert_eq!(cache.usage().retained, 2, "one park per bus");
        assert_eq!(
            cache.retained_signals(),
            vec!["A".to_string(), "A".to_string()],
            "…of one signal name",
        );
        let caches = cache.caches.lock().unwrap();
        let mut buses: Vec<Option<String>> = caches
            .retained
            .iter()
            .map(|r| named(r.signal.key().as_ref()).bus_id.clone())
            .collect();
        buses.sort();
        assert_eq!(
            buses,
            vec![Some("ch".to_string()), Some("pt".to_string())],
            "the parks are told apart by bus",
        );
        let file_bases: std::collections::HashSet<&str> =
            caches.retained.iter().map(|r| r.base.as_str()).collect();
        assert_eq!(file_bases.len(), 2, "and hold their own level files");
    }

    #[test]
    #[allow(clippy::cast_possible_truncation)]
    fn an_a_to_b_to_a_edit_leaves_one_park_not_two() {
        // The pool keeps every park it holds — a park is real samples,
        // and a user who wants the disk back lowers the bound. That is
        // not the same as accumulating a park per edit: parking runs
        // *before* `revive_retained` inside one `invalidate_dbcs`, so a
        // definition's return hands its own park back in the same
        // breath it parks what replaced it. A -> B -> A therefore ends
        // with exactly one park, B's. Two persistent parks of one key
        // need a third distinct encoding.
        let root = TempDir::new().unwrap();
        let store = TraceStore::new();
        for i in 0..200usize {
            store.append(ab_frame(i as u64 * S, (i % 50) as u16, (i % 40) as u16));
        }
        let v = validity("capture-a", 0);
        let (a, b, c) = (
            dbc_ab_scaled(1, 1),
            dbc_ab_scaled(2, 1),
            dbc_ab_scaled(3, 1),
        );
        let cache = SignalCacheStore::new_unbounded(root.path());
        // Serve `A` under `db`. The stamp that makes a park judgeable is
        // taken when the cache is built, so the persist here is about the
        // manifest, not about the park.
        let built = |db: &Database| {
            let dbs = on_test_bus(&[db]);
            let served = cache.slice(
                Some(TEST_BUS),
                256,
                false,
                "A",
                f64::MIN,
                f64::MAX,
                0,
                &store,
                &dbs,
            );
            assert_eq!(served.len(), 200);
            assert!(cache.persist(&v, &scopes(db), Harden::All));
        };

        built(&a);
        cache.invalidate_dbcs(&scopes(&b));
        assert_eq!(cache.usage().retained, 1, "A parked");
        built(&b);

        cache.invalidate_dbcs(&scopes(&a));
        let usage = cache.usage();
        assert_eq!(usage.retained, 1, "one park after A -> B -> A, not two");
        assert_eq!(usage.revivals, 1, "A came back rather than rebuilding");
        let fp_b = signal_fingerprint::dbc_encoding(&scopes(&b), Some(TEST_BUS), 256, false, "A");
        {
            let caches = cache.caches.lock().unwrap();
            assert_eq!(
                caches.retained[0].signal.encoding.as_deref(),
                Some(fp_b.as_str()),
                "the one left is B's — the definition that is now gone",
            );
        }

        // A third distinct encoding is what it takes for one key to
        // hold two parks. The ruling is that the pool then keeps both.
        built(&a);
        cache.invalidate_dbcs(&scopes(&c));
        assert_eq!(cache.usage().retained, 2, "B's park and now A's");
    }

    #[test]
    #[allow(clippy::cast_possible_truncation)]
    fn a_pyramid_built_this_session_parks_like_any_other() {
        // The fingerprint is stamped when a cache is **built**, not when
        // the manifest is next written. Stamping at persist made
        // "a definition's return hands the samples back" true of a
        // long-running session and false of one that had just plotted a
        // signal: an unstamped cache cannot be judged, so it was dropped.
        // Nothing here persists, and the park still happens.
        let root = TempDir::new().unwrap();
        let store = TraceStore::new();
        for i in 0..200usize {
            store.append(ab_frame(i as u64 * S, (i % 50) as u16, (i % 40) as u16));
        }
        let before = dbc_ab_scaled(1, 1);
        let cache = SignalCacheStore::new_unbounded(root.path());
        let built = cache.slice(
            Some(TEST_BUS),
            256,
            false,
            "A",
            f64::MIN,
            f64::MAX,
            0,
            &store,
            &on_test_bus(&[&before]),
        );
        assert_eq!(built.len(), 200, "A built");

        let after = dbc_ab_scaled(2, 1);
        cache.invalidate_dbcs(&scopes(&after));
        assert_eq!(
            cache.retained_signals(),
            vec!["A".to_string()],
            "a pyramid built since the last persist is parked, not dropped",
        );

        // …and it is a real park: the definition's return hands the
        // samples back rather than re-decoding them. These frames decode
        // to nothing, so anything served came off disk.
        cache.invalidate_dbcs(&scopes(&before));
        let usage = cache.usage();
        assert_eq!(usage.retained, 0, "the pool gave its entry back");
        assert_eq!(usage.revivals, 1);
        let cold = undecodable_store(200);
        assert_eq!(
            cache
                .slice(
                    Some(TEST_BUS),
                    256,
                    false,
                    "A",
                    f64::MIN,
                    f64::MAX,
                    0,
                    &cold,
                    &on_test_bus(&[&before]),
                )
                .len(),
            200,
            "A is the pyramid it was, not a rebuild",
        );
    }

    #[test]
    #[allow(clippy::cast_possible_truncation)]
    fn unassigning_a_database_parks_its_caches_and_assigning_it_back_revives_them() {
        // Assignment is the cache lifecycle boundary. Unassigning a
        // database from a bus takes it out of that bus's candidate
        // chains, so every cache it decoded is re-encoded and parks;
        // assigning it back restores the chain, so the parks come home
        // rather than being decoded a second time.
        let root = TempDir::new().unwrap();
        let store = TraceStore::new();
        for i in 0..200usize {
            store.append(ab_frame(i as u64 * S, (i % 50) as u16, (i % 40) as u16));
        }
        let db = dbc_ab(1);
        let cache = SignalCacheStore::new_unbounded(root.path());
        for signal in ["A", "B"] {
            let built = cache.slice(
                Some(TEST_BUS),
                256,
                false,
                signal,
                f64::MIN,
                f64::MAX,
                0,
                &store,
                &on_test_bus(&[&db]),
            );
            assert_eq!(built.len(), 200, "{signal} built");
        }

        // Unassigned: the database is a candidate for no bus, so both
        // series' chains are empty and both pyramids park.
        cache.invalidate_dbcs(&assigned_to(&[&db], &[]));
        let usage = cache.usage();
        assert_eq!(usage.live, 0, "nothing still decodes");
        // Sorted: the two parks are taken in one walk of the live caches,
        // whose order is a hash map's.
        let mut parked = cache.retained_signals();
        parked.sort();
        assert_eq!(parked, vec!["A".to_string(), "B".to_string()]);
        assert_eq!(usage.retained, 2);

        // Assigned back to the bus its frames arrive on: both revive.
        cache.invalidate_dbcs(&on_test_bus(&[&db]));
        let usage = cache.usage();
        assert_eq!(usage.retained, 0, "the pool gave both entries back");
        assert_eq!(usage.revivals, 2);
        let cold = undecodable_store(200);
        for signal in ["A", "B"] {
            assert_eq!(
                cache
                    .slice(
                        Some(TEST_BUS),
                        256,
                        false,
                        signal,
                        f64::MIN,
                        f64::MAX,
                        0,
                        &cold,
                        &on_test_bus(&[&db]),
                    )
                    .len(),
                200,
                "{signal} served from disk, not re-decoded",
            );
        }
    }

    #[test]
    #[allow(clippy::cast_possible_truncation)]
    fn unassigning_a_database_from_another_bus_leaves_this_series_decoding() {
        // A series takes one bus's frames and decodes them against one
        // definition; what else the database holding that definition is
        // assigned to is no part of it (ADR 0054). Unchecking some
        // *other* bus must therefore cost nothing at all — not a park,
        // not a revival, not a rebuild.
        let root = TempDir::new().unwrap();
        let store = TraceStore::new();
        for i in 0..200usize {
            store.append(ab_frame(i as u64 * S, (i % 50) as u16, (i % 40) as u16));
        }
        let db = dbc_ab(1);
        let both = bus_set(&[TEST_BUS, "other"]);
        let cache = SignalCacheStore::new_unbounded(root.path());
        for signal in ["A", "B"] {
            let built = cache.slice(
                Some(TEST_BUS),
                256,
                false,
                signal,
                f64::MIN,
                f64::MAX,
                0,
                &store,
                &assigned_to(&[&db], &both),
            );
            assert_eq!(built.len(), 200, "{signal} built");
        }

        cache.invalidate_dbcs(&on_test_bus(&[&db]));
        let usage = cache.usage();
        assert_eq!(usage.live, 2, "both series still decode");
        assert_eq!(usage.retained, 0, "nothing was parked");
        assert_eq!(usage.revivals, 0, "…so nothing had to be handed back");
    }

    #[test]
    #[allow(clippy::cast_possible_truncation)]
    fn a_database_that_does_not_win_leaves_the_series_decoding() {
        // Decode is first-eligible-wins per signal, so a further
        // database defining the same signal behind the incumbent
        // supplies no sample and is no part of what these samples were
        // decoded under (ADR 0054). Loading it must leave the pyramids
        // alone — and putting it in front, which *is* a change of
        // definition, must park the signal it disagrees about.
        let root = TempDir::new().unwrap();
        let store = TraceStore::new();
        for i in 0..200usize {
            store.append(ab_frame(i as u64 * S, (i % 50) as u16, (i % 40) as u16));
        }
        let first = dbc_ab(1);
        let second = dbc_ab(2);
        let cache = SignalCacheStore::new_unbounded(root.path());
        for signal in ["A", "B"] {
            let built = cache.slice(
                Some(TEST_BUS),
                256,
                false,
                signal,
                f64::MIN,
                f64::MAX,
                0,
                &store,
                &on_test_bus(&[&first]),
            );
            assert_eq!(built.len(), 200, "{signal} built");
        }

        cache.invalidate_dbcs(&on_test_bus(&[&first, &second]));
        let usage = cache.usage();
        assert_eq!(usage.live, 2, "the incumbent still decodes both");
        assert_eq!(usage.retained, 0, "the database behind it parked nothing");

        // In front, it decodes `B` at another scale and `A` exactly as
        // the incumbent does: one park, and only one.
        cache.invalidate_dbcs(&on_test_bus(&[&second, &first]));
        assert_eq!(cache.usage().live, 1, "A decodes the same either way");
        assert_eq!(cache.retained_signals(), vec!["B".to_string()]);
    }

    #[test]
    #[allow(clippy::cast_possible_truncation)]
    fn a_park_is_revived_by_the_fingerprint_not_by_the_file_it_came_from() {
        // What restores a parked pyramid is the *encoding*, not the
        // identity of the database that produced it. A second, separately
        // parsed database defining the signal exactly as the first did
        // hands the samples back when it is assigned to the bus — which
        // is what makes "any assigned database that provides the signal
        // restores the view" true of the samples as well as of the
        // configuration.
        let root = TempDir::new().unwrap();
        let store = TraceStore::new();
        for i in 0..200usize {
            store.append(ab_frame(i as u64 * S, (i % 50) as u16, (i % 40) as u16));
        }
        let first = dbc_ab(1);
        let cache = SignalCacheStore::new_unbounded(root.path());
        let built = cache.slice(
            Some(TEST_BUS),
            256,
            false,
            "A",
            f64::MIN,
            f64::MAX,
            0,
            &store,
            &on_test_bus(&[&first]),
        );
        assert_eq!(built.len(), 200);

        // The database it was decoded against leaves the project entirely.
        cache.invalidate_dbcs(&no_dbcs());
        assert_eq!(cache.retained_signals(), vec!["A".to_string()]);
        drop(first);

        // A different database — parsed on its own, and outliving the one
        // the samples were decoded against — is assigned to the same bus.
        // It defines `A` the same way, so the fingerprint matches and the
        // park comes home.
        let replacement = dbc_ab(1);
        cache.invalidate_dbcs(&on_test_bus(&[&replacement]));
        let usage = cache.usage();
        assert_eq!(usage.retained, 0);
        assert_eq!(usage.revivals, 1, "revived by fingerprint");
        let cold = undecodable_store(200);
        assert_eq!(
            cache
                .slice(
                    Some(TEST_BUS),
                    256,
                    false,
                    "A",
                    f64::MIN,
                    f64::MAX,
                    0,
                    &cold,
                    &on_test_bus(&[&replacement]),
                )
                .len(),
            200,
            "the replacement inherited the samples rather than re-decoding",
        );
    }

    #[test]
    fn a_restore_reports_the_bytes_it_reused_and_the_bytes_it_owes() {
        // Counts alone cannot answer "are we saving time or wasting
        // disk": one reopened pyramid over a long capture and one over a
        // short one are the same count and wildly different savings. The
        // honest figure is the samples themselves — live slots at the
        // stored slot size.
        let root = TempDir::new().unwrap();
        let v = validity("capture-a", 0);
        let len = build_and_persist_ab(root.path(), &v, &dbc_ab(1), 200);

        let after = dbc_ab(2);
        let session = SignalCacheStore::new(root.path());
        let out = session.restore(&v, &scopes(&after), len);
        assert_eq!((out.reopened, out.rebuilt), (1, 1));
        assert!(
            out.reused_bytes >= 200 * cannet_spill::SAMPLE_ENTRY_BYTES as u64,
            "at least A's 200 level-0 samples: {}",
            out.reused_bytes,
        );
        assert_eq!(
            out.reused_bytes, out.rebuilt_bytes,
            "A and B hold the same samples, so what was saved is what is owed",
        );
        // Nothing reused and nothing owed when there was nothing offered.
        let empty = TempDir::new().unwrap();
        let fresh = SignalCacheStore::new(empty.path());
        assert_eq!(
            fresh.restore(&v, &scopes(&after), len),
            RestoreOutcome::default(),
        );
    }

    #[test]
    fn the_usage_report_names_the_pyramids_nothing_has_read() {
        // Disk that never earns its keep has to be visible, or the cache
        // grows on evidence nobody ever looks at. A restored pyramid is
        // unread until a serve asks it for something.
        let root = TempDir::new().unwrap();
        let v = validity("capture-a", 0);
        let len = build_and_persist_ab(root.path(), &v, &dbc_ab(1), 200);

        let db = dbc_ab(1);
        let session = SignalCacheStore::new(root.path());
        assert_eq!(session.restore(&v, &scopes(&db), len).reopened, 2);
        let cold = session.usage();
        assert_eq!((cold.live, cold.unread), (2, 2), "nothing read yet");
        assert!(cold.unread_bytes > 0);

        let store = undecodable_store(len);
        let dbs = &on_test_bus(&[&db]);
        let _ = session.slice(
            Some(TEST_BUS),
            256,
            false,
            "A",
            f64::MIN,
            f64::MAX,
            0,
            &store,
            dbs,
        );
        let warm = session.usage();
        assert_eq!(
            (warm.live, warm.unread),
            (2, 1),
            "one pyramid has now earned its keep; the other has not",
        );
        assert!(
            warm.unread_bytes < cold.unread_bytes,
            "and the bytes nobody has read shrank with it",
        );
    }

    #[test]
    #[allow(clippy::cast_possible_truncation, clippy::float_cmp)]
    fn the_invalidated_subset_rebuilds_in_one_walk_of_its_message() {
        // The rebuild of what a restore judged out is a *shared* scan: one
        // walk of the message for the whole invalidated subset, and the
        // pyramids that came back off disk take no part in it. Their
        // cursors already sit at the tip, and `scan_chunk` decodes only the
        // names of targets a frame is still ahead of.
        //
        // Counting the walk's chunks is only meaningful over a serve that
        // runs it to the end, so the store is the unbounded one: under the
        // shipping wall-clock budget a slow enough machine stops the serve
        // mid-walk and the count measures the machine, not the sharing.
        let root = TempDir::new().unwrap();
        let v = validity("capture-a", 0);
        let n = CATCH_UP_CHUNK_FRAMES + 500;
        let len = build_and_persist_ab(root.path(), &v, &dbc_ab(1), n);

        let after = dbc_ab(2);
        let reopened = SignalCacheStore::new_unbounded(root.path());
        assert_eq!(reopened.restore(&v, &scopes(&after), len).rebuilt, 1);

        let dbs = &on_test_bus(&[&after]);
        let fetches = std::cell::Cell::new(0usize);
        let keys = catch_up_through(
            &reopened,
            &[query_on(256, "A"), query_on(256, "B")],
            len,
            dbs,
            |_, from, to| {
                fetches.set(fetches.get() + 1);
                (from..to)
                    .map(|i| (i, ab_frame(i as u64 * S, (i % 50) as u16, (i % 40) as u16)))
                    .collect()
            },
        );
        assert_eq!(
            fetches.get(),
            len.div_ceil(CATCH_UP_CHUNK_FRAMES),
            "one walk of the message, not one per invalidated signal",
        );
        // `A` is exactly the pyramid that was persisted — the walk neither
        // re-read nor re-appended it.
        assert_eq!(
            with_cache(&reopened, &keys[0], |c| (c.levels[0].len(), c.next_index)),
            (n, len),
        );
        assert_eq!(
            with_cache(&reopened, &keys[0], |c| c.levels[0].get(7).1),
            7.0
        );
        // `B` was rebuilt, at the encoding that invalidated it.
        assert_eq!(
            with_cache(&reopened, &keys[1], |c| (c.levels[0].len(), c.next_index)),
            (n, len),
        );
        assert_eq!(
            with_cache(&reopened, &keys[1], |c| c.levels[0].get(7).1),
            14.0,
            "twice the raw value, as the new factor says",
        );

        // The mechanism, at the seam the shared walk runs through: a target
        // the scan is behind contributes decode work, one already past the
        // frames contributes none.
        let targets = [
            GroupTarget {
                bus_id: TEST_BUS,
                signal_name: "A",
                next_index: 10,
            },
            GroupTarget {
                bus_id: TEST_BUS,
                signal_name: "B",
                next_index: 0,
            },
        ];
        let mut out = vec![Vec::new(), Vec::new()];
        let scanned = scan_chunk(
            ScanUnit::Message {
                message_id: 256,
                extended: false,
            },
            &targets,
            0..10,
            dbs,
            &|_, from, to| {
                (from..to)
                    .map(|i| (i, ab_frame(i as u64 * S, 1, 2)))
                    .collect()
            },
            &mut out,
        );
        assert_eq!(scanned, 10, "the frames were walked once");
        assert!(out[0].is_empty(), "the caught-up target decoded nothing");
        assert_eq!(out[1].len(), 10, "the one behind decoded every frame");
    }

    #[test]
    fn a_manifest_row_without_a_fingerprint_rebuilds_unless_it_is_file_backed() {
        // Manifests written before per-signal fingerprints existed carry no
        // `encoding` at all, and the two provenances answer differently.
        //
        // A DBC-backed row's fingerprint is a fact about the *model* it was
        // decoded against, which the row itself does not carry — absent,
        // there is nothing to judge it by, so it rebuilds (the safe
        // direction, and the raw frames are still there).
        //
        // A file-backed row's fingerprint is a function of the row's own
        // fields (source path, group index, channel name), so its absence
        // hides nothing — re-deriving it is exact. And there is nothing to
        // rebuild one from: its samples were read once, at import, from a
        // file that may be long gone. It comes back on the capture identity
        // that has always been all it depended on.
        let root = TempDir::new().unwrap();
        let v = validity("capture-a", 0);
        let store = TraceStore::new();
        for i in 0..200u64 {
            store.append(val_frame(i * S, (i % 50) as u16));
        }
        let db = load_dbc();
        let dbs = &on_test_bus(&[&db]);
        {
            let cache = SignalCacheStore::new(root.path());
            let _ = cache.slice(
                Some(TEST_BUS),
                256,
                false,
                "X",
                f64::MIN,
                f64::MAX,
                0,
                &store,
                dbs,
            );
            cache.fill_file_backed(&file_info(7, "Speed"), &ramp(10));
            assert!(cache.persist(&v, &scopes(&db), Harden::All));
        }

        let path = root.path().join(MANIFEST_FILE);
        let mut json: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        for signal in json["signals"].as_array_mut().unwrap() {
            assert!(
                signal.as_object_mut().unwrap().remove("encoding").is_some(),
                "the persist wrote one to remove"
            );
        }
        std::fs::write(&path, serde_json::to_vec(&json).unwrap()).unwrap();

        let reopened = SignalCacheStore::new(root.path());
        assert_eq!(
            counts(reopened.restore(&v, &scopes(&db), store.len())),
            (1, 1, 0),
        );
        assert_eq!(
            reopened.file_signals().len(),
            1,
            "the file-backed row is the one that came back",
        );
    }

    #[test]
    fn a_persisted_row_naming_no_bus_is_dropped_rather_than_restored() {
        // A project saved before bus assignment governed decode can have
        // left a DBC-backed pyramid that names no bus. Nothing decodes
        // such a series now (ADR 0054), so there is no bucket to restore
        // it into: reopening it would leave a series in the store — and
        // in the next manifest — that no decode can ever add to, and
        // parking it would hold disk against a definition that can never
        // come back. It is dropped, with its files, and it is not
        // counted as owed a rebuild either, because nothing will rebuild
        // it. What the user sees instead is the reference itself,
        // reported Not Decoded in the signal mapping panel.
        let root = TempDir::new().unwrap();
        let v = validity("capture-a", 0);
        let store = TraceStore::new();
        for i in 0..200u64 {
            store.append(val_frame(i * S, (i % 50) as u16));
        }
        let db = load_dbc();
        let dbs = &on_test_bus(&[&db]);
        {
            let cache = SignalCacheStore::new(root.path());
            let _ = cache.slice(
                Some(TEST_BUS),
                256,
                false,
                "X",
                f64::MIN,
                f64::MAX,
                0,
                &store,
                dbs,
            );
            cache.fill_file_backed(&file_info(7, "Speed"), &ramp(10));
            assert!(cache.persist(&v, &scopes(&db), Harden::All));
        }

        // Rewrite what the prior session left into what a pre-per-bus
        // project left: the DBC-backed row names no bus, and its level
        // files sit under the name that key hashes to. The file-backed
        // row rides along as the control — its `bus_id` is `None` too,
        // and it must still come back.
        let scoped = key_prefix(&SignalKey::dbc(
            TEST_BUS.to_string(),
            256,
            false,
            "X".to_string(),
        ));
        let busless = key_prefix(&SignalKey {
            bus_id: None,
            slot: 256,
            extended: false,
            signal: "X".to_string(),
            origin: SignalOrigin::Dbc,
        });
        assert!(rename_prefix(root.path(), &scoped, &busless));
        let path = root.path().join(MANIFEST_FILE);
        let mut json: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        for signal in json["signals"].as_array_mut().unwrap() {
            let row = signal.as_object_mut().unwrap();
            if row.contains_key("file") {
                continue;
            }
            row.insert("bus_id".into(), serde_json::Value::Null);
        }
        std::fs::write(&path, serde_json::to_vec(&json).unwrap()).unwrap();

        let reopened = SignalCacheStore::new(root.path());
        assert_eq!(
            counts(reopened.restore(&v, &scopes(&db), store.len())),
            (1, 0, 0),
            "the file-backed row came back; the busless one was not restored, \
             not rebuilt and not parked",
        );
        assert_eq!(reopened.file_signals().len(), 1);
        assert_eq!(reopened.usage().retained, 0);
        let left: Vec<String> = std::fs::read_dir(root.path())
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|n| n.starts_with(&busless))
            .collect();
        assert!(
            left.is_empty(),
            "the dropped row's files are still there: {left:?}"
        );
    }

    #[test]
    fn a_shutdown_persist_leaves_the_levels_owing_the_device_nothing() {
        // ADR 0047's shutdown rule: a manifest is only ever written over
        // pages the disk has already been given, and the shutdown flavour
        // leaves nothing behind at all.
        let store = TraceStore::new();
        for i in 0..200u64 {
            store.append(val_frame(i * S, (i % 50) as u16));
        }
        let db = load_dbc();
        let dbs = &on_test_bus(&[&db]);
        let root = TempDir::new().unwrap();
        let cache = SignalCacheStore::new(root.path());
        let v = validity("capture-a", 0);

        let _ = cache.slice(
            Some(TEST_BUS),
            256,
            false,
            "X",
            f64::MIN,
            f64::MAX,
            0,
            &store,
            dbs,
        );
        assert!(cache.unflushed() > 0, "a fresh pyramid owes its pages");
        assert!(cache.persist(&v, &no_dbcs(), Harden::All));
        assert_eq!(
            cache.unflushed(),
            0,
            "the manifest went out over flushed pages"
        );

        // And with nothing appended since, the next one has nothing to do.
        cache.evict_below(f64::NEG_INFINITY); // marks dirty, trims nothing
        assert_eq!(cache.unflushed(), 0);
        assert!(cache.persist(&v, &no_dbcs(), Harden::All));
        assert_eq!(cache.unflushed(), 0);
    }

    #[test]
    fn the_cadence_persist_never_waits_on_the_hot_tail() {
        // The periodic caller's whole job is to shrink what a quit owes
        // without paying for pages that are about to be dirtied again. A
        // live capture appends into one segment per level for hours, so a
        // cadence that flushed it would wait on the same files every tick
        // and *still* leave them dirty. It writes the manifest either way
        // — the manifest describes what has been flushed, and the tail's
        // own entries are re-read from the raw frames if a crash loses
        // them.
        let store = TraceStore::new();
        for i in 0..200u64 {
            store.append(val_frame(i * S, (i % 50) as u16));
        }
        let db = load_dbc();
        let dbs = &on_test_bus(&[&db]);
        let root = TempDir::new().unwrap();
        let cache = SignalCacheStore::new(root.path());
        let v = validity("capture-a", 0);

        let _ = cache.slice(
            Some(TEST_BUS),
            256,
            false,
            "X",
            f64::MIN,
            f64::MAX,
            0,
            &store,
            dbs,
        );
        let owed = cache.unflushed();
        assert!(owed > 0);
        assert!(
            cache.persist(&v, &no_dbcs(), Harden::live_budget()),
            "the manifest is written"
        );
        let after = cache.unflushed();
        assert!(after > 0, "the hot tail is deliberately still owed");
        assert!(after < owed, "…but the sealed segments were taken");

        // Running it again with nothing sealed since is free and changes
        // nothing — the property the live regime depends on.
        cache.evict_below(f64::NEG_INFINITY); // marks dirty, trims nothing
        assert!(cache.persist(&v, &no_dbcs(), Harden::live_budget()));
        assert_eq!(cache.unflushed(), after);

        // The quit behind it still takes everything.
        cache.evict_below(f64::NEG_INFINITY);
        assert!(cache.persist(&v, &no_dbcs(), Harden::All));
        assert_eq!(cache.unflushed(), 0);
    }

    #[test]
    #[allow(clippy::float_cmp)]
    fn a_matching_pyramid_comes_back_instead_of_rebuilding() {
        // The whole point of the feature: a relaunch over a restored capture
        // serves the signal from the pyramid on disk. Proved by restoring
        // against a store whose frames *cannot* decode — a rebuild would
        // return nothing, so every point served came off disk.
        let root = TempDir::new().unwrap();
        let v = validity("capture-a", 0);
        let len = build_and_persist(root.path(), &v);

        let reopened = SignalCacheStore::new(root.path());
        assert_eq!(
            reopened.restore(&v, &scopes(&load_dbc()), len).reopened,
            1,
            "one signal's pyramid"
        );
        let store = undecodable_store(len);
        let db = load_dbc();
        let dbs = &on_test_bus(&[&db]);
        let served = reopened.slice(
            Some(TEST_BUS),
            256,
            false,
            "X",
            f64::MIN,
            f64::MAX,
            0,
            &store,
            dbs,
        );
        assert_eq!(served.len(), 200, "served from the persisted pyramid");
        assert_eq!(served[7].value, 7.0);
        // The all-time extent came back too — it is decoded state, not a
        // window, so re-deriving it would mean re-decoding.
        assert_eq!(
            reopened.min_max(Some(TEST_BUS), 256, false, "X", &store, dbs),
            Some((0.0, 49.0))
        );
    }

    #[test]
    fn every_kind_of_global_gate_mismatch_discards_the_whole_set() {
        // The two gates that stay whole-set: they say whether the *frames*
        // are the same frames, which no per-signal encoding can make up
        // for. Change either and every pyramid goes, files and all. (The
        // DBC set is no longer among them — it is judged per signal, in
        // `an_encoding_change_rebuilds_that_signal_and_reopens_the_rest`.)
        let good = validity("capture-a", 0);
        for changed in [validity("capture-b", 0), validity("capture-a", 64)] {
            let root = TempDir::new().unwrap();
            let len = build_and_persist(root.path(), &good);
            let db = load_dbc();
            let reopened = SignalCacheStore::new(root.path());
            assert_eq!(
                reopened.restore(&changed, &scopes(&db), len).reopened,
                0,
                "{changed:?} must not reuse"
            );
            assert_eq!(
                std::fs::read_dir(root.path()).unwrap().flatten().count(),
                0,
                "a rejected set is wiped, not left to accumulate: {changed:?}",
            );
            // And the next serve rebuilds from the raw frames as it always did.
            let store = TraceStore::new();
            for i in 0..200u64 {
                store.append(val_frame(i * S, (i % 50) as u16));
            }
            let dbs = &on_test_bus(&[&db]);
            let rebuilt = reopened.slice(
                Some(TEST_BUS),
                256,
                false,
                "X",
                f64::MIN,
                f64::MAX,
                0,
                &store,
                dbs,
            );
            assert_eq!(rebuilt.len(), 200);
        }
    }

    #[test]
    fn a_pyramid_ahead_of_the_restored_capture_rebuilds() {
        // A crash between the raw store's last flush and the pyramid's can
        // leave a pyramid that has already read past the frames the store
        // comes back with. Reusing it would skip the frames in between
        // forever, so the set is rejected.
        let root = TempDir::new().unwrap();
        let v = validity("capture-a", 0);
        let len = build_and_persist(root.path(), &v);
        let reopened = SignalCacheStore::new(root.path());
        assert_eq!(
            reopened.restore(&v, &scopes(&load_dbc()), len - 1).rebuilt,
            1,
            "the row whose cursor outran the store rebuilds"
        );
    }

    // ---- Announcing a cold rebuild ----------------------------------

    #[test]
    fn a_reused_pyramid_set_announces_no_cold_rebuild() {
        // The fast path is silent: the samples came back off disk, so
        // there is nothing for the user to be told about.
        let root = TempDir::new().unwrap();
        let v = validity("capture-a", 0);
        let len = build_and_persist(root.path(), &v);
        let reopened = SignalCacheStore::new(root.path());
        assert_eq!(reopened.restore(&v, &scopes(&load_dbc()), len).reopened, 1);
        assert!(!reopened.rebuilding(len));
    }

    #[test]
    fn a_restore_with_nothing_persisted_announces_no_cold_rebuild() {
        // A capture whose signals were never plotted has no pyramid to
        // discard. The first plot over it builds one, which is the
        // ordinary first-use cost — not a rebuild of something lost.
        let root = TempDir::new().unwrap();
        let cache = SignalCacheStore::new(root.path());
        assert_eq!(
            cache.restore(&validity("capture-a", 0), &scopes(&load_dbc()), 200),
            RestoreOutcome::default()
        );
        assert!(!cache.rebuilding(200));
    }

    #[test]
    fn a_discarded_pyramid_set_announces_a_cold_rebuild_until_it_catches_up() {
        // The announcement this exists for: the persisted set did not
        // answer to the validity key, so every plotted signal is decoded
        // again from frame zero. It is on from the moment the set is
        // discarded — before any serve has run — and off once the caches
        // it left empty have reached the capture's tip.
        let root = TempDir::new().unwrap();
        let len = build_and_persist(root.path(), &validity("capture-a", 0));
        let reopened = SignalCacheStore::new(root.path());
        assert_eq!(
            reopened
                .restore(&validity("capture-b", 0), &scopes(&load_dbc()), len)
                .reopened,
            0
        );
        assert!(
            reopened.rebuilding(len),
            "a discarded set announces itself before anything serves"
        );

        let store = TraceStore::new();
        for i in 0..200u64 {
            store.append(val_frame(i * S, (i % 50) as u16));
        }
        let db = load_dbc();
        let dbs = &on_test_bus(&[&db]);
        let rebuilt = reopened.slice(
            Some(TEST_BUS),
            256,
            false,
            "X",
            f64::MIN,
            f64::MAX,
            0,
            &store,
            dbs,
        );
        assert_eq!(rebuilt.len(), 200, "the rebuild ran");
        assert!(
            !reopened.rebuilding(store.len()),
            "the announcement ends when the caches have caught up"
        );
    }

    #[test]
    fn a_cold_rebuild_reports_frames_decoded_across_the_pyramids_it_is_rebuilding() {
        // The rebuild is a determinate wait, and what makes it one is
        // that every pyramid re-decodes the same store: the denominator
        // is pyramids x frames and the numerator is where their cursors
        // have got to. Before any of them exists there is nothing to
        // measure and it says so with a zero total, rather than
        // reporting a fraction it cannot support.
        let root = TempDir::new().unwrap();
        let len = build_and_persist(root.path(), &validity("capture-a", 0));
        let reopened = SignalCacheStore::new(root.path());
        assert_eq!(
            reopened
                .restore(&validity("capture-b", 0), &scopes(&load_dbc()), len)
                .reopened,
            0
        );

        let before = reopened.rebuild_progress(len);
        assert!(before.rebuilding);
        assert_eq!(
            (before.decoded, before.total),
            (0, 0),
            "a discarded set announces itself before any cache exists to measure",
        );

        let store = TraceStore::new();
        for i in 0..200u64 {
            store.append(val_frame(i * S, (i % 50) as u16));
        }
        let db = load_dbc();
        let dbs = &on_test_bus(&[&db]);
        assert_eq!(
            reopened
                .slice(
                    Some(TEST_BUS),
                    256,
                    false,
                    "X",
                    f64::MIN,
                    f64::MAX,
                    0,
                    &store,
                    dbs
                )
                .len(),
            200,
        );

        let after = reopened.rebuild_progress(store.len());
        assert!(!after.rebuilding, "one pyramid, and it caught up");
        assert_eq!(
            after.total,
            store.len() as u64,
            "one pyramid over the store"
        );
        assert_eq!(after.decoded, after.total, "and it decoded all of it");
    }

    #[test]
    fn discarding_the_session_ends_the_cold_rebuild_announcement() {
        // The offramp: dropping the restored capture stops the rebuild
        // being announced, because there is no longer anything to
        // rebuild. `clear` is the same call a fresh open makes.
        let root = TempDir::new().unwrap();
        let len = build_and_persist(root.path(), &validity("capture-a", 0));
        let reopened = SignalCacheStore::new(root.path());
        assert_eq!(
            reopened
                .restore(&validity("capture-b", 0), &scopes(&load_dbc()), len)
                .reopened,
            0
        );
        assert!(reopened.rebuilding(len));

        reopened.clear();
        assert!(!reopened.rebuilding(len));
        assert_eq!(
            std::fs::read_dir(root.path()).unwrap().flatten().count(),
            0,
            "and nothing is left half-deleted under the root",
        );
    }

    #[test]
    fn a_dbc_change_before_the_restore_leaves_the_staged_pyramids_alone() {
        // Boot order: the project's DBCs load (and invalidate the derived
        // decode state) *before* the capture is restored. The pyramids left
        // on disk are not decode state yet — they are a candidate whose own
        // recorded DBC set is about to be checked — so the DBC-change
        // invalidation must not pre-empt that check.
        let root = TempDir::new().unwrap();
        let v = validity("capture-a", 0);
        let len = build_and_persist(root.path(), &v);

        let reopened = SignalCacheStore::new(root.path());
        reopened.invalidate_dbcs(&no_dbcs());
        assert_eq!(
            reopened.restore(&v, &scopes(&load_dbc()), len).reopened,
            1,
            "the staged set survived"
        );

        // Once the set is live, a DBC change that re-encodes it drops it
        // — into the retention pool, since its definition may come back.
        reopened.invalidate_dbcs(&no_dbcs());
        assert_eq!(reopened.usage().live, 0, "no longer decoded state");
        assert_eq!(
            reopened.retained_signals(),
            vec!["X".to_string()],
            "parked rather than deleted",
        );
    }

    #[test]
    fn a_staged_manifest_is_never_overwritten_before_it_is_judged() {
        // The manifest is the only thing that says what the files under the
        // root are, so a session that starts building its own pyramids
        // before the restore has run must not write over the candidate it
        // has not looked at yet.
        let root = TempDir::new().unwrap();
        let v = validity("capture-a", 0);
        let len = build_and_persist(root.path(), &v);

        let reopened = SignalCacheStore::new(root.path());
        // Build something of its own — a different signal over a different
        // store, as a plot mounting before the restore lands would.
        let store = TraceStore::new();
        for i in 0..50u64 {
            store.append(val_frame(i * S, 7));
        }
        let db = load_dbc();
        let dbs = &on_test_bus(&[&db]);
        let _ = reopened.slice(
            Some(TEST_BUS),
            256,
            false,
            "X",
            f64::MIN,
            f64::MAX,
            0,
            &store,
            dbs,
        );
        assert!(
            !reopened.persist(&validity("capture-b", 0), &no_dbcs(), Harden::All),
            "nothing is written while a candidate is unjudged",
        );
        // …so the candidate is still there to be judged.
        assert_eq!(reopened.restore(&v, &scopes(&load_dbc()), len).reopened, 1);
    }

    #[test]
    fn clearing_the_trace_drops_the_staged_pyramids() {
        // Clear / start-a-new-capture discards the prior trace, so the
        // pyramids over it go with it — before any restore can adopt them.
        let root = TempDir::new().unwrap();
        let v = validity("capture-a", 0);
        let len = build_and_persist(root.path(), &v);
        let reopened = SignalCacheStore::new(root.path());
        reopened.clear();
        assert_eq!(std::fs::read_dir(root.path()).unwrap().flatten().count(), 0);
        assert_eq!(reopened.restore(&v, &scopes(&load_dbc()), len).reopened, 0);
    }

    #[test]
    fn pyramid_files_without_a_manifest_are_wiped_on_open() {
        // A prior session that never got to persist leaves level files that
        // nothing can vouch for. They are not reusable and must not be
        // written into by a fresh cache, so opening the root wipes them.
        let root = TempDir::new().unwrap();
        std::fs::write(
            root.path().join("sig.s00000100.dead.l0.0000"),
            vec![0u8; 64],
        )
        .unwrap();
        let _cache = SignalCacheStore::new(root.path());
        assert_eq!(std::fs::read_dir(root.path()).unwrap().flatten().count(), 0);
    }

    #[test]
    fn a_persisted_pyramid_keeps_growing_after_it_is_restored() {
        // Restoring must leave the cache in the state a live one would be
        // in: the decode cursor sits at the persisted tip, so frames that
        // arrive after the restore are caught up incrementally.
        let root = TempDir::new().unwrap();
        let v = validity("capture-a", 0);
        let len = build_and_persist(root.path(), &v);

        let reopened = SignalCacheStore::new(root.path());
        assert_eq!(reopened.restore(&v, &scopes(&load_dbc()), len).reopened, 1);
        // A store standing in for the reloaded capture: the restored frames
        // don't decode (so nothing is re-read), the new tail does.
        let store = undecodable_store(len);
        for i in 200..260u64 {
            store.append(val_frame(i * S, 100));
        }
        let db = load_dbc();
        let dbs = &on_test_bus(&[&db]);
        let all = reopened.slice(
            Some(TEST_BUS),
            256,
            false,
            "X",
            f64::MIN,
            f64::MAX,
            0,
            &store,
            dbs,
        );
        assert_eq!(all.len(), 260, "200 persisted + 60 newly decoded");
        assert_eq!(all.last().map(|p| p.value), Some(100.0));
    }

    #[test]
    fn an_evicted_pyramid_survives_a_round_trip_through_disk() {
        // Front-trimmed levels have lost their leading segment files; the
        // persisted low-water is what lets them map back.
        let root = TempDir::new().unwrap();
        let v = validity("capture-a", 0);
        let store = TraceStore::new();
        for i in 0..2000u64 {
            store.append(val_frame(i * S, (i % 50) as u16));
        }
        let db = load_dbc();
        let dbs = &on_test_bus(&[&db]);
        let cache = SignalCacheStore::new(root.path());
        let _ = cache.slice(
            Some(TEST_BUS),
            256,
            false,
            "X",
            f64::MIN,
            f64::MAX,
            0,
            &store,
            dbs,
        );
        cache.evict_below(1000.0);
        cache.persist(&v, &scopes(&db), Harden::All);

        let reopened = SignalCacheStore::new(root.path());
        assert_eq!(
            reopened
                .restore(&v, &scopes(&load_dbc()), store.len())
                .reopened,
            1
        );
        let cold = undecodable_store(store.len());
        let served = reopened.slice(
            Some(TEST_BUS),
            256,
            false,
            "X",
            f64::MIN,
            f64::MAX,
            0,
            &cold,
            dbs,
        );
        assert_eq!(served.len(), 1000, "only the live tail came back");
        assert!(served.iter().all(|p| p.t_seconds >= 1000.0));
    }

    // ---- File-backed signals ----------------------------------------
    //
    // A file-backed series (CONTEXT: "File-backed signal") is imported
    // from a capture file as an already-decoded value series. It is a
    // cache entry like any other — same pyramid, same paged serve, same
    // persistence — and differs only in **provenance**: it fills once
    // from the file instead of incrementally from frames, and nothing a
    // DBC does bears on it.

    fn file_info(group: u32, name: &str) -> FileSignalInfo {
        FileSignalInfo {
            source_path: "capture.mf4".into(),
            group,
            group_name: Some("Analog".into()),
            name: name.to_string(),
            unit: "rpm".into(),
            value_table: Vec::new(),
        }
    }

    /// A query naming a file-backed signal, the way a plot or a grid row
    /// addresses one.
    fn file_query(group: u32, signal_name: &str) -> CacheQuery<'_> {
        CacheQuery {
            bus_id: None,
            message_id: group,
            extended: false,
            signal_name,
            file_backed: true,
            math: false,
        }
    }

    /// `n` points of a slowly rising series, one per second from t = 0.
    fn ramp(n: u64) -> Vec<(u64, f64)> {
        (0..n)
            .map(|i| (i * S, f64::from((i % 50) as u16)))
            .collect()
    }

    #[test]
    fn a_reporting_persist_counts_every_held_signal_through() {
        // The closing window's signal-cache figure is this count, so it
        // must reach `total` and never run backwards.
        let root = TempDir::new().unwrap();
        let cache = SignalCacheStore::new(root.path());
        cache.fill_file_backed(&file_info(7, "Speed"), &ramp(10));
        cache.fill_file_backed(&file_info(7, "Torque"), &ramp(10));
        let mut seen = Vec::new();
        assert!(cache.persist_reporting(
            &validity("capture-a", 0),
            &no_dbcs(),
            Harden::All,
            &mut |done, total| seen.push((done, total)),
        ));
        assert_eq!(seen, vec![(1, 2), (2, 2)]);

        // Nothing moved since: no write, and so nothing to report.
        seen.clear();
        assert!(!cache.persist_reporting(
            &validity("capture-a", 0),
            &no_dbcs(),
            Harden::All,
            &mut |done, total| seen.push((done, total)),
        ));
        assert!(seen.is_empty());
    }

    #[test]
    #[allow(clippy::float_cmp)]
    fn a_file_backed_series_serves_exactly_like_a_decoded_one() {
        // The ruling's core claim: provenance decides the *fill*, and
        // nothing after it. So a file-backed series holding the same
        // points a DBC-backed one decodes must serve identically —
        // through the same paged, decimated path, at every budget.
        let store = TraceStore::new();
        for i in 0..1_000u64 {
            store.append(val_frame(i * S, (i % 50) as u16));
        }
        let db = load_dbc();
        let dbs = &on_test_bus(&[&db]);

        let decoded_dir = TempDir::new().unwrap();
        let decoded = SignalCacheStore::new_unbounded(decoded_dir.path());
        let file_dir = TempDir::new().unwrap();
        let from_file = SignalCacheStore::new_unbounded(file_dir.path());
        from_file.fill_file_backed(&file_info(1, "EngineSpeed"), &ramp(1_000));

        for max_points in [0usize, 16, 200] {
            let a = decoded.slice(
                Some(TEST_BUS),
                256,
                false,
                "X",
                f64::MIN,
                f64::MAX,
                max_points,
                &store,
                dbs,
            );
            let b = from_file
                .slice_many(
                    &[file_query(1, "EngineSpeed")],
                    f64::MIN,
                    f64::MAX,
                    max_points,
                    &store,
                    dbs,
                )
                .series
                .pop()
                .unwrap();
            assert_eq!(
                a.iter().map(|p| (p.t_seconds, p.value)).collect::<Vec<_>>(),
                b.iter().map(|p| (p.t_seconds, p.value)).collect::<Vec<_>>(),
                "max_points = {max_points}",
            );
        }
        // Including the scalar the plot's auto-normalisation reads.
        assert_eq!(
            from_file.min_max_many(&[file_query(1, "EngineSpeed")], &store, dbs),
            vec![Some((0.0, 49.0))],
        );
    }

    #[test]
    #[allow(clippy::float_cmp)]
    fn time_span_answers_the_queried_series_own_span() {
        // The x-anchor fallback for a capture with no frames (ADR 0024:
        // a signals-only import's signals are its timeline): the span is
        // the union of the queried series' own first/last sample times,
        // and a query nothing answers to contributes nothing rather than
        // voiding the batch.
        let dir = TempDir::new().unwrap();
        let store = SignalCacheStore::new_unbounded(dir.path());
        assert_eq!(store.time_span(&[file_query(1, "EngineSpeed")]), None);

        store.fill_file_backed(&file_info(1, "EngineSpeed"), &ramp(1_000));
        let offset: Vec<(u64, f64)> = (500..1_500u64).map(|i| (i * S, 1.0)).collect();
        store.fill_file_backed(&file_info(2, "AcVoltage"), &offset);

        assert_eq!(
            store.time_span(&[file_query(1, "EngineSpeed")]),
            Some((0.0, 999.0))
        );
        assert_eq!(
            store.time_span(&[
                file_query(9, "Missing"),
                file_query(1, "EngineSpeed"),
                file_query(2, "AcVoltage"),
            ]),
            Some((0.0, 1_499.0))
        );
    }

    #[test]
    fn a_file_backed_serve_is_complete_the_moment_it_exists() {
        // A file-backed fill is a one-time read that *completed*: there
        // is no prefix for the caller to come back for, however far the
        // capture's own decode cursor is from the tip. A budget of zero
        // (one chunk per serve) would leave any DBC-backed series
        // partial over this capture.
        let store = TraceStore::new();
        for i in 0..(CATCH_UP_CHUNK_FRAMES as u64 * 3) {
            store.append(val_frame(i * S, 1));
        }
        let db = load_dbc();
        let dbs = &on_test_bus(&[&db]);
        let tmp = TempDir::new().unwrap();
        let cache = SignalCacheStore::new_chunk_at_a_time(tmp.path());
        cache.fill_file_backed(&file_info(1, "EngineSpeed"), &ramp(20));

        let served = cache.slice_many(
            &[file_query(1, "EngineSpeed")],
            f64::MIN,
            f64::MAX,
            0,
            &store,
            dbs,
        );
        assert_eq!(served.series[0].len(), 20);
        assert!(served.complete, "a filled file-backed series is settled");
        // The DBC-backed sibling over the same capture is not.
        assert!(
            !cache
                .slice_many(&[query_on(256, "X")], f64::MIN, f64::MAX, 0, &store, dbs)
                .complete
        );
    }

    #[test]
    fn a_file_backed_query_for_a_signal_this_capture_lacks_creates_nothing() {
        // Nothing decodes a file-backed signal, so a query for one the
        // import never filled must not mint an empty series — it would
        // sit in the store, and in the manifest, claiming the capture has
        // a signal it does not.
        let store = TraceStore::new();
        let db = load_dbc();
        let dbs = &on_test_bus(&[&db]);
        let tmp = TempDir::new().unwrap();
        let cache = SignalCacheStore::new(tmp.path());
        let served = cache.slice_many(&[file_query(7, "Absent")], 0.0, 1.0, 0, &store, dbs);
        assert!(served.series[0].is_empty());
        assert!(served.complete);
        assert!(cache.caches.lock().unwrap().by_key.is_empty());
        assert!(cache.file_signals().is_empty());
    }

    #[test]
    #[allow(clippy::float_cmp)]
    fn file_signals_reports_what_the_import_filled() {
        // The catalog, the signal grid and the BLF-save warning all read
        // this one listing, so it carries the statistics rather than
        // leaving each surface to re-derive them.
        let tmp = TempDir::new().unwrap();
        let cache = SignalCacheStore::new(tmp.path());
        cache.fill_file_backed(&file_info(2, "CoolantTemp"), &ramp(20));
        cache.fill_file_backed(&file_info(1, "EngineSpeed"), &ramp(5));
        let listed = cache.file_signals();
        assert_eq!(
            listed
                .iter()
                .map(|e| (e.info.group, e.info.name.as_str(), e.sample_count))
                .collect::<Vec<_>>(),
            vec![(1, "EngineSpeed", 5), (2, "CoolantTemp", 20)],
            "ordered by (group, name)",
        );
        assert_eq!(listed[0].info.unit, "rpm");
        assert_eq!(listed[0].info.group_label(), "Analog");
        let latest = listed[0].latest.as_ref().unwrap();
        assert_eq!((latest.t_seconds, latest.value), (4.0, 4.0));
        // Five samples one second apart: four intervals over four seconds.
        assert_eq!(listed[0].rate, Some(1.0));
        // An unnamed group falls back to its index.
        let unnamed = FileSignalInfo {
            group_name: None,
            ..file_info(9, "Solo")
        };
        assert_eq!(unnamed.group_label(), "group 9");
    }

    #[test]
    fn a_dbc_change_does_not_touch_a_file_backed_series() {
        // "DBC reload never touches them." No DBC produced these samples,
        // so no DBC set can invalidate them — the series stays live and
        // its level files stay on disk, while its DBC-backed neighbour is
        // dropped as it always was.
        let store = TraceStore::new();
        for i in 0..200u64 {
            store.append(val_frame(i * S, (i % 50) as u16));
        }
        let db = load_dbc();
        let dbs = &on_test_bus(&[&db]);
        let tmp = TempDir::new().unwrap();
        let cache = SignalCacheStore::new(tmp.path());
        assert_eq!(
            cache
                .slice(
                    Some(TEST_BUS),
                    256,
                    false,
                    "X",
                    f64::MIN,
                    f64::MAX,
                    0,
                    &store,
                    dbs
                )
                .len(),
            200
        );
        cache.fill_file_backed(&file_info(1, "EngineSpeed"), &ramp(20));

        // A set in which nothing defines `X`: it has no definition left,
        // so it stops being live and is parked for the definition's return.
        cache.invalidate_dbcs(&no_dbcs());

        assert_eq!(
            cache
                .file_signals()
                .iter()
                .map(|e| e.sample_count)
                .collect::<Vec<_>>(),
            vec![20],
            "the file-backed series survived the DBC change",
        );
        // Served from what is still in the store — over a capture nothing
        // decodes, so a wiped-and-rebuilt series would come back empty.
        let cold = undecodable_store(store.len());
        let served = cache.slice_many(
            &[file_query(1, "EngineSpeed")],
            f64::MIN,
            f64::MAX,
            0,
            &cold,
            dbs,
        );
        assert_eq!(served.series[0].len(), 20);
        // And exactly one series is live: the DBC-backed one went.
        assert_eq!(cache.caches.lock().unwrap().by_key.len(), 1);
        assert_eq!(
            cache.retained_signals(),
            vec!["X".to_string()],
            "…to the retention pool, not to nothing",
        );
    }

    #[test]
    fn eviction_leaves_a_file_backed_series_whole() {
        // The raw store's windowed-ring mark is a fact about frames. A
        // file-backed series is not decoded from them and nothing could
        // re-derive it, so trimming it to that mark would destroy
        // imported data outright.
        let tmp = TempDir::new().unwrap();
        let cache = SignalCacheStore::new(tmp.path());
        cache.fill_file_backed(&file_info(1, "EngineSpeed"), &ramp(100));
        cache.evict_below(50.0);
        assert_eq!(cache.file_signals()[0].sample_count, 100);
    }

    #[test]
    fn a_file_backed_series_comes_back_after_a_dbc_change_across_sessions() {
        // The same rule across a relaunch, and an exit criterion of the
        // per-signal judgement: a file-backed row fingerprints against the
        // source it was imported from, so no DBC-set change can invalidate
        // it. Here the database that defined the decoded signal is swapped
        // for one that does not define it at all — the harshest DBC-set
        // change there is — and the imported series comes back regardless,
        // while the decoded one rebuilds.
        let root = TempDir::new().unwrap();
        let v = validity("capture-a", 0);
        let store = TraceStore::new();
        for i in 0..200u64 {
            store.append(val_frame(i * S, (i % 50) as u16));
        }
        let db = load_dbc();
        let dbs = &on_test_bus(&[&db]);
        {
            let cache = SignalCacheStore::new(root.path());
            assert_eq!(
                cache
                    .slice(
                        Some(TEST_BUS),
                        256,
                        false,
                        "X",
                        f64::MIN,
                        f64::MAX,
                        0,
                        &store,
                        dbs
                    )
                    .len(),
                200
            );
            cache.fill_file_backed(&file_info(1, "EngineSpeed"), &ramp(20));
            assert!(cache.persist(&v, &scopes(&db), Harden::All));
        }

        let reopened = SignalCacheStore::new(root.path());
        // A set in which nothing defines `X` any more.
        let changed = dbc_ab(1);
        assert_eq!(
            counts(reopened.restore(&v, &scopes(&changed), store.len())),
            (1, 1, 0),
            "only the file-backed series is reusable",
        );
        let listed = reopened.file_signals();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].sample_count, 20);
        assert_eq!(listed[0].info.unit, "rpm", "its metadata persisted too");
        // Served without re-reading the source file: the samples are the
        // ones the level-0 file under the spill dir holds.
        let cold = undecodable_store(store.len());
        let served = reopened.slice_many(
            &[file_query(1, "EngineSpeed")],
            f64::MIN,
            f64::MAX,
            0,
            &cold,
            dbs,
        );
        assert_eq!(served.series[0].len(), 20);
        // A different capture takes both halves with it.
        {
            let cache = SignalCacheStore::new(root.path());
            assert_eq!(
                cache
                    .restore(&validity("capture-b", 0), &scopes(&load_dbc()), 200)
                    .reopened,
                0
            );
            assert!(cache.file_signals().is_empty());
        }
    }

    #[test]
    fn clearing_the_capture_drops_the_file_backed_series_too() {
        // A new capture is a new set of file-backed signals — the ones
        // the old capture's file carried describe nothing any more.
        let tmp = TempDir::new().unwrap();
        let cache = SignalCacheStore::new(tmp.path());
        cache.fill_file_backed(&file_info(1, "EngineSpeed"), &ramp(20));
        cache.clear();
        assert!(cache.file_signals().is_empty());
        assert_eq!(std::fs::read_dir(tmp.path()).unwrap().count(), 0);
    }

    // ---- First-use rebuild benchmark --------------------------------
    //
    // Not part of the default suite (`#[ignore]`d; it writes a
    // multi-million-frame capture into a temp dir and runs for tens of
    // seconds). It measures what the first plot over a *restored* capture
    // pays (ADR 0002 DS-7): the catch-up's wall clock, and the process
    // working-set high-water mark across it, sampled while it runs. Run
    // with:
    //
    //   cargo test -p cannet-gui --release bench_first_use_rebuild \
    //       -- --ignored --nocapture
    //
    // The working set counts the store's mapped pages the scan touches as
    // well as its heap, so read the delta as "everything the rebuild made
    // resident", not as heap alone. The number that matters is how it
    // scales: the mapped share grows with the capture, the materialized
    // share must not.
    //
    // It then measures the same first use again over a *persisted* pyramid
    // (ADR 0047) — the manifest written, the cache store reopened on the
    // same root as a relaunch would, the set restored — so the two numbers
    // printed side by side are the before and after of a relaunch.
    //
    // `CANNET_BENCH_FRAMES` sets the capture size and
    // `CANNET_BENCH_SIGNALS` how many distinct signals a view resolves over
    // it. One signal is the dense-single-id worst case the ingest profile
    // named; a plot view over a real project resolves dozens, and the
    // rebuild is paid per signal while the restore is one directory of
    // `mmap` calls — so the two dimensions do not scale together and both
    // are worth running.
    //
    // `CANNET_BENCH_SIGNALS_PER_MSG` (default 1, max 32 — 64 FD bytes at
    // 16 bits a signal) spreads those signals over fewer, wider messages,
    // which is the shape a cell-style message has. It is the dimension the
    // shared catch-up acts on, so the rebuild is measured **twice** over
    // the same capture: once catching each signal up on its own (a batch
    // of one, which is what the catch-up did before the sharing) and once
    // catching each message's signals up together, as a plot fetch does.
    // The shared arm runs first, off cold pages, so the ratio between them
    // is a lower bound.

    /// What one flush cadence tick costs a **live** capture — the regime
    /// the ADR-0031 gate runs in, and the one the rebuild benchmark
    /// above says nothing about. A live session's pyramids advance by a
    /// tick's worth of points, so every level's *hot tail* segment is
    /// re-dirtied and re-flushed while nothing else moves; the question
    /// is what waiting on the device for those files costs, per tick,
    /// on the thread the periodic flusher runs on.
    ///
    /// ```sh
    /// CANNET_BENCH_SIGNALS=16 CANNET_BENCH_TICKS=20 \
    ///   cargo test -p cannet-gui --release bench_live_cadence_flush \
    ///   -- --ignored --nocapture
    /// ```
    ///
    /// Defaults model the gate: 1631 frames/s spread over 173 bus ids of
    /// which 16 are plotted, a 2 s tick, and a capture already caught up.
    /// The id count matters as much as the plotted count — it is what
    /// decides how fast a plotted signal's own chain grows, and so how
    /// often a segment seals.
    #[test]
    #[ignore = "live flush-cadence benchmark; run with --ignored --nocapture"]
    #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
    fn bench_live_cadence_flush() {
        fn env_usize(name: &str, default: usize) -> usize {
            std::env::var(name)
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(default)
        }

        let signals = env_usize("CANNET_BENCH_SIGNALS", 16);
        let ids = env_usize("CANNET_BENCH_IDS", 173).max(signals);
        let ticks = env_usize("CANNET_BENCH_TICKS", 20);
        let per_tick = env_usize("CANNET_BENCH_FRAMES_PER_TICK", 3262);

        let dbc: String = std::iter::once("VERSION \"\"\n\nNS_ :\n\nBS_:\n\nBU_:\n".to_string())
            .chain((0..ids).map(|m| {
                let id = 256 + m;
                format!(
                    "\nBO_ {id} Msg{id}: 2 Vector__XXX\n SG_ X0 : 0|16@1+ (1,0) [0|0] \"\" Vector__XXX\n"
                )
            }))
            .collect();
        let db = Database::parse(&dbc).unwrap();
        let dbs = &on_test_bus(&[&db]);
        let queries: Vec<CacheQuery<'_>> = (0..signals)
            .map(|n| CacheQuery {
                bus_id: Some(TEST_BUS),
                message_id: 256 + n as u32,
                extended: false,
                signal_name: "X0",
                file_backed: false,
                math: false,
            })
            .collect();

        let scratch = TempDir::new().unwrap();
        let raw_dir = scratch.path().join("raw");
        std::fs::create_dir_all(&raw_dir).unwrap();
        let store = TraceStore::new_disk(&raw_dir).unwrap();
        let pyramids = TempDir::new().unwrap();
        let cache = SignalCacheStore::new_unbounded(pyramids.path());
        let validity = PyramidValidity {
            capture_id: "bench-capture".into(),
            low_water: 0,
        };

        let mut appended = 0usize;
        let mut per_tick_ms: Vec<f64> = Vec::with_capacity(ticks);
        for _ in 0..ticks {
            // A tick's arrivals, round-robined over the plotted messages
            // exactly as a multi-id bus delivers them.
            for _ in 0..per_tick {
                // Every id on the bus arrives; only the plotted ones
                // below build a pyramid, which is what makes a plotted
                // signal's chain grow `ids` times slower than the bus.
                let m = appended % ids;
                let v = (appended % 4096) as u16;
                let mut f = val_frame(appended as u64 * 1_000_000, v);
                f.id = 256 + m as u32;
                f.payload = cannet_core::CanFramePayload::Fd {
                    data: v.to_le_bytes().to_vec(),
                    flags: cannet_core::CanFdFlags::default(),
                };
                store.append(f);
                appended += 1;
            }
            // The plots serve, which is what advances the pyramids.
            let _ = cache.slice_many(&queries, f64::MIN, f64::MAX, 2000, &store, dbs);
            // …and then the flusher's tick.
            let at = std::time::Instant::now();
            assert!(cache.needs_persist(), "a served pyramid is dirty");
            assert!(cache.persist(&validity, &no_dbcs(), Harden::live_budget()));
            per_tick_ms.push(at.elapsed().as_secs_f64() * 1000.0);
        }

        let total: f64 = per_tick_ms.iter().sum();
        let worst = per_tick_ms.iter().copied().fold(0.0_f64, f64::max);
        let mut sorted = per_tick_ms.clone();
        sorted.sort_by(|a, b| a.partial_cmp(b).unwrap());
        println!(
            "[bench] live cadence, {signals} of {ids} id(s) plotted, {ticks} tick(s) of \
             {per_tick} frames: \
             per-tick persist mean {:.1} ms, median {:.1} ms, worst {worst:.1} ms, \
             total {total:.0} ms over {appended} frames",
            total / ticks as f64,
            sorted[ticks / 2],
        );
        // The exit flush that follows such a session.
        cache.evict_below(f64::NEG_INFINITY); // marks dirty, trims nothing
        let at = std::time::Instant::now();
        assert!(cache.persist(&validity, &no_dbcs(), Harden::All));
        println!(
            "[bench] the quit after it: {:.1} ms",
            at.elapsed().as_secs_f64() * 1000.0,
        );
    }

    #[test]
    #[ignore = "first-use rebuild benchmark; run with --ignored --nocapture"]
    #[allow(clippy::too_many_lines)]
    #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
    fn bench_first_use_rebuild() {
        use std::fmt::Write as _;
        use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
        use std::sync::Arc;

        fn rss() -> u64 {
            use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System};
            let pid = Pid::from_u32(std::process::id());
            let mut sys = System::new();
            sys.refresh_processes_specifics(
                ProcessesToUpdate::Some(&[pid]),
                true,
                ProcessRefreshKind::nothing().with_memory(),
            );
            sys.process(pid).map_or(0, sysinfo::Process::memory)
        }

        fn env_usize(name: &str, default: usize) -> usize {
            std::env::var(name)
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(default)
        }

        let frames = env_usize("CANNET_BENCH_FRAMES", 4_000_000);
        let signals = env_usize("CANNET_BENCH_SIGNALS", 1);
        let per_message = env_usize("CANNET_BENCH_SIGNALS_PER_MSG", 1).clamp(1, 32);
        let messages = signals.div_ceil(per_message);
        // How many signals each message carries: `per_message` except in
        // the last one, which holds the remainder.
        let width = |m: usize| (signals - m * per_message).min(per_message);
        // Ids from 256 up, one per message, each carrying `width(m)`
        // 16-bit signals side by side in an FD payload. The capture
        // round-robins the messages, so every signal is equally dense and
        // the whole capture decodes.
        let dbc: String = std::iter::once("VERSION \"\"\n\nNS_ :\n\nBS_:\n\nBU_:\n".to_string())
            .chain((0..messages).map(|m| {
                let id = 256 + m;
                let mut msg = format!("\nBO_ {id} Msg{id}: {} Vector__XXX\n", 2 * width(m));
                for s in 0..width(m) {
                    let start = s * 16;
                    writeln!(
                        msg,
                        " SG_ X{s} : {start}|16@1+ (1,0) [0|0] \"\" Vector__XXX"
                    )
                    .unwrap();
                }
                msg
            }))
            .collect();
        let db = Database::parse(&dbc).unwrap();
        let dbs = &on_test_bus(&[&db]);
        // The set the persisted rows are fingerprinted against, and the
        // restore judges them by — the real one, so the restore arm pays
        // what a launch pays.
        let bench_scopes = scopes(&db);
        // The view's signals, in the order a plot fetch would name them.
        let names: Vec<String> = (0..per_message).map(|s| format!("X{s}")).collect();
        let queries: Vec<CacheQuery<'_>> = (0..signals)
            .map(|n| CacheQuery {
                bus_id: Some(TEST_BUS),
                message_id: 256 + (n / per_message) as u32,
                extended: false,
                signal_name: &names[n % per_message],
                file_backed: false,
                math: false,
            })
            .collect();

        let scratch = TempDir::new().unwrap();
        let raw_dir = scratch.path().join("raw");
        std::fs::create_dir_all(&raw_dir).unwrap();
        let store = TraceStore::new_disk(&raw_dir).unwrap();
        let wrote = std::time::Instant::now();
        for i in 0..frames {
            let m = i % messages;
            let v = (i % 4096) as u16;
            let mut data = Vec::with_capacity(2 * width(m));
            for s in 0..width(m) {
                data.extend_from_slice(&v.wrapping_add(s as u16).to_le_bytes());
            }
            let mut f = val_frame(i as u64 * 1_000_000, v);
            f.id = 256 + m as u32;
            f.payload = cannet_core::CanFramePayload::Fd {
                data,
                flags: cannet_core::CanFdFlags::default(),
            };
            store.append(f);
        }
        println!(
            "[bench] wrote {frames} frames over {signals} signal(s) in {messages} message(s) \
             ({per_message} signal(s) each) in {:.1} s",
            wrote.elapsed().as_secs_f64(),
        );

        let pyramids = TempDir::new().unwrap();
        // Unbounded serves throughout: the arms measure how long a whole
        // rebuild takes, and the serve budget only decides how many calls
        // that is split across.
        let cache = SignalCacheStore::new_unbounded(pyramids.path());

        // Sample the working set while the rebuild runs — the spike the
        // chunked scan exists to remove is transient, so an after-the-fact
        // reading would miss it.
        let base = rss();
        let peak = Arc::new(AtomicU64::new(base));
        let stop = Arc::new(AtomicBool::new(false));
        let sampler = {
            let (peak, stop) = (Arc::clone(&peak), Arc::clone(&stop));
            std::thread::spawn(move || {
                while !stop.load(Ordering::Relaxed) {
                    peak.fetch_max(rss(), Ordering::Relaxed);
                    std::thread::sleep(std::time::Duration::from_millis(10));
                }
            })
        };

        let started = std::time::Instant::now();
        let shared = cache
            .slice_many(&queries, f64::MIN, f64::MAX, 2000, &store, dbs)
            .series;
        let secs = started.elapsed().as_secs_f64();
        let pts: usize = shared.iter().map(Vec::len).sum();
        stop.store(true, Ordering::Relaxed);
        sampler.join().unwrap();

        let peak = peak.load(Ordering::Relaxed).max(rss());
        let delta = peak.saturating_sub(base);
        println!(
            "[bench] first-use rebuild, shared pass: {signals} signal(s) over {frames} frames \
             in {:.2} s ({:.3} us/frame/signal), working set {:.0} -> {:.0} MB \
             (+{:.0} MB = {:.0} B/frame), {pts} points served",
            secs,
            secs * 1e6 / (frames * signals) as f64,
            base as f64 / 1e6,
            peak as f64 / 1e6,
            delta as f64 / 1e6,
            delta as f64 / frames as f64,
        );

        // --- the same rebuild, with the flush cadence running ---
        //
        // What a session actually looks like: the periodic flusher takes
        // the level pages every `trace_flush_interval_ms` while the
        // rebuild appends them (ADR 0047), so the quit that follows is
        // left owing one tick's residue. Measures both halves — what the
        // cadence costs the rebuild, and what the exit flush costs after
        // it — against the arm above, which is the same rebuild with no
        // cadence at all.
        let paced_root = TempDir::new().unwrap();
        let paced = Arc::new(SignalCacheStore::new_unbounded(paced_root.path()));
        let paced_v = PyramidValidity {
            capture_id: "bench-capture".into(),
            low_water: 0,
        };
        let stop = Arc::new(AtomicBool::new(false));
        let flusher = {
            let (cache, v, stop) = (Arc::clone(&paced), paced_v.clone(), Arc::clone(&stop));
            // The thread outlives this scope, so it parses its own copy of
            // the same DBC rather than borrowing the one above; the
            // fingerprints it writes are the same either way.
            let dbc = dbc.clone();
            std::thread::spawn(move || {
                let db = Database::parse(&dbc).unwrap();
                let scopes = scopes(&db);
                let (mut ticks, mut spent) = (0u32, 0f64);
                while !stop.load(Ordering::Relaxed) {
                    std::thread::sleep(std::time::Duration::from_secs(2));
                    let at = std::time::Instant::now();
                    // The store is not growing during a rebuild, so this
                    // is the budget the flusher would actually use here.
                    if cache.needs_persist() && cache.persist(&v, &scopes, Harden::idle_budget()) {
                        spent += at.elapsed().as_secs_f64();
                        ticks += 1;
                    }
                }
                (ticks, spent)
            })
        };
        let paced_at = std::time::Instant::now();
        let paced_series = paced
            .slice_many(&queries, f64::MIN, f64::MAX, 2000, &store, dbs)
            .series;
        let paced_secs = paced_at.elapsed().as_secs_f64();
        stop.store(true, Ordering::Relaxed);
        let (ticks, tick_secs) = flusher.join().unwrap();
        assert_eq!(paced_series, shared, "the same series, cadence or not");
        println!(
            "[bench] the same rebuild under a 2 s flush cadence: {paced_secs:.2} s \
             ({:+.0} % against the uncadenced arm); {ticks} tick(s) spent {tick_secs:.2} s \
             flushing",
            (paced_secs / secs.max(1e-9) - 1.0) * 100.0,
        );

        // What the cadence does about the backlog a rebuild leaves, if
        // the user keeps working. This is the ruling's own mechanism,
        // measured — the shutdown flush shrinks toward the hot tails as
        // the cadence takes the sealed segments. The quit is timed *only*
        // at the end, because a shutdown flush clears the very state the
        // drain is supposed to be shrinking; what a quit costs with no
        // drain at all is the cold `persist` the restore arm below
        // reports.
        let drain_ticks = env_usize("CANNET_BENCH_DRAIN_TICKS", 40);
        let drain_at = std::time::Instant::now();
        for _ in 0..drain_ticks {
            paced.evict_below(f64::NEG_INFINITY); // marks dirty, trims nothing
            paced.persist(&paced_v, &bench_scopes, Harden::idle_budget());
        }
        let drain_secs = drain_at.elapsed().as_secs_f64();
        paced.evict_below(f64::NEG_INFINITY);
        let drained_exit_at = std::time::Instant::now();
        assert!(paced.persist(&paced_v, &bench_scopes, Harden::All));
        let drained_exit_secs = drained_exit_at.elapsed().as_secs_f64();
        drop(paced);
        println!(
            "[bench] after {drain_ticks} idle cadence tick(s) — {drain_secs:.2} s of \
             flushing spread over {:.0} s of wall clock — the quit costs \
             {drained_exit_secs:.3} s",
            drain_ticks as f64 * 2.0,
        );

        // --- the same rebuild, one signal at a time ---
        //
        // A batch of one per signal: the catch-up before the sharing,
        // re-fetching and re-decoding each message's frames once per
        // signal riding it. Its own cold pyramid root, the same capture
        // (whose pages the shared arm has already warmed, so this arm is
        // if anything favoured).
        let alone_root = TempDir::new().unwrap();
        let alone = SignalCacheStore::new_unbounded(alone_root.path());
        let alone_at = std::time::Instant::now();
        let separate: Vec<Vec<SamplePoint>> = queries
            .iter()
            .map(|q| {
                alone.slice(
                    q.bus_id,
                    q.message_id,
                    q.extended,
                    q.signal_name,
                    f64::MIN,
                    f64::MAX,
                    2000,
                    &store,
                    dbs,
                )
            })
            .collect();
        let alone_secs = alone_at.elapsed().as_secs_f64();
        assert_eq!(separate, shared, "the same series, both ways");
        drop(alone);
        println!(
            "[bench] first-use rebuild, per signal: {:.2} s ({:.3} us/frame/signal) — \
             the shared pass is {:.1}x it at {per_message} signal(s) per message",
            alone_secs,
            alone_secs * 1e6 / (frames * signals) as f64,
            alone_secs / secs.max(1e-9),
        );

        // --- the same first use, over a persisted pyramid (ADR 0047) ---
        //
        // Persist what the rebuild just built, then reopen the cache store
        // on the same root exactly as a relaunch does, restore, and serve
        // the same window. The validity key is supplied here rather than
        // read from a scratch identity, because this bench drives the cache
        // store directly and not the host.
        let validity = PyramidValidity {
            capture_id: "bench-capture".into(),
            low_water: 0,
        };
        let persist_at = std::time::Instant::now();
        assert!(
            cache.persist(&validity, &bench_scopes, Harden::All),
            "the manifest is written"
        );
        let persist_secs = persist_at.elapsed().as_secs_f64();
        // The exit-path write again, straight after the one above. The two
        // figures are the two ends of what a quit costs (ADR 0047): the
        // first is a whole freshly-built pyramid flushed in one go — the
        // cost with no cadence ever having run — and the second is the
        // same call with the residue already taken, which is what a quit
        // behind the periodic flusher actually pays.
        cache.evict_below(f64::NEG_INFINITY); // marks dirty, trims nothing
        let again_at = std::time::Instant::now();
        assert!(cache.persist(&validity, &bench_scopes, Harden::All));
        let again_secs = again_at.elapsed().as_secs_f64();
        drop(cache);

        let reopened = SignalCacheStore::new_unbounded(pyramids.path());
        let restore_at = std::time::Instant::now();
        let restored = reopened.restore(&validity, &bench_scopes, store.len());
        let restore_secs = restore_at.elapsed().as_secs_f64();
        assert_eq!(restored.reopened, signals, "every pyramid came back");
        let served_at = std::time::Instant::now();
        let back: usize = reopened
            .slice_many(&queries, f64::MIN, f64::MAX, 2000, &store, dbs)
            .series
            .iter()
            .map(Vec::len)
            .sum();
        let served_secs = served_at.elapsed().as_secs_f64();
        assert_eq!(back, pts, "the same windows, point for point");
        println!(
            "[bench] first use after restore: restore {:.3} s + serve {:.3} s = {:.3} s \
             ({:.1}x the rebuild's speed); persist {:.3} s cold then {:.3} s \
             with the residue already flushed; {back} points served",
            restore_secs,
            served_secs,
            restore_secs + served_secs,
            secs / (restore_secs + served_secs).max(1e-9),
            persist_secs,
            again_secs,
        );
    }

    // ---- math signals (`crate::math_signals`) --------------------------
    //
    // A math series is the fourth decode provenance: it is a cache entry
    // like any other — same pyramid, same paged serve, same
    // completeness — and differs only in the fill, which reads its
    // operands' level-0 samples instead of frames or an import.

    use crate::math_signals::{
        MathDefinition, MathFunction, MathModel, MathOperand, MathOperandRef, MathOperands,
        Statistic,
    };

    /// A capture in which `A` counts up by one per frame and `B` holds
    /// ten times as much, one frame per second.
    #[allow(clippy::cast_possible_truncation)]
    fn ab_capture(frames: u64) -> TraceStore {
        let store = TraceStore::new();
        for i in 0..frames {
            store.append(ab_frame(i * S, i as u16, (i * 10) as u16));
        }
        store
    }

    fn math_query(id: &str) -> CacheQuery<'_> {
        CacheQuery {
            bus_id: None,
            message_id: 0,
            extended: false,
            signal_name: id,
            file_backed: false,
            math: true,
        }
    }

    fn operand(name: &str) -> MathOperandRef {
        MathOperandRef::dbc(TEST_BUS, 256, false, name)
    }

    fn math_def(id: &str, function: MathFunction, picks: &[MathOperandRef]) -> MathDefinition {
        MathDefinition {
            id: id.to_string(),
            name: id.to_string(),
            unit: None,
            output_gain: None,
            output_offset: None,
            function,
            operands: MathOperands {
                picks: picks
                    .iter()
                    .cloned()
                    .map(|r| Some(MathOperand::new(r)))
                    .collect(),
                patterns: Vec::new(),
            },
        }
    }

    /// A decode model over `db` on the test bus, carrying `definitions`
    /// resolved against a catalog holding `A` and `B`.
    fn with_math<'a>(db: &'a Database, definitions: &[MathDefinition]) -> DecodeModel<'a> {
        let catalog: Vec<crate::math_signals::MathCatalogEntry> = ["A", "B"]
            .iter()
            .map(|name| crate::math_signals::MathCatalogEntry {
                reference: operand(name),
                path: format!("{TEST_BUS}//Msg/{name}"),
                unit: crate::units::UnitReading::declared(
                    "V",
                    &crate::units::Customizations::new(),
                ),
            })
            .collect();
        on_test_bus(&[db]).with_math(std::sync::Arc::new(MathModel::resolve(
            definitions,
            &catalog,
            &crate::units::Customizations::new(),
        )))
    }

    /// [`with_math`] with a unit per catalog signal, so a set can hold
    /// members the databases describe differently.
    fn with_math_units<'a>(
        db: &'a Database,
        definitions: &[MathDefinition],
        units: [&str; 2],
    ) -> DecodeModel<'a> {
        let catalog: Vec<crate::math_signals::MathCatalogEntry> = ["A", "B"]
            .iter()
            .zip(units)
            .map(|(name, unit)| crate::math_signals::MathCatalogEntry {
                reference: operand(name),
                path: format!("{TEST_BUS}//Msg/{name}"),
                unit: crate::units::UnitReading::declared(
                    unit,
                    &crate::units::Customizations::new(),
                ),
            })
            .collect();
        on_test_bus(&[db]).with_math(std::sync::Arc::new(MathModel::resolve(
            definitions,
            &catalog,
            &crate::units::Customizations::new(),
        )))
    }

    /// Serve one math series whole, undecimated.
    fn math_series(
        store: &SignalCacheStore,
        id: &str,
        trace: &TraceStore,
        dbs: &DecodeModel<'_>,
    ) -> Vec<(f64, f64)> {
        store
            .slice_many(&[math_query(id)], f64::MIN, f64::MAX, 0, trace, dbs)
            .series
            .pop()
            .expect("one query, one window")
            .iter()
            .map(|p| (p.t_seconds, p.value))
            .collect()
    }

    #[test]
    #[allow(clippy::float_cmp)]
    fn a_math_series_serves_like_any_other() {
        // The ruling's core claim, applied to the fourth provenance: a
        // computed series goes through the same pyramid and the same
        // paged, decimated serve as a decoded one.
        let trace = ab_capture(200);
        let db = dbc_ab(10);
        let definitions = vec![math_def(
            "m1",
            MathFunction::Sum,
            &[operand("A"), operand("B")],
        )];
        let dbs = with_math(&db, &definitions);
        let dir = TempDir::new().unwrap();
        let store = SignalCacheStore::new_unbounded(dir.path());

        let series = math_series(&store, "m1", &trace, &dbs);
        assert_eq!(series.len(), 200);
        for (i, (t, v)) in series.iter().enumerate() {
            #[allow(clippy::cast_precision_loss)]
            let i = i as f64;
            assert_eq!(*t, i, "sample {i} time");
            // A = i, B = 10·i scaled by ten.
            assert_eq!(*v, i + i * 100.0, "sample {i} value");
        }
        // And the scalar extent the plot's auto-normalisation reads.
        assert_eq!(
            store.min_max_many(&[math_query("m1")], &trace, &dbs),
            vec![Some((0.0, 199.0 * 101.0))],
        );
        // Decimation reads the same pyramid every other series has.
        let decimated = store.slice_many(&[math_query("m1")], f64::MIN, f64::MAX, 16, &trace, &dbs);
        assert!(decimated.series[0].len() <= 32, "{:?}", decimated.series[0]);
        assert!(decimated.complete);
    }

    #[test]
    fn every_function_fills_through_the_cache() {
        // One capture, sixteen definitions: every function in the set
        // has to reach the store as a served series. The kernels'
        // arithmetic is asserted in `math_kernels`; what this pins is
        // that each one is *wired* — the fill drives it, the pyramid
        // takes it and the serve returns it.
        let trace = ab_capture(50);
        let db = dbc_ab(10);
        let a = [operand("A")];
        let ab = [operand("A"), operand("B")];
        let cases: Vec<(MathFunction, &[MathOperandRef])> = vec![
            (MathFunction::Sum, &ab),
            (MathFunction::Product, &ab),
            (MathFunction::Difference, &ab),
            (
                MathFunction::Scale {
                    gain: 2.0,
                    offset: 1.0,
                },
                &a,
            ),
            (MathFunction::Min, &ab),
            (MathFunction::Max, &ab),
            (MathFunction::Average, &ab),
            (MathFunction::Median, &ab),
            (MathFunction::Range, &ab),
            (MathFunction::ExpFilter { tau_seconds: 2.0 }, &a),
            (MathFunction::integration(), &a),
            (
                MathFunction::Duty {
                    threshold: 10.0,
                    window_seconds: 5.0,
                },
                &a,
            ),
            (
                MathFunction::Frequency {
                    threshold: 10.0,
                    window_seconds: 5.0,
                },
                &a,
            ),
            (
                MathFunction::Statistic {
                    statistic: Statistic::Median,
                    percentile: 50.0,
                },
                &a,
            ),
            (MathFunction::Rms, &a),
            (MathFunction::HLine { value: 3.5 }, &[]),
        ];
        assert_eq!(cases.len(), 16, "the whole function set");
        let definitions: Vec<MathDefinition> = cases
            .iter()
            .enumerate()
            .map(|(i, (function, picks))| math_def(&format!("m{i}"), function.clone(), picks))
            .collect();
        let dbs = with_math(&db, &definitions);
        let dir = TempDir::new().unwrap();
        let store = SignalCacheStore::new_unbounded(dir.path());

        for (definition, (function, _)) in definitions.iter().zip(&cases) {
            let series = math_series(&store, &definition.id, &trace, &dbs);
            assert!(
                !series.is_empty(),
                "{} produced no samples",
                function.kind()
            );
            assert!(
                series.windows(2).all(|w| w[0].0 <= w[1].0),
                "{} is not in time order",
                function.kind()
            );
        }
    }

    /// A DBC of `messages` eight-signal messages (`Sig0000`…, one byte
    /// each), ids 512… — the catalog shape a pattern-membership set
    /// resolves against.
    fn wide_dbc_text(messages: u32) -> String {
        use std::fmt::Write as _;
        let mut out = String::from(DBC_HEADER);
        for m in 0..messages {
            write!(out, "\nBO_ {} Wide{m}: 8 Vector__XXX\n", 512 + m)
                .expect("writing to a String cannot fail");
            for k in 0..8u32 {
                let n = m * 8 + k;
                writeln!(
                    out,
                    " SG_ Sig{n:04} : {}|8@1+ (1,0) [0|0] \"\" Vector__XXX",
                    k * 8
                )
                .expect("writing to a String cannot fail");
            }
        }
        out
    }

    fn wide_catalog(messages: u32) -> Vec<crate::math_signals::MathCatalogEntry> {
        (0..messages)
            .flat_map(|m| {
                (0..8u32).map(move |k| {
                    let n = m * 8 + k;
                    crate::math_signals::MathCatalogEntry {
                        reference: MathOperandRef::dbc(
                            TEST_BUS,
                            512 + m,
                            false,
                            &format!("Sig{n:04}"),
                        ),
                        path: format!("{TEST_BUS}//Wide{m}/Sig{n:04}"),
                        unit: crate::units::UnitReading::default(),
                    }
                })
            })
            .collect()
    }

    /// `cycles` rounds in which only the first `live` of the wide DBC's
    /// messages transmit, all at the cycle's whole-second timestamp;
    /// signal `SigN` carries `N mod 256` in every cycle, so the live
    /// set's range is a constant however long the capture runs.
    #[allow(clippy::cast_possible_truncation)]
    fn wide_capture(cycles: u64, live: u32) -> TraceStore {
        let store = TraceStore::new();
        for i in 0..cycles {
            for m in 0..live {
                let payload: Vec<u8> = (0..8u32).map(|k| (m * 8 + k) as u8).collect();
                store.append(dummy(i * S, 512 + m, payload));
            }
        }
        store
    }

    #[test]
    #[allow(clippy::float_cmp, clippy::cast_precision_loss)]
    fn a_pattern_set_computes_over_the_members_that_have_data() {
        // The pattern-membership regime a real project hits: a set whose
        // pattern matches the whole catalog — a thousand signals — while
        // only the few actually on the bus ever decode a sample. The
        // fold computes over the members that have data and the serve
        // completes; a member the capture has never carried joins if it
        // ever arrives, but must not hold the series at "building"
        // forever.
        let messages = 125; // × 8 signals = a 1000-signal catalog
        let live = 4; // 32 of them ever transmit
        let trace = wide_capture(50, live);
        let db = Database::parse(&wide_dbc_text(messages)).unwrap();
        let definitions = vec![MathDefinition {
            id: "m1".to_string(),
            name: "range".to_string(),
            unit: None,
            output_gain: None,
            output_offset: None,
            function: MathFunction::Range,
            operands: MathOperands {
                picks: Vec::new(),
                patterns: vec!["Sig".to_string()],
            },
        }];
        let catalog = wide_catalog(messages);
        let dbs = on_test_bus(&[&db]).with_math(std::sync::Arc::new(MathModel::resolve(
            &definitions,
            &catalog,
            &crate::units::Customizations::new(),
        )));
        assert_eq!(
            dbs.math().get("m1").expect("resolved").operands.len(),
            1000,
            "the pattern matched the whole catalog"
        );
        let dir = TempDir::new().unwrap();
        let store = SignalCacheStore::new_unbounded(dir.path());

        let served = store.slice_many(&[math_query("m1")], f64::MIN, f64::MAX, 0, &trace, &dbs);
        let series = &served.series[0];
        assert!(
            served.complete,
            "the serve must complete, not report building forever"
        );
        assert_eq!(series.len(), 50, "one range row per cycle");
        for (i, p) in series.iter().enumerate() {
            assert_eq!(p.t_seconds, i as f64, "row {i} time");
            // Live values are n for n in 0..32, so the range is 31 at
            // every row, the quiet 968 members contributing nothing.
            assert_eq!(p.value, 31.0, "row {i} value");
        }
    }

    /// Runtime of the pattern-membership regime at full width, printed
    /// rather than asserted — perf is collected, never gated. Run it
    /// release-mode by hand:
    ///
    /// ```sh
    /// cargo test -p cannet-gui --release --lib \
    ///   a_thousand_member_set -- --ignored --nocapture
    /// ```
    #[test]
    #[ignore = "benchmark: run by hand, release, with --nocapture"]
    #[allow(
        clippy::float_cmp,
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation
    )]
    fn a_thousand_member_set_benchmark() {
        let messages = 125; // × 8 = 1000 signals
        let db = Database::parse(&wide_dbc_text(messages)).unwrap();
        let catalog = wide_catalog(messages);
        let definitions = vec![MathDefinition {
            id: "m1".to_string(),
            name: "range".to_string(),
            unit: None,
            output_gain: None,
            output_offset: None,
            function: MathFunction::Range,
            operands: MathOperands {
                picks: Vec::new(),
                patterns: vec!["Sig".to_string()],
            },
        }];
        let dbs = on_test_bus(&[&db]).with_math(std::sync::Arc::new(MathModel::resolve(
            &definitions,
            &catalog,
            &crate::units::Customizations::new(),
        )));
        for (label, cycles, live) in [
            ("1000 matched / 32 live", 1000u64, 4u32),
            ("1000 matched / 1000 live", 1000, 125),
        ] {
            let trace = wide_capture(cycles, live);
            let dir = TempDir::new().unwrap();
            let store = SignalCacheStore::new_unbounded(dir.path());
            // A cold serve at this size is legitimately budgeted (ADR
            // 0049): loop the way the app's poll does, counting how many
            // round trips "building" takes.
            let t0 = std::time::Instant::now();
            let mut round_trips = 0u32;
            let served = loop {
                round_trips += 1;
                let s = store.slice_many(&[math_query("m1")], f64::MIN, f64::MAX, 0, &trace, &dbs);
                if s.complete || round_trips >= 10_000 {
                    break s;
                }
            };
            let cold = t0.elapsed();
            assert!(served.complete, "{label}: serve completed");
            assert_eq!(
                served.series[0].len(),
                usize::try_from(cycles).unwrap(),
                "{label}: rows"
            );
            // Values are `n mod 256` over one-byte signals, so the
            // range saturates at 255 once the live set spans a byte.
            let expected = f64::from((live * 8 - 1).min(255));
            assert!(
                served.series[0].iter().all(|p| p.value == expected),
                "{label}: range is the live set's spread"
            );
            let t1 = std::time::Instant::now();
            let again = store.slice_many(&[math_query("m1")], f64::MIN, f64::MAX, 0, &trace, &dbs);
            let warm = t1.elapsed();
            assert!(again.complete);
            println!(
                "{label}: {} frames, cold build {cold:?} over {round_trips} serve(s), warm re-serve {warm:?}",
                trace.len()
            );
        }
    }

    #[test]
    #[allow(clippy::float_cmp)]
    fn a_capture_constant_statistic_draws_as_a_flat_line() {
        // `statistic` is the one function whose answer is a number
        // rather than a curve: over a stopped capture it settles to two
        // points at one value.
        let trace = ab_capture(101);
        let db = dbc_ab(10);
        let definitions = vec![math_def(
            "m1",
            MathFunction::Statistic {
                statistic: Statistic::Max,
                percentile: 0.0,
            },
            &[operand("A")],
        )];
        let dbs = with_math(&db, &definitions);
        let dir = TempDir::new().unwrap();
        let store = SignalCacheStore::new_unbounded(dir.path());
        let series = math_series(&store, "m1", &trace, &dbs);
        assert_eq!(series.len(), 2, "{series:?}");
        assert_eq!(series[0].1, 100.0);
        assert_eq!(series[1].1, 100.0);
        // A second serve over a capture that has not grown adds nothing.
        assert_eq!(math_series(&store, "m1", &trace, &dbs), series);
    }

    #[test]
    #[allow(clippy::float_cmp)]
    fn a_statistic_served_while_the_capture_grew_is_still_one_flat_line() {
        // A capture reaches a serve in pieces — a live bus grows it, and
        // a stopped one decodes under a budget — so a statistic's fill
        // runs several rounds over one capture and each round's answer
        // is the statistic over everything decoded *so far*. What the
        // series holds afterwards has to be the one horizontal line the
        // function names, at the value it holds now, not the staircase
        // of the partial answers that produced it.
        let db = dbc_ab(10);
        let definitions = vec![math_def(
            "m1",
            MathFunction::Statistic {
                statistic: Statistic::Max,
                percentile: 0.0,
            },
            &[operand("A")],
        )];
        let dbs = with_math(&db, &definitions);

        let whole = {
            let dir = TempDir::new().unwrap();
            let store = SignalCacheStore::new_unbounded(dir.path());
            math_series(&store, "m1", &ab_capture(120), &dbs)
        };

        let dir = TempDir::new().unwrap();
        let store = SignalCacheStore::new_unbounded(dir.path());
        let growing = TraceStore::new();
        let mut piecewise = Vec::new();
        for chunk in 0..4u64 {
            #[allow(clippy::cast_possible_truncation)]
            for i in chunk * 30..(chunk + 1) * 30 {
                growing.append(ab_frame(i * S, i as u16, (i * 10) as u16));
            }
            piecewise = math_series(&store, "m1", &growing, &dbs);
        }
        assert_eq!(piecewise, whole, "{piecewise:?}");
        // And the extent the plot auto-ranges against is the line's own
        // value, not the span the partial answers swept.
        assert_eq!(
            store.min_max_many(&[math_query("m1")], &growing, &dbs),
            vec![Some((119.0, 119.0))],
        );
    }

    #[test]
    #[allow(
        clippy::float_cmp,
        clippy::cast_possible_truncation,
        clippy::cast_precision_loss
    )]
    fn a_statistic_defined_mid_capture_is_one_flat_line_that_moves() {
        // The order the bench hits: the capture is already running with
        // its operand on a plot — decoded over serve after serve — and
        // only *then* is the statistic defined, after which the capture
        // keeps growing under it. Every serve from that point on has to
        // answer with the one horizontal line the function names,
        // spanning the whole operand at the statistic over the whole
        // operand: a flat line whose value moves, never a curve.
        let db = dbc_ab(10);
        let definitions = vec![math_def(
            "m1",
            MathFunction::Statistic {
                statistic: Statistic::Max,
                percentile: 0.0,
            },
            &[operand("A")],
        )];
        let before = on_test_bus(&[&db]);
        let dbs = with_math(&db, &definitions);
        let dir = TempDir::new().unwrap();
        let store = SignalCacheStore::new_unbounded(dir.path());
        let growing = TraceStore::new();

        // Phase one: no math in the model at all, `A` served each round.
        for chunk in 0..3u64 {
            for i in chunk * 30..(chunk + 1) * 30 {
                growing.append(ab_frame(i * S, i as u16, (i * 10) as u16));
            }
            store.slice(
                Some(TEST_BUS),
                256,
                false,
                "A",
                f64::MIN,
                f64::MAX,
                0,
                &growing,
                &before,
            );
        }

        // Phase two: the definition exists, and the capture grows on.
        for chunk in 3..6u64 {
            for i in chunk * 30..(chunk + 1) * 30 {
                growing.append(ab_frame(i * S, i as u16, (i * 10) as u16));
            }
            let newest = ((chunk + 1) * 30 - 1) as f64;
            let series = math_series(&store, "m1", &growing, &dbs);
            assert_eq!(series.len(), 2, "chunk {chunk}: {series:?}");
            assert_eq!(series[0], (0.0, newest), "chunk {chunk}: {series:?}");
            assert_eq!(series[1], (newest, newest), "chunk {chunk}: {series:?}");
            assert_eq!(
                store.min_max_many(&[math_query("m1")], &growing, &dbs),
                vec![Some((newest, newest))],
                "chunk {chunk}",
            );
        }
    }

    #[test]
    #[allow(clippy::float_cmp)]
    fn an_hline_spans_the_capture_without_a_sample_per_frame() {
        let trace = ab_capture(500);
        let db = dbc_ab(10);
        let definitions = vec![math_def("m1", MathFunction::HLine { value: 3.5 }, &[])];
        let dbs = with_math(&db, &definitions);
        let dir = TempDir::new().unwrap();
        let store = SignalCacheStore::new_unbounded(dir.path());
        let series = math_series(&store, "m1", &trace, &dbs);
        assert_eq!(series.len(), 2, "{series:?}");
        assert!(series.iter().all(|(_, v)| *v == 3.5), "{series:?}");
        assert!(series[1].0 > series[0].0, "{series:?}");

        // And it is still two points after the capture has grown under
        // it across several serves — the line is rewritten to the new
        // live edge, not extended by a point per serve.
        let dir = TempDir::new().unwrap();
        let store = SignalCacheStore::new_unbounded(dir.path());
        let growing = TraceStore::new();
        let mut live = Vec::new();
        for chunk in 0..4u64 {
            #[allow(clippy::cast_possible_truncation)]
            for i in chunk * 30..(chunk + 1) * 30 {
                growing.append(ab_frame(i * S, i as u16, (i * 10) as u16));
            }
            live = math_series(&store, "m1", &growing, &dbs);
        }
        assert_eq!(live.len(), 2, "{live:?}");
        assert_eq!(live[0], (0.0, 3.5), "{live:?}");
        assert_eq!(live[1], (119.0, 3.5), "{live:?}");
    }

    #[test]
    #[allow(clippy::float_cmp)]
    fn an_incremental_fill_matches_one_over_the_whole_capture() {
        // The fill is incremental, so a series built across several
        // serves of a growing capture must equal the same series built
        // in one pass — including for the stateful functions, whose
        // carry is exactly what could get this wrong.
        let db = dbc_ab(10);
        for function in [
            MathFunction::ExpFilter { tau_seconds: 3.0 },
            MathFunction::integration(),
            MathFunction::Duty {
                threshold: 20.0,
                window_seconds: 7.0,
            },
            MathFunction::Frequency {
                threshold: 20.0,
                window_seconds: 7.0,
            },
        ] {
            let kind = function.kind();
            let definitions = vec![math_def("m1", function, &[operand("A")])];
            let dbs = with_math(&db, &definitions);

            let whole = {
                let dir = TempDir::new().unwrap();
                let store = SignalCacheStore::new_unbounded(dir.path());
                math_series(&store, "m1", &ab_capture(120), &dbs)
            };

            let dir = TempDir::new().unwrap();
            let store = SignalCacheStore::new_unbounded(dir.path());
            let growing = TraceStore::new();
            let mut piecewise = Vec::new();
            for chunk in 0..4u64 {
                #[allow(clippy::cast_possible_truncation)]
                for i in chunk * 30..(chunk + 1) * 30 {
                    growing.append(ab_frame(i * S, i as u16, (i * 10) as u16));
                }
                piecewise = math_series(&store, "m1", &growing, &dbs);
            }
            assert_eq!(piecewise, whole, "{kind}");
        }
    }

    /// **A user-authored constant is data, and draws solid.** ADR
    /// 0026's first rule dashes a horizontal line held past its own
    /// samples, and an `hline` / `statistic` is exactly that shape —
    /// two points spanning the capture. This provenance settles the
    /// one-sample-series question the other way: the user authored the
    /// value, and holding it across the axis is what it means.
    #[test]
    fn a_user_authored_constant_is_never_extrapolation() {
        let trace = ab_capture(60);
        let db = dbc_ab(10);
        let definitions = vec![
            math_def("line", MathFunction::HLine { value: 7.5 }, &[]),
            math_def(
                "stat",
                MathFunction::Statistic {
                    statistic: crate::math_signals::Statistic::Mean,
                    percentile: 0.0,
                },
                &[operand("A")],
            ),
            // The control: an ordinary computed series is classified
            // exactly as a decoded one is.
            math_def("sum", MathFunction::Sum, &[operand("A"), operand("B")]),
        ];
        let dbs = with_math(&db, &definitions);
        let dir = TempDir::new().unwrap();
        let store = SignalCacheStore::new_unbounded(dir.path());
        // A window running well past the capture's live edge, which is
        // what a follow-live serve asks for — the case that put a
        // dashed tail on the constant.
        let served = store.slice_many(
            &[math_query("line"), math_query("stat"), math_query("sum")],
            -10.0,
            1_000.0,
            0,
            &trace,
            &dbs,
        );
        assert!(served.extrapolated[0].is_empty(), "hline");
        assert!(served.extrapolated[1].is_empty(), "statistic");
        assert!(
            !served.extrapolated[2].is_empty(),
            "an ordinary computed series still reports its wings",
        );
    }

    /// What a *row* of a signal view needs about a math series, as
    /// against the window a plot asks for: the newest sample and how
    /// many there are. It has to drive the same fill — a math pyramid
    /// is session-scoped and exists only once something has served it —
    /// so a view that shows one without ever plotting it still reads a
    /// value.
    #[test]
    #[allow(clippy::float_cmp)]
    fn the_latest_of_a_math_series_drives_its_own_fill() {
        let trace = ab_capture(50);
        let db = dbc_ab(10);
        let definitions = vec![math_def(
            "m1",
            MathFunction::Sum,
            &[operand("A"), operand("B")],
        )];
        let dbs = with_math(&db, &definitions);
        let dir = TempDir::new().unwrap();
        let store = SignalCacheStore::new_unbounded(dir.path());

        // Nothing has served this series, so this call is what
        // materialises it.
        let latest = store.math_latest(&[math_query("m1")], &trace, &dbs);
        let newest = latest[0].expect("the fill produced samples");
        assert_eq!(newest.count, 50);
        let whole = math_series(&store, "m1", &trace, &dbs);
        assert_eq!(
            (newest.newest.t_seconds, newest.newest.value),
            *whole.last().unwrap()
        );
    }

    /// A math row's `msg/s` column. The cadence is the operands' — the
    /// fold lays the computed samples on the union of their timelines —
    /// but that makes it a fact about the *filled series*, which the
    /// cache already measures for every other provenance. So the host
    /// answers it beside the newest sample rather than leaving the
    /// column blank for the frontend to guess at.
    ///
    /// A **capture-constant** is the exception: an `hline` or a
    /// `statistic` is two points spanning the capture ([`MathFill`]'s
    /// `constant`), so a samples-per-second reading off them would
    /// report `2/span` Hz for something that is not sampled at all.
    #[test]
    fn a_math_rows_rate_is_the_cadence_its_operands_gave_it() {
        // 50 frames one second apart, carrying both operands.
        let trace = ab_capture(50);
        let db = dbc_ab(10);
        let definitions = vec![
            math_def("m1", MathFunction::Sum, &[operand("A"), operand("B")]),
            math_def("line", MathFunction::HLine { value: 7.5 }, &[]),
        ];
        let dbs = with_math(&db, &definitions);
        let dir = TempDir::new().unwrap();
        let store = SignalCacheStore::new_unbounded(dir.path());

        let latest = store.math_latest(&[math_query("m1"), math_query("line")], &trace, &dbs);
        let sum = latest[0].expect("the fill produced samples");
        assert_eq!(sum.rate, Some(1.0));
        let constant = latest[1].expect("a constant is two points spanning the capture");
        assert_eq!(constant.rate, None);
    }

    #[test]
    #[allow(clippy::float_cmp)]
    fn math_on_math_computes_through_the_chain() {
        let trace = ab_capture(100);
        let db = dbc_ab(10);
        let definitions = vec![
            math_def(
                "inner",
                MathFunction::Scale {
                    gain: 2.0,
                    offset: 1.0,
                },
                &[operand("A")],
            ),
            math_def(
                "outer",
                MathFunction::Scale {
                    gain: 10.0,
                    offset: 0.0,
                },
                &[MathOperandRef::math("inner")],
            ),
        ];
        let dbs = with_math(&db, &definitions);
        let dir = TempDir::new().unwrap();
        let store = SignalCacheStore::new_unbounded(dir.path());
        // Asked for the outer series alone: the fill runs the chain in
        // dependency order, so the inner one is filled on the way.
        let series = math_series(&store, "outer", &trace, &dbs);
        assert_eq!(series.len(), 100);
        for (i, (_, v)) in series.iter().enumerate() {
            #[allow(clippy::cast_precision_loss)]
            let i = i as f64;
            assert_eq!(*v, (2.0 * i + 1.0) * 10.0, "sample {i}");
        }
    }

    #[test]
    fn a_serve_over_a_catching_up_operand_says_it_is_partial() {
        // ADR 0049 through the fourth provenance: a math series whose
        // operand is still decoding answers with its prefix and says
        // so, exactly as the operand itself would.
        let trace = ab_capture(80_000);
        let db = dbc_ab(10);
        let definitions = vec![math_def(
            "m1",
            MathFunction::Sum,
            &[operand("A"), operand("B")],
        )];
        let dbs = with_math(&db, &definitions);
        let dir = TempDir::new().unwrap();
        let store = SignalCacheStore::new_chunk_at_a_time(dir.path());
        let served = store.slice_many(&[math_query("m1")], f64::MIN, f64::MAX, 0, &trace, &dbs);
        assert!(
            !served.complete,
            "a serve that stopped inside the capture is not complete",
        );
        assert!(
            served.series[0].len() < 80_000,
            "and answers with the prefix it has: {}",
            served.series[0].len(),
        );
        // Asked again until it settles, the answer becomes complete and
        // whole.
        for _ in 0..200 {
            let served = store.slice_many(&[math_query("m1")], f64::MIN, f64::MAX, 0, &trace, &dbs);
            if served.complete {
                assert_eq!(served.series[0].len(), 80_000);
                return;
            }
        }
        panic!("the serve never caught up");
    }

    #[test]
    fn an_operand_redefinition_parks_the_dependent_pyramid() {
        // The compositional fingerprint's whole point (ADR 0047, 0054):
        // a DBC edit that re-encodes an operand must retire the derived
        // pyramid, and putting the definition back must revive it.
        let trace = ab_capture(60);
        let definitions = vec![math_def("m1", MathFunction::Sum, &[operand("A")])];
        let dir = TempDir::new().unwrap();
        let store = SignalCacheStore::new_unbounded(dir.path());

        let before = {
            let db = dbc_ab_scaled(1, 10);
            let dbs = with_math(&db, &definitions);
            math_series(&store, "m1", &trace, &dbs)
        };
        assert_eq!(before.len(), 60);

        // A's factor doubles: the operand's encoding moves, so the
        // math series' compositional stamp moves with it.
        let rescaled = dbc_ab_scaled(2, 10);
        let dbs = with_math(&rescaled, &definitions);
        store.invalidate_dbcs(&dbs);
        let after = math_series(&store, "m1", &trace, &dbs);
        assert_eq!(after.len(), 60);
        assert_eq!(
            after.last().map(|p| p.1),
            before.last().map(|p| p.1 * 2.0),
            "the series was recomputed under the new definition",
        );

        // And back: the parked pyramid answers to the stamp it was
        // parked under.
        let restored = dbc_ab_scaled(1, 10);
        let dbs = with_math(&restored, &definitions);
        store.invalidate_dbcs(&dbs);
        // The *operand* pyramid revives; the math series is recomputed
        // from it, because a revived pyramid carries no fill state.
        assert_eq!(store.usage().revivals, 1, "the operand pyramid");
        assert_eq!(math_series(&store, "m1", &trace, &dbs), before);
    }

    #[test]
    fn a_definition_change_parks_the_series_it_re_encoded() {
        // The same rule for a change to the *definition* rather than to
        // an operand: a different function is a different series.
        let trace = ab_capture(40);
        let db = dbc_ab(10);
        let dir = TempDir::new().unwrap();
        let store = SignalCacheStore::new_unbounded(dir.path());

        let summed = {
            let definitions = vec![math_def("m1", MathFunction::Sum, &[operand("A")])];
            let dbs = with_math(&db, &definitions);
            math_series(&store, "m1", &trace, &dbs)
        };
        let definitions = vec![math_def(
            "m1",
            MathFunction::Scale {
                gain: 3.0,
                offset: 0.0,
            },
            &[operand("A")],
        )];
        let dbs = with_math(&db, &definitions);
        store.invalidate_dbcs(&dbs);
        let scaled = math_series(&store, "m1", &trace, &dbs);
        assert_eq!(scaled.len(), summed.len());
        assert_eq!(
            scaled.last().map(|p| p.1),
            summed.last().map(|p| p.1 * 3.0),
            "the new definition computed a new series",
        );
    }

    /// The exit criterion, end to end through the fill: a set whose
    /// members carry milliamps beside amps is computed **in the
    /// definition's target unit**, each member scaled by its own
    /// factor before the function sees it.
    #[test]
    #[allow(clippy::float_cmp)]
    fn a_target_unit_converts_each_member_before_the_function() {
        // A counts 0,1,2…; B is ten times A's raw value, decoded at a
        // further factor of ten — so B is 100·i where A is i.
        let trace = ab_capture(10);
        let db = dbc_ab(10);
        let dir = TempDir::new().unwrap();
        let store = SignalCacheStore::new_unbounded(dir.path());
        let mut definitions = vec![math_def("m1", MathFunction::Sum, &[])];
        definitions[0].operands.patterns = vec!["/Msg/".to_string()];

        // With units nothing can place, nothing converts and the sum
        // is A + B — 101·i.
        let dbs = with_math_units(&db, &definitions, ["widgets", "widgets"]);
        let raw = math_series(&store, "m1", &trace, &dbs);
        assert_eq!(raw.last().map(|p| p.1), Some(101.0 * 9.0));

        // In amps, B is worth a thousandth of what it reads: 1.1·i.
        definitions[0].unit = Some("A".into());
        let dbs = with_math_units(&db, &definitions, ["A", "mA"]);
        store.invalidate_dbcs(&dbs);
        let converted = math_series(&store, "m1", &trace, &dbs);
        let last = converted.last().map(|p| p.1).expect("points");
        assert!((last - 1.1 * 9.0).abs() < 1e-9, "{last}");
        assert_eq!(converted.len(), raw.len());
    }

    /// The output scalar runs after the function, on every provenance —
    /// including the two that are not functions of a block at all.
    #[test]
    #[allow(clippy::float_cmp)]
    fn the_output_scalar_applies_after_the_function() {
        let trace = ab_capture(10);
        let db = dbc_ab(10);
        let dir = TempDir::new().unwrap();
        let store = SignalCacheStore::new_unbounded(dir.path());

        let mut definitions = vec![math_def("m1", MathFunction::Rms, &[operand("A")])];
        definitions[0].output_gain = Some(2.0);
        definitions[0].output_offset = Some(1.0);
        let dbs = with_math(&db, &definitions);
        let scaled = math_series(&store, "m1", &trace, &dbs);
        assert_eq!(scaled.last().map(|p| p.1), Some(2.0 * 9.0 + 1.0));

        // An `hline` has no operands and no block; its output is still
        // the definition's, so the scalar reaches it too.
        let mut constant = vec![math_def("m2", MathFunction::HLine { value: 4.0 }, &[])];
        constant[0].output_gain = Some(0.5);
        let dbs = with_math(&db, &constant);
        let line = math_series(&store, "m2", &trace, &dbs);
        assert!(!line.is_empty(), "the line spans the capture");
        assert!(line.iter().all(|p| p.1 == 2.0), "{line:?}");
    }

    /// The ruling, end to end through the fill: integration multiplies
    /// by time, so amp-hours from an amp operand is a conversion the
    /// **output** carries — the operand is already in the canonical
    /// rate and stays untouched.
    #[test]
    #[allow(clippy::float_cmp)]
    fn integrating_a_current_serves_amp_hours() {
        // A counts 0,1,2…9, one sample per second, so the integral
        // (left rectangles) tops out at 0+1+…+8 = 36 ampere-seconds.
        let trace = ab_capture(10);
        let db = dbc_ab(10);
        let dir = TempDir::new().unwrap();
        let store = SignalCacheStore::new_unbounded(dir.path());
        let mut definitions = vec![math_def("m1", MathFunction::integration(), &[operand("A")])];

        let dbs = with_math_units(&db, &definitions, ["A", "A"]);
        assert_eq!(
            math_series(&store, "m1", &trace, &dbs).last().map(|p| p.1),
            Some(36.0),
            "the unconverted integral, in ampere-seconds",
        );

        definitions[0].unit = Some("Ah".into());
        let dbs = with_math_units(&db, &definitions, ["A", "A"]);
        store.invalidate_dbcs(&dbs);
        let ah = math_series(&store, "m1", &trace, &dbs);
        let last = ah.last().map(|p| p.1).expect("points");
        assert!((last - 36.0 / 3600.0).abs() < 1e-15, "{last}");
        assert_eq!(ah.len(), 10, "the same samples, in the asked-for unit");
    }

    /// Both halves of the integrated path at once, and the other
    /// pairing: milliamps reach amps before the function and joules
    /// reach kilowatt-hours after it.
    #[test]
    #[allow(clippy::float_cmp)]
    fn an_integrated_operand_is_converted_before_and_after_the_function() {
        let trace = ab_capture(10);
        let db = dbc_ab(10);
        let dir = TempDir::new().unwrap();
        let store = SignalCacheStore::new_unbounded(dir.path());
        let mut definitions = vec![math_def("m1", MathFunction::integration(), &[operand("A")])];
        definitions[0].unit = Some("Ah".into());

        let dbs = with_math_units(&db, &definitions, ["mA", "mA"]);
        let last = math_series(&store, "m1", &trace, &dbs)
            .last()
            .map(|p| p.1)
            .expect("points");
        assert!((last - 36.0 * 0.001 / 3600.0).abs() < 1e-18, "{last}");

        definitions[0].unit = Some("kWh".into());
        let dbs = with_math_units(&db, &definitions, ["W", "W"]);
        store.invalidate_dbcs(&dbs);
        let last = math_series(&store, "m1", &trace, &dbs)
            .last()
            .map(|p| p.1)
            .expect("points");
        assert!((last - 36.0 / 3_600_000.0).abs() < 1e-18, "{last}");
    }

    /// A target in the operand's **own** family keeps the pointwise
    /// semantics: integrate in milliamps, output untouched. (The
    /// workaround that existed before the time-dimension ruling, which
    /// it must not have broken.)
    #[test]
    #[allow(clippy::float_cmp)]
    fn integrating_toward_the_operands_own_family_still_scales_the_operand() {
        let trace = ab_capture(10);
        let db = dbc_ab(10);
        let dir = TempDir::new().unwrap();
        let store = SignalCacheStore::new_unbounded(dir.path());
        let mut definitions = vec![math_def("m1", MathFunction::integration(), &[operand("A")])];
        definitions[0].unit = Some("mA".into());
        let dbs = with_math_units(&db, &definitions, ["A", "A"]);
        let last = math_series(&store, "m1", &trace, &dbs)
            .last()
            .map(|p| p.1)
            .expect("points");
        assert_eq!(last, 36_000.0, "milliampere-seconds");
    }

    /// A manual per-operand scalar needs no units at all, and reaches
    /// the samples on the same path a conversion does.
    #[test]
    #[allow(clippy::float_cmp)]
    fn a_manual_operand_scalar_reaches_the_samples() {
        let trace = ab_capture(10);
        let db = dbc_ab(10);
        let dir = TempDir::new().unwrap();
        let store = SignalCacheStore::new_unbounded(dir.path());
        let mut definitions = vec![math_def(
            "m1",
            MathFunction::Statistic {
                statistic: Statistic::Max,
                percentile: 0.0,
            },
            &[operand("A")],
        )];
        definitions[0].operands.picks[0].as_mut().unwrap().gain = Some(3.0);
        definitions[0].operands.picks[0].as_mut().unwrap().offset = Some(-1.0);
        let dbs = with_math(&db, &definitions);
        // A tops out at 9, so the maximum of 3·A − 1 is 26. The
        // statistic path reads its operand's samples directly rather
        // than through a merged block, and has to scale them too.
        let series = math_series(&store, "m1", &trace, &dbs);
        assert!(series.iter().all(|p| p.1 == 26.0), "{series:?}");
    }

    #[test]
    fn a_rename_leaves_the_pyramid_where_it_is() {
        // The display name is not part of the fingerprint, so renaming
        // a math signal must not cost its samples (ADR 0038's split
        // between what a signal is called and what it is).
        let trace = ab_capture(40);
        let db = dbc_ab(10);
        let dir = TempDir::new().unwrap();
        let store = SignalCacheStore::new_unbounded(dir.path());
        let mut definitions = vec![math_def("m1", MathFunction::Rms, &[operand("A")])];
        let dbs = with_math(&db, &definitions);
        let before = math_series(&store, "m1", &trace, &dbs);

        definitions[0].name = "Something Else".to_string();
        // A unit string nothing recognises is a pure label, so it is
        // free too. (A *recognised* one is a conversion target and
        // does move the stamp — see
        // `a_target_unit_converts_each_member_by_its_own_factor`.)
        definitions[0].unit = Some("widgets".into());
        let dbs = with_math(&db, &definitions);
        store.invalidate_dbcs(&dbs);
        assert_eq!(store.usage().retained, 0, "nothing was parked");
        assert_eq!(math_series(&store, "m1", &trace, &dbs), before);
    }

    #[test]
    fn a_math_pyramid_is_not_persisted() {
        // Its fill carries state the samples do not — a filter's
        // running output, an integrator's accumulator — so it is
        // session-scoped and recomputed from operand pyramids that are
        // restored.
        let trace = ab_capture(30);
        let db = dbc_ab(10);
        let definitions = vec![math_def("m1", MathFunction::integration(), &[operand("A")])];
        let dbs = with_math(&db, &definitions);
        let dir = TempDir::new().unwrap();
        let store = SignalCacheStore::new_unbounded(dir.path());
        let _ = math_series(&store, "m1", &trace, &dbs);
        let validity = validity("cap", 0);
        assert!(store.persist(&validity, &dbs, Harden::All));

        let reopened = SignalCacheStore::new_unbounded(dir.path());
        let outcome = reopened.restore(&validity, &dbs, trace.len());
        // Both operands came back; the math series was never written.
        assert_eq!(counts(outcome).0, 1, "only the operand pyramid reopened");
        // And it recomputes to the same thing.
        assert_eq!(
            math_series(&reopened, "m1", &trace, &dbs),
            math_series(&store, "m1", &trace, &dbs),
        );
    }

    // ---- A bus's error series ---------------------------------------
    //
    // `(time, the bus's running error count)` points, recorded from the
    // bus-error episode reports (ADR 0060) — so any two consecutive
    // served points, at any level, give the exact count and span between
    // them. These pin that property and the cache machinery the series
    // rides: the record, persistence, restore, clear, sweep and
    // front-trim. The fixtures record one point per error, the finest a
    // report stream can be, so every exactness check below is at its
    // tightest.

    /// An error frame on `bus`. Its id varies with `ts_ns` on purpose: a
    /// controller's error frame carries whatever id it reports.
    fn err_frame(ts_ns: u64, bus: &str) -> RawTraceFrame {
        RawTraceFrame {
            timestamp_ns: ts_ns,
            channel: 0,
            id: u32::try_from(ts_ns % 3).unwrap(),
            extended: false,
            direction: Direction::Rx,
            payload: CanFramePayload::Error,
            bus_id: Some(bus.to_string()),
        }
    }

    /// The two buses the generated captures fault on.
    const ERR_BUSES: [&str; 2] = ["ea", "eb"];

    /// Record `frames`' error frames into their buses' error series, one
    /// point each — `(its time, its ordinal on the bus)`, counting on
    /// from what the series already holds, as the report store does.
    #[allow(clippy::cast_precision_loss)]
    fn record_errors(store: &SignalCacheStore, frames: &[RawTraceFrame]) {
        let mut totals: HashMap<String, u64> = HashMap::new();
        for f in frames {
            if !matches!(f.payload, CanFramePayload::Error) {
                continue;
            }
            let bus = f.bus_id.clone().unwrap();
            let n = totals
                .entry(bus.clone())
                .or_insert_with(|| store.bus_error_total(&bus));
            *n += 1;
            store.record_bus_errors(&bus, &[(secs(f.timestamp_ns), *n as f64)]);
        }
    }

    /// A capture of `errors` error frames alternating between the two
    /// [`ERR_BUSES`], each preceded by a data frame on [`TEST_BUS`] —
    /// and, on that bus, a data frame with an error frame's id. Every
    /// frame is 1 ms after the last, and every `episode` errors per bus a
    /// 2 s quiet gap opens, so the capture holds `errors / (2 × episode)`
    /// episodes per bus.
    ///
    /// Returns the frames and, per bus, the frame time (ns) of each of
    /// its error frames in order — the `n`th of which the series must
    /// carry as the value `n`.
    fn error_capture(errors: usize, episode: usize) -> (Vec<RawTraceFrame>, [Vec<u64>; 2]) {
        let mut frames = Vec::new();
        let mut expected = [Vec::new(), Vec::new()];
        let mut t = S;
        for e in 0..errors {
            let bus = e % 2;
            if bus == 0 && e > 0 && (e / 2) % episode == 0 {
                t += 2 * S;
            }
            frames.push(val_frame(t, u16::try_from(e % 251).unwrap()));
            t += 1_000_000;
            frames.push(dummy(t, 0, vec![0; 8]));
            t += 1_000_000;
            frames.push(err_frame(t, ERR_BUSES[bus]));
            expected[bus].push(t);
            t += 1_000_000;
        }
        (frames, expected)
    }

    /// A store over `frames`, its error series recorded.
    fn recorded(dir: &Path, frames: &[RawTraceFrame]) -> SignalCacheStore {
        let store = SignalCacheStore::new_unbounded(dir);
        record_errors(&store, frames);
        store
    }

    #[allow(clippy::cast_precision_loss)]
    fn secs(ns: u64) -> f64 {
        ns as f64 / 1e9
    }

    /// How many of `times` (ns, ascending) lie in `(from, to]` seconds.
    fn errors_between(times: &[u64], from: f64, to: f64) -> usize {
        let upto = |edge: f64| times.partition_point(|&t| secs(t) <= edge);
        upto(to) - upto(from)
    }

    /// The exactness property, checked on one served window: every
    /// point is a real `(time of the nth error, n)` sample, and so every
    /// consecutive pair's value difference is the number of the bus's
    /// errors between their times.
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::float_cmp
    )]
    fn assert_exact(window: &[SamplePoint], times: &[u64]) {
        for p in window {
            let n = p.value as usize;
            assert!(n >= 1 && p.value.fract() == 0.0, "a count: {p:?}");
            assert_eq!(p.t_seconds, secs(times[n - 1]), "the {n}th error's time");
        }
        for pair in window.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            assert_eq!(
                (b.value - a.value) as usize,
                errors_between(times, a.t_seconds, b.t_seconds),
                "Δvalue is the count in ({}, {}]",
                a.t_seconds,
                b.t_seconds,
            );
        }
    }

    /// The level the serve would read `[from, to)` off at `max_points`,
    /// for `bus`'s series.
    fn served_level(
        store: &SignalCacheStore,
        bus: &str,
        from: f64,
        to: f64,
        max_points: usize,
    ) -> usize {
        with_cache(store, &SignalKey::bus_errors(bus.to_string()), |c| {
            c.serve_level(from, to, max_points)
        })
    }

    #[test]
    #[allow(clippy::cast_precision_loss)]
    fn a_bus_error_series_is_what_was_recorded_for_its_own_bus_and_nothing_else() {
        let (frames, expected) = error_capture(40, 5);
        let trace = trace_of(&frames);
        let dir = TempDir::new().unwrap();
        let store = recorded(dir.path(), &frames);
        let served =
            store.bus_error_windows(&["ea", "eb", TEST_BUS], f64::MIN, f64::MAX, 0, &trace);
        assert!(served.complete);
        for (bus, times) in expected.iter().enumerate() {
            let want: Vec<SamplePoint> = times
                .iter()
                .enumerate()
                .map(|(i, &t)| SamplePoint {
                    t_seconds: secs(t),
                    value: (i + 1) as f64,
                })
                .collect();
            assert_eq!(served.series[bus], want, "bus {}", ERR_BUSES[bus]);
        }
        // The data bus carries id-0 data frames and no reports.
        assert!(served.series[2].is_empty());
    }

    #[test]
    fn the_error_frames_in_the_trace_never_fill_a_bus_error_series() {
        // The capture holds only the first few error frames of each
        // episode (ADR 0060's error-frame cap), so counting the rows would
        // undercount every fault: the reports fill the series, and a
        // serve over a trace full of error frames adds nothing — and
        // owes nothing, so it is complete at once.
        let (frames, _) = error_capture(300, 10);
        let trace = trace_of(&frames);
        let dir = TempDir::new().unwrap();
        let store = SignalCacheStore::new_chunk_at_a_time(dir.path());
        let served = store.bus_error_windows(&ERR_BUSES, f64::MIN, f64::MAX, 0, &trace);
        assert!(served.complete, "nothing to catch up");
        assert!(served.series.iter().all(Vec::is_empty));
        assert_eq!(all_episodes(&store, &ERR_BUSES, 1.0).count, 0);
    }

    #[test]
    #[allow(clippy::float_cmp)]
    fn a_point_that_would_step_back_is_held_at_the_last_one() {
        // Every search over a level assumes it non-decreasing in time
        // (`partition_by_t`), and the exactness property assumes it
        // non-decreasing in value.
        let dir = TempDir::new().unwrap();
        let store = SignalCacheStore::new_unbounded(dir.path());
        store.record_bus_errors("ea", &[(10.0, 5.0), (9.0, 7.0), (11.0, 6.0)]);
        let served = store.bus_error_windows(&["ea"], f64::MIN, f64::MAX, 0, &TraceStore::new());
        let got: Vec<(f64, f64)> = served.series[0]
            .iter()
            .map(|p| (p.t_seconds, p.value))
            .collect();
        assert_eq!(got, vec![(10.0, 5.0), (10.0, 7.0), (11.0, 7.0)]);
        assert_eq!(store.bus_error_total("ea"), 7);
        assert_eq!(store.bus_error_total("nobody"), 0);
    }

    #[test]
    #[allow(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::float_cmp
    )]
    fn fifty_thousand_errors_serve_within_budget_with_exact_deltas_at_every_level() {
        // 25 000 errors per bus in 500 episodes each.
        let (frames, expected) = error_capture(50_000, 50);
        let trace = TraceStore::new();
        let dir = TempDir::new().unwrap();
        let store = recorded(dir.path(), &frames);
        let full = store.bus_error_windows(&ERR_BUSES, f64::MIN, f64::MAX, 0, &trace);
        assert!(full.complete);
        for (bus, times) in expected.iter().enumerate() {
            assert_eq!(full.series[bus].len(), times.len());
            assert_eq!(full.series[bus].last().unwrap().value, times.len() as f64);
        }
        let depth = with_cache(&store, &SignalKey::bus_errors("ea".into()), |c| {
            c.levels.len()
        });
        assert!(depth >= 5, "a pyramid several levels deep: {depth}");

        let (first, last) = (secs(expected[0][0]), secs(*expected[0].last().unwrap()));
        let span = last - first;
        // The whole capture, a tenth of it, and a hundredth of it.
        let windows = [
            (first, last + 1.0),
            (first + span * 0.3, first + span * 0.4),
            (first + span * 0.55, first + span * 0.56),
        ];
        let mut levels = std::collections::BTreeSet::new();
        let mut lengths = Vec::new();
        for budget in [50, 200, 2000] {
            for &(from, to) in &windows {
                let served = store.bus_error_windows(&ERR_BUSES, from, to, budget, &trace);
                assert!(served.complete);
                for (bus, times) in expected.iter().enumerate() {
                    let window = &served.series[bus];
                    // The reduction keeps a column's first, last, min and
                    // max; for a non-decreasing series the first is the
                    // min and the last the max.
                    assert!(
                        window.len() <= 2 * budget,
                        "{} points at budget {budget}",
                        window.len(),
                    );
                    assert_exact(window, times);
                    // Summed over the window, the deltas are the window's
                    // error count.
                    let inside: Vec<&SamplePoint> = window
                        .iter()
                        .filter(|p| p.t_seconds >= from && p.t_seconds < to)
                        .collect();
                    let (a, b) = (inside[0], inside[inside.len() - 1]);
                    assert_eq!(
                        (b.value - a.value) as usize,
                        errors_between(times, a.t_seconds, b.t_seconds),
                    );
                    levels.insert(served_level(&store, ERR_BUSES[bus], from, to, budget));
                    lengths.push((budget, window.len()));
                }
            }
        }
        assert!(
            levels.len() >= 3,
            "the windows were served off at least three levels: {levels:?}",
        );
        eprintln!("levels served: {levels:?} of {depth}; (budget, length): {lengths:?}");
    }

    #[test]
    #[allow(clippy::float_cmp)] // counts are exact integers in an f64
    fn ten_thousand_episodes_each_resolve_on_their_own() {
        // Ten thousand episodes of three errors each on one bus. Each one
        // is served, at a zoom around it, as exactly its own three errors —
        // none is evicted to make room for a later one.
        let mut frames = Vec::new();
        let mut t = S;
        let mut episodes = Vec::new();
        for _ in 0..10_000 {
            let start = t;
            for _ in 0..3 {
                frames.push(err_frame(t, "ea"));
                t += 1_000_000;
            }
            episodes.push((secs(start), secs(t)));
            t += 2 * S;
        }
        let trace = TraceStore::new();
        let dir = TempDir::new().unwrap();
        let store = recorded(dir.path(), &frames);
        for (from, to) in episodes {
            let served = store.bus_error_windows(&["ea"], from - 0.5, to + 0.5, 50, &trace);
            let window = &served.series[0];
            let before = window
                .iter()
                .rfind(|p| p.t_seconds < from)
                .map_or(0.0, |p| p.value);
            let last = window.iter().rfind(|p| p.t_seconds < to).unwrap().value;
            assert_eq!(last - before, 3.0, "the episode at {from}");
        }
    }

    /// Both [`ERR_BUSES`]' error series' totals.
    fn error_totals(store: &SignalCacheStore) -> Vec<f64> {
        let served =
            store.bus_error_windows(&ERR_BUSES, f64::MIN, f64::MAX, 50, &TraceStore::new());
        assert!(served.complete);
        served
            .series
            .iter()
            .map(|w| w.last().map_or(0.0, |p| p.value))
            .collect()
    }

    #[test]
    fn a_persisted_bus_error_series_comes_back_and_keeps_counting() {
        let (frames, expected) = error_capture(2_000, 20);
        let trace = trace_of(&frames);
        let root = TempDir::new().unwrap();
        let v = validity("cap", 0);
        let store = recorded(root.path(), &frames);
        let totals = error_totals(&store);
        assert!(store.persist(&v, &no_dbcs(), Harden::All));
        drop(store);

        // Relaunch over the same capture. The DBC set is irrelevant to
        // it: a database loaded now changes nothing.
        let db = load_dbc();
        let reopened = SignalCacheStore::new_chunk_at_a_time(root.path());
        let outcome = reopened.restore(&v, &scopes(&db), trace.len());
        assert_eq!(counts(outcome), (2, 0, 0));
        assert!(!reopened.rebuilding(trace.len()));
        let served = reopened.bus_error_windows(&ERR_BUSES, f64::MIN, f64::MAX, 0, &trace);
        assert!(served.complete, "reopened whole, nothing to decode");
        for (bus, times) in expected.iter().enumerate() {
            assert_exact(&served.series[bus], times);
        }
        assert_eq!(error_totals(&reopened), totals);

        // More errors are reported: the count carries on from the
        // restored pyramid's total rather than restarting.
        let t = frames.last().unwrap().timestamp_ns + S;
        record_errors(
            &reopened,
            &[err_frame(t, "ea"), err_frame(t + 1_000_000, "ea")],
        );
        assert_eq!(error_totals(&reopened), vec![totals[0] + 2.0, totals[1]]);
    }

    #[test]
    fn a_bus_error_series_answers_to_its_capture_and_not_to_the_frames_window() {
        // Nothing could rebuild it from the frames, so a moved low-water
        // mark — which sends a decoded series back to the frames — keeps
        // it, as it keeps a file-backed one; another capture drops it.
        let (frames, _) = error_capture(2_000, 20);
        let root = TempDir::new().unwrap();
        let store = recorded(root.path(), &frames);
        let totals = error_totals(&store);
        assert!(store.persist(&validity("cap", 0), &no_dbcs(), Harden::All));
        drop(store);

        let reopened = SignalCacheStore::new_chunk_at_a_time(root.path());
        let outcome = reopened.restore(&validity("cap", 1), &no_dbcs(), frames.len());
        assert_eq!(counts(outcome), (2, 0, 0));
        assert_eq!(error_totals(&reopened), totals);
        drop(reopened);

        let other = SignalCacheStore::new_chunk_at_a_time(root.path());
        let outcome = other.restore(&validity("another", 1), &no_dbcs(), frames.len());
        assert_eq!(counts(outcome), (0, 0, 0));
        assert_eq!(error_totals(&other), vec![0.0, 0.0]);
    }

    #[test]
    fn clearing_drops_the_bus_error_series() {
        let (frames, _) = error_capture(500, 10);
        let root = TempDir::new().unwrap();
        let store = recorded(root.path(), &frames);
        store.persist(&validity("cap", 0), &no_dbcs(), Harden::All);
        store.clear();
        assert!(store.caches.lock().unwrap().by_key.is_empty());
        assert_eq!(std::fs::read_dir(root.path()).unwrap().count(), 0);
        assert_eq!(error_totals(&store), vec![0.0, 0.0]);
    }

    #[test]
    fn a_dbc_change_and_its_sweep_leave_a_live_bus_error_series_alone() {
        let (frames, _) = error_capture(500, 10);
        let trace = trace_of(&frames);
        let db = load_dbc();
        let dbs = &on_test_bus(&[&db]);
        let root = TempDir::new().unwrap();
        let store = recorded(root.path(), &frames);
        let totals = error_totals(&store);
        let decoded = store.slice(
            Some(TEST_BUS),
            256,
            false,
            "X",
            f64::MIN,
            f64::MAX,
            0,
            &trace,
            dbs,
        );
        assert_eq!(decoded.len(), 500);
        let key = SignalKey::bus_errors("ea".into());
        let base = key_prefix(&key);
        // The database goes: the decoded series is retired, the error
        // series is not a DBC's to retire.
        store.set_retention_cap(0);
        store.invalidate_dbcs(&no_dbcs());
        store.sweep_unreferenced();
        let files = files_under(root.path());
        assert!(files.iter().any(|f| f.starts_with(&base)), "{files:?}");
        assert_eq!(error_totals(&store), totals);
    }

    #[test]
    fn a_bus_errors_reported_episodes_update_in_place_and_trim_with_the_series() {
        // Kept beside the series: a republish (same base) replaces its
        // record, a later episode is appended, a stale one is ignored,
        // and the scratch cap's front-trim drops the episodes that ended
        // before the mark, as it drops the series' own points.
        let dir = TempDir::new().unwrap();
        let store = SignalCacheStore::new(dir.path());
        let ep = |base: u64, first_s: u64, last_s: u64, count: u64| ReportedEpisode {
            first_ns: first_s * S,
            last_ns: last_s * S,
            count,
            kinds: cannet_client::episodes::ErrorKindCounts {
                ack: count,
                ..Default::default()
            }
            .into(),
            tx_count: count,
            rx_count: 0,
            tec: 128,
            rec: 0,
            open: false,
            base,
        };
        store.record_bus_error_episode("ea", &ep(0, 10, 10, 1));
        store.record_bus_error_episode("ea", &ep(0, 10, 11, 900));
        store.record_bus_error_episode("ea", &ep(900, 20, 21, 5));
        store.record_bus_error_episode("ea", &ep(0, 10, 11, 900));
        let reported = |s: &SignalCacheStore| s.bus_error_reports()[0].2.clone();
        assert_eq!(
            reported(&store),
            vec![ep(0, 10, 11, 900), ep(900, 20, 21, 5)]
        );
        store.evict_below(15.0);
        assert_eq!(reported(&store), vec![ep(900, 20, 21, 5)]);
    }

    #[test]
    fn a_front_trimmed_bus_error_series_keeps_its_count() {
        // The scratch cap trims every pyramid with the raw store. A trim
        // that empties the error series' level 0 must not restart the
        // count: it carries on from the all-time total.
        let (frames, expected) = error_capture(400, 10);
        let dir = TempDir::new().unwrap();
        let store = recorded(dir.path(), &frames);
        let totals = error_totals(&store);
        let edge = secs(*expected[0].last().unwrap()) + 1.0;
        store.evict_below(edge);
        let key = SignalKey::bus_errors("ea".into());
        with_cache(&store, &key, |c| assert_eq!(c.sample_count(), 0));
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let total = totals[0] as u64;
        assert_eq!(store.bus_error_total("ea"), total);
        let t = frames.last().unwrap().timestamp_ns + S;
        record_errors(&store, &[err_frame(t, "ea")]);
        let served = store.bus_error_windows(&["ea"], f64::MIN, f64::MAX, 0, &TraceStore::new());
        assert_eq!(
            served.series[0],
            vec![SamplePoint {
                t_seconds: secs(t),
                value: totals[0] + 1.0,
            }],
        );
    }

    /// One page of the buses' episodes, merged oldest first as the
    /// Events panel's list merges them.
    #[derive(Debug, Clone, PartialEq)]
    struct EpisodePage {
        count: usize,
        episodes: Vec<(usize, Episode)>,
        complete: bool,
    }

    /// Rows `[offset, offset + limit)` of `buses`' episodes at `gap`,
    /// oldest first, from one serve.
    fn episode_page(
        store: &SignalCacheStore,
        buses: &[&str],
        gap: f64,
        offset: usize,
        limit: usize,
    ) -> EpisodePage {
        store.with_episodes(buses, gap, |lists, complete| {
            let timelines: Vec<&dyn crate::events_page::Timeline> = lists
                .iter()
                .map(|l| l as &dyn crate::events_page::Timeline)
                .collect();
            EpisodePage {
                count: lists.iter().map(|l| l.len()).sum(),
                episodes: crate::events_page::chronological_page(&timelines, offset, limit)
                    .into_iter()
                    .map(|(b, i)| (b, lists[b][i]))
                    .collect(),
                complete,
            }
        })
    }

    /// Every episode of `buses` at `gap`, oldest first, served to
    /// completion in one page.
    fn all_episodes(store: &SignalCacheStore, buses: &[&str], gap: f64) -> EpisodePage {
        loop {
            let page = episode_page(store, buses, gap, 0, usize::MAX);
            if page.complete {
                return page;
            }
        }
    }

    /// `(bus index, first ms, last ms, first n, last n)` per row, for
    /// comparing pages without float noise.
    #[allow(clippy::cast_possible_truncation)]
    fn rows_ms(page: &EpisodePage) -> Vec<(usize, i64, i64, u64, u64)> {
        page.episodes
            .iter()
            .map(|(b, e)| {
                (
                    *b,
                    (e.first_t * 1e3).round() as i64,
                    (e.last_t * 1e3).round() as i64,
                    e.first_n,
                    e.last_n,
                )
            })
            .collect()
    }

    /// A store holding `frames` in order.
    fn trace_of(frames: &[RawTraceFrame]) -> TraceStore {
        let trace = TraceStore::new();
        for f in frames {
            trace.append(f.clone());
        }
        trace
    }

    #[test]
    fn episodes_group_each_bus_at_the_gap_with_their_counts_spans_and_ordinals() {
        const MS: u64 = 1_000_000;
        let mut errors: Vec<(u64, &str)> = Vec::new();
        errors.extend((0..5).map(|i| ((10_000 + 100 * i) * MS, "ea")));
        errors.extend((0..3).map(|i| ((20_000 + i) * MS, "ea")));
        // A silence of exactly the gap splits.
        errors.push((40_000 * MS, "ea"));
        errors.push((45_000 * MS, "ea"));
        errors.extend((0..10).map(|i| ((12_000 + i) * MS, "eb")));
        // A silence just under the gap does not.
        errors.push((30_000 * MS, "eb"));
        errors.push((34_999 * MS, "eb"));
        errors.sort_unstable();
        let frames: Vec<RawTraceFrame> = errors.iter().map(|&(t, b)| err_frame(t, b)).collect();
        let dir = TempDir::new().unwrap();
        let store = recorded(dir.path(), &frames);
        let page = all_episodes(&store, &ERR_BUSES, 5.0);
        assert_eq!(page.count, 6);
        assert_eq!(
            rows_ms(&page),
            vec![
                (0, 10_000, 10_400, 1, 5),
                (1, 12_000, 12_009, 1, 10),
                (0, 20_000, 20_002, 6, 8),
                (1, 30_000, 34_999, 11, 12),
                (0, 40_000, 40_000, 9, 9),
                (0, 45_000, 45_000, 10, 10),
            ],
        );
        let burst = page.episodes[0].1;
        assert_eq!(burst.count(), 5);
        assert!((burst.span() - 0.4).abs() < 1e-9);
        assert!((burst.rate().unwrap() - 12.5).abs() < 1e-6);
        // The id is a real sample: the series' `last_n`th point is at the
        // episode's last time.
        let series = store.bus_error_windows(&["eb"], f64::MIN, f64::MAX, 0, &TraceStore::new());
        let (_, e) = page.episodes[3];
        let sample = series.series[0][usize::try_from(e.last_n).unwrap() - 1];
        assert!((sample.t_seconds - e.last_t).abs() < 1e-12);
    }

    /// Bursts of varied size and spacing on both [`ERR_BUSES`]: some
    /// quiet gaps are under five seconds and some over, so a five-second
    /// gap merges some bursts and not others.
    fn varied_bursts() -> Vec<RawTraceFrame> {
        const MS: u64 = 1_000_000;
        let mut frames = Vec::new();
        let mut t = S;
        for k in 0..300u64 {
            let bus = ERR_BUSES[usize::try_from(k % 2).unwrap()];
            for _ in 0..=(k % 7) {
                frames.push(err_frame(t, bus));
                frames.push(dummy(t + MS, 0, vec![0; 8]));
                t += 10 * MS;
            }
            t += ((k * 37) % 80 + 5) * 100 * MS;
        }
        frames
    }

    #[test]
    fn an_incremental_derivation_matches_a_whole_one() {
        let frames = varied_bursts();
        let whole = {
            let dir = TempDir::new().unwrap();
            rows_ms(&all_episodes(
                &recorded(dir.path(), &frames),
                &ERR_BUSES,
                5.0,
            ))
        };
        // Recorded in three steps, the middle one ending inside a burst:
        // the open episode is extended rather than started again.
        let dir = TempDir::new().unwrap();
        let store = SignalCacheStore::new_unbounded(dir.path());
        let cuts = [0, frames.len() / 3 + 1, 2 * frames.len() / 3, frames.len()];
        for pair in cuts.windows(2) {
            record_errors(&store, &frames[pair[0]..pair[1]]);
            let _ = all_episodes(&store, &ERR_BUSES, 5.0);
        }
        assert_eq!(rows_ms(&all_episodes(&store, &ERR_BUSES, 5.0)), whole);
        assert!(
            whole.len() > 20 && whole.len() < 300,
            "{} episodes",
            whole.len()
        );
    }

    /// The windowed read for a plot: a 50,000-error burst is one
    /// episode; the list it reads is the paged one, unchanged; a window
    /// over more episodes than the budget answers at a doubled gap.
    #[test]
    #[allow(clippy::float_cmp)] // a gap is exact: the asked-for one, doubled
    fn a_plot_window_reads_the_episode_list_at_its_gap_and_fits_the_budget() {
        const MS: u64 = 1_000_000;
        let mut frames = Vec::new();
        // Bus 0: 50,000 errors 0.4 ms apart from 1 s (one 20 s burst).
        for i in 0..50_000u64 {
            frames.push(err_frame(1_000 * MS + i * 400_000, ERR_BUSES[0]));
        }
        // Bus 1: 400 one-second episodes (three errors each), 2 s apart.
        for i in 0..400u64 {
            for k in 0..3u64 {
                frames.push(err_frame(
                    30_000 * MS + i * 2_000 * MS + k * 500 * MS,
                    ERR_BUSES[1],
                ));
            }
        }
        frames.sort_by_key(|f| f.timestamp_ns);
        let dir = TempDir::new().unwrap();
        let store = recorded(dir.path(), &frames);
        let window = |buses: &[&str], from: f64, to: f64, gap: f64, max: usize| loop {
            let w = store.bus_error_episodes_in_window(buses, from, to, gap, max);
            if w.complete {
                return w;
            }
        };

        let burst = window(&ERR_BUSES[..1], 0.0, 25.0, 1.0, 300);
        assert_eq!(burst.episodes.len(), 1);
        assert_eq!(burst.gap_seconds, 1.0);
        assert_eq!(burst.error_count, 50_000);
        let (_, e) = burst.episodes[0];
        assert_eq!((e.first_n, e.last_n), (1, 50_000));

        let many = window(&ERR_BUSES[1..], 0.0, 900.0, 1.0, 300);
        assert!(many.episodes.len() <= 300);
        assert_eq!(many.gap_seconds, 2.0);
        assert_eq!(many.error_count, 1_200);
        // The held list stays at the asked-for gap: paging it still sees
        // all 400.
        assert_eq!(all_episodes(&store, &ERR_BUSES[1..], 1.0).count, 400);
    }

    #[test]
    fn a_gap_change_re_derives_the_episodes() {
        // 50 episodes per bus two seconds apart; a five-second gap sees
        // one episode per bus.
        let (frames, _) = error_capture(2_000, 20);
        let dir = TempDir::new().unwrap();
        let store = recorded(dir.path(), &frames);
        let at_one = all_episodes(&store, &ERR_BUSES, 1.0);
        assert_eq!(at_one.count, 100);
        let at_five = all_episodes(&store, &ERR_BUSES, 5.0);
        assert_eq!(at_five.count, 2);
        for (_, e) in &at_five.episodes {
            assert_eq!(e.count(), 1_000);
        }
        assert_eq!(all_episodes(&store, &ERR_BUSES, 1.0), at_one);
    }

    #[test]
    fn paging_episodes_by_offset_is_stable_and_oldest_first() {
        let dir = TempDir::new().unwrap();
        let store = recorded(dir.path(), &varied_bursts());
        let whole = all_episodes(&store, &ERR_BUSES, 1.0);
        assert!(whole
            .episodes
            .windows(2)
            .all(|w| w[0].1.first_t <= w[1].1.first_t));
        let mut paged = Vec::new();
        let mut offset = 0;
        loop {
            let page = episode_page(&store, &ERR_BUSES, 1.0, offset, 7);
            assert!(page.complete);
            assert_eq!(page.count, whole.count);
            if page.episodes.is_empty() {
                break;
            }
            offset += page.episodes.len();
            paged.extend(page.episodes);
        }
        assert_eq!(paged, whole.episodes);
        // Asking again for the same offset is the same rows.
        let again = episode_page(&store, &ERR_BUSES, 1.0, 13, 7);
        assert_eq!(again.episodes, whole.episodes[13..20]);
    }

    #[test]
    #[allow(clippy::cast_precision_loss)]
    fn ten_thousand_episodes_at_a_one_second_gap_are_all_listed() {
        // Three errors a millisecond apart, then two seconds of quiet,
        // ten thousand times.
        let mut frames = Vec::new();
        let mut t = S;
        for _ in 0..10_000 {
            for _ in 0..3 {
                frames.push(err_frame(t, "ea"));
                t += 1_000_000;
            }
            t += 2 * S;
        }
        let dir = TempDir::new().unwrap();
        let store = recorded(dir.path(), &frames);
        let started = Instant::now();
        let first = episode_page(&store, &["ea"], 1.0, 0, 100);
        let derived_in = started.elapsed();
        assert!(first.complete);
        assert_eq!(first.count, 10_000);
        let span = (t - S) as f64 / 1e9;
        assert!(
            first.count as f64 <= span / 1.0 + 1.0,
            "bounded by time ÷ gap"
        );
        let mut seen = 0u64;
        let mut offset = 0;
        while offset < first.count {
            let page = episode_page(&store, &["ea"], 1.0, offset, 1_000);
            for (_, e) in &page.episodes {
                assert_eq!(e.count(), 3);
                // Oldest first: the kth row from the top ends on the
                // (k + 1)th episode's third error.
                assert_eq!(e.last_n, 3 * (seen + 1));
                seen += 1;
            }
            offset += page.episodes.len();
        }
        assert_eq!(seen, 10_000);
        eprintln!("derived 30 000 errors into 10 000 episodes in {derived_in:?}");
    }

    #[test]
    fn a_restored_series_rebuilds_its_episodes_off_the_serve() {
        // 25 000 errors per bus: more than one derivation step's worth.
        let (frames, _) = error_capture(50_000, 50);
        let root = TempDir::new().unwrap();
        let v = validity("cap", 0);
        let store = recorded(root.path(), &frames);
        let before = all_episodes(&store, &ERR_BUSES, 1.0);
        assert_eq!(before.count, 1_000);
        assert!(store.persist(&v, &no_dbcs(), Harden::All));
        drop(store);

        let reopened = SignalCacheStore::new_chunk_at_a_time(root.path());
        assert_eq!(
            counts(reopened.restore(&v, &no_dbcs(), frames.len())),
            (2, 0, 0)
        );
        let first = episode_page(&reopened, &ERR_BUSES, 1.0, 0, usize::MAX);
        assert!(!first.complete, "the list is rebuilt a step at a time");
        assert!(first.count < before.count, "{} so far", first.count);
        assert_eq!(all_episodes(&reopened, &ERR_BUSES, 1.0), before);
    }

    #[test]
    fn clearing_drops_the_episodes() {
        let (frames, _) = error_capture(2_000, 20);
        let dir = TempDir::new().unwrap();
        let store = recorded(dir.path(), &frames);
        let before = all_episodes(&store, &ERR_BUSES, 1.0);
        assert_eq!(before.count, 100);
        store.clear();
        assert!(store.caches.lock().unwrap().by_key.is_empty());
        assert_eq!(all_episodes(&store, &ERR_BUSES, 1.0).count, 0);
        record_errors(&store, &frames);
        assert_eq!(all_episodes(&store, &ERR_BUSES, 1.0), before);
    }

    #[test]
    fn a_front_trim_drops_the_episodes_that_ended_before_it() {
        let (frames, expected) = error_capture(2_000, 20);
        let dir = TempDir::new().unwrap();
        let store = recorded(dir.path(), &frames);
        let before = all_episodes(&store, &ERR_BUSES, 1.0);
        // Past the tenth episode on each bus.
        let edge = secs(expected[1][10 * 20 - 1]) + 0.5;
        store.evict_below(edge);
        let after = all_episodes(&store, &ERR_BUSES, 1.0);
        assert_eq!(after.count, before.count - 20);
        assert_eq!(
            after.episodes[..],
            before.episodes[before.count - after.count..]
        );
    }
}
