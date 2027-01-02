use super::*;

fn sample_request(target_duration_frames: u64) -> ClipLoopStretchRequest {
    ClipLoopStretchRequest {
        clip_id: LoopClipId(42),
        sample_rate_hz: 48_000,
        timeline_start_frames: 1_000,
        target_duration_frames,
        source_window: SourceLoopWindow {
            source_total_frames: 20_000,
            start_frames: 2_000,
            end_frames: 6_800,
            phase_offset_frames: 0,
        },
        notch_config: LoopNotchConfig::default(),
        grid_step_frames: None,
    }
}

#[test]
fn test_compile_exact_multi_cycle_plan() -> Result<(), String> {
    let req = sample_request(14_400);
    let plan = compile_loop_repeat_plan(&req, &BTreeMap::new()).map_err(|e| e.to_string())?;
    if plan.full_cycle_count != 3 {
        return Err(format!("期望 3 个完整周期，实际 {}", plan.full_cycle_count));
    }
    if plan.seams.len() != 2 {
        return Err(format!("期望 2 条接缝，实际 {}", plan.seams.len()));
    }
    if plan.status != LoopStretchStatus::Active {
        return Err(format!("期望 Active 状态，实际 {:?}", plan.status));
    }
    let end = plan.timeline_end_frames().map_err(|e| e.to_string())?;
    if end != 15_400 {
        return Err(format!("期望结束帧 15400，实际 {end}"));
    }
    if plan.source_frame_at_timeline_frame(1_000) != Some(2_000) {
        return Err("首帧源映射错误".to_string());
    }
    if plan.source_frame_at_timeline_frame(5_800) != Some(2_000) {
        return Err("第二周期首帧源映射错误".to_string());
    }
    Ok(())
}

#[test]
fn test_partial_tail_truncation_and_fade_out() -> Result<(), String> {
    let req = sample_request(11_000);
    let plan = compile_loop_repeat_plan(&req, &BTreeMap::new()).map_err(|e| e.to_string())?;
    if plan.status != LoopStretchStatus::Truncated {
        return Err(format!("期望 Truncated 状态，实际 {:?}", plan.status));
    }
    if !plan.tail_report.has_partial_tail {
        return Err("应当标记部分尾部截断".to_string());
    }
    if plan.tail_report.rendered_tail_frames != 1_400 {
        return Err(format!(
            "期望尾周期 1400 帧，实际 {}",
            plan.tail_report.rendered_tail_frames
        ));
    }
    let tail_gain = plan
        .gain_at_timeline_frame(11_999)
        .ok_or_else(|| "尾帧增益缺失".to_string())?;
    if tail_gain >= 0.1 {
        return Err(format!("期望尾部淡出接近 0，实际 {tail_gain}"));
    }
    Ok(())
}

#[test]
fn test_policy_exact_source_bounds_truncates_tail() -> Result<(), String> {
    let mut req = sample_request(11_000);
    req.notch_config.repeat_policy = LoopRepeatPolicy::ExactSourceBounds;
    let plan = compile_loop_repeat_plan(&req, &BTreeMap::new()).map_err(|e| e.to_string())?;
    if plan.effective_duration_frames != 9_600 {
        return Err(format!(
            "期望精确源边界有效时长 9600，实际 {}",
            plan.effective_duration_frames
        ));
    }
    if plan.tail_report.truncated_frames != 1_400 {
        return Err(format!(
            "期望截断帧数 1400，实际 {}",
            plan.tail_report.truncated_frames
        ));
    }
    Ok(())
}

#[test]
fn test_notch_clamped_by_half_cycle() -> Result<(), String> {
    let mut req = sample_request(600);
    req.source_window.start_frames = 0;
    req.source_window.end_frames = 200;
    req.notch_config.seam_duration_ms = 50.0;
    req.notch_config.zero_cross_snap = false;
    let plan = compile_loop_repeat_plan(&req, &BTreeMap::new()).map_err(|e| e.to_string())?;
    for seam in &plan.seams {
        if !seam.clamped_by_half_cycle {
            return Err("短周期接缝微淡化应当触发半周期钳位".to_string());
        }
        if seam.notch_frames != 100 {
            return Err(format!("期望钳位后 100 帧，实际 {}", seam.notch_frames));
        }
    }
    Ok(())
}

#[test]
fn test_equal_power_curve_sum_of_squares() -> Result<(), String> {
    for step in 0..=20 {
        let p = step as f64 / 20.0;
        let (fade_out, fade_in) = LoopSeamCurve::EqualPower
            .gain_pair(p)
            .map_err(|e| e.to_string())?;
        let sum_sq = fade_out * fade_out + fade_in * fade_in;
        if (sum_sq - 1.0).abs() > 1e-12 {
            return Err(format!("等功率平方和偏差过大：{sum_sq}"));
        }
    }
    let (h_out, h_in) =
        preview_seam_notch_gain(LoopSeamCurve::HardCut, 5, 10).map_err(|e| e.to_string())?;
    if h_out != 0.0 || h_in != 1.0 {
        return Err("硬切中点增益错误".to_string());
    }
    Ok(())
}

#[test]
fn test_zero_cross_search_and_shift_clamp() -> Result<(), String> {
    let signal = [0.5_f32, 0.3, 0.1, -0.1, -0.3, -0.5];
    let offset = find_nearest_zero_crossing(&signal, 2, 3);
    if offset != Some(0) {
        return Err(format!("期望零交叉偏移 0，实际 {offset:?}"));
    }
    let mut offsets = BTreeMap::new();
    offsets.insert(0_u32, 9999_i64);
    let req = sample_request(9_600);
    let plan = compile_loop_repeat_plan(&req, &offsets).map_err(|e| e.to_string())?;
    if plan.seams[0].zero_cross_shifted_frames != 128 {
        return Err(format!(
            "期望偏移钳位到 128，实际 {}",
            plan.seams[0].zero_cross_shifted_frames
        ));
    }
    Ok(())
}

#[test]
fn test_registry_lifecycle_and_digest_determinism() -> Result<(), String> {
    let mut reg = LoopRepeatSpecRegistry::new();
    let req = sample_request(11_000);
    let plan_a = reg
        .register_plan(&req, &BTreeMap::new())
        .map_err(|e| e.to_string())?;
    let plan_b = compile_loop_repeat_plan(&req, &BTreeMap::new()).map_err(|e| e.to_string())?;
    if plan_a.digest_hex() != plan_b.digest_hex() {
        return Err("相同输入生成的摘要应当确定性一致".to_string());
    }
    if reg.len() != 1 || reg.truncated_clip_ids().len() != 1 {
        return Err("注册表统计错误".to_string());
    }
    let dup = reg.register_plan(&req, &BTreeMap::new());
    if !matches!(
        dup,
        Err(LoopRepeatSpecError::DuplicateClipId { clip_id: 42 })
    ) {
        return Err("重复注册应当返回 DuplicateClipId".to_string());
    }
    let updated_req = sample_request(9_600);
    let updated = reg
        .update_plan(&updated_req, &BTreeMap::new())
        .map_err(|e| e.to_string())?;
    if updated.tail_report.has_partial_tail || !reg.truncated_clip_ids().is_empty() {
        return Err("更新为完整周期后截断集合应当清空".to_string());
    }
    if reg.remove_plan(LoopClipId(42)).is_none() || !reg.is_empty() {
        return Err("移除后注册表应当为空".to_string());
    }
    Ok(())
}

#[test]
fn test_error_messages_are_chinese() -> Result<(), String> {
    let mut bad = sample_request(9_600);
    bad.sample_rate_hz = 0;
    let err = compile_loop_repeat_plan(&bad, &BTreeMap::new())
        .err()
        .ok_or_else(|| "采样率为零应当报错".to_string())?;
    if !err.to_string().contains("采样率") {
        return Err(format!("错误文案非中文：{}", err));
    }
    let mut bad_notch = sample_request(9_600);
    bad_notch.notch_config.seam_duration_ms = f64::NAN;
    let err_n = compile_loop_repeat_plan(&bad_notch, &BTreeMap::new())
        .err()
        .ok_or_else(|| "NaN 淡化时长应当报错".to_string())?;
    if !err_n.to_string().contains("接缝微淡化") {
        return Err(format!("错误文案非中文：{}", err_n));
    }
    let mut bad_win = sample_request(9_600);
    bad_win.source_window.end_frames = 25_000;
    let err_w = compile_loop_repeat_plan(&bad_win, &BTreeMap::new())
        .err()
        .ok_or_else(|| "越界源窗口应当报错".to_string())?;
    if !err_w.to_string().contains("超出素材总长度") {
        return Err(format!("错误文案非中文：{}", err_w));
    }
    Ok(())
}

#[test]
fn test_phase_offset_and_grid_trim_policy() -> Result<(), String> {
    let mut req = sample_request(10_500);
    req.source_window.phase_offset_frames = 800;
    req.notch_config.repeat_policy = LoopRepeatPolicy::TrimToMusicalGrid;
    req.grid_step_frames = Some(2_400);
    let plan = compile_loop_repeat_plan(&req, &BTreeMap::new()).map_err(|e| e.to_string())?;
    if plan.effective_duration_frames != 9_600 {
        return Err(format!(
            "期望网格对齐有效时长 9600，实际 {}",
            plan.effective_duration_frames
        ));
    }
    if plan.source_frame_at_timeline_frame(1_000) != Some(2_800) {
        return Err("带相位偏移的首帧源映射错误".to_string());
    }
    Ok(())
}
