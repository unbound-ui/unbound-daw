use super::{
    ChordMappingRule, ChordQuality, ChordRangeSpec, ChordTriggerConfig, ChordTriggerEngine,
    ChordTriggerError, DuplicatePolicy, EmittedMidiEvent, InversionMode, OutOfRangePolicy,
    RetriggerMode, ScaleSnapMode, TriggeredNote, VoiceRole, apply_inversion, apply_range_policy,
    deduplicate_triggered_notes, snap_note_to_scale,
};

#[test]
fn major7_and_inversions_produce_expected_pitches() {
    let base = vec![60_i16, 64, 67, 71];
    assert_eq!(
        apply_inversion(&base, 0, InversionMode::Closed),
        Ok(vec![60, 64, 67, 71])
    );
    assert_eq!(
        apply_inversion(&base, 1, InversionMode::Closed),
        Ok(vec![64, 67, 71, 72])
    );
    assert_eq!(
        apply_inversion(&base, 2, InversionMode::Closed),
        Ok(vec![67, 71, 72, 76])
    );
    assert_eq!(
        apply_inversion(&base, 0, InversionMode::Drop2),
        Ok(vec![55, 60, 64, 71])
    );
    assert_eq!(
        apply_inversion(&base, 0, InversionMode::Drop3),
        Ok(vec![52, 60, 67, 71])
    );
    assert_eq!(
        apply_inversion(&base, 1, InversionMode::FixedBass),
        Ok(vec![60, 67, 71, 76])
    );
    assert_eq!(
        apply_inversion(&base, 0, InversionMode::OpenSpread),
        Ok(vec![60, 67, 76, 83])
    );
}

#[test]
fn range_policies_clamp_fold_drop_and_reject() {
    let range_clamp = ChordRangeSpec {
        low_note: 48,
        high_note: 72,
        policy: OutOfRangePolicy::ClampToRange,
    };
    assert_eq!(apply_range_policy(80, range_clamp), Ok(Some((72, true))));
    assert_eq!(apply_range_policy(40, range_clamp), Ok(Some((48, true))));

    let range_fold = ChordRangeSpec {
        low_note: 48,
        high_note: 72,
        policy: OutOfRangePolicy::FoldByOctave,
    };
    assert_eq!(apply_range_policy(84, range_fold), Ok(Some((72, true))));
    assert_eq!(apply_range_policy(36, range_fold), Ok(Some((48, true))));

    let range_drop = ChordRangeSpec {
        low_note: 48,
        high_note: 72,
        policy: OutOfRangePolicy::DropNote,
    };
    assert_eq!(apply_range_policy(84, range_drop), Ok(None));

    let range_reject = ChordRangeSpec {
        low_note: 48,
        high_note: 72,
        policy: OutOfRangePolicy::RejectError,
    };
    assert_eq!(
        apply_range_policy(84, range_reject),
        Err(ChordTriggerError::PitchOutOfMidiRange { raw_note: 84 })
    );
}

#[test]
fn scale_snap_aligns_non_diatonic_notes() {
    let c_major_mask: u16 = 0b1010_1011_0101;
    assert_eq!(
        snap_note_to_scale(60, c_major_mask, ScaleSnapMode::Nearest),
        Ok((60, false))
    );
    assert_eq!(
        snap_note_to_scale(61, c_major_mask, ScaleSnapMode::Up),
        Ok((62, true))
    );
    assert_eq!(
        snap_note_to_scale(61, c_major_mask, ScaleSnapMode::Down),
        Ok((60, true))
    );
    assert_eq!(
        snap_note_to_scale(61, c_major_mask, ScaleSnapMode::Nearest),
        Ok((60, true))
    );
    assert_eq!(
        snap_note_to_scale(61, 0, ScaleSnapMode::Nearest),
        Err(ChordTriggerError::EmptyScaleMask)
    );
}

#[test]
fn duplicate_note_policies_work_deterministically() {
    let raw = vec![
        TriggeredNote {
            note: 60,
            velocity: 70,
            channel: 0,
            source_trigger_key: 60,
            voice_role: VoiceRole::Root,
        },
        TriggeredNote {
            note: 60,
            velocity: 110,
            channel: 0,
            source_trigger_key: 60,
            voice_role: VoiceRole::ChordTone,
        },
        TriggeredNote {
            note: 64,
            velocity: 90,
            channel: 0,
            source_trigger_key: 60,
            voice_role: VoiceRole::ChordTone,
        },
    ];

    let (kept_first, c1) =
        match deduplicate_triggered_notes(raw.clone(), DuplicatePolicy::KeepFirst) {
            Ok(v) => v,
            Err(err) => {
                assert!(false, "{err}");
                return;
            }
        };
    assert_eq!(c1, 1);
    assert_eq!(kept_first.len(), 2);
    assert_eq!(kept_first[0].velocity, 70);

    let (kept_high, c2) =
        match deduplicate_triggered_notes(raw.clone(), DuplicatePolicy::KeepHighestVelocity) {
            Ok(v) => v,
            Err(err) => {
                assert!(false, "{err}");
                return;
            }
        };
    assert_eq!(c2, 1);
    assert_eq!(kept_high[0].velocity, 110);

    let (kept_low, c3) =
        match deduplicate_triggered_notes(raw.clone(), DuplicatePolicy::KeepLowestVelocity) {
            Ok(v) => v,
            Err(err) => {
                assert!(false, "{err}");
                return;
            }
        };
    assert_eq!(c3, 1);
    assert_eq!(kept_low[0].velocity, 70);

    assert_eq!(
        deduplicate_triggered_notes(raw, DuplicatePolicy::RejectDuplicate),
        Err(ChordTriggerError::DuplicateChordNote { note: 60 })
    );
}

#[test]
fn overlapping_chords_ref_count_prevents_premature_note_off() {
    let config = ChordTriggerConfig::default_polyphonic();
    let mut engine = match ChordTriggerEngine::new(config) {
        Ok(e) => e,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };

    let c_maj =
        ChordMappingRule::from_quality(1, 0, 60, ChordQuality::Major, String::from("C大三"));
    let a_min =
        ChordMappingRule::from_quality(2, 0, 57, ChordQuality::Minor, String::from("A小三"));
    assert_eq!(engine.register_rule(c_maj), Ok(()));
    assert_eq!(engine.register_rule(a_min), Ok(()));

    let on1 = match engine.note_on(0, 60, 100) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(on1.events.len(), 3);
    assert_eq!(engine.active_voice_count(), 3);

    let on2 = match engine.note_on(0, 57, 90) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(on2.suppressed_duplicates, 2);
    assert_eq!(
        on2.events,
        vec![EmittedMidiEvent::NoteOn {
            channel: 0,
            note: 57,
            velocity: 90
        }]
    );
    assert_eq!(engine.note_ref_count(0, 60), 2);
    assert_eq!(engine.note_ref_count(0, 64), 2);
    assert_eq!(engine.note_ref_count(0, 67), 1);

    let off1 = match engine.note_off(0, 60) {
        Ok(e) => e,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(
        off1,
        vec![EmittedMidiEvent::NoteOff {
            channel: 0,
            note: 67
        }]
    );
    assert!(engine.is_note_sounding(0, 60));
    assert!(engine.is_note_sounding(0, 64));
    assert!(!engine.is_note_sounding(0, 67));

    let off2 = match engine.note_off(0, 57) {
        Ok(e) => e,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(off2.len(), 3);
    assert_eq!(engine.active_voice_count(), 0);
}

#[test]
fn polyphony_cap_steals_oldest_and_steal_mode_retriggers() {
    let config = ChordTriggerConfig {
        max_polyphony: 4,
        duplicate_policy: DuplicatePolicy::KeepHighestVelocity,
        retrigger_mode: RetriggerMode::StealOldest,
        allow_passthrough_unmapped: false,
        global_transpose: 0,
    };
    let mut engine = match ChordTriggerEngine::new(config) {
        Ok(e) => e,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };

    let c_maj = ChordMappingRule::from_quality(1, 0, 60, ChordQuality::Major, String::from("C"));
    let d_maj = ChordMappingRule::from_quality(2, 0, 62, ChordQuality::Major, String::from("D"));
    assert_eq!(engine.register_rule(c_maj), Ok(()));
    assert_eq!(engine.register_rule(d_maj), Ok(()));

    let first = match engine.note_on(0, 60, 100) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(first.events.len(), 3);
    assert_eq!(engine.active_voice_count(), 3);

    let second = match engine.note_on(0, 62, 105) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(engine.active_voice_count(), 4);
    assert_eq!(second.stolen_notes, 2);

    let panic_off = engine.all_notes_off(None);
    assert_eq!(panic_off.len(), 4);
    assert_eq!(engine.active_voice_count(), 0);
}

#[test]
fn validation_and_error_messages_are_chinese() {
    let err_key = ChordTriggerError::InvalidTriggerKey { key: 200 };
    assert!(err_key.to_string().contains("触发键位"));

    let err_ch = ChordTriggerError::InvalidChannel { channel: 16 };
    assert!(err_ch.to_string().contains("通道号"));

    let err_inv = ChordTriggerError::InvalidInversion {
        inversion: 5,
        note_count: 3,
    };
    assert!(err_inv.to_string().contains("转位索引无效"));

    let mut engine = match ChordTriggerEngine::new(ChordTriggerConfig::default_polyphonic()) {
        Ok(e) => e,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let rule =
        ChordMappingRule::from_quality(1, 0, 60, ChordQuality::Major7, String::from("Cmaj7"));
    assert_eq!(engine.register_rule(rule.clone()), Ok(()));
    assert_eq!(
        engine.register_rule(rule),
        Err(ChordTriggerError::DuplicateMappingKey {
            key: 60,
            channel: 0
        })
    );
    assert!(engine.format_summary_zh().contains("单键和弦触发器"));
}

#[test]
fn bass_doubling_and_velocity_scaling_resolve_properly() {
    let mut engine = match ChordTriggerEngine::new(ChordTriggerConfig::default_polyphonic()) {
        Ok(e) => e,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let mut rule =
        ChordMappingRule::from_quality(10, 1, 60, ChordQuality::Minor7, String::from("Cm7"));
    rule.bass_doubling = true;
    rule.velocity_scale_pct = 50;
    rule.root_offset = 2;
    assert_eq!(engine.register_rule(rule), Ok(()));

    let plan = match engine.resolve_chord(1, 60, 100) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(plan.root_note, 62);
    assert_eq!(plan.notes.len(), 5);
    assert_eq!(plan.notes[0].note, 50);
    assert_eq!(plan.notes[0].voice_role, VoiceRole::Bass);
    assert_eq!(plan.notes[0].velocity, 50);
}
