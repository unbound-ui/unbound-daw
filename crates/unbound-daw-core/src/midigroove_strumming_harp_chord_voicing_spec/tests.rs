use std::collections::BTreeMap;

use super::*;

fn sample_six_string_chord() -> Vec<VoicingStringNote> {
    vec![
        VoicingStringNote {
            string_index: 1,
            midi_note: 40,
            base_velocity: 96,
            duration_ticks: 960,
        },
        VoicingStringNote {
            string_index: 2,
            midi_note: 47,
            base_velocity: 96,
            duration_ticks: 960,
        },
        VoicingStringNote {
            string_index: 3,
            midi_note: 52,
            base_velocity: 96,
            duration_ticks: 960,
        },
        VoicingStringNote {
            string_index: 4,
            midi_note: 56,
            base_velocity: 96,
            duration_ticks: 960,
        },
        VoicingStringNote {
            string_index: 5,
            midi_note: 59,
            base_velocity: 96,
            duration_ticks: 960,
        },
        VoicingStringNote {
            string_index: 6,
            midi_note: 64,
            base_velocity: 96,
            duration_ticks: 960,
        },
    ]
}

fn default_request(notes: Vec<VoicingStringNote>) -> StrumHarpVoicingRequest {
    StrumHarpVoicingRequest {
        notes,
        direction: StrumDirectionMode::Down,
        constraints: VoicingConstraints {
            min_strings: 1,
            max_strings: 12,
            max_polyphony: 12,
            sort_policy: VoicingSortPolicy::AscendingPitch,
            suppress_duplicate_string: true,
        },
        timing: TimingSpec {
            total_spread_ticks: 240,
            min_step_ticks: 0,
            max_step_ticks: 0,
            clip_duration_ticks: 1920,
            distribution: TimingDistributionCurve::Linear,
            truncate_note_to_clip: true,
        },
        velocity_ramp: VelocityRampCurve::Flat,
        harp_policy: HarpVoicingPolicy::disabled(),
        humanize: HumanizeSpec {
            seed: 42,
            timing_jitter_ticks: 0,
            velocity_jitter: 0,
            preserve_first_note_anchor: true,
        },
    }
}

#[test]
fn test_strum_directions_and_sort_policies() -> Result<(), String> {
    let mut down_req = default_request(sample_six_string_chord());
    let down_res = generate_strum_harp_voicing(&down_req).map_err(|e| e.to_string())?;
    let down_pitches: Vec<u8> = down_res.events.iter().map(|e| e.midi_note).collect();
    assert_eq!(down_pitches, vec![40, 47, 52, 56, 59, 64]);
    assert_eq!(
        down_res.audit.effective_direction,
        ResolvedStrumDirection::Down
    );

    down_req.direction = StrumDirectionMode::Up;
    let up_res = generate_strum_harp_voicing(&down_req).map_err(|e| e.to_string())?;
    let up_pitches: Vec<u8> = up_res.events.iter().map(|e| e.midi_note).collect();
    assert_eq!(up_pitches, vec![64, 59, 56, 52, 47, 40]);
    assert_eq!(up_res.audit.effective_direction, ResolvedStrumDirection::Up);

    down_req.direction = StrumDirectionMode::Alternate {
        strum_index: 1,
        start_down: true,
    };
    let alt_up = generate_strum_harp_voicing(&down_req).map_err(|e| e.to_string())?;
    assert_eq!(alt_up.audit.effective_direction, ResolvedStrumDirection::Up);
    assert_eq!(
        alt_up
            .events
            .iter()
            .map(|e| e.midi_note)
            .collect::<Vec<_>>(),
        up_pitches
    );

    down_req.direction = StrumDirectionMode::Alternate {
        strum_index: 1,
        start_down: false,
    };
    let alt_down = generate_strum_harp_voicing(&down_req).map_err(|e| e.to_string())?;
    assert_eq!(
        alt_down.audit.effective_direction,
        ResolvedStrumDirection::Down
    );

    down_req.direction = StrumDirectionMode::CenterOut;
    let center_res = generate_strum_harp_voicing(&down_req).map_err(|e| e.to_string())?;
    let center_pitches: Vec<u8> = center_res.events.iter().map(|e| e.midi_note).collect();
    assert_eq!(center_pitches, vec![56, 52, 59, 47, 64, 40]);
    assert_eq!(
        center_res.audit.effective_direction,
        ResolvedStrumDirection::CenterOut
    );

    down_req.direction = StrumDirectionMode::DeterministicShuffle { seed: 20270101 };
    let shuf_a = generate_strum_harp_voicing(&down_req).map_err(|e| e.to_string())?;
    let shuf_b = generate_strum_harp_voicing(&down_req).map_err(|e| e.to_string())?;
    assert_eq!(shuf_a.events, shuf_b.events);
    assert_eq!(
        shuf_a.audit.effective_direction,
        ResolvedStrumDirection::DeterministicShuffle
    );

    let mut desc_req = default_request(sample_six_string_chord());
    desc_req.constraints.sort_policy = VoicingSortPolicy::DescendingPitch;
    let desc_res = generate_strum_harp_voicing(&desc_req).map_err(|e| e.to_string())?;
    assert_eq!(
        desc_res
            .events
            .iter()
            .map(|e| e.midi_note)
            .collect::<Vec<_>>(),
        vec![64, 59, 56, 52, 47, 40]
    );

    let mut raw_notes = sample_six_string_chord();
    raw_notes.reverse();
    let mut preserve_req = default_request(raw_notes);
    preserve_req.constraints.sort_policy = VoicingSortPolicy::PreserveStringOrder;
    let preserve_res = generate_strum_harp_voicing(&preserve_req).map_err(|e| e.to_string())?;
    assert_eq!(
        preserve_res
            .events
            .iter()
            .map(|e| e.string_index)
            .collect::<Vec<_>>(),
        vec![1, 2, 3, 4, 5, 6]
    );
    Ok(())
}

#[test]
fn test_timing_curves_monotonicity_and_clamping() -> Result<(), String> {
    let curves = [
        TimingDistributionCurve::Linear,
        TimingDistributionCurve::Accelerating,
        TimingDistributionCurve::Decelerating,
        TimingDistributionCurve::SCurve,
    ];
    for curve in curves {
        let mut prev = 0_u128;
        for step in 0..=20_u128 {
            let p = step * 50_000;
            let val = evaluate_timing_curve_ppm(curve, p);
            assert!(val >= prev);
            assert!(val <= 1_000_000);
            prev = val;
        }
        assert_eq!(evaluate_timing_curve_ppm(curve, 0), 0);
        assert_eq!(evaluate_timing_curve_ppm(curve, 1_000_000), 1_000_000);
    }

    assert!(
        evaluate_timing_curve_ppm(TimingDistributionCurve::Accelerating, 500_000)
            > evaluate_timing_curve_ppm(TimingDistributionCurve::Linear, 500_000)
    );
    assert!(
        evaluate_timing_curve_ppm(TimingDistributionCurve::Decelerating, 500_000)
            < evaluate_timing_curve_ppm(TimingDistributionCurve::Linear, 500_000)
    );
    assert_eq!(
        evaluate_timing_curve_ppm(TimingDistributionCurve::SCurve, 500_000),
        500_000
    );

    let mut req = default_request(sample_six_string_chord());
    req.timing.total_spread_ticks = 300;
    req.timing.clip_duration_ticks = 400;
    req.timing.min_step_ticks = 40;
    req.timing.max_step_ticks = 80;
    req.timing.distribution = TimingDistributionCurve::SCurve;
    req.timing.truncate_note_to_clip = true;

    let res = generate_strum_harp_voicing(&req).map_err(|e| e.to_string())?;
    for pair in res.events.windows(2) {
        assert!(pair[1].offset_ticks >= pair[0].offset_ticks);
        assert!(pair[1].offset_ticks <= req.timing.total_spread_ticks);
    }
    for ev in &res.events {
        assert!(ev.offset_ticks + ev.duration_ticks <= req.timing.clip_duration_ticks);
        assert!(ev.duration_ticks >= 1);
    }
    assert!(res.audit.total_spread_actual_ticks <= req.timing.total_spread_ticks);
    assert!(res.audit.min_gap_ticks.is_some());
    assert!(res.audit.max_gap_ticks.is_some());

    req.timing.truncate_note_to_clip = false;
    let no_trunc = generate_strum_harp_voicing(&req).map_err(|e| e.to_string())?;
    assert_eq!(no_trunc.events[0].duration_ticks, 960);
    Ok(())
}

#[test]
fn test_velocity_ramps_and_decay_curves() -> Result<(), String> {
    let mut cresc = default_request(sample_six_string_chord());
    cresc.velocity_ramp = VelocityRampCurve::Crescendo {
        start_bps: 6_000,
        end_bps: 12_000,
    };
    let cresc_res = generate_strum_harp_voicing(&cresc).map_err(|e| e.to_string())?;
    assert!(cresc_res.events[0].velocity < cresc_res.events[5].velocity);

    let mut decresc = default_request(sample_six_string_chord());
    decresc.velocity_ramp = VelocityRampCurve::Decrescendo {
        start_bps: 12_000,
        end_bps: 5_000,
    };
    let decresc_res = generate_strum_harp_voicing(&decresc).map_err(|e| e.to_string())?;
    assert!(decresc_res.events[0].velocity > decresc_res.events[5].velocity);

    let mut arch = default_request(sample_six_string_chord());
    arch.velocity_ramp = VelocityRampCurve::ArchPeak {
        edge_bps: 6_000,
        peak_bps: 12_000,
    };
    let arch_res = generate_strum_harp_voicing(&arch).map_err(|e| e.to_string())?;
    assert!(arch_res.events[2].velocity > arch_res.events[0].velocity);
    assert!(arch_res.events[2].velocity > arch_res.events[5].velocity);

    let mut decay = default_request(sample_six_string_chord());
    decay.velocity_ramp = VelocityRampCurve::ExponentialDecay {
        decay_per_step_bps: 8_000,
        floor_bps: 4_000,
    };
    let decay_res = generate_strum_harp_voicing(&decay).map_err(|e| e.to_string())?;
    for pair in decay_res.events.windows(2) {
        assert!(pair[1].velocity <= pair[0].velocity);
    }
    assert_eq!(
        decay_res.audit.min_velocity,
        Some(decay_res.events[5].velocity)
    );
    assert_eq!(
        decay_res.audit.max_velocity,
        Some(decay_res.events[0].velocity)
    );
    Ok(())
}

#[test]
fn test_harp_pedal_board_enharmonic_conflicts_and_suppression() -> Result<(), String> {
    let mut entries = BTreeMap::new();
    entries.insert(DiatonicLetter::C, HarpPedalPosition::Sharp);
    entries.insert(DiatonicLetter::D, HarpPedalPosition::Flat);
    entries.insert(DiatonicLetter::E, HarpPedalPosition::Sharp);
    let mut board = HarpPedalBoard::from_map(entries);
    assert_eq!(
        board.pedal_position(DiatonicLetter::C),
        HarpPedalPosition::Sharp
    );
    assert_eq!(
        board.pedal_position(DiatonicLetter::A),
        HarpPedalPosition::Natural
    );

    let conflicts = board.detect_enharmonic_conflicts();
    assert_eq!(conflicts.len(), 2);
    assert_eq!(conflicts[0].pitch_class, 1);
    assert_eq!(
        conflicts[0].letters,
        vec![DiatonicLetter::C, DiatonicLetter::D]
    );
    assert_eq!(conflicts[1].pitch_class, 5);
    assert_eq!(
        conflicts[1].letters,
        vec![DiatonicLetter::E, DiatonicLetter::F]
    );

    let c_sharp_4 = board
        .map_diatonic_string(DiatonicLetter::C, 4)
        .map_err(|e| e.to_string())?;
    let d_flat_4 = board
        .map_diatonic_string(DiatonicLetter::D, 4)
        .map_err(|e| e.to_string())?;
    assert_eq!(c_sharp_4, 61);
    assert_eq!(d_flat_4, 61);

    board.set_pedal(DiatonicLetter::B, HarpPedalPosition::Flat);
    assert_eq!(board.pitch_class_for_letter(DiatonicLetter::B), 10);
    let up_snap = board
        .snap_midi_note(60, HarpSnapMode::UpwardPedalTone)
        .map_err(|e| e.to_string())?;
    assert_eq!(up_snap, 61);
    let down_snap = board
        .snap_midi_note(60, HarpSnapMode::DownwardPedalTone)
        .map_err(|e| e.to_string())?;
    assert_eq!(down_snap, 58);
    let near_snap = board
        .snap_midi_note(60, HarpSnapMode::NearestPedalTone)
        .map_err(|e| e.to_string())?;
    assert_eq!(near_snap, 61);

    let mut req = default_request(vec![
        VoicingStringNote {
            string_index: 1,
            midi_note: 61,
            base_velocity: 90,
            duration_ticks: 480,
        },
        VoicingStringNote {
            string_index: 1,
            midi_note: 65,
            base_velocity: 90,
            duration_ticks: 480,
        },
        VoicingStringNote {
            string_index: 2,
            midi_note: 60,
            base_velocity: 90,
            duration_ticks: 480,
        },
        VoicingStringNote {
            string_index: 3,
            midi_note: 67,
            base_velocity: 90,
            duration_ticks: 480,
        },
        VoicingStringNote {
            string_index: 4,
            midi_note: 70,
            base_velocity: 90,
            duration_ticks: 480,
        },
    ]);
    req.constraints.max_polyphony = 2;
    req.harp_policy = HarpVoicingPolicy {
        enabled: true,
        pedal_board: board.clone(),
        snap_mode: HarpSnapMode::UpwardPedalTone,
        allow_enharmonic_unison: true,
        suppress_enharmonic_duplicate_pitch: true,
    };

    let res = generate_strum_harp_voicing(&req).map_err(|e| e.to_string())?;
    assert_eq!(res.audit.input_note_count, 5);
    assert_eq!(res.audit.emitted_note_count, 2);
    assert_eq!(res.audit.suppressed_note_count, 3);
    assert_eq!(res.audit.suppressed_duplicate_string_count, 1);
    assert_eq!(res.audit.suppressed_enharmonic_pitch_count, 1);
    assert_eq!(res.audit.suppressed_polyphony_cap_count, 1);
    assert_eq!(res.audit.suppressed_records.len(), 3);
    assert_eq!(
        res.audit.suppressed_records[0].reason,
        SuppressionReason::DuplicateString
    );
    assert_eq!(
        res.audit.suppressed_records[1].reason,
        SuppressionReason::EnharmonicDuplicatePitch
    );
    assert_eq!(
        res.audit.suppressed_records[2].reason,
        SuppressionReason::PolyphonyLimitExceeded
    );
    assert_eq!(res.events[0].source_midi_note, 61);
    assert_eq!(res.events[0].order_index, 0);

    req.harp_policy.allow_enharmonic_unison = false;
    let err = generate_strum_harp_voicing(&req);
    assert_eq!(
        err,
        Err(StrummingHarpError::EnharmonicConflictForbidden { pitch_class: 1 })
    );
    Ok(())
}

#[test]
fn test_deterministic_humanize_and_lcg() -> Result<(), String> {
    let mut lcg_a = DeterministicLcg::new(123456);
    let mut lcg_b = DeterministicLcg::new(123456);
    for _ in 0..16 {
        assert_eq!(lcg_a.next_u64(), lcg_b.next_u64());
    }
    assert_eq!(lcg_a.next_bounded(1), 0);
    assert_eq!(lcg_a.next_signed_offset(0), 0);

    let mut req = default_request(sample_six_string_chord());
    req.timing.total_spread_ticks = 300;
    req.humanize = HumanizeSpec {
        seed: 987654321,
        timing_jitter_ticks: 25,
        velocity_jitter: 12,
        preserve_first_note_anchor: true,
    };

    let run1 = generate_strum_harp_voicing(&req).map_err(|e| e.to_string())?;
    let run2 = generate_strum_harp_voicing(&req).map_err(|e| e.to_string())?;
    assert_eq!(run1, run2);
    assert_eq!(run1.events[0].offset_ticks, 0);
    for pair in run1.events.windows(2) {
        assert!(pair[1].offset_ticks >= pair[0].offset_ticks);
        assert!(pair[1].offset_ticks <= req.timing.total_spread_ticks);
    }

    req.humanize.preserve_first_note_anchor = false;
    let run3 = generate_strum_harp_voicing(&req).map_err(|e| e.to_string())?;
    assert!(run3.events[0].offset_ticks <= req.timing.total_spread_ticks);
    Ok(())
}

#[test]
fn test_error_messages_and_boundary_validation() {
    let empty_req = default_request(Vec::new());
    let empty_err = generate_strum_harp_voicing(&empty_req);
    assert_eq!(empty_err, Err(StrummingHarpError::EmptyVoicing));
    if let Err(err) = empty_err {
        assert!(err.to_string().contains("不能为空"));
    }

    let mut bad_midi = default_request(vec![VoicingStringNote {
        string_index: 1,
        midi_note: 128,
        base_velocity: 80,
        duration_ticks: 120,
    }]);
    assert!(matches!(
        generate_strum_harp_voicing(&bad_midi),
        Err(StrummingHarpError::InvalidMidiNote { .. })
    ));

    bad_midi.notes[0].midi_note = 60;
    bad_midi.notes[0].base_velocity = 0;
    assert!(matches!(
        generate_strum_harp_voicing(&bad_midi),
        Err(StrummingHarpError::InvalidVelocity { .. })
    ));

    bad_midi.notes[0].base_velocity = 80;
    bad_midi.notes[0].duration_ticks = 0;
    assert!(matches!(
        generate_strum_harp_voicing(&bad_midi),
        Err(StrummingHarpError::ZeroDurationNote { .. })
    ));

    let mut bad_bounds = default_request(sample_six_string_chord());
    bad_bounds.constraints.min_strings = 8;
    bad_bounds.constraints.max_strings = 4;
    assert!(matches!(
        generate_strum_harp_voicing(&bad_bounds),
        Err(StrummingHarpError::InvalidStringBounds { .. })
    ));

    bad_bounds.constraints.min_strings = 7;
    bad_bounds.constraints.max_strings = 10;
    assert!(matches!(
        generate_strum_harp_voicing(&bad_bounds),
        Err(StrummingHarpError::StringCountOutOfRange { .. })
    ));

    bad_bounds.constraints.min_strings = 1;
    bad_bounds.constraints.max_polyphony = 0;
    assert_eq!(
        generate_strum_harp_voicing(&bad_bounds),
        Err(StrummingHarpError::ZeroPolyphonyLimit)
    );

    let mut bad_timing = default_request(sample_six_string_chord());
    bad_timing.timing.clip_duration_ticks = 0;
    assert_eq!(
        generate_strum_harp_voicing(&bad_timing),
        Err(StrummingHarpError::ZeroClipDuration)
    );

    bad_timing.timing.clip_duration_ticks = 100;
    bad_timing.timing.total_spread_ticks = 200;
    assert!(matches!(
        generate_strum_harp_voicing(&bad_timing),
        Err(StrummingHarpError::SpreadExceedsClipDuration { .. })
    ));

    bad_timing.timing.clip_duration_ticks = 1000;
    bad_timing.timing.min_step_ticks = 90;
    bad_timing.timing.max_step_ticks = 30;
    assert!(matches!(
        generate_strum_harp_voicing(&bad_timing),
        Err(StrummingHarpError::InvalidStepBounds { .. })
    ));

    let mut bad_vel = default_request(sample_six_string_chord());
    bad_vel.velocity_ramp = VelocityRampCurve::Crescendo {
        start_bps: 0,
        end_bps: 10_000,
    };
    assert!(matches!(
        generate_strum_harp_voicing(&bad_vel),
        Err(StrummingHarpError::InvalidBpsValue { .. })
    ));

    bad_vel.velocity_ramp = VelocityRampCurve::ExponentialDecay {
        decay_per_step_bps: 15_000,
        floor_bps: 4_000,
    };
    assert!(matches!(
        generate_strum_harp_voicing(&bad_vel),
        Err(StrummingHarpError::InvalidDecayRate { .. })
    ));

    let board = HarpPedalBoard::all_natural();
    assert!(matches!(
        board.map_diatonic_string(DiatonicLetter::C, 10),
        Err(StrummingHarpError::InvalidOctave { .. })
    ));
    let mut flat_c = HarpPedalBoard::all_natural();
    flat_c.set_pedal(DiatonicLetter::C, HarpPedalPosition::Flat);
    assert!(matches!(
        flat_c.map_diatonic_string(DiatonicLetter::C, -1),
        Err(StrummingHarpError::MappedMidiOutOfRange { .. })
    ));
    assert!(matches!(
        board.snap_midi_note(61, HarpSnapMode::StrictPedalOnly),
        Err(StrummingHarpError::NoteOutsideHarpScale { .. })
    ));
    assert!(
        !StrummingHarpError::AllNotesSuppressed
            .to_string()
            .is_empty()
    );
}
