use serde::{Deserialize, Serialize};

use crate::acoustic_ir_synthesizer::{
    AcousticRoomSpec as SynthAcousticRoomSpec, AcousticSynthError, BAND_CENTERS_HZ,
    EnvelopeNode as SynthEnvelopeNode, IrSculptParams as SynthIrSculptParams, Iso3382Metrics,
    SurfaceAbsorption6Band as SynthSurfaceAbsorption6Band, TrueStereoIrBuffer, WaterfallSlice,
    analyze_iso3382_metrics, apply_ir_sculpting, extract_waterfall_slices, synthesize_room_ir,
};
use crate::convolution_reverb_studio::{
    ABSORPTION_BANDS_HZ, AcousticRoomSpec as ConvAcousticRoomSpec,
    CONVOLUTION_REVERB_STUDIO_EXTENSION_KEY, ConvolutionReverbError, ConvolutionReverbProjectState,
    IrSculptParams as ConvIrSculptParams, MAX_AIR_ABSORPTION_SCALE as CONV_MAX_AIR_ABSORPTION,
    MAX_ALPHA, MAX_DIFFUSION_PCT as CONV_MAX_DIFFUSION, MAX_EAR_SPACING_M as CONV_MAX_EAR_SPACING,
    MAX_ROOM_HEIGHT_M as CONV_MAX_HEIGHT, MAX_ROOM_LENGTH_M as CONV_MAX_LENGTH,
    MAX_ROOM_WIDTH_M as CONV_MAX_WIDTH, MIN_AIR_ABSORPTION_SCALE as CONV_MIN_AIR_ABSORPTION,
    MIN_ALPHA, MIN_DIFFUSION_PCT as CONV_MIN_DIFFUSION, MIN_EAR_SPACING_M as CONV_MIN_EAR_SPACING,
    MIN_ROOM_HEIGHT_M as CONV_MIN_HEIGHT, MIN_ROOM_LENGTH_M as CONV_MIN_LENGTH,
    MIN_ROOM_WIDTH_M as CONV_MIN_WIDTH, SurfaceAbsorption6Band as ConvSurfaceAbsorption6Band,
    WALL_CLEARANCE_M, store_project_convolution_reverb,
};
use crate::model::Project;
use crate::spatial_reverb_model::{
    AcousticPlacementSpec, EarlyReflectionSpec, FdnTailSpec, MAX_ABSORPTION_COEFF,
    MIN_ABSORPTION_COEFF, RoomGeometrySpec, SPATIAL_REVERB_EXTENSION_KEY,
    SPATIAL_REVERB_SCHEMA_VERSION_V1, SpatialReverbModelError, SpatialReverbProjectState,
    WALL_SAFETY_MARGIN_M, WallMaterialPreset, WallMaterialSpec, store_project_spatial_reverb,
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

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpatialReverbExtensionHealth {
    pub extension_key: String,
    pub present: bool,
    pub conv_reverb_present: bool,
    pub checksum_valid: bool,
    pub ir_synth_valid: bool,
    pub active_preset_id: String,
    pub checksum_fnv1a: u64,
    pub ray_count: usize,
    pub partition_count: usize,
    pub iso3382_metrics: Option<Iso3382Metrics>,
    pub coexisting_other_keys: Vec<String>,
    pub diagnostic: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpatialReverbIrPackage {
    pub ir: SynthesizedIrBuffer,
    pub partitions: UniformIrPartitionSet,
    pub decay_slices: Vec<DecaySpectrumSlice>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TrueStereoConvIrPackage {
    pub ir: TrueStereoIrBuffer,
    pub iso3382: Iso3382Metrics,
    pub waterfall_slices: Vec<WaterfallSlice>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpatialReverbDualProjectState {
    pub spatial: SpatialReverbProjectState,
    pub conv: ConvolutionReverbProjectState,
    pub primary_conv_mode: bool,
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

pub fn load_project_convolution_reverb_optional(
    project: &Project,
) -> Result<Option<ConvolutionReverbProjectState>, ConvolutionReverbError> {
    let Some(raw_value) = project
        .extra_fields
        .get(CONVOLUTION_REVERB_STUDIO_EXTENSION_KEY)
    else {
        return Ok(None);
    };
    let mut state: ConvolutionReverbProjectState = serde_json::from_value(raw_value.clone())
        .map_err(|err| ConvolutionReverbError::DeserializationFailed {
            reason: err.to_string(),
        })?;
    state.validate_and_clamp()?;
    Ok(Some(state))
}

pub fn store_project_convolution_reverb_optional(
    project: &mut Project,
    state: Option<&ConvolutionReverbProjectState>,
) -> Result<(), ConvolutionReverbError> {
    match state {
        Some(value) => store_project_convolution_reverb(project, value),
        None => {
            project
                .extra_fields
                .remove(CONVOLUTION_REVERB_STUDIO_EXTENSION_KEY);
            Ok(())
        }
    }
}

pub fn sync_room_geometry_to_conv_spec(state: &SpatialReverbProjectState) -> ConvAcousticRoomSpec {
    let length_m = finite_or(state.room.length_m, 26.0).clamp(CONV_MIN_LENGTH, CONV_MAX_LENGTH);
    let width_m = finite_or(state.room.width_m, 16.0).clamp(CONV_MIN_WIDTH, CONV_MAX_WIDTH);
    let height_m = finite_or(state.room.height_m, 12.0).clamp(CONV_MIN_HEIGHT, CONV_MAX_HEIGHT);

    let source_pos_m = clamp_pos_in_room(
        state.placement.source_pos_m,
        length_m,
        width_m,
        height_m,
        WALL_CLEARANCE_M,
    );
    let listener_pos_m = clamp_pos_in_room(
        state.placement.listener_pos_m,
        length_m,
        width_m,
        height_m,
        WALL_CLEARANCE_M,
    );
    let listener_ear_spacing_m = finite_or(state.placement.ear_spacing_m, 0.21)
        .clamp(CONV_MIN_EAR_SPACING, CONV_MAX_EAR_SPACING);

    let mut walls = [ConvSurfaceAbsorption6Band::wood_paneling(); 6];
    for (dst, src) in walls.iter_mut().zip(state.room.wall_materials.iter()) {
        let a250 = finite_or(src.absorption_bands[0], 0.14);
        let a1k = finite_or(src.absorption_bands[1], 0.12);
        let a4k = finite_or(src.absorption_bands[2], 0.11);
        let alpha = [
            (a250 * 0.90).clamp(MIN_ALPHA, MAX_ALPHA),
            a250.clamp(MIN_ALPHA, MAX_ALPHA),
            (0.5 * (a250 + a1k)).clamp(MIN_ALPHA, MAX_ALPHA),
            a1k.clamp(MIN_ALPHA, MAX_ALPHA),
            (0.5 * (a1k + a4k)).clamp(MIN_ALPHA, MAX_ALPHA),
            a4k.clamp(MIN_ALPHA, MAX_ALPHA),
        ];
        *dst = ConvSurfaceAbsorption6Band {
            bands_hz: ABSORPTION_BANDS_HZ,
            alpha,
        };
    }

    ConvAcousticRoomSpec {
        length_m,
        width_m,
        height_m,
        source_pos_m,
        listener_pos_m,
        listener_ear_spacing_m,
        walls,
        air_absorption_scale: finite_or(state.early.air_absorption_scale, 1.0)
            .clamp(CONV_MIN_AIR_ABSORPTION, CONV_MAX_AIR_ABSORPTION),
        diffusion_pct: finite_or(state.tail.diffusion_pct, 75.0)
            .clamp(CONV_MIN_DIFFUSION, CONV_MAX_DIFFUSION),
        seed: state.seed,
    }
}

pub fn sync_conv_room_to_spatial_state(
    conv: &ConvolutionReverbProjectState,
) -> SpatialReverbProjectState {
    let mut spatial = SpatialReverbProjectState::default_concert_hall();
    spatial.room.length_m = finite_or(conv.room.length_m, spatial.room.length_m).clamp(1.5, 80.0);
    spatial.room.width_m = finite_or(conv.room.width_m, spatial.room.width_m).clamp(1.5, 60.0);
    spatial.room.height_m = finite_or(conv.room.height_m, spatial.room.height_m).clamp(2.0, 40.0);
    for (dst, src) in spatial
        .room
        .wall_materials
        .iter_mut()
        .zip(conv.room.walls.iter())
    {
        let a250 = finite_or(src.alpha[1], 0.14).clamp(MIN_ABSORPTION_COEFF, MAX_ABSORPTION_COEFF);
        let a1k = finite_or(src.alpha[3], 0.12).clamp(MIN_ABSORPTION_COEFF, MAX_ABSORPTION_COEFF);
        let a4k = finite_or(src.alpha[5], 0.11).clamp(MIN_ABSORPTION_COEFF, MAX_ABSORPTION_COEFF);
        let a8k = (a4k * 1.05).clamp(MIN_ABSORPTION_COEFF, MAX_ABSORPTION_COEFF);
        *dst = WallMaterialSpec {
            preset: WallMaterialPreset::WoodPaneling,
            absorption_bands: [a250, a1k, a4k, a8k],
            scattering: dst.scattering,
        };
    }
    spatial.placement.source_pos_m = clamp_pos_in_room(
        conv.room.source_pos_m,
        spatial.room.length_m,
        spatial.room.width_m,
        spatial.room.height_m,
        WALL_SAFETY_MARGIN_M,
    );
    spatial.placement.listener_pos_m = clamp_pos_in_room(
        conv.room.listener_pos_m,
        spatial.room.length_m,
        spatial.room.width_m,
        spatial.room.height_m,
        WALL_SAFETY_MARGIN_M,
    );
    spatial.placement.ear_spacing_m = finite_or(conv.room.listener_ear_spacing_m, 0.175);
    spatial.early.pre_delay_ms = finite_or(conv.sculpt.pre_delay_ms, spatial.early.pre_delay_ms);
    spatial.early.air_absorption_scale = finite_or(
        conv.room.air_absorption_scale,
        spatial.early.air_absorption_scale,
    );
    spatial.tail.diffusion_pct = finite_or(conv.room.diffusion_pct, spatial.tail.diffusion_pct);
    spatial.tail.mod_rate_hz = finite_or(conv.modulation.mod_rate_hz, spatial.tail.mod_rate_hz);
    spatial.tail.mod_depth_cents = finite_or(
        conv.modulation.mod_depth_cents,
        spatial.tail.mod_depth_cents,
    );
    spatial.tail.dry_wet_pct = finite_or(conv.modulation.dry_wet_pct, spatial.tail.dry_wet_pct);
    spatial.seed = conv.room.seed;
    let _ = spatial.validate_and_clamp();
    spatial.checksum_fnv1a = spatial.compute_state_fnv1a();
    spatial
}

pub fn load_project_spatial_or_conv_reverb(
    project: &Project,
) -> Result<Option<SpatialReverbDualProjectState>, SpatialReverbModelError> {
    let spatial_opt = load_project_spatial_reverb_optional(project)?;
    let conv_opt = load_project_convolution_reverb_optional(project).map_err(|err| {
        SpatialReverbModelError::DeserializationFailed {
            reason: err.to_string(),
        }
    })?;

    match (spatial_opt, conv_opt) {
        (Some(spatial), Some(conv)) => Ok(Some(SpatialReverbDualProjectState {
            spatial,
            conv,
            primary_conv_mode: false,
        })),
        (Some(spatial), None) => {
            let mut conv = ConvolutionReverbProjectState::default_concert_hall();
            conv.room = sync_room_geometry_to_conv_spec(&spatial);
            conv.sculpt.pre_delay_ms = spatial.early.pre_delay_ms;
            conv.modulation.dry_wet_pct = spatial.tail.dry_wet_pct;
            conv.modulation.mod_rate_hz = spatial.tail.mod_rate_hz;
            conv.modulation.mod_depth_cents = spatial.tail.mod_depth_cents;
            let _ = conv.validate_and_clamp();
            Ok(Some(SpatialReverbDualProjectState {
                spatial,
                conv,
                primary_conv_mode: false,
            }))
        }
        (None, Some(conv)) => {
            let spatial = sync_conv_room_to_spatial_state(&conv);
            Ok(Some(SpatialReverbDualProjectState {
                spatial,
                conv,
                primary_conv_mode: true,
            }))
        }
        (None, None) => Ok(None),
    }
}

pub fn store_project_spatial_and_conv_reverb(
    project: &mut Project,
    spatial: Option<&SpatialReverbProjectState>,
    conv: Option<&ConvolutionReverbProjectState>,
) -> Result<(), SpatialReverbModelError> {
    store_project_spatial_reverb_optional(project, spatial)?;
    store_project_convolution_reverb_optional(project, conv).map_err(|err| {
        SpatialReverbModelError::SerializationFailed {
            reason: err.to_string(),
        }
    })?;
    Ok(())
}

pub fn convert_conv_room_to_synth(room: &ConvAcousticRoomSpec) -> SynthAcousticRoomSpec {
    let mut walls =
        [SynthSurfaceAbsorption6Band::from_alpha([0.14, 0.12, 0.10, 0.11, 0.13, 0.16]); 6];
    for (dst, src) in walls.iter_mut().zip(room.walls.iter()) {
        *dst = SynthSurfaceAbsorption6Band {
            bands_hz: BAND_CENTERS_HZ,
            alpha: src.alpha,
        };
    }
    SynthAcousticRoomSpec {
        length_m: room.length_m,
        width_m: room.width_m,
        height_m: room.height_m,
        source_pos_m: room.source_pos_m,
        listener_pos_m: room.listener_pos_m,
        listener_ear_spacing_m: room.listener_ear_spacing_m,
        walls,
        air_absorption_scale: room.air_absorption_scale,
        diffusion_pct: room.diffusion_pct,
        seed: room.seed,
    }
}

pub fn convert_conv_sculpt_to_synth(sculpt: &ConvIrSculptParams) -> SynthIrSculptParams {
    SynthIrSculptParams {
        pre_delay_ms: sculpt.pre_delay_ms,
        time_stretch_ratio: sculpt.time_stretch_ratio,
        reverse: sculpt.reverse,
        early_late_split_ms: sculpt.early_late_split_ms,
        early_gain_db: sculpt.early_gain_db,
        late_gain_db: sculpt.late_gain_db,
        stereo_width_pct: sculpt.stereo_width_pct,
        high_cut_hz: sculpt.high_cut_hz,
        low_cut_hz: sculpt.low_cut_hz,
        amp_envelope: sculpt
            .amp_envelope
            .iter()
            .map(|n| SynthEnvelopeNode {
                time_norm: n.time_norm,
                value_norm: n.value_norm,
                curve: n.curve,
            })
            .collect(),
        filter_envelope: sculpt
            .filter_envelope
            .iter()
            .map(|n| SynthEnvelopeNode {
                time_norm: n.time_norm,
                value_norm: n.value_norm,
                curve: n.curve,
            })
            .collect(),
    }
}

pub fn synthesize_conv_ir_and_iso3382(
    conv: &ConvolutionReverbProjectState,
    sample_rate: u32,
    max_duration_s: f64,
    slice_count: usize,
) -> Result<TrueStereoConvIrPackage, AcousticSynthError> {
    let synth_room = convert_conv_room_to_synth(&conv.room);
    let synth_sculpt = convert_conv_sculpt_to_synth(&conv.sculpt);
    let raw_ir = synthesize_room_ir(&synth_room, &synth_sculpt, sample_rate, max_duration_s)?;
    let ir = apply_ir_sculpting(&raw_ir, &synth_sculpt)?;
    let iso3382 = analyze_iso3382_metrics(&ir)?;
    let waterfall_slices = extract_waterfall_slices(&ir, slice_count.max(8));
    Ok(TrueStereoConvIrPackage {
        ir,
        iso3382,
        waterfall_slices,
    })
}

pub fn analyze_spatial_reverb_iso3382(
    state: &SpatialReverbProjectState,
    sample_rate: u32,
) -> Result<Iso3382Metrics, AcousticSynthError> {
    let mut conv = ConvolutionReverbProjectState::default_concert_hall();
    conv.room = sync_room_geometry_to_conv_spec(state);
    conv.sculpt.pre_delay_ms = state.early.pre_delay_ms;
    let pkg = synthesize_conv_ir_and_iso3382(&conv, sample_rate, 2.0, 12)?;
    Ok(pkg.iso3382)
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
    let conv_reverb_present = project
        .extra_fields
        .contains_key(CONVOLUTION_REVERB_STUDIO_EXTENSION_KEY);

    if !project
        .extra_fields
        .contains_key(SPATIAL_REVERB_EXTENSION_KEY)
    {
        let iso3382_metrics = load_project_convolution_reverb_optional(project)
            .ok()
            .flatten()
            .and_then(|conv| {
                synthesize_conv_ir_and_iso3382(&conv, 48_000, 1.5, 12)
                    .ok()
                    .map(|pkg| pkg.iso3382)
            });
        return SpatialReverbExtensionHealth {
            extension_key: SPATIAL_REVERB_EXTENSION_KEY.to_string(),
            present: false,
            conv_reverb_present,
            checksum_valid: true,
            ir_synth_valid: true,
            active_preset_id: String::new(),
            checksum_fnv1a: 0,
            ray_count: 0,
            partition_count: 0,
            iso3382_metrics,
            coexisting_other_keys,
            diagnostic: None,
        };
    }

    match load_project_spatial_reverb_optional(project) {
        Ok(Some(state)) => match synthesize_spatial_reverb_ir_package(&state, 48_000, 12) {
            Ok(pkg) => {
                let iso3382_metrics = analyze_spatial_reverb_iso3382(&state, 48_000).ok();
                SpatialReverbExtensionHealth {
                    extension_key: SPATIAL_REVERB_EXTENSION_KEY.to_string(),
                    present: true,
                    conv_reverb_present,
                    checksum_valid: true,
                    ir_synth_valid: true,
                    active_preset_id: state.active_preset_id,
                    checksum_fnv1a: state.checksum_fnv1a,
                    ray_count: pkg.ir.rays.len(),
                    partition_count: pkg.partitions.partition_count,
                    iso3382_metrics,
                    coexisting_other_keys,
                    diagnostic: None,
                }
            }
            Err(err) => SpatialReverbExtensionHealth {
                extension_key: SPATIAL_REVERB_EXTENSION_KEY.to_string(),
                present: true,
                conv_reverb_present,
                checksum_valid: true,
                ir_synth_valid: false,
                active_preset_id: state.active_preset_id,
                checksum_fnv1a: state.checksum_fnv1a,
                ray_count: 0,
                partition_count: 0,
                iso3382_metrics: None,
                coexisting_other_keys,
                diagnostic: Some(err.to_string()),
            },
        },
        Ok(None) => SpatialReverbExtensionHealth {
            extension_key: SPATIAL_REVERB_EXTENSION_KEY.to_string(),
            present: false,
            conv_reverb_present,
            checksum_valid: true,
            ir_synth_valid: true,
            active_preset_id: String::new(),
            checksum_fnv1a: 0,
            ray_count: 0,
            partition_count: 0,
            iso3382_metrics: None,
            coexisting_other_keys,
            diagnostic: None,
        },
        Err(err) => SpatialReverbExtensionHealth {
            extension_key: SPATIAL_REVERB_EXTENSION_KEY.to_string(),
            present: true,
            conv_reverb_present,
            checksum_valid: false,
            ir_synth_valid: false,
            active_preset_id: String::new(),
            checksum_fnv1a: 0,
            ray_count: 0,
            partition_count: 0,
            iso3382_metrics: None,
            coexisting_other_keys,
            diagnostic: Some(err.to_string()),
        },
    }
}

fn finite_or(value: f64, fallback: f64) -> f64 {
    if value.is_finite() { value } else { fallback }
}

fn clamp_pos_in_room(
    pos: [f64; 3],
    length_m: f64,
    width_m: f64,
    height_m: f64,
    margin: f64,
) -> [f64; 3] {
    let max_x = (length_m - margin).max(margin);
    let max_y = (width_m - margin).max(margin);
    let max_z = (height_m - margin).max(margin);
    [
        finite_or(pos[0], length_m * 0.5).clamp(margin, max_x),
        finite_or(pos[1], width_m * 0.5).clamp(margin, max_y),
        finite_or(pos[2], (height_m * 0.25).clamp(margin, max_z)).clamp(margin, max_z),
    ]
}
