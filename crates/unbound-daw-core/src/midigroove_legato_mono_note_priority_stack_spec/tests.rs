use super::*;

#[test]
fn last_note_priority_stack_push_and_unwind() {
    let config = MonoLegatoConfig {
        priority: NotePriorityMode::LastNote,
        retrigger: RetriggerMode::Legato,
        portamento_mode: PortamentoMode::LegatoOnly,
        ..MonoLegatoConfig::default_spec()
    };
    let mut state = match MonoNoteStackState::new(config) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "初始化失败：{}", err);
            return;
        }
    };

    let d1 = state.note_on(60, 100, 0, 0);
    assert_eq!(
        d1.ok().and_then(|d| d.active_note).map(|n| n.pitch),
        Some(60)
    );
    let d2 = state.note_on(64, 90, 0, 120);
    assert_eq!(
        d2.ok().and_then(|d| d.active_note).map(|n| n.pitch),
        Some(64)
    );
    let d3 = state.note_on(67, 80, 0, 240);
    assert_eq!(
        d3.ok().and_then(|d| d.active_note).map(|n| n.pitch),
        Some(67)
    );

    let r1 = state.note_off(67, 0, 360);
    assert_eq!(
        r1.ok().and_then(|d| d.active_note).map(|n| n.pitch),
        Some(64)
    );
    let r2 = state.note_off(60, 0, 480);
    assert_eq!(
        r2.ok().and_then(|d| d.active_note).map(|n| n.pitch),
        Some(64)
    );
    let r3 = state.note_off(64, 0, 600);
    assert_eq!(
        r3.ok().map(|d| d.envelope_action),
        Some(EnvelopeAction::Release)
    );
    assert!(!state.is_gate_open());
}

#[test]
fn low_note_priority_keeps_lowest_held_pitch() {
    let config = MonoLegatoConfig {
        priority: NotePriorityMode::LowNote,
        portamento_mode: PortamentoMode::Off,
        ..MonoLegatoConfig::default_spec()
    };
    let mut state = match MonoNoteStackState::new(config) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "初始化失败：{}", err);
            return;
        }
    };

    assert!(state.note_on(64, 100, 0, 0).is_ok());
    let d2 = state.note_on(67, 90, 0, 100);
    assert_eq!(
        d2.ok().and_then(|d| d.active_note).map(|n| n.pitch),
        Some(64)
    );
    let d3 = state.note_on(60, 85, 0, 200);
    assert_eq!(
        d3.ok().and_then(|d| d.active_note).map(|n| n.pitch),
        Some(60)
    );
    let r1 = state.note_off(60, 0, 300);
    assert_eq!(
        r1.ok().and_then(|d| d.active_note).map(|n| n.pitch),
        Some(64)
    );
    assert_eq!(state.held_pitches(), vec![64, 67]);
}

#[test]
fn high_note_priority_keeps_highest_held_pitch() {
    let config = MonoLegatoConfig {
        priority: NotePriorityMode::HighNote,
        portamento_mode: PortamentoMode::Off,
        ..MonoLegatoConfig::default_spec()
    };
    let mut state = match MonoNoteStackState::new(config) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "初始化失败：{}", err);
            return;
        }
    };

    assert!(state.note_on(60, 100, 0, 0).is_ok());
    let d2 = state.note_on(67, 95, 0, 100);
    assert_eq!(
        d2.ok().and_then(|d| d.active_note).map(|n| n.pitch),
        Some(67)
    );
    let d3 = state.note_on(64, 90, 0, 200);
    assert_eq!(
        d3.ok().and_then(|d| d.active_note).map(|n| n.pitch),
        Some(67)
    );
    let r1 = state.note_off(67, 0, 300);
    assert_eq!(
        r1.ok().and_then(|d| d.active_note).map(|n| n.pitch),
        Some(64)
    );
}

#[test]
fn retrigger_mode_legato_vs_always_retrigger() {
    let legato_cfg = MonoLegatoConfig {
        retrigger: RetriggerMode::Legato,
        velocity_inherit_on_legato: true,
        ..MonoLegatoConfig::default_spec()
    };
    let mut legato = match MonoNoteStackState::new(legato_cfg) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "初始化失败：{}", err);
            return;
        }
    };
    let a = legato.note_on(60, 110, 0, 0);
    assert_eq!(
        a.ok().map(|d| d.envelope_action),
        Some(EnvelopeAction::TriggerAttack)
    );
    let b = legato.note_on(64, 50, 0, 120);
    let b_ok = b.ok();
    assert_eq!(
        b_ok.map(|d| d.envelope_action),
        Some(EnvelopeAction::LegatoHold)
    );
    assert_eq!(b_ok.and_then(|d| d.output_velocity), Some(110));

    let always_cfg = MonoLegatoConfig {
        retrigger: RetriggerMode::AlwaysRetrigger,
        velocity_inherit_on_legato: false,
        ..MonoLegatoConfig::default_spec()
    };
    let mut always = match MonoNoteStackState::new(always_cfg) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "初始化失败：{}", err);
            return;
        }
    };
    assert!(always.note_on(60, 110, 0, 0).is_ok());
    let c = always.note_on(64, 50, 0, 120);
    let c_ok = c.ok();
    assert_eq!(
        c_ok.map(|d| d.envelope_action),
        Some(EnvelopeAction::TriggerAttack)
    );
    assert_eq!(c_ok.map(|d| d.retriggered), Some(true));
    assert_eq!(c_ok.and_then(|d| d.output_velocity), Some(50));
}

#[test]
fn portamento_legato_only_vs_always_and_linear_interpolation() {
    let legato_cfg = MonoLegatoConfig {
        portamento_mode: PortamentoMode::LegatoOnly,
        portamento_curve: PortamentoCurve::Linear,
        glide_ticks: 200,
        ..MonoLegatoConfig::default_spec()
    };
    let mut state = match MonoNoteStackState::new(legato_cfg) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "初始化失败：{}", err);
            return;
        }
    };
    assert!(state.note_on(60, 100, 0, 0).is_ok());
    assert!(state.note_off(60, 0, 100).is_ok());
    let detached = state.note_on(72, 100, 0, 200);
    assert_eq!(detached.ok().and_then(|d| d.glide), None);

    let overlap = state.note_on(60, 100, 0, 300);
    let glide = overlap.ok().and_then(|d| d.glide);
    assert!(glide.is_some());
    if let Some(seg) = glide {
        assert_eq!(seg.sample_cents(300), Ok(7200));
        assert_eq!(seg.sample_cents(400), Ok(6600));
        assert_eq!(seg.sample_cents(500), Ok(6000));
    }

    let always_cfg = MonoLegatoConfig {
        portamento_mode: PortamentoMode::Always,
        portamento_curve: PortamentoCurve::ConstantRate,
        rate_ticks_per_semitone: 50,
        ..MonoLegatoConfig::default_spec()
    };
    let mut always = match MonoNoteStackState::new(always_cfg) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "初始化失败：{}", err);
            return;
        }
    };
    assert!(always.note_on(60, 100, 0, 0).is_ok());
    assert!(always.note_off(60, 0, 100).is_ok());
    let second = always.note_on(64, 100, 0, 200);
    let seg = second.ok().and_then(|d| d.glide);
    assert_eq!(seg.map(|s| s.duration_ticks()), Some(200));
}

#[test]
fn velocity_zero_acts_as_note_off_and_errors_are_chinese() {
    let mut state = match MonoNoteStackState::new(MonoLegatoConfig::default_spec()) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "初始化失败：{}", err);
            return;
        }
    };
    assert!(state.note_on(60, 100, 0, 0).is_ok());
    let off = state.note_on(60, 0, 0, 120);
    assert_eq!(
        off.ok().map(|d| d.envelope_action),
        Some(EnvelopeAction::Release)
    );
    assert!(!state.is_gate_open());

    let bad_pitch = state.note_on(128, 100, 0, 200);
    assert_eq!(bad_pitch, Err(MonoSpecError::InvalidPitch { pitch: 128 }));
    if let Err(err) = bad_pitch {
        assert!(err.to_string().contains("音高"));
    }

    let regress = state.note_on(60, 100, 0, 50);
    assert_eq!(
        regress,
        Err(MonoSpecError::TimestampRegression {
            previous_tick: 120,
            current_tick: 50,
        })
    );
}

#[test]
fn sequence_report_and_channel_filter_and_integrity_audit() {
    let config = MonoLegatoConfig {
        channel_filter: Some(2),
        portamento_mode: PortamentoMode::LegatoOnly,
        glide_ticks: 100,
        ..MonoLegatoConfig::default_spec()
    };
    let events = [
        MonoInputEvent::NoteOn {
            tick: 0,
            pitch: 60,
            velocity: 100,
            channel: 1,
        },
        MonoInputEvent::NoteOn {
            tick: 10,
            pitch: 62,
            velocity: 90,
            channel: 2,
        },
        MonoInputEvent::NoteOn {
            tick: 20,
            pitch: 67,
            velocity: 95,
            channel: 2,
        },
        MonoInputEvent::NoteOff {
            tick: 30,
            pitch: 67,
            channel: 2,
        },
        MonoInputEvent::AllNotesOff { tick: 40 },
    ];
    let report = match evaluate_sequence(config, &events) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "序列求值失败：{}", err);
            return;
        }
    };
    assert_eq!(report.attack_count, 1);
    assert_eq!(report.legato_hold_count, 2);
    assert_eq!(report.release_count, 1);
    assert_eq!(report.glide_count, 2);
    assert_eq!(report.final_active_pitch, None);
    assert!(!report.final_gate_open);

    let mut state = match MonoNoteStackState::new(config) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "初始化失败：{}", err);
            return;
        }
    };
    assert!(state.note_on(60, 100, 2, 0).is_ok());
    assert!(audit_stack_integrity(&state).is_ok());
    assert_eq!(state.audit_range_count(0, 10), Ok(1));
    assert_eq!(
        state.audit_range_count(20, 10),
        Err(MonoSpecError::InvalidQueryRange {
            start_tick: 20,
            end_tick: 10,
        })
    );
}
