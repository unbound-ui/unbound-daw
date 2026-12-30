use serde::{Deserialize, Serialize};

use crate::model::Project;
use crate::spatial_reverb_model::{
    AcousticPlacementSpec, EarlyReflectionSpec, FdnTailSpec, RoomGeometrySpec,
    SPATIAL_REVERB_EXTENSION_KEY, SPATIAL_REVERB_SCHEMA_VERSION_V1, SpatialReverbModelError,
    SpatialReverbProjectState, store_project_spatial_reverb,
};
use crate::spatial_room_ir_synthesizer::{
    AcousticPlacementSpec as IrPlacementSpec, DEFAULT_BLOCK_SIZE, DecaySpectrumSlice,
    EarlyReflectionSpec as IrEarlySpec, FdnTailSpec as IrTailSpec,
    RoomGeometrySpec as IrRoomGeometrySpec, SpatialIrSynthError, SynthesizedIrBuffer,
    UniformIrPartitionSet, WallMaterialSpec as IrWallMaterialSpec, compute_decay_spectrum_slices,
    prepare_uniform_partitions, shape_and_trim_ir, synthesize_spatial_ir,
};

pub const SPATIAL_REVERB_ISOLATED_SIBLING_KEYS: &[&str] = &[
    "convolution_reverb_studio_v1",
    "spatial_studio_v1",
    "modular_cv_v1",
    "tape_console_v1",
    "wavetable_foundry_v1",
    "instrument_builder_v1",
    "sound_library_v1",
    "foley_studio_v1",
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpatialReverbExtensionDescriptor {
    pub extension_key: String,
    pub schema_version: u32,
    pub display_name: String,
    pub isolated_sibling_keys: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpatialReverbExtensionHealth {
    pub extension_key: String,
    pub present: bool,
    pub checksum_valid: bool,
    pub ir_synth_valid: bool,
    pub active_preset_id: String,
    pub checksum_fnv1a: u64,
    pub ray_count: usize,
    pub partition_count: usize,
    pub coexisting_other_keys: Vec<String>,
    pub diagnostic: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpatialReverbIrPackage {
    pub ir: SynthesizedIrBuffer,
    pub partitions: UniformIrPartitionSet,
    pub decay_slices: Vec<DecaySpectrumSlice>,
}

pub fn load_project_spatial_reverb_optional(
    project: &Project,
) -> Result<Option<SpatialReverbProjectState>, SpatialReverbModelError> {
    let Some(raw_value) = project.extra_fields.get(SPATIAL_REVERB_EXTENSION_KEY) else {
        return Ok(None);
    };
    SpatialReverbProjectState::from_extra_field_json(raw_value).map(Some)
}

pub fn store_project_spatial_reverb_optional(
    project: &mut Project,
    state: Option<&SpatialReverbProjectState>,
) -> Result<(), SpatialReverbModelError> {
    match state {
        Some(value) => store_project_spatial_reverb(project, value),
        None => {
            project.extra_fields.remove(SPATIAL_REVERB_EXTENSION_KEY);
            Ok(())
        }
    }
}

pub fn convert_room_to_ir_synth(room: &RoomGeometrySpec) -> IrRoomGeometrySpec {
    let mut wall_materials = [IrWallMaterialSpec::default(); 6];
    for (dst, src) in wall_materials.iter_mut().zip(room.wall_materials.iter()) {
        *dst = IrWallMaterialSpec {
            absorption_bands: src.absorption_bands,
            scattering: src.scattering,
        };
    }
    IrRoomGeometrySpec {
        length_m: room.length_m,
        width_m: room.width_m,
        height_m: room.height_m,
        wall_splay_deg: room.wall_splay_deg,
        wall_materials,
    }
}

pub fn convert_placement_to_ir_synth(placement: &AcousticPlacementSpec) -> IrPlacementSpec {
    IrPlacementSpec {
        source_pos_m: placement.source_pos_m,
        listener_pos_m: placement.listener_pos_m,
        listener_yaw_deg: placement.listener_yaw_deg,
        ear_spacing_m: placement.ear_spacing_m,
        binaural_mode: placement.binaural_mode,
    }
}

pub fn convert_early_to_ir_synth(early: &EarlyReflectionSpec) -> IrEarlySpec {
    IrEarlySpec {
        max_order: early.max_order,
        early_window_ms: early.early_window_ms,
        pre_delay_ms: early.pre_delay_ms,
        air_absorption_scale: early.air_absorption_scale,
        early_level_db: early.early_level_db,
    }
}

pub fn convert_tail_to_ir_synth(tail: &FdnTailSpec) -> IrTailSpec {
    IrTailSpec {
        rt60_low_s: tail.rt60_low_s,
        rt60_mid_s: tail.rt60_mid_s,
        rt60_high_s: tail.rt60_high_s,
        low_crossover_hz: tail.low_crossover_hz,
        high_crossover_hz: tail.high_crossover_hz,
        diffusion_pct: tail.diffusion_pct,
        mod_rate_hz: tail.mod_rate_hz,
        mod_depth_cents: tail.mod_depth_cents,
        late_level_db: tail.late_level_db,
        stereo_width_pct: tail.stereo_width_pct,
        dry_wet_pct: tail.dry_wet_pct,
    }
}

pub fn synthesize_spatial_reverb_ir_package(
    state: &SpatialReverbProjectState,
    sample_rate: u32,
    slice_count: usize,
) -> Result<SpatialReverbIrPackage, SpatialIrSynthError> {
    let room = convert_room_to_ir_synth(&state.room);
    let placement = convert_placement_to_ir_synth(&state.placement);
    let early = convert_early_to_ir_synth(&state.early);
    let tail = convert_tail_to_ir_synth(&state.tail);
    let raw_ir = synthesize_spatial_ir(&room, &placement, &early, sample_rate, state.seed)?;
    let max_duration_ms = (early.pre_delay_ms + early.early_window_ms + 40.0).clamp(40.0, 2000.0);
    let shaped_ir = shape_and_trim_ir(&raw_ir, 1.5, 12.0, max_duration_ms)?;
    let partitions = prepare_uniform_partitions(&shaped_ir, DEFAULT_BLOCK_SIZE)?;
    let decay_slices = compute_decay_spectrum_slices(&shaped_ir, &tail, slice_count.max(4));
    Ok(SpatialReverbIrPackage {
        ir: shaped_ir,
        partitions,
        decay_slices,
    })
}

pub fn spatial_reverb_extension_descriptor() -> SpatialReverbExtensionDescriptor {
    SpatialReverbExtensionDescriptor {
        extension_key: SPATIAL_REVERB_EXTENSION_KEY.to_string(),
        schema_version: SPATIAL_REVERB_SCHEMA_VERSION_V1,
        display_name: "空间混响与声学房间设计工作室".to_string(),
        isolated_sibling_keys: SPATIAL_REVERB_ISOLATED_SIBLING_KEYS
            .iter()
            .map(|k| (*k).to_string())
            .collect(),
    }
}

pub fn spatial_reverb_health_check(project: &Project) -> SpatialReverbExtensionHealth {
    let coexisting_other_keys: Vec<String> = project
        .extra_fields
        .keys()
        .filter(|k| k.as_str() != SPATIAL_REVERB_EXTENSION_KEY)
        .cloned()
        .collect();

    if !project
        .extra_fields
        .contains_key(SPATIAL_REVERB_EXTENSION_KEY)
    {
        return SpatialReverbExtensionHealth {
            extension_key: SPATIAL_REVERB_EXTENSION_KEY.to_string(),
            present: false,
            checksum_valid: true,
            ir_synth_valid: true,
            active_preset_id: String::new(),
            checksum_fnv1a: 0,
            ray_count: 0,
            partition_count: 0,
            coexisting_other_keys,
            diagnostic: None,
        };
    }

    match load_project_spatial_reverb_optional(project) {
        Ok(Some(state)) => match synthesize_spatial_reverb_ir_package(&state, 48_000, 12) {
            Ok(pkg) => SpatialReverbExtensionHealth {
                extension_key: SPATIAL_REVERB_EXTENSION_KEY.to_string(),
                present: true,
                checksum_valid: true,
                ir_synth_valid: true,
                active_preset_id: state.active_preset_id,
                checksum_fnv1a: state.checksum_fnv1a,
                ray_count: pkg.ir.rays.len(),
                partition_count: pkg.partitions.partition_count,
                coexisting_other_keys,
                diagnostic: None,
            },
            Err(err) => SpatialReverbExtensionHealth {
                extension_key: SPATIAL_REVERB_EXTENSION_KEY.to_string(),
                present: true,
                checksum_valid: true,
                ir_synth_valid: false,
                active_preset_id: state.active_preset_id,
                checksum_fnv1a: state.checksum_fnv1a,
                ray_count: 0,
                partition_count: 0,
                coexisting_other_keys,
                diagnostic: Some(err.to_string()),
            },
        },
        Ok(None) => SpatialReverbExtensionHealth {
            extension_key: SPATIAL_REVERB_EXTENSION_KEY.to_string(),
            present: false,
            checksum_valid: true,
            ir_synth_valid: true,
            active_preset_id: String::new(),
            checksum_fnv1a: 0,
            ray_count: 0,
            partition_count: 0,
            coexisting_other_keys,
            diagnostic: None,
        },
        Err(err) => SpatialReverbExtensionHealth {
            extension_key: SPATIAL_REVERB_EXTENSION_KEY.to_string(),
            present: true,
            checksum_valid: false,
            ir_synth_valid: false,
            active_preset_id: String::new(),
            checksum_fnv1a: 0,
            ray_count: 0,
            partition_count: 0,
            coexisting_other_keys,
            diagnostic: Some(err.to_string()),
        },
    }
}
