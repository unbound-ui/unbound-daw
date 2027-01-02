use super::{
    BeamInputItem, BeamLayoutConfig, BeamSpecError, BrokenBeamSide, MeterKind, NotationItemKind,
    RestBeamingPolicy, SecondaryBreakPolicy, StemDirection, TimeSignature, beam_count_for_duration,
    format_beam_report_summary, plan_measure_beams, resolve_stem_direction,
};

fn note(
    index: usize,
    voice: u16,
    start_tick: u32,
    duration_ticks: u32,
    staff_pos: i32,
    x: f64,
) -> BeamInputItem {
    BeamInputItem {
        index,
        voice,
        start_tick,
        duration_ticks,
        kind: NotationItemKind::Note,
        staff_position: staff_pos,
        x_spaces: x,
    }
}

fn rest(index: usize, voice: u16, start_tick: u32, duration_ticks: u32, x: f64) -> BeamInputItem {
    BeamInputItem {
        index,
        voice,
        start_tick,
        duration_ticks,
        kind: NotationItemKind::Rest,
        staff_position: 0,
        x_spaces: x,
    }
}

#[test]
fn time_signature_validation_and_default_groups() {
    let ts_4_4 = TimeSignature::new(4, 4);
    assert!(ts_4_4.is_ok());
    if let Ok(ts) = ts_4_4 {
        assert_eq!(ts.meter_kind(), MeterKind::Simple);
        assert_eq!(ts.default_group_units(), vec![2, 2]);
        assert_eq!(ts.measure_ticks(480), Ok(1920));
    }

    let ts_6_8 = TimeSignature::new(6, 8);
    assert!(ts_6_8.is_ok());
    if let Ok(ts) = ts_6_8 {
        assert_eq!(ts.meter_kind(), MeterKind::Compound);
        assert_eq!(ts.default_group_units(), vec![3, 3]);
        assert_eq!(ts.measure_ticks(480), Ok(1440));
    }

    let ts_7_8 = TimeSignature::new(7, 8);
    assert!(ts_7_8.is_ok());
    if let Ok(ts) = ts_7_8 {
        assert_eq!(ts.meter_kind(), MeterKind::Irregular);
        assert_eq!(ts.default_group_units(), vec![2, 2, 3]);
        assert_eq!(ts.measure_ticks(480), Ok(1680));
    }

    assert!(matches!(
        TimeSignature::new(0, 4),
        Err(BeamSpecError::InvalidTimeSignature(_))
    ));
    assert!(matches!(
        TimeSignature::new(4, 3),
        Err(BeamSpecError::InvalidTimeSignature(_))
    ));
    assert!(matches!(
        TimeSignature::new(4, 128),
        Err(BeamSpecError::InvalidTimeSignature(_))
    ));
}

#[test]
fn config_validation_rejects_bad_parameters_with_chinese_errors() {
    let mut cfg = BeamLayoutConfig::default();
    cfg.custom_groups = Some(vec![2, 1]);
    let err = cfg.validate();
    assert!(matches!(err, Err(BeamSpecError::InvalidCustomGrouping(_))));
    if let Err(e) = err {
        assert!(e.to_string().contains("自定义分组无效"));
    }

    let mut cfg2 = BeamLayoutConfig::default();
    cfg2.max_slope = 2.5;
    assert!(matches!(
        cfg2.validate(),
        Err(BeamSpecError::InvalidSlopeParameter(_))
    ));

    let mut cfg3 = BeamLayoutConfig::default();
    cfg3.slope_damping = 1.2;
    assert!(matches!(
        cfg3.validate(),
        Err(BeamSpecError::InvalidSlopeParameter(_))
    ));

    let mut cfg4 = BeamLayoutConfig::default();
    cfg4.ticks_per_quarter = 0;
    assert!(matches!(
        cfg4.validate(),
        Err(BeamSpecError::InvalidTicksPerQuarter(_))
    ));

    let mut cfg5 = BeamLayoutConfig::default();
    cfg5.min_stem_length_spaces = 0.0;
    assert!(matches!(
        cfg5.validate(),
        Err(BeamSpecError::InvalidStemParameter(_))
    ));
}

#[test]
fn beam_level_classification() {
    assert_eq!(beam_count_for_duration(480, 480), 0);
    assert_eq!(beam_count_for_duration(240, 480), 1);
    assert_eq!(beam_count_for_duration(120, 480), 2);
    assert_eq!(beam_count_for_duration(60, 480), 3);
    assert_eq!(beam_count_for_duration(30, 480), 4);
    assert_eq!(beam_count_for_duration(0, 480), 0);
}

#[test]
fn compound_meter_grouping_and_secondary_break_and_hooks() {
    let cfg = BeamLayoutConfig {
        time_signature: TimeSignature {
            numerator: 6,
            denominator: 8,
        },
        secondary_break_policy: SecondaryBreakPolicy::BreakAtBeat,
        ..BeamLayoutConfig::default()
    };

    let items = vec![
        note(0, 1, 0, 120, -2, 0.0),
        note(1, 1, 120, 240, -1, 2.0),
        note(2, 1, 360, 120, 0, 4.0),
        note(3, 1, 480, 120, 1, 6.0),
        note(4, 1, 600, 120, 2, 8.0),
        note(5, 1, 720, 240, 1, 10.0),
        note(6, 1, 960, 240, 0, 12.0),
        note(7, 1, 1200, 240, -1, 14.0),
    ];

    let report = plan_measure_beams(&items, &cfg);
    assert!(report.is_ok());
    if let Ok(r) = report {
        assert_eq!(r.meter_kind, MeterKind::Compound);
        assert_eq!(r.groups.len(), 2);
        assert_eq!(r.groups[0].note_indices, vec![0, 1, 2, 3, 4]);
        assert_eq!(r.groups[1].note_indices, vec![5, 6, 7]);
        assert!(r.hook_count >= 1);
        assert!(
            r.groups[0]
                .segments
                .iter()
                .any(|s| s.level == 2 && s.hook_side == BrokenBeamSide::RightHook)
        );
        let summary = format_beam_report_summary(&r);
        assert!(summary.contains("复合拍子"));
        assert!(summary.contains("符杠组=2"));
    }
}

#[test]
fn rest_beaming_policies_behave_distinctly() {
    let items = vec![
        rest(0, 1, 0, 240, 0.0),
        note(1, 1, 240, 240, -2, 2.0),
        rest(2, 1, 480, 240, 4.0),
        note(3, 1, 720, 240, -1, 6.0),
        rest(4, 1, 960, 240, 8.0),
    ];

    let cfg_break = BeamLayoutConfig {
        rest_policy: RestBeamingPolicy::BreakAtRest,
        ..BeamLayoutConfig::default()
    };
    let r_break = plan_measure_beams(&items, &cfg_break);
    assert!(r_break.is_ok());
    if let Ok(r) = r_break {
        assert_eq!(r.groups.len(), 0);
    }

    let cfg_short = BeamLayoutConfig {
        rest_policy: RestBeamingPolicy::BeamOverShortRests,
        max_bridged_rest_ticks: 240,
        ..BeamLayoutConfig::default()
    };
    let r_short = plan_measure_beams(&items, &cfg_short);
    assert!(r_short.is_ok());
    if let Ok(r) = r_short {
        assert_eq!(r.groups.len(), 1);
        assert_eq!(r.groups[0].note_indices, vec![1, 3]);
        assert_eq!(r.bridged_rest_count, 1);
    }

    let cfg_all = BeamLayoutConfig {
        rest_policy: RestBeamingPolicy::BeamOverAllRests,
        ..BeamLayoutConfig::default()
    };
    let r_all = plan_measure_beams(&items, &cfg_all);
    assert!(r_all.is_ok());
    if let Ok(r) = r_all {
        assert_eq!(r.groups.len(), 1);
        assert_eq!(r.groups[0].note_indices, vec![1, 3]);
        assert_eq!(r.bridged_rest_count, 1);
    }
}

#[test]
fn stem_direction_voting_and_slope_clamping_and_collision_prevention() {
    let up_notes = [note(0, 1, 0, 240, -6, 0.0), note(1, 1, 240, 240, 2, 2.0)];
    let up_refs: Vec<&BeamInputItem> = up_notes.iter().collect();
    assert_eq!(resolve_stem_direction(&up_refs, None), StemDirection::Up);
    assert_eq!(
        resolve_stem_direction(&up_refs, Some(StemDirection::Down)),
        StemDirection::Down
    );

    let cfg = BeamLayoutConfig {
        max_slope: 0.4,
        slope_damping: 1.0,
        min_stem_length_spaces: 3.5,
        min_clearance_spaces: 2.5,
        ..BeamLayoutConfig::default()
    };

    let steep_items = vec![
        note(0, 1, 0, 60, -8, 0.0),
        note(1, 1, 60, 60, 4, 1.5),
        note(2, 1, 120, 60, 8, 3.0),
    ];

    let report = plan_measure_beams(&steep_items, &cfg);
    assert!(report.is_ok());
    if let Ok(r) = report {
        assert_eq!(r.groups.len(), 1);
        let grp = &r.groups[0];
        assert!(grp.geometry.slope_clamped);
        assert!((grp.geometry.clamped_slope.abs() - 0.4).abs() < 1e-6);
        assert!(grp.geometry.collisions_prevented > 0);
        for stem_len in grp.geometry.per_note_stem_lengths.values() {
            assert!(*stem_len >= cfg.min_stem_length_spaces - 1e-6);
        }
    }
}

#[test]
fn irregular_meter_custom_grouping_and_concave_slope_flattening() {
    let cfg = BeamLayoutConfig {
        time_signature: TimeSignature {
            numerator: 5,
            denominator: 8,
        },
        custom_groups: Some(vec![2, 3]),
        secondary_break_policy: SecondaryBreakPolicy::KeepContinuous,
        ..BeamLayoutConfig::default()
    };

    let items = vec![
        note(0, 2, 0, 240, 2, 0.0),
        note(1, 2, 240, 240, 4, 2.0),
        note(2, 2, 480, 240, -1, 4.0),
        note(3, 2, 720, 240, 5, 6.0),
        note(4, 2, 960, 240, 3, 8.0),
    ];

    let report = plan_measure_beams(&items, &cfg);
    assert!(report.is_ok());
    if let Ok(r) = report {
        assert_eq!(r.meter_kind, MeterKind::Irregular);
        assert_eq!(r.groups.len(), 2);
        assert_eq!(r.groups[0].note_indices, vec![0, 1]);
        assert_eq!(r.groups[1].note_indices, vec![2, 3, 4]);
        assert_eq!(r.groups[1].geometry.direction, StemDirection::Down);
        assert_eq!(r.group_count_by_voice.get(&2), Some(&2));
    }

    let cfg_concave = BeamLayoutConfig {
        time_signature: TimeSignature {
            numerator: 5,
            denominator: 8,
        },
        custom_groups: Some(vec![2, 3]),
        force_direction: Some(StemDirection::Up),
        ..BeamLayoutConfig::default()
    };
    let report_concave = plan_measure_beams(&items, &cfg_concave);
    assert!(report_concave.is_ok());
    if let Ok(r) = report_concave {
        assert!(r.groups[1].geometry.raw_slope.abs() < 1e-6);
    }
}
