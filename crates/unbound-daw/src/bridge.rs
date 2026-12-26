use std::collections::BTreeMap;
use std::f64::consts::TAU;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use thiserror::Error;
use unbound_daw_core::bus::{Actor, BusError, Command, HistoryConfig, Transaction, TransactionBus};
use unbound_daw_core::id::{ClipId, IdAllocator, NoteId, PatchNodeId, TrackId};
use unbound_daw_core::model::{GainDb, MidiNote, MidiPitch, MidiVelocity, Pan, Project};
use unbound_daw_core::patch::{
    FiniteF64, NodeKindId, NodeSpec, NonEmptyString, ParamKey, ParamSpec, ParamValue, PatchGraph,
    PatchNode, PortDirection, PortKind, PortName, PortSpec, StaticNodeRegistry,
};
use unbound_daw_core::timebase::{
    BarBeatTick, BeatUnit, BpmMilli, MAX_BPM_MILLI, MIN_BPM_MILLI, PPQ, Tick, TickDuration,
    TimeSignature, Timebase,
};

pub const LOOP_LENGTH_BARS: u64 = 4;
pub const LOOP_LENGTH_TICKS: u64 = LOOP_LENGTH_BARS * 4 * PPQ;
pub const DEFAULT_SAMPLE_RATE_HZ: u32 = 48_000;
pub const DEFAULT_BPM_MILLI: u32 = 120_000;
pub const EXPORT_DURATION_SECS: f64 = 2.0;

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
            "resonance" => Some(Self::Resonance),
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

pub struct ShellEngineBridge {
    bus: TransactionBus,
    registry: StaticNodeRegistry,
    allocator: IdAllocator,
    synth_node_ids: Vec<(TrackId, PatchNodeId)>,
    sample_rate_hz: u32,
    transport: TransportState,
    loop_enabled: bool,
    playhead_tick_f64: f64,
    meters: MeterLevels,
    status: EngineStatus,
    active_track_index: usize,
    export_state: ExportState,
    last_actor: Option<Actor>,
}

impl ShellEngineBridge {
    pub fn new() -> Result<Self, BridgeError> {
        let registry = build_node_registry()?;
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

        let mut synth_node_ids = Vec::new();
        let lead_track_id = allocator
            .allocate_track()
            .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
        let (lead_patch, lead_node_id) =
            build_synth_patch(&mut allocator, SynthParamsSnapshot::default())?;
        let lead_clip_id = allocator
            .allocate_clip()
            .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;

        let bass_track_id = allocator
            .allocate_track()
            .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
        let (bass_patch, bass_node_id) = build_synth_patch(
            &mut allocator,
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
        synth_node_ids.push((lead_track_id, lead_node_id));
        synth_node_ids.push((bass_track_id, bass_node_id));

        let initialized_project = (*bus.snapshot()).clone();
        let clean_bus = TransactionBus::new(initialized_project, history, &registry)?;

        Ok(Self {
            bus: clean_bus,
            registry,
            allocator,
            synth_node_ids,
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            transport: TransportState::Stopped,
            loop_enabled: true,
            playhead_tick_f64: 0.0,
            meters: MeterLevels::default(),
            status: EngineStatus::Ready,
            active_track_index: 0,
            export_state: ExportState::Idle,
            last_actor: None,
        })
    }

    fn current_synth_params(&self, track_index: usize) -> SynthParamsSnapshot {
        let project = self.bus.snapshot();
        let Some((track_id, node_id)) = self.synth_node_ids.get(track_index) else {
            return SynthParamsSnapshot::default();
        };
        let Some(track) = project.tracks.get(track_id) else {
            return SynthParamsSnapshot::default();
        };
        let Some(node) = track.patch.nodes.get(node_id) else {
            return SynthParamsSnapshot::default();
        };
        let read_float = |key: SynthParamKey, fallback: f64| -> f64 {
            let Ok(param_key) = ParamKey::new(key.as_param_key()) else {
                return fallback;
            };
            match node.params.get(&param_key) {
                Some(ParamValue::Float(val)) => val.get(),
                _ => fallback,
            }
        };
        let defaults = SynthParamsSnapshot::default();
        SynthParamsSnapshot {
            cutoff_hz: read_float(SynthParamKey::CutoffHz, defaults.cutoff_hz),
            resonance: read_float(SynthParamKey::Resonance, defaults.resonance),
            attack_ms: read_float(SynthParamKey::AttackMs, defaults.attack_ms),
            decay_ms: read_float(SynthParamKey::DecayMs, defaults.decay_ms),
            sustain: read_float(SynthParamKey::Sustain, defaults.sustain),
            release_ms: read_float(SynthParamKey::ReleaseMs, defaults.release_ms),
        }
    }

    fn compute_meters(&self) -> MeterLevels {
        if self.transport != TransportState::Playing || self.status != EngineStatus::Ready {
            return MeterLevels::default();
        }
        let project = self.bus.snapshot();
        let any_solo = project.tracks.values().any(|t| t.solo);
        let tick = self.playhead_tick_f64 as u64;
        let synth = self.current_synth_params(self.active_track_index);
        let brightness = ((synth.cutoff_hz - 120.0) / (12_000.0 - 120.0)).clamp(0.15, 1.0);

        let mut left_acc = 0.0_f64;
        let mut right_acc = 0.0_f64;

        for track in project.tracks.values() {
            if track.mute || (any_solo && !track.solo) {
                continue;
            }
            let linear_gain = 10.0_f64.powf(track.gain_db.get() / 20.0).clamp(0.0, 2.0);
            let pan = track.pan.get().clamp(-1.0, 1.0);
            let left_weight = ((1.0 - pan) * 0.5).sqrt();
            let right_weight = ((1.0 + pan) * 0.5).sqrt();

            for clip in track.clips.values() {
                if tick < clip.start.get() {
                    continue;
                }
                let local_tick = tick - clip.start.get();
                if local_tick >= clip.duration.get() {
                    continue;
                }
                for note in clip.notes.values() {
                    let note_start = note.start_offset.get();
                    let note_end = note_start + note.duration.get();
                    if local_tick >= note_start && local_tick < note_end {
                        let progress =
                            (local_tick - note_start) as f64 / note.duration.get() as f64;
                        let env = (1.0 - progress * 0.55).clamp(0.25, 1.0);
                        let vel = f64::from(note.velocity.get()) / 127.0;
                        let level = vel * env * linear_gain * (0.45 + 0.55 * brightness);
                        left_acc += level * left_weight;
                        right_acc += level * right_weight;
                    }
                }
            }
        }

        let phase = (self.playhead_tick_f64 / PPQ as f64) * TAU;
        let pulse = 0.82 + 0.18 * phase.sin().abs();
        let left_peak = (left_acc * pulse).clamp(0.0, 0.98) as f32;
        let right_peak = (right_acc * (0.85 + 0.15 * phase.cos().abs())).clamp(0.0, 0.98) as f32;
        MeterLevels {
            left_peak,
            right_peak,
            left_rms: (left_peak * 0.74).clamp(0.0, 0.95),
            right_rms: (right_peak * 0.74).clamp(0.0, 0.95),
        }
    }

    fn export_wav_file(
        &self,
        output_dir: &Path,
        file_name: &str,
    ) -> Result<(PathBuf, u64), BridgeError> {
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

        let project = self.bus.snapshot();
        let sample_rate = self.sample_rate_hz;
        let bpm = f64::from(project.timebase.bpm_milli().get()) / 1_000.0;
        let ticks_per_sec = (bpm / 60.0) * PPQ as f64;
        let total_frames = (f64::from(sample_rate) * EXPORT_DURATION_SECS) as usize;
        let synth = self.current_synth_params(self.active_track_index);
        let cutoff_alpha = ((TAU * synth.cutoff_hz)
            / (TAU * synth.cutoff_hz + f64::from(sample_rate)))
        .clamp(0.01, 0.99);
        let any_solo = project.tracks.values().any(|t| t.solo);

        let mut lp_left = 0.0_f64;
        let mut lp_right = 0.0_f64;
        let mut pcm_bytes = Vec::with_capacity(total_frames * 4);

        for frame_idx in 0..total_frames {
            let t = frame_idx as f64 / f64::from(sample_rate);
            let tick = ((t * ticks_per_sec) as u64) % LOOP_LENGTH_TICKS;
            let mut sample_l = 0.0_f64;
            let mut sample_r = 0.0_f64;

            for track in project.tracks.values() {
                if track.mute || (any_solo && !track.solo) {
                    continue;
                }
                let linear_gain = 10.0_f64.powf(track.gain_db.get() / 20.0).clamp(0.0, 2.0);
                let pan = track.pan.get().clamp(-1.0, 1.0);
                let gain_l = ((1.0 - pan) * 0.5).sqrt() * linear_gain;
                let gain_r = ((1.0 + pan) * 0.5).sqrt() * linear_gain;

                for clip in track.clips.values() {
                    if tick < clip.start.get() {
                        continue;
                    }
                    let local_tick = tick - clip.start.get();
                    if local_tick >= clip.duration.get() {
                        continue;
                    }
                    for note in clip.notes.values() {
                        let start = note.start_offset.get();
                        let end = start + note.duration.get();
                        if local_tick >= start && local_tick < end {
                            let freq =
                                440.0 * 2.0_f64.powf((f64::from(note.pitch.get()) - 69.0) / 12.0);
                            let note_age = (local_tick - start) as f64 / ticks_per_sec;
                            let note_len = note.duration.get() as f64 / ticks_per_sec;
                            let attack_s = (synth.attack_ms / 1_000.0).max(0.001);
                            let env = if note_age < attack_s {
                                note_age / attack_s
                            } else {
                                let rem = (note_len - note_age).max(0.0);
                                let release_s = (synth.release_ms / 1_000.0).max(0.01);
                                (rem / release_s).min(1.0) * synth.sustain.clamp(0.1, 1.0)
                            };
                            let osc =
                                (TAU * freq * t).sin() * 0.65 + (TAU * freq * 2.0 * t).sin() * 0.25;
                            let amp = (f64::from(note.velocity.get()) / 127.0) * env * 0.35;
                            sample_l += osc * amp * gain_l;
                            sample_r += osc * amp * gain_r;
                        }
                    }
                }
            }

            lp_left += cutoff_alpha * (sample_l - lp_left);
            lp_right += cutoff_alpha * (sample_r - lp_right);
            let out_l = (lp_left.clamp(-0.98, 0.98) * f64::from(i16::MAX)) as i16;
            let out_r = (lp_right.clamp(-0.98, 0.98) * f64::from(i16::MAX)) as i16;
            pcm_bytes.extend_from_slice(&out_l.to_le_bytes());
            pcm_bytes.extend_from_slice(&out_r.to_le_bytes());
        }

        let wav = encode_pcm16_stereo_wav(sample_rate, &pcm_bytes);
        let temp_path = target_path.with_extension("wav.tmp");
        fs::write(&temp_path, &wav)
            .map_err(|err| BridgeError::ExportIo(format!("写入临时音频文件失败：{err}")))?;
        fs::rename(&temp_path, &target_path)
            .map_err(|err| BridgeError::ExportIo(format!("提交导出文件失败：{err}")))?;

        Ok((target_path, wav.len() as u64))
    }

    fn build_snapshot(&self) -> EngineSnapshot {
        let project = self.bus.snapshot();
        let tick = Tick::new(self.playhead_tick_f64 as u64);
        let BarBeatTick {
            bar,
            beat,
            tick: tick_in_beat,
        } = project
            .timebase
            .time_signature()
            .tick_to_bar_beat_tick(tick);

        let mut tracks = Vec::with_capacity(self.synth_node_ids.len());
        for (track_id, _) in &self.synth_node_ids {
            if let Some(track) = project.tracks.get(track_id) {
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

        EngineSnapshot {
            project_name: project.name.as_str().to_string(),
            project_revision: self.bus.revision().get(),
            transport: self.transport,
            loop_enabled: self.loop_enabled,
            bpm_milli: project.timebase.bpm_milli().get(),
            playhead_tick: tick.get(),
            bar: bar as u32,
            beat,
            tick_in_beat,
            sample_rate_hz: self.sample_rate_hz,
            meters: self.meters,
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
        match command {
            UiEngineCommand::Play => {
                if self.status == EngineStatus::Ready {
                    self.transport = TransportState::Playing;
                    self.meters = self.compute_meters();
                }
            }
            UiEngineCommand::Stop => {
                self.transport = TransportState::Stopped;
                self.playhead_tick_f64 = 0.0;
                self.meters = MeterLevels::default();
            }
            UiEngineCommand::TogglePlay => {
                if self.transport == TransportState::Playing {
                    self.transport = TransportState::Stopped;
                    self.meters = MeterLevels::default();
                } else if self.status == EngineStatus::Ready {
                    self.transport = TransportState::Playing;
                    self.meters = self.compute_meters();
                }
            }
            UiEngineCommand::SetLoop(enabled) => {
                self.loop_enabled = enabled;
            }
            UiEngineCommand::ToggleLoop => {
                self.loop_enabled = !self.loop_enabled;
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
            }
            UiEngineCommand::SelectTrack(index) => {
                if index >= self.synth_node_ids.len() {
                    return Err(BridgeError::TrackIndexOutOfRange(index));
                }
                self.active_track_index = index;
            }
            UiEngineCommand::SetTrackGainDb {
                track_index,
                gain_db,
                actor,
            } => {
                let (track_id, _) = self
                    .synth_node_ids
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
                        track_id,
                        name: None,
                        mute: None,
                        solo: None,
                        gain_db: Some(gain),
                        pan: None,
                    }],
                };
                let _ = self.bus.dispatch(tx, &self.registry)?;
                self.last_actor = Some(actor);
            }
            UiEngineCommand::SetTrackPan {
                track_index,
                pan,
                actor,
            } => {
                let (track_id, _) = self
                    .synth_node_ids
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
                        track_id,
                        name: None,
                        mute: None,
                        solo: None,
                        gain_db: None,
                        pan: Some(pan),
                    }],
                };
                let _ = self.bus.dispatch(tx, &self.registry)?;
                self.last_actor = Some(actor);
            }
            UiEngineCommand::ToggleTrackMute { track_index, actor } => {
                let (track_id, _) = self
                    .synth_node_ids
                    .get(track_index)
                    .copied()
                    .ok_or(BridgeError::TrackIndexOutOfRange(track_index))?;
                let current_mute = self
                    .bus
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
                let _ = self.bus.dispatch(tx, &self.registry)?;
                self.last_actor = Some(actor);
            }
            UiEngineCommand::ToggleTrackSolo { track_index, actor } => {
                let (track_id, _) = self
                    .synth_node_ids
                    .get(track_index)
                    .copied()
                    .ok_or(BridgeError::TrackIndexOutOfRange(track_index))?;
                let current_solo = self
                    .bus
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
                let _ = self.bus.dispatch(tx, &self.registry)?;
                self.last_actor = Some(actor);
            }
            UiEngineCommand::SetSynthParam { key, value, actor } => {
                let (track_id, node_id) = self
                    .synth_node_ids
                    .get(self.active_track_index)
                    .copied()
                    .ok_or(BridgeError::TrackIndexOutOfRange(self.active_track_index))?;
                let (min, max) = key.range();
                let clamped = value.clamp(min, max);
                let finite = FiniteF64::new(clamped)
                    .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
                let param_key = ParamKey::new(key.as_param_key())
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
                        node_id,
                        key: param_key,
                        value: ParamValue::Float(finite),
                    }],
                };
                let _ = self.bus.dispatch(tx, &self.registry)?;
                self.last_actor = Some(actor);
            }
            UiEngineCommand::Undo => {
                let _ = self.bus.undo()?;
            }
            UiEngineCommand::Redo => {
                let _ = self.bus.redo()?;
            }
            UiEngineCommand::ExportWav {
                output_dir,
                file_name,
            } => match self.export_wav_file(&output_dir, &file_name) {
                Ok((path, bytes)) => {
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
                    self.transport = TransportState::Stopped;
                    self.meters = MeterLevels::default();
                } else {
                    self.status = EngineStatus::Ready;
                }
            }
        }
        if self.transport == TransportState::Playing {
            self.meters = self.compute_meters();
        }
        Ok(self.build_snapshot())
    }

    fn poll(&mut self, dt_secs: f32) -> EngineSnapshot {
        let clamped_dt = if dt_secs.is_finite() && dt_secs > 0.0 {
            f64::from(dt_secs.min(0.25))
        } else {
            0.0
        };

        if self.transport == TransportState::Playing && self.status == EngineStatus::Ready {
            let bpm = f64::from(self.bus.snapshot().timebase.bpm_milli().get()) / 1_000.0;
            let ticks_per_sec = (bpm / 60.0) * PPQ as f64;
            self.playhead_tick_f64 += ticks_per_sec * clamped_dt;
            if self.loop_enabled {
                self.playhead_tick_f64 %= LOOP_LENGTH_TICKS as f64;
            } else if self.playhead_tick_f64 >= LOOP_LENGTH_TICKS as f64 {
                self.playhead_tick_f64 = 0.0;
                self.transport = TransportState::Stopped;
            }
            self.meters = self.compute_meters();
        } else {
            let decay = (1.0 - clamped_dt * 8.0).clamp(0.0, 1.0) as f32;
            self.meters.left_peak *= decay;
            self.meters.right_peak *= decay;
            self.meters.left_rms *= decay;
            self.meters.right_rms *= decay;
            if self.meters.left_peak < 0.002 {
                self.meters.left_peak = 0.0;
                self.meters.left_rms = 0.0;
            }
            if self.meters.right_peak < 0.002 {
                self.meters.right_peak = 0.0;
                self.meters.right_rms = 0.0;
            }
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

fn build_node_registry() -> Result<StaticNodeRegistry, BridgeError> {
    let mut params = BTreeMap::new();
    for key in [
        SynthParamKey::CutoffHz,
        SynthParamKey::Resonance,
        SynthParamKey::AttackMs,
        SynthParamKey::DecayMs,
        SynthParamKey::Sustain,
        SynthParamKey::ReleaseMs,
    ] {
        let (min, max) = key.range();
        let param_key = ParamKey::new(key.as_param_key())
            .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
        let min_f =
            FiniteF64::new(min).map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
        let max_f =
            FiniteF64::new(max).map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
        params.insert(
            param_key,
            ParamSpec::Float {
                min: min_f,
                max: max_f,
                required: true,
            },
        );
    }

    let spec = NodeSpec {
        kind: NodeKindId::new("whitebox_synth")
            .map_err(|err| BridgeError::InvalidParam(err.to_string()))?,
        ports: vec![PortSpec {
            name: PortName::new("out").map_err(|err| BridgeError::InvalidParam(err.to_string()))?,
            kind: PortKind::Audio,
            direction: PortDirection::Output,
        }],
        params,
    };

    let mut registry = StaticNodeRegistry::new();
    registry.register(spec);
    Ok(registry)
}

fn build_synth_patch(
    allocator: &mut IdAllocator,
    initial: SynthParamsSnapshot,
) -> Result<(PatchGraph, PatchNodeId), BridgeError> {
    let node_id = allocator
        .allocate_patch_node()
        .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
    let mut params = BTreeMap::new();
    let entries = [
        (SynthParamKey::CutoffHz, initial.cutoff_hz),
        (SynthParamKey::Resonance, initial.resonance),
        (SynthParamKey::AttackMs, initial.attack_ms),
        (SynthParamKey::DecayMs, initial.decay_ms),
        (SynthParamKey::Sustain, initial.sustain),
        (SynthParamKey::ReleaseMs, initial.release_ms),
    ];
    for (key, value) in entries {
        let param_key = ParamKey::new(key.as_param_key())
            .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
        let finite =
            FiniteF64::new(value).map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
        params.insert(param_key, ParamValue::Float(finite));
    }

    let node = PatchNode {
        id: node_id,
        kind: NodeKindId::new("whitebox_synth")
            .map_err(|err| BridgeError::InvalidParam(err.to_string()))?,
        bypass: false,
        params,
        extra_fields: BTreeMap::new(),
    };

    Ok((PatchGraph::new(node), node_id))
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

fn encode_pcm16_stereo_wav(sample_rate: u32, pcm_data: &[u8]) -> Vec<u8> {
    let channels: u16 = 2;
    let bits_per_sample: u16 = 16;
    let block_align: u16 = channels * (bits_per_sample / 8);
    let byte_rate: u32 = sample_rate * u32::from(block_align);
    let data_size: u32 = pcm_data.len() as u32;
    let riff_size: u32 = 36 + data_size;

    let mut out = Vec::with_capacity(44 + pcm_data.len());
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&riff_size.to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16_u32.to_le_bytes());
    out.extend_from_slice(&1_u16.to_le_bytes());
    out.extend_from_slice(&channels.to_le_bytes());
    out.extend_from_slice(&sample_rate.to_le_bytes());
    out.extend_from_slice(&byte_rate.to_le_bytes());
    out.extend_from_slice(&block_align.to_le_bytes());
    out.extend_from_slice(&bits_per_sample.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_size.to_le_bytes());
    out.extend_from_slice(pcm_data);
    out
}
