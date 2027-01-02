#![cfg_attr(not(test), no_std)]

use core::error::Error;
use core::f64::consts::{LN_2, LN_10, PI};
use core::fmt;

const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
const MIN_CROSSOVER_HZ: f32 = 200.0;
const MAX_CROSSOVER_NYQUIST_RATIO: f32 = 0.48;
const MIN_DRIVE_DB: f32 = 0.0;
const MAX_DRIVE_DB: f32 = 36.0;
const MIN_OUTPUT_TRIM_DB: f32 = -24.0;
const MAX_OUTPUT_TRIM_DB: f32 = 12.0;
const DEFAULT_DC_BLOCK_HZ: f32 = 20.0;
const POST_LPF_MAX_HZ: f32 = 18_000.0;
const POST_LPF_NYQUIST_RATIO: f32 = 0.45;
const BUTTERWORTH_Q: f64 = 0.707_106_781_186_547_6;
const DENORMAL_FLOOR_F64: f64 = 1.0e-20;
const DENORMAL_FLOOR_F32: f32 = 1.0e-20;
const HARMONIC_BIAS: f64 = 0.45;
const TWO_PI: f64 = 2.0 * PI;
const HALF_PI: f64 = 0.5 * PI;
const INV_LN_2: f64 = 1.442_695_040_888_963_4;
const DB_TO_LN: f64 = LN_10 / 20.0;
const SMOOTH_MS: f32 = 5.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExciterError {
    InvalidSampleRate,
    InvalidCrossoverFreq,
    InvalidDriveDb,
    InvalidHarmonicBalance,
    InvalidMix,
    InvalidOutputTrimDb,
    InvalidChannelLayout,
}

impl ExciterError {
    pub fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为有限正数且位于 8000 Hz 至 384000 Hz 之间",
            Self::InvalidCrossoverFreq => {
                "高通分频频率必须为有限正数且位于 200 Hz 至奈奎斯特频率的 0.48 倍之间"
            }
            Self::InvalidDriveDb => "谐波激励驱动增益必须为有限值且位于 0 dB 至 36 dB 之间",
            Self::InvalidHarmonicBalance => "偶次与奇次谐波比例必须为有限值且位于 0.0 至 1.0 之间",
            Self::InvalidMix => "干湿混合比例必须为有限值且位于 0.0 至 1.0 之间",
            Self::InvalidOutputTrimDb => "输出补偿增益必须为有限值且位于 -24 dB 至 12 dB 之间",
            Self::InvalidChannelLayout => {
                "声道数量或缓冲区长度不匹配，仅支持单声道或长度一致的双声道帧"
            }
        }
    }
}

impl fmt::Display for ExciterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

impl Error for ExciterError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum HarmonicTopology {
    EvenFocused,
    OddFocused,
    #[default]
    Balanced,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PhaseAlignMode {
    Disabled,
    #[default]
    AllPassAligned,
    PolarityInverted,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ExciterParams {
    pub sample_rate: f32,
    pub crossover_hz: f32,
    pub drive_db: f32,
    pub even_amount: f32,
    pub odd_amount: f32,
    pub harmonic_mix: f32,
    pub output_trim_db: f32,
    pub topology: HarmonicTopology,
    pub phase_align: PhaseAlignMode,
}

impl Default for ExciterParams {
    fn default() -> Self {
        Self {
            sample_rate: 48_000.0,
            crossover_hz: 3_200.0,
            drive_db: 12.0,
            even_amount: 0.65,
            odd_amount: 0.35,
            harmonic_mix: 0.25,
            output_trim_db: 0.0,
            topology: HarmonicTopology::Balanced,
            phase_align: PhaseAlignMode::AllPassAligned,
        }
    }
}

impl ExciterParams {
    pub fn validate(&self) -> Result<(), ExciterError> {
        if !self.sample_rate.is_finite()
            || self.sample_rate < MIN_SAMPLE_RATE_HZ
            || self.sample_rate > MAX_SAMPLE_RATE_HZ
        {
            return Err(ExciterError::InvalidSampleRate);
        }
        let max_crossover = self.sample_rate * 0.5 * MAX_CROSSOVER_NYQUIST_RATIO;
        if !self.crossover_hz.is_finite()
            || self.crossover_hz < MIN_CROSSOVER_HZ
            || self.crossover_hz > max_crossover
        {
            return Err(ExciterError::InvalidCrossoverFreq);
        }
        if !self.drive_db.is_finite()
            || self.drive_db < MIN_DRIVE_DB
            || self.drive_db > MAX_DRIVE_DB
        {
            return Err(ExciterError::InvalidDriveDb);
        }
        if !self.even_amount.is_finite()
            || self.even_amount < 0.0
            || self.even_amount > 1.0
            || !self.odd_amount.is_finite()
            || self.odd_amount < 0.0
            || self.odd_amount > 1.0
        {
            return Err(ExciterError::InvalidHarmonicBalance);
        }
        if !self.harmonic_mix.is_finite() || self.harmonic_mix < 0.0 || self.harmonic_mix > 1.0 {
            return Err(ExciterError::InvalidMix);
        }
        if !self.output_trim_db.is_finite()
            || self.output_trim_db < MIN_OUTPUT_TRIM_DB
            || self.output_trim_db > MAX_OUTPUT_TRIM_DB
        {
            return Err(ExciterError::InvalidOutputTrimDb);
        }
        Ok(())
    }

    fn effective_harmonic_weights(&self) -> (f64, f64) {
        let even = self.even_amount.clamp(0.0, 1.0) as f64;
        let odd = self.odd_amount.clamp(0.0, 1.0) as f64;
        match self.topology {
            HarmonicTopology::EvenFocused => (even, odd * 0.2),
            HarmonicTopology::OddFocused => (even * 0.2, odd),
            HarmonicTopology::Balanced => (even, odd),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ExciterSnapshot {
    pub crossover_hz: f32,
    pub drive_linear: f32,
    pub even_weight: f32,
    pub odd_weight: f32,
    pub dry_peak: f32,
    pub wet_peak: f32,
    pub output_peak: f32,
    pub high_band_peak: f32,
    pub dc_offset_estimate: f32,
    pub processed_frames: u64,
}

#[derive(Debug, Clone, Copy)]
struct BiquadStage {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl BiquadStage {
    fn highpass(sample_rate: f64, freq_hz: f64, q: f64) -> Self {
        let omega = TWO_PI * freq_hz / sample_rate;
        let (sin_w, cos_w) = sin_cos_f64(omega);
        let alpha = sin_w / (2.0 * q);
        let a0 = 1.0 + alpha;
        let inv_a0 = 1.0 / a0;
        Self {
            b0: (0.5 * (1.0 + cos_w)) * inv_a0,
            b1: (-(1.0 + cos_w)) * inv_a0,
            b2: (0.5 * (1.0 + cos_w)) * inv_a0,
            a1: (-2.0 * cos_w) * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn lowpass(sample_rate: f64, freq_hz: f64, q: f64) -> Self {
        let omega = TWO_PI * freq_hz / sample_rate;
        let (sin_w, cos_w) = sin_cos_f64(omega);
        let alpha = sin_w / (2.0 * q);
        let a0 = 1.0 + alpha;
        let inv_a0 = 1.0 / a0;
        Self {
            b0: (0.5 * (1.0 - cos_w)) * inv_a0,
            b1: (1.0 - cos_w) * inv_a0,
            b2: (0.5 * (1.0 - cos_w)) * inv_a0,
            a1: (-2.0 * cos_w) * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn allpass_second_order(sample_rate: f64, freq_hz: f64, q: f64) -> Self {
        let omega = TWO_PI * freq_hz / sample_rate;
        let (sin_w, cos_w) = sin_cos_f64(omega);
        let alpha = sin_w / (2.0 * q);
        let a0 = 1.0 + alpha;
        let inv_a0 = 1.0 / a0;
        Self {
            b0: (1.0 - alpha) * inv_a0,
            b1: (-2.0 * cos_w) * inv_a0,
            b2: (1.0 + alpha) * inv_a0,
            a1: (-2.0 * cos_w) * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn copy_coeffs_from(&mut self, other: &Self) {
        self.b0 = other.b0;
        self.b1 = other.b1;
        self.b2 = other.b2;
        self.a1 = other.a1;
        self.a2 = other.a2;
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    fn process(&mut self, input: f64) -> f64 {
        let output = self.b0 * input + self.z1;
        self.z1 = sanitize_f64(self.b1 * input - self.a1 * output + self.z2);
        self.z2 = sanitize_f64(self.b2 * input - self.a2 * output);
        sanitize_f64(output)
    }
}

#[derive(Debug, Clone, Copy)]
struct LinkwitzRiley4HighPass {
    stage1: BiquadStage,
    stage2: BiquadStage,
}

impl LinkwitzRiley4HighPass {
    fn new(sample_rate: f64, freq_hz: f64) -> Self {
        let proto = BiquadStage::highpass(sample_rate, freq_hz, BUTTERWORTH_Q);
        Self {
            stage1: proto,
            stage2: proto,
        }
    }

    fn update_coeffs(&mut self, sample_rate: f64, freq_hz: f64) {
        let proto = BiquadStage::highpass(sample_rate, freq_hz, BUTTERWORTH_Q);
        self.stage1.copy_coeffs_from(&proto);
        self.stage2.copy_coeffs_from(&proto);
    }

    fn reset(&mut self) {
        self.stage1.reset();
        self.stage2.reset();
    }

    fn process(&mut self, input: f64) -> f64 {
        let mid = self.stage1.process(input);
        self.stage2.process(mid)
    }
}

#[derive(Debug, Clone, Copy)]
struct DcBlocker {
    pole: f64,
    prev_in: f64,
    prev_out: f64,
}

impl DcBlocker {
    fn new(sample_rate: f64, cutoff_hz: f64) -> Self {
        let pole = (1.0 - TWO_PI * cutoff_hz / sample_rate).clamp(0.9, 0.9999);
        Self {
            pole,
            prev_in: 0.0,
            prev_out: 0.0,
        }
    }

    fn set_cutoff(&mut self, sample_rate: f64, cutoff_hz: f64) {
        self.pole = (1.0 - TWO_PI * cutoff_hz / sample_rate).clamp(0.9, 0.9999);
    }

    fn reset(&mut self) {
        self.prev_in = 0.0;
        self.prev_out = 0.0;
    }

    fn process(&mut self, input: f64) -> f64 {
        let out = input - self.prev_in + self.pole * self.prev_out;
        self.prev_in = sanitize_f64(input);
        self.prev_out = sanitize_f64(out);
        self.prev_out
    }
}

#[derive(Debug, Clone, Copy)]
struct ParamSmoother {
    current: f64,
    target: f64,
    coeff: f64,
}

impl ParamSmoother {
    fn new(initial: f64, sample_rate: f64, time_ms: f64) -> Self {
        let samples = (sample_rate * time_ms * 0.001).max(1.0);
        let coeff = 1.0 - exp_f64(-1.0 / samples);
        Self {
            current: initial,
            target: initial,
            coeff: coeff.clamp(0.0001, 1.0),
        }
    }

    fn set_target(&mut self, target: f64) {
        self.target = target;
    }

    fn snap(&mut self, value: f64) {
        self.current = value;
        self.target = value;
    }

    fn set_time(&mut self, sample_rate: f64, time_ms: f64) {
        let samples = (sample_rate * time_ms * 0.001).max(1.0);
        self.coeff = (1.0 - exp_f64(-1.0 / samples)).clamp(0.0001, 1.0);
    }

    fn next(&mut self) -> f64 {
        self.current += (self.target - self.current) * self.coeff;
        if (self.target - self.current).abs() < 1.0e-9 {
            self.current = self.target;
        }
        self.current
    }
}

#[derive(Debug, Clone, Copy)]
struct ExciterChannelState {
    hp_crossover: LinkwitzRiley4HighPass,
    dry_allpass: BiquadStage,
    post_lpf: BiquadStage,
    dc_blocker: DcBlocker,
    dc_estimate: f64,
}

impl ExciterChannelState {
    fn new(sample_rate: f64, crossover_hz: f64) -> Self {
        let post_fc = (sample_rate * (POST_LPF_NYQUIST_RATIO as f64)).min(POST_LPF_MAX_HZ as f64);
        Self {
            hp_crossover: LinkwitzRiley4HighPass::new(sample_rate, crossover_hz),
            dry_allpass: BiquadStage::allpass_second_order(
                sample_rate,
                crossover_hz,
                BUTTERWORTH_Q,
            ),
            post_lpf: BiquadStage::lowpass(sample_rate, post_fc, BUTTERWORTH_Q),
            dc_blocker: DcBlocker::new(sample_rate, DEFAULT_DC_BLOCK_HZ as f64),
            dc_estimate: 0.0,
        }
    }

    fn update_coeffs(&mut self, sample_rate: f64, crossover_hz: f64) {
        let post_fc = (sample_rate * (POST_LPF_NYQUIST_RATIO as f64)).min(POST_LPF_MAX_HZ as f64);
        self.hp_crossover.update_coeffs(sample_rate, crossover_hz);
        let ap = BiquadStage::allpass_second_order(sample_rate, crossover_hz, BUTTERWORTH_Q);
        self.dry_allpass.copy_coeffs_from(&ap);
        let lp = BiquadStage::lowpass(sample_rate, post_fc, BUTTERWORTH_Q);
        self.post_lpf.copy_coeffs_from(&lp);
        self.dc_blocker
            .set_cutoff(sample_rate, DEFAULT_DC_BLOCK_HZ as f64);
    }

    fn reset(&mut self) {
        self.hp_crossover.reset();
        self.dry_allpass.reset();
        self.post_lpf.reset();
        self.dc_blocker.reset();
        self.dc_estimate = 0.0;
    }
}

#[derive(Debug, Clone, Copy)]
pub struct HighHarmonicsExciter {
    params: ExciterParams,
    channels: [ExciterChannelState; 2],
    drive_smoother: ParamSmoother,
    mix_smoother: ParamSmoother,
    trim_smoother: ParamSmoother,
    even_smoother: ParamSmoother,
    odd_smoother: ParamSmoother,
    bypassed: bool,
    dry_peak: f32,
    wet_peak: f32,
    output_peak: f32,
    high_band_peak: f32,
    processed_frames: u64,
}

impl HighHarmonicsExciter {
    pub fn new(params: ExciterParams) -> Result<Self, ExciterError> {
        params.validate()?;
        let sr = params.sample_rate as f64;
        let fc = params.crossover_hz as f64;
        let drive_lin = db_to_linear_f64(params.drive_db as f64);
        let trim_lin = db_to_linear_f64(params.output_trim_db as f64);
        let (even_w, odd_w) = params.effective_harmonic_weights();
        let ch = ExciterChannelState::new(sr, fc);
        Ok(Self {
            params,
            channels: [ch, ch],
            drive_smoother: ParamSmoother::new(drive_lin, sr, SMOOTH_MS as f64),
            mix_smoother: ParamSmoother::new(params.harmonic_mix as f64, sr, SMOOTH_MS as f64),
            trim_smoother: ParamSmoother::new(trim_lin, sr, SMOOTH_MS as f64),
            even_smoother: ParamSmoother::new(even_w, sr, SMOOTH_MS as f64),
            odd_smoother: ParamSmoother::new(odd_w, sr, SMOOTH_MS as f64),
            bypassed: false,
            dry_peak: 0.0,
            wet_peak: 0.0,
            output_peak: 0.0,
            high_band_peak: 0.0,
            processed_frames: 0,
        })
    }

    pub fn params(&self) -> ExciterParams {
        self.params
    }

    pub fn is_bypassed(&self) -> bool {
        self.bypassed
    }

    pub fn set_bypass(&mut self, bypassed: bool) {
        self.bypassed = bypassed;
    }

    pub fn update_params(&mut self, params: ExciterParams) -> Result<(), ExciterError> {
        params.validate()?;
        let sr = params.sample_rate as f64;
        let fc = params.crossover_hz as f64;
        self.channels[0].update_coeffs(sr, fc);
        self.channels[1].update_coeffs(sr, fc);
        self.drive_smoother.set_time(sr, SMOOTH_MS as f64);
        self.mix_smoother.set_time(sr, SMOOTH_MS as f64);
        self.trim_smoother.set_time(sr, SMOOTH_MS as f64);
        self.even_smoother.set_time(sr, SMOOTH_MS as f64);
        self.odd_smoother.set_time(sr, SMOOTH_MS as f64);

        let drive_lin = db_to_linear_f64(params.drive_db as f64);
        let trim_lin = db_to_linear_f64(params.output_trim_db as f64);
        let (even_w, odd_w) = params.effective_harmonic_weights();

        self.drive_smoother.set_target(drive_lin);
        self.mix_smoother.set_target(params.harmonic_mix as f64);
        self.trim_smoother.set_target(trim_lin);
        self.even_smoother.set_target(even_w);
        self.odd_smoother.set_target(odd_w);
        self.params = params;
        Ok(())
    }

    pub fn snap_parameters(&mut self) {
        let drive_lin = db_to_linear_f64(self.params.drive_db as f64);
        let trim_lin = db_to_linear_f64(self.params.output_trim_db as f64);
        let (even_w, odd_w) = self.params.effective_harmonic_weights();
        self.drive_smoother.snap(drive_lin);
        self.mix_smoother.snap(self.params.harmonic_mix as f64);
        self.trim_smoother.snap(trim_lin);
        self.even_smoother.snap(even_w);
        self.odd_smoother.snap(odd_w);
    }

    pub fn reset(&mut self) {
        self.channels[0].reset();
        self.channels[1].reset();
        self.snap_parameters();
        self.dry_peak = 0.0;
        self.wet_peak = 0.0;
        self.output_peak = 0.0;
        self.high_band_peak = 0.0;
        self.processed_frames = 0;
    }

    pub fn snapshot(&self) -> ExciterSnapshot {
        let (even_w, odd_w) = self.params.effective_harmonic_weights();
        let dc_est = (self.channels[0].dc_estimate.abs()).max(self.channels[1].dc_estimate.abs());
        ExciterSnapshot {
            crossover_hz: self.params.crossover_hz,
            drive_linear: db_to_linear_f64(self.params.drive_db as f64) as f32,
            even_weight: even_w as f32,
            odd_weight: odd_w as f32,
            dry_peak: self.dry_peak,
            wet_peak: self.wet_peak,
            output_peak: self.output_peak,
            high_band_peak: self.high_band_peak,
            dc_offset_estimate: dc_est as f32,
            processed_frames: self.processed_frames,
        }
    }

    pub fn process_sample_mono(&mut self, input: f32) -> f32 {
        let x = sanitize_f32(input);
        self.processed_frames = self.processed_frames.saturating_add(1);
        if self.bypassed {
            let abs_x = x.abs();
            self.dry_peak = self.dry_peak.max(abs_x);
            self.output_peak = self.output_peak.max(abs_x);
            return x;
        }
        let drive = self.drive_smoother.next();
        let mix = self.mix_smoother.next();
        let trim = self.trim_smoother.next();
        let even_w = self.even_smoother.next();
        let odd_w = self.odd_smoother.next();
        let (out, high_abs, wet_abs) = process_channel_core(
            &mut self.channels[0],
            x as f64,
            drive,
            mix,
            trim,
            even_w,
            odd_w,
            self.params.phase_align,
        );
        self.dry_peak = self.dry_peak.max(x.abs());
        self.high_band_peak = self.high_band_peak.max(high_abs as f32);
        self.wet_peak = self.wet_peak.max(wet_abs as f32);
        let y = sanitize_f32(out as f32);
        self.output_peak = self.output_peak.max(y.abs());
        y
    }

    pub fn process_frame_stereo(&mut self, left: f32, right: f32) -> (f32, f32) {
        let xl = sanitize_f32(left);
        let xr = sanitize_f32(right);
        self.processed_frames = self.processed_frames.saturating_add(1);
        if self.bypassed {
            let abs_max = xl.abs().max(xr.abs());
            self.dry_peak = self.dry_peak.max(abs_max);
            self.output_peak = self.output_peak.max(abs_max);
            return (xl, xr);
        }
        let drive = self.drive_smoother.next();
        let mix = self.mix_smoother.next();
        let trim = self.trim_smoother.next();
        let even_w = self.even_smoother.next();
        let odd_w = self.odd_smoother.next();
        let (out_l, high_l, wet_l) = process_channel_core(
            &mut self.channels[0],
            xl as f64,
            drive,
            mix,
            trim,
            even_w,
            odd_w,
            self.params.phase_align,
        );
        let (out_r, high_r, wet_r) = process_channel_core(
            &mut self.channels[1],
            xr as f64,
            drive,
            mix,
            trim,
            even_w,
            odd_w,
            self.params.phase_align,
        );
        self.dry_peak = self.dry_peak.max(xl.abs().max(xr.abs()));
        self.high_band_peak = self.high_band_peak.max(high_l.max(high_r) as f32);
        self.wet_peak = self.wet_peak.max(wet_l.max(wet_r) as f32);
        let yl = sanitize_f32(out_l as f32);
        let yr = sanitize_f32(out_r as f32);
        self.output_peak = self.output_peak.max(yl.abs().max(yr.abs()));
        (yl, yr)
    }

    pub fn process_mono_in_place(&mut self, buffer: &mut [f32]) {
        for sample in buffer.iter_mut() {
            *sample = self.process_sample_mono(*sample);
        }
    }

    pub fn process_stereo_in_place(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), ExciterError> {
        if left.len() != right.len() {
            return Err(ExciterError::InvalidChannelLayout);
        }
        for idx in 0..left.len() {
            let (yl, yr) = self.process_frame_stereo(left[idx], right[idx]);
            left[idx] = yl;
            right[idx] = yr;
        }
        Ok(())
    }

    pub fn process_interleaved_stereo(
        &mut self,
        interleaved: &mut [f32],
    ) -> Result<(), ExciterError> {
        if !interleaved.len().is_multiple_of(2) {
            return Err(ExciterError::InvalidChannelLayout);
        }
        let frames = interleaved.len() / 2;
        for frame in 0..frames {
            let l_idx = frame * 2;
            let r_idx = l_idx + 1;
            let (yl, yr) = self.process_frame_stereo(interleaved[l_idx], interleaved[r_idx]);
            interleaved[l_idx] = yl;
            interleaved[r_idx] = yr;
        }
        Ok(())
    }
}

fn process_channel_core(
    channel: &mut ExciterChannelState,
    input: f64,
    drive: f64,
    mix: f64,
    trim: f64,
    even_w: f64,
    odd_w: f64,
    phase_align: PhaseAlignMode,
) -> (f64, f64, f64) {
    let high_band = channel.hp_crossover.process(input);
    let shaped = shape_harmonics(high_band, drive, even_w, odd_w);
    let filtered_wet = channel.post_lpf.process(shaped);
    let dc_clean = channel.dc_blocker.process(filtered_wet);
    channel.dc_estimate = sanitize_f64(channel.dc_estimate * 0.999 + dc_clean * 0.001);

    let (dry_path, wet_sign) = match phase_align {
        PhaseAlignMode::Disabled => (input, 1.0),
        PhaseAlignMode::AllPassAligned => (channel.dry_allpass.process(input), 1.0),
        PhaseAlignMode::PolarityInverted => (channel.dry_allpass.process(input), -1.0),
    };

    let wet_component = dc_clean * mix * wet_sign;
    let output = (dry_path + wet_component) * trim;
    (output, high_band.abs(), dc_clean.abs())
}

pub fn shape_harmonics(input: f64, drive_linear: f64, even_weight: f64, odd_weight: f64) -> f64 {
    let driven = (input * drive_linear).clamp(-16.0, 16.0);
    let t_pos = tanh_f64(driven + HARMONIC_BIAS);
    let t_neg = tanh_f64(driven - HARMONIC_BIAS);
    let t_zero = tanh_f64(HARMONIC_BIAS);
    let odd_term = 0.5 * (t_pos + t_neg);
    let even_term = 0.5 * (t_pos - t_neg) - t_zero;
    let blended = odd_term * odd_weight + even_term * even_weight;
    let norm = (odd_weight + even_weight).max(1.0);
    tanh_f64(blended / norm)
}

fn sanitize_f32(value: f32) -> f32 {
    if !value.is_finite() || value.abs() < DENORMAL_FLOOR_F32 {
        0.0
    } else {
        value
    }
}

fn sanitize_f64(value: f64) -> f64 {
    if !value.is_finite() || value.abs() < DENORMAL_FLOOR_F64 {
        0.0
    } else {
        value
    }
}

fn floor_f64(x: f64) -> f64 {
    let i = x as i64;
    let f = i as f64;
    if x < f { f - 1.0 } else { f }
}

fn sin_cos_f64(x: f64) -> (f64, f64) {
    let k = floor_f64((x + PI) / TWO_PI);
    let mut r = x - k * TWO_PI;
    let mut cos_sign = 1.0;
    if r > HALF_PI {
        r = PI - r;
        cos_sign = -1.0;
    } else if r < -HALF_PI {
        r = -PI - r;
        cos_sign = -1.0;
    }
    let r2 = r * r;
    let s = r
        * (1.0
            + r2 * (-1.0 / 6.0
                + r2 * (1.0 / 120.0
                    + r2 * (-1.0 / 5_040.0
                        + r2 * (1.0 / 362_880.0
                            + r2 * (-1.0 / 39_916_800.0 + r2 * (1.0 / 6_227_020_800.0)))))));
    let c = (1.0
        + r2 * (-0.5
            + r2 * (1.0 / 24.0
                + r2 * (-1.0 / 720.0
                    + r2 * (1.0 / 40_320.0
                        + r2 * (-1.0 / 3_628_800.0 + r2 * (1.0 / 479_001_600.0)))))))
        * cos_sign;
    (s, c)
}

fn exp_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    let clamped = x.clamp(-700.0, 700.0);
    let k_f = floor_f64(clamped * INV_LN_2 + 0.5);
    let k = k_f as i64;
    let r = clamped - k_f * LN_2;
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut n = 1;
    while n <= 14 {
        term *= r / (n as f64);
        sum += term;
        n += 1;
    }
    let scale_exp = (k + 1023).clamp(1, 2046) as u64;
    let scale = f64::from_bits(scale_exp << 52);
    sum * scale
}

fn tanh_f64(x: f64) -> f64 {
    if x > 18.0 {
        return 1.0;
    }
    if x < -18.0 {
        return -1.0;
    }
    if x.abs() < 1.0e-3 {
        let x2 = x * x;
        return x * (1.0 - x2 / 3.0 + (2.0 * x2 * x2) / 15.0);
    }
    let e_pos = exp_f64(x);
    let e_neg = exp_f64(-x);
    (e_pos - e_neg) / (e_pos + e_neg)
}

fn db_to_linear_f64(db: f64) -> f64 {
    exp_f64(db * DB_TO_LN)
}

#[cfg(test)]
mod tests;
