use crate::smoother::flush_denormal;
use crate::vocal_clean_dsp::classifier::DetectedVocalClass;
use crate::vocal_clean_dsp::comp_crossfade::{CompCrossfadeSlice, QuickSwipeCrossfadeRenderer};
use crate::vocal_clean_dsp::de_breath::{
    DEFAULT_DE_BREATH_RAMP_MS, DeBreathKernel, sanitize_sample,
};
use crate::vocal_clean_dsp::de_ess::{DEFAULT_DE_ESS_CROSSOVER_HZ, Lr8Crossover};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SegmentGainInstruction {
    pub start_frame: u64,
    pub end_frame: u64,
    pub class: DetectedVocalClass,
    pub gain_linear: f32,
    pub split_band_only: bool,
}

#[derive(Debug, Clone)]
pub struct VocalCleanProcessor {
    sample_rate: u32,
    max_block_frames: usize,
    de_breath: DeBreathKernel,
    crossover: Lr8Crossover,
    comp_renderer: QuickSwipeCrossfadeRenderer,
    scratch_low: Vec<f32>,
    scratch_high: Vec<f32>,
}

impl Default for VocalCleanProcessor {
    fn default() -> Self {
        let mut processor = Self {
            sample_rate: 48_000,
            max_block_frames: crate::BLOCK_FRAMES,
            de_breath: DeBreathKernel::default(),
            crossover: Lr8Crossover::default(),
            comp_renderer: QuickSwipeCrossfadeRenderer::new(),
            scratch_low: Vec::new(),
            scratch_high: Vec::new(),
        };
        processor.prepare(48_000, crate::BLOCK_FRAMES);
        processor
    }
}

impl VocalCleanProcessor {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn prepare(&mut self, sample_rate: u32, max_block_frames: usize) {
        let sr = sample_rate.max(1);
        let cap = max_block_frames.max(1);
        self.sample_rate = sr;
        self.max_block_frames = cap;
        self.de_breath.prepare(sr, DEFAULT_DE_BREATH_RAMP_MS);
        self.crossover.prepare(sr, DEFAULT_DE_ESS_CROSSOVER_HZ);
        self.scratch_low.resize(cap, 0.0);
        self.scratch_high.resize(cap, 0.0);
        self.reset();
    }

    pub fn reset(&mut self) {
        self.crossover.reset();
        self.scratch_low.fill(0.0);
        self.scratch_high.fill(0.0);
    }

    pub const fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    pub const fn max_block_frames(&self) -> usize {
        self.max_block_frames
    }

    pub fn process_clean_block(
        &mut self,
        input: &[f32],
        start_frame: u64,
        instructions: &[SegmentGainInstruction],
        output: &mut [f32],
    ) {
        let len = input.len().min(output.len());
        let has_split_band = instructions.iter().any(|inst| inst.split_band_only);
        for idx in 0..len {
            let frame = start_frame.saturating_add(idx as u64);
            let x = f64::from(sanitize_sample(input[idx]));

            let mut full_gain = 1.0_f64;
            let mut hf_gain = 1.0_f64;
            for inst in instructions {
                if frame < inst.start_frame || frame >= inst.end_frame {
                    continue;
                }
                let g = self.de_breath.gain_at_frame(
                    frame,
                    inst.start_frame,
                    inst.end_frame,
                    inst.gain_linear,
                );
                if inst.split_band_only {
                    hf_gain *= g;
                } else {
                    full_gain *= g;
                }
            }

            let y = if has_split_band {
                let (low, high) = self.crossover.split(x);
                (low + high * hf_gain) * full_gain
            } else {
                x * full_gain
            };
            output[idx] = flush_denormal(y) as f32;
        }
    }

    pub fn process_clean_offline(
        &mut self,
        input: &[f32],
        instructions: &[SegmentGainInstruction],
        output: &mut [f32],
    ) {
        self.reset();
        self.process_clean_block(input, 0, instructions, output);
    }

    pub fn render_comp_block(
        &mut self,
        take_buffers: &[&[f32]],
        slices: &[CompCrossfadeSlice],
        start_frame: u64,
        output: &mut [f32],
    ) {
        self.comp_renderer
            .render_block(take_buffers, slices, start_frame, output);
    }

    pub fn render_comp_offline(
        &mut self,
        take_buffers: &[&[f32]],
        slices: &[CompCrossfadeSlice],
        output: &mut [f32],
    ) {
        self.comp_renderer
            .render_offline(take_buffers, slices, output);
    }
}
