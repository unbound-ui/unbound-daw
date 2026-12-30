use crate::interp_compliance_model::handover::SHIFT_WARNING_LEAD_SECS;
use crate::interp_compliance_model::types::{
    BoothAcousticTelemetry, ComplianceFinding, ComplianceSeverity, InterpComplianceError,
    InterpComplianceModel, StandardClause,
};

const FNV1A_64_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_64_PRIME: u64 = 0x0100_0000_01b3;
const EXPOSURE_WARNING_MARGIN_DBA: f64 = 3.0;
const SHOCK_WARNING_MARGIN_DBSPL: f64 = 3.0;
const LATENCY_WARNING_RATIO: f64 = 0.85;
const CROSSTALK_WARNING_MARGIN_DB: f64 = 3.0;
const MAX_DOSE_PERCENT: f64 = 9999.0;

pub fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = FNV1A_64_OFFSET_BASIS;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV1A_64_PRIME);
    }
    hash
}

pub fn validate_thresholds(model: &InterpComplianceModel) -> Result<(), InterpComplianceError> {
    if !model.exposure_limit_dba_8h.is_finite() || model.exposure_limit_dba_8h <= 0.0 {
        return Err(InterpComplianceError::InvalidThreshold(
            "8小时等效声级门限必须为正有限数".to_string(),
        ));
    }
    if !model.shock_peak_limit_dbspl.is_finite() || model.shock_peak_limit_dbspl <= 0.0 {
        return Err(InterpComplianceError::InvalidThreshold(
            "瞬态防声震峰值门限必须为正有限数".to_string(),
        ));
    }
    if !model.max_relay_latency_ms.is_finite() || model.max_relay_latency_ms <= 0.0 {
        return Err(InterpComplianceError::InvalidThreshold(
            "中继端到端延迟预算必须为正有限数".to_string(),
        ));
    }
    if !model.min_crosstalk_db.is_finite() || model.min_crosstalk_db <= 0.0 {
        return Err(InterpComplianceError::InvalidThreshold(
            "串扰隔离度下限必须为正有限数".to_string(),
        ));
    }
    if model.shift_limit_secs == 0 {
        return Err(InterpComplianceError::InvalidThreshold(
            "轮班交接时长上限必须大于 0 秒".to_string(),
        ));
    }
    Ok(())
}

pub fn compute_exposure_dose_percent(
    leq_8h_dba: f64,
    limit_dba_8h: f64,
) -> Result<f64, InterpComplianceError> {
    if !leq_8h_dba.is_finite() || !limit_dba_8h.is_finite() || limit_dba_8h <= 0.0 {
        return Err(InterpComplianceError::InvalidThreshold(
            "等效声级与门限必须为正有限数".to_string(),
        ));
    }
    let dose = 100.0 * 2.0_f64.powf((leq_8h_dba - limit_dba_8h) / 3.0);
    Ok(dose.clamp(0.0, MAX_DOSE_PERCENT))
}

fn ensure_finite_telemetry(
    booth_id: u8,
    telemetry: &BoothAcousticTelemetry,
) -> Result<(), InterpComplianceError> {
    let checks: [(&str, f64); 5] = [
        ("8小时等效声级", telemetry.leq_8h_dba),
        ("瞬态防声震峰值", telemetry.max_peak_dbspl),
        ("端到端中继延迟", telemetry.end_to_end_latency_ms),
        ("通道串扰隔离度", telemetry.crosstalk_isolation_db),
        ("信噪比", telemetry.snr_db),
    ];
    for (metric_name, value) in checks {
        if !value.is_finite() {
            return Err(InterpComplianceError::NonFiniteMetric {
                booth_id,
                metric_name: metric_name.to_string(),
            });
        }
    }
    Ok(())
}

fn evaluate_exposure_finding(
    booth_id: u8,
    telemetry: &BoothAcousticTelemetry,
    limit_dba_8h: f64,
) -> Result<ComplianceFinding, InterpComplianceError> {
    let dose = compute_exposure_dose_percent(telemetry.leq_8h_dba, limit_dba_8h)?;
    let severity = if telemetry.leq_8h_dba > limit_dba_8h {
        ComplianceSeverity::Violation
    } else if telemetry.leq_8h_dba >= limit_dba_8h - EXPOSURE_WARNING_MARGIN_DBA {
        ComplianceSeverity::Warning
    } else {
        ComplianceSeverity::Pass
    };
    let summary_zh = match severity {
        ComplianceSeverity::Violation => format!(
            "译员间 {} 耳机 8 小时等效声级 {:.1} dBA，超过 ISO 20109 上限 {:.1} dBA（声暴露剂量 {:.1}%）",
            booth_id, telemetry.leq_8h_dba, limit_dba_8h, dose
        ),
        ComplianceSeverity::Warning => format!(
            "译员间 {} 耳机 8 小时等效声级 {:.1} dBA，临近 ISO 20109 上限 {:.1} dBA（声暴露剂量 {:.1}%）",
            booth_id, telemetry.leq_8h_dba, limit_dba_8h, dose
        ),
        ComplianceSeverity::Pass => format!(
            "译员间 {} 耳机 8 小时等效声级 {:.1} dBA，符合 ISO 20109 要求（声暴露剂量 {:.1}%）",
            booth_id, telemetry.leq_8h_dba, dose
        ),
    };
    Ok(ComplianceFinding {
        booth_id,
        clause: StandardClause::Iso20109Exposure8h,
        severity,
        measured_value: telemetry.leq_8h_dba,
        limit_value: limit_dba_8h,
        summary_zh,
    })
}

fn evaluate_shock_peak_finding(
    booth_id: u8,
    telemetry: &BoothAcousticTelemetry,
    limit_dbspl: f64,
) -> ComplianceFinding {
    let severity = if telemetry.max_peak_dbspl > limit_dbspl {
        ComplianceSeverity::Violation
    } else if telemetry.max_peak_dbspl >= limit_dbspl - SHOCK_WARNING_MARGIN_DBSPL {
        ComplianceSeverity::Warning
    } else {
        ComplianceSeverity::Pass
    };
    let summary_zh = match severity {
        ComplianceSeverity::Violation => format!(
            "译员间 {} 瞬态峰值 {:.1} dB SPL 超出 ISO 20109 防声震上限 {:.1} dB SPL（已抑制 {} 次）",
            booth_id, telemetry.max_peak_dbspl, limit_dbspl, telemetry.shock_events_suppressed
        ),
        ComplianceSeverity::Warning => format!(
            "译员间 {} 瞬态峰值 {:.1} dB SPL 临近 ISO 20109 防声震上限 {:.1} dB SPL（已抑制 {} 次）",
            booth_id, telemetry.max_peak_dbspl, limit_dbspl, telemetry.shock_events_suppressed
        ),
        ComplianceSeverity::Pass => format!(
            "译员间 {} 瞬态峰值 {:.1} dB SPL 符合 ISO 20109 防声震要求（已抑制 {} 次）",
            booth_id, telemetry.max_peak_dbspl, telemetry.shock_events_suppressed
        ),
    };
    ComplianceFinding {
        booth_id,
        clause: StandardClause::Iso20109AcousticShockPeak,
        severity,
        measured_value: telemetry.max_peak_dbspl,
        limit_value: limit_dbspl,
        summary_zh,
    }
}

fn evaluate_latency_finding(
    booth_id: u8,
    telemetry: &BoothAcousticTelemetry,
    max_latency_ms: f64,
) -> ComplianceFinding {
    let severity = if telemetry.end_to_end_latency_ms > max_latency_ms {
        ComplianceSeverity::Violation
    } else if telemetry.end_to_end_latency_ms >= max_latency_ms * LATENCY_WARNING_RATIO {
        ComplianceSeverity::Warning
    } else {
        ComplianceSeverity::Pass
    };
    let summary_zh = match severity {
        ComplianceSeverity::Violation => format!(
            "译员间 {} 中继（{} 跳）端到端延迟 {:.1} ms 超出 ISO 20108 预算 {:.1} ms",
            booth_id, telemetry.relay_hops, telemetry.end_to_end_latency_ms, max_latency_ms
        ),
        ComplianceSeverity::Warning => format!(
            "译员间 {} 中继（{} 跳）端到端延迟 {:.1} ms 临近 ISO 20108 预算 {:.1} ms",
            booth_id, telemetry.relay_hops, telemetry.end_to_end_latency_ms, max_latency_ms
        ),
        ComplianceSeverity::Pass => format!(
            "译员间 {} 中继（{} 跳）端到端延迟 {:.1} ms 符合 ISO 20108 预算",
            booth_id, telemetry.relay_hops, telemetry.end_to_end_latency_ms
        ),
    };
    ComplianceFinding {
        booth_id,
        clause: StandardClause::Iso20108RelayLatency,
        severity,
        measured_value: telemetry.end_to_end_latency_ms,
        limit_value: max_latency_ms,
        summary_zh,
    }
}

fn evaluate_crosstalk_finding(
    booth_id: u8,
    telemetry: &BoothAcousticTelemetry,
    min_crosstalk_db: f64,
) -> ComplianceFinding {
    let severity = if telemetry.crosstalk_isolation_db < min_crosstalk_db {
        ComplianceSeverity::Violation
    } else if telemetry.crosstalk_isolation_db <= min_crosstalk_db + CROSSTALK_WARNING_MARGIN_DB {
        ComplianceSeverity::Warning
    } else {
        ComplianceSeverity::Pass
    };
    let summary_zh = match severity {
        ComplianceSeverity::Violation => format!(
            "译员间 {} 通道串扰隔离度 {:.1} dB 低于 IEC 60914 最低要求 {:.1} dB",
            booth_id, telemetry.crosstalk_isolation_db, min_crosstalk_db
        ),
        ComplianceSeverity::Warning => format!(
            "译员间 {} 通道串扰隔离度 {:.1} dB 临近 IEC 60914 下限 {:.1} dB",
            booth_id, telemetry.crosstalk_isolation_db, min_crosstalk_db
        ),
        ComplianceSeverity::Pass => format!(
            "译员间 {} 通道串扰隔离度 {:.1} dB 符合 IEC 60914 隔离要求",
            booth_id, telemetry.crosstalk_isolation_db
        ),
    };
    ComplianceFinding {
        booth_id,
        clause: StandardClause::Iec60914CrosstalkIsolation,
        severity,
        measured_value: telemetry.crosstalk_isolation_db,
        limit_value: min_crosstalk_db,
        summary_zh,
    }
}

fn evaluate_shift_finding(
    booth_id: u8,
    telemetry: &BoothAcousticTelemetry,
    shift_limit_secs: u32,
) -> ComplianceFinding {
    let warning_threshold = shift_limit_secs.saturating_sub(SHIFT_WARNING_LEAD_SECS);
    let severity = if telemetry.active_shift_secs > shift_limit_secs {
        ComplianceSeverity::Violation
    } else if telemetry.active_shift_secs >= warning_threshold {
        ComplianceSeverity::Warning
    } else {
        ComplianceSeverity::Pass
    };
    let summary_zh = match severity {
        ComplianceSeverity::Violation => format!(
            "译员间 {} 本班时长 {} 秒已超过 ISO 2603 推荐轮班上限 {} 秒，请立即交接",
            booth_id, telemetry.active_shift_secs, shift_limit_secs
        ),
        ComplianceSeverity::Warning => format!(
            "译员间 {} 本班时长 {} 秒临近轮班上限 {} 秒，请准备译员交接",
            booth_id, telemetry.active_shift_secs, shift_limit_secs
        ),
        ComplianceSeverity::Pass => format!(
            "译员间 {} 本班时长 {} 秒处于推荐轮班范围内",
            booth_id, telemetry.active_shift_secs
        ),
    };
    ComplianceFinding {
        booth_id,
        clause: StandardClause::Iso2603ShiftHandover,
        severity,
        measured_value: f64::from(telemetry.active_shift_secs),
        limit_value: f64::from(shift_limit_secs),
        summary_zh,
    }
}

pub fn evaluate_compliance(
    model: &InterpComplianceModel,
) -> Result<Vec<ComplianceFinding>, InterpComplianceError> {
    validate_thresholds(model)?;
    let mut findings = Vec::with_capacity(model.booth_telemetry.len().saturating_mul(5));
    for (&booth_id, telemetry) in &model.booth_telemetry {
        ensure_finite_telemetry(booth_id, telemetry)?;
        findings.push(evaluate_exposure_finding(
            booth_id,
            telemetry,
            model.exposure_limit_dba_8h,
        )?);
        findings.push(evaluate_shock_peak_finding(
            booth_id,
            telemetry,
            model.shock_peak_limit_dbspl,
        ));
        findings.push(evaluate_latency_finding(
            booth_id,
            telemetry,
            model.max_relay_latency_ms,
        ));
        findings.push(evaluate_crosstalk_finding(
            booth_id,
            telemetry,
            model.min_crosstalk_db,
        ));
        findings.push(evaluate_shift_finding(
            booth_id,
            telemetry,
            model.shift_limit_secs,
        ));
    }
    Ok(findings)
}

pub fn compute_checksum_fnv1a_64(
    model: &InterpComplianceModel,
) -> Result<u64, InterpComplianceError> {
    let mut canonical = model.clone();
    canonical.checksum_fnv1a_64 = 0;
    let payload = serde_json::to_vec(&canonical)
        .map_err(|err| InterpComplianceError::CodecFailed(err.to_string()))?;
    Ok(fnv1a_64(&payload))
}

pub fn recompute_checksum(model: &mut InterpComplianceModel) -> Result<u64, InterpComplianceError> {
    let checksum = compute_checksum_fnv1a_64(model)?;
    model.checksum_fnv1a_64 = checksum;
    Ok(checksum)
}

pub fn verify_checksum(model: &InterpComplianceModel) -> Result<(), InterpComplianceError> {
    let actual = compute_checksum_fnv1a_64(model)?;
    if actual != model.checksum_fnv1a_64 {
        return Err(InterpComplianceError::ChecksumMismatch {
            expected: model.checksum_fnv1a_64,
            actual,
        });
    }
    Ok(())
}

pub fn export_extra_field_json(
    model: &InterpComplianceModel,
) -> Result<String, InterpComplianceError> {
    let mut signed = model.clone();
    recompute_checksum(&mut signed)?;
    serde_json::to_string(&signed)
        .map_err(|err| InterpComplianceError::CodecFailed(err.to_string()))
}

pub fn import_extra_field_json(
    payload: &str,
) -> Result<InterpComplianceModel, InterpComplianceError> {
    let model: InterpComplianceModel = serde_json::from_str(payload)
        .map_err(|err| InterpComplianceError::CodecFailed(err.to_string()))?;
    verify_checksum(&model)?;
    Ok(model)
}
