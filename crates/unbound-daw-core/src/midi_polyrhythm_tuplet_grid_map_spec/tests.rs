use super::*;

fn make_config(
    ppqn: u32,
    tuplet_notes: u32,
    base_units: u32,
    base_unit_ticks: u64,
    cycles: u32,
    diffusion_mode: DiffusionMode,
) -> Result<PolyrhythmGridConfig, PolyrhythmGridError> {
    Ok(PolyrhythmGridConfig {
        ppqn,
        ratio: PolyrhythmRatio::new(tuplet_notes, base_units)?,
        base_unit_ticks,
        origin_ticks: 0,
        phase_offset: RationalTicks::zero(),
        cycles,
        diffusion_mode,
        accent_pattern: AccentPatternSpec::AutoMetric,
    })
}

#[test]
fn triplet_3_over_2_exact_rational_and_zero_drift() -> Result<(), PolyrhythmGridError> {
    let cfg = make_config(480, 3, 2, 480, 4, DiffusionMode::CenteredBresenham)?;
    let grid = PolyrhythmGridMap::build(&cfg)?;

    assert_eq!(grid.cycle_span_ticks(), 960);
    assert_eq!(grid.total_span_ticks(), 3840);
    assert_eq!(grid.end_tick(), 3840);
    assert_eq!(grid.points().len(), 12);
    assert_eq!(grid.cumulative_drift_at_end(), 0);
    assert_eq!(grid.max_abs_error()?, RationalTicks::zero());

    let expected_ticks = [
        0, 320, 640, 960, 1280, 1600, 1920, 2240, 2560, 2880, 3200, 3520,
    ];
    for (idx, &expected) in expected_ticks.iter().enumerate() {
        assert_eq!(grid.points()[idx].tick, expected);
        assert_eq!(grid.points()[idx].step_duration_ticks, 320);
        assert_eq!(grid.points()[idx].error_num, 0);
    }
    Ok(())
}

#[test]
fn septuplet_7_over_8_error_diffusion_has_zero_cumulative_drift() -> Result<(), PolyrhythmGridError>
{
    let cfg = make_config(480, 7, 8, 240, 64, DiffusionMode::CenteredBresenham)?;
    let grid = PolyrhythmGridMap::build(&cfg)?;

    assert_eq!(grid.cycle_span_ticks(), 1920);
    assert_eq!(grid.total_span_ticks(), 1920 * 64);
    assert_eq!(grid.cumulative_drift_at_end(), 0);

    let max_err = grid.max_abs_error()?;
    let half_tick = RationalTicks::new(1, 2)?;
    assert!(max_err <= half_tick);

    for cycle in 0..64u32 {
        let downbeat_idx = (cycle * 7) as usize;
        let expected_tick = u64::from(cycle) * 1920;
        assert_eq!(grid.points()[downbeat_idx].tick, expected_tick);
        assert_eq!(grid.points()[downbeat_idx].error_num, 0);
    }

    let first_cycle_durations: Vec<u64> = grid.points()[0..7]
        .iter()
        .map(|p| p.step_duration_ticks)
        .collect();
    let sum_first_cycle: u64 = first_cycle_durations.iter().sum();
    assert_eq!(sum_first_cycle, 1920);
    for &dur in &first_cycle_durations {
        assert!(dur == 274 || dur == 275);
    }
    Ok(())
}

#[test]
fn quintuplet_5_over_4_floor_vs_centered_diffusion_bounds() -> Result<(), PolyrhythmGridError> {
    let cfg_floor = make_config(480, 5, 4, 121, 10, DiffusionMode::FloorAccumulator)?;
    let grid_floor = PolyrhythmGridMap::build(&cfg_floor)?;
    assert_eq!(grid_floor.cumulative_drift_at_end(), 0);
    for p in grid_floor.points() {
        assert!(p.error_num <= 0);
    }
    let max_floor_err = grid_floor.max_abs_error()?;
    assert!(max_floor_err < RationalTicks::from_integer(1));

    let cfg_centered = make_config(480, 5, 4, 121, 10, DiffusionMode::CenteredBresenham)?;
    let grid_centered = PolyrhythmGridMap::build(&cfg_centered)?;
    assert_eq!(grid_centered.cumulative_drift_at_end(), 0);
    let max_centered_err = grid_centered.max_abs_error()?;
    assert!(max_centered_err <= RationalTicks::new(1, 2)?);
    assert!(max_centered_err < max_floor_err);
    Ok(())
}

#[test]
fn arbitrary_m_over_n_with_origin_and_rational_phase_offset() -> Result<(), PolyrhythmGridError> {
    let cfg = PolyrhythmGridConfig {
        ppqn: default_ppqn(),
        ratio: PolyrhythmRatio::new(11, 8)?,
        base_unit_ticks: 240,
        origin_ticks: 1920,
        phase_offset: RationalTicks::new(3, 4)?,
        cycles: 3,
        diffusion_mode: DiffusionMode::CenteredBresenham,
        accent_pattern: AccentPatternSpec::AutoMetric,
    };
    let grid = PolyrhythmGridMap::build(&cfg)?;
    assert_eq!(grid.points().len(), 33);
    assert_eq!(grid.points()[0].tick, 1921);
    assert_eq!(grid.points()[11].tick, 1921 + 1920);
    assert_eq!(grid.points()[22].tick, 1921 + 3840);
    assert_eq!(grid.cumulative_drift_at_end(), 0);
    Ok(())
}

#[test]
fn multi_track_lcm_super_cycle_and_coincidences() -> Result<(), PolyrhythmGridError> {
    let tracks = vec![
        PolyrhythmTrackSpec {
            track_id: 1,
            ratio: PolyrhythmRatio::triplet_3_over_2(),
            base_unit_ticks: 480,
            accent_pattern: AccentPatternSpec::AutoMetric,
        },
        PolyrhythmTrackSpec {
            track_id: 2,
            ratio: PolyrhythmRatio::quintuplet_5_over_4(),
            base_unit_ticks: 480,
            accent_pattern: AccentPatternSpec::AutoMetric,
        },
        PolyrhythmTrackSpec {
            track_id: 3,
            ratio: PolyrhythmRatio::septuplet_7_over_8(),
            base_unit_ticks: 480,
            accent_pattern: AccentPatternSpec::AutoMetric,
        },
    ];

    let cycle =
        MultiTrackPolyrhythmCycle::compute(480, 0, DiffusionMode::CenteredBresenham, &tracks)?;

    assert_eq!(cycle.super_cycle_ticks, 3840);
    assert_eq!(cycle.pulse_subdivision_lcm, 105);
    assert_eq!(cycle.track_summaries.len(), 3);
    assert_eq!(cycle.track_summaries[0].cycles_in_super_cycle, 4);
    assert_eq!(cycle.track_summaries[0].total_steps_in_super_cycle, 12);
    assert_eq!(cycle.track_summaries[1].cycles_in_super_cycle, 2);
    assert_eq!(cycle.track_summaries[1].total_steps_in_super_cycle, 10);
    assert_eq!(cycle.track_summaries[2].cycles_in_super_cycle, 1);
    assert_eq!(cycle.track_summaries[2].total_steps_in_super_cycle, 7);

    assert!(!cycle.coincidences.is_empty());
    assert_eq!(cycle.coincidences[0].exact_position, RationalTicks::zero());
    assert_eq!(cycle.coincidences[0].hits.len(), 3);

    let half_cycle = cycle
        .coincidences
        .iter()
        .find(|c| c.exact_position == RationalTicks::from_integer(1920));
    assert!(half_cycle.is_some());
    if let Some(point) = half_cycle {
        assert_eq!(point.hits.len(), 2);
        assert_eq!(point.hits[0].track_id, 1);
        assert_eq!(point.hits[1].track_id, 2);
    }
    Ok(())
}

#[test]
fn multi_track_coprime_cycle_spans_lcm() -> Result<(), PolyrhythmGridError> {
    let tracks = vec![
        PolyrhythmTrackSpec {
            track_id: 10,
            ratio: PolyrhythmRatio::new(4, 3)?,
            base_unit_ticks: 480,
            accent_pattern: AccentPatternSpec::AutoMetric,
        },
        PolyrhythmTrackSpec {
            track_id: 20,
            ratio: PolyrhythmRatio::new(5, 4)?,
            base_unit_ticks: 480,
            accent_pattern: AccentPatternSpec::AutoMetric,
        },
    ];

    let cycle =
        MultiTrackPolyrhythmCycle::compute(480, 0, DiffusionMode::CenteredBresenham, &tracks)?;

    assert_eq!(cycle.super_cycle_ticks, 5760);
    assert_eq!(cycle.pulse_subdivision_lcm, 20);
    assert_eq!(cycle.track_summaries[0].cycles_in_super_cycle, 4);
    assert_eq!(cycle.track_summaries[1].cycles_in_super_cycle, 3);
    Ok(())
}

#[test]
fn quantize_nearest_grid_point_strength_window_and_tie_break() -> Result<(), PolyrhythmGridError> {
    let cfg = make_config(480, 3, 2, 480, 2, DiffusionMode::CenteredBresenham)?;
    let grid = PolyrhythmGridMap::build(&cfg)?;

    let hard = QuantizePolicy::hard_snap();
    let res = grid.quantize_tick(335, &hard)?;
    assert_eq!(res.snapped_tick, 320);
    assert_eq!(res.target_step_index, 1);
    assert_eq!(res.signed_offset_ticks, -15);
    assert!(res.applied);
    assert!(res.within_window);

    let half_policy = QuantizePolicy {
        strength_bps: 5000,
        max_window_ticks: None,
        tie_break: QuantizeTieBreak::PreferEarlier,
    };
    let res_half = grid.quantize_tick(340, &half_policy)?;
    assert_eq!(res_half.target_grid_tick, 320);
    assert_eq!(res_half.snapped_tick, 330);
    assert_eq!(res_half.signed_offset_ticks, -10);

    let tight_window = QuantizePolicy {
        strength_bps: max_quantize_strength_bps(),
        max_window_ticks: Some(10),
        tie_break: QuantizeTieBreak::PreferEarlier,
    };
    let res_outside = grid.quantize_tick(350, &tight_window)?;
    assert!(!res_outside.within_window);
    assert!(!res_outside.applied);
    assert_eq!(res_outside.snapped_tick, 350);

    let tie_earlier = QuantizePolicy {
        strength_bps: max_quantize_strength_bps(),
        max_window_ticks: None,
        tie_break: QuantizeTieBreak::PreferEarlier,
    };
    let tie_later = QuantizePolicy {
        strength_bps: max_quantize_strength_bps(),
        max_window_ticks: None,
        tie_break: QuantizeTieBreak::PreferLater,
    };
    let tie_accent = QuantizePolicy {
        strength_bps: max_quantize_strength_bps(),
        max_window_ticks: None,
        tie_break: QuantizeTieBreak::PreferStrongerAccent,
    };

    assert_eq!(grid.quantize_tick(160, &tie_earlier)?.target_grid_tick, 0);
    assert_eq!(grid.quantize_tick(160, &tie_later)?.target_grid_tick, 320);
    assert_eq!(grid.quantize_tick(160, &tie_accent)?.target_grid_tick, 0);
    assert_eq!(grid.quantize_tick(800, &tie_accent)?.target_grid_tick, 960);

    let batch = grid.quantize_batch(&[0, 310, 655, 950], &hard)?;
    let snapped: Vec<u64> = batch.iter().map(|r| r.snapped_tick).collect();
    assert_eq!(snapped, vec![0, 320, 640, 960]);
    Ok(())
}

#[test]
fn accent_index_generation_auto_stride_and_custom_mask() -> Result<(), PolyrhythmGridError> {
    let cfg_auto = make_config(480, 7, 8, 240, 2, DiffusionMode::CenteredBresenham)?;
    let grid_auto = PolyrhythmGridMap::build(&cfg_auto)?;

    assert_eq!(grid_auto.downbeat_indices(), vec![0, 7]);
    assert_eq!(
        grid_auto.accent_indices(AccentLevel::SecondaryAccent),
        vec![0, 2, 4, 7, 9, 11]
    );
    assert_eq!(
        grid_auto.points()[0].suggested_velocity,
        AccentLevel::CycleDownbeat.suggested_velocity()
    );
    assert_eq!(
        grid_auto.points()[2].suggested_velocity,
        AccentLevel::SecondaryAccent.suggested_velocity()
    );

    let cfg_stride = PolyrhythmGridConfig {
        ppqn: 480,
        ratio: PolyrhythmRatio::new(6, 4)?,
        base_unit_ticks: 480,
        origin_ticks: 0,
        phase_offset: RationalTicks::zero(),
        cycles: 2,
        diffusion_mode: DiffusionMode::CenteredBresenham,
        accent_pattern: AccentPatternSpec::FixedStride { stride: 2 },
    };
    let grid_stride = PolyrhythmGridMap::build(&cfg_stride)?;
    assert_eq!(grid_stride.downbeat_indices(), vec![0, 6]);
    assert_eq!(
        grid_stride.accent_indices(AccentLevel::PrimaryAccent),
        vec![0, 2, 4, 6, 8, 10]
    );

    let cfg_custom = PolyrhythmGridConfig {
        ppqn: 480,
        ratio: PolyrhythmRatio::new(5, 4)?,
        base_unit_ticks: 480,
        origin_ticks: 0,
        phase_offset: RationalTicks::zero(),
        cycles: 1,
        diffusion_mode: DiffusionMode::CenteredBresenham,
        accent_pattern: AccentPatternSpec::CustomMask {
            levels: vec![
                AccentLevel::CycleDownbeat,
                AccentLevel::Unaccented,
                AccentLevel::PrimaryAccent,
                AccentLevel::Unaccented,
                AccentLevel::SecondaryAccent,
            ],
        },
    };
    let grid_custom = PolyrhythmGridMap::build(&cfg_custom)?;
    assert_eq!(
        grid_custom.accent_indices(AccentLevel::PrimaryAccent),
        vec![0, 2]
    );
    assert_eq!(
        grid_custom.accent_indices(AccentLevel::SecondaryAccent),
        vec![0, 2, 4]
    );
    Ok(())
}

#[test]
fn rational_ticks_arithmetic_and_ordering() -> Result<(), PolyrhythmGridError> {
    let a = RationalTicks::new(2, 4)?;
    let b = RationalTicks::new(3, 6)?;
    assert_eq!(a, b);
    assert_eq!(a.numerator(), 1);
    assert_eq!(a.denominator(), 2);

    let sum = a.checked_add(&RationalTicks::new(5, 6)?)?;
    assert_eq!(sum, RationalTicks::new(4, 3)?);
    assert_eq!(sum.floor_ticks()?, 1);
    assert_eq!(sum.round_nearest_ticks()?, 1);

    let diff = sum.abs_diff(&RationalTicks::new(1, 3)?)?;
    assert_eq!(diff, RationalTicks::from_integer(1));
    assert!(diff.is_integer());

    let scaled = RationalTicks::new(2, 7)?.checked_mul_u128(14)?;
    assert_eq!(scaled, RationalTicks::from_integer(4));

    let large_a = RationalTicks::new(u128::from(u64::MAX), u128::from(u64::MAX) - 1)?;
    let large_b = RationalTicks::new(u128::from(u64::MAX) - 1, u128::from(u64::MAX) - 2)?;
    assert!(large_a < large_b);
    Ok(())
}

#[test]
fn validation_errors_are_simplified_chinese() {
    let bad_ratio = PolyrhythmRatio::new(0, 4);
    assert!(matches!(
        bad_ratio,
        Err(PolyrhythmGridError::InvalidRatio { .. })
    ));
    if let Err(err) = bad_ratio {
        assert!(err.to_string().contains("复节奏比例无效"));
    }

    let bad_ppqn = PolyrhythmGridMap::build(&PolyrhythmGridConfig {
        ppqn: max_ppqn() + 1,
        ratio: PolyrhythmRatio::triplet_3_over_2(),
        base_unit_ticks: 480,
        origin_ticks: 0,
        phase_offset: RationalTicks::zero(),
        cycles: 1,
        diffusion_mode: DiffusionMode::CenteredBresenham,
        accent_pattern: AccentPatternSpec::AutoMetric,
    });
    assert!(matches!(
        bad_ppqn,
        Err(PolyrhythmGridError::InvalidPpqn { .. })
    ));
    if let Err(err) = bad_ppqn {
        assert!(err.to_string().contains("每四分音符脉冲数无效"));
    }

    let bad_strength = QuantizePolicy {
        strength_bps: max_quantize_strength_bps() + 1,
        max_window_ticks: None,
        tie_break: QuantizeTieBreak::PreferEarlier,
    }
    .validate();
    assert!(matches!(
        bad_strength,
        Err(PolyrhythmGridError::InvalidQuantizeStrength { .. })
    ));
    if let Err(err) = bad_strength {
        assert!(err.to_string().contains("量化吸附强度基点无效"));
    }

    let empty_tracks =
        MultiTrackPolyrhythmCycle::compute(480, 0, DiffusionMode::CenteredBresenham, &[]);
    assert!(matches!(
        empty_tracks,
        Err(PolyrhythmGridError::EmptyTrackList)
    ));
    if let Err(err) = empty_tracks {
        assert!(err.to_string().contains("多轨复节奏轨道列表不能为空"));
    }

    let dup_tracks = MultiTrackPolyrhythmCycle::compute(
        480,
        0,
        DiffusionMode::CenteredBresenham,
        &[
            PolyrhythmTrackSpec {
                track_id: 7,
                ratio: PolyrhythmRatio::triplet_3_over_2(),
                base_unit_ticks: 480,
                accent_pattern: AccentPatternSpec::AutoMetric,
            },
            PolyrhythmTrackSpec {
                track_id: 7,
                ratio: PolyrhythmRatio::quintuplet_5_over_4(),
                base_unit_ticks: 480,
                accent_pattern: AccentPatternSpec::AutoMetric,
            },
        ],
    );
    assert!(matches!(
        dup_tracks,
        Err(PolyrhythmGridError::DuplicateTrackId { track_id: 7 })
    ));
    if let Err(err) = dup_tracks {
        assert!(err.to_string().contains("轨道编号重复"));
    }
}
