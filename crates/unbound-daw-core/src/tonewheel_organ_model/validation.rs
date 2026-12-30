use crate::tonewheel_organ_model::types::{
    ORGAN_DRAWBAR_MAX_STEP, ORGAN_SCHEMA_VERSION, OrganEngineState, OrganManualKind,
    OrganModelError, OrganStudioState, RotaryCabinetConfig,
};

pub(crate) fn normalize_zero(value: f32) -> f32 {
    if value == 0.0 { 0.0 } else { value }
}

fn sanitize_float(value: &mut f32, default: f32, min: f32, max: f32) {
    if !value.is_finite() {
        *value = default;
    }
    *value = normalize_zero(value.clamp(min, max));
}

fn validate_float(
    field: &'static str,
    value: f32,
    min: f32,
    max: f32,
) -> Result<(), OrganModelError> {
    if !value.is_finite() {
        return Err(OrganModelError::NonFiniteFloat { field });
    }
    if !(min..=max).contains(&value) {
        return Err(OrganModelError::InvalidParameterRange { field });
    }
    Ok(())
}

fn validate_drawbars<const N: usize>(
    manual: OrganManualKind,
    drawbars: &[u8; N],
) -> Result<(), OrganModelError> {
    for (idx, &step) in drawbars.iter().enumerate() {
        if step > ORGAN_DRAWBAR_MAX_STEP {
            let index = u8::try_from(idx).unwrap_or(u8::MAX);
            return Err(OrganModelError::InvalidDrawbarStep {
                manual,
                index,
                step,
            });
        }
    }
    Ok(())
}

impl RotaryCabinetConfig {
    pub fn sanitize(&mut self) {
        let defaults = Self::default();
        sanitize_float(&mut self.horn_slow_rpm, defaults.horn_slow_rpm, 20.0, 80.0);
        sanitize_float(
            &mut self.horn_fast_rpm,
            defaults.horn_fast_rpm,
            280.0,
            480.0,
        );
        sanitize_float(&mut self.drum_slow_rpm, defaults.drum_slow_rpm, 20.0, 70.0);
        sanitize_float(
            &mut self.drum_fast_rpm,
            defaults.drum_fast_rpm,
            240.0,
            420.0,
        );
        sanitize_float(&mut self.horn_accel_sec, defaults.horn_accel_sec, 0.2, 4.0);
        sanitize_float(&mut self.horn_decel_sec, defaults.horn_decel_sec, 0.3, 5.0);
        sanitize_float(&mut self.drum_accel_sec, defaults.drum_accel_sec, 1.0, 10.0);
        sanitize_float(&mut self.drum_decel_sec, defaults.drum_decel_sec, 1.5, 12.0);
        sanitize_float(&mut self.crossover_hz, defaults.crossover_hz, 500.0, 1200.0);
        sanitize_float(&mut self.mic_angle_deg, defaults.mic_angle_deg, 30.0, 180.0);
        sanitize_float(&mut self.mic_distance_m, defaults.mic_distance_m, 0.15, 2.5);
        sanitize_float(
            &mut self.room_reflection,
            defaults.room_reflection,
            0.0,
            1.0,
        );
        sanitize_float(&mut self.wet_mix, defaults.wet_mix, 0.0, 1.0);
    }

    pub fn validate(&self) -> Result<(), OrganModelError> {
        validate_float("horn_slow_rpm", self.horn_slow_rpm, 20.0, 80.0)?;
        validate_float("horn_fast_rpm", self.horn_fast_rpm, 280.0, 480.0)?;
        validate_float("drum_slow_rpm", self.drum_slow_rpm, 20.0, 70.0)?;
        validate_float("drum_fast_rpm", self.drum_fast_rpm, 240.0, 420.0)?;
        validate_float("horn_accel_sec", self.horn_accel_sec, 0.2, 4.0)?;
        validate_float("horn_decel_sec", self.horn_decel_sec, 0.3, 5.0)?;
        validate_float("drum_accel_sec", self.drum_accel_sec, 1.0, 10.0)?;
        validate_float("drum_decel_sec", self.drum_decel_sec, 1.5, 12.0)?;
        validate_float("crossover_hz", self.crossover_hz, 500.0, 1200.0)?;
        validate_float("mic_angle_deg", self.mic_angle_deg, 30.0, 180.0)?;
        validate_float("mic_distance_m", self.mic_distance_m, 0.15, 2.5)?;
        validate_float("room_reflection", self.room_reflection, 0.0, 1.0)?;
        validate_float("wet_mix", self.wet_mix, 0.0, 1.0)?;
        Ok(())
    }
}

impl OrganEngineState {
    pub fn sanitize(&mut self) {
        let defaults = Self::default();
        for step in &mut self.upper_drawbars {
            *step = (*step).min(ORGAN_DRAWBAR_MAX_STEP);
        }
        for step in &mut self.lower_drawbars {
            *step = (*step).min(ORGAN_DRAWBAR_MAX_STEP);
        }
        for step in &mut self.pedal_drawbars {
            *step = (*step).min(ORGAN_DRAWBAR_MAX_STEP);
        }
        sanitize_float(
            &mut self.key_click_level,
            defaults.key_click_level,
            0.0,
            1.0,
        );
        sanitize_float(
            &mut self.tonewheel_leakage,
            defaults.tonewheel_leakage,
            0.0,
            1.0,
        );
        sanitize_float(&mut self.condition_age, defaults.condition_age, 0.0, 1.0);
        sanitize_float(&mut self.tube_drive_db, defaults.tube_drive_db, 0.0, 24.0);
        sanitize_float(&mut self.swell_pedal, defaults.swell_pedal, 0.0, 1.0);
        self.rotary.sanitize();
        sanitize_float(
            &mut self.output_trim_db,
            defaults.output_trim_db,
            -24.0,
            12.0,
        );
    }

    pub fn validate(&self) -> Result<(), OrganModelError> {
        validate_drawbars(OrganManualKind::Upper, &self.upper_drawbars)?;
        validate_drawbars(OrganManualKind::Lower, &self.lower_drawbars)?;
        validate_drawbars(OrganManualKind::Pedal, &self.pedal_drawbars)?;
        validate_float("key_click_level", self.key_click_level, 0.0, 1.0)?;
        validate_float("tonewheel_leakage", self.tonewheel_leakage, 0.0, 1.0)?;
        validate_float("condition_age", self.condition_age, 0.0, 1.0)?;
        validate_float("tube_drive_db", self.tube_drive_db, 0.0, 24.0)?;
        validate_float("swell_pedal", self.swell_pedal, 0.0, 1.0)?;
        self.rotary.validate()?;
        validate_float("output_trim_db", self.output_trim_db, -24.0, 12.0)?;
        Ok(())
    }
}

impl OrganStudioState {
    pub fn sanitize(&mut self) {
        self.slot_a.sanitize();
        self.slot_b.sanitize();
        self.selected_drawbar = self.selected_drawbar.min(ORGAN_DRAWBAR_MAX_STEP);
    }

    pub fn validate(&self) -> Result<(), OrganModelError> {
        if self.schema_version != ORGAN_SCHEMA_VERSION {
            return Err(OrganModelError::UnsupportedSchemaVersion(
                self.schema_version,
            ));
        }
        if self.selected_drawbar > ORGAN_DRAWBAR_MAX_STEP {
            return Err(OrganModelError::InvalidParameterRange {
                field: "selected_drawbar",
            });
        }
        self.slot_a.validate()?;
        self.slot_b.validate()?;
        Ok(())
    }
}
