use super::config::{CardiopulmDspConfig, flush_state};

const SHANNON_EPS: f32 = 1.0e-12;
const MIN_PEAK_FLOOR: f32 = 1.0e-5;
const MIN_BPM: f32 = 30.0;
const MAX_BPM: f32 = 180.0;

pub(crate) struct PcgEnvelopeTracker {
    sample_rate_hz: f32,
    alpha: f32,
    baseline_alpha: f32,
    peak_decay: f32,
    s1_s2_refractory_samples: u64,
    beat_min_interval_samples: u64,
    beat_max_interval_samples: u64,
    shannon_envelope: f32,
    prev_envelope: f32,
    prev_prev_envelope: f32,
    env_baseline: f32,
    env_peak_track: f32,
    samples_since_last_peak: u64,
    samples_since_last_beat: u64,
    has_seen_first_beat: bool,
    estimated_bpm: f32,
}

impl PcgEnvelopeTracker {
    pub(crate) fn new(config: CardiopulmDspConfig) -> Self {
        let fs = config.sample_rate_hz;
        let baseline_alpha = (1.0 / (fs * 0.6)).clamp(1.0e-5, 0.05);
        let peak_decay = (-1.0 / (fs * 1.4)).exp();
        let s1_s2_refractory_samples = (fs * 0.075).max(1.0) as u64;
        let beat_min_interval_samples = (fs * (60.0 / 145.0)).max(1.0) as u64;
        let beat_max_interval_samples = (fs * (60.0 / MIN_BPM)).max(2.0) as u64;
        Self {
            sample_rate_hz: fs,
            alpha: config.envelope_smoothing_alpha,
            baseline_alpha,
            peak_decay,
            s1_s2_refractory_samples,
            beat_min_interval_samples,
            beat_max_interval_samples,
            shannon_envelope: 0.0,
            prev_envelope: 0.0,
            prev_prev_envelope: 0.0,
            env_baseline: 0.0,
            env_peak_track: 0.0,
            samples_since_last_peak: s1_s2_refractory_samples,
            samples_since_last_beat: 0,
            has_seen_first_beat: false,
            estimated_bpm: 0.0,
        }
    }

    pub(crate) fn reset(&mut self) {
        self.shannon_envelope = 0.0;
        self.prev_envelope = 0.0;
        self.prev_prev_envelope = 0.0;
        self.env_baseline = 0.0;
        self.env_peak_track = 0.0;
        self.samples_since_last_peak = self.s1_s2_refractory_samples;
        self.samples_since_last_beat = 0;
        self.has_seen_first_beat = false;
        self.estimated_bpm = 0.0;
    }

    #[inline]
    pub(crate) fn process_sample(&mut self, cardiac_sample: f32) -> bool {
        let energy = (cardiac_sample * cardiac_sample).clamp(0.0, 1.0);
        let instant_shannon = if energy > SHANNON_EPS {
            flush_state(-energy * (energy + SHANNON_EPS).ln())
        } else {
            0.0
        };

        let smoothed =
            flush_state(self.alpha * instant_shannon + (1.0 - self.alpha) * self.shannon_envelope);
        self.prev_prev_envelope = self.prev_envelope;
        self.prev_envelope = self.shannon_envelope;
        self.shannon_envelope = smoothed;

        self.env_baseline = flush_state(
            self.baseline_alpha * smoothed + (1.0 - self.baseline_alpha) * self.env_baseline,
        );
        let decayed_peak = flush_state(self.env_peak_track * self.peak_decay);
        if smoothed > decayed_peak {
            self.env_peak_track = smoothed;
        } else {
            self.env_peak_track = decayed_peak;
        }

        self.samples_since_last_peak = self.samples_since_last_peak.saturating_add(1);
        self.samples_since_last_beat = self.samples_since_last_beat.saturating_add(1);

        let threshold = MIN_PEAK_FLOOR
            .max(self.env_baseline * 2.2)
            .max(self.env_peak_track * 0.40);
        let is_local_max = self.prev_envelope >= self.prev_prev_envelope
            && self.prev_envelope > self.shannon_envelope
            && self.prev_envelope >= threshold;

        if is_local_max && self.samples_since_last_peak >= self.s1_s2_refractory_samples {
            self.samples_since_last_peak = 0;
            if !self.has_seen_first_beat {
                self.has_seen_first_beat = true;
                self.samples_since_last_beat = 0;
            } else if self.samples_since_last_beat >= self.beat_min_interval_samples {
                if self.samples_since_last_beat <= self.beat_max_interval_samples {
                    let instant_bpm = (60.0 * self.sample_rate_hz
                        / self.samples_since_last_beat as f32)
                        .clamp(MIN_BPM, MAX_BPM);
                    if self.estimated_bpm <= 0.0 {
                        self.estimated_bpm = instant_bpm;
                    } else {
                        self.estimated_bpm =
                            flush_state(self.estimated_bpm * 0.65 + instant_bpm * 0.35);
                    }
                }
                self.samples_since_last_beat = 0;
            }
            return true;
        }
        false
    }

    #[inline]
    pub(crate) fn shannon_envelope(&self) -> f32 {
        self.shannon_envelope
    }

    #[inline]
    pub(crate) fn samples_since_last_beat(&self) -> u64 {
        self.samples_since_last_beat
    }

    #[inline]
    pub(crate) fn estimated_bpm(&self) -> f32 {
        self.estimated_bpm
    }
}
