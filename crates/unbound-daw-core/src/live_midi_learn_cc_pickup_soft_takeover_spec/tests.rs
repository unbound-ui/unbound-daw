use std::collections::BTreeMap;

use super::{
    ConflictPolicy, ControllerSource, DecodedControllerEvent, JitterFilterConfig,
    JitterFilterOutcome, LearnCaptureOutcome, MappingBindingConfig, MappingRange,
    MidiLearnControllerMatrix, MidiLearnDetector, MidiLearnError, MidiStreamDecoder,
    PickupDirectionHint, PotentiometerJitterFilter, RawMidiCcEvent, RelativeEncoderConfig,
    RelativeEncoding, ResponseCurve, TakeoverLockState, TakeoverStrategy, UnlockReason,
};

#[test]
fn midi_learn_auto_detects_7bit_14bit_nrpn_and_relative_encoders() {
    let mut detector = MidiLearnDetector::new(3);
    assert!(!detector.is_armed());
    assert_eq!(
        detector.feed(RawMidiCcEvent {
            channel: 0,
            cc: 74,
            value: 50,
            timestamp_ms: 10,
        }),
        Err(MidiLearnError::LearnNotArmed)
    );

    assert!(detector.arm("filter.cutoff").is_ok());
    assert!(detector.is_armed());
    let s1 = detector.feed(RawMidiCcEvent {
        channel: 1,
        cc: 74,
        value: 30,
        timestamp_ms: 10,
    });
    assert!(matches!(s1, Ok(LearnCaptureOutcome::Collecting { .. })));
    let s2 = detector.feed(RawMidiCcEvent {
        channel: 1,
        cc: 74,
        value: 45,
        timestamp_ms: 20,
    });
    assert!(matches!(s2, Ok(LearnCaptureOutcome::Collecting { .. })));
    let s3 = detector.feed(RawMidiCcEvent {
        channel: 1,
        cc: 74,
        value: 60,
        timestamp_ms: 30,
    });
    assert!(matches!(
        s3,
        Ok(LearnCaptureOutcome::Detected {
            source: ControllerSource::Cc7Bit { channel: 1, cc: 74 },
            ..
        })
    ));
    assert!(!detector.is_armed());

    assert!(detector.arm("mix.fader").is_ok());
    assert!(matches!(
        detector.feed(RawMidiCcEvent {
            channel: 0,
            cc: 7,
            value: 64,
            timestamp_ms: 100,
        }),
        Ok(LearnCaptureOutcome::Collecting { .. })
    ));
    let detected_14 = detector.feed(RawMidiCcEvent {
        channel: 0,
        cc: 39,
        value: 12,
        timestamp_ms: 101,
    });
    assert!(matches!(
        detected_14,
        Ok(LearnCaptureOutcome::Detected {
            source: ControllerSource::Cc14Bit {
                channel: 0,
                msb_cc: 7,
                lsb_cc: 39,
            },
            ..
        })
    ));

    assert!(detector.arm("synth.detune").is_ok());
    let _ = detector.feed(RawMidiCcEvent {
        channel: 2,
        cc: 99,
        value: 1,
        timestamp_ms: 200,
    });
    let _ = detector.feed(RawMidiCcEvent {
        channel: 2,
        cc: 98,
        value: 5,
        timestamp_ms: 201,
    });
    let _ = detector.feed(RawMidiCcEvent {
        channel: 2,
        cc: 6,
        value: 64,
        timestamp_ms: 202,
    });
    let detected_nrpn = detector.feed(RawMidiCcEvent {
        channel: 2,
        cc: 38,
        value: 0,
        timestamp_ms: 203,
    });
    assert!(matches!(
        detected_nrpn,
        Ok(LearnCaptureOutcome::Detected {
            source: ControllerSource::Nrpn14Bit {
                channel: 2,
                param_msb: 1,
                param_lsb: 5,
            },
            ..
        })
    ));

    assert!(detector.arm("pan.knob").is_ok());
    let _ = detector.feed(RawMidiCcEvent {
        channel: 0,
        cc: 16,
        value: 1,
        timestamp_ms: 300,
    });
    let _ = detector.feed(RawMidiCcEvent {
        channel: 0,
        cc: 16,
        value: 1,
        timestamp_ms: 310,
    });
    let detected_twos = detector.feed(RawMidiCcEvent {
        channel: 0,
        cc: 16,
        value: 127,
        timestamp_ms: 320,
    });
    assert!(matches!(
        detected_twos,
        Ok(LearnCaptureOutcome::Detected {
            source: ControllerSource::RelativeEncoder {
                channel: 0,
                cc: 16,
                encoding: RelativeEncoding::TwosComplement,
            },
            ..
        })
    ));

    assert!(detector.arm("send.reverb").is_ok());
    let _ = detector.feed(RawMidiCcEvent {
        channel: 3,
        cc: 21,
        value: 65,
        timestamp_ms: 400,
    });
    let _ = detector.feed(RawMidiCcEvent {
        channel: 3,
        cc: 21,
        value: 65,
        timestamp_ms: 410,
    });
    let detected_bin = detector.feed(RawMidiCcEvent {
        channel: 3,
        cc: 21,
        value: 63,
        timestamp_ms: 420,
    });
    assert!(matches!(
        detected_bin,
        Ok(LearnCaptureOutcome::Detected {
            source: ControllerSource::RelativeEncoder {
                channel: 3,
                cc: 21,
                encoding: RelativeEncoding::BinaryOffset,
            },
            ..
        })
    ));
}

#[test]
fn range_inversion_and_response_curves_roundtrip() {
    let curves = [
        ResponseCurve::Linear,
        ResponseCurve::Logarithmic { tension: 2.0 },
        ResponseCurve::Exponential { tension: 2.5 },
        ResponseCurve::SCurve { steepness: 2.0 },
    ];
    for curve in curves {
        let range = MappingRange::new(0.2, 0.8, true, curve);
        assert!(range.is_ok());
        if let Ok(r) = range {
            assert!((r.map_hardware_to_param(0.0) - 0.8).abs() < 1e-6);
            assert!((r.map_hardware_to_param(1.0) - 0.2).abs() < 1e-6);
            for step in 0..=10 {
                let hw = f64::from(step) / 10.0;
                let param = r.map_hardware_to_param(hw);
                let recovered = r.unmap_param_to_hardware(param);
                assert!((recovered - hw).abs() < 1e-5);
            }
        }
    }
}

#[test]
fn pickup_catch_prevents_jump_and_locks_on_crossing() {
    let mut matrix = MidiLearnControllerMatrix::new(ConflictPolicy::RejectDuplicateSource);
    let source = ControllerSource::Cc7Bit { channel: 0, cc: 1 };
    let cfg = MappingBindingConfig::new(
        "b_pickup",
        "filter.cutoff",
        source,
        TakeoverStrategy::PickupCatch,
    );
    assert!(cfg.is_ok());
    if let Ok(mut c) = cfg {
        c.jitter_filter = JitterFilterConfig {
            deadband_norm: 0.005,
            hysteresis_norm: 0.002,
            min_interval_ms: 0,
            max_single_step_jump_norm: None,
        };
        assert!(matrix.register_binding(c, 0.7).is_ok());
    }

    let ev1 = RawMidiCcEvent::new(0, 1, 25, 10);
    assert!(ev1.is_ok());
    if let Ok(e) = ev1 {
        let out = matrix.process_raw_midi(e);
        assert!(out.is_ok());
        if let Ok(list) = out {
            assert_eq!(list.len(), 1);
            assert!(list[0].emitted_param_norm.is_none());
            assert_eq!(list[0].direction_hint, PickupDirectionHint::TurnUp);
            assert!(matches!(
                list[0].lock_state,
                TakeoverLockState::Unlocked {
                    reason: UnlockReason::InitialMismatch,
                    ..
                }
            ));
        }
    }

    if let Ok(e) = RawMidiCcEvent::new(0, 1, 60, 20)
        && let Ok(list) = matrix.process_raw_midi(e)
    {
        assert!(list[0].emitted_param_norm.is_none());
        assert_eq!(list[0].direction_hint, PickupDirectionHint::TurnUp);
    }

    if let Ok(e) = RawMidiCcEvent::new(0, 1, 100, 30)
        && let Ok(list) = matrix.process_raw_midi(e)
    {
        assert!(list[0].emitted_param_norm.is_some());
        assert_eq!(list[0].lock_state, TakeoverLockState::Locked);
        assert_eq!(list[0].direction_hint, PickupDirectionHint::Aligned);
    }

    if let Ok(e) = RawMidiCcEvent::new(0, 1, 110, 40)
        && let Ok(list) = matrix.process_raw_midi(e)
    {
        assert!(list[0].emitted_param_norm.is_some());
        assert_eq!(list[0].lock_state, TakeoverLockState::Locked);
    }
}

#[test]
fn value_scaling_smoothly_catches_up_without_jump() {
    let mut matrix = MidiLearnControllerMatrix::new(ConflictPolicy::AllowMacroFanOut);
    let source = ControllerSource::Cc7Bit { channel: 0, cc: 74 };
    if let Ok(mut cfg) = MappingBindingConfig::new(
        "b_scale",
        "track1.gain",
        source,
        TakeoverStrategy::ValueScaling,
    ) {
        cfg.jitter_filter.deadband_norm = 0.002;
        cfg.jitter_filter.hysteresis_norm = 0.0;
        assert!(matrix.register_binding(cfg, 0.8).is_ok());
    }

    if let Ok(e) = RawMidiCcEvent::new(0, 74, 25, 10)
        && let Ok(list) = matrix.process_raw_midi(e)
    {
        assert!(list[0].emitted_param_norm.is_none());
        assert!(matches!(
            list[0].lock_state,
            TakeoverLockState::Unlocked { .. }
        ));
    }

    let mut last_val = 0.8;
    for (idx, cc_val) in [50u8, 80, 105, 127].iter().enumerate() {
        if let Ok(e) = RawMidiCcEvent::new(0, 74, *cc_val, 20 + (idx as u64) * 10)
            && let Ok(list) = matrix.process_raw_midi(e)
        {
            assert_eq!(list.len(), 1);
            if let Some(emitted) = list[0].emitted_param_norm {
                assert!(emitted >= last_val - 1e-6);
                assert!(emitted <= 1.0 + 1e-6);
                last_val = emitted;
            }
        }
    }
    assert!((last_val - 1.0).abs() < 0.02);
    let diags = matrix.binding_diagnostics();
    assert_eq!(diags.len(), 1);
    assert_eq!(diags[0].lock_state_zh, "已锁定跟随");
}

#[test]
fn instant_jump_and_automation_or_preset_unlock_state_machine() {
    let mut matrix = MidiLearnControllerMatrix::new(ConflictPolicy::AllowMacroFanOut);

    if let Ok(cfg_instant) = MappingBindingConfig::new(
        "b_instant",
        "pad.drive",
        ControllerSource::Cc7Bit { channel: 0, cc: 10 },
        TakeoverStrategy::InstantJump,
    ) {
        assert!(matrix.register_binding(cfg_instant, 0.1).is_ok());
    }

    if let Ok(mut cfg_pickup) = MappingBindingConfig::new(
        "b_auto_pickup",
        "bus.comp_thresh",
        ControllerSource::Cc7Bit { channel: 0, cc: 11 },
        TakeoverStrategy::PickupCatch,
    ) {
        cfg_pickup.jitter_filter.deadband_norm = 0.002;
        assert!(matrix.register_binding(cfg_pickup, 0.5).is_ok());
    }

    if let Ok(e) = RawMidiCcEvent::new(0, 10, 127, 10)
        && let Ok(list) = matrix.process_raw_midi(e)
    {
        assert_eq!(list[0].emitted_param_norm, Some(1.0));
        assert_eq!(list[0].lock_state, TakeoverLockState::Locked);
    }

    if let Ok(e) = RawMidiCcEvent::new(0, 11, 64, 10)
        && let Ok(list) = matrix.process_raw_midi(e)
    {
        assert_eq!(list[0].lock_state, TakeoverLockState::Locked);
    }

    let mut auto_frame = BTreeMap::new();
    auto_frame.insert(String::from("bus.comp_thresh"), 0.15);
    assert_eq!(matrix.notify_automation_frame(&auto_frame), Ok(1));

    if let Ok(e) = RawMidiCcEvent::new(0, 11, 70, 20)
        && let Ok(list) = matrix.process_raw_midi(e)
    {
        assert!(list[0].emitted_param_norm.is_none());
        assert_eq!(list[0].direction_hint, PickupDirectionHint::TurnDown);
        assert!(matches!(
            list[0].lock_state,
            TakeoverLockState::Unlocked {
                reason: UnlockReason::AutomationWrite,
                ..
            }
        ));
    }

    let mut preset_map = BTreeMap::new();
    preset_map.insert(String::from("bus.comp_thresh"), 0.9);
    assert_eq!(matrix.notify_preset_switched(&preset_map), Ok(1));

    assert_eq!(
        matrix.notify_host_param_change("bus.comp_thresh", 0.2, UnlockReason::HostManualEdit),
        Ok(1)
    );

    matrix.notify_bank_switch();
    let diags = matrix.binding_diagnostics();
    assert_eq!(diags.len(), 2);
    let pickup_diag = diags.iter().find(|d| d.binding_id == "b_auto_pickup");
    assert!(pickup_diag.is_some());
    if let Some(d) = pickup_diag {
        assert!(d.unlock_count >= 3);
        assert!(d.lock_state_zh.contains("控制器页库切换"));
    }
}

#[test]
fn potentiometer_jitter_deadband_hysteresis_and_spike_filter() {
    let cfg = JitterFilterConfig {
        deadband_norm: 0.015,
        hysteresis_norm: 0.010,
        min_interval_ms: 5,
        max_single_step_jump_norm: Some(0.35),
    };
    let filter_res = PotentiometerJitterFilter::new(cfg);
    assert!(filter_res.is_ok());
    if let Ok(mut filter) = filter_res {
        assert_eq!(
            filter.process(0.50, 100),
            JitterFilterOutcome::Accepted {
                filtered_norm: 0.50
            }
        );
        assert_eq!(
            filter.process(0.55, 102),
            JitterFilterOutcome::SuppressedMinInterval
        );
        assert_eq!(
            filter.process(0.51, 110),
            JitterFilterOutcome::SuppressedDeadband
        );
        assert_eq!(
            filter.process(0.56, 120),
            JitterFilterOutcome::Accepted {
                filtered_norm: 0.56
            }
        );
        assert_eq!(
            filter.process(0.54, 130),
            JitterFilterOutcome::SuppressedHysteresis
        );
        assert_eq!(
            filter.process(0.95, 140),
            JitterFilterOutcome::PendingSpikeConfirmation
        );
        assert_eq!(
            filter.process(0.95, 150),
            JitterFilterOutcome::Accepted {
                filtered_norm: 0.95
            }
        );
        assert_eq!(filter.suppressed_count(), 4);
    }
}

#[test]
fn cc14bit_nrpn_and_relative_encoder_end_to_end_dispatch() {
    let mut matrix = MidiLearnControllerMatrix::new(ConflictPolicy::ReplaceExistingBinding);

    if let Ok(mut cfg14) = MappingBindingConfig::new(
        "b_14bit",
        "eq.freq",
        ControllerSource::Cc14Bit {
            channel: 0,
            msb_cc: 1,
            lsb_cc: 33,
        },
        TakeoverStrategy::InstantJump,
    ) {
        cfg14.jitter_filter.deadband_norm = 0.0;
        assert!(matrix.register_binding(cfg14, 0.0).is_ok());
    }

    if let Ok(mut cfg_nrpn) = MappingBindingConfig::new(
        "b_nrpn",
        "osc.pitch",
        ControllerSource::Nrpn14Bit {
            channel: 1,
            param_msb: 2,
            param_lsb: 10,
        },
        TakeoverStrategy::InstantJump,
    ) {
        cfg_nrpn.jitter_filter.deadband_norm = 0.0;
        assert!(matrix.register_binding(cfg_nrpn, 0.5).is_ok());
    }

    if let Ok(mut cfg_rel) = MappingBindingConfig::new(
        "b_rel",
        "send.delay",
        ControllerSource::RelativeEncoder {
            channel: 2,
            cc: 16,
            encoding: RelativeEncoding::TwosComplement,
        },
        TakeoverStrategy::PickupCatch,
    ) {
        cfg_rel.relative_config = RelativeEncoderConfig {
            step_norm: 0.05,
            acceleration: 1.0,
        };
        assert!(matrix.register_binding(cfg_rel, 0.5).is_ok());
    }

    if let Ok(e_msb) = RawMidiCcEvent::new(0, 1, 64, 10)
        && let Ok(r1) = matrix.process_raw_midi(e_msb)
    {
        assert!(r1.is_empty());
    }
    if let Ok(e_lsb) = RawMidiCcEvent::new(0, 33, 0, 11)
        && let Ok(r2) = matrix.process_raw_midi(e_lsb)
    {
        assert_eq!(r2.len(), 1);
        if let Some(val) = r2[0].emitted_param_norm {
            assert!((val - (8192.0 / 16383.0)).abs() < 1e-5);
        }
    }

    for (cc, val, ts) in [(99u8, 2u8, 20u64), (98, 10, 21), (6, 127, 22)] {
        if let Ok(ev) = RawMidiCcEvent::new(1, cc, val, ts)
            && let Ok(out) = matrix.process_raw_midi(ev)
        {
            assert!(out.is_empty());
        }
    }
    if let Ok(ev) = RawMidiCcEvent::new(1, 38, 127, 23)
        && let Ok(out) = matrix.process_raw_midi(ev)
    {
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].emitted_param_norm, Some(1.0));
    }

    if let Ok(ev) = RawMidiCcEvent::new(2, 16, 2, 30)
        && let Ok(out) = matrix.process_raw_midi(ev)
    {
        assert_eq!(out.len(), 1);
        if let Some(val) = out[0].emitted_param_norm {
            assert!((val - 0.6).abs() < 1e-6);
        }
    }
    if let Ok(ev) = RawMidiCcEvent::new(2, 16, 127, 35)
        && let Ok(out) = matrix.process_raw_midi(ev)
    {
        assert_eq!(out.len(), 1);
        if let Some(val) = out[0].emitted_param_norm {
            assert!((val - 0.55).abs() < 1e-6);
        }
    }
    if let Ok(ev) = RawMidiCcEvent::new(2, 16, 0, 40)
        && let Ok(out) = matrix.process_raw_midi(ev)
    {
        assert_eq!(out.len(), 1);
        assert!(out[0].emitted_param_norm.is_none());
    }

    assert_eq!(matrix.binding_count(), 3);
    assert!(matrix.remove_binding("b_rel").is_ok());
    assert_eq!(matrix.binding_count(), 2);
}

#[test]
fn conflict_policies_learn_wrapper_and_chinese_error_diagnostics() {
    let mut matrix = MidiLearnControllerMatrix::new(ConflictPolicy::RejectDuplicateSource);
    assert!(matrix.arm_learn("master.width").is_ok());
    assert!(matrix.is_learn_armed());
    if let Ok(ev) = RawMidiCcEvent::new(0, 71, 20, 1) {
        assert!(matches!(
            matrix.feed_learn_event(ev),
            Ok(LearnCaptureOutcome::Collecting { .. })
        ));
    }
    matrix.disarm_learn();
    assert!(!matrix.is_learn_armed());

    let src = ControllerSource::Cc7Bit { channel: 0, cc: 71 };
    if let Ok(c1) = MappingBindingConfig::new("b1", "p1", src, TakeoverStrategy::InstantJump) {
        assert!(matrix.register_binding(c1, 0.5).is_ok());
    }
    if let Ok(c2) = MappingBindingConfig::new("b2", "p2", src, TakeoverStrategy::InstantJump) {
        let err = matrix.register_binding(c2, 0.5);
        assert!(matches!(err, Err(MidiLearnError::SourceConflict { .. })));
        if let Err(e) = err {
            let text = e.to_string();
            assert!(text.contains("冲突策略禁止重复绑定"));
        }
    }

    let mut decoder = MidiStreamDecoder::new();
    assert!(decoder.register_14bit_cc(0, 40).is_err());
    assert!(
        decoder
            .register_relative_cc(16, 1, RelativeEncoding::BinaryOffset)
            .is_err()
    );
    assert!(matches!(
        decoder.decode(RawMidiCcEvent {
            channel: 0,
            cc: 74,
            value: 64,
            timestamp_ms: 1,
        }),
        Ok(Some(DecodedControllerEvent::Absolute7Bit { .. }))
    ));

    let errors = [
        MidiLearnError::InvalidChannel(16),
        MidiLearnError::InvalidCcNumber(128),
        MidiLearnError::Invalid7BitValue(200),
        MidiLearnError::Invalid14BitValue(20000),
        MidiLearnError::Invalid14BitPair {
            msb_cc: 1,
            lsb_cc: 2,
        },
        MidiLearnError::InvalidRange {
            min_bps: 8000,
            max_bps: 2000,
        },
        MidiLearnError::InvalidCurveTension,
        MidiLearnError::InvalidTolerance,
        MidiLearnError::InvalidStepSize,
        MidiLearnError::InvalidParamId,
        MidiLearnError::InvalidParamValue,
        MidiLearnError::BindingAlreadyExists(String::from("b1")),
        MidiLearnError::BindingNotFound(String::from("missing")),
        MidiLearnError::LearnNotArmed,
    ];
    for e in errors {
        let msg = e.to_string();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)));
    }
}
