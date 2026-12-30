use super::EPNO_SCHEMA_VERSION;
use super::types::{
    ElectricPianoEngineState, ElectricPianoModelError, ElectricPianoStudioState,
    HammerActionConfig, PickupGeometryConfig, PreampTremoloConfig,
};

const MIN_PREVIEW_NOTE: u8 = 21;
const MAX_PREVIEW_NOTE: u8 = 108;

fn sanitize_f32(value: f32, default: f32, min: f32, max: f32) -> f32 {
    let finite = if value.is_finite() { value } else { default };
    let clamped = finite.clamp(min, max);
    if clamped == 0.0 { 0.0 } else { clamped }
}

fn validate_f32(
    value: f32,
    min: f32,
    max: f32,
    field: &'static str,
) -> Result<(), ElectricPianoModelError> {
    if !value.is_finite() {
        return Err(ElectricPianoModelError::NonFiniteFloat { field });
    }
    if !(min..=max).contains(&value) {
        return Err(ElectricPianoModelError::InvalidParameterRange { field });
    }
    Ok(())
}

impl PickupGeometryConfig {
    pub fn sanitize(&mut self) {
        let defaults = Self::default();
        self.horizontal_offset = sanitize_f32(
            self.horizontal_offset,
            defaults.horizontal_offset,
            -1.0,
            1.0,
        );
        self.vertical_distance =
            sanitize_f32(self.vertical_distance, defaults.vertical_distance, 0.1, 1.0);
        self.pickup_bias = sanitize_f32(self.pickup_bias, defaults.pickup_bias, -0.5, 0.5);
    }

    pub fn validate(&self) -> Result<(), ElectricPianoModelError> {
        validate_f32(
            self.horizontal_offset,
            -1.0,
            1.0,
            "pickup.horizontal_offset",
        )?;
        validate_f32(self.vertical_distance, 0.1, 1.0, "pickup.vertical_distance")?;
        validate_f32(self.pickup_bias, -0.5, 0.5, "pickup.pickup_bias")?;
        Ok(())
    }
}

impl HammerActionConfig {
    pub fn sanitize(&mut self) {
        let defaults = Self::default();
        self.hammer_hardness =
            sanitize_f32(self.hammer_hardness, defaults.hammer_hardness, 0.0, 1.0);
        self.bell_mix = sanitize_f32(self.bell_mix, defaults.bell_mix, 0.0, 1.0);
        self.damper_noise_level = sanitize_f32(
            self.damper_noise_level,
            defaults.damper_noise_level,
            0.0,
            1.0,
        );
        self.mechanical_click =
            sanitize_f32(self.mechanical_click, defaults.mechanical_click, 0.0, 1.0);
        self.velocity_curve = sanitize_f32(self.velocity_curve, defaults.velocity_curve, -1.0, 1.0);
        self.key_release_decay_ms = sanitize_f32(
            self.key_release_decay_ms,
            defaults.key_release_decay_ms,
            20.0,
            450.0,
        );
    }

    pub fn validate(&self) -> Result<(), ElectricPianoModelError> {
        validate_f32(self.hammer_hardness, 0.0, 1.0, "action.hammer_hardness")?;
        validate_f32(self.bell_mix, 0.0, 1.0, "action.bell_mix")?;
        validate_f32(
            self.damper_noise_level,
            0.0,
            1.0,
            "action.damper_noise_level",
        )?;
        validate_f32(self.mechanical_click, 0.0, 1.0, "action.mechanical_click")?;
        validate_f32(self.velocity_curve, -1.0, 1.0, "action.velocity_curve")?;
        validate_f32(
            self.key_release_decay_ms,
            20.0,
            450.0,
            "action.key_release_decay_ms",
        )?;
        Ok(())
    }
}

impl PreampTremoloConfig {
    pub fn sanitize(&mut self) {
        let defaults = Self::default();
        self.drive_db = sanitize_f32(self.drive_db, defaults.drive_db, 0.0, 24.0);
        self.bass_db = sanitize_f32(self.bass_db, defaults.bass_db, -12.0, 12.0);
        self.treble_db = sanitize_f32(self.treble_db, defaults.treble_db, -12.0, 12.0);
        self.tremolo_rate_hz =
            sanitize_f32(self.tremolo_rate_hz, defaults.tremolo_rate_hz, 0.5, 14.0);
        self.tremolo_depth = sanitize_f32(self.tremolo_depth, defaults.tremolo_depth, 0.0, 1.0);
        self.stereo_spread = sanitize_f32(self.stereo_spread, defaults.stereo_spread, 0.0, 1.0);
    }

    pub fn validate(&self) -> Result<(), ElectricPianoModelError> {
        validate_f32(self.drive_db, 0.0, 24.0, "preamp.drive_db")?;
        validate_f32(self.bass_db, -12.0, 12.0, "preamp.bass_db")?;
        validate_f32(self.treble_db, -12.0, 12.0, "preamp.treble_db")?;
        validate_f32(self.tremolo_rate_hz, 0.5, 14.0, "preamp.tremolo_rate_hz")?;
        validate_f32(self.tremolo_depth, 0.0, 1.0, "preamp.tremolo_depth")?;
        validate_f32(self.stereo_spread, 0.0, 1.0, "preamp.stereo_spread")?;
        Ok(())
    }
}

impl ElectricPianoEngineState {
    pub fn sanitize(&mut self) {
        let defaults = Self::default();
        self.pickup.sanitize();
        self.action.sanitize();
        self.preamp.sanitize();
        self.decay_scale = sanitize_f32(self.decay_scale, defaults.decay_scale, 0.3, 2.5);
        self.stereo_width = sanitize_f32(self.stereo_width, defaults.stereo_width, 0.0, 1.0);
        self.tuning_cents = sanitize_f32(self.tuning_cents, defaults.tuning_cents, -50.0, 50.0);
        self.output_trim_db =
            sanitize_f32(self.output_trim_db, defaults.output_trim_db, -24.0, 12.0);
    }

    pub fn validate(&self) -> Result<(), ElectricPianoModelError> {
        self.pickup.validate()?;
        self.action.validate()?;
        self.preamp.validate()?;
        validate_f32(self.decay_scale, 0.3, 2.5, "decay_scale")?;
        validate_f32(self.stereo_width, 0.0, 1.0, "stereo_width")?;
        validate_f32(self.tuning_cents, -50.0, 50.0, "tuning_cents")?;
        validate_f32(self.output_trim_db, -24.0, 12.0, "output_trim_db")?;
        Ok(())
    }
}

impl ElectricPianoStudioState {
    pub fn sanitize(&mut self) {
        self.slot_a.sanitize();
        self.slot_b.sanitize();
        self.selected_preview_note = self
            .selected_preview_note
            .clamp(MIN_PREVIEW_NOTE, MAX_PREVIEW_NOTE);
    }

    pub fn validate(&self) -> Result<(), ElectricPianoModelError> {
        if self.schema_version != EPNO_SCHEMA_VERSION {
            return Err(ElectricPianoModelError::UnsupportedSchemaVersion(
                self.schema_version,
            ));
        }
        if !(MIN_PREVIEW_NOTE..=MAX_PREVIEW_NOTE).contains(&self.selected_preview_note) {
            return Err(ElectricPianoModelError::InvalidParameterRange {
                field: "selected_preview_note",
            });
        }
        self.slot_a.validate()?;
        self.slot_b.validate()?;
        Ok(())
    }
}
