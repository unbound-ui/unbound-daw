use serde::{Deserialize, Serialize};

use super::error::SpatialReverbModelError;
use super::materials::{WALL_FACE_COUNT, WallFace, WallMaterialPreset, WallMaterialSpec};

pub const MIN_ROOM_LENGTH_M: f64 = 1.5;
pub const MAX_ROOM_LENGTH_M: f64 = 80.0;
pub const MIN_ROOM_WIDTH_M: f64 = 1.5;
pub const MAX_ROOM_WIDTH_M: f64 = 60.0;
pub const MIN_ROOM_HEIGHT_M: f64 = 2.0;
pub const MAX_ROOM_HEIGHT_M: f64 = 40.0;
pub const MIN_WALL_SPLAY_DEG: f64 = 0.0;
pub const MAX_WALL_SPLAY_DEG: f64 = 15.0;
pub const WALL_SAFETY_MARGIN_M: f64 = 0.25;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RoomGeometrySpec {
    pub length_m: f64,
    pub width_m: f64,
    pub height_m: f64,
    pub wall_splay_deg: f64,
    pub wall_materials: [WallMaterialSpec; WALL_FACE_COUNT],
}

impl RoomGeometrySpec {
    pub const fn with_uniform_material(
        length_m: f64,
        width_m: f64,
        height_m: f64,
        wall_splay_deg: f64,
        preset: WallMaterialPreset,
    ) -> Self {
        let spec = WallMaterialSpec::from_preset(preset);
        Self {
            length_m,
            width_m,
            height_m,
            wall_splay_deg,
            wall_materials: [spec; WALL_FACE_COUNT],
        }
    }

    pub const fn material(&self, face: WallFace) -> &WallMaterialSpec {
        &self.wall_materials[face.index()]
    }

    pub const fn material_mut(&mut self, face: WallFace) -> &mut WallMaterialSpec {
        &mut self.wall_materials[face.index()]
    }

    pub fn volume_m3(&self) -> f64 {
        self.length_m * self.width_m * self.height_m
    }

    pub fn wall_area_m2(&self, face: WallFace) -> f64 {
        match face {
            WallFace::Front | WallFace::Back => self.width_m * self.height_m,
            WallFace::Left | WallFace::Right => self.length_m * self.height_m,
            WallFace::Ceiling | WallFace::Floor => self.length_m * self.width_m,
        }
    }

    pub fn surface_area_m2(&self) -> f64 {
        2.0 * (self.length_m * self.width_m
            + self.length_m * self.height_m
            + self.width_m * self.height_m)
    }

    pub fn mean_absorption_bands(&self) -> [f64; 4] {
        let total_area = self.surface_area_m2();
        if !total_area.is_finite() || total_area <= 0.0 {
            return [0.0; 4];
        }
        let mut weighted = [0.0; 4];
        for face in WallFace::ALL {
            let area = self.wall_area_m2(face);
            let bands = self.material(face).absorption_bands;
            for band_idx in 0..4 {
                weighted[band_idx] += area * bands[band_idx];
            }
        }
        for val in &mut weighted {
            *val /= total_area;
        }
        weighted
    }

    pub fn mean_absorption(&self) -> f64 {
        let bands = self.mean_absorption_bands();
        (bands[0] + bands[1] + bands[2] + bands[3]) * 0.25
    }

    pub fn sabine_rt60_estimate_s(&self) -> f64 {
        let area = self.surface_area_m2();
        let alpha = self.mean_absorption();
        let denom = area * alpha;
        if !denom.is_finite() || denom <= 0.0 {
            return 0.0;
        }
        0.161 * self.volume_m3() / denom
    }

    pub fn validate_and_clamp(&mut self) -> Result<(), SpatialReverbModelError> {
        validate_finite_in_range(
            "room.length_m",
            self.length_m,
            MIN_ROOM_LENGTH_M,
            MAX_ROOM_LENGTH_M,
        )?;
        validate_finite_in_range(
            "room.width_m",
            self.width_m,
            MIN_ROOM_WIDTH_M,
            MAX_ROOM_WIDTH_M,
        )?;
        validate_finite_in_range(
            "room.height_m",
            self.height_m,
            MIN_ROOM_HEIGHT_M,
            MAX_ROOM_HEIGHT_M,
        )?;
        if !self.wall_splay_deg.is_finite() {
            return Err(SpatialReverbModelError::NonFiniteValue {
                field: "room.wall_splay_deg",
            });
        }
        self.wall_splay_deg = self
            .wall_splay_deg
            .clamp(MIN_WALL_SPLAY_DEG, MAX_WALL_SPLAY_DEG);
        for mat in &mut self.wall_materials {
            mat.validate_and_clamp()?;
        }
        Ok(())
    }
}

pub(crate) fn validate_finite_in_range(
    field: &'static str,
    value: f64,
    min: f64,
    max: f64,
) -> Result<(), SpatialReverbModelError> {
    if !value.is_finite() {
        return Err(SpatialReverbModelError::NonFiniteValue { field });
    }
    if !(min..=max).contains(&value) {
        return Err(SpatialReverbModelError::OutOfRange {
            field,
            value,
            min,
            max,
        });
    }
    Ok(())
}
