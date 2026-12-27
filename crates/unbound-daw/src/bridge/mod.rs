pub mod audio_backend;
pub mod collab;
pub mod export;
pub mod types;

use std::sync::Arc;

use unbound_daw_audio::{
    AudioEngineController, BridgeConfig, EngineCommand, EngineSnapshot as AudioEngineSnapshot,
    create_audio_bridge,
};
use unbound_daw_core::bus::{Actor, Command, HistoryConfig, Transaction};
use unbound_daw_core::diff::{DetailedProjectDiff, DiffOverlaySnapshot};
use unbound_daw_core::id::{IdAllocator, PatchNodeId};
use unbound_daw_core::model::{GainDb, MidiPitch, MidiVelocity, Pan, Project};
use unbound_daw_core::patch::{FiniteF64, ParamKey, ParamValue};
use unbound_daw_core::preview::PreviewSlot;
use unbound_daw_core::timebase::{
    BpmMilli, MAX_BPM_MILLI, MIN_BPM_MILLI, RoundingMode, SampleRate, Tick, Timebase,
};
use unbound_daw_dsp::{
    AcousticReport, DetailedAcousticReport, DspNodeDescriptor, NODE_KIND_OUTPUT,
    build_demo_project, param_key_hash,
};
use unbound_daw_mcp::McpSessionHost;

use crate::bridge::audio_backend::{ActiveAudioBackend, build_workspace_telemetry, init_backend};
use crate::bridge::export::export_wav_file;
use crate::views::meters::WorkspaceTelemetry;

pub use crate::bridge::export::{
    ACOUSTIC_REPORT_FILE_NAME, ExportAcousticArtifact, format_export_toast_detail,
};
pub use crate::bridge::types::{
    BridgeError, CollabStatusSummary, DEFAULT_BPM_MILLI, DEFAULT_RENDER_SEED,
    DEFAULT_SAMPLE_RATE_HZ, EXPORT_DURATION_SECS, EngineSnapshot, EngineStatus, ExportState,
    LOOP_LENGTH_BARS, LOOP_LENGTH_TICKS, MeterLevels, NotePreview, SynthParamKey,
    SynthParamsSnapshot, TrackSummary, TransportState, UiEngineBridge, UiEngineCommand,
};

pub struct ShellEngineBridge {
    pub(crate) host: McpSessionHost,
    pub(crate) allocator: IdAllocator,
    pub(crate) sample_rate: SampleRate,
    pub(crate) controller: AudioEngineController,
    pub(crate) backend: ActiveAudioBackend,
    pub(crate) last_audio_snapshot: AudioEngineSnapshot,
    pub(crate) loop_enabled: bool,
    pub(crate) status: EngineStatus,
    pub(crate) active_track_index: usize,
    pub(crate) export_state: ExportState,
    pub(crate) last_export_report: Option<AcousticReport>,
    pub(crate) last_detailed_export_report: Option<DetailedAcousticReport>,
    pub(crate) last_actor: Option<Actor>,
    pub(crate) last_collab_diff: Option<DetailedProjectDiff>,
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
        let backend = init_backend(use_cpal, sample_rate, processor)?;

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
        bridge.sync_after_mutation(true, true)?;
        Ok(bridge)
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
        build_workspace_telemetry(self.last_audio_snapshot)
    }

    fn dispatch_transaction(&mut self, tx: Transaction) -> Result<EngineSnapshot, BridgeError> {
        let actor = tx.actor;
        let loop_override = tx.commands.iter().rev().find_map(|cmd| match cmd {
            Command::SetLoopRegion { enabled, .. } => Some(*enabled),
            _ => None,
        });
        let registry = self.host.registry().clone();
        let _ = self.host.bus_mut().dispatch(tx, &registry)?;
        if let Some(enabled) = loop_override {
            self.loop_enabled = enabled;
        }
        self.last_actor = Some(actor);
        self.sync_after_mutation(true, true)?;
        Ok(self.build_snapshot())
    }

    fn collab_status(&self) -> CollabStatusSummary {
        self.build_collab_status()
    }

    fn diff_overlay_snapshot(&self) -> Option<DiffOverlaySnapshot> {
        self.build_diff_overlay()
    }

    fn collab_begin_preview(
        &mut self,
        label: &str,
        commands: Vec<Command>,
    ) -> Result<CollabStatusSummary, BridgeError> {
        self.collab_begin_preview_impl(label, commands)
    }

    fn collab_switch_preview_slot(
        &mut self,
        slot: PreviewSlot,
    ) -> Result<CollabStatusSummary, BridgeError> {
        self.collab_switch_preview_slot_impl(slot)
    }

    fn collab_commit_preview(&mut self) -> Result<CollabStatusSummary, BridgeError> {
        self.collab_commit_preview_impl()
    }

    fn collab_discard_preview(&mut self) -> Result<CollabStatusSummary, BridgeError> {
        self.collab_discard_preview_impl()
    }

    fn collab_rollback_to_revision(
        &mut self,
        target_revision: u64,
    ) -> Result<CollabStatusSummary, BridgeError> {
        self.collab_rollback_to_revision_impl(target_revision)
    }

    fn last_export_report(&self) -> Option<AcousticReport> {
        self.last_export_report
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
        track
            .patch
            .nodes
            .values()
            .filter(|node| node.kind.as_str() != NODE_KIND_OUTPUT)
            .filter_map(|node| {
                registry.descriptor(&node.kind).map(|desc| {
                    (
                        node.id,
                        node.kind.as_str().to_string(),
                        node.bypass,
                        desc.clone(),
                    )
                })
            })
            .collect()
    }

    fn dispatch(&mut self, command: UiEngineCommand) -> Result<EngineSnapshot, BridgeError> {
        let mut needs_plan_sync = false;
        let mut needs_loop_sync = false;

        match command {
            UiEngineCommand::Play if self.status == EngineStatus::Ready => {
                self.controller.send_command(EngineCommand::Play)?;
            }
            UiEngineCommand::Play => {}
            UiEngineCommand::Stop => self.controller.send_command(EngineCommand::Stop)?,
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
                let timebase = Timebase::new(next_bpm, current_sig);
                self.dispatch_single_command(actor, "调整速度", Command::SetTimebase { timebase })?;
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
                self.dispatch_single_command(
                    actor,
                    "调整轨道增益",
                    Command::SetTrackParams {
                        track_id,
                        name: None,
                        mute: None,
                        solo: None,
                        gain_db: Some(gain),
                        pan: None,
                    },
                )?;
                self.controller
                    .send_command(EngineCommand::SetTrackGainPan {
                        track_id,
                        gain_db: gain.get(),
                        pan: current_pan,
                    })?;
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
                self.dispatch_single_command(
                    actor,
                    "调整声像",
                    Command::SetTrackParams {
                        track_id,
                        name: None,
                        mute: None,
                        solo: None,
                        gain_db: None,
                        pan: Some(pan),
                    },
                )?;
                self.controller
                    .send_command(EngineCommand::SetTrackGainPan {
                        track_id,
                        gain_db: current_gain,
                        pan: pan.get(),
                    })?;
                needs_plan_sync = true;
            }
            UiEngineCommand::ToggleTrackMute { track_index, actor } => {
                let track_id = self.track_id_at(track_index)?;
                let mute = !self
                    .host
                    .bus()
                    .snapshot()
                    .tracks
                    .get(&track_id)
                    .map(|t| t.mute)
                    .unwrap_or(false);
                self.dispatch_single_command(
                    actor,
                    "切换轨道静音",
                    Command::SetTrackParams {
                        track_id,
                        name: None,
                        mute: Some(mute),
                        solo: None,
                        gain_db: None,
                        pan: None,
                    },
                )?;
                needs_plan_sync = true;
            }
            UiEngineCommand::ToggleTrackSolo { track_index, actor } => {
                let track_id = self.track_id_at(track_index)?;
                let solo = !self
                    .host
                    .bus()
                    .snapshot()
                    .tracks
                    .get(&track_id)
                    .map(|t| t.solo)
                    .unwrap_or(false);
                self.dispatch_single_command(
                    actor,
                    "切换轨道独奏",
                    Command::SetTrackParams {
                        track_id,
                        name: None,
                        mute: None,
                        solo: Some(solo),
                        gain_db: None,
                        pan: None,
                    },
                )?;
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
                self.dispatch_single_command(
                    actor,
                    "调节合成器参数",
                    Command::SetPatchNodeParam {
                        track_id,
                        node_id: target_node_id,
                        key: param_key,
                        value: ParamValue::Float(finite),
                    },
                )?;
                self.controller
                    .send_command(EngineCommand::SetNodeFloatParam {
                        node_id: target_node_id,
                        param_hash: param_key_hash(key.dsp_param_key()),
                        value: clamped,
                    })?;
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
                self.dispatch_single_command(
                    actor,
                    "调节白盒节点参数",
                    Command::SetPatchNodeParam {
                        track_id,
                        node_id,
                        key,
                        value: ParamValue::Float(finite),
                    },
                )?;
                self.controller
                    .send_command(EngineCommand::SetNodeFloatParam {
                        node_id,
                        param_hash: param_key_hash(&param_key),
                        value,
                    })?;
                needs_plan_sync = true;
            }
            UiEngineCommand::SetNodeBypass {
                track_id,
                node_id,
                bypass,
                actor,
            } => {
                self.dispatch_single_command(
                    actor,
                    "切换效果器旁路",
                    Command::SetPatchNodeBypass {
                        track_id,
                        node_id,
                        bypass,
                    },
                )?;
                self.controller
                    .send_command(EngineCommand::SetNodeBypass { node_id, bypass })?;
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
            } => {
                let project = self.host.active_audio_snapshot();
                match export_wav_file(
                    &project,
                    self.host.registry(),
                    self.sample_rate,
                    &output_dir,
                    &file_name,
                ) {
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
                }
            }
            UiEngineCommand::SetOffline(offline) => {
                if offline {
                    self.status = EngineStatus::Offline;
                    self.controller.send_command(EngineCommand::Pause)?;
                } else {
                    self.status = EngineStatus::Ready;
                }
            }
        }

        self.sync_after_mutation(needs_plan_sync, needs_loop_sync)?;
        Ok(self.build_snapshot())
    }

    fn poll(&mut self, dt_secs: f32) -> EngineSnapshot {
        self.poll_audio_tick(dt_secs)
    }
}
