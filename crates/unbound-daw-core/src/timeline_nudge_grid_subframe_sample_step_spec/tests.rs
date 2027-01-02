use super::{
    GridSnapMode, NudgeDirection, NudgeEngine, NudgeGridError, NudgeGroupPolicy, NudgeItem,
    NudgeItemKind, NudgeMultiplier, NudgeRoundingMode, NudgeStepSpec, NudgeUnit,
    SubframeAccumulator, SubframeConfig, TimebaseConfig, TimecodeRate, compute_nudged_position,
    diff_snapshots, format_musical_pos, format_timecode, snap_sample_to_grid,
    step_to_rational_samples, step_to_samples,
};

#[test]
fn validates_timebase_and_step_constraints() -> Result<(), NudgeGridError> {
    assert!(matches!(
        TimebaseConfig::new(
            4_000,
            960,
            120_000,
            4,
            4,
            TimecodeRate::Fps25,
            SubframeConfig::standard_smpte()
        ),
        Err(NudgeGridError::InvalidSampleRate(4_000))
    ));
    assert!(matches!(
        TimebaseConfig::new(
            48_000,
            960,
            120_000,
            4,
            3,
            TimecodeRate::Fps25,
            SubframeConfig::standard_smpte()
        ),
        Err(NudgeGridError::InvalidTimeSignature { num: 4, den: 3 })
    ));
    assert!(matches!(
        SubframeConfig::new(0, 1),
        Err(NudgeGridError::InvalidSubframeConfig {
            per_frame: 0,
            sub_ticks: 1
        })
    ));
    assert!(matches!(
        NudgeStepSpec::new(
            NudgeUnit::Sample,
            0,
            NudgeMultiplier::Normal,
            NudgeRoundingMode::Nearest,
            GridSnapMode::Relative,
            true,
            false
        ),
        Err(NudgeGridError::InvalidStepCount(0))
    ));
    let err = NudgeGridError::ItemLocked(7);
    assert_eq!(err.message_zh(), "目标时间轴对象已锁定，无法微调");
    Ok(())
}

#[test]
fn computes_exact_subframe_and_musical_steps() -> Result<(), NudgeGridError> {
    let tb_25 = TimebaseConfig::new(
        48_000,
        960,
        120_000,
        4,
        4,
        TimecodeRate::Fps25,
        SubframeConfig::standard_smpte(),
    )?;
    let subframe_spec = NudgeStepSpec::one_subframe();
    let delta_sf = step_to_samples(&tb_25, &subframe_spec, NudgeDirection::Forward)?;
    assert_eq!(delta_sf, 24);

    let frame_spec = NudgeStepSpec::new(
        NudgeUnit::Frame,
        1,
        NudgeMultiplier::Normal,
        NudgeRoundingMode::Nearest,
        GridSnapMode::Relative,
        true,
        false,
    )?;
    assert_eq!(
        step_to_samples(&tb_25, &frame_spec, NudgeDirection::Forward)?,
        1_920
    );
    assert_eq!(
        step_to_samples(&tb_25, &frame_spec, NudgeDirection::Backward)?,
        -1_920
    );

    let sixteenth_spec = NudgeStepSpec::new(
        NudgeUnit::MusicalDivision {
            numerator: 1,
            denominator: 16,
        },
        1,
        NudgeMultiplier::Normal,
        NudgeRoundingMode::Nearest,
        GridSnapMode::Relative,
        true,
        false,
    )?;
    assert_eq!(
        step_to_samples(&tb_25, &sixteenth_spec, NudgeDirection::Forward)?,
        6_000
    );

    let fine_ms = NudgeStepSpec::new(
        NudgeUnit::Millisecond,
        10,
        NudgeMultiplier::Fine,
        NudgeRoundingMode::Nearest,
        GridSnapMode::Relative,
        true,
        false,
    )?;
    assert_eq!(
        step_to_samples(&tb_25, &fine_ms, NudgeDirection::Forward)?,
        48
    );
    Ok(())
}

#[test]
fn subframe_accumulator_prevents_cumulative_drift_at_2997() -> Result<(), NudgeGridError> {
    let tb = TimebaseConfig::new(
        48_000,
        960,
        120_000,
        4,
        4,
        TimecodeRate::Fps2997Ndf,
        SubframeConfig::standard_smpte(),
    )?;
    let spec = NudgeStepSpec::one_subframe();
    let delta = step_to_rational_samples(&tb, &spec, NudgeDirection::Forward)?;
    let mut acc = SubframeAccumulator::new(0);
    for _ in 0..800 {
        let _ = acc.advance(delta)?;
    }
    assert_eq!(acc.rounded_sample(NudgeRoundingMode::Nearest)?, 16_016);
    assert_eq!(acc.rem_num, 0);
    assert_eq!(acc.total_steps, 800);
    Ok(())
}

#[test]
fn formats_timecode_and_musical_position() -> Result<(), NudgeGridError> {
    let tb_ndf = TimebaseConfig::new(
        48_000,
        960,
        120_000,
        4,
        4,
        TimecodeRate::Fps25,
        SubframeConfig::standard_smpte(),
    )?;
    let tc = format_timecode(&tb_ndf, 48_000 * 65 + 1_920 * 3 + 24 * 12)?;
    assert_eq!(tc.format_smpte(), "00:01:05:03.12");

    let tb_df = TimebaseConfig::studio_48k_default();
    let tc_df = format_timecode(&tb_df, 0)?;
    assert_eq!(tc_df.format_smpte(), "00:00:00;00.00");

    let bbt = format_musical_pos(&tb_ndf, 96_000 + 24_000 + 12_000)?;
    assert_eq!(bbt.format_bbt(), "2.2.480");
    Ok(())
}

#[test]
fn snapping_and_boundary_clamping_work_consistently() -> Result<(), NudgeGridError> {
    assert_eq!(
        snap_sample_to_grid(1_010, 100, NudgeRoundingMode::Nearest)?,
        1_000
    );
    assert_eq!(
        snap_sample_to_grid(1_010, 100, NudgeRoundingMode::Ceil)?,
        1_100
    );
    assert_eq!(
        snap_sample_to_grid(1_090, 100, NudgeRoundingMode::Floor)?,
        1_000
    );
    let tb = TimebaseConfig::studio_48k_default();
    let spec = NudgeStepSpec::new(
        NudgeUnit::Sample,
        50,
        NudgeMultiplier::Normal,
        NudgeRoundingMode::Nearest,
        GridSnapMode::Absolute,
        true,
        false,
    )?;
    let delta = step_to_rational_samples(&tb, &spec, NudgeDirection::Backward)?;
    let outcome = compute_nudged_position(
        20,
        delta,
        NudgeRoundingMode::Nearest,
        GridSnapMode::Absolute,
        Some(50),
        0,
        Some(1_000),
    )?;
    assert_eq!(outcome.next_sample, 0);
    assert!(outcome.clamped);
    Ok(())
}

#[test]
fn engine_preserves_group_offsets_skips_locked_and_supports_undo_redo() -> Result<(), NudgeGridError>
{
    let tb = TimebaseConfig::new(
        48_000,
        960,
        120_000,
        4,
        4,
        TimecodeRate::Fps25,
        SubframeConfig::standard_smpte(),
    )?;
    let mut engine = NudgeEngine::new(tb, NudgeStepSpec::one_subframe())?;
    let clip_a = NudgeItem::new(
        1,
        "鼓组片段A".to_string(),
        NudgeItemKind::AudioClip,
        10,
        480,
    )?;
    let clip_b = NudgeItem::new(
        2,
        "贝斯片段B".to_string(),
        NudgeItemKind::AudioClip,
        210,
        480,
    )?;
    let mut marker = NudgeItem::new(3, "锁定标记".to_string(), NudgeItemKind::Marker, 100, 0)?;
    marker.locked = true;
    engine.register_item(clip_a)?;
    engine.register_item(clip_b)?;
    engine.register_item(marker)?;
    engine.select(1)?;
    engine.select(2)?;
    engine.select(3)?;

    engine.set_group_policy(NudgeGroupPolicy::PreserveRelativeOffsets);
    let before = engine.snapshot();
    let report = engine.nudge_selection(NudgeDirection::Backward)?;
    assert!(report.skipped_locked_ids.contains(&3));
    assert!(report.clamped_ids.contains(&1));
    assert_eq!(report.effective_common_delta, Some(-10));
    assert_eq!(engine.get_item(1).map(|i| i.start_sample), Some(0));
    assert_eq!(engine.get_item(2).map(|i| i.start_sample), Some(200));
    assert_eq!(engine.get_item(3).map(|i| i.start_sample), Some(100));

    let after = engine.snapshot();
    let diff = diff_snapshots(&before, &after);
    assert_eq!(diff.moved_deltas.get(&1), Some(&-10));
    assert_eq!(diff.moved_deltas.get(&2), Some(&-10));
    assert!(!diff.moved_deltas.contains_key(&3));

    let _ = engine.undo()?;
    assert_eq!(engine.get_item(1).map(|i| i.start_sample), Some(10));
    assert_eq!(engine.get_item(2).map(|i| i.start_sample), Some(210));
    let _ = engine.redo()?;
    assert_eq!(engine.get_item(1).map(|i| i.start_sample), Some(0));
    assert_eq!(engine.get_item(2).map(|i| i.start_sample), Some(200));

    let audit = engine.audit();
    assert!(audit.healthy);
    assert_eq!(audit.locked_items, 1);
    assert!(engine.summary_zh().contains("正常"));
    Ok(())
}

#[test]
fn engine_presets_alignment_and_snapshot_integrity() -> Result<(), NudgeGridError> {
    let tb = TimebaseConfig::new(
        48_000,
        960,
        120_000,
        4,
        4,
        TimecodeRate::Fps25,
        SubframeConfig::centiframe(),
    )?;
    let mut engine = NudgeEngine::new(tb, NudgeStepSpec::one_sample())?;
    let note = NudgeItem::new(
        10,
        "钢琴音符".to_string(),
        NudgeItemKind::MidiNote,
        1_037,
        240,
    )?;
    engine.register_item(note)?;
    engine.select(10)?;

    let custom_spec = NudgeStepSpec::new(
        NudgeUnit::Sample,
        16,
        NudgeMultiplier::Coarse,
        NudgeRoundingMode::Nearest,
        GridSnapMode::Relative,
        true,
        false,
    )?;
    engine.save_preset("粗调160采样".to_string(), custom_spec)?;
    let loaded = engine.load_preset("粗调160采样")?;
    assert_eq!(loaded.step_count, 16);

    let aligned = engine.align_selection_to_grid(100)?;
    assert_eq!(aligned, 1);
    assert_eq!(engine.get_item(10).map(|i| i.start_sample), Some(1_000));

    let mut tampered = engine.snapshot();
    tampered.checksum ^= 0x1;
    assert!(matches!(
        engine.restore_snapshot(tampered),
        Err(NudgeGridError::SnapshotChecksumMismatch { .. })
    ));
    Ok(())
}
