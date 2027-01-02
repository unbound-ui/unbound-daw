use super::{
    ChokeDirection, ChokeEngineConfig, ChokeGroupConfig, ChokeGroupMember, ChokeGroupSpecError,
    ChokeMatrixRule, ChokeMemberRole, ChokeReleaseCurve, ChokeReleaseParams, ChokeTransitionReason,
    DrumChokeEngine, DrumChokeMatrix, DrumTriggerEvent, SamePitchPolicy, TriggerOutcome,
    VoiceLifecycleState, VoiceReclamationReason,
};

fn build_default_engine(max_voices: usize) -> DrumChokeEngine {
    let config = match ChokeEngineConfig::new(48_000, max_voices) {
        Ok(cfg) => cfg,
        Err(err) => {
            assert!(false, "初始化引擎配置失败：{}", err);
            loop {}
        }
    };
    let matrix = DrumChokeMatrix::standard_gm_hihat_and_cymbal_preset();
    match DrumChokeEngine::new(config, matrix) {
        Ok(engine) => engine,
        Err(err) => {
            assert!(false, "初始化消音引擎失败：{}", err);
            loop {}
        }
    }
}

fn make_event(event_id: u64, sample_frame: u64, midi_note: u8, velocity: u8) -> DrumTriggerEvent {
    match DrumTriggerEvent::new(event_id, sample_frame, midi_note, velocity) {
        Ok(ev) => ev,
        Err(err) => {
            assert!(false, "构造触发事件失败：{}", err);
            loop {}
        }
    }
}

#[test]
fn gm_hihat_unidirectional_and_same_pitch_overlap_matrix() {
    let mut engine = build_default_engine(16);

    let batch1 = [
        make_event(1, 0, 46, 100),
        make_event(2, 1000, 46, 95),
        make_event(3, 2000, 42, 110),
    ];
    let res1 = match engine.process_batch(&batch1) {
        Ok(res) => res,
        Err(err) => {
            assert!(false, "批次处理失败：{}", err);
            return;
        }
    };

    assert_eq!(res1.decisions.len(), 3);
    assert!(matches!(
        res1.decisions[0].outcome,
        TriggerOutcome::Started { .. }
    ));
    assert!(matches!(
        res1.decisions[1].outcome,
        TriggerOutcome::Started { .. }
    ));
    assert!(matches!(
        res1.decisions[2].outcome,
        TriggerOutcome::Started { .. }
    ));

    assert_eq!(res1.choke_transitions.len(), 2);
    for transition in &res1.choke_transitions {
        assert_eq!(transition.victim_note, 46);
        assert_eq!(transition.sender_note, 42);
        assert_eq!(transition.sample_frame, 2000);
        assert_eq!(transition.fade_samples, 288);
        assert_eq!(
            transition.reason,
            ChokeTransitionReason::ChokeMatrixCrossPitch
        );
    }

    let batch2 = [make_event(4, 2100, 46, 90)];
    let res2 = match engine.process_batch(&batch2) {
        Ok(res) => res,
        Err(err) => {
            assert!(false, "第二批次处理失败：{}", err);
            return;
        }
    };
    assert!(res2.choke_transitions.is_empty());

    let batch3 = [make_event(5, 2200, 44, 105)];
    let res3 = match engine.process_batch(&batch3) {
        Ok(res) => res,
        Err(err) => {
            assert!(false, "第三批次处理失败：{}", err);
            return;
        }
    };
    assert!(
        res3.choke_transitions
            .iter()
            .any(|t| t.victim_note == 46 && t.sender_note == 44)
    );
    assert!(res3.choke_transitions.iter().all(|t| t.victim_note != 42));
}

#[test]
fn explicit_bidirectional_rule_overrides_group_release() {
    let default_release = match ChokeReleaseParams::from_ms(12.0, ChokeReleaseCurve::Linear) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "默认淡出参数构造失败：{}", err);
            return;
        }
    };
    let custom_release = match ChokeReleaseParams::from_ms(25.0, ChokeReleaseCurve::ExponentialFast)
    {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "自定义淡出参数构造失败：{}", err);
            return;
        }
    };

    let mut matrix = DrumChokeMatrix::new(default_release);
    let rule = match ChokeMatrixRule::new(60, 61, ChokeDirection::Bidirectional, custom_release) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "双向规则构造失败：{}", err);
            return;
        }
    };
    assert!(matrix.add_matrix_rule(rule).is_ok());

    let targets_60 = matrix.resolve_choke_targets(60);
    let targets_61 = matrix.resolve_choke_targets(61);
    assert_eq!(targets_60.get(&61).copied(), Some(custom_release));
    assert_eq!(targets_61.get(&60).copied(), Some(custom_release));

    let config = match ChokeEngineConfig::new(48_000, 8) {
        Ok(c) => c,
        Err(err) => {
            assert!(false, "引擎配置失败：{}", err);
            return;
        }
    };
    let mut engine = match DrumChokeEngine::new(config, matrix) {
        Ok(e) => e,
        Err(err) => {
            assert!(false, "引擎创建失败：{}", err);
            return;
        }
    };

    let events = [make_event(1, 0, 60, 100), make_event(2, 500, 61, 100)];
    let res = match engine.process_batch(&events) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "批处理失败：{}", err);
            return;
        }
    };
    assert_eq!(res.choke_transitions.len(), 1);
    assert_eq!(res.choke_transitions[0].fade_samples, 1200);
    assert_eq!(
        res.choke_transitions[0].curve,
        ChokeReleaseCurve::ExponentialFast
    );
}

#[test]
fn choke_release_curves_are_monotonic_and_click_free() {
    let curves = [
        ChokeReleaseCurve::Linear,
        ChokeReleaseCurve::EqualPowerCosine,
        ChokeReleaseCurve::ExponentialFast,
    ];
    for curve in curves {
        let params = match ChokeReleaseParams::from_ms(10.0, curve) {
            Ok(p) => p,
            Err(err) => {
                assert!(false, "构造淡出参数失败：{}", err);
                return;
            }
        };
        let samples = match params.release_samples(48_000) {
            Ok(s) => s,
            Err(err) => {
                assert!(false, "计算采样数失败：{}", err);
                return;
            }
        };
        assert_eq!(samples, 480);
        assert!((params.gain_at_sample(0, samples) - 1.0).abs() <= 1e-12);
        assert!((params.gain_at_sample(samples, samples) - 0.0).abs() <= 1e-12);

        let mut prev_gain = 1.0;
        for step in 1..=samples {
            let gain = params.gain_at_sample(step, samples);
            assert!(gain.is_finite());
            assert!((0.0..=1.0).contains(&gain));
            assert!(gain <= prev_gain + 1e-12);
            prev_gain = gain;
        }
    }
}

#[test]
fn rechoking_active_fade_preserves_gain_continuity() {
    let mut engine = build_default_engine(16);
    let batch = [
        make_event(1, 0, 46, 100),
        make_event(2, 1000, 44, 100),
        make_event(3, 1100, 42, 110),
    ];
    let res = match engine.process_batch(&batch) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "重截断测试失败：{}", err);
            return;
        }
    };
    assert!(res.choke_transitions.len() >= 2);

    let first_open_voice_id = match res.decisions[0].outcome {
        TriggerOutcome::Started { voice_id } => voice_id,
        _ => {
            assert!(false, "首个开放踩镲应正常起音");
            return;
        }
    };
    let voice = match engine.active_voices().get(&first_open_voice_id) {
        Some(v) => v,
        None => {
            assert!(false, "应仍处于淡出阶段");
            return;
        }
    };
    match voice.state {
        VoiceLifecycleState::Choking {
            started_frame,
            fade_samples,
            start_gain,
            ..
        } => {
            assert_eq!(started_frame, 1100);
            assert!(start_gain > 0.0 && start_gain < 1.0);
            assert!(fade_samples <= 284);
            let gain_at_rechoke = voice.gain_at_frame(1100);
            assert!((gain_at_rechoke - start_gain).abs() <= 1e-12);
            assert!((voice.gain_at_frame(1100 + u64::from(fade_samples)) - 0.0).abs() <= 1e-12);
        }
        _ => assert!(false, "声部应处于 Choking 状态"),
    }
}

#[test]
fn simultaneous_sample_arbitration_is_order_independent() {
    let mut engine_a = build_default_engine(16);
    let mut engine_b = build_default_engine(16);

    let order_a = [make_event(10, 500, 46, 120), make_event(11, 500, 42, 90)];
    let order_b = [make_event(11, 500, 42, 90), make_event(10, 500, 46, 120)];

    let res_a = match engine_a.process_batch(&order_a) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "顺序 A 批处理失败：{}", err);
            return;
        }
    };
    let res_b = match engine_b.process_batch(&order_b) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "顺序 B 批处理失败：{}", err);
            return;
        }
    };

    assert_eq!(res_a.decisions, res_b.decisions);
    assert_eq!(res_a.decisions[0].midi_note, 42);
    assert!(matches!(
        res_a.decisions[0].outcome,
        TriggerOutcome::Started { .. }
    ));
    assert_eq!(res_a.decisions[1].midi_note, 46);
    assert_eq!(
        res_a.decisions[1].outcome,
        TriggerOutcome::SuppressedBySimultaneousChoke {
            winner_event_id: 11,
            winner_note: 42,
        }
    );
    assert_eq!(engine_a.active_voice_count(), 1);
    assert_eq!(engine_b.active_voice_count(), 1);
}

#[test]
fn same_pitch_choke_self_and_max_layers_policies() {
    let mut engine = build_default_engine(16);
    assert!(
        engine
            .matrix_mut()
            .set_same_pitch_policy(36, SamePitchPolicy::ChokeSelf)
            .is_ok()
    );

    let batch_self = [
        make_event(1, 0, 36, 100),
        make_event(2, 0, 36, 120),
        make_event(3, 500, 36, 110),
    ];
    let res_self = match engine.process_batch(&batch_self) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "同音高自截断测试失败：{}", err);
            return;
        }
    };
    assert_eq!(res_self.decisions[0].event_id, 2);
    assert!(matches!(
        res_self.decisions[0].outcome,
        TriggerOutcome::Started { .. }
    ));
    assert_eq!(
        res_self.decisions[1].outcome,
        TriggerOutcome::SuppressedBySimultaneousSamePitch { winner_event_id: 2 }
    );
    assert_eq!(res_self.choke_transitions.len(), 1);
    assert_eq!(
        res_self.choke_transitions[0].reason,
        ChokeTransitionReason::SamePitchSelfChoke
    );

    let batch_layers = [
        make_event(10, 2000, 49, 100),
        make_event(11, 2100, 49, 100),
        make_event(12, 2200, 49, 100),
    ];
    let res_layers = match engine.process_batch(&batch_layers) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "同音高限层测试失败：{}", err);
            return;
        }
    };
    assert_eq!(res_layers.choke_transitions.len(), 1);
    assert_eq!(
        res_layers.choke_transitions[0].reason,
        ChokeTransitionReason::SamePitchLayerOverflow
    );
}

#[test]
fn voice_limit_reclamation_prefers_completed_then_choking_then_lowest_priority() {
    let mut engine = build_default_engine(2);

    let batch1 = [
        make_event(1, 0, 46, 100),
        make_event(2, 100, 42, 100),
        make_event(3, 200, 38, 100).with_priority_override(70),
    ];
    let res1 = match engine.process_batch(&batch1) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "声部回收第一批失败：{}", err);
            return;
        }
    };
    assert_eq!(res1.reclamations.len(), 1);
    assert_eq!(res1.reclamations[0].midi_note, 46);
    assert_eq!(
        res1.reclamations[0].reason,
        VoiceReclamationReason::VoiceLimitChokingVictim
    );
    assert_eq!(engine.active_voice_count(), 2);

    let batch2 = [make_event(4, 300, 35, 80).with_priority_override(40)];
    let res2 = match engine.process_batch(&batch2) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "低优先级拒绝测试失败：{}", err);
            return;
        }
    };
    assert_eq!(
        res2.decisions[0].outcome,
        TriggerOutcome::RejectedByVoiceLimit {
            min_active_priority: 70,
        }
    );

    let batch3 = [make_event(5, 400, 36, 120).with_priority_override(95)];
    let res3 = match engine.process_batch(&batch3) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "高优先级抢占测试失败：{}", err);
            return;
        }
    };
    assert!(matches!(
        res3.decisions[0].outcome,
        TriggerOutcome::Started { .. }
    ));
    assert_eq!(res3.reclamations.len(), 1);
    assert_eq!(res3.reclamations[0].midi_note, 38);
    assert_eq!(
        res3.reclamations[0].reason,
        VoiceReclamationReason::VoiceLimitPrioritySteal
    );
}

#[test]
fn advance_to_frame_reclaims_finished_choking_voices() {
    let mut engine = build_default_engine(8);
    let batch = [make_event(1, 0, 46, 100), make_event(2, 100, 42, 110)];
    assert!(engine.process_batch(&batch).is_ok());
    assert_eq!(engine.active_voice_count(), 2);

    let mid_gains = engine.sample_voice_gains(244);
    assert_eq!(mid_gains.len(), 2);

    let reclaimed = match engine.advance_to_frame(500) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "推进采样帧失败：{}", err);
            return;
        }
    };
    assert_eq!(reclaimed.len(), 1);
    assert_eq!(reclaimed[0].midi_note, 46);
    assert_eq!(reclaimed[0].reason, VoiceReclamationReason::FadeCompleted);
    assert_eq!(engine.active_voice_count(), 1);
}

#[test]
fn validation_errors_emit_simplified_chinese_messages() {
    let errors = [
        DrumTriggerEvent::new(1, 0, 128, 100).err(),
        DrumTriggerEvent::new(1, 0, 42, 0).err(),
        ChokeEngineConfig::new(0, 16).err(),
        ChokeEngineConfig::new(48_000, 0).err(),
        ChokeReleaseParams::from_ms(0.1, ChokeReleaseCurve::Linear).err(),
        ChokeReleaseParams::from_ms(f64::NAN, ChokeReleaseCurve::Linear).err(),
        ChokeGroupConfig::new(
            0,
            "无效组",
            ChokeReleaseParams {
                release_us: 8_000,
                curve: ChokeReleaseCurve::Linear,
                min_fade_samples: 16,
            },
        )
        .err(),
        ChokeMatrixRule::new(
            42,
            42,
            ChokeDirection::Unidirectional,
            ChokeReleaseParams {
                release_us: 8_000,
                curve: ChokeReleaseCurve::Linear,
                min_fade_samples: 16,
            },
        )
        .err(),
        ChokeGroupMember::new(
            42,
            ChokeMemberRole::Bidirectional,
            80,
            SamePitchPolicy::MaxPolyphonyPerPitch { max_layers: 0 },
            None,
        )
        .err(),
    ];

    for maybe_err in errors {
        match maybe_err {
            Some(err) => {
                let text = err.to_string();
                assert!(!text.is_empty());
                assert!(
                    text.chars()
                        .any(|ch| ('\u{4E00}'..='\u{9FFF}').contains(&ch))
                );
            }
            None => assert!(false, "非法参数必须返回错误"),
        }
    }

    let mut engine = build_default_engine(8);
    assert!(engine.advance_to_frame(1000).is_ok());
    let non_mono = engine.advance_to_frame(999);
    assert!(matches!(
        non_mono,
        Err(ChokeGroupSpecError::NonMonotonicSampleFrame {
            previous: 1000,
            current: 999
        })
    ));
}
