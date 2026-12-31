use super::{
    DistanceAttenuation, ListenerConfig, MAX_HISTORY_CAPACITY, MAX_SOURCES, PanLawMode,
    SCHEMA_VERSION, SceneHistory, SpatialCoord, SpatialKeyframe, SpatialPanScene,
    SpatialSceneError, SpatialSource, fnv1a_64, format_fingerprint_hex,
};

fn build_sample_scene() -> Result<SpatialPanScene, SpatialSceneError> {
    let mut scene = SpatialPanScene::new("scene_main", "主混音三维声场")?;
    scene.pan_law = PanLawMode::Vbap3d;
    scene.attenuation = DistanceAttenuation::Logarithmic;
    scene.master_spread_scale = 1.25;
    scene
        .metadata
        .insert("engineer".to_string(), "彭嘉旭".to_string());
    scene
        .metadata
        .insert("studio".to_string(), "A号混音室".to_string());

    let mut vocal = SpatialSource::new(
        "src_vocal",
        "主唱人声",
        1,
        SpatialCoord::new(0.0, 5.0, 2.0, 0.15)?,
    )?;
    vocal.tags.insert("主旋律".to_string());
    vocal.tags.insert("人声".to_string());
    vocal
        .metadata
        .insert("group".to_string(), "lead".to_string());
    vocal.upsert_keyframe(SpatialKeyframe::new(
        0,
        SpatialCoord::new(-15.0, 0.0, 2.0, 0.1)?,
        0.0,
    )?)?;
    vocal.upsert_keyframe(SpatialKeyframe::new(
        1000,
        SpatialCoord::new(15.0, 10.0, 4.0, 0.5)?,
        -1.5,
    )?)?;

    let mut synth = SpatialSource::new(
        "src_synth",
        "宽幅合成铺底",
        2,
        SpatialCoord::new(-60.0, 30.0, 5.5, 0.8)?,
    )?;
    synth.lfe_send = 0.25;
    synth.gain_db = -3.0;
    synth.tags.insert("氛围".to_string());

    scene.add_source(synth)?;
    scene.add_source(vocal)?;
    Ok(scene)
}

#[test]
fn fnv1a64_matches_standard_vectors() {
    assert_eq!(fnv1a_64(b""), 0xcbf2_9ce4_8422_2325);
    assert_eq!(fnv1a_64(b"a"), 0xaf63_dc4c_8601_ec8c);
    assert_eq!(fnv1a_64(b"foobar"), 0x8594_4171_f739_67e8);
    assert_eq!(
        format_fingerprint_hex(fnv1a_64(b"foobar")),
        "85944171f73967e8"
    );
}

#[test]
fn deterministic_json_independent_of_insertion_order() -> Result<(), SpatialSceneError> {
    let mut scene_a = SpatialPanScene::new("scene_det", "确定性场景")?;
    scene_a
        .metadata
        .insert("b_key".to_string(), "二".to_string());
    scene_a
        .metadata
        .insert("a_key".to_string(), "一".to_string());
    let src_b = SpatialSource::new("b", "音源乙", 2, SpatialCoord::new(-30.0, 0.0, 3.0, 0.2)?)?;
    let src_a = SpatialSource::new("a", "音源甲", 1, SpatialCoord::new(30.0, 15.0, 1.5, 0.4)?)?;
    scene_a.add_source(src_b.clone())?;
    scene_a.add_source(src_a.clone())?;

    let mut scene_b = SpatialPanScene::new("scene_det", "确定性场景")?;
    scene_b
        .metadata
        .insert("a_key".to_string(), "一".to_string());
    scene_b
        .metadata
        .insert("b_key".to_string(), "二".to_string());
    scene_b.add_source(src_a)?;
    scene_b.add_source(src_b)?;

    let json_a = scene_a.to_json_deterministic()?;
    let json_b = scene_b.to_json_deterministic()?;
    assert_eq!(json_a, json_b);
    assert_eq!(scene_a.fingerprint_fnv1a64(), scene_b.fingerprint_fnv1a64());
    assert_eq!(scene_a.fingerprint_hex(), scene_b.fingerprint_hex());
    Ok(())
}

#[test]
fn json_roundtrip_and_checksum_tamper_detection() -> Result<(), SpatialSceneError> {
    let scene = build_sample_scene()?;
    let encoded = scene.to_json_deterministic()?;
    let decoded = SpatialPanScene::from_json_deterministic(&encoded)?;
    assert_eq!(decoded, scene);
    assert_eq!(decoded.fingerprint_fnv1a64(), scene.fingerprint_fnv1a64());

    let tampered = encoded.replace("主唱人声", "篡改人声");
    let err = SpatialPanScene::from_json_deterministic(&tampered);
    assert!(matches!(
        err,
        Err(SpatialSceneError::ChecksumMismatch { .. })
    ));
    Ok(())
}

#[test]
fn negative_zero_is_normalized_for_fingerprint() -> Result<(), SpatialSceneError> {
    let mut s1 = SpatialPanScene::new("scene_zero", "零值测试")?;
    s1.listener.position_x_m = 0.0;
    s1.add_source(SpatialSource::new(
        "s1",
        "声源",
        0,
        SpatialCoord::new(0.0, 0.0, 0.0, 0.0)?,
    )?)?;

    let mut s2 = SpatialPanScene::new("scene_zero", "零值测试")?;
    s2.listener.position_x_m = -0.0;
    s2.add_source(SpatialSource::new(
        "s1",
        "声源",
        0,
        SpatialCoord::new(-0.0, -0.0, -0.0, -0.0)?,
    )?)?;

    assert_eq!(s1.to_json_deterministic()?, s2.to_json_deterministic()?);
    assert_eq!(s1.fingerprint_fnv1a64(), s2.fingerprint_fnv1a64());
    Ok(())
}

#[test]
fn coord_cartesian_and_keyframe_interpolation() -> Result<(), SpatialSceneError> {
    let front = SpatialCoord::new(0.0, 0.0, 2.0, 0.0)?.to_cartesian();
    assert!(front.x_m.abs() < 1e-12);
    assert!((front.y_m - 2.0).abs() < 1e-12);
    assert!(front.z_m.abs() < 1e-12);

    let top = SpatialCoord::new(45.0, 90.0, 3.0, 0.0)?.to_cartesian();
    assert!(top.x_m.abs() < 1e-12);
    assert!(top.y_m.abs() < 1e-12);
    assert!((top.z_m - 3.0).abs() < 1e-12);

    let a = SpatialCoord::new(170.0, 0.0, 1.0, 0.0)?;
    let b = SpatialCoord::new(-170.0, 20.0, 5.0, 0.8)?;
    let mid = a.lerp(b, 0.5);
    assert!((mid.azimuth_deg.abs() - 180.0).abs() < 1e-9);
    assert!((mid.elevation_deg - 10.0).abs() < 1e-9);
    assert!((mid.distance_m - 3.0).abs() < 1e-9);
    assert!((mid.spread - 0.4).abs() < 1e-9);

    let scene = build_sample_scene()?;
    let evaluated = scene.evaluate_scene_at_ms(500);
    let vocal_coord = evaluated.get("src_vocal");
    assert!(vocal_coord.is_some());
    if let Some(c) = vocal_coord {
        assert!((c.azimuth_deg - 0.0).abs() < 1e-9);
        assert!((c.elevation_deg - 5.0).abs() < 1e-9);
        assert!((c.distance_m - 3.0).abs() < 1e-9);
        assert!((c.spread - 0.375).abs() < 1e-9);
    }
    Ok(())
}

#[test]
fn validation_rejects_invalid_values_with_chinese_errors() {
    let cases = [
        SpatialCoord::new(f64::NAN, 0.0, 1.0, 0.0),
        SpatialCoord::new(181.0, 0.0, 1.0, 0.0),
        SpatialCoord::new(0.0, -91.0, 1.0, 0.0),
        SpatialCoord::new(0.0, 0.0, -0.5, 0.0),
        SpatialCoord::new(0.0, 0.0, 1.0, 1.5),
    ];
    for result in cases {
        match result {
            Ok(_) => assert!(false),
            Err(err) => {
                let msg = err.to_string();
                assert!(!msg.is_empty());
                assert!(msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
            }
        }
    }

    let mut bad_scene = SpatialPanScene {
        schema_version: SCHEMA_VERSION + 1,
        scene_id: "s".to_string(),
        scene_name: "错误版本".to_string(),
        pan_law: PanLawMode::EqualPower,
        attenuation: DistanceAttenuation::InverseDistance,
        listener: ListenerConfig::default(),
        master_spread_scale: 1.0,
        sources: std::collections::BTreeMap::new(),
        metadata: std::collections::BTreeMap::new(),
    };
    assert!(matches!(
        bad_scene.validate(),
        Err(SpatialSceneError::UnsupportedSchemaVersion { .. })
    ));
    bad_scene.schema_version = SCHEMA_VERSION;
    assert!(bad_scene.validate().is_ok());
}

#[test]
fn undo_redo_history_and_atomic_rollback() -> Result<(), SpatialSceneError> {
    let initial = SpatialPanScene::new("hist_scene", "历史记录测试")?;
    let initial_fp = initial.fingerprint_fnv1a64();
    let mut history = SceneHistory::new(initial, 4)?;
    assert!(!history.can_undo());
    assert!(!history.can_redo());
    assert!(matches!(
        history.undo(),
        Err(SpatialSceneError::NothingToUndo)
    ));
    assert!(matches!(
        history.redo(),
        Err(SpatialSceneError::NothingToRedo)
    ));

    history.apply("添加主唱声源", |scene| {
        scene.add_source(SpatialSource::new(
            "vocal",
            "主唱",
            0,
            SpatialCoord::new(0.0, 0.0, 1.0, 0.0)?,
        )?)
    })?;
    let fp_after_add = history.current().fingerprint_fnv1a64();
    assert_ne!(initial_fp, fp_after_add);
    assert_eq!(history.undo_len(), 1);
    assert_eq!(history.redo_len(), 0);

    let failed = history.apply("非法移动", |scene| {
        scene.update_source_coord("missing", SpatialCoord::center())
    });
    assert!(matches!(
        failed,
        Err(SpatialSceneError::SourceNotFound { .. })
    ));
    assert_eq!(history.current().fingerprint_fnv1a64(), fp_after_add);
    assert_eq!(history.undo_len(), 1);

    history.apply("移动主唱至左侧", |scene| {
        scene.update_source_coord("vocal", SpatialCoord::new(-45.0, 10.0, 2.5, 0.3)?)
    })?;
    let fp_after_move = history.current().fingerprint_fnv1a64();
    assert_eq!(history.undo_len(), 2);

    let after_undo_1 = history.undo()?;
    assert_eq!(after_undo_1.fingerprint_fnv1a64(), fp_after_add);
    assert_eq!(history.redo_len(), 1);

    let after_undo_2 = history.undo()?;
    assert_eq!(after_undo_2.fingerprint_fnv1a64(), initial_fp);
    assert_eq!(history.redo_len(), 2);

    let after_redo_1 = history.redo()?;
    assert_eq!(after_redo_1.fingerprint_fnv1a64(), fp_after_add);

    history.apply("改为右侧", |scene| {
        scene.update_source_coord("vocal", SpatialCoord::new(45.0, 0.0, 1.5, 0.1)?)
    })?;
    assert_eq!(history.redo_len(), 0);
    assert_ne!(history.current().fingerprint_fnv1a64(), fp_after_move);
    Ok(())
}

#[test]
fn history_capacity_bounds_and_source_mute_solo() -> Result<(), SpatialSceneError> {
    let base = SpatialPanScene::new("cap_scene", "容量测试")?;
    assert!(matches!(
        SceneHistory::new(base.clone(), 0),
        Err(SpatialSceneError::InvalidCapacity { .. })
    ));
    assert!(matches!(
        SceneHistory::new(base.clone(), MAX_HISTORY_CAPACITY + 1),
        Err(SpatialSceneError::InvalidCapacity { .. })
    ));

    let mut history = SceneHistory::new(base, 2)?;
    history.apply("步骤一", |s| {
        s.add_source(SpatialSource::new("s1", "一", 0, SpatialCoord::center())?)
    })?;
    history.apply("步骤二", |s| {
        s.add_source(SpatialSource::new("s2", "二", 1, SpatialCoord::center())?)
    })?;
    history.apply("步骤三", |s| {
        s.add_source(SpatialSource::new("s3", "三", 2, SpatialCoord::center())?)
    })?;
    assert_eq!(history.undo_len(), 2);

    history.apply("独奏s2", |s| s.set_source_solo("s2", true))?;
    assert_eq!(
        history.current().active_source_ids(),
        vec!["s2".to_string()]
    );
    history.apply("静音s2", |s| s.set_source_muted("s2", true))?;
    assert!(history.current().active_source_ids().is_empty());

    let mut limit_scene = SpatialPanScene::new("limit_scene", "数量上限")?;
    for i in 0..MAX_SOURCES {
        limit_scene.add_source(SpatialSource::new(
            format!("src_{i:03}"),
            format!("音源{i}"),
            i as u32,
            SpatialCoord::center(),
        )?)?;
    }
    let overflow = limit_scene.add_source(SpatialSource::new(
        "src_overflow",
        "溢出音源",
        999,
        SpatialCoord::center(),
    )?);
    assert!(matches!(
        overflow,
        Err(SpatialSceneError::SourceLimitExceeded { .. })
    ));
    Ok(())
}

#[test]
fn enum_tokens_and_chinese_labels_roundtrip() -> Result<(), SpatialSceneError> {
    let pan_modes = [
        PanLawMode::EqualPower,
        PanLawMode::ConstantAmplitude,
        PanLawMode::Vbap3d,
        PanLawMode::BinauralHrtf,
    ];
    for mode in pan_modes {
        assert_eq!(PanLawMode::from_token(mode.as_str())?, mode);
        assert!(
            mode.label_zh()
                .chars()
                .any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c))
        );
    }

    let att_modes = [
        DistanceAttenuation::InverseDistance,
        DistanceAttenuation::Linear,
        DistanceAttenuation::Logarithmic,
        DistanceAttenuation::None,
    ];
    for mode in att_modes {
        assert_eq!(DistanceAttenuation::from_token(mode.as_str())?, mode);
        assert!(
            mode.label_zh()
                .chars()
                .any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c))
        );
    }

    assert!(matches!(
        PanLawMode::from_token("unknown"),
        Err(SpatialSceneError::InvalidEnumToken { .. })
    ));
    assert!(matches!(
        DistanceAttenuation::from_token("unknown"),
        Err(SpatialSceneError::InvalidEnumToken { .. })
    ));
    Ok(())
}

#[test]
fn json_parser_rejects_malformed_and_supports_escaped_unicode() -> Result<(), SpatialSceneError> {
    assert!(matches!(
        SpatialPanScene::from_json_deterministic("{broken"),
        Err(SpatialSceneError::InvalidJson { .. })
    ));
    assert!(matches!(
        SpatialPanScene::from_json_deterministic("{} trailing"),
        Err(SpatialSceneError::InvalidJson { .. })
    ));

    let mut scene = SpatialPanScene::new("esc_scene", "转义\"引号\"\n换行")?;
    scene.metadata.insert("emoji".to_string(), "🎧".to_string());
    let json = scene.to_json_deterministic()?;
    let decoded = SpatialPanScene::from_json_deterministic(&json)?;
    assert_eq!(decoded, scene);
    Ok(())
}
