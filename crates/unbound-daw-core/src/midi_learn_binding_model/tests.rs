use super::{
    BankId, BindingId, ControlBinding, LearnSessionState, MAX_BINDINGS_PER_BANK,
    MIDI_LEARN_BINDING_SCHEMA_VERSION, MidiLearnError, MidiLearnProfile, MidiMessageKind,
    MidiSignalKey, ResponseCurve, TakeoverMode,
};

fn sample_signal(channel: u8, controller: u8) -> MidiSignalKey {
    MidiSignalKey {
        port_slot: 0,
        channel,
        kind: MidiMessageKind::ControlChange {
            controller,
            high_res_pair: Some(controller.saturating_add(32)),
        },
    }
}

fn sample_binding(id: u32, bank_id: u16, signal: MidiSignalKey, path: &str) -> ControlBinding {
    ControlBinding {
        id: BindingId(id),
        bank_id: BankId(bank_id),
        signal,
        target_param_path: String::from(path),
        target_label_zh: String::from("主推子"),
        min_permille: 0,
        max_permille: 1_000,
        curve: ResponseCurve::Linear,
        takeover: TakeoverMode::Pickup {
            deadzone_permille: 15,
        },
        invert: false,
        feedback_enabled: true,
    }
}

#[test]
fn new_profile_initializes_schema_and_default_bank() {
    let profile = MidiLearnProfile::new("混音台模板");
    assert_eq!(profile.schema_version, MIDI_LEARN_BINDING_SCHEMA_VERSION);
    assert_eq!(profile.active_bank, BankId(0));
    assert!(profile.banks.contains_key(&BankId(0)));
    assert!(profile.bindings.is_empty());
    assert_eq!(profile.learn_state, LearnSessionState::Idle);
}

#[test]
fn arm_ingest_capture_and_cancel_flow() -> Result<(), MidiLearnError> {
    let mut profile = MidiLearnProfile::new("测试配置");
    let sig = sample_signal(0, 7);

    profile.arm_learn(BankId(0), 1_234)?;
    assert_eq!(
        profile.learn_state,
        LearnSessionState::Armed {
            bank_id: BankId(0),
            awaiting_since_ms: 1_234,
        }
    );

    let state = profile.ingest_signal(sig)?;
    assert_eq!(
        state,
        LearnSessionState::Captured {
            bank_id: BankId(0),
            candidate: sig,
        }
    );

    profile.cancel_learn();
    assert_eq!(profile.learn_state, LearnSessionState::Idle);
    assert_eq!(
        profile.ingest_signal(sig),
        Err(MidiLearnError::InvalidLearnState)
    );
    Ok(())
}

#[test]
fn ingest_detects_invalid_channel_and_conflict() -> Result<(), MidiLearnError> {
    let mut profile = MidiLearnProfile::new("冲突测试");
    let sig = sample_signal(2, 10);
    profile.commit_binding(sample_binding(1, 0, sig, "mixer.ch1.gain"), false)?;

    profile.arm_learn(BankId(0), 500)?;
    assert_eq!(
        profile.ingest_signal(sample_signal(16, 10)),
        Err(MidiLearnError::InvalidChannel(16))
    );

    let conflict_state = profile.ingest_signal(sig)?;
    assert_eq!(
        conflict_state,
        LearnSessionState::ConflictPending {
            existing: BindingId(1),
            candidate: sig,
        }
    );
    Ok(())
}

#[test]
fn commit_binding_handles_conflict_and_replacement() -> Result<(), MidiLearnError> {
    let mut profile = MidiLearnProfile::new("替换测试");
    let sig = sample_signal(1, 21);
    assert_eq!(
        profile.commit_binding(sample_binding(1, 0, sig, "mixer.ch1.pan"), false)?,
        None
    );

    let err = profile.commit_binding(sample_binding(2, 0, sig, "mixer.ch2.pan"), false);
    assert!(matches!(err, Err(MidiLearnError::SignalConflict(_))));

    let replaced = profile.commit_binding(sample_binding(2, 0, sig, "mixer.ch2.pan"), true)?;
    assert_eq!(replaced, Some(BindingId(1)));
    assert!(!profile.bindings.contains_key(&BindingId(1)));
    assert!(profile.bindings.contains_key(&BindingId(2)));
    assert!(profile.find_conflicts(BankId(0), sig).is_some());
    Ok(())
}

#[test]
fn commit_binding_validates_bank_range_and_limit() -> Result<(), MidiLearnError> {
    let mut profile = MidiLearnProfile::new("边界测试");
    let sig = sample_signal(0, 1);

    assert_eq!(
        profile.commit_binding(sample_binding(1, 9, sig, "a"), false),
        Err(MidiLearnError::UnknownBank(BankId(9)))
    );

    let mut bad_range = sample_binding(1, 0, sig, "a");
    bad_range.min_permille = 800;
    bad_range.max_permille = 200;
    assert_eq!(
        profile.commit_binding(bad_range, false),
        Err(MidiLearnError::InvalidRange { min: 800, max: 200 })
    );

    for idx in 0..MAX_BINDINGS_PER_BANK {
        let unique_sig = MidiSignalKey {
            port_slot: (idx / 128) as u8,
            channel: 0,
            kind: MidiMessageKind::Nrpn14Bit { param: idx as u16 },
        };
        profile.commit_binding(
            sample_binding(idx as u32 + 1, 0, unique_sig, "param"),
            false,
        )?;
    }
    let overflow_sig = MidiSignalKey {
        port_slot: 3,
        channel: 0,
        kind: MidiMessageKind::PitchBend14Bit,
    };
    assert_eq!(
        profile.commit_binding(sample_binding(9_999, 0, overflow_sig, "overflow"), false),
        Err(MidiLearnError::BindingLimitExceeded)
    );
    Ok(())
}

#[test]
fn remove_binding_and_switch_bank() -> Result<(), MidiLearnError> {
    let mut profile = MidiLearnProfile::new("切换测试");
    profile.banks.insert(BankId(1), String::from("效果器 Bank"));

    let sig = sample_signal(0, 74);
    profile.commit_binding(sample_binding(7, 0, sig, "fx.cutoff"), false)?;
    profile.arm_learn(BankId(0), 10)?;
    profile.ingest_signal(sig)?;

    let removed = profile.remove_binding(BindingId(7))?;
    assert_eq!(removed.id, BindingId(7));
    assert_eq!(profile.learn_state, LearnSessionState::Idle);
    assert_eq!(
        profile.remove_binding(BindingId(7)),
        Err(MidiLearnError::UnknownBinding(BindingId(7)))
    );

    profile.switch_bank(BankId(1))?;
    assert_eq!(profile.active_bank, BankId(1));
    assert_eq!(
        profile.switch_bank(BankId(2)),
        Err(MidiLearnError::UnknownBank(BankId(2)))
    );
    Ok(())
}

#[test]
fn evaluate_curve_is_monotonic_and_respects_invert() {
    let curves = [
        ResponseCurve::Linear,
        ResponseCurve::Exponential { millishape: 500 },
        ResponseCurve::Exponential { millishape: -500 },
        ResponseCurve::Logarithmic { millishape: 600 },
        ResponseCurve::Logarithmic { millishape: -600 },
        ResponseCurve::Stepped { steps: 5 },
    ];

    for curve in curves {
        assert_eq!(MidiLearnProfile::evaluate_curve(0, curve, false), 0);
        assert_eq!(MidiLearnProfile::evaluate_curve(16_383, curve, false), 1_000);
        assert_eq!(MidiLearnProfile::evaluate_curve(0, curve, true), 1_000);
        assert_eq!(MidiLearnProfile::evaluate_curve(16_383, curve, true), 0);

        let mut prev_normal = MidiLearnProfile::evaluate_curve(0, curve, false);
        let mut prev_invert = MidiLearnProfile::evaluate_curve(0, curve, true);
        for raw in 1..=16_383_u16 {
            let cur_normal = MidiLearnProfile::evaluate_curve(raw, curve, false);
            let cur_invert = MidiLearnProfile::evaluate_curve(raw, curve, true);
            assert!(cur_normal >= prev_normal);
            assert!(cur_invert <= prev_invert);
            prev_normal = cur_normal;
            prev_invert = cur_invert;
        }
    }
}

#[test]
fn deterministic_json_is_byte_identical_across_calls() -> Result<(), MidiLearnError> {
    let mut profile = MidiLearnProfile::new("确定性序列化");
    profile.banks.insert(BankId(2), String::from("扩展 Bank"));
    let signals = [
        MidiSignalKey {
            port_slot: 0,
            channel: 0,
            kind: MidiMessageKind::NoteToggle { note: 36 },
        },
        MidiSignalKey {
            port_slot: 0,
            channel: 1,
            kind: MidiMessageKind::NoteMomentary { note: 38 },
        },
        MidiSignalKey {
            port_slot: 0,
            channel: 2,
            kind: MidiMessageKind::PitchBend14Bit,
        },
        MidiSignalKey {
            port_slot: 0,
            channel: 3,
            kind: MidiMessageKind::Nrpn14Bit { param: 128 },
        },
        MidiSignalKey {
            port_slot: 0,
            channel: 4,
            kind: MidiMessageKind::RelativeEncoderTwosComplement { controller: 16 },
        },
    ];
    for (idx, sig) in signals.into_iter().rev().enumerate() {
        profile.commit_binding(
            sample_binding((signals.len() - idx) as u32, 0, sig, "target"),
            false,
        )?;
    }

    let first = profile.to_deterministic_json()?;
    let second = profile.to_deterministic_json()?;
    assert_eq!(first, second);
    Ok(())
}
