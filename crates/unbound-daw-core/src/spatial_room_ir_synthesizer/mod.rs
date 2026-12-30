pub mod envelope_trim;
pub mod error;
pub mod image_source;
pub mod ir_synth;
pub mod partition_prep;
pub mod spectrum_preview;

#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};

pub use envelope_trim::shape_and_trim_ir;
pub use error::SpatialIrSynthError;
pub use image_source::trace_image_source_rays;
pub use ir_synth::synthesize_spatial_ir;
pub use partition_prep::prepare_uniform_partitions;
pub use spectrum_preview::compute_decay_spectrum_slices;

pub const SPEED_OF_SOUND_M_S: f64 = 343.0;
pub const DEFAULT_EAR_SPACING_M: f64 = 0.175;
pub const DEFAULT_MAX_ORDER: u8 = 4;
pub const MAX_ALLOWED_ORDER: u8 = 8;
pub const MIN_DISTANCE_M: f64 = 0.25;
pub const DEFAULT_BLOCK_SIZE: usize = 128;
pub const DEFAULT_FFT_SIZE: usize = 256;
pub const DECAY_SPECTRUM_BANDS: usize = 24;
pub const ABSORPTION_BAND_HZ: [f64; 4] = [250.0, 1000.0, 4000.0, 8000.0];
pub const AIR_ABSORPTION_NP_PER_M: [f64; 4] = [0.00014, 0.00055, 0.00330, 0.01150];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum WallFace {
    Front = 0,
    Back = 1,
    Left = 2,
    Right = 3,
    Ceiling = 4,
    Floor = 5,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct WallMaterialSpec {
    pub absorption_bands: [f64; 4],
    pub scattering: f64,
}

impl Default for WallMaterialSpec {
    fn default() -> Self {
        Self {
            absorption_bands: [0.18, 0.22, 0.28, 0.35],
            scattering: 0.25,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RoomGeometrySpec {
    pub length_m: f64,
    pub width_m: f64,
    pub height_m: f64,
    pub wall_splay_deg: f64,
    pub wall_materials: [WallMaterialSpec; 6],
}

impl Default for RoomGeometrySpec {
    fn default() -> Self {
        Self {
            length_m: 12.0,
            width_m: 9.0,
            height_m: 4.5,
            wall_splay_deg: 0.0,
            wall_materials: [WallMaterialSpec::default(); 6],
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AcousticPlacementSpec {
    pub source_pos_m: [f64; 3],
    pub listener_pos_m: [f64; 3],
    pub listener_yaw_deg: f64,
    pub ear_spacing_m: f64,
    pub binaural_mode: bool,
}

impl Default for AcousticPlacementSpec {
    fn default() -> Self {
        Self {
            source_pos_m: [8.0, 4.5, 1.5],
            listener_pos_m: [4.0, 4.5, 1.5],
            listener_yaw_deg: 0.0,
            ear_spacing_m: DEFAULT_EAR_SPACING_M,
            binaural_mode: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EarlyReflectionSpec {
    pub max_order: u8,
    pub early_window_ms: f64,
    pub pre_delay_ms: f64,
    pub air_absorption_scale: f64,
    pub early_level_db: f64,
}

impl Default for EarlyReflectionSpec {
    fn default() -> Self {
        Self {
            max_order: DEFAULT_MAX_ORDER,
            early_window_ms: 160.0,
            pre_delay_ms: 0.0,
            air_absorption_scale: 1.0,
            early_level_db: 0.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FdnTailSpec {
    pub rt60_low_s: f64,
    pub rt60_mid_s: f64,
    pub rt60_high_s: f64,
    pub low_crossover_hz: f64,
    pub high_crossover_hz: f64,
    pub diffusion_pct: f64,
    pub mod_rate_hz: f64,
    pub mod_depth_cents: f64,
    pub late_level_db: f64,
    pub stereo_width_pct: f64,
    pub dry_wet_pct: f64,
}

impl Default for FdnTailSpec {
    fn default() -> Self {
        Self {
            rt60_low_s: 2.2,
            rt60_mid_s: 1.8,
            rt60_high_s: 1.1,
            low_crossover_hz: 320.0,
            high_crossover_hz: 3600.0,
            diffusion_pct: 75.0,
            mod_rate_hz: 0.6,
            mod_depth_cents: 4.0,
            late_level_db: -6.0,
            stereo_width_pct: 100.0,
            dry_wet_pct: 35.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReflectionRay {
    pub order: u8,
    pub bounce_points_m: Vec<[f64; 2]>,
    pub delay_ms: f64,
    pub gain_linear: f32,
    pub azimuth_deg: f32,
    pub wall_mask: u8,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SynthesizedIrBuffer {
    pub sample_rate: u32,
    pub frame_count: usize,
    pub left: Vec<f32>,
    pub right: Vec<f32>,
    pub direct_delay_frames: usize,
    pub rays: Vec<ReflectionRay>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct DecaySpectrumSlice {
    pub time_ms: f32,
    pub band_db: [f32; DECAY_SPECTRUM_BANDS],
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UniformIrPartitionSet {
    pub sample_rate: u32,
    pub block_size: usize,
    pub fft_size: usize,
    pub partition_count: usize,
    pub bins_l_re: Vec<f32>,
    pub bins_l_im: Vec<f32>,
    pub bins_r_re: Vec<f32>,
    pub bins_r_im: Vec<f32>,
}

pub(crate) fn validate_inputs(
    room: &RoomGeometrySpec,
    placement: &AcousticPlacementSpec,
    early: &EarlyReflectionSpec,
) -> Result<(), SpatialIrSynthError> {
    if !room.length_m.is_finite() || !(1.0..=200.0).contains(&room.length_m) {
        return Err(SpatialIrSynthError::InvalidRoomDimension {
            axis: "length_m",
            value: room.length_m,
        });
    }
    if !room.width_m.is_finite() || !(1.0..=200.0).contains(&room.width_m) {
        return Err(SpatialIrSynthError::InvalidRoomDimension {
            axis: "width_m",
            value: room.width_m,
        });
    }
    if !room.height_m.is_finite() || !(1.0..=200.0).contains(&room.height_m) {
        return Err(SpatialIrSynthError::InvalidRoomDimension {
            axis: "height_m",
            value: room.height_m,
        });
    }
    if !room.wall_splay_deg.is_finite() || !(-15.0..=15.0).contains(&room.wall_splay_deg) {
        return Err(SpatialIrSynthError::InvalidWallSplay(room.wall_splay_deg));
    }
    for (face_index, mat) in room.wall_materials.iter().enumerate() {
        for &alpha in &mat.absorption_bands {
            if !alpha.is_finite() || !(0.02..=0.98).contains(&alpha) {
                return Err(SpatialIrSynthError::InvalidWallMaterial {
                    face_index,
                    reason: "absorption out of [0.02, 0.98]",
                });
            }
        }
        if !mat.scattering.is_finite() || !(0.0..=1.0).contains(&mat.scattering) {
            return Err(SpatialIrSynthError::InvalidWallMaterial {
                face_index,
                reason: "scattering out of [0.0, 1.0]",
            });
        }
    }
    let dims = [room.length_m, room.width_m, room.height_m];
    for (i, &coord) in placement.source_pos_m.iter().enumerate() {
        if !coord.is_finite() || coord < 0.0 || coord > dims[i] {
            return Err(SpatialIrSynthError::InvalidPosition {
                label: "source_pos_m",
            });
        }
    }
    for (i, &coord) in placement.listener_pos_m.iter().enumerate() {
        if !coord.is_finite() || coord < 0.0 || coord > dims[i] {
            return Err(SpatialIrSynthError::InvalidPosition {
                label: "listener_pos_m",
            });
        }
    }
    if !placement.listener_yaw_deg.is_finite() {
        return Err(SpatialIrSynthError::InvalidParameter {
            name: "listener_yaw_deg",
            value: placement.listener_yaw_deg,
        });
    }
    if !placement.ear_spacing_m.is_finite() || !(0.05..=0.40).contains(&placement.ear_spacing_m) {
        return Err(SpatialIrSynthError::InvalidParameter {
            name: "ear_spacing_m",
            value: placement.ear_spacing_m,
        });
    }
    if early.max_order > MAX_ALLOWED_ORDER {
        return Err(SpatialIrSynthError::InvalidMaxOrder(early.max_order));
    }
    if !early.early_window_ms.is_finite() || !(5.0..=2000.0).contains(&early.early_window_ms) {
        return Err(SpatialIrSynthError::InvalidParameter {
            name: "early_window_ms",
            value: early.early_window_ms,
        });
    }
    if !early.pre_delay_ms.is_finite() || !(0.0..=500.0).contains(&early.pre_delay_ms) {
        return Err(SpatialIrSynthError::InvalidParameter {
            name: "pre_delay_ms",
            value: early.pre_delay_ms,
        });
    }
    if !early.air_absorption_scale.is_finite()
        || !(0.0..=10.0).contains(&early.air_absorption_scale)
    {
        return Err(SpatialIrSynthError::InvalidParameter {
            name: "air_absorption_scale",
            value: early.air_absorption_scale,
        });
    }
    if !early.early_level_db.is_finite() || !(-96.0..=24.0).contains(&early.early_level_db) {
        return Err(SpatialIrSynthError::InvalidParameter {
            name: "early_level_db",
            value: early.early_level_db,
        });
    }
    Ok(())
}
