use std::f64::consts::PI;

use serde::{Deserialize, Serialize};

use super::third_octave::{THIRD_OCTAVE_BAND_COUNT, THIRD_OCTAVE_CENTERS_HZ};

pub const MATCH_EQ_BAND_COUNT: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MatchEqFilterKind {
    LowShelf,
    Peaking,
    HighShelf,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct MatchEqBandSpec {
    pub kind: MatchEqFilterKind,
    pub freq_hz: f64,
    pub gain_db: f64,
    pub q: f64,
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
    pub const fn unity() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
        }
    }

    pub fn from_band(spec: &MatchEqBandSpec, sample_rate_hz: f64) -> Self {
        let sr = sample_rate_hz.max(8_000.0);
        let gain_db = if spec.gain_db.is_finite() {
            spec.gain_db.clamp(-24.0, 24.0)
        } else {
            0.0
        };
        if gain_db.abs() < 1e-6 {
            return Self::unity();
        }
        let freq = if spec.freq_hz.is_finite() {
            spec.freq_hz.clamp(20.0, 0.45 * sr)
        } else {
            1000.0
        };
        let q = if spec.q.is_finite() {
            spec.q.clamp(0.25, 12.0)
        } else {
            1.0
        };
        let a = 10_f64.powf(gain_db / 40.0);
        let w0 = 2.0 * PI * freq / sr;
        let cos_w0 = w0.cos();
        let sin_w0 = w0.sin();

        match spec.kind {
            MatchEqFilterKind::Peaking => {
                let alpha = sin_w0 / (2.0 * q);
                let b0 = 1.0 + alpha * a;
                let b1 = -2.0 * cos_w0;
                let b2 = 1.0 - alpha * a;
                let a0 = 1.0 + alpha / a;
                let a1 = -2.0 * cos_w0;
                let a2 = 1.0 - alpha / a;
                normalize_coeffs(b0, b1, b2, a0, a1, a2)
            }
            MatchEqFilterKind::LowShelf => {
                let alpha = sin_w0 / (2.0 * q);
                let two_sqrt_a_alpha = 2.0 * a.sqrt() * alpha;
                let b0 = a * ((a + 1.0) - (a - 1.0) * cos_w0 + two_sqrt_a_alpha);
                let b1 = 2.0 * a * ((a - 1.0) - (a + 1.0) * cos_w0);
                let b2 = a * ((a + 1.0) - (a - 1.0) * cos_w0 - two_sqrt_a_alpha);
                let a0 = (a + 1.0) + (a - 1.0) * cos_w0 + two_sqrt_a_alpha;
                let a1 = -2.0 * ((a - 1.0) + (a + 1.0) * cos_w0);
                let a2 = (a + 1.0) + (a - 1.0) * cos_w0 - two_sqrt_a_alpha;
                normalize_coeffs(b0, b1, b2, a0, a1, a2)
            }
            MatchEqFilterKind::HighShelf => {
                let alpha = sin_w0 / (2.0 * q);
                let two_sqrt_a_alpha = 2.0 * a.sqrt() * alpha;
                let b0 = a * ((a + 1.0) + (a - 1.0) * cos_w0 + two_sqrt_a_alpha);
                let b1 = -2.0 * a * ((a - 1.0) + (a + 1.0) * cos_w0);
                let b2 = a * ((a + 1.0) + (a - 1.0) * cos_w0 - two_sqrt_a_alpha);
                let a0 = (a + 1.0) - (a - 1.0) * cos_w0 + two_sqrt_a_alpha;
                let a1 = 2.0 * ((a - 1.0) - (a + 1.0) * cos_w0);
                let a2 = (a + 1.0) - (a - 1.0) * cos_w0 - two_sqrt_a_alpha;
                normalize_coeffs(b0, b1, b2, a0, a1, a2)
            }
        }
    }

    pub fn magnitude_db_at(&self, freq_hz: f64, sample_rate_hz: f64) -> f64 {
        let w = 2.0 * PI * freq_hz / sample_rate_hz.max(8_000.0);
        let cos_w = w.cos();
        let sin_w = w.sin();
        let cos_2w = (2.0 * w).cos();
        let sin_2w = (2.0 * w).sin();

        let num_re = self.b0 + self.b1 * cos_w + self.b2 * cos_2w;
        let num_im = -self.b1 * sin_w - self.b2 * sin_2w;
        let den_re = 1.0 + self.a1 * cos_w + self.a2 * cos_2w;
        let den_im = -self.a1 * sin_w - self.a2 * sin_2w;

        let num_sq = num_re * num_re + num_im * num_im;
        let den_sq = (den_re * den_re + den_im * den_im).max(1e-24);
        10.0 * (num_sq / den_sq).max(1e-24).log10()
    }
}

fn normalize_coeffs(b0: f64, b1: f64, b2: f64, a0: f64, a1: f64, a2: f64) -> BiquadCoeffs {
    if a0.abs() < 1e-12 || !a0.is_finite() {
        return BiquadCoeffs::unity();
    }
    let inv = 1.0 / a0;
    let c = BiquadCoeffs {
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
        BiquadCoeffs::unity()
    }
}

#[derive(Debug, Clone, Copy)]
pub struct MatchEqSolver {
    max_gain_db: f64,
    min_q: f64,
    max_q: f64,
    iterations: usize,
}

impl MatchEqSolver {
    pub fn new(max_gain_db: f64, min_q: f64, max_q: f64, iterations: usize) -> Self {
        let safe_gain = if max_gain_db.is_finite() {
            max_gain_db.abs().clamp(0.5, 24.0)
        } else {
            6.0
        };
        let safe_min_q = if min_q.is_finite() {
            min_q.clamp(0.25, 4.0)
        } else {
            0.5
        };
        let safe_max_q = if max_q.is_finite() {
            max_q.clamp(safe_min_q, 12.0)
        } else {
            6.0
        };
        Self {
            max_gain_db: safe_gain,
            min_q: safe_min_q,
            max_q: safe_max_q,
            iterations: iterations.clamp(1, 64),
        }
    }

    pub fn solve(
        &self,
        target_db: &[f64; THIRD_OCTAVE_BAND_COUNT],
        sample_rate_hz: u32,
    ) -> ([MatchEqBandSpec; MATCH_EQ_BAND_COUNT], f64) {
        let sr = f64::from(sample_rate_hz.max(8_000));
        let max_valid_freq = 0.45 * sr;
        let mut weights = [0.0_f64; THIRD_OCTAVE_BAND_COUNT];
        let mut weight_sum = 0.0_f64;
        for (i, &fc) in THIRD_OCTAVE_CENTERS_HZ.iter().enumerate() {
            if fc <= max_valid_freq {
                weights[i] = 1.0;
                weight_sum += 1.0;
            }
        }
        let inv_weight_sum = if weight_sum > 0.0 {
            1.0 / weight_sum
        } else {
            1.0
        };

        let mut bands = [
            MatchEqBandSpec {
                kind: MatchEqFilterKind::LowShelf,
                freq_hz: 80.0,
                gain_db: 0.0,
                q: 0.707,
            },
            MatchEqBandSpec {
                kind: MatchEqFilterKind::Peaking,
                freq_hz: 125.0,
                gain_db: 0.0,
                q: 1.4,
            },
            MatchEqBandSpec {
                kind: MatchEqFilterKind::Peaking,
                freq_hz: 315.0,
                gain_db: 0.0,
                q: 1.4,
            },
            MatchEqBandSpec {
                kind: MatchEqFilterKind::Peaking,
                freq_hz: 800.0,
                gain_db: 0.0,
                q: 1.4,
            },
            MatchEqBandSpec {
                kind: MatchEqFilterKind::Peaking,
                freq_hz: 2000.0,
                gain_db: 0.0,
                q: 1.4,
            },
            MatchEqBandSpec {
                kind: MatchEqFilterKind::Peaking,
                freq_hz: 4000.0,
                gain_db: 0.0,
                q: 1.4,
            },
            MatchEqBandSpec {
                kind: MatchEqFilterKind::Peaking,
                freq_hz: 8000.0,
                gain_db: 0.0,
                q: 1.4,
            },
            MatchEqBandSpec {
                kind: MatchEqFilterKind::HighShelf,
                freq_hz: 10000.0,
                gain_db: 0.0,
                q: 0.707,
            },
        ];

        let mut residual = *target_db;
        let mut band_responses = [[0.0_f64; THIRD_OCTAVE_BAND_COUNT]; MATCH_EQ_BAND_COUNT];

        self.init_shelf_band(
            &mut bands[0],
            &[40.0, 63.0, 100.0, 160.0],
            &residual,
            &weights,
            sr,
        );
        band_responses[0] = evaluate_band_response(&bands[0], sr);
        subtract_in_place(&mut residual, &band_responses[0]);

        self.init_shelf_band(
            &mut bands[7],
            &[4000.0, 6300.0, 10000.0, 14000.0],
            &residual,
            &weights,
            sr,
        );
        band_responses[7] = evaluate_band_response(&bands[7], sr);
        subtract_in_place(&mut residual, &band_responses[7]);

        for b in 1..7 {
            let mut best_idx = 1_usize;
            let mut best_abs = -1.0_f64;
            for (i, &r) in residual.iter().enumerate() {
                if weights[i] <= 0.0 {
                    continue;
                }
                let score = r.abs();
                if score > best_abs {
                    best_abs = score;
                    best_idx = i;
                }
            }
            let fc = THIRD_OCTAVE_CENTERS_HZ[best_idx].min(max_valid_freq);
            let init_gain = residual[best_idx].clamp(-self.max_gain_db, self.max_gain_db);
            let q_candidates: [f64; 6] = [0.65, 1.0, 1.4, 2.0, 3.0, 4.5];
            let mut best_spec = MatchEqBandSpec {
                kind: MatchEqFilterKind::Peaking,
                freq_hz: fc,
                gain_db: init_gain,
                q: 1.4_f64.clamp(self.min_q, self.max_q),
            };
            let mut best_sse = weighted_sse(&residual, &weights);
            for &qc in &q_candidates {
                let cand = MatchEqBandSpec {
                    kind: MatchEqFilterKind::Peaking,
                    freq_hz: fc,
                    gain_db: init_gain,
                    q: qc.clamp(self.min_q, self.max_q),
                };
                let resp = evaluate_band_response(&cand, sr);
                let sse = weighted_sse_diff(&residual, &resp, &weights);
                if sse < best_sse {
                    best_sse = sse;
                    best_spec = cand;
                }
            }
            bands[b] = best_spec;
            band_responses[b] = evaluate_band_response(&bands[b], sr);
            subtract_in_place(&mut residual, &band_responses[b]);
        }

        for round in 0..self.iterations {
            let decay = 0.84_f64.powi(round as i32);
            let gain_step = (1.5 * decay).max(0.03);
            let freq_oct_step = (0.35 * decay).max(0.015);
            let q_log_step = (0.35 * decay).max(0.02);

            for b in 0..MATCH_EQ_BAND_COUNT {
                add_in_place(&mut residual, &band_responses[b]);
                let mut cur_spec = bands[b];
                let mut cur_resp = band_responses[b];
                let mut cur_sse = weighted_sse_diff(&residual, &cur_resp, &weights);

                let (f_lo, f_hi, q_lo, q_hi) = match cur_spec.kind {
                    MatchEqFilterKind::LowShelf => (25.0, 300.0_f64.min(max_valid_freq), 0.5, 1.2),
                    MatchEqFilterKind::HighShelf => {
                        (2000.0, 18000.0_f64.min(max_valid_freq), 0.5, 1.2)
                    }
                    MatchEqFilterKind::Peaking => (
                        25.0,
                        18000.0_f64.min(max_valid_freq),
                        self.min_q,
                        self.max_q,
                    ),
                };

                for &dir in &[1.0_f64, -1.0_f64] {
                    let cand_gain = (cur_spec.gain_db + dir * gain_step)
                        .clamp(-self.max_gain_db, self.max_gain_db);
                    let cand = MatchEqBandSpec {
                        gain_db: cand_gain,
                        ..cur_spec
                    };
                    let resp = evaluate_band_response(&cand, sr);
                    let sse = weighted_sse_diff(&residual, &resp, &weights);
                    if sse < cur_sse {
                        cur_sse = sse;
                        cur_spec = cand;
                        cur_resp = resp;
                    }
                }

                for &dir in &[1.0_f64, -1.0_f64] {
                    let cand_freq =
                        (cur_spec.freq_hz * 2_f64.powf(dir * freq_oct_step)).clamp(f_lo, f_hi);
                    let cand = MatchEqBandSpec {
                        freq_hz: cand_freq,
                        ..cur_spec
                    };
                    let resp = evaluate_band_response(&cand, sr);
                    let sse = weighted_sse_diff(&residual, &resp, &weights);
                    if sse < cur_sse {
                        cur_sse = sse;
                        cur_spec = cand;
                        cur_resp = resp;
                    }
                }

                for &dir in &[1.0_f64, -1.0_f64] {
                    let cand_q = (cur_spec.q * 2_f64.powf(dir * q_log_step)).clamp(q_lo, q_hi);
                    let cand = MatchEqBandSpec {
                        q: cand_q,
                        ..cur_spec
                    };
                    let resp = evaluate_band_response(&cand, sr);
                    let sse = weighted_sse_diff(&residual, &resp, &weights);
                    if sse < cur_sse {
                        cur_sse = sse;
                        cur_spec = cand;
                        cur_resp = resp;
                    }
                }

                bands[b] = cur_spec;
                band_responses[b] = cur_resp;
                subtract_in_place(&mut residual, &band_responses[b]);
            }
        }

        let final_sse = weighted_sse(&residual, &weights);
        let rmse = (final_sse * inv_weight_sum).sqrt();
        (bands, rmse)
    }

    fn init_shelf_band(
        &self,
        band: &mut MatchEqBandSpec,
        freq_candidates: &[f64],
        residual: &[f64; THIRD_OCTAVE_BAND_COUNT],
        weights: &[f64; THIRD_OCTAVE_BAND_COUNT],
        sr: f64,
    ) {
        let max_valid_freq = 0.45 * sr;
        let base_gain = match band.kind {
            MatchEqFilterKind::LowShelf => {
                ((residual[0] + residual[1] + residual[2] + residual[3]) * 0.25)
                    .clamp(-self.max_gain_db, self.max_gain_db)
            }
            MatchEqFilterKind::HighShelf => {
                let mut acc = 0.0_f64;
                let mut cnt = 0.0_f64;
                for i in 24..THIRD_OCTAVE_BAND_COUNT {
                    if weights[i] > 0.0 {
                        acc += residual[i];
                        cnt += 1.0;
                    }
                }
                if cnt > 0.0 {
                    (acc / cnt).clamp(-self.max_gain_db, self.max_gain_db)
                } else {
                    0.0
                }
            }
            MatchEqFilterKind::Peaking => 0.0,
        };

        let mut best_spec = MatchEqBandSpec {
            gain_db: 0.0,
            ..*band
        };
        let mut best_sse = weighted_sse(residual, weights);

        for &fc in freq_candidates {
            if fc > max_valid_freq {
                continue;
            }
            for &scale in &[0.5_f64, 1.0_f64] {
                let cand = MatchEqBandSpec {
                    kind: band.kind,
                    freq_hz: fc,
                    gain_db: (base_gain * scale).clamp(-self.max_gain_db, self.max_gain_db),
                    q: 0.707,
                };
                let resp = evaluate_band_response(&cand, sr);
                let sse = weighted_sse_diff(residual, &resp, weights);
                if sse < best_sse {
                    best_sse = sse;
                    best_spec = cand;
                }
            }
        }
        *band = best_spec;
    }
}

pub fn compute_eq_curve_db(
    bands: &[MatchEqBandSpec; MATCH_EQ_BAND_COUNT],
    sample_rate_hz: u32,
) -> [f64; THIRD_OCTAVE_BAND_COUNT] {
    let sr = f64::from(sample_rate_hz.max(8_000));
    let mut curve = [0.0_f64; THIRD_OCTAVE_BAND_COUNT];
    for band in bands {
        let resp = evaluate_band_response(band, sr);
        for (dst, &val) in curve.iter_mut().zip(resp.iter()) {
            *dst += val;
        }
    }
    curve
}

fn evaluate_band_response(
    spec: &MatchEqBandSpec,
    sample_rate_hz: f64,
) -> [f64; THIRD_OCTAVE_BAND_COUNT] {
    let coeffs = BiquadCoeffs::from_band(spec, sample_rate_hz);
    let mut out = [0.0_f64; THIRD_OCTAVE_BAND_COUNT];
    for (dst, &fc) in out.iter_mut().zip(THIRD_OCTAVE_CENTERS_HZ.iter()) {
        *dst = coeffs.magnitude_db_at(fc, sample_rate_hz);
    }
    out
}

fn weighted_sse(
    values: &[f64; THIRD_OCTAVE_BAND_COUNT],
    weights: &[f64; THIRD_OCTAVE_BAND_COUNT],
) -> f64 {
    let mut acc = 0.0_f64;
    for i in 0..THIRD_OCTAVE_BAND_COUNT {
        let v = values[i];
        acc += weights[i] * v * v;
    }
    acc
}

fn weighted_sse_diff(
    residual: &[f64; THIRD_OCTAVE_BAND_COUNT],
    candidate: &[f64; THIRD_OCTAVE_BAND_COUNT],
    weights: &[f64; THIRD_OCTAVE_BAND_COUNT],
) -> f64 {
    let mut acc = 0.0_f64;
    for i in 0..THIRD_OCTAVE_BAND_COUNT {
        let d = residual[i] - candidate[i];
        acc += weights[i] * d * d;
    }
    acc
}

fn subtract_in_place(
    target: &mut [f64; THIRD_OCTAVE_BAND_COUNT],
    delta: &[f64; THIRD_OCTAVE_BAND_COUNT],
) {
    for (t, &d) in target.iter_mut().zip(delta.iter()) {
        *t -= d;
    }
}

fn add_in_place(
    target: &mut [f64; THIRD_OCTAVE_BAND_COUNT],
    delta: &[f64; THIRD_OCTAVE_BAND_COUNT],
) {
    for (t, &d) in target.iter_mut().zip(delta.iter()) {
        *t += d;
    }
}
