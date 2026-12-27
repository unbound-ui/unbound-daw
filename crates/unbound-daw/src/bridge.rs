use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use thiserror::Error;
#[cfg(feature = "cpal-backend")]
use unbound_daw_audio::CpalBackend;
use unbound_daw_audio::{
    AudioBackend, AudioEngineController, AudioError, BridgeConfig, EngineCommand,
    EngineSnapshot as AudioEngineSnapshot, NullClockBackend, NullClockMode, create_audio_bridge,
};
use unbound_daw_core::bus::{Actor, BusError, Command, HistoryConfig, Transaction};
use unbound_daw_core::diff::DetailedProjectDiff;
use unbound_daw_core::id::{IdAllocator, PatchNodeId, ProjectRevision, TrackId};
use unbound_daw_core::model::{GainDb, MidiPitch, MidiVelocity, Pan, Project};
use unbound_daw_core::patch::{FiniteF64, NonEmptyString, ParamKey, ParamValue};
use unbound_daw_core::preview::PreviewSlot;
use unbound_daw_core::timebase::{
    BarBeatTick, BpmMilli, MAX_BPM_MILLI, MIN_BPM_MILLI, PPQ, RoundingMode, SampleFrame,
    SampleRate, Tick, Timebase,
};
use unbound_daw_dsp::{
    AcousticReport, BLOCK_FRAMES, BlockOutput, CompiledRenderPlan, DetailedAcousticReport,
    DspError, DspNodeDescriptor, DspNodeRegistry, LoopRegion, NODE_KIND_FX_SVF_FILTER,
    NODE_KIND_OUTPUT, OfflineRenderConfig, OfflineRenderer, RenderSeed, SILENCE_DBFS, WavFormat,
    analyze_stereo_slices_detailed, build_demo_project, param_key_hash, read_wav_stereo,
};
use unbound_daw_mcp::{McpError, McpSessionHost};

use crate::views::meters::{BusMeterReading, TrackMeterReading, WorkspaceTelemetry};

pub const LOOP_LENGTH_BARS: u64 = 4;
pub const LOOP_LENGTH_TICKS: u64 = LOOP_LENGTH_BARS * 4 * PPQ;
pub const DEFAULT_SAMPLE_RATE_HZ: u32 = 48_000;
pub const DEFAULT_BPM_MILLI: u32 = 120_000;
pub const EXPORT_DURATION_SECS: f64 = 2.0;
pub const DEFAULT_RENDER_SEED: RenderSeed = RenderSeed::new(0xDA00_2026_0001);

const MAX_MANUAL_STEPS_PER_POLL: usize = 64;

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
    fn last_detailed_export_report(&self) -> Option<DetailedAcousticReport>;
    fn active_track_node_descriptors(&self) -> Vec<(PatchNodeId, String, bool, DspNodeDescriptor)>;
}

enum ActiveAudioBackend {
    NullManual {
        backend: NullClockBackend,
        block_scratch: Box<BlockOutput>,
        fractional_frames: f64,
    },
    #[cfg(feature = "cpal-backend")]
    Cpal(CpalBackend),
}

impl Drop for ActiveAudioBackend {
    fn drop(&mut self) {
        match self {
            Self::NullManual { backend, .. } => {
                let _ = backend.stop();
            }
            #[cfg(feature = "cpal-backend")]
            Self::Cpal(backend) => {
                let _ = backend.stop();
            }
        }
    }
}

pub struct ShellEngineBridge {
    host: McpSessionHost,
    allocator: IdAllocator,
    sample_rate: SampleRate,
    controller: AudioEngineController,
    backend: ActiveAudioBackend,
    last_audio_snapshot: AudioEngineSnapshot,
    loop_enabled: bool,
    status: EngineStatus,
    active_track_index: usize,
    export_state: ExportState,
    last_export_report: Option<AcousticReport>,
    last_detailed_export_report: Option<DetailedAcousticReport>,
    last_actor: Option<Actor>,
    last_collab_diff: Option<DetailedProjectDiff>,
}

impl ShellEngineBridge {
    pub fn new() -> Result<Self, BridgeError> {
        Self::build_with_backend(false)
    }

    #[cfg(feature = "cpal-backend")]
    pub fn new_cpal() -> Result<Self, BridgeError> {
        Self::build_with_backend(true)
    }

    pub fn last_export_report(&self) -> Option<AcousticReport> {
        self.last_export_report
    }

    pub fn audio_snapshot(&self) -> AudioEngineSnapshot {
        self.last_audio_snapshot
    }

    pub fn session_host(&self) -> &McpSessionHost {
        &self.host
    }

    pub fn session_host_mut(&mut self) -> &mut McpSessionHost {
        &mut self.host
    }

    fn build_with_backend(use_cpal: bool) -> Result<Self, BridgeError> {
        let sample_rate = SampleRate::new(DEFAULT_SAMPLE_RATE_HZ)
            .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
        let demo_project = (*build_demo_project()?).clone();
        let allocator = demo_project.id_allocator.clone();
        let history = HistoryConfig::new(128)?;
        let host = McpSessionHost::from_project(demo_project, history)?;

        let (controller, processor) = create_audio_bridge(sample_rate, BridgeConfig::standard());
        let backend = Self::init_backend(use_cpal, sample_rate, processor)?;

        let mut bridge = Self {
            host,
            allocator,
            sample_rate,
            controller,
            backend,
            last_audio_snapshot: AudioEngineSnapshot::initial(),
            loop_enabled: true,
            status: EngineStatus::Ready,
            active_track_index: 0,
            export_state: ExportState::Idle,
            last_export_report: None,
            last_detailed_export_report: None,
            last_actor: None,
            last_collab_diff: None,
        };
        bridge.sync_compiled_plan()?;
        bridge.sync_loop_region()?;
        bridge.step_manual_blocks(1);
        bridge.refresh_audio_snapshot();
        Ok(bridge)
    }

    fn init_backend(
        use_cpal: bool,
        sample_rate: SampleRate,
        processor: unbound_daw_audio::AudioRenderProcessor,
    ) -> Result<ActiveAudioBackend, BridgeError> {
        #[cfg(feature = "cpal-backend")]
        if use_cpal {
            let mut cpal = CpalBackend::new(processor);
            cpal.start()?;
            return Ok(ActiveAudioBackend::Cpal(cpal));
        }
        let _ = (use_cpal, sample_rate);
        let mut null_backend = NullClockBackend::new(NullClockMode::ManualStep, processor);
        null_backend.start()?;
        Ok(ActiveAudioBackend::NullManual {
            backend: null_backend,
            block_scratch: Box::new(BlockOutput::zeroed()),
            fractional_frames: 0.0,
        })
    }

    fn ordered_track_ids(&self) -> Vec<TrackId> {
        self.host
            .active_audio_snapshot()
            .tracks
            .keys()
            .copied()
            .collect()
    }

    fn track_id_at(&self, index: usize) -> Result<TrackId, BridgeError> {
        self.ordered_track_ids()
            .get(index)
            .copied()
            .ok_or(BridgeError::TrackIndexOutOfRange(index))
    }

    fn resolve_synth_param_target(&self, key: SynthParamKey) -> Option<(TrackId, PatchNodeId)> {
        let project = self.host.active_audio_snapshot();
        let registry = self.host.registry();
        let param_name = key.dsp_param_key();
        let track_ids = self.ordered_track_ids();

        let search_track = |track_id: TrackId| -> Option<(TrackId, PatchNodeId)> {
            let track = project.tracks.get(&track_id)?;
            if key.is_filter_param() {
                for node in track.patch.nodes.values() {
                    if node.kind.as_str() == NODE_KIND_FX_SVF_FILTER
                        && registry
                            .descriptor(&node.kind)
                            .and_then(|d| d.param(param_name))
                            .is_some()
                    {
                        return Some((track_id, node.id));
                    }
                }
            }
            for node in track.patch.nodes.values() {
                if node.kind.as_str() != NODE_KIND_OUTPUT
                    && registry
                        .descriptor(&node.kind)
                        .and_then(|d| d.param(param_name))
                        .is_some()
                {
                    return Some((track_id, node.id));
                }
            }
            None
        };

        if let Some(active_id) = track_ids.get(self.active_track_index).copied()
            && let Some(found) = search_track(active_id)
        {
            return Some(found);
        }

        for track_id in track_ids {
            if let Some(found) = search_track(track_id) {
                return Some(found);
            }
        }
        None
    }

    fn loop_end_frame(&self) -> Result<SampleFrame, BridgeError> {
        let project = self.host.active_audio_snapshot();
        let end_tick = project
            .loop_region
            .map(|r| r.end())
            .unwrap_or_else(|| Tick::new(LOOP_LENGTH_TICKS));
        project
            .timebase
            .tick_to_sample(end_tick, self.sample_rate, RoundingMode::Ceil)
            .map_err(|err| BridgeError::InvalidParam(err.to_string()))
    }

    fn sync_compiled_plan(&mut self) -> Result<(), BridgeError> {
        let project = self.host.active_audio_snapshot();
        let plan = CompiledRenderPlan::compile(
            &project,
            self.sample_rate,
            DEFAULT_RENDER_SEED,
            self.host.registry(),
        )?;
        self.controller.push_plan(Box::new(plan))?;
        self.controller.drain_retired_plans();
        Ok(())
    }

    fn sync_loop_region(&mut self) -> Result<(), BridgeError> {
        let project = self.host.active_audio_snapshot();
        let enabled = self.loop_enabled || project.loop_enabled;
        let region = if enabled {
            let start_tick = project.loop_region.map(|r| r.start()).unwrap_or(Tick::ZERO);
            let start_frame = project
                .timebase
                .tick_to_sample(start_tick, self.sample_rate, RoundingMode::Floor)
                .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
            let end_frame = self.loop_end_frame()?;
            if end_frame > start_frame {
                Some(LoopRegion::new(start_frame, end_frame)?)
            } else {
                None
            }
        } else {
            None
        };
        self.controller
            .send_command(EngineCommand::SetLoop(region))?;
        Ok(())
    }

    fn step_manual_blocks(&mut self, blocks: usize) {
        match &mut self.backend {
            ActiveAudioBackend::NullManual {
                backend,
                block_scratch,
                ..
            } => {
                for _ in 0..blocks {
                    let _ = backend.step_block(block_scratch);
                }
            }
            #[cfg(feature = "cpal-backend")]
            ActiveAudioBackend::Cpal(_) => {}
        }
    }

    fn refresh_audio_snapshot(&mut self) {
        self.controller.drain_retired_plans();
        self.last_audio_snapshot = self.controller.latest_snapshot();
    }

    fn current_synth_params(&self) -> SynthParamsSnapshot {
        let project = self.host.active_audio_snapshot();
        let defaults = SynthParamsSnapshot::default();
        let read_key = |key: SynthParamKey, fallback: f64| -> f64 {
            let Some((track_id, node_id)) = self.resolve_synth_param_target(key) else {
                return fallback;
            };
            let Some(track) = project.tracks.get(&track_id) else {
                return fallback;
            };
            let Some(node) = track.patch.nodes.get(&node_id) else {
                return fallback;
            };
            let Ok(param_key) = ParamKey::new(key.dsp_param_key()) else {
                return fallback;
            };
            match node.params.get(&param_key) {
                Some(ParamValue::Float(val)) => val.get(),
                _ => self
                    .host
                    .registry()
                    .descriptor(&node.kind)
                    .and_then(|d| d.param(key.dsp_param_key()))
                    .and_then(|m| match m.default_value {
                        ParamValue::Float(v) => Some(v.get()),
                        _ => None,
                    })
                    .unwrap_or(fallback),
            }
        };

        SynthParamsSnapshot {
            cutoff_hz: read_key(SynthParamKey::CutoffHz, defaults.cutoff_hz),
            resonance: read_key(SynthParamKey::Resonance, defaults.resonance),
            attack_ms: read_key(SynthParamKey::AttackMs, defaults.attack_ms),
            decay_ms: read_key(SynthParamKey::DecayMs, defaults.decay_ms),
            sustain: read_key(SynthParamKey::Sustain, defaults.sustain),
            release_ms: read_key(SynthParamKey::ReleaseMs, defaults.release_ms),
        }
    }

    fn export_wav_file(
        &self,
        output_dir: &Path,
        file_name: &str,
    ) -> Result<(PathBuf, u64, AcousticReport, DetailedAcousticReport), BridgeError> {
        fs::create_dir_all(output_dir)
            .map_err(|err| BridgeError::ExportIo(format!("创建导出目录失败：{err}")))?;

        let sanitized_name = if file_name.trim().is_empty() {
            "unbound-daw-mixdown.wav".to_string()
        } else if file_name.ends_with(".wav") {
            file_name.to_string()
        } else {
            format!("{file_name}.wav")
        };
        let target_path = output_dir.join(sanitized_name);

        let total_frames =
            (f64::from(self.sample_rate.get()) * EXPORT_DURATION_SECS).round() as u64;
        let config = OfflineRenderConfig {
            sample_rate: self.sample_rate,
            seed: DEFAULT_RENDER_SEED,
            start: SampleFrame::ZERO,
            end: SampleFrame::new(total_frames),
            format: WavFormat::Pcm16,
        };
        let project = self.host.active_audio_snapshot();
        let report =
            OfflineRenderer::render_to_wav(&project, config, &target_path, self.host.registry())?;
        if report.nan_inf_count > 0 {
            return Err(BridgeError::ExportIo(format!(
                "离线渲染检测到异常采样值（{}）",
                report.nan_inf_count
            )));
        }
        if report.clip_sample_count > 0 {
            return Err(BridgeError::ExportIo(format!(
                "离线渲染检测到削波采样（{}）",
                report.clip_sample_count
            )));
        }
        let (sr, left, right) = read_wav_stereo(&target_path)?;
        let detailed = analyze_stereo_slices_detailed(&left, &right, sr);
        let bytes = fs::metadata(&target_path)
            .map_err(|err| BridgeError::ExportIo(format!("读取导出文件元信息失败：{err}")))?
            .len();

        Ok((target_path, bytes, report, detailed))
    }

    fn build_snapshot(&self) -> EngineSnapshot {
        let project = self.host.active_audio_snapshot();
        let playhead_frame = SampleFrame::new(self.last_audio_snapshot.playhead_frame);
        let tick = project
            .timebase
            .sample_to_tick(playhead_frame, self.sample_rate, RoundingMode::Floor)
            .unwrap_or(Tick::ZERO);
        let BarBeatTick {
            bar,
            beat,
            tick: tick_in_beat,
        } = project
            .timebase
            .time_signature()
            .tick_to_bar_beat_tick(tick);

        let mut tracks = Vec::with_capacity(project.tracks.len());
        for track in project.tracks.values() {
            let mut notes = Vec::new();
            for clip in track.clips.values() {
                for note in clip.notes.values() {
                    notes.push(NotePreview {
                        start_tick: clip.start.get() + note.start_offset.get(),
                        duration_ticks: note.duration.get(),
                        pitch: note.pitch.get(),
                        velocity: note.velocity.get(),
                    });
                }
            }
            notes.sort_by_key(|n| (n.start_tick, n.pitch));
            tracks.push(TrackSummary {
                id: track.id.get(),
                name: track.name.as_str().to_string(),
                gain_db: track.gain_db.get(),
                pan: track.pan.get(),
                mute: track.mute,
                solo: track.solo,
                notes,
            });
        }

        let transport = if self.status == EngineStatus::Ready && self.last_audio_snapshot.is_playing
        {
            TransportState::Playing
        } else {
            TransportState::Stopped
        };

        let meters = if self.status == EngineStatus::Ready {
            MeterLevels {
                left_peak: self.last_audio_snapshot.peak_l.clamp(0.0, 1.0),
                right_peak: self.last_audio_snapshot.peak_r.clamp(0.0, 1.0),
                left_rms: self.last_audio_snapshot.rms_l.clamp(0.0, 1.0),
                right_rms: self.last_audio_snapshot.rms_r.clamp(0.0, 1.0),
            }
        } else {
            MeterLevels::default()
        };

        let bus = self.host.bus();
        EngineSnapshot {
            project_name: project.name.as_str().to_string(),
            project_revision: bus.revision().get(),
            transport,
            loop_enabled: self.loop_enabled,
            bpm_milli: project.timebase.bpm_milli().get(),
            playhead_tick: tick.get(),
            bar: bar as u32,
            beat,
            tick_in_beat,
            sample_rate_hz: self.sample_rate.get(),
            meters,
            can_undo: bus.can_undo(),
            can_redo: bus.can_redo(),
            undo_depth: bus.undo_depth(),
            redo_depth: bus.redo_depth(),
            status: self.status,
            active_track_index: self.active_track_index.min(tracks.len().saturating_sub(1)),
            tracks,
            synth_params: self.current_synth_params(),
            export_state: self.export_state.clone(),
            last_actor: self.last_actor.map(actor_label),
        }
    }

    fn build_collab_status(&self) -> CollabStatusSummary {
        if let Some(session) = self.host.active_preview() {
            let diff = session.detailed_diff().clone();
            let pending = diff
                .summary
                .total_field_changes
                .max(diff.entity_changes.len())
                .max(1);
            let slot_label = match session.active_slot() {
                PreviewSlot::BaselineA => "基线 A",
                PreviewSlot::CandidateB => "候选 B",
            };
            let text = format!(
                "待审 {} 项变更 · 当前试听 {}（基线版本 {}）",
                pending,
                slot_label,
                session.base_revision().get()
            );
            CollabStatusSummary {
                preview_active: true,
                active_slot: Some(session.active_slot()),
                pending_changes: pending,
                base_revision: Some(session.base_revision().get()),
                diff_summary_text: text,
                last_detailed_diff: Some(diff),
            }
        } else if let Some(diff) = &self.last_collab_diff {
            let changes = diff
                .summary
                .total_field_changes
                .max(diff.entity_changes.len());
            CollabStatusSummary {
                preview_active: false,
                active_slot: None,
                pending_changes: 0,
                base_revision: Some(diff.before_revision.get()),
                diff_summary_text: format!(
                    "最近协同变更：{} 项字段更新（版本 {} -> {}）",
                    changes,
                    diff.before_revision.get(),
                    diff.after_revision.get()
                ),
                last_detailed_diff: Some(diff.clone()),
            }
        } else {
            CollabStatusSummary {
                preview_active: false,
                active_slot: None,
                pending_changes: 0,
                base_revision: None,
                diff_summary_text: "智能协同就绪：暂无待审变更".to_string(),
                last_detailed_diff: None,
            }
        }
    }
}

impl UiEngineBridge for ShellEngineBridge {
    fn snapshot(&self) -> EngineSnapshot {
        self.build_snapshot()
    }

    fn active_project(&self) -> Arc<Project> {
        self.host.active_audio_snapshot()
    }

    fn workspace_telemetry(&self) -> WorkspaceTelemetry {
        let snap = self.last_audio_snapshot;
        let track_count = (snap.track_meter_count as usize).min(snap.track_meters.len());
        let bus_count = (snap.bus_meter_count as usize).min(snap.bus_meters.len());
        let track_meters = snap.track_meters[..track_count]
            .iter()
            .map(|slot| TrackMeterReading {
                track_id: slot.id,
                peak_l: dbfs_to_linear(slot.peak_dbfs_l),
                peak_r: dbfs_to_linear(slot.peak_dbfs_r),
                rms_l: dbfs_to_linear(slot.rms_dbfs_l),
                rms_r: dbfs_to_linear(slot.rms_dbfs_r),
                clipped: slot.clipped,
            })
            .collect();
        let bus_meters = snap.bus_meters[..bus_count]
            .iter()
            .map(|slot| BusMeterReading {
                bus_id: slot.id,
                peak_l: dbfs_to_linear(slot.peak_dbfs_l),
                peak_r: dbfs_to_linear(slot.peak_dbfs_r),
                rms_l: dbfs_to_linear(slot.rms_dbfs_l),
                rms_r: dbfs_to_linear(slot.rms_dbfs_r),
                clipped: slot.clipped,
            })
            .collect();
        WorkspaceTelemetry {
            dsp_load_percent: (snap.cpu_load_ratio * 100.0).clamp(0.0, 100.0),
            xrun_count: snap.xrun_count,
            swap_deferred_count: snap.swap_deferred_count,
            track_meters,
            bus_meters,
        }
    }

    fn dispatch_transaction(&mut self, tx: Transaction) -> Result<EngineSnapshot, BridgeError> {
        let actor = tx.actor;
        let registry = self.host.registry().clone();
        let _ = self.host.bus_mut().dispatch(tx, &registry)?;
        self.last_actor = Some(actor);
        self.sync_compiled_plan()?;
        self.sync_loop_region()?;
        self.step_manual_blocks(1);
        self.refresh_audio_snapshot();
        Ok(self.build_snapshot())
    }

    fn collab_status(&self) -> CollabStatusSummary {
        self.build_collab_status()
    }

    fn collab_begin_preview(
        &mut self,
        label: &str,
        commands: Vec<Command>,
    ) -> Result<CollabStatusSummary, BridgeError> {
        let title =
            NonEmptyString::new(label).map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
        let _ = self.host.preview_begin(title, commands, None)?;
        self.last_actor = Some(Actor::Agent);
        self.sync_compiled_plan()?;
        self.sync_loop_region()?;
        self.step_manual_blocks(1);
        self.refresh_audio_snapshot();
        Ok(self.build_collab_status())
    }

    fn collab_switch_preview_slot(
        &mut self,
        slot: PreviewSlot,
    ) -> Result<CollabStatusSummary, BridgeError> {
        let _ = self.host.preview_switch_slot(slot)?;
        self.sync_compiled_plan()?;
        self.sync_loop_region()?;
        self.step_manual_blocks(1);
        self.refresh_audio_snapshot();
        Ok(self.build_collab_status())
    }

    fn collab_commit_preview(&mut self) -> Result<CollabStatusSummary, BridgeError> {
        let diff = self
            .host
            .active_preview()
            .map(|s| s.detailed_diff().clone());
        let _ = self.host.preview_commit()?;
        self.last_collab_diff = diff;
        self.last_actor = Some(Actor::Agent);
        self.sync_compiled_plan()?;
        self.sync_loop_region()?;
        self.step_manual_blocks(1);
        self.refresh_audio_snapshot();
        Ok(self.build_collab_status())
    }

    fn collab_discard_preview(&mut self) -> Result<CollabStatusSummary, BridgeError> {
        let _ = self.host.preview_discard()?;
        self.sync_compiled_plan()?;
        self.sync_loop_region()?;
        self.step_manual_blocks(1);
        self.refresh_audio_snapshot();
        Ok(self.build_collab_status())
    }

    fn collab_rollback_to_revision(
        &mut self,
        target_revision: u64,
    ) -> Result<CollabStatusSummary, BridgeError> {
        if self.host.active_preview().is_some() {
            let _ = self.host.preview_discard()?;
        }
        let label = NonEmptyString::new("一键回滚协同变更")
            .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
        let _ = self
            .host
            .history_rollback_to_revision(ProjectRevision::new(target_revision), label)?;
        self.last_actor = Some(Actor::Human);
        self.sync_compiled_plan()?;
        self.sync_loop_region()?;
        self.step_manual_blocks(1);
        self.refresh_audio_snapshot();
        Ok(self.build_collab_status())
    }

    fn last_detailed_export_report(&self) -> Option<DetailedAcousticReport> {
        self.last_detailed_export_report
    }

    fn active_track_node_descriptors(&self) -> Vec<(PatchNodeId, String, bool, DspNodeDescriptor)> {
        let project = self.host.active_audio_snapshot();
        let Some(track_id) = self
            .ordered_track_ids()
            .get(self.active_track_index)
            .copied()
        else {
            return Vec::new();
        };
        let Some(track) = project.tracks.get(&track_id) else {
            return Vec::new();
        };
        let registry = self.host.registry();
        let mut items = Vec::new();
        for node in track.patch.nodes.values() {
            if node.kind.as_str() == NODE_KIND_OUTPUT {
                continue;
            }
            if let Some(desc) = registry.descriptor(&node.kind) {
                items.push((
                    node.id,
                    node.kind.as_str().to_string(),
                    node.bypass,
                    desc.clone(),
                ));
            }
        }
        items
    }

    fn dispatch(&mut self, command: UiEngineCommand) -> Result<EngineSnapshot, BridgeError> {
        let mut needs_plan_sync = false;
        let mut needs_loop_sync = false;

        match command {
            UiEngineCommand::Play => {
                if self.status == EngineStatus::Ready {
                    self.controller.send_command(EngineCommand::Play)?;
                }
            }
            UiEngineCommand::Stop => {
                self.controller.send_command(EngineCommand::Stop)?;
            }
            UiEngineCommand::TogglePlay => {
                if self.last_audio_snapshot.is_playing {
                    self.controller.send_command(EngineCommand::Pause)?;
                } else if self.status == EngineStatus::Ready {
                    self.controller.send_command(EngineCommand::Play)?;
                }
            }
            UiEngineCommand::SeekTick(tick) => {
                let target_frame = self
                    .host
                    .active_audio_snapshot()
                    .timebase
                    .tick_to_sample(Tick::new(tick), self.sample_rate, RoundingMode::Floor)
                    .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
                self.controller
                    .send_command(EngineCommand::SeekFrame(target_frame))?;
            }
            UiEngineCommand::SetLoop(enabled) => {
                self.loop_enabled = enabled;
                needs_loop_sync = true;
            }
            UiEngineCommand::ToggleLoop => {
                self.loop_enabled = !self.loop_enabled;
                needs_loop_sync = true;
            }
            UiEngineCommand::SetBpmMilli { bpm_milli, actor } => {
                let clamped = bpm_milli.clamp(MIN_BPM_MILLI, MAX_BPM_MILLI);
                let current_sig = self.host.bus().snapshot().timebase.time_signature();
                let next_bpm = BpmMilli::new(clamped)
                    .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
                let next_timebase = Timebase::new(next_bpm, current_sig);
                let tx = Transaction {
                    id: self
                        .allocator
                        .allocate_transaction()
                        .map_err(|err| BridgeError::InvalidParam(err.to_string()))?,
                    actor,
                    label: NonEmptyString::new("调整速度")
                        .map_err(|err| BridgeError::InvalidParam(err.to_string()))?,
                    commands: vec![Command::SetTimebase {
                        timebase: next_timebase,
                    }],
                };
                let registry = self.host.registry().clone();
                let _ = self.host.bus_mut().dispatch(tx, &registry)?;
                self.last_actor = Some(actor);
                needs_plan_sync = true;
                needs_loop_sync = true;
            }
            UiEngineCommand::SelectTrack(index) => {
                let _ = self.track_id_at(index)?;
                self.active_track_index = index;
            }
            UiEngineCommand::SetTrackGainDb {
                track_index,
                gain_db,
                actor,
            } => {
                let track_id = self.track_id_at(track_index)?;
                let current_pan = self
                    .host
                    .bus()
                    .snapshot()
                    .tracks
                    .get(&track_id)
                    .map(|t| t.pan.get())
                    .unwrap_or(0.0);
                let gain = GainDb::new(gain_db.clamp(-96.0, 12.0))
                    .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
                let tx = Transaction {
                    id: self
                        .allocator
                        .allocate_transaction()
                        .map_err(|err| BridgeError::InvalidParam(err.to_string()))?,
                    actor,
                    label: NonEmptyString::new("调整轨道增益")
                        .map_err(|err| BridgeError::InvalidParam(err.to_string()))?,
                    commands: vec![Command::SetTrackParams {
                        track_id,
                        name: None,
                        mute: None,
                        solo: None,
                        gain_db: Some(gain),
                        pan: None,
                    }],
                };
                let registry = self.host.registry().clone();
                let _ = self.host.bus_mut().dispatch(tx, &registry)?;
                self.controller
                    .send_command(EngineCommand::SetTrackGainPan {
                        track_id,
                        gain_db: gain.get(),
                        pan: current_pan,
                    })?;
                self.last_actor = Some(actor);
                needs_plan_sync = true;
            }
            UiEngineCommand::SetTrackPan {
                track_index,
                pan,
                actor,
            } => {
                let track_id = self.track_id_at(track_index)?;
                let current_gain = self
                    .host
                    .bus()
                    .snapshot()
                    .tracks
                    .get(&track_id)
                    .map(|t| t.gain_db.get())
                    .unwrap_or(0.0);
                let pan = Pan::new(pan.clamp(-1.0, 1.0))
                    .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
                let tx = Transaction {
                    id: self
                        .allocator
                        .allocate_transaction()
                        .map_err(|err| BridgeError::InvalidParam(err.to_string()))?,
                    actor,
                    label: NonEmptyString::new("调整声像")
                        .map_err(|err| BridgeError::InvalidParam(err.to_string()))?,
                    commands: vec![Command::SetTrackParams {
                        track_id,
                        name: None,
                        mute: None,
                        solo: None,
                        gain_db: None,
                        pan: Some(pan),
                    }],
                };
                let registry = self.host.registry().clone();
                let _ = self.host.bus_mut().dispatch(tx, &registry)?;
                self.controller
                    .send_command(EngineCommand::SetTrackGainPan {
                        track_id,
                        gain_db: current_gain,
                        pan: pan.get(),
                    })?;
                self.last_actor = Some(actor);
                needs_plan_sync = true;
            }
            UiEngineCommand::ToggleTrackMute { track_index, actor } => {
                let track_id = self.track_id_at(track_index)?;
                let current_mute = self
                    .host
                    .bus()
                    .snapshot()
                    .tracks
                    .get(&track_id)
                    .map(|t| t.mute)
                    .unwrap_or(false);
                let tx = Transaction {
                    id: self
                        .allocator
                        .allocate_transaction()
                        .map_err(|err| BridgeError::InvalidParam(err.to_string()))?,
                    actor,
                    label: NonEmptyString::new("切换轨道静音")
                        .map_err(|err| BridgeError::InvalidParam(err.to_string()))?,
                    commands: vec![Command::SetTrackParams {
                        track_id,
                        name: None,
                        mute: Some(!current_mute),
                        solo: None,
                        gain_db: None,
                        pan: None,
                    }],
                };
                let registry = self.host.registry().clone();
                let _ = self.host.bus_mut().dispatch(tx, &registry)?;
                self.last_actor = Some(actor);
                needs_plan_sync = true;
            }
            UiEngineCommand::ToggleTrackSolo { track_index, actor } => {
                let track_id = self.track_id_at(track_index)?;
                let current_solo = self
                    .host
                    .bus()
                    .snapshot()
                    .tracks
                    .get(&track_id)
                    .map(|t| t.solo)
                    .unwrap_or(false);
                let tx = Transaction {
                    id: self
                        .allocator
                        .allocate_transaction()
                        .map_err(|err| BridgeError::InvalidParam(err.to_string()))?,
                    actor,
                    label: NonEmptyString::new("切换轨道独奏")
                        .map_err(|err| BridgeError::InvalidParam(err.to_string()))?,
                    commands: vec![Command::SetTrackParams {
                        track_id,
                        name: None,
                        mute: None,
                        solo: Some(!current_solo),
                        gain_db: None,
                        pan: None,
                    }],
                };
                let registry = self.host.registry().clone();
                let _ = self.host.bus_mut().dispatch(tx, &registry)?;
                self.last_actor = Some(actor);
                needs_plan_sync = true;
            }
            UiEngineCommand::SetSynthParam { key, value, actor } => {
                let Some((track_id, target_node_id)) = self.resolve_synth_param_target(key) else {
                    return Err(BridgeError::InvalidParam(format!(
                        "当前工程中未找到可调参数 {}",
                        key.as_param_key()
                    )));
                };
                let (min, max) = key.range();
                let clamped = value.clamp(min, max);
                let finite = FiniteF64::new(clamped)
                    .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
                let param_key = ParamKey::new(key.dsp_param_key())
                    .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
                let tx = Transaction {
                    id: self
                        .allocator
                        .allocate_transaction()
                        .map_err(|err| BridgeError::InvalidParam(err.to_string()))?,
                    actor,
                    label: NonEmptyString::new("调节合成器参数")
                        .map_err(|err| BridgeError::InvalidParam(err.to_string()))?,
                    commands: vec![Command::SetPatchNodeParam {
                        track_id,
                        node_id: target_node_id,
                        key: param_key,
                        value: ParamValue::Float(finite),
                    }],
                };
                let registry = self.host.registry().clone();
                let _ = self.host.bus_mut().dispatch(tx, &registry)?;
                self.controller
                    .send_command(EngineCommand::SetNodeFloatParam {
                        node_id: target_node_id,
                        param_hash: param_key_hash(key.dsp_param_key()),
                        value: clamped,
                    })?;
                self.last_actor = Some(actor);
                needs_plan_sync = true;
            }
            UiEngineCommand::SetNodeFloatParam {
                track_id,
                node_id,
                param_key,
                value,
                actor,
            } => {
                let finite = FiniteF64::new(value)
                    .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
                let key = ParamKey::new(param_key.clone())
                    .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
                let tx = Transaction {
                    id: self
                        .allocator
                        .allocate_transaction()
                        .map_err(|err| BridgeError::InvalidParam(err.to_string()))?,
                    actor,
                    label: NonEmptyString::new("调节白盒节点参数")
                        .map_err(|err| BridgeError::InvalidParam(err.to_string()))?,
                    commands: vec![Command::SetPatchNodeParam {
                        track_id,
                        node_id,
                        key,
                        value: ParamValue::Float(finite),
                    }],
                };
                let registry = self.host.registry().clone();
                let _ = self.host.bus_mut().dispatch(tx, &registry)?;
                self.controller
                    .send_command(EngineCommand::SetNodeFloatParam {
                        node_id,
                        param_hash: param_key_hash(&param_key),
                        value,
                    })?;
                self.last_actor = Some(actor);
                needs_plan_sync = true;
            }
            UiEngineCommand::SetNodeBypass {
                track_id,
                node_id,
                bypass,
                actor,
            } => {
                let tx = Transaction {
                    id: self
                        .allocator
                        .allocate_transaction()
                        .map_err(|err| BridgeError::InvalidParam(err.to_string()))?,
                    actor,
                    label: NonEmptyString::new("切换效果器旁路")
                        .map_err(|err| BridgeError::InvalidParam(err.to_string()))?,
                    commands: vec![Command::SetPatchNodeBypass {
                        track_id,
                        node_id,
                        bypass,
                    }],
                };
                let registry = self.host.registry().clone();
                let _ = self.host.bus_mut().dispatch(tx, &registry)?;
                self.controller
                    .send_command(EngineCommand::SetNodeBypass { node_id, bypass })?;
                self.last_actor = Some(actor);
                needs_plan_sync = true;
            }
            UiEngineCommand::LiveNoteOn {
                track_index,
                pitch,
                velocity,
            } => {
                let track_id = self.track_id_at(track_index)?;
                let midi_pitch = MidiPitch::new(pitch)
                    .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
                let midi_velocity = MidiVelocity::new(velocity)
                    .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
                if self.status == EngineStatus::Ready {
                    self.controller.send_command(EngineCommand::LiveNoteOn {
                        track_id,
                        pitch: midi_pitch,
                        velocity: midi_velocity,
                    })?;
                }
            }
            UiEngineCommand::LiveNoteOff { track_index, pitch } => {
                let track_id = self.track_id_at(track_index)?;
                let midi_pitch = MidiPitch::new(pitch)
                    .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
                self.controller.send_command(EngineCommand::LiveNoteOff {
                    track_id,
                    pitch: midi_pitch,
                })?;
            }
            UiEngineCommand::Undo => {
                let _ = self.host.history_undo()?;
                needs_plan_sync = true;
                needs_loop_sync = true;
            }
            UiEngineCommand::Redo => {
                let _ = self.host.history_redo()?;
                needs_plan_sync = true;
                needs_loop_sync = true;
            }
            UiEngineCommand::ExportWav {
                output_dir,
                file_name,
            } => match self.export_wav_file(&output_dir, &file_name) {
                Ok((path, bytes, report, detailed)) => {
                    self.last_export_report = Some(report);
                    self.last_detailed_export_report = Some(detailed);
                    self.export_state = ExportState::Completed { path, bytes };
                }
                Err(err) => {
                    self.export_state = ExportState::Failed {
                        message: err.to_string(),
                    };
                    return Err(err);
                }
            },
            UiEngineCommand::SetOffline(offline) => {
                if offline {
                    self.status = EngineStatus::Offline;
                    self.controller.send_command(EngineCommand::Pause)?;
                } else {
                    self.status = EngineStatus::Ready;
                }
            }
        }

        if needs_plan_sync {
            self.sync_compiled_plan()?;
        }
        if needs_loop_sync {
            self.sync_loop_region()?;
        }
        self.step_manual_blocks(1);
        self.refresh_audio_snapshot();
        Ok(self.build_snapshot())
    }

    fn poll(&mut self, dt_secs: f32) -> EngineSnapshot {
        let clamped_dt = if dt_secs.is_finite() && dt_secs > 0.0 {
            f64::from(dt_secs.min(0.25))
        } else {
            0.0
        };

        if self.status == EngineStatus::Ready {
            match &mut self.backend {
                ActiveAudioBackend::NullManual {
                    backend,
                    block_scratch,
                    fractional_frames,
                } => {
                    *fractional_frames += clamped_dt * f64::from(self.sample_rate.get());
                    let blocks = ((*fractional_frames / BLOCK_FRAMES as f64).floor() as usize)
                        .min(MAX_MANUAL_STEPS_PER_POLL);
                    if blocks > 0 {
                        *fractional_frames -= (blocks * BLOCK_FRAMES) as f64;
                        for _ in 0..blocks {
                            let _ = backend.step_block(block_scratch);
                        }
                    }
                }
                #[cfg(feature = "cpal-backend")]
                ActiveAudioBackend::Cpal(_) => {}
            }
            self.refresh_audio_snapshot();

            if !self.loop_enabled
                && self.last_audio_snapshot.is_playing
                && let Ok(end_frame) = self.loop_end_frame()
                && self.last_audio_snapshot.playhead_frame >= end_frame.get()
            {
                let _ = self.controller.send_command(EngineCommand::Stop);
                self.step_manual_blocks(1);
                self.refresh_audio_snapshot();
            }
        } else {
            self.refresh_audio_snapshot();
        }

        self.build_snapshot()
    }
}

fn dbfs_to_linear(dbfs: f32) -> f32 {
    if !dbfs.is_finite() || dbfs <= SILENCE_DBFS as f32 + 1.0 {
        return 0.0;
    }
    10.0_f32.powf(dbfs / 20.0).clamp(0.0, 2.0)
}

fn actor_label(actor: Actor) -> String {
    match actor {
        Actor::Human => "human".to_string(),
        Actor::Agent => "agent".to_string(),
    }
}
