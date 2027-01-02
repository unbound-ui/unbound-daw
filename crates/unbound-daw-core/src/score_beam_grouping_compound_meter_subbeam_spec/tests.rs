use super::{
    BeamGeometryConfig, BeamNoteEvent, BeamSpecError, BeamletDirection, CompoundMeterSpec,
    MeterCategory, RestBreakPolicy, SubbeamBreakMode, compute_clamped_beam_slope,
    compute_compound_beam_layout, validate_beam_layout,
};

fn note(id: u64, start: u64, dur: u64, depth: u8, y_sp: f64, x_sp: f64) -> BeamNoteEvent {
    BeamNoteEvent {
        note_id: id,
        start_tick: start,
        duration_ticks: dur,
        beam_depth: depth,
        is_rest: false,
        staff_pos_sp: y_sp,
        x_sp,
        stem_up: true,
    }
}

fn rest(id: u64, start: u64, dur: u64, x_sp: f64) -> BeamNoteEvent {
    BeamNoteEvent {
        note_id: id,
        start_tick: start,
        duration_ticks: dur,
        beam_depth: 1,
        is_rest: true,
        staff_pos_sp: 0.0,
        x_sp,
        stem_up: true,
    }
}

#[test]
fn six_eight_splits_six_eighths_into_two_groups() {
    let spec = CompoundMeterSpec::six_eight(960).ok();
    assert!(spec.is_some());
    let spec = match spec {
        Some(v) => v,
        None => return,
    };
    assert_eq!(spec.category, MeterCategory::Compound);
    assert_eq!(spec.beat_groups, vec![3, 3]);
    assert_eq!(spec.unit_ticks(), Ok(480));
    assert_eq!(spec.bar_ticks(), Ok(2880));
    assert_eq!(spec.beat_boundaries(), Ok(vec![(0, 1440), (1440, 2880)]));

    let events: Vec<BeamNoteEvent> = (0..6)
        .map(|i| note(i + 1, i * 480, 480, 1, 0.0, i as f64 * 3.0))
        .collect();

    let layout = match compute_compound_beam_layout(&spec, &events) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外失败：{e}");
            return;
        }
    };
    assert_eq!(validate_beam_layout(&spec, &events, &layout), Ok(()));
    assert_eq!(layout.summary.total_groups, 2);
    assert_eq!(layout.summary.total_subbeams, 0);
    assert_eq!(layout.summary.total_beamlets, 0);
    assert_eq!(layout.summary.flat_groups, 2);
    assert_eq!(layout.groups[0].note_ids, vec![1, 2, 3]);
    assert_eq!(layout.groups[1].note_ids, vec![4, 5, 6]);
    assert_eq!(layout.summary.groups_per_beat.get(&0), Some(&1));
    assert_eq!(layout.summary.groups_per_beat.get(&1), Some(&1));
}

#[test]
fn nine_eight_and_twelve_eight_boundaries() {
    let spec9 = match CompoundMeterSpec::nine_eight(960) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "9/8 构造失败：{e}");
            return;
        }
    };
    assert_eq!(spec9.beat_groups, vec![3, 3, 3]);
    assert_eq!(spec9.bar_ticks(), Ok(4320));
    assert_eq!(
        spec9.beat_boundaries(),
        Ok(vec![(0, 1440), (1440, 2880), (2880, 4320)])
    );

    let spec12 = match CompoundMeterSpec::twelve_eight(960) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "12/8 构造失败：{e}");
            return;
        }
    };
    assert_eq!(spec12.beat_groups, vec![3, 3, 3, 3]);
    assert_eq!(spec12.bar_ticks(), Ok(5760));
    assert_eq!(spec12.beat_index_for_tick(4320), Ok(Some(3)));
    assert_eq!(spec12.beat_index_for_tick(5760), Ok(None));
    assert_eq!(
        spec12.subdivision_boundaries(1),
        Ok(vec![1440, 1920, 2400, 2880])
    );
}

#[test]
fn secondary_subbeam_breaks_at_subdivision_unit_in_six_eight() {
    let spec = match CompoundMeterSpec::six_eight(960) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "构造失败：{e}");
            return;
        }
    };
    let events: Vec<BeamNoteEvent> = (0..6)
        .map(|i| note(i + 1, i * 240, 240, 2, 0.0, i as f64 * 2.0))
        .collect();

    let layout = match compute_compound_beam_layout(&spec, &events) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "计算失败：{e}");
            return;
        }
    };
    assert_eq!(validate_beam_layout(&spec, &events, &layout), Ok(()));
    assert_eq!(layout.summary.total_groups, 1);
    assert_eq!(layout.summary.total_subbeams, 3);
    assert_eq!(layout.summary.total_beamlets, 0);
    assert_eq!(layout.groups[0].subbeams[0].start_note_id, 1);
    assert_eq!(layout.groups[0].subbeams[0].end_note_id, 2);
    assert_eq!(layout.groups[0].subbeams[1].start_note_id, 3);
    assert_eq!(layout.groups[0].subbeams[1].end_note_id, 4);
    assert_eq!(layout.groups[0].subbeams[2].start_note_id, 5);
    assert_eq!(layout.groups[0].subbeams[2].end_note_id, 6);
}

#[test]
fn continuous_within_beat_keeps_single_secondary_subbeam() {
    let mut spec = match CompoundMeterSpec::six_eight(960) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "构造失败：{e}");
            return;
        }
    };
    spec.subbeam_mode = SubbeamBreakMode::ContinuousWithinBeat;
    let events: Vec<BeamNoteEvent> = (0..6)
        .map(|i| note(i + 1, i * 240, 240, 2, 0.0, i as f64 * 2.0))
        .collect();

    let layout = match compute_compound_beam_layout(&spec, &events) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "计算失败：{e}");
            return;
        }
    };
    assert_eq!(layout.summary.total_subbeams, 1);
    assert_eq!(layout.groups[0].subbeams[0].start_note_id, 1);
    assert_eq!(layout.groups[0].subbeams[0].end_note_id, 6);
}

#[test]
fn broken_beamlet_points_inward_and_clamps_length() {
    let spec = match CompoundMeterSpec::six_eight(960) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "构造失败：{e}");
            return;
        }
    };
    let events = vec![
        note(1, 0, 720, 1, 0.0, 0.0),
        note(2, 720, 240, 2, 0.5, 4.0),
        note(3, 960, 480, 1, 1.0, 6.0),
    ];

    let layout = match compute_compound_beam_layout(&spec, &events) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "计算失败：{e}");
            return;
        }
    };
    assert_eq!(validate_beam_layout(&spec, &events, &layout), Ok(()));
    assert_eq!(layout.groups[0].beamlets.len(), 1);
    let bl = &layout.groups[0].beamlets[0];
    assert_eq!(bl.note_id, 2);
    assert_eq!(bl.level, 2);
    assert_eq!(bl.direction, BeamletDirection::TowardPrev);
    assert!((bl.length_sp - 1.10).abs() < 1e-6);

    let tight_events = vec![
        note(1, 0, 720, 1, 0.0, 0.0),
        note(2, 720, 240, 2, 0.5, 2.0),
        note(3, 960, 480, 1, 1.0, 4.0),
    ];
    let tight_layout = match compute_compound_beam_layout(&spec, &tight_events) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "紧凑跨度计算失败：{e}");
            return;
        }
    };
    let tight_bl = &tight_layout.groups[0].beamlets[0];
    assert_eq!(tight_bl.direction, BeamletDirection::TowardPrev);
    assert!((tight_bl.length_sp - 0.90).abs() < 1e-6);
}

#[test]
fn rest_policies_control_primary_beam_bridging() {
    let mut spec = match CompoundMeterSpec::six_eight(960) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "构造失败：{e}");
            return;
        }
    };
    let events = vec![
        note(1, 0, 480, 1, 0.0, 0.0),
        rest(2, 480, 480, 3.0),
        note(3, 960, 480, 1, 0.0, 6.0),
    ];

    let layout_break = match compute_compound_beam_layout(&spec, &events) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "断开策略计算失败：{e}");
            return;
        }
    };
    assert_eq!(layout_break.summary.total_groups, 0);
    assert_eq!(layout_break.summary.unbeamed_note_ids.len(), 2);

    spec.rest_policy = RestBreakPolicy::KeepPrimaryBreakSecondary;
    let layout_keep = match compute_compound_beam_layout(&spec, &events) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "跨休止策略计算失败：{e}");
            return;
        }
    };
    assert_eq!(layout_keep.summary.total_groups, 1);
    assert!(layout_keep.groups[0].has_interior_rest);
    assert_eq!(layout_keep.groups[0].note_ids, vec![1, 3]);
}

#[test]
fn additive_compound_meters_group_asymmetric_beats() {
    let spec7 = match CompoundMeterSpec::seven_eight_two_two_three(960) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "7/8 构造失败：{e}");
            return;
        }
    };
    assert_eq!(spec7.category, MeterCategory::AdditiveCompound);
    assert_eq!(
        spec7.beat_boundaries(),
        Ok(vec![(0, 960), (960, 1920), (1920, 3360)])
    );

    let events: Vec<BeamNoteEvent> = (0..7)
        .map(|i| note(i + 1, i * 480, 480, 1, 0.0, i as f64 * 3.0))
        .collect();
    let layout = match compute_compound_beam_layout(&spec7, &events) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "7/8 计算失败：{e}");
            return;
        }
    };
    assert_eq!(validate_beam_layout(&spec7, &events, &layout), Ok(()));
    assert_eq!(layout.summary.total_groups, 3);
    assert_eq!(layout.groups[0].note_ids, vec![1, 2]);
    assert_eq!(layout.groups[1].note_ids, vec![3, 4]);
    assert_eq!(layout.groups[2].note_ids, vec![5, 6, 7]);
}

#[test]
fn slope_clamps_and_flattens_on_oscillating_contour() {
    let cfg = BeamGeometryConfig::standard();
    let steep = vec![
        note(1, 0, 480, 1, 0.0, 0.0),
        note(2, 480, 480, 1, 10.0, 3.0),
    ];
    let refs_steep: Vec<&BeamNoteEvent> = steep.iter().collect();
    let (s, flat) = compute_clamped_beam_slope(&refs_steep, &cfg);
    assert!(!flat);
    assert!((s - 0.25).abs() < 1e-6);

    let alt = vec![
        note(1, 0, 480, 1, 0.0, 0.0),
        note(2, 480, 480, 1, 4.0, 3.0),
        note(3, 960, 480, 1, 0.0, 6.0),
    ];
    let refs_alt: Vec<&BeamNoteEvent> = alt.iter().collect();
    let (s_alt, flat_alt) = compute_clamped_beam_slope(&refs_alt, &cfg);
    assert!(flat_alt);
    assert!((s_alt - 0.0).abs() < 1e-6);
}

#[test]
fn validation_rejects_invalid_meters_and_events_with_chinese_errors() {
    let err = CompoundMeterSpec::compound(4, 4, 960);
    assert_eq!(
        err,
        Err(BeamSpecError::UnsupportedCompoundMeter {
            numerator: 4,
            denominator: 4
        })
    );
    if let Err(e) = err {
        let msg = e.to_string();
        assert!(msg.contains("复拍子"));
    }

    let spec = match CompoundMeterSpec::six_eight(960) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "构造失败：{e}");
            return;
        }
    };
    let unsorted = vec![
        note(1, 960, 480, 1, 0.0, 3.0),
        note(2, 480, 480, 1, 0.0, 0.0),
    ];
    let res = compute_compound_beam_layout(&spec, &unsorted);
    assert!(matches!(res, Err(BeamSpecError::UnsortedEvents { .. })));

    let cross = vec![note(1, 2600, 480, 1, 0.0, 0.0)];
    let res_cross = compute_compound_beam_layout(&spec, &cross);
    assert!(matches!(
        res_cross,
        Err(BeamSpecError::EventCrossesBarline { .. })
    ));
}
