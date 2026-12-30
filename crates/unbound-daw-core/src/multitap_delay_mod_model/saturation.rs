use super::error::ModFxModelError;
use super::sanitize_finite_clamp;

pub const COLOR_DRIVE_DB_MIN: f32 = 0.0;
pub const COLOR_DRIVE_DB_MAX: f32 = 24.0;
pub const COLOR_UNIT_MIN: f32 = 0.0;
pub const COLOR_UNIT_MAX: f32 = 1.0;
pub const COLOR_NOISE_FLOOR_DB_MIN: f32 = -120.0;
pub const COLOR_NOISE_FLOOR_DB_MAX: f32 = -40.0;
pub const ALLOWED_BBD_STAGES: [u16; 4] = [512, 1024, 2048, 4096];

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum AnalogColorMode {
    CleanDigital,
    VintageBbd,
    AnalogTape,
    TubeDrive,
}

impl AnalogColorMode {
    pub(crate) const fn discriminant_u8(self) -> u8 {
        match self {
            Self::CleanDigital => 0,
            Self::VintageBbd => 1,
            Self::AnalogTape => 2,
            Self::TubeDrive => 3,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct AnalogColorSpec {
    pub mode: AnalogColorMode,
    pub drive_db: f32,
    pub bbd_stages: u16,
    pub tape_wow_depth: f32,
    pub tape_flutter_depth: f32,
    pub tape_age_damping: f32,
    pub noise_floor_db: f32,
}

impl Default for AnalogColorSpec {
    fn default() -> Self {
        Self {
            mode: AnalogColorMode::CleanDigital,
            drive_db: 0.0,
            bbd_stages: 2048,
            tape_wow_depth: 0.0,
            tape_flutter_depth: 0.0,
            tape_age_damping: 0.0,
            noise_floor_db: -96.0,
        }
    }
}

impl AnalogColorSpec {
    pub fn snap_bbd_stages(stages: u16) -> u16 {
        let mut best = ALLOWED_BBD_STAGES[0];
        let mut best_dist = stages.abs_diff(best);
        for &candidate in &ALLOWED_BBD_STAGES[1..] {
            let dist = stages.abs_diff(candidate);
            if dist < best_dist {
                best = candidate;
                best_dist = dist;
            }
        }
        best
    }

    pub fn is_valid_bbd_stages(stages: u16) -> bool {
        ALLOWED_BBD_STAGES.contains(&stages)
    }

    pub fn sanitize(&mut self) {
        self.drive_db =
            sanitize_finite_clamp(self.drive_db, COLOR_DRIVE_DB_MIN, COLOR_DRIVE_DB_MAX, 0.0);
        self.bbd_stages = Self::snap_bbd_stages(self.bbd_stages);
        self.tape_wow_depth =
            sanitize_finite_clamp(self.tape_wow_depth, COLOR_UNIT_MIN, COLOR_UNIT_MAX, 0.0);
        self.tape_flutter_depth =
            sanitize_finite_clamp(self.tape_flutter_depth, COLOR_UNIT_MIN, COLOR_UNIT_MAX, 0.0);
        self.tape_age_damping =
            sanitize_finite_clamp(self.tape_age_damping, COLOR_UNIT_MIN, COLOR_UNIT_MAX, 0.0);
        self.noise_floor_db = sanitize_finite_clamp(
            self.noise_floor_db,
            COLOR_NOISE_FLOOR_DB_MIN,
            COLOR_NOISE_FLOOR_DB_MAX,
            -96.0,
        );
    }

    pub fn validate(&self) -> Result<(), ModFxModelError> {
        if !Self::is_valid_bbd_stages(self.bbd_stages) {
            return Err(ModFxModelError::InvalidBbdStages {
                found: self.bbd_stages,
            });
        }
        check_color_range(
            "drive_db",
            self.drive_db,
            COLOR_DRIVE_DB_MIN,
            COLOR_DRIVE_DB_MAX,
        )?;
        check_color_range(
            "tape_wow_depth",
            self.tape_wow_depth,
            COLOR_UNIT_MIN,
            COLOR_UNIT_MAX,
        )?;
        check_color_range(
            "tape_flutter_depth",
            self.tape_flutter_depth,
            COLOR_UNIT_MIN,
            COLOR_UNIT_MAX,
        )?;
        check_color_range(
            "tape_age_damping",
            self.tape_age_damping,
            COLOR_UNIT_MIN,
            COLOR_UNIT_MAX,
        )?;
        check_color_range(
            "noise_floor_db",
            self.noise_floor_db,
            COLOR_NOISE_FLOOR_DB_MIN,
            COLOR_NOISE_FLOOR_DB_MAX,
        )?;
        Ok(())
    }
}

fn check_color_range(
    field: &'static str,
    value: f32,
    min: f32,
    max: f32,
) -> Result<(), ModFxModelError> {
    if !value.is_finite() || value < min || value > max {
        return Err(ModFxModelError::InvalidColorParam { field });
    }
    Ok(())
}
