use super::{
    AudioFollowerLink, AudioFollowerRegistry, AudioSourceTap, AudioTapPoint, ChannelTapMode,
    DetectorMode, EnvelopeFollowerConfig, FollowerEnvelopeState, FollowerLinkError, FollowerLinkId,
    LinkMappingConfig, ParameterTargetId, PolarityMode, TransferCurveKind, apply_transfer_curve,
    attack_release_coeff, db_to_linear, extract_tap_level, linear_to_db, map_envelope_to_parameter,
    normalize_detector_level, step_envelope_state, validate_follower_config, validate_link,
    validate_mapping_config,
};
use std::collections::BTreeMap;

fn make_source(source_id: u64, tap_point: AudioTapPoint) -> AudioSourceTap {
    AudioSourceTap {
        tap_point,
        source_id,
        channel_mode: ChannelTapMode::StereoMax,
    }
}

fn make_target(track_id: u64, slot_id: u32, param_index: u32) -> ParameterTargetId {
    ParameterTargetId {
        track_id,
        slot_id,
        param_index,
    }
}

fn make_link(
    id: u64,
    label: &str,
    source_id: u64,
    target_track_id: u64,
    param_index: u32,
) -> AudioFollowerLink {
    AudioFollowerLink {
        id: FollowerLinkId(id),
        label: label.to_string(),
        source: make_source(source_id, AudioTapPoint::TrackPostFader),
        target: make_target(target_track_id, 1, param_index),
        follower: EnvelopeFollowerConfig::default(),
        mapping: LinkMappingConfig::default(),
        bypassed: false,
        priority: 10,
    }
}

#[test]
fn db_and_linear_round_trip() -> Result<(), FollowerLinkError> {
    let lin = db_to_linear(-6.0)?;
    let back_db = linear_to_db(lin)?;
    assert!((back_db - (-6.0)).abs() < 1.0e-6);
    assert_eq!(
        db_to_linear(f64::NAN),
        Err(FollowerLinkError::NonFiniteValue { field: "db" })
    );
    Ok(())
}

#[test]
fn validate_follower_and_mapping_rejects_invalid_inputs() {
    let follower = EnvelopeFollowerConfig {
        bandpass_low_hz: Some(4_000.0),
        bandpass_high_hz: Some(1_000.0),
        ..EnvelopeFollowerConfig::default()
    };
    assert_eq!(
        validate_follower_config(&follower),
        Err(FollowerLinkError::InvalidBandpassOrder)
    );

    let mapping = LinkMappingConfig {
        min_output: 0.8,
        max_output: 0.2,
        ..LinkMappingConfig::default()
    };
    assert_eq!(
        validate_mapping_config(&mapping),
        Err(FollowerLinkError::InvalidOutputBounds)
    );

    let empty_label_link = make_link(1, "   ", 1, 2, 0);
    assert_eq!(
        validate_link(&empty_label_link),
        Err(FollowerLinkError::EmptyLabel)
    );
}

#[test]
fn chinese_error_messages_are_present() {
    let err = FollowerLinkError::InvalidBandpassOrder;
    let text = err.to_string();
    assert!(text.contains("侧链带通"));
    let dup = FollowerLinkError::DuplicateLinkId(FollowerLinkId(7));
    assert!(dup.to_string().contains("已存在"));
}

#[test]
fn tap_extraction_and_normalization_work() -> Result<(), FollowerLinkError> {
    let mid = extract_tap_level(0.8, 0.4, ChannelTapMode::MidOnly, DetectorMode::Peak)?;
    let side = extract_tap_level(0.8, 0.4, ChannelTapMode::SideOnly, DetectorMode::Peak)?;
    assert!((mid - 0.6).abs() < 1.0e-9);
    assert!((side - 0.2).abs() < 1.0e-9);

    let norm_floor = normalize_detector_level(1.0e-6, 0.0, -60.0)?;
    assert_eq!(norm_floor, 0.0);
    let norm_full = normalize_detector_level(1.0, 0.0, -60.0)?;
    assert!((norm_full - 1.0).abs() < 1.0e-9);
    assert_eq!(
        extract_tap_level(
            f64::INFINITY,
            0.0,
            ChannelTapMode::StereoSum,
            DetectorMode::Peak
        ),
        Err(FollowerLinkError::InvalidSampleInput)
    );
    Ok(())
}

#[test]
fn transfer_curves_and_polarity_mapping() -> Result<(), FollowerLinkError> {
    let lin = apply_transfer_curve(0.5, TransferCurveKind::Linear, 1.0, 0.5)?;
    let exp = apply_transfer_curve(0.5, TransferCurveKind::Exponential, 2.0, 0.5)?;
    let log = apply_transfer_curve(0.5, TransferCurveKind::Logarithmic, 2.0, 0.5)?;
    assert!((lin - 0.5).abs() < 1.0e-9);
    assert!((exp - 0.25).abs() < 1.0e-9);
    assert!((log - 0.75).abs() < 1.0e-9);

    let pos_cfg = LinkMappingConfig {
        polarity: PolarityMode::Positive,
        depth: 0.4,
        ..LinkMappingConfig::default()
    };
    let neg_cfg = LinkMappingConfig {
        polarity: PolarityMode::Negative,
        depth: 0.4,
        ..LinkMappingConfig::default()
    };
    let bip_cfg = LinkMappingConfig {
        polarity: PolarityMode::Bipolar,
        depth: 0.5,
        ..LinkMappingConfig::default()
    };

    assert!((map_envelope_to_parameter(1.0, 0.3, &pos_cfg)? - 0.7).abs() < 1.0e-9);
    assert!((map_envelope_to_parameter(0.5, 0.6, &neg_cfg)? - 0.4).abs() < 1.0e-9);
    assert!((map_envelope_to_parameter(0.0, 0.5, &bip_cfg)? - 0.0).abs() < 1.0e-9);
    Ok(())
}

#[test]
fn envelope_ballistics_and_gate_hysteresis() -> Result<(), FollowerLinkError> {
    let source = make_source(1, AudioTapPoint::TrackPostFader);
    let follower = EnvelopeFollowerConfig {
        attack_ms: 1.0,
        release_ms: 20.0,
        hold_ms: 0.0,
        sample_rate_hz: 48_000.0,
        ..EnvelopeFollowerConfig::default()
    };
    let mapping = LinkMappingConfig {
        curve: TransferCurveKind::GateThreshold,
        threshold_norm: 0.5,
        hysteresis_norm: 0.1,
        smoothing_ms: 0.0,
        ..LinkMappingConfig::default()
    };
    let mut state = FollowerEnvelopeState::default();

    let coeff = attack_release_coeff(0.0, 48_000.0)?;
    assert_eq!(coeff, 0.0);

    for _ in 0..400 {
        step_envelope_state(&mut state, 0.9, 0.9, &source, &follower, &mapping)?;
    }
    assert!(state.last_gate_open);
    assert!((state.smoothed_output - 1.0).abs() < 1.0e-9);

    for _ in 0..4000 {
        step_envelope_state(&mut state, 0.0, 0.0, &source, &follower, &mapping)?;
    }
    assert!(!state.last_gate_open);
    assert_eq!(state.smoothed_output, 0.0);
    Ok(())
}

#[test]
fn registry_crud_conflict_and_multi_link_evaluation() -> Result<(), FollowerLinkError> {
    let mut registry = AudioFollowerRegistry::new();
    let mut link1 = make_link(1, "底鼓闪避低通", 10, 20, 0);
    link1.priority = 2;
    link1.mapping = LinkMappingConfig {
        polarity: PolarityMode::Positive,
        depth: 0.3,
        ..LinkMappingConfig::default()
    };

    let mut link2 = make_link(2, "人声微调增益", 11, 20, 0);
    link2.priority = 1;
    link2.mapping = LinkMappingConfig {
        polarity: PolarityMode::Positive,
        depth: 0.2,
        ..LinkMappingConfig::default()
    };

    registry.register(link1.clone())?;
    registry.register(link2)?;
    assert_eq!(registry.len(), 2);
    assert_eq!(
        registry.register(link1),
        Err(FollowerLinkError::DuplicateLinkId(FollowerLinkId(1)))
    );

    let dup_binding = make_link(3, "重复绑定", 10, 20, 0);
    assert_eq!(
        registry.register(dup_binding),
        Err(FollowerLinkError::DuplicateSourceTargetBinding {
            source_id: 10,
            track_id: 20,
        })
    );

    let mut envs = BTreeMap::new();
    envs.insert(FollowerLinkId(1), 1.0);
    envs.insert(FollowerLinkId(2), 1.0);
    let out = registry.evaluate_target_modulation(make_target(20, 1, 0), 0.2, &envs)?;
    assert!((out - 0.7).abs() < 1.0e-9);

    registry.set_bypassed(FollowerLinkId(1), true)?;
    let out_bypassed = registry.evaluate_target_modulation(make_target(20, 1, 0), 0.2, &envs)?;
    assert!((out_bypassed - 0.4).abs() < 1.0e-9);

    let removed = registry.remove(FollowerLinkId(1))?;
    assert_eq!(removed.id, FollowerLinkId(1));
    assert_eq!(registry.len(), 1);
    Ok(())
}

#[test]
fn registry_detects_track_feedback_cycles() -> Result<(), FollowerLinkError> {
    let mut registry = AudioFollowerRegistry::new();
    registry.register(make_link(1, "轨1联动轨2", 1, 2, 0))?;
    registry.register(make_link(2, "轨2联动轨3", 2, 3, 0))?;
    assert!(!registry.has_track_feedback_cycle());

    registry.register(make_link(3, "轨3回环轨1", 3, 1, 0))?;
    let snap = registry.telemetry_snapshot();
    assert_eq!(snap.link_count, 3);
    assert_eq!(snap.active_count, 3);
    assert!(snap.has_feedback_cycle);

    registry.set_bypassed(FollowerLinkId(3), true)?;
    let snap_after = registry.telemetry_snapshot();
    assert_eq!(snap_after.bypassed_count, 1);
    assert!(!snap_after.has_feedback_cycle);
    Ok(())
}
