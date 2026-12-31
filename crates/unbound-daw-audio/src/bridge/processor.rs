use std::time::Instant;

use rtrb::{Consumer, Producer};
use triple_buffer::Input;
use unbound_daw_core::timebase::{SampleFrame, SampleRate};
use unbound_daw_dsp::{
    BLOCK_FRAMES, BlockOutput, CompiledAutomationLanePatch, CompiledRenderPlan, KernelEvent,
    RenderKernel, ThreeBandCrossover,
};

use super::{EVENT_SCRATCH_CAP, PLAN_CROSSFADE_FRAMES};
use crate::command::EngineCommand;
use crate::rt_budget::{
    OverloadThresholds, RealtimeBudgetMonitor, StreamBufferConfig, TelemetryPublisher,
};
use crate::snapshot::EngineSnapshot;
use crate::telemetry_fft::TelemetryFftProducer;

pub struct AudioRenderProcessor {
    sample_rate: SampleRate,
    plan_rx: Consumer<Box<CompiledRenderPlan>>,
    retired_tx: Producer<Box<CompiledRenderPlan>>,
    lane_patch_rx: Consumer<Box<CompiledAutomationLanePatch>>,
    retired_lane_tx: Producer<Box<CompiledAutomationLanePatch>>,
    cmd_rx: Consumer<EngineCommand>,
    pub(super) snapshot_tx: Input<EngineSnapshot>,
    pub(super) perf_tx: TelemetryPublisher,
    pub(super) telemetry_fft_tx: TelemetryFftProducer,
    pub(super) rt_budget_monitor: RealtimeBudgetMonitor,
    pub(super) active_voices: u32,
    pub(super) active_plan: Option<Box<CompiledRenderPlan>>,
    fading_old_plan: Option<Box<CompiledRenderPlan>>,
    crossfade_remaining: usize,
    pub(super) kernel: RenderKernel,
    old_kernel: RenderKernel,
    pub(super) is_playing: bool,
    pub(super) block_counter: u64,
    pub(super) clip_count: u64,
    pub(super) nan_inf_count: u64,
    pub(super) xrun_count: u64,
    pub(super) swap_deferred_count: u64,
    pub(super) cpu_load_ratio: f32,
    pub(super) cpu_load_peak_ratio: f32,
    pub(super) last_callback_frames: u32,
    pub(super) callback_frame_min: u32,
    pub(super) callback_frame_max: u32,
    pub(super) last_snapshot: EngineSnapshot,
    pub(super) crossover: ThreeBandCrossover,
    event_scratch: [KernelEvent; EVENT_SCRATCH_CAP],
    old_block_scratch: BlockOutput,
}

const _: () = assert!(!std::mem::needs_drop::<RenderKernel>());

impl AudioRenderProcessor {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn new(
        sample_rate: SampleRate,
        rt_config: StreamBufferConfig,
        plan_rx: Consumer<Box<CompiledRenderPlan>>,
        retired_tx: Producer<Box<CompiledRenderPlan>>,
        lane_patch_rx: Consumer<Box<CompiledAutomationLanePatch>>,
        retired_lane_tx: Producer<Box<CompiledAutomationLanePatch>>,
        cmd_rx: Consumer<EngineCommand>,
        snapshot_tx: Input<EngineSnapshot>,
        perf_tx: TelemetryPublisher,
        telemetry_fft_tx: TelemetryFftProducer,
        initial_snapshot: EngineSnapshot,
    ) -> Self {
        Self {
            sample_rate,
            plan_rx,
            retired_tx,
            lane_patch_rx,
            retired_lane_tx,
            cmd_rx,
            snapshot_tx,
            perf_tx,
            telemetry_fft_tx,
            rt_budget_monitor: RealtimeBudgetMonitor::new(
                rt_config,
                OverloadThresholds::standard(),
            ),
            active_voices: 0,
            active_plan: None,
            fading_old_plan: None,
            crossfade_remaining: 0,
            kernel: RenderKernel::new(SampleFrame::ZERO),
            old_kernel: RenderKernel::new(SampleFrame::ZERO),
            is_playing: false,
            block_counter: 0,
            clip_count: 0,
            nan_inf_count: 0,
            xrun_count: 0,
            swap_deferred_count: 0,
            cpu_load_ratio: 0.0,
            cpu_load_peak_ratio: 0.0,
            last_callback_frames: 0,
            callback_frame_min: 0,
            callback_frame_max: 0,
            last_snapshot: initial_snapshot,
            crossover: ThreeBandCrossover::new(sample_rate),
            event_scratch: [KernelEvent::AllNotesOff; EVENT_SCRATCH_CAP],
            old_block_scratch: BlockOutput::zeroed(),
        }
    }

    pub const fn sample_rate(&self) -> SampleRate {
        self.sample_rate
    }

    pub fn record_xrun(&mut self) {
        self.xrun_count = self.xrun_count.saturating_add(1);
        self.rt_budget_monitor.record_external_xrun();
        let true_peak_dbtp = self
            .last_snapshot
            .master_peak_dbfs_l
            .max(self.last_snapshot.master_peak_dbfs_r);
        let perf_snap = self.rt_budget_monitor.build_snapshot(
            self.active_voices,
            true_peak_dbtp,
            self.perf_tx.next_sequence(),
        );
        self.perf_tx.publish_immediate(perf_snap);
    }

    pub fn record_callback_metrics(&mut self, callback_frames: u32, elapsed_secs: f64) {
        self.last_callback_frames = callback_frames;
        if callback_frames > 0 {
            if self.callback_frame_min == 0 || callback_frames < self.callback_frame_min {
                self.callback_frame_min = callback_frames;
            }
            if callback_frames > self.callback_frame_max {
                self.callback_frame_max = callback_frames;
            }
            let elapsed_us = if elapsed_secs.is_finite() && elapsed_secs > 0.0 {
                elapsed_secs * 1_000_000.0
            } else {
                0.0
            };
            let outcome = self
                .rt_budget_monitor
                .record_callback(callback_frames, elapsed_us);
            if elapsed_secs > 0.0 {
                let budget_secs = f64::from(callback_frames) / f64::from(self.sample_rate.get());
                if budget_secs > 0.0 {
                    let ratio = (elapsed_secs / budget_secs) as f32;
                    if self.cpu_load_ratio == 0.0 {
                        self.cpu_load_ratio = ratio;
                    } else {
                        self.cpu_load_ratio = self.cpu_load_ratio * 0.8 + ratio * 0.2;
                    }
                    if ratio > self.cpu_load_peak_ratio {
                        self.cpu_load_peak_ratio = ratio;
                    }
                }
            }
            if outcome.is_xrun {
                self.xrun_count = self.xrun_count.saturating_add(1);
            }
            let true_peak_dbtp = self
                .last_snapshot
                .master_peak_dbfs_l
                .max(self.last_snapshot.master_peak_dbfs_r);
            let perf_snap = self.rt_budget_monitor.build_snapshot(
                self.active_voices,
                true_peak_dbtp,
                self.perf_tx.next_sequence(),
            );
            self.perf_tx.publish_if_due(perf_snap, outcome.is_xrun);
        }
        self.last_snapshot.xrun_count = self.xrun_count;
        self.last_snapshot.cpu_load_ratio = self.cpu_load_ratio;
        self.last_snapshot.cpu_load_peak_ratio = self.cpu_load_peak_ratio;
        self.last_snapshot.last_callback_frames = self.last_callback_frames;
        self.last_snapshot.callback_frame_min = self.callback_frame_min;
        self.last_snapshot.callback_frame_max = self.callback_frame_max;
        self.snapshot_tx.write(self.last_snapshot);
    }

    pub fn process_block(&mut self, out: &mut BlockOutput) {
        let start = Instant::now();
        self.process_block_unmeasured(out);
        let elapsed_us = start.elapsed().as_secs_f64() * 1_000_000.0;
        let outcome = self
            .rt_budget_monitor
            .record_callback(BLOCK_FRAMES as u32, elapsed_us);
        let true_peak_dbtp = self
            .last_snapshot
            .master_peak_dbfs_l
            .max(self.last_snapshot.master_peak_dbfs_r);
        let perf_snap = self.rt_budget_monitor.build_snapshot(
            self.active_voices,
            true_peak_dbtp,
            self.perf_tx.next_sequence(),
        );
        self.perf_tx.publish_if_due(perf_snap, outcome.is_xrun);
    }

    pub(crate) fn process_block_unmeasured(&mut self, out: &mut BlockOutput) {
        self.try_retire_old_plan();
        self.try_swap_plan();
        self.try_apply_automation_patches();

        let mut event_count = 0usize;
        while event_count < EVENT_SCRATCH_CAP {
            let Ok(cmd) = self.cmd_rx.pop() else {
                break;
            };
            match cmd {
                EngineCommand::Play => {
                    self.is_playing = true;
                }
                EngineCommand::Pause => {
                    self.is_playing = false;
                }
                EngineCommand::Stop => {
                    self.is_playing = false;
                    self.event_scratch[event_count] = KernelEvent::AllNotesOff;
                    event_count += 1;
                    if event_count < EVENT_SCRATCH_CAP {
                        self.event_scratch[event_count] = KernelEvent::SeekFrame(SampleFrame::ZERO);
                        event_count += 1;
                    }
                }
                EngineCommand::SeekFrame(frame) => {
                    self.event_scratch[event_count] = KernelEvent::SeekFrame(frame);
                    event_count += 1;
                }
                EngineCommand::SetLoop(region) => {
                    self.event_scratch[event_count] = KernelEvent::SetLoop(region);
                    event_count += 1;
                }
                EngineCommand::AllNotesOff => {
                    self.event_scratch[event_count] = KernelEvent::AllNotesOff;
                    event_count += 1;
                }
                EngineCommand::LiveNoteOn {
                    track_id,
                    pitch,
                    velocity,
                } => {
                    self.event_scratch[event_count] = KernelEvent::LiveNoteOn {
                        track_id,
                        pitch,
                        velocity,
                    };
                    event_count += 1;
                }
                EngineCommand::LiveNoteOff { track_id, pitch } => {
                    self.event_scratch[event_count] = KernelEvent::LiveNoteOff { track_id, pitch };
                    event_count += 1;
                }
                EngineCommand::SetTrackGainPan {
                    track_id,
                    gain_db,
                    pan,
                } => {
                    if let Some(active) = self.active_plan.as_deref_mut() {
                        active.set_track_gain_pan(track_id, gain_db, pan);
                    }
                }
                EngineCommand::SetTrackSendGain {
                    track_id,
                    send_id,
                    gain_db,
                    enabled,
                } => {
                    if let Some(active) = self.active_plan.as_deref_mut() {
                        active.set_track_send_gain(track_id, send_id, gain_db, enabled);
                    }
                }
                EngineCommand::SetBusGainPan {
                    bus_id,
                    gain_db,
                    pan,
                } => {
                    if let Some(active) = self.active_plan.as_deref_mut() {
                        active.set_bus_gain_pan(bus_id, gain_db, pan);
                    }
                }
                EngineCommand::SetNodeFloatParam {
                    node_id,
                    param_hash,
                    value,
                } => {
                    if let Some(active) = self.active_plan.as_deref_mut() {
                        active.set_node_float_param(node_id, param_hash, value);
                    }
                }
                EngineCommand::SetNodeEnumIndex {
                    node_id,
                    param_hash,
                    index,
                } => {
                    if let Some(active) = self.active_plan.as_deref_mut() {
                        active.set_node_enum_index(node_id, param_hash, index);
                    }
                }
                EngineCommand::SetNodeBypass { node_id, bypass } => {
                    if let Some(active) = self.active_plan.as_deref_mut() {
                        active.set_node_bypass(node_id, bypass);
                    }
                }
                EngineCommand::SetModulatorRate {
                    modulator_id,
                    rate_hz,
                    enabled,
                } => {
                    if let Some(active) = self.active_plan.as_deref_mut() {
                        active.set_modulator_rate(modulator_id, rate_hz, enabled);
                    }
                }
                EngineCommand::SetModulationRouteDepth {
                    route_id,
                    depth,
                    enabled,
                } => {
                    if let Some(active) = self.active_plan.as_deref_mut() {
                        active.set_modulation_route_depth(route_id, depth, enabled);
                    }
                }
                EngineCommand::SetAutomationLaneEnabled { lane_id, enabled } => {
                    if let Some(active) = self.active_plan.as_deref_mut() {
                        active.set_automation_lane_enabled(lane_id, enabled);
                    }
                }
                EngineCommand::ResetRtBudget => {
                    self.rt_budget_monitor.reset();
                    self.xrun_count = 0;
                    self.cpu_load_ratio = 0.0;
                    self.cpu_load_peak_ratio = 0.0;
                    self.callback_frame_min = 0;
                    self.callback_frame_max = 0;
                    let true_peak_dbtp = self
                        .last_snapshot
                        .master_peak_dbfs_l
                        .max(self.last_snapshot.master_peak_dbfs_r);
                    let perf_snap = self.rt_budget_monitor.build_snapshot(
                        self.active_voices,
                        true_peak_dbtp,
                        self.perf_tx.next_sequence(),
                    );
                    self.perf_tx.publish_immediate(perf_snap);
                }
                EngineCommand::SetWorkspacePlaybackMode { is_session } => {
                    if let Some(active) = self.active_plan.as_deref_mut() {
                        active.set_workspace_playback_mode(is_session);
                    }
                }
                EngineCommand::SessionLaunchSlot { track_id, scene_id } => {
                    if let Some(active) = self.active_plan.as_deref_mut() {
                        active.session_launch_slot(track_id, scene_id);
                    }
                }
                EngineCommand::SessionTriggerScene { scene_id } => {
                    if let Some(active) = self.active_plan.as_deref_mut() {
                        active.session_trigger_scene(scene_id);
                    }
                }
                EngineCommand::SessionStopTrack { track_id } => {
                    if let Some(active) = self.active_plan.as_deref_mut() {
                        active.session_stop_track(track_id);
                    }
                }
                EngineCommand::SessionStopAll => {
                    if let Some(active) = self.active_plan.as_deref_mut() {
                        active.session_stop_all();
                    }
                }
                EngineCommand::SetMidiFxBypass { track_id, bypass } => {
                    if let Some(active) = self.active_plan.as_deref_mut() {
                        active.set_midi_fx_bypass(track_id, bypass);
                    }
                }
                EngineCommand::SetVcaGroupGain { group_id, gain_db } => {
                    if let Some(active) = self.active_plan.as_deref_mut() {
                        active.set_vca_group_gain(group_id, gain_db);
                    }
                }
                EngineCommand::SetCompingAuditionTake { group_id, take_id } => {
                    if let Some(active) = self.active_plan.as_deref_mut() {
                        active.set_comping_audition_take(group_id, take_id);
                    }
                }
                EngineCommand::SetModularMacro { slot, value } => {
                    if let Some(active) = self.active_plan.as_deref_mut() {
                        active.set_modular_macro(slot, value);
                    }
                }
                EngineCommand::UpdateSpatialReverbTail { params } => {
                    if let Some(active) = self.active_plan.as_deref_mut() {
                        active.update_spatial_reverb_rt_params(params);
                    }
                }
            }
        }

        let events = &self.event_scratch[..event_count];
        if let Some(active) = self.active_plan.as_deref_mut() {
            self.kernel
                .process_block(active, self.is_playing, events, out);
        } else {
            out.left.fill(0.0);
            out.right.fill(0.0);
        }

        if self.crossfade_remaining > 0 {
            if let Some(old_plan) = self.fading_old_plan.as_deref_mut() {
                self.old_kernel.process_block(
                    old_plan,
                    self.is_playing,
                    &[],
                    &mut self.old_block_scratch,
                );
                let fade_len = self.crossfade_remaining.min(BLOCK_FRAMES);
                let completed_before = PLAN_CROSSFADE_FRAMES - self.crossfade_remaining;
                for i in 0..fade_len {
                    let alpha =
                        ((completed_before + i + 1) as f32) / (PLAN_CROSSFADE_FRAMES as f32);
                    let one_minus = 1.0 - alpha;
                    out.left[i] = self.old_block_scratch.left[i] * one_minus + out.left[i] * alpha;
                    out.right[i] =
                        self.old_block_scratch.right[i] * one_minus + out.right[i] * alpha;
                }
                self.crossfade_remaining -= fade_len;
            } else {
                self.crossfade_remaining = 0;
            }
            if self.crossfade_remaining == 0 {
                self.try_retire_old_plan();
            }
        }

        self.block_counter = self.block_counter.saturating_add(1);
        self.publish_snapshot(out);
    }

    fn try_apply_automation_patches(&mut self) {
        while !self.retired_lane_tx.is_full() {
            let Ok(mut patch) = self.lane_patch_rx.pop() else {
                break;
            };
            if let Some(active) = self.active_plan.as_deref_mut() {
                active.apply_automation_lane_patch(&mut patch);
            }
            let _ = self.retired_lane_tx.push(patch);
        }
    }

    fn try_retire_old_plan(&mut self) {
        if self.crossfade_remaining == 0
            && self.fading_old_plan.is_some()
            && !self.retired_tx.is_full()
            && let Some(old_plan) = self.fading_old_plan.take()
            && let Err(rtrb::PushError::Full(returned)) = self.retired_tx.push(old_plan)
        {
            self.fading_old_plan = Some(returned);
        }
    }

    fn try_swap_plan(&mut self) {
        if self.plan_rx.is_empty() {
            return;
        }
        if self.fading_old_plan.is_some() {
            self.swap_deferred_count = self.swap_deferred_count.saturating_add(1);
            return;
        }
        if self.active_plan.is_some() && self.retired_tx.is_full() {
            self.swap_deferred_count = self.swap_deferred_count.saturating_add(1);
            return;
        }
        if let Ok(new_plan) = self.plan_rx.pop()
            && let Some(prev_plan) = self.active_plan.replace(new_plan)
        {
            self.fading_old_plan = Some(prev_plan);
            let playhead = self.kernel.playhead();
            let loop_region = self.kernel.loop_region();
            std::mem::swap(&mut self.old_kernel, &mut self.kernel);
            self.kernel = RenderKernel::new(playhead);
            self.kernel.set_loop_region(loop_region);
            self.crossfade_remaining = PLAN_CROSSFADE_FRAMES;
        }
    }
}
