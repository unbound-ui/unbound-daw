use super::error::ConvolutionReverbError;
use super::types::{
    AcousticRoomSpec, CONVOLUTION_REVERB_SCHEMA_VERSION, ConvolutionReverbPreset,
    ConvolutionReverbProjectState, EnvelopeNode, IrSculptParams, MAX_AIR_ABSORPTION_SCALE,
    MAX_ALPHA, MAX_CURVE, MAX_DIFFUSION_PCT, MAX_DRY_WET_PCT, MAX_DUCKING_DEPTH_DB,
    MAX_DUCKING_RELEASE_MS, MAX_DUCKING_THRESHOLD_DB, MAX_EAR_SPACING_M, MAX_EARLY_GAIN_DB,
    MAX_EARLY_LATE_SPLIT_MS, MAX_HIGH_CUT_HZ, MAX_LATE_GAIN_DB, MAX_LOW_CUT_HZ,
    MAX_MOD_DEPTH_CENTS, MAX_MOD_RATE_HZ, MAX_PRE_DELAY_MS, MAX_ROOM_HEIGHT_M, MAX_ROOM_LENGTH_M,
    MAX_ROOM_WIDTH_M, MAX_SHIMMER_MIX_PCT, MAX_SHIMMER_SEMITONES, MAX_STEREO_WIDTH_PCT,
    MAX_TIME_STRETCH_RATIO, MIN_AIR_ABSORPTION_SCALE, MIN_ALPHA, MIN_CURVE, MIN_DIFFUSION_PCT,
    MIN_DRY_WET_PCT, MIN_DUCKING_DEPTH_DB, MIN_DUCKING_RELEASE_MS, MIN_DUCKING_THRESHOLD_DB,
    MIN_EAR_SPACING_M, MIN_EARLY_GAIN_DB, MIN_EARLY_LATE_SPLIT_MS, MIN_HIGH_CUT_HZ,
    MIN_LATE_GAIN_DB, MIN_LOW_CUT_HZ, MIN_MOD_DEPTH_CENTS, MIN_MOD_RATE_HZ, MIN_PRE_DELAY_MS,
    MIN_ROOM_HEIGHT_M, MIN_ROOM_LENGTH_M, MIN_ROOM_WIDTH_M, MIN_SHIMMER_MIX_PCT,
    MIN_SHIMMER_SEMITONES, MIN_STEREO_WIDTH_PCT, MIN_TIME_STRETCH_RATIO, ReverbSendModParams,
    SurfaceAbsorption6Band, WALL_CLEARANCE_M,
};

fn clamp_finite(
    value: &mut f64,
    min: f64,
    max: f64,
    field: &str,
) -> Result<(), ConvolutionReverbError> {
    if !value.is_finite() {
        return Err(ConvolutionReverbError::NonFiniteParameter {
            field: field.to_string(),
        });
    }
    *value = value.clamp(min, max);
    Ok(())
}

fn validate_and_clamp_envelope(
    nodes: &mut Vec<EnvelopeNode>,
    field_prefix: &str,
) -> Result<(), ConvolutionReverbError> {
    if nodes.is_empty() {
        *nodes = IrSculptParams::unity_envelope();
        return Ok(());
    }
    for (idx, node) in nodes.iter_mut().enumerate() {
        clamp_finite(
            &mut node.time_norm,
            0.0,
            1.0,
            &format!("{field_prefix}[{idx}].time_norm"),
        )?;
        clamp_finite(
            &mut node.value_norm,
            0.0,
            1.0,
            &format!("{field_prefix}[{idx}].value_norm"),
        )?;
        clamp_finite(
            &mut node.curve,
            MIN_CURVE,
            MAX_CURVE,
            &format!("{field_prefix}[{idx}].curve"),
        )?;
    }
    nodes.sort_by(|a, b| a.time_norm.total_cmp(&b.time_norm));
    Ok(())
}

impl IrSculptParams {
    pub fn validate_and_clamp(&mut self) -> Result<(), ConvolutionReverbError> {
        clamp_finite(
            &mut self.pre_delay_ms,
            MIN_PRE_DELAY_MS,
            MAX_PRE_DELAY_MS,
            "sculpt.pre_delay_ms",
        )?;
        clamp_finite(
            &mut self.time_stretch_ratio,
            MIN_TIME_STRETCH_RATIO,
            MAX_TIME_STRETCH_RATIO,
            "sculpt.time_stretch_ratio",
        )?;
        clamp_finite(
            &mut self.early_late_split_ms,
            MIN_EARLY_LATE_SPLIT_MS,
            MAX_EARLY_LATE_SPLIT_MS,
            "sculpt.early_late_split_ms",
        )?;
        clamp_finite(
            &mut self.early_gain_db,
            MIN_EARLY_GAIN_DB,
            MAX_EARLY_GAIN_DB,
            "sculpt.early_gain_db",
        )?;
        clamp_finite(
            &mut self.late_gain_db,
            MIN_LATE_GAIN_DB,
            MAX_LATE_GAIN_DB,
            "sculpt.late_gain_db",
        )?;
        clamp_finite(
            &mut self.stereo_width_pct,
            MIN_STEREO_WIDTH_PCT,
            MAX_STEREO_WIDTH_PCT,
            "sculpt.stereo_width_pct",
        )?;
        clamp_finite(
            &mut self.low_cut_hz,
            MIN_LOW_CUT_HZ,
            MAX_LOW_CUT_HZ,
            "sculpt.low_cut_hz",
        )?;
        clamp_finite(
            &mut self.high_cut_hz,
            MIN_HIGH_CUT_HZ,
            MAX_HIGH_CUT_HZ,
            "sculpt.high_cut_hz",
        )?;
        if self.low_cut_hz > self.high_cut_hz {
            self.high_cut_hz = self.low_cut_hz.clamp(MIN_HIGH_CUT_HZ, MAX_HIGH_CUT_HZ);
            self.low_cut_hz = self.low_cut_hz.min(self.high_cut_hz);
        }
        validate_and_clamp_envelope(&mut self.amp_envelope, "sculpt.amp_envelope")?;
        validate_and_clamp_envelope(&mut self.filter_envelope, "sculpt.filter_envelope")?;
        Ok(())
    }
}

impl SurfaceAbsorption6Band {
    pub fn validate_and_clamp(&mut self, wall_index: usize) -> Result<(), ConvolutionReverbError> {
        let mut prev_hz = 0.0_f64;
        for (band_index, hz) in self.bands_hz.iter().copied().enumerate() {
            if !hz.is_finite() {
                return Err(ConvolutionReverbError::NonFiniteParameter {
                    field: format!("room.walls[{wall_index}].bands_hz[{band_index}]"),
                });
            }
            if !(MIN_LOW_CUT_HZ..=MAX_HIGH_CUT_HZ).contains(&hz) || hz <= prev_hz {
                return Err(ConvolutionReverbError::InvalidAbsorptionBands { wall_index });
            }
            prev_hz = hz;
        }
        for (band_index, alpha) in self.alpha.iter_mut().enumerate() {
            clamp_finite(
                alpha,
                MIN_ALPHA,
                MAX_ALPHA,
                &format!("room.walls[{wall_index}].alpha[{band_index}]"),
            )?;
        }
        Ok(())
    }
}

impl AcousticRoomSpec {
    pub fn validate_and_clamp(&mut self) -> Result<(), ConvolutionReverbError> {
        clamp_finite(
            &mut self.length_m,
            MIN_ROOM_LENGTH_M,
            MAX_ROOM_LENGTH_M,
            "room.length_m",
        )?;
        clamp_finite(
            &mut self.width_m,
            MIN_ROOM_WIDTH_M,
            MAX_ROOM_WIDTH_M,
            "room.width_m",
        )?;
        clamp_finite(
            &mut self.height_m,
            MIN_ROOM_HEIGHT_M,
            MAX_ROOM_HEIGHT_M,
            "room.height_m",
        )?;

        let max_x = (self.length_m - WALL_CLEARANCE_M).max(WALL_CLEARANCE_M);
        let max_y = (self.width_m - WALL_CLEARANCE_M).max(WALL_CLEARANCE_M);
        let max_z = (self.height_m - WALL_CLEARANCE_M).max(WALL_CLEARANCE_M);

        clamp_finite(
            &mut self.source_pos_m[0],
            WALL_CLEARANCE_M,
            max_x,
            "room.source_pos_m[0]",
        )?;
        clamp_finite(
            &mut self.source_pos_m[1],
            WALL_CLEARANCE_M,
            max_y,
            "room.source_pos_m[1]",
        )?;
        clamp_finite(
            &mut self.source_pos_m[2],
            WALL_CLEARANCE_M,
            max_z,
            "room.source_pos_m[2]",
        )?;

        clamp_finite(
            &mut self.listener_pos_m[0],
            WALL_CLEARANCE_M,
            max_x,
            "room.listener_pos_m[0]",
        )?;
        clamp_finite(
            &mut self.listener_pos_m[1],
            WALL_CLEARANCE_M,
            max_y,
            "room.listener_pos_m[1]",
        )?;
        clamp_finite(
            &mut self.listener_pos_m[2],
            WALL_CLEARANCE_M,
            max_z,
            "room.listener_pos_m[2]",
        )?;

        clamp_finite(
            &mut self.listener_ear_spacing_m,
            MIN_EAR_SPACING_M,
            MAX_EAR_SPACING_M,
            "room.listener_ear_spacing_m",
        )?;

        for (wall_index, wall) in self.walls.iter_mut().enumerate() {
            wall.validate_and_clamp(wall_index)?;
        }

        clamp_finite(
            &mut self.air_absorption_scale,
            MIN_AIR_ABSORPTION_SCALE,
            MAX_AIR_ABSORPTION_SCALE,
            "room.air_absorption_scale",
        )?;
        clamp_finite(
            &mut self.diffusion_pct,
            MIN_DIFFUSION_PCT,
            MAX_DIFFUSION_PCT,
            "room.diffusion_pct",
        )?;
        Ok(())
    }
}

impl ReverbSendModParams {
    pub fn validate_and_clamp(&mut self) -> Result<(), ConvolutionReverbError> {
        clamp_finite(
            &mut self.mod_rate_hz,
            MIN_MOD_RATE_HZ,
            MAX_MOD_RATE_HZ,
            "modulation.mod_rate_hz",
        )?;
        clamp_finite(
            &mut self.mod_depth_cents,
            MIN_MOD_DEPTH_CENTS,
            MAX_MOD_DEPTH_CENTS,
            "modulation.mod_depth_cents",
        )?;
        clamp_finite(
            &mut self.shimmer_mix_pct,
            MIN_SHIMMER_MIX_PCT,
            MAX_SHIMMER_MIX_PCT,
            "modulation.shimmer_mix_pct",
        )?;
        self.shimmer_semitones = self
            .shimmer_semitones
            .clamp(MIN_SHIMMER_SEMITONES, MAX_SHIMMER_SEMITONES);
        clamp_finite(
            &mut self.ducking_threshold_db,
            MIN_DUCKING_THRESHOLD_DB,
            MAX_DUCKING_THRESHOLD_DB,
            "modulation.ducking_threshold_db",
        )?;
        clamp_finite(
            &mut self.ducking_depth_db,
            MIN_DUCKING_DEPTH_DB,
            MAX_DUCKING_DEPTH_DB,
            "modulation.ducking_depth_db",
        )?;
        clamp_finite(
            &mut self.ducking_release_ms,
            MIN_DUCKING_RELEASE_MS,
            MAX_DUCKING_RELEASE_MS,
            "modulation.ducking_release_ms",
        )?;
        clamp_finite(
            &mut self.dry_wet_pct,
            MIN_DRY_WET_PCT,
            MAX_DRY_WET_PCT,
            "modulation.dry_wet_pct",
        )?;
        Ok(())
    }
}

impl ConvolutionReverbPreset {
    pub fn validate_and_clamp(&mut self) -> Result<(), ConvolutionReverbError> {
        if self.id.trim().is_empty() {
            return Err(ConvolutionReverbError::EmptyField {
                field: "preset.id".to_string(),
            });
        }
        if self.name_zh.trim().is_empty() {
            return Err(ConvolutionReverbError::EmptyField {
                field: "preset.name_zh".to_string(),
            });
        }
        if self.category_zh.trim().is_empty() {
            return Err(ConvolutionReverbError::EmptyField {
                field: "preset.category_zh".to_string(),
            });
        }
        self.sculpt.validate_and_clamp()?;
        self.room.validate_and_clamp()?;
        self.modulation.validate_and_clamp()?;
        Ok(())
    }
}

impl ConvolutionReverbProjectState {
    pub fn validate_and_clamp(&mut self) -> Result<(), ConvolutionReverbError> {
        if self.schema_version == 0 || self.schema_version > CONVOLUTION_REVERB_SCHEMA_VERSION {
            return Err(ConvolutionReverbError::UnsupportedSchemaVersion {
                version: self.schema_version,
                max_supported: CONVOLUTION_REVERB_SCHEMA_VERSION,
            });
        }
        if self.active_preset_id.trim().is_empty() {
            return Err(ConvolutionReverbError::EmptyField {
                field: "active_preset_id".to_string(),
            });
        }
        self.sculpt.validate_and_clamp()?;
        self.room.validate_and_clamp()?;
        self.modulation.validate_and_clamp()?;
        for (key, preset) in &mut self.custom_presets {
            if key != &preset.id {
                return Err(ConvolutionReverbError::PresetIdMismatch {
                    key: key.clone(),
                    preset_id: preset.id.clone(),
                });
            }
            preset.validate_and_clamp()?;
        }
        Ok(())
    }
}
