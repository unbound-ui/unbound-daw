use super::{
    AccentMode, EuclideanKitPlan, EuclideanLaneSpec, EuclideanPattern, EuclideanPreset,
    EuclideanRhythmError, MidiRenderSpec, RotationDirection, StepGridResolution, bjorklund_bits,
    bresenham_bits, render_midi_notes,
};

#[test]
fn bjorklund_classic_patterns_match_expected() -> Result<(), Box<dyn std::error::Error>> {
    let tresillo = EuclideanPattern::from_bjorklund(8, 3)?;
    assert_eq!(tresillo.format_symbols(), "x..x..x.");
    assert_eq!(tresillo.inter_onset_intervals(), vec![3, 3, 2]);
    assert_eq!(tresillo.pulse_positions(), vec![0, 3, 6]);

    let cinquillo = EuclideanPattern::from_bjorklund(8, 5)?;
    assert_eq!(cinquillo.format_symbols(), "x.xx.xx.");
    assert_eq!(cinquillo.pulses(), 5);
    assert_eq!(cinquillo.steps(), 8);

    let full = EuclideanPattern::from_bjorklund(4, 4)?;
    assert_eq!(full.format_symbols(), "xxxx");

    let empty = EuclideanPattern::from_bjorklund(4, 0)?;
    assert_eq!(empty.format_symbols(), "....");
    assert_eq!(empty.inter_onset_intervals(), Vec::<usize>::new());
    Ok(())
}

#[test]
fn bresenham_matches_bjorklund_pulse_count_and_distribution()
-> Result<(), Box<dyn std::error::Error>> {
    for (steps, pulses) in [(8, 3), (8, 5), (12, 5), (12, 7), (16, 5), (16, 7), (9, 4)] {
        let a = bjorklund_bits(steps, pulses)?;
        let b = bresenham_bits(steps, pulses)?;
        assert_eq!(a.iter().filter(|&&v| v).count(), pulses);
        assert_eq!(b.iter().filter(|&&v| v).count(), pulses);
        let pa = EuclideanPattern::from_bits(a)?;
        let pb = EuclideanPattern::from_bits(b)?;
        assert!(pa.are_rotationally_equivalent(&pb)?);
    }
    Ok(())
}

#[test]
fn rotation_equivalence_and_canonical_form() -> Result<(), Box<dyn std::error::Error>> {
    let base = EuclideanPattern::from_bjorklund(8, 3)?;
    let fwd = base.rotated_in_direction(RotationDirection::Forward, 2);
    let bwd = fwd.rotated_in_direction(RotationDirection::Backward, 2);
    assert_eq!(base.bits(), bwd.bits());

    let wrapped = base.rotated_signed(-80);
    assert_eq!(wrapped.bits(), base.bits());
    assert!(base.are_rotationally_equivalent(&fwd)?);
    assert_eq!(base.find_rotation_offset(&fwd)?, Some(2));

    let (canon_a, _) = base.canonical_rotation();
    let (canon_b, _) = fwd.canonical_rotation();
    assert_eq!(canon_a.bits(), canon_b.bits());
    assert!(!base.find_symmetry_axes().is_empty());

    let comp = base.complement();
    assert_eq!(comp.pulses(), 5);
    assert_eq!(comp.steps(), 8);

    let retro = base.retrograde();
    assert_eq!(retro.pulses(), base.pulses());
    Ok(())
}

#[test]
fn preset_catalog_builds_and_reports_chinese_labels() -> Result<(), Box<dyn std::error::Error>> {
    for preset in EuclideanPreset::all() {
        let pattern = preset.build_pattern()?;
        assert_eq!(pattern.steps(), preset.spec().0);
        assert_eq!(pattern.pulses(), preset.spec().1);
        assert!(!preset.label_zh().is_empty());
        assert!(pattern.summary_zh().contains("欧几里得节奏"));
    }
    Ok(())
}

#[test]
fn render_midi_notes_respects_swing_gate_and_accents() -> Result<(), Box<dyn std::error::Error>> {
    let pattern = EuclideanPattern::from_bjorklund(8, 3)?;
    let spec = MidiRenderSpec {
        ppqn: 480,
        resolution: StepGridResolution::Sixteenth,
        note: 36,
        channel: 9,
        base_velocity: 88,
        accent_velocity: 120,
        gate_ratio: 0.5,
        swing_amount: 0.25,
        bars: 2,
        accent_mode: AccentMode::IntervalWeighted,
    };
    let notes = render_midi_notes(&pattern, &spec)?;
    assert_eq!(notes.len(), 6);
    assert_eq!(notes[0].start_tick, 0);
    assert_eq!(notes[0].duration_ticks, 60);
    assert_eq!(notes[0].velocity, 120);
    assert!(notes[0].is_accented);
    assert_eq!(notes[1].start_tick, 3 * 120 + 30);
    assert_eq!(notes[2].velocity, 88);
    assert_eq!(notes[3].bar_index, 1);
    assert_eq!(notes[3].start_tick, 8 * 120);
    Ok(())
}

#[test]
fn polymetric_kit_plan_lcm_snapshots_and_digest() -> Result<(), Box<dyn std::error::Error>> {
    let mut plan = EuclideanKitPlan::new();
    plan.add_lane(EuclideanLaneSpec {
        lane_id: 1,
        label_zh: "底鼓".to_string(),
        pattern: EuclideanPattern::from_bjorklund(8, 3)?,
        render: MidiRenderSpec {
            note: 36,
            bars: 1,
            ..MidiRenderSpec::default()
        },
    })?;
    plan.add_lane(EuclideanLaneSpec {
        lane_id: 2,
        label_zh: "军鼓".to_string(),
        pattern: EuclideanPattern::from_bjorklund(5, 2)?,
        render: MidiRenderSpec {
            note: 38,
            bars: 1,
            ..MidiRenderSpec::default()
        },
    })?;

    assert_eq!(plan.len(), 2);
    assert_eq!(plan.compute_polymetric_lcm_steps()?, 40);

    let snap0 = plan.snapshot_at_step(0)?;
    assert!(snap0.active_lanes.contains(&1));
    assert!(snap0.active_lanes.contains(&2));

    let digest_before = plan.digest_fnv1a64();
    let _ = plan.rotate_lane(2, 1)?;
    let digest_after = plan.digest_fnv1a64();
    assert_ne!(digest_before, digest_after);

    let rendered = plan.render_all_sorted()?;
    assert_eq!(rendered.len(), 5);
    assert!(rendered[0].1.start_tick <= rendered[4].1.start_tick);
    Ok(())
}

#[test]
fn error_paths_return_chinese_messages() {
    let cases = vec![
        EuclideanPattern::from_bjorklund(0, 0).err(),
        EuclideanPattern::from_bjorklund(300, 1).err(),
        EuclideanPattern::from_bjorklund(4, 5).err(),
        EuclideanPattern::from_bits(Vec::new()).err(),
    ];
    for maybe_err in cases {
        match maybe_err {
            Some(err) => assert!(!err.message_zh().is_empty()),
            None => assert!(false),
        }
    }

    let err_gate = MidiRenderSpec {
        gate_ratio: f64::NAN,
        ..MidiRenderSpec::default()
    }
    .validate();
    assert_eq!(err_gate, Err(EuclideanRhythmError::GateRatioInvalid));

    let err_swing = MidiRenderSpec {
        swing_amount: 0.9,
        ..MidiRenderSpec::default()
    }
    .validate();
    assert_eq!(err_swing, Err(EuclideanRhythmError::SwingAmountInvalid));
}
