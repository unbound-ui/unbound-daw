use super::{
    BoundaryClampMode, BoundarySpec, GradientRamp, GrooveGrid, GrooveStepWeight, HumanizeSpec,
    JitterDistribution, MidiNoteEvent, OverlapPolicy, QuantizeConfig, QuantizeStrengthSpec,
    StrengthCurve, SwingGrooveError, SwingGroovePreset, SwingGrooveTemplate,
    quantize_notes_with_groove,
};

fn sample_note(id: u64, start_tick: u64, duration_tick: u64, velocity: u8) -> MidiNoteEvent {
    MidiNoteEvent {
        id,
        start_tick,
        duration_tick,
        pitch: 60,
        velocity,
        channel: 0,
    }
}

#[test]
fn presets_validate_and_have_chinese_labels() {
    for preset in SwingGroovePreset::all() {
        let template = SwingGrooveTemplate::from_preset(preset, SwingGrooveTemplate::default_ppq());
        assert!(template.is_ok());
        let label = preset.label_zh();
        assert!(!label.is_empty());
        assert!(label.chars().any(|ch| ch > '\u{4e00}'));
    }
}

#[test]
fn straight_quantize_snaps_offgrid_notes_to_grid() {
    let template = match SwingGrooveTemplate::straight(960, GrooveGrid::Sixteenth, 4) {
        Ok(item) => item,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let config = QuantizeConfig::standard();
    let notes = [
        sample_note(1, 20, 200, 100),
        sample_note(2, 260, 200, 90),
        sample_note(3, 465, 200, 80),
    ];
    let report = match quantize_notes_with_groove(&template, &config, &notes) {
        Ok(item) => item,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(report.notes.len(), 3);
    assert_eq!(report.notes[0].quantized_start_tick, 0);
    assert_eq!(report.notes[1].quantized_start_tick, 240);
    assert_eq!(report.notes[2].quantized_start_tick, 480);
    assert_eq!(report.notes[0].quantized_velocity, 100);
    assert_eq!(report.clamped_count, 0);
}

#[test]
fn swing_shifts_only_odd_steps_and_maps_velocity_duration() {
    let template = match SwingGrooveTemplate::from_preset(SwingGroovePreset::ClassicMpc62, 960) {
        Ok(item) => item,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let config = QuantizeConfig::standard();
    let notes = [
        sample_note(1, 0, 200, 100),
        sample_note(2, 240, 200, 100),
        sample_note(3, 480, 200, 100),
        sample_note(4, 720, 200, 100),
    ];
    let report = match quantize_notes_with_groove(&template, &config, &notes) {
        Ok(item) => item,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(report.notes[0].quantized_start_tick, 0);
    assert_eq!(report.notes[2].quantized_start_tick, 480);
    assert!(report.notes[1].quantized_start_tick > 240);
    assert!(report.notes[3].quantized_start_tick > 720);
    assert!(report.notes[0].quantized_velocity > report.notes[1].quantized_velocity);
    assert!(report.notes[0].quantized_duration_tick > report.notes[1].quantized_duration_tick);
}

#[test]
fn humanize_is_deterministic_for_same_seed_and_changes_with_seed() {
    let template = match SwingGrooveTemplate::straight(960, GrooveGrid::Sixteenth, 4) {
        Ok(item) => item,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let notes = [
        sample_note(10, 0, 240, 96),
        sample_note(11, 240, 240, 96),
        sample_note(12, 480, 240, 96),
        sample_note(13, 720, 240, 96),
    ];
    let mut cfg_a = QuantizeConfig::standard();
    cfg_a.humanize = HumanizeSpec {
        seed: 20270101,
        timing_jitter_ticks: 24,
        velocity_jitter: 12,
        duration_jitter_percent: 10.0,
        timing_distribution: JitterDistribution::Triangular,
    };
    let mut cfg_b = cfg_a;
    cfg_b.humanize.seed = 20270102;

    let report_a1 = match quantize_notes_with_groove(&template, &cfg_a, &notes) {
        Ok(item) => item,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let report_a2 = match quantize_notes_with_groove(&template, &cfg_a, &notes) {
        Ok(item) => item,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let report_b = match quantize_notes_with_groove(&template, &cfg_b, &notes) {
        Ok(item) => item,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(report_a1.fingerprint_fnv1a64, report_a2.fingerprint_fnv1a64);
    assert_ne!(report_a1.fingerprint_fnv1a64, report_b.fingerprint_fnv1a64);
}

#[test]
fn gradient_ramp_and_pull_window_control_quantize_strength() {
    let template = match SwingGrooveTemplate::straight(960, GrooveGrid::Sixteenth, 4) {
        Ok(item) => item,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let mut config = QuantizeConfig::standard();
    config.strength = QuantizeStrengthSpec {
        timing_strength: 1.0,
        velocity_strength: 0.0,
        duration_strength: 0.0,
        pull_window_ticks: Some(60),
        strength_curve: StrengthCurve::SmoothStep,
        gradient_ramp: Some(GradientRamp {
            start_tick: 0,
            end_tick: 960,
            start_factor: 0.0,
            end_factor: 1.0,
            curve: StrengthCurve::Linear,
        }),
    };
    let notes = [
        sample_note(1, 30, 120, 90),
        sample_note(2, 990, 120, 90),
        sample_note(3, 560, 120, 90),
    ];
    let report = match quantize_notes_with_groove(&template, &config, &notes) {
        Ok(item) => item,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let by_id = |id: u64| report.notes.iter().find(|item| item.id == id).copied();
    let n1 = by_id(1);
    let n2 = by_id(2);
    let n3 = by_id(3);
    assert!(n1.is_some() && n2.is_some() && n3.is_some());
    if let (Some(a), Some(b), Some(c)) = (n1, n2, n3) {
        assert_eq!(a.quantized_start_tick, 29);
        assert_eq!(b.quantized_start_tick, 960);
        assert!(c.was_outside_pull_window);
        assert_eq!(c.quantized_start_tick, 560);
    }
    assert_eq!(report.skipped_window_count, 1);
}

#[test]
fn boundary_clamp_wrap_and_reject_modes_work() {
    let mut template = match SwingGrooveTemplate::straight(960, GrooveGrid::Sixteenth, 4) {
        Ok(item) => item,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let early = GrooveStepWeight {
        timing_offset_ratio: -0.5,
        timing_weight: 1.0,
        velocity_scale_percent: 100.0,
        velocity_bias: 0,
        duration_scale_percent: 100.0,
        swing_sensitivity: 0.0,
    };
    assert!(template.set_step(0, early).is_ok());

    let mut cfg_clamp = QuantizeConfig::standard();
    cfg_clamp.boundary = BoundarySpec {
        mode: BoundaryClampMode::ClampToGridRange,
        grid_min_tick: 0,
        grid_max_tick: Some(3840),
        clamp_note_end: true,
        preserve_nonzero_duration: true,
        overlap_policy: OverlapPolicy::AllowOverlap,
    };
    let notes = [sample_note(1, 0, 200, 100), sample_note(2, 3700, 400, 100)];
    let report = match quantize_notes_with_groove(&template, &cfg_clamp, &notes) {
        Ok(item) => item,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(report.notes[0].quantized_start_tick, 0);
    assert!(report.notes[0].was_clamped);
    assert!(report.notes[1].was_clamped);
    assert!(
        report.notes[1]
            .quantized_start_tick
            .saturating_add(report.notes[1].quantized_duration_tick)
            <= 3840
    );

    let mut cfg_wrap = cfg_clamp;
    cfg_wrap.boundary.mode = BoundaryClampMode::WrapCycle;
    cfg_wrap.boundary.clamp_note_end = false;
    let wrap_report =
        match quantize_notes_with_groove(&template, &cfg_wrap, &[sample_note(1, 0, 120, 100)]) {
            Ok(item) => item,
            Err(err) => {
                assert!(false, "{err}");
                return;
            }
        };
    assert_eq!(wrap_report.notes[0].quantized_start_tick, 3720);

    let mut cfg_reject = cfg_clamp;
    cfg_reject.boundary.mode = BoundaryClampMode::RejectOutOfBounds;
    let err = quantize_notes_with_groove(&template, &cfg_reject, &[sample_note(1, 0, 120, 100)]);
    assert_eq!(err, Err(SwingGrooveError::NoteOutOfGridBounds));
}

#[test]
fn overlap_policy_trims_previous_same_voice_note() {
    let template = match SwingGrooveTemplate::straight(960, GrooveGrid::Sixteenth, 4) {
        Ok(item) => item,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let mut config = QuantizeConfig::standard();
    config.boundary.overlap_policy = OverlapPolicy::TrimPreviousToNextStart;
    let notes = [sample_note(1, 0, 500, 100), sample_note(2, 240, 200, 100)];
    let report = match quantize_notes_with_groove(&template, &config, &notes) {
        Ok(item) => item,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(report.overlap_trimmed_count, 1);
    assert_eq!(report.notes[0].quantized_duration_tick, 240);
    assert!(report.notes[0].was_overlap_trimmed);
}

#[test]
fn validation_errors_return_chinese_messages() {
    assert_eq!(
        SwingGrooveTemplate::straight(8, GrooveGrid::Sixteenth, 4),
        Err(SwingGrooveError::InvalidPpq)
    );
    let template = match SwingGrooveTemplate::straight(960, GrooveGrid::Sixteenth, 4) {
        Ok(item) => item,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let config = QuantizeConfig::standard();
    assert_eq!(
        quantize_notes_with_groove(&template, &config, &[]),
        Err(SwingGrooveError::EmptyNoteList)
    );
    let dup = [sample_note(1, 0, 100, 90), sample_note(1, 240, 100, 90)];
    assert_eq!(
        quantize_notes_with_groove(&template, &config, &dup),
        Err(SwingGrooveError::DuplicateNoteId)
    );
    let msg = SwingGrooveError::DuplicateNoteId.to_string();
    assert!(msg.contains("重复"));
}
