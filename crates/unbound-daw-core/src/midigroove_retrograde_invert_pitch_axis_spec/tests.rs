use super::*;

fn sample_window() -> ClipWindow {
    ClipWindow {
        start_tick: 0,
        end_tick: 3840,
    }
}

fn note(id: u64, start: u64, dur: u64, pitch: u8) -> MidiNoteEvent {
    MidiNoteEvent {
        note_id: id,
        start_tick: start,
        duration_ticks: dur,
        pitch,
        velocity: 100,
        channel: 0,
    }
}

#[test]
fn canonical_constants_match_spec() {
    assert_eq!(canonical_ppq(), 960);
    assert_eq!(midi_pitch_min(), 0);
    assert_eq!(midi_pitch_max(), 127);
}

#[test]
fn retrograde_mirrors_notes_and_is_involution() {
    let w = sample_window();
    let clip = vec![
        note(1, 0, 480, 60),
        note(2, 960, 960, 64),
        note(3, 2880, 960, 67),
    ];
    let spec = TransformSpec::default_for_window(w, TransformMode::Retrograde);
    let report = transform_clip(&clip, &spec).ok();
    assert!(report.is_some());
    if let Some(r) = report {
        assert_eq!(r.output_count, 3);
        assert_eq!(r.dropped_count, 0);
        assert_eq!(r.notes[0].note_id, 3);
        assert_eq!(r.notes[0].start_tick, 0);
        assert_eq!(r.notes[0].duration_ticks, 960);
        assert_eq!(r.notes[1].note_id, 2);
        assert_eq!(r.notes[1].start_tick, 1920);
        assert_eq!(r.notes[1].duration_ticks, 960);
        assert_eq!(r.notes[2].note_id, 1);
        assert_eq!(r.notes[2].start_tick, 3360);
        assert_eq!(r.notes[2].duration_ticks, 480);
    }
    assert_eq!(verify_involution(&clip, &spec), Ok(true));
}

#[test]
fn invert_around_fixed_axis_and_involution() {
    let w = sample_window();
    let clip = vec![
        note(1, 0, 480, 60),
        note(2, 480, 480, 64),
        note(3, 960, 480, 67),
        note(4, 1440, 480, 55),
    ];
    let mut spec = TransformSpec::default_for_window(w, TransformMode::Invert);
    spec.pitch_axis = PitchAxisSpec::FixedPitch(60);
    let report = transform_clip(&clip, &spec).ok();
    assert!(report.is_some());
    if let Some(r) = report {
        assert_eq!(r.resolved_axis_pitch, Some(60));
        assert_eq!(r.notes[0].pitch, 60);
        assert_eq!(r.notes[1].pitch, 56);
        assert_eq!(r.notes[2].pitch, 53);
        assert_eq!(r.notes[3].pitch, 65);
    }
    assert_eq!(verify_involution(&clip, &spec), Ok(true));
}

#[test]
fn combined_retrograde_invert_is_commutative_and_involution() {
    let w = ClipWindow {
        start_tick: 960,
        end_tick: 4800,
    };
    let clip = vec![
        note(10, 960, 480, 58),
        note(11, 1920, 720, 62),
        note(12, 3360, 960, 69),
    ];
    let mut spec_both = TransformSpec::default_for_window(w, TransformMode::RetrogradeInvert);
    spec_both.pitch_axis = PitchAxisSpec::FixedPitch(64);
    let mut spec_r = spec_both;
    spec_r.mode = TransformMode::Retrograde;
    let mut spec_i = spec_both;
    spec_i.mode = TransformMode::Invert;

    let both = transform_clip(&clip, &spec_both).ok();
    let ri = transform_clip(&clip, &spec_r)
        .ok()
        .and_then(|r| transform_clip(&r.notes, &spec_i).ok());
    let ir = transform_clip(&clip, &spec_i)
        .ok()
        .and_then(|r| transform_clip(&r.notes, &spec_r).ok());

    assert!(both.is_some());
    assert!(ri.is_some());
    assert!(ir.is_some());
    if let (Some(b), Some(r1), Some(r2)) = (both, ri, ir) {
        assert_eq!(b.notes, r1.notes);
        assert_eq!(b.notes, r2.notes);
        assert_eq!(
            compute_fingerprint(&b.notes),
            compute_fingerprint(&r1.notes)
        );
    }
    assert_eq!(verify_involution(&clip, &spec_both), Ok(true));
}

#[test]
fn auto_pitch_axes_compute_expected_pivots() {
    let clip = vec![
        note(1, 480, 240, 60),
        note(2, 0, 240, 72),
        note(3, 960, 240, 64),
        note(4, 1440, 240, 68),
    ];
    assert_eq!(
        resolve_pitch_axis(&clip, PitchAxisSpec::MedianPitch),
        Ok(64)
    );
    assert_eq!(
        resolve_pitch_axis(&clip, PitchAxisSpec::MeanPitchRounded),
        Ok(66)
    );
    assert_eq!(
        resolve_pitch_axis(&clip, PitchAxisSpec::RangeMidpoint),
        Ok(66)
    );
    assert_eq!(
        resolve_pitch_axis(&clip, PitchAxisSpec::FirstNotePitch),
        Ok(72)
    );
    assert_eq!(
        resolve_pitch_axis(&[], PitchAxisSpec::MedianPitch),
        Err(RetrogradeInvertError::EmptyClipForAutoAxis)
    );
}

#[test]
fn pitch_overflow_clamp_fold_and_drop() {
    let w = sample_window();
    let clip = vec![note(1, 0, 480, 10), note(2, 480, 480, 60)];

    let mut clamp_spec = TransformSpec::default_for_window(w, TransformMode::Invert);
    clamp_spec.pitch_axis = PitchAxisSpec::FixedPitch(80);
    clamp_spec.pitch_overflow = PitchOverflowPolicy::Clamp;
    let clamped = transform_clip(&clip, &clamp_spec).ok();
    assert!(clamped.is_some());
    if let Some(r) = clamped {
        assert_eq!(r.notes[0].pitch, 127);
        assert_eq!(r.notes[1].pitch, 100);
        assert_eq!(r.pitch_clamped_count, 1);
        assert_eq!(r.dropped_count, 0);
    }

    let mut fold_spec = clamp_spec;
    fold_spec.pitch_overflow = PitchOverflowPolicy::FoldOctave;
    let folded = transform_clip(&clip, &fold_spec).ok();
    assert!(folded.is_some());
    if let Some(r) = folded {
        assert_eq!(r.notes[0].pitch, 126);
        assert_eq!(r.notes[1].pitch, 100);
        assert_eq!(r.pitch_folded_count, 1);
    }

    let mut drop_spec = clamp_spec;
    drop_spec.pitch_overflow = PitchOverflowPolicy::Drop;
    let dropped = transform_clip(&clip, &drop_spec).ok();
    assert!(dropped.is_some());
    if let Some(r) = dropped {
        assert_eq!(r.output_count, 1);
        assert_eq!(r.dropped_count, 1);
        assert!(r.dropped_ids.contains(&1));
    }
}

#[test]
fn boundary_policies_trim_shift_and_keep() {
    let w = ClipWindow {
        start_tick: 1000,
        end_tick: 2000,
    };
    let clip = vec![
        note(1, 500, 700, 60),
        note(2, 1800, 500, 62),
        note(3, 2500, 200, 64),
    ];

    let mut trim_spec = TransformSpec::default_for_window(w, TransformMode::Retrograde);
    trim_spec.boundary_policy = BoundaryClampPolicy::TrimToWindow;
    let trimmed = transform_clip(&clip, &trim_spec).ok();
    assert!(trimmed.is_some());
    if let Some(r) = trimmed {
        assert_eq!(r.output_count, 2);
        assert_eq!(r.dropped_count, 1);
        assert_eq!(r.time_clamped_count, 2);
        assert!(r.dropped_ids.contains(&3));
        assert_eq!(r.notes[0].note_id, 2);
        assert_eq!(r.notes[0].start_tick, 1000);
        assert_eq!(r.notes[0].duration_ticks, 200);
        assert_eq!(r.notes[1].note_id, 1);
        assert_eq!(r.notes[1].start_tick, 1800);
        assert_eq!(r.notes[1].duration_ticks, 200);
    }

    let mut shift_spec = trim_spec;
    shift_spec.boundary_policy = BoundaryClampPolicy::ShiftInsideWindow;
    let shifted = transform_clip(&clip, &shift_spec).ok();
    assert!(shifted.is_some());
    if let Some(r) = shifted {
        assert_eq!(r.output_count, 3);
        assert_eq!(r.dropped_count, 0);
        assert_eq!(r.time_clamped_count, 3);
        for n in &r.notes {
            assert!(n.start_tick >= w.start_tick);
            assert!(n.end_tick().unwrap_or(u64::MAX) <= w.end_tick);
        }
    }

    let mut keep_spec = trim_spec;
    keep_spec.boundary_policy = BoundaryClampPolicy::KeepUnclamped;
    let kept = transform_clip(&clip, &keep_spec).ok();
    assert!(kept.is_some());
    if let Some(r) = kept {
        assert_eq!(r.output_count, 3);
        assert_eq!(r.dropped_count, 0);
    }
}

#[test]
fn scale_snap_adjusts_inverted_pitch_to_c_major() {
    let w = sample_window();
    let clip = vec![note(1, 0, 480, 64)];
    let mut spec = TransformSpec::default_for_window(w, TransformMode::Invert);
    spec.pitch_axis = PitchAxisSpec::FixedPitch(60);
    spec.scale = ScaleConstraintSpec::DiatonicMask {
        mask: 0b1010_1011_0101,
        root_pc: 0,
    };
    let report = transform_clip(&clip, &spec).ok();
    assert!(report.is_some());
    if let Some(r) = report {
        assert_eq!(r.scale_snapped_count, 1);
        assert_eq!(r.notes[0].pitch, 55);
    }
}

#[test]
fn validation_rejects_invalid_inputs_with_chinese_errors() {
    let w = sample_window();
    let mut bad_ppq = TransformSpec::default_for_window(w, TransformMode::Retrograde);
    bad_ppq.ppq = 480;
    let err = validate_clip(&[], &bad_ppq);
    assert_eq!(err, Err(RetrogradeInvertError::InvalidPpq { actual: 480 }));
    if let Err(e) = err {
        assert!(e.to_string().contains("960 PPQ"));
    }

    let dup_clip = vec![note(7, 0, 480, 60), note(7, 480, 480, 62)];
    let good_spec = TransformSpec::default_for_window(w, TransformMode::Retrograde);
    assert_eq!(
        validate_clip(&dup_clip, &good_spec),
        Err(RetrogradeInvertError::DuplicateNoteId { note_id: 7 })
    );

    let zero_dur = vec![note(1, 0, 0, 60)];
    assert_eq!(
        validate_clip(&zero_dur, &good_spec),
        Err(RetrogradeInvertError::ZeroDurationNote { note_id: 1 })
    );

    let mut bad_vel = note(1, 0, 480, 60);
    bad_vel.velocity = 0;
    assert_eq!(
        validate_clip(&[bad_vel], &good_spec),
        Err(RetrogradeInvertError::VelocityOutOfRange {
            note_id: 1,
            velocity: 0
        })
    );
}
