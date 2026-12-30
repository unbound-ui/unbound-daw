use super::config::{SilenceDetectorConfig, validate_sample_rate};
use super::error::AutoDuckingDspError;
use super::telemetry::SilenceTrimCandidate;

const VAD_FRAME_HOP_MS: f64 = 10.0;
const ADAPTIVE_NOISE_PERCENTILE: f64 = 0.15;
const ADAPTIVE_NOISE_MARGIN_DB: f64 = 3.0;
const ADAPTIVE_NOISE_MAX_LIFT_DB: f64 = 6.0;
const LINEAR_FLOOR: f64 = 1e-12;

#[derive(Debug, Clone, Copy)]
struct FrameMetrics {
    start_frame: u64,
    end_frame: u64,
    energy_dbfs: f64,
    zcr: f64,
}

#[inline]
fn sanitize(sample: f32) -> f64 {
    if sample.is_finite() {
        f64::from(sample)
    } else {
        0.0
    }
}

fn analyze_frame(samples: &[f32], start_frame: u64) -> FrameMetrics {
    let count = samples.len();
    let end_frame = start_frame + count as u64;
    if count == 0 {
        return FrameMetrics {
            start_frame,
            end_frame,
            energy_dbfs: -240.0,
            zcr: 0.0,
        };
    }

    let mut sum_sq = 0.0_f64;
    let mut crossings = 0_usize;
    let mut prev = sanitize(samples[0]);
    sum_sq += prev * prev;

    for &raw in &samples[1..] {
        let curr = sanitize(raw);
        sum_sq += curr * curr;
        if (prev >= 0.0 && curr < 0.0) || (prev < 0.0 && curr >= 0.0) {
            crossings += 1;
        }
        prev = curr;
    }

    let rms = (sum_sq / count as f64).sqrt();
    let energy_dbfs = 20.0 * rms.max(LINEAR_FLOOR).log10();
    let zcr = if count > 1 {
        crossings as f64 / (count - 1) as f64
    } else {
        0.0
    };

    FrameMetrics {
        start_frame,
        end_frame,
        energy_dbfs,
        zcr,
    }
}

fn estimate_noise_floor_dbfs(frames: &[FrameMetrics]) -> f64 {
    if frames.is_empty() {
        return -240.0;
    }
    let mut energies: Vec<f64> = frames.iter().map(|f| f.energy_dbfs).collect();
    energies.sort_by(|a, b| a.total_cmp(b));
    let idx =
        ((energies.len().saturating_sub(1)) as f64 * ADAPTIVE_NOISE_PERCENTILE).round() as usize;
    energies[idx.min(energies.len() - 1)]
}

#[derive(Debug, Clone, Copy)]
pub struct OfflineSilenceDetector {
    sample_rate_hz: f64,
    config: SilenceDetectorConfig,
}

impl OfflineSilenceDetector {
    pub fn new(
        sample_rate_hz: f64,
        config: SilenceDetectorConfig,
    ) -> Result<Self, AutoDuckingDspError> {
        validate_sample_rate(sample_rate_hz)?;
        config.validate()?;
        Ok(Self {
            sample_rate_hz,
            config,
        })
    }

    pub fn sample_rate_hz(&self) -> f64 {
        self.sample_rate_hz
    }

    pub fn config(&self) -> SilenceDetectorConfig {
        self.config
    }

    pub fn detect(
        &self,
        mono_dialogue: &[f32],
    ) -> Result<Vec<SilenceTrimCandidate>, AutoDuckingDspError> {
        if mono_dialogue.is_empty() {
            return Ok(Vec::new());
        }

        let hop_frames = ((VAD_FRAME_HOP_MS * 0.001 * self.sample_rate_hz).round() as usize).max(1);
        let frame_count = mono_dialogue.len().div_ceil(hop_frames);
        let mut frames = Vec::with_capacity(frame_count);

        let mut offset = 0_usize;
        while offset < mono_dialogue.len() {
            let end = (offset + hop_frames).min(mono_dialogue.len());
            frames.push(analyze_frame(&mono_dialogue[offset..end], offset as u64));
            offset = end;
        }

        let noise_floor_dbfs = estimate_noise_floor_dbfs(&frames);
        let effective_silence_db = self
            .config
            .silence_threshold_dbfs
            .max(noise_floor_dbfs + ADAPTIVE_NOISE_MARGIN_DB)
            .min(self.config.silence_threshold_dbfs + ADAPTIVE_NOISE_MAX_LIFT_DB);
        let speech_reopen_db = effective_silence_db + self.config.reopen_margin_db;

        let is_zcr_speech =
            |zcr: f64| zcr >= self.config.zcr_speech_min && zcr <= self.config.zcr_speech_max;

        let mut in_silence = false;
        let mut run_start_idx: Option<usize> = None;
        let mut candidates = Vec::new();

        for (idx, frame) in frames.iter().enumerate() {
            let strong_speech = frame.energy_dbfs >= speech_reopen_db;
            let zcr_supported_speech =
                frame.energy_dbfs >= effective_silence_db && is_zcr_speech(frame.zcr);
            let clearly_silent = frame.energy_dbfs < effective_silence_db;

            if idx == 0 {
                in_silence = !(strong_speech || zcr_supported_speech);
                if in_silence {
                    run_start_idx = Some(0);
                }
                continue;
            }

            if in_silence {
                if strong_speech || zcr_supported_speech {
                    if let Some(start_idx) = run_start_idx.take() {
                        self.push_candidate_if_valid(&frames[start_idx..idx], &mut candidates);
                    }
                    in_silence = false;
                }
            } else if clearly_silent {
                in_silence = true;
                run_start_idx = Some(idx);
            }
        }

        if in_silence && let Some(start_idx) = run_start_idx {
            self.push_candidate_if_valid(&frames[start_idx..], &mut candidates);
        }

        Ok(candidates)
    }

    fn push_candidate_if_valid(
        &self,
        run_frames: &[FrameMetrics],
        out: &mut Vec<SilenceTrimCandidate>,
    ) {
        let Some(first) = run_frames.first() else {
            return;
        };
        let Some(last) = run_frames.last() else {
            return;
        };

        let start_frame = first.start_frame;
        let end_frame = last.end_frame;
        if end_frame <= start_frame {
            return;
        }

        let duration_ms = ((end_frame - start_frame) as f64 / self.sample_rate_hz) * 1000.0;
        if duration_ms < f64::from(self.config.min_silence_ms) {
            return;
        }

        let keep_frames =
            (f64::from(self.config.keep_pause_ms) * 0.001 * self.sample_rate_hz).round() as u64;
        let pad_lead_frames = keep_frames / 2;
        let pad_tail_frames = keep_frames - pad_lead_frames;

        let trim_start_frame = start_frame.saturating_add(pad_lead_frames);
        let trim_end_frame = end_frame.saturating_sub(pad_tail_frames);
        if trim_end_frame <= trim_start_frame {
            return;
        }

        let saved_ms = (((trim_end_frame - trim_start_frame) as f64 / self.sample_rate_hz) * 1000.0)
            .round() as u64;
        let mean_energy_dbfs =
            run_frames.iter().map(|f| f.energy_dbfs).sum::<f64>() / run_frames.len() as f64;

        out.push(SilenceTrimCandidate {
            start_frame,
            end_frame,
            trim_start_frame,
            trim_end_frame,
            saved_ms,
            mean_energy_dbfs,
        });
    }
}

pub fn detect_silence_candidates_offline(
    sample_rate_hz: f64,
    mono_dialogue: &[f32],
    config: SilenceDetectorConfig,
) -> Result<Vec<SilenceTrimCandidate>, AutoDuckingDspError> {
    let detector = OfflineSilenceDetector::new(sample_rate_hz, config)?;
    detector.detect(mono_dialogue)
}
