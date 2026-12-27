#[cfg(feature = "cpal-backend")]
use unbound_daw_audio::CpalBackend;
use unbound_daw_audio::{
    AudioBackend, AudioRenderProcessor, EngineCommand, EngineSnapshot as AudioEngineSnapshot,
    NullClockBackend, NullClockMode,
};
use unbound_daw_core::bus::{Actor, Command, Transaction};
use unbound_daw_core::id::{PatchNodeId, TrackId};
use unbound_daw_core::model::Project;
use unbound_daw_core::patch::{NonEmptyString, ParamKey, ParamValue};
use unbound_daw_core::timebase::{BarBeatTick, RoundingMode, SampleFrame, SampleRate, Tick};
use unbound_daw_dsp::{BLOCK_FRAMES, BlockOutput, CompiledRenderPlan, LoopRegion, SILENCE_DBFS};
use unbound_daw_dsp::{NODE_KIND_FX_SVF_FILTER, NODE_KIND_OUTPUT};

use crate::bridge::ShellEngineBridge;
use crate::bridge::collab::actor_label;
use crate::bridge::types::{
    BridgeError, DEFAULT_RENDER_SEED, EngineSnapshot, EngineStatus, LOOP_LENGTH_TICKS, MeterLevels,
    NotePreview, SynthParamKey, SynthParamsSnapshot, TrackSummary, TransportState,
};
use crate::views::meters::{BusMeterReading, TrackMeterReading, WorkspaceTelemetry};

pub(crate) const MAX_MANUAL_STEPS_PER_POLL: usize = 64;

pub(crate) enum ActiveAudioBackend {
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

pub(crate) fn init_backend(
    use_cpal: bool,
    sample_rate: SampleRate,
    processor: AudioRenderProcessor,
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

pub(crate) fn step_manual_blocks(backend: &mut ActiveAudioBackend, blocks: usize) {
    match backend {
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

pub(crate) fn poll_manual_blocks(
    backend: &mut ActiveAudioBackend,
    sample_rate: SampleRate,
    clamped_dt: f64,
) {
    match backend {
        ActiveAudioBackend::NullManual {
            backend,
            block_scratch,
            fractional_frames,
        } => {
            *fractional_frames += clamped_dt * f64::from(sample_rate.get());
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
}

pub(crate) fn dbfs_to_linear(dbfs: f32) -> f32 {
    if !dbfs.is_finite() || dbfs <= SILENCE_DBFS as f32 + 1.0 {
        return 0.0;
    }
    10.0_f32.powf(dbfs / 20.0).clamp(0.0, 2.0)
}

pub(crate) fn build_workspace_telemetry(snap: AudioEngineSnapshot) -> WorkspaceTelemetry {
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

fn summarize_tracks(project: &Project) -> Vec<TrackSummary> {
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
    tracks
}

impl ShellEngineBridge {
    pub(crate) fn loop_end_frame(&self) -> Result<SampleFrame, BridgeError> {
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

    pub(crate) fn sync_compiled_plan(&mut self) -> Result<(), BridgeError> {
        let project = self.host.active_audio_snapshot();
        let plan = CompiledRenderPlan::compile_with_assets(
            &project,
            self.sample_rate,
            DEFAULT_RENDER_SEED,
            self.host.registry(),
            &self.audio_assets,
        )?;
        self.controller.push_plan(Box::new(plan))?;
        self.controller.drain_retired_plans();
        Ok(())
    }

    pub(crate) fn sync_loop_region(&mut self) -> Result<(), BridgeError> {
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

    pub(crate) fn refresh_audio_snapshot(&mut self) {
        self.controller.drain_retired_plans();
        self.last_audio_snapshot = self.controller.latest_snapshot();
    }

    pub(crate) fn sync_after_mutation(
        &mut self,
        sync_plan: bool,
        sync_loop: bool,
    ) -> Result<(), BridgeError> {
        if sync_plan {
            self.sync_compiled_plan()?;
        }
        if sync_loop {
            self.sync_loop_region()?;
        }
        step_manual_blocks(&mut self.backend, 1);
        self.refresh_audio_snapshot();
        Ok(())
    }

    pub(crate) fn build_snapshot(&self) -> EngineSnapshot {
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

        let tracks = summarize_tracks(&project);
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

    pub(crate) fn poll_audio_tick(&mut self, dt_secs: f32) -> EngineSnapshot {
        let clamped_dt = if dt_secs.is_finite() && dt_secs > 0.0 {
            f64::from(dt_secs.min(0.25))
        } else {
            0.0
        };

        if self.status == EngineStatus::Ready {
            let _ = self.drain_midi_input_queue();
            poll_manual_blocks(&mut self.backend, self.sample_rate, clamped_dt);
            self.refresh_audio_snapshot();

            if !self.loop_enabled
                && self.last_audio_snapshot.is_playing
                && let Ok(end_frame) = self.loop_end_frame()
                && self.last_audio_snapshot.playhead_frame >= end_frame.get()
            {
                let _ = self.controller.send_command(EngineCommand::Stop);
                step_manual_blocks(&mut self.backend, 1);
                self.refresh_audio_snapshot();
            }
        } else {
            self.refresh_audio_snapshot();
        }

        self.build_snapshot()
    }

    pub(crate) fn dispatch_single_command(
        &mut self,
        actor: Actor,
        label: &str,
        command: Command,
    ) -> Result<(), BridgeError> {
        let tx = Transaction {
            id: self
                .allocator
                .allocate_transaction()
                .map_err(|err| BridgeError::InvalidParam(err.to_string()))?,
            actor,
            label: NonEmptyString::new(label)
                .map_err(|err| BridgeError::InvalidParam(err.to_string()))?,
            commands: vec![command],
        };
        let registry = self.host.registry().clone();
        let _ = self.host.bus_mut().dispatch(tx, &registry)?;
        self.last_actor = Some(actor);
        Ok(())
    }

    pub(crate) fn ordered_track_ids(&self) -> Vec<TrackId> {
        self.host
            .active_audio_snapshot()
            .tracks
            .keys()
            .copied()
            .collect()
    }

    pub(crate) fn track_id_at(&self, index: usize) -> Result<TrackId, BridgeError> {
        self.ordered_track_ids()
            .get(index)
            .copied()
            .ok_or(BridgeError::TrackIndexOutOfRange(index))
    }

    pub(crate) fn resolve_synth_param_target(
        &self,
        key: SynthParamKey,
    ) -> Option<(TrackId, PatchNodeId)> {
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

    pub(crate) fn current_synth_params(&self) -> SynthParamsSnapshot {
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
}
