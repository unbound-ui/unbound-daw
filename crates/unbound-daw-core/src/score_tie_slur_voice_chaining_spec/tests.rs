use super::{
    NoteSlice, SpelledPitch, StaffVoiceId, TieChainPolicy, TieChainViolationCode, TieDirection,
    TieFlag, chain_tied_notes, format_errors_zh, render_report_summary_zh,
    resolve_system_break_split,
};
use std::collections::BTreeMap;

fn make_pitch(midi_note: u8, step: char, alter: i8, octave: i8) -> SpelledPitch {
    SpelledPitch {
        midi_note,
        step,
        alter,
        octave,
    }
}

fn make_slice(
    slice_id: u64,
    measure_index: u32,
    start_tick_in_measure: u64,
    absolute_start_tick: u64,
    duration_ticks: u64,
    pitch: SpelledPitch,
    voice: StaffVoiceId,
    tie_flag: TieFlag,
    source_note_id: Option<u64>,
) -> NoteSlice {
    NoteSlice {
        slice_id,
        measure_index,
        start_tick_in_measure,
        duration_ticks,
        absolute_start_tick,
        pitch,
        voice,
        tie_flag,
        tie_direction: TieDirection::Auto,
        source_note_id,
    }
}

#[test]
fn chains_three_measure_tie_and_conserves_ticks() {
    let voice = StaffVoiceId::new(1, 0, 1);
    let c4 = make_pitch(60, 'C', 0, 4);
    let d4 = make_pitch(62, 'D', 0, 4);

    let slices = vec![
        make_slice(1, 1, 2880, 2880, 960, c4, voice, TieFlag::Start, Some(100)),
        make_slice(2, 2, 0, 3840, 3840, c4, voice, TieFlag::Continue, Some(100)),
        make_slice(3, 3, 0, 7680, 960, c4, voice, TieFlag::Stop, Some(100)),
        make_slice(4, 3, 960, 8640, 960, d4, voice, TieFlag::None, Some(101)),
    ];

    let report = chain_tied_notes(&slices, &TieChainPolicy::default());
    assert!(report.is_ok());
    let Ok(report) = report else {
        return;
    };

    assert_eq!(report.chains.len(), 1);
    assert_eq!(report.cross_measure_chain_count, 1);
    assert_eq!(report.unlinked_slice_ids, vec![4]);
    assert!(report.conserved_ticks);
    assert_eq!(report.total_input_ticks, 6720);
    assert_eq!(report.total_output_ticks, 6720);

    let chain = &report.chains[0];
    assert_eq!(chain.slice_ids, vec![1, 2, 3]);
    assert_eq!(chain.start_measure, 1);
    assert_eq!(chain.end_measure, 3);
    assert_eq!(chain.total_duration_ticks, 5760);
    assert_eq!(chain.segment_count, 3);
    assert!(chain.crosses_measure_boundary);
    assert_eq!(report.voice_chain_counts.get(&voice), Some(&1));

    let summary = render_report_summary_zh(&report);
    assert!(summary.contains("延音链数量：1"));
    assert!(summary.contains("时值守恒：是"));
}

#[test]
fn rejects_voice_and_staff_and_part_mismatch() {
    let c4 = make_pitch(60, 'C', 0, 4);
    let slices_voice = vec![
        make_slice(
            1,
            1,
            2880,
            2880,
            960,
            c4,
            StaffVoiceId::new(1, 0, 1),
            TieFlag::Start,
            None,
        ),
        make_slice(
            2,
            2,
            0,
            3840,
            960,
            c4,
            StaffVoiceId::new(1, 0, 2),
            TieFlag::Stop,
            None,
        ),
    ];
    let err = chain_tied_notes(&slices_voice, &TieChainPolicy::default());
    assert!(err.is_err());
    if let Err(errs) = err {
        assert!(
            errs.iter()
                .any(|e| e.code == TieChainViolationCode::VoiceMismatch)
        );
        assert!(format_errors_zh(&errs).contains("声部不匹配"));
    }

    let slices_staff = vec![
        make_slice(
            1,
            1,
            2880,
            2880,
            960,
            c4,
            StaffVoiceId::new(1, 0, 1),
            TieFlag::Start,
            None,
        ),
        make_slice(
            2,
            2,
            0,
            3840,
            960,
            c4,
            StaffVoiceId::new(1, 1, 1),
            TieFlag::Stop,
            None,
        ),
    ];
    let err = chain_tied_notes(&slices_staff, &TieChainPolicy::default());
    assert!(err.is_err());
    if let Err(errs) = err {
        assert!(
            errs.iter()
                .any(|e| e.code == TieChainViolationCode::StaffMismatch)
        );
    }

    let slices_part = vec![
        make_slice(
            1,
            1,
            2880,
            2880,
            960,
            c4,
            StaffVoiceId::new(1, 0, 1),
            TieFlag::Start,
            None,
        ),
        make_slice(
            2,
            2,
            0,
            3840,
            960,
            c4,
            StaffVoiceId::new(2, 0, 1),
            TieFlag::Stop,
            None,
        ),
    ];
    let err = chain_tied_notes(&slices_part, &TieChainPolicy::default());
    assert!(err.is_err());
    if let Err(errs) = err {
        assert!(
            errs.iter()
                .any(|e| e.code == TieChainViolationCode::PartMismatch)
        );
    }
}

#[test]
fn handles_enharmonic_policy_toggle() {
    let voice = StaffVoiceId::new(1, 0, 1);
    let c_sharp = make_pitch(61, 'C', 1, 4);
    let d_flat = make_pitch(61, 'D', -1, 4);
    let slices = vec![
        make_slice(1, 1, 2880, 2880, 960, c_sharp, voice, TieFlag::Start, None),
        make_slice(2, 2, 0, 3840, 960, d_flat, voice, TieFlag::Stop, None),
    ];

    let strict_res = chain_tied_notes(&slices, &TieChainPolicy::default());
    assert!(strict_res.is_err());
    if let Err(errs) = strict_res {
        assert!(
            errs.iter()
                .any(|e| e.code == TieChainViolationCode::EnharmonicMismatch)
        );
    }

    let lenient_policy = TieChainPolicy {
        allow_enharmonic_match: true,
        ..TieChainPolicy::default()
    };
    let lenient_res = chain_tied_notes(&slices, &lenient_policy);
    assert!(lenient_res.is_ok());
    if let Ok(report) = lenient_res {
        assert_eq!(report.chains[0].total_duration_ticks, 1920);
    }
}

#[test]
fn detects_dangling_stop_and_unclosed_start() {
    let voice = StaffVoiceId::new(1, 0, 1);
    let g4 = make_pitch(67, 'G', 0, 4);

    let dangling = vec![make_slice(1, 1, 0, 0, 960, g4, voice, TieFlag::Stop, None)];
    let res = chain_tied_notes(&dangling, &TieChainPolicy::default());
    assert!(res.is_err());
    if let Err(errs) = res {
        assert!(
            errs.iter()
                .any(|e| e.code == TieChainViolationCode::DanglingTieStop)
        );
    }

    let unclosed = vec![make_slice(
        2,
        1,
        2880,
        2880,
        960,
        g4,
        voice,
        TieFlag::Start,
        None,
    )];
    let res = chain_tied_notes(&unclosed, &TieChainPolicy::default());
    assert!(res.is_err());
    if let Err(errs) = res {
        assert!(
            errs.iter()
                .any(|e| e.code == TieChainViolationCode::UnclosedTieStart)
        );
    }
}

#[test]
fn rejects_discontinuous_timing_and_source_conflict() {
    let voice = StaffVoiceId::new(1, 0, 1);
    let e4 = make_pitch(64, 'E', 0, 4);

    let gap_slices = vec![
        make_slice(1, 1, 2880, 2880, 960, e4, voice, TieFlag::Start, Some(10)),
        make_slice(2, 2, 120, 3960, 960, e4, voice, TieFlag::Stop, Some(10)),
    ];
    let res = chain_tied_notes(&gap_slices, &TieChainPolicy::default());
    assert!(res.is_err());
    if let Err(errs) = res {
        assert!(
            errs.iter()
                .any(|e| e.code == TieChainViolationCode::DiscontinuousTiming)
        );
    }

    let conflict_slices = vec![
        make_slice(1, 1, 2880, 2880, 960, e4, voice, TieFlag::Start, Some(10)),
        make_slice(2, 2, 0, 3840, 960, e4, voice, TieFlag::Stop, Some(11)),
    ];
    let res = chain_tied_notes(&conflict_slices, &TieChainPolicy::default());
    assert!(res.is_err());
    if let Err(errs) = res {
        assert!(
            errs.iter()
                .any(|e| e.code == TieChainViolationCode::SourceNoteConflict)
        );
    }
}

#[test]
fn rejects_duplicate_id_and_invalid_pitch_and_zero_duration() {
    let voice = StaffVoiceId::new(1, 0, 1);
    let bad_pitch = make_pitch(130, 'H', 3, 10);
    let c4 = make_pitch(60, 'C', 0, 4);

    let slices = vec![
        make_slice(1, 1, 0, 0, 960, c4, voice, TieFlag::None, None),
        make_slice(1, 1, 960, 960, 960, c4, voice, TieFlag::None, None),
        make_slice(2, 1, 1920, 1920, 0, c4, voice, TieFlag::None, None),
        make_slice(3, 1, 2880, 2880, 960, bad_pitch, voice, TieFlag::None, None),
    ];

    let res = chain_tied_notes(&slices, &TieChainPolicy::default());
    assert!(res.is_err());
    if let Err(errs) = res {
        assert!(
            errs.iter()
                .any(|e| e.code == TieChainViolationCode::DuplicateSliceId)
        );
        assert!(
            errs.iter()
                .any(|e| e.code == TieChainViolationCode::ZeroDuration)
        );
        assert!(
            errs.iter()
                .any(|e| e.code == TieChainViolationCode::InvalidPitch)
        );
    }
}

#[test]
fn resolves_system_break_tie_split_offsets() {
    let voice = StaffVoiceId::new(1, 0, 1);
    let a4 = make_pitch(69, 'A', 0, 4);
    let slices = vec![
        make_slice(10, 4, 2880, 14400, 960, a4, voice, TieFlag::Start, Some(50)),
        make_slice(11, 5, 0, 15360, 960, a4, voice, TieFlag::Stop, Some(50)),
    ];

    let report = chain_tied_notes(&slices, &TieChainPolicy::default());
    assert!(report.is_ok());
    let Ok(report) = report else {
        return;
    };

    let mut measure_to_system = BTreeMap::new();
    measure_to_system.insert(4, 1);
    measure_to_system.insert(5, 2);

    let slices_by_id: BTreeMap<u64, NoteSlice> =
        slices.into_iter().map(|s| (s.slice_id, s)).collect();

    let split = resolve_system_break_split(&report.chains[0], &measure_to_system, &slices_by_id);
    assert!(split.is_ok());
    if let Ok(segments) = split {
        assert_eq!(segments.len(), 1);
        assert_eq!(segments[0].from_system, 1);
        assert_eq!(segments[0].to_system, 2);
        assert!((segments[0].leading_end_offset_sp - 0.6).abs() < 1e-9);
        assert!((segments[0].trailing_start_offset_sp + 0.5).abs() < 1e-9);
    }
}

#[test]
fn rejects_chain_segment_limit_and_cross_measure_when_disabled() {
    let voice = StaffVoiceId::new(1, 0, 1);
    let f4 = make_pitch(65, 'F', 0, 4);
    let slices = vec![
        make_slice(1, 1, 2880, 2880, 960, f4, voice, TieFlag::Start, None),
        make_slice(2, 2, 0, 3840, 3840, f4, voice, TieFlag::Continue, None),
        make_slice(3, 3, 0, 7680, 960, f4, voice, TieFlag::Stop, None),
    ];

    let policy = TieChainPolicy {
        allow_cross_measure: false,
        max_chain_segments: 2,
        ..TieChainPolicy::default()
    };

    let res = chain_tied_notes(&slices, &policy);
    assert!(res.is_err());
    if let Err(errs) = res {
        assert!(
            errs.iter()
                .any(|e| e.code == TieChainViolationCode::CrossMeasureDisallowed)
        );
        assert!(
            errs.iter()
                .any(|e| e.code == TieChainViolationCode::ChainSegmentLimitExceeded)
        );
    }
}
