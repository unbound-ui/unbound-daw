use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::model::{ModelError, Project};
use crate::patch::NodeKindId;
use crate::timebase::{
    BeatUnit, BpmMilli, PPQ, RoundingMode, TickDuration, TimeSignature, TimebaseError,
};

pub const DEFAULT_SMF_MAX_BYTES: usize = 16 * 1024 * 1024;
pub const DEFAULT_SMF_MAX_TRACKS: usize = 128;
pub const DEFAULT_SMF_MAX_EVENTS_PER_TRACK: usize = 500_000;

pub(crate) const MICROS_PER_MINUTE_MILLI_BPM: u128 = 60_000_000_000;
pub(crate) const MAX_VLQ_VALUE: u32 = 0x0FFF_FFFF;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SmfFormat {
    Format0,
    #[default]
    Format1,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SmfTrackSplitMode {
    #[default]
    BySmfTrack,
    ByMidiChannel,
    SingleTrack,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UnclosedNotePolicy {
    #[default]
    TrimToTrackEnd,
    DropNote,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SmfImportOptions {
    pub project_name: String,
    pub track_split_mode: SmfTrackSplitMode,
    pub unclosed_note_policy: UnclosedNotePolicy,
    pub rounding_mode: RoundingMode,
    pub default_bpm_milli: BpmMilli,
    pub default_time_signature: TimeSignature,
    pub default_instrument_kind: NodeKindId,
    pub max_bytes: usize,
    pub max_tracks: usize,
    pub max_events_per_track: usize,
}

impl Default for SmfImportOptions {
    fn default() -> Self {
        Self {
            project_name: "Imported MIDI".to_owned(),
            track_split_mode: SmfTrackSplitMode::BySmfTrack,
            unclosed_note_policy: UnclosedNotePolicy::TrimToTrackEnd,
            rounding_mode: RoundingMode::Nearest,
            default_bpm_milli: BpmMilli::new(120_000).expect("120 BPM is within valid range"),
            default_time_signature: TimeSignature::new(4, BeatUnit::Quarter)
                .expect("4/4 is a valid time signature"),
            default_instrument_kind: NodeKindId::new("synth.poly")
                .expect("default instrument kind is non-empty"),
            max_bytes: DEFAULT_SMF_MAX_BYTES,
            max_tracks: DEFAULT_SMF_MAX_TRACKS,
            max_events_per_track: DEFAULT_SMF_MAX_EVENTS_PER_TRACK,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SmfImportWarning {
    ClampedTempoBpm {
        raw_bpm_milli: u64,
        clamped_bpm_milli: u32,
    },
    UnsupportedTimeSignatureDenominator {
        numerator: u8,
        denominator_power: u8,
    },
    MissingEndOfTrack {
        track_index: usize,
    },
    ZeroDurationNoteClamped {
        track_index: usize,
        start_tick: u64,
        pitch: u8,
    },
    UnknownChunkSkipped {
        chunk_id: [u8; 4],
        byte_len: u32,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct SmfImportReport {
    pub format: SmfFormat,
    pub source_ppq: u16,
    pub source_track_count: usize,
    pub imported_track_count: usize,
    pub imported_note_count: usize,
    pub tempo_event_count: usize,
    pub ignored_event_count: usize,
    pub unclosed_notes_fixed: usize,
    pub warnings: Vec<SmfImportWarning>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SmfImportOutput {
    pub project: Project,
    pub report: SmfImportReport,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SmfExportOptions {
    pub format: SmfFormat,
    pub ppq: u16,
    pub include_empty_tracks: bool,
    pub rounding_mode: RoundingMode,
}

impl Default for SmfExportOptions {
    fn default() -> Self {
        Self {
            format: SmfFormat::Format1,
            ppq: PPQ as u16,
            include_empty_tracks: false,
            rounding_mode: RoundingMode::Nearest,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum SmfError {
    #[error("invalid SMF header")]
    InvalidHeader,
    #[error("unsupported SMF format: {0}")]
    UnsupportedFormat(u16),
    #[error("SMF file contains zero tracks")]
    ZeroTracks,
    #[error("invalid SMF time division")]
    InvalidDivision,
    #[error("unsupported SMPTE time division: 0x{0:04X}")]
    UnsupportedSmpteDivision(u16),
    #[error("invalid SMF track chunk header at track {track_index}")]
    InvalidTrackHeader { track_index: usize },
    #[error("unexpected end of SMF data")]
    UnexpectedEof,
    #[error("invalid variable-length quantity")]
    InvalidVlq,
    #[error("missing running status before data byte")]
    MissingRunningStatus,
    #[error("invalid meta event 0x{meta_type:02X}: {message}")]
    InvalidMetaEvent { meta_type: u8, message: String },
    #[error("SMF tempo microseconds per quarter note must be non-zero")]
    ZeroTempo,
    #[error("SMF limit exceeded for {kind}: limit is {limit}")]
    LimitExceeded { kind: &'static str, limit: usize },
    #[error("SMF tick arithmetic overflow")]
    Overflow,
    #[error("invalid export PPQ {0}; expected 1..=32767")]
    InvalidExportPpq(u16),
    #[error(transparent)]
    Model(#[from] ModelError),
    #[error(transparent)]
    Timebase(#[from] TimebaseError),
    #[error("SMF operation is not yet implemented")]
    NotImplemented,
}

#[derive(Debug, Clone)]
pub(crate) struct RawNote {
    pub(crate) track_index: usize,
    pub(crate) channel: u8,
    pub(crate) start_src_tick: u64,
    pub(crate) end_src_tick: u64,
    pub(crate) pitch: u8,
    pub(crate) velocity: u8,
}

pub(crate) struct ParsedTrack {
    pub(crate) name: Option<String>,
    pub(crate) notes: Vec<RawNote>,
}

pub(crate) struct ParseAccumulator {
    pub(crate) tempo_events: Vec<(u64, usize, BpmMilli)>,
    pub(crate) time_sig_events: Vec<(u64, usize, TimeSignature)>,
    pub(crate) tempo_event_count: usize,
    pub(crate) ignored_event_count: usize,
    pub(crate) unclosed_notes_fixed: usize,
    pub(crate) warnings: Vec<SmfImportWarning>,
}

pub(crate) struct ScaledNote {
    pub(crate) start_tick: u64,
    pub(crate) duration: TickDuration,
    pub(crate) pitch: u8,
    pub(crate) velocity: u8,
}

pub(crate) type ExportNoteEvent = (u64, u8, u8, u8, u8);
