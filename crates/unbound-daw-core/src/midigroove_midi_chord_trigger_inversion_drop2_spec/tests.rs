use std::collections::BTreeSet;

use super::{
    BassDoublingConfig, BassDoublingMode, ChordTriggerBank, ChordTriggerMapping,
    ChordTriggerSpecError, RegisterOverflowPolicy, VoiceRole, VoicingArrangement,
    VoicingTransformSpec, analyze_voicing_diff, apply_bass_doubling, apply_voicing_arrangement,
    build_default_drop2_spec, build_default_drop3_spec, compute_effective_inversion_steps,
    compute_pitch_class_mask, compute_voice_roles, fold_into_register, normalize_sorted_notes,
    ppq_base, rotate_inversion, scale_velocity, transform_chord_trigger, validate_midi_note,
};

#[test]
fn ppq_base_matches_timebase_960() {
    assert_eq!(ppq_base(), 960);
}

#[test]
fn normalize_and_validate_midi_notes() {
    assert_eq!(validate_midi_note(0), Ok(0));
    assert_eq!(validate_midi_note(127), Ok(127));
    assert_eq!(
        validate_midi_note(128),
        Err(ChordTriggerSpecError::MidiNoteOutOfRange { note: 128 })
    );
    assert_eq!(
        normalize_sorted_notes(&[67, 60, 64, 60]),
        Ok(vec![60, 64, 67])
    );
    assert_eq!(
        normalize_sorted_notes(&[]),
        Err(ChordTriggerSpecError::EmptyInputChord)
    );
    assert_eq!(
        normalize_sorted_notes(&[48, 50, 52, 53, 55, 57, 59, 60, 62, 64, 65, 67, 69]),
        Err(ChordTriggerSpecError::TooManyNotes {
            max: 12,
            actual: 13
        })
    );
}

#[test]
fn pitch_class_mask_computes_cmaj7() {
    let mask = compute_pitch_class_mask(&[60, 64, 67, 71]);
    let target_mask = (1_u16 << 0) | (1_u16 << 4) | (1_u16 << 7) | (1_u16 << 11);
    assert_eq!(mask, Ok(target_mask));
}

#[test]
fn rotate_inversion_ascending_and_descending() {
    let c_maj = [60, 64, 67];
    assert_eq!(rotate_inversion(&c_maj, 0), Ok(vec![60, 64, 67]));
    assert_eq!(rotate_inversion(&c_maj, 1), Ok(vec![64, 67, 72]));
    assert_eq!(rotate_inversion(&c_maj, 2), Ok(vec![67, 72, 76]));
    assert_eq!(rotate_inversion(&c_maj, -1), Ok(vec![55, 60, 64]));
    assert_eq!(rotate_inversion(&c_maj, -2), Ok(vec![52, 55, 60]));
}

#[test]
fn rotate_inversion_overflow_returns_chinese_error() {
    let err = rotate_inversion(&[120, 124, 127], 1);
    assert_eq!(
        err,
        Err(ChordTriggerSpecError::NoteOverflowAfterVoicing { note: 132 })
    );
    if let Err(e) = err {
        assert!(e.to_string().contains("超出 MIDI 范围"));
    }
}

#[test]
fn drop2_and_drop3_and_drop24_voicings() {
    let cmaj7 = [60, 64, 67, 71];
    let drop2 = apply_voicing_arrangement(&cmaj7, VoicingArrangement::Drop2);
    assert_eq!(drop2, Ok((vec![55, 60, 64, 71], vec![2])));

    let drop3 = apply_voicing_arrangement(&cmaj7, VoicingArrangement::Drop3);
    assert_eq!(drop3, Ok((vec![52, 60, 67, 71], vec![1])));

    let drop24 = apply_voicing_arrangement(&cmaj7, VoicingArrangement::Drop2And4);
    assert_eq!(drop24, Ok((vec![48, 55, 64, 71], vec![0, 2])));

    let spread = apply_voicing_arrangement(&cmaj7, VoicingArrangement::Spread);
    assert_eq!(spread, Ok((vec![60, 67, 71, 76], vec![1])));
}

#[test]
fn voicing_arrangement_rejects_insufficient_voices() {
    let err_d2 = apply_voicing_arrangement(&[60, 64], VoicingArrangement::Drop2);
    assert_eq!(
        err_d2,
        Err(ChordTriggerSpecError::TooFewNotesForOperation {
            operation: "Drop-2 排列",
            required: 3,
            actual: 2
        })
    );
    let err_d3 = apply_voicing_arrangement(&[60, 64, 67], VoicingArrangement::Drop3);
    assert_eq!(
        err_d3,
        Err(ChordTriggerSpecError::TooFewNotesForOperation {
            operation: "Drop-3 排列",
            required: 4,
            actual: 3
        })
    );
}

#[test]
fn close_voicing_collapses_wide_chord() {
    let wide = [48, 64, 79, 83];
    let closed = apply_voicing_arrangement(&wide, VoicingArrangement::Close);
    assert_eq!(closed, Ok((vec![48, 52, 55, 59], vec![])));
}

#[test]
fn bass_doubling_modes_respect_bounds_and_unison_dedup() {
    let cmaj7_drop2 = [55, 60, 64, 71];
    let oct_cfg = BassDoublingConfig {
        mode: BassDoublingMode::OctaveBelow,
        velocity_ratio_percent: 90,
        min_bass_note: 24,
        avoid_duplicate_unison: true,
    };
    assert_eq!(apply_bass_doubling(&cmaj7_drop2, 0, &oct_cfg), Ok(vec![43]));

    let two_oct_cfg = BassDoublingConfig {
        mode: BassDoublingMode::TwoOctavesBelow,
        velocity_ratio_percent: 85,
        min_bass_note: 24,
        avoid_duplicate_unison: true,
    };
    assert_eq!(
        apply_bass_doubling(&cmaj7_drop2, 0, &two_oct_cfg),
        Ok(vec![31, 43])
    );

    let root_cfg = BassDoublingConfig {
        mode: BassDoublingMode::RootOctaveBelow,
        velocity_ratio_percent: 90,
        min_bass_note: 24,
        avoid_duplicate_unison: true,
    };
    assert_eq!(
        apply_bass_doubling(&cmaj7_drop2, 0, &root_cfg),
        Ok(vec![48])
    );

    let fifth_cfg = BassDoublingConfig {
        mode: BassDoublingMode::OctaveAndFifthBelow,
        velocity_ratio_percent: 80,
        min_bass_note: 24,
        avoid_duplicate_unison: true,
    };
    assert_eq!(
        apply_bass_doubling(&cmaj7_drop2, 0, &fifth_cfg),
        Ok(vec![43, 50])
    );
}

#[test]
fn register_folding_policies() {
    let notes = [20, 60, 120];
    assert_eq!(
        fold_into_register(&notes, 48, 84, RegisterOverflowPolicy::FoldOctave),
        Ok(vec![56, 60, 84])
    );
    assert_eq!(
        fold_into_register(&notes, 48, 84, RegisterOverflowPolicy::ClampToRange),
        Ok(vec![48, 60, 84])
    );
    assert_eq!(
        fold_into_register(&notes, 48, 84, RegisterOverflowPolicy::Reject),
        Err(ChordTriggerSpecError::NoteOverflowAfterVoicing { note: 20 })
    );
    assert_eq!(
        fold_into_register(&notes, 60, 65, RegisterOverflowPolicy::FoldOctave),
        Err(ChordTriggerSpecError::RegisterTooNarrow {
            min_note: 60,
            max_note: 65
        })
    );
}

#[test]
fn transform_chord_trigger_full_pipeline_and_strum() {
    let spec = VoicingTransformSpec {
        inversion_steps: 1,
        arrangement: VoicingArrangement::Drop2,
        bass_doubling: BassDoublingConfig {
            mode: BassDoublingMode::OctaveBelow,
            velocity_ratio_percent: 80,
            min_bass_note: 24,
            avoid_duplicate_unison: true,
        },
        min_note: 36,
        max_note: 96,
        overflow_policy: RegisterOverflowPolicy::FoldOctave,
        transpose_semitones: 2,
        strum_ticks_per_voice: 30,
    };
    let result = transform_chord_trigger(&[60, 64, 67, 71], 0, &spec, 960, 480, 100, 0);
    assert!(result.is_ok());
    if let Ok(res) = result {
        assert_eq!(res.root_pitch_class, 2);
        assert_eq!(res.applied_inversion, 1);
        assert_eq!(res.arrangement, VoicingArrangement::Drop2);
        assert_eq!(res.notes.len(), res.events.len());
        assert_eq!(res.events[0].start_tick, 960);
        assert_eq!(res.events[1].start_tick, 990);
        assert_eq!(res.events[0].velocity, 80);
        assert_eq!(res.events[0].role, VoiceRole::BassDoubled);
        assert_eq!(
            res.span_semitones,
            res.notes[res.notes.len() - 1] - res.notes[0]
        );
    }
}

#[test]
fn chord_trigger_bank_register_trigger_and_index() {
    let bank_res = ChordTriggerBank::new("jazz_drop2_bank");
    assert!(bank_res.is_ok());
    if let Ok(mut bank) = bank_res {
        let mapping = ChordTriggerMapping {
            trigger_note: 36,
            label: "Cmaj7 Drop-2".to_string(),
            root_pitch_class: 0,
            source_notes: vec![60, 64, 67, 71],
            spec: build_default_drop2_spec(36, 96),
        };
        assert_eq!(bank.register_mapping(mapping.clone()), Ok(()));
        assert_eq!(
            bank.register_mapping(mapping),
            Err(ChordTriggerSpecError::DuplicateTriggerKey { trigger_note: 36 })
        );
        let mapping_d3 = ChordTriggerMapping {
            trigger_note: 38,
            label: "Dm7 Drop-3".to_string(),
            root_pitch_class: 2,
            source_notes: vec![62, 65, 69, 72],
            spec: build_default_drop3_spec(36, 96),
        };
        assert_eq!(bank.register_mapping(mapping_d3), Ok(()));
        assert_eq!(bank.mapping_count(), 2);
        assert_eq!(bank.validate_all(), Ok(()));

        let idx = bank.export_pitch_class_index();
        assert_eq!(idx.get(&0), Some(&BTreeSet::from([36])));
        assert_eq!(idx.get(&2), Some(&BTreeSet::from([38])));

        let triggered = bank.trigger(36, 0, 960, 100, 1);
        assert!(triggered.is_ok());
        assert_eq!(
            bank.trigger(60, 0, 960, 100, 1),
            Err(ChordTriggerSpecError::MissingTriggerMapping { trigger_note: 60 })
        );
        assert!(bank.remove_mapping(38).is_some());
        assert_eq!(bank.mapping_count(), 1);
        assert_eq!(bank.trigger_keys(), BTreeSet::from([36]));
    }
}

#[test]
fn voicing_diff_and_helper_functions() {
    let diff = analyze_voicing_diff(&[60, 64, 67, 71], &[55, 60, 64, 71]);
    assert!(diff.is_ok());
    if let Ok(d) = diff {
        assert_eq!(d.common_pitch_classes, BTreeSet::from([0, 4, 7, 11]));
        assert!(d.added_pitch_classes.is_empty());
        assert!(d.removed_pitch_classes.is_empty());
        assert_eq!(d.bass_moved_semitones, -5);
        assert_eq!(d.soprano_moved_semitones, 0);
    }

    assert_eq!(compute_effective_inversion_steps(4, 5), 1);
    assert_eq!(compute_effective_inversion_steps(4, -5), -1);
    assert_eq!(compute_effective_inversion_steps(0, 2), 0);
    assert_eq!(scale_velocity(100, 80), Ok(80));
    assert_eq!(
        scale_velocity(0, 80),
        Err(ChordTriggerSpecError::InvalidVelocity { velocity: 0 })
    );
    assert_eq!(
        scale_velocity(100, 0),
        Err(ChordTriggerSpecError::InvalidVelocityScale { scale_percent: 0 })
    );

    let roles = compute_voice_roles(&[55, 60, 64, 71], &[43]);
    assert_eq!(roles.get(&43), Some(&VoiceRole::BassDoubled));
    assert_eq!(roles.get(&55), Some(&VoiceRole::BassLowest));
    assert_eq!(roles.get(&60), Some(&VoiceRole::Inner));
    assert_eq!(roles.get(&71), Some(&VoiceRole::SopranoHighest));
}

#[test]
fn error_display_messages_are_simplified_chinese() {
    let samples = [
        ChordTriggerSpecError::EmptyInputChord,
        ChordTriggerSpecError::TriggerIdEmpty,
        ChordTriggerSpecError::InvalidDurationTicks { duration_ticks: 0 },
        ChordTriggerSpecError::InvalidChannel { channel: 16 },
        ChordTriggerSpecError::InvalidInversionRange {
            min_note: 80,
            max_note: 40,
        },
    ];
    for sample in samples {
        let msg = sample.to_string();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }
}
