use super::types::{
    DEFAULT_BIAS_DC, DEFAULT_DRIVE_DB, DEFAULT_DYNAMICS_DEPTH, DEFAULT_ENV_ATTACK_MS,
    DEFAULT_ENV_RELEASE_MS, DEFAULT_MIX, DEFAULT_MS_RATIO, DEFAULT_SPLIT_HZ, DEFAULT_TRIM_DB,
    MAX_BIAS_DC, MAX_DRIVE_DB, MAX_DYNAMICS_DEPTH, MAX_ENV_ATTACK_MS, MAX_ENV_RELEASE_MS, MAX_MIX,
    MAX_MS_RATIO, MAX_SPLIT_0_HZ, MAX_SPLIT_1_HZ, MAX_SPLIT_HZ, MAX_TRIM_DB, MIN_BIAS_DC,
    MIN_DRIVE_DB, MIN_DYNAMICS_DEPTH, MIN_ENV_ATTACK_MS, MIN_ENV_RELEASE_MS, MIN_MIX, MIN_MS_RATIO,
    MIN_SPLIT_HZ, MIN_SPLIT_RATIO, MIN_TRIM_DB, SATURATOR_BAND_COUNT, SATURATOR_SCHEMA_VERSION,
    SaturatorBandConfig, SaturatorEngineState, SaturatorModelError, SaturatorStudioState,
};

pub(crate) fn normalize_zero(value: f32) -> f32 {
    if value == 0.0 { 0.0 } else { value }
}

fn sanitize_f32(value: f32, min: f32, max: f32, fallback: f32) -> f32 {
    let finite = if value.is_finite() { value } else { fallback };
    let clamped = if finite < min {
        min
    } else if finite > max {
        max
    } else {
        finite
    };
    normalize_zero(clamped)
}

fn validate_f32(value: f32, min: f32, max: f32) -> Result<(), SaturatorModelError> {
    if !value.is_finite() || value < min || value > max {
        return Err(SaturatorModelError::NonFiniteParameter);
    }
    Ok(())
}

impl SaturatorBandConfig {
    pub fn sanitize(&mut self) {
        self.drive_db = sanitize_f32(self.drive_db, MIN_DRIVE_DB, MAX_DRIVE_DB, DEFAULT_DRIVE_DB);
        self.bias_dc = sanitize_f32(self.bias_dc, MIN_BIAS_DC, MAX_BIAS_DC, DEFAULT_BIAS_DC);
        self.dynamics_depth = sanitize_f32(
            self.dynamics_depth,
            MIN_DYNAMICS_DEPTH,
            MAX_DYNAMICS_DEPTH,
            DEFAULT_DYNAMICS_DEPTH,
        );
        self.env_attack_ms = sanitize_f32(
            self.env_attack_ms,
            MIN_ENV_ATTACK_MS,
            MAX_ENV_ATTACK_MS,
            DEFAULT_ENV_ATTACK_MS,
        );
        self.env_release_ms = sanitize_f32(
            self.env_release_ms,
            MIN_ENV_RELEASE_MS,
            MAX_ENV_RELEASE_MS,
            DEFAULT_ENV_RELEASE_MS,
        );
        self.ms_ratio = sanitize_f32(self.ms_ratio, MIN_MS_RATIO, MAX_MS_RATIO, DEFAULT_MS_RATIO);
        self.band_mix = sanitize_f32(self.band_mix, MIN_MIX, MAX_MIX, DEFAULT_MIX);
        self.output_trim_db = sanitize_f32(
            self.output_trim_db,
            MIN_TRIM_DB,
            MAX_TRIM_DB,
            DEFAULT_TRIM_DB,
        );
    }

    pub fn validate(&self) -> Result<(), SaturatorModelError> {
        validate_f32(self.drive_db, MIN_DRIVE_DB, MAX_DRIVE_DB)?;
        validate_f32(self.bias_dc, MIN_BIAS_DC, MAX_BIAS_DC)?;
        validate_f32(self.dynamics_depth, MIN_DYNAMICS_DEPTH, MAX_DYNAMICS_DEPTH)?;
        validate_f32(self.env_attack_ms, MIN_ENV_ATTACK_MS, MAX_ENV_ATTACK_MS)?;
        validate_f32(self.env_release_ms, MIN_ENV_RELEASE_MS, MAX_ENV_RELEASE_MS)?;
        validate_f32(self.ms_ratio, MIN_MS_RATIO, MAX_MS_RATIO)?;
        validate_f32(self.band_mix, MIN_MIX, MAX_MIX)?;
        validate_f32(self.output_trim_db, MIN_TRIM_DB, MAX_TRIM_DB)?;
        Ok(())
    }
}

impl SaturatorEngineState {
    pub fn sanitize(&mut self) {
        let s0 = sanitize_f32(
            self.split_hz[0],
            MIN_SPLIT_HZ,
            MAX_SPLIT_0_HZ,
            DEFAULT_SPLIT_HZ[0],
        );
        let min_s1 = s0 * MIN_SPLIT_RATIO;
        let s1 = sanitize_f32(
            self.split_hz[1],
            min_s1,
            MAX_SPLIT_1_HZ,
            DEFAULT_SPLIT_HZ[1],
        );
        let min_s2 = s1 * MIN_SPLIT_RATIO;
        let s2 = sanitize_f32(self.split_hz[2], min_s2, MAX_SPLIT_HZ, DEFAULT_SPLIT_HZ[2]);
        self.split_hz = [s0, s1, s2];

        for band in &mut self.bands {
            band.sanitize();
        }

        self.input_trim_db = sanitize_f32(
            self.input_trim_db,
            MIN_TRIM_DB,
            MAX_TRIM_DB,
            DEFAULT_TRIM_DB,
        );
        self.output_trim_db = sanitize_f32(
            self.output_trim_db,
            MIN_TRIM_DB,
            MAX_TRIM_DB,
            DEFAULT_TRIM_DB,
        );
        self.global_mix = sanitize_f32(self.global_mix, MIN_MIX, MAX_MIX, DEFAULT_MIX);
    }

    pub fn validate(&self) -> Result<(), SaturatorModelError> {
        let [s0, s1, s2] = self.split_hz;
        validate_f32(s0, MIN_SPLIT_HZ, MAX_SPLIT_0_HZ)?;
        validate_f32(s1, MIN_SPLIT_HZ, MAX_SPLIT_1_HZ)?;
        validate_f32(s2, MIN_SPLIT_HZ, MAX_SPLIT_HZ)?;
        if s1 < s0 * MIN_SPLIT_RATIO || s2 < s1 * MIN_SPLIT_RATIO {
            return Err(SaturatorModelError::NonFiniteParameter);
        }

        for band in &self.bands {
            band.validate()?;
        }

        validate_f32(self.input_trim_db, MIN_TRIM_DB, MAX_TRIM_DB)?;
        validate_f32(self.output_trim_db, MIN_TRIM_DB, MAX_TRIM_DB)?;
        validate_f32(self.global_mix, MIN_MIX, MAX_MIX)?;
        Ok(())
    }
}

impl SaturatorStudioState {
    pub fn sanitize(&mut self) {
        self.slot_a.sanitize();
        self.slot_b.sanitize();
        let max_band = (SATURATOR_BAND_COUNT - 1) as u8;
        if self.selected_band > max_band {
            self.selected_band = max_band;
        }
    }

    pub fn validate(&self) -> Result<(), SaturatorModelError> {
        if self.schema_version != SATURATOR_SCHEMA_VERSION {
            return Err(SaturatorModelError::UnsupportedSchemaVersion(
                self.schema_version,
            ));
        }
        if usize::from(self.selected_band) >= SATURATOR_BAND_COUNT {
            return Err(SaturatorModelError::NonFiniteParameter);
        }
        self.slot_a.validate()?;
        self.slot_b.validate()?;
        Ok(())
    }
}
