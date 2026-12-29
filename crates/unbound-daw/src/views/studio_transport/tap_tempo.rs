pub const TAP_MIN_BPM_MILLI: u32 = 20_000;
pub const TAP_MAX_BPM_MILLI: u32 = 300_000;
pub const TAP_TIMEOUT_MS: u64 = 2_500;
pub const TAP_MAX_SAMPLES: usize = 8;
pub const TAP_AUTO_COMMIT_MIN_TAPS: usize = 4;
pub const TAP_OUTLIER_RATIO_THRESHOLD: f64 = 0.35;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TapTempoUpdate {
    pub tap_count: usize,
    pub candidate_bpm_milli: Option<u32>,
    pub committed_bpm_milli: Option<u32>,
    pub reset_due_to_timeout: bool,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct TapTempoEngine {
    timestamps_ms: Vec<u64>,
    candidate_bpm_milli: Option<u32>,
    last_pulse_strength: f32,
    last_tap_ms: Option<u64>,
}

impl TapTempoEngine {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn tap_count(&self) -> usize {
        self.timestamps_ms.len()
    }

    pub fn candidate_bpm_milli(&self) -> Option<u32> {
        self.candidate_bpm_milli
    }

    pub fn pulse_strength(&self) -> f32 {
        self.last_pulse_strength
    }

    pub fn last_tap_ms(&self) -> Option<u64> {
        self.last_tap_ms
    }

    pub fn reset(&mut self) {
        self.timestamps_ms.clear();
        self.candidate_bpm_milli = None;
        self.last_pulse_strength = 0.0;
        self.last_tap_ms = None;
    }

    pub fn decay_pulse(&mut self, delta_ms: u64) {
        if delta_ms == 0 || self.last_pulse_strength <= 0.0 {
            return;
        }
        let decay = (delta_ms as f32) / 360.0;
        self.last_pulse_strength = (self.last_pulse_strength - decay).max(0.0);
    }

    pub fn commit_candidate(&mut self) -> Option<u32> {
        let bpm = self.candidate_bpm_milli?;
        self.timestamps_ms.clear();
        self.candidate_bpm_milli = None;
        self.last_pulse_strength = 0.0;
        Some(bpm)
    }

    pub fn record_tap(&mut self, now_ms: u64) -> TapTempoUpdate {
        let mut reset_due_to_timeout = false;
        if let Some(prev) = self.last_tap_ms {
            if now_ms < prev || now_ms.saturating_sub(prev) > TAP_TIMEOUT_MS {
                self.timestamps_ms.clear();
                self.candidate_bpm_milli = None;
                reset_due_to_timeout = true;
            }
        }

        self.timestamps_ms.push(now_ms);
        if self.timestamps_ms.len() > TAP_MAX_SAMPLES {
            let overflow = self.timestamps_ms.len() - TAP_MAX_SAMPLES;
            self.timestamps_ms.drain(0..overflow);
        }
        self.last_tap_ms = Some(now_ms);
        self.last_pulse_strength = 1.0;

        self.candidate_bpm_milli = self.estimate_bpm_milli();
        let committed_bpm_milli = if self.timestamps_ms.len() >= TAP_AUTO_COMMIT_MIN_TAPS {
            self.candidate_bpm_milli
        } else {
            None
        };

        TapTempoUpdate {
            tap_count: self.timestamps_ms.len(),
            candidate_bpm_milli: self.candidate_bpm_milli,
            committed_bpm_milli,
            reset_due_to_timeout,
        }
    }

    fn estimate_bpm_milli(&self) -> Option<u32> {
        if self.timestamps_ms.len() < 2 {
            return None;
        }
        let mut intervals: Vec<f64> = self
            .timestamps_ms
            .windows(2)
            .filter_map(|pair| {
                let delta = pair[1].saturating_sub(pair[0]);
                if delta > 0 { Some(delta as f64) } else { None }
            })
            .collect();
        if intervals.is_empty() {
            return None;
        }

        let filtered: Vec<f64> = if intervals.len() >= 3 {
            let mut sorted = intervals.clone();
            sorted.sort_by(|a, b| a.total_cmp(b));
            let mid = sorted.len() / 2;
            let median = if sorted.len().is_multiple_of(2) {
                (sorted[mid - 1] + sorted[mid]) * 0.5
            } else {
                sorted[mid]
            };
            let kept: Vec<f64> = intervals
                .iter()
                .copied()
                .filter(|&val| ((val - median).abs() / median) <= TAP_OUTLIER_RATIO_THRESHOLD)
                .collect();
            if kept.is_empty() {
                intervals.drain(..).collect()
            } else {
                kept
            }
        } else {
            intervals
        };

        let avg_ms = filtered.iter().sum::<f64>() / (filtered.len() as f64);
        if !avg_ms.is_finite() || avg_ms <= 0.0 {
            return None;
        }
        let raw_milli = (60_000_000.0 / avg_ms).round();
        let clamped = raw_milli.clamp(f64::from(TAP_MIN_BPM_MILLI), f64::from(TAP_MAX_BPM_MILLI));
        Some(clamped as u32)
    }
}
