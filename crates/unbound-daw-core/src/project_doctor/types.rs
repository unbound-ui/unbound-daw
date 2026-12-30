use std::collections::BTreeMap;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::model::Project;
use crate::patch::{
    NodeKindId, NodeSpec, PortDirection, PortKind, PortName, PortSpec, StaticNodeRegistry,
};
use crate::persistence::PersistError;

pub const QUARANTINE_DIR_NAME: &str = ".quarantine";
pub const BYPASS_PLACEHOLDER_NODE_KIND: &str = "doctor.bypass_placeholder";
pub const BYPASS_PLACEHOLDER_METADATA_KEY: &str = "doctor_bypass_placeholder";

pub fn bypass_placeholder_node_spec() -> NodeSpec {
    NodeSpec {
        kind: NodeKindId::new(BYPASS_PLACEHOLDER_NODE_KIND)
            .unwrap_or_else(|_| unreachable!("constant node kind is non-empty")),
        ports: vec![
            PortSpec {
                name: PortName::new("in")
                    .unwrap_or_else(|_| unreachable!("constant port name is non-empty")),
                kind: PortKind::Audio,
                direction: PortDirection::Input,
            },
            PortSpec {
                name: PortName::new("out")
                    .unwrap_or_else(|_| unreachable!("constant port name is non-empty")),
                kind: PortKind::Audio,
                direction: PortDirection::Output,
            },
        ],
        params: BTreeMap::new(),
    }
}

pub fn register_bypass_placeholder(registry: &mut StaticNodeRegistry) {
    registry.register(bypass_placeholder_node_spec());
}

#[derive(Debug, Error)]
pub enum ProjectDoctorError {
    #[error("i/o error at '{}': {source}", path.display())]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error(
        "quarantine SHA-256 verification failed for '{}': expected {expected_sha256}, got {actual_sha256}",
        path.display()
    )]
    QuarantineHashMismatch {
        path: PathBuf,
        expected_sha256: String,
        actual_sha256: String,
    },
    #[error("unrecoverable JSON container: {reason}")]
    UnrecoverableJson { reason: String },
    #[error("no valid fallback node kind available in registry to salvage patch graph")]
    NoFallbackNodeKind,
    #[error("repaired project failed validation: {reason}")]
    ValidationFailed { reason: String },
    #[error(transparent)]
    Persist(#[from] PersistError),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DiagnosticLevel {
    L1EncodingContainer,
    L2ReferentialIntegrity,
    L3DomainValuesAndNodes,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DiagnosticSeverity {
    Info,
    Warning,
    Error,
    Critical,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FaultCode {
    Utf8BomPresent,
    TrailingGarbageBytes,
    TruncatedJson,
    NonFiniteJsonToken,
    MissingSchemaVersion,
    UnsupportedSchemaVersion,
    MalformedEnvelope,
    MalformedProjectField,
    DanglingAudioAssetRef,
    DanglingGroupBusRef,
    DanglingBusTarget,
    BusRoutingCycle,
    InvalidGroupBusMeta,
    PatchMissingOutputNode,
    PatchDanglingEdge,
    PatchInvalidEdgePort,
    PatchRoutingCycle,
    DanglingAutomationTarget,
    DuplicateEnabledAutomationLane,
    DanglingModulatorRef,
    DanglingModulationRoute,
    EntityIdMismatch,
    OverlappingClips,
    NoteOutOfClipBounds,
    IdAllocatorOutOfSync,
    CorruptedTrackEntry,
    NonFiniteFloat,
    OutOfRangeGainDb,
    OutOfRangePan,
    OutOfRangeColorIndex,
    InvalidMidiPitch,
    InvalidMidiVelocity,
    InvalidRecordArmChannel,
    InvalidBpmMilli,
    InvalidTimeSignature,
    InvalidTempoMap,
    InvalidLoopRegion,
    InvalidAudioAssetMeta,
    InvalidAudioClipBounds,
    OutOfRangeAutomationValue,
    OutOfRangeAutomationTension,
    InvalidModulatorParam,
    OutOfRangeModulationDepth,
    UnknownNodeKind,
    InvalidNodeParam,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RepairAction {
    StrippedBom,
    TrimmedTrailingBytes,
    ClosedTruncatedJson,
    NormalizedSchemaVersion,
    Clamped,
    ReplacedWithDefault,
    PrunedDanglingRef,
    ResetToMaster,
    BrokeRoutingCycle,
    DisabledDuplicateLane,
    NormalizedEntityId,
    RecomputedAllocator,
    DowngradedToBypassPlaceholder,
    PrunedInvalidEntry,
    SalvagedFromAutosave,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiagnosticFinding {
    pub level: DiagnosticLevel,
    pub severity: DiagnosticSeverity,
    pub code: FaultCode,
    pub json_path: String,
    pub original_value: Option<String>,
    pub repaired_value: Option<String>,
    pub action: RepairAction,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SalvageStats {
    pub tracks_total: usize,
    pub tracks_salvaged: usize,
    pub clips_total: usize,
    pub clips_salvaged: usize,
    pub notes_total: usize,
    pub notes_salvaged: usize,
    pub audio_clips_total: usize,
    pub audio_clips_salvaged: usize,
    pub salvage_ratio: f64,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SalvageCounts {
    pub tracks: usize,
    pub clips: usize,
    pub notes: usize,
    pub audio_clips: usize,
}

impl SalvageStats {
    pub fn from_counts(total: SalvageCounts, salvaged: SalvageCounts) -> Self {
        let total_items = total.tracks + total.clips + total.notes + total.audio_clips;
        let salvaged_items =
            salvaged.tracks + salvaged.clips + salvaged.notes + salvaged.audio_clips;
        let salvage_ratio = if total_items == 0 {
            1.0
        } else {
            (salvaged_items as f64 / total_items as f64).clamp(0.0, 1.0)
        };
        Self {
            tracks_total: total.tracks,
            tracks_salvaged: salvaged.tracks,
            clips_total: total.clips,
            clips_salvaged: salvaged.clips,
            notes_total: total.notes,
            notes_salvaged: salvaged.notes,
            audio_clips_total: total.audio_clips,
            audio_clips_salvaged: salvaged.audio_clips,
            salvage_ratio,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuarantineRecord {
    pub original_path: PathBuf,
    pub quarantine_path: PathBuf,
    pub byte_len: u64,
    pub sha256_hex: String,
    pub created_at_unix_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProjectRepairReport {
    pub original_sha256: String,
    pub repaired_sha256: Option<String>,
    pub was_corrupted: bool,
    pub repaired: bool,
    pub findings: Vec<DiagnosticFinding>,
    pub stats: SalvageStats,
    pub quarantine: Option<QuarantineRecord>,
}

impl ProjectRepairReport {
    pub fn to_summary_text(&self) -> String {
        let mut out = String::new();
        out.push_str(&format!(
            "corrupted={} repaired={} findings={} salvage_ratio={:.2}%\n",
            self.was_corrupted,
            self.repaired,
            self.findings.len(),
            self.stats.salvage_ratio * 100.0
        ));
        if let Some(quarantine) = &self.quarantine {
            out.push_str(&format!(
                "quarantine={} sha256={}\n",
                quarantine.quarantine_path.display(),
                quarantine.sha256_hex
            ));
        }
        for finding in &self.findings {
            out.push_str(&format!(
                "- [{:?}/{:?}] {} @ {} -> {:?}: {}\n",
                finding.level,
                finding.severity,
                serde_json::to_string(&finding.code).unwrap_or_default(),
                finding.json_path,
                finding.action,
                finding.message
            ));
        }
        out
    }
}

#[derive(Debug, Clone, Default)]
pub struct RepairOptions {
    pub fallback_node_kind: Option<NodeKindId>,
    pub now_unix_ms: Option<u64>,
    pub write_repaired_file: bool,
}

impl RepairOptions {
    pub fn with_write() -> Self {
        Self {
            fallback_node_kind: None,
            now_unix_ms: None,
            write_repaired_file: true,
        }
    }
}

#[derive(Debug, Clone)]
pub struct RepairOutput {
    pub project: Project,
    pub repaired_json: String,
    pub report: ProjectRepairReport,
}

#[derive(Debug, Clone)]
pub struct FileRepairOutput {
    pub project: Project,
    pub repaired_json: String,
    pub quarantine: QuarantineRecord,
    pub report: ProjectRepairReport,
}
