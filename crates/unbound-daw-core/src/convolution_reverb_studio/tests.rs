use std::collections::{BTreeMap, BTreeSet};

use crate::model::Project;
use crate::patch::NonEmptyString;
use crate::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};

use super::{
    AcousticRoomSpec, CONVOLUTION_REVERB_SCHEMA_VERSION, CONVOLUTION_REVERB_STUDIO_EXTENSION_KEY,
    ConvolutionReverbError, ConvolutionReverbPreset, ConvolutionReverbProjectState, EnvelopeNode,
    IrChannelTopology, IrSculptParams, MAX_AIR_ABSORPTION_SCALE, MAX_DIFFUSION_PCT,
    MAX_DRY_WET_PCT, MAX_DUCKING_DEPTH_DB, MAX_DUCKING_RELEASE_MS, MAX_DUCKING_THRESHOLD_DB,
    MAX_EAR_SPACING_M, MAX_EARLY_LATE_SPLIT_MS, MAX_GAIN_DB, MAX_HIGH_CUT_HZ, MAX_MOD_DEPTH_CENTS,
    MAX_MOD_RATE_HZ, MAX_PRE_DELAY_MS, MAX_ROOM_HEIGHT_M, MAX_ROOM_LENGTH_M, MAX_ROOM_WIDTH_M,
    MAX_SHIMMER_MIX_PCT, MAX_SHIMMER_SEMITONES, MAX_STEREO_WIDTH_PCT, MAX_SURFACE_ALPHA,
    MAX_TIME_STRETCH_RATIO, MIN_AIR_ABSORPTION_SCALE, MIN_CUTOFF_GAP_HZ, MIN_DIFFUSION_PCT,
    MIN_DRY_WET_PCT, MIN_DUCKING_DEPTH_DB, MIN_DUCKING_RELEASE_MS, MIN_DUCKING_THRESHOLD_DB,
    MIN_EAR_SPACING_M, MIN_EARLY_LATE_SPLIT_MS, MIN_GAIN_DB, MIN_HIGH_CUT_HZ, MIN_LOW_CUT_HZ,
    MIN_MOD_DEPTH_CENTS, MIN_MOD_RATE_HZ, MIN_PRE_DELAY_MS, MIN_ROOM_HEIGHT_M, MIN_ROOM_LENGTH_M,
    MIN_ROOM_WIDTH_M, MIN_SHIMMER_MIX_PCT, MIN_SHIMMER_SEMITONES, MIN_STEREO_WIDTH_PCT,
    MIN_SURFACE_ALPHA, MIN_TIME_STRETCH_RATIO, ROOM_WALL_MARGIN_M, ReverbSendModParams,
    SpacePresetKind, SurfaceAbsorption6Band,
};

fn make_test_project() -> Result<Project, Box<dyn std::error::Error>> {
    let name = NonEmptyString::new("ConvReverbTestProject")?;
    let timebase = Timebase::new(
        BpmMilli::new(120_000)?,
        TimeSignature::new(4, BeatUnit::Quarter)?,
    );
    Ok(Project::new(name, timebase))
}

#[test]
fn default_concert_hall_is_valid_and_true_stereo() -> Result<(), ConvolutionReverbError> {
    let mut state = ConvolutionReverbProjectState::default_concert_hall();
    assert_eq!(state.schema_version, CONVOLUTION_REVERB_SCHEMA_VERSION);
    assert_eq!(state.active_preset_id, "vienna_golden_hall");
    assert_eq!(state.topology, IrChannelTopology::TrueStereo4Ch);
    assert_eq!(state.topology.channel_count(), 4);
    assert_eq!(IrChannelTopology::Mono.channel_count(), 1);
    assert_eq!(IrChannelTopology::Stereo.channel_count(), 2);
    assert!(!state.topology.display_name_zh().is_empty());
    assert!(state.room.volume_m3() > 10_000.0);
    assert!(state.room.surface_area_m2() > 3_000.0);
    state.validate_and_clamp()?;
    Ok(())
}

#[test]
fn builtin_library_has_at_least_16_valid_chinese_presets() -> Result<(), ConvolutionReverbError> {
    let library = ConvolutionReverbProjectState::builtin_library();
    assert!(library.len() >= 16);

    let mut ids = BTreeSet::new();
    let mut kinds = BTreeSet::new();
    for mut preset in library {
        assert!(ids.insert(preset.id.clone()));
        assert!(!preset.name.trim().is_empty());
        assert!(!preset.description.trim().is_empty());
        assert!(!preset.tags.is_empty());
        assert!(!preset.kind.display_name_zh().is_empty());
        assert!(
            preset
                .name
                .chars()
                .any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c))
        );
        kinds.insert(preset.kind);
        let before = preset.clone();
        preset.validate_and_clamp(&preset.id.clone())?;
        assert_eq!(preset, before);
    }

    assert!(kinds.contains(&SpacePresetKind::ConcertHall));
    assert!(kinds.contains(&SpacePresetKind::ChamberRoom));
    assert!(kinds.contains(&SpacePresetKind::Cathedral));
    assert!(kinds.contains(&SpacePresetKind::StudioBooth));
    assert!(kinds.contains(&SpacePresetKind::VintagePlate));
    assert!(kinds.contains(&SpacePresetKind::SpringTank));
    assert!(ids.contains("vienna_golden_hall"));
    assert!(ids.contains("berlin_chamber_hall"));
    assert!(ids.contains("notre_dame_cathedral"));
    assert!(ids.contains("wood_control_room"));
    assert!(ids.contains("classic_emt140_plate"));
    assert!(ids.contains("vintage_guitar_spring"));
    assert!(ids.contains("ancient_wooden_opera_stage"));
    Ok(())
}

#[test]
fn sample_envelope_handles_all_boundaries_and_curves() {
    assert_eq!(IrSculptParams::sample_envelope(&[], 0.5), 1.0);

    let single = [EnvelopeNode::new(0.4, 0.75, 0.0)];
    assert_eq!(IrSculptParams::sample_envelope(&single, -1.0), 0.75);
    assert_eq!(IrSculptParams::sample_envelope(&single, 0.4), 0.75);
    assert_eq!(IrSculptParams::sample_envelope(&single, 2.0), 0.75);
    assert_eq!(IrSculptParams::sample_envelope(&single, f64::NAN), 0.75);

    let linear = [
        EnvelopeNode::new(0.0, 0.0, 0.0),
        EnvelopeNode::new(1.0, 1.0, 0.0),
    ];
    assert!((IrSculptParams::sample_envelope(&linear, 0.0) - 0.0).abs() <= 1e-12);
    assert!((IrSculptParams::sample_envelope(&linear, 0.25) - 0.25).abs() <= 1e-12);
    assert!((IrSculptParams::sample_envelope(&linear, 0.5) - 0.5).abs() <= 1e-12);
    assert!((IrSculptParams::sample_envelope(&linear, 1.0) - 1.0).abs() <= 1e-12);
    assert!((IrSculptParams::sample_envelope(&linear, -0.5) - 0.0).abs() <= 1e-12);
    assert!((IrSculptParams::sample_envelope(&linear, 1.5) - 1.0).abs() <= 1e-12);

    let convex = [
        EnvelopeNode::new(0.0, 0.0, 0.5),
        EnvelopeNode::new(1.0, 1.0, 0.0),
    ];
    let concave = [
        EnvelopeNode::new(0.0, 0.0, -0.5),
        EnvelopeNode::new(1.0, 1.0, 0.0),
    ];
    let mid_convex = IrSculptParams::sample_envelope(&convex, 0.5);
    let mid_concave = IrSculptParams::sample_envelope(&concave, 0.5);
    assert!(mid_convex < 0.5);
    assert!(mid_concave > 0.5);
    assert!((mid_convex - 0.25).abs() <= 1e-12);
    assert!((mid_concave - 0.5_f64.sqrt()).abs() <= 1e-12);

    let unsorted = [
        EnvelopeNode::new(1.0, 0.2, 0.0),
        EnvelopeNode::new(0.0, 1.0, 0.0),
        EnvelopeNode::new(0.5, 0.6, 0.0),
    ];
    let a = IrSculptParams::sample_envelope(&unsorted, 0.25);
    let b = IrSculptParams::sample_envelope(&unsorted, 0.25);
    assert_eq!(a.to_bits(), b.to_bits());
    assert!((a - 0.8).abs() <= 1e-12);

    let step = [
        EnvelopeNode::new(0.0, 1.0, 0.0),
        EnvelopeNode::new(0.5, 0.8, 0.0),
        EnvelopeNode::new(0.5, 0.3, 0.0),
        EnvelopeNode::new(1.0, 0.0, 0.0),
    ];
    let before_step = IrSculptParams::sample_envelope(&step, 0.25);
    let after_step = IrSculptParams::sample_envelope(&step, 0.75);
    assert!((before_step - 0.9).abs() <= 1e-12);
    assert!((after_step - 0.15).abs() <= 1e-12);
}

#[test]
fn validate_and_clamp_enforces_all_numeric_bounds() -> Result<(), ConvolutionReverbError> {
    let mut state = ConvolutionReverbProjectState::default_concert_hall();
    state.sculpt.pre_delay_ms = 9999.0;
    state.sculpt.time_stretch_ratio = 0.01;
    state.sculpt.early_late_split_ms = 999.0;
    state.sculpt.early_gain_db = -120.0;
    state.sculpt.late_gain_db = 48.0;
    state.sculpt.stereo_width_pct = 400.0;
    state.sculpt.high_cut_hz = 1000.0;
    state.sculpt.low_cut_hz = 1900.0;
    state.sculpt.amp_envelope = vec![
        EnvelopeNode::new(1.5, 2.0, 3.0),
        EnvelopeNode::new(-0.5, -1.0, -3.0),
    ];

    state.room.length_m = 500.0;
    state.room.width_m = 0.2;
    state.room.height_m = 0.5;
    state.room.source_pos_m = [-10.0, 50.0, 100.0];
    state.room.listener_pos_m = [999.0, -5.0, -1.0];
    state.room.listener_ear_spacing_m = 5.0;
    state.room.walls[0].alpha = [-0.5, 0.0, 0.5, 1.0, 2.5, 0.2];
    state.room.air_absorption_scale = 9.0;
    state.room.diffusion_pct = -40.0;

    state.modulation.mod_rate_hz = 50.0;
    state.modulation.mod_depth_cents = -10.0;
    state.modulation.shimmer_mix_pct = 200.0;
    state.modulation.shimmer_semitones = 99;
    state.modulation.ducking_threshold_db = 12.0;
    state.modulation.ducking_depth_db = 90.0;
    state.modulation.ducking_release_ms = 1.0;
    state.modulation.dry_wet_pct = 150.0;

    state.validate_and_clamp()?;

    assert_eq!(state.sculpt.pre_delay_ms, MAX_PRE_DELAY_MS);
    assert_eq!(state.sculpt.time_stretch_ratio, MIN_TIME_STRETCH_RATIO);
    assert_eq!(state.sculpt.early_late_split_ms, MAX_EARLY_LATE_SPLIT_MS);
    assert_eq!(state.sculpt.early_gain_db, MIN_GAIN_DB);
    assert_eq!(state.sculpt.late_gain_db, MAX_GAIN_DB);
    assert_eq!(state.sculpt.stereo_width_pct, MAX_STEREO_WIDTH_PCT);
    assert_eq!(state.sculpt.high_cut_hz, MIN_HIGH_CUT_HZ);
    assert!(state.sculpt.low_cut_hz <= state.sculpt.high_cut_hz - MIN_CUTOFF_GAP_HZ);
    assert!(state.sculpt.low_cut_hz >= MIN_LOW_CUT_HZ);
    assert_eq!(state.sculpt.amp_envelope[0].time_norm, 0.0);
    assert_eq!(state.sculpt.amp_envelope[0].value_norm, 0.0);
    assert_eq!(state.sculpt.amp_envelope[0].curve, -1.0);
    assert_eq!(state.sculpt.amp_envelope[1].time_norm, 1.0);
    assert_eq!(state.sculpt.amp_envelope[1].value_norm, 1.0);
    assert_eq!(state.sculpt.amp_envelope[1].curve, 1.0);

    assert_eq!(state.room.length_m, MAX_ROOM_LENGTH_M);
    assert_eq!(state.room.width_m, MIN_ROOM_WIDTH_M);
    assert_eq!(state.room.height_m, MIN_ROOM_HEIGHT_M);
    assert_eq!(state.room.source_pos_m[0], ROOM_WALL_MARGIN_M);
    assert_eq!(
        state.room.source_pos_m[1],
        MIN_ROOM_WIDTH_M - ROOM_WALL_MARGIN_M
    );
    assert_eq!(
        state.room.source_pos_m[2],
        MIN_ROOM_HEIGHT_M - ROOM_WALL_MARGIN_M
    );
    assert_eq!(
        state.room.listener_pos_m[0],
        MAX_ROOM_LENGTH_M - ROOM_WALL_MARGIN_M
    );
    assert_eq!(state.room.listener_pos_m[1], ROOM_WALL_MARGIN_M);
    assert_eq!(state.room.listener_pos_m[2], ROOM_WALL_MARGIN_M);
    assert_eq!(state.room.listener_ear_spacing_m, MAX_EAR_SPACING_M);
    assert_eq!(state.room.walls[0].alpha[0], MIN_SURFACE_ALPHA);
    assert_eq!(state.room.walls[0].alpha[4], MAX_SURFACE_ALPHA);
    assert_eq!(state.room.air_absorption_scale, MAX_AIR_ABSORPTION_SCALE);
    assert_eq!(state.room.diffusion_pct, MIN_DIFFUSION_PCT);

    assert_eq!(state.modulation.mod_rate_hz, MAX_MOD_RATE_HZ);
    assert_eq!(state.modulation.mod_depth_cents, MIN_MOD_DEPTH_CENTS);
    assert_eq!(state.modulation.shimmer_mix_pct, MAX_SHIMMER_MIX_PCT);
    assert_eq!(state.modulation.shimmer_semitones, MAX_SHIMMER_SEMITONES);
    assert_eq!(
        state.modulation.ducking_threshold_db,
        MAX_DUCKING_THRESHOLD_DB
    );
    assert_eq!(state.modulation.ducking_depth_db, MAX_DUCKING_DEPTH_DB);
    assert_eq!(state.modulation.ducking_release_ms, MIN_DUCKING_RELEASE_MS);
    assert_eq!(state.modulation.dry_wet_pct, MAX_DRY_WET_PCT);

    state.sculpt.pre_delay_ms = -5.0;
    state.sculpt.time_stretch_ratio = 99.0;
    state.sculpt.early_late_split_ms = 0.0;
    state.sculpt.stereo_width_pct = -10.0;
    state.sculpt.high_cut_hz = 99999.0;
    state.room.length_m = 0.1;
    state.room.width_m = 999.0;
    state.room.height_m = 999.0;
    state.room.listener_ear_spacing_m = 0.01;
    state.room.air_absorption_scale = -1.0;
    state.room.diffusion_pct = 999.0;
    state.modulation.mod_rate_hz = 0.001;
    state.modulation.mod_depth_cents = 999.0;
    state.modulation.shimmer_mix_pct = -5.0;
    state.modulation.shimmer_semitones = -99;
    state.modulation.ducking_threshold_db = -200.0;
    state.modulation.ducking_depth_db = -5.0;
    state.modulation.ducking_release_ms = 99999.0;
    state.modulation.dry_wet_pct = -5.0;

    state.validate_and_clamp()?;

    assert_eq!(state.sculpt.pre_delay_ms, MIN_PRE_DELAY_MS);
    assert_eq!(state.sculpt.time_stretch_ratio, MAX_TIME_STRETCH_RATIO);
    assert_eq!(state.sculpt.early_late_split_ms, MIN_EARLY_LATE_SPLIT_MS);
    assert_eq!(state.sculpt.stereo_width_pct, MIN_STEREO_WIDTH_PCT);
    assert_eq!(state.sculpt.high_cut_hz, MAX_HIGH_CUT_HZ);
    assert_eq!(state.room.length_m, MIN_ROOM_LENGTH_M);
    assert_eq!(state.room.width_m, MAX_ROOM_WIDTH_M);
    assert_eq!(state.room.height_m, MAX_ROOM_HEIGHT_M);
    assert_eq!(state.room.listener_ear_spacing_m, MIN_EAR_SPACING_M);
    assert_eq!(state.room.air_absorption_scale, MIN_AIR_ABSORPTION_SCALE);
    assert_eq!(state.room.diffusion_pct, MAX_DIFFUSION_PCT);
    assert_eq!(state.modulation.mod_rate_hz, MIN_MOD_RATE_HZ);
    assert_eq!(state.modulation.mod_depth_cents, MAX_MOD_DEPTH_CENTS);
    assert_eq!(state.modulation.shimmer_mix_pct, MIN_SHIMMER_MIX_PCT);
    assert_eq!(state.modulation.shimmer_semitones, MIN_SHIMMER_SEMITONES);
    assert_eq!(
        state.modulation.ducking_threshold_db,
        MIN_DUCKING_THRESHOLD_DB
    );
    assert_eq!(state.modulation.ducking_depth_db, MIN_DUCKING_DEPTH_DB);
    assert_eq!(state.modulation.ducking_release_ms, MAX_DUCKING_RELEASE_MS);
    assert_eq!(state.modulation.dry_wet_pct, MIN_DRY_WET_PCT);
    Ok(())
}

#[test]
fn validate_and_clamp_rejects_invalid_structural_and_non_finite_inputs() {
    let mut bad_ver = ConvolutionReverbProjectState::default_concert_hall();
    bad_ver.schema_version = 99;
    assert!(matches!(
        bad_ver.validate_and_clamp(),
        Err(ConvolutionReverbError::UnsupportedSchemaVersion { found: 99, .. })
    ));

    let mut zero_ver = ConvolutionReverbProjectState::default_concert_hall();
    zero_ver.schema_version = 0;
    assert!(matches!(
        zero_ver.validate_and_clamp(),
        Err(ConvolutionReverbError::UnsupportedSchemaVersion { found: 0, .. })
    ));

    let mut empty_id = ConvolutionReverbProjectState::default_concert_hall();
    empty_id.active_preset_id = "   ".to_string();
    assert!(matches!(
        empty_id.validate_and_clamp(),
        Err(ConvolutionReverbError::EmptyIdentifier { .. })
    ));

    let mut nan_sculpt = ConvolutionReverbProjectState::default_concert_hall();
    nan_sculpt.sculpt.pre_delay_ms = f64::NAN;
    assert!(matches!(
        nan_sculpt.validate_and_clamp(),
        Err(ConvolutionReverbError::NonFiniteValue { .. })
    ));

    let mut inf_room = ConvolutionReverbProjectState::default_concert_hall();
    inf_room.room.length_m = f64::INFINITY;
    assert!(matches!(
        inf_room.validate_and_clamp(),
        Err(ConvolutionReverbError::NonFiniteValue { .. })
    ));

    let mut bad_bands = ConvolutionReverbProjectState::default_concert_hall();
    bad_bands.room.walls[0].bands_hz = [125.0, 500.0, 250.0, 1000.0, 2000.0, 4000.0];
    assert!(matches!(
        bad_bands.validate_and_clamp(),
        Err(ConvolutionReverbError::InvalidAbsorptionBands)
    ));

    let mut mismatch = ConvolutionReverbProjectState::default_concert_hall();
    let custom = ConvolutionReverbPreset {
        id: "actual_id".to_string(),
        name: "自定义空间".to_string(),
        description: "测试预设".to_string(),
        kind: SpacePresetKind::CustomImported,
        tags: BTreeSet::new(),
        topology: IrChannelTopology::Stereo,
        sculpt: IrSculptParams::default(),
        room: AcousticRoomSpec::default(),
        modulation: ReverbSendModParams::default(),
    };
    mismatch
        .custom_presets
        .insert("wrong_key".to_string(), custom);
    assert!(matches!(
        mismatch.validate_and_clamp(),
        Err(ConvolutionReverbError::PresetKeyMismatch { .. })
    ));
}

#[test]
fn json_round_trip_is_byte_deterministic_and_project_extra_fields_work()
-> Result<(), Box<dyn std::error::Error>> {
    let mut preset_a = ConvolutionReverbPreset {
        id: "custom_alpha".to_string(),
        name: "自建木厅甲".to_string(),
        description: "测试自定义空间甲".to_string(),
        kind: SpacePresetKind::CustomImported,
        tags: BTreeSet::from(["自定义".to_string(), "大厅".to_string()]),
        topology: IrChannelTopology::TrueStereo4Ch,
        sculpt: IrSculptParams::default(),
        room: AcousticRoomSpec::default(),
        modulation: ReverbSendModParams::default(),
    };
    let mut preset_b = preset_a.clone();
    preset_b.id = "custom_beta".to_string();
    preset_b.name = "自建石厅乙".to_string();
    preset_b.room.walls = [SurfaceAbsorption6Band::stone_marble(); 6];

    let mut state1 = ConvolutionReverbProjectState::default_concert_hall();
    state1.upsert_custom_preset(preset_b.clone())?;
    state1.upsert_custom_preset(preset_a.clone())?;

    let mut state2 = ConvolutionReverbProjectState::default_concert_hall();
    state2.custom_presets = BTreeMap::new();
    preset_a.validate_and_clamp("a")?;
    preset_b.validate_and_clamp("b")?;
    state2.upsert_custom_preset(preset_a)?;
    state2.upsert_custom_preset(preset_b)?;

    let json1 = state1.to_extra_field_json()?;
    let json2 = state2.to_extra_field_json()?;
    assert_eq!(json1.as_bytes(), json2.as_bytes());

    let restored = ConvolutionReverbProjectState::from_extra_field_json(&json1)?;
    assert_eq!(restored, state1);
    let json3 = restored.to_extra_field_json()?;
    assert_eq!(json1.as_bytes(), json3.as_bytes());

    let mut project = make_test_project()?;
    assert!(ConvolutionReverbProjectState::load_from_project(&project)?.is_none());

    state1.save_to_project(&mut project)?;
    assert!(
        project
            .extra_fields
            .contains_key(CONVOLUTION_REVERB_STUDIO_EXTENSION_KEY)
    );
    let loaded = ConvolutionReverbProjectState::load_from_project(&project)?;
    assert_eq!(loaded, Some(state1.clone()));

    let mut applied = state1;
    let opera = applied.find_preset("ancient_wooden_opera_stage");
    assert!(opera.is_some());
    if let Some(p) = opera {
        applied.apply_preset(&p)?;
        assert_eq!(applied.active_preset_id, "ancient_wooden_opera_stage");
    }
    assert!(applied.remove_custom_preset("custom_alpha"));
    assert!(!applied.remove_custom_preset("non_existent"));

    assert!(ConvolutionReverbProjectState::from_extra_field_json("{invalid").is_err());
    Ok(())
}

#[test]
fn source_hygiene_guard() {
    let module_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("convolution_reverb_studio");
    let entries = std::fs::read_dir(&module_dir);
    assert!(entries.is_ok());
    let Ok(entries) = entries else { return };

    let slash_slash = concat!("/", "/");
    let slash_star = concat!("/", "*");
    let kw_u = concat!("un", "safe");
    let kw_e = concat!("ex", "tern");
    let kw_hm = concat!("Hash", "Map");
    let kw_hs = concat!("Hash", "Set");
    let call_uw = concat!(".un", "wrap(");
    let call_ex = concat!(".ex", "pect(");
    let macro_p = concat!("pa", "nic!");
    let macro_t = concat!("to", "do!");
    let macro_ui = concat!("unimple", "mented!");

    let mut checked_files = 0usize;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("rs") {
            continue;
        }
        checked_files += 1;
        let is_tests = path.file_name().and_then(|s| s.to_str()) == Some("tests.rs");
        let Ok(content) = std::fs::read_to_string(&path) else {
            continue;
        };
        assert!(!content.contains(slash_slash), "line comment in {:?}", path);
        assert!(!content.contains(slash_star), "block comment in {:?}", path);
        assert!(!content.contains(kw_u), "forbidden kw_u in {:?}", path);
        assert!(!content.contains(kw_e), "forbidden kw_e in {:?}", path);
        assert!(!content.contains(kw_hm), "forbidden kw_hm in {:?}", path);
        assert!(!content.contains(kw_hs), "forbidden kw_hs in {:?}", path);
        if !is_tests {
            assert!(
                !content.contains(call_uw),
                "forbidden call_uw in {:?}",
                path
            );
            assert!(
                !content.contains(call_ex),
                "forbidden call_ex in {:?}",
                path
            );
            assert!(
                !content.contains(macro_p),
                "forbidden macro_p in {:?}",
                path
            );
            assert!(
                !content.contains(macro_t),
                "forbidden macro_t in {:?}",
                path
            );
            assert!(
                !content.contains(macro_ui),
                "forbidden macro_ui in {:?}",
                path
            );
        }
    }
    assert!(checked_files >= 6);
}
