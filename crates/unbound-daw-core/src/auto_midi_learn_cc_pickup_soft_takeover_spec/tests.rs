use std::collections::BTreeMap;

use super::{
    CcMapping, CcSource, MidiLearnError, MidiLearnRouter, ParameterRangeConfig, RelativeEncoding,
    SyncState, TakeoverMode,
};

fn assert_close(actual: f64, expected: f64, eps: f64, label: &str) {
    let diff = (actual - expected).abs();
    assert!(
        diff <= eps,
        "{} 偏差过大：实际 {}，期望 {}，容差 {}",
        label,
        actual,
        expected,
        eps
    );
}

fn seven_bit_mapping(
    binding_id: &str,
    page_id: &str,
    target_id: &str,
    channel: u8,
    cc_number: u8,
    takeover_mode: TakeoverMode,
) -> Result<CcMapping, MidiLearnError> {
    Ok(CcMapping {
        binding_id: String::from(binding_id),
        page_id: String::from(page_id),
        target_id: String::from(target_id),
        source: CcSource::seven_bit(channel, cc_number)?,
        takeover_mode,
        relative_encoding: None,
        relative_step: 0.01,
        pickup_tolerance: 0.015,
        range: ParameterRangeConfig::default(),
    })
}

#[test]
fn pickup_blocks_jump_until_crossing_from_below() -> Result<(), MidiLearnError> {
    let mut router = MidiLearnRouter::new("混音页")?;
    let mapping = seven_bit_mapping(
        "b_cut",
        "混音页",
        "filter.cutoff",
        0,
        74,
        TakeoverMode::Pickup,
    )?;
    router.register_binding(mapping, 0.70)?;

    let first = router.process_cc(0, 74, 20)?;
    assert_eq!(first.len(), 1, "应产生一条拾取判定");
    assert!(!first[0].applied, "未穿越目标前不应跳变");
    assert_eq!(
        first[0].sync_state,
        SyncState::AwaitingSync,
        "应保持失锁状态"
    );
    assert_close(first[0].next_value, 0.70, 1e-6, "目标参数保持原值");

    let second = router.process_cc(0, 74, 80)?;
    assert!(!second[0].applied, "仍低于目标值时不应跳变");
    assert_eq!(
        second[0].sync_state,
        SyncState::AwaitingSync,
        "仍应处于失锁状态"
    );

    let third = router.process_cc(0, 74, 95)?;
    assert!(third[0].applied, "穿越目标值后应立即拾取锁定");
    assert_eq!(
        third[0].sync_state,
        SyncState::Locked,
        "拾取后应进入锁定状态"
    );
    assert_close(third[0].next_value, 95.0 / 127.0, 1e-6, "拾取后的新值");

    let fourth = router.process_cc(0, 74, 40)?;
    assert!(fourth[0].applied, "锁定后应持续跟随硬件位置");
    assert_close(fourth[0].next_value, 40.0 / 127.0, 1e-6, "锁定后跟随值");
    Ok(())
}

#[test]
fn pickup_blocks_jump_until_crossing_from_above() -> Result<(), MidiLearnError> {
    let mut router = MidiLearnRouter::new("主控页")?;
    let mapping = seven_bit_mapping("b_res", "主控页", "filter.res", 1, 71, TakeoverMode::Pickup)?;
    router.register_binding(mapping, 0.25)?;

    let high = router.process_cc(1, 71, 120)?;
    assert!(!high[0].applied, "从上方逼近未穿越前不应跳变");
    assert_eq!(
        high[0].sync_state,
        SyncState::AwaitingSync,
        "应保持待同步状态"
    );

    let crossed = router.process_cc(1, 71, 20)?;
    assert!(crossed[0].applied, "从上方穿越目标后应完成拾取");
    assert_eq!(
        crossed[0].sync_state,
        SyncState::Locked,
        "穿越后应进入锁定状态"
    );
    assert_close(
        crossed[0].next_value,
        20.0 / 127.0,
        1e-6,
        "从上方穿越后的值",
    );

    router.switch_page("主控页")?;
    assert_eq!(
        router.binding_sync_state("b_res"),
        Some(SyncState::AwaitingSync),
        "重置后应回到失锁状态"
    );
    let inside_tol = router.process_cc(1, 71, 20)?;
    assert!(inside_tol[0].applied, "容差窗口内应直接拾取锁定");
    assert_eq!(inside_tol[0].sync_state, SyncState::Locked, "容差锁定状态");
    Ok(())
}

#[test]
fn value_scaling_converges_smoothly_without_jump() -> Result<(), MidiLearnError> {
    let mut router = MidiLearnRouter::new("合成器页")?;
    let mapping = seven_bit_mapping(
        "b_gain",
        "合成器页",
        "amp.gain",
        0,
        7,
        TakeoverMode::ValueScaling,
    )?;
    router.register_binding(mapping, 0.80)?;

    let anchor = router.process_cc(0, 7, 25)?;
    assert!(!anchor[0].applied, "首次采样仅建立硬件锚点，不应突跳");
    assert_close(anchor[0].next_value, 0.80, 1e-6, "锚点阶段参数值不变");

    let mid = router.process_cc(0, 7, 76)?;
    assert!(mid[0].applied, "比例软接管应按剩余行程平滑移动");
    assert!(
        mid[0].next_value > 0.80 && mid[0].next_value < 0.96,
        "中间位置应平滑推进而非骤降"
    );

    let end = router.process_cc(0, 7, 127)?;
    assert!(end[0].applied, "推至端点应到达最大值");
    assert_close(end[0].next_value, 1.0, 1e-4, "端点收敛值");
    assert_eq!(end[0].sync_state, SyncState::Locked, "到达端点后应锁定");
    Ok(())
}

#[test]
fn fourteen_bit_msb_lsb_combines_accurately() -> Result<(), MidiLearnError> {
    let mut router = MidiLearnRouter::new("母带页")?;
    let source = CcSource::fourteen_bit(2, 1, 33)?;
    let mapping = CcMapping {
        binding_id: String::from("b_mod14"),
        page_id: String::from("母带页"),
        target_id: String::from("mod.wheel"),
        source,
        takeover_mode: TakeoverMode::Immediate,
        relative_encoding: None,
        relative_step: 0.01,
        pickup_tolerance: 0.01,
        range: ParameterRangeConfig::default(),
    };
    router.register_binding(mapping, 0.0)?;

    let orphan_lsb = router.process_cc(2, 33, 64)?;
    assert!(!orphan_lsb[0].applied, "缺少高位字节的孤立低位帧应被忽略");

    let msb_only = router.process_cc(2, 1, 64)?;
    assert!(!msb_only[0].applied, "仅收到高位字节时应等待低位字节");

    let lsb_pair = router.process_cc(2, 33, 64)?;
    assert!(lsb_pair[0].applied, "高位与低位配对后应立即合并应用");
    let expected = f64::from((64_u16 << 7) | 64_u16) / 16_383.0;
    assert_close(lsb_pair[0].next_value, expected, 1e-7, "14 位合并归一化值");

    let invalid = CcSource::fourteen_bit(0, 40, 72);
    assert!(invalid.is_err(), "高位 CC 编号超过 31 应被拒绝");
    Ok(())
}

#[test]
fn relative_encoders_twos_complement_and_binary_offset() -> Result<(), MidiLearnError> {
    let mut router = MidiLearnRouter::new("编曲页")?;
    let m_twos = CcMapping {
        binding_id: String::from("b_rel_2c"),
        page_id: String::from("编曲页"),
        target_id: String::from("send.reverb"),
        source: CcSource::seven_bit(0, 16)?,
        takeover_mode: TakeoverMode::Relative,
        relative_encoding: Some(RelativeEncoding::TwosComplement),
        relative_step: 0.05,
        pickup_tolerance: 0.01,
        range: ParameterRangeConfig::default(),
    };
    let m_bin = CcMapping {
        binding_id: String::from("b_rel_bin"),
        page_id: String::from("编曲页"),
        target_id: String::from("send.delay"),
        source: CcSource::seven_bit(0, 17)?,
        takeover_mode: TakeoverMode::Relative,
        relative_encoding: Some(RelativeEncoding::BinaryOffset),
        relative_step: 0.05,
        pickup_tolerance: 0.01,
        range: ParameterRangeConfig::default(),
    };
    router.register_binding(m_twos, 0.50)?;
    router.register_binding(m_bin, 0.50)?;

    let up_2c = router.process_cc(0, 16, 2)?;
    assert_close(up_2c[0].next_value, 0.60, 1e-6, "补码编码正向步进");
    let down_2c = router.process_cc(0, 16, 125)?;
    assert_close(down_2c[0].next_value, 0.45, 1e-6, "补码编码负向步进");

    let up_bin = router.process_cc(0, 17, 67)?;
    assert_close(up_bin[0].next_value, 0.65, 1e-6, "二进制偏移正向步进");
    let down_bin = router.process_cc(0, 17, 50)?;
    assert_close(
        down_bin[0].next_value,
        0.0,
        1e-6,
        "二进制偏移负向钳位到下界",
    );
    Ok(())
}

#[test]
fn range_inversion_scaling_and_deadzone() -> Result<(), MidiLearnError> {
    let range = ParameterRangeConfig {
        min_norm: 0.2,
        max_norm: 0.8,
        inverted: true,
        deadzone_low: 0.1,
        deadzone_high: 0.1,
        curve_exponent: 2.0,
    };
    assert_close(range.apply(0.05)?, 0.8, 1e-6, "低端死区内反转后映射为上限");
    assert_close(range.apply(0.95)?, 0.2, 1e-6, "高端死区内反转后映射为下限");
    assert_close(range.apply(0.5)?, 0.65, 1e-6, "中点经平方曲线与反转后取值");

    let invalid = ParameterRangeConfig {
        deadzone_low: 0.6,
        deadzone_high: 0.5,
        ..ParameterRangeConfig::default()
    };
    assert!(invalid.apply(0.5).is_err(), "死区总和不小于 1 时应报错");
    Ok(())
}

#[test]
fn page_and_preset_switch_triggers_resync_lock() -> Result<(), MidiLearnError> {
    let mut router = MidiLearnRouter::new("页甲")?;
    router.register_binding(
        seven_bit_mapping("b_a", "页甲", "fx.mix", 0, 10, TakeoverMode::Pickup)?,
        0.50,
    )?;
    router.register_binding(
        seven_bit_mapping("b_b", "页乙", "fx.mix", 0, 10, TakeoverMode::Pickup)?,
        0.20,
    )?;

    let lock_a = router.process_cc(0, 10, 64)?;
    assert_eq!(
        lock_a[0].sync_state,
        SyncState::Locked,
        "页甲应进入锁定状态"
    );

    let reset_count = router.switch_page("页乙")?;
    assert_eq!(reset_count, 2, "切页应重置全部绑定同步状态");
    assert_eq!(router.active_page(), "页乙", "活动页应更新为页乙");
    assert_eq!(
        router.binding_sync_state("b_b"),
        Some(SyncState::AwaitingSync),
        "页乙绑定应处于失锁待重同步状态"
    );

    let jump_guard = router.process_cc(0, 10, 100)?;
    assert!(!jump_guard[0].applied, "切页后未穿越前不应发生参数跳变");

    let mut preset = BTreeMap::new();
    preset.insert(String::from("fx.mix"), 0.85);
    let preset_updated = router.resync_for_preset(&preset)?;
    assert_eq!(preset_updated, 2, "预设重同步应更新所有绑定同目标的参数");
    assert_close(
        router.binding_value("b_b").unwrap_or_default(),
        0.85,
        1e-6,
        "预设更新后的目标值",
    );
    assert_eq!(
        router.binding_sync_state("b_b"),
        Some(SyncState::AwaitingSync),
        "预设更新后必须重新进入失锁待同步状态"
    );
    Ok(())
}

#[test]
fn conflict_detection_for_seven_and_fourteen_bit_bindings() -> Result<(), MidiLearnError> {
    let mut router = MidiLearnRouter::new("页一")?;
    let b14 = CcMapping {
        binding_id: String::from("b_14"),
        page_id: String::from("页一"),
        target_id: String::from("osc.pitch"),
        source: CcSource::fourteen_bit(0, 2, 34)?,
        takeover_mode: TakeoverMode::Immediate,
        relative_encoding: None,
        relative_step: 0.01,
        pickup_tolerance: 0.01,
        range: ParameterRangeConfig::default(),
    };
    router.register_binding(b14, 0.5)?;

    let conflict_lsb = seven_bit_mapping(
        "b_dup_lsb",
        "页一",
        "lfo.rate",
        0,
        34,
        TakeoverMode::Immediate,
    )?;
    let err = router.register_binding(conflict_lsb, 0.5);
    assert!(
        matches!(
            err,
            Err(MidiLearnError::CcSourceConflict { cc_number: 34, .. })
        ),
        "同一页内占用 14 位低位 CC 编号必须报冲突"
    );

    let other_page = seven_bit_mapping(
        "b_page2",
        "页二",
        "lfo.rate",
        0,
        34,
        TakeoverMode::Immediate,
    )?;
    router.register_binding(other_page, 0.5)?;
    assert!(
        router.detect_conflicts().is_empty(),
        "不同工程页复用相同 CC 编号不应报冲突"
    );
    Ok(())
}
