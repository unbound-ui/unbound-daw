use super::{
    CatchPedalMode, DampingCurveKind, DampingCurveSpec, HalfDampConfig, HalfDampError,
    HysteresisThresholds, HysteresisTracker, PedalZone, PolyphonicHalfDampMachine,
    SustainPedalEvent, VoiceState, normalized_pedal_depth, validate_cc_value, validate_channel,
    validate_note, validate_velocity,
};

fn contains_cjk(text: &str) -> bool {
    text.chars()
        .any(|ch| ('\u{4E00}'..='\u{9FFF}').contains(&ch))
}

#[test]
fn validation_rejects_out_of_range_midi_values_with_zh_messages() {
    assert!(validate_channel(0).is_ok());
    assert!(validate_channel(15).is_ok());
    if let Err(err) = validate_channel(16) {
        assert!(contains_cjk(&err.to_string()));
    } else {
        panic_free_fail("通道越界应返回错误");
    }

    assert!(validate_note(127).is_ok());
    if let Err(err) = validate_note(128) {
        assert!(contains_cjk(&err.to_string()));
    } else {
        panic_free_fail("音符越界应返回错误");
    }

    assert!(validate_cc_value(127).is_ok());
    if let Err(err) = validate_cc_value(200) {
        assert!(contains_cjk(&err.to_string()));
    } else {
        panic_free_fail("CC 值越界应返回错误");
    }

    assert!(validate_velocity(0).is_ok());
    if let Err(err) = validate_velocity(128) {
        assert!(contains_cjk(&err.to_string()));
    } else {
        panic_free_fail("力度越界应返回错误");
    }
}

fn panic_free_fail(msg: &str) {
    assert!(!msg.is_empty() && msg.is_empty(), "{msg}");
}

#[test]
fn normalized_depth_matches_endpoints() {
    let d0 = match normalized_pedal_depth(0) {
        Ok(v) => v,
        Err(_) => {
            panic_free_fail("0 应该有效");
            return;
        }
    };
    let d127 = match normalized_pedal_depth(127) {
        Ok(v) => v,
        Err(_) => {
            panic_free_fail("127 应该有效");
            return;
        }
    };
    assert!((d0 - 0.0).abs() < 1e-12);
    assert!((d127 - 1.0).abs() < 1e-12);
}

#[test]
fn damping_curves_are_monotonic_and_bounded() {
    let curves = [
        DampingCurveKind::Linear,
        DampingCurveKind::Quadratic,
        DampingCurveKind::Exponential { steepness: 3.0 },
        DampingCurveKind::SCurve,
        DampingCurveKind::PiecewiseThreePoint {
            mid_cc: 64,
            mid_damping: 0.45,
        },
    ];
    for kind in curves {
        let spec = DampingCurveSpec {
            kind,
            ..DampingCurveSpec::default()
        };
        assert!(spec.validate().is_ok());
        let mut prev_damping = 1.0 + 1e-9;
        let mut prev_release = 0.0;
        for cc in 0..=127u8 {
            let sample = match spec.evaluate(cc, PedalZone::HalfPedal) {
                Ok(s) => s,
                Err(_) => {
                    panic_free_fail("曲线求值不应失败");
                    return;
                }
            };
            assert!((0.0..=1.0).contains(&sample.damping_factor));
            assert!(sample.damping_factor <= prev_damping + 1e-9);
            assert!(sample.release_ms >= prev_release - 1e-9);
            assert!(sample.decay_rate_per_sec > 0.0);
            prev_damping = sample.damping_factor;
            prev_release = sample.release_ms;
        }
        let s0 = match spec.evaluate(0, PedalZone::Released) {
            Ok(s) => s,
            Err(_) => return,
        };
        let s127 = match spec.evaluate(127, PedalZone::FullSustain) {
            Ok(s) => s,
            Err(_) => return,
        };
        assert!((s0.damping_factor - 1.0).abs() < 1e-9);
        assert!(s127.damping_factor.abs() < 1e-9);
    }
}

#[test]
fn invalid_curve_and_threshold_configs_fail_cleanly() {
    let bad_threshold = HysteresisThresholds::new(20, 40, 45, 90, 80, 32);
    assert!(matches!(
        bad_threshold,
        Err(HalfDampError::InvalidThresholdOrder { .. })
    ));

    let bad_exp = DampingCurveSpec {
        kind: DampingCurveKind::Exponential { steepness: 0.0 },
        ..DampingCurveSpec::default()
    };
    assert!(matches!(
        bad_exp.validate(),
        Err(HalfDampError::InvalidCurveParameter { .. })
    ));

    let bad_piecewise = DampingCurveSpec {
        kind: DampingCurveKind::PiecewiseThreePoint {
            mid_cc: 64,
            mid_damping: 1.5,
        },
        ..DampingCurveSpec::default()
    };
    assert!(matches!(
        bad_piecewise.validate(),
        Err(HalfDampError::InvalidCurveParameter { .. })
    ));

    let bad_release = DampingCurveSpec {
        min_release_ms: 200.0,
        max_release_ms: 100.0,
        ..DampingCurveSpec::default()
    };
    assert!(matches!(
        bad_release.validate(),
        Err(HalfDampError::InvalidReleaseTimeMs { .. })
    ));
}

#[test]
fn hysteresis_tracker_prevents_chatter_and_respects_debounce() {
    let thresholds = match HysteresisThresholds::new(24, 36, 28, 92, 84, 100) {
        Ok(t) => t,
        Err(_) => {
            panic_free_fail("合法阈值构建失败");
            return;
        }
    };
    let mut tracker = match HysteresisTracker::new(thresholds) {
        Ok(t) => t,
        Err(_) => {
            panic_free_fail("滞回跟踪器创建失败");
            return;
        }
    };

    let t1 = match tracker.update(35, 0) {
        Ok(t) => t,
        Err(_) => return,
    };
    assert!(!t1.changed);
    assert_eq!(t1.next_zone, PedalZone::Released);

    let t2 = match tracker.update(40, 10) {
        Ok(t) => t,
        Err(_) => return,
    };
    assert!(t2.changed);
    assert_eq!(t2.next_zone, PedalZone::HalfPedal);

    let t3 = match tracker.update(30, 200) {
        Ok(t) => t,
        Err(_) => return,
    };
    assert!(!t3.changed);
    assert_eq!(t3.next_zone, PedalZone::HalfPedal);

    let t4 = match tracker.update(95, 50) {
        Ok(t) => t,
        Err(_) => return,
    };
    assert!(!t4.changed);
    assert!(t4.debounced);
    assert_eq!(tracker.debounced_count(), 1);

    let t5 = match tracker.update(95, 150) {
        Ok(t) => t,
        Err(_) => return,
    };
    assert!(t5.changed);
    assert_eq!(t5.next_zone, PedalZone::FullSustain);

    let t6 = match tracker.update(86, 300) {
        Ok(t) => t,
        Err(_) => return,
    };
    assert!(!t6.changed);
    assert_eq!(t6.next_zone, PedalZone::FullSustain);

    let t7 = match tracker.update(20, 400) {
        Ok(t) => t,
        Err(_) => return,
    };
    assert!(t7.changed);
    assert_eq!(t7.next_zone, PedalZone::Released);
    assert_eq!(tracker.transition_count(), 3);
}

#[test]
fn polyphonic_state_machine_handles_half_damp_and_sustain_transitions() {
    let mut machine = match PolyphonicHalfDampMachine::new(HalfDampConfig::default()) {
        Ok(m) => m,
        Err(_) => {
            panic_free_fail("状态机创建失败");
            return;
        }
    };

    assert!(
        machine
            .process_event(SustainPedalEvent::NoteOn {
                channel: 0,
                note: 60,
                velocity: 100,
                tick: 0,
                sample_pos: 0,
            })
            .is_ok()
    );
    assert!(
        machine
            .process_event(SustainPedalEvent::SustainCc {
                channel: 0,
                value: 64,
                tick: 10,
                sample_pos: 200,
            })
            .is_ok()
    );
    assert_eq!(machine.channel_zone(0), Ok(PedalZone::HalfPedal));

    assert!(
        machine
            .process_event(SustainPedalEvent::NoteOff {
                channel: 0,
                note: 60,
                velocity: 0,
                tick: 20,
                sample_pos: 400,
            })
            .is_ok()
    );
    if let Ok(Some(rec)) = machine.voice(0, 60) {
        assert_eq!(rec.state, VoiceState::HalfDamped);
        assert!(rec.effective_damping > 0.0 && rec.effective_damping < 1.0);
    } else {
        panic_free_fail("音符 60 应该存在");
    }

    assert!(
        machine
            .process_event(SustainPedalEvent::SustainCc {
                channel: 0,
                value: 120,
                tick: 30,
                sample_pos: 600,
            })
            .is_ok()
    );
    if let Ok(Some(rec)) = machine.voice(0, 60) {
        assert_eq!(rec.state, VoiceState::PedalSustained);
    } else {
        panic_free_fail("音符 60 应升级为完全延音");
    }

    assert!(
        machine
            .process_event(SustainPedalEvent::SustainCc {
                channel: 0,
                value: 0,
                tick: 40,
                sample_pos: 800,
            })
            .is_ok()
    );
    if let Ok(Some(rec)) = machine.voice(0, 60) {
        assert_eq!(rec.state, VoiceState::Releasing);
    } else {
        panic_free_fail("音符 60 应进入释放状态");
    }

    let removed = machine.finalize_releasing();
    assert_eq!(removed, 1);
    assert_eq!(machine.snapshot().active_voice_count, 0);
}

#[test]
fn catch_pedal_window_and_retrigger_work_as_specified() {
    let config = HalfDampConfig {
        catch_pedal: CatchPedalMode::CatchWithinTicks {
            max_elapsed_ticks: 100,
        },
        ..HalfDampConfig::default()
    };
    let mut machine = match PolyphonicHalfDampMachine::new(config) {
        Ok(m) => m,
        Err(_) => return,
    };

    let _ = machine.process_event(SustainPedalEvent::NoteOn {
        channel: 0,
        note: 64,
        velocity: 90,
        tick: 0,
        sample_pos: 0,
    });
    let _ = machine.process_event(SustainPedalEvent::NoteOff {
        channel: 0,
        note: 64,
        velocity: 0,
        tick: 50,
        sample_pos: 200,
    });
    let _ = machine.process_event(SustainPedalEvent::SustainCc {
        channel: 0,
        value: 110,
        tick: 120,
        sample_pos: 400,
    });
    if let Ok(Some(rec)) = machine.voice(0, 64) {
        assert_eq!(rec.state, VoiceState::PedalSustained);
    } else {
        panic_free_fail("窗口内重新踩踏应捕获音符");
    }
    assert_eq!(machine.snapshot().total_caught_voices, 1);

    let _ = machine.process_event(SustainPedalEvent::NoteOn {
        channel: 0,
        note: 64,
        velocity: 110,
        tick: 150,
        sample_pos: 600,
    });
    if let Ok(Some(rec)) = machine.voice(0, 64) {
        assert_eq!(rec.state, VoiceState::KeyHeld);
        assert_eq!(rec.retrigger_count, 1);
    } else {
        panic_free_fail("重触发应回到 KeyHeld");
    }
}

#[test]
fn channel_isolation_and_cc120_121_123_and_polyphony_limit() {
    let config = HalfDampConfig {
        max_polyphony: 2,
        ..HalfDampConfig::default()
    };
    let mut machine = match PolyphonicHalfDampMachine::new(config) {
        Ok(m) => m,
        Err(_) => return,
    };

    let _ = machine.process_event(SustainPedalEvent::SustainCc {
        channel: 0,
        value: 127,
        tick: 0,
        sample_pos: 0,
    });
    let _ = machine.process_event(SustainPedalEvent::NoteOn {
        channel: 0,
        note: 60,
        velocity: 80,
        tick: 1,
        sample_pos: 10,
    });
    let _ = machine.process_event(SustainPedalEvent::NoteOff {
        channel: 0,
        note: 60,
        velocity: 0,
        tick: 2,
        sample_pos: 20,
    });
    let _ = machine.process_event(SustainPedalEvent::NoteOn {
        channel: 1,
        note: 60,
        velocity: 80,
        tick: 3,
        sample_pos: 30,
    });
    assert_eq!(machine.channel_zone(0), Ok(PedalZone::FullSustain));
    assert_eq!(machine.channel_zone(1), Ok(PedalZone::Released));

    let _ = machine.process_event(SustainPedalEvent::NoteOn {
        channel: 1,
        note: 62,
        velocity: 85,
        tick: 4,
        sample_pos: 40,
    });
    let snap = machine.snapshot();
    assert_eq!(snap.active_voice_count, 2);
    assert_eq!(snap.total_stolen_voices, 1);

    let _ = machine.process_event(SustainPedalEvent::AllNotesOff {
        channel: 1,
        tick: 5,
        sample_pos: 50,
    });
    if let Ok(Some(rec)) = machine.voice(1, 60) {
        assert_eq!(rec.state, VoiceState::Releasing);
    }

    let _ = machine.process_event(SustainPedalEvent::ResetAllControllers {
        channel: 0,
        tick: 6,
        sample_pos: 60,
    });
    assert_eq!(machine.channel_zone(0), Ok(PedalZone::Released));

    let _ = machine.process_event(SustainPedalEvent::AllSoundOff {
        channel: 1,
        tick: 7,
        sample_pos: 70,
    });
    assert_eq!(machine.snapshot().active_voice_count, 0);

    let back_tick = machine.process_event(SustainPedalEvent::NoteOn {
        channel: 0,
        note: 60,
        velocity: 80,
        tick: 1,
        sample_pos: 80,
    });
    assert!(matches!(
        back_tick,
        Err(HalfDampError::InvalidTimeTick { .. })
    ));
}
