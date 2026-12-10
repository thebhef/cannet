//! The per-setting descriptor: the one place a setting's label, help
//! text, control shape, and tags are written down (ADR 0034).
//!
//! [`crate::settings`] owns the *values*; this module owns everything a
//! view needs to render them. It is deliberately host-side, so the
//! descriptor table and the `Settings` struct sit next to each other and
//! a test can prove they name the same keys — which is ADR 0034's "the
//! file lists every knob" promise, mechanically checked. The frontend
//! generates its controls from what [`get_setting_descriptors`] serves;
//! nothing about a setting is hand-written per setting over there.
//!
//! **Nothing here is a second copy of something that already exists.** A
//! descriptor declares only what is genuinely new — the label, the help,
//! the control shape, and the two tag axes. Its scope is read from
//! [`crate::settings::SCOPES`] and its default from
//! [`Settings::default`] when the table is served, so neither can drift
//! from the thing it describes.
//!
//! **Two tag axes, both closed enums.** [`Surface`] says which part of
//! the app a setting governs and drives the default grouping; [`Kind`]
//! says what sort of decision it is. A closed enum rather than free
//! strings because a typo'd tag would silently misfile — or, for
//! [`Kind::Developer`], silently hide — a setting, and the taxonomy is
//! small enough that adding to it is a deliberate act.

use serde::Serialize;

use crate::persisted_json::{scope_of, Scope};
use crate::settings::{
    Settings, CAN_ID_FORMATS, MIN_BUS_ERROR_EPISODE_GAP_S, MIN_INTERVAL_MS, MIN_LOG_ROTATION_BYTES,
    MIN_SCRATCH_CAP_BYTES, MIN_SYSTEM_LOG_RING, SCOPES, SIDECAR_LOG_LEVELS, SYSTEM_LOG_LEVELS,
    THEMES, TIME_DISPLAYS, TRACE_MODES, Y_AXIS_MODES,
};

/// A whole-millisecond interval control: the shape every cadence
/// setting's row takes, with the one enforced floor
/// ([`MIN_INTERVAL_MS`]) rather than a per-row copy of it.
const fn interval_ms() -> Control {
    Control::Int {
        unit: Some("ms"),
        scale: 1,
        min: Some(MIN_INTERVAL_MS),
        unset: None,
    }
}

/// An interval whose `0` means "off" rather than "as fast as
/// possible" — so it carries no floor, and the help text says what zero
/// does.
const fn interval_ms_or_off() -> Control {
    Control::Int {
        unit: Some("ms"),
        scale: 1,
        min: None,
        unset: None,
    }
}

/// A plain count with no floor — a limit of zero is a legitimate
/// "remember nothing".
const fn count() -> Control {
    Control::Int {
        unit: None,
        scale: 1,
        min: None,
        unset: None,
    }
}

/// Which part of the app a setting governs — the tag axis the settings
/// tree groups by. A setting may govern more than one surface.
///
/// [`Surface::ALL`] is the tree order; it is also what proves every
/// variant is reachable from the view.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Surface {
    General,
    Plot,
    Trace,
    Signals,
    Dbc,
    Connection,
    Logging,
    Storage,
}

impl Surface {
    /// Every surface, in the order the settings tree lists them, with
    /// the label the tree shows. Served alongside the descriptors so the
    /// frontend renders the taxonomy rather than restating it.
    const ALL: &'static [(Self, &'static str)] = &[
        (Self::General, "General"),
        (Self::Plot, "Plot"),
        (Self::Trace, "Trace"),
        (Self::Signals, "Signals"),
        (Self::Dbc, "DBC"),
        (Self::Connection, "Connection"),
        (Self::Logging, "Logging"),
        (Self::Storage, "Storage"),
    ];
}

/// What sort of decision a setting is. Exactly one per setting — the
/// field is a single value, not a list, so "exactly one kind tag" is a
/// property of the type rather than something a test has to police.
///
/// The taxonomy is deliberately complete ahead of the settings that will
/// carry it: it has to be settled *before* the store grows, or every
/// field added in the meantime needs a tag retrofitted. So a variant no
/// setting uses yet is the intended state, not dead code — hence the
/// `allow` rather than a shorter enum.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
#[allow(dead_code)]
pub(crate) enum Kind {
    /// The initial value of something the user can also change per view.
    Default,
    /// App-wide policy with no per-view equivalent.
    Behaviour,
    /// A machine-load or internal-cadence knob, exposed so that every
    /// knob lives in `settings.json` rather than because tuning it is
    /// expected. **Hidden in the settings view unless the user opts in**
    /// via `show_developer_settings`.
    Developer,
}

/// The control a setting's row renders. The view generates the widget
/// from this — there is no per-setting UI code — and the one escape
/// hatch is [`Control::Custom`], which names a renderer the view
/// dispatches through a single table.
///
/// A setting is therefore either a generated control or one named
/// renderer. There is no third case.
///
/// Like [`Kind`], this is a vocabulary rather than a set of call sites:
/// the view renders every variant (`settingControls.dom.test.tsx` covers
/// them), and a variant no setting uses yet is what makes adding that
/// setting a one-line change rather than a framework change. Rust cannot
/// see a use that lives on the other side of a serialized contract,
/// hence the `allow`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "lowercase")]
#[allow(dead_code)]
pub(crate) enum Control {
    /// Checkbox over a `bool`.
    Bool,
    /// Select over a fixed set of strings.
    Enum { options: &'static [&'static str] },
    /// Whole-number input. `scale` converts between the stored value and
    /// the displayed one — stored = displayed × `scale` — so a byte
    /// count can be edited in MB without the file's units changing.
    /// `min` is in *stored* units, and is the same constant the host
    /// enforces on ingress. `unset`, when present, is the placeholder
    /// shown for an empty box and marks blank as a legal value (the
    /// field is `Option`al on the host).
    Int {
        unit: Option<&'static str>,
        scale: u64,
        min: Option<u64>,
        unset: Option<&'static str>,
    },
    /// Fractional-number input.
    Number {
        unit: Option<&'static str>,
        min: Option<f64>,
    },
    /// Free-text input.
    Text { placeholder: Option<&'static str> },
    /// Not a labelled input: the view dispatches `renderer` through its
    /// one custom-renderer table.
    Custom { renderer: &'static str },
}

/// What a row in the settings view is *about*.
///
/// Almost every row is a field of `settings.json`. A few are not: ADR
/// 0042 §5 puts the project cache list in the settings view, because that
/// is where a user looks for "reclaim the disk this project is using",
/// and it is a management surface rather than a value anyone types. Such
/// a row is marked here rather than smuggled in as a field that does not
/// exist, so `descriptors_and_settings_name_the_same_keys` still holds
/// over every row that claims to be a field.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Backing {
    /// A field of `settings.json`; `key` names it, and the view shows the
    /// key because the panel teaches the file (ADR 0034).
    Field,
    /// Not a stored value at all: a surface the settings view hosts. It
    /// has no `settings.json` key, so `key` is an id for search and
    /// dispatch, the view does not present it as a field, and there is no
    /// scope, no default, and nothing to reset.
    View,
}

/// Fields of `settings.json` the settings view deliberately lists **no
/// row for**, each paired with where the knob is edited instead.
///
/// [`Backing`] covers the two cases a row can be in. This is the third
/// case, and the one no row can express: a real, serialized setting
/// whose editor lives somewhere else entirely, so a row here could only
/// ever be a pointer at that editor — a second home for one fact, which
/// is exactly what ADR 0018's shortcuts panel already rules out for
/// `keybindings`.
///
/// It is a declaration, not an escape hatch. A field in neither this
/// table nor [`DESCRIPTORS`] still fails
/// `descriptors_and_settings_name_the_same_keys`, so ADR 0034's "the
/// file lists every knob" promise stays mechanically checked — adding a
/// field still forces a deliberate choice, it is just now a choice
/// between two answers rather than one. Naming the other editor is part
/// of the entry, because "there is no row" is only defensible when
/// there is somewhere else to go.
// Read only by the tests that enforce the rule, which is the whole point
// of it: nothing at runtime consults this, because the behaviour it
// describes is the *absence* of a row. It stays in the shipping file
// rather than behind `cfg(test)` so that a reader of the descriptor
// table can see why `keybindings` is missing from it.
#[allow(dead_code)]
const EDITED_ELSEWHERE: &[(&str, &str)] = &[
    (
        "keybindings",
        "the Keyboard Shortcuts panel (ADR 0018), its only editor",
    ),
    (
        "unit_customizations_user",
        "the Unit customizations row, whose per-unit user checkbox is what \
         promotes a mapping into it — one table edits both scopes, so a \
         second row would be a second editor of the same fact",
    ),
    (
        "unit_definitions",
        "the Unit customizations row, whose two-field entry defines a unit \
         and whose per-unit checkboxes say which scope holds it — the \
         composed unit is a row of the same table",
    ),
    (
        "unit_definitions_user",
        "the Unit customizations row, for the same reason its project-scope \
         twin is: one table edits both scopes",
    ),
];

/// One setting's descriptor, as written in [`DESCRIPTORS`]. The scope
/// and the default are *not* here — they are joined in from the places
/// that already own them when the table is served.
struct Spec {
    /// The `settings.json` field name. The view shows it, so the panel
    /// teaches the file (ADR 0034). For a [`Backing::View`] row it is an
    /// id rather than a field name.
    key: &'static str,
    label: &'static str,
    /// One or two sentences: what it does, and what going wrong looks
    /// like. Searched, so a user who cannot name a setting can still
    /// find it.
    help: &'static str,
    surfaces: &'static [Surface],
    kind: Kind,
    control: Control,
    backing: Backing,
}

/// Every setting `settings.json` carries, in tree order within each
/// surface. `descriptors_and_settings_name_the_same_keys` is what keeps
/// this table and [`Settings`] from drifting apart.
const DESCRIPTORS: &[Spec] = &[
    Spec {
        key: "show_developer_settings",
        backing: Backing::Field,
        label: "Show developer settings",
        help: "",
        surfaces: &[Surface::General],
        kind: Kind::Behaviour,
        control: Control::Bool,
    },
    Spec {
        key: "theme",
        backing: Backing::Field,
        label: "Theme",
        help: "Applies immediately. Colors you have picked yourself — a bus \
               color, a signal color, a color-map rule — are stored with the \
               project and render as chosen under any theme.",
        surfaces: &[Surface::General],
        kind: Kind::Behaviour,
        control: Control::Enum { options: THEMES },
    },
    Spec {
        key: "scratch_cap_bytes",
        backing: Backing::Field,
        label: "Cache size cap",
        help: "Drops the oldest history once this project's on-disk cache \
               exceeds this. Minimum 100 MB.",
        surfaces: &[Surface::Storage],
        kind: Kind::Behaviour,
        control: Control::Int {
            unit: Some("MB"),
            scale: 1024 * 1024,
            min: Some(MIN_SCRATCH_CAP_BYTES),
            unset: Some("unbounded"),
        },
    },
    Spec {
        key: "pyramid_retention_bytes",
        backing: Backing::Field,
        label: "Keep unreferenced signal caches",
        help: "Decoded signal caches whose DBC definition has gone are kept this                long in bytes, so reloading the database serves them from disk                instead of decoding the capture again. 0 keeps none.",
        surfaces: &[Surface::Storage],
        kind: Kind::Behaviour,
        control: Control::Int {
            unit: Some("MB"),
            scale: 1024 * 1024,
            min: None,
            unset: None,
        },
    },
    Spec {
        key: "clear_scratch_on_exit",
        backing: Backing::Field,
        label: "Discard session on exit",
        help: "Wipes this project's on-disk cache on a clean close, so the next \
               launch starts empty instead of reloading the prior session.",
        surfaces: &[Surface::Storage],
        kind: Kind::Behaviour,
        control: Control::Bool,
    },
    Spec {
        key: "autosave_on_exit",
        backing: Backing::Field,
        label: "Autosave on exit",
        help: "A dirty close saves silently instead of prompting — only for a project \
               with its own directory. An auto-located or never-saved session still \
               prompts either way; nothing here mints a project file for it.",
        surfaces: &[Surface::General],
        kind: Kind::Behaviour,
        control: Control::Bool,
    },
    Spec {
        key: "project_caches",
        // Not a field of `settings.json`: the cache list is a management
        // surface, and it sits in the settings view because that is where
        // a user looks for it (ADR 0042 §5).
        backing: Backing::View,
        label: "Project caches",
        help: "Nothing is reclaimed automatically, and no action here removes a \
               project directory.",
        surfaces: &[Surface::Storage],
        kind: Kind::Behaviour,
        control: Control::Custom {
            renderer: "project-caches",
        },
    },
    Spec {
        key: "system_log_min_level",
        backing: Backing::Field,
        label: "System log minimum level",
        help: "Filters the panel only — what reaches the log file is its own \
               setting.",
        surfaces: &[Surface::Logging],
        kind: Kind::Behaviour,
        control: Control::Enum {
            options: SYSTEM_LOG_LEVELS,
        },
    },
    Spec {
        key: "log_file_min_level",
        backing: Backing::Field,
        label: "Log file minimum level",
        help: "cannet.log is the file you send with a bug report. A crash \
               record is written whatever this is set to.",
        surfaces: &[Surface::Logging],
        kind: Kind::Behaviour,
        control: Control::Enum {
            options: SYSTEM_LOG_LEVELS,
        },
    },
    Spec {
        key: "sidecar_log_level",
        backing: Backing::Field,
        label: "Sidecar log level",
        help: "",
        surfaces: &[Surface::Logging, Surface::Connection],
        kind: Kind::Behaviour,
        control: Control::Enum {
            options: SIDECAR_LOG_LEVELS,
        },
    },
    Spec {
        key: "reopen_last_project",
        backing: Backing::Field,
        label: "Reopen the last project on launch",
        help: "",
        surfaces: &[Surface::General],
        kind: Kind::Behaviour,
        control: Control::Bool,
    },
    Spec {
        key: "recent_blfs_limit",
        backing: Backing::Field,
        // Label/help renamed to match the toolbar's "Recent captures"
        // (the list now records BLF and MDF imports alike); the key
        // itself is kept as-is — no migration for a rename.
        label: "Recent captures remembered",
        help: "Zero remembers none.",
        surfaces: &[Surface::General],
        kind: Kind::Behaviour,
        control: count(),
    },
    Spec {
        key: "recent_commands_limit",
        backing: Backing::Field,
        label: "Recent commands remembered",
        help: "Zero remembers none.",
        surfaces: &[Surface::General],
        kind: Kind::Behaviour,
        control: count(),
    },
    Spec {
        key: "recent_projects_limit",
        backing: Backing::Field,
        label: "Recent projects remembered",
        help: "Zero remembers none.",
        surfaces: &[Surface::General],
        kind: Kind::Behaviour,
        control: count(),
    },
    Spec {
        key: "solo_page_size",
        backing: Backing::Field,
        label: "Solo groups per page",
        help: "How many of a solo pattern's match groups one page shows.",
        surfaces: &[Surface::Plot],
        kind: Kind::Behaviour,
        control: count(),
    },
    Spec {
        key: "follow_window_ms",
        backing: Backing::Field,
        label: "Default follow-live window",
        help: "Applies until you set a width by zooming, panning or fitting.",
        surfaces: &[Surface::Plot],
        kind: Kind::Developer,
        control: Control::Int {
            unit: Some("s"),
            scale: 1000,
            min: Some(MIN_INTERVAL_MS),
            unset: None,
        },
    },
    Spec {
        key: "trace_mode",
        backing: Backing::Field,
        label: "Default trace view",
        help: "",
        surfaces: &[Surface::Trace],
        kind: Kind::Default,
        control: Control::Enum {
            options: TRACE_MODES,
        },
    },
    Spec {
        key: "trace_auto_scroll",
        backing: Backing::Field,
        label: "Default auto-scroll",
        help: "",
        surfaces: &[Surface::Trace],
        kind: Kind::Default,
        control: Control::Bool,
    },
    Spec {
        key: "bus_error_episode_gap_s",
        backing: Backing::Field,
        label: "Bus-error episode gap",
        help: "How long a bus must be silent before the Events panel starts a new \
               bus-error episode. Shorter splits a fault into more, smaller episodes; \
               longer merges them. At least 1 s, at most 3600 s.",
        surfaces: &[Surface::Trace],
        kind: Kind::Behaviour,
        control: Control::Int {
            unit: Some("s"),
            scale: 1,
            min: Some(MIN_BUS_ERROR_EPISODE_GAP_S),
            unset: None,
        },
    },
    Spec {
        key: "max_error_frames_per_episode",
        backing: Backing::Field,
        label: "Error frames kept per bus-error episode",
        help: "How many error frames of each bus-error episode are kept as trace rows; \
               the rest are only counted in the episode, which starts over once the bus \
               has been free of errors for a second. Applies to live sessions and to \
               imported captures alike. 0 keeps none.",
        surfaces: &[Surface::Trace, Surface::Connection],
        kind: Kind::Behaviour,
        control: Control::Int {
            unit: None,
            scale: 1,
            min: None,
            unset: None,
        },
    },
    Spec {
        key: "plot_y_axis_mode",
        backing: Backing::Field,
        label: "Default y-axis layout",
        help: "",
        surfaces: &[Surface::Plot],
        kind: Kind::Default,
        control: Control::Enum {
            options: Y_AXIS_MODES,
        },
    },
    Spec {
        key: "float_exponential_below",
        backing: Backing::Field,
        label: "Exponential below",
        help: "Values smaller than this read as 1.23457e-4 rather than written out \
               in full. Zero never switches. Zero itself always reads as 0.",
        surfaces: &[Surface::Plot],
        kind: Kind::Behaviour,
        control: Control::Number {
            unit: None,
            min: None,
        },
    },
    Spec {
        key: "float_exponential_from",
        backing: Backing::Field,
        label: "Exponential from",
        help: "Values this large or larger read as 1.23457e+6. The same rule as \
               Exponential below, at the other end.",
        surfaces: &[Surface::Plot],
        kind: Kind::Behaviour,
        control: Control::Number {
            unit: None,
            min: None,
        },
    },
    Spec {
        key: "float_mantissa_decimals",
        backing: Backing::Field,
        label: "Exponential mantissa decimals",
        help: "Digits after the point in exponential form, trailing zeros kept: 5 \
               gives 1.00000e-6, 0 gives 1e-6. At most 20 — a double carries no \
               more.",
        surfaces: &[Surface::Plot],
        kind: Kind::Behaviour,
        control: Control::Int {
            unit: Some("decimals"),
            scale: 1,
            min: None,
            unset: None,
        },
    },
    Spec {
        key: "trace_columns",
        backing: Backing::Field,
        label: "Default trace columns",
        help: "Which columns a new trace or by-ID table shows, in what order, \
               and how wide.",
        surfaces: &[Surface::Trace],
        kind: Kind::Developer,
        control: Control::Custom {
            renderer: "column-defaults",
        },
    },
    Spec {
        key: "signal_columns",
        backing: Backing::Field,
        label: "Default signal columns",
        help: "The same, for the signal table, which has its own columns.",
        surfaces: &[Surface::Signals],
        kind: Kind::Developer,
        control: Control::Custom {
            renderer: "column-defaults",
        },
    },
    Spec {
        key: "can_id_format",
        backing: Backing::Field,
        label: "CAN-ID format",
        help: "The s: / x: prefix stays either way — 11-bit and 29-bit ids \
               overlap as numbers. The transmit and filter editors still take \
               hex.",
        surfaces: &[Surface::Trace],
        kind: Kind::Behaviour,
        control: Control::Enum {
            options: CAN_ID_FORMATS,
        },
    },
    Spec {
        key: "date_time_pattern",
        backing: Backing::Field,
        label: "Date/time pattern",
        help: "A TR35 pattern (yyyy-MM-dd HH:mm:ss default) — every calendar time the \
               app displays renders through it. File names and logs keep their own \
               sortable format regardless.",
        surfaces: &[Surface::General],
        kind: Kind::Behaviour,
        control: Control::Custom {
            renderer: "date-time-pattern",
        },
    },
    Spec {
        key: "time_display",
        backing: Backing::Field,
        label: "Time display",
        help: "calendar shows every timeline view — trace, By-ID, Events, \
               Signals, plots — as calendar time through the date/time pattern \
               instead of elapsed time since the session started; one choice \
               for all views. A capture with no wall-clock start time names no \
               instant, so it stays elapsed. Command palette: Toggle calendar \
               time.",
        surfaces: &[Surface::General],
        kind: Kind::Behaviour,
        control: Control::Enum {
            options: TIME_DISPLAYS,
        },
    },
    Spec {
        key: "dbc_auto_reload",
        backing: Backing::Field,
        label: "Reload a DBC when it changes on disk",
        help: "A DBC that disappears is reported either way.",
        surfaces: &[Surface::Dbc],
        kind: Kind::Developer,
        control: Control::Bool,
    },
    Spec {
        key: "unit_customizations",
        backing: Backing::Field,
        label: "Unit customizations",
        help: "What this project's DBC unit strings mean — one row per \
               unit, carrying the strings that read as it. The common \
               spellings are recognised built in; the project and user \
               checkboxes say where a row's own mappings persist, and \
               the project wins where both scopes map one string.",
        surfaces: &[Surface::Dbc],
        kind: Kind::Behaviour,
        control: Control::Custom {
            renderer: "unit-customizations",
        },
    },
    Spec {
        key: "notice_dwell_ms",
        backing: Backing::Field,
        label: "Status notice dwell",
        help: "Nothing is lost either way: every notice is also in the system \
               log.",
        surfaces: &[Surface::General],
        kind: Kind::Developer,
        control: interval_ms(),
    },
    Spec {
        key: "plot_fetch_interval_ms",
        backing: Backing::Field,
        label: "Plot fetch interval",
        help: "Drawing stays at display rate either way.",
        surfaces: &[Surface::Plot],
        kind: Kind::Developer,
        control: interval_ms(),
    },
    Spec {
        key: "view_refresh_interval_ms",
        backing: Backing::Field,
        label: "View refresh interval",
        help: "Covers the trace, by-id, signal and transmit views.",
        surfaces: &[Surface::General],
        kind: Kind::Developer,
        control: interval_ms(),
    },
    Spec {
        key: "live_update_interval_ms",
        backing: Backing::Field,
        label: "Live update rate",
        help: "The rate readout's smoothing and the live-tail size are tuned \
               against this one number.",
        surfaces: &[Surface::Trace],
        kind: Kind::Developer,
        control: interval_ms(),
    },
    Spec {
        key: "trace_flush_interval_ms",
        backing: Backing::Field,
        label: "Capture flush interval",
        help: "A crash loses at most this much trailing capture.",
        surfaces: &[Surface::Storage],
        kind: Kind::Developer,
        control: interval_ms(),
    },
    Spec {
        key: "logger_scan_file_headers",
        backing: Backing::Field,
        label: "Read logger files for start, end and message count",
        help: "Reading a file reads all of it. In a cloud-synced folder \
               (OneDrive, SharePoint) that downloads files you have \
               offloaded; turn this off there and the logger's file list \
               shows only name, size and modified time.",
        surfaces: &[Surface::Logging],
        kind: Kind::Behaviour,
        control: Control::Bool,
    },
    Spec {
        key: "log_rotation_bytes",
        backing: Backing::Field,
        label: "Log file rotation size",
        help: "One previous generation is kept, so the pair uses about twice \
               this.",
        surfaces: &[Surface::Logging],
        kind: Kind::Developer,
        control: Control::Int {
            unit: Some("MiB"),
            scale: 1024 * 1024,
            min: Some(MIN_LOG_ROTATION_BYTES),
            unset: None,
        },
    },
    Spec {
        key: "system_log_ring_capacity",
        backing: Backing::Field,
        label: "System log depth",
        help: "The System Messages panel can show no more than this.",
        surfaces: &[Surface::Logging],
        kind: Kind::Developer,
        control: Control::Int {
            unit: Some("entries"),
            scale: 1,
            min: Some(MIN_SYSTEM_LOG_RING),
            unset: None,
        },
    },
    Spec {
        key: "system_log_rate_limit",
        backing: Backing::Field,
        label: "System log rate limit",
        help: "Set it to 0 to turn the limiter off — diagnosing a message flood \
               is exactly when you want all of it.",
        surfaces: &[Surface::Logging],
        kind: Kind::Developer,
        control: Control::Int {
            unit: Some("per second"),
            scale: 1,
            min: None,
            unset: None,
        },
    },
    Spec {
        key: "health_sample_interval_ms",
        backing: Backing::Field,
        label: "Health sample interval",
        help: "Each sample walks the whole system process table, so it is not \
               free. Set it to 0 to turn sampling off.",
        surfaces: &[Surface::Logging],
        kind: Kind::Developer,
        control: interval_ms_or_off(),
    },
    Spec {
        key: "servers",
        // Not a field of `settings.json` either: which servers this
        // machine trusts lives in its own per-machine store
        // (ADR 0041), and the list over it is a management surface the
        // settings view hosts — first in Connection, because every
        // other row in the group presumes a server already reachable.
        backing: Backing::View,
        label: "Servers",
        help: "Servers this machine can reach: the ones advertising on this network \
               and the ones whose identity has been accepted here. Accepting a \
               server is a decision for this machine, not for a project.",
        surfaces: &[Surface::Connection],
        kind: Kind::Behaviour,
        control: Control::Custom { renderer: "servers" },
    },
    Spec {
        key: "sidecar_restart_budget",
        backing: Backing::Field,
        label: "Sidecar restart budget",
        help: "Restart sidecar resets the count.",
        surfaces: &[Surface::Connection],
        kind: Kind::Behaviour,
        control: Control::Int {
            unit: Some("attempts"),
            scale: 1,
            min: None,
            unset: None,
        },
    },
    Spec {
        key: "default_server_address",
        backing: Backing::Field,
        label: "Default server address",
        help: "",
        surfaces: &[Surface::Connection],
        kind: Kind::Default,
        control: Control::Text {
            placeholder: Some("host:port"),
        },
    },
    Spec {
        key: "sidecar_dir",
        backing: Backing::Field,
        label: "Sidecar directory",
        help: "Blank uses the bundled sidecar.",
        surfaces: &[Surface::Connection],
        kind: Kind::Developer,
        control: Control::Text {
            placeholder: Some("bundled sidecar"),
        },
    },
    Spec {
        key: "driver_module",
        backing: Backing::Field,
        label: "Driver module",
        help: "Blank uses the bundled python-can driver.",
        surfaces: &[Surface::Connection],
        kind: Kind::Developer,
        control: Control::Text {
            placeholder: Some("cannet_local_sidecar.driver_python_can"),
        },
    },
    Spec {
        key: "reconnect_backoff_ms",
        backing: Backing::Field,
        label: "Reconnect backoff",
        help: "",
        surfaces: &[Surface::Connection],
        kind: Kind::Developer,
        control: interval_ms(),
    },
];

/// One surface, as served: the tag value and the label the tree shows.
#[derive(Debug, Clone, Copy, Serialize)]
pub struct SurfaceInfo {
    id: Surface,
    label: &'static str,
}

/// One setting's descriptor as served to the view: [`Spec`] with the
/// scope and default value joined in from the code that owns them.
#[derive(Debug, Clone, Serialize)]
pub struct SettingDescriptor {
    key: &'static str,
    label: &'static str,
    help: &'static str,
    surfaces: &'static [Surface],
    kind: Kind,
    control: Control,
    /// Whether this row is a `settings.json` field or a surface the view
    /// hosts. See [`Backing`].
    backing: Backing,
    /// From [`crate::settings::SCOPES`] — where a write of this key
    /// lands, and therefore whether a project may override it. `None`
    /// for a [`Backing::View`] row, which stores nothing; for a field it
    /// is always `Some`, which
    /// `every_descriptor_carries_the_scope_the_store_declares` polices.
    scope: Option<Scope>,
    /// From [`Settings::default`], so "differs from its default" is
    /// answerable in the view without the default being written twice.
    default: serde_json::Value,
}

/// The taxonomy and the descriptors, in one answer — a view needs both
/// to render, and they are one static fact.
#[derive(Debug, Clone, Serialize)]
pub struct SettingsSchema {
    surfaces: Vec<SurfaceInfo>,
    settings: Vec<SettingDescriptor>,
}

/// Build the served schema: the surface taxonomy, plus every descriptor
/// with its scope and default joined in.
fn schema() -> SettingsSchema {
    let defaults = serde_json::to_value(Settings::default()).unwrap_or(serde_json::Value::Null);
    SettingsSchema {
        surfaces: Surface::ALL
            .iter()
            .map(|(id, label)| SurfaceInfo { id: *id, label })
            .collect(),
        settings: DESCRIPTORS
            .iter()
            .map(|s| SettingDescriptor {
                key: s.key,
                label: s.label,
                help: s.help,
                surfaces: s.surfaces,
                kind: s.kind,
                control: s.control,
                backing: s.backing,
                scope: scope_of(SCOPES, s.key),
                default: defaults
                    .get(s.key)
                    .cloned()
                    .unwrap_or(serde_json::Value::Null),
            })
            .collect(),
    }
}

/// The settings taxonomy and every setting's descriptor. The view
/// renders from this instead of carrying its own copy of the schema.
#[tauri::command]
#[must_use]
pub fn get_setting_descriptors() -> SettingsSchema {
    schema()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn served() -> SettingsSchema {
        schema()
    }

    #[test]
    fn every_setting_has_at_least_one_surface_tag() {
        // Exactly-one-kind is a property of the type (`kind` is one
        // value, not a list); at-least-one-surface is not, so it is
        // policed here. A setting with no surface would be reachable
        // only by search.
        for s in DESCRIPTORS {
            assert!(
                !s.surfaces.is_empty(),
                "setting `{}` declares no surface tag",
                s.key
            );
        }
    }

    /// The keys `Settings` actually serializes — what a field-backed
    /// descriptor must name one of, and what must each have one.
    fn settings_keys() -> serde_json::Map<String, serde_json::Value> {
        let serde_json::Value::Object(fields) = serde_json::to_value(Settings::default()).unwrap()
        else {
            panic!("settings must serialize to a JSON object");
        };
        fields
    }

    #[test]
    fn descriptors_and_settings_name_the_same_keys() {
        // ADR 0034's "the file lists every knob", mechanically checked:
        // a field added to `Settings` and accounted for nowhere fails
        // here, and so does a descriptor for a field that no longer
        // exists. A field may be accounted for in one of two ways — a
        // panel row, or a declaration that it is edited elsewhere — and
        // both are a deliberate table entry.
        let fields = settings_keys();
        for key in fields.keys() {
            assert!(
                DESCRIPTORS
                    .iter()
                    .any(|s| s.key == key && s.backing == Backing::Field)
                    || EDITED_ELSEWHERE.iter().any(|(k, _)| k == key),
                "settings key `{key}` has neither a descriptor nor a declared editor"
            );
        }
        for s in DESCRIPTORS.iter().filter(|s| s.backing == Backing::Field) {
            assert!(
                fields.contains_key(s.key),
                "descriptor names a stale key `{}`",
                s.key
            );
        }
    }

    #[test]
    fn a_field_edited_elsewhere_is_a_real_key_with_no_row() {
        // The bound on the second answer, and what stops it becoming a
        // way to quiet the test above: an entry must name a field that
        // actually exists, must not also have a row (which would make
        // the panel the second editor the entry exists to avoid), and
        // must say where the knob *is* edited.
        let fields = settings_keys();
        for (key, home) in EDITED_ELSEWHERE {
            assert!(
                fields.contains_key(*key),
                "`{key}` is edited elsewhere but is not a settings key"
            );
            assert!(
                !DESCRIPTORS.iter().any(|s| s.key == *key),
                "`{key}` is edited elsewhere and yet has a panel row"
            );
            assert!(!home.is_empty(), "`{key}` does not say where it is edited");
        }
    }

    #[test]
    fn keybindings_are_edited_elsewhere_rather_than_shown_as_a_row() {
        // The worked example, and the one this table exists for.
        // Keyboard shortcuts have their own view (ADR 0018), so a row
        // here could only be a pointer at it — a second home for one
        // fact. `keybindings` is still a field of `settings.json`, and
        // still hand-editable; it just is not a settings-panel row.
        assert!(EDITED_ELSEWHERE.iter().any(|(k, _)| *k == "keybindings"));
        assert!(!DESCRIPTORS.iter().any(|s| s.key == "keybindings"));
    }

    #[test]
    fn a_view_row_stores_nothing_and_is_a_custom_renderer() {
        // The other half of the key-set rule: a row that opts out of
        // being a field must be a surface the view hosts, not a way to
        // smuggle a generated control over a key nothing stores. And it
        // must not shadow a real setting — that setting would lose its
        // editor while still passing the key-set test above.
        let fields = settings_keys();
        for s in DESCRIPTORS.iter().filter(|s| s.backing == Backing::View) {
            assert!(
                matches!(s.control, Control::Custom { .. }),
                "view row `{}` declares a generated control",
                s.key
            );
            assert!(
                !fields.contains_key(s.key),
                "view row `{}` shadows a real settings key",
                s.key
            );
        }
    }

    #[test]
    fn the_project_cache_list_is_a_view_row_naming_its_renderer() {
        // ADR 0042 §5's cache management surface, as the settings view's
        // worked example of a custom renderer.
        let caches = DESCRIPTORS
            .iter()
            .find(|s| s.key == "project_caches")
            .expect("the cache list has a descriptor");
        assert_eq!(caches.backing, Backing::View);
        assert_eq!(
            caches.control,
            Control::Custom {
                renderer: "project-caches"
            }
        );
        assert_eq!(caches.surfaces, &[Surface::Storage]);
    }

    #[test]
    fn the_server_list_is_a_view_row_naming_its_renderer() {
        // ADR 0041's trust surface: the same custom-renderer shape as
        // the cache list, filed under Connection. It is a section of
        // the settings view, not a panel of its own, so the descriptor
        // is what puts it on screen at all.
        let servers = DESCRIPTORS
            .iter()
            .find(|s| s.key == "servers")
            .expect("the server list has a descriptor");
        assert_eq!(servers.backing, Backing::View);
        assert_eq!(
            servers.control,
            Control::Custom {
                renderer: "servers"
            }
        );
        assert_eq!(servers.surfaces, &[Surface::Connection]);
    }

    #[test]
    fn every_descriptor_carries_the_scope_the_store_declares() {
        // The descriptor reads `settings::SCOPES` rather than keeping a
        // second copy, so a served scope that disagreed with the write
        // routing would be a bug in this join, not a drifted duplicate.
        // A view row stores nothing, so it has no scope to declare.
        for d in &served().settings {
            assert_eq!(
                d.scope,
                scope_of(SCOPES, d.key),
                "descriptor for `{}` lost its scope",
                d.key
            );
            match d.backing {
                Backing::Field => assert!(d.scope.is_some(), "`{}` declares no scope", d.key),
                Backing::View => assert!(d.scope.is_none(), "`{}` stores nothing", d.key),
            }
        }
    }

    #[test]
    fn every_descriptor_carries_the_default_the_struct_defines() {
        // The other join: the view answers "differs from its default"
        // from this, so it must be the struct's default and not a
        // transcription of it. A view row has no stored value and so no
        // default; it serves `null`, and the view shows it no reset.
        let defaults = serde_json::to_value(Settings::default()).unwrap();
        for d in &served().settings {
            match d.backing {
                Backing::Field => assert_eq!(
                    Some(&d.default),
                    defaults.get(d.key),
                    "descriptor for `{}` carries a stale default",
                    d.key
                ),
                Backing::View => assert_eq!(
                    d.default,
                    serde_json::Value::Null,
                    "`{}` stores nothing, so it has no default",
                    d.key
                ),
            }
        }
    }

    /// `Settings::default()` with one key overwritten, by its
    /// *serialized* name — the only handle a table-driven test has on a
    /// field it does not name in Rust.
    fn settings_with(key: &str, value: u64) -> Settings {
        let mut doc = serde_json::to_value(Settings::default()).unwrap();
        doc[key] = serde_json::json!(value);
        serde_json::from_value(doc).expect("a numeric key takes a number")
    }

    fn value_of(settings: &Settings, key: &str) -> serde_json::Value {
        serde_json::to_value(settings).unwrap()[key].clone()
    }

    #[test]
    fn every_published_minimum_is_the_one_validate_enforces() {
        // The general form of the cap-minimum rule below: whatever a
        // control publishes as its floor, the host must accept that
        // value and refuse the one under it — reporting the field by
        // name and resolving it to its default. A descriptor that
        // published a bound nobody enforced would let the view accept a
        // value the store then silently ignored.
        let defaults = Settings::default();
        for spec in DESCRIPTORS {
            let Control::Int { min: Some(min), .. } = spec.control else {
                continue;
            };
            assert!(min > 0, "`{}` publishes a floor of zero", spec.key);

            let (_, complaints) = crate::settings::validate(settings_with(spec.key, min));
            assert!(
                !complaints.iter().any(|c| c.contains(spec.key)),
                "`{}` refuses its own published minimum: {complaints:?}",
                spec.key
            );

            let (accepted, complaints) =
                crate::settings::validate(settings_with(spec.key, min - 1));
            assert!(
                complaints.iter().any(|c| c.contains(spec.key)),
                "`{}` accepts a value below its published minimum",
                spec.key
            );
            assert_eq!(
                value_of(&accepted, spec.key),
                value_of(&defaults, spec.key),
                "a refused `{}` must resolve to its default",
                spec.key
            );
        }
    }

    #[test]
    fn the_published_cap_minimum_is_the_one_validate_enforces() {
        // The frontend renders the descriptor's `min` rather than its
        // own copy of the limit, so the published bound and the enforced
        // one must be the same number.
        let cap = DESCRIPTORS
            .iter()
            .find(|s| s.key == "scratch_cap_bytes")
            .expect("the cap has a descriptor");
        let Control::Int { min, .. } = cap.control else {
            panic!("the cap is a whole-number control");
        };
        assert_eq!(min, Some(crate::settings::MIN_SCRATCH_CAP_BYTES));
    }

    /// `Settings::default()` with one string key overwritten, by its
    /// *serialized* name — [`settings_with`]'s counterpart for the
    /// fixed-option fields.
    fn settings_with_text(key: &str, value: &str) -> Settings {
        let mut doc = serde_json::to_value(Settings::default()).unwrap();
        doc[key] = serde_json::json!(value);
        serde_json::from_value(doc).expect("a string key takes a string")
    }

    #[test]
    fn every_published_option_set_is_the_one_validate_accepts() {
        // The `Control::Enum` counterpart of
        // `every_published_minimum_is_the_one_validate_enforces`: the
        // view offers exactly what the host accepts. A descriptor that
        // published an option the store refuses would let a user pick a
        // value that silently reverted; one that omitted an option the
        // store accepts would hide a legal value.
        let defaults = Settings::default();
        for spec in DESCRIPTORS {
            let Control::Enum { options } = spec.control else {
                continue;
            };
            assert!(!options.is_empty(), "`{}` publishes no options", spec.key);
            for option in options {
                let (_, complaints) =
                    crate::settings::validate(settings_with_text(spec.key, option));
                assert!(
                    !complaints.iter().any(|c| c.contains(spec.key)),
                    "`{}` refuses its own published option `{option}`: {complaints:?}",
                    spec.key
                );
            }
            let (accepted, complaints) =
                crate::settings::validate(settings_with_text(spec.key, "not-an-option"));
            assert!(
                complaints.iter().any(|c| c.contains(spec.key)),
                "`{}` accepts a value it does not publish",
                spec.key
            );
            assert_eq!(
                value_of(&accepted, spec.key),
                value_of(&defaults, spec.key),
                "a refused `{}` must resolve to its default",
                spec.key
            );
        }
    }

    #[test]
    fn the_sidecar_log_levels_are_pythons_ladder_not_ours() {
        // The one place the two ladders differ is the third rung —
        // Python's `warning` against our `warn` — and the host passes
        // the value through verbatim, so publishing our spelling would
        // make the sidecar exit at startup on a value the view offered.
        let level = DESCRIPTORS
            .iter()
            .find(|s| s.key == "sidecar_log_level")
            .expect("the sidecar level has a descriptor");
        let Control::Enum { options } = level.control else {
            panic!("the sidecar level is a fixed-option control");
        };
        assert_eq!(options, SIDECAR_LOG_LEVELS);
        assert!(options.contains(&"warning"), "{options:?}");
        assert_ne!(options, SYSTEM_LOG_LEVELS);
    }

    #[test]
    fn the_published_log_levels_are_the_ones_validate_accepts() {
        // Same anti-drift rule as the cap minimum: the view offers what
        // the host accepts, from the host's own list, not a second copy.
        let level = DESCRIPTORS
            .iter()
            .find(|s| s.key == "system_log_min_level")
            .expect("the level has a descriptor");
        let Control::Enum { options } = level.control else {
            panic!("the level is a fixed-option control");
        };
        assert_eq!(options, SYSTEM_LOG_LEVELS);
    }

    #[test]
    fn the_developer_toggle_is_an_ordinary_setting() {
        // It reveals the developer knobs, so it must not itself be one
        // — a toggle you can only see once you've flipped it is
        // unreachable.
        let toggle = DESCRIPTORS
            .iter()
            .find(|s| s.key == "show_developer_settings")
            .expect("the toggle has a descriptor");
        assert_ne!(toggle.kind, Kind::Developer);
    }

    #[test]
    fn the_served_taxonomy_lists_every_surface_in_tree_order() {
        let schema = served();
        assert_eq!(schema.surfaces.len(), Surface::ALL.len());
        assert_eq!(schema.surfaces[0].id, Surface::General);
        for d in &schema.settings {
            for surface in d.surfaces {
                assert!(
                    schema.surfaces.iter().any(|s| s.id == *surface),
                    "`{}` is tagged with a surface the taxonomy omits",
                    d.key
                );
            }
        }
    }
}
