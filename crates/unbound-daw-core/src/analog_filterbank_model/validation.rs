use crate::analog_filterbank_model::types::{
    ANAFILT_NODE_COUNT, ANAFILT_SCHEMA_VERSION, ANAFILT_STEP_COUNT, AnalogFilterModelError,
    AnalogFilterbankEngineState, AnalogFilterbankStudioState, EnvelopeFollowerConfig,
    FilterLfoConfig, FilterNodeConfig, StepFilterSeqConfig,
};

fn normalize_zero(value: f32) -> f32 {
    if value == 0.0 { 0.0 } else { value }
}

fn sanitize_f32(value: f32, default: f32, min: f32, max: f32) -> f32 {
    let finite = if value.is_finite() { value } else { default };
    normalize_zero(finite.clamp(min, max))
}

fn validate_f32(
    value: f32,
    min: f32,
    max: f32,
    field: &'static str,
) -> Result<(), AnalogFilterModelError> {
    if !value.is_finite() {
        return Err(AnalogFilterModelError::NonFiniteFloat { field });
    }
    if !(min..=max).contains(&value) {
        return Err(AnalogFilterModelError::InvalidParameterRange { field });
    }
    Ok(())
}

impl FilterNodeConfig {
    pub fn sanitize(&mut self) {
        let defaults = Self::default();
        self.cutoff_hz = sanitize_f32(self.cutoff_hz, defaults.cutoff_hz, 20.0, 20_000.0);
        self.resonance = sanitize_f32(self.resonance, defaults.resonance, 0.0, 0.99);
        self.drive_db = sanitize_f32(self.drive_db, defaults.drive_db, 0.0, 24.0);
        self.sem_morph = sanitize_f32(self.sem_morph, defaults.sem_morph, 0.0, 1.0);
        self.vowel_morph = sanitize_f32(self.vowel_morph, defaults.vowel_morph, 0.0, 4.0);
        self.pan = sanitize_f32(self.pan, defaults.pan, -1.0, 1.0);
        self.gain_db = sanitize_f32(self.gain_db, defaults.gain_db, -24.0, 12.0);
        self.env_mod_depth = sanitize_f32(self.env_mod_depth, defaults.env_mod_depth, -1.0, 1.0);
        self.lfo_mod_depth = sanitize_f32(self.lfo_mod_depth, defaults.lfo_mod_depth, -1.0, 1.0);
        self.step_mod_depth = sanitize_f32(self.step_mod_depth, defaults.step_mod_depth, -1.0, 1.0);
    }

    pub fn validate(&self) -> Result<(), AnalogFilterModelError> {
        validate_f32(self.cutoff_hz, 20.0, 20_000.0, "cutoff_hz")?;
        validate_f32(self.resonance, 0.0, 0.99, "resonance")?;
        validate_f32(self.drive_db, 0.0, 24.0, "drive_db")?;
        validate_f32(self.sem_morph, 0.0, 1.0, "sem_morph")?;
        validate_f32(self.vowel_morph, 0.0, 4.0, "vowel_morph")?;
        validate_f32(self.pan, -1.0, 1.0, "pan")?;
        validate_f32(self.gain_db, -24.0, 12.0, "gain_db")?;
        validate_f32(self.env_mod_depth, -1.0, 1.0, "env_mod_depth")?;
        validate_f32(self.lfo_mod_depth, -1.0, 1.0, "lfo_mod_depth")?;
        validate_f32(self.step_mod_depth, -1.0, 1.0, "step_mod_depth")?;
        Ok(())
    }

    pub(crate) fn normalize_zeros(&mut self) {
        self.cutoff_hz = normalize_zero(self.cutoff_hz);
        self.resonance = normalize_zero(self.resonance);
        self.drive_db = normalize_zero(self.drive_db);
        self.sem_morph = normalize_zero(self.sem_morph);
        self.vowel_morph = normalize_zero(self.vowel_morph);
        self.pan = normalize_zero(self.pan);
        self.gain_db = normalize_zero(self.gain_db);
        self.env_mod_depth = normalize_zero(self.env_mod_depth);
        self.lfo_mod_depth = normalize_zero(self.lfo_mod_depth);
        self.step_mod_depth = normalize_zero(self.step_mod_depth);
    }
}

impl EnvelopeFollowerConfig {
    pub fn sanitize(&mut self) {
        let defaults = Self::default();
        self.attack_ms = sanitize_f32(self.attack_ms, defaults.attack_ms, 1.0, 150.0);
        self.release_ms = sanitize_f32(self.release_ms, defaults.release_ms, 10.0, 1200.0);
        self.sensitivity = sanitize_f32(self.sensitivity, defaults.sensitivity, 0.0, 2.0);
        self.sidechain_highpass_hz = sanitize_f32(
            self.sidechain_highpass_hz,
            defaults.sidechain_highpass_hz,
            20.0,
            2000.0,
        );
    }

    pub fn validate(&self) -> Result<(), AnalogFilterModelError> {
        validate_f32(self.attack_ms, 1.0, 150.0, "attack_ms")?;
        validate_f32(self.release_ms, 10.0, 1200.0, "release_ms")?;
        validate_f32(self.sensitivity, 0.0, 2.0, "sensitivity")?;
        validate_f32(
            self.sidechain_highpass_hz,
            20.0,
            2000.0,
            "sidechain_highpass_hz",
        )?;
        Ok(())
    }

    pub(crate) fn normalize_zeros(&mut self) {
        self.attack_ms = normalize_zero(self.attack_ms);
        self.release_ms = normalize_zero(self.release_ms);
        self.sensitivity = normalize_zero(self.sensitivity);
        self.sidechain_highpass_hz = normalize_zero(self.sidechain_highpass_hz);
    }
}

impl FilterLfoConfig {
    pub fn sanitize(&mut self) {
        let defaults = Self::default();
        self.rate_hz = sanitize_f32(self.rate_hz, defaults.rate_hz, 0.05, 20.0);
        self.sync_division_index = self.sync_division_index.min(15);
        self.stereo_phase_deg =
            sanitize_f32(self.stereo_phase_deg, defaults.stereo_phase_deg, 0.0, 360.0);
    }

    pub fn validate(&self) -> Result<(), AnalogFilterModelError> {
        validate_f32(self.rate_hz, 0.05, 20.0, "rate_hz")?;
        if self.sync_division_index > 15 {
            return Err(AnalogFilterModelError::InvalidParameterRange {
                field: "sync_division_index",
            });
        }
        validate_f32(self.stereo_phase_deg, 0.0, 360.0, "stereo_phase_deg")?;
        Ok(())
    }

    pub(crate) fn normalize_zeros(&mut self) {
        self.rate_hz = normalize_zero(self.rate_hz);
        self.stereo_phase_deg = normalize_zero(self.stereo_phase_deg);
    }
}

impl StepFilterSeqConfig {
    pub fn sanitize(&mut self) {
        let defaults = Self::default();
        self.active_steps = self.active_steps.clamp(2, ANAFILT_STEP_COUNT as u8);
        self.rate_division_index = self.rate_division_index.min(11);
        self.glide_ms = sanitize_f32(self.glide_ms, defaults.glide_ms, 0.0, 250.0);
        self.swing = sanitize_f32(self.swing, defaults.swing, 0.0, 0.75);
        for step in &mut self.steps {
            *step = sanitize_f32(*step, 0.0, -1.0, 1.0);
        }
    }

    pub fn validate(&self) -> Result<(), AnalogFilterModelError> {
        if !(2..=ANAFILT_STEP_COUNT as u8).contains(&self.active_steps) {
            return Err(AnalogFilterModelError::InvalidParameterRange {
                field: "active_steps",
            });
        }
        if self.rate_division_index > 11 {
            return Err(AnalogFilterModelError::InvalidParameterRange {
                field: "rate_division_index",
            });
        }
        validate_f32(self.glide_ms, 0.0, 250.0, "glide_ms")?;
        validate_f32(self.swing, 0.0, 0.75, "swing")?;
        for &step in &self.steps {
            validate_f32(step, -1.0, 1.0, "steps")?;
        }
        Ok(())
    }

    pub(crate) fn normalize_zeros(&mut self) {
        self.glide_ms = normalize_zero(self.glide_ms);
        self.swing = normalize_zero(self.swing);
        for step in &mut self.steps {
            *step = normalize_zero(*step);
        }
    }
}

impl AnalogFilterbankEngineState {
    pub fn sanitize(&mut self) {
        let defaults = Self::default();
        for node in &mut self.nodes {
            node.sanitize();
        }
        self.feedback_amount =
            sanitize_f32(self.feedback_amount, defaults.feedback_amount, -0.85, 0.85);
        self.input_gain_db = sanitize_f32(self.input_gain_db, defaults.input_gain_db, -24.0, 12.0);
        self.output_trim_db =
            sanitize_f32(self.output_trim_db, defaults.output_trim_db, -24.0, 12.0);
        self.dry_wet_mix = sanitize_f32(self.dry_wet_mix, defaults.dry_wet_mix, 0.0, 1.0);
        self.envelope.sanitize();
        self.lfo.sanitize();
        self.sequencer.sanitize();
    }

    pub fn validate(&self) -> Result<(), AnalogFilterModelError> {
        for node in &self.nodes {
            node.validate()?;
        }
        validate_f32(self.feedback_amount, -0.85, 0.85, "feedback_amount")?;
        validate_f32(self.input_gain_db, -24.0, 12.0, "input_gain_db")?;
        validate_f32(self.output_trim_db, -24.0, 12.0, "output_trim_db")?;
        validate_f32(self.dry_wet_mix, 0.0, 1.0, "dry_wet_mix")?;
        self.envelope.validate()?;
        self.lfo.validate()?;
        self.sequencer.validate()?;
        Ok(())
    }

    pub(crate) fn normalize_zeros(&mut self) {
        for node in &mut self.nodes {
            node.normalize_zeros();
        }
        self.feedback_amount = normalize_zero(self.feedback_amount);
        self.input_gain_db = normalize_zero(self.input_gain_db);
        self.output_trim_db = normalize_zero(self.output_trim_db);
        self.dry_wet_mix = normalize_zero(self.dry_wet_mix);
        self.envelope.normalize_zeros();
        self.lfo.normalize_zeros();
        self.sequencer.normalize_zeros();
    }
}

impl AnalogFilterbankStudioState {
    pub fn sanitize(&mut self) {
        self.schema_version = ANAFILT_SCHEMA_VERSION;
        self.selected_node = self.selected_node.min((ANAFILT_NODE_COUNT - 1) as u8);
        self.slot_a.sanitize();
        self.slot_b.sanitize();
    }

    pub fn validate(&self) -> Result<(), AnalogFilterModelError> {
        if self.schema_version != ANAFILT_SCHEMA_VERSION {
            return Err(AnalogFilterModelError::UnsupportedSchemaVersion(
                self.schema_version,
            ));
        }
        if usize::from(self.selected_node) >= ANAFILT_NODE_COUNT {
            return Err(AnalogFilterModelError::InvalidParameterRange {
                field: "selected_node",
            });
        }
        self.slot_a.validate()?;
        self.slot_b.validate()?;
        Ok(())
    }

    pub(crate) fn normalize_zeros(&mut self) {
        self.slot_a.normalize_zeros();
        self.slot_b.normalize_zeros();
    }
}
