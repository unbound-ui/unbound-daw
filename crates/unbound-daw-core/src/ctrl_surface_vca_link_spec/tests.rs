use super::*;

fn verify(cond: bool, message: &str) -> Result<(), String> {
    if cond {
        Ok(())
    } else {
        Err(message.to_string())
    }
}

fn approx_eq(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

fn make_channel(id: u32, label: &str, base_db: f64) -> ChannelStripSpec {
    ChannelStripSpec {
        channel_id: id,
        label: label.to_string(),
        base_db,
        muted: false,
        is_touched: false,
        last_hw_input_ms: None,
        raw_14bit_fader: 0,
        enabled: true,
    }
}

#[test]
fn additive_and_relative_vca_linking() -> Result<(), String> {
    let mut matrix = ControlSurfaceVcaMatrix::new(FaderBankConfig::default());
    matrix
        .register_channel(make_channel(1, "底鼓", -6.0))
        .map_err(|e| e.to_string())?;
    matrix
        .register_channel(make_channel(2, "军鼓", -4.0))
        .map_err(|e| e.to_string())?;
    matrix
        .register_channel(make_channel(3, "贝斯", -8.0))
        .map_err(|e| e.to_string())?;

    let mut members_a = BTreeSet::new();
    members_a.insert(1);
    members_a.insert(2);
    matrix
        .register_vca_group(VcaGroupSpec {
            vca_id: 10,
            name: "鼓组 VCA".to_string(),
            master_db: -3.0,
            mute_linked: true,
            master_muted: false,
            mode: VcaLinkMode::AdditiveDb,
            member_channel_ids: members_a,
            relative_offsets_db: BTreeMap::new(),
            touch_override_active: false,
            enabled: true,
        })
        .map_err(|e| e.to_string())?;

    let mut members_b = BTreeSet::new();
    members_b.insert(3);
    let mut offsets_b = BTreeMap::new();
    offsets_b.insert(3, 2.5);
    matrix
        .register_vca_group(VcaGroupSpec {
            vca_id: 20,
            name: "低频 VCA".to_string(),
            master_db: 1.5,
            mute_linked: true,
            master_muted: true,
            mode: VcaLinkMode::RelativeOffset,
            member_channel_ids: members_b,
            relative_offsets_db: offsets_b,
            touch_override_active: false,
            enabled: true,
        })
        .map_err(|e| e.to_string())?;

    let plan = matrix
        .validate_and_resolve(1000)
        .map_err(|e| e.to_string())?;
    let ch1 = plan
        .channels
        .get(&1)
        .ok_or_else(|| "缺少通道 1 输出".to_string())?;
    let ch2 = plan
        .channels
        .get(&2)
        .ok_or_else(|| "缺少通道 2 输出".to_string())?;
    let ch3 = plan
        .channels
        .get(&3)
        .ok_or_else(|| "缺少通道 3 输出".to_string())?;

    verify(
        approx_eq(ch1.effective_db, -9.0, 1e-9),
        "底鼓联动增益不正确",
    )?;
    verify(
        approx_eq(ch2.effective_db, -7.0, 1e-9),
        "军鼓联动增益不正确",
    )?;
    verify(
        approx_eq(ch3.effective_db, -4.0, 1e-9),
        "贝斯相对偏置增益不正确",
    )?;
    verify(!ch1.muted && ch3.muted, "静音联动状态不正确")?;
    verify(ch1.source == ValueSource::VcaLinked, "来源应为 VCA 联动")?;
    verify(plan.overflow_count == 0, "不应触发溢出钳位")?;
    Ok(())
}

#[test]
fn bank_paging_and_partial_last_page() -> Result<(), String> {
    let mut bank = FaderBankConfig::default();
    bank.bank_size = 8;
    bank.page_index = 1;
    let mut matrix = ControlSurfaceVcaMatrix::new(bank);
    for id in 1..=10 {
        matrix
            .register_channel(make_channel(id, &format!("轨道{id}"), -10.0))
            .map_err(|e| e.to_string())?;
    }

    let plan = matrix
        .validate_and_resolve(500)
        .map_err(|e| e.to_string())?;
    verify(plan.total_channels == 10, "总通道数应为 10")?;
    verify(plan.total_pages == 2, "总页数应为 2")?;
    verify(plan.bank_slots.len() == 8, "Bank 槽位数应固定为 8")?;
    verify(
        plan.bank_slots[0].channel_id == Some(9),
        "第 2 页首槽位应为通道 9",
    )?;
    verify(
        plan.bank_slots[1].channel_id == Some(10),
        "第 2 页次槽位应为通道 10",
    )?;
    verify(plan.bank_slots[2].channel_id.is_none(), "剩余槽位应为空槽")?;

    let err = ControlSurfaceVcaMatrix::page_channel_range(10, 8, 2);
    verify(err.is_err(), "越界页码应返回错误")?;
    if let Err(e) = err {
        verify(e.to_string().contains("越界"), "错误文案应为简体中文")?;
    }
    let zero_err = ControlSurfaceVcaMatrix::page_channel_range(10, 0, 0);
    verify(zero_err.is_err(), "零页大小应返回错误")?;
    Ok(())
}

#[test]
fn overflow_clamping_and_touch_override_priority() -> Result<(), String> {
    let mut matrix = ControlSurfaceVcaMatrix::new(FaderBankConfig::default());
    matrix
        .register_channel(make_channel(1, "主唱", 8.0))
        .map_err(|e| e.to_string())?;
    matrix
        .register_channel(make_channel(2, "和声", -115.0))
        .map_err(|e| e.to_string())?;
    matrix
        .register_channel(make_channel(3, "吉他", 0.0))
        .map_err(|e| e.to_string())?;

    let mut members = BTreeSet::new();
    members.insert(1);
    members.insert(3);
    matrix
        .register_vca_group(VcaGroupSpec {
            vca_id: 1,
            name: "总线 VCA".to_string(),
            master_db: 0.0,
            mute_linked: false,
            master_muted: false,
            mode: VcaLinkMode::AdditiveDb,
            member_channel_ids: members,
            relative_offsets_db: BTreeMap::new(),
            touch_override_active: false,
            enabled: true,
        })
        .map_err(|e| e.to_string())?;

    matrix
        .apply_master_touch_move(1, 10.0)
        .map_err(|e| e.to_string())?;
    matrix
        .apply_slave_touch_override(3, 8192, true, 1000)
        .map_err(|e| e.to_string())?;

    let mut neg_members = BTreeSet::new();
    neg_members.insert(2);
    matrix
        .register_vca_group(VcaGroupSpec {
            vca_id: 2,
            name: "衰减 VCA".to_string(),
            master_db: -20.0,
            mute_linked: false,
            master_muted: false,
            mode: VcaLinkMode::AdditiveDb,
            member_channel_ids: neg_members,
            relative_offsets_db: BTreeMap::new(),
            touch_override_active: false,
            enabled: true,
        })
        .map_err(|e| e.to_string())?;

    let plan = matrix
        .validate_and_resolve(1050)
        .map_err(|e| e.to_string())?;
    let ch1 = plan
        .channels
        .get(&1)
        .ok_or_else(|| "缺少通道 1 输出".to_string())?;
    let ch2 = plan
        .channels
        .get(&2)
        .ok_or_else(|| "缺少通道 2 输出".to_string())?;
    let ch3 = plan
        .channels
        .get(&3)
        .ok_or_else(|| "缺少通道 3 输出".to_string())?;

    verify(
        ch1.clamped && approx_eq(ch1.effective_db, 12.0, 1e-9),
        "正向溢出应钳位到 12 dB",
    )?;
    verify(approx_eq(ch1.overflow_db, 6.0, 1e-9), "正向溢出量应为 6 dB")?;
    verify(
        ch2.clamped && approx_eq(ch2.effective_db, -120.0, 1e-9),
        "负向溢出应钳位到 -120 dB",
    )?;
    verify(
        approx_eq(ch2.overflow_db, -15.0, 1e-9),
        "负向溢出量应为 -15 dB",
    )?;
    verify(
        ch3.source == ValueSource::TouchOverride,
        "从通道触摸应具有最高优先级",
    )?;
    verify(
        approx_eq(ch3.vca_delta_db, 0.0, 1e-9),
        "触摸覆盖期间 VCA 增量应清零",
    )?;
    verify(
        ch3.suppressed_motor_feedback,
        "回声抑制窗口内应阻止电机回写",
    )?;
    verify(plan.overflow_count == 2, "溢出通道计数应为 2")?;
    verify(plan.suppressed_feedback_count == 1, "抑制回写计数应为 1")?;

    let after_window = matrix
        .validate_and_resolve(1200)
        .map_err(|e| e.to_string())?;
    let ch3_later = after_window
        .channels
        .get(&3)
        .ok_or_else(|| "缺少通道 3 输出".to_string())?;
    verify(
        ch3_later.suppressed_motor_feedback,
        "持续触摸中仍应抑制电机回写",
    )?;
    Ok(())
}

#[test]
fn fader_14bit_roundtrip_and_non_finite_guards() -> Result<(), String> {
    let bounds = FaderBoundsDb::default();
    for raw in [0u16, 1, 4096, 8192, 12288, MCU_FADER_RAW_MAX] {
        let db = raw14_to_db(raw, &bounds).map_err(|e| e.to_string())?;
        let back = db_to_raw14(db, &bounds).map_err(|e| e.to_string())?;
        verify(raw.abs_diff(back) <= 1, "14 位推子往返误差应不超过 1 LSB")?;
    }
    verify(
        raw14_to_db(MCU_FADER_RAW_MAX + 1, &bounds).is_err(),
        "超界 14 位值应报错",
    )?;
    verify(
        sanitize_finite_db(f64::NAN, "test").is_err(),
        "NaN 应被拒绝",
    )?;
    verify(
        sanitize_finite_db(f64::INFINITY, "test").is_err(),
        "Infinity 应被拒绝",
    )?;
    let flushed = sanitize_finite_db(1e-30, "test").map_err(|e| e.to_string())?;
    verify(flushed == 0.0, "次正规数应归零")?;
    Ok(())
}

#[test]
fn determinism_digest_and_chinese_errors() -> Result<(), String> {
    let mut m1 = ControlSurfaceVcaMatrix::new(FaderBankConfig::default());
    m1.register_channel(make_channel(5, "合成器", -5.0))
        .map_err(|e| e.to_string())?;
    m1.register_channel(make_channel(2, "人声", -2.0))
        .map_err(|e| e.to_string())?;

    let mut m2 = ControlSurfaceVcaMatrix::new(FaderBankConfig::default());
    m2.register_channel(make_channel(2, "人声", -2.0))
        .map_err(|e| e.to_string())?;
    m2.register_channel(make_channel(5, "合成器", -5.0))
        .map_err(|e| e.to_string())?;

    let p1 = m1.validate_and_resolve(0).map_err(|e| e.to_string())?;
    let p2 = m2.validate_and_resolve(0).map_err(|e| e.to_string())?;
    verify(
        p1.digest_fnv1a64 == p2.digest_fnv1a64,
        "注册顺序不影响确定性摘要",
    )?;
    verify(
        p1.digest_hex == p2.digest_hex && p1.digest_hex.len() == 16,
        "十六进制摘要应为 16 位",
    )?;

    let dup_err = m1.register_channel(make_channel(2, "重复", 0.0));
    verify(dup_err.is_err(), "重复通道应返回错误")?;
    if let Err(e) = dup_err {
        verify(
            e.to_string().contains("重复"),
            "错误文案应包含简体中文关键词",
        )?;
    }
    let missing_err = m1.apply_master_touch_move(999, 0.0);
    verify(missing_err.is_err(), "不存在的 VCA 组应返回错误")?;
    if let Err(e) = missing_err {
        verify(e.to_string().contains("未找到"), "错误文案应为简体中文")?;
    }
    Ok(())
}
