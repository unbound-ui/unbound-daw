use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use thiserror::Error;
#[cfg(feature = "cpal-backend")]
use unbound_daw_audio::CpalBackend;
use unbound_daw_audio::{
    AudioBackend, AudioEngineController, AudioError, BridgeConfig, EngineCommand,
    EngineSnapshot as AudioEngineSnapshot, NullClockBackend, NullClockMode, create_audio_bridge,
};
use unbound_daw_core::bus::{Actor, BusError, Command, HistoryConfig, Transaction, TransactionBus};
use unbound_daw_core::id::{ClipId, IdAllocator, NoteId, PatchNodeId, TrackId};
use unbound_daw_core::model::{GainDb, MidiNote, MidiPitch, MidiVelocity, Pan, Project};
use unbound_daw_core::patch::{
    FiniteF64, NodeKindId, NonEmptyString, ParamKey, ParamValue, PatchEdge, PatchGraph, PatchNode,
    PortName, PortRef,
};
use unbound_daw_core::timebase::{
    BarBeatTick, BeatUnit, BpmMilli, MAX_BPM_MILLI, MIN_BPM_MILLI, PPQ, RoundingMode, SampleFrame,
    SampleRate, Tick, TickDuration, TimeSignature, Timebase,
};
use unbound_daw_dsp::{
    AcousticReport, BLOCK_FRAMES, BlockOutput, CompiledRenderPlan, DspError, DspNodeRegistry,
    LoopRegion, NODE_KIND_FX_SVF_FILTER, NODE_KIND_OUTPUT, NODE_KIND_SYNTH_POLY,
    OfflineRenderConfig, OfflineRenderer, PORT_AUDIO_IN, PORT_AUDIO_OUT, RenderSeed, WavFormat,
};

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
}

#[derive(Debug, Clone, Copy)]
struct TrackDspNodes {
    track_id: TrackId,
    synth_node_id: PatchNodeId,
    filter_node_id: PatchNodeId,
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
    bus: TransactionBus,
    registry: DspNodeRegistry,
    allocator: IdAllocator,
    track_nodes: Vec<TrackDspNodes>,
    sample_rate: SampleRate,
    controller: AudioEngineController,
    backend: ActiveAudioBackend,
    last_audio_snapshot: AudioEngineSnapshot,
    loop_enabled: bool,
    status: EngineStatus,
    active_track_index: usize,
    export_state: ExportState,
    last_export_report: Option<AcousticReport>,
    last_actor: Option<Actor>,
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

    fn build_with_backend(use_cpal: bool) -> Result<Self, BridgeError> {
        let registry = DspNodeRegistry::new();
        let sample_rate = SampleRate::new(DEFAULT_SAMPLE_RATE_HZ)
            .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
        let mut allocator = IdAllocator::new();
        let bpm = BpmMilli::new(DEFAULT_BPM_MILLI)
            .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
        let sig = TimeSignature::new(4, BeatUnit::Quarter)
            .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
        let timebase = Timebase::new(bpm, sig);
        let project_name = NonEmptyString::new("默认工程")
            .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
        let project = Project::new(project_name, timebase);
        let history = HistoryConfig::new(128)?;
        let mut bus = TransactionBus::new(project, history, &registry)?;

        let mut track_nodes = Vec::new();
        let lead_track_id = allocator
            .allocate_track()
            .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
        let (lead_patch, lead_synth_id, lead_filter_id) =
            build_poly_filter_patch(&mut allocator, "saw", SynthParamsSnapshot::default())?;
        let lead_clip_id = allocator
            .allocate_clip()
            .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;

        let bass_track_id = allocator
            .allocate_track()
            .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
        let (bass_patch, bass_synth_id, bass_filter_id) = build_poly_filter_patch(
            &mut allocator,
            "square",
            SynthParamsSnapshot {
                cutoff_hz: 960.0,
                resonance: 0.25,
                attack_ms: 8.0,
                decay_ms: 220.0,
                sustain: 0.80,
                release_ms: 180.0,
            },
        )?;
        let bass_clip_id = allocator
            .allocate_clip()
            .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;

        let clip_duration = TickDuration::new(LOOP_LENGTH_TICKS)
            .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;

        let mut commands = vec![
            Command::AddTrack {
                track_id: lead_track_id,
                name: NonEmptyString::new("主合成器")
                    .map_err(|err| BridgeError::InvalidParam(err.to_string()))?,
                gain_db: GainDb::new(-3.0)
                    .map_err(|err| BridgeError::InvalidParam(err.to_string()))?,
                pan: Pan::new(0.0).map_err(|err| BridgeError::InvalidParam(err.to_string()))?,
                patch: lead_patch,
            },
            Command::AddMidiClip {
                track_id: lead_track_id,
                clip_id: lead_clip_id,
                name: NonEmptyString::new("主旋律片段")
                    .map_err(|err| BridgeError::InvalidParam(err.to_string()))?,
                start: Tick::new(0),
                duration: clip_duration,
            },
        ];
        append_lead_notes(&mut allocator, lead_track_id, lead_clip_id, &mut commands)?;

        commands.push(Command::AddTrack {
            track_id: bass_track_id,
            name: NonEmptyString::new("低音贝斯")
                .map_err(|err| BridgeError::InvalidParam(err.to_string()))?,
            gain_db: GainDb::new(-6.0).map_err(|err| BridgeError::InvalidParam(err.to_string()))?,
            pan: Pan::new(-0.1).map_err(|err| BridgeError::InvalidParam(err.to_string()))?,
            patch: bass_patch,
        });
        commands.push(Command::AddMidiClip {
            track_id: bass_track_id,
            clip_id: bass_clip_id,
            name: NonEmptyString::new("低音律动片段")
                .map_err(|err| BridgeError::InvalidParam(err.to_string()))?,
            start: Tick::new(0),
            duration: clip_duration,
        });
        append_bass_notes(&mut allocator, bass_track_id, bass_clip_id, &mut commands)?;

        let init_tx = Transaction {
            id: allocator
                .allocate_transaction()
                .map_err(|err| BridgeError::InvalidParam(err.to_string()))?,
            actor: Actor::Human,
            label: NonEmptyString::new("初始化默认工程")
                .map_err(|err| BridgeError::InvalidParam(err.to_string()))?,
            commands,
        };
        let _ = bus.dispatch(init_tx, &registry)?;
        track_nodes.push(TrackDspNodes {
            track_id: lead_track_id,
            synth_node_id: lead_synth_id,
            filter_node_id: lead_filter_id,
        });
        track_nodes.push(TrackDspNodes {
            track_id: bass_track_id,
            synth_node_id: bass_synth_id,
            filter_node_id: bass_filter_id,
        });

        let initialized_project = (*bus.snapshot()).clone();
        let clean_bus = TransactionBus::new(initialized_project, history, &registry)?;

        let (controller, processor) = create_audio_bridge(sample_rate, BridgeConfig::standard());
        let backend = Self::init_backend(use_cpal, sample_rate, processor)?;

        let mut bridge = Self {
            bus: clean_bus,
            registry,
            allocator,
            track_nodes,
            sample_rate,
            controller,
            backend,
            last_audio_snapshot: AudioEngineSnapshot::initial(),
            loop_enabled: true,
            status: EngineStatus::Ready,
            active_track_index: 0,
            export_state: ExportState::Idle,
            last_export_report: None,
            last_actor: None,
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

    fn loop_end_frame(&self) -> Result<SampleFrame, BridgeError> {
        let timebase = self.bus.snapshot().timebase;
        timebase
            .tick_to_sample(
                Tick::new(LOOP_LENGTH_TICKS),
                self.sample_rate,
                RoundingMode::Ceil,
            )
            .map_err(|err| BridgeError::InvalidParam(err.to_string()))
    }

    fn sync_compiled_plan(&mut self) -> Result<(), BridgeError> {
        let plan = CompiledRenderPlan::compile(
            &self.bus.snapshot(),
            self.sample_rate,
            DEFAULT_RENDER_SEED,
            &self.registry,
        )?;
        self.controller.push_plan(Box::new(plan))?;
        self.controller.drain_retired_plans();
        Ok(())
    }

    fn sync_loop_region(&mut self) -> Result<(), BridgeError> {
        let region = if self.loop_enabled {
            let end_frame = self.loop_end_frame()?;
            Some(LoopRegion::new(SampleFrame::ZERO, end_frame)?)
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

    fn current_synth_params(&self, track_index: usize) -> SynthParamsSnapshot {
        let project = self.bus.snapshot();
        let Some(nodes) = self.track_nodes.get(track_index) else {
            return SynthParamsSnapshot::default();
        };
        let Some(track) = project.tracks.get(&nodes.track_id) else {
            return SynthParamsSnapshot::default();
        };
        let read_float = |node_id: PatchNodeId, key: SynthParamKey, fallback: f64| -> f64 {
            let Some(node) = track.patch.nodes.get(&node_id) else {
                return fallback;
            };
            let Ok(param_key) = ParamKey::new(key.dsp_param_key()) else {
                return fallback;
            };
            match node.params.get(&param_key) {
                Some(ParamValue::Float(val)) => val.get(),
                _ => fallback,
            }
        };
        let defaults = SynthParamsSnapshot::default();
        SynthParamsSnapshot {
            cutoff_hz: read_float(
                nodes.filter_node_id,
                SynthParamKey::CutoffHz,
                defaults.cutoff_hz,
            ),
            resonance: read_float(
                nodes.filter_node_id,
                SynthParamKey::Resonance,
                defaults.resonance,
            ),
            attack_ms: read_float(
                nodes.synth_node_id,
                SynthParamKey::AttackMs,
                defaults.attack_ms,
            ),
            decay_ms: read_float(
                nodes.synth_node_id,
                SynthParamKey::DecayMs,
                defaults.decay_ms,
            ),
            sustain: read_float(
                nodes.synth_node_id,
                SynthParamKey::Sustain,
                defaults.sustain,
            ),
            release_ms: read_float(
                nodes.synth_node_id,
                SynthParamKey::ReleaseMs,
                defaults.release_ms,
            ),
        }
    }

    fn export_wav_file(
        &self,
        output_dir: &Path,
        file_name: &str,
    ) -> Result<(PathBuf, u64, AcousticReport), BridgeError> {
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
        let report = OfflineRenderer::render_to_wav(
            &self.bus.snapshot(),
            config,
            &target_path,
            &self.registry,
        )?;
        if report.nan_inf_count > 0 {
            return Err(BridgeError::ExportIo(format!(
                "离线渲染检测到异常采样值（nan_inf_count={}）",
                report.nan_inf_count
            )));
        }
        if report.clip_sample_count > 0 {
            return Err(BridgeError::ExportIo(format!(
                "离线渲染检测到削波采样（clip_sample_count={}）",
                report.clip_sample_count
            )));
        }
        let bytes = fs::metadata(&target_path)
            .map_err(|err| BridgeError::ExportIo(format!("读取导出文件元信息失败：{err}")))?
            .len();

        Ok((target_path, bytes, report))
    }

    fn build_snapshot(&self) -> EngineSnapshot {
        let project = self.bus.snapshot();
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

        let mut tracks = Vec::with_capacity(self.track_nodes.len());
        for nodes in &self.track_nodes {
            if let Some(track) = project.tracks.get(&nodes.track_id) {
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

        EngineSnapshot {
            project_name: project.name.as_str().to_string(),
            project_revision: self.bus.revision().get(),
            transport,
            loop_enabled: self.loop_enabled,
            bpm_milli: project.timebase.bpm_milli().get(),
            playhead_tick: tick.get(),
            bar: bar as u32,
            beat,
            tick_in_beat,
            sample_rate_hz: self.sample_rate.get(),
            meters,
            can_undo: self.bus.can_undo(),
            can_redo: self.bus.can_redo(),
            undo_depth: self.bus.undo_depth(),
            redo_depth: self.bus.redo_depth(),
            status: self.status,
            active_track_index: self.active_track_index.min(tracks.len().saturating_sub(1)),
            tracks,
            synth_params: self.current_synth_params(self.active_track_index),
            export_state: self.export_state.clone(),
            last_actor: self.last_actor.map(actor_label),
        }
    }
}

impl UiEngineBridge for ShellEngineBridge {
    fn snapshot(&self) -> EngineSnapshot {
        self.build_snapshot()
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
                    .bus
                    .snapshot()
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
                let current_sig = self.bus.snapshot().timebase.time_signature();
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
                let _ = self.bus.dispatch(tx, &self.registry)?;
                self.last_actor = Some(actor);
                needs_plan_sync = true;
                needs_loop_sync = true;
            }
            UiEngineCommand::SelectTrack(index) => {
                if index >= self.track_nodes.len() {
                    return Err(BridgeError::TrackIndexOutOfRange(index));
                }
                self.active_track_index = index;
            }
            UiEngineCommand::SetTrackGainDb {
                track_index,
                gain_db,
                actor,
            } => {
                let nodes = self
                    .track_nodes
                    .get(track_index)
                    .copied()
                    .ok_or(BridgeError::TrackIndexOutOfRange(track_index))?;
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
                        track_id: nodes.track_id,
                        name: None,
                        mute: None,
                        solo: None,
                        gain_db: Some(gain),
                        pan: None,
                    }],
                };
                let _ = self.bus.dispatch(tx, &self.registry)?;
                self.last_actor = Some(actor);
                needs_plan_sync = true;
            }
            UiEngineCommand::SetTrackPan {
                track_index,
                pan,
                actor,
            } => {
                let nodes = self
                    .track_nodes
                    .get(track_index)
                    .copied()
                    .ok_or(BridgeError::TrackIndexOutOfRange(track_index))?;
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
                        track_id: nodes.track_id,
                        name: None,
                        mute: None,
                        solo: None,
                        gain_db: None,
                        pan: Some(pan),
                    }],
                };
                let _ = self.bus.dispatch(tx, &self.registry)?;
                self.last_actor = Some(actor);
                needs_plan_sync = true;
            }
            UiEngineCommand::ToggleTrackMute { track_index, actor } => {
                let nodes = self
                    .track_nodes
                    .get(track_index)
                    .copied()
                    .ok_or(BridgeError::TrackIndexOutOfRange(track_index))?;
                let current_mute = self
                    .bus
                    .snapshot()
                    .tracks
                    .get(&nodes.track_id)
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
                        track_id: nodes.track_id,
                        name: None,
                        mute: Some(!current_mute),
                        solo: None,
                        gain_db: None,
                        pan: None,
                    }],
                };
                let _ = self.bus.dispatch(tx, &self.registry)?;
                self.last_actor = Some(actor);
                needs_plan_sync = true;
            }
            UiEngineCommand::ToggleTrackSolo { track_index, actor } => {
                let nodes = self
                    .track_nodes
                    .get(track_index)
                    .copied()
                    .ok_or(BridgeError::TrackIndexOutOfRange(track_index))?;
                let current_solo = self
                    .bus
                    .snapshot()
                    .tracks
                    .get(&nodes.track_id)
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
                        track_id: nodes.track_id,
                        name: None,
                        mute: None,
                        solo: Some(!current_solo),
                        gain_db: None,
                        pan: None,
                    }],
                };
                let _ = self.bus.dispatch(tx, &self.registry)?;
                self.last_actor = Some(actor);
                needs_plan_sync = true;
            }
            UiEngineCommand::SetSynthParam { key, value, actor } => {
                let nodes = self
                    .track_nodes
                    .get(self.active_track_index)
                    .copied()
                    .ok_or(BridgeError::TrackIndexOutOfRange(self.active_track_index))?;
                let (min, max) = key.range();
                let clamped = value.clamp(min, max);
                let finite = FiniteF64::new(clamped)
                    .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
                let param_key = ParamKey::new(key.dsp_param_key())
                    .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
                let target_node_id = if key.is_filter_param() {
                    nodes.filter_node_id
                } else {
                    nodes.synth_node_id
                };
                let tx = Transaction {
                    id: self
                        .allocator
                        .allocate_transaction()
                        .map_err(|err| BridgeError::InvalidParam(err.to_string()))?,
                    actor,
                    label: NonEmptyString::new("调节合成器参数")
                        .map_err(|err| BridgeError::InvalidParam(err.to_string()))?,
                    commands: vec![Command::SetPatchNodeParam {
                        track_id: nodes.track_id,
                        node_id: target_node_id,
                        key: param_key,
                        value: ParamValue::Float(finite),
                    }],
                };
                let _ = self.bus.dispatch(tx, &self.registry)?;
                self.last_actor = Some(actor);
                needs_plan_sync = true;
            }
            UiEngineCommand::LiveNoteOn {
                track_index,
                pitch,
                velocity,
            } => {
                let nodes = self
                    .track_nodes
                    .get(track_index)
                    .copied()
                    .ok_or(BridgeError::TrackIndexOutOfRange(track_index))?;
                let midi_pitch = MidiPitch::new(pitch)
                    .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
                let midi_velocity = MidiVelocity::new(velocity)
                    .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
                if self.status == EngineStatus::Ready {
                    self.controller.send_command(EngineCommand::LiveNoteOn {
                        track_id: nodes.track_id,
                        pitch: midi_pitch,
                        velocity: midi_velocity,
                    })?;
                }
            }
            UiEngineCommand::LiveNoteOff { track_index, pitch } => {
                let nodes = self
                    .track_nodes
                    .get(track_index)
                    .copied()
                    .ok_or(BridgeError::TrackIndexOutOfRange(track_index))?;
                let midi_pitch = MidiPitch::new(pitch)
                    .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
                self.controller.send_command(EngineCommand::LiveNoteOff {
                    track_id: nodes.track_id,
                    pitch: midi_pitch,
                })?;
            }
            UiEngineCommand::Undo => {
                let _ = self.bus.undo()?;
                needs_plan_sync = true;
                needs_loop_sync = true;
            }
            UiEngineCommand::Redo => {
                let _ = self.bus.redo()?;
                needs_plan_sync = true;
                needs_loop_sync = true;
            }
            UiEngineCommand::ExportWav {
                output_dir,
                file_name,
            } => match self.export_wav_file(&output_dir, &file_name) {
                Ok((path, bytes, report)) => {
                    self.last_export_report = Some(report);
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

fn actor_label(actor: Actor) -> String {
    match actor {
        Actor::Human => "human".to_string(),
        Actor::Agent => "agent".to_string(),
    }
}

fn build_poly_filter_patch(
    allocator: &mut IdAllocator,
    waveform: &str,
    initial: SynthParamsSnapshot,
) -> Result<(PatchGraph, PatchNodeId, PatchNodeId), BridgeError> {
    let out_id = allocator
        .allocate_patch_node()
        .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
    let synth_id = allocator
        .allocate_patch_node()
        .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
    let filter_id = allocator
        .allocate_patch_node()
        .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
    let edge_a = allocator
        .allocate_patch_edge()
        .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
    let edge_b = allocator
        .allocate_patch_edge()
        .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;

    let mut synth_params = BTreeMap::new();
    synth_params.insert(
        ParamKey::new("waveform").map_err(|err| BridgeError::InvalidParam(err.to_string()))?,
        ParamValue::Enum(
            NonEmptyString::new(waveform)
                .map_err(|err| BridgeError::InvalidParam(err.to_string()))?,
        ),
    );
    for (key, value) in [
        ("attack_ms", initial.attack_ms),
        ("decay_ms", initial.decay_ms),
        ("sustain", initial.sustain),
        ("release_ms", initial.release_ms),
        ("detune_cents", 8.0),
        ("gain", 0.85),
    ] {
        synth_params.insert(
            ParamKey::new(key).map_err(|err| BridgeError::InvalidParam(err.to_string()))?,
            ParamValue::Float(
                FiniteF64::new(value).map_err(|err| BridgeError::InvalidParam(err.to_string()))?,
            ),
        );
    }

    let mut filter_params = BTreeMap::new();
    filter_params.insert(
        ParamKey::new("mode").map_err(|err| BridgeError::InvalidParam(err.to_string()))?,
        ParamValue::Enum(
            NonEmptyString::new("lowpass")
                .map_err(|err| BridgeError::InvalidParam(err.to_string()))?,
        ),
    );
    for (key, value) in [
        ("cutoff_hz", initial.cutoff_hz),
        ("q", initial.resonance),
        ("mix", 1.0),
    ] {
        filter_params.insert(
            ParamKey::new(key).map_err(|err| BridgeError::InvalidParam(err.to_string()))?,
            ParamValue::Float(
                FiniteF64::new(value).map_err(|err| BridgeError::InvalidParam(err.to_string()))?,
            ),
        );
    }

    let mut graph = PatchGraph::new(PatchNode {
        id: out_id,
        kind: NodeKindId::new(NODE_KIND_OUTPUT)
            .map_err(|err| BridgeError::InvalidParam(err.to_string()))?,
        bypass: false,
        params: BTreeMap::new(),
        extra_fields: BTreeMap::new(),
    });
    graph.nodes.insert(
        synth_id,
        PatchNode {
            id: synth_id,
            kind: NodeKindId::new(NODE_KIND_SYNTH_POLY)
                .map_err(|err| BridgeError::InvalidParam(err.to_string()))?,
            bypass: false,
            params: synth_params,
            extra_fields: BTreeMap::new(),
        },
    );
    graph.nodes.insert(
        filter_id,
        PatchNode {
            id: filter_id,
            kind: NodeKindId::new(NODE_KIND_FX_SVF_FILTER)
                .map_err(|err| BridgeError::InvalidParam(err.to_string()))?,
            bypass: false,
            params: filter_params,
            extra_fields: BTreeMap::new(),
        },
    );
    graph.edges.insert(
        edge_a,
        PatchEdge {
            id: edge_a,
            from: PortRef {
                node_id: synth_id,
                port: PortName::new(PORT_AUDIO_OUT)
                    .map_err(|err| BridgeError::InvalidParam(err.to_string()))?,
            },
            to: PortRef {
                node_id: filter_id,
                port: PortName::new(PORT_AUDIO_IN)
                    .map_err(|err| BridgeError::InvalidParam(err.to_string()))?,
            },
            extra_fields: BTreeMap::new(),
        },
    );
    graph.edges.insert(
        edge_b,
        PatchEdge {
            id: edge_b,
            from: PortRef {
                node_id: filter_id,
                port: PortName::new(PORT_AUDIO_OUT)
                    .map_err(|err| BridgeError::InvalidParam(err.to_string()))?,
            },
            to: PortRef {
                node_id: out_id,
                port: PortName::new(PORT_AUDIO_IN)
                    .map_err(|err| BridgeError::InvalidParam(err.to_string()))?,
            },
            extra_fields: BTreeMap::new(),
        },
    );

    Ok((graph, synth_id, filter_id))
}

fn append_lead_notes(
    allocator: &mut IdAllocator,
    track_id: TrackId,
    clip_id: ClipId,
    commands: &mut Vec<Command>,
) -> Result<(), BridgeError> {
    let pattern: [(u64, u64, u8, u8); 8] = [
        (0, PPQ, 60, 108),
        (PPQ, PPQ, 64, 102),
        (PPQ * 2, PPQ, 67, 112),
        (PPQ * 3, PPQ, 72, 116),
        (PPQ * 4, PPQ, 71, 104),
        (PPQ * 5, PPQ, 67, 100),
        (PPQ * 6, PPQ, 64, 106),
        (PPQ * 7, PPQ, 62, 98),
    ];
    for (start, dur, pitch, velocity) in pattern {
        let id: NoteId = allocator
            .allocate_note()
            .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
        let note = MidiNote {
            id,
            start_offset: Tick::new(start),
            duration: TickDuration::new(dur)
                .map_err(|err| BridgeError::InvalidParam(err.to_string()))?,
            pitch: MidiPitch::new(pitch)
                .map_err(|err| BridgeError::InvalidParam(err.to_string()))?,
            velocity: MidiVelocity::new(velocity)
                .map_err(|err| BridgeError::InvalidParam(err.to_string()))?,
            extra_fields: BTreeMap::new(),
        };
        commands.push(Command::AddMidiNote {
            track_id,
            clip_id,
            note,
        });
    }
    Ok(())
}

fn append_bass_notes(
    allocator: &mut IdAllocator,
    track_id: TrackId,
    clip_id: ClipId,
    commands: &mut Vec<Command>,
) -> Result<(), BridgeError> {
    let pattern: [(u64, u64, u8, u8); 4] = [
        (0, PPQ * 4, 48, 110),
        (PPQ * 4, PPQ * 4, 43, 106),
        (PPQ * 8, PPQ * 4, 45, 108),
        (PPQ * 12, PPQ * 4, 41, 104),
    ];
    for (start, dur, pitch, velocity) in pattern {
        let id: NoteId = allocator
            .allocate_note()
            .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
        let note = MidiNote {
            id,
            start_offset: Tick::new(start),
            duration: TickDuration::new(dur)
                .map_err(|err| BridgeError::InvalidParam(err.to_string()))?,
            pitch: MidiPitch::new(pitch)
                .map_err(|err| BridgeError::InvalidParam(err.to_string()))?,
            velocity: MidiVelocity::new(velocity)
                .map_err(|err| BridgeError::InvalidParam(err.to_string()))?,
            extra_fields: BTreeMap::new(),
        };
        commands.push(Command::AddMidiNote {
            track_id,
            clip_id,
            note,
        });
    }
    Ok(())
}
