mod fft;
pub mod scale;
mod shifter;
pub mod yin;

use thiserror::Error;

use crate::smoother::ParamSmoother;
pub use scale::{
    NoteRoot, QuantizeResult, RetuneEngine, RetuneStepParams, ScalePreset, ScaleQuantizer,
};
use shifter::PhaseVocoderChannel;
pub use yin::{YinConfig, YinDetection, YinPitchDetector};

pub const MIN_FORMANT_SHIFT_SEMITONES: f64 = -12.0;
pub const MAX_FORMANT_SHIFT_SEMITONES: f64 = 12.0;
pub const MIN_TRANSPOSE_SEMITONES: f64 = -24.0;
pub const MAX_TRANSPOSE_SEMITONES: f64 = 24.0;
pub const MIN_DETUNE_CENTS: f64 = -100.0;
pub const MAX_DETUNE_CENTS: f64 = 100.0;

#[derive(Debug, Error, Clone, PartialEq)]
pub enum PitchCorrectError {
    #[error("invalid sample rate: {0}")]
    InvalidSampleRate(u32),
    #[error("invalid parameter '{name}': {value}")]
    InvalidParam { name: &'static str, value: f64 },
    #[error("mismatched stereo channel lengths: left={left}, right={right}")]
    ChannelLengthMismatch { left: usize, right: usize },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PitchCorrectConfig {
    pub sample_rate_hz: u32,
    pub root: NoteRoot,
    pub scale: ScalePreset,
    pub reference_a4_hz: f64,
    pub retune_speed_ms: f64,
    pub humanize: f64,
    pub correction_amount: f64,
    pub transpose_semitones: f64,
    pub detune_cents: f64,
    pub preserve_formants: bool,
    pub formant_shift_semitones: f64,
    pub mix: f64,
    pub aperiodicity_threshold: f64,
    pub min_rms_dbfs: f64,
    pub min_freq_hz: f64,
    pub max_freq_hz: f64,
    pub hysteresis_frames: u32,
}

impl PitchCorrectConfig {
    pub fn new(sample_rate_hz: u32) -> Self {
        Self {
            sample_rate_hz,
            root: NoteRoot::C,
            scale: ScalePreset::Chromatic,
            reference_a4_hz: 440.0,
            retune_speed_ms: 15.0,
            humanize: 0.0,
            correction_amount: 1.0,
            transpose_semitones: 0.0,
            detune_cents: 0.0,
            preserve_formants: true,
            formant_shift_semitones: 0.0,
            mix: 1.0,
            aperiodicity_threshold: 0.15,
            min_rms_dbfs: -55.0,
            min_freq_hz: 65.0,
            max_freq_hz: 1_050.0,
            hysteresis_frames: 2,
        }
    }

    pub fn validate(&self) -> Result<(), PitchCorrectError> {
        if !(8_000..=384_000).contains(&self.sample_rate_hz) {
            return Err(PitchCorrectError::InvalidSampleRate(self.sample_rate_hz));
        }
        if !self.reference_a4_hz.is_finite() || !(400.0..=480.0).contains(&self.reference_a4_hz) {
            return Err(PitchCorrectError::InvalidParam {
                name: "reference_a4_hz",
                value: self.reference_a4_hz,
            });
        }
        if !self.retune_speed_ms.is_finite() || !(0.0..=2_000.0).contains(&self.retune_speed_ms) {
            return Err(PitchCorrectError::InvalidParam {
                name: "retune_speed_ms",
                value: self.retune_speed_ms,
            });
        }
        if !self.humanize.is_finite() || !(0.0..=1.0).contains(&self.humanize) {
            return Err(PitchCorrectError::InvalidParam {
                name: "humanize",
                value: self.humanize,
            });
        }
        if !self.correction_amount.is_finite() || !(0.0..=1.0).contains(&self.correction_amount) {
            return Err(PitchCorrectError::InvalidParam {
                name: "correction_amount",
                value: self.correction_amount,
            });
        }
        if !self.transpose_semitones.is_finite()
            || !(MIN_TRANSPOSE_SEMITONES..=MAX_TRANSPOSE_SEMITONES)
                .contains(&self.transpose_semitones)
        {
            return Err(PitchCorrectError::InvalidParam {
                name: "transpose_semitones",
                value: self.transpose_semitones,
            });
        }
        if !self.detune_cents.is_finite()
            || !(MIN_DETUNE_CENTS..=MAX_DETUNE_CENTS).contains(&self.detune_cents)
        {
            return Err(PitchCorrectError::InvalidParam {
                name: "detune_cents",
                value: self.detune_cents,
            });
        }
        if !self.formant_shift_semitones.is_finite()
            || !(MIN_FORMANT_SHIFT_SEMITONES..=MAX_FORMANT_SHIFT_SEMITONES)
                .contains(&self.formant_shift_semitones)
        {
            return Err(PitchCorrectError::InvalidParam {
                name: "formant_shift_semitones",
                value: self.formant_shift_semitones,
            });
        }
        if !self.mix.is_finite() || !(0.0..=1.0).contains(&self.mix) {
            return Err(PitchCorrectError::InvalidParam {
                name: "mix",
                value: self.mix,
            });
        }
        if !self.aperiodicity_threshold.is_finite()
            || !(0.01..=0.8).contains(&self.aperiodicity_threshold)
        {
            return Err(PitchCorrectError::InvalidParam {
                name: "aperiodicity_threshold",
                value: self.aperiodicity_threshold,
            });
        }
        if !self.min_rms_dbfs.is_finite() || !(-120.0..=0.0).contains(&self.min_rms_dbfs) {
            return Err(PitchCorrectError::InvalidParam {
                name: "min_rms_dbfs",
                value: self.min_rms_dbfs,
            });
        }
        if !self.min_freq_hz.is_finite()
            || !self.max_freq_hz.is_finite()
            || self.min_freq_hz < 20.0
            || self.max_freq_hz <= self.min_freq_hz + 10.0
            || self.max_freq_hz > f64::from(self.sample_rate_hz) * 0.45
        {
            return Err(PitchCorrectError::InvalidParam {
                name: "min_freq_hz/max_freq_hz",
                value: self.min_freq_hz,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct PitchCorrectTelemetry {
    pub fundamental_hz: f64,
    pub target_hz: f64,
    pub cents_deviation: f64,
    pub confidence: f64,
    pub is_voiced: bool,
    pub applied_pitch_ratio: f64,
    pub applied_formant_shift_semitones: f64,
}

#[derive(Debug, Clone)]
pub struct PitchCorrector {
    config: PitchCorrectConfig,
    yin: YinPitchDetector,
    quantizer: ScaleQuantizer,
    retune: RetuneEngine,
    left_shifter: PhaseVocoderChannel,
    right_shifter: PhaseVocoderChannel,
    yin_ring: Vec<f64>,
    yin_write: usize,
    yin_frame: Vec<f64>,
    dry_delay_l: Vec<f64>,
    dry_delay_r: Vec<f64>,
    dry_pos: usize,
    hop_size: usize,
    hop_counter: usize,
    hop_duration_ms: f64,
    current_pitch_ratio: f64,
    formant_smoother: ParamSmoother,
    mix_smoother: ParamSmoother,
    last_telemetry: PitchCorrectTelemetry,
}

impl PitchCorrector {
    pub fn new(config: PitchCorrectConfig) -> Result<Self, PitchCorrectError> {
        config.validate()?;
        let sr = f64::from(config.sample_rate_hz);
        let yin_cfg = YinConfig {
            sample_rate_hz: sr,
            min_freq_hz: config.min_freq_hz,
            max_freq_hz: config.max_freq_hz,
            aperiodicity_threshold: config.aperiodicity_threshold,
            min_rms_dbfs: config.min_rms_dbfs,
            hysteresis_frames: config.hysteresis_frames,
        };
        let yin = YinPitchDetector::new(yin_cfg);
        let yin_len = yin.frame_len();
        let quantizer = ScaleQuantizer::new(config.root, config.scale, config.reference_a4_hz);
        let retune = RetuneEngine::new();
        let left_shifter = PhaseVocoderChannel::new(config.sample_rate_hz);
        let right_shifter = PhaseVocoderChannel::new(config.sample_rate_hz);
        let latency = left_shifter.latency_samples();
        let hop_size = left_shifter.hop_size();
        let hop_duration_ms = ((hop_size as f64) / sr) * 1_000.0;
        let formant_smoother = ParamSmoother::new(config.formant_shift_semitones, 8.0, sr);
        let mix_smoother = ParamSmoother::new(config.mix, 8.0, sr);
        Ok(Self {
            config,
            yin,
            quantizer,
            retune,
            left_shifter,
            right_shifter,
            yin_ring: vec![0.0; yin_len],
            yin_write: 0,
            yin_frame: vec![0.0; yin_len],
            dry_delay_l: vec![0.0; latency],
            dry_delay_r: vec![0.0; latency],
            dry_pos: 0,
            hop_size,
            hop_counter: 0,
            hop_duration_ms,
            current_pitch_ratio: 1.0,
            formant_smoother,
            mix_smoother,
            last_telemetry: PitchCorrectTelemetry {
                applied_pitch_ratio: 1.0,
                applied_formant_shift_semitones: config.formant_shift_semitones,
                ..PitchCorrectTelemetry::default()
            },
        })
    }

    pub fn latency_samples(&self) -> usize {
        self.left_shifter.latency_samples()
    }

    pub fn config(&self) -> PitchCorrectConfig {
        self.config
    }

    pub fn last_telemetry(&self) -> PitchCorrectTelemetry {
        self.last_telemetry
    }

    pub fn set_root(&mut self, root: NoteRoot) {
        self.config.root = root;
        self.quantizer.set_root(root);
    }

    pub fn set_scale(&mut self, scale: ScalePreset) {
        self.config.scale = scale;
        self.quantizer.set_scale(scale);
    }

    pub fn set_retune_speed_ms(&mut self, retune_speed_ms: f64) {
        if retune_speed_ms.is_finite() {
            self.config.retune_speed_ms = retune_speed_ms.clamp(0.0, 2_000.0);
        }
    }

    pub fn set_humanize(&mut self, humanize: f64) {
        if humanize.is_finite() {
            self.config.humanize = humanize.clamp(0.0, 1.0);
        }
    }

    pub fn set_correction_amount(&mut self, amount: f64) {
        if amount.is_finite() {
            self.config.correction_amount = amount.clamp(0.0, 1.0);
        }
    }

    pub fn set_transpose_semitones(&mut self, transpose_semitones: f64) {
        if transpose_semitones.is_finite() {
            self.config.transpose_semitones =
                transpose_semitones.clamp(MIN_TRANSPOSE_SEMITONES, MAX_TRANSPOSE_SEMITONES);
        }
    }

    pub fn set_detune_cents(&mut self, detune_cents: f64) {
        if detune_cents.is_finite() {
            self.config.detune_cents = detune_cents.clamp(MIN_DETUNE_CENTS, MAX_DETUNE_CENTS);
        }
    }

    pub fn set_preserve_formants(&mut self, preserve: bool) {
        self.config.preserve_formants = preserve;
    }

    pub fn set_formant_shift_semitones(&mut self, semitones: f64) {
        if semitones.is_finite() {
            let clamped = semitones.clamp(MIN_FORMANT_SHIFT_SEMITONES, MAX_FORMANT_SHIFT_SEMITONES);
            self.config.formant_shift_semitones = clamped;
            self.formant_smoother.set_target(clamped);
        }
    }

    pub fn set_mix(&mut self, mix: f64) {
        if mix.is_finite() {
            let clamped = mix.clamp(0.0, 1.0);
            self.config.mix = clamped;
            self.mix_smoother.set_target(clamped);
        }
    }

    pub fn reset(&mut self) {
        self.yin.reset();
        self.retune.reset();
        self.left_shifter.reset();
        self.right_shifter.reset();
        self.yin_ring.fill(0.0);
        self.yin_write = 0;
        self.yin_frame.fill(0.0);
        self.dry_delay_l.fill(0.0);
        self.dry_delay_r.fill(0.0);
        self.dry_pos = 0;
        self.hop_counter = 0;
        self.current_pitch_ratio = 1.0;
        self.formant_smoother
            .reset(self.config.formant_shift_semitones);
        self.mix_smoother.reset(self.config.mix);
        self.last_telemetry = PitchCorrectTelemetry {
            applied_pitch_ratio: 1.0,
            applied_formant_shift_semitones: self.config.formant_shift_semitones,
            ..PitchCorrectTelemetry::default()
        };
    }

    pub fn process_block(&mut self, left: &mut [f64], right: &mut [f64]) {
        let frames = left.len().min(right.len());
        let yin_len = self.yin_ring.len();
        let delay_len = self.dry_delay_l.len();

        for i in 0..frames {
            let in_l = if left[i].is_finite() { left[i] } else { 0.0 };
            let in_r = if right[i].is_finite() { right[i] } else { 0.0 };
            let mono = 0.5 * (in_l + in_r);

            self.yin_ring[self.yin_write] = mono;
            self.yin_write += 1;
            if self.yin_write == yin_len {
                self.yin_write = 0;
            }

            let dry_l = self.dry_delay_l[self.dry_pos];
            let dry_r = self.dry_delay_r[self.dry_pos];
            self.dry_delay_l[self.dry_pos] = in_l;
            self.dry_delay_r[self.dry_pos] = in_r;
            self.dry_pos += 1;
            if self.dry_pos == delay_len {
                self.dry_pos = 0;
            }

            let formant_st = self.formant_smoother.next();
            let mix = self.mix_smoother.next();

            self.hop_counter += 1;
            if self.hop_counter == self.hop_size {
                self.hop_counter = 0;
                self.analyze_pitch_hop(formant_st);
            }

            let wet_l = self.left_shifter.process_sample(
                in_l,
                self.current_pitch_ratio,
                self.config.preserve_formants,
                formant_st,
            );
            let wet_r = self.right_shifter.process_sample(
                in_r,
                self.current_pitch_ratio,
                self.config.preserve_formants,
                formant_st,
            );

            left[i] = dry_l * (1.0 - mix) + wet_l * mix;
            right[i] = dry_r * (1.0 - mix) + wet_r * mix;
        }
    }

    pub fn process_block_f32(&mut self, left: &mut [f32], right: &mut [f32]) {
        let frames = left.len().min(right.len());
        let yin_len = self.yin_ring.len();
        let delay_len = self.dry_delay_l.len();

        for i in 0..frames {
            let in_l = if left[i].is_finite() {
                f64::from(left[i])
            } else {
                0.0
            };
            let in_r = if right[i].is_finite() {
                f64::from(right[i])
            } else {
                0.0
            };
            let mono = 0.5 * (in_l + in_r);

            self.yin_ring[self.yin_write] = mono;
            self.yin_write += 1;
            if self.yin_write == yin_len {
                self.yin_write = 0;
            }

            let dry_l = self.dry_delay_l[self.dry_pos];
            let dry_r = self.dry_delay_r[self.dry_pos];
            self.dry_delay_l[self.dry_pos] = in_l;
            self.dry_delay_r[self.dry_pos] = in_r;
            self.dry_pos += 1;
            if self.dry_pos == delay_len {
                self.dry_pos = 0;
            }

            let formant_st = self.formant_smoother.next();
            let mix = self.mix_smoother.next();

            self.hop_counter += 1;
            if self.hop_counter == self.hop_size {
                self.hop_counter = 0;
                self.analyze_pitch_hop(formant_st);
            }

            let wet_l = self.left_shifter.process_sample(
                in_l,
                self.current_pitch_ratio,
                self.config.preserve_formants,
                formant_st,
            );
            let wet_r = self.right_shifter.process_sample(
                in_r,
                self.current_pitch_ratio,
                self.config.preserve_formants,
                formant_st,
            );

            left[i] = (dry_l * (1.0 - mix) + wet_l * mix) as f32;
            right[i] = (dry_r * (1.0 - mix) + wet_r * mix) as f32;
        }
    }

    fn analyze_pitch_hop(&mut self, formant_st: f64) {
        let yin_len = self.yin_ring.len();
        let mut idx = self.yin_write;
        for slot in &mut self.yin_frame {
            *slot = self.yin_ring[idx];
            idx += 1;
            if idx == yin_len {
                idx = 0;
            }
        }
        let detection = self.yin.analyze(&self.yin_frame);
        let quantized = if detection.is_voiced {
            self.quantizer.quantize(
                detection.fundamental_hz,
                self.config.transpose_semitones,
                self.config.detune_cents,
            )
        } else {
            QuantizeResult::default()
        };
        let ratio = self.retune.step(
            detection,
            quantized,
            RetuneStepParams {
                hop_duration_ms: self.hop_duration_ms,
                retune_speed_ms: self.config.retune_speed_ms,
                humanize: self.config.humanize,
                correction_amount: self.config.correction_amount,
            },
        );
        self.current_pitch_ratio = ratio;
        self.last_telemetry = PitchCorrectTelemetry {
            fundamental_hz: detection.fundamental_hz,
            target_hz: quantized.target_hz,
            cents_deviation: quantized.cents_deviation,
            confidence: detection.confidence,
            is_voiced: detection.is_voiced,
            applied_pitch_ratio: ratio,
            applied_formant_shift_semitones: formant_st,
        };
    }
}

pub fn render_pitch_correct_offline(
    config: PitchCorrectConfig,
    left: &[f32],
    right: &[f32],
) -> Result<(Vec<f32>, Vec<f32>, PitchCorrectTelemetry), PitchCorrectError> {
    if left.len() != right.len() {
        return Err(PitchCorrectError::ChannelLengthMismatch {
            left: left.len(),
            right: right.len(),
        });
    }
    let mut engine = PitchCorrector::new(config)?;
    let mut out_l = left.to_vec();
    let mut out_r = right.to_vec();
    engine.process_block_f32(&mut out_l, &mut out_r);
    let telemetry = engine.last_telemetry();
    Ok((out_l, out_r, telemetry))
}
