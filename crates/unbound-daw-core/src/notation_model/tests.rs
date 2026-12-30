use std::collections::BTreeMap;

use crate::model::Project;
use crate::patch::NonEmptyString;
use crate::tempo_map::{TempoCurve, TempoMap, TempoPoint, TimeSignaturePoint};
use crate::timebase::{BeatUnit, BpmMilli, Tick, TimeSignature, Timebase};

use super::*;

fn make_timebase(bpm_milli: u32, num: u8, unit: BeatUnit) -> Timebase {
    let bpm = BpmMilli::new(bpm_milli).unwrap_or_else(|_| unreachable!());
    let ts = TimeSignature::new(num, unit).unwrap_or_else(|_| unreachable!());
    Timebase::new(bpm, ts)
}

fn make_constant_map(bpm_milli: u32, num: u8, unit: BeatUnit) -> TempoMap {
    TempoMap::constant(make_timebase(bpm_milli, num, unit))
}

fn make_note(id: u64, start_tick: u64, duration_ticks: u64, midi: u8) -> InputMidiNote {
    InputMidiNote {
        id,
        start_tick,
        duration_ticks,
        midi,
        velocity: 96,
    }
}

fn first_voice_events(part: &ScorePart, bar: usize) -> &[NotationEvent] {
    part.measures[bar]
        .voices
        .get(&VoiceLane::Voice1)
        .map(Vec::as_slice)
        .unwrap_or(&[])
}

#[test]
fn quantize_4_4_four_quarter_notes() {
    let map = make_constant_map(120_000, 4, BeatUnit::Quarter);
    let notes = [
        make_note(1, 0, 960, 60),
        make_note(2, 960, 960, 62),
        make_note(3, 1920, 960, 64),
        make_note(4, 2880, 960, 65),
    ];
    let part = quantize_notes_to_part(
        PartId(1),
        "Piano",
        InstrumentProfile::default(),
        &notes,
        &map,
        &BTreeMap::new(),
        QuantizerConfig::default(),
    )
    .expect("quantize 4/4");
    assert_eq!(part.measures.len(), 1);
    assert_eq!(part.measures[0].length_ticks, 3840);
    let evs = first_voice_events(&part, 0);
    assert_eq!(evs.len(), 4);
    assert!(
        evs.iter()
            .all(|e| e.duration_kind == DurationKind::Quarter && e.dots == 0)
    );
}

#[test]
fn quantize_3_4_waltz_measure() {
    let map = make_constant_map(120_000, 3, BeatUnit::Quarter);
    let notes = [
        make_note(1, 0, 960, 60),
        make_note(2, 960, 960, 64),
        make_note(3, 1920, 960, 67),
        make_note(4, 2880, 960, 72),
    ];
    let part = quantize_notes_to_part(
        PartId(1),
        "Waltz",
        InstrumentProfile::default(),
        &notes,
        &map,
        &BTreeMap::new(),
        QuantizerConfig::default(),
    )
    .expect("quantize 3/4");
    assert_eq!(part.measures.len(), 2);
    assert_eq!(part.measures[0].length_ticks, 2880);
    assert_eq!(part.measures[1].length_ticks, 2880);
    assert_eq!(first_voice_events(&part, 0).len(), 3);
}

#[test]
fn quantize_6_8_compound_meter_and_strong_beat_split() {
    let map = make_constant_map(120_000, 6, BeatUnit::Eighth);
    let notes = [make_note(1, 960, 960, 60)];
    let part = quantize_notes_to_part(
        PartId(1),
        "Compound",
        InstrumentProfile::default(),
        &notes,
        &map,
        &BTreeMap::new(),
        QuantizerConfig::default(),
    )
    .expect("quantize 6/8");
    assert_eq!(part.measures[0].length_ticks, 2880);
    let evs = first_voice_events(&part, 0);
    let tied: Vec<_> = evs
        .iter()
        .filter(|e| matches!(e.kind, NotationEventKind::Note { .. }))
        .collect();
    assert_eq!(tied.len(), 2);
    assert!(tied[0].tie_start);
    assert!(tied[1].tie_stop);
    assert_eq!(tied[0].duration_ticks, 480);
    assert_eq!(tied[1].duration_ticks, 480);
}

#[test]
fn quantize_5_4_odd_meter_split_at_beat_3() {
    let map = make_constant_map(110_000, 5, BeatUnit::Quarter);
    let notes = [make_note(1, 1920, 1920, 64)];
    let part = quantize_notes_to_part(
        PartId(1),
        "Odd54",
        InstrumentProfile::default(),
        &notes,
        &map,
        &BTreeMap::new(),
        QuantizerConfig::default(),
    )
    .expect("quantize 5/4");
    assert_eq!(part.measures[0].length_ticks, 4800);
    let note_evs: Vec<_> = first_voice_events(&part, 0)
        .iter()
        .filter(|e| matches!(e.kind, NotationEventKind::Note { .. }))
        .collect();
    assert_eq!(note_evs.len(), 2);
    assert_eq!(note_evs[0].duration_ticks, 960);
    assert_eq!(note_evs[1].duration_ticks, 960);
    assert!(note_evs[0].tie_start && note_evs[1].tie_stop);
}

#[test]
fn quantize_7_8_odd_meter_split_at_eighth_4() {
    let map = make_constant_map(140_000, 7, BeatUnit::Eighth);
    let notes = [make_note(1, 1440, 960, 67)];
    let part = quantize_notes_to_part(
        PartId(1),
        "Odd78",
        InstrumentProfile::default(),
        &notes,
        &map,
        &BTreeMap::new(),
        QuantizerConfig::default(),
    )
    .expect("quantize 7/8");
    assert_eq!(part.measures[0].length_ticks, 3360);
    let note_evs: Vec<_> = first_voice_events(&part, 0)
        .iter()
        .filter(|e| matches!(e.kind, NotationEventKind::Note { .. }))
        .collect();
    assert_eq!(note_evs.len(), 2);
    assert_eq!(note_evs[0].duration_ticks, 480);
    assert_eq!(note_evs[1].duration_ticks, 480);
    assert!(note_evs[0].tie_start && note_evs[1].tie_stop);
}

#[test]
fn quantize_meter_and_tempo_changes_mid_song() {
    let ts44 = TimeSignature::new(4, BeatUnit::Quarter).expect("4/4");
    let ts34 = TimeSignature::new(3, BeatUnit::Quarter).expect("3/4");
    let ts78 = TimeSignature::new(7, BeatUnit::Eighth).expect("7/8");
    let map = TempoMap::new(
        vec![
            TempoPoint {
                tick: Tick::new(0),
                bpm_milli: BpmMilli::new(120_000).expect("120"),
                curve: TempoCurve::Step,
            },
            TempoPoint {
                tick: Tick::new(3840),
                bpm_milli: BpmMilli::new(90_000).expect("90"),
                curve: TempoCurve::Linear,
            },
            TempoPoint {
                tick: Tick::new(6720),
                bpm_milli: BpmMilli::new(150_000).expect("150"),
                curve: TempoCurve::Step,
            },
        ],
        vec![
            TimeSignaturePoint {
                tick: Tick::new(0),
                time_signature: ts44,
            },
            TimeSignaturePoint {
                tick: Tick::new(3840),
                time_signature: ts34,
            },
            TimeSignaturePoint {
                tick: Tick::new(6720),
                time_signature: ts78,
            },
        ],
    )
    .expect("tempo map");
    let notes = [
        make_note(1, 0, 960, 60),
        make_note(2, 3840, 960, 62),
        make_note(3, 6720, 480, 64),
    ];
    let part = quantize_notes_to_part(
        PartId(1),
        "Changes",
        InstrumentProfile::default(),
        &notes,
        &map,
        &BTreeMap::new(),
        QuantizerConfig::default(),
    )
    .expect("quantize changes");
    assert_eq!(part.measures.len(), 3);
    assert_eq!(part.measures[0].time_signature, ts44);
    assert_eq!(part.measures[0].tempo_bpm_milli, Some(120_000));
    assert_eq!(part.measures[1].time_signature, ts34);
    assert_eq!(part.measures[1].tempo_bpm_milli, Some(90_000));
    assert_eq!(part.measures[2].time_signature, ts78);
    assert_eq!(part.measures[2].tempo_bpm_milli, Some(150_000));
}

#[test]
fn dual_grid_prefers_triplet_near_320_ticks() {
    let cfg = QuantizerConfig::default();
    let res = snap_dual_grid(318, cfg);
    assert_eq!(res.grid_kind, GridKind::Triplet);
    assert_eq!(res.snapped_tick, 320);
}

#[test]
fn dual_grid_prefers_binary_near_480_ticks() {
    let cfg = QuantizerConfig::default();
    let res = snap_dual_grid(478, cfg);
    assert_eq!(res.grid_kind, GridKind::Binary);
    assert_eq!(res.snapped_tick, 480);
}

#[test]
fn decompose_triplet_durations() {
    let d320 = decompose_duration(320);
    assert_eq!(d320.len(), 1);
    assert_eq!(d320[0].kind, DurationKind::Eighth);
    assert_eq!(
        d320[0].tuplet,
        Some(TupletGroup {
            actual_notes: 3,
            normal_notes: 2,
            unit: DurationKind::Eighth
        })
    );
    let d640 = decompose_duration(640);
    assert_eq!(d640.len(), 1);
    assert_eq!(d640[0].kind, DurationKind::Quarter);
    assert!(d640[0].tuplet.is_some());
    let d160 = decompose_duration(160);
    assert_eq!(d160.len(), 1);
    assert_eq!(d160[0].kind, DurationKind::Sixteenth);
    let d80 = decompose_duration(80);
    assert_eq!(d80.len(), 1);
    assert_eq!(d80[0].kind, DurationKind::ThirtySecond);
}

#[test]
fn decompose_single_and_double_dotted_durations() {
    let dotted_quarter = decompose_duration(1440);
    assert_eq!(dotted_quarter.len(), 1);
    assert_eq!(dotted_quarter[0].kind, DurationKind::Quarter);
    assert_eq!(dotted_quarter[0].dots, 1);

    let double_dotted_quarter = decompose_duration(1680);
    assert_eq!(double_dotted_quarter.len(), 1);
    assert_eq!(double_dotted_quarter[0].kind, DurationKind::Quarter);
    assert_eq!(double_dotted_quarter[0].dots, 2);

    let dotted_half = decompose_duration(2880);
    assert_eq!(dotted_half.len(), 1);
    assert_eq!(dotted_half[0].kind, DurationKind::Half);
    assert_eq!(dotted_half[0].dots, 1);

    let double_dotted_half = decompose_duration(3360);
    assert_eq!(double_dotted_half.len(), 1);
    assert_eq!(double_dotted_half[0].kind, DurationKind::Half);
    assert_eq!(double_dotted_half[0].dots, 2);
}

#[test]
fn quantize_cross_bar_tie_split() {
    let map = make_constant_map(120_000, 4, BeatUnit::Quarter);
    let notes = [make_note(1, 2880, 1920, 60)];
    let part = quantize_notes_to_part(
        PartId(1),
        "TieBar",
        InstrumentProfile::default(),
        &notes,
        &map,
        &BTreeMap::new(),
        QuantizerConfig::default(),
    )
    .expect("cross bar tie");
    assert_eq!(part.measures.len(), 2);
    let bar0_notes: Vec<_> = first_voice_events(&part, 0)
        .iter()
        .filter(|e| matches!(e.kind, NotationEventKind::Note { .. }))
        .collect();
    let bar1_notes: Vec<_> = first_voice_events(&part, 1)
        .iter()
        .filter(|e| matches!(e.kind, NotationEventKind::Note { .. }))
        .collect();
    assert_eq!(bar0_notes.len(), 1);
    assert_eq!(bar1_notes.len(), 1);
    assert!(bar0_notes[0].tie_start);
    assert!(!bar0_notes[0].tie_stop);
    assert!(!bar1_notes[0].tie_start);
    assert!(bar1_notes[0].tie_stop);
}

#[test]
fn quantize_4_4_midline_strong_beat_split() {
    let map = make_constant_map(120_000, 4, BeatUnit::Quarter);
    let notes = [make_note(1, 960, 1920, 64)];
    let part = quantize_notes_to_part(
        PartId(1),
        "Midline",
        InstrumentProfile::default(),
        &notes,
        &map,
        &BTreeMap::new(),
        QuantizerConfig::default(),
    )
    .expect("midline split");
    let note_evs: Vec<_> = first_voice_events(&part, 0)
        .iter()
        .filter(|e| matches!(e.kind, NotationEventKind::Note { .. }))
        .collect();
    assert_eq!(note_evs.len(), 2);
    assert_eq!(note_evs[0].duration_ticks, 960);
    assert_eq!(note_evs[1].duration_ticks, 960);
    assert!(note_evs[0].tie_start && !note_evs[0].tie_stop);
    assert!(!note_evs[1].tie_start && note_evs[1].tie_stop);
}

#[test]
fn quantize_4_4_whole_note_not_split() {
    let map = make_constant_map(120_000, 4, BeatUnit::Quarter);
    let notes = [make_note(1, 0, 3840, 60)];
    let part = quantize_notes_to_part(
        PartId(1),
        "Whole",
        InstrumentProfile::default(),
        &notes,
        &map,
        &BTreeMap::new(),
        QuantizerConfig::default(),
    )
    .expect("whole note");
    let evs = first_voice_events(&part, 0);
    assert_eq!(evs.len(), 1);
    assert_eq!(evs[0].duration_kind, DurationKind::Whole);
    assert!(!evs[0].tie_start && !evs[0].tie_stop);
}

#[test]
fn grand_staff_hysteresis_window_plus_minus_3() {
    let policy = ClefPolicy::GrandStaff { split_pitch: 60 };
    assert_eq!(
        assign_staff_with_hysteresis(63, Some(StaffIndex::Lower), policy, 3),
        StaffIndex::Upper
    );
    assert_eq!(
        assign_staff_with_hysteresis(62, Some(StaffIndex::Lower), policy, 3),
        StaffIndex::Lower
    );
    assert_eq!(
        assign_staff_with_hysteresis(57, Some(StaffIndex::Upper), policy, 3),
        StaffIndex::Upper
    );
    assert_eq!(
        assign_staff_with_hysteresis(56, Some(StaffIndex::Upper), policy, 3),
        StaffIndex::Lower
    );
}

#[test]
fn voice_split_overlapping_notes_use_two_voices() {
    let spans = [
        RawQuantizedSpan {
            note_id: 1,
            start_tick: 0,
            end_tick: 1920,
            midi: 72,
            velocity: 90,
        },
        RawQuantizedSpan {
            note_id: 2,
            start_tick: 960,
            end_tick: 1920,
            midi: 64,
            velocity: 90,
        },
    ];
    let assigned = split_voices_and_staves(&spans, ClefPolicy::Treble, VoiceSplitConfig::default());
    assert_eq!(assigned.len(), 2);
    assert_eq!(assigned[0].voice, VoiceLane::Voice1);
    assert_eq!(assigned[1].voice, VoiceLane::Voice2);
}

#[test]
fn quantize_simultaneous_notes_form_chord() {
    let map = make_constant_map(120_000, 4, BeatUnit::Quarter);
    let notes = [
        make_note(1, 0, 960, 60),
        make_note(2, 0, 960, 64),
        make_note(3, 0, 960, 67),
    ];
    let part = quantize_notes_to_part(
        PartId(1),
        "Chord",
        InstrumentProfile::default(),
        &notes,
        &map,
        &BTreeMap::new(),
        QuantizerConfig::default(),
    )
    .expect("chord");
    let evs = first_voice_events(&part, 0);
    assert!(matches!(
        &evs[0].kind,
        NotationEventKind::Chord { pitches, .. } if pitches.len() == 3
    ));
}

#[test]
fn viterbi_c_major_ascending_chromatic_uses_sharps() {
    let midis = [60, 61, 62, 63, 64, 65, 66, 67, 68, 69, 70, 71, 72];
    let chords = vec![None; midis.len()];
    let durs = vec![(DurationKind::Quarter, 0); midis.len()];
    let spelled = spell_sequence_viterbi(
        &midis,
        &midis,
        KeySignature::c_major(),
        &chords,
        JianpuMode::MovableDo,
        &durs,
    )
    .expect("ascending chromatic");
    let altered: Vec<AccidentalKind> = spelled
        .iter()
        .map(|p| p.accidental)
        .filter(|&a| a != AccidentalKind::Natural)
        .collect();
    assert_eq!(altered.len(), 5);
    assert!(altered.iter().all(|&a| a == AccidentalKind::Sharp));
}

#[test]
fn viterbi_c_major_descending_chromatic_uses_flats() {
    let midis = [72, 71, 70, 69, 68, 67, 66, 65, 64, 63, 62, 61, 60];
    let chords = vec![None; midis.len()];
    let durs = vec![(DurationKind::Quarter, 0); midis.len()];
    let spelled = spell_sequence_viterbi(
        &midis,
        &midis,
        KeySignature::c_major(),
        &chords,
        JianpuMode::MovableDo,
        &durs,
    )
    .expect("descending chromatic");
    let altered: Vec<AccidentalKind> = spelled
        .iter()
        .map(|p| p.accidental)
        .filter(|&a| a != AccidentalKind::Natural)
        .collect();
    assert_eq!(altered.len(), 5);
    assert!(altered.iter().all(|&a| a == AccidentalKind::Flat));
}

#[test]
fn viterbi_bb_major_scale_has_zero_sharps() {
    let bb_major = KeySignature::new(-2, ScaleMode::Major).expect("bb major");
    let midis = [58, 60, 62, 63, 65, 67, 69, 70];
    let chords = vec![None; midis.len()];
    let durs = vec![(DurationKind::Quarter, 0); midis.len()];
    let spelled = spell_sequence_viterbi(
        &midis,
        &midis,
        bb_major,
        &chords,
        JianpuMode::MovableDo,
        &durs,
    )
    .expect("bb scale");
    assert!(
        spelled
            .iter()
            .all(|p| p.accidental != AccidentalKind::Sharp)
    );
    assert_eq!(spelled[0].letter, PitchLetter::B);
    assert_eq!(spelled[0].accidental, AccidentalKind::Flat);
    assert_eq!(spelled[3].letter, PitchLetter::E);
    assert_eq!(spelled[3].accidental, AccidentalKind::Flat);
}

#[test]
fn viterbi_f_sharp_major_scale_has_zero_flats() {
    let f_sharp_major = KeySignature::new(6, ScaleMode::Major).expect("f# major");
    let midis = [66, 68, 70, 71, 73, 75, 77, 78];
    let chords = vec![None; midis.len()];
    let durs = vec![(DurationKind::Quarter, 0); midis.len()];
    let spelled = spell_sequence_viterbi(
        &midis,
        &midis,
        f_sharp_major,
        &chords,
        JianpuMode::MovableDo,
        &durs,
    )
    .expect("f# scale");
    assert!(spelled.iter().all(|p| p.accidental != AccidentalKind::Flat));
    assert_eq!(spelled[6].letter, PitchLetter::E);
    assert_eq!(spelled[6].accidental, AccidentalKind::Sharp);
}

#[test]
fn transposition_round_trip_c_bb_eb_f_zero_error() {
    for preset in [
        TranspositionPreset::ConcertC,
        TranspositionPreset::Bb,
        TranspositionPreset::Eb,
        TranspositionPreset::F,
    ] {
        for sounding in 36_u8..=96 {
            let written = sounding_to_written(sounding, preset).expect("to written");
            let back = written_to_sounding(written, preset).expect("to sounding");
            assert_eq!(back, sounding);
        }
    }
}

#[test]
fn transposition_key_signature_shifts_and_folds_back() {
    let c = KeySignature::c_major();
    assert_eq!(
        transpose_key_signature(c, TranspositionPreset::ConcertC).fifths,
        0
    );
    assert_eq!(
        transpose_key_signature(c, TranspositionPreset::Bb).fifths,
        2
    );
    assert_eq!(
        transpose_key_signature(c, TranspositionPreset::Eb).fifths,
        3
    );
    assert_eq!(transpose_key_signature(c, TranspositionPreset::F).fifths, 1);

    let b_major = KeySignature::new(5, ScaleMode::Major).expect("b major");
    let eb_b = transpose_key_signature(b_major, TranspositionPreset::Eb);
    assert_eq!(eb_b.fifths, -4);
}

#[test]
fn jianpu_movable_do_g_major_mapping() {
    let g_major = KeySignature::new(1, ScaleMode::Major).expect("g major");
    let g4 = map_to_jianpu(
        67,
        PitchLetter::G,
        AccidentalKind::Natural,
        g_major,
        JianpuMode::MovableDo,
        DurationKind::Quarter,
        0,
    );
    assert_eq!(g4.numeral, 1);
    assert_eq!(g4.octave_dots, 0);
    assert_eq!(g4.accidental, None);

    let fs4 = map_to_jianpu(
        66,
        PitchLetter::F,
        AccidentalKind::Sharp,
        g_major,
        JianpuMode::MovableDo,
        DurationKind::Quarter,
        0,
    );
    assert_eq!(fs4.numeral, 7);
    assert_eq!(fs4.octave_dots, -1);

    let d5 = map_to_jianpu(
        74,
        PitchLetter::D,
        AccidentalKind::Natural,
        g_major,
        JianpuMode::MovableDo,
        DurationKind::Quarter,
        0,
    );
    assert_eq!(d5.numeral, 5);
    assert_eq!(d5.octave_dots, 0);
}

#[test]
fn jianpu_fixed_do_preserves_pitch_letter() {
    let g_major = KeySignature::new(1, ScaleMode::Major).expect("g major");
    let fs4 = map_to_jianpu(
        66,
        PitchLetter::F,
        AccidentalKind::Sharp,
        g_major,
        JianpuMode::FixedDo,
        DurationKind::Eighth,
        1,
    );
    assert_eq!(fs4.numeral, 4);
    assert_eq!(fs4.accidental, Some(AccidentalKind::Sharp));
    assert_eq!(fs4.underline_count, 1);
    assert_eq!(fs4.dot_count, 1);
}

#[test]
fn jianpu_rhythm_underlines_and_dashes() {
    assert_eq!(
        duration_to_jianpu_rhythm(DurationKind::Quarter, 0),
        (0, 0, 0)
    );
    assert_eq!(
        duration_to_jianpu_rhythm(DurationKind::Eighth, 0),
        (1, 0, 0)
    );
    assert_eq!(
        duration_to_jianpu_rhythm(DurationKind::Sixteenth, 0),
        (2, 0, 0)
    );
    assert_eq!(
        duration_to_jianpu_rhythm(DurationKind::ThirtySecond, 0),
        (3, 0, 0)
    );
    assert_eq!(duration_to_jianpu_rhythm(DurationKind::Half, 0), (0, 1, 0));
    assert_eq!(duration_to_jianpu_rhythm(DurationKind::Whole, 0), (0, 3, 0));
}

#[test]
fn persistence_round_trip_and_missing_key_fallback() {
    let name = NonEmptyString::new("Demo").expect("name");
    let tb = make_timebase(120_000, 4, BeatUnit::Quarter);
    let mut project = Project::new(name, tb);

    let fallback = load_notation_studio_state(&project).expect("fallback");
    assert_eq!(fallback.schema_version, NOTATION_SCHEMA_VERSION);
    assert_eq!(fallback.jianpu_mode, JianpuMode::MovableDo);

    let state = NotationStudioState {
        schema_version: NOTATION_SCHEMA_VERSION,
        jianpu_mode: JianpuMode::FixedDo,
        concert_key: KeySignature::new(-2, ScaleMode::Major).expect("bb"),
        document: NotationDocument {
            title: String::from("Test Score"),
            ..NotationDocument::default()
        },
    };
    store_notation_studio_state(&mut project, &state).expect("store");
    let loaded = load_notation_studio_state(&project).expect("load");
    assert_eq!(loaded, state);
}

#[test]
fn persistence_corrupted_json_returns_typed_error() {
    let name = NonEmptyString::new("Bad").expect("name");
    let tb = make_timebase(120_000, 4, BeatUnit::Quarter);
    let mut project = Project::new(name, tb);
    project.extra_fields.insert(
        String::from(NOTATION_STUDIO_EXTENSION_KEY),
        serde_json::json!({ "broken": true }),
    );
    let err = load_notation_studio_state(&project).expect_err("corrupted error");
    assert!(matches!(err, NotationModelError::InvalidPersistence(_)));
}

#[test]
fn persistence_unsupported_schema_version_returns_error() {
    let name = NonEmptyString::new("Old").expect("name");
    let tb = make_timebase(120_000, 4, BeatUnit::Quarter);
    let mut project = Project::new(name, tb);
    let state = NotationStudioState {
        schema_version: 99,
        ..NotationStudioState::default()
    };
    let err = store_notation_studio_state(&mut project, &state).expect_err("bad schema");
    assert_eq!(err, NotationModelError::UnsupportedSchemaVersion(99));
}

#[test]
fn quantizer_rejects_invalid_pitch_and_zero_duration() {
    let map = make_constant_map(120_000, 4, BeatUnit::Quarter);
    let bad_pitch = [make_note(1, 0, 960, 128)];
    let err_p = quantize_notes_to_part(
        PartId(1),
        "Bad",
        InstrumentProfile::default(),
        &bad_pitch,
        &map,
        &BTreeMap::new(),
        QuantizerConfig::default(),
    )
    .expect_err("invalid pitch");
    assert_eq!(err_p, NotationModelError::InvalidMidiPitch(128));

    let bad_dur = [make_note(1, 0, 0, 60)];
    let err_d = quantize_notes_to_part(
        PartId(1),
        "Bad",
        InstrumentProfile::default(),
        &bad_dur,
        &map,
        &BTreeMap::new(),
        QuantizerConfig::default(),
    )
    .expect_err("zero dur");
    assert_eq!(err_d, NotationModelError::InvalidDuration(0));
}

#[test]
fn determinism_ten_repeated_runs_byte_identical() {
    let map = make_constant_map(128_000, 4, BeatUnit::Quarter);
    let notes: Vec<InputMidiNote> = (0_u64..120)
        .map(|i| make_note(i + 1, i * 320, 320, (55 + (i % 24)) as u8))
        .collect();
    let cfg = QuantizerConfig {
        clef_policy: ClefPolicy::GrandStaff { split_pitch: 60 },
        ..QuantizerConfig::default()
    };
    let baseline = quantize_notes_to_part(
        PartId(1),
        "Det",
        instrument_for_preset("Bb Trumpet", TranspositionPreset::Bb),
        &notes,
        &map,
        &BTreeMap::new(),
        cfg,
    )
    .expect("baseline");
    let baseline_json = serde_json::to_string(&baseline).expect("json");
    for _ in 0..9 {
        let again = quantize_notes_to_part(
            PartId(1),
            "Det",
            instrument_for_preset("Bb Trumpet", TranspositionPreset::Bb),
            &notes,
            &map,
            &BTreeMap::new(),
            cfg,
        )
        .expect("repeat");
        let again_json = serde_json::to_string(&again).expect("json");
        assert_eq!(again_json, baseline_json);
    }
}

#[test]
fn thousand_note_pipeline_completes_cleanly() {
    let map = make_constant_map(120_000, 4, BeatUnit::Quarter);
    let notes: Vec<InputMidiNote> = (0_u64..1000)
        .map(|i| make_note(i + 1, i * 240, 240, (48 + (i % 36)) as u8))
        .collect();
    let cfg = QuantizerConfig {
        clef_policy: ClefPolicy::GrandStaff { split_pitch: 60 },
        ..QuantizerConfig::default()
    };
    let part = quantize_notes_to_part(
        PartId(1),
        "Perf1000",
        InstrumentProfile::default(),
        &notes,
        &map,
        &BTreeMap::new(),
        cfg,
    )
    .expect("1000 notes");
    assert!(!part.measures.is_empty());
}
