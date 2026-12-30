use serde::{Deserialize, Serialize};

use super::MatchDspError;
use super::fft::{MATCH_FFT_HOP, MATCH_FFT_SIZE, MatchRadix2Fft};

pub const THIRD_OCTAVE_BAND_COUNT: usize = 30;
pub const THIRD_OCTAVE_CENTERS_HZ: [f64; THIRD_OCTAVE_BAND_COUNT] = [
    25.0, 31.5, 40.0, 50.0, 63.0, 80.0, 100.0, 125.0, 160.0, 200.0, 250.0, 315.0, 400.0, 500.0,
    630.0, 800.0, 1000.0, 1250.0, 1600.0, 2000.0, 2500.0, 3150.0, 4000.0, 5000.0, 6300.0, 8000.0,
    10000.0, 12500.0, 16000.0, 20000.0,
];

const POWER_FLOOR: f64 = 1e-20;
const ACTIVE_BAND_FLOOR_DB: f64 = -110.0;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ThirdOctaveProfile {
    pub band_db: [f64; THIRD_OCTAVE_BAND_COUNT],
    pub spectral_tilt_db_per_oct: f64,
    pub valid_frame_count: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SpectrumDeltaCurve {
    pub raw_delta_db: [f64; THIRD_OCTAVE_BAND_COUNT],
    pub smoothed_delta_db: [f64; THIRD_OCTAVE_BAND_COUNT],
    pub loudness_offset_db: f64,
}

#[derive(Debug, Clone)]
pub struct ThirdOctaveAnalyzer {
    sample_rate_hz: u32,
    gate_threshold_dbfs: f64,
    fft: MatchRadix2Fft,
}

impl ThirdOctaveAnalyzer {
    pub fn new(sample_rate_hz: u32, gate_threshold_dbfs: f64) -> Result<Self, MatchDspError> {
        if !(8_000..=384_000).contains(&sample_rate_hz) {
            return Err(MatchDspError::InvalidSampleRate(sample_rate_hz));
        }
        let fft = MatchRadix2Fft::new(MATCH_FFT_SIZE)
            .ok_or(MatchDspError::InvalidSampleRate(sample_rate_hz))?;
        let gate = if gate_threshold_dbfs.is_finite() {
            gate_threshold_dbfs.clamp(-120.0, 0.0)
        } else {
            -55.0
        };
        Ok(Self {
            sample_rate_hz,
            gate_threshold_dbfs: gate,
            fft,
        })
    }

    pub fn analyze_stereo(
        &self,
        left: &[f64],
        right: &[f64],
    ) -> Result<ThirdOctaveProfile, MatchDspError> {
        if left.len() != right.len() {
            return Err(MatchDspError::ChannelLengthMismatch {
                left: left.len(),
                right: right.len(),
            });
        }
        if left.is_empty() {
            return Err(MatchDspError::EmptyAudioBuffer);
        }

        let n = self.fft.size();
        let half = n / 2;
        let sr = f64::from(self.sample_rate_hz);
        let df = sr / (n as f64);
        let nyquist = 0.5 * sr;
        let gate_power = 10_f64.powf(self.gate_threshold_dbfs / 10.0);
        let band_edge_factor = 2_f64.powf(1.0 / 6.0);

        let mut band_edges = [(0.0_f64, 0.0_f64); THIRD_OCTAVE_BAND_COUNT];
        for (idx, &fc) in THIRD_OCTAVE_CENTERS_HZ.iter().enumerate() {
            band_edges[idx] = (fc / band_edge_factor, (fc * band_edge_factor).min(nyquist));
        }

        let hann = self.fft.hann_window();
        let window_power_sum: f64 = hann.iter().map(|w| w * w).sum::<f64>().max(1.0);
        let fft_norm = 2.0 / (window_power_sum * (n as f64));

        let mut re_l = vec![0.0_f64; n];
        let mut im_l = vec![0.0_f64; n];
        let mut re_r = vec![0.0_f64; n];
        let mut im_r = vec![0.0_f64; n];

        let mut band_power_acc = [0.0_f64; THIRD_OCTAVE_BAND_COUNT];
        let mut valid_frames = 0_u64;

        let frame_starts: Vec<usize> = if left.len() < n {
            vec![0]
        } else {
            let mut starts = Vec::new();
            let mut pos = 0_usize;
            while pos + n <= left.len() {
                starts.push(pos);
                pos += MATCH_FFT_HOP;
            }
            starts
        };

        for start in frame_starts {
            let avail = (left.len() - start).min(n);
            let mut frame_energy = 0.0_f64;
            for i in 0..avail {
                let sl = sanitize_sample(left[start + i]);
                let sr_s = sanitize_sample(right[start + i]);
                frame_energy += 0.5 * (sl * sl + sr_s * sr_s);
                let w = hann[i];
                re_l[i] = sl * w;
                im_l[i] = 0.0;
                re_r[i] = sr_s * w;
                im_r[i] = 0.0;
            }
            for i in avail..n {
                re_l[i] = 0.0;
                im_l[i] = 0.0;
                re_r[i] = 0.0;
                im_r[i] = 0.0;
            }

            let mean_power = frame_energy / (avail.max(1) as f64);
            if mean_power <= gate_power {
                continue;
            }

            self.fft.forward(&mut re_l, &mut im_l);
            self.fft.forward(&mut re_r, &mut im_r);

            for (b, &(f_lo, f_hi)) in band_edges.iter().enumerate() {
                if f_hi <= f_lo {
                    continue;
                }
                let k_start = ((f_lo / df - 0.5).floor().max(1.0) as usize).min(half);
                let k_end = ((f_hi / df + 0.5).ceil().min(half as f64) as usize).min(half);
                let mut band_p = 0.0_f64;
                for k in k_start..=k_end {
                    let bin_lo = ((k as f64) - 0.5) * df;
                    let bin_hi = ((k as f64) + 0.5) * df;
                    let overlap = (bin_hi.min(f_hi) - bin_lo.max(f_lo)).max(0.0) / df;
                    if overlap <= 0.0 {
                        continue;
                    }
                    let pl = re_l[k] * re_l[k] + im_l[k] * im_l[k];
                    let pr = re_r[k] * re_r[k] + im_r[k] * im_r[k];
                    let avg_bin_p = 0.5 * (pl + pr) * fft_norm;
                    band_p += avg_bin_p * overlap;
                }
                band_power_acc[b] += band_p;
            }
            valid_frames += 1;
        }

        if valid_frames == 0 {
            return Err(MatchDspError::SignalBelowGateThreshold);
        }

        let inv_frames = 1.0 / (valid_frames as f64);
        let mut band_db = [-120.0_f64; THIRD_OCTAVE_BAND_COUNT];
        for (idx, slot) in band_db.iter_mut().enumerate() {
            let p = (band_power_acc[idx] * inv_frames).max(POWER_FLOOR);
            *slot = 10.0 * p.log10();
        }

        let spectral_tilt_db_per_oct = compute_spectral_tilt(&band_db, sr);
        Ok(ThirdOctaveProfile {
            band_db,
            spectral_tilt_db_per_oct,
            valid_frame_count: valid_frames,
        })
    }
}

pub fn compute_spectrum_delta(
    current: &ThirdOctaveProfile,
    reference: &ThirdOctaveProfile,
    max_boost_cut_db: f64,
    smoothing_passes: usize,
) -> SpectrumDeltaCurve {
    let mut valid_diffs = [0.0_f64; THIRD_OCTAVE_BAND_COUNT];
    let mut valid_count = 0_usize;
    for i in 0..THIRD_OCTAVE_BAND_COUNT {
        if current.band_db[i] > ACTIVE_BAND_FLOOR_DB && reference.band_db[i] > ACTIVE_BAND_FLOOR_DB
        {
            valid_diffs[valid_count] = reference.band_db[i] - current.band_db[i];
            valid_count += 1;
        }
    }
    let loudness_offset_db = if valid_count > 0 {
        let active = &mut valid_diffs[..valid_count];
        active.sort_by(|a, b| a.total_cmp(b));
        active[valid_count / 2]
    } else {
        0.0
    };

    let mut raw_delta_db = [0.0_f64; THIRD_OCTAVE_BAND_COUNT];
    for i in 0..THIRD_OCTAVE_BAND_COUNT {
        raw_delta_db[i] = reference.band_db[i] - current.band_db[i] - loudness_offset_db;
    }

    let clamp_limit = if max_boost_cut_db.is_finite() {
        max_boost_cut_db.abs().clamp(0.5, 24.0)
    } else {
        6.0
    };

    let mut smoothed = raw_delta_db;
    let passes = smoothing_passes.min(8);
    for _ in 0..passes {
        let prev = smoothed;
        smoothed[0] = 0.8 * prev[0] + 0.2 * prev[1];
        for i in 1..(THIRD_OCTAVE_BAND_COUNT - 1) {
            smoothed[i] = 0.2 * prev[i - 1] + 0.6 * prev[i] + 0.2 * prev[i + 1];
        }
        let last = THIRD_OCTAVE_BAND_COUNT - 1;
        smoothed[last] = 0.2 * prev[last - 1] + 0.8 * prev[last];
    }

    for slot in &mut smoothed {
        *slot = slot.clamp(-clamp_limit, clamp_limit);
    }

    SpectrumDeltaCurve {
        raw_delta_db,
        smoothed_delta_db: smoothed,
        loudness_offset_db,
    }
}

fn compute_spectral_tilt(band_db: &[f64; THIRD_OCTAVE_BAND_COUNT], sample_rate_hz: f64) -> f64 {
    let max_freq = 0.45 * sample_rate_hz;
    let mut count = 0.0_f64;
    let mut sum_x = 0.0_f64;
    let mut sum_y = 0.0_f64;
    let mut sum_xx = 0.0_f64;
    let mut sum_xy = 0.0_f64;
    for (idx, &fc) in THIRD_OCTAVE_CENTERS_HZ.iter().enumerate() {
        if fc > max_freq {
            continue;
        }
        let x = (fc / 1000.0).log2();
        let y = band_db[idx];
        count += 1.0;
        sum_x += x;
        sum_y += y;
        sum_xx += x * x;
        sum_xy += x * y;
    }
    let denom = count * sum_xx - sum_x * sum_x;
    if denom.abs() <= 1e-12 {
        0.0
    } else {
        (count * sum_xy - sum_x * sum_y) / denom
    }
}

#[inline]
fn sanitize_sample(sample: f64) -> f64 {
    if sample.is_finite() { sample } else { 0.0 }
}
