use super::*;

fn check(cond: bool, msg: &str) -> Result<(), String> {
    if cond { Ok(()) } else { Err(msg.to_string()) }
}

fn check_close(actual: f64, ref_val: f64, tol: f64, label: &str) -> Result<(), String> {
    let diff = (actual - ref_val).abs();
    if diff <= tol {
        Ok(())
    } else {
        Err(format!(
            "{label} 误差超限：actual={actual}, ref_val={ref_val}, diff={diff}, tol={tol}"
        ))
    }
}

fn ok_or_msg<T>(res: Result<T, TempoMapError>, label: &str) -> Result<T, String> {
    res.map_err(|e| format!("{label} 失败：{e}"))
}

#[test]
fn rational_beat_zero_drift_arithmetic() -> Result<(), String> {
    let ppqn = default_ppqn();
    let third = ok_or_msg(RationalBeat::from_exact_fraction(1, 3, ppqn), "1/3拍")?;
    let sum = ok_or_msg(third.add_same_ppqn(&third), "2/3拍")?;
    let full = ok_or_msg(sum.add_same_ppqn(&third), "3/3拍")?;
    let one = ok_or_msg(RationalBeat::from_whole_beats(1, ppqn), "1拍")?;
    check(full.ticks() == 960, "三次 1/3 拍相加应精确等于 960 ticks")?;
    check(
        ok_or_msg(full.cmp_exact(&one), "精确比较")? == Ordering::Equal,
        "3/3 拍必须精确等于 1 拍",
    )?;
    let diff = ok_or_msg(full.sub_same_ppqn(&one), "相减")?;
    check(diff.ticks() == 0, "相减结果应为 0 ticks")?;

    let half_480 = ok_or_msg(RationalBeat::new(240, 480), "480分率半拍")?;
    let half_960 = ok_or_msg(half_480.to_ppqn_exact(960), "升采样到960")?;
    check(half_960.ticks() == 480, "升采样刻度应为 480")?;
    check(
        ok_or_msg(half_480.cmp_exact(&half_960), "跨分辨率比较")? == Ordering::Equal,
        "跨分辨率比较应相等",
    )?;

    let rounded = ok_or_msg(
        RationalBeat::from_fraction_rounded(1, 7, ppqn, RoundingMode::Nearest),
        "1/7拍舍入",
    )?;
    check(rounded.ticks() == 137, "1/7 * 960 最近舍入应为 137")?;

    let f_a = ok_or_msg(BeatFraction::new(1, 3), "分式a")?;
    let f_b = ok_or_msg(BeatFraction::new(1, 6), "分式b")?;
    let f_sum = ok_or_msg(f_a.add(&f_b), "分式相加")?;
    check(
        f_sum.numerator() == 1 && f_sum.denominator() == 2,
        "1/3 + 1/6 应约分为 1/2",
    )?;
    let f_sub = ok_or_msg(f_sum.sub(&f_b), "分式相减")?;
    check(
        f_sub.numerator() == 1 && f_sub.denominator() == 3,
        "1/2 - 1/6 应约分为 1/3",
    )?;
    let f_mul = ok_or_msg(f_a.mul(&f_b), "分式相乘")?;
    check(
        f_mul.numerator() == 1 && f_mul.denominator() == 18,
        "1/3 * 1/6 应为 1/18",
    )?;
    let f_div = ok_or_msg(f_mul.div(&f_b), "分式相除")?;
    check(
        f_div.numerator() == 1 && f_div.denominator() == 3,
        "(1/18) / (1/6) 应为 1/3",
    )?;
    check_close(f_div.to_f64(), 1.0 / 3.0, 1e-12, "分式浮点值")?;

    let bad_conv = RationalBeat::from_exact_fraction(1, 7, ppqn);
    check(bad_conv.is_err(), "1/7 无法整除 960 应返回错误")?;
    Ok(())
}

#[test]
fn step_tempo_beat_seconds_sample_roundtrip() -> Result<(), String> {
    let sr = ok_or_msg(SampleRate::new(48_000), "采样率")?;
    let sig = ok_or_msg(TimeSignature::new(4, 4), "拍号")?;
    let map = ok_or_msg(TempoMap::new(960, sr, 120.0, sig), "创建变速表")?;

    let sec = ok_or_msg(map.beats_to_seconds(4.0), "4拍转秒")?;
    check_close(sec, 2.0, 1e-12, "120 BPM 下 4 拍应为 2.0 秒")?;

    let frame = ok_or_msg(
        map.beat_to_sample_frame(4.0, RoundingMode::Nearest),
        "拍转采样帧",
    )?;
    check(frame.index() == 96_000, "2.0 秒 @ 48kHz 应为 96000 帧")?;

    let beat_back = ok_or_msg(map.sample_frame_to_beat(frame), "采样帧转拍")?;
    check_close(beat_back, 4.0, 1e-12, "采样帧反演拍点")?;

    let tick_frame = ok_or_msg(
        map.tick_to_sample_frame(3840, RoundingMode::Nearest),
        "刻度转帧",
    )?;
    check(tick_frame.index() == 96_000, "3840 ticks 应为 96000 帧")?;

    let tick_back = ok_or_msg(
        map.sample_frame_to_tick(tick_frame, RoundingMode::Nearest),
        "帧转刻度",
    )?;
    check(tick_back == 3840, "96000 帧应反演为 3840 ticks")?;

    let rb = ok_or_msg(RationalBeat::from_whole_beats(2, 960), "2拍")?;
    let rb_sec = ok_or_msg(map.rational_beat_to_seconds(rb), "有理数拍转秒")?;
    check_close(rb_sec, 1.0, 1e-12, "2拍 @ 120 BPM 应为 1.0 秒")?;
    let rb_back = ok_or_msg(
        map.seconds_to_rational_beat(1.0, RoundingMode::Nearest),
        "秒转有理数拍",
    )?;
    check(rb_back.ticks() == 1920, "1.0 秒应反演为 1920 ticks")?;
    Ok(())
}

#[test]
fn linear_and_logarithmic_ramp_analytic_and_newton() -> Result<(), String> {
    let sr = ok_or_msg(SampleRate::new(48_000), "采样率")?;
    let sig = ok_or_msg(TimeSignature::new(4, 4), "拍号")?;
    let mut map = ok_or_msg(TempoMap::new(960, sr, 60.0, sig), "创建变速表")?;
    ok_or_msg(
        map.set_tempo_event(ok_or_msg(
            TempoEvent::new(0, 60.0, TempoCurveKind::Linear),
            "线性起点",
        )?),
        "插入线性起点",
    )?;
    ok_or_msg(
        map.set_tempo_event(ok_or_msg(
            TempoEvent::new(3840, 120.0, TempoCurveKind::Logarithmic),
            "对数起点",
        )?),
        "插入对数起点",
    )?;
    ok_or_msg(
        map.set_tempo_event(ok_or_msg(
            TempoEvent::new(7680, 60.0, TempoCurveKind::Step),
            "阶跃终点",
        )?),
        "插入阶跃终点",
    )?;

    let ref_linear = (60.0 / 15.0) * (120.0f64 / 60.0).ln();
    let t_at_4 = ok_or_msg(map.beats_to_seconds(4.0), "线性段终点秒数")?;
    check_close(t_at_4, ref_linear, 1e-11, "线性加速段解析积分")?;

    let b_mid_lin = ok_or_msg(map.instantaneous_bpm_at_tick(1920), "线性中点BPM")?;
    check_close(b_mid_lin, 90.0, 1e-9, "线性段中点 BPM 应为 90")?;

    let alpha = (60.0f64 / 120.0).ln() / 4.0;
    let ref_log = (60.0 / (120.0 * alpha)) * (1.0 - (-alpha * 4.0).exp());
    let t_at_8 = ok_or_msg(map.beats_to_seconds(8.0), "对数段终点秒数")?;
    check_close(t_at_8, ref_linear + ref_log, 1e-11, "对数减速段解析积分")?;

    let b_mid_log = ok_or_msg(map.instantaneous_bpm_at_tick(5760), "对数中点BPM")?;
    check_close(
        b_mid_log,
        (120.0f64 * 60.0).sqrt(),
        1e-9,
        "对数段中点 BPM 应为几何均值",
    )?;

    let sample_ticks = vec![0, 480, 960, 1920, 3840, 4800, 5760, 7680, 9600];
    let mono = ok_or_msg(map.verify_monotonicity(&sample_ticks), "单调性验证")?;
    check(mono.is_strictly_monotonic, "双向映射必须严格单调递增")?;
    check(
        mono.max_roundtrip_beat_error < 1e-10,
        "拍点往返误差必须小于 1e-10",
    )?;
    check(
        mono.max_roundtrip_seconds_error < 1e-10,
        "秒数往返误差必须小于 1e-10",
    )?;

    let seg = &map.segments()[1];
    let newton_rep = ok_or_msg(seg.invert_delta_seconds_newton(ref_log * 0.6), "牛顿反演")?;
    check(newton_rep.converged, "牛顿反演必须收敛")?;
    check(
        newton_rep.residual_seconds.abs() < 1e-11,
        "牛顿反演残差必须小于 1e-11",
    )?;
    Ok(())
}

#[test]
fn time_signature_changes_and_grid_snap() -> Result<(), String> {
    let sr = ok_or_msg(SampleRate::new(44_100), "采样率")?;
    let sig_44 = ok_or_msg(TimeSignature::new(4, 4), "4/4拍号")?;
    let sig_34 = ok_or_msg(TimeSignature::new(3, 4), "3/4拍号")?;
    let sig_68 = ok_or_msg(TimeSignature::new(6, 8), "6/8拍号")?;
    let mut map = ok_or_msg(TempoMap::new(960, sr, 120.0, sig_44), "创建变速表")?;
    ok_or_msg(map.set_time_signature(3840, sig_34), "第2小节切3/4")?;
    ok_or_msg(map.set_time_signature(6720, sig_68), "第3小节切6/8")?;

    let bbt_bar1 = ok_or_msg(map.tick_to_bar_beat_tick(0), "bar1")?;
    check(
        bbt_bar1.bar == 1 && bbt_bar1.beat == 1 && bbt_bar1.tick == 0,
        "第1小节第1拍",
    )?;

    let bbt_bar2 = ok_or_msg(map.tick_to_bar_beat_tick(3840), "bar2")?;
    check(
        bbt_bar2.bar == 2
            && bbt_bar2.beat == 1
            && bbt_bar2.numerator == 3
            && bbt_bar2.denominator == 4,
        "第2小节应为 3/4",
    )?;

    let bbt_bar3 = ok_or_msg(map.tick_to_bar_beat_tick(6720), "bar3")?;
    check(
        bbt_bar3.bar == 3
            && bbt_bar3.beat == 1
            && bbt_bar3.numerator == 6
            && bbt_bar3.denominator == 8,
        "第3小节应为 6/8",
    )?;

    let target_bbt = BarBeatTick {
        bar: 3,
        beat: 4,
        tick: 120,
        numerator: 6,
        denominator: 8,
    };
    let back_tick = ok_or_msg(map.bar_beat_tick_to_tick(&target_bbt), "BBT转tick")?;
    check(
        back_tick == 6720 + 3 * 480 + 120,
        "6/8 小节第4拍+120tick 计算准确",
    )?;

    let snapped_near = ok_or_msg(
        map.snap_tick_to_grid(250, 4, RoundingMode::Nearest),
        "最近吸附",
    )?;
    let snapped_floor = ok_or_msg(
        map.snap_tick_to_grid(250, 4, RoundingMode::Floor),
        "向下吸附",
    )?;
    let snapped_ceil = ok_or_msg(
        map.snap_tick_to_grid(250, 4, RoundingMode::Ceil),
        "向上吸附",
    )?;
    check(snapped_near == 240, "16分音符网格 240 最近吸附应为 240")?;
    check(snapped_floor == 240, "16分音符网格向下吸附应为 240")?;
    check(snapped_ceil == 480, "16分音符网格向上吸附应为 480")?;
    Ok(())
}

#[test]
fn warp_anchor_recalculation_and_drag() -> Result<(), String> {
    let sr = ok_or_msg(SampleRate::new(48_000), "采样率")?;
    let sig = ok_or_msg(TimeSignature::new(4, 4), "拍号")?;
    let mut map = ok_or_msg(TempoMap::new(960, sr, 120.0, sig), "创建变速表")?;

    let anchors = vec![
        ok_or_msg(WarpAnchor::new(1, 0, 0.0, true), "锚点1")?,
        ok_or_msg(WarpAnchor::new(2, 3840, 2.0, false), "锚点2")?,
        ok_or_msg(WarpAnchor::new(3, 7680, 4.0, true), "锚点3")?,
    ];
    let rep = ok_or_msg(map.recalculate_from_warp_anchors(&anchors), "Warp重算")?;
    check(rep.derived_bpms.len() == 2, "应生成 2 段推导速度")?;
    check_close(rep.derived_bpms[0], 120.0, 1e-9, "第1段 BPM 应为 120")?;
    check_close(rep.derived_bpms[1], 120.0, 1e-9, "第2段 BPM 应为 120")?;
    check(
        rep.max_anchor_error_seconds < 1e-11,
        "Warp 锚点对齐误差应小于 1e-11",
    )?;

    let drag_rep = ok_or_msg(map.apply_warp_anchor_drag(2, 2.5), "拖动锚点2")?;
    check_close(
        drag_rep.derived_bpms[0],
        96.0,
        1e-9,
        "拖动后第1段 BPM 应为 96",
    )?;
    check_close(
        drag_rep.derived_bpms[1],
        160.0,
        1e-9,
        "拖动后第2段 BPM 应为 160",
    )?;

    let locked_err = map.apply_warp_anchor_drag(1, 0.1);
    check(locked_err.is_err(), "锁定锚点禁止拖动")?;

    let bad_order = vec![
        ok_or_msg(WarpAnchor::new(10, 0, 0.0, false), "a")?,
        ok_or_msg(WarpAnchor::new(11, 3840, 2.0, false), "b")?,
        ok_or_msg(WarpAnchor::new(12, 7680, 1.5, false), "c")?,
    ];
    let order_err = map.recalculate_from_warp_anchors(&bad_order);
    check(order_err.is_err(), "非单调递增 Warp 锚点必须被拒绝")?;
    Ok(())
}

#[test]
fn validation_errors_are_simplified_chinese() -> Result<(), String> {
    let err_bpm = TempoEvent::new(0, 0.0, TempoCurveKind::Step);
    if let Err(e) = err_bpm {
        check(
            e.to_string().contains("无效的速度值"),
            "错误文案应为简体中文",
        )?;
    } else {
        return Err("BPM=0 应当报错".to_string());
    }

    let err_sr = SampleRate::new(0);
    if let Err(e) = err_sr {
        check(
            e.to_string().contains("无效的采样率"),
            "采样率错误文案应为简体中文",
        )?;
    } else {
        return Err("采样率=0 应当报错".to_string());
    }

    let err_sig = TimeSignature::new(4, 3);
    if let Err(e) = err_sig {
        check(
            e.to_string().contains("无效的拍号"),
            "拍号错误文案应为简体中文",
        )?;
    } else {
        return Err("3分音符拍号应当报错".to_string());
    }
    Ok(())
}
