use serde::{Deserialize, Serialize};

use crate::autosave::fnv1a_64;

use super::{PlannerError, WAVETABLE_FRAMES};

pub const MAX_PLANNED_GRAINS: usize = 65_536;
const MAX_DENSITY_HZ: f64 = 1000.0;
const MAX_DURATION_SEC: f64 = 3600.0;
const MAX_PITCH_SPRAY_CENTS: f64 = 2400.0;
const ONSET_JITTER_RATIO: f64 = 0.2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SplitMix64 {
    state: u64,
}

impl SplitMix64 {
    pub const fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    pub fn next_f64_unit(&mut self) -> f64 {
        let bits = self.next_u64() >> 11;
        (bits as f64) * (1.0 / ((1u64 << 53) as f64))
    }

    pub fn next_f64_bipolar(&mut self) -> f64 {
        self.next_f64_unit() * 2.0 - 1.0
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlannedGrainEvent {
    pub grain_index: usize,
    pub onset_sample: u64,
    pub onset_sec: f64,
    pub table_position_norm: f64,
    pub frame_index: f64,
    pub pitch_offset_cents: f64,
    pub pan: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GrainTrajectoryPlan {
    pub seed: u64,
    pub duration_sec: f64,
    pub sample_rate: u32,
    pub density_hz: f64,
    pub events: Vec<PlannedGrainEvent>,
    pub plan_hash_fnv1a64: u64,
}

pub fn try_plan_grain_cloud_trajectory(
    seed: u64,
    duration_sec: f64,
    sample_rate: u32,
    density_hz: f64,
    pos_norm: f64,
    pos_spray: f64,
    pitch_spray_cents: f64,
) -> Result<GrainTrajectoryPlan, PlannerError> {
    if !duration_sec.is_finite() || duration_sec <= 0.0 || duration_sec > MAX_DURATION_SEC {
        return Err(PlannerError::InvalidTrajectoryParam {
            field: "duration_sec",
        });
    }
    if sample_rate == 0 {
        return Err(PlannerError::InvalidTrajectoryParam {
            field: "sample_rate",
        });
    }
    if !density_hz.is_finite() || density_hz <= 0.0 || density_hz > MAX_DENSITY_HZ {
        return Err(PlannerError::InvalidTrajectoryParam {
            field: "density_hz",
        });
    }
    if !pos_norm.is_finite() || !(0.0..=1.0).contains(&pos_norm) {
        return Err(PlannerError::InvalidTrajectoryParam { field: "pos_norm" });
    }
    if !pos_spray.is_finite() || !(0.0..=1.0).contains(&pos_spray) {
        return Err(PlannerError::InvalidTrajectoryParam { field: "pos_spray" });
    }
    if !pitch_spray_cents.is_finite() || !(0.0..=MAX_PITCH_SPRAY_CENTS).contains(&pitch_spray_cents)
    {
        return Err(PlannerError::InvalidTrajectoryParam {
            field: "pitch_spray_cents",
        });
    }
    Ok(plan_grain_cloud_trajectory(
        seed,
        duration_sec,
        sample_rate,
        density_hz,
        pos_norm,
        pos_spray,
        pitch_spray_cents,
    ))
}

pub fn plan_grain_cloud_trajectory(
    seed: u64,
    duration_sec: f64,
    sample_rate: u32,
    density_hz: f64,
    pos_norm: f64,
    pos_spray: f64,
    pitch_spray_cents: f64,
) -> GrainTrajectoryPlan {
    let valid_duration = if duration_sec.is_finite() && duration_sec > 0.0 {
        duration_sec.min(MAX_DURATION_SEC)
    } else {
        0.0
    };
    let valid_density = if density_hz.is_finite() && density_hz > 0.0 {
        density_hz.min(MAX_DENSITY_HZ)
    } else {
        0.0
    };
    let safe_pos = if pos_norm.is_finite() {
        pos_norm.clamp(0.0, 1.0)
    } else {
        0.5
    };
    let safe_pos_spray = if pos_spray.is_finite() {
        pos_spray.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let safe_pitch_spray = if pitch_spray_cents.is_finite() {
        pitch_spray_cents.clamp(0.0, MAX_PITCH_SPRAY_CENTS)
    } else {
        0.0
    };

    if valid_duration <= 0.0 || valid_density <= 0.0 || sample_rate == 0 {
        let events = Vec::new();
        let plan_hash_fnv1a64 =
            compute_plan_hash(seed, valid_duration, sample_rate, valid_density, &events);
        return GrainTrajectoryPlan {
            seed,
            duration_sec: valid_duration,
            sample_rate,
            density_hz: valid_density,
            events,
            plan_hash_fnv1a64,
        };
    }

    let mut rng = SplitMix64::new(seed);
    let interval_sec = 1.0 / valid_density;
    let total_samples = (valid_duration * (sample_rate as f64)).round() as u64;
    let max_frame_f64 = (WAVETABLE_FRAMES - 1) as f64;
    let mut events = Vec::new();
    let mut cursor_sec = 0.0_f64;
    let mut last_onset_sample = 0_u64;

    while cursor_sec < valid_duration && events.len() < MAX_PLANNED_GRAINS {
        let jitter = rng.next_f64_bipolar() * interval_sec * ONSET_JITTER_RATIO;
        let onset_sec = (cursor_sec + jitter).clamp(0.0, valid_duration);
        let raw_sample = (onset_sec * (sample_rate as f64)).round() as u64;
        let onset_sample = raw_sample.max(last_onset_sample).min(total_samples);
        last_onset_sample = onset_sample;

        let pos_delta = rng.next_f64_bipolar() * safe_pos_spray * 0.5;
        let table_position_norm = (safe_pos + pos_delta).clamp(0.0, 1.0);
        let frame_index = table_position_norm * max_frame_f64;
        let pitch_offset_cents = rng.next_f64_bipolar() * safe_pitch_spray;
        let pan = rng.next_f64_bipolar().clamp(-1.0, 1.0);

        events.push(PlannedGrainEvent {
            grain_index: events.len(),
            onset_sample,
            onset_sec: (onset_sample as f64) / (sample_rate as f64),
            table_position_norm,
            frame_index,
            pitch_offset_cents,
            pan,
        });

        cursor_sec += interval_sec;
    }

    let plan_hash_fnv1a64 =
        compute_plan_hash(seed, valid_duration, sample_rate, valid_density, &events);

    GrainTrajectoryPlan {
        seed,
        duration_sec: valid_duration,
        sample_rate,
        density_hz: valid_density,
        events,
        plan_hash_fnv1a64,
    }
}

fn canonical_f64_bits(val: f64) -> u64 {
    if val == 0.0 {
        0.0_f64.to_bits()
    } else {
        val.to_bits()
    }
}

fn compute_plan_hash(
    seed: u64,
    duration_sec: f64,
    sample_rate: u32,
    density_hz: f64,
    events: &[PlannedGrainEvent],
) -> u64 {
    let mut bytes = Vec::with_capacity(28 + events.len() * 56);
    bytes.extend_from_slice(&seed.to_le_bytes());
    bytes.extend_from_slice(&canonical_f64_bits(duration_sec).to_le_bytes());
    bytes.extend_from_slice(&sample_rate.to_le_bytes());
    bytes.extend_from_slice(&canonical_f64_bits(density_hz).to_le_bytes());
    for ev in events {
        bytes.extend_from_slice(&(ev.grain_index as u64).to_le_bytes());
        bytes.extend_from_slice(&ev.onset_sample.to_le_bytes());
        bytes.extend_from_slice(&canonical_f64_bits(ev.onset_sec).to_le_bytes());
        bytes.extend_from_slice(&canonical_f64_bits(ev.table_position_norm).to_le_bytes());
        bytes.extend_from_slice(&canonical_f64_bits(ev.frame_index).to_le_bytes());
        bytes.extend_from_slice(&canonical_f64_bits(ev.pitch_offset_cents).to_le_bytes());
        bytes.extend_from_slice(&canonical_f64_bits(ev.pan).to_le_bytes());
    }
    fnv1a_64(&bytes)
}
