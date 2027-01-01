use super::*;

fn make_note(
    note_id: u64,
    staff_index: u8,
    voice_index: u8,
    midi_pitch: u8,
    velocity: u8,
    written_start_tick: u64,
    written_duration_ticks: u64,
) -> ChordNoteInput {
    ChordNoteInput {
        note_id,
        staff_index,
        voice_index,
        midi_pitch,
        velocity,
        written_start_tick,
        written_duration_ticks,
        tied_continuation: false,
    }
}

#[test]
fn upward_and_downward_on_beat_roll_assignment() -> Result<(), String> {
    let chord = ArpeggioChordInput {
        chord_id: 101,
        notes: vec![
            make_note(3, 0, 0, 67, 90, 480, 480),
            make_note(1, 0, 0, 60, 90, 480, 480),
            make_note(2, 0, 0, 64, 90, 480, 480),
            make_note(4, 0, 0, 72, 90, 480, 480),
        ],
    };

    let up_spec = ArpeggioRollSpec {
        direction: ArpeggioDirection::Upward,
        timing_mode: SpreadTimingMode::TotalSpreadTicks(90),
        ..ArpeggioRollSpec::default()
    };
    let up_res = expand_arpeggio_roll(&chord, &up_spec).map_err(|e| e.message_zh())?;
    let up_pitches: Vec<u8> = up_res.notes.iter().map(|n| n.midi_pitch).collect();
    let up_starts: Vec<u64> = up_res
        .notes
        .iter()
        .map(|n| n.performed_start_tick)
        .collect();
    let up_durs: Vec<u64> = up_res
        .notes
        .iter()
        .map(|n| n.performed_duration_ticks)
        .collect();
    assert_eq!(up_pitches, vec![60, 64, 67, 72]);
    assert_eq!(up_starts, vec![480, 510, 540, 570]);
    assert_eq!(up_durs, vec![480, 450, 420, 390]);

    let down_spec = ArpeggioRollSpec {
        direction: ArpeggioDirection::Downward,
        timing_mode: SpreadTimingMode::TotalSpreadTicks(90),
        ..ArpeggioRollSpec::default()
    };
    let down_res = expand_arpeggio_roll(&chord, &down_spec).map_err(|e| e.message_zh())?;
    let down_pitches: Vec<u8> = down_res.notes.iter().map(|n| n.midi_pitch).collect();
    let down_starts: Vec<u64> = down_res
        .notes
        .iter()
        .map(|n| n.performed_start_tick)
        .collect();
    assert_eq!(down_pitches, vec![72, 67, 64, 60]);
    assert_eq!(down_starts, vec![480, 510, 540, 570]);
    Ok(())
}

#[test]
fn cross_staff_unified_independent_and_bidirectional_scopes() -> Result<(), String> {
    let chord = ArpeggioChordInput {
        chord_id: 202,
        notes: vec![
            make_note(10, 1, 0, 48, 84, 960, 480),
            make_note(11, 1, 0, 55, 84, 960, 480),
            make_note(12, 0, 0, 64, 88, 960, 480),
            make_note(13, 0, 0, 72, 88, 960, 480),
        ],
    };

    let unified_spec = ArpeggioRollSpec {
        direction: ArpeggioDirection::Upward,
        cross_staff: CrossStaffScope::CrossStaffUnified,
        timing_mode: SpreadTimingMode::PerStepNominalTicks(20),
        ..ArpeggioRollSpec::default()
    };
    let unified = expand_arpeggio_roll(&chord, &unified_spec).map_err(|e| e.message_zh())?;
    assert_eq!(unified.group_audits.len(), 1);
    assert_eq!(unified.group_audits[0].effective_spread_ticks, 60);
    let unified_starts: Vec<(u8, u64)> = unified
        .notes
        .iter()
        .map(|n| (n.midi_pitch, n.performed_start_tick))
        .collect();
    assert_eq!(
        unified_starts,
        vec![(48, 960), (55, 980), (64, 1000), (72, 1020)]
    );

    let per_staff_spec = ArpeggioRollSpec {
        direction: ArpeggioDirection::Upward,
        cross_staff: CrossStaffScope::PerStaffIndependent,
        timing_mode: SpreadTimingMode::TotalSpreadTicks(40),
        ..ArpeggioRollSpec::default()
    };
    let per_staff = expand_arpeggio_roll(&chord, &per_staff_spec).map_err(|e| e.message_zh())?;
    assert_eq!(per_staff.group_audits.len(), 2);
    let staff0: Vec<(u8, u64)> = per_staff
        .notes
        .iter()
        .filter(|n| n.staff_index == 0)
        .map(|n| (n.midi_pitch, n.performed_start_tick))
        .collect();
    let staff1: Vec<(u8, u64)> = per_staff
        .notes
        .iter()
        .filter(|n| n.staff_index == 1)
        .map(|n| (n.midi_pitch, n.performed_start_tick))
        .collect();
    assert_eq!(staff0, vec![(64, 960), (72, 1000)]);
    assert_eq!(staff1, vec![(48, 960), (55, 1000)]);

    let bidir_spec = ArpeggioRollSpec {
        cross_staff: CrossStaffScope::CrossStaffBidirectional {
            lower_direction: ArpeggioDirection::Upward,
            upper_direction: ArpeggioDirection::Downward,
            split_staff_index: 1,
        },
        timing_mode: SpreadTimingMode::TotalSpreadTicks(50),
        ..ArpeggioRollSpec::default()
    };
    let bidir = expand_arpeggio_roll(&chord, &bidir_spec).map_err(|e| e.message_zh())?;
    assert_eq!(bidir.group_audits.len(), 2);
    let upper_seq: Vec<(u8, u64)> = bidir
        .notes
        .iter()
        .filter(|n| n.staff_group_index == 0)
        .map(|n| (n.midi_pitch, n.performed_start_tick))
        .collect();
    let lower_seq: Vec<(u8, u64)> = bidir
        .notes
        .iter()
        .filter(|n| n.staff_group_index == 1)
        .map(|n| (n.midi_pitch, n.performed_start_tick))
        .collect();
    assert_eq!(upper_seq, vec![(72, 960), (64, 1010)]);
    assert_eq!(lower_seq, vec![(48, 960), (55, 1010)]);
    Ok(())
}

#[test]
fn before_beat_and_centered_alignment_boundary_policies() -> Result<(), String> {
    let chord_mid = ArpeggioChordInput {
        chord_id: 301,
        notes: vec![
            make_note(1, 0, 0, 60, 80, 240, 480),
            make_note(2, 0, 0, 64, 80, 240, 480),
            make_note(3, 0, 0, 67, 80, 240, 480),
        ],
    };

    let before_spec = ArpeggioRollSpec {
        alignment: BeatAlignmentPolicy::BeforeBeat,
        timing_mode: SpreadTimingMode::TotalSpreadTicks(60),
        ..ArpeggioRollSpec::default()
    };
    let before_res = expand_arpeggio_roll(&chord_mid, &before_spec).map_err(|e| e.message_zh())?;
    let before_starts: Vec<u64> = before_res
        .notes
        .iter()
        .map(|n| n.performed_start_tick)
        .collect();
    let before_offsets: Vec<i64> = before_res
        .notes
        .iter()
        .map(|n| n.onset_offset_ticks)
        .collect();
    assert_eq!(before_starts, vec![180, 210, 240]);
    assert_eq!(before_offsets, vec![-60, -30, 0]);
    assert_eq!(before_res.notes[0].performed_duration_ticks, 540);
    assert_eq!(before_res.notes[2].performed_duration_ticks, 480);

    let centered_spec = ArpeggioRollSpec {
        alignment: BeatAlignmentPolicy::CenteredOnBeat,
        timing_mode: SpreadTimingMode::TotalSpreadTicks(60),
        ..ArpeggioRollSpec::default()
    };
    let centered_res =
        expand_arpeggio_roll(&chord_mid, &centered_spec).map_err(|e| e.message_zh())?;
    let centered_starts: Vec<u64> = centered_res
        .notes
        .iter()
        .map(|n| n.performed_start_tick)
        .collect();
    assert_eq!(centered_starts, vec![210, 240, 270]);

    let chord_near_zero = ArpeggioChordInput {
        chord_id: 302,
        notes: vec![
            make_note(1, 0, 0, 60, 80, 20, 480),
            make_note(2, 0, 0, 64, 80, 20, 480),
            make_note(3, 0, 0, 67, 80, 20, 480),
        ],
    };

    let compress_spec = ArpeggioRollSpec {
        alignment: BeatAlignmentPolicy::BeforeBeat,
        pre_beat_boundary: PreBeatBoundaryPolicy::CompressPreBeatSpan,
        timing_mode: SpreadTimingMode::TotalSpreadTicks(80),
        ..ArpeggioRollSpec::default()
    };
    let compressed =
        expand_arpeggio_roll(&chord_near_zero, &compress_spec).map_err(|e| e.message_zh())?;
    assert!(compressed.group_audits[0].spread_adjusted_by_zero_boundary);
    assert_eq!(compressed.group_audits[0].effective_spread_ticks, 20);
    assert_eq!(compressed.notes[0].performed_start_tick, 0);
    assert_eq!(compressed.notes[2].performed_start_tick, 20);

    let shift_spec = ArpeggioRollSpec {
        alignment: BeatAlignmentPolicy::BeforeBeat,
        pre_beat_boundary: PreBeatBoundaryPolicy::ShiftToTimelineZero,
        timing_mode: SpreadTimingMode::TotalSpreadTicks(80),
        ..ArpeggioRollSpec::default()
    };
    let shifted =
        expand_arpeggio_roll(&chord_near_zero, &shift_spec).map_err(|e| e.message_zh())?;
    assert!(shifted.group_audits[0].spread_adjusted_by_zero_boundary);
    assert_eq!(shifted.notes[0].performed_start_tick, 0);
    assert_eq!(shifted.notes[2].performed_start_tick, 80);

    let reject_spec = ArpeggioRollSpec {
        alignment: BeatAlignmentPolicy::BeforeBeat,
        pre_beat_boundary: PreBeatBoundaryPolicy::RejectUnderflow,
        timing_mode: SpreadTimingMode::TotalSpreadTicks(80),
        ..ArpeggioRollSpec::default()
    };
    let err = expand_arpeggio_roll(&chord_near_zero, &reject_spec);
    assert!(matches!(
        err,
        Err(ArpeggioRollError::PreBeatUnderflow {
            chord_id: 302,
            written_start_tick: 20,
            required_pre_beat_ticks: 80
        })
    ));
    Ok(())
}

#[test]
fn duration_compression_ratio_and_min_duration_guard() -> Result<(), String> {
    let short_chord = ArpeggioChordInput {
        chord_id: 401,
        notes: vec![
            make_note(1, 0, 0, 60, 96, 480, 100),
            make_note(2, 0, 0, 64, 96, 480, 100),
            make_note(3, 0, 0, 67, 96, 480, 100),
        ],
    };

    let guard_spec = ArpeggioRollSpec {
        timing_mode: SpreadTimingMode::TotalSpreadTicks(200),
        duration_policy: DurationCompressionPolicy {
            end_policy: DurationEndPolicy::PreserveWrittenEnd,
            compression_ratio_permille: 1000,
            max_spread_ratio_permille: 900,
            min_note_duration_ticks: 40,
            extend_pre_beat_to_written_end: true,
        },
        ..ArpeggioRollSpec::default()
    };
    let guarded = expand_arpeggio_roll(&short_chord, &guard_spec).map_err(|e| e.message_zh())?;
    assert!(guarded.group_audits[0].spread_compressed_by_duration);
    assert_eq!(guarded.group_audits[0].effective_spread_ticks, 60);
    assert!(
        guarded
            .notes
            .iter()
            .all(|n| n.performed_duration_ticks >= 40)
    );

    let scaled_spec = ArpeggioRollSpec {
        timing_mode: SpreadTimingMode::TotalSpreadTicks(40),
        duration_policy: DurationCompressionPolicy {
            end_policy: DurationEndPolicy::ScaleByCompressionRatio,
            compression_ratio_permille: 250,
            max_spread_ratio_permille: 800,
            min_note_duration_ticks: 30,
            extend_pre_beat_to_written_end: false,
        },
        ..ArpeggioRollSpec::default()
    };
    let scaled = expand_arpeggio_roll(&short_chord, &scaled_spec).map_err(|e| e.message_zh())?;
    assert_eq!(scaled.group_audits[0].min_duration_guard_hits, 3);
    assert!(
        scaled
            .notes
            .iter()
            .all(|n| n.performed_duration_ticks == 30 && n.duration_clamped_to_min)
    );
    Ok(())
}

#[test]
fn nonlinear_accelerando_ritardando_and_ease_in_out_curves() -> Result<(), String> {
    let chord = ArpeggioChordInput {
        chord_id: 501,
        notes: vec![
            make_note(1, 0, 0, 48, 85, 960, 960),
            make_note(2, 0, 0, 52, 85, 960, 960),
            make_note(3, 0, 0, 55, 85, 960, 960),
            make_note(4, 0, 0, 60, 85, 960, 960),
            make_note(5, 0, 0, 64, 85, 960, 960),
        ],
    };

    let accel_spec = ArpeggioRollSpec {
        timing_mode: SpreadTimingMode::TotalSpreadTicks(200),
        curve: SpreadCurve::Accelerando { curvature: 2.5 },
        ..ArpeggioRollSpec::default()
    };
    let accel = expand_arpeggio_roll(&chord, &accel_spec).map_err(|e| e.message_zh())?;
    let accel_gaps: Vec<u64> = accel
        .notes
        .windows(2)
        .map(|w| w[1].performed_start_tick - w[0].performed_start_tick)
        .collect();
    assert!(accel_gaps[0] > accel_gaps[1]);
    assert!(accel_gaps[1] > accel_gaps[2]);
    assert!(accel_gaps[2] > accel_gaps[3]);

    let rit_spec = ArpeggioRollSpec {
        timing_mode: SpreadTimingMode::TotalSpreadTicks(200),
        curve: SpreadCurve::Ritardando { curvature: 2.5 },
        ..ArpeggioRollSpec::default()
    };
    let rit = expand_arpeggio_roll(&chord, &rit_spec).map_err(|e| e.message_zh())?;
    let rit_gaps: Vec<u64> = rit
        .notes
        .windows(2)
        .map(|w| w[1].performed_start_tick - w[0].performed_start_tick)
        .collect();
    assert!(rit_gaps[0] < rit_gaps[1]);
    assert!(rit_gaps[1] < rit_gaps[2]);
    assert!(rit_gaps[2] < rit_gaps[3]);

    let ease_spec = ArpeggioRollSpec {
        timing_mode: SpreadTimingMode::TotalSpreadTicks(200),
        curve: SpreadCurve::EaseInOut { curvature: 2.0 },
        ..ArpeggioRollSpec::default()
    };
    let ease = expand_arpeggio_roll(&chord, &ease_spec).map_err(|e| e.message_zh())?;
    assert_eq!(ease.notes[0].performed_start_tick, 960);
    assert_eq!(ease.notes[2].performed_start_tick, 1060);
    assert_eq!(ease.notes[4].performed_start_tick, 1160);
    Ok(())
}

#[test]
fn bidirectional_ping_pong_tied_skip_and_velocity_ramp() -> Result<(), String> {
    let mut tied_note = make_note(9, 0, 0, 76, 80, 480, 480);
    tied_note.tied_continuation = true;

    let chord = ArpeggioChordInput {
        chord_id: 601,
        notes: vec![
            make_note(1, 0, 0, 60, 70, 480, 480),
            make_note(2, 0, 0, 64, 70, 480, 480),
            make_note(3, 0, 0, 67, 70, 480, 480),
            tied_note,
        ],
    };

    let spec = ArpeggioRollSpec {
        direction: ArpeggioDirection::UpThenDown,
        timing_mode: SpreadTimingMode::TotalSpreadTicks(120),
        velocity_ramp_delta: 20,
        skip_tied_continuations: true,
        ..ArpeggioRollSpec::default()
    };
    let res = expand_arpeggio_roll(&chord, &spec).map_err(|e| e.message_zh())?;
    assert_eq!(res.skipped_tied_note_ids, vec![9]);
    let pitches: Vec<u8> = res.notes.iter().map(|n| n.midi_pitch).collect();
    let vels: Vec<u8> = res.notes.iter().map(|n| n.velocity).collect();
    assert_eq!(pitches, vec![60, 64, 67, 64, 60]);
    assert_eq!(vels, vec![70, 75, 80, 85, 90]);

    let outward_spec = ArpeggioRollSpec {
        direction: ArpeggioDirection::BidirectionalOutward,
        timing_mode: SpreadTimingMode::TotalSpreadTicks(60),
        skip_tied_continuations: true,
        ..ArpeggioRollSpec::default()
    };
    let outward = expand_arpeggio_roll(&chord, &outward_spec).map_err(|e| e.message_zh())?;
    let outward_pitches: Vec<u8> = outward.notes.iter().map(|n| n.midi_pitch).collect();
    assert_eq!(outward_pitches, vec![64, 67, 60]);

    let inward_spec = ArpeggioRollSpec {
        direction: ArpeggioDirection::BidirectionalInward,
        timing_mode: SpreadTimingMode::TotalSpreadTicks(60),
        skip_tied_continuations: true,
        ..ArpeggioRollSpec::default()
    };
    let inward = expand_arpeggio_roll(&chord, &inward_spec).map_err(|e| e.message_zh())?;
    let inward_pitches: Vec<u8> = inward.notes.iter().map(|n| n.midi_pitch).collect();
    assert_eq!(inward_pitches, vec![60, 67, 64]);
    Ok(())
}

#[test]
fn deterministic_permutation_invariance_events_and_zh_errors() -> Result<(), String> {
    let notes_a = vec![
        make_note(101, 1, 0, 48, 82, 480, 480),
        make_note(102, 1, 0, 55, 84, 480, 480),
        make_note(103, 0, 0, 64, 86, 480, 480),
        make_note(104, 0, 0, 72, 90, 480, 480),
    ];
    let notes_b = vec![notes_a[3], notes_a[1], notes_a[0], notes_a[2]];

    let chord_a = ArpeggioChordInput {
        chord_id: 701,
        notes: notes_a,
    };
    let chord_b = ArpeggioChordInput {
        chord_id: 701,
        notes: notes_b,
    };

    let spec = ArpeggioRollSpec {
        direction: ArpeggioDirection::Upward,
        cross_staff: CrossStaffScope::CrossStaffUnified,
        alignment: BeatAlignmentPolicy::OnBeat,
        timing_mode: SpreadTimingMode::TotalSpreadTicks(90),
        curve: SpreadCurve::Accelerando { curvature: 1.8 },
        velocity_ramp_delta: 12,
        ..ArpeggioRollSpec::default()
    };

    let batch =
        expand_score_arpeggio_batch(&[chord_a, chord_b], &spec).map_err(|e| e.message_zh())?;
    assert_eq!(batch.len(), 2);
    assert_eq!(batch[0].notes, batch[1].notes);
    assert_eq!(batch[0].digest_fnv1a64, batch[1].digest_fnv1a64);
    assert_ne!(batch[0].digest_fnv1a64, 0);

    let events = flatten_midi_events(&batch[0]).map_err(|e| e.message_zh())?;
    assert_eq!(events.len(), 8);
    assert!(events.windows(2).all(|w| w[0].tick <= w[1].tick));
    assert_eq!(events[0].kind, ScheduledEventKind::NoteOn);
    assert_eq!(events[7].kind, ScheduledEventKind::NoteOff);

    let err_cases = vec![
        expand_arpeggio_roll(
            &ArpeggioChordInput {
                chord_id: 1,
                notes: Vec::new(),
            },
            &spec,
        ),
        expand_arpeggio_roll(
            &ArpeggioChordInput {
                chord_id: 2,
                notes: vec![make_note(1, 0, 0, 128, 80, 480, 240)],
            },
            &spec,
        ),
        expand_arpeggio_roll(
            &ArpeggioChordInput {
                chord_id: 3,
                notes: vec![make_note(1, 0, 0, 60, 0, 480, 240)],
            },
            &spec,
        ),
        expand_arpeggio_roll(
            &ArpeggioChordInput {
                chord_id: 4,
                notes: vec![make_note(1, 0, 0, 60, 80, 480, 0)],
            },
            &spec,
        ),
        expand_arpeggio_roll(
            &ArpeggioChordInput {
                chord_id: 5,
                notes: vec![
                    make_note(1, 0, 0, 60, 80, 480, 240),
                    make_note(2, 0, 0, 64, 80, 500, 240),
                ],
            },
            &spec,
        ),
        expand_arpeggio_roll(
            &ArpeggioChordInput {
                chord_id: 6,
                notes: vec![make_note(1, 0, 0, 60, 80, 480, 240)],
            },
            &ArpeggioRollSpec {
                curve: SpreadCurve::Accelerando { curvature: 0.5 },
                ..spec
            },
        ),
    ];

    for case in err_cases {
        let Err(err) = case else {
            return Err(String::from("预期返回参数校验错误，实际却返回成功"));
        };
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }
    Ok(())
}
