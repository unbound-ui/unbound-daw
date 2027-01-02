#![cfg_attr(not(test), no_std)]

use core::fmt;

#[cfg(test)]
mod tests;

const PI_F64: f64 = 3.14159265358979323846;
const TAU_F64: f64 = 6.28318530717958647692;
const HALF_PI_F64: f64 = 1.57079632679489661923;
const LN2_F64: f64 = 0.69314718055994530942;
const LN10_F64: f64 = 2.30258509299404568402;
const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_CUTOFF_HZ: f64 = 10.0;
const MAX_NYQUIST_RATIO: f64 = 0.49;
const MIN_Q: f64 = 0.3;
const MAX_Q: f64 = 20.0;
const MIN_DRIVE_DB: f64 = 0.0;
const MAX_DRIVE_DB: f64 = 24.0;
const MIN_OUTPUT_GAIN_DB: f64 = -24.0;
const MAX_OUTPUT_GAIN_DB: f64 = 24.0;
const MIN_SMOOTHING_MS: f64 = 0.0;
const MAX_SMOOTHING_MS: f64 = 500.0;
const FLOOR_DB: f64 = -120.0;
const MIN_LINEAR: f64 = 1.0e-6;
const EPSILON_F64: f64 = 1.0e-12;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SemFilterError {
    InvalidSampleRate { value: f64 },
    InvalidCutoff { value: f64, sample_rate_hz: f64 },
    InvalidQ { value: f64 },
    InvalidMorph { value: f64 },
    InvalidBpMix { value: f64 },
    InvalidDriveDb { value: f64 },
    InvalidOutputGainDb { value: f64 },
    InvalidWetDry { value: f64 },
    InvalidSmoothingMs { value: f64 },
    ChannelLengthMismatch { left_len: usize, right_len: usize },
    OddInterleavedLength { len: usize },
}

impl fmt::Display for SemFilterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Self::InvalidSampleRate { value } => write!(
                f,
                "采样率无效：{value} Hz，必须在 {MIN_SAMPLE_RATE_HZ} 至 {MAX_SAMPLE_RATE_HZ} Hz 之间"
            ),
            Self::InvalidCutoff {
                value,
                sample_rate_hz,
            } => {
                let max_hz = sample_rate_hz * MAX_NYQUIST_RATIO;
                write!(
                    f,
                    "截止频率无效：{value} Hz，必须在 {MIN_CUTOFF_HZ} 至 {max_hz:.2} Hz 之间"
                )
            }
            Self::InvalidQ { value } => {
                write!(
                    f,
                    "品质因数 Q 无效：{value}，必须在 {MIN_Q} 至 {MAX_Q} 之间"
                )
            }
            Self::InvalidMorph { value } => {
                write!(
                    f,
                    "连续形态参数 morph 无效：{value}，必须在 -1.0 至 1.0 之间"
                )
            }
            Self::InvalidBpMix { value } => {
                write!(
                    f,
                    "带通混合比例 bp_mix 无效：{value}，必须在 0.0 至 1.0 之间"
                )
            }
            Self::InvalidDriveDb { value } => {
                write!(
                    f,
                    "输入驱动增益无效：{value} dB，必须在 {MIN_DRIVE_DB} 至 {MAX_DRIVE_DB} dB 之间"
                )
            }
            Self::InvalidOutputGainDb { value } => {
                write!(
                    f,
                    "输出增益无效：{value} dB，必须在 {MIN_OUTPUT_GAIN_DB} 至 {MAX_OUTPUT_GAIN_DB} dB 之间"
                )
            }
            Self::InvalidWetDry { value } => {
                write!(f, "干湿比 wet_dry 无效：{value}，必须在 0.0 至 1.0 之间")
            }
            Self::InvalidSmoothingMs { value } => {
                write!(
                    f,
                    "参数平滑时间无效：{value} ms，必须在 {MIN_SMOOTHING_MS} 至 {MAX_SMOOTHING_MS} ms 之间"
                )
            }
            Self::ChannelLengthMismatch {
                left_len,
                right_len,
            } => write!(
                f,
                "左右声道缓冲区长度不一致：左声道 {left_len}，右声道 {right_len}"
            ),
            Self::OddInterleavedLength { len } => {
                write!(f, "交错双声道缓冲区长度必须为偶数，当前长度：{len}")
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SemChannelMode {
    Stereo,
    Mono,
    DualMono,
    MidSide,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SemPreset {
    ClassicLowpass,
    DeepNotch,
    CrispHighpass,
    BandpassSynth,
    MorphSweep,
    WarmResonant,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SemFilterParams {
    pub sample_rate_hz: f64,
    pub cutoff_hz: f64,
    pub q: f64,
    pub morph: f64,
    pub bp_mix: f64,
    pub drive_db: f64,
    pub output_gain_db: f64,
    pub wet_dry: f64,
    pub smoothing_ms: f64,
    pub analog_saturation: bool,
    pub bypass: bool,
    pub channel_mode: SemChannelMode,
}

impl Default for SemFilterParams {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            cutoff_hz: 1_200.0,
            q: 0.707_106_781_186_547_6,
            morph: 0.0,
            bp_mix: 0.0,
            drive_db: 0.0,
            output_gain_db: 0.0,
            wet_dry: 1.0,
            smoothing_ms: 12.0,
            analog_saturation: true,
            bypass: false,
            channel_mode: SemChannelMode::Stereo,
        }
    }
}

impl SemFilterParams {
    pub fn from_preset(preset: SemPreset, sample_rate_hz: f64) -> Result<Self, SemFilterError> {
        let mut params = match preset {
            SemPreset::ClassicLowpass => Self {
                cutoff_hz: 1_000.0,
                q: 1.1,
                morph: -1.0,
                bp_mix: 0.0,
                drive_db: 2.0,
                output_gain_db: 0.0,
                analog_saturation: true,
                ..Self::default()
            },
            SemPreset::DeepNotch => Self {
                cutoff_hz: 900.0,
                q: 4.5,
                morph: 0.0,
                bp_mix: 0.0,
                drive_db: 0.0,
                output_gain_db: 0.0,
                analog_saturation: false,
                ..Self::default()
            },
            SemPreset::CrispHighpass => Self {
                cutoff_hz: 320.0,
                q: 0.85,
                morph: 1.0,
                bp_mix: 0.0,
                drive_db: 1.0,
                output_gain_db: 0.0,
                analog_saturation: true,
                ..Self::default()
            },
            SemPreset::BandpassSynth => Self {
                cutoff_hz: 1_600.0,
                q: 3.2,
                morph: 0.0,
                bp_mix: 1.0,
                drive_db: 3.5,
                output_gain_db: 0.0,
                analog_saturation: true,
                ..Self::default()
            },
            SemPreset::MorphSweep => Self {
                cutoff_hz: 1_400.0,
                q: 2.2,
                morph: -0.25,
                bp_mix: 0.15,
                drive_db: 2.5,
                output_gain_db: 0.0,
                analog_saturation: true,
                ..Self::default()
            },
            SemPreset::WarmResonant => Self {
                cutoff_hz: 750.0,
                q: 7.5,
                morph: -0.65,
                bp_mix: 0.0,
                drive_db: 5.0,
                output_gain_db: -1.5,
                analog_saturation: true,
                ..Self::default()
            },
        };
        params.sample_rate_hz = sample_rate_hz;
        params.validate()?;
        Ok(params)
    }

    pub fn validate(&self) -> Result<(), SemFilterError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(SemFilterError::InvalidSampleRate {
                value: self.sample_rate_hz,
            });
        }
        let max_cutoff = self.sample_rate_hz * MAX_NYQUIST_RATIO;
        if !self.cutoff_hz.is_finite()
            || self.cutoff_hz < MIN_CUTOFF_HZ
            || self.cutoff_hz > max_cutoff
        {
            return Err(SemFilterError::InvalidCutoff {
                value: self.cutoff_hz,
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        if !self.q.is_finite() || self.q < MIN_Q || self.q > MAX_Q {
            return Err(SemFilterError::InvalidQ { value: self.q });
        }
        if !self.morph.is_finite() || self.morph < -1.0 || self.morph > 1.0 {
            return Err(SemFilterError::InvalidMorph { value: self.morph });
        }
        if !self.bp_mix.is_finite() || self.bp_mix < 0.0 || self.bp_mix > 1.0 {
            return Err(SemFilterError::InvalidBpMix { value: self.bp_mix });
        }
        if !self.drive_db.is_finite()
            || self.drive_db < MIN_DRIVE_DB
            || self.drive_db > MAX_DRIVE_DB
        {
            return Err(SemFilterError::InvalidDriveDb {
                value: self.drive_db,
            });
        }
        if !self.output_gain_db.is_finite()
            || self.output_gain_db < MIN_OUTPUT_GAIN_DB
            || self.output_gain_db > MAX_OUTPUT_GAIN_DB
        {
            return Err(SemFilterError::InvalidOutputGainDb {
                value: self.output_gain_db,
            });
        }
        if !self.wet_dry.is_finite() || self.wet_dry < 0.0 || self.wet_dry > 1.0 {
            return Err(SemFilterError::InvalidWetDry {
                value: self.wet_dry,
            });
        }
        if !self.smoothing_ms.is_finite()
            || self.smoothing_ms < MIN_SMOOTHING_MS
            || self.smoothing_ms > MAX_SMOOTHING_MS
        {
            return Err(SemFilterError::InvalidSmoothingMs {
                value: self.smoothing_ms,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SemFrequencyResponse {
    pub freq_hz: f64,
    pub magnitude_linear: f64,
    pub magnitude_db: f64,
    pub phase_radians: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SemOutputs {
    pub lowpass: f64,
    pub bandpass: f64,
    pub highpass: f64,
    pub notch: f64,
    pub morphed: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SemTelemetry {
    pub processed_frames: u64,
    pub sanitized_samples: u64,
    pub peak_input_db: f64,
    pub peak_output_db: f64,
    pub current_cutoff_hz: f64,
    pub current_q: f64,
    pub current_morph: f64,
    pub current_bp_mix: f64,
    pub current_drive_db: f64,
    pub current_output_gain_db: f64,
    pub current_wet_dry: f64,
}

#[derive(Debug, Clone, Copy)]
struct OnePoleSmoother {
    current: f64,
    target: f64,
    coeff: f64,
}

impl OnePoleSmoother {
    fn new(value: f64, sample_rate_hz: f64, smoothing_ms: f64) -> Self {
        Self {
            current: value,
            target: value,
            coeff: compute_smoothing_coeff(sample_rate_hz, smoothing_ms),
        }
    }

    fn set_target(&mut self, target: f64) {
        self.target = target;
    }

    fn set_time(&mut self, sample_rate_hz: f64, smoothing_ms: f64) {
        self.coeff = compute_smoothing_coeff(sample_rate_hz, smoothing_ms);
    }

    fn snap_to_target(&mut self) {
        self.current = self.target;
    }

    fn next(&mut self) -> f64 {
        if self.coeff <= 0.0 {
            self.current = self.target;
        } else {
            self.current = self.target + self.coeff * (self.current - self.target);
            if abs_f64(self.current - self.target) < 1.0e-9 {
                self.current = self.target;
            }
        }
        self.current
    }
}

#[derive(Debug, Clone, Copy)]
struct SvFilterState {
    ic1eq: f64,
    ic2eq: f64,
}

impl SvFilterState {
    fn new() -> Self {
        Self {
            ic1eq: 0.0,
            ic2eq: 0.0,
        }
    }

    fn reset(&mut self) {
        self.ic1eq = 0.0;
        self.ic2eq = 0.0;
    }

    fn tick(
        &mut self,
        input: f64,
        g: f64,
        k: f64,
        a1: f64,
        a2: f64,
        a3: f64,
        morph: f64,
        bp_mix: f64,
        drive_lin: f64,
        analog_saturation: bool,
    ) -> SemOutputs {
        let driven = if analog_saturation && drive_lin > 1.0 + EPSILON_F64 {
            tanh_f64(input * drive_lin) / tanh_f64(drive_lin)
        } else {
            input * drive_lin
        };
        let v3 = driven - self.ic2eq;
        let v1_raw = a1 * self.ic1eq + a2 * v3;
        let v1 = if analog_saturation {
            let norm = 1.0 + 0.08 * g;
            tanh_f64(v1_raw * 0.65) / 0.65 / norm
        } else {
            v1_raw
        };
        let v2 = self.ic2eq + a2 * self.ic1eq + a3 * v3;
        let hp = driven - k * v1 - v2;
        let notch = v2 + hp;

        self.ic1eq = clamp_f64(2.0 * v1 - self.ic1eq, -16.0, 16.0);
        self.ic2eq = clamp_f64(2.0 * v2 - self.ic2eq, -16.0, 16.0);

        let morph_out = eval_morph_mix(v2, hp, morph);
        let morphed = morph_out * (1.0 - bp_mix) + v1 * bp_mix;

        SemOutputs {
            lowpass: v2,
            bandpass: v1,
            highpass: hp,
            notch,
            morphed,
        }
    }
}

#[derive(Debug, Clone)]
pub struct SemTwoPoleFilter {
    params: SemFilterParams,
    left: SvFilterState,
    right: SvFilterState,
    cutoff_smoother: OnePoleSmoother,
    q_smoother: OnePoleSmoother,
    morph_smoother: OnePoleSmoother,
    bp_mix_smoother: OnePoleSmoother,
    drive_db_smoother: OnePoleSmoother,
    output_gain_db_smoother: OnePoleSmoother,
    wet_dry_smoother: OnePoleSmoother,
    processed_frames: u64,
    sanitized_samples: u64,
    peak_input_lin: f64,
    peak_output_lin: f64,
}

impl SemTwoPoleFilter {
    pub fn new(params: SemFilterParams) -> Result<Self, SemFilterError> {
        params.validate()?;
        let sr = params.sample_rate_hz;
        let sm = params.smoothing_ms;
        Ok(Self {
            params,
            left: SvFilterState::new(),
            right: SvFilterState::new(),
            cutoff_smoother: OnePoleSmoother::new(params.cutoff_hz, sr, sm),
            q_smoother: OnePoleSmoother::new(params.q, sr, sm),
            morph_smoother: OnePoleSmoother::new(params.morph, sr, sm),
            bp_mix_smoother: OnePoleSmoother::new(params.bp_mix, sr, sm),
            drive_db_smoother: OnePoleSmoother::new(params.drive_db, sr, sm),
            output_gain_db_smoother: OnePoleSmoother::new(params.output_gain_db, sr, sm),
            wet_dry_smoother: OnePoleSmoother::new(params.wet_dry, sr, sm),
            processed_frames: 0,
            sanitized_samples: 0,
            peak_input_lin: 0.0,
            peak_output_lin: 0.0,
        })
    }

    pub fn from_preset(preset: SemPreset, sample_rate_hz: f64) -> Result<Self, SemFilterError> {
        let params = SemFilterParams::from_preset(preset, sample_rate_hz)?;
        Self::new(params)
    }

    pub fn params(&self) -> SemFilterParams {
        self.params
    }

    pub fn set_params(&mut self, params: SemFilterParams) -> Result<(), SemFilterError> {
        params.validate()?;
        self.params = params;
        let sr = params.sample_rate_hz;
        let sm = params.smoothing_ms;
        self.cutoff_smoother.set_time(sr, sm);
        self.q_smoother.set_time(sr, sm);
        self.morph_smoother.set_time(sr, sm);
        self.bp_mix_smoother.set_time(sr, sm);
        self.drive_db_smoother.set_time(sr, sm);
        self.output_gain_db_smoother.set_time(sr, sm);
        self.wet_dry_smoother.set_time(sr, sm);

        self.cutoff_smoother.set_target(params.cutoff_hz);
        self.q_smoother.set_target(params.q);
        self.morph_smoother.set_target(params.morph);
        self.bp_mix_smoother.set_target(params.bp_mix);
        self.drive_db_smoother.set_target(params.drive_db);
        self.output_gain_db_smoother
            .set_target(params.output_gain_db);
        self.wet_dry_smoother.set_target(params.wet_dry);
        Ok(())
    }

    pub fn apply_preset(&mut self, preset: SemPreset) -> Result<(), SemFilterError> {
        let next = SemFilterParams::from_preset(preset, self.params.sample_rate_hz)?;
        self.set_params(next)
    }

    pub fn set_cutoff_hz(&mut self, cutoff_hz: f64) -> Result<(), SemFilterError> {
        let max_cutoff = self.params.sample_rate_hz * MAX_NYQUIST_RATIO;
        if !cutoff_hz.is_finite() || cutoff_hz < MIN_CUTOFF_HZ || cutoff_hz > max_cutoff {
            return Err(SemFilterError::InvalidCutoff {
                value: cutoff_hz,
                sample_rate_hz: self.params.sample_rate_hz,
            });
        }
        self.params.cutoff_hz = cutoff_hz;
        self.cutoff_smoother.set_target(cutoff_hz);
        Ok(())
    }

    pub fn set_q(&mut self, q: f64) -> Result<(), SemFilterError> {
        if !q.is_finite() || q < MIN_Q || q > MAX_Q {
            return Err(SemFilterError::InvalidQ { value: q });
        }
        self.params.q = q;
        self.q_smoother.set_target(q);
        Ok(())
    }

    pub fn set_morph(&mut self, morph: f64) -> Result<(), SemFilterError> {
        if !morph.is_finite() || morph < -1.0 || morph > 1.0 {
            return Err(SemFilterError::InvalidMorph { value: morph });
        }
        self.params.morph = morph;
        self.morph_smoother.set_target(morph);
        Ok(())
    }

    pub fn set_bp_mix(&mut self, bp_mix: f64) -> Result<(), SemFilterError> {
        if !bp_mix.is_finite() || bp_mix < 0.0 || bp_mix > 1.0 {
            return Err(SemFilterError::InvalidBpMix { value: bp_mix });
        }
        self.params.bp_mix = bp_mix;
        self.bp_mix_smoother.set_target(bp_mix);
        Ok(())
    }

    pub fn set_drive_db(&mut self, drive_db: f64) -> Result<(), SemFilterError> {
        if !drive_db.is_finite() || drive_db < MIN_DRIVE_DB || drive_db > MAX_DRIVE_DB {
            return Err(SemFilterError::InvalidDriveDb { value: drive_db });
        }
        self.params.drive_db = drive_db;
        self.drive_db_smoother.set_target(drive_db);
        Ok(())
    }

    pub fn set_output_gain_db(&mut self, output_gain_db: f64) -> Result<(), SemFilterError> {
        if !output_gain_db.is_finite()
            || output_gain_db < MIN_OUTPUT_GAIN_DB
            || output_gain_db > MAX_OUTPUT_GAIN_DB
        {
            return Err(SemFilterError::InvalidOutputGainDb {
                value: output_gain_db,
            });
        }
        self.params.output_gain_db = output_gain_db;
        self.output_gain_db_smoother.set_target(output_gain_db);
        Ok(())
    }

    pub fn set_wet_dry(&mut self, wet_dry: f64) -> Result<(), SemFilterError> {
        if !wet_dry.is_finite() || wet_dry < 0.0 || wet_dry > 1.0 {
            return Err(SemFilterError::InvalidWetDry { value: wet_dry });
        }
        self.params.wet_dry = wet_dry;
        self.wet_dry_smoother.set_target(wet_dry);
        Ok(())
    }

    pub fn snap_parameters(&mut self) {
        self.cutoff_smoother.snap_to_target();
        self.q_smoother.snap_to_target();
        self.morph_smoother.snap_to_target();
        self.bp_mix_smoother.snap_to_target();
        self.drive_db_smoother.snap_to_target();
        self.output_gain_db_smoother.snap_to_target();
        self.wet_dry_smoother.snap_to_target();
    }

    pub fn reset(&mut self) {
        self.left.reset();
        self.right.reset();
        self.snap_parameters();
        self.processed_frames = 0;
        self.sanitized_samples = 0;
        self.peak_input_lin = 0.0;
        self.peak_output_lin = 0.0;
    }

    pub fn reset_telemetry(&mut self) {
        self.processed_frames = 0;
        self.sanitized_samples = 0;
        self.peak_input_lin = 0.0;
        self.peak_output_lin = 0.0;
    }

    pub fn telemetry(&self) -> SemTelemetry {
        SemTelemetry {
            processed_frames: self.processed_frames,
            sanitized_samples: self.sanitized_samples,
            peak_input_db: linear_to_db_f64(self.peak_input_lin),
            peak_output_db: linear_to_db_f64(self.peak_output_lin),
            current_cutoff_hz: self.cutoff_smoother.current,
            current_q: self.q_smoother.current,
            current_morph: self.morph_smoother.current,
            current_bp_mix: self.bp_mix_smoother.current,
            current_drive_db: self.drive_db_smoother.current,
            current_output_gain_db: self.output_gain_db_smoother.current,
            current_wet_dry: self.wet_dry_smoother.current,
        }
    }

    pub fn process_mono_outputs(&mut self, sample: f64) -> SemOutputs {
        let dry = self.sanitize_input(sample);
        self.record_input_peak(dry);
        self.processed_frames = self.processed_frames.saturating_add(1);

        let cutoff = self.cutoff_smoother.next();
        let q = self.q_smoother.next();
        let morph = self.morph_smoother.next();
        let bp_mix = self.bp_mix_smoother.next();
        let drive_lin = db_to_linear_f64(self.drive_db_smoother.next());
        let out_gain = db_to_linear_f64(self.output_gain_db_smoother.next());
        let wet_dry = self.wet_dry_smoother.next();

        if self.params.bypass {
            self.record_output_peak(dry);
            return SemOutputs {
                lowpass: dry,
                bandpass: 0.0,
                highpass: 0.0,
                notch: dry,
                morphed: dry,
            };
        }

        let (g, k, a1, a2, a3) = compute_svf_coeffs(cutoff, q, self.params.sample_rate_hz);
        let mut outs = self.left.tick(
            dry,
            g,
            k,
            a1,
            a2,
            a3,
            morph,
            bp_mix,
            drive_lin,
            self.params.analog_saturation,
        );
        outs.morphed = (dry * (1.0 - wet_dry) + outs.morphed * wet_dry) * out_gain;
        outs.lowpass *= out_gain;
        outs.bandpass *= out_gain;
        outs.highpass *= out_gain;
        outs.notch *= out_gain;
        self.record_output_peak(outs.morphed);
        outs
    }

    pub fn process_frame(&mut self, left_in: f64, right_in: f64) -> (f64, f64) {
        let dry_l = self.sanitize_input(left_in);
        let dry_r = self.sanitize_input(right_in);
        self.record_input_peak(dry_l);
        self.record_input_peak(dry_r);
        self.processed_frames = self.processed_frames.saturating_add(1);

        let cutoff = self.cutoff_smoother.next();
        let q = self.q_smoother.next();
        let morph = self.morph_smoother.next();
        let bp_mix = self.bp_mix_smoother.next();
        let drive_lin = db_to_linear_f64(self.drive_db_smoother.next());
        let out_gain = db_to_linear_f64(self.output_gain_db_smoother.next());
        let wet_dry = self.wet_dry_smoother.next();

        if self.params.bypass {
            self.record_output_peak(dry_l);
            self.record_output_peak(dry_r);
            return (dry_l, dry_r);
        }

        let (g, k, a1, a2, a3) = compute_svf_coeffs(cutoff, q, self.params.sample_rate_hz);
        let sat = self.params.analog_saturation;

        let (wet_l, wet_r) = match self.params.channel_mode {
            SemChannelMode::Stereo | SemChannelMode::DualMono => {
                let l_out = self
                    .left
                    .tick(dry_l, g, k, a1, a2, a3, morph, bp_mix, drive_lin, sat)
                    .morphed;
                let r_out = self
                    .right
                    .tick(dry_r, g, k, a1, a2, a3, morph, bp_mix, drive_lin, sat)
                    .morphed;
                (l_out, r_out)
            }
            SemChannelMode::Mono => {
                let mid = 0.5 * (dry_l + dry_r);
                let out = self
                    .left
                    .tick(mid, g, k, a1, a2, a3, morph, bp_mix, drive_lin, sat)
                    .morphed;
                (out, out)
            }
            SemChannelMode::MidSide => {
                let inv_sqrt2 = 0.707_106_781_186_547_6;
                let mid = (dry_l + dry_r) * inv_sqrt2;
                let side = (dry_l - dry_r) * inv_sqrt2;
                let mid_out = self
                    .left
                    .tick(mid, g, k, a1, a2, a3, morph, bp_mix, drive_lin, sat)
                    .morphed;
                let side_out = self
                    .right
                    .tick(side, g, k, a1, a2, a3, morph, bp_mix, drive_lin, sat)
                    .morphed;
                (
                    (mid_out + side_out) * inv_sqrt2,
                    (mid_out - side_out) * inv_sqrt2,
                )
            }
        };

        let out_l = (dry_l * (1.0 - wet_dry) + wet_l * wet_dry) * out_gain;
        let out_r = (dry_r * (1.0 - wet_dry) + wet_r * wet_dry) * out_gain;
        self.record_output_peak(out_l);
        self.record_output_peak(out_r);
        (out_l, out_r)
    }

    pub fn process_mono_block(&mut self, buffer: &mut [f64]) {
        for sample in buffer.iter_mut() {
            *sample = self.process_mono_outputs(*sample).morphed;
        }
    }

    pub fn process_stereo_block(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
    ) -> Result<(), SemFilterError> {
        if left.len() != right.len() {
            return Err(SemFilterError::ChannelLengthMismatch {
                left_len: left.len(),
                right_len: right.len(),
            });
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let (out_l, out_r) = self.process_frame(*l, *r);
            *l = out_l;
            *r = out_r;
        }
        Ok(())
    }

    pub fn process_interleaved_stereo(&mut self, buffer: &mut [f64]) -> Result<(), SemFilterError> {
        if !buffer.len().is_multiple_of(2) {
            return Err(SemFilterError::OddInterleavedLength { len: buffer.len() });
        }
        for pair in buffer.chunks_exact_mut(2) {
            let (out_l, out_r) = self.process_frame(pair[0], pair[1]);
            pair[0] = out_l;
            pair[1] = out_r;
        }
        Ok(())
    }

    pub fn evaluate_frequency_response(&self, freq_hz: f64) -> SemFrequencyResponse {
        let sr = self.params.sample_rate_hz;
        let f = clamp_f64(freq_hz, 1.0, sr * 0.499);
        let (g, k, _, _, _) = compute_svf_coeffs(self.params.cutoff_hz, self.params.q, sr);
        let w = TAU_F64 * f / sr;
        let (sin_w, cos_w) = sin_cos_f64(w);

        let zr = cos_w;
        let zi = -sin_w;
        let one_minus_zr = 1.0 - zr;
        let one_plus_zr = 1.0 + zr;

        let denom_s = one_plus_zr * one_plus_zr + zi * zi;
        let sr_re = (one_minus_zr * one_plus_zr - zi * zi) / denom_s;
        let sr_im = (-zi * one_plus_zr - one_minus_zr * zi) / denom_s;

        let g_safe = if g < EPSILON_F64 { EPSILON_F64 } else { g };
        let u_re = sr_re / g_safe;
        let u_im = sr_im / g_safe;

        let u2_re = u_re * u_re - u_im * u_im;
        let u2_im = 2.0 * u_re * u_im;

        let d_re = u2_re + k * u_re + 1.0;
        let d_im = u2_im + k * u_im;

        let (w_lp, w_hp) = morph_weights(self.params.morph);
        let bp_mix = self.params.bp_mix;

        let n_morph_re = w_lp + w_hp * u2_re;
        let n_morph_im = w_hp * u2_im;

        let n_bp_re = u_re;
        let n_bp_im = u_im;

        let n_re = n_morph_re * (1.0 - bp_mix) + n_bp_re * bp_mix;
        let n_im = n_morph_im * (1.0 - bp_mix) + n_bp_im * bp_mix;

        let d_mag2 = d_re * d_re + d_im * d_im;
        let h_wet_re = if d_mag2 > EPSILON_F64 {
            (n_re * d_re + n_im * d_im) / d_mag2
        } else {
            0.0
        };
        let h_wet_im = if d_mag2 > EPSILON_F64 {
            (n_im * d_re - n_re * d_im) / d_mag2
        } else {
            0.0
        };

        let out_gain = db_to_linear_f64(self.params.output_gain_db);
        let wet_dry = self.params.wet_dry;
        let h_re = if self.params.bypass {
            1.0
        } else {
            ((1.0 - wet_dry) + wet_dry * h_wet_re) * out_gain
        };
        let h_im = if self.params.bypass {
            0.0
        } else {
            wet_dry * h_wet_im * out_gain
        };

        let mag = sqrt_f64(h_re * h_re + h_im * h_im);
        SemFrequencyResponse {
            freq_hz: f,
            magnitude_linear: mag,
            magnitude_db: linear_to_db_f64(mag),
            phase_radians: atan2_f64(h_im, h_re),
        }
    }

    fn sanitize_input(&mut self, value: f64) -> f64 {
        if value.is_finite() {
            value
        } else {
            self.sanitized_samples = self.sanitized_samples.saturating_add(1);
            0.0
        }
    }

    fn record_input_peak(&mut self, value: f64) {
        let a = abs_f64(value);
        if a > self.peak_input_lin {
            self.peak_input_lin = a;
        }
    }

    fn record_output_peak(&mut self, value: f64) {
        let a = abs_f64(value);
        if a > self.peak_output_lin {
            self.peak_output_lin = a;
        }
    }
}

fn compute_smoothing_coeff(sample_rate_hz: f64, smoothing_ms: f64) -> f64 {
    if smoothing_ms <= 0.0 || sample_rate_hz <= 0.0 {
        0.0
    } else {
        let samples = sample_rate_hz * smoothing_ms * 0.001;
        exp_f64(-1.0 / samples)
    }
}

fn compute_svf_coeffs(cutoff_hz: f64, q: f64, sample_rate_hz: f64) -> (f64, f64, f64, f64, f64) {
    let fc = clamp_f64(cutoff_hz, MIN_CUTOFF_HZ, sample_rate_hz * MAX_NYQUIST_RATIO);
    let q_safe = clamp_f64(q, MIN_Q, MAX_Q);
    let g = tan_f64(PI_F64 * fc / sample_rate_hz);
    let k = 1.0 / q_safe;
    let a1 = 1.0 / (1.0 + g * (g + k));
    let a2 = g * a1;
    let a3 = g * a2;
    (g, k, a1, a2, a3)
}

fn morph_weights(morph: f64) -> (f64, f64) {
    let m = clamp_f64(morph, -1.0, 1.0);
    if m < 0.0 {
        (1.0, 1.0 + m)
    } else {
        (1.0 - m, 1.0)
    }
}

fn eval_morph_mix(lp: f64, hp: f64, morph: f64) -> f64 {
    let (w_lp, w_hp) = morph_weights(morph);
    w_lp * lp + w_hp * hp
}

pub fn abs_f64(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
}

pub fn clamp_f64(x: f64, min_val: f64, max_val: f64) -> f64 {
    if x < min_val {
        min_val
    } else if x > max_val {
        max_val
    } else {
        x
    }
}

pub fn floor_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return x;
    }
    let truncated = x as i64;
    let tf = truncated as f64;
    if x < tf { tf - 1.0 } else { tf }
}

pub fn sqrt_f64(x: f64) -> f64 {
    if !x.is_finite() || x < 0.0 {
        return f64::NAN;
    }
    if x == 0.0 {
        return 0.0;
    }
    let mut guess = if x > 1.0 { x } else { 1.0 };
    let mut i = 0;
    while i < 16 {
        let next = 0.5 * (guess + x / guess);
        if abs_f64(next - guess) <= 1.0e-15 * next {
            guess = next;
            break;
        }
        guess = next;
        i += 1;
    }
    guess
}

pub fn sin_cos_f64(angle: f64) -> (f64, f64) {
    if !angle.is_finite() {
        return (f64::NAN, f64::NAN);
    }
    let turns = floor_f64((angle + PI_F64) / TAU_F64);
    let mut x = angle - turns * TAU_F64;
    let mut sign_cos = 1.0;
    if x > HALF_PI_F64 {
        x = PI_F64 - x;
        sign_cos = -1.0;
    } else if x < -HALF_PI_F64 {
        x = -PI_F64 - x;
        sign_cos = -1.0;
    }
    let x2 = x * x;
    let sin_val = x
        * (1.0
            + x2 * (-1.0 / 6.0
                + x2 * (1.0 / 120.0
                    + x2 * (-1.0 / 5_040.0
                        + x2 * (1.0 / 362_880.0
                            + x2 * (-1.0 / 39_916_800.0 + x2 * (1.0 / 6_227_020_800.0)))))));
    let cos_val = sign_cos
        * (1.0
            + x2 * (-0.5
                + x2 * (1.0 / 24.0
                    + x2 * (-1.0 / 720.0
                        + x2 * (1.0 / 40_320.0
                            + x2 * (-1.0 / 3_628_800.0 + x2 * (1.0 / 479_001_600.0)))))));
    (sin_val, cos_val)
}

pub fn tan_f64(angle: f64) -> f64 {
    let (s, c) = sin_cos_f64(angle);
    if abs_f64(c) < 1.0e-12 {
        if s >= 0.0 { 1.0e12 } else { -1.0e12 }
    } else {
        s / c
    }
}

pub fn exp_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return x;
    }
    if x < -708.0 {
        return 0.0;
    }
    if x > 708.0 {
        return f64::INFINITY;
    }
    let k = floor_f64(x / LN2_F64 + 0.5);
    let r = x - k * LN2_F64;
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut n = 1;
    while n <= 18 {
        term *= r / (n as f64);
        sum += term;
        if abs_f64(term) < 1.0e-15 {
            break;
        }
        n += 1;
    }
    let ki = k as i32;
    if ki >= 0 {
        let mut scale = 1.0;
        let mut i = 0;
        while i < ki {
            scale *= 2.0;
            i += 1;
        }
        sum * scale
    } else {
        let mut scale = 1.0;
        let mut i = 0;
        let steps = -ki;
        while i < steps {
            scale *= 0.5;
            i += 1;
        }
        sum * scale
    }
}

pub fn ln_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return f64::NEG_INFINITY;
    }
    let mut v = x;
    let mut k = 0.0;
    while v >= 2.0 {
        v *= 0.5;
        k += 1.0;
    }
    while v < 0.5 {
        v *= 2.0;
        k -= 1.0;
    }
    let y = (v - 1.0) / (v + 1.0);
    let y2 = y * y;
    let mut term = y;
    let mut sum = y;
    let mut n = 1;
    while n <= 20 {
        term *= y2;
        sum += term / ((2 * n + 1) as f64);
        if abs_f64(term) < 1.0e-15 {
            break;
        }
        n += 1;
    }
    2.0 * sum + k * LN2_F64
}

pub fn log10_f64(x: f64) -> f64 {
    ln_f64(x) / LN10_F64
}

pub fn pow10_f64(x: f64) -> f64 {
    exp_f64(x * LN10_F64)
}

pub fn tanh_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return if x.is_sign_negative() { -1.0 } else { 1.0 };
    }
    if x > 18.0 {
        return 1.0;
    }
    if x < -18.0 {
        return -1.0;
    }
    let e2x = exp_f64(2.0 * x);
    (e2x - 1.0) / (e2x + 1.0)
}

pub fn atan_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return if x.is_sign_negative() {
            -HALF_PI_F64
        } else {
            HALF_PI_F64
        };
    }
    let neg = x < 0.0;
    let mut v = if neg { -x } else { x };
    let invert = v > 1.0;
    if invert {
        v = 1.0 / v;
    }
    let reduce = v > 0.267_949_192_431_122_7;
    if reduce {
        let sqrt3 = 1.732_050_807_568_877_2;
        v = (sqrt3 * v - 1.0) / (sqrt3 + v);
    }
    let v2 = v * v;
    let mut poly = v;
    let mut term = v;
    let mut n = 1;
    while n <= 16 {
        term *= -v2;
        poly += term / ((2 * n + 1) as f64);
        if abs_f64(term) < 1.0e-15 {
            break;
        }
        n += 1;
    }
    if reduce {
        poly += PI_F64 / 6.0;
    }
    if invert {
        poly = HALF_PI_F64 - poly;
    }
    if neg { -poly } else { poly }
}

pub fn atan2_f64(y: f64, x: f64) -> f64 {
    if x > 0.0 {
        atan_f64(y / x)
    } else if x < 0.0 && y >= 0.0 {
        atan_f64(y / x) + PI_F64
    } else if x < 0.0 && y < 0.0 {
        atan_f64(y / x) - PI_F64
    } else if x == 0.0 && y > 0.0 {
        HALF_PI_F64
    } else if x == 0.0 && y < 0.0 {
        -HALF_PI_F64
    } else {
        0.0
    }
}

pub fn db_to_linear_f64(db: f64) -> f64 {
    if !db.is_finite() {
        return 0.0;
    }
    if db <= FLOOR_DB {
        0.0
    } else {
        pow10_f64(db * 0.05)
    }
}

pub fn linear_to_db_f64(linear: f64) -> f64 {
    if !linear.is_finite() || linear <= MIN_LINEAR {
        FLOOR_DB
    } else {
        20.0 * log10_f64(linear)
    }
}
