use crate::vocal_clean_dsp::clean_engine::SegmentGainInstruction;
use crate::vocal_clean_dsp::de_breath::{
    clamp_segment_gain_db, db_to_linear, linear_to_dbfs, sanitize_sample,
};
use crate::vocal_clean_dsp::de_ess::{DEFAULT_DE_ESS_CROSSOVER_HZ, Lr4Crossover};
use thiserror::Error;

pub const DEFAULT_CLASSIFIER_FRAME_SIZE: usize = 512;
pub const DEFAULT_CLASSIFIER_HOP_SIZE: usize = 128;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum VocalCleanError {
    #[error("invalid sample rate: {0} Hz")]
    InvalidSampleRate(u32),
    #[error("invalid frame size: {0}")]
    InvalidFrameSize(usize),
    #[error("invalid hop size: {0} for frame size {1}")]
    InvalidHopSize(usize, usize),
    #[error("invalid high-frequency crossover: {0} Hz for sample rate {1} Hz")]
    InvalidCrossoverFrequency(u32, u32),
    #[error("invalid pitch lag range: {0} Hz .. {1} Hz")]
    InvalidPitchRange(u32, u32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DetectedVocalClass {
    Vowel,
    Breath,
    Sibilance,
    UnvoicedOther,
    Silence,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DetectedVocalSegment {
    pub class: DetectedVocalClass,
    pub start_frame: u64,
    pub end_frame: u64,
    pub mean_zcr: f32,
    pub mean_hf_ratio: f32,
    pub mean_hnr_db: f32,
    pub peak_dbfs: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VocalCleanDetectConfig {
    pub frame_size: usize,
    pub hop_size: usize,
    pub hf_crossover_hz: f32,
    pub min_f0_hz: f32,
    pub max_f0_hz: f32,
    pub silence_threshold_dbfs: f32,
    pub breath_max_dbfs: f32,
    pub vowel_hnr_enter_db: f32,
    pub vowel_hnr_exit_db: f32,
    pub vowel_hf_max: f32,
    pub sibilance_hf_enter: f32,
    pub sibilance_hf_exit: f32,
    pub sibilance_zcr_enter: f32,
    pub sibilance_zcr_exit: f32,
    pub sibilance_hnr_max_db: f32,
    pub breath_hnr_max_db: f32,
    pub breath_hf_min: f32,
    pub breath_hf_max: f32,
    pub breath_zcr_min: f32,
    pub breath_zcr_max: f32,
    pub min_sibilance_ms: f32,
    pub min_breath_ms: f32,
    pub min_vowel_ms: f32,
}

impl Default for VocalCleanDetectConfig {
    fn default() -> Self {
        Self {
            frame_size: DEFAULT_CLASSIFIER_FRAME_SIZE,
            hop_size: DEFAULT_CLASSIFIER_HOP_SIZE,
            hf_crossover_hz: DEFAULT_DE_ESS_CROSSOVER_HZ,
            min_f0_hz: 70.0,
            max_f0_hz: 600.0,
            silence_threshold_dbfs: -55.0,
            breath_max_dbfs: -18.0,
            vowel_hnr_enter_db: 6.0,
            vowel_hnr_exit_db: 4.5,
            vowel_hf_max: 0.35,
            sibilance_hf_enter: 0.45,
            sibilance_hf_exit: 0.36,
            sibilance_zcr_enter: 0.22,
            sibilance_zcr_exit: 0.17,
            sibilance_hnr_max_db: 4.0,
            breath_hnr_max_db: 3.0,
            breath_hf_min: 0.08,
            breath_hf_max: 0.42,
            breath_zcr_min: 0.06,
            breath_zcr_max: 0.22,
            min_sibilance_ms: 15.0,
            min_breath_ms: 40.0,
            min_vowel_ms: 25.0,
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct FrameObservation {
    start_frame: u64,
    end_frame: u64,
    class: DetectedVocalClass,
    zcr: f32,
    hf_ratio: f32,
    hnr_db: f32,
    peak_linear: f32,
}

#[derive(Debug, Clone)]
pub struct VocalCleanAnalyzer {
    sample_rate: u32,
    config: VocalCleanDetectConfig,
    hf_filter: Lr4Crossover,
    hf_scratch: Vec<f32>,
    clean_scratch: Vec<f32>,
}

impl VocalCleanAnalyzer {
    pub fn new(sample_rate: u32, config: VocalCleanDetectConfig) -> Result<Self, VocalCleanError> {
        if !(8_000..=384_000).contains(&sample_rate) {
            return Err(VocalCleanError::InvalidSampleRate(sample_rate));
        }
        if config.frame_size < 64 || config.frame_size > 8_192 {
            return Err(VocalCleanError::InvalidFrameSize(config.frame_size));
        }
        if config.hop_size == 0 || config.hop_size > config.frame_size {
            return Err(VocalCleanError::InvalidHopSize(
                config.hop_size,
                config.frame_size,
            ));
        }
        if !config.hf_crossover_hz.is_finite()
            || config.hf_crossover_hz <= 200.0
            || config.hf_crossover_hz >= (sample_rate as f32) * 0.45
        {
            return Err(VocalCleanError::InvalidCrossoverFrequency(
                config.hf_crossover_hz.max(0.0) as u32,
                sample_rate,
            ));
        }
        if !config.min_f0_hz.is_finite()
            || !config.max_f0_hz.is_finite()
            || config.min_f0_hz < 30.0
            || config.max_f0_hz <= config.min_f0_hz
        {
            return Err(VocalCleanError::InvalidPitchRange(
                config.min_f0_hz.max(0.0) as u32,
                config.max_f0_hz.max(0.0) as u32,
            ));
        }
        Ok(Self {
            sample_rate,
            config,
            hf_filter: Lr4Crossover::new(sample_rate, config.hf_crossover_hz),
            hf_scratch: Vec::new(),
            clean_scratch: Vec::new(),
        })
    }

    pub const fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    pub const fn config(&self) -> VocalCleanDetectConfig {
        self.config
    }

    pub fn analyze(&mut self, mono: &[f32]) -> Vec<DetectedVocalSegment> {
        if mono.is_empty() {
            return Vec::new();
        }
        let total_len = mono.len();
        self.clean_scratch.clear();
        self.clean_scratch.reserve(total_len);
        self.hf_scratch.clear();
        self.hf_scratch.reserve(total_len);
        self.hf_filter.reset();

        for &sample in mono {
            let clean = sanitize_sample(sample);
            self.clean_scratch.push(clean);
            let hf = self.hf_filter.highpass(f64::from(clean)) as f32;
            self.hf_scratch.push(hf);
        }

        let hop = self.config.hop_size;
        let frame_size = self.config.frame_size;
        let min_lag = ((self.sample_rate as f32) / self.config.max_f0_hz)
            .floor()
            .max(4.0) as usize;
        let max_lag = ((self.sample_rate as f32) / self.config.min_f0_hz)
            .ceil()
            .max((min_lag + 1) as f32) as usize;

        let mut observations = Vec::with_capacity(total_len.div_ceil(hop));
        let mut prev_class = DetectedVocalClass::Silence;
        let mut pos = 0_usize;

        while pos < total_len {
            let hop_end = (pos + hop).min(total_len);
            let win_end = (pos + frame_size).min(total_len);
            let win_start = win_end.saturating_sub(frame_size);
            let frame_slice = &self.clean_scratch[win_start..win_end];
            let hf_slice = &self.hf_scratch[win_start..win_end];

            let zcr = compute_zcr(frame_slice);
            let (full_energy, peak_linear) = compute_energy_and_peak(frame_slice);
            let (hf_energy, _) = compute_energy_and_peak(hf_slice);
            let rms_linear = if frame_slice.is_empty() {
                0.0
            } else {
                (full_energy / (frame_slice.len() as f64)).sqrt() as f32
            };
            let rms_dbfs = linear_to_dbfs(rms_linear);
            let hf_ratio = if full_energy <= 1e-18 {
                0.0
            } else {
                (hf_energy / (full_energy + 1e-18)).clamp(0.0, 1.0) as f32
            };
            let hnr_db = if rms_dbfs < self.config.silence_threshold_dbfs - 3.0 {
                -30.0
            } else {
                compute_autocorr_hnr_db(&self.clean_scratch, win_start, win_end, min_lag, max_lag)
            };

            let class = self.classify_frame(prev_class, rms_dbfs, zcr, hf_ratio, hnr_db);
            prev_class = class;
            observations.push(FrameObservation {
                start_frame: pos as u64,
                end_frame: hop_end as u64,
                class,
                zcr,
                hf_ratio,
                hnr_db,
                peak_linear,
            });
            pos = hop_end;
        }

        let mut segments = aggregate_observations(&observations);
        self.apply_min_duration_filter(&mut segments);
        merge_adjacent_segments(&mut segments);
        segments
    }

    pub fn build_default_instructions(
        &self,
        segments: &[DetectedVocalSegment],
        breath_gain_db: f32,
        sibilance_gain_db: f32,
        sibilance_split_band_only: bool,
    ) -> Vec<SegmentGainInstruction> {
        let breath_linear = db_to_linear(clamp_segment_gain_db(breath_gain_db));
        let sib_linear = db_to_linear(clamp_segment_gain_db(sibilance_gain_db));
        let mut out = Vec::new();
        for seg in segments {
            match seg.class {
                DetectedVocalClass::Breath => out.push(SegmentGainInstruction {
                    start_frame: seg.start_frame,
                    end_frame: seg.end_frame,
                    class: seg.class,
                    gain_linear: breath_linear,
                    split_band_only: false,
                }),
                DetectedVocalClass::Sibilance => out.push(SegmentGainInstruction {
                    start_frame: seg.start_frame,
                    end_frame: seg.end_frame,
                    class: seg.class,
                    gain_linear: sib_linear,
                    split_band_only: sibilance_split_band_only,
                }),
                DetectedVocalClass::Vowel
                | DetectedVocalClass::UnvoicedOther
                | DetectedVocalClass::Silence => {}
            }
        }
        out
    }

    fn classify_frame(
        &self,
        prev_class: DetectedVocalClass,
        rms_dbfs: f32,
        zcr: f32,
        hf_ratio: f32,
        hnr_db: f32,
    ) -> DetectedVocalClass {
        let silence_thresh = if prev_class == DetectedVocalClass::Silence {
            self.config.silence_threshold_dbfs
        } else {
            self.config.silence_threshold_dbfs - 2.0
        };
        if rms_dbfs < silence_thresh {
            return DetectedVocalClass::Silence;
        }

        let is_sibilance = if prev_class == DetectedVocalClass::Sibilance {
            hf_ratio >= self.config.sibilance_hf_exit
                && zcr >= self.config.sibilance_zcr_exit
                && hnr_db < self.config.sibilance_hnr_max_db + 1.0
        } else {
            hf_ratio >= self.config.sibilance_hf_enter
                && zcr >= self.config.sibilance_zcr_enter
                && hnr_db < self.config.sibilance_hnr_max_db
        };
        if is_sibilance {
            return DetectedVocalClass::Sibilance;
        }

        let is_vowel = if prev_class == DetectedVocalClass::Vowel {
            hnr_db >= self.config.vowel_hnr_exit_db && hf_ratio < self.config.vowel_hf_max + 0.05
        } else {
            hnr_db >= self.config.vowel_hnr_enter_db && hf_ratio < self.config.vowel_hf_max
        };
        if is_vowel {
            return DetectedVocalClass::Vowel;
        }

        let is_breath = if prev_class == DetectedVocalClass::Breath {
            rms_dbfs >= self.config.silence_threshold_dbfs - 2.0
                && rms_dbfs <= self.config.breath_max_dbfs + 2.0
                && hnr_db < self.config.breath_hnr_max_db + 1.0
                && hf_ratio >= (self.config.breath_hf_min - 0.02).max(0.0)
                && hf_ratio < self.config.breath_hf_max + 0.03
                && zcr >= (self.config.breath_zcr_min - 0.01).max(0.0)
                && zcr < self.config.breath_zcr_max + 0.02
        } else {
            rms_dbfs >= self.config.silence_threshold_dbfs
                && rms_dbfs <= self.config.breath_max_dbfs
                && hnr_db < self.config.breath_hnr_max_db
                && hf_ratio >= self.config.breath_hf_min
                && hf_ratio < self.config.breath_hf_max
                && zcr >= self.config.breath_zcr_min
                && zcr < self.config.breath_zcr_max
        };
        if is_breath {
            return DetectedVocalClass::Breath;
        }

        DetectedVocalClass::UnvoicedOther
    }

    fn apply_min_duration_filter(&self, segments: &mut [DetectedVocalSegment]) {
        let min_sib_frames = ((f64::from(self.sample_rate)
            * f64::from(self.config.min_sibilance_ms)
            * 0.001)
            .round() as u64)
            .max(1);
        let min_breath_frames =
            ((f64::from(self.sample_rate) * f64::from(self.config.min_breath_ms) * 0.001).round()
                as u64)
                .max(1);
        let min_vowel_frames =
            ((f64::from(self.sample_rate) * f64::from(self.config.min_vowel_ms) * 0.001).round()
                as u64)
                .max(1);

        let len = segments.len();
        for idx in 0..len {
            let dur = segments[idx]
                .end_frame
                .saturating_sub(segments[idx].start_frame);
            let too_short = match segments[idx].class {
                DetectedVocalClass::Sibilance => dur < min_sib_frames,
                DetectedVocalClass::Breath => dur < min_breath_frames,
                DetectedVocalClass::Vowel => dur < min_vowel_frames,
                DetectedVocalClass::UnvoicedOther | DetectedVocalClass::Silence => false,
            };
            if too_short {
                let replacement = if idx > 0 {
                    segments[idx - 1].class
                } else if idx + 1 < len {
                    segments[idx + 1].class
                } else {
                    DetectedVocalClass::UnvoicedOther
                };
                segments[idx].class = replacement;
            }
        }
    }
}

fn compute_zcr(samples: &[f32]) -> f32 {
    if samples.len() < 2 {
        return 0.0;
    }
    let mut crossings = 0_u32;
    let mut prev_pos = samples[0] >= 0.0;
    for &s in &samples[1..] {
        let cur_pos = s >= 0.0;
        if cur_pos != prev_pos {
            crossings += 1;
        }
        prev_pos = cur_pos;
    }
    (crossings as f32) / ((samples.len() - 1) as f32)
}

fn compute_energy_and_peak(samples: &[f32]) -> (f64, f32) {
    let mut energy = 0.0_f64;
    let mut peak = 0.0_f32;
    for &s in samples {
        let v = f64::from(s);
        energy += v * v;
        let a = s.abs();
        if a > peak {
            peak = a;
        }
    }
    (energy, peak)
}

fn compute_autocorr_hnr_db(
    signal: &[f32],
    win_start: usize,
    win_end: usize,
    min_lag: usize,
    max_lag: usize,
) -> f32 {
    let win_len = win_end.saturating_sub(win_start);
    if win_len < 32 {
        return -30.0;
    }
    let mut energy0 = 0.0_f64;
    for &s in &signal[win_start..win_end] {
        let v = f64::from(s);
        energy0 += v * v;
    }
    if energy0 <= 1e-18 {
        return -30.0;
    }

    let mut max_rho = 0.0_f64;
    let sig_len = signal.len();
    for lag in min_lag..=max_lag {
        let (a_start, b_start, n) = if win_end + lag <= sig_len {
            (win_start, win_start + lag, win_len)
        } else if win_start >= lag {
            (win_start - lag, win_start, win_len)
        } else if lag < win_len && win_len - lag >= 32 {
            (win_start, win_start + lag, win_len - lag)
        } else {
            continue;
        };

        let mut dot = 0.0_f64;
        let mut ea = 0.0_f64;
        let mut eb = 0.0_f64;
        let slice_a = &signal[a_start..a_start + n];
        let slice_b = &signal[b_start..b_start + n];
        for i in 0..n {
            let va = f64::from(slice_a[i]);
            let vb = f64::from(slice_b[i]);
            dot += va * vb;
            ea += va * va;
            eb += vb * vb;
        }
        let denom = (ea * eb).sqrt() + 1e-18;
        let rho = (dot / denom).clamp(0.0, 0.999_999);
        if rho > max_rho {
            max_rho = rho;
        }
    }

    let clamped = max_rho.clamp(0.001, 0.999_999);
    (10.0 * (clamped / (1.0 - clamped + 1e-12)).log10()) as f32
}

fn aggregate_observations(observations: &[FrameObservation]) -> Vec<DetectedVocalSegment> {
    if observations.is_empty() {
        return Vec::new();
    }
    let mut segments = Vec::new();
    let mut cur_class = observations[0].class;
    let mut cur_start = observations[0].start_frame;
    let mut cur_end = observations[0].end_frame;
    let mut sum_zcr = 0.0_f64;
    let mut sum_hf = 0.0_f64;
    let mut sum_hnr = 0.0_f64;
    let mut weight_sum = 0.0_f64;
    let mut peak_linear = 0.0_f32;

    for obs in observations {
        if obs.class != cur_class {
            let inv_w = if weight_sum > 0.0 {
                1.0 / weight_sum
            } else {
                0.0
            };
            segments.push(DetectedVocalSegment {
                class: cur_class,
                start_frame: cur_start,
                end_frame: cur_end,
                mean_zcr: (sum_zcr * inv_w) as f32,
                mean_hf_ratio: (sum_hf * inv_w) as f32,
                mean_hnr_db: (sum_hnr * inv_w) as f32,
                peak_dbfs: linear_to_dbfs(peak_linear),
            });
            cur_class = obs.class;
            cur_start = obs.start_frame;
            sum_zcr = 0.0;
            sum_hf = 0.0;
            sum_hnr = 0.0;
            weight_sum = 0.0;
            peak_linear = 0.0;
        }
        let w = obs.end_frame.saturating_sub(obs.start_frame).max(1) as f64;
        cur_end = obs.end_frame;
        sum_zcr += f64::from(obs.zcr) * w;
        sum_hf += f64::from(obs.hf_ratio) * w;
        sum_hnr += f64::from(obs.hnr_db) * w;
        weight_sum += w;
        if obs.peak_linear > peak_linear {
            peak_linear = obs.peak_linear;
        }
    }

    let inv_w = if weight_sum > 0.0 {
        1.0 / weight_sum
    } else {
        0.0
    };
    segments.push(DetectedVocalSegment {
        class: cur_class,
        start_frame: cur_start,
        end_frame: cur_end,
        mean_zcr: (sum_zcr * inv_w) as f32,
        mean_hf_ratio: (sum_hf * inv_w) as f32,
        mean_hnr_db: (sum_hnr * inv_w) as f32,
        peak_dbfs: linear_to_dbfs(peak_linear),
    });
    segments
}

fn merge_adjacent_segments(segments: &mut Vec<DetectedVocalSegment>) {
    if segments.len() < 2 {
        return;
    }
    let mut write_idx = 0_usize;
    for read_idx in 1..segments.len() {
        let next = segments[read_idx];
        if segments[write_idx].class == next.class
            && segments[write_idx].end_frame == next.start_frame
        {
            let w1 = segments[write_idx]
                .end_frame
                .saturating_sub(segments[write_idx].start_frame)
                .max(1) as f64;
            let w2 = next.end_frame.saturating_sub(next.start_frame).max(1) as f64;
            let inv_total = 1.0 / (w1 + w2);
            segments[write_idx].end_frame = next.end_frame;
            segments[write_idx].mean_zcr = ((f64::from(segments[write_idx].mean_zcr) * w1
                + f64::from(next.mean_zcr) * w2)
                * inv_total) as f32;
            segments[write_idx].mean_hf_ratio = ((f64::from(segments[write_idx].mean_hf_ratio)
                * w1
                + f64::from(next.mean_hf_ratio) * w2)
                * inv_total) as f32;
            segments[write_idx].mean_hnr_db = ((f64::from(segments[write_idx].mean_hnr_db) * w1
                + f64::from(next.mean_hnr_db) * w2)
                * inv_total) as f32;
            if next.peak_dbfs > segments[write_idx].peak_dbfs {
                segments[write_idx].peak_dbfs = next.peak_dbfs;
            }
        } else {
            write_idx += 1;
            segments[write_idx] = next;
        }
    }
    segments.truncate(write_idx + 1);
}
