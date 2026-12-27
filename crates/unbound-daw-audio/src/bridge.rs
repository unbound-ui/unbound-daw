use rtrb::{Consumer, Producer, RingBuffer};
use triple_buffer::{Input, Output, TripleBuffer};
use unbound_daw_core::timebase::{SampleFrame, SampleRate};
use unbound_daw_dsp::{
    BLOCK_FRAMES, BlockOutput, CompiledAutomationLanePatch, CompiledRenderPlan, KernelEvent,
    RenderKernel, ThreeBandCrossover, linear_to_dbfs,
};

use crate::backend::AudioError;
use crate::command::EngineCommand;
use crate::snapshot::{ChannelMeterSnapshot, EngineSnapshot, MAX_METER_BUSES, MAX_METER_TRACKS};

pub const PLAN_CROSSFADE_FRAMES: usize = 64;
const EVENT_SCRATCH_CAP: usize = 256;
const MIN_AUTOMATION_PATCH_QUEUE_CAPACITY: usize = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BridgeConfig {
    pub plan_queue_capacity: usize,
    pub retired_queue_capacity: usize,
    pub command_queue_capacity: usize,
}

impl BridgeConfig {
    pub const fn new(
        plan_queue_capacity: usize,
        retired_queue_capacity: usize,
        command_queue_capacity: usize,
    ) -> Self {
        Self {
            plan_queue_capacity,
            retired_queue_capacity,
            command_queue_capacity,
        }
    }

    pub const fn standard() -> Self {
        Self {
            plan_queue_capacity: 8,
            retired_queue_capacity: 8,
            command_queue_capacity: 256,
        }
    }
}

pub struct AudioEngineController {
    plan_tx: Producer<Box<CompiledRenderPlan>>,
    retired_rx: Consumer<Box<CompiledRenderPlan>>,
    lane_patch_tx: Producer<Box<CompiledAutomationLanePatch>>,
    retired_lane_rx: Consumer<Box<CompiledAutomationLanePatch>>,
    cmd_tx: Producer<EngineCommand>,
    snapshot_rx: Output<EngineSnapshot>,
}

impl AudioEngineController {
    pub fn drain_retired_plans(&mut self) -> usize {
        let mut drained = 0usize;
        while let Ok(plan) = self.retired_rx.pop() {
            drop(plan);
            drained += 1;
        }
        drained
    }

    pub fn push_plan(&mut self, plan: Box<CompiledRenderPlan>) -> Result<(), AudioError> {
        self.drain_retired_plans();
        self.push_plan_without_drain(plan)
    }

    pub fn push_plan_without_drain(
        &mut self,
        plan: Box<CompiledRenderPlan>,
    ) -> Result<(), AudioError> {
        self.plan_tx
            .push(plan)
            .map_err(|_| AudioError::PlanQueueFull)
    }

    pub fn drain_retired_automation_patches(&mut self) -> usize {
        let mut drained = 0usize;
        while let Ok(patch) = self.retired_lane_rx.pop() {
            drop(patch);
            drained += 1;
        }
        drained
    }

    pub fn push_automation_patch(
        &mut self,
        patch: Box<CompiledAutomationLanePatch>,
    ) -> Result<(), AudioError> {
        self.drain_retired_automation_patches();
        self.push_automation_patch_without_drain(patch)
    }

    pub fn push_automation_patch_without_drain(
        &mut self,
        patch: Box<CompiledAutomationLanePatch>,
    ) -> Result<(), AudioError> {
        self.lane_patch_tx
            .push(patch)
            .map_err(|_| AudioError::AutomationPatchQueueFull)
    }

    pub fn send_command(&mut self, command: EngineCommand) -> Result<(), AudioError> {
        self.cmd_tx
            .push(command)
            .map_err(|_| AudioError::CommandQueueFull)
    }

    pub fn latest_snapshot(&mut self) -> EngineSnapshot {
        *self.snapshot_rx.read()
    }
}

pub struct AudioRenderProcessor {
    sample_rate: SampleRate,
    plan_rx: Consumer<Box<CompiledRenderPlan>>,
    retired_tx: Producer<Box<CompiledRenderPlan>>,
    lane_patch_rx: Consumer<Box<CompiledAutomationLanePatch>>,
    retired_lane_tx: Producer<Box<CompiledAutomationLanePatch>>,
    cmd_rx: Consumer<EngineCommand>,
    snapshot_tx: Input<EngineSnapshot>,
    active_plan: Option<Box<CompiledRenderPlan>>,
    fading_old_plan: Option<Box<CompiledRenderPlan>>,
    crossfade_remaining: usize,
    kernel: RenderKernel,
    old_kernel: RenderKernel,
    is_playing: bool,
    block_counter: u64,
    clip_count: u64,
    nan_inf_count: u64,
    xrun_count: u64,
    swap_deferred_count: u64,
    cpu_load_ratio: f32,
    cpu_load_peak_ratio: f32,
    last_callback_frames: u32,
    callback_frame_min: u32,
    callback_frame_max: u32,
    last_snapshot: EngineSnapshot,
    crossover: ThreeBandCrossover,
    event_scratch: [KernelEvent; EVENT_SCRATCH_CAP],
    old_block_scratch: BlockOutput,
}

impl AudioRenderProcessor {
    pub const fn sample_rate(&self) -> SampleRate {
        self.sample_rate
    }

    pub fn record_xrun(&mut self) {
        self.xrun_count = self.xrun_count.saturating_add(1);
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
        }
        if elapsed_secs > 0.0 && callback_frames > 0 {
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
                if elapsed_secs > budget_secs {
                    self.record_xrun();
                }
            }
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
            self.old_kernel = self.kernel.clone();
            self.crossfade_remaining = PLAN_CROSSFADE_FRAMES;
        }
    }

    fn publish_snapshot(&mut self, out: &BlockOutput) {
        let mut peak_l = 0.0_f64;
        let mut peak_r = 0.0_f64;
        let mut sq_l = 0.0_f64;
        let mut sq_r = 0.0_f64;
        let mut low_sq = 0.0_f64;
        let mut mid_sq = 0.0_f64;
        let mut high_sq = 0.0_f64;

        for i in 0..BLOCK_FRAMES {
            let l = f64::from(out.left[i]);
            let r = f64::from(out.right[i]);

            let clean_l = if l.is_finite() {
                let a = l.abs();
                if a > peak_l {
                    peak_l = a;
                }
                if a >= 1.0 {
                    self.clip_count = self.clip_count.saturating_add(1);
                }
                sq_l += l * l;
                l
            } else {
                self.nan_inf_count = self.nan_inf_count.saturating_add(1);
                0.0
            };

            let clean_r = if r.is_finite() {
                let a = r.abs();
                if a > peak_r {
                    peak_r = a;
                }
                if a >= 1.0 {
                    self.clip_count = self.clip_count.saturating_add(1);
                }
                sq_r += r * r;
                r
            } else {
                self.nan_inf_count = self.nan_inf_count.saturating_add(1);
                0.0
            };

            let mono = 0.5 * (clean_l + clean_r);
            let (low, mid, high) = self.crossover.process_mono(mono);
            low_sq += low * low;
            mid_sq += mid * mid;
            high_sq += high * high;
        }

        let frames_f64 = BLOCK_FRAMES as f64;
        let rms_l = (sq_l / frames_f64).sqrt();
        let rms_r = (sq_r / frames_f64).sqrt();

        let mut track_meters = [ChannelMeterSnapshot::silent(); MAX_METER_TRACKS];
        let mut track_meter_count = 0usize;
        let mut bus_meters = [ChannelMeterSnapshot::silent(); MAX_METER_BUSES];
        let mut bus_meter_count = 0usize;

        if let Some(active) = self.active_plan.as_deref() {
            for meter in active.track_meters().take(MAX_METER_TRACKS) {
                track_meters[track_meter_count] = ChannelMeterSnapshot {
                    id: meter.id,
                    peak_dbfs_l: linear_to_dbfs(f64::from(meter.peak_l)) as f32,
                    peak_dbfs_r: linear_to_dbfs(f64::from(meter.peak_r)) as f32,
                    rms_dbfs_l: linear_to_dbfs(f64::from(meter.rms_l)) as f32,
                    rms_dbfs_r: linear_to_dbfs(f64::from(meter.rms_r)) as f32,
                    clipped: meter.clipped,
                };
                track_meter_count += 1;
            }
            for meter in active.bus_meters().take(MAX_METER_BUSES) {
                bus_meters[bus_meter_count] = ChannelMeterSnapshot {
                    id: meter.id,
                    peak_dbfs_l: linear_to_dbfs(f64::from(meter.peak_l)) as f32,
                    peak_dbfs_r: linear_to_dbfs(f64::from(meter.peak_r)) as f32,
                    rms_dbfs_l: linear_to_dbfs(f64::from(meter.rms_l)) as f32,
                    rms_dbfs_r: linear_to_dbfs(f64::from(meter.rms_r)) as f32,
                    clipped: meter.clipped,
                };
                bus_meter_count += 1;
            }
        }

        let snapshot = EngineSnapshot {
            playhead_frame: self.kernel.playhead().get(),
            active_revision: self.active_plan.as_ref().map_or(0, |p| p.revision().get()),
            is_playing: self.is_playing,
            loop_enabled: self.kernel.loop_region().is_some(),
            peak_l: peak_l as f32,
            peak_r: peak_r as f32,
            rms_l: rms_l as f32,
            rms_r: rms_r as f32,
            master_peak_dbfs_l: linear_to_dbfs(peak_l) as f32,
            master_peak_dbfs_r: linear_to_dbfs(peak_r) as f32,
            master_rms_dbfs_l: linear_to_dbfs(rms_l) as f32,
            master_rms_dbfs_r: linear_to_dbfs(rms_r) as f32,
            clip_count: self.clip_count,
            nan_inf_count: self.nan_inf_count,
            xrun_count: self.xrun_count,
            block_counter: self.block_counter,
            swap_deferred_count: self.swap_deferred_count,
            low_energy_dbfs: linear_to_dbfs((low_sq / frames_f64).sqrt()) as f32,
            mid_energy_dbfs: linear_to_dbfs((mid_sq / frames_f64).sqrt()) as f32,
            high_energy_dbfs: linear_to_dbfs((high_sq / frames_f64).sqrt()) as f32,
            track_meter_count: track_meter_count as u8,
            track_meters,
            bus_meter_count: bus_meter_count as u8,
            bus_meters,
            cpu_load_ratio: self.cpu_load_ratio,
            cpu_load_peak_ratio: self.cpu_load_peak_ratio,
            last_callback_frames: self.last_callback_frames,
            callback_frame_min: self.callback_frame_min,
            callback_frame_max: self.callback_frame_max,
        };
        self.last_snapshot = snapshot;
        self.snapshot_tx.write(snapshot);
    }
}

pub fn create_audio_bridge(
    sample_rate: SampleRate,
    config: BridgeConfig,
) -> (AudioEngineController, AudioRenderProcessor) {
    let (plan_tx, plan_rx) = RingBuffer::new(config.plan_queue_capacity.max(1));
    let (retired_tx, retired_rx) = RingBuffer::new(config.retired_queue_capacity.max(1));
    let patch_cap = config
        .plan_queue_capacity
        .max(MIN_AUTOMATION_PATCH_QUEUE_CAPACITY);
    let retired_patch_cap = config
        .retired_queue_capacity
        .max(MIN_AUTOMATION_PATCH_QUEUE_CAPACITY);
    let (lane_patch_tx, lane_patch_rx) = RingBuffer::new(patch_cap);
    let (retired_lane_tx, retired_lane_rx) = RingBuffer::new(retired_patch_cap);
    let (cmd_tx, cmd_rx) = RingBuffer::new(config.command_queue_capacity.max(1));
    let initial_snapshot = EngineSnapshot::initial();
    let (snapshot_tx, snapshot_rx) = TripleBuffer::new(&initial_snapshot).split();

    let controller = AudioEngineController {
        plan_tx,
        retired_rx,
        lane_patch_tx,
        retired_lane_rx,
        cmd_tx,
        snapshot_rx,
    };

    let processor = AudioRenderProcessor {
        sample_rate,
        plan_rx,
        retired_tx,
        lane_patch_rx,
        retired_lane_tx,
        cmd_rx,
        snapshot_tx,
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
    };

    (controller, processor)
}
