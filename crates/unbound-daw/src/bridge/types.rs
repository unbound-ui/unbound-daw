use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use thiserror::Error;
use unbound_daw_audio::AudioError;
use unbound_daw_core::bus::{Actor, BusError};
use unbound_daw_core::diff::DetailedProjectDiff;
use unbound_daw_core::id::{BusId, PatchNodeId, SendId, TrackId};
use unbound_daw_core::model::SendTap;
use unbound_daw_core::preview::PreviewSlot;
use unbound_daw_core::timebase::PPQ;
use unbound_daw_dsp::{DspError, RenderSeed};
use unbound_daw_mcp::McpError;

pub use crate::bridge::port::UiEngineBridge;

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
    ReorderTrackFxSlot {
        track_id: TrackId,
        node_id: PatchNodeId,
        from_index: usize,
        to_index: usize,
        actor: Actor,
    },
    SetFxWetDry {
        track_id: TrackId,
        node_id: PatchNodeId,
        wet_dry: f32,
        actor: Actor,
    },
    AddTrackSend {
        track_id: TrackId,
        target_bus: BusId,
        tap: SendTap,
        actor: Actor,
    },
    RemoveTrackSend {
        track_id: TrackId,
        send_id: SendId,
        actor: Actor,
    },
    SetTrackSendGainDb {
        track_id: TrackId,
        send_id: SendId,
        gain_db: f64,
        actor: Actor,
    },
    SetTrackSendTap {
        track_id: TrackId,
        send_id: SendId,
        tap: SendTap,
        actor: Actor,
    },
    ToggleTrackSendEnabled {
        track_id: TrackId,
        send_id: SendId,
        actor: Actor,
    },
    SetMetronomeConfig {
        enabled: bool,
        volume_percent: u8,
        count_in_bars: u8,
    },
    SetTrackColorIndex {
        track_id: TrackId,
        color_index: u8,
        actor: Actor,
    },
    SetTrackRecordArm {
        track_id: TrackId,
        armed: bool,
        actor: Actor,
    },
    SetTrackMonitor {
        track_id: TrackId,
        monitoring: bool,
        actor: Actor,
    },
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

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FreezeTrackUiSnapshot {
    pub track_id: TrackId,
    pub is_frozen: bool,
    pub frozen_duration_secs: Option<f32>,
    pub estimated_cpu_saving_pct: u8,
    pub freeze_recommended: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BounceInPlaceUiRequest {
    pub track_id: TrackId,
    pub replace_in_place: bool,
    pub tail_seconds: f32,
    pub range_ticks: Option<(u64, u64)>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StemTelemetryUiSummary {
    pub track_id: TrackId,
    pub lufs_integrated: f32,
    pub true_peak_dbtp: f32,
    pub active_dsp_nodes: u32,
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
