use std::f64::consts::{PI, SQRT_2};

use unbound_daw_dsp::nodes::parametric_eq::ParametricEqParams;

pub const EQ_MIN_FREQ_HZ: f64 = 20.0;
pub const EQ_MAX_FREQ_HZ: f64 = 20_000.0;
pub const EQ_MIN_GAIN_DB: f64 = -18.0;
pub const EQ_MAX_GAIN_DB: f64 = 18.0;
pub const EQ_MIN_Q: f64 = 0.3;
pub const EQ_MAX_Q: f64 = 12.0;
pub const DEFAULT_SAMPLE_RATE_HZ: f64 = 48_000.0;
pub const MIN_RESPONSE_DB: f64 = -36.0;
pub const MAX_RESPONSE_DB: f64 = 36.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EqBandKind {
    HighPass,
    LowShelf,
    Peak,
    HighShelf,
    LowPass,
}

impl EqBandKind {
    pub const ALL: [Self; 5] = [
        Self::HighPass,
        Self::LowShelf,
        Self::Peak,
        Self::HighShelf,
        Self::LowPass,
    ];

    pub const fn next(self) -> Self {
        match self {
            Self::HighPass => Self::LowShelf,
            Self::LowShelf => Self::Peak,
            Self::Peak => Self::HighShelf,
            Self::HighShelf => Self::LowPass,
            Self::LowPass => Self::HighPass,
        }
    }

    pub const fn supports_gain(self) -> bool {
        matches!(self, Self::LowShelf | Self::Peak | Self::HighShelf)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EqBandSpec {
    pub id: u8,
    pub kind: EqBandKind,
    pub frequency_hz: f64,
    pub gain_db: f64,
    pub q: f64,
    pub enabled: bool,
}

impl EqBandSpec {
    pub fn new(id: u8, kind: EqBandKind, frequency_hz: f64, gain_db: f64, q: f64) -> Self {
        Self {
            id,
            kind,
            frequency_hz: sanitize_frequency_hz(frequency_hz, DEFAULT_SAMPLE_RATE_HZ),
            gain_db: sanitize_gain_db(gain_db),
            q: sanitize_q(q),
            enabled: true,
        }
    }

    pub fn sanitized(self, sample_rate_hz: f64) -> Self {
        Self {
            id: self.id,
            kind: self.kind,
            frequency_hz: sanitize_frequency_hz(self.frequency_hz, sample_rate_hz),
            gain_db: sanitize_gain_db(self.gain_db),
            q: sanitize_q(self.q),
            enabled: self.enabled,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BiquadCoeffs {
    pub b0: f64,
    pub b1: f64,
    pub b2: f64,
    pub a1: f64,
    pub a2: f64,
}

impl BiquadCoeffs {
    pub const UNITY: Self = Self {
        b0: 1.0,
        b1: 0.0,
        b2: 0.0,
        a1: 0.0,
        a2: 0.0,
    };

    fn normalized(b0: f64, b1: f64, b2: f64, a0: f64, a1: f64, a2: f64) -> Self {
        if !a0.is_finite() || a0.abs() < 1e-12 {
            return Self::UNITY;
        }
        let inv = 1.0 / a0;
        let c = Self {
            b0: b0 * inv,
            b1: b1 * inv,
            b2: b2 * inv,
            a1: a1 * inv,
            a2: a2 * inv,
        };
        if c.b0.is_finite()
            && c.b1.is_finite()
            && c.b2.is_finite()
            && c.a1.is_finite()
            && c.a2.is_finite()
        {
            c
        } else {
            Self::UNITY
        }
    }

    pub fn low_shelf(freq_hz: f64, gain_db: f64, sample_rate_hz: f64) -> Self {
        let sr = sanitize_sample_rate_hz(sample_rate_hz);
        let f = sanitize_frequency_hz(freq_hz, sr);
        let a = 10.0_f64.powf(sanitize_gain_db(gain_db) / 40.0);
        let w0 = 2.0 * PI * f / sr;
        let cos_w0 = w0.cos();
        let sin_w0 = w0.sin();
        let alpha = sin_w0 / SQRT_2;
        let two_sqrt_a_alpha = 2.0 * a.sqrt() * alpha;

        let b0 = a * ((a + 1.0) - (a - 1.0) * cos_w0 + two_sqrt_a_alpha);
        let b1 = 2.0 * a * ((a - 1.0) - (a + 1.0) * cos_w0);
        let b2 = a * ((a + 1.0) - (a - 1.0) * cos_w0 - two_sqrt_a_alpha);
        let a0 = (a + 1.0) + (a - 1.0) * cos_w0 + two_sqrt_a_alpha;
        let a1 = -2.0 * ((a - 1.0) + (a + 1.0) * cos_w0);
        let a2 = (a + 1.0) + (a - 1.0) * cos_w0 - two_sqrt_a_alpha;
        Self::normalized(b0, b1, b2, a0, a1, a2)
    }

    pub fn peak(freq_hz: f64, gain_db: f64, q: f64, sample_rate_hz: f64) -> Self {
        let sr = sanitize_sample_rate_hz(sample_rate_hz);
        let f = sanitize_frequency_hz(freq_hz, sr);
        let a = 10.0_f64.powf(sanitize_gain_db(gain_db) / 40.0);
        let w0 = 2.0 * PI * f / sr;
        let cos_w0 = w0.cos();
        let sin_w0 = w0.sin();
        let alpha = sin_w0 / (2.0 * sanitize_q(q));

        let b0 = 1.0 + alpha * a;
        let b1 = -2.0 * cos_w0;
        let b2 = 1.0 - alpha * a;
        let a0 = 1.0 + alpha / a;
        let a1 = -2.0 * cos_w0;
        let a2 = 1.0 - alpha / a;
        Self::normalized(b0, b1, b2, a0, a1, a2)
    }

    pub fn high_shelf(freq_hz: f64, gain_db: f64, sample_rate_hz: f64) -> Self {
        let sr = sanitize_sample_rate_hz(sample_rate_hz);
        let f = sanitize_frequency_hz(freq_hz, sr);
        let a = 10.0_f64.powf(sanitize_gain_db(gain_db) / 40.0);
        let w0 = 2.0 * PI * f / sr;
        let cos_w0 = w0.cos();
        let sin_w0 = w0.sin();
        let alpha = sin_w0 / SQRT_2;
        let two_sqrt_a_alpha = 2.0 * a.sqrt() * alpha;

        let b0 = a * ((a + 1.0) + (a - 1.0) * cos_w0 + two_sqrt_a_alpha);
        let b1 = -2.0 * a * ((a - 1.0) + (a + 1.0) * cos_w0);
        let b2 = a * ((a + 1.0) + (a - 1.0) * cos_w0 - two_sqrt_a_alpha);
        let a0 = (a + 1.0) - (a - 1.0) * cos_w0 + two_sqrt_a_alpha;
        let a1 = 2.0 * ((a - 1.0) - (a + 1.0) * cos_w0);
        let a2 = (a + 1.0) - (a - 1.0) * cos_w0 - two_sqrt_a_alpha;
        Self::normalized(b0, b1, b2, a0, a1, a2)
    }

    pub fn high_pass(freq_hz: f64, q: f64, sample_rate_hz: f64) -> Self {
        let sr = sanitize_sample_rate_hz(sample_rate_hz);
        let f = sanitize_frequency_hz(freq_hz, sr);
        let w0 = 2.0 * PI * f / sr;
        let cos_w0 = w0.cos();
        let sin_w0 = w0.sin();
        let alpha = sin_w0 / (2.0 * sanitize_q(q));

        let b0 = (1.0 + cos_w0) * 0.5;
        let b1 = -(1.0 + cos_w0);
        let b2 = (1.0 + cos_w0) * 0.5;
        let a0 = 1.0 + alpha;
        let a1 = -2.0 * cos_w0;
        let a2 = 1.0 - alpha;
        Self::normalized(b0, b1, b2, a0, a1, a2)
    }

    pub fn low_pass(freq_hz: f64, q: f64, sample_rate_hz: f64) -> Self {
        let sr = sanitize_sample_rate_hz(sample_rate_hz);
        let f = sanitize_frequency_hz(freq_hz, sr);
        let w0 = 2.0 * PI * f / sr;
        let cos_w0 = w0.cos();
        let sin_w0 = w0.sin();
        let alpha = sin_w0 / (2.0 * sanitize_q(q));

        let b0 = (1.0 - cos_w0) * 0.5;
        let b1 = 1.0 - cos_w0;
        let b2 = (1.0 - cos_w0) * 0.5;
        let a0 = 1.0 + alpha;
        let a1 = -2.0 * cos_w0;
        let a2 = 1.0 - alpha;
        Self::normalized(b0, b1, b2, a0, a1, a2)
    }

    pub fn from_band(band: EqBandSpec, sample_rate_hz: f64) -> Self {
        if !band.enabled {
            return Self::UNITY;
        }
        match band.kind {
            EqBandKind::LowShelf => {
                Self::low_shelf(band.frequency_hz, band.gain_db, sample_rate_hz)
            }
            EqBandKind::Peak => Self::peak(band.frequency_hz, band.gain_db, band.q, sample_rate_hz),
            EqBandKind::HighShelf => {
                Self::high_shelf(band.frequency_hz, band.gain_db, sample_rate_hz)
            }
            EqBandKind::HighPass => Self::high_pass(band.frequency_hz, band.q, sample_rate_hz),
            EqBandKind::LowPass => Self::low_pass(band.frequency_hz, band.q, sample_rate_hz),
        }
    }

    pub fn magnitude_linear(&self, eval_freq_hz: f64, sample_rate_hz: f64) -> f64 {
        let sr = sanitize_sample_rate_hz(sample_rate_hz);
        let f = if eval_freq_hz.is_finite() {
            eval_freq_hz.clamp(1.0, sr * 0.499)
        } else {
            1_000.0
        };
        let w = 2.0 * PI * f / sr;
        let cos_w = w.cos();
        let sin_w = w.sin();
        let cos_2w = (2.0 * w).cos();
        let sin_2w = (2.0 * w).sin();

        let num_re = self.b0 + self.b1 * cos_w + self.b2 * cos_2w;
        let num_im = -(self.b1 * sin_w + self.b2 * sin_2w);
        let den_re = 1.0 + self.a1 * cos_w + self.a2 * cos_2w;
        let den_im = -(self.a1 * sin_w + self.a2 * sin_2w);

        let num_sq = num_re * num_re + num_im * num_im;
        let den_sq = (den_re * den_re + den_im * den_im).max(1e-24);
        let mag = (num_sq / den_sq).sqrt();
        if mag.is_finite() { mag } else { 1.0 }
    }

    pub fn magnitude_db(&self, eval_freq_hz: f64, sample_rate_hz: f64) -> f64 {
        let mag = self
            .magnitude_linear(eval_freq_hz, sample_rate_hz)
            .max(1e-6);
        (20.0 * mag.log10()).clamp(MIN_RESPONSE_DB, MAX_RESPONSE_DB)
    }
}

pub fn sanitize_sample_rate_hz(sample_rate_hz: f64) -> f64 {
    if sample_rate_hz.is_finite() && sample_rate_hz >= 8_000.0 {
        sample_rate_hz.clamp(8_000.0, 384_000.0)
    } else {
        DEFAULT_SAMPLE_RATE_HZ
    }
}

pub fn sanitize_frequency_hz(freq_hz: f64, sample_rate_hz: f64) -> f64 {
    let sr = sanitize_sample_rate_hz(sample_rate_hz);
    let max_f = (sr * 0.45).clamp(EQ_MIN_FREQ_HZ, EQ_MAX_FREQ_HZ);
    if freq_hz.is_finite() {
        freq_hz.clamp(EQ_MIN_FREQ_HZ, max_f)
    } else {
        1_000.0_f64.clamp(EQ_MIN_FREQ_HZ, max_f)
    }
}

pub fn sanitize_gain_db(gain_db: f64) -> f64 {
    if gain_db.is_finite() {
        gain_db.clamp(EQ_MIN_GAIN_DB, EQ_MAX_GAIN_DB)
    } else {
        0.0
    }
}

pub fn sanitize_q(q: f64) -> f64 {
    if q.is_finite() {
        q.clamp(EQ_MIN_Q, EQ_MAX_Q)
    } else {
        1.0
    }
}

pub fn evaluate_band_response_db(band: EqBandSpec, eval_freq_hz: f64, sample_rate_hz: f64) -> f64 {
    if !band.enabled {
        return 0.0;
    }
    BiquadCoeffs::from_band(band, sample_rate_hz).magnitude_db(eval_freq_hz, sample_rate_hz)
}

pub fn evaluate_composite_response_db(
    bands: &[EqBandSpec],
    eval_freq_hz: f64,
    sample_rate_hz: f64,
) -> f64 {
    let sr = sanitize_sample_rate_hz(sample_rate_hz);
    let mut total_db = 0.0;
    for &band in bands {
        if band.enabled {
            total_db += BiquadCoeffs::from_band(band, sr).magnitude_db(eval_freq_hz, sr);
        }
    }
    total_db.clamp(MIN_RESPONSE_DB, MAX_RESPONSE_DB)
}

pub fn sample_composite_curve(
    bands: &[EqBandSpec],
    point_count: usize,
    sample_rate_hz: f64,
) -> Vec<(f64, f64)> {
    let count = point_count.clamp(16, 512);
    let sr = sanitize_sample_rate_hz(sample_rate_hz);
    let coeffs: Vec<BiquadCoeffs> = bands
        .iter()
        .copied()
        .filter(|b| b.enabled)
        .map(|b| BiquadCoeffs::from_band(b, sr))
        .collect();
    let log_min = EQ_MIN_FREQ_HZ.ln();
    let log_span = EQ_MAX_FREQ_HZ.ln() - log_min;
    let denom = (count - 1) as f64;
    let mut out = Vec::with_capacity(count);
    for idx in 0..count {
        let t = idx as f64 / denom;
        let freq = (log_min + t * log_span).exp();
        let mut db = 0.0;
        for c in &coeffs {
            db += c.magnitude_db(freq, sr);
        }
        out.push((freq, db.clamp(MIN_RESPONSE_DB, MAX_RESPONSE_DB)));
    }
    out
}

pub fn sample_band_curve(
    band: EqBandSpec,
    point_count: usize,
    sample_rate_hz: f64,
) -> Vec<(f64, f64)> {
    let count = point_count.clamp(16, 512);
    let sr = sanitize_sample_rate_hz(sample_rate_hz);
    let coeffs = BiquadCoeffs::from_band(band, sr);
    let log_min = EQ_MIN_FREQ_HZ.ln();
    let log_span = EQ_MAX_FREQ_HZ.ln() - log_min;
    let denom = (count - 1) as f64;
    let mut out = Vec::with_capacity(count);
    for idx in 0..count {
        let t = idx as f64 / denom;
        let freq = (log_min + t * log_span).exp();
        let db = if band.enabled {
            coeffs.magnitude_db(freq, sr)
        } else {
            0.0
        };
        out.push((freq, db));
    }
    out
}

pub fn bands_from_parametric_eq_params(params: ParametricEqParams) -> Vec<EqBandSpec> {
    vec![
        EqBandSpec::new(
            1,
            EqBandKind::LowShelf,
            params.low_freq_hz,
            params.low_gain_db,
            SQRT_2 * 0.5,
        ),
        EqBandSpec::new(
            2,
            EqBandKind::Peak,
            params.mid_freq_hz,
            params.mid_gain_db,
            params.mid_q,
        ),
        EqBandSpec::new(
            3,
            EqBandKind::HighShelf,
            params.high_freq_hz,
            params.high_gain_db,
            SQRT_2 * 0.5,
        ),
    ]
}

pub fn freq_hz_to_x(freq_hz: f64, plot_left: f32, plot_width: f32) -> f32 {
    let w = if plot_width.is_finite() {
        plot_width.max(1.0)
    } else {
        1.0
    };
    let left = if plot_left.is_finite() {
        plot_left
    } else {
        0.0
    };
    let clamped = if freq_hz.is_finite() {
        freq_hz.clamp(EQ_MIN_FREQ_HZ, EQ_MAX_FREQ_HZ)
    } else {
        1_000.0
    };
    let log_min = EQ_MIN_FREQ_HZ.ln();
    let log_max = EQ_MAX_FREQ_HZ.ln();
    let norm = ((clamped.ln() - log_min) / (log_max - log_min)).clamp(0.0, 1.0) as f32;
    left + norm * w
}

pub fn x_to_freq_hz(x: f32, plot_left: f32, plot_width: f32) -> f64 {
    let w = if plot_width.is_finite() {
        plot_width.max(1.0)
    } else {
        1.0
    };
    let left = if plot_left.is_finite() {
        plot_left
    } else {
        0.0
    };
    let norm = if x.is_finite() {
        ((x - left) / w).clamp(0.0, 1.0) as f64
    } else {
        0.5
    };
    let log_min = EQ_MIN_FREQ_HZ.ln();
    let log_max = EQ_MAX_FREQ_HZ.ln();
    (log_min + norm * (log_max - log_min))
        .exp()
        .clamp(EQ_MIN_FREQ_HZ, EQ_MAX_FREQ_HZ)
}

pub fn gain_db_to_y(gain_db: f64, plot_top: f32, plot_height: f32) -> f32 {
    let h = if plot_height.is_finite() {
        plot_height.max(1.0)
    } else {
        1.0
    };
    let top = if plot_top.is_finite() { plot_top } else { 0.0 };
    let clamped = sanitize_gain_db(gain_db);
    let norm =
        ((EQ_MAX_GAIN_DB - clamped) / (EQ_MAX_GAIN_DB - EQ_MIN_GAIN_DB)).clamp(0.0, 1.0) as f32;
    top + norm * h
}

pub fn y_to_gain_db(y: f32, plot_top: f32, plot_height: f32) -> f64 {
    let h = if plot_height.is_finite() {
        plot_height.max(1.0)
    } else {
        1.0
    };
    let top = if plot_top.is_finite() { plot_top } else { 0.0 };
    let norm = if y.is_finite() {
        ((y - top) / h).clamp(0.0, 1.0) as f64
    } else {
        0.5
    };
    (EQ_MAX_GAIN_DB - norm * (EQ_MAX_GAIN_DB - EQ_MIN_GAIN_DB))
        .clamp(EQ_MIN_GAIN_DB, EQ_MAX_GAIN_DB)
}
