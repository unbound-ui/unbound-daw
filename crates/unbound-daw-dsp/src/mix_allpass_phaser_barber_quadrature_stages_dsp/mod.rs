#![cfg_attr(not(test), no_std)]

use core::fmt;

const MAX_VOICES: usize = 8;
const MAX_STAGES: usize = 12;
const HILBERT_STAGES: usize = 4;
const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_FREQ_FLOOR_HZ: f64 = 20.0;
const MIN_RATE_HZ: f64 = 0.01;
const MAX_RATE_HZ: f64 = 20.0;
const MAX_FEEDBACK: f64 = 0.95;
const DENORMAL_FLOOR: f64 = 1.0e-24;
const PI: f64 = core::f64::consts::PI;
const TAU: f64 = core::f64::consts::TAU;
const FRAC_PI_2: f64 = core::f64::consts::FRAC_PI_2;
const LN_2: f64 = core::f64::consts::LN_2;
const LN_10: f64 = core::f64::consts::LN_10;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

const HILBERT_COEFFS_I: [f64; HILBERT_STAGES] = [
    0.692_387_8,
    0.936_065_432_295_9,
    0.988_229_522_686_0,
    0.998_748_845_273_7,
];

const HILBERT_COEFFS_Q: [f64; HILBERT_STAGES] = [
    0.402_192_116_242_6,
    0.856_171_088_242_0,
    0.972_290_954_565_1,
    0.995_288_479_127_8,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PhaserError {
    InvalidSampleRate,
    InvalidStageCount,
    InvalidVoiceCount,
    InvalidRate,
    InvalidFrequencyRange,
    InvalidFeedback,
    InvalidWetMix,
    InvalidStereoOffset,
    InvalidQuadratureDepth,
    InvalidSoftClipDrive,
    ChannelOutOfRange,
    MismatchedBufferLengths,
    OddInterleavedLength,
    OutputBufferTooSmall,
    NonFiniteParameter,
}

impl PhaserError {
    pub fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须在 8000 至 384000 Hz 范围内",
            Self::InvalidStageCount => "每个声部的全通阶数必须为 2 至 12 之间的偶数",
            Self::InvalidVoiceCount => "理发店杆并发声部数量必须在 2 至 8 范围内",
            Self::InvalidRate => "调制速率必须在 0.01 至 20.0 Hz 范围内",
            Self::InvalidFrequencyRange => {
                "扫频频率下限必须不低于 20 Hz 且严格低于上限与奈奎斯特安全边界"
            }
            Self::InvalidFeedback => "反馈系数必须在 -0.95 至 0.95 范围内",
            Self::InvalidWetMix => "干湿比必须在 0.0 至 1.0 范围内",
            Self::InvalidStereoOffset => "立体声相位偏移必须在 0.0 至 0.5 范围内",
            Self::InvalidQuadratureDepth => "正交调制深度必须在 0.0 至 1.0 范围内",
            Self::InvalidSoftClipDrive => "软限幅驱动必须在 0.0 至 1.0 范围内",
            Self::ChannelOutOfRange => "声道索引超出立体声范围",
            Self::MismatchedBufferLengths => "左右声道缓冲区长度不一致",
            Self::OddInterleavedLength => "交错立体声缓冲区长度必须为偶数",
            Self::OutputBufferTooSmall => "输出缓冲区容量不足以容纳全部声部",
            Self::NonFiniteParameter => "参数包含非有限浮点数",
        }
    }
}

impl fmt::Display for PhaserError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SweepDirection {
    Ascending,
    Descending,
    Alternating,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowShape {
    Hann,
    Triangle,
    Tukey,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OutputMode {
    WetDryMix,
    NotchOnly,
    HilbertQuadrature,
    BarberpoleStereo,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BarberpolePreset {
    SubtleWarm,
    ClassicUpward,
    DeepDownward,
    WideQuadrature,
    JetFeedback,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BarberpoleConfig {
    pub sample_rate_hz: f64,
    pub stages_per_voice: usize,
    pub voice_count: usize,
    pub rate_hz: f64,
    pub min_freq_hz: f64,
    pub max_freq_hz: f64,
    pub feedback: f64,
    pub wet_mix: f64,
    pub stereo_phase_offset: f64,
    pub quadrature_depth: f64,
    pub direction: SweepDirection,
    pub window: WindowShape,
    pub output_mode: OutputMode,
    pub soft_clip_drive: f64,
}

impl BarberpoleConfig {
    pub fn preset(preset: BarberpolePreset, sample_rate_hz: f64) -> Self {
        match preset {
            BarberpolePreset::SubtleWarm => Self {
                sample_rate_hz,
                stages_per_voice: 4,
                voice_count: 3,
                rate_hz: 0.18,
                min_freq_hz: 160.0,
                max_freq_hz: 1_800.0,
                feedback: 0.25,
                wet_mix: 0.45,
                stereo_phase_offset: 0.25,
                quadrature_depth: 0.5,
                direction: SweepDirection::Ascending,
                window: WindowShape::Hann,
                output_mode: OutputMode::WetDryMix,
                soft_clip_drive: 0.15,
            },
            BarberpolePreset::ClassicUpward => Self {
                sample_rate_hz,
                stages_per_voice: 6,
                voice_count: 4,
                rate_hz: 0.35,
                min_freq_hz: 120.0,
                max_freq_hz: 3_600.0,
                feedback: 0.55,
                wet_mix: 0.65,
                stereo_phase_offset: 0.25,
                quadrature_depth: 0.75,
                direction: SweepDirection::Ascending,
                window: WindowShape::Hann,
                output_mode: OutputMode::BarberpoleStereo,
                soft_clip_drive: 0.25,
            },
            BarberpolePreset::DeepDownward => Self {
                sample_rate_hz,
                stages_per_voice: 8,
                voice_count: 4,
                rate_hz: 0.28,
                min_freq_hz: 90.0,
                max_freq_hz: 4_200.0,
                feedback: 0.65,
                wet_mix: 0.7,
                stereo_phase_offset: 0.25,
                quadrature_depth: 0.8,
                direction: SweepDirection::Descending,
                window: WindowShape::Tukey,
                output_mode: OutputMode::BarberpoleStereo,
                soft_clip_drive: 0.3,
            },
            BarberpolePreset::WideQuadrature => Self {
                sample_rate_hz,
                stages_per_voice: 6,
                voice_count: 6,
                rate_hz: 0.42,
                min_freq_hz: 100.0,
                max_freq_hz: 5_000.0,
                feedback: 0.48,
                wet_mix: 0.6,
                stereo_phase_offset: 0.25,
                quadrature_depth: 1.0,
                direction: SweepDirection::Alternating,
                window: WindowShape::Hann,
                output_mode: OutputMode::HilbertQuadrature,
                soft_clip_drive: 0.2,
            },
            BarberpolePreset::JetFeedback => Self {
                sample_rate_hz,
                stages_per_voice: 12,
                voice_count: 4,
                rate_hz: 0.6,
                min_freq_hz: 80.0,
                max_freq_hz: 6_000.0,
                feedback: 0.88,
                wet_mix: 0.78,
                stereo_phase_offset: 0.25,
                quadrature_depth: 0.9,
                direction: SweepDirection::Ascending,
                window: WindowShape::Tukey,
                output_mode: OutputMode::NotchOnly,
                soft_clip_drive: 0.6,
            },
        }
    }

    pub fn validate(&self) -> Result<(), PhaserError> {
        let params = [
            self.sample_rate_hz,
            self.rate_hz,
            self.min_freq_hz,
            self.max_freq_hz,
            self.feedback,
            self.wet_mix,
            self.stereo_phase_offset,
            self.quadrature_depth,
            self.soft_clip_drive,
        ];
        for v in params {
            if !v.is_finite() {
                return Err(PhaserError::NonFiniteParameter);
            }
        }
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&self.sample_rate_hz) {
            return Err(PhaserError::InvalidSampleRate);
        }
        if self.stages_per_voice < 2
            || self.stages_per_voice > MAX_STAGES
            || self.stages_per_voice % 2 != 0
        {
            return Err(PhaserError::InvalidStageCount);
        }
        if self.voice_count < 2 || self.voice_count > MAX_VOICES {
            return Err(PhaserError::InvalidVoiceCount);
        }
        if !(MIN_RATE_HZ..=MAX_RATE_HZ).contains(&self.rate_hz) {
            return Err(PhaserError::InvalidRate);
        }
        let nyquist_limit = self.sample_rate_hz * 0.45;
        if self.min_freq_hz < MIN_FREQ_FLOOR_HZ
            || self.max_freq_hz <= self.min_freq_hz
            || self.max_freq_hz > nyquist_limit
        {
            return Err(PhaserError::InvalidFrequencyRange);
        }
        if !(-MAX_FEEDBACK..=MAX_FEEDBACK).contains(&self.feedback) {
            return Err(PhaserError::InvalidFeedback);
        }
        if !(0.0..=1.0).contains(&self.wet_mix) {
            return Err(PhaserError::InvalidWetMix);
        }
        if !(0.0..=0.5).contains(&self.stereo_phase_offset) {
            return Err(PhaserError::InvalidStereoOffset);
        }
        if !(0.0..=1.0).contains(&self.quadrature_depth) {
            return Err(PhaserError::InvalidQuadratureDepth);
        }
        if !(0.0..=1.0).contains(&self.soft_clip_drive) {
            return Err(PhaserError::InvalidSoftClipDrive);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AllpassStage {
    coeff: f64,
    z1: f64,
}

impl AllpassStage {
    pub fn new(coeff: f64) -> Self {
        Self {
            coeff: clamp_f64(coeff, -0.999_9, 0.999_9),
            z1: 0.0,
        }
    }

    pub fn coefficient(&self) -> f64 {
        self.coeff
    }

    pub fn set_cutoff_hz(&mut self, cutoff_hz: f64, sample_rate_hz: f64) {
        let safe_sr = if sample_rate_hz > MIN_SAMPLE_RATE_HZ {
            sample_rate_hz
        } else {
            MIN_SAMPLE_RATE_HZ
        };
        let safe_fc = clamp_f64(cutoff_hz, MIN_FREQ_FLOOR_HZ, safe_sr * 0.45);
        let t = tan_f64(PI * safe_fc / safe_sr);
        let a = (t - 1.0) / (t + 1.0);
        self.coeff = clamp_f64(a, -0.999_9, 0.999_9);
    }

    pub fn process(&mut self, input: f64) -> f64 {
        let x = sanitize_sample(input);
        let y = sanitize_sample(self.coeff * x + self.z1);
        self.z1 = sanitize_sample(x - self.coeff * y);
        y
    }

    pub fn phase_response_rad(&self, freq_hz: f64, sample_rate_hz: f64) -> f64 {
        let w = TAU * clamp_f64(freq_hz, 0.0, sample_rate_hz * 0.5) / sample_rate_hz;
        let cw = cos_f64(w);
        let sw = sin_f64(w);
        let a = self.coeff;
        let num_re = a + cw;
        let num_im = -sw;
        let den_re = 1.0 + a * cw;
        let den_im = -a * sw;
        let den_mag_sq = den_re * den_re + den_im * den_im;
        if den_mag_sq <= 1.0e-24 {
            return 0.0;
        }
        let re = (num_re * den_re + num_im * den_im) / den_mag_sq;
        let im = (num_im * den_re - num_re * den_im) / den_mag_sq;
        atan2_f64(im, re)
    }

    pub fn magnitude_response(&self, freq_hz: f64, sample_rate_hz: f64) -> f64 {
        let w = TAU * clamp_f64(freq_hz, 0.0, sample_rate_hz * 0.5) / sample_rate_hz;
        let cw = cos_f64(w);
        let sw = sin_f64(w);
        let a = self.coeff;
        let num_re = a + cw;
        let num_im = -sw;
        let den_re = 1.0 + a * cw;
        let den_im = -a * sw;
        let num_sq = num_re * num_re + num_im * num_im;
        let den_sq = den_re * den_re + den_im * den_im;
        if den_sq <= 1.0e-24 {
            return 1.0;
        }
        sqrt_f64(num_sq / den_sq)
    }

    pub fn reset(&mut self) {
        self.z1 = 0.0;
    }
}

#[derive(Clone, Copy, Debug)]
pub struct QuadratureHilbertPair {
    chain_i: [AllpassStage; HILBERT_STAGES],
    chain_q: [AllpassStage; HILBERT_STAGES],
    prev_i: f64,
}

impl QuadratureHilbertPair {
    pub fn new() -> Self {
        let mut chain_i = [AllpassStage::new(0.0); HILBERT_STAGES];
        let mut chain_q = [AllpassStage::new(0.0); HILBERT_STAGES];
        let mut idx = 0;
        while idx < HILBERT_STAGES {
            chain_i[idx] = AllpassStage::new(HILBERT_COEFFS_I[idx] * HILBERT_COEFFS_I[idx]);
            chain_q[idx] = AllpassStage::new(HILBERT_COEFFS_Q[idx] * HILBERT_COEFFS_Q[idx]);
            idx += 1;
        }
        Self {
            chain_i,
            chain_q,
            prev_i: 0.0,
        }
    }

    pub fn process(&mut self, input: f64) -> (f64, f64) {
        let x = sanitize_sample(input);
        let mut out_i = x;
        let mut out_q = x;
        let mut idx = 0;
        while idx < HILBERT_STAGES {
            out_i = self.chain_i[idx].process(out_i);
            out_q = self.chain_q[idx].process(out_q);
            idx += 1;
        }
        let aligned_i = self.prev_i;
        self.prev_i = out_i;
        (aligned_i, out_q)
    }

    pub fn phase_delta_rad(&self, freq_hz: f64, sample_rate_hz: f64) -> f64 {
        let w = TAU * clamp_f64(freq_hz, 0.0, sample_rate_hz * 0.5) / sample_rate_hz;
        let mut phase_i = -w;
        let mut phase_q = 0.0;
        let mut idx = 0;
        while idx < HILBERT_STAGES {
            phase_i += self.chain_i[idx].phase_response_rad(freq_hz, sample_rate_hz);
            phase_q += self.chain_q[idx].phase_response_rad(freq_hz, sample_rate_hz);
            idx += 1;
        }
        wrap_signed_pi(phase_q - phase_i)
    }

    pub fn reset(&mut self) {
        let mut idx = 0;
        while idx < HILBERT_STAGES {
            self.chain_i[idx].reset();
            self.chain_q[idx].reset();
            idx += 1;
        }
        self.prev_i = 0.0;
    }
}

impl Default for QuadratureHilbertPair {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Clone, Copy, Debug)]
struct PhaserVoice {
    stages: [AllpassStage; MAX_STAGES],
    feedback_state: f64,
    last_cutoff_hz: f64,
    last_weight: f64,
}

impl PhaserVoice {
    fn new() -> Self {
        Self {
            stages: [AllpassStage::new(0.0); MAX_STAGES],
            feedback_state: 0.0,
            last_cutoff_hz: 440.0,
            last_weight: 0.0,
        }
    }

    fn reset(&mut self) {
        let mut idx = 0;
        while idx < MAX_STAGES {
            self.stages[idx].reset();
            idx += 1;
        }
        self.feedback_state = 0.0;
    }

    fn process_sample(
        &mut self,
        input: f64,
        cutoff_hz: f64,
        sample_rate_hz: f64,
        stage_count: usize,
        feedback: f64,
        soft_clip_drive: f64,
    ) -> f64 {
        let driven = if soft_clip_drive > 0.0 {
            let k = 1.0 + soft_clip_drive * 3.0;
            tanh_f64(self.feedback_state * k) / tanh_f64(k)
        } else {
            self.feedback_state
        };
        let mut sig = sanitize_sample(input + feedback * driven);
        let mut idx = 0;
        while idx < stage_count {
            self.stages[idx].set_cutoff_hz(cutoff_hz, sample_rate_hz);
            sig = self.stages[idx].process(sig);
            idx += 1;
        }
        self.feedback_state = sanitize_sample(sig);
        self.last_cutoff_hz = cutoff_hz;
        sig
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PhaserHealthReport {
    pub max_abs_output: f64,
    pub nan_or_inf_sanitized: u64,
    pub processed_frames: u64,
    pub active_voice_count: usize,
    pub active_stage_count: usize,
    pub weight_sum_deviation: f64,
    pub fingerprint: u64,
}

#[derive(Clone, Debug)]
pub struct BarberpolePhaser {
    config: BarberpoleConfig,
    phase: f64,
    voices_left: [PhaserVoice; MAX_VOICES],
    voices_right: [PhaserVoice; MAX_VOICES],
    hilbert_left: QuadratureHilbertPair,
    hilbert_right: QuadratureHilbertPair,
    max_abs_output: f64,
    nan_or_inf_sanitized: u64,
    processed_frames: u64,
    last_weight_sum_deviation: f64,
}

impl BarberpolePhaser {
    pub fn new(config: BarberpoleConfig) -> Result<Self, PhaserError> {
        config.validate()?;
        Ok(Self {
            config,
            phase: 0.0,
            voices_left: [PhaserVoice::new(); MAX_VOICES],
            voices_right: [PhaserVoice::new(); MAX_VOICES],
            hilbert_left: QuadratureHilbertPair::new(),
            hilbert_right: QuadratureHilbertPair::new(),
            max_abs_output: 0.0,
            nan_or_inf_sanitized: 0,
            processed_frames: 0,
            last_weight_sum_deviation: 0.0,
        })
    }

    pub fn from_preset(preset: BarberpolePreset, sample_rate_hz: f64) -> Result<Self, PhaserError> {
        Self::new(BarberpoleConfig::preset(preset, sample_rate_hz))
    }

    pub fn config(&self) -> &BarberpoleConfig {
        &self.config
    }

    pub fn update_config(&mut self, config: BarberpoleConfig) -> Result<(), PhaserError> {
        config.validate()?;
        self.config = config;
        Ok(())
    }

    pub fn reset(&mut self) {
        self.phase = 0.0;
        let mut v = 0;
        while v < MAX_VOICES {
            self.voices_left[v].reset();
            self.voices_right[v].reset();
            v += 1;
        }
        self.hilbert_left.reset();
        self.hilbert_right.reset();
        self.max_abs_output = 0.0;
        self.nan_or_inf_sanitized = 0;
        self.processed_frames = 0;
        self.last_weight_sum_deviation = 0.0;
    }

    pub fn process_sample_stereo(&mut self, left: f64, right: f64) -> (f64, f64) {
        if !left.is_finite() {
            self.nan_or_inf_sanitized = self.nan_or_inf_sanitized.saturating_add(1);
        }
        if !right.is_finite() {
            self.nan_or_inf_sanitized = self.nan_or_inf_sanitized.saturating_add(1);
        }
        let dry_l = sanitize_sample(left);
        let dry_r = sanitize_sample(right);
        let sr = self.config.sample_rate_hz;
        let voice_count = self.config.voice_count;
        let stage_count = self.config.stages_per_voice;
        let min_log = ln_f64(self.config.min_freq_hz);
        let max_log = ln_f64(self.config.max_freq_hz);
        let span_log = max_log - min_log;

        let (wet_in_l, wet_in_r) = match self.config.output_mode {
            OutputMode::HilbertQuadrature => {
                let (li, lq) = self.hilbert_left.process(dry_l);
                let (ri, rq) = self.hilbert_right.process(dry_r);
                let qd = self.config.quadrature_depth;
                (
                    li * (1.0 - qd * 0.5) + lq * (qd * 0.5),
                    ri * (1.0 - qd * 0.5) - rq * (qd * 0.5),
                )
            }
            _ => (dry_l, dry_r),
        };

        let mut acc_l = 0.0;
        let mut acc_r = 0.0;
        let mut weight_sum_l = 0.0;
        let mut weight_sum_r = 0.0;

        let mut v = 0;
        while v < voice_count {
            let offset = (v as f64) / (voice_count as f64);
            let dir_sign = match self.config.direction {
                SweepDirection::Ascending => 1.0,
                SweepDirection::Descending => -1.0,
                SweepDirection::Alternating => {
                    if v % 2 == 0 {
                        1.0
                    } else {
                        -1.0
                    }
                }
            };
            let phase_l = wrap_unit_phase(self.phase * dir_sign + offset);
            let phase_r =
                wrap_unit_phase(self.phase * dir_sign + offset + self.config.stereo_phase_offset);

            let quad_mod_l =
                sin_f64(TAU * (self.phase + offset)) * 0.08 * self.config.quadrature_depth;
            let quad_mod_r =
                cos_f64(TAU * (self.phase + offset)) * 0.08 * self.config.quadrature_depth;

            let sweep_l = clamp_f64(phase_l + quad_mod_l, 0.0, 1.0);
            let sweep_r = clamp_f64(phase_r + quad_mod_r, 0.0, 1.0);

            let fc_l = exp_f64(min_log + span_log * sweep_l);
            let fc_r = exp_f64(min_log + span_log * sweep_r);

            let wl = evaluate_window(self.config.window, phase_l);
            let wr = evaluate_window(self.config.window, phase_r);

            let out_vl = self.voices_left[v].process_sample(
                wet_in_l,
                fc_l,
                sr,
                stage_count,
                self.config.feedback,
                self.config.soft_clip_drive,
            );
            let out_vr = self.voices_right[v].process_sample(
                wet_in_r,
                fc_r,
                sr,
                stage_count,
                self.config.feedback,
                self.config.soft_clip_drive,
            );

            self.voices_left[v].last_weight = wl;
            self.voices_right[v].last_weight = wr;

            acc_l += out_vl * wl;
            acc_r += out_vr * wr;
            weight_sum_l += wl;
            weight_sum_r += wr;
            v += 1;
        }

        let norm_l = if weight_sum_l > 1.0e-9 {
            acc_l / weight_sum_l
        } else {
            0.0
        };
        let norm_r = if weight_sum_r > 1.0e-9 {
            acc_r / weight_sum_r
        } else {
            0.0
        };

        let expected_weight_sum = (voice_count as f64) * 0.5;
        let dev_l = abs_f64(weight_sum_l - expected_weight_sum);
        let dev_r = abs_f64(weight_sum_r - expected_weight_sum);
        let dev = if dev_l > dev_r { dev_l } else { dev_r };
        if dev > self.last_weight_sum_deviation {
            self.last_weight_sum_deviation = dev;
        }

        let (out_l, out_r) = match self.config.output_mode {
            OutputMode::WetDryMix => {
                let m = self.config.wet_mix;
                (
                    dry_l * (1.0 - m) + norm_l * m,
                    dry_r * (1.0 - m) + norm_r * m,
                )
            }
            OutputMode::NotchOnly => (0.5 * (dry_l - norm_l), 0.5 * (dry_r - norm_r)),
            OutputMode::HilbertQuadrature => {
                let m = self.config.wet_mix;
                let (hl_i, hl_q) = self.hilbert_left.process(norm_l);
                let (hr_i, hr_q) = self.hilbert_right.process(norm_r);
                let q = self.config.quadrature_depth;
                let ql = hl_i * (1.0 - q * 0.5) + hl_q * (q * 0.5);
                let qr = hr_i * (1.0 - q * 0.5) - hr_q * (q * 0.5);
                (dry_l * (1.0 - m) + ql * m, dry_r * (1.0 - m) + qr * m)
            }
            OutputMode::BarberpoleStereo => {
                let m = self.config.wet_mix;
                let mix_l = dry_l * (1.0 - m) + norm_l * m;
                let mix_r = dry_r * (1.0 - m) + norm_r * m;
                let q = self.config.quadrature_depth * 0.25;
                (mix_l + (norm_r - norm_l) * q, mix_r + (norm_l - norm_r) * q)
            }
        };

        let clean_l = sanitize_sample(out_l);
        let clean_r = sanitize_sample(out_r);
        let peak_l = abs_f64(clean_l);
        let peak_r = abs_f64(clean_r);
        let frame_peak = if peak_l > peak_r { peak_l } else { peak_r };
        if frame_peak > self.max_abs_output {
            self.max_abs_output = frame_peak;
        }

        self.phase = wrap_unit_phase(self.phase + self.config.rate_hz / sr);
        self.processed_frames = self.processed_frames.saturating_add(1);
        (clean_l, clean_r)
    }

    pub fn process_block_stereo(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
    ) -> Result<(), PhaserError> {
        if left.len() != right.len() {
            return Err(PhaserError::MismatchedBufferLengths);
        }
        let mut idx = 0;
        while idx < left.len() {
            let (ol, or) = self.process_sample_stereo(left[idx], right[idx]);
            left[idx] = ol;
            right[idx] = or;
            idx += 1;
        }
        Ok(())
    }

    pub fn process_interleaved_stereo(&mut self, buf: &mut [f64]) -> Result<(), PhaserError> {
        if buf.len() % 2 != 0 {
            return Err(PhaserError::OddInterleavedLength);
        }
        let mut idx = 0;
        while idx < buf.len() {
            let (ol, or) = self.process_sample_stereo(buf[idx], buf[idx + 1]);
            buf[idx] = ol;
            buf[idx + 1] = or;
            idx += 2;
        }
        Ok(())
    }

    pub fn current_voice_frequencies(
        &self,
        channel: usize,
        out: &mut [f64],
    ) -> Result<usize, PhaserError> {
        if channel > 1 {
            return Err(PhaserError::ChannelOutOfRange);
        }
        if out.len() < self.config.voice_count {
            return Err(PhaserError::OutputBufferTooSmall);
        }
        let voices = if channel == 0 {
            &self.voices_left
        } else {
            &self.voices_right
        };
        let mut idx = 0;
        while idx < self.config.voice_count {
            out[idx] = voices[idx].last_cutoff_hz;
            idx += 1;
        }
        Ok(self.config.voice_count)
    }

    pub fn current_voice_weights(
        &self,
        channel: usize,
        out: &mut [f64],
    ) -> Result<usize, PhaserError> {
        if channel > 1 {
            return Err(PhaserError::ChannelOutOfRange);
        }
        if out.len() < self.config.voice_count {
            return Err(PhaserError::OutputBufferTooSmall);
        }
        let voices = if channel == 0 {
            &self.voices_left
        } else {
            &self.voices_right
        };
        let mut idx = 0;
        while idx < self.config.voice_count {
            out[idx] = voices[idx].last_weight;
            idx += 1;
        }
        Ok(self.config.voice_count)
    }

    pub fn theoretical_notch_count(&self) -> usize {
        self.config.stages_per_voice / 2
    }

    pub fn allpass_cascade_phase_rad(&self, freq_hz: f64, cutoff_hz: f64) -> f64 {
        let mut stage = AllpassStage::new(0.0);
        stage.set_cutoff_hz(cutoff_hz, self.config.sample_rate_hz);
        let single = stage.phase_response_rad(freq_hz, self.config.sample_rate_hz);
        single * (self.config.stages_per_voice as f64)
    }

    pub fn estimate_state_fingerprint(&self) -> u64 {
        let mut hash = FNV_OFFSET_BASIS;
        hash = fnv_update_f64(hash, self.config.sample_rate_hz);
        hash = fnv_update_u64(hash, self.config.stages_per_voice as u64);
        hash = fnv_update_u64(hash, self.config.voice_count as u64);
        hash = fnv_update_f64(hash, self.config.rate_hz);
        hash = fnv_update_f64(hash, self.config.min_freq_hz);
        hash = fnv_update_f64(hash, self.config.max_freq_hz);
        hash = fnv_update_f64(hash, self.config.feedback);
        hash = fnv_update_f64(hash, self.config.wet_mix);
        hash = fnv_update_f64(hash, self.config.stereo_phase_offset);
        hash = fnv_update_f64(hash, self.config.quadrature_depth);
        hash = fnv_update_f64(hash, self.phase);
        hash = fnv_update_u64(hash, self.processed_frames);
        let mut v = 0;
        while v < self.config.voice_count {
            hash = fnv_update_f64(hash, self.voices_left[v].last_cutoff_hz);
            hash = fnv_update_f64(hash, self.voices_right[v].last_cutoff_hz);
            hash = fnv_update_f64(hash, self.voices_left[v].feedback_state);
            hash = fnv_update_f64(hash, self.voices_right[v].feedback_state);
            v += 1;
        }
        hash
    }

    pub fn evaluate_health_report(&self) -> PhaserHealthReport {
        PhaserHealthReport {
            max_abs_output: self.max_abs_output,
            nan_or_inf_sanitized: self.nan_or_inf_sanitized,
            processed_frames: self.processed_frames,
            active_voice_count: self.config.voice_count,
            active_stage_count: self.config.stages_per_voice,
            weight_sum_deviation: self.last_weight_sum_deviation,
            fingerprint: self.estimate_state_fingerprint(),
        }
    }
}

pub fn evaluate_window(shape: WindowShape, phase: f64) -> f64 {
    let p = wrap_unit_phase(phase);
    match shape {
        WindowShape::Hann => 0.5 * (1.0 - cos_f64(TAU * p)),
        WindowShape::Triangle => {
            if p < 0.5 {
                2.0 * p
            } else {
                2.0 * (1.0 - p)
            }
        }
        WindowShape::Tukey => {
            let alpha = 0.5;
            if p < alpha * 0.5 {
                0.5 * (1.0 + cos_f64(TAU * (p / alpha - 0.5)))
            } else if p <= 1.0 - alpha * 0.5 {
                1.0
            } else {
                0.5 * (1.0 + cos_f64(TAU * ((p - 1.0) / alpha + 0.5)))
            }
        }
    }
}

pub fn sanitize_sample(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    if abs_f64(x) < DENORMAL_FLOOR { 0.0 } else { x }
}

fn clamp_f64(x: f64, lo: f64, hi: f64) -> f64 {
    if x < lo {
        lo
    } else if x > hi {
        hi
    } else {
        x
    }
}

fn abs_f64(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
}

fn floor_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    let max_safe = 4_503_599_627_370_496.0;
    if abs_f64(x) >= max_safe {
        return x;
    }
    let t = x as i64;
    let tf = t as f64;
    if tf > x { tf - 1.0 } else { tf }
}

fn wrap_unit_phase(phase: f64) -> f64 {
    if !phase.is_finite() {
        return 0.0;
    }
    let r = phase - floor_f64(phase);
    if r >= 1.0 {
        0.0
    } else if r < 0.0 {
        r + 1.0
    } else {
        r
    }
}

fn wrap_signed_pi(angle: f64) -> f64 {
    let mut a = angle;
    while a > PI {
        a -= TAU;
    }
    while a < -PI {
        a += TAU;
    }
    a
}

fn sin_f64(x: f64) -> f64 {
    let k = floor_f64((x + PI) / TAU);
    let mut r = x - k * TAU;
    if r > FRAC_PI_2 {
        r = PI - r;
    } else if r < -FRAC_PI_2 {
        r = -PI - r;
    }
    let r2 = r * r;
    let mut term = r;
    let mut sum = term;
    let mut n = 1;
    while n <= 9 {
        let d1 = (2 * n) as f64;
        let d2 = (2 * n + 1) as f64;
        term = -term * r2 / (d1 * d2);
        sum += term;
        n += 1;
    }
    sum
}

fn cos_f64(x: f64) -> f64 {
    sin_f64(x + FRAC_PI_2)
}

fn tan_f64(x: f64) -> f64 {
    let s = sin_f64(x);
    let c = cos_f64(x);
    if abs_f64(c) < 1.0e-12 {
        if s >= 0.0 { 1.0e12 } else { -1.0e12 }
    } else {
        s / c
    }
}

fn exp_f64(x: f64) -> f64 {
    if x <= -700.0 {
        return 0.0;
    }
    if x >= 700.0 {
        return 1.0e304;
    }
    let k_f = floor_f64(x / LN_2 + 0.5);
    let k = k_f as i64;
    let r = x - k_f * LN_2;
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut n = 1;
    while n <= 16 {
        term *= r / (n as f64);
        sum += term;
        n += 1;
    }
    let exp_bits = ((k + 1023) as u64) << 52;
    sum * f64::from_bits(exp_bits)
}

fn ln_f64(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return 0.0;
    }
    let bits = x.to_bits();
    let raw_exp = ((bits >> 52) & 0x7ff) as i64;
    let mut exp = raw_exp - 1023;
    let mut mant = f64::from_bits((bits & 0x000f_ffff_ffff_ffff) | 0x3ff0_0000_0000_0000);
    if mant > 1.414_213_562_373_095_1 {
        mant *= 0.5;
        exp += 1;
    }
    let u = (mant - 1.0) / (mant + 1.0);
    let u2 = u * u;
    let mut pow = u;
    let mut sum = u;
    let mut k = 1;
    while k <= 14 {
        pow *= u2;
        sum += pow / ((2 * k + 1) as f64);
        k += 1;
    }
    2.0 * sum + (exp as f64) * LN_2
}

fn sqrt_f64(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return 0.0;
    }
    let mut g = f64::from_bits((x.to_bits() >> 1) + 0x1ff8_0000_0000_0000);
    let mut i = 0;
    while i < 6 {
        g = 0.5 * (g + x / g);
        i += 1;
    }
    g
}

fn tanh_f64(x: f64) -> f64 {
    if x >= 20.0 {
        return 1.0;
    }
    if x <= -20.0 {
        return -1.0;
    }
    let e2 = exp_f64(2.0 * x);
    (e2 - 1.0) / (e2 + 1.0)
}

fn atan_f64(x: f64) -> f64 {
    if abs_f64(x) > 1.0 {
        let sign = if x > 0.0 { 1.0 } else { -1.0 };
        return sign * FRAC_PI_2 - atan_f64(1.0 / x);
    }
    let sqrt3 = 1.732_050_807_568_877_2;
    let pi_6 = PI / 6.0;
    let abs_x = abs_f64(x);
    if abs_x > 0.267_949_192_431_122_7 {
        let sign = if x > 0.0 { 1.0 } else { -1.0 };
        let reduced = (sqrt3 * abs_x - 1.0) / (sqrt3 + abs_x);
        return sign * (pi_6 + atan_f64(reduced));
    }
    let x2 = x * x;
    let mut pow = x;
    let mut sum = x;
    let mut n = 1;
    while n <= 12 {
        pow = -pow * x2;
        sum += pow / ((2 * n + 1) as f64);
        n += 1;
    }
    sum
}

fn atan2_f64(y: f64, x: f64) -> f64 {
    if x > 0.0 {
        atan_f64(y / x)
    } else if x < 0.0 && y >= 0.0 {
        atan_f64(y / x) + PI
    } else if x < 0.0 && y < 0.0 {
        atan_f64(y / x) - PI
    } else if y > 0.0 {
        FRAC_PI_2
    } else if y < 0.0 {
        -FRAC_PI_2
    } else {
        0.0
    }
}

pub fn log10_f64(x: f64) -> f64 {
    ln_f64(x) / LN_10
}

fn fnv_update_u64(mut hash: u64, value: u64) -> u64 {
    let bytes = value.to_le_bytes();
    let mut idx = 0;
    while idx < bytes.len() {
        hash ^= bytes[idx] as u64;
        hash = hash.wrapping_mul(FNV_PRIME);
        idx += 1;
    }
    hash
}

fn fnv_update_f64(hash: u64, value: f64) -> u64 {
    fnv_update_u64(hash, value.to_bits())
}

#[cfg(test)]
mod tests;
