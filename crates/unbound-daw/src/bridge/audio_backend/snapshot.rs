use unbound_daw_audio::EngineCommand;
use unbound_daw_core::bus::{Actor, Command, Transaction};
use unbound_daw_core::id::TrackId;
use unbound_daw_core::patch::NonEmptyString;
use unbound_daw_core::timebase::{BarBeatTick, RoundingMode, SampleFrame, Tick};
use unbound_daw_dsp::{CompiledRenderPlan, LoopRegion};

use crate::bridge::ShellEngineBridge;
use crate::bridge::audio_backend::driver::{poll_manual_blocks, step_manual_blocks};
use crate::bridge::audio_backend::telemetry::summarize_tracks;
use crate::bridge::collab::actor_label;
use crate::bridge::types::{
    BridgeError, DEFAULT_RENDER_SEED, EngineSnapshot, EngineStatus, LOOP_LENGTH_TICKS, MeterLevels,
    TransportState,
};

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

    pub(crate) fn effective_is_playing(&self) -> bool {
        self.pending_transport_playing
            .unwrap_or(self.last_audio_snapshot.is_playing)
    }

    pub(crate) fn refresh_audio_snapshot(&mut self) {
        self.controller.drain_retired_plans();
        self.last_audio_snapshot = self.controller.latest_snapshot();
        if self.pending_transport_playing == Some(self.last_audio_snapshot.is_playing) {
            self.pending_transport_playing = None;
        }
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
        let transport = if self.status == EngineStatus::Ready && self.effective_is_playing() {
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
}
