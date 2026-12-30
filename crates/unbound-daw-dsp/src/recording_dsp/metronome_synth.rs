use std::f64::consts::TAU;

use serde::{Deserialize, Serialize};

use super::RecordingDspError;

const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 192_000;
const CLICK_DURATION_SEC: f64 = 0.045;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MetronomeSoundPreset {
    #[default]
    Woodblock,
    DigitalClick,
    Rimshot,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MetronomeMode {
    Off,
    #[default]
    Always,
    RecordOnly,
    CountInOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MetronomeSubdivision {
    #[default]
    Quarter,
    Eighth,
    Sixteenth,
    Triplet,
}

impl MetronomeSubdivision {
    #[must_use]
    pub const fn ticks_per_beat(self) -> u32 {
        match self {
            Self::Quarter => 1,
            Self::Eighth => 2,
            Self::Sixteenth => 4,
            Self::Triplet => 3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct MetronomeConfig {
    pub sample_rate_hz: u32,
    pub preset: MetronomeSoundPreset,
    pub mode: MetronomeMode,
    pub subdivision: MetronomeSubdivision,
    pub master_gain: f32,
    pub downbeat_gain: f32,
    pub accent_gain: f32,
    pub beat_gain: f32,
    pub subdivision_gain: f32,
}

impl MetronomeConfig {
    pub fn new(sample_rate_hz: u32) -> Result<Self, RecordingDspError> {
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
            return Err(RecordingDspError::InvalidSampleRate { sample_rate_hz });
        }
        Ok(Self {
            sample_rate_hz,
            preset: MetronomeSoundPreset::Woodblock,
            mode: MetronomeMode::Always,
            subdivision: MetronomeSubdivision::Quarter,
            master_gain: 0.75,
            downbeat_gain: 1.0,
            accent_gain: 0.82,
            beat_gain: 0.68,
            subdivision_gain: 0.42,
        })
    }

    pub fn validate(&self) -> Result<(), RecordingDspError> {
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&self.sample_rate_hz) {
            return Err(RecordingDspError::InvalidSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        if !self.master_gain.is_finite() || !(0.0..=2.0).contains(&self.master_gain) {
            return Err(RecordingDspError::InvalidParameter {
                name: "master_gain",
                value: f64::from(self.master_gain),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ClickLevel {
    Downbeat,
    CompoundAccent,
    Beat,
    Subdivision,
}

#[derive(Debug, Clone)]
pub struct MetronomeSynth {
    config: MetronomeConfig,
}

impl MetronomeSynth {
    pub fn new(config: MetronomeConfig) -> Result<Self, RecordingDspError> {
        config.validate()?;
        Ok(Self { config })
    }

    #[must_use]
    pub const fn config(&self) -> &MetronomeConfig {
        &self.config
    }

    pub fn set_config(&mut self, config: MetronomeConfig) -> Result<(), RecordingDspError> {
        config.validate()?;
        self.config = config;
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub fn render_block(
        &mut self,
        start_frame: u64,
        bpm_milli: u32,
        numerator: u8,
        denominator: u8,
        is_recording: bool,
        is_count_in: bool,
        out_l: &mut [f32],
        out_r: &mut [f32],
    ) {
        let len = out_l.len().min(out_r.len());
        if len == 0 {
            return;
        }
        out_l[..len].fill(0.0);
        out_r[..len].fill(0.0);

        let active = match self.config.mode {
            MetronomeMode::Off => false,
            MetronomeMode::Always => true,
            MetronomeMode::RecordOnly => is_recording || is_count_in,
            MetronomeMode::CountInOnly => is_count_in,
        };
        if !active || bpm_milli == 0 || numerator == 0 || denominator == 0 {
            return;
        }

        let sr = f64::from(self.config.sample_rate_hz);
        let bpm = f64::from(bpm_milli) / 1_000.0;
        let beat_scale = 4.0 / f64::from(denominator);
        let frames_per_beat = (60.0 / bpm) * beat_scale * sr;
        let subdiv = self.config.subdivision.ticks_per_beat();
        let frames_per_step = frames_per_beat / f64::from(subdiv);
        if !frames_per_step.is_finite() || frames_per_step < 1.0 {
            return;
        }

        let click_frames = (CLICK_DURATION_SEC * sr).round().max(1.0) as u64;
        let num_beats = u64::from(numerator);
        let subdiv_u64 = u64::from(subdiv);
        let master = f64::from(self.config.master_gain);

        for i in 0..len {
            let abs_frame = start_frame.saturating_add(i as u64);
            let step_idx = ((abs_frame as f64) / frames_per_step).floor() as u64;
            let trigger_frame = (step_idx as f64 * frames_per_step).round() as u64;
            if abs_frame < trigger_frame {
                continue;
            }
            let age = abs_frame - trigger_frame;
            if age >= click_frames {
                continue;
            }

            let level = classify_step(step_idx, num_beats, subdiv_u64);
            let level_gain = match level {
                ClickLevel::Downbeat => f64::from(self.config.downbeat_gain),
                ClickLevel::CompoundAccent => f64::from(self.config.accent_gain),
                ClickLevel::Beat => f64::from(self.config.beat_gain),
                ClickLevel::Subdivision => f64::from(self.config.subdivision_gain),
            };
            let t = (age as f64) / sr;
            let raw = synthesize_click_sample(self.config.preset, level, t);
            let sample = (raw * level_gain * master).clamp(-1.0, 1.0) as f32;
            out_l[i] = sample;
            out_r[i] = sample;
        }
    }
}

const fn classify_step(step_idx: u64, numerator: u64, subdiv: u64) -> ClickLevel {
    if !step_idx.is_multiple_of(subdiv) {
        return ClickLevel::Subdivision;
    }
    let beat_in_bar = (step_idx / subdiv) % numerator;
    if beat_in_bar == 0 {
        ClickLevel::Downbeat
    } else if (numerator >= 6 && numerator.is_multiple_of(3) && beat_in_bar.is_multiple_of(3))
        || (numerator == 4 && beat_in_bar == 2)
    {
        ClickLevel::CompoundAccent
    } else {
        ClickLevel::Beat
    }
}

fn synthesize_click_sample(preset: MetronomeSoundPreset, level: ClickLevel, t: f64) -> f64 {
    let base_freq = match (preset, level) {
        (MetronomeSoundPreset::Woodblock, ClickLevel::Downbeat) => 1_180.0,
        (MetronomeSoundPreset::Woodblock, ClickLevel::CompoundAccent) => 940.0,
        (MetronomeSoundPreset::Woodblock, ClickLevel::Beat) => 820.0,
        (MetronomeSoundPreset::Woodblock, ClickLevel::Subdivision) => 1_480.0,
        (MetronomeSoundPreset::DigitalClick, ClickLevel::Downbeat) => 1_760.0,
        (MetronomeSoundPreset::DigitalClick, ClickLevel::CompoundAccent) => 1_320.0,
        (MetronomeSoundPreset::DigitalClick, ClickLevel::Beat) => 1_046.5,
        (MetronomeSoundPreset::DigitalClick, ClickLevel::Subdivision) => 2_093.0,
        (MetronomeSoundPreset::Rimshot, ClickLevel::Downbeat) => 680.0,
        (MetronomeSoundPreset::Rimshot, ClickLevel::CompoundAccent) => 560.0,
        (MetronomeSoundPreset::Rimshot, ClickLevel::Beat) => 480.0,
        (MetronomeSoundPreset::Rimshot, ClickLevel::Subdivision) => 920.0,
    };

    match preset {
        MetronomeSoundPreset::Woodblock => {
            let env1 = (-t * 145.0).exp();
            let env2 = (-t * 280.0).exp();
            let attack = (t / 0.0008).min(1.0);
            let tone1 = (TAU * base_freq * t).sin() * env1;
            let tone2 = (TAU * base_freq * 2.41 * t).sin() * env2 * 0.42;
            let body = (TAU * base_freq * 0.52 * t).sin() * env1 * 0.25;
            attack * (tone1 + tone2 + body) * 0.65
        }
        MetronomeSoundPreset::DigitalClick => {
            let env = (-t * 210.0).exp();
            let attack = (t / 0.0003).min(1.0);
            let fundamental = (TAU * base_freq * t).sin();
            let harmonic = (TAU * base_freq * 2.0 * t).sin() * 0.25;
            attack * env * (fundamental + harmonic) * 0.78
        }
        MetronomeSoundPreset::Rimshot => {
            let env_body = (-t * 120.0).exp();
            let env_snap = (-t * 380.0).exp();
            let attack = (t / 0.0005).min(1.0);
            let mode1 = (TAU * base_freq * t).sin() * env_body;
            let mode2 = (TAU * base_freq * 1.83 * t).sin() * env_snap * 0.5;
            let mode3 = (TAU * base_freq * 3.17 * t).sin() * env_snap * 0.35;
            attack * (mode1 + mode2 + mode3) * 0.55
        }
    }
}
