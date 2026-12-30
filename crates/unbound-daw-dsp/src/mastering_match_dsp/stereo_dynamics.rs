use std::f64::consts::{FRAC_1_SQRT_2, PI};

use serde::{Deserialize, Serialize};
use unbound_daw_core::timebase::SampleRate;

use crate::smoother::flush_denormal;
use crate::telemetry::KWeightingFilter;

use super::MatchDspError;

const STEREO_BAND_COUNT: usize = 4;
const CROSSOVER_FREQS_HZ: [f64; 3] = [150.0, 800.0, 4000.0];
const TRUE_PEAK_PHASES: usize = 4;
const TRUE_PEAK_TAPS_PER_PHASE: usize = 12;
const TRUE_PEAK_PROTO_LEN: usize = TRUE_PEAK_PHASES * TRUE_PEAK_TAPS_PER_PHASE;
const EPSILON: f64 = 1e-18;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct StereoFieldComparison {
    pub full_width_current: f64,
    pub full_width_reference: f64,
    pub full_correlation_current: f64,
    pub full_correlation_reference: f64,
    pub band_width_deltas: [f64; STEREO_BAND_COUNT],
    pub band_correlation_deltas: [f64; STEREO_BAND_COUNT],
    pub recommended_width_scale: f64,
    pub recommended_mono_bass_hz: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct DynamicsComparison {
    pub current_plr_db: f64,
    pub reference_plr_db: f64,
    pub current_lra_lu: f64,
    pub reference_lra_lu: f64,
    pub current_crest_db: f64,
    pub reference_crest_db: f64,
    pub recommended_gain_trim_db: f64,
}

#[derive(Debug, Clone, Copy)]
struct StereoBandStats {
    full_width: f64,
    full_correlation: f64,
    band_width: [f64; STEREO_BAND_COUNT],
    band_correlation: [f64; STEREO_BAND_COUNT],
}

#[derive(Debug, Clone, Copy)]
struct DynamicsStats {
    integrated_lufs: f64,
    plr_db: f64,
    lra_lu: f64,
    crest_db: f64,
}

#[derive(Debug, Clone, Copy)]
struct ButterworthBiquad {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1_l: f64,
    z2_l: f64,
    z1_r: f64,
    z2_r: f64,
}

impl ButterworthBiquad {
    fn lowpass(freq_hz: f64, sample_rate_hz: f64) -> Self {
        let clamped = freq_hz.clamp(10.0, 0.45 * sample_rate_hz);
        let w0 = 2.0 * PI * clamped / sample_rate_hz;
        let cos_w0 = w0.cos();
        let alpha = w0.sin() / (2.0 * FRAC_1_SQRT_2);
        let a0 = 1.0 + alpha;
        let b1 = 1.0 - cos_w0;
        let b0 = 0.5 * b1;
        Self {
            b0: b0 / a0,
            b1: b1 / a0,
            b2: b0 / a0,
            a1: (-2.0 * cos_w0) / a0,
            a2: (1.0 - alpha) / a0,
            z1_l: 0.0,
            z2_l: 0.0,
            z1_r: 0.0,
            z2_r: 0.0,
        }
    }

    fn highpass(freq_hz: f64, sample_rate_hz: f64) -> Self {
        let clamped = freq_hz.clamp(10.0, 0.45 * sample_rate_hz);
        let w0 = 2.0 * PI * clamped / sample_rate_hz;
        let cos_w0 = w0.cos();
        let alpha = w0.sin() / (2.0 * FRAC_1_SQRT_2);
        let a0 = 1.0 + alpha;
        let b0 = 0.5 * (1.0 + cos_w0);
        let b1 = -(1.0 + cos_w0);
        Self {
            b0: b0 / a0,
            b1: b1 / a0,
            b2: b0 / a0,
            a1: (-2.0 * cos_w0) / a0,
            a2: (1.0 - alpha) / a0,
            z1_l: 0.0,
            z2_l: 0.0,
            z1_r: 0.0,
            z2_r: 0.0,
        }
    }

    #[inline]
    fn process_stereo(&mut self, l: f64, r: f64) -> (f64, f64) {
        let out_l = self.b0 * l + self.z1_l;
        self.z1_l = flush_denormal(self.b1 * l - self.a1 * out_l + self.z2_l);
        self.z2_l = flush_denormal(self.b2 * l - self.a2 * out_l);

        let out_r = self.b0 * r + self.z1_r;
        self.z1_r = flush_denormal(self.b1 * r - self.a1 * out_r + self.z2_r);
        self.z2_r = flush_denormal(self.b2 * r - self.a2 * out_r);
        (out_l, out_r)
    }
}

#[derive(Debug, Clone, Copy)]
struct Lr4Split {
    lp1: ButterworthBiquad,
    lp2: ButterworthBiquad,
    hp1: ButterworthBiquad,
    hp2: ButterworthBiquad,
}

impl Lr4Split {
    fn new(freq_hz: f64, sample_rate_hz: f64) -> Self {
        Self {
            lp1: ButterworthBiquad::lowpass(freq_hz, sample_rate_hz),
            lp2: ButterworthBiquad::lowpass(freq_hz, sample_rate_hz),
            hp1: ButterworthBiquad::highpass(freq_hz, sample_rate_hz),
            hp2: ButterworthBiquad::highpass(freq_hz, sample_rate_hz),
        }
    }

    #[inline]
    fn split(&mut self, l: f64, r: f64) -> ((f64, f64), (f64, f64)) {
        let (lp_l, lp_r) = self.lp1.process_stereo(l, r);
        let low = self.lp2.process_stereo(lp_l, lp_r);
        let (hp_l, hp_r) = self.hp1.process_stereo(l, r);
        let high = self.hp2.process_stereo(hp_l, hp_r);
        (low, high)
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct ChannelAccum {
    sum_l2: f64,
    sum_r2: f64,
    sum_lr: f64,
    sum_m2: f64,
    sum_s2: f64,
}

impl ChannelAccum {
    #[inline]
    fn push(&mut self, l: f64, r: f64) {
        let m = (l + r) * FRAC_1_SQRT_2;
        let s = (l - r) * FRAC_1_SQRT_2;
        self.sum_l2 += l * l;
        self.sum_r2 += r * r;
        self.sum_lr += l * r;
        self.sum_m2 += m * m;
        self.sum_s2 += s * s;
    }

    fn width(&self) -> f64 {
        let denom = self.sum_m2 + self.sum_s2 + EPSILON;
        (self.sum_s2 / denom).clamp(0.0, 1.0)
    }

    fn correlation(&self) -> f64 {
        let denom = (self.sum_l2 * self.sum_r2 + EPSILON).sqrt();
        (self.sum_lr / denom).clamp(-1.0, 1.0)
    }
}

struct OversampledTruePeak4x {
    phases: [[f64; TRUE_PEAK_TAPS_PER_PHASE]; TRUE_PEAK_PHASES],
    history_l: [f64; TRUE_PEAK_TAPS_PER_PHASE],
    history_r: [f64; TRUE_PEAK_TAPS_PER_PHASE],
    write_idx: usize,
}

impl OversampledTruePeak4x {
    fn new() -> Self {
        let mut proto = [0.0_f64; TRUE_PEAK_PROTO_LEN];
        let center = (TRUE_PEAK_PROTO_LEN as f64 - 1.0) * 0.5;
        let denom = (TRUE_PEAK_PROTO_LEN - 1) as f64;
        for (k, slot) in proto.iter_mut().enumerate() {
            let x = (k as f64) - center;
            let sinc = if x.abs() < 1e-12 {
                1.0
            } else {
                let arg = PI * 0.25 * x;
                arg.sin() / arg
            };
            let w = 0.42 - 0.5 * (2.0 * PI * (k as f64) / denom).cos()
                + 0.08 * (4.0 * PI * (k as f64) / denom).cos();
            *slot = sinc * w;
        }
        let mut phases = [[0.0_f64; TRUE_PEAK_TAPS_PER_PHASE]; TRUE_PEAK_PHASES];
        for p in 0..TRUE_PEAK_PHASES {
            let mut sum = 0.0;
            for j in 0..TRUE_PEAK_TAPS_PER_PHASE {
                let coeff = proto[p + j * TRUE_PEAK_PHASES];
                phases[p][j] = coeff;
                sum += coeff;
            }
            if sum.abs() > 1e-12 {
                let inv = 1.0 / sum;
                for coeff in &mut phases[p] {
                    *coeff *= inv;
                }
            }
        }
        Self {
            phases,
            history_l: [0.0; TRUE_PEAK_TAPS_PER_PHASE],
            history_r: [0.0; TRUE_PEAK_TAPS_PER_PHASE],
            write_idx: 0,
        }
    }

    fn process_stereo(&mut self, l: f64, r: f64) -> f64 {
        self.history_l[self.write_idx] = l;
        self.history_r[self.write_idx] = r;
        let mut peak = l.abs().max(r.abs());
        for phase in &self.phases {
            let mut acc_l = 0.0_f64;
            let mut acc_r = 0.0_f64;
            let mut idx = self.write_idx;
            for &coeff in phase {
                acc_l += self.history_l[idx] * coeff;
                acc_r += self.history_r[idx] * coeff;
                idx = if idx == 0 {
                    TRUE_PEAK_TAPS_PER_PHASE - 1
                } else {
                    idx - 1
                };
            }
            peak = peak.max(acc_l.abs()).max(acc_r.abs());
        }
        self.write_idx = (self.write_idx + 1) % TRUE_PEAK_TAPS_PER_PHASE;
        peak
    }
}

pub fn compare_stereo_fields(
    current_l: &[f64],
    current_r: &[f64],
    reference_l: &[f64],
    reference_r: &[f64],
    sample_rate_hz: u32,
    mono_bass_threshold_hz: f64,
) -> Result<StereoFieldComparison, MatchDspError> {
    let sr = f64::from(sample_rate_hz);
    let cur = analyze_stereo_field(current_l, current_r, sr)?;
    let ref_stats = analyze_stereo_field(reference_l, reference_r, sr)?;

    let mut band_width_deltas = [0.0_f64; STEREO_BAND_COUNT];
    let mut band_correlation_deltas = [0.0_f64; STEREO_BAND_COUNT];
    for b in 0..STEREO_BAND_COUNT {
        band_width_deltas[b] = ref_stats.band_width[b] - cur.band_width[b];
        band_correlation_deltas[b] = ref_stats.band_correlation[b] - cur.band_correlation[b];
    }

    let recommended_width_scale = if cur.full_width > 1e-6 {
        (ref_stats.full_width / cur.full_width)
            .sqrt()
            .clamp(0.5, 1.5)
    } else if ref_stats.full_width > 0.05 {
        1.25
    } else {
        1.0
    };

    let threshold_hz = if mono_bass_threshold_hz.is_finite() {
        mono_bass_threshold_hz.clamp(60.0, 250.0)
    } else {
        150.0
    };
    let recommended_mono_bass_hz =
        if cur.band_width[0] > ref_stats.band_width[0] + 0.05 || cur.band_width[0] > 0.15 {
            threshold_hz
        } else {
            0.0
        };

    Ok(StereoFieldComparison {
        full_width_current: cur.full_width,
        full_width_reference: ref_stats.full_width,
        full_correlation_current: cur.full_correlation,
        full_correlation_reference: ref_stats.full_correlation,
        band_width_deltas,
        band_correlation_deltas,
        recommended_width_scale,
        recommended_mono_bass_hz,
    })
}

pub fn compare_dynamics(
    current_l: &[f64],
    current_r: &[f64],
    reference_l: &[f64],
    reference_r: &[f64],
    sample_rate_hz: u32,
) -> Result<DynamicsComparison, MatchDspError> {
    let cur = analyze_dynamics(current_l, current_r, sample_rate_hz)?;
    let ref_stats = analyze_dynamics(reference_l, reference_r, sample_rate_hz)?;
    let recommended_gain_trim_db =
        (ref_stats.integrated_lufs - cur.integrated_lufs).clamp(-12.0, 12.0);
    Ok(DynamicsComparison {
        current_plr_db: cur.plr_db,
        reference_plr_db: ref_stats.plr_db,
        current_lra_lu: cur.lra_lu,
        reference_lra_lu: ref_stats.lra_lu,
        current_crest_db: cur.crest_db,
        reference_crest_db: ref_stats.crest_db,
        recommended_gain_trim_db,
    })
}

fn analyze_stereo_field(
    left: &[f64],
    right: &[f64],
    sample_rate_hz: f64,
) -> Result<StereoBandStats, MatchDspError> {
    if left.len() != right.len() {
        return Err(MatchDspError::ChannelLengthMismatch {
            left: left.len(),
            right: right.len(),
        });
    }
    if left.is_empty() {
        return Err(MatchDspError::EmptyAudioBuffer);
    }

    let mut split_low = Lr4Split::new(CROSSOVER_FREQS_HZ[0], sample_rate_hz);
    let mut split_mid = Lr4Split::new(CROSSOVER_FREQS_HZ[1], sample_rate_hz);
    let mut split_high = Lr4Split::new(CROSSOVER_FREQS_HZ[2], sample_rate_hz);

    let mut full = ChannelAccum::default();
    let mut bands = [ChannelAccum::default(); STEREO_BAND_COUNT];

    for (&raw_l, &raw_r) in left.iter().zip(right.iter()) {
        let l = sanitize(raw_l);
        let r = sanitize(raw_r);
        full.push(l, r);

        let (b0, rest_1) = split_low.split(l, r);
        let (b1, rest_2) = split_mid.split(rest_1.0, rest_1.1);
        let (b2, b3) = split_high.split(rest_2.0, rest_2.1);

        bands[0].push(b0.0, b0.1);
        bands[1].push(b1.0, b1.1);
        bands[2].push(b2.0, b2.1);
        bands[3].push(b3.0, b3.1);
    }

    let mut band_width = [0.0_f64; STEREO_BAND_COUNT];
    let mut band_correlation = [0.0_f64; STEREO_BAND_COUNT];
    for b in 0..STEREO_BAND_COUNT {
        band_width[b] = bands[b].width();
        band_correlation[b] = bands[b].correlation();
    }

    Ok(StereoBandStats {
        full_width: full.width(),
        full_correlation: full.correlation(),
        band_width,
        band_correlation,
    })
}

fn analyze_dynamics(
    left: &[f64],
    right: &[f64],
    sample_rate_hz: u32,
) -> Result<DynamicsStats, MatchDspError> {
    if left.len() != right.len() {
        return Err(MatchDspError::ChannelLengthMismatch {
            left: left.len(),
            right: right.len(),
        });
    }
    if left.is_empty() {
        return Err(MatchDspError::EmptyAudioBuffer);
    }

    let sr_checked = SampleRate::new(sample_rate_hz)
        .map_err(|_| MatchDspError::InvalidSampleRate(sample_rate_hz))?;
    let mut kw_l = KWeightingFilter::new(sr_checked);
    let mut kw_r = KWeightingFilter::new(sr_checked);
    let mut tp_detector = OversampledTruePeak4x::new();

    let n = left.len();
    let mut k_power = Vec::with_capacity(n);
    let mut sample_peak = 0.0_f64;
    let mut true_peak = 0.0_f64;
    let mut rms_acc = 0.0_f64;

    for (&raw_l, &raw_r) in left.iter().zip(right.iter()) {
        let l = sanitize(raw_l);
        let r = sanitize(raw_r);
        sample_peak = sample_peak.max(l.abs()).max(r.abs());
        true_peak = true_peak.max(tp_detector.process_stereo(l, r));
        rms_acc += 0.5 * (l * l + r * r);

        let kl = kw_l.process(l);
        let kr = kw_r.process(r);
        k_power.push(kl * kl + kr * kr);
    }

    let true_peak_dbtp = linear_to_db(true_peak);
    let sample_peak_dbfs = linear_to_db(sample_peak);
    let rms_dbfs = 10.0 * (rms_acc / (n as f64)).max(EPSILON).log10();
    let crest_db = (sample_peak_dbfs - rms_dbfs).max(0.0);

    let integrated_lufs = compute_integrated_lufs(&k_power, sample_rate_hz);
    let lra_lu = compute_lra_lu(&k_power, sample_rate_hz);
    let plr_db = true_peak_dbtp - integrated_lufs;

    Ok(DynamicsStats {
        integrated_lufs,
        plr_db,
        lra_lu,
        crest_db,
    })
}

fn compute_integrated_lufs(k_power: &[f64], sample_rate_hz: u32) -> f64 {
    let sr = sample_rate_hz as usize;
    let block_len = ((sr * 400) / 1000).max(1);
    let hop_len = ((sr * 100) / 1000).max(1);

    let mut prefix = Vec::with_capacity(k_power.len() + 1);
    prefix.push(0.0_f64);
    let mut running = 0.0_f64;
    for &p in k_power {
        running += p;
        prefix.push(running);
    }

    let mut block_powers = Vec::new();
    if k_power.len() < block_len {
        let mean_p = running / (k_power.len().max(1) as f64);
        block_powers.push(mean_p);
    } else {
        let mut pos = 0_usize;
        while pos + block_len <= k_power.len() {
            let sum = prefix[pos + block_len] - prefix[pos];
            block_powers.push(sum / (block_len as f64));
            pos += hop_len;
        }
    }

    let abs_gate_power = 10_f64.powf((-70.0 + 0.691) / 10.0);
    let mut abs_sum = 0.0_f64;
    let mut abs_count = 0_usize;
    for &p in &block_powers {
        if p > abs_gate_power {
            abs_sum += p;
            abs_count += 1;
        }
    }
    if abs_count == 0 {
        return -70.0;
    }

    let ungated_mean = abs_sum / (abs_count as f64);
    let rel_gate_lufs = -0.691 + 10.0 * ungated_mean.max(EPSILON).log10() - 10.0;
    let rel_gate_power = 10_f64.powf((rel_gate_lufs + 0.691) / 10.0);

    let mut rel_sum = 0.0_f64;
    let mut rel_count = 0_usize;
    for &p in &block_powers {
        if p > abs_gate_power && p > rel_gate_power {
            rel_sum += p;
            rel_count += 1;
        }
    }
    if rel_count == 0 {
        return -0.691 + 10.0 * ungated_mean.max(EPSILON).log10();
    }
    let final_mean = rel_sum / (rel_count as f64);
    -0.691 + 10.0 * final_mean.max(EPSILON).log10()
}

fn compute_lra_lu(k_power: &[f64], sample_rate_hz: u32) -> f64 {
    let sr = sample_rate_hz as usize;
    let win_len = ((sr * 3000) / 1000).max(1);
    let hop_len = ((sr * 100) / 1000).max(1);
    if k_power.len() < win_len {
        return 0.0;
    }

    let mut prefix = Vec::with_capacity(k_power.len() + 1);
    prefix.push(0.0_f64);
    let mut running = 0.0_f64;
    for &p in k_power {
        running += p;
        prefix.push(running);
    }

    let abs_gate_power = 10_f64.powf((-70.0 + 0.691) / 10.0);
    let mut st_powers = Vec::new();
    let mut pos = 0_usize;
    while pos + win_len <= k_power.len() {
        let mean_p = (prefix[pos + win_len] - prefix[pos]) / (win_len as f64);
        if mean_p > abs_gate_power {
            st_powers.push(mean_p);
        }
        pos += hop_len;
    }
    if st_powers.len() < 2 {
        return 0.0;
    }

    let mean_st: f64 = st_powers.iter().sum::<f64>() / (st_powers.len() as f64);
    let rel_gate_lufs = -0.691 + 10.0 * mean_st.max(EPSILON).log10() - 20.0;
    let rel_gate_power = 10_f64.powf((rel_gate_lufs + 0.691) / 10.0);

    let mut gated_lufs: Vec<f64> = st_powers
        .into_iter()
        .filter(|&p| p > rel_gate_power)
        .map(|p| -0.691 + 10.0 * p.max(EPSILON).log10())
        .collect();
    if gated_lufs.len() < 2 {
        return 0.0;
    }

    gated_lufs.sort_by(|a, b| a.total_cmp(b));
    let p10 = percentile_sorted(&gated_lufs, 0.10);
    let p95 = percentile_sorted(&gated_lufs, 0.95);
    (p95 - p10).max(0.0)
}

fn percentile_sorted(sorted: &[f64], frac: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    let idx_f = frac.clamp(0.0, 1.0) * ((sorted.len() - 1) as f64);
    let lo = idx_f.floor() as usize;
    let hi = idx_f.ceil() as usize;
    if lo == hi {
        sorted[lo]
    } else {
        let t = idx_f - (lo as f64);
        sorted[lo] * (1.0 - t) + sorted[hi] * t
    }
}

#[inline]
fn linear_to_db(amplitude: f64) -> f64 {
    20.0 * amplitude.max(1e-10).log10()
}

#[inline]
fn sanitize(sample: f64) -> f64 {
    if sample.is_finite() { sample } else { 0.0 }
}
