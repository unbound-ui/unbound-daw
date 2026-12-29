use std::time::Instant;

use unbound_daw_dsp::{BLOCK_FRAMES, BlockOutput};

use crate::bridge::AudioRenderProcessor;

#[derive(Debug, Clone)]
pub struct VariableBlockAdapter {
    block: BlockOutput,
    cursor: usize,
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

impl VariableBlockAdapter {
    pub const fn new() -> Self {
        Self {
            block: BlockOutput::zeroed(),
            cursor: BLOCK_FRAMES,
        }
    }

    pub fn fill_interleaved(
        &mut self,
        processor: &mut AudioRenderProcessor,
        output: &mut [f32],
        channels: usize,
    ) {
        let frames = self.fill_interleaved_converted_inner(processor, output, channels, |s| s);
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
        self.fill_interleaved_converted_timed(processor, output, channels, |s| s);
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
        for frame_idx in 0..frames {
            if self.cursor >= BLOCK_FRAMES {
                processor.process_block_unmeasured(&mut self.block);
                self.cursor = 0;
            }
            let l = self.block.left[self.cursor];
            let r = self.block.right[self.cursor];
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
