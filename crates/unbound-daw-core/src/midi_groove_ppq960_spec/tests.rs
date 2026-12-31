use super::{
    CANONICAL_PPQ, ChordTrackSegment, FollowConstraintMode, ForceScaleDirection, GROOVE_STEP_COUNT,
    GrooveTemplateSpec, LEGACY_PPQ_480, MidiGrooveSpecError, MidiNoteEvent, QuantizeGrid,
    QuantizeParams, UnifiedGrooveGridSpec, assert_canonical_ppq, constrain_note_to_chord_track,
    inspect_ppq_conflict, lookup_active_segment, normalize_legacy_tick_signed,
    normalize_legacy_tick_unsigned, pitch_class_allowed, quantize_note_ppq960,
    scale_960_to_legacy_480_exact, scale_legacy_480_to_960, splitmix64_hash, validate_chord_track,
};

const C_MAJOR_SCALE_MASK: u16 =
    (1 << 0) | (1 << 2) | (1 << 4) | (1 << 5) | (1 << 7) | (1 << 9) | (1 << 11);
const C_MAJ7_CHORD_MASK: u16 = (1 << 0) | (1 << 4) | (1 << 7) | (1 << 11);
const G7_CHORD_MASK: u16 = (1 << 7) | (1 << 11) | (1 << 2) | (1 << 5);

#[test]
fn ppq_conflict_report_and_canonical_guard() {
    let report = inspect_ppq_conflict(LEGACY_PPQ_480);
    assert_eq!(
        report,
        Ok(super::PpqConflictReport {
            legacy_ppq: 480,
            canonical_ppq: 960,
            scale_factor_num: 2,
            scale_factor_den: 1,
            lossless_integer_scale: true,
        })
    );
    assert_eq!(assert_canonical_ppq(CANONICAL_PPQ), Ok(()));
    assert_eq!(
        assert_canonical_ppq(480),
        Err(MidiGrooveSpecError::InvalidTargetPpq { actual: 480 })
    );
    assert_eq!(
        inspect_ppq_conflict(0),
        Err(MidiGrooveSpecError::UnsupportedSourcePpq { actual: 0 })
    );
    assert_eq!(
        inspect_ppq_conflict(10_000),
        Err(MidiGrooveSpecError::UnsupportedSourcePpq { actual: 10_000 })
    );
}

#[test]
fn lossless_480_to_960_and_round_trip() {
    let samples = [0_u64, 1, 15, 120, 240, 480, 960, 3840];
    for raw in samples {
        let scaled = scale_legacy_480_to_960(raw);
        assert_eq!(scaled, Ok(raw * 2));
        if let Ok(value) = scaled {
            assert_eq!(scale_960_to_legacy_480_exact(value), Ok(raw));
        }
    }
    assert_eq!(
        scale_960_to_legacy_480_exact(1),
        Err(MidiGrooveSpecError::RatioMismatch {
            source_ppq: 480,
            canonical_ppq: 960,
        })
    );
    assert_eq!(
        scale_legacy_480_to_960(u64::MAX),
        Err(MidiGrooveSpecError::NumericOverflow)
    );
    assert_eq!(normalize_legacy_tick_signed(-18, 480), Ok(-36));
    assert_eq!(normalize_legacy_tick_signed(18, 480), Ok(36));
    assert_eq!(normalize_legacy_tick_unsigned(120, 240), Ok(480));
    assert_eq!(normalize_legacy_tick_signed(100, 384), Ok(250));
    assert_eq!(normalize_legacy_tick_unsigned(100, 384), Ok(250));
}

#[test]
fn all_ten_grids_divide_ppq960_cleanly() {
    let expected = [
        (QuantizeGrid::Quarter, 960_u64, false, 4_u8),
        (QuantizeGrid::QuarterTriplet, 640, true, 6),
        (QuantizeGrid::Eighth, 480, false, 8),
        (QuantizeGrid::EighthTriplet, 320, true, 12),
        (QuantizeGrid::Sixteenth, 240, false, 16),
        (QuantizeGrid::SixteenthTriplet, 160, true, 24),
        (QuantizeGrid::ThirtySecond, 120, false, 32),
        (QuantizeGrid::ThirtySecondTriplet, 80, true, 48),
        (QuantizeGrid::SixtyFourth, 60, false, 64),
        (QuantizeGrid::SixtyFourthTriplet, 40, true, 96),
    ];
    for (grid, ticks, triplet, steps) in expected {
        let spec = UnifiedGrooveGridSpec::from_grid(grid);
        assert_eq!(spec.ppq, 960);
        assert_eq!(spec.step_ticks, ticks);
        assert_eq!(spec.triplet, triplet);
        assert_eq!(spec.cycle_steps, steps);
        assert_eq!(u64::from(steps) * ticks, 3840);
    }
}

#[test]
fn triplet_and_swing_snap_with_velocity_retain() {
    let template = GrooveTemplateSpec::from_legacy_480_offsets(
        GROOVE_STEP_COUNT,
        [0, 18, 0, 18, 0, 18, 0, 18, 0, 18, 0, 18, 0, 18, 0, 18],
        [
            16, -20, 4, -10, 12, -12, 4, -10, 14, -12, 4, -10, 12, -12, 6, -8,
        ],
    );
    let Ok(template) = template else {
        assert!(false);
        return;
    };
    assert_eq!(
        template.timing_offsets_ticks,
        GrooveTemplateSpec::classic_swing_16th_ppq960().timing_offsets_ticks
    );

    let params_swing = QuantizeParams {
        grid: QuantizeGrid::Sixteenth,
        swing_percent: 50,
        strength_percent: 100,
        velocity_retain_percent: 50,
        template,
    };
    let note = MidiNoteEvent {
        id: 1,
        pitch: 60,
        start_tick: 230,
        duration_ticks: 240,
        velocity: 100,
    };
    let res = quantize_note_ppq960(note, &params_swing);
    assert!(res.is_ok());
    if let Ok(r) = res {
        assert_eq!(r.grid_step_index, 1);
        assert_eq!(r.note.start_tick, 240 + 60 + 36);
        assert_eq!(r.timing_delta_ticks, 106);
        assert_eq!(r.note.velocity, 90);
        assert_eq!(r.velocity_delta, -10);
        assert_eq!(r.original, note);
    }

    let params_triplet = QuantizeParams {
        grid: QuantizeGrid::EighthTriplet,
        swing_percent: 0,
        strength_percent: 100,
        velocity_retain_percent: 100,
        template: GrooveTemplateSpec::straight(),
    };
    let triplet_note = MidiNoteEvent {
        id: 2,
        pitch: 64,
        start_tick: 310,
        duration_ticks: 160,
        velocity: 92,
    };
    let triplet_res = quantize_note_ppq960(triplet_note, &params_triplet);
    assert!(triplet_res.is_ok());
    if let Ok(r) = triplet_res {
        assert_eq!(r.note.start_tick, 320);
        assert_eq!(r.timing_delta_ticks, 10);
        assert_eq!(r.note.velocity, 92);
        assert_eq!(r.velocity_delta, 0);
    }
}

#[test]
fn chord_track_lookup_and_scale_constraint() {
    let segments = [
        ChordTrackSegment {
            segment_id: 1,
            start_tick: 0,
            end_tick: 1920,
            root_pc: 0,
            bass_pc: 0,
            chord_mask: C_MAJ7_CHORD_MASK,
            scale_mask: C_MAJOR_SCALE_MASK,
        },
        ChordTrackSegment {
            segment_id: 2,
            start_tick: 1920,
            end_tick: 3840,
            root_pc: 7,
            bass_pc: 7,
            chord_mask: G7_CHORD_MASK,
            scale_mask: C_MAJOR_SCALE_MASK,
        },
    ];
    assert_eq!(validate_chord_track(&segments), Ok(()));
    assert_eq!(
        lookup_active_segment(&segments, 0).map(|s| s.segment_id),
        Some(1)
    );
    assert_eq!(
        lookup_active_segment(&segments, 1920).map(|s| s.segment_id),
        Some(2)
    );
    assert_eq!(lookup_active_segment(&segments, 3840), None);

    assert!(pitch_class_allowed(
        &segments[0],
        60,
        FollowConstraintMode::ChordToneFollow
    ));
    assert!(!pitch_class_allowed(
        &segments[0],
        61,
        FollowConstraintMode::SnapToScale
    ));
    assert!(pitch_class_allowed(
        &segments[0],
        61,
        FollowConstraintMode::HighlightOnly
    ));

    let c_sharp = MidiNoteEvent {
        id: 10,
        pitch: 61,
        start_tick: 480,
        duration_ticks: 240,
        velocity: 88,
    };
    assert_eq!(
        constrain_note_to_chord_track(
            &segments,
            c_sharp,
            FollowConstraintMode::SnapToScale,
            ForceScaleDirection::Nearest,
        )
        .map(|n| n.pitch),
        Ok(60)
    );
    assert_eq!(
        constrain_note_to_chord_track(
            &segments,
            c_sharp,
            FollowConstraintMode::SnapToScale,
            ForceScaleDirection::Up,
        )
        .map(|n| n.pitch),
        Ok(62)
    );
    assert_eq!(
        constrain_note_to_chord_track(
            &segments,
            MidiNoteEvent {
                id: 11,
                pitch: 62,
                start_tick: 480,
                duration_ticks: 240,
                velocity: 88,
            },
            FollowConstraintMode::ChordToneFollow,
            ForceScaleDirection::Up,
        )
        .map(|n| n.pitch),
        Ok(64)
    );
}

#[test]
fn deterministic_hash_and_chinese_error_messages() {
    let h1 = splitmix64_hash(42, 7, 3, 1);
    let h2 = splitmix64_hash(42, 7, 3, 1);
    let h3 = splitmix64_hash(42, 8, 3, 1);
    assert_eq!(h1, h2);
    assert_ne!(h1, h3);

    let bad_swing = QuantizeParams {
        grid: QuantizeGrid::Sixteenth,
        swing_percent: 101,
        strength_percent: 100,
        velocity_retain_percent: 100,
        template: GrooveTemplateSpec::straight(),
    };
    assert_eq!(
        bad_swing.validate(),
        Err(MidiGrooveSpecError::InvalidSwingPercent { value: 101 })
    );

    let bad_retain = QuantizeParams {
        grid: QuantizeGrid::Sixteenth,
        swing_percent: 0,
        strength_percent: 100,
        velocity_retain_percent: 120,
        template: GrooveTemplateSpec::straight(),
    };
    assert_eq!(
        bad_retain.validate(),
        Err(MidiGrooveSpecError::InvalidVelocityRetainPercent { value: 120 })
    );

    let bad_overlap = [
        ChordTrackSegment {
            segment_id: 1,
            start_tick: 0,
            end_tick: 960,
            root_pc: 0,
            bass_pc: 0,
            chord_mask: C_MAJ7_CHORD_MASK,
            scale_mask: C_MAJOR_SCALE_MASK,
        },
        ChordTrackSegment {
            segment_id: 2,
            start_tick: 480,
            end_tick: 1920,
            root_pc: 7,
            bass_pc: 7,
            chord_mask: G7_CHORD_MASK,
            scale_mask: C_MAJOR_SCALE_MASK,
        },
    ];
    assert_eq!(
        validate_chord_track(&bad_overlap),
        Err(MidiGrooveSpecError::UnsortedOrOverlappingSegments {
            index: 1,
            prev_end: 960,
            next_start: 480,
        })
    );

    let empty_mask = [ChordTrackSegment {
        segment_id: 9,
        start_tick: 0,
        end_tick: 960,
        root_pc: 0,
        bass_pc: 0,
        chord_mask: 0,
        scale_mask: 0,
    }];
    let err = constrain_note_to_chord_track(
        &empty_mask,
        MidiNoteEvent {
            id: 99,
            pitch: 60,
            start_tick: 0,
            duration_ticks: 240,
            velocity: 80,
        },
        FollowConstraintMode::ChordToneFollow,
        ForceScaleDirection::Nearest,
    );
    assert_eq!(
        err,
        Err(MidiGrooveSpecError::EmptyConstraintMask {
            mode_label: "贴合和弦音",
        })
    );

    let msg = MidiGrooveSpecError::InvalidTargetPpq { actual: 480 }.to_string();
    assert!(msg.contains("960"));
    assert!(msg.contains("480"));
}
