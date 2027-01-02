use super::*;

fn beat(num: i128, den: i128) -> RationalBeat {
    match RationalBeat::new(num, den) {
        Ok(b) => b,
        Err(e) => {
            assert!(false, "invalid test beat: {}", e);
            RationalBeat::zero()
        }
    }
}

fn base_clip() -> ClipLoopSpec {
    ClipLoopSpec {
        clip_id: ClipId(10),
        clip_start: beat(0, 1),
        clip_length: beat(4, 1),
    }
}

fn linear_ramp_spec(
    id: u64,
    param: u64,
    mode: EnvelopeLinkMode,
    length: RationalBeat,
    phase_offset: RationalBeat,
    wrap_mode: WrapMode,
) -> UnlinkedEnvelopeSpec {
    UnlinkedEnvelopeSpec {
        id: EnvelopeId(id),
        parameter_id: ParameterId(param),
        link_mode: mode,
        loop_region: EnvelopeLoopRegion {
            start: beat(0, 1),
            length,
            phase_offset,
            wrap_mode,
        },
        points: vec![
            EnvelopePoint {
                offset: beat(0, 1),
                value: 0.0,
                curve_to_next: EnvelopeCurve::Linear,
            },
            EnvelopePoint {
                offset: length,
                value: 1.0,
                curve_to_next: EnvelopeCurve::Linear,
            },
        ],
    }
}

#[test]
fn rational_beat_reduction_and_arithmetic() {
    let a = beat(6, 4);
    assert_eq!(a.numerator(), 3);
    assert_eq!(a.denominator(), 2);

    let b = beat(5, 3);
    let sum = a.checked_add(b);
    assert_eq!(sum, Ok(beat(19, 6)));

    let diff = a.checked_sub(b);
    assert_eq!(diff, Ok(beat(-1, 6)));

    assert_eq!(
        RationalBeat::new(1, 0),
        Err(EnvelopeLoopError::ZeroDenominator)
    );
}

#[test]
fn polyrhythm_alignment_three_against_four() {
    let summary = compute_polyrhythm_alignment(beat(4, 1), beat(3, 1));
    assert!(summary.is_ok());
    if let Ok(s) = summary {
        assert_eq!(s.alignment_period, beat(12, 1));
        assert_eq!(s.clip_cycles_to_align, 3);
        assert_eq!(s.envelope_cycles_to_align, 4);
    }
}

#[test]
fn polyrhythm_alignment_fractional_lengths() {
    let summary = compute_polyrhythm_alignment(beat(4, 1), beat(5, 4));
    assert!(summary.is_ok());
    if let Ok(s) = summary {
        assert_eq!(s.alignment_period, beat(20, 1));
        assert_eq!(s.clip_cycles_to_align, 5);
        assert_eq!(s.envelope_cycles_to_align, 16);
    }
}

#[test]
fn unlinked_loop_wrap_positive_and_negative_phase() {
    let region = EnvelopeLoopRegion {
        start: beat(0, 1),
        length: beat(3, 1),
        phase_offset: beat(1, 2),
        wrap_mode: WrapMode::LoopWrap,
    };

    let w1 = wrap_phase(beat(3, 1), &region);
    assert!(w1.is_ok());
    if let Ok(w) = w1 {
        assert_eq!(w.cycle_index, 1);
        assert_eq!(w.local_phase, beat(1, 2));
        assert!(!w.is_reversed);
        assert!(!w.held_at_end);
    }

    let w2 = wrap_phase(beat(-1, 1), &region);
    assert!(w2.is_ok());
    if let Ok(w) = w2 {
        assert_eq!(w.cycle_index, -1);
        assert_eq!(w.local_phase, beat(5, 2));
    }
}

#[test]
fn ping_pong_and_one_shot_hold_modes() {
    let ping_pong = EnvelopeLoopRegion {
        start: beat(0, 1),
        length: beat(3, 1),
        phase_offset: beat(0, 1),
        wrap_mode: WrapMode::PingPong,
    };

    let forward = wrap_phase(beat(1, 1), &ping_pong);
    assert!(forward.is_ok());
    if let Ok(w) = forward {
        assert_eq!(w.cycle_index, 0);
        assert!(!w.is_reversed);
        assert_eq!(w.local_phase, beat(1, 1));
    }

    let backward = wrap_phase(beat(4, 1), &ping_pong);
    assert!(backward.is_ok());
    if let Ok(w) = backward {
        assert_eq!(w.cycle_index, 1);
        assert!(w.is_reversed);
        assert_eq!(w.local_phase, beat(2, 1));
    }

    let one_shot = EnvelopeLoopRegion {
        start: beat(0, 1),
        length: beat(3, 1),
        phase_offset: beat(0, 1),
        wrap_mode: WrapMode::OneShotHold,
    };

    let held = wrap_phase(beat(7, 1), &one_shot);
    assert!(held.is_ok());
    if let Ok(w) = held {
        assert!(w.held_at_end);
        assert_eq!(w.local_phase, beat(3, 1));
    }
}

#[test]
fn sample_envelope_curves_and_interpolation() {
    let spec = UnlinkedEnvelopeSpec {
        id: EnvelopeId(1),
        parameter_id: ParameterId(100),
        link_mode: EnvelopeLinkMode::Unlinked,
        loop_region: EnvelopeLoopRegion {
            start: beat(0, 1),
            length: beat(4, 1),
            phase_offset: beat(0, 1),
            wrap_mode: WrapMode::LoopWrap,
        },
        points: vec![
            EnvelopePoint {
                offset: beat(0, 1),
                value: 0.0,
                curve_to_next: EnvelopeCurve::Step,
            },
            EnvelopePoint {
                offset: beat(2, 1),
                value: 0.5,
                curve_to_next: EnvelopeCurve::Linear,
            },
            EnvelopePoint {
                offset: beat(4, 1),
                value: 1.0,
                curve_to_next: EnvelopeCurve::Linear,
            },
        ],
    };

    let s1 = sample_envelope(&spec, &base_clip(), beat(1, 1));
    assert!(s1.is_ok());
    if let Ok(r) = s1 {
        assert!((r.value - 0.0).abs() < 1e-9);
    }

    let s2 = sample_envelope(&spec, &base_clip(), beat(3, 1));
    assert!(s2.is_ok());
    if let Ok(r) = s2 {
        assert!((r.value - 0.75).abs() < 1e-9);
    }
}

#[test]
fn validation_rejects_linked_mismatch_and_out_of_bounds_points() {
    let bad_linked = linear_ramp_spec(
        1,
        10,
        EnvelopeLinkMode::Linked,
        beat(3, 1),
        beat(0, 1),
        WrapMode::LoopWrap,
    );
    assert_eq!(
        validate_envelope_spec(&bad_linked, &base_clip()),
        Err(EnvelopeLoopError::LinkedLoopMismatch { envelope_id: 1 })
    );

    let mut bad_points = linear_ramp_spec(
        2,
        11,
        EnvelopeLinkMode::Unlinked,
        beat(3, 1),
        beat(0, 1),
        WrapMode::LoopWrap,
    );
    bad_points.points[1].offset = beat(5, 1);
    assert_eq!(
        validate_envelope_spec(&bad_points, &base_clip()),
        Err(EnvelopeLoopError::PointOutOfLoopBounds { envelope_id: 2 })
    );

    let err_text = EnvelopeLoopError::LinkedLoopMismatch { envelope_id: 7 }.to_string();
    assert!(err_text.contains("联动包络"));
    assert!(err_text.contains("7"));
}

#[test]
fn registry_lifecycle_and_invariants() {
    let reg_res = ClipEnvelopeRegistry::new(base_clip());
    assert!(reg_res.is_ok());
    if let Ok(mut reg) = reg_res {
        let linked = linear_ramp_spec(
            1,
            101,
            EnvelopeLinkMode::Linked,
            beat(4, 1),
            beat(0, 1),
            WrapMode::LoopWrap,
        );
        let unlinked = linear_ramp_spec(
            2,
            102,
            EnvelopeLinkMode::Unlinked,
            beat(3, 1),
            beat(0, 1),
            WrapMode::LoopWrap,
        );

        assert_eq!(reg.register(linked), Ok(()));
        assert_eq!(reg.register(unlinked), Ok(()));
        assert_eq!(reg.verify_invariants(), Ok(()));
        assert_eq!(reg.unlinked_ids().len(), 1);
        assert!(reg.unlinked_ids().contains(&EnvelopeId(2)));

        let new_region = EnvelopeLoopRegion {
            start: beat(0, 1),
            length: beat(5, 1),
            phase_offset: beat(1, 1),
            wrap_mode: WrapMode::LoopWrap,
        };
        assert_eq!(
            reg.update_unlinked_loop(EnvelopeId(1), new_region),
            Err(EnvelopeLoopError::CannotUpdateLinkedLoop { envelope_id: 1 })
        );
        assert_eq!(reg.update_unlinked_loop(EnvelopeId(2), new_region), Ok(()));

        let sampled = reg.sample_all(beat(4, 1));
        assert!(sampled.is_ok());
        if let Ok(map) = sampled {
            assert_eq!(map.len(), 2);
            if let Some(r) = map.get(&ParameterId(102)) {
                assert_eq!(r.cycle_index, 1);
                assert_eq!(r.local_phase, beat(0, 1));
            }
        }

        let report = reg.alignment_report();
        assert!(report.is_ok());
        if let Ok(r) = report {
            if let Some(summary) = r.get(&EnvelopeId(2)) {
                assert_eq!(summary.alignment_period, beat(20, 1));
            }
        }

        assert_eq!(
            reg.set_link_mode(EnvelopeId(2), EnvelopeLinkMode::Linked),
            Ok(())
        );
        assert!(reg.unlinked_ids().is_empty());
        assert_eq!(reg.verify_invariants(), Ok(()));
    }
}
