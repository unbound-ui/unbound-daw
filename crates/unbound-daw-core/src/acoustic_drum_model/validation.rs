use crate::acoustic_drum_model::types::{
    ACDRUM_MIC_BUS_COUNT, ACDRUM_PIECE_COUNT, ACDRUM_SCHEMA_VERSION, AcousticDrumEngineState,
    AcousticDrumModelError, AcousticDrumStudioState, DEFAULT_PRESET_ID, DrumPieceConfig,
    DrumPieceId, MicBusId, MicChannelConfig, StudioMicGeometryConfig,
};

pub const MIN_PIECE_GAIN_DB: f32 = -36.0;
pub const MAX_PIECE_GAIN_DB: f32 = 12.0;
pub const MIN_HPF_HZ: f32 = 20.0;
pub const MAX_HPF_HZ: f32 = 400.0;
pub const MIN_OVERHEAD_HEIGHT_M: f32 = 1.2;
pub const MAX_OVERHEAD_HEIGHT_M: f32 = 3.5;
pub const MIN_OVERHEAD_SPREAD_M: f32 = 0.2;
pub const MAX_OVERHEAD_SPREAD_M: f32 = 3.0;
pub const MIN_ROOM_DISTANCE_M: f32 = 1.5;
pub const MAX_ROOM_DISTANCE_M: f32 = 12.0;
pub const MIN_ROOM_WIDTH_M: f32 = 0.5;
pub const MAX_ROOM_WIDTH_M: f32 = 10.0;
pub const MIN_ROOM_DECAY_S: f32 = 0.1;
pub const MAX_ROOM_DECAY_S: f32 = 4.5;
pub const MIN_MASTER_OUTPUT_DB: f32 = -36.0;
pub const MAX_MASTER_OUTPUT_DB: f32 = 12.0;
pub const MIN_BLEED_SCALE: f32 = 0.0;
pub const MAX_BLEED_SCALE: f32 = 1.5;
pub const MIN_VELOCITY_CURVE: f32 = 0.25;
pub const MAX_VELOCITY_CURVE: f32 = 4.0;

#[must_use]
fn sanitize_f32(value: f32, fallback: f32, min: f32, max: f32) -> f32 {
    let finite = if value.is_finite() { value } else { fallback };
    let clamped = finite.clamp(min, max);
    if clamped == 0.0 { 0.0 } else { clamped }
}

fn check_geometry_field(
    name: &str,
    value: f32,
    min: f32,
    max: f32,
) -> Result<(), AcousticDrumModelError> {
    if !value.is_finite() {
        return Err(AcousticDrumModelError::InvalidGeometry(format!(
            "{name} must be finite"
        )));
    }
    if !(min..=max).contains(&value) {
        return Err(AcousticDrumModelError::InvalidGeometry(format!(
            "{name} ({value}) must be within [{min}, {max}]"
        )));
    }
    Ok(())
}

pub fn validate_geometry(geometry: &StudioMicGeometryConfig) -> Result<(), AcousticDrumModelError> {
    check_geometry_field(
        "overhead_height_m",
        geometry.overhead_height_m,
        MIN_OVERHEAD_HEIGHT_M,
        MAX_OVERHEAD_HEIGHT_M,
    )?;
    check_geometry_field(
        "overhead_spread_m",
        geometry.overhead_spread_m,
        MIN_OVERHEAD_SPREAD_M,
        MAX_OVERHEAD_SPREAD_M,
    )?;
    check_geometry_field(
        "room_distance_m",
        geometry.room_distance_m,
        MIN_ROOM_DISTANCE_M,
        MAX_ROOM_DISTANCE_M,
    )?;
    check_geometry_field(
        "room_width_m",
        geometry.room_width_m,
        MIN_ROOM_WIDTH_M,
        MAX_ROOM_WIDTH_M,
    )?;
    check_geometry_field(
        "room_decay_s",
        geometry.room_decay_s,
        MIN_ROOM_DECAY_S,
        MAX_ROOM_DECAY_S,
    )?;
    Ok(())
}

impl DrumPieceConfig {
    #[must_use]
    pub fn sanitized(&self, expected_piece: DrumPieceId) -> Self {
        let defaults = Self::default_for_piece(expected_piece);
        let (min_hz, max_hz) = expected_piece.tuning_range_hz();
        Self {
            piece_id: expected_piece,
            tuning_hz: sanitize_f32(self.tuning_hz, defaults.tuning_hz, min_hz, max_hz),
            shell_material: self.shell_material,
            damping: sanitize_f32(self.damping, defaults.damping, 0.0, 1.0),
            strike_radius: sanitize_f32(self.strike_radius, defaults.strike_radius, 0.0, 1.0),
            snare_wire_tension: sanitize_f32(
                self.snare_wire_tension,
                defaults.snare_wire_tension,
                0.0,
                1.0,
            ),
            snare_sympathetic_gain: sanitize_f32(
                self.snare_sympathetic_gain,
                defaults.snare_sympathetic_gain,
                0.0,
                1.0,
            ),
            hihat_openness: sanitize_f32(self.hihat_openness, defaults.hihat_openness, 0.0, 1.0),
            piece_gain_db: sanitize_f32(
                self.piece_gain_db,
                defaults.piece_gain_db,
                MIN_PIECE_GAIN_DB,
                MAX_PIECE_GAIN_DB,
            ),
            piece_pan: sanitize_f32(self.piece_pan, defaults.piece_pan, -1.0, 1.0),
            muted: self.muted,
        }
    }
}

impl MicChannelConfig {
    #[must_use]
    pub fn sanitized(&self, expected_mic: MicBusId) -> Self {
        let defaults = Self::default_for_mic(expected_mic);
        Self {
            mic_id: expected_mic,
            gain_db: sanitize_f32(
                self.gain_db,
                defaults.gain_db,
                MIN_PIECE_GAIN_DB,
                MAX_PIECE_GAIN_DB,
            ),
            pan: sanitize_f32(self.pan, defaults.pan, -1.0, 1.0),
            phase_invert: self.phase_invert,
            hpf_hz: sanitize_f32(self.hpf_hz, defaults.hpf_hz, MIN_HPF_HZ, MAX_HPF_HZ),
            bleed_amount: sanitize_f32(self.bleed_amount, defaults.bleed_amount, 0.0, 1.0),
            muted: self.muted,
            solo: self.solo,
        }
    }
}

impl StudioMicGeometryConfig {
    #[must_use]
    pub fn sanitized(&self) -> Self {
        let defaults = Self::default_geometry();
        Self {
            overhead_height_m: sanitize_f32(
                self.overhead_height_m,
                defaults.overhead_height_m,
                MIN_OVERHEAD_HEIGHT_M,
                MAX_OVERHEAD_HEIGHT_M,
            ),
            overhead_spread_m: sanitize_f32(
                self.overhead_spread_m,
                defaults.overhead_spread_m,
                MIN_OVERHEAD_SPREAD_M,
                MAX_OVERHEAD_SPREAD_M,
            ),
            room_distance_m: sanitize_f32(
                self.room_distance_m,
                defaults.room_distance_m,
                MIN_ROOM_DISTANCE_M,
                MAX_ROOM_DISTANCE_M,
            ),
            room_width_m: sanitize_f32(
                self.room_width_m,
                defaults.room_width_m,
                MIN_ROOM_WIDTH_M,
                MAX_ROOM_WIDTH_M,
            ),
            room_profile: self.room_profile,
            room_decay_s: sanitize_f32(
                self.room_decay_s,
                defaults.room_decay_s,
                MIN_ROOM_DECAY_S,
                MAX_ROOM_DECAY_S,
            ),
        }
    }

    pub fn validate(&self) -> Result<(), AcousticDrumModelError> {
        validate_geometry(self)
    }
}

impl AcousticDrumEngineState {
    #[must_use]
    pub fn sanitized(&self) -> Self {
        let defaults = Self::default_engine();
        let pieces: [DrumPieceConfig; ACDRUM_PIECE_COUNT] =
            core::array::from_fn(|idx| self.pieces[idx].sanitized(DrumPieceId::ALL[idx]));
        let mics: [MicChannelConfig; ACDRUM_MIC_BUS_COUNT] =
            core::array::from_fn(|idx| self.mics[idx].sanitized(MicBusId::ALL[idx]));
        Self {
            pieces,
            mics,
            geometry: self.geometry.sanitized(),
            master_drive: sanitize_f32(self.master_drive, defaults.master_drive, 0.0, 1.0),
            master_output_db: sanitize_f32(
                self.master_output_db,
                defaults.master_output_db,
                MIN_MASTER_OUTPUT_DB,
                MAX_MASTER_OUTPUT_DB,
            ),
            global_bleed_scale: sanitize_f32(
                self.global_bleed_scale,
                defaults.global_bleed_scale,
                MIN_BLEED_SCALE,
                MAX_BLEED_SCALE,
            ),
            velocity_curve: sanitize_f32(
                self.velocity_curve,
                defaults.velocity_curve,
                MIN_VELOCITY_CURVE,
                MAX_VELOCITY_CURVE,
            ),
        }
    }
}

impl AcousticDrumStudioState {
    #[must_use]
    pub fn sanitized(&self) -> Self {
        let trimmed_preset = self.active_preset_id.trim();
        let active_preset_id = if trimmed_preset.is_empty() {
            DEFAULT_PRESET_ID.to_string()
        } else {
            trimmed_preset.to_string()
        };
        Self {
            schema_version: ACDRUM_SCHEMA_VERSION,
            active_slot: self.active_slot,
            active_preset_id,
            selected_piece: self.selected_piece,
            slot_a: self.slot_a.sanitized(),
            slot_b: self.slot_b.sanitized(),
        }
    }
}
