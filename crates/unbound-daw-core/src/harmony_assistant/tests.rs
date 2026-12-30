use std::collections::BTreeSet;

use crate::id::ProjectRevision;
use crate::midi_fx::{ArpMode, PitchClass, StrumDirection, SyncRate};
use crate::model::{MidiVelocity, Project};
use crate::patch::{NonEmptyString, StaticNodeRegistry};
use crate::persistence::{decode_json, encode_json};
use crate::timebase::{BeatUnit, BpmMilli, PPQ, Tick, TickDuration, TimeSignature, Timebase};

use super::chord_pads::{render_pad_to_midi_notes, render_timeline_to_midi_notes};
use super::commands::{
    HarmonyCommand, HarmonyHistory, apply_harmony_command, load_harmony_assistant_state,
};
use super::notation::{format_chord_symbol, format_chord_zh, format_key_zh, format_roman_numeral};
use super::recommender::{default_pad_bank_for_key, suggest_next_chords};
use super::types::{
    AccidentalPreference, CHORD_PAD_COUNT, ChordPadSlot, ChordQuality, ChordTension,
    HARMONY_ASSISTANT_EXTENSION_KEY, HarmonicFunction, HarmonyChord, HarmonyError, HarmonyEventId,
    HarmonyTimelineEvent, KeyMode, KeySignature, PadPlayMode, PadRhythmPreset, VoiceLeadingConfig,
};
use super::voice_leading::{
    count_parallel_intervals, solve_progression, solve_voice_leading, total_progression_distance,
};

fn make_test_project() -> Result<Project, Box<dyn std::error::Error>> {
    let name = NonEmptyString::new("和声测试工程".to_string())?;
    let bpm = BpmMilli::new(120_000)?;
    let sig = TimeSignature::new(4, BeatUnit::Quarter)?;
    Ok(Project::new(name, Timebase::new(bpm, sig)))
}

fn assert_no_internal_jargon(text: &str) {
    let forbidden = [
        "JSON",
        "BTreeMap",
        "BTreeSet",
        concat!("Hash", "Map"),
        "MIDI",
        "Tick",
        "struct",
        "enum",
        "CQT",
        "HMM",
        "Viterbi",
        "ZCR",
        "Draw2d",
        "VoiceLeading",
        "harmony_assistant_v1",
    ];
    for term in forbidden {
        assert!(
            !text.contains(term),
            "user-facing Chinese text must not contain internal term '{term}': {text}"
        );
    }
}

#[test]
fn all_11_chord_qualities_inversions_slash_tensions_and_bilingual_notation() {
    assert_eq!(ChordQuality::ALL.len(), 11);
    assert_eq!(ChordTension::ALL.len(), 7);

    let expected_symbols = [
        (ChordQuality::Major, "C", "C 大三和弦"),
        (ChordQuality::Minor, "Cm", "C 小三和弦"),
        (ChordQuality::Augmented, "Caug", "C 增三和弦"),
        (ChordQuality::Diminished, "Cdim", "C 减三和弦"),
        (ChordQuality::Sus2, "Csus2", "C 挂二和弦"),
        (ChordQuality::Sus4, "Csus4", "C 挂四和弦"),
        (ChordQuality::Major7, "Cmaj7", "C 大七和弦"),
        (ChordQuality::Minor7, "Cm7", "C 小七和弦"),
        (ChordQuality::Dominant7, "C7", "C 属七和弦"),
        (ChordQuality::HalfDiminished7, "Cm7b5", "C 半减七和弦"),
        (ChordQuality::Ninth, "C9", "C 九和弦"),
    ];

    for (quality, expected_sym, expected_zh) in expected_symbols {
        let chord = HarmonyChord::new(PitchClass::C, quality);
        assert_eq!(
            format_chord_symbol(&chord, AccidentalPreference::Auto),
            expected_sym
        );
        let zh = format_chord_zh(&chord, AccidentalPreference::Auto);
        assert_eq!(zh, expected_zh);
        assert_no_internal_jargon(&zh);
        assert!(!chord.pitch_classes().is_empty());
    }

    let dm7_slash_g =
        HarmonyChord::new(PitchClass::D, ChordQuality::Minor7).with_slash_bass(PitchClass::G);
    assert_eq!(
        format_chord_symbol(&dm7_slash_g, AccidentalPreference::Auto),
        "Dm7/G"
    );
    let dm7_zh = format_chord_zh(&dm7_slash_g, AccidentalPreference::Auto);
    assert_eq!(dm7_zh, "D 小七和弦（低音 G）");
    assert_no_internal_jargon(&dm7_zh);

    let fsharp_half_dim = HarmonyChord::new(PitchClass::FSharp, ChordQuality::HalfDiminished7);
    assert_eq!(
        format_chord_symbol(&fsharp_half_dim, AccidentalPreference::Sharp),
        "F#m7b5"
    );
    assert_eq!(
        format_chord_symbol(&fsharp_half_dim, AccidentalPreference::Flat),
        "Gbm7b5"
    );

    let g9_b13 = HarmonyChord::new(PitchClass::G, ChordQuality::Ninth)
        .with_tensions(vec![ChordTension::Flat13, ChordTension::Sharp11]);
    assert_eq!(
        format_chord_symbol(&g9_b13, AccidentalPreference::Auto),
        "G9(#11,b13)"
    );
    let g9_zh = format_chord_zh(&g9_b13, AccidentalPreference::Auto);
    assert!(g9_zh.contains("九和弦"));
    assert!(g9_zh.contains("升十一音"));
    assert!(g9_zh.contains("降十三音"));
    assert_no_internal_jargon(&g9_zh);

    let c_first_inv = HarmonyChord::new(PitchClass::C, ChordQuality::Major).with_inversion(1);
    assert_eq!(c_first_inv.effective_bass(), PitchClass::E);
    assert_eq!(
        format_chord_symbol(&c_first_inv, AccidentalPreference::Auto),
        "C/E"
    );
    let inv_zh = format_chord_zh(&c_first_inv, AccidentalPreference::Auto);
    assert!(inv_zh.contains("第一转位"));
    assert_no_internal_jargon(&inv_zh);

    let c_major = KeySignature::new(PitchClass::C, KeyMode::Major);
    assert_eq!(
        format_roman_numeral(
            &HarmonyChord::new(PitchClass::C, ChordQuality::Major),
            c_major
        ),
        "I"
    );
    assert_eq!(
        format_roman_numeral(
            &HarmonyChord::new(PitchClass::D, ChordQuality::Minor),
            c_major
        ),
        "ii"
    );
    assert_eq!(
        format_roman_numeral(
            &HarmonyChord::new(PitchClass::E, ChordQuality::Dominant7),
            c_major
        ),
        "V7/vi"
    );
    assert_eq!(
        format_roman_numeral(
            &HarmonyChord::new(PitchClass::GSharp, ChordQuality::Major),
            c_major
        ),
        "bVI"
    );
    assert_no_internal_jargon(&format_key_zh(c_major, AccidentalPreference::Auto));
}

#[test]
fn voice_leading_avoids_parallels_and_minimizes_distance_on_standard_progressions() {
    let config = VoiceLeadingConfig::default();

    let progressions = [
        vec![
            HarmonyChord::new(PitchClass::C, ChordQuality::Major),
            HarmonyChord::new(PitchClass::F, ChordQuality::Major),
            HarmonyChord::new(PitchClass::G, ChordQuality::Major),
            HarmonyChord::new(PitchClass::C, ChordQuality::Major),
        ],
        vec![
            HarmonyChord::new(PitchClass::D, ChordQuality::Minor),
            HarmonyChord::new(PitchClass::G, ChordQuality::Major),
            HarmonyChord::new(PitchClass::C, ChordQuality::Major),
        ],
        vec![
            HarmonyChord::new(PitchClass::D, ChordQuality::Minor7),
            HarmonyChord::new(PitchClass::G, ChordQuality::Dominant7),
            HarmonyChord::new(PitchClass::C, ChordQuality::Major7),
        ],
        vec![
            HarmonyChord::new(PitchClass::C, ChordQuality::Major),
            HarmonyChord::new(PitchClass::G, ChordQuality::Major),
            HarmonyChord::new(PitchClass::A, ChordQuality::Minor),
            HarmonyChord::new(PitchClass::F, ChordQuality::Major),
        ],
    ];

    for prog in &progressions {
        let solved = solve_progression(prog, None, &config);
        let solved_repeat = solve_progression(prog, None, &config);
        assert_eq!(solved, solved_repeat);
        assert_eq!(solved.len(), prog.len());

        for step in solved.iter().skip(1) {
            assert_eq!(step.parallel_fifth_count, 0);
            assert_eq!(step.parallel_octave_count, 0);
            assert!(step.avoided_parallels);
        }

        let solved_voicings: Vec<Vec<u8>> = solved.iter().map(|r| r.voicing.clone()).collect();
        let root_voicings: Vec<Vec<u8>> =
            prog.iter().map(|c| c.root_position_voicing(60)).collect();

        let solved_distance = total_progression_distance(&solved_voicings);
        let root_distance = total_progression_distance(&root_voicings);
        assert!(
            solved_distance <= root_distance,
            "voice leading distance {solved_distance} exceeded root position {root_distance}"
        );
    }

    let four_voice_initial = [48_u8, 60, 64, 67];
    let satb_prog = [
        HarmonyChord::new(PitchClass::F, ChordQuality::Major),
        HarmonyChord::new(PitchClass::G, ChordQuality::Major),
        HarmonyChord::new(PitchClass::C, ChordQuality::Major),
    ];
    let satb_solved = solve_progression(&satb_prog, Some(&four_voice_initial), &config);
    for step in &satb_solved {
        assert_eq!(step.voicing.len(), 4);
        assert_eq!(step.parallel_fifth_count, 0);
        assert_eq!(step.parallel_octave_count, 0);
        assert!(step.avoided_parallels);
    }

    let slash_chord =
        HarmonyChord::new(PitchClass::C, ChordQuality::Major).with_slash_bass(PitchClass::G);
    let slash_result = solve_voice_leading(&[60, 64, 67], &slash_chord, &config);
    assert_eq!(
        slash_result.voicing.first().copied().map(|p| p % 12),
        Some(PitchClass::G.semitone())
    );

    let (p5, p8) = count_parallel_intervals(&[60, 67, 72], &[62, 69, 74]);
    assert!(p5 >= 1);
    assert!(p8 >= 1);
}

#[test]
fn recommender_covers_all_functions_modes_and_natural_chinese_reasons() {
    let vl_config = VoiceLeadingConfig::default();

    for mode in KeyMode::ALL {
        let key = KeySignature::new(PitchClass::C, mode);
        let prev = HarmonyChord::new(PitchClass::G, ChordQuality::Dominant7);
        let suggestions = suggest_next_chords(key, Some(&prev), None, &vl_config);
        let suggestions_repeat = suggest_next_chords(key, Some(&prev), None, &vl_config);
        assert_eq!(suggestions, suggestions_repeat);
        assert!(!suggestions.is_empty());

        let functions: BTreeSet<HarmonicFunction> =
            suggestions.iter().map(|item| item.function).collect();
        for func in HarmonicFunction::ALL {
            assert!(
                functions.contains(&func),
                "mode {mode:?} missing function {func:?}"
            );
            assert_no_internal_jargon(func.zh_name());
        }

        for item in &suggestions {
            assert!(!item.roman_numeral.is_empty());
            assert!(!item.zh_reason.is_empty());
            assert_no_internal_jargon(&item.zh_reason);
        }
    }
}

#[test]
fn chord_pads_expand_block_arp_strum_and_all_6_rhythm_presets_to_valid_midi()
-> Result<(), Box<dyn std::error::Error>> {
    let key = KeySignature::new(PitchClass::C, KeyMode::Major);
    let bank = default_pad_bank_for_key(key);
    assert_eq!(bank.slots.len(), CHORD_PAD_COUNT);
    assert_eq!(PadRhythmPreset::ALL.len(), 6);

    let vl_config = VoiceLeadingConfig::default();
    let start = Tick::new(0);
    let bar_duration = TickDuration::new(PPQ * 4)?;
    let velocity = MidiVelocity::new(100)?;

    let (block_notes, first_voicing) = render_pad_to_midi_notes(
        &bank.slots[0],
        None,
        &vl_config,
        start,
        bar_duration,
        velocity,
    );
    assert!(!block_notes.is_empty());
    assert!(!first_voicing.is_empty());

    let (follow_notes, second_voicing) = render_pad_to_midi_notes(
        &bank.slots[3],
        Some(&first_voicing),
        &vl_config,
        Tick::new(PPQ * 4),
        bar_duration,
        velocity,
    );
    assert!(!follow_notes.is_empty());
    assert!(!second_voicing.is_empty());

    for arp_mode in ArpMode::ALL {
        let mut slot = bank.slots[0].clone();
        slot.play_mode = PadPlayMode::Arpeggio {
            mode: arp_mode,
            rate: SyncRate::Sixteenth,
            octaves: 2,
            gate: 0.75,
        };
        let (notes, _) = render_pad_to_midi_notes(
            &slot,
            Some(&first_voicing),
            &vl_config,
            start,
            bar_duration,
            velocity,
        );
        assert!(notes.len() >= 16);
        for note in &notes {
            assert!(note.pitch.get() <= 127);
            assert!((1..=127).contains(&note.velocity.get()));
            assert!(note.duration.get() >= 1);
            assert!(note.start_offset.get() + note.duration.get() <= bar_duration.get());
        }
    }

    for direction in StrumDirection::ALL {
        let mut slot = bank.slots[4].clone();
        slot.play_mode = PadPlayMode::Strum {
            direction,
            spread_ticks: 60,
            velocity_decay: 0.25,
        };
        let (notes, _) =
            render_pad_to_midi_notes(&slot, None, &vl_config, start, bar_duration, velocity);
        assert!(notes.len() >= 3);
        let distinct_starts: BTreeSet<u64> = notes.iter().map(|n| n.start_offset.get()).collect();
        assert_eq!(distinct_starts.len(), notes.len());
    }

    for preset in PadRhythmPreset::ALL {
        assert_no_internal_jargon(preset.zh_name());
        let mut slot = bank.slots[0].clone();
        slot.play_mode = PadPlayMode::RhythmPattern {
            pattern: preset,
            rate: SyncRate::Eighth,
        };
        let (notes, _) =
            render_pad_to_midi_notes(&slot, None, &vl_config, start, bar_duration, velocity);
        assert!(!notes.is_empty(), "preset {preset:?} produced no notes");
        for note in &notes {
            assert!(note.pitch.get() <= 127);
            assert!((1..=127).contains(&note.velocity.get()));
            assert!(note.start_offset.get() + note.duration.get() <= bar_duration.get());
        }
    }

    let mut shifted_slot = bank.slots[0].clone();
    shifted_slot.octave_shift = 1;
    let (shifted_notes, _) = render_pad_to_midi_notes(
        &shifted_slot,
        None,
        &vl_config,
        start,
        bar_duration,
        velocity,
    );
    assert_eq!(shifted_notes.len(), block_notes.len());
    for (base, up) in block_notes.iter().zip(shifted_notes.iter()) {
        assert_eq!(up.pitch.get(), base.pitch.get().saturating_add(12));
    }

    let timeline_events = vec![
        HarmonyTimelineEvent {
            id: HarmonyEventId::new(1),
            start_tick: Tick::new(0),
            duration: bar_duration,
            chord: HarmonyChord::new(PitchClass::C, ChordQuality::Major),
            voicing_override: None,
        },
        HarmonyTimelineEvent {
            id: HarmonyEventId::new(2),
            start_tick: Tick::new(PPQ * 4),
            duration: bar_duration,
            chord: HarmonyChord::new(PitchClass::G, ChordQuality::Dominant7),
            voicing_override: None,
        },
    ];
    let timeline_notes = render_timeline_to_midi_notes(&timeline_events, &vl_config, velocity);
    assert!(timeline_notes.len() >= 6);

    Ok(())
}

#[test]
fn harmony_extension_json_round_trip_and_atomic_undo_redo_with_revision()
-> Result<(), Box<dyn std::error::Error>> {
    let mut project = make_test_project()?;
    let mut history = HarmonyHistory::new();
    assert_eq!(project.revision, ProjectRevision::INITIAL);

    let g_major = KeySignature::new(PitchClass::G, KeyMode::Major);
    let rec1 = history.apply(
        &mut project,
        &HarmonyCommand::SetKey {
            key: g_major,
            repopulate_pads: true,
        },
    )?;
    assert_eq!(rec1.before_revision, ProjectRevision::new(0));
    assert_eq!(rec1.after_revision, ProjectRevision::new(1));
    assert_eq!(project.revision, ProjectRevision::new(1));
    assert!(
        project
            .extra_fields
            .contains_key(HARMONY_ASSISTANT_EXTENSION_KEY)
    );

    let custom_slot = ChordPadSlot {
        index: 2,
        chord: HarmonyChord::new(PitchClass::E, ChordQuality::Minor7)
            .with_tensions(vec![ChordTension::Add9]),
        function: HarmonicFunction::Tonic,
        voicing_override: None,
        octave_shift: -1,
        play_mode: PadPlayMode::RhythmPattern {
            pattern: PadRhythmPreset::BossaNovaSyncopation,
            rate: SyncRate::Sixteenth,
        },
    };
    history.apply(
        &mut project,
        &HarmonyCommand::AssignPad {
            pad_index: 2,
            slot: custom_slot.clone(),
        },
    )?;
    assert_eq!(project.revision, ProjectRevision::new(2));

    let event = HarmonyTimelineEvent {
        id: HarmonyEventId::new(10),
        start_tick: Tick::new(0),
        duration: TickDuration::new(PPQ * 4)?,
        chord: HarmonyChord::new(PitchClass::G, ChordQuality::Major7),
        voicing_override: None,
    };
    history.apply(
        &mut project,
        &HarmonyCommand::UpsertTimelineChord {
            event: event.clone(),
        },
    )?;
    assert_eq!(project.revision, ProjectRevision::new(3));

    history.apply(
        &mut project,
        &HarmonyCommand::SetPadPlayMode {
            pad_index: 0,
            play_mode: PadPlayMode::Strum {
                direction: StrumDirection::Up,
                spread_ticks: 45,
                velocity_decay: 0.2,
            },
        },
    )?;
    assert_eq!(project.revision, ProjectRevision::new(4));

    history.apply(
        &mut project,
        &HarmonyCommand::ApplyProgressionToPads {
            chords: vec![
                HarmonyChord::new(PitchClass::G, ChordQuality::Major),
                HarmonyChord::new(PitchClass::D, ChordQuality::Major),
                HarmonyChord::new(PitchClass::E, ChordQuality::Minor),
                HarmonyChord::new(PitchClass::C, ChordQuality::Major),
            ],
            start_pad_index: 4,
        },
    )?;
    assert_eq!(project.revision, ProjectRevision::new(5));

    let before_invalid_rev = project.revision;
    let before_invalid_state = load_harmony_assistant_state(&project)?;

    let invalid_pad_err = apply_harmony_command(
        &mut project,
        &HarmonyCommand::SetPadPlayMode {
            pad_index: 16,
            play_mode: PadPlayMode::default(),
        },
    );
    assert!(matches!(
        invalid_pad_err,
        Err(HarmonyError::InvalidPadIndex { index: 16, .. })
    ));

    let invalid_gate_err = apply_harmony_command(
        &mut project,
        &HarmonyCommand::SetPadPlayMode {
            pad_index: 0,
            play_mode: PadPlayMode::Arpeggio {
                mode: ArpMode::Up,
                rate: SyncRate::Sixteenth,
                octaves: 1,
                gate: f64::NAN,
            },
        },
    );
    assert!(matches!(
        invalid_gate_err,
        Err(HarmonyError::InvalidFiniteRange { field: "gate", .. })
    ));

    let missing_remove_err = apply_harmony_command(
        &mut project,
        &HarmonyCommand::RemoveTimelineChord {
            event_id: HarmonyEventId::new(999),
        },
    );
    assert!(matches!(
        missing_remove_err,
        Err(HarmonyError::TimelineEventNotFound { .. })
    ));

    assert_eq!(project.revision, before_invalid_rev);
    assert_eq!(
        load_harmony_assistant_state(&project)?,
        before_invalid_state
    );

    let json = encode_json(&project)?;
    let decoded = decode_json(&json, &StaticNodeRegistry::default())?;
    let decoded_state = load_harmony_assistant_state(&decoded.project)?;
    assert_eq!(decoded_state, before_invalid_state);
    assert_eq!(decoded_state.key, g_major);
    assert_eq!(decoded_state.pad_bank.slots[2], custom_slot);
    assert_eq!(decoded_state.timeline_chords, vec![event]);

    assert_eq!(history.undo_len(), 5);
    assert!(history.can_undo());
    assert!(!history.can_redo());

    for expected_rev in (0..5).rev() {
        let undone = history.undo(&mut project)?;
        assert!(undone.is_some());
        assert_eq!(project.revision, ProjectRevision::new(expected_rev));
    }
    assert_eq!(
        load_harmony_assistant_state(&project)?.key,
        KeySignature::default()
    );
    assert!(
        load_harmony_assistant_state(&project)?
            .timeline_chords
            .is_empty()
    );

    for expected_rev in 1..=5 {
        let redone = history.redo(&mut project)?;
        assert!(redone.is_some());
        assert_eq!(project.revision, ProjectRevision::new(expected_rev));
    }
    assert_eq!(
        load_harmony_assistant_state(&project)?,
        before_invalid_state
    );

    Ok(())
}
