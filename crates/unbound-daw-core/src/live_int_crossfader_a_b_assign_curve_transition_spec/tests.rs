use super::{
    CrossfaderAssign, CrossfaderCurveConfig, CrossfaderCurveMode, CrossfaderMixerSpec,
    CrossfaderSpecError, TransitionPhase, ZeroCrossGuardConfig, detect_zero_crossing_index,
    evaluate_transition_window,
};

#[test]
fn constant_power_preserves_unity_power_sum() {
    let config = CrossfaderCurveConfig {
        mode: CrossfaderCurveMode::ConstantPower,
        center_detent_ratio: 0.0,
        ..CrossfaderCurveConfig::default()
    };
    for step in 0..=20 {
        let pos = step as f64 / 20.0;
        let gains = match config.evaluate_gains(pos) {
            Ok(value) => value,
            Err(err) => {
                assert!(false, "恒定功率曲线计算失败：{err}");
                return;
            }
        };
        assert!((gains.power_sum - 1.0).abs() < 1e-12);
    }
}

#[test]
fn fast_cut_dj_and_hamster_reverse_behave_expectedly() {
    let normal = CrossfaderCurveConfig {
        mode: CrossfaderCurveMode::FastCutDj,
        cut_zone_ratio: 0.1,
        hamster_reverse: false,
        center_detent_ratio: 0.0,
        ..CrossfaderCurveConfig::default()
    };
    let reversed = CrossfaderCurveConfig {
        hamster_reverse: true,
        ..normal
    };
    let g_mid = match normal.evaluate_gains(0.5) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "快切中点计算失败：{err}");
            return;
        }
    };
    assert_eq!(g_mid.gain_a, 1.0);
    assert_eq!(g_mid.gain_b, 1.0);
    assert!(!g_mid.hard_cut_active);

    let g_left = match normal.evaluate_gains(0.05) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "快切左侧计算失败：{err}");
            return;
        }
    };
    let g_left_rev = match reversed.evaluate_gains(0.05) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "反转模式计算失败：{err}");
            return;
        }
    };
    assert!(g_left.hard_cut_active);
    assert_eq!(g_left.gain_a, 1.0);
    assert!(g_left.gain_b > 0.0 && g_left.gain_b < 1.0);
    assert!((g_left_rev.gain_a - g_left.gain_b).abs() < 1e-12);
    assert!((g_left_rev.gain_b - g_left.gain_a).abs() < 1e-12);
}

#[test]
fn center_detent_and_all_curve_modes_are_valid() {
    let modes = [
        CrossfaderCurveMode::Linear,
        CrossfaderCurveMode::ConstantPower,
        CrossfaderCurveMode::EqualGainCenterDip,
        CrossfaderCurveMode::FastCutDj,
        CrossfaderCurveMode::SmoothSCurve,
        CrossfaderCurveMode::PowerLaw,
    ];
    for mode in modes {
        let cfg = CrossfaderCurveConfig {
            mode,
            center_detent_ratio: 0.02,
            ..CrossfaderCurveConfig::default()
        };
        let gains = match cfg.evaluate_gains(0.51) {
            Ok(value) => value,
            Err(err) => {
                assert!(false, "曲线 {} 计算失败：{err}", mode.label_zh());
                return;
            }
        };
        assert!(gains.in_center_detent);
        assert_eq!(gains.effective_position, 0.5);
        assert!((0.0..=1.0).contains(&gains.gain_a));
        assert!((0.0..=1.0).contains(&gains.gain_b));
    }
    let cfg = CrossfaderCurveConfig::default();
    assert!(matches!(
        cfg.evaluate_gains(1.2),
        Err(CrossfaderSpecError::InvalidPosition(_))
    ));
    assert!(matches!(
        cfg.evaluate_gains(f64::NAN),
        Err(CrossfaderSpecError::InvalidPosition(_))
    ));
}

#[test]
fn zero_cross_detection_finds_sign_change_and_rejects_nan() {
    let wave = [0.6, 0.2, -0.05, -0.4];
    let idx = match detect_zero_crossing_index(&wave, 0.001) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "过零检测失败：{err}");
            return;
        }
    };
    assert_eq!(idx, Some(2));

    let bad = [0.2, f64::NAN, -0.2];
    assert!(matches!(
        detect_zero_crossing_index(&bad, 0.001),
        Err(CrossfaderSpecError::NonFiniteAudioSample(1))
    ));
    assert!(matches!(
        detect_zero_crossing_index(&[], 0.001),
        Err(CrossfaderSpecError::InvalidZeroCrossWindow(0))
    ));
}

#[test]
fn transition_window_handles_zero_cross_pending_and_timeout_declick() {
    let guard = ZeroCrossGuardConfig {
        sample_rate_hz: 48_000,
        max_wait_samples: 4,
        silence_threshold_linear: 0.0005,
        declick_fade_samples: 64,
        require_zero_cross_on_mute: true,
        require_zero_cross_on_reassign: true,
    };
    let with_zc = [0.4, 0.1, -0.02, -0.5];
    let d1 = match evaluate_transition_window(
        &guard,
        CrossfaderAssign::GroupA,
        CrossfaderAssign::GroupB,
        1.0,
        0.0,
        &with_zc,
    ) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "过零切换判定失败：{err}");
            return;
        }
    };
    assert!(d1.switched_at_zero_cross);
    assert!(!d1.forced_timeout_fallback);
    assert_eq!(d1.trigger_offset_sample, 2);
    assert_eq!(
        d1.next_phase,
        TransitionPhase::Completed {
            active_assign: CrossfaderAssign::GroupB,
            switched_at_zero_cross: true,
        }
    );

    let short_dc = [0.5, 0.5];
    let d2 = match evaluate_transition_window(
        &guard,
        CrossfaderAssign::GroupA,
        CrossfaderAssign::GroupB,
        1.0,
        0.0,
        &short_dc,
    ) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "等待过零判定失败：{err}");
            return;
        }
    };
    assert!(!d2.switched_at_zero_cross);
    assert!(!d2.forced_timeout_fallback);
    assert_eq!(
        d2.next_phase,
        TransitionPhase::PendingZeroCross {
            waited_samples: 2,
            target_assign: CrossfaderAssign::GroupB,
        }
    );

    let full_dc = [0.5, 0.5, 0.5, 0.5];
    let d3 = match evaluate_transition_window(
        &guard,
        CrossfaderAssign::GroupA,
        CrossfaderAssign::GroupB,
        1.0,
        0.0,
        &full_dc,
    ) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "超时回退判定失败：{err}");
            return;
        }
    };
    assert!(!d3.switched_at_zero_cross);
    assert!(d3.forced_timeout_fallback);
    assert_eq!(d3.fade_samples, 64);
    assert_eq!(
        d3.next_phase,
        TransitionPhase::Declicking {
            fade_samples: 64,
            target_assign: CrossfaderAssign::GroupB,
        }
    );
}

#[test]
fn mixer_registry_enforces_locks_audit_and_deterministic_fingerprint() {
    let mut mixer = match CrossfaderMixerSpec::new(
        CrossfaderCurveConfig::default(),
        ZeroCrossGuardConfig {
            max_wait_samples: 4,
            declick_fade_samples: 32,
            ..ZeroCrossGuardConfig::default()
        },
        4,
        2,
    ) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "初始化规范失败：{err}");
            return;
        }
    };

    assert!(matches!(
        mixer.register_channel(" ", CrossfaderAssign::GroupA, 0.0, false, false),
        Err(CrossfaderSpecError::EmptyIdentifier("channel_id"))
    ));
    assert!(
        mixer
            .register_channel("deck-a", CrossfaderAssign::GroupA, 0.0, false, true)
            .is_ok()
    );
    assert!(
        mixer
            .register_channel("deck-b", CrossfaderAssign::GroupB, -6.0, true, false)
            .is_ok()
    );
    assert!(
        mixer
            .register_channel("mic-1", CrossfaderAssign::Bypass, 0.0, false, false)
            .is_ok()
    );
    assert!(matches!(
        mixer.register_channel("deck-a", CrossfaderAssign::GroupB, 0.0, false, false),
        Err(CrossfaderSpecError::DuplicateChannel(_))
    ));
    assert!(matches!(
        mixer.remove_channel("deck-a"),
        Err(CrossfaderSpecError::ChannelLocked(_))
    ));
    assert!(matches!(
        mixer.request_assign_transition("deck-a", CrossfaderAssign::GroupB, &[0.0, 0.0]),
        Err(CrossfaderSpecError::ChannelLocked(_))
    ));

    let mic_gain = match mixer.effective_channel_gain("mic-1") {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "计算直通增益失败：{err}");
            return;
        }
    };
    assert!((mic_gain - 1.0).abs() < 1e-12);

    let deck_b_gain = match mixer.effective_channel_gain("deck-b") {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "计算B组增益失败：{err}");
            return;
        }
    };
    assert!(deck_b_gain < 0.0);

    assert!(mixer.set_channel_locked("deck-a", false).is_ok());
    let decision =
        match mixer.request_assign_transition("deck-a", CrossfaderAssign::GroupB, &[0.3, -0.01]) {
            Ok(value) => value,
            Err(err) => {
                assert!(false, "切换分配失败：{err}");
                return;
            }
        };
    assert!(decision.switched_at_zero_cross);
    assert_eq!(
        mixer.channel("deck-a").map(|c| c.assign),
        Some(CrossfaderAssign::GroupB)
    );
    assert_eq!(mixer.audit_log().len(), 1);
    assert!(mixer.audit_log()[0].summary_zh.contains("过零点"));

    let s1 = match mixer.snapshot() {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "生成快照失败：{err}");
            return;
        }
    };
    let s2 = match mixer.snapshot() {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "重复生成快照失败：{err}");
            return;
        }
    };
    assert_eq!(s1.fingerprint, s2.fingerprint);
    assert_eq!(s1.group_a_count, 0);
    assert_eq!(s1.group_b_count, 2);
    assert_eq!(s1.bypass_count, 1);
    assert_eq!(s1.locked_count, 0);
}

#[test]
fn error_messages_are_simplified_chinese() {
    let errors = [
        CrossfaderSpecError::EmptyIdentifier("channel_id"),
        CrossfaderSpecError::DuplicateChannel("deck-a".to_string()),
        CrossfaderSpecError::ChannelNotFound("deck-z".to_string()),
        CrossfaderSpecError::ChannelLocked("deck-a".to_string()),
        CrossfaderSpecError::InvalidPosition("越界".to_string()),
        CrossfaderSpecError::InvalidSampleRate(1000),
        CrossfaderSpecError::InvalidZeroCrossWindow(0),
        CrossfaderSpecError::NonFiniteAudioSample(3),
        CrossfaderSpecError::CapacityExceeded { limit: 8 },
    ];
    for err in errors {
        let msg = err.to_string();
        assert!(
            msg.chars()
                .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch))
        );
    }
}
