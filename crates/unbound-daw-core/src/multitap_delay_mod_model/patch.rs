use super::ducking::DuckingSpec;
use super::error::ModFxModelError;
use super::modulation::ModStageSpec;
use super::saturation::AnalogColorSpec;
use super::tap::{DelayInterpolationMode, DelayTapSpec, FeedbackMatrixSpec};
use super::{MODFX_MAX_TAPS, MODFX_MOD_STAGE_COUNT, MODFX_SCHEMA_VERSION, sanitize_finite_clamp};

pub const STEREO_WIDTH_MIN: f32 = 0.0;
pub const STEREO_WIDTH_MAX: f32 = 2.0;
pub const DRY_WET_MIX_MIN: f32 = 0.0;
pub const DRY_WET_MIX_MAX: f32 = 1.0;
pub const OUTPUT_TRIM_DB_MIN: f32 = -24.0;
pub const OUTPUT_TRIM_DB_MAX: f32 = 12.0;

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ModFxStudioPatch {
    pub schema_version: u32,
    pub patch_id: String,
    pub patch_name_zh: String,
    pub category_zh: String,
    pub interp_mode: DelayInterpolationMode,
    pub taps: [DelayTapSpec; MODFX_MAX_TAPS],
    pub feedback: FeedbackMatrixSpec,
    pub color: AnalogColorSpec,
    pub mod_stages: [ModStageSpec; MODFX_MOD_STAGE_COUNT],
    pub ducking: DuckingSpec,
    pub stereo_width: f32,
    pub dry_wet_mix: f32,
    pub output_trim_db: f32,
}

impl Default for ModFxStudioPatch {
    fn default() -> Self {
        let taps = std::array::from_fn(|idx| DelayTapSpec::default_for_index(idx as u8));
        Self {
            schema_version: MODFX_SCHEMA_VERSION,
            patch_id: String::from("default_multitap_delay"),
            patch_name_zh: String::from("默认多抽头延迟"),
            category_zh: String::from("经典延迟"),
            interp_mode: DelayInterpolationMode::LagrangeCubic,
            taps,
            feedback: FeedbackMatrixSpec::default(),
            color: AnalogColorSpec::default(),
            mod_stages: [ModStageSpec::default(); MODFX_MOD_STAGE_COUNT],
            ducking: DuckingSpec::default(),
            stereo_width: 1.0,
            dry_wet_mix: 0.35,
            output_trim_db: 0.0,
        }
    }
}

impl ModFxStudioPatch {
    pub fn sanitize(&mut self) {
        self.schema_version = MODFX_SCHEMA_VERSION;
        for (idx, tap) in self.taps.iter_mut().enumerate() {
            tap.tap_index = idx as u8;
            tap.sanitize();
        }
        self.feedback.sanitize();
        self.color.sanitize();
        for stage in &mut self.mod_stages {
            stage.sanitize();
        }
        self.ducking.sanitize();
        self.stereo_width =
            sanitize_finite_clamp(self.stereo_width, STEREO_WIDTH_MIN, STEREO_WIDTH_MAX, 1.0);
        self.dry_wet_mix =
            sanitize_finite_clamp(self.dry_wet_mix, DRY_WET_MIX_MIN, DRY_WET_MIX_MAX, 0.35);
        self.output_trim_db = sanitize_finite_clamp(
            self.output_trim_db,
            OUTPUT_TRIM_DB_MIN,
            OUTPUT_TRIM_DB_MAX,
            0.0,
        );
    }

    pub fn validate(&self) -> Result<(), ModFxModelError> {
        if self.schema_version != MODFX_SCHEMA_VERSION {
            return Err(ModFxModelError::UnsupportedSchemaVersion {
                found: self.schema_version,
                expected: MODFX_SCHEMA_VERSION,
            });
        }
        for (idx, tap) in self.taps.iter().enumerate() {
            tap.validate(idx)?;
        }
        self.feedback.validate()?;
        self.color.validate()?;
        for (idx, stage) in self.mod_stages.iter().enumerate() {
            stage.validate(idx)?;
        }
        self.ducking.validate()?;
        check_global_range(
            "stereo_width",
            self.stereo_width,
            STEREO_WIDTH_MIN,
            STEREO_WIDTH_MAX,
        )?;
        check_global_range(
            "dry_wet_mix",
            self.dry_wet_mix,
            DRY_WET_MIX_MIN,
            DRY_WET_MIX_MAX,
        )?;
        check_global_range(
            "output_trim_db",
            self.output_trim_db,
            OUTPUT_TRIM_DB_MIN,
            OUTPUT_TRIM_DB_MAX,
        )?;
        Ok(())
    }
}

fn check_global_range(
    field: &'static str,
    value: f32,
    min: f32,
    max: f32,
) -> Result<(), ModFxModelError> {
    if !value.is_finite() || value < min || value > max {
        return Err(ModFxModelError::InvalidGlobalParam { field });
    }
    Ok(())
}
