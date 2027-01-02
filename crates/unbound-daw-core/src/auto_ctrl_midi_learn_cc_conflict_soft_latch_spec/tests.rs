use super::*;

#[test]
fn midi_source_key_validates_port_channel_and_control_numbers() {
    assert_eq!(
        MidiSourceKey::new("   ", 0, MidiMessageKind::ControlChange { controller: 1 }),
        Err(MidiLearnError::EmptyPortName)
    );
    assert_eq!(
        MidiSourceKey::new(
            "PortA",
            16,
            MidiMessageKind::ControlChange { controller: 1 }
        ),
        Err(MidiLearnError::InvalidChannel(16))
    );
    assert_eq!(
        MidiSourceKey::new(
            "PortA",
            0,
            MidiMessageKind::ControlChange { controller: 128 }
        ),
        Err(MidiLearnError::InvalidControlNumber(128))
    );
    assert_eq!(
        MidiSourceKey::new("PortA", 0, MidiMessageKind::NoteOnOff { note: 200 }),
        Err(MidiLearnError::InvalidControlNumber(200))
    );
    assert!(MidiSourceKey::new("PortA", 15, MidiMessageKind::PitchBend).is_ok());
}

#[test]
fn midi_event_normalizes_cc_note_and_pitch_bend_values() {
    let cc = MidiMessageKind::ControlChange { controller: 74 };
    let bend = MidiMessageKind::PitchBend;
    let ev_cc = MidiEvent {
        timestamp_ms: 10,
        raw_value: 127,
        is_release: false,
    };
    assert_eq!(ev_cc.normalized_value(cc), Ok(1.0));
    let ev_bad_cc = MidiEvent {
        timestamp_ms: 10,
        raw_value: 128,
        is_release: false,
    };
    assert_eq!(
        ev_bad_cc.normalized_value(cc),
        Err(MidiLearnError::InvalidRawValue {
            value: 128,
            max: 127
        })
    );
    let ev_bend = MidiEvent {
        timestamp_ms: 10,
        raw_value: 16383,
        is_release: false,
    };
    assert_eq!(ev_bend.normalized_value(bend), Ok(1.0));
}

#[test]
fn learn_session_filters_debounce_jitter_and_captures_after_confirm_hits() {
    let source = match MidiSourceKey::new(
        "Ctrl1",
        0,
        MidiMessageKind::ControlChange { controller: 10 },
    ) {
        Ok(key) => key,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let mut session = match MidiLearnSession::new(50, 2) {
        Ok(item) => item,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(
        session.ingest(
            source.clone(),
            MidiEvent {
                timestamp_ms: 0,
                raw_value: 64,
                is_release: false,
            }
        ),
        Err(MidiLearnError::SessionNotActive)
    );
    session.arm();
    assert_eq!(session.state(), LearnSessionState::Armed);
    let first = session.ingest(
        source.clone(),
        MidiEvent {
            timestamp_ms: 100,
            raw_value: 50,
            is_release: false,
        },
    );
    assert_eq!(first, Ok(None));
    let jitter = session.ingest(
        source.clone(),
        MidiEvent {
            timestamp_ms: 120,
            raw_value: 51,
            is_release: false,
        },
    );
    assert_eq!(jitter, Ok(None));
    assert_eq!(
        session
            .pending_candidates()
            .get(&source)
            .map(|c| c.hit_count),
        Some(1)
    );
    let confirmed = session.ingest(
        source.clone(),
        MidiEvent {
            timestamp_ms: 160,
            raw_value: 60,
            is_release: false,
        },
    );
    assert_eq!(confirmed, Ok(Some(source.clone())));
    assert_eq!(session.state(), LearnSessionState::Captured);
    assert_eq!(session.captured(), Some(&source));
}

#[test]
fn conflict_policies_arbitrate_replace_coexist_macro_and_reject() {
    let source = match MidiSourceKey::new(
        "KeyLab",
        1,
        MidiMessageKind::ControlChange { controller: 21 },
    ) {
        Ok(key) => key,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let t1 = match TargetMapping::new_continuous(
        "filter.cutoff",
        200.0,
        2000.0,
        false,
        MappingCurve::Linear,
    ) {
        Ok(item) => item,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let t2 = match TargetMapping::new_continuous(
        "filter.res",
        0.0,
        1.0,
        true,
        MappingCurve::Logarithmic { base: 10.0 },
    ) {
        Ok(item) => item,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let mut registry = MidiBindingRegistry::new();
    assert_eq!(
        registry.bind_with_policy(source.clone(), t1.clone(), ConflictPolicy::Reject),
        Ok(ConflictResolution::CreatedNew)
    );
    assert_eq!(
        registry.detect_conflicts(&source),
        vec!["filter.cutoff".to_string()]
    );
    assert_eq!(
        registry.bind_with_policy(source.clone(), t2.clone(), ConflictPolicy::Reject),
        Err(MidiLearnError::ConflictRejected { binding_count: 1 })
    );
    assert_eq!(
        registry.bind_with_policy(source.clone(), t2.clone(), ConflictPolicy::CoexistMacro),
        Ok(ConflictResolution::MergedIntoMacro { total_targets: 2 })
    );
    assert_eq!(
        registry.bind_with_policy(source.clone(), t2.clone(), ConflictPolicy::CoexistMacro),
        Err(MidiLearnError::DuplicateMacroTarget)
    );
    let results = match registry.process_event(
        &source,
        MidiEvent {
            timestamp_ms: 200,
            raw_value: 127,
            is_release: false,
        },
    ) {
        Ok(map) => map,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(results.get("filter.cutoff"), Some(&2000.0));
    assert_eq!(results.get("filter.res"), Some(&0.0));
    let t3 = match TargetMapping::new_continuous("gain", 0.0, 1.0, false, MappingCurve::Linear) {
        Ok(item) => item,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(
        registry.bind_with_policy(source.clone(), t3, ConflictPolicy::Replace),
        Ok(ConflictResolution::ReplacedExisting {
            removed_targets: vec!["filter.cutoff".to_string(), "filter.res".to_string()]
        })
    );
    assert_eq!(registry.total_target_count(), 1);
}

#[test]
fn mapping_curves_and_inversion_clip_to_target_bounds() {
    let linear_inv =
        match TargetMapping::new_continuous("pan", -1.0, 1.0, true, MappingCurve::Linear) {
            Ok(item) => item,
            Err(err) => {
                assert!(false, "{err}");
                return;
            }
        };
    assert!((linear_inv.evaluate_continuous(-0.5) - 1.0).abs() < 1e-9);
    assert!((linear_inv.evaluate_continuous(1.5) - (-1.0)).abs() < 1e-9);
    let log_curve = match TargetMapping::new_continuous(
        "drive",
        0.0,
        10.0,
        false,
        MappingCurve::Logarithmic { base: 10.0 },
    ) {
        Ok(item) => item,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let mid = log_curve.evaluate_continuous(0.5);
    assert!(mid > 2.0 && mid < 3.0);
    assert_eq!(
        MappingCurve::Logarithmic { base: 1.0 }.validate(),
        Err(MidiLearnError::InvalidLogCurveBias)
    );
}

#[test]
fn switch_modes_support_momentary_toggle_and_soft_latch_inversion() {
    let mut momentary =
        match TargetMapping::new_switch("mute", 0.0, 1.0, false, SwitchMode::Momentary, 0.5) {
            Ok(item) => item,
            Err(err) => {
                assert!(false, "{err}");
                return;
            }
        };
    assert!(momentary.evaluate_switch(0.8, false));
    assert!(!momentary.evaluate_switch(0.8, true));

    let mut toggle =
        match TargetMapping::new_switch("solo", 0.0, 1.0, false, SwitchMode::Toggle, 0.5) {
            Ok(item) => item,
            Err(err) => {
                assert!(false, "{err}");
                return;
            }
        };
    assert!(toggle.evaluate_switch(1.0, false));
    assert!(toggle.evaluate_switch(1.0, false));
    assert!(toggle.evaluate_switch(0.0, true));
    assert!(!toggle.evaluate_switch(1.0, false));

    let mut soft_latch =
        match TargetMapping::new_switch("bypass", 0.0, 1.0, true, SwitchMode::SoftLatch, 0.6) {
            Ok(item) => item,
            Err(err) => {
                assert!(false, "{err}");
                return;
            }
        };
    assert!(!soft_latch.latch_state());
    assert!(soft_latch.evaluate_switch(0.9, false));
    assert!(!soft_latch.latch_state());
    assert!(!soft_latch.evaluate_switch(0.2, true));
    assert!(soft_latch.latch_state());
    assert!(!soft_latch.evaluate_switch(0.9, false));
    assert!(soft_latch.evaluate_switch(0.1, true));
    assert!(!soft_latch.latch_state());
}

#[test]
fn error_display_messages_are_simplified_chinese() {
    let errors = [
        MidiLearnError::EmptyPortName,
        MidiLearnError::InvalidChannel(20),
        MidiLearnError::InvalidControlNumber(129),
        MidiLearnError::InvalidRawValue {
            value: 200,
            max: 127,
        },
        MidiLearnError::InvalidDebounceMs(0),
        MidiLearnError::InvalidConfirmHits(0),
        MidiLearnError::SessionNotActive,
        MidiLearnError::EmptyTargetId,
        MidiLearnError::InvalidRange {
            min_bits: 10.0_f64.to_bits(),
            max_bits: 2.0_f64.to_bits(),
        },
        MidiLearnError::NonFiniteValue,
        MidiLearnError::InvalidLogCurveBias,
        MidiLearnError::InvalidSoftLatchThreshold,
        MidiLearnError::ConflictRejected { binding_count: 2 },
        MidiLearnError::DuplicateMacroTarget,
        MidiLearnError::MacroSlotEmpty,
        MidiLearnError::TargetNotFound,
    ];
    for err in errors {
        let msg = err.to_string();
        assert!(
            msg.chars()
                .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch))
        );
    }
}

#[test]
fn remove_target_cleans_up_empty_macro_slot() {
    let source = match MidiSourceKey::new("Pad", 2, MidiMessageKind::NoteOnOff { note: 36 }) {
        Ok(key) => key,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let t1 = match TargetMapping::new_switch("trig.a", 0.0, 1.0, false, SwitchMode::Momentary, 0.5)
    {
        Ok(item) => item,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let mut registry = MidiBindingRegistry::new();
    assert!(
        registry
            .bind_with_policy(source.clone(), t1, ConflictPolicy::Reject)
            .is_ok()
    );
    assert_eq!(
        registry.remove_target(&source, "missing"),
        Err(MidiLearnError::TargetNotFound)
    );
    assert_eq!(registry.remove_target(&source, "trig.a"), Ok(()));
    assert_eq!(registry.binding_count(), 0);
    assert_eq!(
        registry.remove_target(&source, "trig.a"),
        Err(MidiLearnError::MacroSlotEmpty)
    );
}
