use super::{
    BeamBreakReason, BeamEntryKind, BeamGroupConfig, BeamInputEvent, BeamMeterKind, BeamMeterSpec,
    BeamRestSpanPolicy, BeamSlopePolicy, BeamSpecError, build_beam_grouping_plan,
    compute_beam_slope, validate_meter_spec, validate_slope_policy,
};

fn note_ev(
    id: u64,
    voice: u8,
    start: u32,
    dur: u32,
    x: f64,
    pos: f64,
    flags: u8,
) -> BeamInputEvent {
    BeamInputEvent {
        id,
        voice_index: voice,
        start_tick: start,
        duration_ticks: dur,
        x_sp: x,
        kind: BeamEntryKind::Note {
            staff_position_sp: pos,
            flags,
        },
    }
}

fn rest_ev(id: u64, voice: u8, start: u32, dur: u32, x: f64, flags: u8) -> BeamInputEvent {
    BeamInputEvent {
        id,
        voice_index: voice,
        start_tick: start,
        duration_ticks: dur,
        x_sp: x,
        kind: BeamEntryKind::Rest { flags },
    }
}

#[test]
fn meter_presets_match_expected_primary_and_secondary_units() {
    let m44 = BeamMeterSpec::preset(4, 4, 960);
    assert!(m44.is_ok());
    if let Ok(spec) = m44 {
        assert_eq!(spec.kind, BeamMeterKind::SimpleQuadruple);
        assert_eq!(spec.ticks_per_bar(), Some(3840));
        assert_eq!(spec.primary_group_ticks, vec![1920, 1920]);
        assert_eq!(spec.secondary_subdivision_ticks, 960);
    }

    let m68 = BeamMeterSpec::preset(6, 8, 960);
    assert!(m68.is_ok());
    if let Ok(spec) = m68 {
        assert_eq!(spec.kind, BeamMeterKind::CompoundDuple);
        assert_eq!(spec.ticks_per_bar(), Some(2880));
        assert_eq!(spec.primary_group_ticks, vec![1440, 1440]);
    }

    let m78 = BeamMeterSpec::preset(7, 8, 960);
    assert!(m78.is_ok());
    if let Ok(spec) = m78 {
        assert_eq!(spec.kind, BeamMeterKind::IrregularSevenEight);
        assert_eq!(spec.ticks_per_bar(), Some(3360));
        assert_eq!(spec.primary_group_ticks, vec![960, 960, 1440]);
    }

    let bad = BeamMeterSpec::preset(3, 5, 960);
    assert!(matches!(bad, Err(BeamSpecError::InvalidMeter(_))));
}

#[test]
fn four_four_breaks_sixteenth_secondary_beam_at_beat_boundary() {
    let cfg = match BeamGroupConfig::for_signature(4, 4, 960) {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let events = vec![
        note_ev(1, 0, 0, 240, 0.0, 0.0, 2),
        note_ev(2, 0, 240, 240, 2.0, 0.5, 2),
        note_ev(3, 0, 480, 240, 4.0, 1.0, 2),
        note_ev(4, 0, 720, 240, 6.0, 1.5, 2),
        note_ev(5, 0, 960, 240, 8.0, 2.0, 2),
        note_ev(6, 0, 1200, 240, 10.0, 2.5, 2),
        note_ev(7, 0, 1440, 240, 12.0, 3.0, 2),
        note_ev(8, 0, 1680, 240, 14.0, 3.5, 2),
    ];
    let report = match build_beam_grouping_plan(&cfg, &events) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(report.groups.len(), 1);
    assert_eq!(report.total_secondary_breaks, 1);
    let brk = report.groups[0].secondary_breaks[0];
    assert_eq!(brk.after_event_id, 4);
    assert_eq!(brk.before_event_id, 5);
    assert_eq!(brk.keep_beam_count, 1);
    assert_eq!(brk.reason, BeamBreakReason::SecondarySubdivision);
}

#[test]
fn rest_policy_controls_break_and_cross_rest_beaming() {
    let mut cfg = match BeamGroupConfig::for_signature(4, 4, 960) {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let events = vec![
        note_ev(1, 0, 0, 480, 0.0, -1.0, 1),
        rest_ev(2, 0, 480, 480, 2.5, 1),
        note_ev(3, 0, 960, 480, 5.0, -0.5, 1),
        note_ev(4, 0, 1440, 480, 7.5, 0.0, 1),
    ];

    cfg.rest_policy = BeamRestSpanPolicy::BreakAtRest;
    let strict_report = match build_beam_grouping_plan(&cfg, &events) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(strict_report.total_rests_crossed, 0);
    assert!(strict_report.unbeamed_event_ids.contains(&1));
    assert!(strict_report.unbeamed_event_ids.contains(&2));
    assert_eq!(strict_report.groups.len(), 1);
    assert_eq!(strict_report.groups[0].note_ids, vec![3, 4]);

    cfg.rest_policy = BeamRestSpanPolicy::CrossRestWithStubs;
    let cross_report = match build_beam_grouping_plan(&cfg, &events) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(cross_report.groups.len(), 1);
    assert!(cross_report.groups[0].crosses_rest);
    assert_eq!(cross_report.groups[0].rest_ids, vec![2]);
    assert_eq!(cross_report.total_rests_crossed, 1);
}

#[test]
fn rest_duration_and_count_limits_break_beam() {
    let mut cfg = match BeamGroupConfig::for_signature(4, 4, 960) {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    cfg.rest_policy = BeamRestSpanPolicy::AllowInnerRest;
    cfg.max_inner_rest_ticks = 240;
    cfg.max_inner_rest_count = 1;

    let events = vec![
        note_ev(1, 0, 0, 240, 0.0, 0.0, 2),
        rest_ev(2, 0, 240, 240, 2.0, 2),
        note_ev(3, 0, 480, 240, 4.0, 0.5, 2),
        rest_ev(4, 0, 720, 240, 6.0, 2),
        note_ev(5, 0, 960, 240, 8.0, 1.0, 2),
        note_ev(6, 0, 1200, 240, 10.0, 1.5, 2),
    ];
    let report = match build_beam_grouping_plan(&cfg, &events) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(report.groups.len(), 2);
    assert_eq!(report.groups[0].member_ids, vec![1, 2, 3]);
    assert_eq!(report.groups[1].member_ids, vec![5, 6]);
    assert!(report.unbeamed_event_ids.contains(&4));
    assert_eq!(
        report
            .break_counts
            .get(BeamBreakReason::RestCountExceeded.label_zh())
            .copied(),
        Some(1)
    );
}

#[test]
fn slope_policy_clamps_steep_runs_and_flattens_concave_patterns() {
    let policy = BeamSlopePolicy::default();
    let steep = vec![
        note_ev(1, 0, 0, 480, 0.0, -3.0, 1),
        note_ev(2, 0, 480, 480, 2.0, 0.0, 1),
        note_ev(3, 0, 960, 480, 4.0, 3.0, 1),
    ];
    let steep_metrics = match compute_beam_slope(&steep, &policy) {
        Ok(m) => m,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert!(steep_metrics.was_clamped);
    assert!(!steep_metrics.was_flattened);
    assert!((steep_metrics.clamped_slope - 0.25).abs() <= 1e-6);
    assert!(steep_metrics.min_stem_length_sp >= policy.min_middle_stem_sp - 1e-6);

    let arch = vec![
        note_ev(10, 0, 0, 480, 0.0, 0.0, 1),
        note_ev(11, 0, 480, 480, 2.0, 2.0, 1),
        note_ev(12, 0, 960, 480, 4.0, 0.0, 1),
    ];
    let arch_metrics = match compute_beam_slope(&arch, &policy) {
        Ok(m) => m,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert!(arch_metrics.was_flattened);
    assert!((arch_metrics.clamped_slope).abs() <= 1e-6);
    assert!(arch_metrics.min_stem_length_sp >= policy.min_middle_stem_sp - 1e-6);
}

#[test]
fn slashes_and_separates_voices_and_bars() {
    let mut cfg = match BeamGroupConfig::for_signature(6, 8, 960) {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    cfg.slope_policy.slashed_grace_mark = true;

    let events = vec![
        note_ev(1, 0, 0, 480, 0.0, 0.0, 1),
        note_ev(2, 0, 480, 480, 2.0, 0.5, 1),
        note_ev(3, 0, 960, 480, 4.0, 1.0, 1),
        note_ev(4, 0, 1440, 480, 6.0, 1.5, 1),
        note_ev(5, 0, 1920, 480, 8.0, 1.0, 1),
        note_ev(6, 0, 2400, 480, 10.0, 0.5, 1),
        note_ev(7, 1, 0, 480, 0.0, -3.0, 1),
        note_ev(8, 1, 480, 480, 2.0, -3.0, 1),
        note_ev(9, 0, 2880, 480, 12.0, 0.0, 1),
        note_ev(10, 0, 3360, 480, 14.0, 0.0, 1),
    ];
    let report = match build_beam_grouping_plan(&cfg, &events) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(report.groups.len(), 4);
    assert!(report.groups.iter().all(|g| g.slashed));
    assert_eq!(report.grouped_event_ids.len(), 10);
    assert!(report.unbeamed_event_ids.is_empty());
}

#[test]
fn validation_rejects_invalid_slope_and_meter_and_overlapping_events() {
    let mut bad_slope = BeamSlopePolicy::default();
    bad_slope.max_abs_slope = 2.0;
    assert!(matches!(
        validate_slope_policy(&bad_slope),
        Err(BeamSpecError::InvalidSlopePolicy(_))
    ));

    let mut bad_meter = match BeamMeterSpec::preset(4, 4, 960) {
        Ok(m) => m,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    bad_meter.primary_group_ticks = vec![1000, 1000];
    assert!(matches!(
        validate_meter_spec(&bad_meter),
        Err(BeamSpecError::InvalidMeter(_))
    ));

    let cfg = match BeamGroupConfig::for_signature(4, 4, 960) {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let overlap = vec![
        note_ev(1, 0, 0, 480, 0.0, 0.0, 1),
        note_ev(2, 0, 240, 480, 2.0, 1.0, 1),
    ];
    assert!(matches!(
        build_beam_grouping_plan(&cfg, &overlap),
        Err(BeamSpecError::InvalidEventOrder(_))
    ));
}
