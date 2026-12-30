use serde::{Deserialize, Serialize};

use super::{
    DrumGrooveExtractorError, MAX_MIDI_VELOCITY, MIN_MIDI_VELOCITY, TransientHitEvent,
    sanitize_f64, splitmix64_next,
};

pub const MAX_HUMANIZE_VEL: u8 = 40;
pub const DEFAULT_NOISE_FLOOR_DB: f64 = -54.0;
pub const DEFAULT_CEILING_DB: f64 = -1.0;
pub const DEFAULT_CURVE_STRENGTH: f64 = 2.0;
pub const DEFAULT_DYNAMICS_RATIO: f64 = 1.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VelocityCurveKind {
    Linear,
    Exponential,
    Logarithmic,
    SCurve,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VelocityMapperConfig {
    pub curve: VelocityCurveKind,
    pub curve_strength: f64,
    pub noise_floor_db: f64,
    pub ceiling_db: f64,
    pub dynamics_ratio: f64,
    pub min_velocity: u8,
    pub max_velocity: u8,
    pub humanize_vel: u8,
}

impl Default for VelocityMapperConfig {
    fn default() -> Self {
        Self {
            curve: VelocityCurveKind::Linear,
            curve_strength: DEFAULT_CURVE_STRENGTH,
            noise_floor_db: DEFAULT_NOISE_FLOOR_DB,
            ceiling_db: DEFAULT_CEILING_DB,
            dynamics_ratio: DEFAULT_DYNAMICS_RATIO,
            min_velocity: MIN_MIDI_VELOCITY,
            max_velocity: MAX_MIDI_VELOCITY,
            humanize_vel: 0,
        }
    }
}

impl VelocityMapperConfig {
    pub fn validate(&self) -> Result<(), DrumGrooveExtractorError> {
        if !self.curve_strength.is_finite()
            || self.curve_strength < 0.25
            || self.curve_strength > 8.0
        {
            return Err(DrumGrooveExtractorError::InvalidConfig(
                "curve_strength must be finite and within 0.25..=8.0".to_string(),
            ));
        }
        if !self.noise_floor_db.is_finite()
            || !self.ceiling_db.is_finite()
            || self.noise_floor_db >= self.ceiling_db
        {
            return Err(DrumGrooveExtractorError::InvalidConfig(
                "noise_floor_db must be finite and strictly less than ceiling_db".to_string(),
            ));
        }
        if !self.dynamics_ratio.is_finite()
            || self.dynamics_ratio < 0.25
            || self.dynamics_ratio > 4.0
        {
            return Err(DrumGrooveExtractorError::InvalidConfig(
                "dynamics_ratio must be finite and within 0.25..=4.0".to_string(),
            ));
        }
        if self.min_velocity < MIN_MIDI_VELOCITY
            || self.max_velocity > MAX_MIDI_VELOCITY
            || self.min_velocity > self.max_velocity
        {
            return Err(DrumGrooveExtractorError::InvalidConfig(
                "velocity bounds must satisfy 1 <= min_velocity <= max_velocity <= 127".to_string(),
            ));
        }
        if self.humanize_vel > MAX_HUMANIZE_VEL {
            return Err(DrumGrooveExtractorError::InvalidConfig(
                "humanize_vel must be within 0..=40".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct VelocityMapper {
    config: VelocityMapperConfig,
}

impl VelocityMapper {
    pub fn new(config: VelocityMapperConfig) -> Result<Self, DrumGrooveExtractorError> {
        config.validate()?;
        Ok(Self { config })
    }

    pub fn config(&self) -> &VelocityMapperConfig {
        &self.config
    }

    pub fn evaluate_curve(curve: VelocityCurveKind, normalized: f64, strength: f64) -> f64 {
        let x = sanitize_f64(normalized, 0.0).clamp(0.0, 1.0);
        let k = sanitize_f64(strength, 1.0).clamp(0.25, 8.0);
        match curve {
            VelocityCurveKind::Linear => x,
            VelocityCurveKind::Exponential => {
                let exp_k = k.max(1.0);
                x.powf(exp_k).clamp(0.0, 1.0)
            }
            VelocityCurveKind::Logarithmic => {
                let exp_k = k.max(1.0);
                (1.0 - (1.0 - x).powf(exp_k)).clamp(0.0, 1.0)
            }
            VelocityCurveKind::SCurve => {
                let slope = (k * 3.0).max(0.5);
                let s0 = 1.0 / (1.0 + (0.5 * slope).exp());
                let s1 = 1.0 / (1.0 + (-0.5 * slope).exp());
                let sx = 1.0 / (1.0 + (-slope * (x - 0.5)).exp());
                let denom = s1 - s0;
                if denom.abs() < 1e-12 {
                    x
                } else {
                    ((sx - s0) / denom).clamp(0.0, 1.0)
                }
            }
        }
    }

    pub fn map_db_base(&self, peak_db: f64) -> Option<u8> {
        let clean_db = sanitize_f64(peak_db, f64::NEG_INFINITY);
        if !clean_db.is_finite() || clean_db < self.config.noise_floor_db {
            return None;
        }
        let span = self.config.ceiling_db - self.config.noise_floor_db;
        let linear_norm = ((clean_db - self.config.noise_floor_db) / span).clamp(0.0, 1.0);
        let dynamic_norm = apply_dynamics_ratio(linear_norm, self.config.dynamics_ratio);
        let shaped =
            Self::evaluate_curve(self.config.curve, dynamic_norm, self.config.curve_strength);

        let lo = f64::from(self.config.min_velocity);
        let hi = f64::from(self.config.max_velocity);
        let scaled = (lo + shaped * (hi - lo)).round();
        let clamped = scaled.clamp(lo, hi) as u8;
        Some(clamped.clamp(MIN_MIDI_VELOCITY, MAX_MIDI_VELOCITY))
    }

    pub fn map_db_with_humanize(&self, peak_db: f64, rng_state: &mut u64) -> Option<u8> {
        let base = self.map_db_base(peak_db)?;
        if self.config.humanize_vel == 0 {
            return Some(base);
        }
        let spread = i64::from(self.config.humanize_vel);
        let span = (spread * 2 + 1) as u64;
        let raw = splitmix64_next(rng_state) % span;
        let delta = (raw as i64) - spread;
        let adjusted = (i64::from(base) + delta)
            .clamp(
                i64::from(self.config.min_velocity),
                i64::from(self.config.max_velocity),
            )
            .clamp(i64::from(MIN_MIDI_VELOCITY), i64::from(MAX_MIDI_VELOCITY));
        Some(adjusted as u8)
    }

    pub fn map_stream(
        &self,
        events: &[TransientHitEvent],
        seed: u64,
    ) -> Result<Vec<(TransientHitEvent, u8)>, DrumGrooveExtractorError> {
        let mut rng_state = seed;
        let mut mapped = Vec::with_capacity(events.len());
        for &event in events {
            let clean = event.sanitized();
            if let Some(velocity) = self.map_db_with_humanize(clean.peak_db, &mut rng_state) {
                mapped.push((clean, velocity));
            }
        }
        Ok(mapped)
    }
}

fn apply_dynamics_ratio(norm: f64, ratio: f64) -> f64 {
    let x = norm.clamp(0.0, 1.0);
    if (ratio - 1.0).abs() < 1e-9 {
        return x;
    }
    let centered = (x - 0.5) * ratio + 0.5;
    centered.clamp(0.0, 1.0)
}
