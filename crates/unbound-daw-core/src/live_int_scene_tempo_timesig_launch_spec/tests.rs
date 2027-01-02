use super::*;

fn make_sig(numerator: u8, denominator: u8) -> TimeSignature {
    match TimeSignature::new(numerator, denominator) {
        Ok(sig) => sig,
        Err(_) => TimeSignature {
            numerator: 4,
            denominator: 4,
        },
    }
}

fn make_snapshot(
    sample_pos: u64,
    bar: u64,
    beat_in_bar: u32,
    tick_in_beat: u32,
    bpm_milli: u32,
    sig: TimeSignature,
) -> TransportSnapshot {
    TransportSnapshot {
        sample_pos,
        sample_rate_hz: 48_000,
        current_bpm_milli: bpm_milli,
        current_sig: sig,
        current_bar: bar,
        beat_in_bar,
        tick_in_beat,
    }
}

fn make_scene(
    scene_id: u32,
    name: &str,
    policy: SceneTempoPolicy,
    quantization: LaunchQuantization,
    grace_window_ms: u32,
    rollback_on_failure: bool,
) -> SceneLaunchSpec {
    SceneLaunchSpec {
        scene_id,
        scene_name: name.to_string(),
        policy,
        quantization,
        allow_mid_bar_fallback: false,
        grace_window_ms,
        rollback_on_failure,
    }
}

#[test]
fn time_signature_validation_and_durations() {
    assert!(TimeSignature::new(0, 4).is_err());
    assert!(TimeSignature::new(33, 4).is_err());
    assert!(TimeSignature::new(4, 3).is_err());
    let sig_4_4 = match TimeSignature::new(4, 4) {
        Ok(v) => v,
        Err(err) => {
            assert!(err.to_string().is_empty());
            return;
        }
    };
    assert_eq!(sig_4_4.beats_per_bar(), 4);
    assert_eq!(sig_4_4.beat_duration_us(120_000), Ok(500_000));
    assert_eq!(sig_4_4.bar_duration_us(120_000), Ok(2_000_000));

    let sig_6_8 = match TimeSignature::new(6, 8) {
        Ok(v) => v,
        Err(err) => {
            assert!(err.to_string().is_empty());
            return;
        }
    };
    assert_eq!(sig_6_8.beat_duration_us(120_000), Ok(250_000));
    assert_eq!(sig_6_8.bar_duration_us(120_000), Ok(1_500_000));
}

#[test]
fn bar_quantized_switch_applies_at_boundary() {
    let sig_4_4 = make_sig(4, 4);
    let sig_7_8 = make_sig(7, 8);
    let mut engine = match SceneTempoTimeSigEngine::new(120_000, sig_4_4, 16, 16) {
        Ok(e) => e,
        Err(err) => {
            assert!(err.to_string().is_empty());
            return;
        }
    };

    let spec = make_scene(
        10,
        "副歌提速",
        SceneTempoPolicy::ApplyBoth {
            target_bpm_milli: 132_000,
            target_sig: sig_7_8,
        },
        LaunchQuantization::NextBar,
        50,
        true,
    );
    assert_eq!(engine.register_scene(spec), Ok(()));

    let arm_snap = make_snapshot(24_000, 3, 2, 120, 120_000, sig_4_4);
    let armed = match engine.arm_scene_launch(10, &arm_snap) {
        Ok(a) => a,
        Err(err) => {
            assert!(err.to_string().is_empty());
            return;
        }
    };
    assert_eq!(armed.target_bar, 4);
    assert_eq!(armed.target_beat, 0);
    assert_eq!(armed.previous_bpm_milli, 120_000);
    assert_eq!(armed.target_bpm_milli, 132_000);

    let mid_snap = make_snapshot(48_000, 3, 3, 480, 120_000, sig_4_4);
    assert_eq!(engine.advance_to_snapshot(&mid_snap, true), Ok(None));
    assert_eq!(engine.current_bpm_milli(), 120_000);

    let boundary_snap = make_snapshot(armed.deadline_sample, 4, 0, 0, 120_000, sig_4_4);
    let applied = match engine.advance_to_snapshot(&boundary_snap, true) {
        Ok(Some(ev)) => ev,
        _ => {
            assert_eq!(engine.applied_count(), 1);
            return;
        }
    };
    assert_eq!(applied.status, PendingSwitchStatus::Applied);
    assert_eq!(engine.current_bpm_milli(), 132_000);
    assert_eq!(engine.current_sig(), sig_7_8);
    assert_eq!(engine.active_scene_id(), Some(10));
    assert_eq!(engine.rollback_anchor(), Some((120_000, sig_4_4)));
}

#[test]
fn expired_window_triggers_rollback() {
    let sig_4_4 = make_sig(4, 4);
    let mut engine = match SceneTempoTimeSigEngine::new(100_000, sig_4_4, 8, 8) {
        Ok(e) => e,
        Err(err) => {
            assert!(err.to_string().is_empty());
            return;
        }
    };
    let spec = make_scene(
        2,
        "尾奏减速",
        SceneTempoPolicy::ApplyTempo {
            target_bpm_milli: 86_000,
        },
        LaunchQuantization::NextBar,
        20,
        true,
    );
    assert_eq!(engine.register_scene(spec), Ok(()));

    let arm_snap = make_snapshot(0, 1, 1, 0, 100_000, sig_4_4);
    let armed = match engine.arm_scene_launch(2, &arm_snap) {
        Ok(a) => a,
        Err(err) => {
            assert!(err.to_string().is_empty());
            return;
        }
    };

    let late_snap = make_snapshot(
        armed.deadline_sample.saturating_add(1),
        2,
        0,
        0,
        100_000,
        sig_4_4,
    );
    let ev = match engine.advance_to_snapshot(&late_snap, true) {
        Ok(Some(e)) => e,
        _ => {
            assert_eq!(engine.rollback_count(), 1);
            return;
        }
    };
    assert_eq!(
        ev.status,
        PendingSwitchStatus::RolledBack {
            reason: RollbackReason::QuantizeWindowExpired
        }
    );
    assert_eq!(engine.current_bpm_milli(), 100_000);
    assert_eq!(engine.rollback_count(), 1);
}

#[test]
fn engine_not_ready_rolls_back_cleanly() {
    let sig_4_4 = make_sig(4, 4);
    let mut engine = match SceneTempoTimeSigEngine::new(128_000, sig_4_4, 8, 8) {
        Ok(e) => e,
        Err(err) => {
            assert!(err.to_string().is_empty());
            return;
        }
    };
    let spec = make_scene(
        5,
        "主歌切换",
        SceneTempoPolicy::ApplyTimeSig {
            target_sig: make_sig(3, 4),
        },
        LaunchQuantization::Immediate,
        100,
        true,
    );
    assert_eq!(engine.register_scene(spec), Ok(()));

    let snap = make_snapshot(10_000, 0, 0, 0, 128_000, sig_4_4);
    assert!(engine.arm_scene_launch(5, &snap).is_ok());

    let ev = match engine.advance_to_snapshot(&snap, false) {
        Ok(Some(e)) => e,
        _ => {
            assert_eq!(engine.rollback_count(), 1);
            return;
        }
    };
    assert_eq!(
        ev.status,
        PendingSwitchStatus::RolledBack {
            reason: RollbackReason::AudioEngineNotReady
        }
    );
    assert_eq!(engine.current_sig(), sig_4_4);
}

#[test]
fn superseding_and_manual_revert_and_audit_cap() {
    let sig_4_4 = make_sig(4, 4);
    let sig_5_4 = make_sig(5, 4);
    let mut engine = match SceneTempoTimeSigEngine::new(110_000, sig_4_4, 4, 2) {
        Ok(e) => e,
        Err(err) => {
            assert!(err.to_string().is_empty());
            return;
        }
    };
    assert_eq!(
        engine.register_scene(make_scene(
            1,
            "场景甲",
            SceneTempoPolicy::ApplyTempo {
                target_bpm_milli: 120_000
            },
            LaunchQuantization::NextFourBars,
            100,
            true,
        )),
        Ok(())
    );
    assert_eq!(
        engine.register_scene(make_scene(
            2,
            "场景乙",
            SceneTempoPolicy::ApplyBoth {
                target_bpm_milli: 140_000,
                target_sig: sig_5_4,
            },
            LaunchQuantization::EndOfCurrentCycle { cycle_bars: 8 },
            100,
            true,
        )),
        Ok(())
    );

    let arm1 = make_snapshot(0, 1, 2, 0, 110_000, sig_4_4);
    let first = match engine.arm_scene_launch(1, &arm1) {
        Ok(v) => v,
        Err(err) => {
            assert!(err.to_string().is_empty());
            return;
        }
    };
    assert_eq!(first.target_bar, 4);

    let second = match engine.arm_scene_launch(2, &arm1) {
        Ok(v) => v,
        Err(err) => {
            assert!(err.to_string().is_empty());
            return;
        }
    };
    assert_eq!(second.target_bar, 8);
    assert_eq!(engine.audit_events().len(), 1);
    assert_eq!(
        engine.audit_events()[0].status,
        PendingSwitchStatus::Superseded { by_scene_id: 2 }
    );

    let at_8 = make_snapshot(second.deadline_sample, 8, 0, 0, 110_000, sig_4_4);
    assert!(engine.advance_to_snapshot(&at_8, true).is_ok());
    assert_eq!(engine.current_bpm_milli(), 140_000);
    assert_eq!(engine.current_sig(), sig_5_4);

    let reverted = match engine.revert_to_anchor(at_8.sample_pos + 100, 9) {
        Ok(e) => e,
        Err(err) => {
            assert!(err.to_string().is_empty());
            return;
        }
    };
    assert_eq!(
        reverted.status,
        PendingSwitchStatus::RolledBack {
            reason: RollbackReason::ManualRevert
        }
    );
    assert_eq!(engine.current_bpm_milli(), 110_000);
    assert_eq!(engine.current_sig(), sig_4_4);
    assert_eq!(engine.audit_events().len(), 2);
}

#[test]
fn registry_capacity_and_error_messages_are_chinese() {
    let sig_4_4 = make_sig(4, 4);
    let mut engine = match SceneTempoTimeSigEngine::new(120_000, sig_4_4, 1, 4) {
        Ok(e) => e,
        Err(err) => {
            assert!(err.to_string().is_empty());
            return;
        }
    };
    assert_eq!(
        engine.register_scene(make_scene(
            1,
            "唯一场景",
            SceneTempoPolicy::KeepCurrent,
            LaunchQuantization::NextBeat,
            0,
            true,
        )),
        Ok(())
    );
    let full_err = engine.register_scene(make_scene(
        2,
        "超额场景",
        SceneTempoPolicy::KeepCurrent,
        LaunchQuantization::NextBeat,
        0,
        true,
    ));
    assert_eq!(
        full_err,
        Err(SceneTempoTimeSigError::RegistryFull { capacity: 1 })
    );
    if let Err(err) = full_err {
        assert!(err.to_string().contains("场景注册表已达容量上限"));
    }
    assert_eq!(
        engine.register_scene(make_scene(
            1,
            " ",
            SceneTempoPolicy::KeepCurrent,
            LaunchQuantization::Immediate,
            0,
            true,
        )),
        Err(SceneTempoTimeSigError::InvalidSceneName)
    );
    assert!(engine.scene_ids().contains(&1));
    assert!(engine.remove_scene(1).is_ok());
    assert!(engine.remove_scene(99).is_err());
}

#[test]
fn cancel_pending_and_next_beat_rollover() {
    let sig_3_4 = make_sig(3, 4);
    let mut engine = match SceneTempoTimeSigEngine::new(96_000, sig_3_4, 4, 8) {
        Ok(e) => e,
        Err(err) => {
            assert!(err.to_string().is_empty());
            return;
        }
    };
    assert_eq!(
        engine.register_scene(make_scene(
            7,
            "过门",
            SceneTempoPolicy::ApplyTempo {
                target_bpm_milli: 108_000
            },
            LaunchQuantization::NextBeat,
            50,
            true,
        )),
        Ok(())
    );
    let snap = make_snapshot(5_000, 2, 2, 240, 96_000, sig_3_4);
    let armed = match engine.arm_scene_launch(7, &snap) {
        Ok(a) => a,
        Err(err) => {
            assert!(err.to_string().is_empty());
            return;
        }
    };
    assert_eq!(armed.target_bar, 3);
    assert_eq!(armed.target_beat, 0);

    let canceled = match engine.cancel_pending(6_000, 2) {
        Ok(Some(ev)) => ev,
        _ => {
            assert!(engine.pending_switch().is_none());
            return;
        }
    };
    assert_eq!(
        canceled.status,
        PendingSwitchStatus::RolledBack {
            reason: RollbackReason::SceneLaunchAborted
        }
    );
    assert_eq!(engine.cancel_pending(7_000, 2), Ok(None));
}
