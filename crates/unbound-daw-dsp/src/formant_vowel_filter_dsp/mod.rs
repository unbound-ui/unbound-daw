#[cfg(test)]
mod tests;

use core::f32::consts::PI;
use core::fmt;

const MAX_FORMANTS: usize = 5;
const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
const MIN_MORPH_POS: f32 = 0.0;
const MAX_MORPH_POS: f32 = 4.0;
const MIN_FORMANT_SHIFT_ST: f32 = -12.0;
const MAX_FORMANT_SHIFT_ST: f32 = 12.0;
const MIN_RESONANCE_SCALE: f32 = 0.25;
const MAX_RESONANCE_SCALE: f32 = 4.0;
const MIN_TILT_DB: f32 = -12.0;
const MAX_TILT_DB: f32 = 12.0;
const MIN_MIX: f32 = 0.0;
const MAX_MIX: f32 = 1.0;
const MIN_OUTPUT_GAIN_DB: f32 = -24.0;
const MAX_OUTPUT_GAIN_DB: f32 = 24.0;
const MIN_STEREO_SPREAD_ST: f32 = -2.0;
const MAX_STEREO_SPREAD_ST: f32 = 2.0;
const MIN_DRIVE: f32 = 0.0;
const MAX_DRIVE: f32 = 1.0;
const DENORMAL_FLOOR: f32 = 1.0e-24;
const EPSILON: f32 = 1.0e-7;
const LOG2_E: f32 = 1.442_695;
const LN_2: f32 = 0.693_147_2;
const LN_10: f32 = 2.302_585_1;
const MIN_FREQ_HZ: f32 = 20.0;
const NYQUIST_MARGIN: f32 = 0.45;
const SMOOTH_COEFF_EPS: f32 = 1.0e-4;
const OUTPUT_CLIP_LIMIT: f32 = 4.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VowelPreset {
    A,
    E,
    I,
    O,
    U,
}

impl VowelPreset {
    pub fn as_index(self) -> usize {
        match self {
            Self::A => 0,
            Self::E => 1,
            Self::I => 2,
            Self::O => 3,
            Self::U => 4,
        }
    }

    pub fn from_index(index: usize) -> Self {
        match index {
            0 => Self::A,
            1 => Self::E,
            2 => Self::I,
            3 => Self::O,
            _ => Self::U,
        }
    }

    pub fn morph_position(self) -> f32 {
        self.as_index() as f32
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::A => "元音 A",
            Self::E => "元音 E",
            Self::I => "元音 I",
            Self::O => "元音 O",
            Self::U => "元音 U",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VoiceProfile {
    Male,
    Female,
    Child,
    Robot,
}

impl VoiceProfile {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Male => "男声基准",
            Self::Female => "女声基准",
            Self::Child => "童声基准",
            Self::Robot => "机械声基准",
        }
    }

    fn frequency_scale(self) -> f32 {
        match self {
            Self::Male => 1.0,
            Self::Female => 1.18,
            Self::Child => 1.35,
            Self::Robot => 0.96,
        }
    }

    fn q_scale(self) -> f32 {
        match self {
            Self::Male => 1.0,
            Self::Female => 1.05,
            Self::Child => 0.95,
            Self::Robot => 2.25,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FilterTopology {
    Parallel,
    Series,
}

impl FilterTopology {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Parallel => "并联共振腔",
            Self::Series => "串联共振腔",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FormantFilterError {
    InvalidSampleRate,
    InvalidMorphPosition,
    InvalidFormantShift,
    InvalidResonance,
    InvalidMix,
    InvalidOutputGain,
    InvalidStereoSpread,
    InvalidTilt,
    InvalidDrive,
    InvalidBandCount,
    BufferLengthMismatch,
}

impl FormantFilterError {
    pub fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为有限数值且位于 8000 Hz 至 384000 Hz 之间",
            Self::InvalidMorphPosition => "元音形变位置必须为有限数值且位于 0.0 至 4.0 之间",
            Self::InvalidFormantShift => "共振峰偏移必须为有限数值且位于 -12.0 至 12.0 半音之间",
            Self::InvalidResonance => "共振峰品质因数缩放必须为有限数值且位于 0.25 至 4.0 之间",
            Self::InvalidMix => "干湿比必须为有限数值且位于 0.0 至 1.0 之间",
            Self::InvalidOutputGain => "输出增益必须为有限数值且位于 -24.0 至 24.0 dB 之间",
            Self::InvalidStereoSpread => "立体声展宽偏移必须为有限数值且位于 -2.0 至 2.0 半音之间",
            Self::InvalidTilt => "频谱倾斜必须为有限数值且位于 -12.0 至 12.0 dB 之间",
            Self::InvalidDrive => "饱和驱动必须为有限数值且位于 0.0 至 1.0 之间",
            Self::InvalidBandCount => "有效共振峰频段数必须位于 1 至 5 之间",
            Self::BufferLengthMismatch => "左右声道缓冲区长度不一致",
        }
    }
}

impl fmt::Display for FormantFilterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

impl core::error::Error for FormantFilterError {}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FormantBand {
    pub frequency_hz: f32,
    pub q: f32,
    pub gain_db: f32,
}

impl FormantBand {
    fn new(frequency_hz: f32, q: f32, gain_db: f32) -> Self {
        Self {
            frequency_hz,
            q,
            gain_db,
        }
    }
}

const BASE_VOWEL_TABLES: [[FormantBand; MAX_FORMANTS]; 5] = [
    [
        FormantBand {
            frequency_hz: 730.0,
            q: 8.1,
            gain_db: 0.0,
        },
        FormantBand {
            frequency_hz: 1_090.0,
            q: 15.6,
            gain_db: -4.0,
        },
        FormantBand {
            frequency_hz: 2_440.0,
            q: 24.4,
            gain_db: -10.0,
        },
        FormantBand {
            frequency_hz: 3_400.0,
            q: 26.0,
            gain_db: -16.0,
        },
        FormantBand {
            frequency_hz: 4_500.0,
            q: 28.0,
            gain_db: -22.0,
        },
    ],
    [
        FormantBand {
            frequency_hz: 530.0,
            q: 8.8,
            gain_db: 0.0,
        },
        FormantBand {
            frequency_hz: 1_840.0,
            q: 20.4,
            gain_db: -3.5,
        },
        FormantBand {
            frequency_hz: 2_480.0,
            q: 24.8,
            gain_db: -9.0,
        },
        FormantBand {
            frequency_hz: 3_500.0,
            q: 26.0,
            gain_db: -15.5,
        },
        FormantBand {
            frequency_hz: 4_500.0,
            q: 28.0,
            gain_db: -21.5,
        },
    ],
    [
        FormantBand {
            frequency_hz: 270.0,
            q: 6.75,
            gain_db: 0.0,
        },
        FormantBand {
            frequency_hz: 2_290.0,
            q: 25.4,
            gain_db: -4.5,
        },
        FormantBand {
            frequency_hz: 3_010.0,
            q: 25.0,
            gain_db: -10.5,
        },
        FormantBand {
            frequency_hz: 3_700.0,
            q: 27.0,
            gain_db: -16.5,
        },
        FormantBand {
            frequency_hz: 4_500.0,
            q: 29.0,
            gain_db: -22.5,
        },
    ],
    [
        FormantBand {
            frequency_hz: 570.0,
            q: 8.1,
            gain_db: 0.0,
        },
        FormantBand {
            frequency_hz: 840.0,
            q: 12.0,
            gain_db: -4.5,
        },
        FormantBand {
            frequency_hz: 2_410.0,
            q: 24.1,
            gain_db: -12.0,
        },
        FormantBand {
            frequency_hz: 3_400.0,
            q: 26.0,
            gain_db: -17.5,
        },
        FormantBand {
            frequency_hz: 4_500.0,
            q: 28.0,
            gain_db: -23.0,
        },
    ],
    [
        FormantBand {
            frequency_hz: 300.0,
            q: 6.0,
            gain_db: 0.0,
        },
        FormantBand {
            frequency_hz: 870.0,
            q: 14.5,
            gain_db: -5.5,
        },
        FormantBand {
            frequency_hz: 2_240.0,
            q: 22.4,
            gain_db: -13.5,
        },
        FormantBand {
            frequency_hz: 3_300.0,
            q: 26.0,
            gain_db: -19.0,
        },
        FormantBand {
            frequency_hz: 4_500.0,
            q: 28.0,
            gain_db: -24.0,
        },
    ],
];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FormantFilterConfig {
    pub sample_rate_hz: f32,
    pub voice_profile: VoiceProfile,
    pub topology: FilterTopology,
    pub active_bands: usize,
    pub morph_position: f32,
    pub formant_shift_semitones: f32,
    pub resonance_scale: f32,
    pub tilt_db: f32,
    pub mix: f32,
    pub output_gain_db: f32,
    pub stereo_spread_semitones: f32,
    pub drive: f32,
    pub bypass: bool,
}

impl Default for FormantFilterConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            voice_profile: VoiceProfile::Male,
            topology: FilterTopology::Parallel,
            active_bands: MAX_FORMANTS,
            morph_position: 0.0,
            formant_shift_semitones: 0.0,
            resonance_scale: 1.0,
            tilt_db: 0.0,
            mix: 1.0,
            output_gain_db: 0.0,
            stereo_spread_semitones: 0.0,
            drive: 0.0,
            bypass: false,
        }
    }
}

impl FormantFilterConfig {
    pub fn validate(&self) -> Result<(), FormantFilterError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(FormantFilterError::InvalidSampleRate);
        }
        if self.active_bands == 0 || self.active_bands > MAX_FORMANTS {
            return Err(FormantFilterError::InvalidBandCount);
        }
        validate_range(
            self.morph_position,
            MIN_MORPH_POS,
            MAX_MORPH_POS,
            FormantFilterError::InvalidMorphPosition,
        )?;
        validate_range(
            self.formant_shift_semitones,
            MIN_FORMANT_SHIFT_ST,
            MAX_FORMANT_SHIFT_ST,
            FormantFilterError::InvalidFormantShift,
        )?;
        validate_range(
            self.resonance_scale,
            MIN_RESONANCE_SCALE,
            MAX_RESONANCE_SCALE,
            FormantFilterError::InvalidResonance,
        )?;
        validate_range(
            self.tilt_db,
            MIN_TILT_DB,
            MAX_TILT_DB,
            FormantFilterError::InvalidTilt,
        )?;
        validate_range(self.mix, MIN_MIX, MAX_MIX, FormantFilterError::InvalidMix)?;
        validate_range(
            self.output_gain_db,
            MIN_OUTPUT_GAIN_DB,
            MAX_OUTPUT_GAIN_DB,
            FormantFilterError::InvalidOutputGain,
        )?;
        validate_range(
            self.stereo_spread_semitones,
            MIN_STEREO_SPREAD_ST,
            MAX_STEREO_SPREAD_ST,
            FormantFilterError::InvalidStereoSpread,
        )?;
        validate_range(
            self.drive,
            MIN_DRIVE,
            MAX_DRIVE,
            FormantFilterError::InvalidDrive,
        )?;
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FormantTelemetry {
    pub active_bands: usize,
    pub morph_position: f32,
    pub bands: [FormantBand; MAX_FORMANTS],
    pub dry_rms: f32,
    pub wet_rms: f32,
    pub peak_out: f32,
    pub clipped: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct BiquadCoeffs {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    band_gain_lin: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct BiquadState {
    z1: f32,
    z2: f32,
}

impl BiquadState {
    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    fn process(&mut self, input: f32, coeffs: &BiquadCoeffs) -> f32 {
        let out = coeffs.b0 * input + self.z1;
        let next_z1 = coeffs.b1 * input - coeffs.a1 * out + self.z2;
        let next_z2 = coeffs.b2 * input - coeffs.a2 * out;
        self.z1 = flush_denormal(next_z1);
        self.z2 = flush_denormal(next_z2);
        sanitize_sample(out)
    }
}

#[derive(Clone, Debug)]
pub struct FormantVowelFilterDsp {
    config: FormantFilterConfig,
    smooth_morph: f32,
    smooth_mix: f32,
    smooth_gain_lin: f32,
    target_gain_lin: f32,
    smooth_alpha: f32,
    coeffs_left: [BiquadCoeffs; MAX_FORMANTS],
    coeffs_right: [BiquadCoeffs; MAX_FORMANTS],
    bands_center: [FormantBand; MAX_FORMANTS],
    states: [[BiquadState; MAX_FORMANTS]; 2],
    samples_since_update: usize,
    update_interval_samples: usize,
}

impl FormantVowelFilterDsp {
    pub fn new(config: FormantFilterConfig) -> Result<Self, FormantFilterError> {
        config.validate()?;
        let target_gain_lin = db_to_linear(config.output_gain_db);
        let smooth_alpha = compute_one_pole_alpha(config.sample_rate_hz, 12.0);
        let update_interval_samples = ((config.sample_rate_hz * 0.000_5) as usize).clamp(8, 64);
        let mut instance = Self {
            config,
            smooth_morph: config.morph_position,
            smooth_mix: config.mix,
            smooth_gain_lin: target_gain_lin,
            target_gain_lin,
            smooth_alpha,
            coeffs_left: [BiquadCoeffs::default(); MAX_FORMANTS],
            coeffs_right: [BiquadCoeffs::default(); MAX_FORMANTS],
            bands_center: [FormantBand::new(0.0, 1.0, 0.0); MAX_FORMANTS],
            states: [[BiquadState::default(); MAX_FORMANTS]; 2],
            samples_since_update: 0,
            update_interval_samples,
        };
        instance.recompute_coefficients();
        Ok(instance)
    }

    pub fn config(&self) -> FormantFilterConfig {
        self.config
    }

    pub fn active_bands(&self) -> [FormantBand; MAX_FORMANTS] {
        self.bands_center
    }

    pub fn reset(&mut self) {
        for ch in 0..2 {
            for band in 0..MAX_FORMANTS {
                self.states[ch][band].reset();
            }
        }
        self.smooth_morph = self.config.morph_position;
        self.smooth_mix = self.config.mix;
        self.smooth_gain_lin = self.target_gain_lin;
        self.samples_since_update = 0;
        self.recompute_coefficients();
    }

    pub fn set_config(&mut self, config: FormantFilterConfig) -> Result<(), FormantFilterError> {
        config.validate()?;
        let sample_rate_changed = (config.sample_rate_hz - self.config.sample_rate_hz).abs() > 0.1;
        self.config = config;
        self.target_gain_lin = db_to_linear(config.output_gain_db);
        if sample_rate_changed {
            self.smooth_alpha = compute_one_pole_alpha(config.sample_rate_hz, 12.0);
            self.update_interval_samples =
                ((config.sample_rate_hz * 0.000_5) as usize).clamp(8, 64);
        }
        self.recompute_coefficients();
        Ok(())
    }

    pub fn set_sample_rate(&mut self, sample_rate_hz: f32) -> Result<(), FormantFilterError> {
        let mut next = self.config;
        next.sample_rate_hz = sample_rate_hz;
        self.set_config(next)
    }

    pub fn set_vowel(&mut self, vowel: VowelPreset) {
        self.config.morph_position = vowel.morph_position();
        self.smooth_morph = self.config.morph_position;
        self.recompute_coefficients();
    }

    pub fn set_morph_position(&mut self, position: f32) -> Result<(), FormantFilterError> {
        validate_range(
            position,
            MIN_MORPH_POS,
            MAX_MORPH_POS,
            FormantFilterError::InvalidMorphPosition,
        )?;
        self.config.morph_position = position;
        Ok(())
    }

    pub fn set_formant_shift_semitones(
        &mut self,
        semitones: f32,
    ) -> Result<(), FormantFilterError> {
        validate_range(
            semitones,
            MIN_FORMANT_SHIFT_ST,
            MAX_FORMANT_SHIFT_ST,
            FormantFilterError::InvalidFormantShift,
        )?;
        self.config.formant_shift_semitones = semitones;
        self.recompute_coefficients();
        Ok(())
    }

    pub fn set_resonance_scale(&mut self, scale: f32) -> Result<(), FormantFilterError> {
        validate_range(
            scale,
            MIN_RESONANCE_SCALE,
            MAX_RESONANCE_SCALE,
            FormantFilterError::InvalidResonance,
        )?;
        self.config.resonance_scale = scale;
        self.recompute_coefficients();
        Ok(())
    }

    pub fn set_mix(&mut self, mix: f32) -> Result<(), FormantFilterError> {
        validate_range(mix, MIN_MIX, MAX_MIX, FormantFilterError::InvalidMix)?;
        self.config.mix = mix;
        Ok(())
    }

    pub fn set_output_gain_db(&mut self, gain_db: f32) -> Result<(), FormantFilterError> {
        validate_range(
            gain_db,
            MIN_OUTPUT_GAIN_DB,
            MAX_OUTPUT_GAIN_DB,
            FormantFilterError::InvalidOutputGain,
        )?;
        self.config.output_gain_db = gain_db;
        self.target_gain_lin = db_to_linear(gain_db);
        Ok(())
    }

    pub fn set_topology(&mut self, topology: FilterTopology) {
        self.config.topology = topology;
        self.recompute_coefficients();
    }

    pub fn set_voice_profile(&mut self, profile: VoiceProfile) {
        self.config.voice_profile = profile;
        self.recompute_coefficients();
    }

    pub fn set_stereo_spread_semitones(
        &mut self,
        semitones: f32,
    ) -> Result<(), FormantFilterError> {
        validate_range(
            semitones,
            MIN_STEREO_SPREAD_ST,
            MAX_STEREO_SPREAD_ST,
            FormantFilterError::InvalidStereoSpread,
        )?;
        self.config.stereo_spread_semitones = semitones;
        self.recompute_coefficients();
        Ok(())
    }

    pub fn set_tilt_db(&mut self, tilt_db: f32) -> Result<(), FormantFilterError> {
        validate_range(
            tilt_db,
            MIN_TILT_DB,
            MAX_TILT_DB,
            FormantFilterError::InvalidTilt,
        )?;
        self.config.tilt_db = tilt_db;
        self.recompute_coefficients();
        Ok(())
    }

    pub fn set_drive(&mut self, drive: f32) -> Result<(), FormantFilterError> {
        validate_range(
            drive,
            MIN_DRIVE,
            MAX_DRIVE,
            FormantFilterError::InvalidDrive,
        )?;
        self.config.drive = drive;
        Ok(())
    }

    pub fn set_bypass(&mut self, bypass: bool) {
        self.config.bypass = bypass;
    }

    pub fn snap_smoothers(&mut self) {
        self.smooth_morph = self.config.morph_position;
        self.smooth_mix = self.config.mix;
        self.smooth_gain_lin = self.target_gain_lin;
        self.recompute_coefficients();
    }

    pub fn process_sample(&mut self, left: f32, right: f32) -> (f32, f32) {
        let dry_l = sanitize_sample(left);
        let dry_r = sanitize_sample(right);
        if self.config.bypass {
            return (dry_l, dry_r);
        }

        self.advance_smoothers();

        let wet_l = self.process_channel_sample(0, dry_l);
        let wet_r = self.process_channel_sample(1, dry_r);

        let wet_l = apply_soft_drive(wet_l, self.config.drive);
        let wet_r = apply_soft_drive(wet_r, self.config.drive);

        let mix = self.smooth_mix;
        let dry_weight = 1.0 - mix;
        let gain = self.smooth_gain_lin;

        let out_l = clamp_output((dry_l * dry_weight + wet_l * mix) * gain);
        let out_r = clamp_output((dry_r * dry_weight + wet_r * mix) * gain);
        (out_l, out_r)
    }

    pub fn process_stereo_block(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<FormantTelemetry, FormantFilterError> {
        if left.len() != right.len() {
            return Err(FormantFilterError::BufferLengthMismatch);
        }

        let mut dry_sq_sum: f32 = 0.0;
        let mut wet_sq_sum: f32 = 0.0;
        let mut peak_out: f32 = 0.0;
        let mut clipped = false;
        let count = left.len();

        for idx in 0..count {
            let dry_l = sanitize_sample(left[idx]);
            let dry_r = sanitize_sample(right[idx]);
            dry_sq_sum += 0.5 * (dry_l * dry_l + dry_r * dry_r);

            let (out_l, out_r) = self.process_sample(dry_l, dry_r);
            wet_sq_sum += 0.5 * (out_l * out_l + out_r * out_r);
            let local_peak = out_l.abs().max(out_r.abs());
            if local_peak > peak_out {
                peak_out = local_peak;
            }
            if local_peak >= OUTPUT_CLIP_LIMIT {
                clipped = true;
            }
            left[idx] = out_l;
            right[idx] = out_r;
        }

        let inv_n = if count > 0 { 1.0 / count as f32 } else { 0.0 };
        Ok(FormantTelemetry {
            active_bands: self.config.active_bands,
            morph_position: self.smooth_morph,
            bands: self.bands_center,
            dry_rms: sqrt_approx(dry_sq_sum * inv_n),
            wet_rms: sqrt_approx(wet_sq_sum * inv_n),
            peak_out,
            clipped,
        })
    }

    pub fn process_interleaved(
        &mut self,
        buffer: &mut [f32],
    ) -> Result<FormantTelemetry, FormantFilterError> {
        if buffer.len() % 2 != 0 {
            return Err(FormantFilterError::BufferLengthMismatch);
        }
        let frames = buffer.len() / 2;
        let mut dry_sq_sum: f32 = 0.0;
        let mut wet_sq_sum: f32 = 0.0;
        let mut peak_out: f32 = 0.0;
        let mut clipped = false;

        for frame in 0..frames {
            let i = frame * 2;
            let dry_l = sanitize_sample(buffer[i]);
            let dry_r = sanitize_sample(buffer[i + 1]);
            dry_sq_sum += 0.5 * (dry_l * dry_l + dry_r * dry_r);

            let (out_l, out_r) = self.process_sample(dry_l, dry_r);
            wet_sq_sum += 0.5 * (out_l * out_l + out_r * out_r);
            let local_peak = out_l.abs().max(out_r.abs());
            if local_peak > peak_out {
                peak_out = local_peak;
            }
            if local_peak >= OUTPUT_CLIP_LIMIT {
                clipped = true;
            }
            buffer[i] = out_l;
            buffer[i + 1] = out_r;
        }

        let inv_n = if frames > 0 { 1.0 / frames as f32 } else { 0.0 };
        Ok(FormantTelemetry {
            active_bands: self.config.active_bands,
            morph_position: self.smooth_morph,
            bands: self.bands_center,
            dry_rms: sqrt_approx(dry_sq_sum * inv_n),
            wet_rms: sqrt_approx(wet_sq_sum * inv_n),
            peak_out,
            clipped,
        })
    }

    pub fn evaluate_magnitude_db(&self, freq_hz: f32) -> f32 {
        let clamped_hz = freq_hz.clamp(MIN_FREQ_HZ, self.config.sample_rate_hz * NYQUIST_MARGIN);
        let omega = 2.0 * PI * clamped_hz / self.config.sample_rate_hz;
        let cos_w = cos_approx(omega);
        let sin_w = sin_approx(omega);
        let cos_2w = cos_w * cos_w - sin_w * sin_w;
        let sin_2w = 2.0 * sin_w * cos_w;

        let active = self.config.active_bands;
        let mag = match self.config.topology {
            FilterTopology::Parallel => {
                let mut sum_re = 0.0;
                let mut sum_im = 0.0;
                for i in 0..active {
                    let (re, im) =
                        eval_biquad_complex(&self.coeffs_left[i], cos_w, sin_w, cos_2w, sin_2w);
                    let w = self.coeffs_left[i].band_gain_lin;
                    sum_re += re * w;
                    sum_im += im * w;
                }
                sqrt_approx(sum_re * sum_re + sum_im * sum_im)
            }
            FilterTopology::Series => {
                let mut prod_re = 1.0;
                let mut prod_im = 0.0;
                for i in 0..active {
                    let (re, im) =
                        eval_biquad_complex(&self.coeffs_left[i], cos_w, sin_w, cos_2w, sin_2w);
                    let w = self.coeffs_left[i].band_gain_lin;
                    let nr = prod_re * (re * w) - prod_im * (im * w);
                    let ni = prod_re * (im * w) + prod_im * (re * w);
                    prod_re = nr;
                    prod_im = ni;
                }
                sqrt_approx(prod_re * prod_re + prod_im * prod_im)
            }
        };
        linear_to_db(mag)
    }

    fn process_channel_sample(&mut self, ch: usize, input: f32) -> f32 {
        let coeffs = if ch == 0 {
            &self.coeffs_left
        } else {
            &self.coeffs_right
        };
        let active = self.config.active_bands;
        match self.config.topology {
            FilterTopology::Parallel => {
                let mut sum = 0.0;
                for band in 0..active {
                    let y = self.states[ch][band].process(input, &coeffs[band]);
                    sum += y * coeffs[band].band_gain_lin;
                }
                sum
            }
            FilterTopology::Series => {
                let mut sig = input;
                for band in 0..active {
                    sig = self.states[ch][band].process(sig, &coeffs[band])
                        * coeffs[band].band_gain_lin;
                }
                sig
            }
        }
    }

    fn advance_smoothers(&mut self) {
        let alpha = self.smooth_alpha;
        self.smooth_mix += alpha * (self.config.mix - self.smooth_mix);
        if (self.config.mix - self.smooth_mix).abs() < SMOOTH_COEFF_EPS {
            self.smooth_mix = self.config.mix;
        }

        self.smooth_gain_lin += alpha * (self.target_gain_lin - self.smooth_gain_lin);
        if (self.target_gain_lin - self.smooth_gain_lin).abs() < SMOOTH_COEFF_EPS {
            self.smooth_gain_lin = self.target_gain_lin;
        }

        let morph_diff = self.config.morph_position - self.smooth_morph;
        if morph_diff.abs() > SMOOTH_COEFF_EPS {
            self.smooth_morph += alpha * morph_diff;
            self.samples_since_update += 1;
            if self.samples_since_update >= self.update_interval_samples {
                self.samples_since_update = 0;
                self.recompute_coefficients();
            }
        } else if self.smooth_morph != self.config.morph_position {
            self.smooth_morph = self.config.morph_position;
            self.samples_since_update = 0;
            self.recompute_coefficients();
        }
    }

    fn recompute_coefficients(&mut self) {
        let pos = self.smooth_morph.clamp(MIN_MORPH_POS, MAX_MORPH_POS);
        let idx_a = (pos as usize).min(3);
        let idx_b = idx_a + 1;
        let frac = pos - idx_a as f32;

        let profile_freq_scale = self.config.voice_profile.frequency_scale();
        let profile_q_scale = self.config.voice_profile.q_scale();
        let shift_ratio = exp2_approx(self.config.formant_shift_semitones / 12.0);
        let spread_half = self.config.stereo_spread_semitones * 0.5;
        let left_spread = exp2_approx(-spread_half / 12.0);
        let right_spread = exp2_approx(spread_half / 12.0);
        let nyquist_safe = self.config.sample_rate_hz * NYQUIST_MARGIN;

        for band in 0..MAX_FORMANTS {
            let a = BASE_VOWEL_TABLES[idx_a][band];
            let b = BASE_VOWEL_TABLES[idx_b][band];

            let interp_freq = log_interp(a.frequency_hz, b.frequency_hz, frac);
            let interp_q = a.q + (b.q - a.q) * frac;
            let tilt_offset = self.config.tilt_db * ((band as f32) - 2.0) * 0.25;
            let interp_gain_db = a.gain_db + (b.gain_db - a.gain_db) * frac + tilt_offset;

            let center_freq =
                (interp_freq * profile_freq_scale * shift_ratio).clamp(MIN_FREQ_HZ, nyquist_safe);
            let q = (interp_q * profile_q_scale * self.config.resonance_scale).clamp(0.5, 40.0);
            let gain_lin = match self.config.topology {
                FilterTopology::Parallel => db_to_linear(interp_gain_db),
                FilterTopology::Series => db_to_linear(interp_gain_db * 0.25),
            };

            self.bands_center[band] = FormantBand::new(center_freq, q, interp_gain_db);

            let freq_l = (center_freq * left_spread).clamp(MIN_FREQ_HZ, nyquist_safe);
            let freq_r = (center_freq * right_spread).clamp(MIN_FREQ_HZ, nyquist_safe);

            self.coeffs_left[band] =
                design_bandpass_biquad(freq_l, q, gain_lin, self.config.sample_rate_hz);
            self.coeffs_right[band] =
                design_bandpass_biquad(freq_r, q, gain_lin, self.config.sample_rate_hz);
        }
    }
}

pub fn interpolate_vowel_pair(
    from: VowelPreset,
    to: VowelPreset,
    t: f32,
) -> [FormantBand; MAX_FORMANTS] {
    let clamped_t = t.clamp(0.0, 1.0);
    let table_a = BASE_VOWEL_TABLES[from.as_index()];
    let table_b = BASE_VOWEL_TABLES[to.as_index()];
    let mut out = [FormantBand::new(0.0, 1.0, 0.0); MAX_FORMANTS];
    for i in 0..MAX_FORMANTS {
        out[i] = FormantBand {
            frequency_hz: log_interp(table_a[i].frequency_hz, table_b[i].frequency_hz, clamped_t),
            q: table_a[i].q + (table_b[i].q - table_a[i].q) * clamped_t,
            gain_db: table_a[i].gain_db + (table_b[i].gain_db - table_a[i].gain_db) * clamped_t,
        };
    }
    out
}

fn design_bandpass_biquad(
    freq_hz: f32,
    q: f32,
    band_gain_lin: f32,
    sample_rate_hz: f32,
) -> BiquadCoeffs {
    let w0 = 2.0 * PI * freq_hz / sample_rate_hz;
    let cos_w0 = cos_approx(w0);
    let sin_w0 = sin_approx(w0);
    let alpha = sin_w0 / (2.0 * q.max(0.5));
    let a0_inv = 1.0 / (1.0 + alpha);

    BiquadCoeffs {
        b0: alpha * a0_inv,
        b1: 0.0,
        b2: -alpha * a0_inv,
        a1: (-2.0 * cos_w0) * a0_inv,
        a2: (1.0 - alpha) * a0_inv,
        band_gain_lin,
    }
}

fn eval_biquad_complex(
    c: &BiquadCoeffs,
    cos_w: f32,
    sin_w: f32,
    cos_2w: f32,
    sin_2w: f32,
) -> (f32, f32) {
    let num_re = c.b0 + c.b1 * cos_w + c.b2 * cos_2w;
    let num_im = -c.b1 * sin_w - c.b2 * sin_2w;
    let den_re = 1.0 + c.a1 * cos_w + c.a2 * cos_2w;
    let den_im = -c.a1 * sin_w - c.a2 * sin_2w;
    let denom = (den_re * den_re + den_im * den_im).max(EPSILON);
    (
        (num_re * den_re + num_im * den_im) / denom,
        (num_im * den_re - num_re * den_im) / denom,
    )
}

fn validate_range(
    value: f32,
    min: f32,
    max: f32,
    err: FormantFilterError,
) -> Result<(), FormantFilterError> {
    if !value.is_finite() || value < min || value > max {
        return Err(err);
    }
    Ok(())
}

fn sanitize_sample(x: f32) -> f32 {
    if x.is_finite() { x } else { 0.0 }
}

fn flush_denormal(x: f32) -> f32 {
    if !x.is_finite() || x.abs() < DENORMAL_FLOOR {
        0.0
    } else {
        x
    }
}

fn clamp_output(x: f32) -> f32 {
    if !x.is_finite() {
        0.0
    } else {
        x.clamp(-OUTPUT_CLIP_LIMIT, OUTPUT_CLIP_LIMIT)
    }
}

fn apply_soft_drive(x: f32, drive: f32) -> f32 {
    if drive <= EPSILON {
        return x;
    }
    let gain = 1.0 + drive * 3.0;
    let driven = x * gain;
    let norm = tanh_approx(gain).max(EPSILON);
    tanh_approx(driven) / norm
}

fn compute_one_pole_alpha(sample_rate_hz: f32, time_ms: f32) -> f32 {
    let samples = (sample_rate_hz * time_ms * 0.001).max(1.0);
    1.0 - exp_approx(-1.0 / samples)
}

fn db_to_linear(db: f32) -> f32 {
    exp_approx(db * (LN_10 / 20.0))
}

fn linear_to_db(lin: f32) -> f32 {
    let safe = lin.max(1.0e-6);
    20.0 * log2_approx(safe) / (LOG2_E * LN_10)
}

fn log_interp(a: f32, b: f32, t: f32) -> f32 {
    let sa = a.max(EPSILON);
    let sb = b.max(EPSILON);
    let la = log2_approx(sa);
    let lb = log2_approx(sb);
    exp2_approx(la + (lb - la) * t)
}

fn wrap_pi(mut x: f32) -> f32 {
    let two_pi = 2.0 * PI;
    while x > PI {
        x -= two_pi;
    }
    while x < -PI {
        x += two_pi;
    }
    x
}

fn sin_approx(x: f32) -> f32 {
    let v = wrap_pi(x);
    let v2 = v * v;
    let mut term = v;
    let mut sum = v;
    term *= -v2 / 6.0;
    sum += term;
    term *= -v2 / 20.0;
    sum += term;
    term *= -v2 / 42.0;
    sum += term;
    term *= -v2 / 72.0;
    sum += term;
    term *= -v2 / 110.0;
    sum += term;
    sum
}

fn cos_approx(x: f32) -> f32 {
    sin_approx(x + PI * 0.5)
}

fn exp2_approx(x: f32) -> f32 {
    let clamped = x.clamp(-60.0, 60.0);
    let xi = floor_f32(clamped);
    let xf = clamped - xi;
    let poly = 1.0
        + xf * (0.693_147_2
            + xf * (0.240_226_5 + xf * (0.055_504_1 + xf * (0.009_618_1 + xf * 0.001_333_4))));
    let shift = xi as i32;
    let pow2 = if shift >= 0 {
        f32::from_bits(((shift + 127) as u32) << 23)
    } else {
        f32::from_bits(((127 + shift).max(1) as u32) << 23)
    };
    pow2 * poly
}

fn exp_approx(x: f32) -> f32 {
    exp2_approx(x * LOG2_E)
}

fn log2_approx(x: f32) -> f32 {
    let safe = x.max(1.0e-30);
    let bits = safe.to_bits();
    let exp = ((bits >> 23) & 0xff) as i32 - 127;
    let mant_bits = (bits & 0x007f_ffff) | (127 << 23);
    let m = f32::from_bits(mant_bits);
    let y = (m - 1.0) / (m + 1.0);
    let y2 = y * y;
    let ln_m = 2.0 * y * (1.0 + y2 * (0.333_333_34 + y2 * (0.2 + y2 * 0.142_857_15)));
    exp as f32 + ln_m / LN_2
}

fn floor_f32(x: f32) -> f32 {
    let t = x as i32;
    let tf = t as f32;
    if x < tf { tf - 1.0 } else { tf }
}

fn sqrt_approx(x: f32) -> f32 {
    if x <= 0.0 || !x.is_finite() {
        return 0.0;
    }
    let mut g = f32::from_bits((x.to_bits() >> 1) + 0x1fc0_0000);
    g = 0.5 * (g + x / g);
    g = 0.5 * (g + x / g);
    g = 0.5 * (g + x / g);
    g = 0.5 * (g + x / g);
    g
}

fn tanh_approx(x: f32) -> f32 {
    let clamped = x.clamp(-10.0, 10.0);
    let e2x = exp_approx(2.0 * clamped);
    (e2x - 1.0) / (e2x + 1.0)
}
