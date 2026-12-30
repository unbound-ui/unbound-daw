use std::time::Instant;

use unbound_daw_dsp::{BLOCK_FRAMES, BlockOutput};

use crate::bridge::AudioRenderProcessor;
use crate::direct_monitor::{
    BufferSwitchCrossfader, BufferSwitchError, BufferSwitchOutcome, BufferTier, CrossfadeCurve,
    DirectMonitorBus, MAX_SWITCH_RENDER_FRAMES, MonitorMixStats, ScheduleOutcome,
    SubblockScheduler,
};

pub struct VariableBlockAdapter {
    block: BlockOutput,
    cursor: usize,
    subblock_scheduler: SubblockScheduler,
    buffer_switch: BufferSwitchCrossfader,
    direct_monitor: Option<DirectMonitorBus>,
    monitor_scratch_l: [f32; MAX_SWITCH_RENDER_FRAMES],
    monitor_scratch_r: [f32; MAX_SWITCH_RENDER_FRAMES],
}

#[inline]
pub fn f32_to_sanitized_f32_sample(sample: f32) -> f32 {
    if sample.is_finite() {
        sample.clamp(-1.0, 1.0)
    } else {
        0.0
    }
}

pub fn f32_to_i16_sample(sample: f32) -> i16 {
    if !sample.is_finite() {
        return 0;
    }
    let clamped = sample.clamp(-1.0, 1.0);
    if clamped >= 1.0 {
        i16::MAX
    } else if clamped <= -1.0 {
        i16::MIN
    } else {
        (clamped * 32767.0).round() as i16
    }
}

pub fn f32_to_u16_sample(sample: f32) -> u16 {
    let signed = i32::from(f32_to_i16_sample(sample));
    (signed + 32768) as u16
}

pub fn f32_to_i32_sample(sample: f32) -> i32 {
    if !sample.is_finite() {
        return 0;
    }
    let clamped = f64::from(sample.clamp(-1.0, 1.0));
    if clamped >= 1.0 {
        i32::MAX
    } else if clamped <= -1.0 {
        i32::MIN
    } else {
        (clamped * f64::from(i32::MAX)).round() as i32
    }
}

pub fn f32_to_f64_sample(sample: f32) -> f64 {
    if sample.is_finite() {
        f64::from(sample)
    } else {
        0.0
    }
}

fn default_buffer_switch() -> BufferSwitchCrossfader {
    match BufferSwitchCrossfader::new(
        48_000,
        BufferTier::Frames128,
        CrossfadeCurve::EqualPowerCosine,
    ) {
        Ok(fader) => fader,
        Err(_) => unreachable!(),
    }
}

fn fill_planar_from_processor(
    processor: &mut AudioRenderProcessor,
    block: &mut BlockOutput,
    cursor: &mut usize,
    dst_l: &mut [f32],
    dst_r: &mut [f32],
) {
    let frames = dst_l.len().min(dst_r.len());
    for i in 0..frames {
        if *cursor >= BLOCK_FRAMES {
            processor.process_block_unmeasured(block);
            *cursor = 0;
        }
        dst_l[i] = f32_to_sanitized_f32_sample(block.left[*cursor]);
        dst_r[i] = f32_to_sanitized_f32_sample(block.right[*cursor]);
        *cursor += 1;
    }
}

impl VariableBlockAdapter {
    pub fn new() -> Self {
        Self {
            block: BlockOutput::zeroed(),
            cursor: BLOCK_FRAMES,
            subblock_scheduler: SubblockScheduler::standard(),
            buffer_switch: default_buffer_switch(),
            direct_monitor: None,
            monitor_scratch_l: [0.0; MAX_SWITCH_RENDER_FRAMES],
            monitor_scratch_r: [0.0; MAX_SWITCH_RENDER_FRAMES],
        }
    }

    pub fn with_buffer_tier(sample_rate_hz: u32, tier: BufferTier) -> Self {
        let mut adapter = Self::new();
        if let Ok(fader) =
            BufferSwitchCrossfader::new(sample_rate_hz, tier, CrossfadeCurve::EqualPowerCosine)
        {
            adapter.buffer_switch = fader;
        }
        let max_sub = tier.frames_usize().clamp(8, 64);
        let _ = adapter.subblock_scheduler.set_max_subblock_frames(max_sub);
        adapter
    }

    pub fn attach_direct_monitor(&mut self, bus: DirectMonitorBus) {
        self.direct_monitor = Some(bus);
    }

    pub fn take_direct_monitor(&mut self) -> Option<DirectMonitorBus> {
        self.direct_monitor.take()
    }

    pub fn direct_monitor_mut(&mut self) -> Option<&mut DirectMonitorBus> {
        self.direct_monitor.as_mut()
    }

    pub const fn active_buffer_tier(&self) -> BufferTier {
        self.buffer_switch.active_tier()
    }

    pub const fn is_buffer_switching(&self) -> bool {
        self.buffer_switch.is_crossfading()
    }

    pub const fn subblock_scheduler(&self) -> &SubblockScheduler {
        &self.subblock_scheduler
    }

    pub fn request_buffer_tier_switch(
        &mut self,
        target_tier: BufferTier,
    ) -> Result<bool, BufferSwitchError> {
        let initiated = self.buffer_switch.request_switch(target_tier)?;
        if initiated {
            let max_sub = target_tier.frames_usize().clamp(8, 64);
            let _ = self.subblock_scheduler.set_max_subblock_frames(max_sub);
            if let Some(bus) = self.direct_monitor.as_mut() {
                bus.set_active_buffer_tier(target_tier);
            }
        }
        Ok(initiated)
    }

    pub fn fill_planar_with_switch(
        &mut self,
        processor: &mut AudioRenderProcessor,
        out_l: &mut [f32],
        out_r: &mut [f32],
    ) -> Result<BufferSwitchOutcome, BufferSwitchError> {
        let frames = out_l.len().min(out_r.len());
        let render_len = frames.min(MAX_SWITCH_RENDER_FRAMES);
        fill_planar_from_processor(
            processor,
            &mut self.block,
            &mut self.cursor,
            &mut self.monitor_scratch_l[..render_len],
            &mut self.monitor_scratch_r[..render_len],
        );
        let src_l = &self.monitor_scratch_l[..render_len];
        let src_r = &self.monitor_scratch_r[..render_len];
        let outcome = self.buffer_switch.process_block(
            &mut out_l[..frames],
            &mut out_r[..frames],
            frames,
            |_tier, _abs_frame, dst_l, dst_r| {
                let n = dst_l.len().min(dst_r.len()).min(src_l.len());
                dst_l[..n].copy_from_slice(&src_l[..n]);
                dst_r[..n].copy_from_slice(&src_r[..n]);
            },
            |_tier, _abs_frame, dst_l, dst_r| {
                let n = dst_l.len().min(dst_r.len()).min(src_l.len());
                dst_l[..n].copy_from_slice(&src_l[..n]);
                dst_r[..n].copy_from_slice(&src_r[..n]);
            },
        )?;
        if let Some(bus) = self.direct_monitor.as_mut() {
            let _ = bus.mix_into_output(&mut out_l[..frames], &mut out_r[..frames], frames);
        }
        Ok(outcome)
    }

    pub fn schedule_subblocks(
        &mut self,
        processor: &mut AudioRenderProcessor,
        out_l: &mut [f32],
        out_r: &mut [f32],
    ) -> ScheduleOutcome {
        let frames = out_l.len().min(out_r.len());
        let block = &mut self.block;
        let cursor = &mut self.cursor;
        let outcome = self
            .subblock_scheduler
            .process_callback(frames, |slice| {
                let end = slice.offset + slice.len;
                fill_planar_from_processor(
                    processor,
                    block,
                    cursor,
                    &mut out_l[slice.offset..end],
                    &mut out_r[slice.offset..end],
                );
            });
        if let Some(bus) = self.direct_monitor.as_mut() {
            let _ = bus.mix_into_output(&mut out_l[..frames], &mut out_r[..frames], frames);
        }
        outcome
    }

    pub fn fill_interleaved(
        &mut self,
        processor: &mut AudioRenderProcessor,
        output: &mut [f32],
        channels: usize,
    ) {
        let frames = self.fill_interleaved_converted_inner(
            processor,
            output,
            channels,
            f32_to_sanitized_f32_sample,
        );
        if frames > 0 {
            processor.record_callback_metrics(frames as u32, 0.0);
        }
    }

    pub fn fill_interleaved_timed(
        &mut self,
        processor: &mut AudioRenderProcessor,
        output: &mut [f32],
        channels: usize,
    ) {
        self.fill_interleaved_converted_timed(
            processor,
            output,
            channels,
            f32_to_sanitized_f32_sample,
        );
    }

    pub fn fill_interleaved_i16_timed(
        &mut self,
        processor: &mut AudioRenderProcessor,
        output: &mut [i16],
        channels: usize,
    ) {
        self.fill_interleaved_converted_timed(processor, output, channels, f32_to_i16_sample);
    }

    pub fn fill_interleaved_u16_timed(
        &mut self,
        processor: &mut AudioRenderProcessor,
        output: &mut [u16],
        channels: usize,
    ) {
        self.fill_interleaved_converted_timed(processor, output, channels, f32_to_u16_sample);
    }

    pub fn fill_interleaved_i32_timed(
        &mut self,
        processor: &mut AudioRenderProcessor,
        output: &mut [i32],
        channels: usize,
    ) {
        self.fill_interleaved_converted_timed(processor, output, channels, f32_to_i32_sample);
    }

    pub fn fill_interleaved_f64_timed(
        &mut self,
        processor: &mut AudioRenderProcessor,
        output: &mut [f64],
        channels: usize,
    ) {
        self.fill_interleaved_converted_timed(processor, output, channels, f32_to_f64_sample);
    }

    fn fill_interleaved_converted_timed<T, F>(
        &mut self,
        processor: &mut AudioRenderProcessor,
        output: &mut [T],
        channels: usize,
        convert: F,
    ) where
        F: FnMut(f32) -> T,
    {
        let start = Instant::now();
        let frames = self.fill_interleaved_converted_inner(processor, output, channels, convert);
        if frames > 0 {
            processor.record_callback_metrics(frames as u32, start.elapsed().as_secs_f64());
        }
    }

    fn fill_interleaved_converted_inner<T, F>(
        &mut self,
        processor: &mut AudioRenderProcessor,
        output: &mut [T],
        channels: usize,
        mut convert: F,
    ) -> usize
    where
        F: FnMut(f32) -> T,
    {
        if channels == 0 {
            return 0;
        }
        let frames = output.len() / channels;
        if self.direct_monitor.is_none() {
            for frame_idx in 0..frames {
                if self.cursor >= BLOCK_FRAMES {
                    processor.process_block_unmeasured(&mut self.block);
                    self.cursor = 0;
                }
                let l = f32_to_sanitized_f32_sample(self.block.left[self.cursor]);
                let r = f32_to_sanitized_f32_sample(self.block.right[self.cursor]);
                self.cursor += 1;

                let base = frame_idx * channels;
                if channels == 1 {
                    output[base] = convert(0.5 * (l + r));
                } else {
                    output[base] = convert(l);
                    output[base + 1] = convert(r);
                    for extra in 2..channels {
                        output[base + extra] = convert(0.0);
                    }
                }
            }
            return frames;
        }

        let mut offset = 0usize;
        while offset < frames {
            let chunk = (frames - offset).min(MAX_SWITCH_RENDER_FRAMES);
            fill_planar_from_processor(
                processor,
                &mut self.block,
                &mut self.cursor,
                &mut self.monitor_scratch_l[..chunk],
                &mut self.monitor_scratch_r[..chunk],
            );
            if let Some(bus) = self.direct_monitor.as_mut() {
                let _: MonitorMixStats = bus.mix_into_output(
                    &mut self.monitor_scratch_l[..chunk],
                    &mut self.monitor_scratch_r[..chunk],
                    chunk,
                );
            }
            for i in 0..chunk {
                let l = f32_to_sanitized_f32_sample(self.monitor_scratch_l[i]);
                let r = f32_to_sanitized_f32_sample(self.monitor_scratch_r[i]);
                let base = (offset + i) * channels;
                if channels == 1 {
                    output[base] = convert(0.5 * (l + r));
                } else {
                    output[base] = convert(l);
                    output[base + 1] = convert(r);
                    for extra in 2..channels {
                        output[base + extra] = convert(0.0);
                    }
                }
            }
            offset += chunk;
        }
        frames
    }

    pub fn fill_interleaved_stereo(
        &mut self,
        processor: &mut AudioRenderProcessor,
        output: &mut [f32],
    ) {
        self.fill_interleaved(processor, output, 2);
    }

    pub fn fill_interleaved_stereo_timed(
        &mut self,
        processor: &mut AudioRenderProcessor,
        output: &mut [f32],
    ) {
        self.fill_interleaved_timed(processor, output, 2);
    }
}

impl Default for VariableBlockAdapter {
    fn default() -> Self {
        Self::new()
    }
}
