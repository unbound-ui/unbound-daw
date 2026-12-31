use super::biquad::{BiquadState, safe_sample_rate, sanitize_f32};

pub const BUBBLE_BAND_LOW_HZ: f32 = 500.0;
pub const BUBBLE_BAND_HIGH_HZ: f32 = 15_000.0;
pub const CRYOSEISM_BAND_LOW_HZ: f32 = 2.0;
pub const CRYOSEISM_BAND_HIGH_HZ: f32 = 250.0;
pub const RT_RING_CAPACITY: usize = 512;

const DEFAULT_TRIGGER_THRESHOLD_RATIO: f32 = 6.0;
const DEFAULT_BUBBLE_THRESHOLD_CREST: f32 = 3.5;
const LOW_SPLIT_CUTOFF_HZ: f32 = 60.0;
const HIGH_SPLIT_CENTER_HZ: f32 = 180.0;
const RMS_ALPHA_FAST: f32 = 0.08;
const ENVELOPE_ALPHA_FAST: f32 = 0.12;
const ENVELOPE_ALPHA_SLOW: f32 = 0.002;
const PEAK_DECAY: f32 = 0.992;
const ZCR_WINDOW_SAMPLES: u32 = 512;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IceBubbleDspError {
    InvalidSampleRate,
    InvalidThreshold,
}

impl IceBubbleDspError {
    pub fn message_zh(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为有限数且不低于 8 Hz",
            Self::InvalidThreshold => "触发阈值或波峰因数阈值必须为大于 0 的有限数",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CryoseismBubbleFrameMetrics {
    pub cryoseism_rms: f32,
    pub low_band_rms: f32,
    pub high_band_rms: f32,
    pub bubble_band_rms: f32,
    pub bubble_crest_factor: f32,
    pub energy_ratio_low_high: f32,
    pub estimated_minnaert_freq_hz: f32,
    pub impulsive_cryoseism_triggered: bool,
    pub bubble_burst_detected: bool,
}

impl CryoseismBubbleFrameMetrics {
    pub const fn zeroed() -> Self {
        Self {
            cryoseism_rms: 0.0,
            low_band_rms: 0.0,
            high_band_rms: 0.0,
            bubble_band_rms: 0.0,
            bubble_crest_factor: 0.0,
            energy_ratio_low_high: 0.0,
            estimated_minnaert_freq_hz: 0.0,
            impulsive_cryoseism_triggered: false,
            bubble_burst_detected: false,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct IceBubbleCryoseismRtProcessor {
    sample_rate_hz: f32,
    cryo_band: BiquadState,
    low_split: BiquadState,
    high_split: BiquadState,
    bubble_band: BiquadState,
    envelope_fast: f32,
    envelope_slow: f32,
    cryo_mean_sq: f32,
    low_mean_sq: f32,
    high_mean_sq: f32,
    bubble_mean_sq: f32,
    bubble_peak: f32,
    prev_bubble_sample: f32,
    last_minnaert_freq_hz: f32,
    zero_crossing_count: u32,
    samples_in_window: u32,
    ring_energy: [f32; RT_RING_CAPACITY],
    ring_cursor: usize,
    trigger_threshold_ratio: f32,
    bubble_threshold_crest: f32,
}

impl IceBubbleCryoseismRtProcessor {
    pub fn new(sample_rate_hz: f32) -> Self {
        let sr = safe_sample_rate(sample_rate_hz);
        let cryo_center = (CRYOSEISM_BAND_LOW_HZ * CRYOSEISM_BAND_HIGH_HZ)
            .sqrt()
            .max(15.0);
        let bubble_center = (BUBBLE_BAND_LOW_HZ * BUBBLE_BAND_HIGH_HZ).sqrt();
        Self {
            sample_rate_hz: sr,
            cryo_band: BiquadState::bandpass(sr, cryo_center, 0.55),
            low_split: BiquadState::lowpass(sr, LOW_SPLIT_CUTOFF_HZ, 0.707_106_77),
            high_split: BiquadState::bandpass(sr, HIGH_SPLIT_CENTER_HZ, 0.707_106_77),
            bubble_band: BiquadState::bandpass(sr, bubble_center, 0.5),
            envelope_fast: 0.0,
            envelope_slow: 0.0,
            cryo_mean_sq: 0.0,
            low_mean_sq: 0.0,
            high_mean_sq: 0.0,
            bubble_mean_sq: 0.0,
            bubble_peak: 0.0,
            prev_bubble_sample: 0.0,
            last_minnaert_freq_hz: 0.0,
            zero_crossing_count: 0,
            samples_in_window: 0,
            ring_energy: [0.0; RT_RING_CAPACITY],
            ring_cursor: 0,
            trigger_threshold_ratio: DEFAULT_TRIGGER_THRESHOLD_RATIO,
            bubble_threshold_crest: DEFAULT_BUBBLE_THRESHOLD_CREST,
        }
    }

    pub fn try_new(sample_rate_hz: f32) -> Result<Self, IceBubbleDspError> {
        if !sample_rate_hz.is_finite() || sample_rate_hz < 8.0 {
            return Err(IceBubbleDspError::InvalidSampleRate);
        }
        Ok(Self::new(sample_rate_hz))
    }

    pub fn sample_rate_hz(&self) -> f32 {
        self.sample_rate_hz
    }

    pub fn reset(&mut self) {
        self.cryo_band.reset();
        self.low_split.reset();
        self.high_split.reset();
        self.bubble_band.reset();
        self.envelope_fast = 0.0;
        self.envelope_slow = 0.0;
        self.cryo_mean_sq = 0.0;
        self.low_mean_sq = 0.0;
        self.high_mean_sq = 0.0;
        self.bubble_mean_sq = 0.0;
        self.bubble_peak = 0.0;
        self.prev_bubble_sample = 0.0;
        self.last_minnaert_freq_hz = 0.0;
        self.zero_crossing_count = 0;
        self.samples_in_window = 0;
        self.ring_energy = [0.0; RT_RING_CAPACITY];
        self.ring_cursor = 0;
    }

    pub fn set_thresholds(&mut self, trigger_ratio: f32, bubble_crest: f32) {
        if trigger_ratio.is_finite() && trigger_ratio > 0.0 {
            self.trigger_threshold_ratio = sanitize_f32(trigger_ratio);
        }
        if bubble_crest.is_finite() && bubble_crest > 0.0 {
            self.bubble_threshold_crest = sanitize_f32(bubble_crest);
        }
    }

    pub fn try_set_thresholds(
        &mut self,
        trigger_ratio: f32,
        bubble_crest: f32,
    ) -> Result<(), IceBubbleDspError> {
        if !trigger_ratio.is_finite()
            || trigger_ratio <= 0.0
            || !bubble_crest.is_finite()
            || bubble_crest <= 0.0
        {
            return Err(IceBubbleDspError::InvalidThreshold);
        }
        self.trigger_threshold_ratio = sanitize_f32(trigger_ratio);
        self.bubble_threshold_crest = sanitize_f32(bubble_crest);
        Ok(())
    }

    pub fn process_sample(&mut self, sample: f32) -> CryoseismBubbleFrameMetrics {
        let x = sanitize_f32(sample);
        let cryo = self.cryo_band.process(x);
        let low = self.low_split.process(x);
        let high = self.high_split.process(x);
        let bubble = self.bubble_band.process(x);

        let cryo_sq = sanitize_f32(cryo * cryo);
        let low_sq = sanitize_f32(low * low);
        let high_sq = sanitize_f32(high * high);
        let bubble_sq = sanitize_f32(bubble * bubble);

        self.cryo_mean_sq =
            sanitize_f32(self.cryo_mean_sq * (1.0 - RMS_ALPHA_FAST) + cryo_sq * RMS_ALPHA_FAST);
        self.low_mean_sq =
            sanitize_f32(self.low_mean_sq * (1.0 - RMS_ALPHA_FAST) + low_sq * RMS_ALPHA_FAST);
        self.high_mean_sq =
            sanitize_f32(self.high_mean_sq * (1.0 - RMS_ALPHA_FAST) + high_sq * RMS_ALPHA_FAST);
        self.bubble_mean_sq =
            sanitize_f32(self.bubble_mean_sq * (1.0 - RMS_ALPHA_FAST) + bubble_sq * RMS_ALPHA_FAST);

        let abs_cryo = cryo.abs();
        self.envelope_fast = sanitize_f32(
            self.envelope_fast * (1.0 - ENVELOPE_ALPHA_FAST) + abs_cryo * ENVELOPE_ALPHA_FAST,
        );
        self.envelope_slow = sanitize_f32(
            self.envelope_slow * (1.0 - ENVELOPE_ALPHA_SLOW) + abs_cryo * ENVELOPE_ALPHA_SLOW,
        );

        let abs_bubble = bubble.abs();
        let decayed_peak = sanitize_f32(self.bubble_peak * PEAK_DECAY);
        self.bubble_peak = if abs_bubble > decayed_peak {
            abs_bubble
        } else {
            decayed_peak
        };

        let total_energy = sanitize_f32(cryo_sq + bubble_sq);
        self.ring_energy[self.ring_cursor] = total_energy;
        self.ring_cursor = (self.ring_cursor + 1) % RT_RING_CAPACITY;

        if (self.prev_bubble_sample < 0.0 && bubble >= 0.0)
            || (self.prev_bubble_sample >= 0.0 && bubble < 0.0)
        {
            self.zero_crossing_count = self.zero_crossing_count.saturating_add(1);
        }
        self.prev_bubble_sample = bubble;
        self.samples_in_window = self.samples_in_window.saturating_add(1);

        if self.samples_in_window >= ZCR_WINDOW_SAMPLES {
            let freq = (self.zero_crossing_count as f32 * self.sample_rate_hz)
                / (2.0 * self.samples_in_window as f32);
            self.last_minnaert_freq_hz = sanitize_f32(freq.min(self.sample_rate_hz * 0.5));
            self.zero_crossing_count = 0;
            self.samples_in_window = 0;
        } else if self.last_minnaert_freq_hz == 0.0 && self.zero_crossing_count >= 2 {
            let freq = (self.zero_crossing_count as f32 * self.sample_rate_hz)
                / (2.0 * self.samples_in_window as f32);
            self.last_minnaert_freq_hz = sanitize_f32(freq.min(self.sample_rate_hz * 0.5));
        }

        let cryoseism_rms = sanitize_f32(self.cryo_mean_sq.sqrt());
        let low_band_rms = sanitize_f32(self.low_mean_sq.sqrt());
        let high_band_rms = sanitize_f32(self.high_mean_sq.sqrt());
        let bubble_band_rms = sanitize_f32(self.bubble_mean_sq.sqrt());

        let bubble_crest_factor = if bubble_band_rms > 1.0e-7 {
            sanitize_f32(self.bubble_peak / bubble_band_rms)
        } else {
            0.0
        };

        let energy_ratio_low_high = if self.high_mean_sq > 1.0e-12 {
            sanitize_f32(self.low_mean_sq / self.high_mean_sq)
        } else if self.low_mean_sq > 0.0 {
            sanitize_f32(self.low_mean_sq / 1.0e-12)
        } else {
            0.0
        };

        let slow_floor = self.envelope_slow.max(1.0e-5);
        let impulsive_cryoseism_triggered = self.envelope_fast
            > slow_floor * self.trigger_threshold_ratio
            && self.envelope_fast > 1.0e-4;
        let bubble_burst_detected =
            bubble_band_rms > 1.0e-4 && bubble_crest_factor >= self.bubble_threshold_crest;

        CryoseismBubbleFrameMetrics {
            cryoseism_rms,
            low_band_rms,
            high_band_rms,
            bubble_band_rms,
            bubble_crest_factor,
            energy_ratio_low_high,
            estimated_minnaert_freq_hz: self.last_minnaert_freq_hz,
            impulsive_cryoseism_triggered,
            bubble_burst_detected,
        }
    }

    pub fn process_block_in_place(&mut self, samples: &mut [f32]) -> CryoseismBubbleFrameMetrics {
        if samples.is_empty() {
            return CryoseismBubbleFrameMetrics::zeroed();
        }
        let mut last = CryoseismBubbleFrameMetrics::zeroed();
        for sample in samples.iter_mut() {
            let clean = sanitize_f32(*sample);
            *sample = clean;
            last = self.process_sample(clean);
        }
        last
    }

    pub fn current_ring_mean_energy(&self) -> f32 {
        let mut sum = 0.0_f32;
        for &energy in &self.ring_energy {
            sum += sanitize_f32(energy);
        }
        sanitize_f32(sum / (RT_RING_CAPACITY as f32))
    }
}
