use super::*;

fn sample_input(id: &str, start_tick: u64, end_tick: u64) -> LoopRegionInput {
    LoopRegionInput {
        region_id: String::from(id),
        start_tick,
        end_tick,
        enabled: true,
        punch_in_tick: None,
        punch_out_tick: None,
        max_takes: 8,
    }
}

#[test]
fn validates_default_config_and_bar_alignment() {
    let config = default_loop_count_in_config();
    assert!(validate_config(&config).is_ok());
    let bar = 960 * 4;
    let input = sample_input("verse-loop", bar * 2, bar * 6);
    let report = validate_loop_region_and_count_in(&input, CountInMode::Bars(2), &config);
    assert!(report.is_ok());
    let Ok(report) = report else {
        return;
    };
    assert_eq!(report.loop_spec.length_bars, 4);
    assert_eq!(report.loop_spec.length_beats, 16);
    assert!(!report.loop_spec.was_snapped);
    assert_eq!(report.count_in_spec.total_ticks, bar * 2);
    assert_eq!(report.count_in_spec.pre_roll_start_tick, 0);
    assert!(!report.count_in_spec.clamped_to_timeline_start);
    assert!(report.tags.contains("enabled"));
    assert!(report.tags.contains("count_in_active"));
}

#[test]
fn rejects_unaligned_bounds_when_auto_snap_disabled() {
    let config = default_loop_count_in_config();
    let bar = 960 * 4;
    let input_start = sample_input("bad-start", bar + 120, bar * 3);
    assert_eq!(
        evaluate_loop_region_spec(&input_start, &config),
        Err(LoopRegionCountInError::LoopStartUnaligned {
            start_tick: bar + 120,
            grid_ticks: bar,
        })
    );
    let input_end = sample_input("bad-end", bar, bar * 3 + 240);
    assert_eq!(
        evaluate_loop_region_spec(&input_end, &config),
        Err(LoopRegionCountInError::LoopEndUnaligned {
            end_tick: bar * 3 + 240,
            grid_ticks: bar,
        })
    );
}

#[test]
fn auto_snaps_to_bar_and_clamps_pre_roll() {
    let mut config = default_loop_count_in_config();
    config.auto_snap_to_policy = true;
    let bar = 960 * 4;
    let input = sample_input("chorus", 500, bar * 2 + 100);
    let report = validate_loop_region_and_count_in(&input, CountInMode::Bars(2), &config);
    assert!(report.is_ok());
    let Ok(report) = report else {
        return;
    };
    assert_eq!(report.loop_spec.aligned_start_tick, 0);
    assert_eq!(report.loop_spec.aligned_end_tick, bar * 3);
    assert!(report.loop_spec.was_snapped);
    assert_eq!(report.count_in_spec.pre_roll_start_tick, 0);
    assert!(report.count_in_spec.clamped_to_timeline_start);
    assert!(report.tags.contains("auto_snapped"));
    assert!(report.tags.contains("pre_roll_clamped"));
    assert_eq!(report.warnings.len(), 2);
}

#[test]
fn supports_beat_and_free_tick_policies() {
    let mut beat_config = default_loop_count_in_config();
    beat_config.alignment_policy = LoopAlignmentPolicy::BeatBoundary;
    let input = sample_input("beat-loop", 960, 960 * 5);
    let spec = evaluate_loop_region_spec(&input, &beat_config);
    assert!(spec.is_ok());
    let Ok(spec) = spec else {
        return;
    };
    assert_eq!(spec.length_ticks, 960 * 4);
    assert_eq!(spec.length_beats, 4);

    let mut free_config = default_loop_count_in_config();
    free_config.alignment_policy = LoopAlignmentPolicy::FreeTick;
    let free_input = sample_input("free-loop", 123, 123 + 960 * 4);
    let free_spec = evaluate_loop_region_spec(&free_input, &free_config);
    assert!(free_spec.is_ok());
}

#[test]
fn validates_count_in_bar_and_beat_boundaries() {
    let mut config = default_loop_count_in_config();
    config.count_in_bounds = CountInBoundsConfig {
        min_bars: 1,
        max_bars: 4,
        default_bars: 2,
        allow_zero_bars: false,
        min_beats: 2,
        max_beats: 12,
    };
    let bar = 960 * 4;
    assert_eq!(
        evaluate_count_in_spec(CountInMode::Bars(0), bar, &config),
        Err(LoopRegionCountInError::CountInZeroDisallowed)
    );
    assert_eq!(
        evaluate_count_in_spec(CountInMode::Bars(5), bar, &config),
        Err(LoopRegionCountInError::CountInBarsOutOfRange {
            bars: 5,
            min_bars: 1,
            max_bars: 4,
        })
    );
    assert_eq!(
        evaluate_count_in_spec(CountInMode::Beats(1), bar, &config),
        Err(LoopRegionCountInError::CountInBeatsOutOfRange {
            beats: 1,
            min_beats: 2,
            max_beats: 12,
        })
    );
    assert_eq!(clamp_count_in_bars(0, &config.count_in_bounds), Ok(1));
    assert_eq!(clamp_count_in_bars(9, &config.count_in_bounds), Ok(4));
    let beats_ok = evaluate_count_in_spec(CountInMode::Beats(6), bar * 4, &config);
    assert!(beats_ok.is_ok());
    let Ok(beats_ok) = beats_ok else {
        return;
    };
    assert_eq!(beats_ok.effective_bars, 2);
    assert_eq!(beats_ok.total_ticks, 960 * 6);
}

#[test]
fn validates_punch_bounds_and_time_signature() {
    let config = default_loop_count_in_config();
    let bar = 960 * 4;
    let mut input = sample_input("punch-ok", bar, bar * 5);
    input.punch_in_tick = Some(bar * 2);
    input.punch_out_tick = Some(bar * 4);
    let report = validate_loop_region_and_count_in(&input, CountInMode::Disabled, &config);
    assert!(report.is_ok());
    let Ok(report) = report else {
        return;
    };
    assert!(report.tags.contains("punch_enabled"));

    input.punch_in_tick = Some(bar * 4);
    input.punch_out_tick = Some(bar * 2);
    assert_eq!(
        evaluate_loop_region_spec(&input, &config),
        Err(LoopRegionCountInError::InvalidPunchRange {
            punch_in_tick: Some(bar * 4),
            punch_out_tick: Some(bar * 2),
        })
    );

    assert!(
        validate_time_signature(TimeSignatureSpec {
            numerator: 4,
            denominator: 3,
        })
        .is_err()
    );
    assert!(
        validate_time_signature(TimeSignatureSpec {
            numerator: 6,
            denominator: 8,
        })
        .is_ok()
    );
}

#[test]
fn handles_batch_duplicate_overlap_and_zh_messages() {
    let config = default_loop_count_in_config();
    let bar = 960 * 4;
    let items = vec![
        (sample_input("r1", 0, bar * 4), CountInMode::Bars(1)),
        (sample_input("r2", bar * 4, bar * 8), CountInMode::Disabled),
    ];
    let batch = validate_loop_region_batch(&items, &config);
    assert!(batch.is_ok());
    let Ok(batch) = batch else {
        return;
    };
    assert_eq!(collect_enabled_region_ids(&batch).len(), 2);
    let specs: Vec<LoopRegionSpec> = batch.values().map(|r| r.loop_spec.clone()).collect();
    assert!(!has_overlapping_loop_regions(&specs));

    let dup_items = vec![
        (sample_input("dup", 0, bar * 2), CountInMode::Disabled),
        (sample_input("dup", bar * 2, bar * 4), CountInMode::Disabled),
    ];
    let dup_err = validate_loop_region_batch(&dup_items, &config);
    assert_eq!(
        dup_err,
        Err(LoopRegionCountInError::DuplicateRegionId {
            region_id: String::from("dup"),
        })
    );

    let err_msg = LoopRegionCountInError::EmptyRegionId.to_string();
    assert!(err_msg.contains("循环区域标识不能为空"));
    assert!(validate_loop_region_batch(&[], &config).is_err());

    let overlap_specs = vec![
        evaluate_loop_region_spec(&sample_input("a", 0, bar * 3), &config),
        evaluate_loop_region_spec(&sample_input("b", bar * 2, bar * 5), &config),
    ];
    if let [Ok(a), Ok(b)] = overlap_specs.as_slice() {
        assert!(has_overlapping_loop_regions(&[a.clone(), b.clone()]));
    }
}
