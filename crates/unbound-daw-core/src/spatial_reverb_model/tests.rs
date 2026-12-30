use std::collections::BTreeSet;

use crate::model::Project;
use crate::patch::NonEmptyString;
use crate::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};

use super::{
    MAX_ABSORPTION_COEFF, MAX_DIFFUSION_PCT, MAX_DRY_WET_PCT, MAX_EAR_SPACING_M,
    MAX_EARLY_MAX_ORDER, MAX_EARLY_WINDOW_MS, MAX_HIGH_CROSSOVER_HZ, MAX_LEVEL_DB,
    MAX_LOW_CROSSOVER_HZ, MAX_MOD_DEPTH_CENTS, MAX_MOD_RATE_HZ, MAX_PRE_DELAY_MS,
    MAX_ROOM_HEIGHT_M, MAX_ROOM_LENGTH_M, MAX_ROOM_WIDTH_M, MAX_RT60_S, MAX_SCATTERING_COEFF,
    MAX_STEREO_WIDTH_PCT, MAX_WALL_SPLAY_DEG, MIN_ABSORPTION_COEFF, MIN_DIFFUSION_PCT,
    MIN_DRY_WET_PCT, MIN_EAR_SPACING_M, MIN_EARLY_MAX_ORDER, MIN_EARLY_WINDOW_MS,
    MIN_HIGH_CROSSOVER_HZ, MIN_LEVEL_DB, MIN_LOW_CROSSOVER_HZ, MIN_MOD_DEPTH_CENTS,
    MIN_MOD_RATE_HZ, MIN_PRE_DELAY_MS, MIN_ROOM_HEIGHT_M, MIN_ROOM_LENGTH_M, MIN_ROOM_WIDTH_M,
    MIN_RT60_S, MIN_SCATTERING_COEFF, MIN_STEREO_WIDTH_PCT, MIN_WALL_SPLAY_DEG, RoomGeometrySpec,
    SPATIAL_REVERB_EXTENSION_KEY, SPATIAL_REVERB_SCHEMA_VERSION_V1, SpatialReverbModelError,
    SpatialReverbProjectState, WALL_SAFETY_MARGIN_M, WallFace, WallMaterialPreset,
    WallMaterialSpec, builtin_presets, find_builtin_preset, load_project_spatial_reverb,
    store_project_spatial_reverb,
};

fn contains_identifier_token(content: &str, target: &str) -> bool {
    content
        .split(|ch: char| !(ch.is_ascii_alphanumeric() || ch == '_'))
        .any(|token| token == target)
}

#[test]
fn source_hygiene_guard() {
    let module_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("spatial_reverb_model");
    let entries = std::fs::read_dir(&module_dir).expect("read spatial_reverb_model dir");

    let slash_slash = concat!("/", "/");
    let slash_star = concat!("/", "*");
    let star_slash = concat!("*", "/");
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
        let content = std::fs::read_to_string(&path).expect("read source file");

        assert!(!content.contains(slash_slash), "line comment in {:?}", path);
        assert!(!content.contains(slash_star), "block comment in {:?}", path);
        assert!(
            !content.contains(star_slash),
            "block comment end in {:?}",
            path
        );
        assert!(
            !contains_identifier_token(&content, kw_u),
            "forbidden kw_u in {:?}",
            path
        );
        assert!(
            !contains_identifier_token(&content, kw_e),
            "forbidden kw_e in {:?}",
            path
        );
        assert!(
            !contains_identifier_token(&content, kw_hm),
            "forbidden kw_hm in {:?}",
            path
        );
        assert!(
            !contains_identifier_token(&content, kw_hs),
            "forbidden kw_hs in {:?}",
            path
        );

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
    assert!(
        checked_files >= 8,
        "expected at least 8 rs files, found {}",
        checked_files
    );
}

#[test]
fn room_geometry_and_wall_materials_validation() {
    for preset in WallMaterialPreset::ALL {
        let spec = WallMaterialSpec::from_preset(preset);
        assert!(spec.validate_strict().is_ok());
        assert!(!preset.label_zh().is_empty());
        for coeff in spec.absorption_bands {
            assert!((MIN_ABSORPTION_COEFF..=MAX_ABSORPTION_COEFF).contains(&coeff));
        }
        assert!((MIN_SCATTERING_COEFF..=MAX_SCATTERING_COEFF).contains(&spec.scattering));
    }

    for (idx, face) in WallFace::ALL.iter().enumerate() {
        assert_eq!(face.index(), idx);
        assert_eq!(WallFace::from_index(idx), Some(*face));
        assert!(!face.label_zh().is_empty());
    }
    assert_eq!(WallFace::from_index(6), None);

    let mut room = RoomGeometrySpec::with_uniform_material(
        10.0,
        8.0,
        5.0,
        3.0,
        WallMaterialPreset::WoodPaneling,
    );
    assert!((room.volume_m3() - 400.0).abs() < 1e-9);
    assert!((room.surface_area_m2() - 340.0).abs() < 1e-9);
    assert!((room.wall_area_m2(WallFace::Front) - 40.0).abs() < 1e-9);
    assert!((room.wall_area_m2(WallFace::Left) - 50.0).abs() < 1e-9);
    assert!((room.wall_area_m2(WallFace::Ceiling) - 80.0).abs() < 1e-9);

    let expected_mean = WallMaterialPreset::WoodPaneling.to_spec().mean_absorption();
    assert!((room.mean_absorption() - expected_mean).abs() < 1e-9);
    assert!(room.sabine_rt60_estimate_s() > 0.0);

    room.material_mut(WallFace::Floor).absorption_bands = [0.001, 0.5, 1.5, 0.4];
    room.material_mut(WallFace::Floor).scattering = 1.2;
    assert!(room.material(WallFace::Floor).validate_strict().is_err());
    room.wall_splay_deg = 25.0;
    assert!(room.validate_and_clamp().is_ok());
    assert_eq!(
        room.material(WallFace::Floor).absorption_bands,
        [MIN_ABSORPTION_COEFF, 0.5, MAX_ABSORPTION_COEFF, 0.4]
    );
    assert_eq!(
        room.material(WallFace::Floor).scattering,
        MAX_SCATTERING_COEFF
    );
    assert_eq!(room.wall_splay_deg, MAX_WALL_SPLAY_DEG);

    room.wall_splay_deg = -3.0;
    room.material_mut(WallFace::Ceiling).scattering = 0.0;
    assert!(room.validate_and_clamp().is_ok());
    assert_eq!(room.wall_splay_deg, MIN_WALL_SPLAY_DEG);
    assert_eq!(
        room.material(WallFace::Ceiling).scattering,
        MIN_SCATTERING_COEFF
    );

    let mut bad_length = room.clone();
    bad_length.length_m = MIN_ROOM_LENGTH_M - 0.1;
    assert!(matches!(
        bad_length.validate_and_clamp(),
        Err(SpatialReverbModelError::OutOfRange {
            field: "room.length_m",
            ..
        })
    ));

    let mut bad_width = room.clone();
    bad_width.width_m = MAX_ROOM_WIDTH_M + 1.0;
    assert!(matches!(
        bad_width.validate_and_clamp(),
        Err(SpatialReverbModelError::OutOfRange {
            field: "room.width_m",
            ..
        })
    ));

    let mut small_width = room.clone();
    small_width.width_m = MIN_ROOM_WIDTH_M - 0.1;
    assert!(matches!(
        small_width.validate_and_clamp(),
        Err(SpatialReverbModelError::OutOfRange {
            field: "room.width_m",
            ..
        })
    ));

    let mut bad_height = room.clone();
    bad_height.height_m = MIN_ROOM_HEIGHT_M - 0.5;
    assert!(matches!(
        bad_height.validate_and_clamp(),
        Err(SpatialReverbModelError::OutOfRange {
            field: "room.height_m",
            ..
        })
    ));

    let mut huge_length = room.clone();
    huge_length.length_m = MAX_ROOM_LENGTH_M + 0.1;
    assert!(matches!(
        huge_length.validate_and_clamp(),
        Err(SpatialReverbModelError::OutOfRange {
            field: "room.length_m",
            ..
        })
    ));

    let mut huge_height = room.clone();
    huge_height.height_m = MAX_ROOM_HEIGHT_M + 0.1;
    assert!(matches!(
        huge_height.validate_and_clamp(),
        Err(SpatialReverbModelError::OutOfRange {
            field: "room.height_m",
            ..
        })
    ));

    let mut nan_abs = room.clone();
    nan_abs.material_mut(WallFace::Back).absorption_bands[1] = f64::NAN;
    assert!(matches!(
        nan_abs.validate_and_clamp(),
        Err(SpatialReverbModelError::NonFiniteValue {
            field: "wall_material.absorption_bands"
        })
    ));

    let mut inf_width = room;
    inf_width.width_m = f64::INFINITY;
    assert!(matches!(
        inf_width.validate_and_clamp(),
        Err(SpatialReverbModelError::NonFiniteValue {
            field: "room.width_m"
        })
    ));
}

#[test]
fn placement_bounds_and_nan_rejection() {
    let room = RoomGeometrySpec::with_uniform_material(
        12.0,
        8.0,
        4.0,
        0.0,
        WallMaterialPreset::PlasterWall,
    );
    let mut base = SpatialReverbProjectState::default_concert_hall().placement;
    base.source_pos_m = [3.0, 4.0, 1.5];
    base.listener_pos_m = [7.0, 4.0, 1.5];
    assert!((base.source_listener_distance_m() - 4.0).abs() < 1e-9);
    assert!(base.validate_and_clamp(&room).is_ok());

    let mut near_wall = base.clone();
    near_wall.source_pos_m = [0.05, 7.95, 0.10];
    near_wall.listener_pos_m = [11.90, 0.02, 3.92];
    near_wall.listener_yaw_deg = 540.0;
    near_wall.ear_spacing_m = 0.50;
    assert!(near_wall.validate_and_clamp(&room).is_ok());
    assert_eq!(
        near_wall.source_pos_m,
        [
            WALL_SAFETY_MARGIN_M,
            8.0 - WALL_SAFETY_MARGIN_M,
            WALL_SAFETY_MARGIN_M
        ]
    );
    assert_eq!(
        near_wall.listener_pos_m,
        [
            12.0 - WALL_SAFETY_MARGIN_M,
            WALL_SAFETY_MARGIN_M,
            4.0 - WALL_SAFETY_MARGIN_M
        ]
    );
    assert_eq!(near_wall.listener_yaw_deg, 180.0);
    assert_eq!(near_wall.ear_spacing_m, MAX_EAR_SPACING_M);

    near_wall.ear_spacing_m = 0.01;
    near_wall.listener_yaw_deg = -450.0;
    assert!(near_wall.validate_and_clamp(&room).is_ok());
    assert_eq!(near_wall.ear_spacing_m, MIN_EAR_SPACING_M);
    assert_eq!(near_wall.listener_yaw_deg, -90.0);

    let mut src_out = base.clone();
    src_out.source_pos_m[0] = -0.01;
    assert!(matches!(
        src_out.validate_and_clamp(&room),
        Err(SpatialReverbModelError::PositionOutOfRoomBounds {
            role: "source",
            axis: "x",
            ..
        })
    ));

    let mut listener_out = base.clone();
    listener_out.listener_pos_m[2] = 4.2;
    assert!(matches!(
        listener_out.validate_and_clamp(&room),
        Err(SpatialReverbModelError::PositionOutOfRoomBounds {
            role: "listener",
            axis: "z",
            ..
        })
    ));

    let mut nan_src = base.clone();
    nan_src.source_pos_m[1] = f64::NAN;
    assert!(matches!(
        nan_src.validate_and_clamp(&room),
        Err(SpatialReverbModelError::NonFiniteValue {
            field: "placement.source_pos_m[1]"
        })
    ));

    let mut inf_listener = base.clone();
    inf_listener.listener_pos_m[0] = f64::NEG_INFINITY;
    assert!(matches!(
        inf_listener.validate_and_clamp(&room),
        Err(SpatialReverbModelError::NonFiniteValue {
            field: "placement.listener_pos_m[0]"
        })
    ));

    let mut nan_yaw = base;
    nan_yaw.listener_yaw_deg = f64::NAN;
    assert!(matches!(
        nan_yaw.validate_and_clamp(&room),
        Err(SpatialReverbModelError::NonFiniteValue {
            field: "placement.listener_yaw_deg"
        })
    ));
}

#[test]
fn fdn_crossover_and_param_clamping() {
    let mut state = SpatialReverbProjectState::default_concert_hall();

    let mut inverted = state.tail.clone();
    inverted.low_crossover_hz = 4500.0;
    inverted.high_crossover_hz = 4000.0;
    assert!(matches!(
        inverted.validate_and_clamp(),
        Err(SpatialReverbModelError::InvalidCrossoverOrder { .. })
    ));

    let mut equal_xover = state.tail.clone();
    equal_xover.low_crossover_hz = 2000.0;
    equal_xover.high_crossover_hz = 2000.0;
    assert!(matches!(
        equal_xover.validate_and_clamp(),
        Err(SpatialReverbModelError::InvalidCrossoverOrder { .. })
    ));

    let mut nan_rt60 = state.tail.clone();
    nan_rt60.rt60_mid_s = f64::NAN;
    assert!(matches!(
        nan_rt60.validate_and_clamp(),
        Err(SpatialReverbModelError::NonFiniteValue {
            field: "tail.rt60_mid_s"
        })
    ));

    state.early.max_order = 0;
    state.early.early_window_ms = 1.0;
    state.early.pre_delay_ms = -5.0;
    state.early.air_absorption_scale = -1.0;
    state.early.early_level_db = -120.0;
    assert!(state.early.validate_and_clamp().is_ok());
    assert_eq!(state.early.max_order, MIN_EARLY_MAX_ORDER);
    assert_eq!(state.early.early_window_ms, MIN_EARLY_WINDOW_MS);
    assert_eq!(state.early.pre_delay_ms, MIN_PRE_DELAY_MS);
    assert_eq!(state.early.air_absorption_scale, 0.0);
    assert_eq!(state.early.early_level_db, MIN_LEVEL_DB);

    state.early.max_order = 12;
    state.early.early_window_ms = 999.0;
    state.early.pre_delay_ms = 999.0;
    state.early.air_absorption_scale = 9.0;
    state.early.early_level_db = 48.0;
    assert!(state.early.validate_and_clamp().is_ok());
    assert_eq!(state.early.max_order, MAX_EARLY_MAX_ORDER);
    assert_eq!(state.early.early_window_ms, MAX_EARLY_WINDOW_MS);
    assert_eq!(state.early.pre_delay_ms, MAX_PRE_DELAY_MS);
    assert_eq!(state.early.air_absorption_scale, 3.0);
    assert_eq!(state.early.early_level_db, MAX_LEVEL_DB);

    state.tail.rt60_low_s = 0.01;
    state.tail.rt60_mid_s = 100.0;
    state.tail.rt60_high_s = 0.02;
    state.tail.low_crossover_hz = 20.0;
    state.tail.high_crossover_hz = 25000.0;
    state.tail.diffusion_pct = 150.0;
    state.tail.mod_rate_hz = -2.0;
    state.tail.mod_depth_cents = 100.0;
    state.tail.late_level_db = 30.0;
    state.tail.stereo_width_pct = 300.0;
    state.tail.dry_wet_pct = -10.0;
    assert!(state.tail.validate_and_clamp().is_ok());
    assert_eq!(state.tail.rt60_low_s, MIN_RT60_S);
    assert_eq!(state.tail.rt60_mid_s, MAX_RT60_S);
    assert_eq!(state.tail.rt60_high_s, MIN_RT60_S);
    assert_eq!(state.tail.low_crossover_hz, MIN_LOW_CROSSOVER_HZ);
    assert_eq!(state.tail.high_crossover_hz, MAX_HIGH_CROSSOVER_HZ);
    assert_eq!(state.tail.diffusion_pct, MAX_DIFFUSION_PCT);
    assert_eq!(state.tail.mod_rate_hz, MIN_MOD_RATE_HZ);
    assert_eq!(state.tail.mod_depth_cents, MAX_MOD_DEPTH_CENTS);
    assert_eq!(state.tail.late_level_db, MAX_LEVEL_DB);
    assert_eq!(state.tail.stereo_width_pct, MAX_STEREO_WIDTH_PCT);
    assert_eq!(state.tail.dry_wet_pct, MIN_DRY_WET_PCT);

    state.tail.low_crossover_hz = 1400.0;
    state.tail.high_crossover_hz = 1450.0;
    state.tail.diffusion_pct = -5.0;
    state.tail.mod_rate_hz = 50.0;
    state.tail.mod_depth_cents = -1.0;
    state.tail.late_level_db = -90.0;
    state.tail.stereo_width_pct = -20.0;
    state.tail.dry_wet_pct = 150.0;
    assert!(state.tail.validate_and_clamp().is_ok());
    assert_eq!(state.tail.low_crossover_hz, MAX_LOW_CROSSOVER_HZ);
    assert_eq!(state.tail.high_crossover_hz, MIN_HIGH_CROSSOVER_HZ);
    assert_eq!(state.tail.diffusion_pct, MIN_DIFFUSION_PCT);
    assert_eq!(state.tail.mod_rate_hz, MAX_MOD_RATE_HZ);
    assert_eq!(state.tail.mod_depth_cents, MIN_MOD_DEPTH_CENTS);
    assert_eq!(state.tail.late_level_db, MIN_LEVEL_DB);
    assert_eq!(state.tail.stereo_width_pct, MIN_STEREO_WIDTH_PCT);
    assert_eq!(state.tail.dry_wet_pct, MAX_DRY_WET_PCT);
}

#[test]
fn builtin_presets_count_and_validity() {
    let presets = builtin_presets();
    assert!(
        presets.len() >= 12,
        "expected at least 12 builtin presets, found {}",
        presets.len()
    );

    let mut seen_ids = BTreeSet::new();
    let mut prev_id: Option<String> = None;

    for preset in &presets {
        assert!(!preset.id.trim().is_empty());
        assert!(!preset.name_zh.trim().is_empty());
        assert!(!preset.category_zh.trim().is_empty());
        assert!(
            seen_ids.insert(preset.id.clone()),
            "duplicate builtin preset id: {}",
            preset.id
        );
        if let Some(prev) = &prev_id {
            assert!(
                prev < &preset.id,
                "builtin presets must be deterministically sorted: {} vs {}",
                prev,
                preset.id
            );
        }
        prev_id = Some(preset.id.clone());

        let mut normalized = preset.clone();
        assert!(normalized.validate_and_clamp().is_ok());
        assert_eq!(
            normalized, *preset,
            "builtin preset '{}' must already be in canonical valid range",
            preset.id
        );
        assert!(find_builtin_preset(&preset.id).is_some());
    }

    assert!(find_builtin_preset("concert_vienna_hall").is_some());
    assert!(find_builtin_preset("nonexistent_preset").is_none());
}

#[test]
fn json_fnv1a_roundtrip_and_tamper_detection() {
    let mut state = SpatialReverbProjectState::default_concert_hall();
    state.compare_slot_b_preset_id = Some(String::from("cathedral_stone_dome"));

    let mut custom = find_builtin_preset("chamber_wood_hall").expect("chamber_wood_hall preset");
    custom.id = String::from("user_custom_hall");
    custom.name_zh = String::from("自定义木质大厅");
    state.custom_presets.insert(custom.id.clone(), custom);
    assert!(state.validate_and_clamp().is_ok());

    let json_a = state.to_extra_field_json().expect("serialize a");
    let json_b = state.to_extra_field_json().expect("serialize b");
    let bytes_a = serde_json::to_vec(&json_a).expect("encode bytes a");
    let bytes_b = serde_json::to_vec(&json_b).expect("encode bytes b");
    assert_eq!(bytes_a, bytes_b);

    let decoded = SpatialReverbProjectState::from_extra_field_json(&json_a).expect("roundtrip");
    assert_eq!(decoded, state);

    let mut tampered_checksum = json_a.clone();
    tampered_checksum["checksum_fnv1a"] = serde_json::json!(state.checksum_fnv1a ^ 1_u64);
    assert!(matches!(
        SpatialReverbProjectState::from_extra_field_json(&tampered_checksum),
        Err(SpatialReverbModelError::ChecksumMismatch { .. })
    ));

    let mut tampered_payload = json_a.clone();
    tampered_payload["tail"]["dry_wet_pct"] = serde_json::json!(45.0);
    assert!(matches!(
        SpatialReverbProjectState::from_extra_field_json(&tampered_payload),
        Err(SpatialReverbModelError::ChecksumMismatch { .. })
    ));

    let mut tampered_version = json_a;
    tampered_version["schema_version"] = serde_json::json!(SPATIAL_REVERB_SCHEMA_VERSION_V1 + 1);
    assert!(matches!(
        SpatialReverbProjectState::from_extra_field_json(&tampered_version),
        Err(SpatialReverbModelError::UnsupportedSchemaVersion { .. })
    ));

    let project_name = NonEmptyString::new("空间混响持久化测试").expect("project name");
    let bpm = BpmMilli::new(120_000).expect("bpm");
    let sig = TimeSignature::new(4, BeatUnit::Quarter).expect("sig");
    let mut project = Project::new(project_name, Timebase::new(bpm, sig));
    project.extra_fields.insert(
        String::from("other_extension_v1"),
        serde_json::json!({"keep": true, "count": 7}),
    );

    let initial = load_project_spatial_reverb(&project).expect("default load");
    assert_eq!(initial, SpatialReverbProjectState::default_concert_hall());

    store_project_spatial_reverb(&mut project, &state).expect("store spatial reverb");
    assert!(
        project
            .extra_fields
            .contains_key(SPATIAL_REVERB_EXTENSION_KEY)
    );
    assert_eq!(
        project.extra_fields.get("other_extension_v1"),
        Some(&serde_json::json!({"keep": true, "count": 7}))
    );

    let reloaded = load_project_spatial_reverb(&project).expect("reload spatial reverb");
    assert_eq!(reloaded, state);
}
