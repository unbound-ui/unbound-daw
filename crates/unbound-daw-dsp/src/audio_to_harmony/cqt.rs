use core::f64::consts::PI;
use serde::{Deserialize, Serialize};

use super::{HarmonyAnalysisError, sanitize_f64};

pub const CQT_MIN_MIDI: u8 = 36;
pub const CQT_MAX_MIDI: u8 = 95;
pub const CQT_SEMITONE_COUNT: usize = 60;
pub const CQT_OCTAVE_COUNT: usize = 5;
pub const CQT_DEFAULT_BINS_PER_SEMITONE: usize = 3;
pub const SUPPORTED_SAMPLE_RATES: [u32; 4] = [44_100, 48_000, 88_200, 96_000];
const DECIMATION_FIR_HALF_LEN: usize = 11;
const DECIMATION_FIR_LEN: usize = DECIMATION_FIR_HALF_LEN * 2 + 1;
const MIN_RMS_LINEAR: f64 = 1.0e-12;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CqtConfig {
    pub sample_rate_hz: u32,
    pub hop_size: usize,
    pub bins_per_semitone: usize,
    pub reference_a4_hz: f64,
}

impl CqtConfig {
    pub fn for_sample_rate(sample_rate_hz: u32) -> Result<Self, HarmonyAnalysisError> {
        let hop_size = if sample_rate_hz >= 88_200 { 4096 } else { 2048 };
        let cfg = Self {
            sample_rate_hz,
            hop_size,
            bins_per_semitone: CQT_DEFAULT_BINS_PER_SEMITONE,
            reference_a4_hz: 440.0,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn validate(&self) -> Result<(), HarmonyAnalysisError> {
        if !SUPPORTED_SAMPLE_RATES.contains(&self.sample_rate_hz) {
            return Err(HarmonyAnalysisError::UnsupportedSampleRate(
                self.sample_rate_hz,
            ));
        }
        if self.hop_size < 64 || self.hop_size > 32_768 {
            return Err(HarmonyAnalysisError::InvalidHopSize(self.hop_size));
        }
        if self.bins_per_semitone != 1 && self.bins_per_semitone != 3 {
            return Err(HarmonyAnalysisError::InvalidBinsPerSemitone(
                self.bins_per_semitone,
            ));
        }
        if !self.reference_a4_hz.is_finite()
            || self.reference_a4_hz < 400.0
            || self.reference_a4_hz > 480.0
        {
            return Err(HarmonyAnalysisError::InvalidReferenceFrequency(
                self.reference_a4_hz,
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CqtFrame {
    pub center_sample: usize,
    pub magnitudes: Vec<f64>,
    pub rms_dbfs: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CqtSpectrogram {
    pub sample_rate_hz: u32,
    pub hop_size: usize,
    pub min_midi: u8,
    pub max_midi: u8,
    pub bins_per_semitone: usize,
    pub frames: Vec<CqtFrame>,
}

impl CqtSpectrogram {
    pub fn total_bins(&self) -> usize {
        CQT_SEMITONE_COUNT * self.bins_per_semitone
    }

    pub fn bin_frequency_hz(&self, bin_index: usize, reference_a4_hz: f64) -> f64 {
        let semitone_offset = if self.bins_per_semitone == 3 {
            (bin_index as f64 - 1.0) / 3.0
        } else {
            bin_index as f64
        };
        let midi = f64::from(self.min_midi) + semitone_offset;
        reference_a4_hz * 2.0_f64.powf((midi - 69.0) / 12.0)
    }
}

#[derive(Debug, Clone)]
struct OctaveKernel {
    cos_weights: Vec<f64>,
    sin_weights: Vec<f64>,
    half_len: usize,
}

#[derive(Debug, Clone)]
pub struct CqtKernelPlan {
    config: CqtConfig,
    base_decimation_stages: usize,
    top_octave_kernels: Vec<OctaveKernel>,
    decimation_fir: [f64; DECIMATION_FIR_LEN],
}

impl CqtKernelPlan {
    pub fn new(config: CqtConfig) -> Result<Self, HarmonyAnalysisError> {
        config.validate()?;
        let base_decimation_stages: usize = if config.sample_rate_hz >= 88_200 {
            3
        } else {
            2
        };
        let base_decimation = 1usize << base_decimation_stages;
        let top_octave_rate = f64::from(config.sample_rate_hz) / (base_decimation as f64);
        let q_factor = 2.0 / (2.0_f64.powf(1.0 / 12.0) - 1.0);
        let top_octave_min_midi = f64::from(CQT_MIN_MIDI) + 12.0 * ((CQT_OCTAVE_COUNT - 1) as f64);
        let bins_per_octave = 12 * config.bins_per_semitone;
        let mut top_octave_kernels = Vec::with_capacity(bins_per_octave);

        for bin in 0..bins_per_octave {
            let sub_offset = if config.bins_per_semitone == 3 {
                (bin as f64 - 1.0) / 3.0
            } else {
                bin as f64
            };
            let midi = top_octave_min_midi + sub_offset;
            let freq_hz = config.reference_a4_hz * 2.0_f64.powf((midi - 69.0) / 12.0);
            let raw_len = (q_factor * top_octave_rate / freq_hz).round().max(16.0) as usize;
            let win_len = if raw_len.is_multiple_of(2) {
                raw_len + 1
            } else {
                raw_len
            };
            let half_len = win_len / 2;
            let omega = 2.0 * PI * freq_hz / top_octave_rate;
            let mut cos_weights = Vec::with_capacity(win_len);
            let mut sin_weights = Vec::with_capacity(win_len);
            let mut window_sum = 0.0_f64;

            for n in 0..win_len {
                let w = 0.5 * (1.0 - (2.0 * PI * (n as f64) / ((win_len - 1) as f64)).cos());
                window_sum += w;
                let phase = omega * ((n as isize - half_len as isize) as f64);
                cos_weights.push(w * phase.cos());
                sin_weights.push(w * phase.sin());
            }

            let norm = if window_sum > 0.0 {
                2.0 / window_sum
            } else {
                1.0
            };
            for c in &mut cos_weights {
                *c *= norm;
            }
            for s in &mut sin_weights {
                *s *= norm;
            }

            top_octave_kernels.push(OctaveKernel {
                cos_weights,
                sin_weights,
                half_len,
            });
        }

        let decimation_fir = build_halfband_fir();
        Ok(Self {
            config,
            base_decimation_stages,
            top_octave_kernels,
            decimation_fir,
        })
    }

    pub fn config(&self) -> &CqtConfig {
        &self.config
    }

    pub fn analyze_interleaved_stereo(
        &self,
        samples: &[f32],
    ) -> Result<CqtSpectrogram, HarmonyAnalysisError> {
        if samples.is_empty() {
            return Err(HarmonyAnalysisError::EmptyAudio);
        }
        if !samples.len().is_multiple_of(2) {
            return Err(HarmonyAnalysisError::OddStereoLength(samples.len()));
        }
        let frame_count = samples.len() / 2;
        let mut mono = Vec::with_capacity(frame_count);
        for pair in samples.as_chunks::<2>().0 {
            let left = sanitize_f64(f64::from(pair[0]), 0.0);
            let right = sanitize_f64(f64::from(pair[1]), 0.0);
            mono.push(((left + right) * 0.5) as f32);
        }
        self.analyze_mono(&mono)
    }

    pub fn analyze_mono(&self, samples: &[f32]) -> Result<CqtSpectrogram, HarmonyAnalysisError> {
        if samples.is_empty() {
            return Err(HarmonyAnalysisError::EmptyAudio);
        }

        let clean_mono: Vec<f64> = samples
            .iter()
            .map(|&s| sanitize_f64(f64::from(s), 0.0))
            .collect();

        let total_stages = self.base_decimation_stages + (CQT_OCTAVE_COUNT - 1);
        let mut pyramid: Vec<Vec<f64>> = Vec::with_capacity(total_stages + 1);
        pyramid.push(clean_mono);
        for _ in 0..total_stages {
            let prev = &pyramid[pyramid.len() - 1];
            pyramid.push(decimate_by_two(prev, &self.decimation_fir));
        }

        let total_samples = samples.len();
        let hop = self.config.hop_size;
        let frame_count = total_samples.div_ceil(hop).max(1);
        let bins_per_octave = 12 * self.config.bins_per_semitone;
        let total_bins = CQT_SEMITONE_COUNT * self.config.bins_per_semitone;
        let rms_half_win = hop / 2;
        let mut frames = Vec::with_capacity(frame_count);

        for frame_idx in 0..frame_count {
            let center_sample = (frame_idx * hop + hop / 2).min(total_samples.saturating_sub(1));
            let rms_start = center_sample.saturating_sub(rms_half_win);
            let rms_end = (center_sample + rms_half_win).min(total_samples);
            let rms_dbfs = compute_rms_dbfs(&pyramid[0][rms_start..rms_end]);
            let mut magnitudes = vec![0.0_f64; total_bins];

            for octave in 0..CQT_OCTAVE_COUNT {
                let stage_idx = self.base_decimation_stages + (CQT_OCTAVE_COUNT - 1 - octave);
                let decimation_factor = 1usize << stage_idx;
                let stage_buf = &pyramid[stage_idx];
                if stage_buf.is_empty() {
                    continue;
                }
                let center_idx =
                    (center_sample / decimation_factor).min(stage_buf.len().saturating_sub(1));
                let octave_bin_offset = octave * bins_per_octave;

                for (local_bin, kernel) in self.top_octave_kernels.iter().enumerate() {
                    let mag = correlate_kernel(stage_buf, center_idx, kernel);
                    magnitudes[octave_bin_offset + local_bin] = mag;
                }
            }

            frames.push(CqtFrame {
                center_sample,
                magnitudes,
                rms_dbfs,
            });
        }

        Ok(CqtSpectrogram {
            sample_rate_hz: self.config.sample_rate_hz,
            hop_size: self.config.hop_size,
            min_midi: CQT_MIN_MIDI,
            max_midi: CQT_MAX_MIDI,
            bins_per_semitone: self.config.bins_per_semitone,
            frames,
        })
    }
}

fn build_halfband_fir() -> [f64; DECIMATION_FIR_LEN] {
    let mut coeffs = [0.0_f64; DECIMATION_FIR_LEN];
    let cutoff = 0.18_f64;
    let mut sum = 0.0_f64;
    let denom = (DECIMATION_FIR_LEN - 1) as f64;
    for (idx, slot) in coeffs.iter_mut().enumerate() {
        let m = idx as isize - DECIMATION_FIR_HALF_LEN as isize;
        let sinc = if m == 0 {
            2.0 * cutoff
        } else {
            let x = PI * (m as f64);
            (2.0 * cutoff * x).sin() / x
        };
        let phase = 2.0 * PI * (idx as f64) / denom;
        let win = 0.42 - 0.5 * phase.cos() + 0.08 * (2.0 * phase).cos();
        let val = sinc * win;
        *slot = val;
        sum += val;
    }
    if sum > 0.0 {
        for slot in &mut coeffs {
            *slot /= sum;
        }
    }
    coeffs
}

fn decimate_by_two(input: &[f64], fir: &[f64; DECIMATION_FIR_LEN]) -> Vec<f64> {
    if input.is_empty() {
        return Vec::new();
    }
    let out_len = input.len().div_ceil(2);
    let mut output = Vec::with_capacity(out_len);
    let in_len = input.len() as isize;

    for out_idx in 0..out_len {
        let center = (out_idx * 2) as isize;
        let mut acc = 0.0_f64;
        for (tap_idx, &coeff) in fir.iter().enumerate() {
            let src = center + (tap_idx as isize - DECIMATION_FIR_HALF_LEN as isize);
            if src >= 0 && src < in_len {
                acc += input[src as usize] * coeff;
            }
        }
        output.push(acc);
    }
    output
}

fn correlate_kernel(signal: &[f64], center_idx: usize, kernel: &OctaveKernel) -> f64 {
    let win_len = kernel.cos_weights.len();
    let sig_len = signal.len() as isize;
    let start = center_idx as isize - kernel.half_len as isize;
    let mut re = 0.0_f64;
    let mut im = 0.0_f64;

    let first_n = if start < 0 { (-start) as usize } else { 0usize };
    let end_limit = (sig_len - start).max(0) as usize;
    let last_n = win_len.min(end_limit);

    if first_n < last_n {
        let sig_offset = (start + first_n as isize) as usize;
        let sig_slice = &signal[sig_offset..sig_offset + (last_n - first_n)];
        let cos_slice = &kernel.cos_weights[first_n..last_n];
        let sin_slice = &kernel.sin_weights[first_n..last_n];
        for i in 0..sig_slice.len() {
            let sample = sig_slice[i];
            re += sample * cos_slice[i];
            im -= sample * sin_slice[i];
        }
    }

    let mag = re.hypot(im);
    sanitize_f64(mag, 0.0)
}

fn compute_rms_dbfs(slice: &[f64]) -> f64 {
    if slice.is_empty() {
        return -120.0;
    }
    let mut sum_sq = 0.0_f64;
    for &s in slice {
        sum_sq += s * s;
    }
    let rms = (sum_sq / (slice.len() as f64)).sqrt().max(MIN_RMS_LINEAR);
    (20.0 * rms.log10()).clamp(-120.0, 12.0)
}
