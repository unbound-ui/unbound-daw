use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::model::Project;

use super::error::SpatialReverbModelError;
use super::params::{AcousticPlacementSpec, EarlyReflectionSpec, FdnTailSpec};
use super::presets::{SpatialReverbPreset, builtin_presets, find_builtin_preset};
use super::room::RoomGeometrySpec;

pub const SPATIAL_REVERB_EXTENSION_KEY: &str = "spatial_reverb_v1";
pub const SPATIAL_REVERB_SCHEMA_VERSION_V1: u32 = 1;

const FNV1A_OFFSET_BASIS_64: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME_64: u64 = 0x0000_0100_0000_01b3;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpatialReverbProjectState {
    pub schema_version: u32,
    pub active_preset_id: String,
    pub compare_slot_b_preset_id: Option<String>,
    pub room: RoomGeometrySpec,
    pub placement: AcousticPlacementSpec,
    pub early: EarlyReflectionSpec,
    pub tail: FdnTailSpec,
    pub seed: u64,
    pub custom_presets: BTreeMap<String, SpatialReverbPreset>,
    pub checksum_fnv1a: u64,
}

impl Default for SpatialReverbProjectState {
    fn default() -> Self {
        Self::default_concert_hall()
    }
}

impl SpatialReverbProjectState {
    pub fn from_preset(preset: &SpatialReverbPreset) -> Self {
        let mut state = Self {
            schema_version: SPATIAL_REVERB_SCHEMA_VERSION_V1,
            active_preset_id: preset.id.clone(),
            compare_slot_b_preset_id: None,
            room: preset.room.clone(),
            placement: preset.placement.clone(),
            early: preset.early.clone(),
            tail: preset.tail.clone(),
            seed: preset.seed,
            custom_presets: BTreeMap::new(),
            checksum_fnv1a: 0,
        };
        state.checksum_fnv1a = state.compute_state_fnv1a();
        state
    }

    pub fn default_concert_hall() -> Self {
        if let Some(preset) = find_builtin_preset("concert_vienna_hall") {
            return Self::from_preset(&preset);
        }
        let presets = builtin_presets();
        if let Some(first) = presets.first() {
            return Self::from_preset(first);
        }
        let fallback_room = RoomGeometrySpec::with_uniform_material(
            24.0,
            14.0,
            10.0,
            2.0,
            super::materials::WallMaterialPreset::WoodPaneling,
        );
        let mut state = Self {
            schema_version: SPATIAL_REVERB_SCHEMA_VERSION_V1,
            active_preset_id: String::from("concert_vienna_hall"),
            compare_slot_b_preset_id: None,
            room: fallback_room,
            placement: AcousticPlacementSpec {
                source_pos_m: [6.0, 7.0, 1.6],
                listener_pos_m: [15.0, 7.0, 1.5],
                listener_yaw_deg: 0.0,
                ear_spacing_m: super::params::DEFAULT_EAR_SPACING_M,
                binaural_mode: false,
            },
            early: EarlyReflectionSpec {
                max_order: 4,
                early_window_ms: 85.0,
                pre_delay_ms: 20.0,
                air_absorption_scale: 1.0,
                early_level_db: -2.0,
            },
            tail: FdnTailSpec {
                rt60_low_s: 2.0,
                rt60_mid_s: 1.8,
                rt60_high_s: 1.1,
                low_crossover_hz: 250.0,
                high_crossover_hz: 4200.0,
                diffusion_pct: 82.0,
                mod_rate_hz: 0.4,
                mod_depth_cents: 5.0,
                late_level_db: -2.0,
                stereo_width_pct: 110.0,
                dry_wet_pct: 30.0,
            },
            seed: 0x51A7_0003_u64,
            custom_presets: BTreeMap::new(),
            checksum_fnv1a: 0,
        };
        state.checksum_fnv1a = state.compute_state_fnv1a();
        state
    }

    pub fn validate_and_clamp(&mut self) -> Result<(), SpatialReverbModelError> {
        if self.schema_version != SPATIAL_REVERB_SCHEMA_VERSION_V1 {
            return Err(SpatialReverbModelError::UnsupportedSchemaVersion {
                found: self.schema_version,
                expected: SPATIAL_REVERB_SCHEMA_VERSION_V1,
            });
        }
        if self.active_preset_id.trim().is_empty() {
            return Err(SpatialReverbModelError::EmptyPresetId);
        }
        if let Some(slot_b) = &self.compare_slot_b_preset_id
            && slot_b.trim().is_empty()
        {
            return Err(SpatialReverbModelError::EmptyPresetId);
        }

        self.room.validate_and_clamp()?;
        self.placement.validate_and_clamp(&self.room)?;
        self.early.validate_and_clamp()?;
        self.tail.validate_and_clamp()?;

        for (key, preset) in &mut self.custom_presets {
            if key != &preset.id {
                return Err(SpatialReverbModelError::PresetKeyMismatch {
                    key: key.clone(),
                    preset_id: preset.id.clone(),
                });
            }
            preset.validate_and_clamp()?;
        }

        self.checksum_fnv1a = self.compute_state_fnv1a();
        Ok(())
    }

    pub fn compute_state_fnv1a(&self) -> u64 {
        let mut h = Fnv1a64::new();
        h.write_u32(self.schema_version);
        h.write_str(&self.active_preset_id);
        match &self.compare_slot_b_preset_id {
            Some(slot_b) => {
                h.write_u8(1);
                h.write_str(slot_b);
            }
            None => {
                h.write_u8(0);
            }
        }
        hash_room(&mut h, &self.room);
        hash_placement(&mut h, &self.placement);
        hash_early(&mut h, &self.early);
        hash_tail(&mut h, &self.tail);
        h.write_u64(self.seed);
        h.write_u64(self.custom_presets.len() as u64);
        for (key, preset) in &self.custom_presets {
            h.write_str(key);
            hash_preset(&mut h, preset);
        }
        h.finish()
    }

    pub fn to_extra_field_json(&self) -> Result<serde_json::Value, SpatialReverbModelError> {
        let mut normalized = self.clone();
        normalized.validate_and_clamp()?;
        serde_json::to_value(&normalized).map_err(|err| {
            SpatialReverbModelError::SerializationFailed {
                reason: err.to_string(),
            }
        })
    }

    pub fn from_extra_field_json(
        value: &serde_json::Value,
    ) -> Result<Self, SpatialReverbModelError> {
        let mut state: Self = serde_json::from_value(value.clone()).map_err(|err| {
            SpatialReverbModelError::DeserializationFailed {
                reason: err.to_string(),
            }
        })?;
        if state.schema_version != SPATIAL_REVERB_SCHEMA_VERSION_V1 {
            return Err(SpatialReverbModelError::UnsupportedSchemaVersion {
                found: state.schema_version,
                expected: SPATIAL_REVERB_SCHEMA_VERSION_V1,
            });
        }
        let expected = state.compute_state_fnv1a();
        if state.checksum_fnv1a != expected {
            return Err(SpatialReverbModelError::ChecksumMismatch {
                expected,
                found: state.checksum_fnv1a,
            });
        }
        state.validate_and_clamp()?;
        Ok(state)
    }
}

pub fn load_project_spatial_reverb(
    project: &Project,
) -> Result<SpatialReverbProjectState, SpatialReverbModelError> {
    let Some(raw_value) = project.extra_fields.get(SPATIAL_REVERB_EXTENSION_KEY) else {
        return Ok(SpatialReverbProjectState::default_concert_hall());
    };
    SpatialReverbProjectState::from_extra_field_json(raw_value)
}

pub fn store_project_spatial_reverb(
    project: &mut Project,
    state: &SpatialReverbProjectState,
) -> Result<(), SpatialReverbModelError> {
    let value = state.to_extra_field_json()?;
    project
        .extra_fields
        .insert(SPATIAL_REVERB_EXTENSION_KEY.to_string(), value);
    Ok(())
}

struct Fnv1a64 {
    hash: u64,
}

impl Fnv1a64 {
    const fn new() -> Self {
        Self {
            hash: FNV1A_OFFSET_BASIS_64,
        }
    }

    fn write_bytes(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            self.hash ^= u64::from(byte);
            self.hash = self.hash.wrapping_mul(FNV1A_PRIME_64);
        }
    }

    fn write_u8(&mut self, v: u8) {
        self.write_bytes(&[v]);
    }

    fn write_bool(&mut self, v: bool) {
        self.write_u8(u8::from(v));
    }

    fn write_u32(&mut self, v: u32) {
        self.write_bytes(&v.to_le_bytes());
    }

    fn write_u64(&mut self, v: u64) {
        self.write_bytes(&v.to_le_bytes());
    }

    fn write_f64(&mut self, v: f64) {
        let canonical = if v == 0.0 { 0.0_f64 } else { v };
        self.write_bytes(&canonical.to_le_bytes());
    }

    fn write_str(&mut self, s: &str) {
        self.write_u64(s.len() as u64);
        self.write_bytes(s.as_bytes());
    }

    const fn finish(&self) -> u64 {
        self.hash
    }
}

fn hash_room(h: &mut Fnv1a64, room: &RoomGeometrySpec) {
    h.write_f64(room.length_m);
    h.write_f64(room.width_m);
    h.write_f64(room.height_m);
    h.write_f64(room.wall_splay_deg);
    for mat in &room.wall_materials {
        h.write_u8(mat.preset.code());
        for coeff in mat.absorption_bands {
            h.write_f64(coeff);
        }
        h.write_f64(mat.scattering);
    }
}

fn hash_placement(h: &mut Fnv1a64, placement: &AcousticPlacementSpec) {
    for coord in placement.source_pos_m {
        h.write_f64(coord);
    }
    for coord in placement.listener_pos_m {
        h.write_f64(coord);
    }
    h.write_f64(placement.listener_yaw_deg);
    h.write_f64(placement.ear_spacing_m);
    h.write_bool(placement.binaural_mode);
}

fn hash_early(h: &mut Fnv1a64, early: &EarlyReflectionSpec) {
    h.write_u8(early.max_order);
    h.write_f64(early.early_window_ms);
    h.write_f64(early.pre_delay_ms);
    h.write_f64(early.air_absorption_scale);
    h.write_f64(early.early_level_db);
}

fn hash_tail(h: &mut Fnv1a64, tail: &FdnTailSpec) {
    h.write_f64(tail.rt60_low_s);
    h.write_f64(tail.rt60_mid_s);
    h.write_f64(tail.rt60_high_s);
    h.write_f64(tail.low_crossover_hz);
    h.write_f64(tail.high_crossover_hz);
    h.write_f64(tail.diffusion_pct);
    h.write_f64(tail.mod_rate_hz);
    h.write_f64(tail.mod_depth_cents);
    h.write_f64(tail.late_level_db);
    h.write_f64(tail.stereo_width_pct);
    h.write_f64(tail.dry_wet_pct);
}

fn hash_preset(h: &mut Fnv1a64, preset: &SpatialReverbPreset) {
    h.write_str(&preset.id);
    h.write_str(&preset.name_zh);
    h.write_str(&preset.category_zh);
    hash_room(h, &preset.room);
    hash_placement(h, &preset.placement);
    hash_early(h, &preset.early);
    hash_tail(h, &preset.tail);
    h.write_u64(preset.seed);
}
