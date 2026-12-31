use unbound_daw_core::NonEmptyString;
use unbound_daw_core::id;
use unbound_daw_core::model;
use unbound_daw_core::spatial_bed_model;
use unbound_daw_core::spatial_studio_bridge;
use unbound_daw_core::timebase;

#[path = "../src/spatial_audio_bridge.rs"]
mod spatial_audio_bridge;

use spatial_audio_bridge::{
    COMBINED_SPATIAL_MAX_PRIMITIVES, DEFAULT_BLOCK_SIZE, DEFAULT_SAMPLE_RATE_HZ,
    DOME_MAX_PRIMITIVES, HOA1_CHANNEL_COUNT, HOA3_CHANNEL_COUNT, HeadOrientation,
    MATRIX_MAX_PRIMITIVES, MAX_HEAD_PITCH_DEG, MAX_HEAD_ROLL_DEG, MAX_HEAD_YAW_DEG,
    MAX_SAMPLE_RATE_HZ, MAX_SPATIAL_ACTIVE_OBJECTS, MAX_SPEAKER_MATRIX_CHANNELS,
    MIN_HEAD_PITCH_DEG, MIN_HEAD_ROLL_DEG, MIN_HEAD_YAW_DEG, MIN_SAMPLE_RATE_HZ,
    SPATIAL_BRIDGE_SCHEMA_VERSION, SpatialAudioBridge, SpatialAudioBridgeError,
    SpatialHoaDecodeMode, SpatialHoaOrder, SpatialMonitorMode, SpatialProjectionMode,
    SpatialRenderConfig,
};
use spatial_bed_model::{
    BedLayoutKind, CartesianPosition, EvaluatedSpatialPose, LfeManagementSpec, MAX_ELEVATION_DEG,
    MAX_LFE_GAIN_DB, MIN_ELEVATION_DEG, MIN_LFE_GAIN_DB, SpeakerChannelId, SphericalPosition,
    TrajectoryInterpolation, TrajectoryKeyframe,
};
use timebase::{BeatUnit, BpmMilli, Tick, TimeSignature, Timebase};

fn make_test_project() -> Result<model::Project, String> {
    let name = NonEmptyString::new("空间音频边界测试工程").map_err(|e| e.to_string())?;
    let bpm = BpmMilli::new(120_000).map_err(|e| e.to_string())?;
    let sig = TimeSignature::new(4, BeatUnit::Quarter).map_err(|e| e.to_string())?;
    Ok(model::Project::new(name, Timebase::new(bpm, sig)))
}

fn contains_cjk(text: &str) -> bool {
    text.chars()
        .any(|ch| ('\u{4E00}'..='\u{9FFF}').contains(&ch))
}

#[test]
fn empty_and_whitespace_identifiers_are_rejected() {
    let mut bridge = SpatialAudioBridge::new(BedLayoutKind::Atmos714);
    let pos = SphericalPosition::new_unchecked(0.0, 0.0, 2.0);

    for bad_id in ["", " ", "   ", "\t\n"] {
        assert!(matches!(
            bridge.upsert_dynamic_object(bad_id, "有效名称", None, pos, 0.1, 1.0),
            Err(SpatialAudioBridgeError::EmptyObjectId)
        ));
        assert!(matches!(
            bridge.upsert_bed_object(bad_id, "有效声床", None, SpeakerChannelId::L, 1.0),
            Err(SpatialAudioBridgeError::EmptyObjectId)
        ));
    }

    for bad_name in ["", " ", "   ", "\t\n"] {
        assert!(matches!(
            bridge.upsert_dynamic_object("AO_VALID", bad_name, None, pos, 0.1, 1.0),
            Err(SpatialAudioBridgeError::EmptyObjectName)
        ));
        assert!(matches!(
            bridge.upsert_bed_object("BED_VALID", bad_name, None, SpeakerChannelId::L, 1.0),
            Err(SpatialAudioBridgeError::EmptyObjectName)
        ));
    }

    assert!(bridge.state().objects.is_empty());
}

#[test]
fn object_not_found_paths_are_consistent_across_operations() {
    let mut bridge = SpatialAudioBridge::new(BedLayoutKind::Atmos714);
    let missing = "AO_MISSING";
    let pos = SphericalPosition::new_unchecked(10.0, 5.0, 1.5);
    let kf = TrajectoryKeyframe {
        tick: Tick::new(0),
        position: pos,
        spread: 0.1,
        gain: 0.8,
        interpolation: TrajectoryInterpolation::Linear,
    };

    assert!(matches!(
        bridge.remove_object(missing),
        Err(SpatialAudioBridgeError::ObjectNotFound { object_id }) if object_id == missing
    ));
    assert!(matches!(
        bridge.set_object_mute(missing, true),
        Err(SpatialAudioBridgeError::ObjectNotFound { object_id }) if object_id == missing
    ));
    assert!(matches!(
        bridge.set_object_position(missing, pos),
        Err(SpatialAudioBridgeError::ObjectNotFound { object_id }) if object_id == missing
    ));
    assert!(matches!(
        bridge.set_object_lfe_send(missing, 0.5),
        Err(SpatialAudioBridgeError::ObjectNotFound { object_id }) if object_id == missing
    ));
    assert!(matches!(
        bridge.upsert_keyframe(missing, kf),
        Err(SpatialAudioBridgeError::ObjectNotFound { object_id }) if object_id == missing
    ));
    assert!(matches!(
        bridge.clear_keyframes(missing),
        Err(SpatialAudioBridgeError::ObjectNotFound { object_id }) if object_id == missing
    ));
    assert!(matches!(
        bridge.evaluate_pose(missing, Tick::new(0)),
        Err(SpatialAudioBridgeError::BedModel(_))
    ));
    assert!(matches!(
        bridge.sample_trajectory(missing, Tick::new(0), Tick::new(100), 50),
        Err(SpatialAudioBridgeError::BedModel(_))
    ));
}

#[test]
fn object_capacity_limit_allows_update_and_blocks_overflow() {
    let mut bridge = SpatialAudioBridge::new(BedLayoutKind::Atmos714);
    let base_pos = SphericalPosition::new_unchecked(0.0, 0.0, 2.0);

    for idx in 0..MAX_SPATIAL_ACTIVE_OBJECTS {
        let id = format!("AO_{idx:02}");
        let name = format!("空间对象 {idx}");
        assert!(
            bridge
                .upsert_dynamic_object(&id, &name, None, base_pos, 0.1, 1.0)
                .is_ok()
        );
    }
    assert_eq!(bridge.state().objects.len(), MAX_SPATIAL_ACTIVE_OBJECTS);

    let overflow = bridge.upsert_dynamic_object("AO_32", "超限对象", None, base_pos, 0.1, 1.0);
    assert!(matches!(
        overflow,
        Err(SpatialAudioBridgeError::ObjectLimitExceeded {
            current: MAX_SPATIAL_ACTIVE_OBJECTS,
            max: MAX_SPATIAL_ACTIVE_OBJECTS,
        })
    ));

    let kf = TrajectoryKeyframe {
        tick: Tick::new(480),
        position: SphericalPosition::new_unchecked(30.0, 15.0, 3.0),
        spread: 0.25,
        gain: 0.75,
        interpolation: TrajectoryInterpolation::Linear,
    };
    assert!(bridge.upsert_keyframe("AO_00", kf).is_ok());
    assert!(bridge.set_object_lfe_send("AO_00", 0.4).is_ok());
    assert!(bridge.set_object_mute("AO_00", true).is_ok());

    let updated_pos = SphericalPosition::new_unchecked(-45.0, 10.0, 2.5);
    assert!(
        bridge
            .upsert_dynamic_object("AO_00", "已更新对象", None, updated_pos, 0.3, 0.9)
            .is_ok()
    );
    assert_eq!(bridge.state().objects.len(), MAX_SPATIAL_ACTIVE_OBJECTS);
    if let Some(obj) = bridge.state().objects.get("AO_00") {
        assert_eq!(obj.name, "已更新对象");
        assert_eq!(obj.keyframes.len(), 1);
        assert!((obj.lfe_send_gain - 0.4).abs() <= 1e-12);
        assert!(obj.mute);
    } else {
        assert!(false);
    }

    let removed = bridge.remove_object("AO_00");
    assert!(removed.is_ok());
    assert_eq!(bridge.state().objects.len(), MAX_SPATIAL_ACTIVE_OBJECTS - 1);
    for content in bridge.state().contents.values() {
        assert!(!content.object_ids.contains("AO_00"));
    }
    assert!(bridge.remove_object("AO_00").is_err());
}

#[test]
fn bed_channel_layout_compatibility_and_downgrade_behavior() {
    let mut bridge = SpatialAudioBridge::new(BedLayoutKind::Stereo20);
    for bad_ch in [
        SpeakerChannelId::C,
        SpeakerChannelId::Lfe,
        SpeakerChannelId::Ls,
        SpeakerChannelId::Rs,
        SpeakerChannelId::Ltf,
        SpeakerChannelId::Rtr,
    ] {
        assert!(matches!(
            bridge.upsert_bed_object("BED_BAD", "越界声床", None, bad_ch, 1.0),
            Err(SpatialAudioBridgeError::InvalidBedChannelForLayout { .. })
        ));
    }

    assert!(
        bridge
            .set_master_bed_layout(BedLayoutKind::Surround51)
            .is_ok()
    );
    assert!(
        bridge
            .upsert_bed_object("BED_LFE", "低频声床", None, SpeakerChannelId::Lfe, 0.9)
            .is_ok()
    );
    if let Some(lfe_obj) = bridge.state().objects.get("BED_LFE") {
        assert!((lfe_obj.lfe_send_gain - 1.0).abs() <= 1e-12);
    } else {
        assert!(false);
    }
    assert!(matches!(
        bridge.upsert_bed_object("BED_TOP", "天空声床", None, SpeakerChannelId::Ltf, 0.8),
        Err(SpatialAudioBridgeError::InvalidBedChannelForLayout { .. })
    ));

    assert!(
        bridge
            .set_master_bed_layout(BedLayoutKind::Atmos714)
            .is_ok()
    );
    assert!(
        bridge
            .upsert_bed_object("BED_L", "左声床", None, SpeakerChannelId::L, 0.8)
            .is_ok()
    );
    assert!(
        bridge
            .upsert_bed_object("BED_LTF", "左前顶声床", None, SpeakerChannelId::Ltf, 0.8)
            .is_ok()
    );
    if let Some(left_obj) = bridge.state().objects.get("BED_L") {
        assert!((left_obj.lfe_send_gain - 0.0).abs() <= 1e-12);
    } else {
        assert!(false);
    }

    assert!(
        bridge
            .set_master_bed_layout(BedLayoutKind::Stereo20)
            .is_ok()
    );
    if let Some(left_obj) = bridge.state().objects.get("BED_L") {
        assert_eq!(left_obj.bed_channel, Some(SpeakerChannelId::L));
    } else {
        assert!(false);
    }
    if let Some(top_obj) = bridge.state().objects.get("BED_LTF") {
        assert_eq!(top_obj.bed_channel, None);
    } else {
        assert!(false);
    }
    assert_eq!(bridge.config().master_bed_layout, BedLayoutKind::Stereo20);
}

#[test]
fn head_orientation_bounds_and_negative_zero_normalization() {
    let normalized = HeadOrientation::new(-0.0, -0.0, -0.0);
    assert!(normalized.is_ok());
    if let Ok(ori) = normalized {
        assert!(ori.yaw_deg.is_sign_positive());
        assert!(ori.pitch_deg.is_sign_positive());
        assert!(ori.roll_deg.is_sign_positive());
    }

    assert!(HeadOrientation::new(MIN_HEAD_YAW_DEG, MIN_HEAD_PITCH_DEG, MIN_HEAD_ROLL_DEG).is_ok());
    assert!(HeadOrientation::new(MAX_HEAD_YAW_DEG, MAX_HEAD_PITCH_DEG, MAX_HEAD_ROLL_DEG).is_ok());

    for bad_yaw in [
        MIN_HEAD_YAW_DEG - 0.01,
        MAX_HEAD_YAW_DEG + 0.01,
        f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
    ] {
        assert!(matches!(
            HeadOrientation::new(bad_yaw, 0.0, 0.0),
            Err(SpatialAudioBridgeError::InvalidGlobalHeadYawDeg { .. })
        ));
    }
    for bad_pitch in [
        MIN_HEAD_PITCH_DEG - 0.01,
        MAX_HEAD_PITCH_DEG + 0.01,
        f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
    ] {
        assert!(matches!(
            HeadOrientation::new(0.0, bad_pitch, 0.0),
            Err(SpatialAudioBridgeError::InvalidHeadPitchDeg { .. })
        ));
    }
    for bad_roll in [
        MIN_HEAD_ROLL_DEG - 0.01,
        MAX_HEAD_ROLL_DEG + 0.01,
        f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
    ] {
        assert!(matches!(
            HeadOrientation::new(0.0, 0.0, bad_roll),
            Err(SpatialAudioBridgeError::InvalidHeadRollDeg { .. })
        ));
    }
}

#[test]
fn render_config_timing_and_lfe_gain_validation() {
    let mut bridge = SpatialAudioBridge::new(BedLayoutKind::Atmos714);
    assert_eq!(bridge.config().sample_rate_hz, DEFAULT_SAMPLE_RATE_HZ);
    assert_eq!(bridge.config().block_size, DEFAULT_BLOCK_SIZE);

    for valid_block in [32, 64, 128, 256, 512, 1024] {
        assert!(
            bridge
                .set_render_timing(MIN_SAMPLE_RATE_HZ, valid_block)
                .is_ok()
        );
        assert!(
            bridge
                .set_render_timing(MAX_SAMPLE_RATE_HZ, valid_block)
                .is_ok()
        );
    }
    for bad_block in [0, 16, 31, 33, 63, 100, 127, 255, 500, 1025, 2048, 4096] {
        assert!(matches!(
            bridge.set_render_timing(48000.0, bad_block),
            Err(SpatialAudioBridgeError::InvalidBlockSize { block_size }) if block_size == bad_block
        ));
    }
    for bad_rate in [
        MIN_SAMPLE_RATE_HZ - 0.01,
        MAX_SAMPLE_RATE_HZ + 0.01,
        0.0,
        -48000.0,
        f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
    ] {
        assert!(matches!(
            bridge.set_render_timing(bad_rate, 256),
            Err(SpatialAudioBridgeError::InvalidSampleRate { .. })
        ));
    }

    let mut cfg = SpatialRenderConfig::new(BedLayoutKind::Atmos714);
    cfg.lfe_management = LfeManagementSpec {
        lfe_gain_db: MIN_LFE_GAIN_DB - 0.1,
        ..LfeManagementSpec::default()
    };
    assert!(matches!(
        cfg.validate(),
        Err(SpatialAudioBridgeError::InvalidGainDb { .. })
    ));

    cfg.lfe_management.lfe_gain_db = MAX_LFE_GAIN_DB + 0.1;
    assert!(matches!(
        cfg.validate(),
        Err(SpatialAudioBridgeError::InvalidGainDb { .. })
    ));

    cfg.lfe_management.lfe_gain_db = f64::NAN;
    assert!(matches!(
        cfg.validate(),
        Err(SpatialAudioBridgeError::InvalidGainDb { .. })
    ));

    assert!(matches!(
        bridge.set_lfe_management(LfeManagementSpec {
            lfe_gain_db: MIN_LFE_GAIN_DB - 1.0,
            ..LfeManagementSpec::default()
        }),
        Err(SpatialAudioBridgeError::BedModel(_))
    ));
}

#[test]
fn lfe_send_and_position_validation_preserve_state_on_error() {
    let mut bridge = SpatialAudioBridge::new(BedLayoutKind::Atmos714);
    let initial = SphericalPosition::new_unchecked(25.0, 15.0, 3.0);
    assert!(
        bridge
            .upsert_dynamic_object("AO_SAFE", "安全对象", None, initial, 0.2, 0.8)
            .is_ok()
    );

    assert!(bridge.set_object_lfe_send("AO_SAFE", 0.0).is_ok());
    assert!(bridge.set_object_lfe_send("AO_SAFE", 1.0).is_ok());
    assert!(bridge.set_object_lfe_send("AO_SAFE", -0.0).is_ok());
    if let Some(obj) = bridge.state().objects.get("AO_SAFE") {
        assert!(obj.lfe_send_gain.is_sign_positive());
    } else {
        assert!(false);
    }

    for bad_send in [-0.001, 1.001, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert!(matches!(
            bridge.set_object_lfe_send("AO_SAFE", bad_send),
            Err(SpatialAudioBridgeError::InvalidLfeSendGain { .. })
        ));
    }

    let bad_pos = SphericalPosition::new_unchecked(0.0, MAX_ELEVATION_DEG + 1.0, 2.0);
    assert!(matches!(
        bridge.set_object_position("AO_SAFE", bad_pos),
        Err(SpatialAudioBridgeError::BedModel(_))
    ));
    let nan_pos = SphericalPosition::new_unchecked(f64::NAN, 0.0, 2.0);
    assert!(matches!(
        bridge.set_object_position("AO_SAFE", nan_pos),
        Err(SpatialAudioBridgeError::BedModel(_))
    ));

    if let Some(obj) = bridge.state().objects.get("AO_SAFE") {
        assert!((obj.default_position.azimuth_deg - 25.0).abs() <= 1e-12);
        assert!((obj.default_position.elevation_deg - 15.0).abs() <= 1e-12);
        assert!((obj.lfe_send_gain - 0.0).abs() <= 1e-12);
    } else {
        assert!(false);
    }

    assert!(SpatialAudioBridge::check_elevation_bounds(
        MIN_ELEVATION_DEG
    ));
    assert!(SpatialAudioBridge::check_elevation_bounds(
        MAX_ELEVATION_DEG
    ));
    assert!(SpatialAudioBridge::check_elevation_bounds(0.0));
    assert!(!SpatialAudioBridge::check_elevation_bounds(
        MIN_ELEVATION_DEG - 0.001
    ));
    assert!(!SpatialAudioBridge::check_elevation_bounds(
        MAX_ELEVATION_DEG + 0.001
    ));
    assert!(!SpatialAudioBridge::check_elevation_bounds(f64::NAN));
    assert!(!SpatialAudioBridge::check_elevation_bounds(f64::INFINITY));
}

#[test]
fn trajectory_keyframe_ordering_overwrite_and_sampling_bounds() {
    let mut bridge = SpatialAudioBridge::new(BedLayoutKind::Atmos714);
    let pos0 = SphericalPosition::new_unchecked(0.0, 0.0, 1.0);
    assert!(
        bridge
            .upsert_dynamic_object("AO_TRJ", "轨迹对象", None, pos0, 0.1, 1.0)
            .is_ok()
    );

    let kf_late = TrajectoryKeyframe {
        tick: Tick::new(1000),
        position: SphericalPosition::new_unchecked(-170.0, 30.0, 5.0),
        spread: 0.4,
        gain: 0.5,
        interpolation: TrajectoryInterpolation::Linear,
    };
    let kf_early = TrajectoryKeyframe {
        tick: Tick::new(0),
        position: SphericalPosition::new_unchecked(170.0, 10.0, 1.0),
        spread: 0.0,
        gain: 1.0,
        interpolation: TrajectoryInterpolation::Linear,
    };
    let kf_overwrite = TrajectoryKeyframe {
        tick: Tick::new(1000),
        position: SphericalPosition::new_unchecked(-170.0, 20.0, 3.0),
        spread: 0.2,
        gain: 0.6,
        interpolation: TrajectoryInterpolation::Linear,
    };
    assert!(bridge.upsert_keyframe("AO_TRJ", kf_late).is_ok());
    assert!(bridge.upsert_keyframe("AO_TRJ", kf_early).is_ok());
    assert!(bridge.upsert_keyframe("AO_TRJ", kf_overwrite).is_ok());

    if let Some(obj) = bridge.state().objects.get("AO_TRJ") {
        assert_eq!(obj.keyframes.len(), 2);
        assert_eq!(obj.keyframes[0].tick, Tick::new(0));
        assert_eq!(obj.keyframes[1].tick, Tick::new(1000));
        assert!((obj.keyframes[1].position.elevation_deg - 20.0).abs() <= 1e-12);
    } else {
        assert!(false);
    }

    assert!(matches!(
        bridge.sample_trajectory("AO_TRJ", Tick::new(0), Tick::new(1000), 0),
        Err(SpatialAudioBridgeError::InvalidTrajectoryStep)
    ));
    assert!(matches!(
        bridge.sample_trajectory("AO_TRJ", Tick::new(500), Tick::new(499), 100),
        Err(SpatialAudioBridgeError::InvalidTrajectoryRange {
            start_tick: 500,
            end_tick: 499,
        })
    ));

    let single = bridge.sample_trajectory("AO_TRJ", Tick::new(250), Tick::new(250), 100);
    assert!(single.is_ok());
    if let Ok(samples) = single {
        assert_eq!(samples.len(), 1);
        assert_eq!(samples[0].tick, Tick::new(250));
    }

    let irregular = bridge.sample_trajectory("AO_TRJ", Tick::new(0), Tick::new(1000), 300);
    assert!(irregular.is_ok());
    if let Ok(samples) = irregular {
        let ticks: Vec<u64> = samples.iter().map(|s| s.tick.get()).collect();
        assert_eq!(ticks, vec![0, 300, 600, 900, 1000]);
    }

    let saturated = bridge.sample_trajectory("AO_TRJ", Tick::new(0), Tick::new(1000), u64::MAX);
    assert!(saturated.is_ok());
    if let Ok(samples) = saturated {
        let ticks: Vec<u64> = samples.iter().map(|s| s.tick.get()).collect();
        assert_eq!(ticks, vec![0, 1000]);
    }

    assert!((SpatialAudioBridge::shortest_arc_step_deg(170.0, -170.0, -2.0) - 170.0).abs() <= 1e-9);
    assert!((SpatialAudioBridge::shortest_arc_step_deg(170.0, -170.0, 2.0) + 170.0).abs() <= 1e-9);
    assert!(
        (SpatialAudioBridge::shortest_arc_step_deg(-170.0, 170.0, 0.5).abs() - 180.0).abs() <= 1e-9
    );
}

#[test]
fn coordinate_conversion_errors_and_speaker_gain_norms() {
    let invalid_sph = SphericalPosition::new_unchecked(0.0, 0.0, f64::NAN);
    assert!(matches!(
        SpatialAudioBridge::spherical_to_cartesian_checked(invalid_sph),
        Err(SpatialAudioBridgeError::BedModel(_))
    ));
    let invalid_cart = CartesianPosition::new(f64::INFINITY, 0.0, 0.0);
    assert!(matches!(
        SpatialAudioBridge::cartesian_to_spherical_checked(invalid_cart),
        Err(SpatialAudioBridgeError::BedModel(_))
    ));

    for (layout, expected_channels) in [
        (BedLayoutKind::Stereo20, 2usize),
        (BedLayoutKind::Surround51, 6usize),
        (BedLayoutKind::Atmos714, MAX_SPEAKER_MATRIX_CHANNELS),
    ] {
        let bridge = SpatialAudioBridge::new(layout);
        let pose = EvaluatedSpatialPose {
            tick: Tick::new(0),
            position: SphericalPosition::new_unchecked(45.0, 10.0, 2.0),
            cartesian: CartesianPosition::new(-1.4, 1.4, 0.3),
            spread: 0.5,
            gain: 0.5,
        };
        let gains = bridge.estimate_speaker_gains(&pose);
        assert!(gains.is_ok());
        if let Ok(list) = gains {
            assert_eq!(list.len(), expected_channels);
            let mut sum_sq = 0.0_f64;
            for (ch, g) in list {
                if ch == SpeakerChannelId::Lfe {
                    assert_eq!(g, 0.0);
                }
                sum_sq += g * g;
            }
            assert!((sum_sq - 0.25).abs() <= 1e-9);
        }

        let silent_pose = EvaluatedSpatialPose { gain: 0.0, ..pose };
        let silent_gains = bridge.estimate_speaker_gains(&silent_pose);
        assert!(silent_gains.is_ok());
        if let Ok(list) = silent_gains {
            assert!(list.iter().all(|(_, g)| *g == 0.0));
        }
    }
}

#[test]
fn project_roundtrip_canonical_json_errors_and_snapshot_semantics() {
    let Ok(mut project) = make_test_project() else {
        assert!(false);
        return;
    };
    let default_bridge = SpatialAudioBridge::from_project(&project);
    assert!(default_bridge.is_ok());
    if let Ok(bridge) = default_bridge {
        assert_eq!(bridge.state().master_bed_layout, BedLayoutKind::Stereo20);
        assert!(bridge.state().objects.is_empty());
    }

    assert!(SpatialAudioBridge::from_canonical_json("").is_err());
    assert!(SpatialAudioBridge::from_canonical_json("{invalid").is_err());

    let mut bridge = SpatialAudioBridge::new(BedLayoutKind::Atmos714);
    assert!(
        bridge
            .upsert_dynamic_object(
                "AO_SUB",
                "低频发送对象",
                None,
                SphericalPosition::new_unchecked(0.0, 0.0, 2.0),
                0.2,
                1.0,
            )
            .is_ok()
    );
    assert!(bridge.set_object_lfe_send("AO_SUB", 0.5).is_ok());
    assert!(bridge.save_to_project(&mut project).is_ok());

    let json = bridge.to_canonical_json();
    assert!(json.is_ok());
    if let Ok(raw) = json {
        let parsed = SpatialAudioBridge::from_canonical_json(&raw);
        assert!(parsed.is_ok());
        if let Ok(restored) = parsed {
            assert_eq!(restored.checksum_fnv1a(), bridge.checksum_fnv1a());
        }
    }

    let snap_lfe_on = bridge.build_snapshot(Tick::new(0), &project);
    assert!(snap_lfe_on.is_ok());
    if let Ok(snap) = snap_lfe_on {
        assert_eq!(snap.schema_version, SPATIAL_BRIDGE_SCHEMA_VERSION);
        assert_eq!(snap.budget.dome_budget, DOME_MAX_PRIMITIVES);
        assert_eq!(snap.budget.matrix_budget, MATRIX_MAX_PRIMITIVES);
        assert_eq!(
            snap.budget.combined_budget,
            DOME_MAX_PRIMITIVES + MATRIX_MAX_PRIMITIVES
        );
        assert_eq!(snap.budget.hard_limit, COMBINED_SPATIAL_MAX_PRIMITIVES);
        assert!(snap.budget.within_frame_limit);
        assert!(contains_cjk(&snap.layout_label_zh));
        assert!(contains_cjk(&snap.monitor_label_zh));
        assert!(contains_cjk(&snap.hoa_label_zh));
        assert!(contains_cjk(&snap.hoa_decode_label_zh));
        assert!(contains_cjk(&snap.projection_label_zh));
        if let Some(lfe_cell) = snap.speakers.iter().find(|s| s.is_lfe) {
            assert!(lfe_cell.linear_gain > 0.0);
        } else {
            assert!(false);
        }
    }

    assert!(bridge.set_object_mute("AO_SUB", true).is_ok());
    let snap_muted = bridge.build_snapshot(Tick::new(0), &project);
    assert!(snap_muted.is_ok());
    if let Ok(snap) = snap_muted {
        for cell in snap.speakers {
            assert_eq!(cell.linear_gain, 0.0);
            assert_eq!(cell.meter_db, -120.0);
        }
    }

    assert!(contains_cjk(SpatialMonitorMode::SpeakerBed.label_zh()));
    assert!(contains_cjk(SpatialMonitorMode::BinauralHrtf.label_zh()));
    assert!(contains_cjk(SpatialMonitorMode::StereoDownmix.label_zh()));
    assert!(contains_cjk(SpatialHoaOrder::First.label_zh()));
    assert!(contains_cjk(SpatialHoaOrder::Third.label_zh()));
    assert_eq!(SpatialHoaOrder::First.channel_count(), HOA1_CHANNEL_COUNT);
    assert_eq!(SpatialHoaOrder::Third.channel_count(), HOA3_CHANNEL_COUNT);
    assert!(contains_cjk(SpatialHoaDecodeMode::Basic.label_zh()));
    assert!(contains_cjk(SpatialHoaDecodeMode::MaxRe.label_zh()));
    assert!(contains_cjk(SpatialHoaDecodeMode::AllRad.label_zh()));
    assert!(contains_cjk(SpatialProjectionMode::TopDown.label_zh()));
    assert!(contains_cjk(SpatialProjectionMode::SideView.label_zh()));
    assert!(contains_cjk(SpatialProjectionMode::Isometric.label_zh()));
}

#[test]
fn source_hygiene_guard() {
    let src = include_str!("spatial_audio_bridge_suite.rs");
    let banned = [
        ["/", "/"].concat(),
        ["/", "*"].concat(),
        ["un", "safe"].concat(),
        ["ex", "tern"].concat(),
        ["Hash", "Map"].concat(),
        ["Hash", "Set"].concat(),
        [".un", "wrap("].concat(),
        [".ex", "pect("].concat(),
        ["pan", "ic!("].concat(),
        ["to", "do!("].concat(),
        ["unimple", "mented!("].concat(),
    ];
    for token in banned {
        assert!(!src.contains(&token), "发现违禁标记: {token}");
    }
}
