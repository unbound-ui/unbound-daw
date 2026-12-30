use super::error::ModFxModelError;
use super::sanitize_finite_clamp;

pub const DUCKING_THRESHOLD_DB_MIN: f32 = -60.0;
pub const DUCKING_THRESHOLD_DB_MAX: f32 = 0.0;
pub const DUCKING_RATIO_MIN: f32 = 1.0;
pub const DUCKING_RATIO_MAX: f32 = 20.0;
pub const DUCKING_MAX_DEPTH_DB_MIN: f32 = -36.0;
pub const DUCKING_MAX_DEPTH_DB_MAX: f32 = 0.0;
pub const DUCKING_ATTACK_MS_MIN: f32 = 1.0;
pub const DUCKING_ATTACK_MS_MAX: f32 = 100.0;
pub const DUCKING_RELEASE_MS_MIN: f32 = 20.0;
pub const DUCKING_RELEASE_MS_MAX: f32 = 1500.0;
pub const DUCKING_SIDECHAIN_HPF_HZ_MIN: f32 = 20.0;
pub const DUCKING_SIDECHAIN_HPF_HZ_MAX: f32 = 500.0;

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct DuckingSpec {
    pub enabled: bool,
    pub use_external_sidechain: bool,
    pub threshold_db: f32,
    pub ratio: f32,
    pub max_depth_db: f32,
    pub attack_ms: f32,
    pub release_ms: f32,
    pub sidechain_hpf_hz: f32,
}

impl Default for DuckingSpec {
    fn default() -> Self {
        Self {
            enabled: false,
            use_external_sidechain: false,
            threshold_db: -18.0,
            ratio: 4.0,
            max_depth_db: -12.0,
            attack_ms: 10.0,
            release_ms: 200.0,
            sidechain_hpf_hz: 80.0,
        }
    }
}

impl DuckingSpec {
    pub fn sanitize(&mut self) {
        self.threshold_db = sanitize_finite_clamp(
            self.threshold_db,
            DUCKING_THRESHOLD_DB_MIN,
            DUCKING_THRESHOLD_DB_MAX,
            -18.0,
        );
        self.ratio = sanitize_finite_clamp(self.ratio, DUCKING_RATIO_MIN, DUCKING_RATIO_MAX, 4.0);
        self.max_depth_db = sanitize_finite_clamp(
            self.max_depth_db,
            DUCKING_MAX_DEPTH_DB_MIN,
            DUCKING_MAX_DEPTH_DB_MAX,
            -12.0,
        );
        self.attack_ms = sanitize_finite_clamp(
            self.attack_ms,
            DUCKING_ATTACK_MS_MIN,
            DUCKING_ATTACK_MS_MAX,
            10.0,
        );
        self.release_ms = sanitize_finite_clamp(
            self.release_ms,
            DUCKING_RELEASE_MS_MIN,
            DUCKING_RELEASE_MS_MAX,
            200.0,
        );
        self.sidechain_hpf_hz = sanitize_finite_clamp(
            self.sidechain_hpf_hz,
            DUCKING_SIDECHAIN_HPF_HZ_MIN,
            DUCKING_SIDECHAIN_HPF_HZ_MAX,
            80.0,
        );
    }

    pub fn validate(&self) -> Result<(), ModFxModelError> {
        check_ducking_range(
            "threshold_db",
            self.threshold_db,
            DUCKING_THRESHOLD_DB_MIN,
            DUCKING_THRESHOLD_DB_MAX,
        )?;
        check_ducking_range("ratio", self.ratio, DUCKING_RATIO_MIN, DUCKING_RATIO_MAX)?;
        check_ducking_range(
            "max_depth_db",
            self.max_depth_db,
            DUCKING_MAX_DEPTH_DB_MIN,
            DUCKING_MAX_DEPTH_DB_MAX,
        )?;
        check_ducking_range(
            "attack_ms",
            self.attack_ms,
            DUCKING_ATTACK_MS_MIN,
            DUCKING_ATTACK_MS_MAX,
        )?;
        check_ducking_range(
            "release_ms",
            self.release_ms,
            DUCKING_RELEASE_MS_MIN,
            DUCKING_RELEASE_MS_MAX,
        )?;
        check_ducking_range(
            "sidechain_hpf_hz",
            self.sidechain_hpf_hz,
            DUCKING_SIDECHAIN_HPF_HZ_MIN,
            DUCKING_SIDECHAIN_HPF_HZ_MAX,
        )?;
        Ok(())
    }
}

fn check_ducking_range(
    field: &'static str,
    value: f32,
    min: f32,
    max: f32,
) -> Result<(), ModFxModelError> {
    if !value.is_finite() || value < min || value > max {
        return Err(ModFxModelError::InvalidDuckingParam { field });
    }
    Ok(())
}
