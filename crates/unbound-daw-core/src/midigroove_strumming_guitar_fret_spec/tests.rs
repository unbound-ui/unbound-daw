use super::{
    FingeringConstraint, GuitarTuning, StrumDirection, StrumPatternSpec, StrumPatternStep,
    StrumSpecError, StrumTimingSpec, TimingCurveShape, VelocityCurveKind, VelocityCurveSpec,
    allocate_voicing, plan_strum, summarize_plan,
};
use std::collections::BTreeSet;

fn pc_set(values: &[u8]) -> BTreeSet<u8> {
    values.iter().copied().collect()
}

#[test]
fn tuning_standard_and_drop_d_are_valid() {
    let std_t = GuitarTuning::standard();
    assert_eq!(std_t.open_pitches(), &[40, 45, 50, 55, 59, 64]);
    assert_eq!(std_t.open_pitch(0), Ok(40));
    assert_eq!(std_t.open_pitch(5), Ok(64));
    assert!(std_t.open_pitch(6).is_err());

    let drop_d = GuitarTuning::drop_d();
    assert_eq!(drop_d.open_pitches(), &[38, 45, 50, 55, 59, 64]);
}

#[test]
fn tuning_rejects_non_ascending_or_out_of_range() {
    let non_asc = GuitarTuning::from_open_pitches([40, 45, 45, 55, 59, 64]);
    assert!(matches!(non_asc, Err(StrumSpecError::InvalidTuning(ref msg)) if msg.contains("递增")));

    let out_range = GuitarTuning::from_open_pitches([40, 45, 50, 55, 59, 128]);
    assert!(
        matches!(out_range, Err(StrumSpecError::InvalidTuning(ref msg)) if msg.contains("上限"))
    );
}

#[test]
fn timing_offsets_are_monotonic_and_respect_curves() {
    for shape in [
        TimingCurveShape::Linear,
        TimingCurveShape::EaseIn,
        TimingCurveShape::EaseOut,
        TimingCurveShape::SCurve,
    ] {
        let spec = StrumTimingSpec::new(60, 5, 0.5, 0, shape);
        assert!(spec.is_ok());
        if let Ok(s) = spec {
            let offsets = s.compute_offsets(6, 42);
            assert!(offsets.is_ok());
            if let Ok(list) = offsets {
                assert_eq!(list.len(), 6);
                assert_eq!(list[0], 0);
                for w in list.windows(2) {
                    assert!(w[1] >= w[0] + 5);
                }
            }
        }
    }
}

#[test]
fn timing_rejects_invalid_inputs() {
    assert!(StrumTimingSpec::new(0, 4, 0.5, 0, TimingCurveShape::Linear).is_err());
    assert!(StrumTimingSpec::new(60, 4, 1.2, 0, TimingCurveShape::Linear).is_err());
    assert!(StrumTimingSpec::new(60, 4, -0.1, 0, TimingCurveShape::Linear).is_err());
    assert!(StrumTimingSpec::new(60, 4, 0.5, -1, TimingCurveShape::Linear).is_err());
}

#[test]
fn voicing_allocation_for_e_minor_covers_pitch_classes() {
    let tuning = GuitarTuning::standard();
    let constraint = FingeringConstraint::standard_open();
    let e_minor = pc_set(&[4, 7, 11]);
    let res = allocate_voicing(&tuning, &e_minor, &constraint);
    assert!(res.is_ok());
    if let Ok(voicing) = res {
        assert!(!voicing.assignments.is_empty());
        assert!(voicing.fret_span <= constraint.max_fret_span);
        let pcs: BTreeSet<u8> = voicing
            .assignments
            .values()
            .map(|p| p.midi_pitch % 12)
            .collect();
        for pc in e_minor {
            assert!(pcs.contains(&pc));
        }
        for pos in voicing.assignments.values() {
            assert!(pos.finger <= 4);
            assert_eq!(
                pos.midi_pitch,
                tuning.open_pitches()[usize::from(pos.string_index)] + pos.fret
            );
        }
    }
}

#[test]
fn voicing_allocation_rejects_invalid_inputs() {
    let tuning = GuitarTuning::standard();
    let constraint = FingeringConstraint::standard_open();
    assert!(matches!(
        allocate_voicing(&tuning, &BTreeSet::new(), &constraint),
        Err(StrumSpecError::EmptyPitchClasses)
    ));
    assert!(matches!(
        allocate_voicing(&tuning, &pc_set(&[12]), &constraint),
        Err(StrumSpecError::InvalidPitchClass(12))
    ));
    let bad_c = FingeringConstraint {
        min_fret: 8,
        max_fret: 4,
        max_fret_span: 3,
        preferred_position_fret: 4,
        allow_open_strings: false,
        barre_allowed: true,
    };
    assert!(matches!(
        allocate_voicing(&tuning, &pc_set(&[0, 4, 7]), &bad_c),
        Err(StrumSpecError::InvalidFingeringConstraint(_))
    ));
}

#[test]
fn voicing_allocation_high_position_disables_open_strings() {
    let tuning = GuitarTuning::standard();
    let constraint = FingeringConstraint {
        min_fret: 5,
        max_fret: 12,
        max_fret_span: 4,
        preferred_position_fret: 5,
        allow_open_strings: false,
        barre_allowed: true,
    };
    let a_minor = pc_set(&[9, 0, 4]);
    let res = allocate_voicing(&tuning, &a_minor, &constraint);
    assert!(res.is_ok());
    if let Ok(voicing) = res {
        assert!(voicing.base_fret >= 5);
        for pos in voicing.assignments.values() {
            assert!(pos.fret >= 5);
            assert!(pos.finger >= 1 && pos.finger <= 4);
        }
    }
}

#[test]
fn velocity_curves_crescendo_decrescendo_and_muted_cap() {
    let cresc = VelocityCurveSpec::new(80, 50, 110, VelocityCurveKind::Crescendo, 1.0, -10, 70);
    assert!(cresc.is_ok());
    if let Ok(c) = cresc {
        let v0 = c.evaluate_velocity(0, 6, StrumDirection::Down);
        let v5 = c.evaluate_velocity(5, 6, StrumDirection::Down);
        assert!(v0 < v5);
        assert_eq!(v0, 50);
        assert_eq!(v5, 110);

        let v5_up = c.evaluate_velocity(5, 6, StrumDirection::Up);
        assert_eq!(v5_up, 100);

        let v5_muted = c.evaluate_velocity(5, 6, StrumDirection::MutedDown);
        assert!(v5_muted <= 70);
    }

    let decresc = VelocityCurveSpec::new(80, 50, 110, VelocityCurveKind::Decrescendo, 1.0, 0, 70);
    assert!(decresc.is_ok());
    if let Ok(d) = decresc {
        let v0 = d.evaluate_velocity(0, 6, StrumDirection::Down);
        let v5 = d.evaluate_velocity(5, 6, StrumDirection::Down);
        assert!(v0 > v5);
    }
}

#[test]
fn velocity_curve_arch_and_accents() {
    let arch = VelocityCurveSpec::new(80, 40, 120, VelocityCurveKind::Arch, 1.0, 0, 80);
    assert!(arch.is_ok());
    if let Ok(a) = arch {
        let v_start = a.evaluate_velocity(0, 5, StrumDirection::Down);
        let v_mid = a.evaluate_velocity(2, 5, StrumDirection::Down);
        let v_end = a.evaluate_velocity(4, 5, StrumDirection::Down);
        assert!(v_mid > v_start);
        assert!(v_mid > v_end);
    }

    let accent_first =
        VelocityCurveSpec::new(72, 50, 115, VelocityCurveKind::AccentFirst, 1.0, 0, 80);
    assert!(accent_first.is_ok());
    if let Ok(af) = accent_first {
        assert_eq!(af.evaluate_velocity(0, 4, StrumDirection::Down), 115);
        assert_eq!(af.evaluate_velocity(2, 4, StrumDirection::Down), 72);
    }

    let accent_last =
        VelocityCurveSpec::new(72, 50, 115, VelocityCurveKind::AccentLast, 1.0, 0, 80);
    assert!(accent_last.is_ok());
    if let Ok(al) = accent_last {
        assert_eq!(al.evaluate_velocity(0, 4, StrumDirection::Down), 72);
        assert_eq!(al.evaluate_velocity(3, 4, StrumDirection::Down), 115);
    }
}

#[test]
fn velocity_rejects_invalid_params() {
    assert!(VelocityCurveSpec::new(0, 50, 100, VelocityCurveKind::Constant, 1.0, 0, 70).is_err());
    assert!(VelocityCurveSpec::new(80, 110, 100, VelocityCurveKind::Constant, 1.0, 0, 70).is_err());
    assert!(VelocityCurveSpec::new(80, 50, 100, VelocityCurveKind::Constant, 0.1, 0, 70).is_err());
    assert!(VelocityCurveSpec::new(80, 50, 100, VelocityCurveKind::Constant, 1.0, 60, 70).is_err());
}

#[test]
fn plan_strum_reverses_string_order_for_upstroke() {
    let tuning = GuitarTuning::standard();
    let constraint = FingeringConstraint::standard_open();
    let voicing_res = allocate_voicing(&tuning, &pc_set(&[4, 7, 11]), &constraint);
    assert!(voicing_res.is_ok());
    if let Ok(voicing) = voicing_res {
        let timing = StrumTimingSpec::default_acoustic();
        let vel = VelocityCurveSpec::default_crescendo();
        let down = plan_strum(&voicing, StrumDirection::Down, &timing, &vel, 7);
        let up = plan_strum(&voicing, StrumDirection::Up, &timing, &vel, 7);
        assert!(down.is_ok());
        assert!(up.is_ok());
        if let (Ok(d), Ok(u)) = (down, up) {
            assert_eq!(d.events.len(), u.events.len());
            assert!(d.events.len() >= 2);
            assert!(d.events[0].string_index < d.events[d.events.len() - 1].string_index);
            assert!(u.events[0].string_index > u.events[u.events.len() - 1].string_index);
            let sum = summarize_plan(&d);
            assert!(sum.is_ok());
            if let Ok(s) = sum {
                assert_eq!(s.event_count, d.events.len());
                assert!(s.min_velocity <= s.max_velocity);
                assert!(s.lowest_pitch <= s.highest_pitch);
            }
        }
    }
}

#[test]
fn pattern_renders_sorted_notes_and_rejects_backwards_ticks() {
    let tuning = GuitarTuning::standard();
    let pattern = StrumPatternSpec {
        steps: vec![
            StrumPatternStep {
                start_tick: 0,
                direction: StrumDirection::Down,
                pitch_classes: pc_set(&[4, 7, 11]),
                velocity_curve: VelocityCurveSpec::default_crescendo(),
            },
            StrumPatternStep {
                start_tick: 240,
                direction: StrumDirection::Up,
                pitch_classes: pc_set(&[4, 7, 11]),
                velocity_curve: VelocityCurveSpec::default_crescendo(),
            },
        ],
        timing: StrumTimingSpec::default_acoustic(),
        constraint: FingeringConstraint::standard_open(),
    };
    let notes = pattern.render_notes(&tuning, 99);
    assert!(notes.is_ok());
    if let Ok(list) = notes {
        assert!(list.len() >= 4);
        for w in list.windows(2) {
            assert!(
                (w[0].absolute_tick, w[0].string_index) <= (w[1].absolute_tick, w[1].string_index)
            );
        }
    }

    let empty = StrumPatternSpec {
        steps: Vec::new(),
        timing: StrumTimingSpec::default_acoustic(),
        constraint: FingeringConstraint::standard_open(),
    };
    assert!(matches!(
        empty.render_notes(&tuning, 1),
        Err(StrumSpecError::EmptyPattern)
    ));

    let backwards = StrumPatternSpec {
        steps: vec![
            StrumPatternStep {
                start_tick: 240,
                direction: StrumDirection::Down,
                pitch_classes: pc_set(&[0, 4, 7]),
                velocity_curve: VelocityCurveSpec::default_crescendo(),
            },
            StrumPatternStep {
                start_tick: 120,
                direction: StrumDirection::Up,
                pitch_classes: pc_set(&[0, 4, 7]),
                velocity_curve: VelocityCurveSpec::default_crescendo(),
            },
        ],
        timing: StrumTimingSpec::default_acoustic(),
        constraint: FingeringConstraint::standard_open(),
    };
    assert!(matches!(
        backwards.render_notes(&tuning, 1),
        Err(StrumSpecError::InvalidPatternStep(_))
    ));
}
