use std::collections::BTreeSet;

use crate::model::Project;
use crate::patch::NonEmptyString;
use crate::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};

use super::error::ConvolutionReverbError;
use super::persistence::{load_project_convolution_reverb, store_project_convolution_reverb};
use super::types::{
    CONVOLUTION_REVERB_SCHEMA_VERSION, CONVOLUTION_REVERB_STUDIO_EXTENSION_KEY,
    ConvolutionReverbPreset, ConvolutionReverbProjectState, EnvelopeNode, IrChannelTopology,
    IrSculptParams, MAX_AIR_ABSORPTION_SCALE, MAX_ALPHA, MAX_CURVE, MAX_DIFFUSION_PCT,
    MAX_DRY_WET_PCT, MAX_DUCKING_DEPTH_DB, MAX_DUCKING_RELEASE_MS, MAX_DUCKING_THRESHOLD_DB,
    MAX_EAR_SPACING_M, MAX_EARLY_GAIN_DB, MAX_EARLY_LATE_SPLIT_MS, MAX_HIGH_CUT_HZ,
    MAX_LATE_GAIN_DB, MAX_LOW_CUT_HZ, MAX_MOD_DEPTH_CENTS, MAX_MOD_RATE_HZ, MAX_PRE_DELAY_MS,
    MAX_ROOM_HEIGHT_M, MAX_ROOM_LENGTH_M, MAX_ROOM_WIDTH_M, MAX_SHIMMER_MIX_PCT,
    MAX_SHIMMER_SEMITONES, MAX_STEREO_WIDTH_PCT, MAX_TIME_STRETCH_RATIO, MIN_AIR_ABSORPTION_SCALE,
    MIN_ALPHA, MIN_CURVE, MIN_DIFFUSION_PCT, MIN_DRY_WET_PCT, MIN_DUCKING_DEPTH_DB,
    MIN_DUCKING_RELEASE_MS, MIN_DUCKING_THRESHOLD_DB, MIN_EAR_SPACING_M, MIN_EARLY_GAIN_DB,
    MIN_EARLY_LATE_SPLIT_MS, MIN_HIGH_CUT_HZ, MIN_LATE_GAIN_DB, MIN_LOW_CUT_HZ,
    MIN_MOD_DEPTH_CENTS, MIN_MOD_RATE_HZ, MIN_PRE_DELAY_MS, MIN_ROOM_HEIGHT_M, MIN_ROOM_LENGTH_M,
    MIN_ROOM_WIDTH_M, MIN_SHIMMER_MIX_PCT, MIN_SHIMMER_SEMITONES, MIN_STEREO_WIDTH_PCT,
    MIN_TIME_STRETCH_RATIO, SpacePresetKind, SurfaceAbsorption6Band, WALL_CLEARANCE_M,
};

#[test]
fn builtin_library_has_at_least_16_valid_unique_zh_presets() {
    let presets = ConvolutionReverbProjectState::builtin_library();
    assert!(presets.len() >= 16);

    let mut seen_ids = BTreeSet::new();
    let mut seen_kinds = BTreeSet::new();
    let mut seen_topologies = BTreeSet::new();

    for mut preset in presets {
        assert!(seen_ids.insert(preset.id.clone()));
        assert!(!preset.name_zh.trim().is_empty());
        assert!(!preset.category_zh.trim().is_empty());
        assert!(!preset.description_zh.trim().is_empty());
        assert!(
            preset
                .name_zh
                .chars()
                .any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c))
        );
        assert!(preset.validate_and_clamp().is_ok());
        assert!(preset.room.volume_m3() > 0.0);
        assert!(preset.room.surface_area_m2() > 0.0);
        seen_kinds.insert(preset.kind);
        seen_topologies.insert(preset.topology);
    }

    assert!(seen_kinds.contains(&SpacePresetKind::ConcertHall));
    assert!(seen_kinds.contains(&SpacePresetKind::ChamberRoom));
    assert!(seen_kinds.contains(&SpacePresetKind::Cathedral));
    assert!(seen_kinds.contains(&SpacePresetKind::StudioBooth));
    assert!(seen_kinds.contains(&SpacePresetKind::VintagePlate));
    assert!(seen_kinds.contains(&SpacePresetKind::SpringTank));
    assert!(seen_topologies.contains(&IrChannelTopology::Mono));
    assert!(seen_topologies.contains(&IrChannelTopology::Stereo));
    assert!(seen_topologies.contains(&IrChannelTopology::TrueStereo4Ch));
}

#[test]
fn default_concert_hall_is_valid_and_matches_default_trait() {
    let mut state = ConvolutionReverbProjectState::default();
    let explicit = ConvolutionReverbProjectState::default_concert_hall();
    assert_eq!(state, explicit);
    assert_eq!(state.schema_version, CONVOLUTION_REVERB_SCHEMA_VERSION);
    assert_eq!(state.active_preset_id, "vienna_golden_hall");
    assert_eq!(state.topology, IrChannelTopology::TrueStereo4Ch);
    assert_eq!(state.topology.channel_count(), 4);
    assert!(state.validate_and_clamp().is_ok());
}

#[test]
fn topology_and_preset_kind_metadata_are_non_empty() {
    let topologies = [
        (IrChannelTopology::Mono, 1usize),
        (IrChannelTopology::Stereo, 2usize),
        (IrChannelTopology::TrueStereo4Ch, 4usize),
    ];
    for (topo, expected_ch) in topologies {
        assert_eq!(topo.channel_count(), expected_ch);
        assert!(!topo.display_name_zh().is_empty());
    }

    let kinds = [
        SpacePresetKind::ConcertHall,
        SpacePresetKind::ChamberRoom,
        SpacePresetKind::Cathedral,
        SpacePresetKind::StudioBooth,
        SpacePresetKind::VintagePlate,
        SpacePresetKind::SpringTank,
        SpacePresetKind::CustomImported,
    ];
    for kind in kinds {
        assert!(!kind.display_name_zh().is_empty());
    }
}

#[test]
fn sample_envelope_handles_all_edge_cases_and_curves() {
    assert!((IrSculptParams::sample_envelope(&[], 0.5) - 1.0).abs() < 1e-12);

    let single = [EnvelopeNode::new(0.4, 0.65, 0.0)];
    assert!((IrSculptParams::sample_envelope(&single, 0.0) - 0.65).abs() < 1e-12);
    assert!((IrSculptParams::sample_envelope(&single, 0.4) - 0.65).abs() < 1e-12);
    assert!((IrSculptParams::sample_envelope(&single, 1.0) - 0.65).abs() < 1e-12);

    let linear = [
        EnvelopeNode::new(1.0, 0.2, 0.0),
        EnvelopeNode::new(0.0, 1.0, 0.0),
    ];
    assert!((IrSculptParams::sample_envelope(&linear, -0.5) - 1.0).abs() < 1e-12);
    assert!((IrSculptParams::sample_envelope(&linear, 0.0) - 1.0).abs() < 1e-12);
    assert!((IrSculptParams::sample_envelope(&linear, 0.25) - 0.8).abs() < 1e-12);
    assert!((IrSculptParams::sample_envelope(&linear, 0.5) - 0.6).abs() < 1e-12);
    assert!((IrSculptParams::sample_envelope(&linear, 1.0) - 0.2).abs() < 1e-12);
    assert!((IrSculptParams::sample_envelope(&linear, 1.5) - 0.2).abs() < 1e-12);
    assert!((IrSculptParams::sample_envelope(&linear, f64::NEG_INFINITY) - 1.0).abs() < 1e-12);
    assert!((IrSculptParams::sample_envelope(&linear, f64::INFINITY) - 0.2).abs() < 1e-12);
    assert!((IrSculptParams::sample_envelope(&linear, f64::NAN) - 0.2).abs() < 1e-12);

    let duplicate_t = [
        EnvelopeNode::new(0.0, 1.0, 0.0),
        EnvelopeNode::new(0.5, 0.8, 0.0),
        EnvelopeNode::new(0.5, 0.3, 0.0),
        EnvelopeNode::new(1.0, 0.0, 0.0),
    ];
    let at_half = IrSculptParams::sample_envelope(&duplicate_t, 0.5);
    assert!((0.0..=1.0).contains(&at_half));

    let concave_up = [
        EnvelopeNode::new(0.0, 0.0, 1.0),
        EnvelopeNode::new(1.0, 1.0, 0.0),
    ];
    let convex_up = [
        EnvelopeNode::new(0.0, 0.0, -1.0),
        EnvelopeNode::new(1.0, 1.0, 0.0),
    ];
    let mid_concave = IrSculptParams::sample_envelope(&concave_up, 0.5);
    let mid_convex = IrSculptParams::sample_envelope(&convex_up, 0.5);
    assert!(mid_concave < 0.5);
    assert!(mid_convex > 0.5);

    let mut prev = 0.0;
    for step in 0..=20 {
        let t = f64::from(step) / 20.0;
        let val = IrSculptParams::sample_envelope(&concave_up, t);
        assert!(val >= prev - 1e-12);
        prev = val;
    }

    let only_nan = [EnvelopeNode::new(f64::NAN, 0.5, 0.0)];
    assert!((IrSculptParams::sample_envelope(&only_nan, 0.5) - 1.0).abs() < 1e-12);
}

#[test]
fn validate_and_clamp_enforces_all_parameter_boundaries() {
    let mut state = ConvolutionReverbProjectState::default_concert_hall();
    state.sculpt.pre_delay_ms = -50.0;
    state.sculpt.time_stretch_ratio = 99.0;
    state.sculpt.early_late_split_ms = 0.0;
    state.sculpt.early_gain_db = 99.0;
    state.sculpt.late_gain_db = -120.0;
    state.sculpt.stereo_width_pct = 500.0;
    state.sculpt.low_cut_hz = 5_000.0;
    state.sculpt.high_cut_hz = 200.0;
    state.sculpt.amp_envelope = vec![
        EnvelopeNode::new(1.4, 2.0, 5.0),
        EnvelopeNode::new(-0.3, -1.0, -5.0),
    ];
    state.sculpt.filter_envelope.clear();

    state.room.length_m = 500.0;
    state.room.width_m = 0.2;
    state.room.height_m = 100.0;
    state.room.source_pos_m = [-10.0, 99.0, 100.0];
    state.room.listener_pos_m = [999.0, -5.0, -1.0];
    state.room.listener_ear_spacing_m = 2.5;
    state.room.walls[0].alpha = [-0.5, 0.0, 0.5, 1.5, 2.0, 0.001];
    state.room.air_absorption_scale = -1.0;
    state.room.diffusion_pct = 150.0;

    state.modulation.mod_rate_hz = 50.0;
    state.modulation.mod_depth_cents = -5.0;
    state.modulation.shimmer_mix_pct = 200.0;
    state.modulation.shimmer_semitones = 48;
    state.modulation.ducking_threshold_db = 12.0;
    state.modulation.ducking_depth_db = 90.0;
    state.modulation.ducking_release_ms = 1.0;
    state.modulation.dry_wet_pct = -10.0;

    assert!(state.validate_and_clamp().is_ok());

    assert!((state.sculpt.pre_delay_ms - MIN_PRE_DELAY_MS).abs() < 1e-12);
    assert!((state.sculpt.time_stretch_ratio - MAX_TIME_STRETCH_RATIO).abs() < 1e-12);
    assert!((state.sculpt.early_late_split_ms - MIN_EARLY_LATE_SPLIT_MS).abs() < 1e-12);
    assert!((state.sculpt.early_gain_db - MAX_EARLY_GAIN_DB).abs() < 1e-12);
    assert!((state.sculpt.late_gain_db - MIN_LATE_GAIN_DB).abs() < 1e-12);
    assert!((state.sculpt.stereo_width_pct - MAX_STEREO_WIDTH_PCT).abs() < 1e-12);
    assert!(state.sculpt.low_cut_hz <= state.sculpt.high_cut_hz);
    assert!((MIN_LOW_CUT_HZ..=MAX_LOW_CUT_HZ).contains(&state.sculpt.low_cut_hz));
    assert!((MIN_HIGH_CUT_HZ..=MAX_HIGH_CUT_HZ).contains(&state.sculpt.high_cut_hz));
    assert_eq!(state.sculpt.amp_envelope.len(), 2);
    assert!((state.sculpt.amp_envelope[0].time_norm - 0.0).abs() < 1e-12);
    assert!((state.sculpt.amp_envelope[0].value_norm - 0.0).abs() < 1e-12);
    assert!((state.sculpt.amp_envelope[0].curve - MIN_CURVE).abs() < 1e-12);
    assert!((state.sculpt.amp_envelope[1].time_norm - 1.0).abs() < 1e-12);
    assert!((state.sculpt.amp_envelope[1].value_norm - 1.0).abs() < 1e-12);
    assert!((state.sculpt.amp_envelope[1].curve - MAX_CURVE).abs() < 1e-12);
    assert_eq!(state.sculpt.filter_envelope.len(), 2);

    assert!((state.room.length_m - MAX_ROOM_LENGTH_M).abs() < 1e-12);
    assert!((state.room.width_m - MIN_ROOM_WIDTH_M).abs() < 1e-12);
    assert!((state.room.height_m - MAX_ROOM_HEIGHT_M).abs() < 1e-12);
    assert!((state.room.source_pos_m[0] - WALL_CLEARANCE_M).abs() < 1e-12);
    assert!((state.room.source_pos_m[1] - (MIN_ROOM_WIDTH_M - WALL_CLEARANCE_M)).abs() < 1e-12);
    assert!((state.room.source_pos_m[2] - (MAX_ROOM_HEIGHT_M - WALL_CLEARANCE_M)).abs() < 1e-12);
    assert!((state.room.listener_pos_m[0] - (MAX_ROOM_LENGTH_M - WALL_CLEARANCE_M)).abs() < 1e-12);
    assert!((state.room.listener_pos_m[1] - WALL_CLEARANCE_M).abs() < 1e-12);
    assert!((state.room.listener_pos_m[2] - WALL_CLEARANCE_M).abs() < 1e-12);
    assert!((state.room.listener_ear_spacing_m - MAX_EAR_SPACING_M).abs() < 1e-12);
    assert!((state.room.walls[0].alpha[0] - MIN_ALPHA).abs() < 1e-12);
    assert!((state.room.walls[0].alpha[3] - MAX_ALPHA).abs() < 1e-12);
    assert!((state.room.air_absorption_scale - MIN_AIR_ABSORPTION_SCALE).abs() < 1e-12);
    assert!((state.room.diffusion_pct - MAX_DIFFUSION_PCT).abs() < 1e-12);

    assert!((state.modulation.mod_rate_hz - MAX_MOD_RATE_HZ).abs() < 1e-12);
    assert!((state.modulation.mod_depth_cents - MIN_MOD_DEPTH_CENTS).abs() < 1e-12);
    assert!((state.modulation.shimmer_mix_pct - MAX_SHIMMER_MIX_PCT).abs() < 1e-12);
    assert_eq!(state.modulation.shimmer_semitones, MAX_SHIMMER_SEMITONES);
    assert!((state.modulation.ducking_threshold_db - MAX_DUCKING_THRESHOLD_DB).abs() < 1e-12);
    assert!((state.modulation.ducking_depth_db - MAX_DUCKING_DEPTH_DB).abs() < 1e-12);
    assert!((state.modulation.ducking_release_ms - MIN_DUCKING_RELEASE_MS).abs() < 1e-12);
    assert!((state.modulation.dry_wet_pct - MIN_DRY_WET_PCT).abs() < 1e-12);

    state.sculpt.pre_delay_ms = 999.0;
    state.sculpt.time_stretch_ratio = 0.01;
    state.sculpt.early_late_split_ms = 999.0;
    state.sculpt.early_gain_db = -99.0;
    state.sculpt.late_gain_db = 99.0;
    state.sculpt.stereo_width_pct = -50.0;
    state.room.length_m = 0.1;
    state.room.width_m = 999.0;
    state.room.height_m = 0.1;
    state.room.listener_ear_spacing_m = 0.001;
    state.room.air_absorption_scale = 99.0;
    state.room.diffusion_pct = -5.0;
    state.modulation.mod_rate_hz = -2.0;
    state.modulation.mod_depth_cents = 500.0;
    state.modulation.shimmer_mix_pct = -10.0;
    state.modulation.shimmer_semitones = -48;
    state.modulation.ducking_threshold_db = -200.0;
    state.modulation.ducking_depth_db = -5.0;
    state.modulation.ducking_release_ms = 99_999.0;
    state.modulation.dry_wet_pct = 150.0;

    assert!(state.validate_and_clamp().is_ok());
    assert!((state.sculpt.pre_delay_ms - MAX_PRE_DELAY_MS).abs() < 1e-12);
    assert!((state.sculpt.time_stretch_ratio - MIN_TIME_STRETCH_RATIO).abs() < 1e-12);
    assert!((state.sculpt.early_late_split_ms - MAX_EARLY_LATE_SPLIT_MS).abs() < 1e-12);
    assert!((state.sculpt.early_gain_db - MIN_EARLY_GAIN_DB).abs() < 1e-12);
    assert!((state.sculpt.late_gain_db - MAX_LATE_GAIN_DB).abs() < 1e-12);
    assert!((state.sculpt.stereo_width_pct - MIN_STEREO_WIDTH_PCT).abs() < 1e-12);
    assert!((state.room.length_m - MIN_ROOM_LENGTH_M).abs() < 1e-12);
    assert!((state.room.width_m - MAX_ROOM_WIDTH_M).abs() < 1e-12);
    assert!((state.room.height_m - MIN_ROOM_HEIGHT_M).abs() < 1e-12);
    assert!((state.room.listener_ear_spacing_m - MIN_EAR_SPACING_M).abs() < 1e-12);
    assert!((state.room.air_absorption_scale - MAX_AIR_ABSORPTION_SCALE).abs() < 1e-12);
    assert!((state.room.diffusion_pct - MIN_DIFFUSION_PCT).abs() < 1e-12);
    assert!((state.modulation.mod_rate_hz - MIN_MOD_RATE_HZ).abs() < 1e-12);
    assert!((state.modulation.mod_depth_cents - MAX_MOD_DEPTH_CENTS).abs() < 1e-12);
    assert!((state.modulation.shimmer_mix_pct - MIN_SHIMMER_MIX_PCT).abs() < 1e-12);
    assert_eq!(state.modulation.shimmer_semitones, MIN_SHIMMER_SEMITONES);
    assert!((state.modulation.ducking_threshold_db - MIN_DUCKING_THRESHOLD_DB).abs() < 1e-12);
    assert!((state.modulation.ducking_depth_db - MIN_DUCKING_DEPTH_DB).abs() < 1e-12);
    assert!((state.modulation.ducking_release_ms - MAX_DUCKING_RELEASE_MS).abs() < 1e-12);
    assert!((state.modulation.dry_wet_pct - MAX_DRY_WET_PCT).abs() < 1e-12);
}

#[test]
fn validate_rejects_non_finite_invalid_schema_empty_fields_and_bad_bands() {
    let mut bad_schema = ConvolutionReverbProjectState::default_concert_hall();
    bad_schema.schema_version = 99;
    assert!(matches!(
        bad_schema.validate_and_clamp(),
        Err(ConvolutionReverbError::UnsupportedSchemaVersion { version: 99, .. })
    ));

    let mut zero_schema = ConvolutionReverbProjectState::default_concert_hall();
    zero_schema.schema_version = 0;
    assert!(matches!(
        zero_schema.validate_and_clamp(),
        Err(ConvolutionReverbError::UnsupportedSchemaVersion { version: 0, .. })
    ));

    let mut empty_id = ConvolutionReverbProjectState::default_concert_hall();
    empty_id.active_preset_id = "   ".to_string();
    assert!(matches!(
        empty_id.validate_and_clamp(),
        Err(ConvolutionReverbError::EmptyField { .. })
    ));

    let mut nan_pre_delay = ConvolutionReverbProjectState::default_concert_hall();
    nan_pre_delay.sculpt.pre_delay_ms = f64::NAN;
    assert!(matches!(
        nan_pre_delay.validate_and_clamp(),
        Err(ConvolutionReverbError::NonFiniteParameter { .. })
    ));

    let mut inf_room = ConvolutionReverbProjectState::default_concert_hall();
    inf_room.room.height_m = f64::INFINITY;
    assert!(matches!(
        inf_room.validate_and_clamp(),
        Err(ConvolutionReverbError::NonFiniteParameter { .. })
    ));

    let mut bad_bands = ConvolutionReverbProjectState::default_concert_hall();
    bad_bands.room.walls[2] = SurfaceAbsorption6Band {
        bands_hz: [125.0, 500.0, 250.0, 1000.0, 2000.0, 4000.0],
        alpha: [0.1; 6],
    };
    assert_eq!(
        bad_bands.validate_and_clamp(),
        Err(ConvolutionReverbError::InvalidAbsorptionBands { wall_index: 2 })
    );

    let mut mismatch_custom = ConvolutionReverbProjectState::default_concert_hall();
    if let Some(mut preset) = ConvolutionReverbProjectState::builtin_library()
        .into_iter()
        .next()
    {
        preset.id = "custom_actual_id".to_string();
        mismatch_custom
            .custom_presets
            .insert("wrong_key".to_string(), preset);
        assert!(matches!(
            mismatch_custom.validate_and_clamp(),
            Err(ConvolutionReverbError::PresetIdMismatch { .. })
        ));
    }
}

#[test]
fn apply_preset_by_id_supports_builtin_and_custom_presets() {
    let mut state = ConvolutionReverbProjectState::default_concert_hall();
    assert!(state.apply_preset_by_id("chinese_ancient_stage").is_ok());
    assert_eq!(state.active_preset_id, "chinese_ancient_stage");

    let custom = ConvolutionReverbPreset {
        id: "user_custom_hall".to_string(),
        name_zh: "自定义实录厅堂".to_string(),
        category_zh: "自定义".to_string(),
        description_zh: "用户实录的专属音乐厅脉冲响应。".to_string(),
        kind: SpacePresetKind::CustomImported,
        topology: IrChannelTopology::TrueStereo4Ch,
        sculpt: state.sculpt.clone(),
        room: state.room.clone(),
        modulation: state.modulation.clone(),
    };
    state.custom_presets.insert(custom.id.clone(), custom);

    assert!(state.apply_preset_by_id("user_custom_hall").is_ok());
    assert_eq!(state.active_preset_id, "user_custom_hall");

    assert!(matches!(
        state.apply_preset_by_id("nonexistent_preset"),
        Err(ConvolutionReverbError::PresetNotFound { .. })
    ));
}

#[test]
fn deterministic_json_roundtrip_is_byte_identical_and_project_extra_fields_work() {
    let mut state = ConvolutionReverbProjectState::default_concert_hall();
    if let Some(mut custom_b) = ConvolutionReverbProjectState::builtin_library()
        .into_iter()
        .nth(3)
    {
        custom_b.id = "custom_b".to_string();
        state
            .custom_presets
            .insert("custom_b".to_string(), custom_b);
    }
    if let Some(mut custom_a) = ConvolutionReverbProjectState::builtin_library()
        .into_iter()
        .nth(4)
    {
        custom_a.id = "custom_a".to_string();
        state
            .custom_presets
            .insert("custom_a".to_string(), custom_a);
    }

    let json_first = state.to_extra_field_json();
    assert!(json_first.is_ok());
    let Ok(json_first) = json_first else { return };

    let decoded = ConvolutionReverbProjectState::from_extra_field_json(&json_first);
    assert!(decoded.is_ok());
    let Ok(decoded) = decoded else { return };
    assert_eq!(decoded, state);

    let json_second = decoded.to_extra_field_json();
    assert!(json_second.is_ok());
    let Ok(json_second) = json_second else { return };
    assert_eq!(json_first, json_second);

    assert!(ConvolutionReverbProjectState::from_extra_field_json("{invalid_json").is_err());

    let Ok(project_name) = NonEmptyString::new("卷积混响测试工程") else {
        return;
    };
    let Ok(bpm) = BpmMilli::new(120_000) else {
        return;
    };
    let Ok(sig) = TimeSignature::new(4, BeatUnit::Quarter) else {
        return;
    };
    let mut project = Project::new(project_name, Timebase::new(bpm, sig));

    let initial_loaded = load_project_convolution_reverb(&project);
    assert!(initial_loaded.is_ok());
    let Ok(initial_loaded) = initial_loaded else {
        return;
    };
    assert_eq!(
        initial_loaded,
        ConvolutionReverbProjectState::default_concert_hall()
    );

    assert!(store_project_convolution_reverb(&mut project, &state).is_ok());
    assert!(
        project
            .extra_fields
            .contains_key(CONVOLUTION_REVERB_STUDIO_EXTENSION_KEY)
    );

    let reloaded = load_project_convolution_reverb(&project);
    assert!(reloaded.is_ok());
    let Ok(reloaded) = reloaded else { return };
    assert_eq!(reloaded, state);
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
    assert!(checked_files >= 7);
}
