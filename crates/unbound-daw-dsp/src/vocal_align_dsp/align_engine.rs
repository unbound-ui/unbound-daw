use thiserror::Error;

use crate::vocal_align_dsp::mel_envelope::{DEFAULT_MEL_BANDS, MelBandpassEnvelopeExtractor};
use crate::vocal_align_dsp::sakoe_chiba_dtw::{DtwSolveParams, SakoeChibaDtwSolver};
use crate::vocal_align_dsp::transient_guard::{apply_transient_protection, detect_transients};
use crate::vocal_align_dsp::wsola_psola::{TransientFormantWarper, estimate_local_period_samples};

#[derive(Debug, Error, Clone, PartialEq)]
pub enum VocalAlignDspError {
    #[error("invalid sample rate: {0}")]
    InvalidSampleRate(u32),
    #[error("invalid mel band count: {0}")]
    InvalidMelBands(usize),
    #[error("invalid hop frames: {0}")]
    InvalidHopFrames(usize),
    #[error("invalid sakoe-chiba radius ms: {0}")]
    InvalidSakoeChibaRadiusMs(f32),
    #[error("invalid slope penalty: {0}")]
    InvalidSlopePenalty(f32),
    #[error("invalid transient protect ms: {0}")]
    InvalidTransientProtectMs(f32),
    #[error("invalid parameter '{name}' value {value}")]
    InvalidParameterRange { name: &'static str, value: f32 },
    #[error("invalid max block frames: {0}")]
    InvalidMaxBlockFrames(usize),
    #[error("empty audio input")]
    EmptyAudioInput,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VocalAlignDspConfig {
    pub sample_rate: u32,
    pub mel_bands: usize,
    pub hop_frames: usize,
    pub sakoe_chiba_radius_ms: f32,
    pub slope_penalty: f32,
    pub transient_protect_ms: f32,
    pub time_tightness: f32,
    pub pitch_tightness: f32,
    pub formant_preserve: f32,
}

impl Default for VocalAlignDspConfig {
    fn default() -> Self {
        Self {
            sample_rate: 48_000,
            mel_bands: DEFAULT_MEL_BANDS,
            hop_frames: 128,
            sakoe_chiba_radius_ms: 250.0,
            slope_penalty: 0.12,
            transient_protect_ms: 25.0,
            time_tightness: 1.0,
            pitch_tightness: 0.0,
            formant_preserve: 1.0,
        }
    }
}

impl VocalAlignDspConfig {
    pub fn validate(&self) -> Result<(), VocalAlignDspError> {
        if !(8_000..=384_000).contains(&self.sample_rate) {
            return Err(VocalAlignDspError::InvalidSampleRate(self.sample_rate));
        }
        if !(4..=64).contains(&self.mel_bands) {
            return Err(VocalAlignDspError::InvalidMelBands(self.mel_bands));
        }
        if !(16..=2048).contains(&self.hop_frames) {
            return Err(VocalAlignDspError::InvalidHopFrames(self.hop_frames));
        }
        if !self.sakoe_chiba_radius_ms.is_finite()
            || !(50.0..=500.0).contains(&self.sakoe_chiba_radius_ms)
        {
            return Err(VocalAlignDspError::InvalidSakoeChibaRadiusMs(
                self.sakoe_chiba_radius_ms,
            ));
        }
        if !self.slope_penalty.is_finite() || !(0.05..=0.25).contains(&self.slope_penalty) {
            return Err(VocalAlignDspError::InvalidSlopePenalty(self.slope_penalty));
        }
        if !self.transient_protect_ms.is_finite()
            || !(0.0..=60.0).contains(&self.transient_protect_ms)
        {
            return Err(VocalAlignDspError::InvalidTransientProtectMs(
                self.transient_protect_ms,
            ));
        }
        if !self.time_tightness.is_finite() || !(0.0..=1.0).contains(&self.time_tightness) {
            return Err(VocalAlignDspError::InvalidParameterRange {
                name: "time_tightness",
                value: self.time_tightness,
            });
        }
        if !self.pitch_tightness.is_finite() || !(0.0..=1.0).contains(&self.pitch_tightness) {
            return Err(VocalAlignDspError::InvalidParameterRange {
                name: "pitch_tightness",
                value: self.pitch_tightness,
            });
        }
        if !self.formant_preserve.is_finite() || !(0.0..=1.0).contains(&self.formant_preserve) {
            return Err(VocalAlignDspError::InvalidParameterRange {
                name: "formant_preserve",
                value: self.formant_preserve,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TimeWarpCurve {
    pub sample_rate: u32,
    pub hop_frames: usize,
    pub guide_to_dub_frames: Vec<f64>,
    pub offset_ms_per_hop: Vec<f32>,
    pub transient_flags: Vec<bool>,
}

impl TimeWarpCurve {
    pub fn eval_dub_frame(&self, guide_frame: f64) -> f64 {
        let n = self.guide_to_dub_frames.len();
        if n == 0 {
            return guide_frame.max(0.0);
        }
        if n == 1 || self.hop_frames == 0 {
            return self.guide_to_dub_frames[0];
        }
        let hop_f = self.hop_frames as f64;
        let pos = guide_frame / hop_f;
        if pos <= 0.0 {
            return (self.guide_to_dub_frames[0] + guide_frame).max(0.0);
        }
        let last_idx = n - 1;
        if pos >= last_idx as f64 {
            let extra = guide_frame - (last_idx as f64) * hop_f;
            return (self.guide_to_dub_frames[last_idx] + extra).max(0.0);
        }
        let i0 = pos.floor() as usize;
        let i1 = (i0 + 1).min(last_idx);
        let frac = (pos - i0 as f64).clamp(0.0, 1.0);
        self.guide_to_dub_frames[i0] * (1.0 - frac) + self.guide_to_dub_frames[i1] * frac
    }

    pub fn local_rate_at(&self, guide_frame: u64) -> f64 {
        let n = self.guide_to_dub_frames.len();
        if n <= 1 || self.hop_frames == 0 {
            return 1.0;
        }
        let idx = ((guide_frame as usize) / self.hop_frames).min(n - 2);
        let delta = self.guide_to_dub_frames[idx + 1] - self.guide_to_dub_frames[idx];
        (delta / (self.hop_frames as f64)).clamp(0.25, 4.0)
    }

    pub fn is_transient_at(&self, guide_frame: u64) -> bool {
        if self.transient_flags.is_empty() || self.hop_frames == 0 {
            return false;
        }
        let idx = ((guide_frame as usize) / self.hop_frames).min(self.transient_flags.len() - 1);
        self.transient_flags[idx]
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PitchAlignContour {
    pub hop_frames: usize,
    pub pitch_ratios: Vec<f32>,
}

#[derive(Debug, Clone)]
pub struct VocalAlignAnalyzer {
    config: VocalAlignDspConfig,
    extractor: MelBandpassEnvelopeExtractor,
    dtw: SakoeChibaDtwSolver,
}

impl VocalAlignAnalyzer {
    pub fn new(config: VocalAlignDspConfig) -> Result<Self, VocalAlignDspError> {
        config.validate()?;
        let extractor = MelBandpassEnvelopeExtractor::new(
            config.sample_rate,
            config.mel_bands,
            config.hop_frames,
        );
        Ok(Self {
            config,
            extractor,
            dtw: SakoeChibaDtwSolver::new(),
        })
    }

    pub fn config(&self) -> VocalAlignDspConfig {
        self.config
    }

    pub fn solve_warp_curve(
        &mut self,
        guide_mono: &[f32],
        dub_mono: &[f32],
    ) -> Result<TimeWarpCurve, VocalAlignDspError> {
        if guide_mono.is_empty() || dub_mono.is_empty() {
            return Err(VocalAlignDspError::EmptyAudioInput);
        }

        let guide_feat = self.extractor.extract(guide_mono);
        let dub_feat = self.extractor.extract(dub_mono);
        let radius_hops = (((self.config.sakoe_chiba_radius_ms as f64)
            * 0.001
            * (self.config.sample_rate as f64))
            / (self.config.hop_frames as f64))
            .round()
            .max(1.0) as usize;

        let mut guide_to_dub_frames = self.dtw.solve_mapping(
            &guide_feat,
            &dub_feat,
            DtwSolveParams {
                radius_hops,
                slope_penalty: self.config.slope_penalty,
                time_tightness: self.config.time_tightness,
                dub_total_samples: dub_mono.len(),
                hop_frames: self.config.hop_frames,
            },
        );

        let transient_flags = detect_transients(
            &guide_feat,
            self.config.sample_rate,
            self.config.hop_frames,
            self.config.transient_protect_ms,
        );

        if self.config.time_tightness > 0.0 && self.config.transient_protect_ms > 0.0 {
            apply_transient_protection(
                &mut guide_to_dub_frames,
                &transient_flags,
                self.config.hop_frames,
                dub_mono.len(),
            );
        }

        let sr_ms = 1000.0 / (self.config.sample_rate as f64);
        let mut offset_ms_per_hop = Vec::with_capacity(guide_to_dub_frames.len());
        for (i, &dub_frame) in guide_to_dub_frames.iter().enumerate() {
            let guide_frame = (i * self.config.hop_frames) as f64;
            offset_ms_per_hop.push(((dub_frame - guide_frame) * sr_ms) as f32);
        }

        Ok(TimeWarpCurve {
            sample_rate: self.config.sample_rate,
            hop_frames: self.config.hop_frames,
            guide_to_dub_frames,
            offset_ms_per_hop,
            transient_flags,
        })
    }

    pub fn solve_pitch_contour(
        &self,
        guide_mono: &[f32],
        dub_mono: &[f32],
        curve: &TimeWarpCurve,
    ) -> Result<PitchAlignContour, VocalAlignDspError> {
        if guide_mono.is_empty() || dub_mono.is_empty() {
            return Err(VocalAlignDspError::EmptyAudioInput);
        }
        let n = curve.guide_to_dub_frames.len();
        let mut pitch_ratios = Vec::with_capacity(n);
        for i in 0..n {
            if curve.transient_flags.get(i).copied().unwrap_or(false) {
                pitch_ratios.push(1.0);
                continue;
            }
            let guide_pos = (i * curve.hop_frames) as f64;
            let dub_pos = curve.guide_to_dub_frames[i];
            let p_guide = estimate_local_period_samples(guide_mono, guide_pos, curve.sample_rate);
            let p_dub = estimate_local_period_samples(dub_mono, dub_pos, curve.sample_rate);
            let raw = if p_guide > 1.0 && p_dub > 1.0 {
                (p_dub / p_guide).clamp(0.75, 1.33)
            } else {
                1.0
            };
            pitch_ratios.push(raw as f32);
        }

        Ok(PitchAlignContour {
            hop_frames: curve.hop_frames,
            pitch_ratios,
        })
    }
}

#[derive(Debug, Clone, Default)]
pub struct VocalAlignWarper {
    inner: TransientFormantWarper,
}

impl VocalAlignWarper {
    pub fn new(config: VocalAlignDspConfig) -> Result<Self, VocalAlignDspError> {
        config.validate()?;
        Ok(Self {
            inner: TransientFormantWarper::new(config.formant_preserve, config.pitch_tightness),
        })
    }

    pub fn set_formant_preserve(&mut self, formant_preserve: f32) {
        self.inner.set_formant_preserve(formant_preserve);
    }

    pub fn set_pitch_tightness(&mut self, pitch_tightness: f32) {
        self.inner.set_pitch_tightness(pitch_tightness);
    }

    pub fn set_pitch_contour(&mut self, contour: &PitchAlignContour) {
        self.inner
            .set_pitch_ratios(&contour.pitch_ratios, contour.hop_frames);
    }

    pub fn clear_pitch_contour(&mut self) {
        self.inner.clear_pitch_ratios();
    }

    pub fn prepare(
        &mut self,
        sample_rate: u32,
        max_block_frames: usize,
    ) -> Result<(), VocalAlignDspError> {
        self.inner.prepare(sample_rate, max_block_frames)
    }

    pub fn reset(&mut self) {
        self.inner.reset();
    }

    pub fn render_block(
        &mut self,
        dub_source: &[f32],
        curve: &TimeWarpCurve,
        start_guide_frame: u64,
        out_block: &mut [f32],
    ) {
        self.inner
            .render_block(dub_source, curve, start_guide_frame, out_block);
    }

    pub fn render_offline(
        &mut self,
        dub_source: &[f32],
        curve: &TimeWarpCurve,
        out_full: &mut [f32],
    ) {
        self.inner.render_offline(dub_source, curve, out_full);
    }
}
