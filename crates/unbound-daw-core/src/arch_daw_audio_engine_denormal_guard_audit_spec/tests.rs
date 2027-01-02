use super::{
    AudioBufferSnapshot, AuditSeverity, AuditSpecEngine, DenormalGuardPolicy,
    DenormalGuardStrategy, DspStageKind, DspStageProfile, FindingCode, FloatPrecision,
    HardwareGuardFlags, SampleClass, StabilityStatus, affected_stages, apply_guard_f32,
    apply_guard_f64, classify_sample_f32, classify_sample_f64, evaluate_snapshot,
    sanitize_buffer_f32, sanitize_buffer_f64, stage_kind_requires_guard, validate_policy,
};

fn sample_stage(id: &str, kind: DspStageKind, feedback: bool, gain: f64) -> DspStageProfile {
    DspStageProfile {
        stage_id: id.to_owned(),
        stage_name: format!("测试阶段-{id}"),
        kind,
        precision: FloatPrecision::F32,
        has_feedback_loop: feedback,
        max_feedback_gain: gain,
        uses_dc_offset: true,
        uses_branchless_clamp: true,
        declared_strategy: DenormalGuardStrategy::DualFtzDaz,
    }
}

#[test]
fn test_default_policy_is_valid() -> Result<(), String> {
    let policy = DenormalGuardPolicy::default();
    validate_policy(&policy)
}

#[test]
fn test_validate_policy_rejects_invalid_inputs() -> Result<(), String> {
    let mut p = DenormalGuardPolicy::default();
    p.policy_id = String::from("   ");
    if validate_policy(&p).is_ok() {
        return Err(String::from("空策略编号应返回错误"));
    }

    let mut p2 = DenormalGuardPolicy::default();
    p2.subnormal_threshold = -1.0;
    if validate_policy(&p2).is_ok() {
        return Err(String::from("负阈值应返回错误"));
    }

    let mut p3 = DenormalGuardPolicy::default();
    p3.max_subnormal_ratio = 1.5;
    if validate_policy(&p3).is_ok() {
        return Err(String::from("大于 1 的占比应返回错误"));
    }

    let mut p4 = DenormalGuardPolicy::default();
    p4.strategy = DenormalGuardStrategy::DcOffsetInjection;
    p4.dc_offset_amplitude = 0.0;
    if validate_policy(&p4).is_ok() {
        return Err(String::from("直流注入幅度为零应返回错误"));
    }
    Ok(())
}

#[test]
fn test_classify_sample_f64_and_f32() -> Result<(), String> {
    let sub64 = f64::MIN_POSITIVE * 0.5;
    if classify_sample_f64(sub64) != SampleClass::Subnormal {
        return Err(String::from("f64 非规格化数识别失败"));
    }
    if classify_sample_f64(0.0) != SampleClass::Zero {
        return Err(String::from("f64 零值识别失败"));
    }
    if classify_sample_f64(1.0) != SampleClass::Normal {
        return Err(String::from("f64 正常值识别失败"));
    }
    if classify_sample_f64(f64::NAN) != SampleClass::Nan {
        return Err(String::from("f64 NaN 识别失败"));
    }
    if classify_sample_f64(f64::INFINITY) != SampleClass::Infinite {
        return Err(String::from("f64 无穷大识别失败"));
    }

    let sub32 = f32::MIN_POSITIVE * 0.5;
    if classify_sample_f32(sub32) != SampleClass::Subnormal {
        return Err(String::from("f32 非规格化数识别失败"));
    }
    if classify_sample_f32(f32::NEG_INFINITY) != SampleClass::Infinite {
        return Err(String::from("f32 负无穷识别失败"));
    }
    Ok(())
}

#[test]
fn test_apply_guard_and_sanitize() -> Result<(), String> {
    let policy = DenormalGuardPolicy::default();
    let sub64 = f64::MIN_POSITIVE * 0.5;
    let (v, changed) = apply_guard_f64(sub64, &policy);
    if v != 0.0 || !changed {
        return Err(String::from("非规格化 f64 未被清零"));
    }

    let (v_nan, changed_nan) = apply_guard_f64(f64::NAN, &policy);
    if v_nan != 0.0 || !changed_nan {
        return Err(String::from("NaN 未被置零"));
    }

    let (v_high, changed_high) = apply_guard_f64(99.0, &policy);
    if (v_high - policy.clamp_limit).abs() > 1.0e-12 || !changed_high {
        return Err(String::from("超限采样未被限幅"));
    }

    let mut buf64 = vec![0.25, sub64, f64::INFINITY, -0.5];
    let fixed64 = sanitize_buffer_f64(&mut buf64, &policy);
    if fixed64 != 2 || buf64[1] != 0.0 || buf64[2] != 0.0 {
        return Err(String::from("f64 缓冲区净化结果不符合预期"));
    }

    let sub32 = f32::MIN_POSITIVE * 0.5;
    let (out32, c32) = apply_guard_f32(sub32, &policy);
    if out32 != 0.0 || !c32 {
        return Err(String::from("非规格化 f32 未被清零"));
    }

    let mut buf32 = vec![0.1f32, sub32, f32::NAN];
    let fixed32 = sanitize_buffer_f32(&mut buf32, &policy);
    if fixed32 != 2 || buf32[1] != 0.0 || buf32[2] != 0.0 {
        return Err(String::from("f32 缓冲区净化结果不符合预期"));
    }
    Ok(())
}

#[test]
fn test_engine_register_and_duplicate_guard() -> Result<(), String> {
    let mut engine = AuditSpecEngine::new(
        DenormalGuardPolicy::default(),
        HardwareGuardFlags::default(),
    )?;
    engine.register_stage(sample_stage("eq-1", DspStageKind::BiquadEq, false, 0.0))?;
    if engine.stage_count() != 1 {
        return Err(String::from("阶段计数错误"));
    }
    if engine
        .register_stage(sample_stage("eq-1", DspStageKind::BiquadEq, false, 0.0))
        .is_ok()
    {
        return Err(String::from("重复阶段编号应被拒绝"));
    }
    if engine
        .register_stage(sample_stage("bad", DspStageKind::IirFilter, true, -0.2))
        .is_ok()
    {
        return Err(String::from("负反馈增益应被拒绝"));
    }
    Ok(())
}

#[test]
fn test_audit_detects_missing_hardware_flags_and_nan() -> Result<(), String> {
    let flags = HardwareGuardFlags {
        ftz_enabled: false,
        daz_enabled: false,
        rounding_nearest: true,
    };
    let mut engine = AuditSpecEngine::new(DenormalGuardPolicy::default(), flags)?;
    engine.register_stage(sample_stage(
        "reverb-1",
        DspStageKind::ReverbTank,
        true,
        1.05,
    ))?;
    engine.submit_snapshot(AudioBufferSnapshot {
        stage_id: String::from("reverb-1"),
        sample_rate_hz: 48_000,
        channel_count: 2,
        samples_f64: vec![0.1, f64::NAN, f64::MIN_POSITIVE * 0.5, 0.2],
    })?;

    let report = engine.run_audit();
    if report.summary.overall_status != StabilityStatus::Unstable {
        return Err(String::from("预期总体状态为不稳定"));
    }
    let has_hw = report
        .findings
        .iter()
        .any(|f| f.code == FindingCode::MissingHardwareGuard);
    let has_nan = report
        .findings
        .iter()
        .any(|f| f.code == FindingCode::NanDetected);
    let has_fb = report
        .findings
        .iter()
        .any(|f| f.code == FindingCode::FeedbackInstability);
    if !has_hw || !has_nan || !has_fb {
        return Err(String::from("未完整检测硬件标志、NaN 与反馈环风险"));
    }

    let affected = affected_stages(&report);
    if !affected.contains("reverb-1") || !affected.contains("hardware") {
        return Err(String::from("受影响阶段集合缺少预期项"));
    }
    if !engine.feedback_stages().contains("reverb-1") {
        return Err(String::from("反馈阶段集合缺少 reverb-1"));
    }
    Ok(())
}

#[test]
fn test_stable_audit_and_summary_line() -> Result<(), String> {
    let mut engine = AuditSpecEngine::new(
        DenormalGuardPolicy::default(),
        HardwareGuardFlags::default(),
    )?;
    engine.register_stage(sample_stage(
        "lim-1",
        DspStageKind::MasterLimiter,
        false,
        0.0,
    ))?;
    engine.submit_snapshot(AudioBufferSnapshot {
        stage_id: String::from("lim-1"),
        sample_rate_hz: 48_000,
        channel_count: 2,
        samples_f64: vec![-0.25, 0.25, -0.1, 0.1],
    })?;

    let report = engine.run_audit();
    if report.summary.overall_status != StabilityStatus::Stable {
        return Err(String::from("干净采样应判定为稳定"));
    }
    if report.summary.critical_count != 0 || report.summary.warning_count != 0 {
        return Err(String::from("干净采样不应产生告警或严重问题"));
    }
    let line = AuditSpecEngine::format_summary_line(&report);
    if !line.contains("稳定=1") || !line.contains("NaN=0") {
        return Err(String::from("摘要行内容不符合预期"));
    }
    engine.clear_snapshots();
    if engine.snapshot_count() != 0 {
        return Err(String::from("清空快照后计数应为零"));
    }
    Ok(())
}

#[test]
fn test_evaluate_empty_buffer_and_stage_kind() -> Result<(), String> {
    let policy = DenormalGuardPolicy::default();
    let (metrics, remediated, findings) = evaluate_snapshot("empty-1", &[], &policy);
    if metrics.status != StabilityStatus::Degraded || remediated != 0 {
        return Err(String::from("空缓冲区应标记为降级"));
    }
    if !findings
        .iter()
        .any(|f| f.code == FindingCode::EmptyBuffer && f.severity == AuditSeverity::Warning)
    {
        return Err(String::from("空缓冲区应生成警告"));
    }
    if !stage_kind_requires_guard(DspStageKind::CompressorEnvelope) {
        return Err(String::from("压缩包络阶段应需要非规格化防护"));
    }
    Ok(())
}

#[test]
fn test_dc_offset_strategy_and_precision_mismatch() -> Result<(), String> {
    let mut policy = DenormalGuardPolicy::default();
    policy.strategy = DenormalGuardStrategy::DcOffsetInjection;
    policy.dc_offset_amplitude = 1.0e-18;
    policy.precision = FloatPrecision::F64;

    let (shifted, changed) = apply_guard_f64(0.0, &policy);
    if shifted <= 0.0 || !changed {
        return Err(String::from("直流偏置注入策略未生效"));
    }

    let mut engine = AuditSpecEngine::new(policy, HardwareGuardFlags::default())?;
    engine.register_stage(sample_stage("eq-2", DspStageKind::BiquadEq, false, 0.0))?;
    let report = engine.run_audit();
    if !report
        .findings
        .iter()
        .any(|f| f.code == FindingCode::PrecisionMismatch)
    {
        return Err(String::from("应检测到精度不匹配提示"));
    }
    if !report
        .findings
        .iter()
        .any(|f| f.code == FindingCode::GuardMismatch)
    {
        return Err(String::from("应检测到防护策略不一致警告"));
    }
    Ok(())
}
