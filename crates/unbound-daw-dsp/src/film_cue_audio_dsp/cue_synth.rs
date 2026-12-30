use std::f64::consts::TAU;

use serde::{Deserialize, Serialize};

pub const DEFAULT_TWO_POP_DURATION_MS: f64 = 50.0;
pub const DEFAULT_TWO_POP_FREQ_HZ: f64 = 1_000.0;
pub const DEFAULT_TWO_POP_GAIN: f32 = 0.5;

pub const DEFAULT_STREAMER_DURATION_MS: f64 = 2_000.0;
pub const DEFAULT_STREAMER_START_FREQ_HZ: f64 = 440.0;
pub const DEFAULT_STREAMER_END_FREQ_HZ: f64 = 880.0;
pub const DEFAULT_STREAMER_GAIN: f32 = 0.25;

pub const DEFAULT_CLICK_DURATION_MS: f64 = 15.0;
pub const DEFAULT_CLICK_GAIN: f32 = 0.45;
pub const DEFAULT_CLICK_DOWNBEAT_FREQ_HZ: f64 = 1_500.0;
pub const DEFAULT_CLICK_BEAT_FREQ_HZ: f64 = 1_000.0;
pub const DEFAULT_CLICK_SUBDIVISION_FREQ_HZ: f64 = 750.0;
pub const DEFAULT_CLICK_COUNT_IN_ACCENT_FREQ_HZ: f64 = 1_760.0;
pub const DEFAULT_CLICK_COUNT_IN_BEAT_FREQ_HZ: f64 = 1_320.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum ClickKind {
    CountInAccent,
    CountInBeat,
    Downbeat,
    Beat,
    Subdivision,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TwoPopEvent {
    pub trigger_sample: u64,
    pub duration_samples: u64,
    pub freq_hz: f64,
    pub gain: f32,
}

impl TwoPopEvent {
    pub fn from_ms(
        trigger_sample: u64,
        duration_ms: f64,
        freq_hz: f64,
        gain: f32,
        sample_rate_hz: f64,
    ) -> Self {
        let duration_samples = ((duration_ms * 0.001) * sample_rate_hz).round().max(1.0) as u64;
        Self {
            trigger_sample,
            duration_samples,
            freq_hz,
            gain,
        }
    }

    pub fn evaluate_at(&self, sample_index: u64, sample_rate_hz: f64) -> Option<f32> {
        if sample_index < self.trigger_sample {
            return None;
        }
        let offset = sample_index - self.trigger_sample;
        if offset >= self.duration_samples {
            return None;
        }
        let denom = self.duration_samples as f64;
        let phase_window = (offset as f64) / denom;
        let hann = 0.5 * (1.0 - (TAU * phase_window).cos());
        let time_sec = (offset as f64) / sample_rate_hz;
        let carrier = (TAU * self.freq_hz * time_sec).sin();
        Some((hann * carrier * f64::from(self.gain)) as f32)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StreamerCueEvent {
    pub start_sample: u64,
    pub duration_samples: u64,
    pub start_freq_hz: f64,
    pub end_freq_hz: f64,
    pub gain: f32,
}

impl StreamerCueEvent {
    pub fn ending_at_hit(
        hit_sample: u64,
        duration_ms: f64,
        start_freq_hz: f64,
        end_freq_hz: f64,
        gain: f32,
        sample_rate_hz: f64,
    ) -> Self {
        let duration_samples = ((duration_ms * 0.001) * sample_rate_hz).round().max(1.0) as u64;
        let start_sample = hit_sample.saturating_sub(duration_samples);
        Self {
            start_sample,
            duration_samples,
            start_freq_hz,
            end_freq_hz,
            gain,
        }
    }

    pub fn evaluate_at(&self, sample_index: u64, sample_rate_hz: f64) -> Option<f32> {
        if sample_index < self.start_sample {
            return None;
        }
        let offset = sample_index - self.start_sample;
        if offset >= self.duration_samples {
            return None;
        }
        let dur_sec = (self.duration_samples as f64) / sample_rate_hz;
        let t = (offset as f64) / sample_rate_hz;
        let slope = (self.end_freq_hz - self.start_freq_hz) / dur_sec;
        let phase = TAU * (self.start_freq_hz * t + 0.5 * slope * t * t);
        let fade_samples = (0.01 * sample_rate_hz)
            .round()
            .max(1.0)
            .min((self.duration_samples as f64) * 0.25);
        let offset_f = offset as f64;
        let rem_f = (self.duration_samples - 1 - offset) as f64;
        let env_in = if offset_f < fade_samples {
            0.5 * (1.0 - (std::f64::consts::PI * offset_f / fade_samples).cos())
        } else {
            1.0
        };
        let env_out = if rem_f < fade_samples {
            0.5 * (1.0 - (std::f64::consts::PI * rem_f / fade_samples).cos())
        } else {
            1.0
        };
        Some((phase.sin() * env_in * env_out * f64::from(self.gain)) as f32)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClickEvent {
    pub trigger_sample: u64,
    pub duration_samples: u64,
    pub freq_hz: f64,
    pub gain: f32,
    pub kind: ClickKind,
}

impl ClickEvent {
    pub fn evaluate_at(&self, sample_index: u64, sample_rate_hz: f64) -> Option<f32> {
        if sample_index < self.trigger_sample {
            return None;
        }
        let offset = sample_index - self.trigger_sample;
        if offset >= self.duration_samples {
            return None;
        }
        Some(synthesize_click_sample(
            offset,
            self.duration_samples,
            self.freq_hz,
            self.gain,
            sample_rate_hz,
        ))
    }
}

pub fn synthesize_click_sample(
    offset: u64,
    duration_samples: u64,
    freq_hz: f64,
    gain: f32,
    sample_rate_hz: f64,
) -> f32 {
    let t = (offset as f64) / sample_rate_hz;
    let dur_sec = (duration_samples as f64) / sample_rate_hz;
    let tau = (dur_sec * 0.28).max(0.001);
    let decay = (-t / tau).exp();
    let tail_window = if offset + 1 >= duration_samples {
        0.0
    } else {
        let progress = (offset as f64) / (duration_samples as f64);
        if progress > 0.85 {
            let tail_t = (progress - 0.85) / 0.15;
            0.5 * (1.0 + (std::f64::consts::PI * tail_t).cos())
        } else {
            1.0
        }
    };
    let carrier = (TAU * freq_hz * t).cos();
    (carrier * decay * tail_window * f64::from(gain)) as f32
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct MetronomeGridConfig {
    pub enabled: bool,
    pub bpm: f64,
    pub beats_per_bar: u8,
    pub subdivisions_per_beat: u8,
    pub count_in_bars: u8,
    pub origin_sample: u64,
}

impl Default for MetronomeGridConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            bpm: 120.0,
            beats_per_bar: 4,
            subdivisions_per_beat: 1,
            count_in_bars: 1,
            origin_sample: 0,
        }
    }
}

impl MetronomeGridConfig {
    pub fn evaluate_grid_click(
        &self,
        sample_index: u64,
        sample_rate_hz: f64,
        click_duration_samples: u64,
        click_gain: f32,
        freqs: ClickFrequencies,
    ) -> Option<(f32, ClickKind)> {
        if !self.enabled || sample_index < self.origin_sample {
            return None;
        }
        let rel = sample_index - self.origin_sample;
        let sub_per_beat = u64::from(self.subdivisions_per_beat.max(1));
        let beats_per_bar = u64::from(self.beats_per_bar.max(1));
        let step_samples = (sample_rate_hz * 60.0) / (self.bpm * (sub_per_beat as f64));
        if !step_samples.is_finite() || step_samples < 1.0 {
            return None;
        }
        let approx_step = ((rel as f64) / step_samples).floor() as u64;
        let mut step_index = approx_step;
        let mut step_start = ((step_index as f64) * step_samples).round() as u64;
        if step_start > rel && step_index > 0 {
            step_index -= 1;
            step_start = ((step_index as f64) * step_samples).round() as u64;
        } else {
            let next_start = (((step_index + 1) as f64) * step_samples).round() as u64;
            if next_start <= rel {
                step_index += 1;
                step_start = next_start;
            }
        }
        let offset = rel.saturating_sub(step_start);
        if offset >= click_duration_samples {
            return None;
        }
        let steps_per_bar = beats_per_bar * sub_per_beat;
        let count_in_steps = u64::from(self.count_in_bars) * steps_per_bar;
        let is_beat = step_index.is_multiple_of(sub_per_beat);
        let is_bar = step_index.is_multiple_of(steps_per_bar);
        let (kind, freq_hz, level_scale) = if step_index < count_in_steps {
            if !is_beat {
                return None;
            }
            if is_bar {
                (ClickKind::CountInAccent, freqs.count_in_accent_hz, 1.0_f32)
            } else {
                (ClickKind::CountInBeat, freqs.count_in_beat_hz, 0.85_f32)
            }
        } else if is_bar {
            (ClickKind::Downbeat, freqs.downbeat_hz, 1.0_f32)
        } else if is_beat {
            (ClickKind::Beat, freqs.beat_hz, 0.8_f32)
        } else {
            (ClickKind::Subdivision, freqs.subdivision_hz, 0.55_f32)
        };
        let sample = synthesize_click_sample(
            offset,
            click_duration_samples,
            freq_hz,
            click_gain * level_scale,
            sample_rate_hz,
        );
        Some((sample, kind))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClickFrequencies {
    pub downbeat_hz: f64,
    pub beat_hz: f64,
    pub subdivision_hz: f64,
    pub count_in_accent_hz: f64,
    pub count_in_beat_hz: f64,
}
