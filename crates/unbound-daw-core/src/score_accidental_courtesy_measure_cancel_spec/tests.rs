use super::*;

fn make_event(
    event_id: u64,
    measure_index: u32,
    tick_in_measure: u32,
    staff_index: u8,
    voice_index: u8,
    step: DiatonicStep,
    octave: i8,
    sounding_alter: AccidentalAlter,
    tie_role: TieRole,
    force_courtesy: bool,
) -> MeasureNoteEvent {
    let pitch = match PitchClassPos::new(step, octave) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "测试音高构造失败: {err}");
            PitchClassPos {
                step: DiatonicStep::C,
                octave: 4,
            }
        }
    };
    MeasureNoteEvent {
        event_id,
        measure_index,
        tick_in_measure,
        staff_index,
        voice_index,
        pitch,
        sounding_alter,
        tie_role,
        force_courtesy,
    }
}

fn c_major() -> KeySignature {
    match KeySignature::new(0) {
        Ok(k) => k,
        Err(err) => {
            assert!(false, "构造 C 大调失败: {err}");
            KeySignature { fifths: 0 }
        }
    }
}

#[test]
fn measure_local_scope_persists_within_measure_and_cancels_at_barline() {
    let events = vec![
        make_event(
            1,
            0,
            0,
            0,
            0,
            DiatonicStep::F,
            4,
            AccidentalAlter::Sharp,
            TieRole::None,
            false,
        ),
        make_event(
            2,
            0,
            480,
            0,
            0,
            DiatonicStep::F,
            4,
            AccidentalAlter::Sharp,
            TieRole::None,
            false,
        ),
        make_event(
            3,
            0,
            960,
            0,
            0,
            DiatonicStep::F,
            4,
            AccidentalAlter::Natural,
            TieRole::None,
            false,
        ),
        make_event(
            4,
            0,
            1200,
            0,
            0,
            DiatonicStep::G,
            4,
            AccidentalAlter::Sharp,
            TieRole::None,
            false,
        ),
        make_event(
            5,
            1,
            0,
            0,
            0,
            DiatonicStep::F,
            4,
            AccidentalAlter::Natural,
            TieRole::None,
            false,
        ),
        make_event(
            6,
            1,
            480,
            0,
            0,
            DiatonicStep::G,
            4,
            AccidentalAlter::Natural,
            TieRole::None,
            false,
        ),
    ];

    let report = match resolve_accidentals(c_major(), &[], &events, &AccidentalPolicy::default()) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "解析失败: {err}");
            return;
        }
    };

    assert_eq!(report.events[0].visibility, AccidentalVisibility::Explicit);
    assert_eq!(
        report.events[0].displayed_alter,
        Some(AccidentalAlter::Sharp)
    );
    assert_eq!(report.events[1].visibility, AccidentalVisibility::Hidden);
    assert_eq!(report.events[1].displayed_alter, None);
    assert_eq!(report.events[2].visibility, AccidentalVisibility::Explicit);
    assert_eq!(
        report.events[2].displayed_alter,
        Some(AccidentalAlter::Natural)
    );
    assert_eq!(report.events[3].visibility, AccidentalVisibility::Explicit);
    assert_eq!(report.events[4].visibility, AccidentalVisibility::Hidden);
    assert_eq!(
        report.events[5].visibility,
        AccidentalVisibility::CourtesyParenthesized
    );
    assert_eq!(
        report.events[5].reason,
        AccidentalReason::NextMeasureKeyRestoreCourtesy
    );
    assert_eq!(format_accidental_token(&report.events[5]), "(n)");
}

#[test]
fn cross_octave_courtesy_shown_in_parentheses_same_measure() {
    let events = vec![
        make_event(
            1,
            0,
            0,
            0,
            0,
            DiatonicStep::C,
            4,
            AccidentalAlter::Sharp,
            TieRole::None,
            false,
        ),
        make_event(
            2,
            0,
            480,
            0,
            0,
            DiatonicStep::C,
            5,
            AccidentalAlter::Natural,
            TieRole::None,
            false,
        ),
    ];

    let report = match resolve_accidentals(c_major(), &[], &events, &AccidentalPolicy::default()) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "解析失败: {err}");
            return;
        }
    };

    assert_eq!(report.events[0].visibility, AccidentalVisibility::Explicit);
    assert_eq!(
        report.events[1].visibility,
        AccidentalVisibility::CourtesyParenthesized
    );
    assert_eq!(
        report.events[1].reason,
        AccidentalReason::CrossOctaveCourtesy
    );
    assert!(report.events[1].parenthesized);
    assert_eq!(format_accidental_token(&report.events[1]), "(n)");
    assert_eq!(report.summary.cross_octave_courtesy_count, 1);
}

#[test]
fn next_measure_key_restore_courtesy_for_sharp_key_signature() {
    let g_major = match KeySignature::new(1) {
        Ok(k) => k,
        Err(err) => {
            assert!(false, "构造 G 大调失败: {err}");
            return;
        }
    };
    let events = vec![
        make_event(
            1,
            0,
            0,
            0,
            0,
            DiatonicStep::F,
            5,
            AccidentalAlter::Natural,
            TieRole::None,
            false,
        ),
        make_event(
            2,
            1,
            0,
            0,
            0,
            DiatonicStep::F,
            5,
            AccidentalAlter::Sharp,
            TieRole::None,
            false,
        ),
        make_event(
            3,
            2,
            0,
            0,
            0,
            DiatonicStep::F,
            5,
            AccidentalAlter::Sharp,
            TieRole::None,
            false,
        ),
    ];

    let report = match resolve_accidentals(g_major, &[], &events, &AccidentalPolicy::default()) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "解析失败: {err}");
            return;
        }
    };

    assert_eq!(
        report.events[0].displayed_alter,
        Some(AccidentalAlter::Natural)
    );
    assert_eq!(
        report.events[1].visibility,
        AccidentalVisibility::CourtesyParenthesized
    );
    assert_eq!(
        report.events[1].displayed_alter,
        Some(AccidentalAlter::Sharp)
    );
    assert_eq!(format_accidental_token(&report.events[1]), "(#)");
    assert_eq!(report.events[2].visibility, AccidentalVisibility::Hidden);
    assert_eq!(collect_courtesy_events(&report).len(), 1);
}

#[test]
fn barline_tie_hides_accidental_and_restates_after_release() {
    let events = vec![
        make_event(
            1,
            0,
            480,
            0,
            0,
            DiatonicStep::B,
            4,
            AccidentalAlter::Flat,
            TieRole::Start,
            false,
        ),
        make_event(
            2,
            1,
            0,
            0,
            0,
            DiatonicStep::B,
            4,
            AccidentalAlter::Flat,
            TieRole::End,
            false,
        ),
        make_event(
            3,
            1,
            480,
            0,
            0,
            DiatonicStep::B,
            4,
            AccidentalAlter::Flat,
            TieRole::None,
            false,
        ),
    ];

    let report = match resolve_accidentals(c_major(), &[], &events, &AccidentalPolicy::default()) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "解析失败: {err}");
            return;
        }
    };

    assert_eq!(report.events[0].visibility, AccidentalVisibility::Explicit);
    assert_eq!(report.events[1].visibility, AccidentalVisibility::Hidden);
    assert_eq!(
        report.events[1].reason,
        AccidentalReason::TieContinuationHidden
    );
    assert_eq!(report.events[2].visibility, AccidentalVisibility::Explicit);
    assert_eq!(
        report.events[2].reason,
        AccidentalReason::TiedMeasureReleaseRestatement
    );
    assert_eq!(report.summary.tie_hidden_count, 1);
    assert_eq!(report.summary.tie_release_restate_count, 1);
}

#[test]
fn voice_isolation_when_cross_voice_sharing_disabled() {
    let events = vec![
        make_event(
            1,
            0,
            0,
            0,
            0,
            DiatonicStep::E,
            4,
            AccidentalAlter::Flat,
            TieRole::None,
            false,
        ),
        make_event(
            2,
            0,
            240,
            0,
            1,
            DiatonicStep::E,
            4,
            AccidentalAlter::Flat,
            TieRole::None,
            false,
        ),
    ];

    let shared_report =
        match resolve_accidentals(c_major(), &[], &events, &AccidentalPolicy::default()) {
            Ok(r) => r,
            Err(err) => {
                assert!(false, "共享作用域解析失败: {err}");
                return;
            }
        };
    assert_eq!(
        shared_report.events[1].visibility,
        AccidentalVisibility::Hidden
    );

    let isolated_policy = AccidentalPolicy {
        cross_voice_scope_sharing: false,
        ..AccidentalPolicy::default()
    };
    let isolated_report = match resolve_accidentals(c_major(), &[], &events, &isolated_policy) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "独立声部解析失败: {err}");
            return;
        }
    };
    assert_eq!(
        isolated_report.events[1].visibility,
        AccidentalVisibility::Explicit
    );
}

#[test]
fn key_change_restatement_and_forced_courtesy() {
    let d_major = match KeySignature::new(2) {
        Ok(k) => k,
        Err(err) => {
            assert!(false, "构造 D 大调失败: {err}");
            return;
        }
    };
    let key_changes = vec![MeasureKeyChange {
        measure_index: 1,
        key: d_major,
    }];
    let events = vec![
        make_event(
            1,
            0,
            0,
            0,
            0,
            DiatonicStep::F,
            4,
            AccidentalAlter::Natural,
            TieRole::None,
            true,
        ),
        make_event(
            2,
            1,
            0,
            0,
            0,
            DiatonicStep::F,
            4,
            AccidentalAlter::Sharp,
            TieRole::None,
            false,
        ),
    ];

    let report = match resolve_accidentals(
        c_major(),
        &key_changes,
        &events,
        &AccidentalPolicy::default(),
    ) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "解析失败: {err}");
            return;
        }
    };

    assert_eq!(report.events[0].reason, AccidentalReason::ForcedCourtesy);
    assert_eq!(
        report.events[1].reason,
        AccidentalReason::KeyChangeRestatement
    );
    assert_eq!(format_accidental_token(&report.events[1]), "(#)");
    assert_eq!(filter_measure_events(&report, 1).len(), 1);
}

#[test]
fn validation_errors_are_simplified_chinese() {
    assert!(KeySignature::new(8).is_err());
    assert!(KeySignature::new(-8).is_err());
    assert!(AccidentalAlter::from_offset(3).is_err());
    assert!(PitchClassPos::new(DiatonicStep::C, 10).is_err());
    assert!(PitchClassPos::new(DiatonicStep::C, -1).is_ok());

    let empty_err = resolve_accidentals(c_major(), &[], &[], &AccidentalPolicy::default());
    assert!(empty_err.is_err());
    if let Err(err) = empty_err {
        assert!(err.to_string().contains("不能为空"));
    }

    let dup_events = vec![
        make_event(
            7,
            0,
            0,
            0,
            0,
            DiatonicStep::C,
            4,
            AccidentalAlter::Natural,
            TieRole::None,
            false,
        ),
        make_event(
            7,
            0,
            480,
            0,
            0,
            DiatonicStep::D,
            4,
            AccidentalAlter::Natural,
            TieRole::None,
            false,
        ),
    ];
    let dup_err = resolve_accidentals(c_major(), &[], &dup_events, &AccidentalPolicy::default());
    assert!(dup_err.is_err());
    if let Err(err) = dup_err {
        assert!(err.to_string().contains("重复"));
    }

    let unordered = vec![
        make_event(
            1,
            1,
            0,
            0,
            0,
            DiatonicStep::C,
            4,
            AccidentalAlter::Natural,
            TieRole::None,
            false,
        ),
        make_event(
            2,
            0,
            0,
            0,
            0,
            DiatonicStep::C,
            4,
            AccidentalAlter::Natural,
            TieRole::None,
            false,
        ),
    ];
    let order_err = resolve_accidentals(c_major(), &[], &unordered, &AccidentalPolicy::default());
    assert!(order_err.is_err());
    if let Err(err) = order_err {
        assert!(err.to_string().contains("顺序"));
    }

    let key_changes = vec![
        MeasureKeyChange {
            measure_index: 1,
            key: c_major(),
        },
        MeasureKeyChange {
            measure_index: 1,
            key: c_major(),
        },
    ];
    let valid_events = vec![make_event(
        1,
        0,
        0,
        0,
        0,
        DiatonicStep::C,
        4,
        AccidentalAlter::Natural,
        TieRole::None,
        false,
    )];
    let key_err = resolve_accidentals(
        c_major(),
        &key_changes,
        &valid_events,
        &AccidentalPolicy::default(),
    );
    assert!(key_err.is_err());
    if let Err(err) = key_err {
        assert!(err.to_string().contains("调号变更"));
    }
}

#[test]
fn key_signature_step_maps_and_midi_conversion() {
    let f_sharp_major = match KeySignature::new(6) {
        Ok(k) => k,
        Err(err) => {
            assert!(false, "构造升 F 大调失败: {err}");
            return;
        }
    };
    let map = f_sharp_major.to_step_map();
    assert_eq!(map.get(&DiatonicStep::F), Some(&AccidentalAlter::Sharp));
    assert_eq!(map.get(&DiatonicStep::E), Some(&AccidentalAlter::Sharp));
    assert_eq!(map.get(&DiatonicStep::B), Some(&AccidentalAlter::Natural));

    let c4 = match PitchClassPos::new(DiatonicStep::C, 4) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "构造 C4 失败: {err}");
            return;
        }
    };
    assert_eq!(c4.midi_note(AccidentalAlter::Natural), Ok(60));
    assert_eq!(c4.midi_note(AccidentalAlter::Sharp), Ok(61));
    assert_eq!(c4.midi_note(AccidentalAlter::Flat), Ok(59));
    assert_eq!(c4.midi_note(AccidentalAlter::DoubleSharp), Ok(62));
    assert_eq!(c4.midi_note(AccidentalAlter::DoubleFlat), Ok(58));
}
