use super::classifier::classify_prpd_features;
use super::{
    InspectionActionKind, MaintenanceLedgerEntry, PdComplianceError, PdComplianceTemplate,
    PdSeverityLevel, PrpdFeatureVector,
};

pub fn validate_template(template: &PdComplianceTemplate) -> Result<(), PdComplianceError> {
    let all_finite = template.attention_pc.is_finite()
        && template.abnormal_pc.is_finite()
        && template.critical_pc.is_finite()
        && template.attention_pps.is_finite()
        && template.critical_pps.is_finite();
    if !all_finite {
        return Err(PdComplianceError::NonFiniteFeature);
    }
    let valid_charge_order = template.attention_pc > 0.0
        && template.attention_pc < template.abnormal_pc
        && template.abnormal_pc < template.critical_pc;
    let valid_rate_order =
        template.attention_pps > 0.0 && template.attention_pps < template.critical_pps;
    if !valid_charge_order || !valid_rate_order {
        return Err(PdComplianceError::InvalidThresholdOrder);
    }
    Ok(())
}

fn escalate_once(level: PdSeverityLevel) -> PdSeverityLevel {
    match level {
        PdSeverityLevel::Normal => PdSeverityLevel::Attention,
        PdSeverityLevel::Attention => PdSeverityLevel::Abnormal,
        PdSeverityLevel::Abnormal | PdSeverityLevel::Critical => PdSeverityLevel::Critical,
    }
}

pub fn evaluate_severity(
    template: &PdComplianceTemplate,
    peak_pc: f32,
    rate_pps: f32,
    trend_pc_per_day: f32,
) -> Result<(PdSeverityLevel, InspectionActionKind), PdComplianceError> {
    validate_template(template)?;
    if !peak_pc.is_finite()
        || !rate_pps.is_finite()
        || !trend_pc_per_day.is_finite()
        || peak_pc < 0.0
        || rate_pps < 0.0
    {
        return Err(PdComplianceError::NonFiniteFeature);
    }

    let mut severity = if peak_pc >= template.critical_pc {
        PdSeverityLevel::Critical
    } else if peak_pc >= template.abnormal_pc {
        PdSeverityLevel::Abnormal
    } else if peak_pc >= template.attention_pc {
        PdSeverityLevel::Attention
    } else {
        PdSeverityLevel::Normal
    };

    if rate_pps >= template.critical_pps {
        severity = match severity {
            PdSeverityLevel::Normal | PdSeverityLevel::Attention => PdSeverityLevel::Abnormal,
            PdSeverityLevel::Abnormal | PdSeverityLevel::Critical => PdSeverityLevel::Critical,
        };
    } else if rate_pps >= template.attention_pps && severity == PdSeverityLevel::Normal {
        severity = PdSeverityLevel::Attention;
    }

    if trend_pc_per_day >= template.critical_pc * 0.25 {
        severity = escalate_once(severity);
    } else if trend_pc_per_day >= template.attention_pc * 0.20
        && severity == PdSeverityLevel::Normal
    {
        severity = PdSeverityLevel::Attention;
    }

    let action = match severity {
        PdSeverityLevel::Normal => InspectionActionKind::RoutineMonitoring,
        PdSeverityLevel::Attention => {
            if trend_pc_per_day >= template.attention_pc * 0.15
                || rate_pps >= template.attention_pps
            {
                InspectionActionKind::JointMultiMethodVerify
            } else {
                InspectionActionKind::ShortenCycleRetest
            }
        }
        PdSeverityLevel::Abnormal => {
            if trend_pc_per_day >= template.abnormal_pc * 0.15 {
                InspectionActionKind::PlannedOutageMaintenance
            } else {
                InspectionActionKind::JointMultiMethodVerify
            }
        }
        PdSeverityLevel::Critical => InspectionActionKind::EmergencyShutdown,
    };

    Ok((severity, action))
}

fn due_days_for(severity: PdSeverityLevel, action: InspectionActionKind) -> u16 {
    match (severity, action) {
        (PdSeverityLevel::Normal, _) => 90,
        (PdSeverityLevel::Attention, InspectionActionKind::ShortenCycleRetest) => 30,
        (PdSeverityLevel::Attention, _) => 14,
        (PdSeverityLevel::Abnormal, InspectionActionKind::PlannedOutageMaintenance) => 3,
        (PdSeverityLevel::Abnormal, _) => 7,
        (PdSeverityLevel::Critical, _) => 1,
    }
}

pub fn build_ledger_entry(
    entry_id: u64,
    equipment_label_zh: &str,
    bay_code_zh: &str,
    template: &PdComplianceTemplate,
    features: &PrpdFeatureVector,
    trend_pc_per_day: f32,
) -> Result<MaintenanceLedgerEntry, PdComplianceError> {
    let classification = classify_prpd_features(features)?;
    let (severity, action) = evaluate_severity(
        template,
        features.peak_apparent_charge_pc,
        features.repetition_rate_pps,
        trend_pc_per_day,
    )?;
    let due_within_days = due_days_for(severity, action);
    let max_delta_pc_per_day = trend_pc_per_day.max(0.0);

    let conclusion_zh = format!(
        "设备「{}」（间隔{}）依据「{}」评估为{}状态，识别缺陷类型为{}，峰值视在放电量{:.1}皮库，日增长率{:.1}皮库每日，建议{}，请在{}日内完成闭环处置。",
        equipment_label_zh,
        bay_code_zh,
        template.name_zh,
        severity.label_zh(),
        classification.predicted_defect.label_zh(),
        features.peak_apparent_charge_pc,
        max_delta_pc_per_day,
        action.label_zh(),
        due_within_days,
    );

    Ok(MaintenanceLedgerEntry {
        entry_id,
        equipment_label_zh: equipment_label_zh.to_owned(),
        bay_code_zh: bay_code_zh.to_owned(),
        severity,
        action,
        defect_class: classification.predicted_defect,
        peak_charge_pc: features.peak_apparent_charge_pc,
        max_delta_pc_per_day,
        due_within_days,
        conclusion_zh,
    })
}
