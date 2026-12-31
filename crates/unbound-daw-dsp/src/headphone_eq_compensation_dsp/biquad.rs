use core::f64::consts::PI;

use super::CalibrationDspError;

pub const MAX_CASCADE_BANDS: usize = 16;
pub const DENORMAL_FLOOR: f32 = 1.0e-20;
pub const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
pub const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
pub const MIN_FREQ_HZ: f32 = 10.0;
pub const MIN_GAIN_DB: f32 = -24.0;
pub const MAX_GAIN_DB: f32 = 24.0;
pub const MIN_Q: f32 = 0.1;
pub const MAX_Q: f32 = 20.0;
const SAFE_PREAMP_GRID_POINTS: usize = 256;
const SAFE_PREAMP_MIN_DB: f32 = -24.0;
const SAFE_PREAMP_MIN_HZ: f64 = 20.0;
const SAFE_PREAMP_MAX_HZ: f64 = 20_000.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CalibrationFilterKind {
    Bypass,
    Peak,
    LowShelf,
    HighShelf,
    LowPass,
    HighPass,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CalibrationBandSpec {
    pub kind: CalibrationFilterKind,
    pub freq_hz: f32,
    pub gain_db: f32,
    pub q: f32,
    pub enabled: bool,
}

impl CalibrationBandSpec {
    pub const fn bypass() -> Self {
        Self {
            kind: CalibrationFilterKind::Bypass,
            freq_hz: 1_000.0,
            gain_db: 0.0,
            q: 0.707_106_77,
            enabled: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BiquadCoeffs {
    pub b0: f32,
    pub b1: f32,
    pub b2: f32,
    pub a1: f32,
    pub a2: f32,
}

impl BiquadCoeffs {
    pub const fn identity() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
        }
    }

    pub fn is_finite(self) -> bool {
        self.b0.is_finite()
            && self.b1.is_finite()
            && self.b2.is_finite()
            && self.a1.is_finite()
            && self.a2.is_finite()
    }
}

#[inline]
pub fn sanitize_f32(value: f32) -> (f32, bool) {
    if !value.is_finite() || (value != 0.0 && value.abs() < DENORMAL_FLOOR) {
        (0.0, true)
    } else {
        (value, false)
    }
}

#[inline]
pub fn db_to_linear(db: f32) -> f32 {
    if !db.is_finite() {
        0.0
    } else {
        10.0_f32.powf(db * 0.05)
    }
}

#[inline]
pub fn linear_to_db(linear: f32) -> f32 {
    if !linear.is_finite() || linear <= 1.0e-12 {
        -240.0
    } else {
        20.0 * linear.log10()
    }
}

pub fn validate_sample_rate(sample_rate_hz: f32) -> Result<f32, CalibrationDspError> {
    if !sample_rate_hz.is_finite() {
        return Err(CalibrationDspError::InvalidSampleRate(sample_rate_hz));
    }
    if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
        return Err(CalibrationDspError::InvalidSampleRate(sample_rate_hz));
    }
    Ok(sample_rate_hz)
}

fn validate_band_params(
    spec: CalibrationBandSpec,
    sample_rate_hz: f32,
) -> Result<(), CalibrationDspError> {
    if !spec.freq_hz.is_finite() || !spec.gain_db.is_finite() || !spec.q.is_finite() {
        return Err(CalibrationDspError::NonFiniteParameter);
    }
    let max_freq = sample_rate_hz * 0.499;
    if spec.freq_hz < MIN_FREQ_HZ || spec.freq_hz > max_freq {
        return Err(CalibrationDspError::InvalidFilterSpec(0));
    }
    if !(MIN_GAIN_DB..=MAX_GAIN_DB).contains(&spec.gain_db) {
        return Err(CalibrationDspError::InvalidFilterSpec(0));
    }
    if !(MIN_Q..=MAX_Q).contains(&spec.q) {
        return Err(CalibrationDspError::InvalidFilterSpec(0));
    }
    Ok(())
}

pub fn design_biquad_coeffs(
    spec: CalibrationBandSpec,
    sample_rate_hz: f32,
) -> Result<BiquadCoeffs, CalibrationDspError> {
    let sr = f64::from(validate_sample_rate(sample_rate_hz)?);
    if !spec.enabled || spec.kind == CalibrationFilterKind::Bypass {
        return Ok(BiquadCoeffs::identity());
    }
    validate_band_params(spec, sample_rate_hz)?;

    let freq = f64::from(spec.freq_hz);
    let gain_db = f64::from(spec.gain_db);
    let q = f64::from(spec.q);
    let w0 = 2.0 * PI * freq / sr;
    let cos_w0 = w0.cos();
    let sin_w0 = w0.sin();
    let alpha = sin_w0 / (2.0 * q);
    let amp = 10.0_f64.powf(gain_db / 40.0);
    let two_sqrt_amp_alpha = 2.0 * amp.sqrt() * alpha;

    let (b0, b1, b2, a0, a1, a2) = match spec.kind {
        CalibrationFilterKind::Bypass => (1.0, 0.0, 0.0, 1.0, 0.0, 0.0),
        CalibrationFilterKind::Peak => (
            1.0 + alpha * amp,
            -2.0 * cos_w0,
            1.0 - alpha * amp,
            1.0 + alpha / amp,
            -2.0 * cos_w0,
            1.0 - alpha / amp,
        ),
        CalibrationFilterKind::LowShelf => {
            let ap1 = amp + 1.0;
            let am1 = amp - 1.0;
            (
                amp * (ap1 - am1 * cos_w0 + two_sqrt_amp_alpha),
                2.0 * amp * (am1 - ap1 * cos_w0),
                amp * (ap1 - am1 * cos_w0 - two_sqrt_amp_alpha),
                ap1 + am1 * cos_w0 + two_sqrt_amp_alpha,
                -2.0 * (am1 + ap1 * cos_w0),
                ap1 + am1 * cos_w0 - two_sqrt_amp_alpha,
            )
        }
        CalibrationFilterKind::HighShelf => {
            let ap1 = amp + 1.0;
            let am1 = amp - 1.0;
            (
                amp * (ap1 + am1 * cos_w0 + two_sqrt_amp_alpha),
                -2.0 * amp * (am1 + ap1 * cos_w0),
                amp * (ap1 + am1 * cos_w0 - two_sqrt_amp_alpha),
                ap1 - am1 * cos_w0 + two_sqrt_amp_alpha,
                2.0 * (am1 - ap1 * cos_w0),
                ap1 - am1 * cos_w0 - two_sqrt_amp_alpha,
            )
        }
        CalibrationFilterKind::LowPass => (
            (1.0 - cos_w0) * 0.5,
            1.0 - cos_w0,
            (1.0 - cos_w0) * 0.5,
            1.0 + alpha,
            -2.0 * cos_w0,
            1.0 - alpha,
        ),
        CalibrationFilterKind::HighPass => (
            (1.0 + cos_w0) * 0.5,
            -(1.0 + cos_w0),
            (1.0 + cos_w0) * 0.5,
            1.0 + alpha,
            -2.0 * cos_w0,
            1.0 - alpha,
        ),
    };

    if !a0.is_finite() || a0.abs() < 1.0e-18 {
        return Err(CalibrationDspError::NonFiniteParameter);
    }
    let inv_a0 = 1.0 / a0;
    let coeffs = BiquadCoeffs {
        b0: (b0 * inv_a0) as f32,
        b1: (b1 * inv_a0) as f32,
        b2: (b2 * inv_a0) as f32,
        a1: (a1 * inv_a0) as f32,
        a2: (a2 * inv_a0) as f32,
    };
    if !coeffs.is_finite() {
        return Err(CalibrationDspError::NonFiniteParameter);
    }
    Ok(coeffs)
}

#[inline]
pub fn process_biquad_df2t(
    input: f32,
    coeffs: &BiquadCoeffs,
    z1: &mut f32,
    z2: &mut f32,
) -> (f32, bool) {
    let (raw_out, s_out) = sanitize_f32(coeffs.b0 * input + *z1);
    let (next_z1, s_z1) = sanitize_f32(coeffs.b1 * input - coeffs.a1 * raw_out + *z2);
    let (next_z2, s_z2) = sanitize_f32(coeffs.b2 * input - coeffs.a2 * raw_out);
    *z1 = next_z1;
    *z2 = next_z2;
    (raw_out, s_out || s_z1 || s_z2)
}

fn eval_single_complex(
    c: &BiquadCoeffs,
    cos_w: f64,
    sin_w: f64,
    cos_2w: f64,
    sin_2w: f64,
) -> (f64, f64) {
    let num_re = f64::from(c.b0) + f64::from(c.b1) * cos_w + f64::from(c.b2) * cos_2w;
    let num_im = -(f64::from(c.b1) * sin_w + f64::from(c.b2) * sin_2w);
    let den_re = 1.0 + f64::from(c.a1) * cos_w + f64::from(c.a2) * cos_2w;
    let den_im = -(f64::from(c.a1) * sin_w + f64::from(c.a2) * sin_2w);
    let den_mag_sq = den_re * den_re + den_im * den_im;
    if den_mag_sq < 1.0e-24 {
        return (0.0, 0.0);
    }
    let inv = 1.0 / den_mag_sq;
    (
        (num_re * den_re + num_im * den_im) * inv,
        (num_im * den_re - num_re * den_im) * inv,
    )
}

fn eval_cascade_complex(coeffs: &[BiquadCoeffs], freq_hz: f32, sample_rate_hz: f32) -> (f64, f64) {
    if !freq_hz.is_finite() || !sample_rate_hz.is_finite() || sample_rate_hz <= 0.0 || freq_hz < 0.0
    {
        return (0.0, 0.0);
    }
    let w = 2.0 * PI * f64::from(freq_hz) / f64::from(sample_rate_hz);
    let cos_w = w.cos();
    let sin_w = w.sin();
    let cos_2w = (2.0 * w).cos();
    let sin_2w = (2.0 * w).sin();
    let mut acc_re = 1.0_f64;
    let mut acc_im = 0.0_f64;
    for c in coeffs {
        let (re, im) = eval_single_complex(c, cos_w, sin_w, cos_2w, sin_2w);
        let next_re = acc_re * re - acc_im * im;
        let next_im = acc_re * im + acc_im * re;
        acc_re = next_re;
        acc_im = next_im;
    }
    (acc_re, acc_im)
}

pub fn sample_magnitude_db(coeffs: &[BiquadCoeffs], freq_hz: f32, sample_rate_hz: f32) -> f32 {
    let (re, im) = eval_cascade_complex(coeffs, freq_hz, sample_rate_hz);
    let mag = (re * re + im * im).sqrt();
    if !mag.is_finite() || mag <= 1.0e-12 {
        -240.0
    } else {
        (20.0 * mag.log10()) as f32
    }
}

pub fn sample_phase_rad(coeffs: &[BiquadCoeffs], freq_hz: f32, sample_rate_hz: f32) -> f32 {
    let (re, im) = eval_cascade_complex(coeffs, freq_hz, sample_rate_hz);
    if !re.is_finite() || !im.is_finite() {
        0.0
    } else {
        im.atan2(re) as f32
    }
}

pub fn compute_safe_preamp_db(
    bands: &[CalibrationBandSpec],
    sample_rate_hz: f32,
) -> Result<f32, CalibrationDspError> {
    let sr = validate_sample_rate(sample_rate_hz)?;
    if bands.len() > MAX_CASCADE_BANDS {
        return Err(CalibrationDspError::InvalidBandCount(bands.len()));
    }
    let mut coeffs = [BiquadCoeffs::identity(); MAX_CASCADE_BANDS];
    for (idx, spec) in bands.iter().copied().enumerate() {
        let designed = design_biquad_coeffs(spec, sr).map_err(|err| match err {
            CalibrationDspError::InvalidFilterSpec(_) => {
                CalibrationDspError::InvalidFilterSpec(idx)
            }
            other => other,
        })?;
        coeffs[idx] = designed;
    }
    let active = &coeffs[..bands.len()];
    let max_hz = SAFE_PREAMP_MAX_HZ.min(f64::from(sr) * 0.49);
    let log_min = SAFE_PREAMP_MIN_HZ.ln();
    let log_max = max_hz.max(SAFE_PREAMP_MIN_HZ + 1.0).ln();
    let mut max_boost_db = 0.0_f32;
    let denom = (SAFE_PREAMP_GRID_POINTS - 1) as f64;
    for i in 0..SAFE_PREAMP_GRID_POINTS {
        let frac = (i as f64) / denom;
        let freq = (log_min + frac * (log_max - log_min)).exp() as f32;
        let mag_db = sample_magnitude_db(active, freq, sr);
        if mag_db.is_finite() && mag_db > max_boost_db {
            max_boost_db = mag_db;
        }
    }
    Ok((-max_boost_db).clamp(SAFE_PREAMP_MIN_DB, 0.0))
}
