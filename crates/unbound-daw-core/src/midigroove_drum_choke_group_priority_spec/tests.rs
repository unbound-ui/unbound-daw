use std::collections::BTreeSet;

use super::{
    ChokeDirection, ChokeGroupId, ChokeMatrix, ChokeReason, ChokeSpecError, DrumChokeEngine,
    FadeOutCurve, HiHatArticulationZone, HiHatCcPolarity, HiHatMapper, HiHatOpennessConfig,
    PadChokeConfig, PadId, PriorityPolicy, SampleFrame, SuppressionReason, TriggerEvent, VoiceId,
    VoiceStealPolicy, arbitrate_same_frame, fade_out_ms_to_samples,
};

fn pad(value: u8) -> Result<PadId, String> {
    PadId::new(value).map_err(|e| e.to_string())
}

fn group(value: u16) -> Result<ChokeGroupId, String> {
    ChokeGroupId::new(value).map_err(|e| e.to_string())
}

#[test]
fn test_identifier_validation_and_chinese_errors() -> Result<(), String> {
    let bad_pad = PadId::new(128);
    let Err(err_pad) = bad_pad else {
        return Err(String::from("应拒绝大于 127 的鼓垫编号"));
    };
    assert_eq!(err_pad, ChokeSpecError::InvalidPadId { value: 128 });
    assert!(err_pad.to_string().contains("无效的鼓垫编号"));

    let bad_group = ChokeGroupId::new(0);
    let Err(err_group) = bad_group else {
        return Err(String::from("应拒绝 0 号制音组"));
    };
    assert_eq!(err_group, ChokeSpecError::InvalidChokeGroupId);
    assert!(err_group.to_string().contains("无效的制音组编号"));

    let bad_rate = fade_out_ms_to_samples(10.0, 0);
    let Err(err_rate) = bad_rate else {
        return Err(String::from("应拒绝 0 采样率"));
    };
    assert!(err_rate.to_string().contains("采样率"));

    let bad_fade = fade_out_ms_to_samples(-1.0, 48_000);
    let Err(err_fade) = bad_fade else {
        return Err(String::from("应拒绝负数淡出时长"));
    };
    assert!(err_fade.to_string().contains("无效的淡出时长"));

    Ok(())
}

#[test]
fn test_choke_group_membership_and_matrix_rules() -> Result<(), String> {
    let closed_hh = pad(42)?;
    let pedal_hh = pad(44)?;
    let open_hh = pad(46)?;
    let crash = pad(49)?;
    let hh_group = group(1)?;

    let mut matrix = ChokeMatrix::new();
    matrix
        .assign_choke_group(closed_hh, Some(hh_group))
        .map_err(|e| e.to_string())?;
    matrix
        .assign_choke_group(open_hh, Some(hh_group))
        .map_err(|e| e.to_string())?;

    let members = matrix.pads_in_group(hh_group);
    assert_eq!(members.len(), 2);
    assert!(members.contains(&closed_hh));
    assert!(members.contains(&open_hh));
    assert!(matrix.does_choke(closed_hh, open_hh));
    assert!(matrix.does_choke(open_hh, closed_hh));
    assert!(!matrix.does_choke(closed_hh, closed_hh));

    matrix
        .add_choke_rule(
            pedal_hh,
            open_hh,
            ChokeDirection::Unidirectional,
            12.5,
            FadeOutCurve::Exponential,
        )
        .map_err(|e| e.to_string())?;
    assert!(matrix.does_choke(pedal_hh, open_hh));
    assert!(!matrix.does_choke(open_hh, pedal_hh));

    matrix
        .add_choke_rule(
            crash,
            open_hh,
            ChokeDirection::Bidirectional,
            20.0,
            FadeOutCurve::Linear,
        )
        .map_err(|e| e.to_string())?;
    assert!(matrix.does_choke(crash, open_hh));
    assert!(matrix.does_choke(open_hh, crash));

    let self_rule = matrix.add_choke_rule(
        crash,
        crash,
        ChokeDirection::Unidirectional,
        5.0,
        FadeOutCurve::Linear,
    );
    assert!(matches!(
        self_rule,
        Err(ChokeSpecError::SelfChokeRuleNotAllowed { .. })
    ));

    let targets = matrix.resolve_choke_targets(pedal_hh);
    let Some(spec) = targets.get(&open_hh) else {
        return Err(String::from("缺少单向制音目标"));
    };
    assert_eq!(spec.fade_out_ms, 12.5);
    assert_eq!(spec.curve, FadeOutCurve::Exponential);
    assert_eq!(
        spec.reason,
        ChokeReason::ChokeMatrix {
            source_pad: pedal_hh
        }
    );

    assert!(matrix.remove_choke_rule(crash, open_hh, ChokeDirection::Bidirectional));
    assert!(!matrix.does_choke(crash, open_hh));
    assert!(!matrix.does_choke(open_hh, crash));

    Ok(())
}

#[test]
fn test_fade_out_curves_monotonic_and_bounded() -> Result<(), String> {
    let curves = [
        FadeOutCurve::Linear,
        FadeOutCurve::EqualPower,
        FadeOutCurve::Exponential,
    ];
    for curve in curves {
        let start = curve.gain_at_progress(0.0);
        let mid = curve.gain_at_progress(0.5);
        let end = curve.gain_at_progress(1.0);
        assert!((start - 1.0).abs() < 1e-9);
        assert!(mid > 0.0 && mid < 1.0);
        assert!(end.abs() < 1e-9);
    }

    assert_eq!(
        fade_out_ms_to_samples(0.0, 48_000).map_err(|e| e.to_string())?,
        0
    );
    assert_eq!(
        fade_out_ms_to_samples(10.0, 48_000).map_err(|e| e.to_string())?,
        480
    );
    assert_eq!(
        fade_out_ms_to_samples(0.001, 48_000).map_err(|e| e.to_string())?,
        1
    );

    Ok(())
}

#[test]
fn test_same_frame_arbitration_strongest_velocity_vs_latest_trigger() -> Result<(), String> {
    let closed_hh = pad(42)?;
    let open_hh = pad(46)?;
    let snare = pad(38)?;
    let hh_group = group(1)?;

    let mut matrix = ChokeMatrix::new();
    matrix
        .assign_choke_group(closed_hh, Some(hh_group))
        .map_err(|e| e.to_string())?;
    matrix
        .assign_choke_group(open_hh, Some(hh_group))
        .map_err(|e| e.to_string())?;

    let frame = SampleFrame(1024);
    let events = vec![
        TriggerEvent {
            sequence: 1,
            frame,
            pad: open_hh,
            velocity: 120,
            hihat_cc4: None,
        },
        TriggerEvent {
            sequence: 2,
            frame,
            pad: closed_hh,
            velocity: 90,
            hihat_cc4: None,
        },
        TriggerEvent {
            sequence: 3,
            frame,
            pad: snare,
            velocity: 100,
            hihat_cc4: None,
        },
        TriggerEvent {
            sequence: 4,
            frame,
            pad: snare,
            velocity: 80,
            hihat_cc4: None,
        },
    ];

    let by_velocity =
        arbitrate_same_frame(frame, &events, &matrix, PriorityPolicy::StrongestVelocity)
            .map_err(|e| e.to_string())?;
    assert_eq!(by_velocity.accepted.len(), 2);
    assert_eq!(by_velocity.accepted[0].sequence, 1);
    assert_eq!(by_velocity.accepted[1].sequence, 3);
    assert_eq!(by_velocity.suppressed.len(), 2);
    assert_eq!(
        by_velocity.suppressed[0].reason,
        SuppressionReason::SameFrameChokeConflict
    );
    assert_eq!(by_velocity.suppressed[0].winner_sequence, 1);
    assert_eq!(
        by_velocity.suppressed[1].reason,
        SuppressionReason::SameFrameSamePad
    );
    assert_eq!(by_velocity.suppressed[1].winner_sequence, 3);

    let by_latest = arbitrate_same_frame(frame, &events, &matrix, PriorityPolicy::LatestTrigger)
        .map_err(|e| e.to_string())?;
    assert_eq!(by_latest.accepted.len(), 2);
    assert_eq!(by_latest.accepted[0].sequence, 2);
    assert_eq!(by_latest.accepted[1].sequence, 4);
    assert_eq!(by_latest.suppressed.len(), 2);
    assert_eq!(by_latest.suppressed[0].event.sequence, 1);
    assert_eq!(by_latest.suppressed[0].winner_sequence, 2);
    assert_eq!(by_latest.suppressed[1].event.sequence, 3);
    assert_eq!(by_latest.suppressed[1].winner_sequence, 4);

    Ok(())
}

#[test]
fn test_same_frame_unidirectional_choke_dominates_regardless_of_velocity() -> Result<(), String> {
    let pedal_hh = pad(44)?;
    let open_hh = pad(46)?;
    let mut matrix = ChokeMatrix::new();
    matrix
        .add_choke_rule(
            pedal_hh,
            open_hh,
            ChokeDirection::Unidirectional,
            10.0,
            FadeOutCurve::EqualPower,
        )
        .map_err(|e| e.to_string())?;

    let frame = SampleFrame(2048);
    let events = vec![
        TriggerEvent {
            sequence: 10,
            frame,
            pad: open_hh,
            velocity: 127,
            hihat_cc4: None,
        },
        TriggerEvent {
            sequence: 11,
            frame,
            pad: pedal_hh,
            velocity: 45,
            hihat_cc4: None,
        },
    ];

    let outcome = arbitrate_same_frame(frame, &events, &matrix, PriorityPolicy::StrongestVelocity)
        .map_err(|e| e.to_string())?;
    assert_eq!(outcome.accepted.len(), 1);
    assert_eq!(outcome.accepted[0].pad, pedal_hh);
    assert_eq!(outcome.suppressed.len(), 1);
    assert_eq!(outcome.suppressed[0].event.pad, open_hh);
    assert_eq!(
        outcome.suppressed[0].reason,
        SuppressionReason::SameFrameChokeConflict
    );
    assert_eq!(outcome.suppressed[0].winner_sequence, 11);

    Ok(())
}

#[test]
fn test_hihat_cc4_continuous_mapping_polarity_and_smoothing() -> Result<(), String> {
    let mapper = HiHatMapper::new(HiHatOpennessConfig::default()).map_err(|e| e.to_string())?;

    let fully_closed = mapper.map_cc4(127).map_err(|e| e.to_string())?;
    assert!(fully_closed.openness.abs() < 1e-9);
    assert_eq!(fully_closed.zone, HiHatArticulationZone::TightClosed);
    let closed_weight_sum: f64 = fully_closed.layer_weights.values().sum();
    assert!((closed_weight_sum - 1.0).abs() < 1e-9);

    let half_open = mapper.map_cc4(64).map_err(|e| e.to_string())?;
    assert!(half_open.openness > 0.45 && half_open.openness < 0.55);
    assert_eq!(half_open.zone, HiHatArticulationZone::HalfOpen);
    let half_weight_sum: f64 = half_open.layer_weights.values().sum();
    assert!((half_weight_sum - 1.0).abs() < 1e-9);

    let fully_open = mapper.map_cc4(0).map_err(|e| e.to_string())?;
    assert!((fully_open.openness - 1.0).abs() < 1e-9);
    assert_eq!(fully_open.zone, HiHatArticulationZone::FullOpen);

    let mut reversed_cfg = HiHatOpennessConfig::default();
    reversed_cfg.polarity = HiHatCcPolarity::HighValueOpen;
    reversed_cfg.response_gamma = 2.0;
    let reversed = HiHatMapper::new(reversed_cfg).map_err(|e| e.to_string())?;
    let rev_open = reversed.map_cc4(127).map_err(|e| e.to_string())?;
    assert!((rev_open.openness - 1.0).abs() < 1e-9);
    let rev_mid = reversed.cc4_to_openness(64).map_err(|e| e.to_string())?;
    assert!(rev_mid < 0.30);

    let smoothed = mapper
        .smooth_openness(1.0, 0.0, 576, 48_000)
        .map_err(|e| e.to_string())?;
    assert!(smoothed > 0.30 && smoothed < 0.45);
    assert!(mapper.should_trigger_pedal_choke(0.60, 0.20));
    assert!(!mapper.should_trigger_pedal_choke(0.20, 0.10));

    let mut bad_cfg = HiHatOpennessConfig::default();
    bad_cfg.closed_threshold = 0.60;
    bad_cfg.half_open_threshold = 0.50;
    let Err(err_cfg) = HiHatMapper::new(bad_cfg) else {
        return Err(String::from("应拒绝非递增的踩镲开合阈值"));
    };
    assert!(err_cfg.to_string().contains("踩镲开合配置无效"));

    Ok(())
}

#[test]
fn test_engine_polyphony_limit_and_steal_policies() -> Result<(), String> {
    let kick = pad(36)?;
    let mut matrix = ChokeMatrix::new();
    let mut cfg = PadChokeConfig::new(kick);
    cfg.max_polyphony = 2;
    cfg.steal_fade_out_ms = 5.0;
    cfg.fade_curve = FadeOutCurve::Linear;
    matrix.register_pad(cfg).map_err(|e| e.to_string())?;

    let mut engine = DrumChokeEngine::new(
        48_000,
        matrix.clone(),
        PriorityPolicy::StrongestVelocity,
        VoiceStealPolicy::OldestVoice,
    )
    .map_err(|e| e.to_string())?;

    let r1 = engine
        .process_frame(
            SampleFrame(0),
            &[TriggerEvent {
                sequence: 1,
                frame: SampleFrame(0),
                pad: kick,
                velocity: 110,
                hihat_cc4: None,
            }],
            None,
        )
        .map_err(|e| e.to_string())?;
    let r2 = engine
        .process_frame(
            SampleFrame(100),
            &[TriggerEvent {
                sequence: 2,
                frame: SampleFrame(100),
                pad: kick,
                velocity: 70,
                hihat_cc4: None,
            }],
            None,
        )
        .map_err(|e| e.to_string())?;
    assert_eq!(engine.active_voice_count(kick), 2);

    let r3 = engine
        .process_frame(
            SampleFrame(200),
            &[TriggerEvent {
                sequence: 3,
                frame: SampleFrame(200),
                pad: kick,
                velocity: 100,
                hihat_cc4: None,
            }],
            None,
        )
        .map_err(|e| e.to_string())?;
    assert_eq!(engine.active_voice_count(kick), 2);
    assert_eq!(r3.choked_voices.len(), 1);
    assert_eq!(r3.choked_voices[0].voice_id, r1.spawned_voices[0]);
    assert_eq!(r3.choked_voices[0].reason, ChokeReason::PolyphonySteal);
    assert_eq!(r3.choked_voices[0].fade_out_samples, 240);

    let Some(fading) = engine.voice(r1.spawned_voices[0]) else {
        return Err(String::from("被抢占声部应处于淡出状态"));
    };
    let mid_gain = fading.gain_at(SampleFrame(320));
    assert!((mid_gain - 0.5).abs() < 1e-9);

    engine
        .advance_to(SampleFrame(440))
        .map_err(|e| e.to_string())?;
    assert!(engine.voice(r1.spawned_voices[0]).is_none());
    assert!(engine.voice(r2.spawned_voices[0]).is_some());

    let mut quiet_engine = DrumChokeEngine::new(
        48_000,
        matrix,
        PriorityPolicy::StrongestVelocity,
        VoiceStealPolicy::QuietestVoice,
    )
    .map_err(|e| e.to_string())?;
    let q1 = quiet_engine
        .process_frame(
            SampleFrame(0),
            &[TriggerEvent {
                sequence: 1,
                frame: SampleFrame(0),
                pad: kick,
                velocity: 120,
                hihat_cc4: None,
            }],
            None,
        )
        .map_err(|e| e.to_string())?;
    let q2 = quiet_engine
        .process_frame(
            SampleFrame(100),
            &[TriggerEvent {
                sequence: 2,
                frame: SampleFrame(100),
                pad: kick,
                velocity: 40,
                hihat_cc4: None,
            }],
            None,
        )
        .map_err(|e| e.to_string())?;
    let q3 = quiet_engine
        .process_frame(
            SampleFrame(200),
            &[TriggerEvent {
                sequence: 3,
                frame: SampleFrame(200),
                pad: kick,
                velocity: 95,
                hihat_cc4: None,
            }],
            None,
        )
        .map_err(|e| e.to_string())?;
    assert_eq!(q3.choked_voices.len(), 1);
    assert_eq!(q3.choked_voices[0].voice_id, q2.spawned_voices[0]);
    assert!(quiet_engine.voice(q1.spawned_voices[0]).is_some());

    Ok(())
}

#[test]
fn test_engine_group_choke_and_hihat_pedal_close_fade() -> Result<(), String> {
    let closed_hh = pad(42)?;
    let open_hh = pad(46)?;
    let hh_group = group(1)?;

    let mut matrix = ChokeMatrix::new();
    let mut open_cfg = PadChokeConfig::new(open_hh);
    open_cfg.choke_group = Some(hh_group);
    open_cfg.group_fade_out_ms = 10.0;
    matrix.register_pad(open_cfg).map_err(|e| e.to_string())?;

    let mut closed_cfg = PadChokeConfig::new(closed_hh);
    closed_cfg.choke_group = Some(hh_group);
    closed_cfg.group_fade_out_ms = 8.0;
    matrix.register_pad(closed_cfg).map_err(|e| e.to_string())?;

    let mut engine = DrumChokeEngine::new(
        48_000,
        matrix,
        PriorityPolicy::StrongestVelocity,
        VoiceStealPolicy::OldestVoice,
    )
    .map_err(|e| e.to_string())?;

    let mut hh_cfg = HiHatOpennessConfig::default();
    hh_cfg.smoothing_ms = 0.0;
    hh_cfg.pedal_choke_fade_ms = 15.0;
    let mapper = HiHatMapper::new(hh_cfg).map_err(|e| e.to_string())?;
    let mut hh_pads = BTreeSet::new();
    hh_pads.insert(closed_hh);
    hh_pads.insert(open_hh);
    engine
        .configure_hihat(mapper, hh_pads, 0)
        .map_err(|e| e.to_string())?;

    let r1 = engine
        .process_frame(
            SampleFrame(0),
            &[TriggerEvent {
                sequence: 1,
                frame: SampleFrame(0),
                pad: open_hh,
                velocity: 115,
                hihat_cc4: Some(0),
            }],
            None,
        )
        .map_err(|e| e.to_string())?;
    assert_eq!(r1.spawned_voices, vec![VoiceId(1)]);
    assert!((engine.hihat_openness() - 1.0).abs() < 1e-9);

    let r2 = engine
        .process_frame(SampleFrame(500), &[], Some(120))
        .map_err(|e| e.to_string())?;
    assert_eq!(r2.choked_voices.len(), 1);
    assert_eq!(r2.choked_voices[0].voice_id, VoiceId(1));
    assert_eq!(r2.choked_voices[0].reason, ChokeReason::HiHatPedalClose);
    assert_eq!(r2.choked_voices[0].fade_out_samples, 720);

    let r3 = engine
        .process_frame(
            SampleFrame(600),
            &[TriggerEvent {
                sequence: 2,
                frame: SampleFrame(600),
                pad: closed_hh,
                velocity: 100,
                hihat_cc4: None,
            }],
            None,
        )
        .map_err(|e| e.to_string())?;
    assert_eq!(r3.choked_voices.len(), 1);
    assert_eq!(r3.choked_voices[0].voice_id, VoiceId(1));
    assert_eq!(
        r3.choked_voices[0].reason,
        ChokeReason::ChokeGroup(hh_group)
    );
    assert_eq!(r3.choked_voices[0].fade_out_samples, 480);

    engine
        .advance_to(SampleFrame(1080))
        .map_err(|e| e.to_string())?;
    assert!(engine.voice(VoiceId(1)).is_none());
    assert_eq!(engine.total_living_voices(), 1);

    let back_err = engine.advance_to(SampleFrame(100));
    assert!(matches!(
        back_err,
        Err(ChokeSpecError::NonMonotonicFrame { .. })
    ));

    Ok(())
}
