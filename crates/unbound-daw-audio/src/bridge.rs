use rtrb::{Consumer, Producer, RingBuffer};
use triple_buffer::{Input, Output, TripleBuffer};
use unbound_daw_core::timebase::{SampleFrame, SampleRate};
use unbound_daw_dsp::{
    BLOCK_FRAMES, BlockOutput, CompiledRenderPlan, KernelEvent, RenderKernel, ThreeBandCrossover,
    linear_to_dbfs,
};

use crate::backend::AudioError;
use crate::command::EngineCommand;
use crate::snapshot::EngineSnapshot;

pub const PLAN_CROSSFADE_FRAMES: usize = 64;
const EVENT_SCRATCH_CAP: usize = 256;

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

    pub fn process_block(&mut self, out: &mut BlockOutput) {
        self.try_retire_old_plan();
        self.try_swap_plan();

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
        let snapshot = EngineSnapshot {
            playhead_frame: self.kernel.playhead().get(),
            active_revision: self.active_plan.as_ref().map_or(0, |p| p.revision().get()),
            is_playing: self.is_playing,
            loop_enabled: self.kernel.loop_region().is_some(),
            peak_l: peak_l as f32,
            peak_r: peak_r as f32,
            rms_l: (sq_l / frames_f64).sqrt() as f32,
            rms_r: (sq_r / frames_f64).sqrt() as f32,
            clip_count: self.clip_count,
            nan_inf_count: self.nan_inf_count,
            xrun_count: self.xrun_count,
            block_counter: self.block_counter,
            swap_deferred_count: self.swap_deferred_count,
            low_energy_dbfs: linear_to_dbfs((low_sq / frames_f64).sqrt()) as f32,
            mid_energy_dbfs: linear_to_dbfs((mid_sq / frames_f64).sqrt()) as f32,
            high_energy_dbfs: linear_to_dbfs((high_sq / frames_f64).sqrt()) as f32,
        };
        self.snapshot_tx.write(snapshot);
    }
}

pub fn create_audio_bridge(
    sample_rate: SampleRate,
    config: BridgeConfig,
) -> (AudioEngineController, AudioRenderProcessor) {
    let (plan_tx, plan_rx) = RingBuffer::new(config.plan_queue_capacity.max(1));
    let (retired_tx, retired_rx) = RingBuffer::new(config.retired_queue_capacity.max(1));
    let (cmd_tx, cmd_rx) = RingBuffer::new(config.command_queue_capacity.max(1));
    let (snapshot_tx, snapshot_rx) = TripleBuffer::new(&EngineSnapshot::initial()).split();

    let controller = AudioEngineController {
        plan_tx,
        retired_rx,
        cmd_tx,
        snapshot_rx,
    };

    let processor = AudioRenderProcessor {
        sample_rate,
        plan_rx,
        retired_tx,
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
        crossover: ThreeBandCrossover::new(sample_rate),
        event_scratch: [KernelEvent::AllNotesOff; EVENT_SCRATCH_CAP],
        old_block_scratch: BlockOutput::zeroed(),
    };

    (controller, processor)
}
