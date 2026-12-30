#[path = "../src/spatial_pan_scene_model/mod.rs"]
mod spatial_pan_scene_model;

use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;

use spatial_pan_scene_model::{
    DistanceAttenuation, FNV1A_OFFSET_BASIS, FNV1A_PRIME, ListenerConfig, MAX_AZIMUTH_DEG,
    MAX_DISTANCE_M, MAX_ELEVATION_DEG, MAX_GAIN_DB, MAX_HISTORY_CAPACITY, MAX_JSON_DEPTH,
    MAX_KEYFRAMES_PER_SOURCE, MAX_LFE_SEND, MAX_REFERENCE_DISTANCE_M, MAX_SOURCES, MAX_SPREAD,
    MAX_SPREAD_SCALE, MIN_AZIMUTH_DEG, MIN_DISTANCE_M, MIN_ELEVATION_DEG, MIN_GAIN_DB,
    MIN_LFE_SEND, MIN_REFERENCE_DISTANCE_M, MIN_SPREAD, MIN_SPREAD_SCALE, PanLawMode,
    SCHEMA_VERSION, SceneHistory, SpatialCoord, SpatialKeyframe, SpatialPanScene,
    SpatialSceneError, SpatialSource, fnv1a_64, fnv1a_update_bytes, format_fingerprint_hex,
};

fn has_cjk(text: &str) -> bool {
    text.chars()
        .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch))
}

fn assert_chinese_error(err: &SpatialSceneError, expected_fragment: &str) {
    let as_std_err: &dyn Error = err;
    assert!(as_std_err.source().is_none());
    let message = err.to_string();
    assert!(!message.trim().is_empty());
    assert!(has_cjk(&message));
    assert!(message.contains(expected_fragment));
}

fn make_source(id: &str, name: &str, track_index: u32) -> Result<SpatialSource, SpatialSceneError> {
    SpatialSource::new(id, name, track_index, SpatialCoord::center())
}

#[test]
fn coord_sanitized_wraps_azimuth_and_clamps_non_finite_and_bounds() {
    let cases = [
        (
            SpatialCoord {
                azimuth_deg: 190.0,
                elevation_deg: 120.0,
                distance_m: 250.0,
                spread: 2.5,
            },
            SpatialCoord {
                azimuth_deg: -170.0,
                elevation_deg: MAX_ELEVATION_DEG,
                distance_m: MAX_DISTANCE_M,
                spread: MAX_SPREAD,
            },
        ),
        (
            SpatialCoord {
                azimuth_deg: -190.0,
                elevation_deg: -120.0,
                distance_m: -5.0,
                spread: -0.5,
            },
            SpatialCoord {
                azimuth_deg: 170.0,
                elevation_deg: MIN_ELEVATION_DEG,
                distance_m: MIN_DISTANCE_M,
                spread: MIN_SPREAD,
            },
        ),
        (
            SpatialCoord {
                azimuth_deg: 540.0,
                elevation_deg: -0.0,
                distance_m: -0.0,
                spread: -0.0,
            },
            SpatialCoord {
                azimuth_deg: 180.0,
                elevation_deg: 0.0,
                distance_m: 0.0,
                spread: 0.0,
            },
        ),
        (
            SpatialCoord {
                azimuth_deg: -540.0,
                elevation_deg: 0.0,
                distance_m: 1.0,
                spread: 0.5,
            },
            SpatialCoord {
                azimuth_deg: -180.0,
                elevation_deg: 0.0,
                distance_m: 1.0,
                spread: 0.5,
            },
        ),
        (
            SpatialCoord {
                azimuth_deg: f64::NAN,
                elevation_deg: f64::INFINITY,
                distance_m: f64::NEG_INFINITY,
                spread: f64::NAN,
            },
            SpatialCoord {
                azimuth_deg: 0.0,
                elevation_deg: 0.0,
                distance_m: 1.0,
                spread: 0.0,
            },
        ),
        (
            SpatialCoord {
                azimuth_deg: f64::INFINITY,
                elevation_deg: f64::NEG_INFINITY,
                distance_m: f64::NAN,
                spread: f64::INFINITY,
            },
            SpatialCoord {
                azimuth_deg: 0.0,
                elevation_deg: 0.0,
                distance_m: 1.0,
                spread: 0.0,
            },
        ),
    ];

    for (raw, expected) in cases {
        let clean = raw.sanitized();
        assert_eq!(clean, expected);
        assert_eq!(clean.azimuth_deg.to_bits(), expected.azimuth_deg.to_bits());
        assert_eq!(
            clean.elevation_deg.to_bits(),
            expected.elevation_deg.to_bits()
        );
        assert_eq!(clean.distance_m.to_bits(), expected.distance_m.to_bits());
        assert_eq!(clean.spread.to_bits(), expected.spread.to_bits());
        assert!(clean.validate().is_ok());
    }

    let wrapped_zero = SpatialCoord {
        azimuth_deg: 360.0,
        elevation_deg: 0.0,
        distance_m: 0.0,
        spread: 0.0,
    }
    .sanitized();
    assert_eq!(wrapped_zero.azimuth_deg.to_bits(), 0.0_f64.to_bits());

    let neg_zero_az = SpatialCoord {
        azimuth_deg: -0.0,
        elevation_deg: 0.0,
        distance_m: 0.0,
        spread: 0.0,
    }
    .sanitized();
    assert_eq!(neg_zero_az.azimuth_deg.to_bits(), 0.0_f64.to_bits());
}

#[test]
fn coord_cartesian_axis_boundaries() -> Result<(), SpatialSceneError> {
    let right = SpatialCoord::new(90.0, 0.0, 4.0, 0.0)?.to_cartesian();
    assert!((right.x_m - 4.0).abs() < 1e-12);
    assert!(right.y_m.abs() < 1e-12);
    assert!(right.z_m.abs() < 1e-12);

    let left = SpatialCoord::new(-90.0, 0.0, 4.0, 0.0)?.to_cartesian();
    assert!((left.x_m + 4.0).abs() < 1e-12);
    assert!(left.y_m.abs() < 1e-12);
    assert!(left.z_m.abs() < 1e-12);

    let back = SpatialCoord::new(180.0, 0.0, 2.0, 0.0)?.to_cartesian();
    assert!(back.x_m.abs() < 1e-12);
    assert!((back.y_m + 2.0).abs() < 1e-12);
    assert!(back.z_m.abs() < 1e-12);

    let bottom = SpatialCoord::new(0.0, -90.0, 5.0, 0.0)?.to_cartesian();
    assert!(bottom.x_m.abs() < 1e-12);
    assert!(bottom.y_m.abs() < 1e-12);
    assert!((bottom.z_m + 5.0).abs() < 1e-12);

    let origin = SpatialCoord::new(123.0, -45.0, 0.0, 0.0)?.to_cartesian();
    assert_eq!(origin.x_m.to_bits(), 0.0_f64.to_bits());
    assert_eq!(origin.y_m.to_bits(), 0.0_f64.to_bits());
    assert_eq!(origin.z_m.to_bits(), 0.0_f64.to_bits());
    Ok(())
}

#[test]
fn coord_listener_source_and_scene_bounds_validation() -> Result<(), SpatialSceneError> {
    assert!(
        SpatialCoord::new(
            MIN_AZIMUTH_DEG,
            MIN_ELEVATION_DEG,
            MIN_DISTANCE_M,
            MIN_SPREAD
        )
        .is_ok()
    );
    assert!(
        SpatialCoord::new(
            MAX_AZIMUTH_DEG,
            MAX_ELEVATION_DEG,
            MAX_DISTANCE_M,
            MAX_SPREAD
        )
        .is_ok()
    );

    assert!(matches!(
        SpatialCoord::new(-180.01, 0.0, 1.0, 0.0),
        Err(SpatialSceneError::OutOfRange {
            field: "azimuth_deg",
            min: MIN_AZIMUTH_DEG,
            max: MAX_AZIMUTH_DEG,
            ..
        })
    ));
    assert!(matches!(
        SpatialCoord::new(0.0, 90.01, 1.0, 0.0),
        Err(SpatialSceneError::OutOfRange {
            field: "elevation_deg",
            min: MIN_ELEVATION_DEG,
            max: MAX_ELEVATION_DEG,
            ..
        })
    ));
    assert!(matches!(
        SpatialCoord::new(0.0, 0.0, 100.01, 0.0),
        Err(SpatialSceneError::OutOfRange {
            field: "distance_m",
            min: MIN_DISTANCE_M,
            max: MAX_DISTANCE_M,
            ..
        })
    ));
    assert!(matches!(
        SpatialCoord::new(0.0, 0.0, 1.0, -0.01),
        Err(SpatialSceneError::OutOfRange {
            field: "spread",
            min: MIN_SPREAD,
            max: MAX_SPREAD,
            ..
        })
    ));
    assert!(matches!(
        SpatialCoord::new(0.0, f64::INFINITY, 1.0, 0.0),
        Err(SpatialSceneError::NonFiniteValue {
            field: "elevation_deg"
        })
    ));
    assert!(matches!(
        SpatialCoord::new(0.0, 0.0, f64::NEG_INFINITY, 0.0),
        Err(SpatialSceneError::NonFiniteValue {
            field: "distance_m"
        })
    ));

    let min_kf = SpatialKeyframe::new(0, SpatialCoord::center(), MIN_GAIN_DB)?;
    assert!(min_kf.validate().is_ok());
    let max_kf = SpatialKeyframe::new(100, SpatialCoord::center(), MAX_GAIN_DB)?;
    assert!(max_kf.validate().is_ok());
    assert!(matches!(
        SpatialKeyframe::new(0, SpatialCoord::center(), MIN_GAIN_DB - 0.1),
        Err(SpatialSceneError::OutOfRange {
            field: "gain_db",
            ..
        })
    ));
    assert!(matches!(
        SpatialKeyframe::new(0, SpatialCoord::center(), MAX_GAIN_DB + 0.1),
        Err(SpatialSceneError::OutOfRange {
            field: "gain_db",
            ..
        })
    ));

    let valid_listener = ListenerConfig {
        position_x_m: -MAX_DISTANCE_M,
        position_y_m: MAX_DISTANCE_M,
        position_z_m: 0.0,
        yaw_deg: MIN_AZIMUTH_DEG,
        pitch_deg: MAX_ELEVATION_DEG,
        roll_deg: MAX_AZIMUTH_DEG,
        reference_distance_m: MIN_REFERENCE_DISTANCE_M,
    };
    assert!(valid_listener.validate().is_ok());

    let mut bad_listener = ListenerConfig::default();
    bad_listener.reference_distance_m = MAX_REFERENCE_DISTANCE_M + 0.1;
    assert!(matches!(
        bad_listener.validate(),
        Err(SpatialSceneError::OutOfRange {
            field: "listener.reference_distance_m",
            ..
        })
    ));
    bad_listener.reference_distance_m = 1.0;
    bad_listener.pitch_deg = -90.5;
    assert!(matches!(
        bad_listener.validate(),
        Err(SpatialSceneError::OutOfRange {
            field: "listener.pitch_deg",
            ..
        })
    ));

    let mut source = make_source("src_bounds", "边界声源", 0)?;
    source.lfe_send = MAX_LFE_SEND;
    source.gain_db = MIN_GAIN_DB;
    assert!(source.validate().is_ok());
    source.lfe_send = MIN_LFE_SEND - 0.01;
    assert!(matches!(
        source.validate(),
        Err(SpatialSceneError::OutOfRange {
            field: "source.lfe_send",
            ..
        })
    ));
    source.lfe_send = 0.0;
    source
        .keyframes
        .insert(10, SpatialKeyframe::new(20, SpatialCoord::center(), 0.0)?);
    assert!(matches!(
        source.validate(),
        Err(SpatialSceneError::InvalidJson { .. })
    ));

    let mut scene = SpatialPanScene::new("scene_bounds", "场景边界")?;
    scene.master_spread_scale = MAX_SPREAD_SCALE;
    assert!(scene.validate().is_ok());
    scene.master_spread_scale = MIN_SPREAD_SCALE;
    assert!(scene.validate().is_ok());
    scene.master_spread_scale = MAX_SPREAD_SCALE + 0.01;
    assert!(matches!(
        scene.validate(),
        Err(SpatialSceneError::OutOfRange {
            field: "master_spread_scale",
            ..
        })
    ));
    Ok(())
}

#[test]
fn lerp_clamping_keyframe_evaluation_and_limits() -> Result<(), SpatialSceneError> {
    let a = SpatialCoord::new(-175.0, -10.0, 2.0, 0.2)?;
    let b = SpatialCoord::new(175.0, 10.0, 6.0, 0.8)?;

    assert_eq!(a.lerp(b, -0.5), a);
    assert_eq!(a.lerp(b, f64::NAN), a);
    assert_eq!(a.lerp(b, 1.5), b);

    let mid = a.lerp(b, 0.5);
    assert!((mid.azimuth_deg.abs() - 180.0).abs() < 1e-9);
    assert!((mid.elevation_deg - 0.0).abs() < 1e-9);
    assert!((mid.distance_m - 4.0).abs() < 1e-9);
    assert!((mid.spread - 0.5).abs() < 1e-9);

    let mut source = make_source("src_kf", "关键帧声源", 1)?;
    source.coord = SpatialCoord::new(25.0, 5.0, 3.0, 0.7)?;
    assert_eq!(source.evaluate_coord_at_ms(500), source.coord);

    let first_coord = SpatialCoord::new(-30.0, 0.0, 2.0, 0.6)?;
    let last_coord = SpatialCoord::new(30.0, 10.0, 4.0, 0.9)?;
    source.upsert_keyframe(SpatialKeyframe::new(100, first_coord, 0.0)?)?;
    source.upsert_keyframe(SpatialKeyframe::new(300, last_coord, -2.0)?)?;
    assert_eq!(source.evaluate_coord_at_ms(0), first_coord);
    assert_eq!(source.evaluate_coord_at_ms(100), first_coord);
    assert_eq!(source.evaluate_coord_at_ms(300), last_coord);
    assert_eq!(source.evaluate_coord_at_ms(999), last_coord);

    let mut scene = SpatialPanScene::new("scene_eval", "评估钳制")?;
    scene.master_spread_scale = 2.0;
    scene.add_source(source)?;
    let evaluated = scene.evaluate_scene_at_ms(200);
    let coord = evaluated.get("src_kf").copied();
    assert!(coord.is_some());
    if let Some(c) = coord {
        assert_eq!(c.spread, MAX_SPREAD);
    }

    let mut limit_source = make_source("src_limit", "上限声源", 2)?;
    for t in 0..MAX_KEYFRAMES_PER_SOURCE {
        limit_source.upsert_keyframe(SpatialKeyframe::new(
            t as u64,
            SpatialCoord::center(),
            0.0,
        )?)?;
    }
    assert!(
        limit_source
            .upsert_keyframe(SpatialKeyframe::new(
                0,
                SpatialCoord::new(10.0, 0.0, 1.0, 0.0)?,
                -1.0
            )?)
            .is_ok()
    );
    assert!(matches!(
        limit_source.upsert_keyframe(SpatialKeyframe::new(
            MAX_KEYFRAMES_PER_SOURCE as u64,
            SpatialCoord::center(),
            0.0
        )?),
        Err(SpatialSceneError::KeyframeLimitExceeded {
            id,
            limit: MAX_KEYFRAMES_PER_SOURCE
        }) if id == "src_limit"
    ));
    assert!(limit_source.remove_keyframe(0).is_some());
    assert!(limit_source.remove_keyframe(0).is_none());
    Ok(())
}

#[test]
fn fnv1a_streaming_format_and_scene_fingerprint_sensitivity() -> Result<(), SpatialSceneError> {
    assert_eq!(FNV1A_OFFSET_BASIS, 0xcbf2_9ce4_8422_2325);
    assert_eq!(FNV1A_PRIME, 0x0100_0000_01b3);
    assert_eq!(format_fingerprint_hex(0), "0000000000000000");
    assert_eq!(format_fingerprint_hex(0xab), "00000000000000ab");

    let payload = "三维声像场景指纹-M15-W-SPATIALMIX-W1".as_bytes();
    let expected = fnv1a_64(payload);
    let mut state = FNV1A_OFFSET_BASIS;
    for chunk in payload.chunks(3) {
        state = fnv1a_update_bytes(state, chunk);
    }
    assert_eq!(state, expected);

    let mut scene = SpatialPanScene::new("scene_fp", "指纹敏感度")?;
    scene.add_source(make_source("s1", "音源一", 0)?)?;
    assert_eq!(scene.source_count(), 1);
    let base_fp = scene.fingerprint_fnv1a64();
    assert_ne!(base_fp, 0);
    assert_eq!(scene.fingerprint_hex().len(), 16);

    let mut mutated_name = scene.clone();
    mutated_name.scene_name = "指纹敏感度改".to_string();
    assert_ne!(mutated_name.fingerprint_fnv1a64(), base_fp);

    let mut mutated_pan = scene.clone();
    mutated_pan.pan_law = PanLawMode::BinauralHrtf;
    assert_ne!(mutated_pan.fingerprint_fnv1a64(), base_fp);

    let mut mutated_att = scene.clone();
    mutated_att.attenuation = DistanceAttenuation::None;
    assert_ne!(mutated_att.fingerprint_fnv1a64(), base_fp);

    let mut mutated_listener = scene.clone();
    mutated_listener.listener.yaw_deg = 15.0;
    assert_ne!(mutated_listener.fingerprint_fnv1a64(), base_fp);

    let mut mutated_scale = scene.clone();
    mutated_scale.master_spread_scale = 0.75;
    assert_ne!(mutated_scale.fingerprint_fnv1a64(), base_fp);

    let mut mutated_coord = scene.clone();
    mutated_coord.update_source_coord("s1", SpatialCoord::new(12.0, -3.0, 2.5, 0.2)?)?;
    assert_ne!(mutated_coord.fingerprint_fnv1a64(), base_fp);

    let mut mutated_mute = scene.clone();
    mutated_mute.set_source_muted("s1", true)?;
    assert_ne!(mutated_mute.fingerprint_fnv1a64(), base_fp);

    let mut mutated_solo = scene.clone();
    mutated_solo.set_source_solo("s1", true)?;
    assert_ne!(mutated_solo.fingerprint_fnv1a64(), base_fp);

    let mut mutated_kf = scene.clone();
    mutated_kf.upsert_source_keyframe(
        "s1",
        SpatialKeyframe::new(500, SpatialCoord::center(), -3.0)?,
    )?;
    assert_ne!(mutated_kf.fingerprint_fnv1a64(), base_fp);

    let encoded = scene.to_json_deterministic()?;
    let hex_lower = scene.fingerprint_hex();
    let hex_upper = hex_lower.to_ascii_uppercase();
    let upper_encoded = encoded.replace(&hex_lower, &hex_upper);
    let decoded_upper = SpatialPanScene::from_json_deterministic(&upper_encoded)?;
    assert_eq!(decoded_upper, scene);

    let mut wrong_hex = hex_lower.clone();
    let replacement = if wrong_hex.starts_with('0') { "1" } else { "0" };
    wrong_hex.replace_range(0..1, replacement);
    let bad_checksum_json = encoded.replace(&hex_lower, &wrong_hex);
    assert!(matches!(
        SpatialPanScene::from_json_deterministic(&bad_checksum_json),
        Err(SpatialSceneError::ChecksumMismatch { expected, actual })
            if expected == wrong_hex && actual == hex_lower
    ));

    let invalid_scene = SpatialPanScene {
        schema_version: SCHEMA_VERSION + 99,
        scene_id: "bad".to_string(),
        scene_name: "无效".to_string(),
        pan_law: PanLawMode::EqualPower,
        attenuation: DistanceAttenuation::InverseDistance,
        listener: ListenerConfig::default(),
        master_spread_scale: 1.0,
        sources: BTreeMap::new(),
        metadata: BTreeMap::new(),
    };
    assert_eq!(invalid_scene.fingerprint_fnv1a64(), 0);
    assert_eq!(invalid_scene.fingerprint_hex(), "0000000000000000");
    Ok(())
}

#[test]
fn json_escaping_depth_limit_and_structural_errors() -> Result<(), SpatialSceneError> {
    let mut scene = SpatialPanScene::new("scene_esc", "控制字符\u{08}\u{0c}\t\r\n\"\\")?;
    scene
        .metadata
        .insert("ctrl".to_string(), "\u{01}\u{1f}".to_string());
    let mut src = make_source("s_esc", "声源🎧", 3)?;
    src.tags.insert("低频\t增强".to_string());
    src.metadata
        .insert("note".to_string(), "双耳渲染".to_string());
    scene.add_source(src)?;

    let encoded = scene.to_json_deterministic()?;
    let decoded = SpatialPanScene::from_json_deterministic(&encoded)?;
    assert_eq!(decoded, scene);

    let mut deeply_nested = String::new();
    for _ in 0..=(MAX_JSON_DEPTH + 1) {
        deeply_nested.push('[');
    }
    for _ in 0..=(MAX_JSON_DEPTH + 1) {
        deeply_nested.push(']');
    }
    assert!(matches!(
        SpatialPanScene::from_json_deterministic(&deeply_nested),
        Err(SpatialSceneError::InvalidJson { .. })
    ));

    assert!(matches!(
        SpatialPanScene::new("   ", "空标识"),
        Err(SpatialSceneError::EmptyField { field: "scene_id" })
    ));
    assert!(matches!(
        SpatialPanScene::new("id_ok", "\t\n "),
        Err(SpatialSceneError::EmptyField {
            field: "scene_name"
        })
    ));

    let mut dup_scene = SpatialPanScene::new("scene_dup", "重复标识")?;
    dup_scene.add_source(make_source("dup", "第一", 0)?)?;
    assert!(matches!(
        dup_scene.add_source(make_source("dup", "第二", 1)?),
        Err(SpatialSceneError::DuplicateSourceId { id }) if id == "dup"
    ));

    let mut mismatch_scene = SpatialPanScene::new("scene_mismatch", "映射失配")?;
    mismatch_scene
        .sources
        .insert("key_a".to_string(), make_source("key_b", "失配音源", 0)?);
    assert!(matches!(
        mismatch_scene.validate(),
        Err(SpatialSceneError::InvalidJson { .. })
    ));
    assert!(matches!(
        mismatch_scene.remove_source("missing"),
        Err(SpatialSceneError::SourceNotFound { id }) if id == "missing"
    ));
    assert!(matches!(
        mismatch_scene.upsert_source_keyframe(
            "missing",
            SpatialKeyframe::new(0, SpatialCoord::center(), 0.0)?
        ),
        Err(SpatialSceneError::SourceNotFound { id }) if id == "missing"
    ));
    assert!(matches!(
        mismatch_scene.remove_source_keyframe("missing", 0),
        Err(SpatialSceneError::SourceNotFound { id }) if id == "missing"
    ));
    Ok(())
}

#[test]
fn scene_history_undo_redo_labels_revisions_and_eviction() -> Result<(), SpatialSceneError> {
    let base = SpatialPanScene::new("scene_hist", "历史栈套件")?;
    let fp0 = base.fingerprint_fnv1a64();
    let mut history = SceneHistory::new(base.clone(), 3)?;

    assert_eq!(history.revision(), 0);
    assert_eq!(history.undo_len(), 0);
    assert_eq!(history.redo_len(), 0);
    assert!(!history.can_undo());
    assert!(!history.can_redo());
    assert_eq!(history.last_action_label(), None);

    assert!(matches!(
        history.push_snapshot("   ", base.clone()),
        Err(SpatialSceneError::EmptyField {
            field: "history.label"
        })
    ));
    assert_eq!(history.revision(), 0);

    let mut invalid_next = base.clone();
    invalid_next.schema_version = SCHEMA_VERSION + 2;
    assert!(matches!(
        history.push_snapshot("无效快照", invalid_next),
        Err(SpatialSceneError::UnsupportedSchemaVersion { .. })
    ));
    assert_eq!(history.revision(), 0);
    assert_eq!(history.undo_len(), 0);

    let rev1 = history.apply("加入主唱", |s| {
        s.add_source(make_source("v1", "主唱", 0)?)
    })?;
    let fp1 = history.current().fingerprint_fnv1a64();
    assert_eq!(rev1, 1);
    assert_eq!(history.last_action_label(), Some("加入主唱"));

    let rev2 = history.apply("加入鼓组", |s| {
        s.add_source(make_source("d1", "鼓组", 1)?)
    })?;
    let fp2 = history.current().fingerprint_fnv1a64();
    assert_eq!(rev2, 2);

    let undone = history.undo()?;
    assert_eq!(undone.fingerprint_fnv1a64(), fp1);
    assert_eq!(history.revision(), 3);
    assert_eq!(history.last_action_label(), Some("撤销：加入鼓组"));
    assert_eq!(history.undo_len(), 1);
    assert_eq!(history.redo_len(), 1);

    let rolled_back = history.apply("失败编辑", |s| s.set_source_muted("nope", true));
    assert!(matches!(
        rolled_back,
        Err(SpatialSceneError::SourceNotFound { .. })
    ));
    assert_eq!(history.current().fingerprint_fnv1a64(), fp1);
    assert_eq!(history.revision(), 3);
    assert_eq!(history.redo_len(), 1);

    let redone = history.redo()?;
    assert_eq!(redone.fingerprint_fnv1a64(), fp2);
    assert_eq!(history.revision(), 4);
    assert_eq!(history.last_action_label(), Some("重做：加入鼓组"));
    assert_eq!(history.redo_len(), 0);

    let _ = history.apply("加入吉他", |s| {
        s.add_source(make_source("g1", "吉他", 2)?)
    })?;
    let fp3 = history.current().fingerprint_fnv1a64();
    assert_eq!(history.undo_len(), 3);

    let _ = history.apply("加入贝斯", |s| {
        s.add_source(make_source("b1", "贝斯", 3)?)
    })?;
    assert_eq!(history.undo_len(), 3);
    let _ = history.undo()?;
    assert_eq!(history.current().fingerprint_fnv1a64(), fp3);
    let _ = history.undo()?;
    assert_eq!(history.current().fingerprint_fnv1a64(), fp2);
    let _ = history.undo()?;
    assert_eq!(history.current().fingerprint_fnv1a64(), fp1);
    assert_ne!(history.current().fingerprint_fnv1a64(), fp0);
    assert!(matches!(
        history.undo(),
        Err(SpatialSceneError::NothingToUndo)
    ));
    Ok(())
}

#[test]
fn all_error_variants_and_enum_labels_render_simplified_chinese() {
    let errors = [
        (
            SpatialSceneError::UnsupportedSchemaVersion {
                found: 2,
                expected: SCHEMA_VERSION,
            },
            "不支持的场景架构版本",
        ),
        (
            SpatialSceneError::EmptyField { field: "scene_id" },
            "必填字段不能为空",
        ),
        (
            SpatialSceneError::DuplicateSourceId {
                id: "s1".to_string(),
            },
            "声源标识重复",
        ),
        (
            SpatialSceneError::SourceNotFound {
                id: "s2".to_string(),
            },
            "未找到指定的声源",
        ),
        (
            SpatialSceneError::SourceLimitExceeded { limit: MAX_SOURCES },
            "声源数量超出上限",
        ),
        (
            SpatialSceneError::KeyframeLimitExceeded {
                id: "s3".to_string(),
                limit: MAX_KEYFRAMES_PER_SOURCE,
            },
            "关键帧数量超出上限",
        ),
        (
            SpatialSceneError::NonFiniteValue {
                field: "azimuth_deg",
            },
            "数值必须为有限实数",
        ),
        (
            SpatialSceneError::OutOfRange {
                field: "distance_m",
                value: 150.0,
                min: MIN_DISTANCE_M,
                max: MAX_DISTANCE_M,
            },
            "数值超出允许范围",
        ),
        (
            SpatialSceneError::InvalidJson {
                reason: "测试错误".to_string(),
            },
            "场景 JSON 解析失败",
        ),
        (
            SpatialSceneError::ChecksumMismatch {
                expected: "0000000000000000".to_string(),
                actual: "1111111111111111".to_string(),
            },
            "场景指纹校验失败",
        ),
        (SpatialSceneError::NothingToUndo, "当前没有可撤销的操作"),
        (SpatialSceneError::NothingToRedo, "当前没有可重做的操作"),
        (
            SpatialSceneError::InvalidCapacity {
                field: "max_capacity",
                value: MAX_HISTORY_CAPACITY + 1,
            },
            "容量参数无效",
        ),
        (
            SpatialSceneError::InvalidEnumToken {
                field: "pan_law",
                token: "invalid".to_string(),
            },
            "不支持的枚举取值",
        ),
    ];

    for (err, fragment) in &errors {
        assert_chinese_error(err, fragment);
    }

    assert_eq!(PanLawMode::default(), PanLawMode::EqualPower);
    assert_eq!(
        DistanceAttenuation::default(),
        DistanceAttenuation::InverseDistance
    );

    let pan_labels: BTreeSet<&str> = [
        PanLawMode::EqualPower,
        PanLawMode::ConstantAmplitude,
        PanLawMode::Vbap3d,
        PanLawMode::BinauralHrtf,
    ]
    .into_iter()
    .map(PanLawMode::label_zh)
    .collect();
    assert_eq!(pan_labels.len(), 4);
    for label in pan_labels {
        assert!(has_cjk(label));
    }

    let att_labels: BTreeSet<&str> = [
        DistanceAttenuation::InverseDistance,
        DistanceAttenuation::Linear,
        DistanceAttenuation::Logarithmic,
        DistanceAttenuation::None,
    ]
    .into_iter()
    .map(DistanceAttenuation::label_zh)
    .collect();
    assert_eq!(att_labels.len(), 4);
    for label in att_labels {
        assert!(has_cjk(label));
    }

    assert!(matches!(
        PanLawMode::from_token("bad_pan"),
        Err(SpatialSceneError::InvalidEnumToken {
            field: "pan_law",
            ..
        })
    ));
    assert!(matches!(
        DistanceAttenuation::from_token("bad_att"),
        Err(SpatialSceneError::InvalidEnumToken {
            field: "attenuation",
            ..
        })
    ));
}
