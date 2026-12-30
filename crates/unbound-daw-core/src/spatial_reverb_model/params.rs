use serde::{Deserialize, Serialize};

use super::error::SpatialReverbModelError;
use super::room::{RoomGeometrySpec, WALL_SAFETY_MARGIN_M};

pub const MIN_EAR_SPACING_M: f64 = 0.12;
pub const MAX_EAR_SPACING_M: f64 = 0.24;
pub const DEFAULT_EAR_SPACING_M: f64 = 0.175;

pub const MIN_EARLY_MAX_ORDER: u8 = 1;
pub const MAX_EARLY_MAX_ORDER: u8 = 6;
pub const MIN_EARLY_WINDOW_MS: f64 = 5.0;
pub const MAX_EARLY_WINDOW_MS: f64 = 250.0;
pub const MIN_PRE_DELAY_MS: f64 = 0.0;
pub const MAX_PRE_DELAY_MS: f64 = 250.0;
pub const MIN_AIR_ABSORPTION_SCALE: f64 = 0.0;
pub const MAX_AIR_ABSORPTION_SCALE: f64 = 3.0;
pub const MIN_LEVEL_DB: f64 = -60.0;
pub const MAX_LEVEL_DB: f64 = 12.0;

pub const MIN_RT60_S: f64 = 0.15;
pub const MAX_RT60_S: f64 = 25.0;
pub const MIN_LOW_CROSSOVER_HZ: f64 = 80.0;
pub const MAX_LOW_CROSSOVER_HZ: f64 = 1200.0;
pub const MIN_HIGH_CROSSOVER_HZ: f64 = 1500.0;
pub const MAX_HIGH_CROSSOVER_HZ: f64 = 12000.0;
pub const MIN_DIFFUSION_PCT: f64 = 0.0;
pub const MAX_DIFFUSION_PCT: f64 = 100.0;
pub const MIN_MOD_RATE_HZ: f64 = 0.0;
pub const MAX_MOD_RATE_HZ: f64 = 10.0;
pub const MIN_MOD_DEPTH_CENTS: f64 = 0.0;
pub const MAX_MOD_DEPTH_CENTS: f64 = 50.0;
pub const MIN_STEREO_WIDTH_PCT: f64 = 0.0;
pub const MAX_STEREO_WIDTH_PCT: f64 = 200.0;
pub const MIN_DRY_WET_PCT: f64 = 0.0;
pub const MAX_DRY_WET_PCT: f64 = 100.0;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AcousticPlacementSpec {
    pub source_pos_m: [f64; 3],
    pub listener_pos_m: [f64; 3],
    pub listener_yaw_deg: f64,
    pub ear_spacing_m: f64,
    pub binaural_mode: bool,
}

impl AcousticPlacementSpec {
    pub fn source_listener_distance_m(&self) -> f64 {
        let dx = self.source_pos_m[0] - self.listener_pos_m[0];
        let dy = self.source_pos_m[1] - self.listener_pos_m[1];
        let dz = self.source_pos_m[2] - self.listener_pos_m[2];
        (dx * dx + dy * dy + dz * dz).sqrt()
    }

    pub fn validate_and_clamp(
        &mut self,
        room: &RoomGeometrySpec,
    ) -> Result<(), SpatialReverbModelError> {
        validate_and_clamp_position("source", &mut self.source_pos_m, room)?;
        validate_and_clamp_position("listener", &mut self.listener_pos_m, room)?;

        if !self.listener_yaw_deg.is_finite() {
            return Err(SpatialReverbModelError::NonFiniteValue {
                field: "placement.listener_yaw_deg",
            });
        }
        self.listener_yaw_deg = normalize_yaw_deg(self.listener_yaw_deg);

        if !self.ear_spacing_m.is_finite() {
            return Err(SpatialReverbModelError::NonFiniteValue {
                field: "placement.ear_spacing_m",
            });
        }
        self.ear_spacing_m = self
            .ear_spacing_m
            .clamp(MIN_EAR_SPACING_M, MAX_EAR_SPACING_M);
        Ok(())
    }
}

fn validate_and_clamp_position(
    role: &'static str,
    pos: &mut [f64; 3],
    room: &RoomGeometrySpec,
) -> Result<(), SpatialReverbModelError> {
    let dims = [room.length_m, room.width_m, room.height_m];
    let axes = ["x", "y", "z"];
    let fields = if role == "source" {
        [
            "placement.source_pos_m[0]",
            "placement.source_pos_m[1]",
            "placement.source_pos_m[2]",
        ]
    } else {
        [
            "placement.listener_pos_m[0]",
            "placement.listener_pos_m[1]",
            "placement.listener_pos_m[2]",
        ]
    };

    for idx in 0..3 {
        let value = pos[idx];
        if !value.is_finite() {
            return Err(SpatialReverbModelError::NonFiniteValue { field: fields[idx] });
        }
        let max_dim = dims[idx];
        if value < 0.0 || value > max_dim {
            return Err(SpatialReverbModelError::PositionOutOfRoomBounds {
                role,
                axis: axes[idx],
                value_m: value,
                min_m: 0.0,
                max_m: max_dim,
            });
        }
        let min_safe = WALL_SAFETY_MARGIN_M;
        let max_safe = (max_dim - WALL_SAFETY_MARGIN_M).max(min_safe);
        pos[idx] = value.clamp(min_safe, max_safe);
    }
    Ok(())
}

fn normalize_yaw_deg(deg: f64) -> f64 {
    let mut wrapped = (deg + 180.0).rem_euclid(360.0) - 180.0;
    if wrapped == -180.0 {
        wrapped = 180.0;
    }
    if wrapped == 0.0 { 0.0 } else { wrapped }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EarlyReflectionSpec {
    pub max_order: u8,
    pub early_window_ms: f64,
    pub pre_delay_ms: f64,
    pub air_absorption_scale: f64,
    pub early_level_db: f64,
}

impl EarlyReflectionSpec {
    pub fn validate_and_clamp(&mut self) -> Result<(), SpatialReverbModelError> {
        self.max_order = self
            .max_order
            .clamp(MIN_EARLY_MAX_ORDER, MAX_EARLY_MAX_ORDER);
        self.early_window_ms = clamp_finite(
            "early.early_window_ms",
            self.early_window_ms,
            MIN_EARLY_WINDOW_MS,
            MAX_EARLY_WINDOW_MS,
        )?;
        self.pre_delay_ms = clamp_finite(
            "early.pre_delay_ms",
            self.pre_delay_ms,
            MIN_PRE_DELAY_MS,
            MAX_PRE_DELAY_MS,
        )?;
        self.air_absorption_scale = clamp_finite(
            "early.air_absorption_scale",
            self.air_absorption_scale,
            MIN_AIR_ABSORPTION_SCALE,
            MAX_AIR_ABSORPTION_SCALE,
        )?;
        self.early_level_db = clamp_finite(
            "early.early_level_db",
            self.early_level_db,
            MIN_LEVEL_DB,
            MAX_LEVEL_DB,
        )?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FdnTailSpec {
    pub rt60_low_s: f64,
    pub rt60_mid_s: f64,
    pub rt60_high_s: f64,
    pub low_crossover_hz: f64,
    pub high_crossover_hz: f64,
    pub diffusion_pct: f64,
    pub mod_rate_hz: f64,
    pub mod_depth_cents: f64,
    pub late_level_db: f64,
    pub stereo_width_pct: f64,
    pub dry_wet_pct: f64,
}

impl FdnTailSpec {
    pub fn validate_and_clamp(&mut self) -> Result<(), SpatialReverbModelError> {
        if !self.low_crossover_hz.is_finite() {
            return Err(SpatialReverbModelError::NonFiniteValue {
                field: "tail.low_crossover_hz",
            });
        }
        if !self.high_crossover_hz.is_finite() {
            return Err(SpatialReverbModelError::NonFiniteValue {
                field: "tail.high_crossover_hz",
            });
        }
        if self.low_crossover_hz >= self.high_crossover_hz {
            return Err(SpatialReverbModelError::InvalidCrossoverOrder {
                low_hz: self.low_crossover_hz,
                high_hz: self.high_crossover_hz,
            });
        }

        self.rt60_low_s = clamp_finite("tail.rt60_low_s", self.rt60_low_s, MIN_RT60_S, MAX_RT60_S)?;
        self.rt60_mid_s = clamp_finite("tail.rt60_mid_s", self.rt60_mid_s, MIN_RT60_S, MAX_RT60_S)?;
        self.rt60_high_s =
            clamp_finite("tail.rt60_high_s", self.rt60_high_s, MIN_RT60_S, MAX_RT60_S)?;
        self.low_crossover_hz = self
            .low_crossover_hz
            .clamp(MIN_LOW_CROSSOVER_HZ, MAX_LOW_CROSSOVER_HZ);
        self.high_crossover_hz = self
            .high_crossover_hz
            .clamp(MIN_HIGH_CROSSOVER_HZ, MAX_HIGH_CROSSOVER_HZ);
        self.diffusion_pct = clamp_finite(
            "tail.diffusion_pct",
            self.diffusion_pct,
            MIN_DIFFUSION_PCT,
            MAX_DIFFUSION_PCT,
        )?;
        self.mod_rate_hz = clamp_finite(
            "tail.mod_rate_hz",
            self.mod_rate_hz,
            MIN_MOD_RATE_HZ,
            MAX_MOD_RATE_HZ,
        )?;
        self.mod_depth_cents = clamp_finite(
            "tail.mod_depth_cents",
            self.mod_depth_cents,
            MIN_MOD_DEPTH_CENTS,
            MAX_MOD_DEPTH_CENTS,
        )?;
        self.late_level_db = clamp_finite(
            "tail.late_level_db",
            self.late_level_db,
            MIN_LEVEL_DB,
            MAX_LEVEL_DB,
        )?;
        self.stereo_width_pct = clamp_finite(
            "tail.stereo_width_pct",
            self.stereo_width_pct,
            MIN_STEREO_WIDTH_PCT,
            MAX_STEREO_WIDTH_PCT,
        )?;
        self.dry_wet_pct = clamp_finite(
            "tail.dry_wet_pct",
            self.dry_wet_pct,
            MIN_DRY_WET_PCT,
            MAX_DRY_WET_PCT,
        )?;
        Ok(())
    }
}

fn clamp_finite(
    field: &'static str,
    value: f64,
    min: f64,
    max: f64,
) -> Result<f64, SpatialReverbModelError> {
    if !value.is_finite() {
        return Err(SpatialReverbModelError::NonFiniteValue { field });
    }
    Ok(value.clamp(min, max))
}
