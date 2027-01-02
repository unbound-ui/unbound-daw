use super::{
    BarBeatTick, GridDivision, LoopRange, SnapMode, TempoCurve, TempoMap, TempoMapError,
    TimeSignature,
};

fn build_default_map(bpm: f64) -> Result<TempoMap, String> {
    let sig = TimeSignature::new(4, 4).map_err(|e| e.to_string())?;
    TempoMap::new(48_000, 960, bpm, sig).map_err(|e| e.to_string())
}

#[test]
fn test_step_tempo_beat_seconds_sample_conversion() -> Result<(), String> {
    let mut map = build_default_map(120.0)?;
    map.upsert_tempo_node(4.0, 60.0, TempoCurve::Step)
        .map_err(|e| e.to_string())?;

    let sec_at_4 = map.beat_to_seconds(4.0).map_err(|e| e.to_string())?;
    assert!(
        (sec_at_4 - 2.0).abs() < 1.0e-12,
        "120 拍每分持续 4 拍应精确等于 2.0 秒，实际为 {}",
        sec_at_4
    );

    let sec_at_6 = map.beat_to_seconds(6.0).map_err(|e| e.to_string())?;
    assert!(
        (sec_at_6 - 4.0).abs() < 1.0e-12,
        "切至 60 拍每分后再行进 2 拍应为 4.0 秒，实际为 {}",
        sec_at_6
    );

    let frame_at_6 = map.beat_to_sample_frame(6.0).map_err(|e| e.to_string())?;
    assert_eq!(frame_at_6, 192_000, "48 千赫下 4.0 秒应等于 192000 采样帧");

    let beat_back = map
        .sample_frame_to_beat(frame_at_6)
        .map_err(|e| e.to_string())?;
    assert!(
        (beat_back - 6.0).abs() < 1.0e-12,
        "采样帧反算拍坐标应精确还原第 6 拍，实际为 {}",
        beat_back
    );
    Ok(())
}

#[test]
fn test_linear_ramp_accel_and_decel_closed_form() -> Result<(), String> {
    let mut map = build_default_map(60.0)?;
    map.update_tempo_node(0.0, 60.0, TempoCurve::LinearRamp)
        .map_err(|e| e.to_string())?;
    map.upsert_tempo_node(4.0, 120.0, TempoCurve::LinearRamp)
        .map_err(|e| e.to_string())?;
    map.upsert_tempo_node(8.0, 60.0, TempoCurve::Step)
        .map_err(|e| e.to_string())?;

    let expected_accel = (60.0 * 4.0 / (120.0 - 60.0)) * (120.0_f64 / 60.0).ln();
    let actual_accel = map.beat_to_seconds(4.0).map_err(|e| e.to_string())?;
    assert!(
        (actual_accel - expected_accel).abs() < 1.0e-12,
        "线性加速斜坡闭式积分不匹配，预期 {} 实际 {}",
        expected_accel,
        actual_accel
    );

    let expected_total = expected_accel * 2.0;
    let actual_total = map.beat_to_seconds(8.0).map_err(|e| e.to_string())?;
    assert!(
        (actual_total - expected_total).abs() < 1.0e-12,
        "对称线性减速斜坡闭式积分不匹配，预期 {} 实际 {}",
        expected_total,
        actual_total
    );

    let mid_bpm = map.bpm_at_beat(2.0).map_err(|e| e.to_string())?;
    assert!(
        (mid_bpm - 90.0).abs() < 1.0e-12,
        "线性斜坡中点速度应为 90.0，实际为 {}",
        mid_bpm
    );

    let mid_sec = map.beat_to_seconds(6.5).map_err(|e| e.to_string())?;
    let mid_beat_rt = map.seconds_to_beat(mid_sec).map_err(|e| e.to_string())?;
    assert!(
        (mid_beat_rt - 6.5).abs() < 1.0e-11,
        "减速段往返还原第 6.5 拍误差过大，实际为 {}",
        mid_beat_rt
    );
    Ok(())
}

#[test]
fn test_log_ramp_closed_form_and_inverse() -> Result<(), String> {
    let mut map = build_default_map(80.0)?;
    map.update_tempo_node(0.0, 80.0, TempoCurve::LogRamp)
        .map_err(|e| e.to_string())?;
    map.upsert_tempo_node(4.0, 160.0, TempoCurve::LogRamp)
        .map_err(|e| e.to_string())?;
    map.upsert_tempo_node(8.0, 80.0, TempoCurve::Step)
        .map_err(|e| e.to_string())?;

    let expected_leg = (60.0 * 4.0 / (160.0_f64 / 80.0).ln()) * ((1.0 / 80.0) - (1.0 / 160.0));
    let actual_4 = map.beat_to_seconds(4.0).map_err(|e| e.to_string())?;
    assert!(
        (actual_4 - expected_leg).abs() < 1.0e-12,
        "对数加速斜坡积分不匹配，预期 {} 实际 {}",
        expected_leg,
        actual_4
    );

    let mid_bpm = map.bpm_at_beat(2.0).map_err(|e| e.to_string())?;
    let geom_mean = (80.0_f64 * 160.0).sqrt();
    assert!(
        (mid_bpm - geom_mean).abs() < 1.0e-12,
        "对数斜坡中点应等于几何平均速度 {}，实际为 {}",
        geom_mean,
        mid_bpm
    );

    let probe_sec = map.beat_to_seconds(5.25).map_err(|e| e.to_string())?;
    let probe_beat = map.seconds_to_beat(probe_sec).map_err(|e| e.to_string())?;
    assert!(
        (probe_beat - 5.25).abs() < 1.0e-11,
        "对数减速段往返还原第 5.25 拍失败，实际为 {}",
        probe_beat
    );
    Ok(())
}

#[test]
fn test_mixed_curves_monotonicity_and_sub_sample_roundtrip() -> Result<(), String> {
    let mut map = build_default_map(96.0)?;
    map.update_tempo_node(0.0, 96.0, TempoCurve::Step)
        .map_err(|e| e.to_string())?;
    map.upsert_tempo_node(4.0, 96.0, TempoCurve::LinearRamp)
        .map_err(|e| e.to_string())?;
    map.upsert_tempo_node(12.0, 172.5, TempoCurve::LogRamp)
        .map_err(|e| e.to_string())?;
    map.upsert_tempo_node(20.0, 74.0, TempoCurve::Step)
        .map_err(|e| e.to_string())?;

    let report = map
        .audit_monotonicity_and_roundtrip(0.0, 28.0, 561)
        .map_err(|e| e.to_string())?;

    assert_eq!(report.sample_points, 561, "审计采样点数不匹配");
    assert!(report.monotonic_ok, "混合变速表必须严格单调递增");
    assert!(
        report.within_one_sample_frame,
        "采样帧往返误差超出一帧，当前最大误差为 {}",
        report.max_sample_frame_error
    );
    assert!(
        report.max_beat_error < 1.0e-10,
        "拍坐标往返误差超出阈值，当前为 {}",
        report.max_beat_error
    );
    assert!(
        report.max_seconds_error < 1.0e-10,
        "秒坐标往返误差超出阈值，当前为 {}",
        report.max_seconds_error
    );
    Ok(())
}

#[test]
fn test_compound_time_signature_bar_beat_tick_conversion() -> Result<(), String> {
    let mut map = build_default_map(120.0)?;
    let sig_6_8 = TimeSignature::new(6, 8).map_err(|e| e.to_string())?;
    let sig_7_8 = TimeSignature::new(7, 8).map_err(|e| e.to_string())?;
    let sig_3_4 = TimeSignature::new(3, 4).map_err(|e| e.to_string())?;

    map.set_time_signature(3, sig_6_8)
        .map_err(|e| e.to_string())?;
    map.set_time_signature(5, sig_7_8)
        .map_err(|e| e.to_string())?;
    map.set_time_signature(6, sig_3_4)
        .map_err(|e| e.to_string())?;

    let bbt_bar5 = BarBeatTick::new(5, 4, 240).map_err(|e| e.to_string())?;
    let beat_bar5 = map
        .bar_beat_tick_to_beat(bbt_bar5)
        .map_err(|e| e.to_string())?;
    assert!(
        (beat_bar5 - 15.75).abs() < 1.0e-12,
        "第 5 小节 7/8 拍第 4 拍 240 刻度应对应 15.75 拍，实际为 {}",
        beat_bar5
    );

    let bbt_rt = map
        .beat_to_bar_beat_tick(beat_bar5)
        .map_err(|e| e.to_string())?;
    assert_eq!(bbt_rt, bbt_bar5, "复合拍号坐标往返还原不匹配");

    let bbt_bar6 = map.beat_to_bar_beat_tick(17.5).map_err(|e| e.to_string())?;
    assert_eq!(
        bbt_bar6,
        BarBeatTick {
            bar: 6,
            beat: 1,
            tick: 0
        },
        "第 17.5 拍应精准落在 3/4 拍第 6 小节起始处"
    );
    Ok(())
}

#[test]
fn test_loop_mapping_across_tempo_ramp() -> Result<(), String> {
    let mut map = build_default_map(100.0)?;
    map.update_tempo_node(0.0, 100.0, TempoCurve::LinearRamp)
        .map_err(|e| e.to_string())?;
    map.upsert_tempo_node(8.0, 150.0, TempoCurve::Step)
        .map_err(|e| e.to_string())?;

    let loop_range = LoopRange::new(2.0, 6.0).map_err(|e| e.to_string())?;
    let wrapped_beat = TempoMap::wrap_beat_in_loop(11.5, loop_range).map_err(|e| e.to_string())?;
    assert!(
        (wrapped_beat - 3.5).abs() < 1.0e-12,
        "循环拍号回绕应落在 3.5 拍，实际为 {}",
        wrapped_beat
    );

    let start_f = map.beat_to_sample_frame(2.0).map_err(|e| e.to_string())?;
    let end_f = map.beat_to_sample_frame(6.0).map_err(|e| e.to_string())?;
    let loop_len = end_f - start_f;
    let probe_offset = loop_len / 3;
    let transport_frame = start_f + loop_len * 2 + probe_offset;

    let mapped = map
        .map_transport_sample_in_loop(transport_frame, loop_range)
        .map_err(|e| e.to_string())?;
    assert_eq!(mapped.cycle_index, 2, "循环周期计数应为第 2 轮");
    assert_eq!(
        mapped.sample_frame,
        start_f + probe_offset,
        "循环内回绕采样帧不匹配"
    );
    assert!(
        mapped.beat >= 2.0 && mapped.beat < 6.0,
        "循环映射后的拍坐标必须落在循环区间内，实际为 {}",
        mapped.beat
    );
    Ok(())
}

#[test]
fn test_grid_snapping_across_ramp_and_compound_meter() -> Result<(), String> {
    let mut map = build_default_map(120.0)?;
    map.update_tempo_node(0.0, 120.0, TempoCurve::LogRamp)
        .map_err(|e| e.to_string())?;
    map.upsert_tempo_node(8.0, 180.0, TempoCurve::Step)
        .map_err(|e| e.to_string())?;
    map.set_time_signature(2, TimeSignature::new(6, 8).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;

    let probe_frame = map.beat_to_sample_frame(4.62).map_err(|e| e.to_string())?;

    let snapped_floor = map
        .snap_sample_frame_to_grid(probe_frame, GridDivision::Beat, SnapMode::Floor)
        .map_err(|e| e.to_string())?;
    assert!(
        (snapped_floor.beat - 4.5).abs() < 1.0e-12,
        "6/8 拍区域向下吸附至拍网格应为 4.5 拍，实际为 {}",
        snapped_floor.beat
    );

    let snapped_ceil = map
        .snap_sample_frame_to_grid(probe_frame, GridDivision::Beat, SnapMode::Ceil)
        .map_err(|e| e.to_string())?;
    assert!(
        (snapped_ceil.beat - 5.0).abs() < 1.0e-12,
        "6/8 拍区域向上吸附至拍网格应为 5.0 拍，实际为 {}",
        snapped_ceil.beat
    );

    let snapped_16th = map
        .snap_beat_to_grid(4.62, GridDivision::Sixteenth, SnapMode::Nearest)
        .map_err(|e| e.to_string())?;
    assert!(
        (snapped_16th.beat - 4.5).abs() < 1.0e-12,
        "十六分音符最近吸附应落在 4.5 拍，实际为 {}",
        snapped_16th.beat
    );
    Ok(())
}

#[test]
fn test_incremental_prefix_recompute_on_node_mutations() -> Result<(), String> {
    let mut map = build_default_map(100.0)?;
    map.upsert_tempo_node(4.0, 120.0, TempoCurve::LinearRamp)
        .map_err(|e| e.to_string())?;
    map.upsert_tempo_node(8.0, 140.0, TempoCurve::LogRamp)
        .map_err(|e| e.to_string())?;
    map.upsert_tempo_node(12.0, 110.0, TempoCurve::Step)
        .map_err(|e| e.to_string())?;
    map.upsert_tempo_node(16.0, 90.0, TempoCurve::Step)
        .map_err(|e| e.to_string())?;

    let stats_upsert = map
        .upsert_tempo_node(14.0, 130.0, TempoCurve::LinearRamp)
        .map_err(|e| e.to_string())?;
    assert_eq!(
        stats_upsert.preserved_segments, 3,
        "在第 14 拍插入节点时前 3 段前缀时间应原样保留"
    );
    assert_eq!(
        stats_upsert.recomputed_segments, 3,
        "仅受影响的前驱段及后续段应被重算"
    );

    let stats_update = map
        .update_tempo_node(14.0, 150.0, TempoCurve::LogRamp)
        .map_err(|e| e.to_string())?;
    assert_eq!(
        stats_update.preserved_segments, 3,
        "修改第 14 拍节点时前 3 段应继续保留"
    );

    let stats_remove = map.remove_tempo_node(14.0).map_err(|e| e.to_string())?;
    assert_eq!(
        stats_remove.preserved_segments, 3,
        "删除第 14 拍节点时前 3 段应继续保留"
    );

    let mut fresh = build_default_map(100.0)?;
    fresh
        .upsert_tempo_node(4.0, 120.0, TempoCurve::LinearRamp)
        .map_err(|e| e.to_string())?;
    fresh
        .upsert_tempo_node(8.0, 140.0, TempoCurve::LogRamp)
        .map_err(|e| e.to_string())?;
    fresh
        .upsert_tempo_node(12.0, 110.0, TempoCurve::Step)
        .map_err(|e| e.to_string())?;
    fresh
        .upsert_tempo_node(16.0, 90.0, TempoCurve::Step)
        .map_err(|e| e.to_string())?;

    for probe in [0.0, 3.5, 6.25, 10.75, 15.0, 22.5] {
        let t_inc = map.beat_to_seconds(probe).map_err(|e| e.to_string())?;
        let t_full = fresh.beat_to_seconds(probe).map_err(|e| e.to_string())?;
        assert!(
            (t_inc - t_full).abs() < 1.0e-12,
            "增量重算与全量重建在第 {} 拍存在偏差：{} 与 {}",
            probe,
            t_inc,
            t_full
        );
    }
    Ok(())
}

#[test]
fn test_boundary_and_invalid_input_guards() -> Result<(), String> {
    let mut map = build_default_map(120.0)?;

    match map.upsert_tempo_node(4.0, 0.0, TempoCurve::Step) {
        Err(TempoMapError::InvalidBpm { .. }) => {}
        other => return Err(format!("零速度应被拦截，实际返回 {:?}", other)),
    }
    match map.upsert_tempo_node(4.0, f64::NAN, TempoCurve::Step) {
        Err(TempoMapError::InvalidBpm { .. }) => {}
        other => return Err(format!("非数值速度应被拦截，实际返回 {:?}", other)),
    }
    match map.beat_to_seconds(-0.5) {
        Err(TempoMapError::NegativeOrNonFiniteBeat { .. }) => {}
        other => return Err(format!("负拍坐标应被拦截，实际返回 {:?}", other)),
    }
    match map.seconds_to_beat(-1.0) {
        Err(TempoMapError::NegativeOrNonFiniteSeconds { .. }) => {}
        other => return Err(format!("负秒数应被拦截，实际返回 {:?}", other)),
    }
    match map.remove_tempo_node(0.0) {
        Err(TempoMapError::CannotRemoveAnchorNode) => {}
        other => return Err(format!("删除 0 拍锚点应被拦截，实际返回 {:?}", other)),
    }
    match TimeSignature::new(4, 3) {
        Err(TempoMapError::InvalidTimeSignature { .. }) => {}
        other => return Err(format!("非 2 的幂分母拍号应被拦截，实际返回 {:?}", other)),
    }
    match LoopRange::new(8.0, 4.0) {
        Err(TempoMapError::InvalidLoopRange { .. }) => {}
        other => return Err(format!("倒置循环区间应被拦截，实际返回 {:?}", other)),
    }
    assert_eq!(map.sample_rate(), 48_000, "采样率查询应返回 48000");
    assert_eq!(map.ticks_per_quarter(), 960, "刻度分辨率查询应返回 960");
    assert_eq!(map.tempo_node_count(), 1, "初始变速节点数应为 1");
    Ok(())
}
