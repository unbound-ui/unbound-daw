#![cfg_attr(not(test), no_std)]

use core::fmt;

const FORMANT_BAND_COUNT: usize = 5;
const VOWEL_COUNT: usize = 5;
const TWO_PI: f64 = 6.28318530717958647692528676655900577;
const HALF_PI: f64 = 1.57079632679489661923132169163975144;
const LN_2: f64 = 0.693147180559945309417232121458176568;
const LN_10: f64 = 2.30258509299404568401799145468436421;
const SUBNORMAL_THRESHOLD: f64 = 1.0e-24;
const MIN_FORMANT_HZ: f64 = 40.0;
const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_SHIFT_SEMITONES: f64 = -24.0;
const MAX_SHIFT_SEMITONES: f64 = 24.0;
const MIN_WIDTH_SCALE: f64 = 0.25;
const MAX_WIDTH_SCALE: f64 = 4.0;
const MIN_AIR_SHELF_HZ: f64 = 1_500.0;
const MIN_AIR_SHELF_DB: f64 = -12.0;
const MAX_AIR_SHELF_DB: f64 = 12.0;
const MIN_DRIVE_DB: f64 = 0.0;
const MAX_DRIVE_DB: f64 = 24.0;
const MIN_SMOOTHING_MS: f64 = 0.0;
const MAX_SMOOTHING_MS: f64 = 200.0;
const MIN_SPREAD_CENTS: f64 = 0.0;
const MAX_SPREAD_CENTS: f64 = 100.0;
const MIN_Q: f64 = 0.5;
const MAX_Q: f64 = 40.0;

pub fn formant_band_count() -> usize {
    FORMANT_BAND_COUNT
}

pub fn vowel_count() -> usize {
    VOWEL_COUNT
}

pub fn default_planar_corners() -> [Vowel; 4] {
    [Vowel::A, Vowel::I, Vowel::O, Vowel::U]
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoiceProfile {
    Male,
    Female,
    Child,
    Synth,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Vowel {
    A,
    E,
    I,
    O,
    U,
}

impl Vowel {
    pub fn index(self) -> usize {
        match self {
            Self::A => 0,
            Self::E => 1,
            Self::I => 2,
            Self::O => 3,
            Self::U => 4,
        }
    }

    pub fn from_index(index: usize) -> Option<Self> {
        match index {
            0 => Some(Self::A),
            1 => Some(Self::E),
            2 => Some(Self::I),
            3 => Some(Self::O),
            4 => Some(Self::U),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FormantWidthMode {
    ConstantBandwidth,
    ConstantQ,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MorphMode {
    Linear1D { position: f64 },
    Planar2D { x: f64, y: f64, corners: [Vowel; 4] },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FormantSpec {
    pub frequency_hz: f64,
    pub bandwidth_hz: f64,
    pub gain_db: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FormantBankError {
    InvalidSampleRate,
    InvalidMorphPosition,
    InvalidPlanarCoordinates,
    InvalidFormantShift,
    InvalidWidthScale,
    InvalidAirShelfFrequency,
    InvalidAirShelfGain,
    InvalidDrive,
    InvalidSmoothingTime,
    InvalidDryWetMix,
    InvalidStereoSpread,
    InvalidQueryFrequency,
    MismatchedStereoBufferLength,
}

impl FormantBankError {
    pub fn message(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为有限数值且位于有效范围内",
            Self::InvalidMorphPosition => "一维元音插值位置必须为有限数值且位于零至四之间",
            Self::InvalidPlanarCoordinates => "二维元音插值坐标必须为有限数值且位于零至一之间",
            Self::InvalidFormantShift => "声道偏移半音数必须为有限数值且位于有效范围内",
            Self::InvalidWidthScale => "共振峰宽度缩放倍率必须为有限数值且位于有效范围内",
            Self::InvalidAirShelfFrequency => "高频气声搁架频率必须为有限数值且低于奈奎斯特频率",
            Self::InvalidAirShelfGain => "高频气声搁架增益必须为有限数值且位于有效范围内",
            Self::InvalidDrive => "前置软饱和激励量必须为有限数值且位于有效范围内",
            Self::InvalidSmoothingTime => "参数平滑时间必须为有限数值且位于有效范围内",
            Self::InvalidDryWetMix => "干湿比混合比例必须为有限数值且位于零至一之间",
            Self::InvalidStereoSpread => "立体声共振峰展宽音分数必须为有限数值且位于有效范围内",
            Self::InvalidQueryFrequency => "查询频率必须为有限数值且位于正频段与奈奎斯特频率之间",
            Self::MismatchedStereoBufferLength => "立体声左右声道缓冲区长度必须一致",
        }
    }
}

impl fmt::Display for FormantBankError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FormantBankConfig {
    pub sample_rate_hz: f64,
    pub voice_profile: VoiceProfile,
    pub width_mode: FormantWidthMode,
    pub morph_mode: MorphMode,
    pub formant_shift_semitones: f64,
    pub width_scale: f64,
    pub air_shelf_freq_hz: f64,
    pub air_shelf_gain_db: f64,
    pub drive_db: f64,
    pub smoothing_time_ms: f64,
    pub dry_wet_mix: f64,
    pub stereo_spread_cents: f64,
}

impl FormantBankConfig {
    pub fn default_with_sample_rate(sample_rate_hz: f64) -> Self {
        Self {
            sample_rate_hz,
            voice_profile: VoiceProfile::Male,
            width_mode: FormantWidthMode::ConstantBandwidth,
            morph_mode: MorphMode::Linear1D { position: 0.0 },
            formant_shift_semitones: 0.0,
            width_scale: 1.0,
            air_shelf_freq_hz: 7_500.0,
            air_shelf_gain_db: 0.0,
            drive_db: 0.0,
            smoothing_time_ms: 12.0,
            dry_wet_mix: 1.0,
            stereo_spread_cents: 0.0,
        }
    }

    pub fn validate(&self) -> Result<(), FormantBankError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(FormantBankError::InvalidSampleRate);
        }
        match self.morph_mode {
            MorphMode::Linear1D { position } => {
                if !position.is_finite() || !(0.0..=4.0).contains(&position) {
                    return Err(FormantBankError::InvalidMorphPosition);
                }
            }
            MorphMode::Planar2D { x, y, .. } => {
                if !x.is_finite()
                    || !y.is_finite()
                    || !(0.0..=1.0).contains(&x)
                    || !(0.0..=1.0).contains(&y)
                {
                    return Err(FormantBankError::InvalidPlanarCoordinates);
                }
            }
        }
        if !self.formant_shift_semitones.is_finite()
            || !(MIN_SHIFT_SEMITONES..=MAX_SHIFT_SEMITONES).contains(&self.formant_shift_semitones)
        {
            return Err(FormantBankError::InvalidFormantShift);
        }
        if !self.width_scale.is_finite()
            || !(MIN_WIDTH_SCALE..=MAX_WIDTH_SCALE).contains(&self.width_scale)
        {
            return Err(FormantBankError::InvalidWidthScale);
        }
        let max_air_hz = self.sample_rate_hz * 0.45;
        if !self.air_shelf_freq_hz.is_finite()
            || self.air_shelf_freq_hz < MIN_AIR_SHELF_HZ
            || self.air_shelf_freq_hz > max_air_hz
        {
            return Err(FormantBankError::InvalidAirShelfFrequency);
        }
        if !self.air_shelf_gain_db.is_finite()
            || !(MIN_AIR_SHELF_DB..=MAX_AIR_SHELF_DB).contains(&self.air_shelf_gain_db)
        {
            return Err(FormantBankError::InvalidAirShelfGain);
        }
        if !self.drive_db.is_finite() || !(MIN_DRIVE_DB..=MAX_DRIVE_DB).contains(&self.drive_db) {
            return Err(FormantBankError::InvalidDrive);
        }
        if !self.smoothing_time_ms.is_finite()
            || !(MIN_SMOOTHING_MS..=MAX_SMOOTHING_MS).contains(&self.smoothing_time_ms)
        {
            return Err(FormantBankError::InvalidSmoothingTime);
        }
        if !self.dry_wet_mix.is_finite() || !(0.0..=1.0).contains(&self.dry_wet_mix) {
            return Err(FormantBankError::InvalidDryWetMix);
        }
        if !self.stereo_spread_cents.is_finite()
            || !(MIN_SPREAD_CENTS..=MAX_SPREAD_CENTS).contains(&self.stereo_spread_cents)
        {
            return Err(FormantBankError::InvalidStereoSpread);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FormantTelemetrySnapshot {
    pub center_frequencies_hz: [f64; FORMANT_BAND_COUNT],
    pub left_center_frequencies_hz: [f64; FORMANT_BAND_COUNT],
    pub right_center_frequencies_hz: [f64; FORMANT_BAND_COUNT],
    pub peak_left: f64,
    pub peak_right: f64,
    pub peak_output: f64,
    pub processed_frames: u64,
}

#[derive(Debug, Clone, Copy)]
struct BiquadCoeffs {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
}

impl BiquadCoeffs {
    fn bypass() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
        }
    }

    fn resonant_bandpass(sample_rate: f64, freq_hz: f64, q: f64, peak_gain_linear: f64) -> Self {
        let nyquist_limit = sample_rate * 0.45;
        let clamped_freq = clamp_f64(freq_hz, MIN_FORMANT_HZ, nyquist_limit);
        let clamped_q = clamp_f64(q, MIN_Q, MAX_Q);
        let w0 = TWO_PI * clamped_freq / sample_rate;
        let (sin_w0, cos_w0) = sin_cos_core(w0);
        let alpha = sin_w0 / (2.0 * clamped_q);
        let a0 = 1.0 + alpha;
        let inv_a0 = 1.0 / a0;
        let b0 = peak_gain_linear * alpha * inv_a0;
        Self {
            b0,
            b1: 0.0,
            b2: -b0,
            a1: (-2.0 * cos_w0) * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
        }
    }

    fn high_shelf(sample_rate: f64, freq_hz: f64, gain_db: f64) -> Self {
        if gain_db.abs() < 1.0e-6 {
            return Self::bypass();
        }
        let nyquist_limit = sample_rate * 0.45;
        let clamped_freq = clamp_f64(freq_hz, MIN_AIR_SHELF_HZ, nyquist_limit);
        let a_amp = exp_core(gain_db * (LN_10 / 40.0));
        let w0 = TWO_PI * clamped_freq / sample_rate;
        let (sin_w0, cos_w0) = sin_cos_core(w0);
        let sqrt_a = sqrt_core(a_amp);
        let alpha = sin_w0 * 0.5 * sqrt_core(2.0);
        let two_sqrt_a_alpha = 2.0 * sqrt_a * alpha;
        let a_plus = a_amp + 1.0;
        let a_minus = a_amp - 1.0;

        let b0 = a_amp * (a_plus + a_minus * cos_w0 + two_sqrt_a_alpha);
        let b1 = -2.0 * a_amp * (a_minus + a_plus * cos_w0);
        let b2 = a_amp * (a_plus + a_minus * cos_w0 - two_sqrt_a_alpha);
        let a0 = a_plus - a_minus * cos_w0 + two_sqrt_a_alpha;
        let a1 = 2.0 * (a_minus - a_plus * cos_w0);
        let a2 = a_plus - a_minus * cos_w0 - two_sqrt_a_alpha;
        let inv_a0 = 1.0 / a0;
        Self {
            b0: b0 * inv_a0,
            b1: b1 * inv_a0,
            b2: b2 * inv_a0,
            a1: a1 * inv_a0,
            a2: a2 * inv_a0,
        }
    }

    fn eval_complex(&self, sample_rate: f64, freq_hz: f64) -> (f64, f64) {
        let w = TWO_PI * freq_hz / sample_rate;
        let (sin_w, cos_w) = sin_cos_core(w);
        let (sin_2w, cos_2w) = sin_cos_core(2.0 * w);

        let num_re = self.b0 + self.b1 * cos_w + self.b2 * cos_2w;
        let num_im = -self.b1 * sin_w - self.b2 * sin_2w;

        let den_re = 1.0 + self.a1 * cos_w + self.a2 * cos_2w;
        let den_im = -self.a1 * sin_w - self.a2 * sin_2w;

        let den_mag_sq = den_re * den_re + den_im * den_im;
        if den_mag_sq <= 1.0e-30 {
            return (0.0, 0.0);
        }
        let inv_den = 1.0 / den_mag_sq;
        let re = (num_re * den_re + num_im * den_im) * inv_den;
        let im = (num_im * den_re - num_re * den_im) * inv_den;
        (re, im)
    }
}

#[derive(Debug, Clone, Copy)]
struct BiquadState {
    z1: f64,
    z2: f64,
}

impl BiquadState {
    fn new() -> Self {
        Self { z1: 0.0, z2: 0.0 }
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    fn process(&mut self, input: f64, c: &BiquadCoeffs) -> f64 {
        let x = sanitize_sample(input);
        let y = c.b0 * x + self.z1;
        let next_z1 = c.b1 * x - c.a1 * y + self.z2;
        let next_z2 = c.b2 * x - c.a2 * y;
        self.z1 = sanitize_sample(next_z1);
        self.z2 = sanitize_sample(next_z2);
        sanitize_sample(y)
    }
}

#[derive(Debug, Clone, Copy)]
struct BandParams {
    left_freq_hz: f64,
    right_freq_hz: f64,
    left_q: f64,
    right_q: f64,
    gain_linear: f64,
}

#[derive(Debug, Clone, Copy)]
struct SmoothedState {
    bands: [BandParams; FORMANT_BAND_COUNT],
    air_shelf_freq_hz: f64,
    air_shelf_gain_db: f64,
    drive_db: f64,
    dry_wet_mix: f64,
}

#[derive(Debug, Clone)]
pub struct VocalFormantBank {
    config: FormantBankConfig,
    smoothing_coeff: f64,
    target: SmoothedState,
    current: SmoothedState,
    left_bands: [BiquadState; FORMANT_BAND_COUNT],
    right_bands: [BiquadState; FORMANT_BAND_COUNT],
    left_coeffs: [BiquadCoeffs; FORMANT_BAND_COUNT],
    right_coeffs: [BiquadCoeffs; FORMANT_BAND_COUNT],
    left_shelf_state: BiquadState,
    right_shelf_state: BiquadState,
    shelf_coeffs: BiquadCoeffs,
    peak_left: f64,
    peak_right: f64,
    processed_frames: u64,
}

impl VocalFormantBank {
    pub fn new(config: FormantBankConfig) -> Result<Self, FormantBankError> {
        config.validate()?;
        let target = compute_target_state(&config);
        let smoothing_coeff =
            compute_smoothing_coeff(config.sample_rate_hz, config.smoothing_time_ms);
        let mut bank = Self {
            config,
            smoothing_coeff,
            target,
            current: target,
            left_bands: [BiquadState::new(); FORMANT_BAND_COUNT],
            right_bands: [BiquadState::new(); FORMANT_BAND_COUNT],
            left_coeffs: [BiquadCoeffs::bypass(); FORMANT_BAND_COUNT],
            right_coeffs: [BiquadCoeffs::bypass(); FORMANT_BAND_COUNT],
            left_shelf_state: BiquadState::new(),
            right_shelf_state: BiquadState::new(),
            shelf_coeffs: BiquadCoeffs::bypass(),
            peak_left: 0.0,
            peak_right: 0.0,
            processed_frames: 0,
        };
        bank.rebuild_coefficients();
        Ok(bank)
    }

    pub fn config(&self) -> FormantBankConfig {
        self.config
    }

    pub fn update_config(&mut self, config: FormantBankConfig) -> Result<(), FormantBankError> {
        config.validate()?;
        let sample_rate_changed =
            (config.sample_rate_hz - self.config.sample_rate_hz).abs() > 1.0e-9;
        self.config = config;
        self.smoothing_coeff =
            compute_smoothing_coeff(config.sample_rate_hz, config.smoothing_time_ms);
        self.target = compute_target_state(&config);
        if sample_rate_changed || self.smoothing_coeff >= 1.0 {
            self.current = self.target;
            self.rebuild_coefficients();
        }
        Ok(())
    }

    pub fn set_morph_mode(&mut self, morph_mode: MorphMode) -> Result<(), FormantBankError> {
        let mut next = self.config;
        next.morph_mode = morph_mode;
        self.update_config(next)
    }

    pub fn set_voice_profile(&mut self, profile: VoiceProfile) -> Result<(), FormantBankError> {
        let mut next = self.config;
        next.voice_profile = profile;
        self.update_config(next)
    }

    pub fn set_formant_shift_semitones(&mut self, semitones: f64) -> Result<(), FormantBankError> {
        let mut next = self.config;
        next.formant_shift_semitones = semitones;
        self.update_config(next)
    }

    pub fn set_width_scale(&mut self, width_scale: f64) -> Result<(), FormantBankError> {
        let mut next = self.config;
        next.width_scale = width_scale;
        self.update_config(next)
    }

    pub fn set_stereo_spread_cents(&mut self, spread_cents: f64) -> Result<(), FormantBankError> {
        let mut next = self.config;
        next.stereo_spread_cents = spread_cents;
        self.update_config(next)
    }

    pub fn reset(&mut self) {
        let mut i = 0;
        while i < FORMANT_BAND_COUNT {
            self.left_bands[i].reset();
            self.right_bands[i].reset();
            i += 1;
        }
        self.left_shelf_state.reset();
        self.right_shelf_state.reset();
        self.current = self.target;
        self.rebuild_coefficients();
        self.peak_left = 0.0;
        self.peak_right = 0.0;
        self.processed_frames = 0;
    }

    pub fn reset_peak_meters(&mut self) {
        self.peak_left = 0.0;
        self.peak_right = 0.0;
    }

    pub fn process_mono_sample(&mut self, input: f64) -> f64 {
        let (left, _) = self.process_stereo_sample(input, input);
        left
    }

    pub fn process_stereo_sample(&mut self, left_in: f64, right_in: f64) -> (f64, f64) {
        self.step_smoothing();
        let dry_l = sanitize_sample(left_in);
        let dry_r = sanitize_sample(right_in);

        let excited_l = apply_soft_saturation(dry_l, self.current.drive_db);
        let excited_r = apply_soft_saturation(dry_r, self.current.drive_db);

        let mut wet_l = 0.0;
        let mut wet_r = 0.0;
        let mut band = 0;
        while band < FORMANT_BAND_COUNT {
            wet_l += self.left_bands[band].process(excited_l, &self.left_coeffs[band]);
            wet_r += self.right_bands[band].process(excited_r, &self.right_coeffs[band]);
            band += 1;
        }

        wet_l = self.left_shelf_state.process(wet_l, &self.shelf_coeffs);
        wet_r = self.right_shelf_state.process(wet_r, &self.shelf_coeffs);

        let mix = self.current.dry_wet_mix;
        let dry_gain = 1.0 - mix;
        let out_l = sanitize_sample(dry_l * dry_gain + wet_l * mix);
        let out_r = sanitize_sample(dry_r * dry_gain + wet_r * mix);

        let abs_l = out_l.abs();
        let abs_r = out_r.abs();
        if abs_l > self.peak_left {
            self.peak_left = abs_l;
        }
        if abs_r > self.peak_right {
            self.peak_right = abs_r;
        }
        self.processed_frames = self.processed_frames.saturating_add(1);

        (out_l, out_r)
    }

    pub fn process_mono_buffer(&mut self, buffer: &mut [f64]) {
        let mut i = 0;
        while i < buffer.len() {
            buffer[i] = self.process_mono_sample(buffer[i]);
            i += 1;
        }
    }

    pub fn process_stereo_buffer(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
    ) -> Result<(), FormantBankError> {
        if left.len() != right.len() {
            return Err(FormantBankError::MismatchedStereoBufferLength);
        }
        let mut i = 0;
        while i < left.len() {
            let (out_l, out_r) = self.process_stereo_sample(left[i], right[i]);
            left[i] = out_l;
            right[i] = out_r;
            i += 1;
        }
        Ok(())
    }

    pub fn stereo_magnitude_response_at(
        &self,
        freq_hz: f64,
    ) -> Result<(f64, f64), FormantBankError> {
        let nyquist = self.config.sample_rate_hz * 0.5;
        if !freq_hz.is_finite() || freq_hz <= 0.0 || freq_hz >= nyquist {
            return Err(FormantBankError::InvalidQueryFrequency);
        }
        let mut sum_l_re = 0.0;
        let mut sum_l_im = 0.0;
        let mut sum_r_re = 0.0;
        let mut sum_r_im = 0.0;
        let mut band = 0;
        while band < FORMANT_BAND_COUNT {
            let (lr, li) = self.left_coeffs[band].eval_complex(self.config.sample_rate_hz, freq_hz);
            let (rr, ri) =
                self.right_coeffs[band].eval_complex(self.config.sample_rate_hz, freq_hz);
            sum_l_re += lr;
            sum_l_im += li;
            sum_r_re += rr;
            sum_r_im += ri;
            band += 1;
        }
        let (sh_re, sh_im) = self
            .shelf_coeffs
            .eval_complex(self.config.sample_rate_hz, freq_hz);
        let wet_l_re = sum_l_re * sh_re - sum_l_im * sh_im;
        let wet_l_im = sum_l_re * sh_im + sum_l_im * sh_re;
        let wet_r_re = sum_r_re * sh_re - sum_r_im * sh_im;
        let wet_r_im = sum_r_re * sh_im + sum_r_im * sh_re;

        let mix = self.current.dry_wet_mix;
        let dry = 1.0 - mix;
        let tot_l_re = dry + mix * wet_l_re;
        let tot_l_im = mix * wet_l_im;
        let tot_r_re = dry + mix * wet_r_re;
        let tot_r_im = mix * wet_r_im;

        let mag_l = sqrt_core(tot_l_re * tot_l_re + tot_l_im * tot_l_im);
        let mag_r = sqrt_core(tot_r_re * tot_r_re + tot_r_im * tot_r_im);
        Ok((mag_l, mag_r))
    }

    pub fn magnitude_response_at(&self, freq_hz: f64) -> Result<f64, FormantBankError> {
        let (mag_l, _) = self.stereo_magnitude_response_at(freq_hz)?;
        Ok(mag_l)
    }

    pub fn magnitude_response_db_at(&self, freq_hz: f64) -> Result<f64, FormantBankError> {
        let mag = self.magnitude_response_at(freq_hz)?;
        let safe_mag = if mag < 1.0e-12 { 1.0e-12 } else { mag };
        Ok(20.0 * ln_core(safe_mag) / LN_10)
    }

    pub fn telemetry_snapshot(&self) -> FormantTelemetrySnapshot {
        let mut center_frequencies_hz = [0.0; FORMANT_BAND_COUNT];
        let mut left_center_frequencies_hz = [0.0; FORMANT_BAND_COUNT];
        let mut right_center_frequencies_hz = [0.0; FORMANT_BAND_COUNT];
        let mut i = 0;
        while i < FORMANT_BAND_COUNT {
            let lf = self.current.bands[i].left_freq_hz;
            let rf = self.current.bands[i].right_freq_hz;
            left_center_frequencies_hz[i] = lf;
            right_center_frequencies_hz[i] = rf;
            center_frequencies_hz[i] = 0.5 * (lf + rf);
            i += 1;
        }
        let peak_output = if self.peak_left > self.peak_right {
            self.peak_left
        } else {
            self.peak_right
        };
        FormantTelemetrySnapshot {
            center_frequencies_hz,
            left_center_frequencies_hz,
            right_center_frequencies_hz,
            peak_left: self.peak_left,
            peak_right: self.peak_right,
            peak_output,
            processed_frames: self.processed_frames,
        }
    }

    fn step_smoothing(&mut self) {
        let c = self.smoothing_coeff;
        if c >= 1.0 {
            return;
        }
        let mut changed = false;
        let mut i = 0;
        while i < FORMANT_BAND_COUNT {
            let cur = &mut self.current.bands[i];
            let tgt = &self.target.bands[i];
            let d_lf = tgt.left_freq_hz - cur.left_freq_hz;
            let d_rf = tgt.right_freq_hz - cur.right_freq_hz;
            let d_lq = tgt.left_q - cur.left_q;
            let d_rq = tgt.right_q - cur.right_q;
            let d_g = tgt.gain_linear - cur.gain_linear;
            if d_lf.abs() > 1.0e-7
                || d_rf.abs() > 1.0e-7
                || d_lq.abs() > 1.0e-7
                || d_rq.abs() > 1.0e-7
                || d_g.abs() > 1.0e-7
            {
                cur.left_freq_hz += c * d_lf;
                cur.right_freq_hz += c * d_rf;
                cur.left_q += c * d_lq;
                cur.right_q += c * d_rq;
                cur.gain_linear += c * d_g;
                changed = true;
            } else {
                *cur = *tgt;
            }
            i += 1;
        }
        let d_sf = self.target.air_shelf_freq_hz - self.current.air_shelf_freq_hz;
        let d_sg = self.target.air_shelf_gain_db - self.current.air_shelf_gain_db;
        let d_drv = self.target.drive_db - self.current.drive_db;
        let d_mix = self.target.dry_wet_mix - self.current.dry_wet_mix;
        if d_sf.abs() > 1.0e-7
            || d_sg.abs() > 1.0e-7
            || d_drv.abs() > 1.0e-7
            || d_mix.abs() > 1.0e-7
        {
            self.current.air_shelf_freq_hz += c * d_sf;
            self.current.air_shelf_gain_db += c * d_sg;
            self.current.drive_db += c * d_drv;
            self.current.dry_wet_mix += c * d_mix;
            changed = true;
        } else {
            self.current.air_shelf_freq_hz = self.target.air_shelf_freq_hz;
            self.current.air_shelf_gain_db = self.target.air_shelf_gain_db;
            self.current.drive_db = self.target.drive_db;
            self.current.dry_wet_mix = self.target.dry_wet_mix;
        }
        if changed {
            self.rebuild_coefficients();
        }
    }

    fn rebuild_coefficients(&mut self) {
        let fs = self.config.sample_rate_hz;
        let mut i = 0;
        while i < FORMANT_BAND_COUNT {
            let b = &self.current.bands[i];
            self.left_coeffs[i] =
                BiquadCoeffs::resonant_bandpass(fs, b.left_freq_hz, b.left_q, b.gain_linear);
            self.right_coeffs[i] =
                BiquadCoeffs::resonant_bandpass(fs, b.right_freq_hz, b.right_q, b.gain_linear);
            i += 1;
        }
        self.shelf_coeffs = BiquadCoeffs::high_shelf(
            fs,
            self.current.air_shelf_freq_hz,
            self.current.air_shelf_gain_db,
        );
    }
}

pub fn vowel_formant_table(
    profile: VoiceProfile,
    vowel: Vowel,
) -> [FormantSpec; FORMANT_BAND_COUNT] {
    let table = match profile {
        VoiceProfile::Male => &MALE_FORMANTS,
        VoiceProfile::Female => &FEMALE_FORMANTS,
        VoiceProfile::Child => &CHILD_FORMANTS,
        VoiceProfile::Synth => &SYNTH_FORMANTS,
    };
    table[vowel.index()]
}

pub fn interpolate_formants(
    profile: VoiceProfile,
    morph_mode: MorphMode,
) -> Result<[FormantSpec; FORMANT_BAND_COUNT], FormantBankError> {
    match morph_mode {
        MorphMode::Linear1D { position } => {
            if !position.is_finite() || !(0.0..=4.0).contains(&position) {
                return Err(FormantBankError::InvalidMorphPosition);
            }
            let base_idx = floor_core(position) as usize;
            let idx_a = if base_idx >= VOWEL_COUNT - 1 {
                VOWEL_COUNT - 2
            } else {
                base_idx
            };
            let idx_b = idx_a + 1;
            let frac = clamp_f64(position - (idx_a as f64), 0.0, 1.0);
            let va = match Vowel::from_index(idx_a) {
                Some(v) => v,
                None => Vowel::A,
            };
            let vb = match Vowel::from_index(idx_b) {
                Some(v) => v,
                None => Vowel::U,
            };
            let fa = vowel_formant_table(profile, va);
            let fb = vowel_formant_table(profile, vb);
            let mut out = [FormantSpec {
                frequency_hz: 500.0,
                bandwidth_hz: 60.0,
                gain_db: 0.0,
            }; FORMANT_BAND_COUNT];
            let mut i = 0;
            while i < FORMANT_BAND_COUNT {
                out[i] = FormantSpec {
                    frequency_hz: log_lerp(fa[i].frequency_hz, fb[i].frequency_hz, frac),
                    bandwidth_hz: log_lerp(fa[i].bandwidth_hz, fb[i].bandwidth_hz, frac),
                    gain_db: fa[i].gain_db + (fb[i].gain_db - fa[i].gain_db) * frac,
                };
                i += 1;
            }
            Ok(out)
        }
        MorphMode::Planar2D { x, y, corners } => {
            if !x.is_finite()
                || !y.is_finite()
                || !(0.0..=1.0).contains(&x)
                || !(0.0..=1.0).contains(&y)
            {
                return Err(FormantBankError::InvalidPlanarCoordinates);
            }
            let f00 = vowel_formant_table(profile, corners[0]);
            let f10 = vowel_formant_table(profile, corners[1]);
            let f01 = vowel_formant_table(profile, corners[2]);
            let f11 = vowel_formant_table(profile, corners[3]);
            let w00 = (1.0 - x) * (1.0 - y);
            let w10 = x * (1.0 - y);
            let w01 = (1.0 - x) * y;
            let w11 = x * y;
            let mut out = [FormantSpec {
                frequency_hz: 500.0,
                bandwidth_hz: 60.0,
                gain_db: 0.0,
            }; FORMANT_BAND_COUNT];
            let mut i = 0;
            while i < FORMANT_BAND_COUNT {
                let ln_f = w00 * ln_core(f00[i].frequency_hz)
                    + w10 * ln_core(f10[i].frequency_hz)
                    + w01 * ln_core(f01[i].frequency_hz)
                    + w11 * ln_core(f11[i].frequency_hz);
                let ln_bw = w00 * ln_core(f00[i].bandwidth_hz)
                    + w10 * ln_core(f10[i].bandwidth_hz)
                    + w01 * ln_core(f01[i].bandwidth_hz)
                    + w11 * ln_core(f11[i].bandwidth_hz);
                let gain_db = w00 * f00[i].gain_db
                    + w10 * f10[i].gain_db
                    + w01 * f01[i].gain_db
                    + w11 * f11[i].gain_db;
                out[i] = FormantSpec {
                    frequency_hz: exp_core(ln_f),
                    bandwidth_hz: exp_core(ln_bw),
                    gain_db,
                };
                i += 1;
            }
            Ok(out)
        }
    }
}

fn compute_target_state(config: &FormantBankConfig) -> SmoothedState {
    let base = match interpolate_formants(config.voice_profile, config.morph_mode) {
        Ok(specs) => specs,
        Err(_) => vowel_formant_table(config.voice_profile, Vowel::A),
    };
    let shift_ratio = pow2_core(config.formant_shift_semitones / 12.0);
    let half_spread_octaves = (config.stereo_spread_cents * 0.5) / 1200.0;
    let spread_up = pow2_core(half_spread_octaves);
    let spread_down = pow2_core(-half_spread_octaves);
    let max_freq = config.sample_rate_hz * 0.45;

    let mut bands = [BandParams {
        left_freq_hz: 500.0,
        right_freq_hz: 500.0,
        left_q: 8.0,
        right_q: 8.0,
        gain_linear: 1.0,
    }; FORMANT_BAND_COUNT];

    let mut i = 0;
    while i < FORMANT_BAND_COUNT {
        let spec = base[i];
        let shifted_freq = spec.frequency_hz * shift_ratio;
        let (l_mul, r_mul) = if i % 2 == 0 {
            (spread_up, spread_down)
        } else {
            (spread_down, spread_up)
        };
        let left_freq = clamp_f64(shifted_freq * l_mul, MIN_FORMANT_HZ, max_freq);
        let right_freq = clamp_f64(shifted_freq * r_mul, MIN_FORMANT_HZ, max_freq);
        let (left_q, right_q) = match config.width_mode {
            FormantWidthMode::ConstantBandwidth => {
                let scaled_bw = spec.bandwidth_hz * config.width_scale;
                let safe_bw = if scaled_bw < 5.0 { 5.0 } else { scaled_bw };
                (
                    clamp_f64(left_freq / safe_bw, MIN_Q, MAX_Q),
                    clamp_f64(right_freq / safe_bw, MIN_Q, MAX_Q),
                )
            }
            FormantWidthMode::ConstantQ => {
                let base_q = spec.frequency_hz / spec.bandwidth_hz;
                let scaled_q = clamp_f64(base_q / config.width_scale, MIN_Q, MAX_Q);
                (scaled_q, scaled_q)
            }
        };
        bands[i] = BandParams {
            left_freq_hz: left_freq,
            right_freq_hz: right_freq,
            left_q,
            right_q,
            gain_linear: db_to_linear(spec.gain_db),
        };
        i += 1;
    }

    SmoothedState {
        bands,
        air_shelf_freq_hz: config.air_shelf_freq_hz,
        air_shelf_gain_db: config.air_shelf_gain_db,
        drive_db: config.drive_db,
        dry_wet_mix: config.dry_wet_mix,
    }
}

fn compute_smoothing_coeff(sample_rate_hz: f64, smoothing_time_ms: f64) -> f64 {
    if smoothing_time_ms <= 0.0 {
        return 1.0;
    }
    let tau_samples = (smoothing_time_ms * 0.001) * sample_rate_hz;
    if tau_samples <= 1.0e-6 {
        return 1.0;
    }
    clamp_f64(1.0 - exp_core(-1.0 / tau_samples), 1.0e-6, 1.0)
}

fn apply_soft_saturation(input: f64, drive_db: f64) -> f64 {
    if drive_db <= 1.0e-6 {
        return input;
    }
    let drive = db_to_linear(drive_db);
    let norm = tanh_core(drive);
    if norm <= 1.0e-9 {
        return input;
    }
    sanitize_sample(tanh_core(input * drive) / norm)
}

fn sanitize_sample(x: f64) -> f64 {
    if !x.is_finite() || x.abs() < SUBNORMAL_THRESHOLD {
        0.0
    } else {
        x
    }
}

fn clamp_f64(x: f64, min_val: f64, max_val: f64) -> f64 {
    if x < min_val {
        min_val
    } else if x > max_val {
        max_val
    } else {
        x
    }
}

fn floor_core(x: f64) -> f64 {
    let i = x as i64;
    let f = i as f64;
    if x < f { f - 1.0 } else { f }
}

fn log_lerp(a: f64, b: f64, t: f64) -> f64 {
    let ln_a = ln_core(a);
    let ln_b = ln_core(b);
    exp_core(ln_a + (ln_b - ln_a) * t)
}

fn db_to_linear(db: f64) -> f64 {
    exp_core(db * (LN_10 / 20.0))
}

fn pow2_core(x: f64) -> f64 {
    exp_core(x * LN_2)
}

fn sqrt_core(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let bits = x.to_bits();
    let approx_bits = (bits >> 1) + (0x3ff0_0000_0000_0000u64 >> 1);
    let mut y = f64::from_bits(approx_bits);
    let mut i = 0;
    while i < 6 {
        y = 0.5 * (y + x / y);
        i += 1;
    }
    y
}

fn exp_core(x: f64) -> f64 {
    if x > 700.0 {
        return f64::from_bits(0x7fe0_0000_0000_0000u64);
    }
    if x < -700.0 {
        return 0.0;
    }
    let k_float = floor_core(x / LN_2 + 0.5);
    let k = k_float as i32;
    let r = x - k_float * LN_2;

    let mut term = 1.0;
    let mut sum = 1.0;
    let mut n = 1;
    while n <= 12 {
        term *= r / (n as f64);
        sum += term;
        n += 1;
    }
    let exp_bits = ((k + 1023) as u64) << 52;
    sum * f64::from_bits(exp_bits)
}

fn ln_core(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return -700.0;
    }
    let bits = x.to_bits();
    let raw_exp = ((bits >> 52) & 0x7ff) as i32;
    let mut e = raw_exp - 1023;
    let mant_bits = (bits & 0x000f_ffff_ffff_ffffu64) | 0x3ff0_0000_0000_0000u64;
    let mut m = f64::from_bits(mant_bits);
    if m > 1.4142135623730951 {
        m *= 0.5;
        e += 1;
    }
    let t = (m - 1.0) / (m + 1.0);
    let t2 = t * t;
    let mut power = t;
    let mut sum = 0.0;
    let mut denom = 1.0;
    let mut i = 0;
    while i < 9 {
        sum += power / denom;
        power *= t2;
        denom += 2.0;
        i += 1;
    }
    2.0 * sum + (e as f64) * LN_2
}

fn tanh_core(x: f64) -> f64 {
    if x >= 20.0 {
        return 1.0;
    }
    if x <= -20.0 {
        return -1.0;
    }
    let e2x = exp_core(2.0 * x);
    (e2x - 1.0) / (e2x + 1.0)
}

fn sin_cos_core(x: f64) -> (f64, f64) {
    let q_float = floor_core(x / HALF_PI + 0.5);
    let q = (q_float as i64).rem_euclid(4);
    let r = x - q_float * HALF_PI;
    let r2 = r * r;

    let sin_r = r
        * (1.0
            + r2 * (-1.0 / 6.0
                + r2 * (1.0 / 120.0
                    + r2 * (-1.0 / 5040.0 + r2 * (1.0 / 362880.0 + r2 * (-1.0 / 39916800.0))))));

    let cos_r = 1.0
        + r2 * (-0.5
            + r2 * (1.0 / 24.0
                + r2 * (-1.0 / 720.0 + r2 * (1.0 / 40320.0 + r2 * (-1.0 / 3628800.0)))));

    match q {
        0 => (sin_r, cos_r),
        1 => (cos_r, -sin_r),
        2 => (-sin_r, -cos_r),
        _ => (-cos_r, sin_r),
    }
}

const MALE_FORMANTS: [[FormantSpec; FORMANT_BAND_COUNT]; VOWEL_COUNT] = [
    [
        FormantSpec {
            frequency_hz: 730.0,
            bandwidth_hz: 60.0,
            gain_db: 0.0,
        },
        FormantSpec {
            frequency_hz: 1090.0,
            bandwidth_hz: 70.0,
            gain_db: -6.0,
        },
        FormantSpec {
            frequency_hz: 2440.0,
            bandwidth_hz: 110.0,
            gain_db: -12.0,
        },
        FormantSpec {
            frequency_hz: 3400.0,
            bandwidth_hz: 130.0,
            gain_db: -16.0,
        },
        FormantSpec {
            frequency_hz: 4500.0,
            bandwidth_hz: 160.0,
            gain_db: -22.0,
        },
    ],
    [
        FormantSpec {
            frequency_hz: 530.0,
            bandwidth_hz: 60.0,
            gain_db: 0.0,
        },
        FormantSpec {
            frequency_hz: 1840.0,
            bandwidth_hz: 80.0,
            gain_db: -7.0,
        },
        FormantSpec {
            frequency_hz: 2480.0,
            bandwidth_hz: 110.0,
            gain_db: -12.0,
        },
        FormantSpec {
            frequency_hz: 3500.0,
            bandwidth_hz: 130.0,
            gain_db: -17.0,
        },
        FormantSpec {
            frequency_hz: 4550.0,
            bandwidth_hz: 160.0,
            gain_db: -22.0,
        },
    ],
    [
        FormantSpec {
            frequency_hz: 270.0,
            bandwidth_hz: 40.0,
            gain_db: 0.0,
        },
        FormantSpec {
            frequency_hz: 2290.0,
            bandwidth_hz: 90.0,
            gain_db: -10.0,
        },
        FormantSpec {
            frequency_hz: 3010.0,
            bandwidth_hz: 120.0,
            gain_db: -14.0,
        },
        FormantSpec {
            frequency_hz: 3700.0,
            bandwidth_hz: 140.0,
            gain_db: -18.0,
        },
        FormantSpec {
            frequency_hz: 4700.0,
            bandwidth_hz: 170.0,
            gain_db: -24.0,
        },
    ],
    [
        FormantSpec {
            frequency_hz: 570.0,
            bandwidth_hz: 55.0,
            gain_db: 0.0,
        },
        FormantSpec {
            frequency_hz: 840.0,
            bandwidth_hz: 65.0,
            gain_db: -7.0,
        },
        FormantSpec {
            frequency_hz: 2410.0,
            bandwidth_hz: 110.0,
            gain_db: -15.0,
        },
        FormantSpec {
            frequency_hz: 3300.0,
            bandwidth_hz: 130.0,
            gain_db: -18.0,
        },
        FormantSpec {
            frequency_hz: 4400.0,
            bandwidth_hz: 160.0,
            gain_db: -24.0,
        },
    ],
    [
        FormantSpec {
            frequency_hz: 300.0,
            bandwidth_hz: 45.0,
            gain_db: 0.0,
        },
        FormantSpec {
            frequency_hz: 870.0,
            bandwidth_hz: 65.0,
            gain_db: -9.0,
        },
        FormantSpec {
            frequency_hz: 2240.0,
            bandwidth_hz: 105.0,
            gain_db: -18.0,
        },
        FormantSpec {
            frequency_hz: 3200.0,
            bandwidth_hz: 130.0,
            gain_db: -20.0,
        },
        FormantSpec {
            frequency_hz: 4300.0,
            bandwidth_hz: 160.0,
            gain_db: -26.0,
        },
    ],
];

const FEMALE_FORMANTS: [[FormantSpec; FORMANT_BAND_COUNT]; VOWEL_COUNT] = [
    [
        FormantSpec {
            frequency_hz: 850.0,
            bandwidth_hz: 65.0,
            gain_db: 0.0,
        },
        FormantSpec {
            frequency_hz: 1220.0,
            bandwidth_hz: 80.0,
            gain_db: -6.0,
        },
        FormantSpec {
            frequency_hz: 2810.0,
            bandwidth_hz: 120.0,
            gain_db: -12.0,
        },
        FormantSpec {
            frequency_hz: 3900.0,
            bandwidth_hz: 145.0,
            gain_db: -16.0,
        },
        FormantSpec {
            frequency_hz: 5000.0,
            bandwidth_hz: 180.0,
            gain_db: -22.0,
        },
    ],
    [
        FormantSpec {
            frequency_hz: 610.0,
            bandwidth_hz: 65.0,
            gain_db: 0.0,
        },
        FormantSpec {
            frequency_hz: 2330.0,
            bandwidth_hz: 95.0,
            gain_db: -7.0,
        },
        FormantSpec {
            frequency_hz: 2990.0,
            bandwidth_hz: 125.0,
            gain_db: -12.0,
        },
        FormantSpec {
            frequency_hz: 4000.0,
            bandwidth_hz: 150.0,
            gain_db: -17.0,
        },
        FormantSpec {
            frequency_hz: 5100.0,
            bandwidth_hz: 185.0,
            gain_db: -22.0,
        },
    ],
    [
        FormantSpec {
            frequency_hz: 310.0,
            bandwidth_hz: 45.0,
            gain_db: 0.0,
        },
        FormantSpec {
            frequency_hz: 2790.0,
            bandwidth_hz: 105.0,
            gain_db: -10.0,
        },
        FormantSpec {
            frequency_hz: 3310.0,
            bandwidth_hz: 135.0,
            gain_db: -14.0,
        },
        FormantSpec {
            frequency_hz: 4200.0,
            bandwidth_hz: 155.0,
            gain_db: -18.0,
        },
        FormantSpec {
            frequency_hz: 5300.0,
            bandwidth_hz: 190.0,
            gain_db: -24.0,
        },
    ],
    [
        FormantSpec {
            frequency_hz: 590.0,
            bandwidth_hz: 60.0,
            gain_db: 0.0,
        },
        FormantSpec {
            frequency_hz: 920.0,
            bandwidth_hz: 75.0,
            gain_db: -7.0,
        },
        FormantSpec {
            frequency_hz: 2710.0,
            bandwidth_hz: 120.0,
            gain_db: -15.0,
        },
        FormantSpec {
            frequency_hz: 3800.0,
            bandwidth_hz: 145.0,
            gain_db: -18.0,
        },
        FormantSpec {
            frequency_hz: 4900.0,
            bandwidth_hz: 180.0,
            gain_db: -24.0,
        },
    ],
    [
        FormantSpec {
            frequency_hz: 370.0,
            bandwidth_hz: 50.0,
            gain_db: 0.0,
        },
        FormantSpec {
            frequency_hz: 950.0,
            bandwidth_hz: 75.0,
            gain_db: -9.0,
        },
        FormantSpec {
            frequency_hz: 2670.0,
            bandwidth_hz: 115.0,
            gain_db: -18.0,
        },
        FormantSpec {
            frequency_hz: 3750.0,
            bandwidth_hz: 145.0,
            gain_db: -20.0,
        },
        FormantSpec {
            frequency_hz: 4850.0,
            bandwidth_hz: 180.0,
            gain_db: -26.0,
        },
    ],
];

const CHILD_FORMANTS: [[FormantSpec; FORMANT_BAND_COUNT]; VOWEL_COUNT] = [
    [
        FormantSpec {
            frequency_hz: 1030.0,
            bandwidth_hz: 75.0,
            gain_db: 0.0,
        },
        FormantSpec {
            frequency_hz: 1370.0,
            bandwidth_hz: 90.0,
            gain_db: -6.0,
        },
        FormantSpec {
            frequency_hz: 3170.0,
            bandwidth_hz: 135.0,
            gain_db: -12.0,
        },
        FormantSpec {
            frequency_hz: 4400.0,
            bandwidth_hz: 165.0,
            gain_db: -16.0,
        },
        FormantSpec {
            frequency_hz: 5600.0,
            bandwidth_hz: 200.0,
            gain_db: -22.0,
        },
    ],
    [
        FormantSpec {
            frequency_hz: 690.0,
            bandwidth_hz: 70.0,
            gain_db: 0.0,
        },
        FormantSpec {
            frequency_hz: 2610.0,
            bandwidth_hz: 105.0,
            gain_db: -7.0,
        },
        FormantSpec {
            frequency_hz: 3570.0,
            bandwidth_hz: 140.0,
            gain_db: -12.0,
        },
        FormantSpec {
            frequency_hz: 4550.0,
            bandwidth_hz: 170.0,
            gain_db: -17.0,
        },
        FormantSpec {
            frequency_hz: 5750.0,
            bandwidth_hz: 205.0,
            gain_db: -22.0,
        },
    ],
    [
        FormantSpec {
            frequency_hz: 370.0,
            bandwidth_hz: 50.0,
            gain_db: 0.0,
        },
        FormantSpec {
            frequency_hz: 3200.0,
            bandwidth_hz: 115.0,
            gain_db: -10.0,
        },
        FormantSpec {
            frequency_hz: 3730.0,
            bandwidth_hz: 150.0,
            gain_db: -14.0,
        },
        FormantSpec {
            frequency_hz: 4750.0,
            bandwidth_hz: 175.0,
            gain_db: -18.0,
        },
        FormantSpec {
            frequency_hz: 5950.0,
            bandwidth_hz: 210.0,
            gain_db: -24.0,
        },
    ],
    [
        FormantSpec {
            frequency_hz: 680.0,
            bandwidth_hz: 65.0,
            gain_db: 0.0,
        },
        FormantSpec {
            frequency_hz: 1060.0,
            bandwidth_hz: 85.0,
            gain_db: -7.0,
        },
        FormantSpec {
            frequency_hz: 3180.0,
            bandwidth_hz: 135.0,
            gain_db: -15.0,
        },
        FormantSpec {
            frequency_hz: 4350.0,
            bandwidth_hz: 165.0,
            gain_db: -18.0,
        },
        FormantSpec {
            frequency_hz: 5500.0,
            bandwidth_hz: 200.0,
            gain_db: -24.0,
        },
    ],
    [
        FormantSpec {
            frequency_hz: 430.0,
            bandwidth_hz: 55.0,
            gain_db: 0.0,
        },
        FormantSpec {
            frequency_hz: 1170.0,
            bandwidth_hz: 85.0,
            gain_db: -9.0,
        },
        FormantSpec {
            frequency_hz: 3260.0,
            bandwidth_hz: 130.0,
            gain_db: -18.0,
        },
        FormantSpec {
            frequency_hz: 4300.0,
            bandwidth_hz: 165.0,
            gain_db: -20.0,
        },
        FormantSpec {
            frequency_hz: 5450.0,
            bandwidth_hz: 200.0,
            gain_db: -26.0,
        },
    ],
];

const SYNTH_FORMANTS: [[FormantSpec; FORMANT_BAND_COUNT]; VOWEL_COUNT] = [
    [
        FormantSpec {
            frequency_hz: 750.0,
            bandwidth_hz: 50.0,
            gain_db: 0.0,
        },
        FormantSpec {
            frequency_hz: 1180.0,
            bandwidth_hz: 60.0,
            gain_db: -3.0,
        },
        FormantSpec {
            frequency_hz: 2600.0,
            bandwidth_hz: 90.0,
            gain_db: -7.0,
        },
        FormantSpec {
            frequency_hz: 3600.0,
            bandwidth_hz: 110.0,
            gain_db: -11.0,
        },
        FormantSpec {
            frequency_hz: 4800.0,
            bandwidth_hz: 130.0,
            gain_db: -15.0,
        },
    ],
    [
        FormantSpec {
            frequency_hz: 480.0,
            bandwidth_hz: 45.0,
            gain_db: 0.0,
        },
        FormantSpec {
            frequency_hz: 2050.0,
            bandwidth_hz: 65.0,
            gain_db: -3.0,
        },
        FormantSpec {
            frequency_hz: 2750.0,
            bandwidth_hz: 90.0,
            gain_db: -7.0,
        },
        FormantSpec {
            frequency_hz: 3750.0,
            bandwidth_hz: 110.0,
            gain_db: -11.0,
        },
        FormantSpec {
            frequency_hz: 4950.0,
            bandwidth_hz: 130.0,
            gain_db: -15.0,
        },
    ],
    [
        FormantSpec {
            frequency_hz: 260.0,
            bandwidth_hz: 35.0,
            gain_db: 0.0,
        },
        FormantSpec {
            frequency_hz: 2450.0,
            bandwidth_hz: 70.0,
            gain_db: -4.0,
        },
        FormantSpec {
            frequency_hz: 3200.0,
            bandwidth_hz: 95.0,
            gain_db: -8.0,
        },
        FormantSpec {
            frequency_hz: 4050.0,
            bandwidth_hz: 115.0,
            gain_db: -12.0,
        },
        FormantSpec {
            frequency_hz: 5200.0,
            bandwidth_hz: 140.0,
            gain_db: -16.0,
        },
    ],
    [
        FormantSpec {
            frequency_hz: 500.0,
            bandwidth_hz: 45.0,
            gain_db: 0.0,
        },
        FormantSpec {
            frequency_hz: 800.0,
            bandwidth_hz: 55.0,
            gain_db: -3.0,
        },
        FormantSpec {
            frequency_hz: 2550.0,
            bandwidth_hz: 90.0,
            gain_db: -9.0,
        },
        FormantSpec {
            frequency_hz: 3500.0,
            bandwidth_hz: 110.0,
            gain_db: -12.0,
        },
        FormantSpec {
            frequency_hz: 4650.0,
            bandwidth_hz: 130.0,
            gain_db: -16.0,
        },
    ],
    [
        FormantSpec {
            frequency_hz: 280.0,
            bandwidth_hz: 38.0,
            gain_db: 0.0,
        },
        FormantSpec {
            frequency_hz: 760.0,
            bandwidth_hz: 55.0,
            gain_db: -4.0,
        },
        FormantSpec {
            frequency_hz: 2350.0,
            bandwidth_hz: 85.0,
            gain_db: -10.0,
        },
        FormantSpec {
            frequency_hz: 3400.0,
            bandwidth_hz: 110.0,
            gain_db: -13.0,
        },
        FormantSpec {
            frequency_hz: 4550.0,
            bandwidth_hz: 130.0,
            gain_db: -17.0,
        },
    ],
];

#[cfg(test)]
mod tests;
