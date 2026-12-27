use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use thiserror::Error;
use unbound_daw_audio::AudioError;
use unbound_daw_core::audio_to_patch::{
    AudioToPatchPreviewMode, AudioToPatchSessionSnapshot, ReferenceAudioMeta,
};
use unbound_daw_core::autosave::{AutosaveSlotEntry, RecoveryAction, RecoveryCandidate};
use unbound_daw_core::bus::{Actor, BusError, Command, Transaction};
use unbound_daw_core::diff::{DetailedProjectDiff, DiffOverlaySnapshot};
use unbound_daw_core::id::{PatchNodeId, TrackId};
use unbound_daw_core::model::Project;
use unbound_daw_core::preview::PreviewSlot;
use unbound_daw_core::timebase::PPQ;
use unbound_daw_dsp::{
    AcousticReport, DetailedAcousticReport, DspError, DspNodeDescriptor, RenderSeed,
};
use unbound_daw_mcp::McpError;

use crate::views::meters::WorkspaceTelemetry;

pub const LOOP_LENGTH_BARS: u64 = 4;
pub const LOOP_LENGTH_TICKS: u64 = LOOP_LENGTH_BARS * 4 * PPQ;
pub const DEFAULT_SAMPLE_RATE_HZ: u32 = 48_000;
pub const DEFAULT_BPM_MILLI: u32 = 120_000;
pub const EXPORT_DURATION_SECS: f64 = 2.0;
pub const DEFAULT_RENDER_SEED: RenderSeed = RenderSeed::new(0xDA00_2026_0001);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TransportState {
    Stopped,
    Playing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EngineStatus {
    Ready,
    Offline,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, Default)]
pub struct MeterLevels {
    pub left_peak: f32,
    pub right_peak: f32,
    pub left_rms: f32,
    pub right_rms: f32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExportState {
    Idle,
    Completed { path: PathBuf, bytes: u64 },
    Failed { message: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SynthParamKey {
    CutoffHz,
    Resonance,
    AttackMs,
    DecayMs,
    Sustain,
    ReleaseMs,
}

impl SynthParamKey {
    pub const fn as_param_key(self) -> &'static str {
        match self {
            Self::CutoffHz => "cutoff_hz",
            Self::Resonance => "resonance",
            Self::AttackMs => "attack_ms",
            Self::DecayMs => "decay_ms",
            Self::Sustain => "sustain",
            Self::ReleaseMs => "release_ms",
        }
    }

    pub const fn dsp_param_key(self) -> &'static str {
        match self {
            Self::CutoffHz => "cutoff_hz",
            Self::Resonance => "q",
            Self::AttackMs => "attack_ms",
            Self::DecayMs => "decay_ms",
            Self::Sustain => "sustain",
            Self::ReleaseMs => "release_ms",
        }
    }

    pub const fn is_filter_param(self) -> bool {
        matches!(self, Self::CutoffHz | Self::Resonance)
    }

    pub const fn range(self) -> (f64, f64) {
        match self {
            Self::CutoffHz => (120.0, 12_000.0),
            Self::Resonance => (0.1, 0.95),
            Self::AttackMs => (1.0, 500.0),
            Self::DecayMs => (10.0, 1_500.0),
            Self::Sustain => (0.05, 1.0),
            Self::ReleaseMs => (10.0, 2_000.0),
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim() {
            "cutoff_hz" => Some(Self::CutoffHz),
            "resonance" | "q" => Some(Self::Resonance),
            "attack_ms" => Some(Self::AttackMs),
            "decay_ms" => Some(Self::DecayMs),
            "sustain" => Some(Self::Sustain),
            "release_ms" => Some(Self::ReleaseMs),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SynthParamsSnapshot {
    pub cutoff_hz: f64,
    pub resonance: f64,
    pub attack_ms: f64,
    pub decay_ms: f64,
    pub sustain: f64,
    pub release_ms: f64,
}

impl Default for SynthParamsSnapshot {
    fn default() -> Self {
        Self {
            cutoff_hz: 2_400.0,
            resonance: 0.35,
            attack_ms: 12.0,
            decay_ms: 180.0,
            sustain: 0.72,
            release_ms: 240.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NotePreview {
    pub start_tick: u64,
    pub duration_ticks: u64,
    pub pitch: u8,
    pub velocity: u8,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TrackSummary {
    pub id: u64,
    pub name: String,
    pub gain_db: f64,
    pub pan: f64,
    pub mute: bool,
    pub solo: bool,
    pub notes: Vec<NotePreview>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EngineSnapshot {
    pub project_name: String,
    pub project_revision: u64,
    pub transport: TransportState,
    pub loop_enabled: bool,
    pub bpm_milli: u32,
    pub playhead_tick: u64,
    pub bar: u32,
    pub beat: u8,
    pub tick_in_beat: u16,
    pub sample_rate_hz: u32,
    pub meters: MeterLevels,
    pub can_undo: bool,
    pub can_redo: bool,
    pub undo_depth: usize,
    pub redo_depth: usize,
    pub status: EngineStatus,
    pub active_track_index: usize,
    pub tracks: Vec<TrackSummary>,
    pub synth_params: SynthParamsSnapshot,
    pub export_state: ExportState,
    pub last_actor: Option<String>,
}

impl EngineSnapshot {
    pub fn bpm(&self) -> f32 {
        self.bpm_milli as f32 / 1_000.0
    }

    pub fn formatted_position(&self) -> String {
        format!("{:02}:{:02}:{:03}", self.bar, self.beat, self.tick_in_beat)
    }

    pub fn active_track(&self) -> Option<&TrackSummary> {
        self.tracks.get(self.active_track_index)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct CollabStatusSummary {
    pub preview_active: bool,
    pub active_slot: Option<PreviewSlot>,
    pub pending_changes: usize,
    pub base_revision: Option<u64>,
    pub diff_summary_text: String,
    pub last_detailed_diff: Option<DetailedProjectDiff>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum UiEngineCommand {
    Play,
    Stop,
    TogglePlay,
    SeekTick(u64),
    SetLoop(bool),
    ToggleLoop,
    SetBpmMilli {
        bpm_milli: u32,
        actor: Actor,
    },
    SelectTrack(usize),
    SetTrackGainDb {
        track_index: usize,
        gain_db: f64,
        actor: Actor,
    },
    SetTrackPan {
        track_index: usize,
        pan: f64,
        actor: Actor,
    },
    ToggleTrackMute {
        track_index: usize,
        actor: Actor,
    },
    ToggleTrackSolo {
        track_index: usize,
        actor: Actor,
    },
    SetSynthParam {
        key: SynthParamKey,
        value: f64,
        actor: Actor,
    },
    SetNodeFloatParam {
        track_id: TrackId,
        node_id: PatchNodeId,
        param_key: String,
        value: f64,
        actor: Actor,
    },
    SetNodeBypass {
        track_id: TrackId,
        node_id: PatchNodeId,
        bypass: bool,
        actor: Actor,
    },
    LiveNoteOn {
        track_index: usize,
        pitch: u8,
        velocity: u8,
    },
    LiveNoteOff {
        track_index: usize,
        pitch: u8,
    },
    Undo,
    Redo,
    ExportWav {
        output_dir: PathBuf,
        file_name: String,
    },
    SetOffline(bool),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SmfExportResult {
    pub path: PathBuf,
    pub bytes: u64,
    pub track_count: usize,
    pub note_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SmfImportResult {
    pub path: PathBuf,
    pub project_name: String,
    pub track_count: usize,
    pub note_count: usize,
    pub warning_count: usize,
}

#[derive(Debug, Error)]
pub enum BridgeError {
    #[error("状态总线错误：{0}")]
    Bus(#[from] BusError),
    #[error("音频引擎错误：{0}")]
    Audio(#[from] AudioError),
    #[error("渲染内核错误：{0}")]
    Dsp(#[from] DspError),
    #[error("协同会话错误：{0}")]
    Collab(#[from] McpError),
    #[error("无效参数：{0}")]
    InvalidParam(String),
    #[error("导出音频失败：{0}")]
    ExportIo(String),
    #[error("轨道索引越界：{0}")]
    TrackIndexOutOfRange(usize),
}

pub trait UiEngineBridge: Send {
    fn snapshot(&self) -> EngineSnapshot;
    fn dispatch(&mut self, command: UiEngineCommand) -> Result<EngineSnapshot, BridgeError>;
    fn poll(&mut self, dt_secs: f32) -> EngineSnapshot;

    fn active_project(&self) -> Arc<Project>;
    fn workspace_telemetry(&self) -> WorkspaceTelemetry;
    fn dispatch_transaction(&mut self, tx: Transaction) -> Result<EngineSnapshot, BridgeError>;
    fn collab_status(&self) -> CollabStatusSummary;
    fn diff_overlay_snapshot(&self) -> Option<DiffOverlaySnapshot>;
    fn collab_begin_preview(
        &mut self,
        label: &str,
        commands: Vec<Command>,
    ) -> Result<CollabStatusSummary, BridgeError>;
    fn collab_switch_preview_slot(
        &mut self,
        slot: PreviewSlot,
    ) -> Result<CollabStatusSummary, BridgeError>;
    fn collab_commit_preview(&mut self) -> Result<CollabStatusSummary, BridgeError>;
    fn collab_discard_preview(&mut self) -> Result<CollabStatusSummary, BridgeError>;
    fn collab_rollback_to_revision(
        &mut self,
        target_revision: u64,
    ) -> Result<CollabStatusSummary, BridgeError>;
    fn last_export_report(&self) -> Option<AcousticReport>;
    fn last_detailed_export_report(&self) -> Option<DetailedAcousticReport>;
    fn active_track_node_descriptors(&self) -> Vec<(PatchNodeId, String, bool, DspNodeDescriptor)>;

    fn export_smf(
        &mut self,
        _output_dir: &Path,
        _file_name: &str,
    ) -> Result<SmfExportResult, BridgeError> {
        Err(BridgeError::InvalidParam(
            "当前桥接未启用标准 MIDI 导出".to_string(),
        ))
    }

    fn import_smf(&mut self, _path: &Path) -> Result<SmfImportResult, BridgeError> {
        Err(BridgeError::InvalidParam(
            "当前桥接未启用标准 MIDI 导入".to_string(),
        ))
    }

    fn autosave_dir(&self) -> PathBuf {
        std::env::temp_dir().join("unbound-daw-autosave")
    }

    fn set_autosave_dir(&mut self, _dir: PathBuf) {}

    fn write_autosave_snapshot(&mut self) -> Result<AutosaveSlotEntry, BridgeError> {
        Err(BridgeError::InvalidParam(
            "当前桥接未启用自动保存".to_string(),
        ))
    }

    fn mark_autosave_clean_shutdown(&mut self) -> Result<(), BridgeError> {
        Ok(())
    }

    fn detect_startup_recovery(&self) -> Option<RecoveryCandidate> {
        None
    }

    fn apply_startup_recovery(
        &mut self,
        _action: RecoveryAction,
    ) -> Result<Option<EngineSnapshot>, BridgeError> {
        Ok(None)
    }

    fn push_midi_input_bytes(&mut self, _bytes: [u8; 3]) -> Result<usize, BridgeError> {
        Ok(0)
    }

    fn midi_input_drained_count(&self) -> u64 {
        0
    }

    fn import_reference_wav_path(
        &mut self,
        _path: &Path,
    ) -> Result<ReferenceAudioMeta, BridgeError> {
        Err(BridgeError::InvalidParam(
            "当前桥接未启用参考音频导入".to_string(),
        ))
    }

    fn imported_reference_audio(&self) -> Option<ReferenceAudioMeta> {
        None
    }

    fn audio_to_patch_snapshot(&self) -> Option<AudioToPatchSessionSnapshot> {
        None
    }

    fn audio_to_patch_start(
        &mut self,
        _track_id: TrackId,
        _reference_path: Option<PathBuf>,
        _max_iterations: usize,
        _run_immediately: bool,
    ) -> Result<AudioToPatchSessionSnapshot, BridgeError> {
        Err(BridgeError::InvalidParam(
            "当前桥接未启用音色匹配".to_string(),
        ))
    }

    fn audio_to_patch_step(
        &mut self,
        _max_steps: usize,
    ) -> Result<Option<AudioToPatchSessionSnapshot>, BridgeError> {
        Ok(None)
    }

    fn audio_to_patch_preview(
        &mut self,
        _mode: AudioToPatchPreviewMode,
        _candidate_index: Option<usize>,
    ) -> Result<AudioToPatchSessionSnapshot, BridgeError> {
        Err(BridgeError::InvalidParam(
            "当前桥接未启用音色匹配试听".to_string(),
        ))
    }

    fn audio_to_patch_apply(
        &mut self,
        _candidate_index: Option<usize>,
    ) -> Result<EngineSnapshot, BridgeError> {
        Err(BridgeError::InvalidParam(
            "当前桥接未启用音色匹配应用".to_string(),
        ))
    }

    fn audio_to_patch_rollback(&mut self) -> Result<EngineSnapshot, BridgeError> {
        Err(BridgeError::InvalidParam(
            "当前桥接未启用音色匹配回滚".to_string(),
        ))
    }
}
