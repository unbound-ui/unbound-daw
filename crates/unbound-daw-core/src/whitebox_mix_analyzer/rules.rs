use crate::whitebox_mix_analyzer::model::{
    AcousticFeatureSnapshot, DiagnosticCategory, DiagnosticEvidence, DiagnosticFinding,
    DiagnosticSeverity, MixAdvisorRuleThresholds, ProposedParameterDelta,
};
use std::collections::BTreeMap;

pub const RULE_SPECTRAL_TILT_BRIGHT: &str = "WB-SPEC-BRIGHT-001";
pub const RULE_SPECTRAL_TILT_DARK: &str = "WB-SPEC-DARK-002";
pub const RULE_LOW_END_MONO: &str = "WB-LOWEND-MONO-003";
pub const RULE_FREQUENCY_MASKING: &str = "WB-MASKING-004";
pub const RULE_DYNAMIC_RANGE: &str = "WB-DYN-CREST-005";
pub const RULE_SIBILANCE_CONTROL: &str = "WB-SIB-006";
pub const RULE_RESONANCE_PEAK: &str = "WB-RESO-007";
pub const RULE_HEADROOM_SAFETY: &str = "WB-HEADROOM-008";

fn param_key(track_id: &str, slot: &str, param_id: &str) -> String {
    format!("{track_id}:{slot}:{param_id}")
}

fn current_param(
    current_params: &BTreeMap<String, f32>,
    track_id: &str,
    slot: &str,
    param_id: &str,
    fallback: f32,
) -> f32 {
    let key = param_key(track_id, slot, param_id);
    current_params
        .get(&key)
        .copied()
        .filter(|v| v.is_finite())
        .unwrap_or(fallback)
}

fn compute_confidence_bps(abs_deviation: f32, scale: f32) -> u16 {
    if !abs_deviation.is_finite() || !scale.is_finite() || scale <= 0.0 {
        return 0;
    }
    let normalized = (abs_deviation / scale).clamp(0.0, 1.0);
    let raw = 5000.0 + normalized * 5000.0;
    raw.round().clamp(0.0, 10000.0) as u16
}

fn severity_weight(severity: DiagnosticSeverity) -> u32 {
    match severity {
        DiagnosticSeverity::Info => 100,
        DiagnosticSeverity::Notice => 300,
        DiagnosticSeverity::Warning => 600,
        DiagnosticSeverity::Critical => 900,
    }
}

fn compute_priority_score(severity: DiagnosticSeverity, confidence_bps: u16, bonus: u32) -> u32 {
    severity_weight(severity)
        .saturating_mul(100)
        .saturating_add(u32::from(confidence_bps))
        .saturating_add(bonus)
}

fn make_delta(
    track_id: &str,
    slot: &str,
    param_id: &str,
    current_value: f32,
    raw_suggested: f32,
    min_value: f32,
    max_value: f32,
    unit: &str,
) -> ProposedParameterDelta {
    let clamped_current = current_value.clamp(min_value, max_value);
    let clamped_suggested = raw_suggested.clamp(min_value, max_value);
    ProposedParameterDelta {
        target_track_id: track_id.to_owned(),
        processor_slot: slot.to_owned(),
        param_id: param_id.to_owned(),
        current_value: clamped_current,
        suggested_value: clamped_suggested,
        min_value,
        max_value,
        unit: unit.to_owned(),
    }
}

fn evaluate_spectral_balance(
    snapshot: &AcousticFeatureSnapshot,
    thresholds: &MixAdvisorRuleThresholds,
    current_params: &BTreeMap<String, f32>,
    out: &mut Vec<DiagnosticFinding>,
) {
    let tilt = snapshot.spectral_tilt_db_per_oct;
    if tilt > thresholds.tilt_high_db_per_oct {
        let deviation = tilt - thresholds.tilt_high_db_per_oct;
        let severity = if deviation >= 2.5 {
            DiagnosticSeverity::Warning
        } else {
            DiagnosticSeverity::Notice
        };
        let confidence_bps = compute_confidence_bps(deviation, 4.0);
        let cur = current_param(
            current_params,
            &snapshot.track_id,
            "eq_main",
            "high_shelf_db",
            0.0,
        );
        let cut = -(deviation * 0.65).clamp(0.5, 4.5);
        out.push(DiagnosticFinding {
            finding_id: format!("{}:{}", snapshot.track_id, RULE_SPECTRAL_TILT_BRIGHT),
            track_id: snapshot.track_id.clone(),
            category: DiagnosticCategory::SpectralBalance,
            severity,
            confidence_bps,
            priority_score: compute_priority_score(severity, confidence_bps, 200),
            title_key: "rule.tilt_bright.title".to_owned(),
            rationale_key: "rule.tilt_bright.rationale".to_owned(),
            evidence: vec![DiagnosticEvidence {
                rule_id: RULE_SPECTRAL_TILT_BRIGHT.to_owned(),
                metric_key: "spectral_tilt_db_per_oct".to_owned(),
                measured_value: tilt,
                target_low: thresholds.tilt_low_db_per_oct,
                target_high: thresholds.tilt_high_db_per_oct,
                deviation,
                unit: "dB/oct".to_owned(),
                explanation_key: "rule.tilt_bright.evidence".to_owned(),
            }],
            proposed_deltas: vec![make_delta(
                &snapshot.track_id,
                "eq_main",
                "high_shelf_db",
                cur,
                cur + cut,
                -12.0,
                12.0,
                "dB",
            )],
            suppressed_by: None,
        });
    } else if tilt < thresholds.tilt_low_db_per_oct {
        let deviation = thresholds.tilt_low_db_per_oct - tilt;
        let severity = if deviation >= 2.5 {
            DiagnosticSeverity::Warning
        } else {
            DiagnosticSeverity::Notice
        };
        let confidence_bps = compute_confidence_bps(deviation, 4.0);
        let cur = current_param(
            current_params,
            &snapshot.track_id,
            "eq_main",
            "high_shelf_db",
            0.0,
        );
        let boost = (deviation * 0.6).clamp(0.5, 4.0);
        out.push(DiagnosticFinding {
            finding_id: format!("{}:{}", snapshot.track_id, RULE_SPECTRAL_TILT_DARK),
            track_id: snapshot.track_id.clone(),
            category: DiagnosticCategory::SpectralBalance,
            severity,
            confidence_bps,
            priority_score: compute_priority_score(severity, confidence_bps, 150),
            title_key: "rule.tilt_dark.title".to_owned(),
            rationale_key: "rule.tilt_dark.rationale".to_owned(),
            evidence: vec![DiagnosticEvidence {
                rule_id: RULE_SPECTRAL_TILT_DARK.to_owned(),
                metric_key: "spectral_tilt_db_per_oct".to_owned(),
                measured_value: tilt,
                target_low: thresholds.tilt_low_db_per_oct,
                target_high: thresholds.tilt_high_db_per_oct,
                deviation: -deviation,
                unit: "dB/oct".to_owned(),
                explanation_key: "rule.tilt_dark.evidence".to_owned(),
            }],
            proposed_deltas: vec![make_delta(
                &snapshot.track_id,
                "eq_main",
                "high_shelf_db",
                cur,
                cur + boost,
                -12.0,
                12.0,
                "dB",
            )],
            suppressed_by: None,
        });
    }
}

fn evaluate_low_end_mono(
    snapshot: &AcousticFeatureSnapshot,
    thresholds: &MixAdvisorRuleThresholds,
    current_params: &BTreeMap<String, f32>,
    out: &mut Vec<DiagnosticFinding>,
) {
    let corr = snapshot.low_band_correlation;
    if corr < thresholds.low_corr_warn_threshold {
        let deviation = thresholds.low_corr_warn_threshold - corr;
        let severity = if corr < 0.0 {
            DiagnosticSeverity::Critical
        } else {
            DiagnosticSeverity::Warning
        };
        let confidence_bps = compute_confidence_bps(deviation, 1.0);
        let cur = current_param(
            current_params,
            &snapshot.track_id,
            "stereo_imager",
            "low_width_percent",
            100.0,
        );
        out.push(DiagnosticFinding {
            finding_id: format!("{}:{}", snapshot.track_id, RULE_LOW_END_MONO),
            track_id: snapshot.track_id.clone(),
            category: DiagnosticCategory::LowEndMono,
            severity,
            confidence_bps,
            priority_score: compute_priority_score(severity, confidence_bps, 400),
            title_key: "rule.low_end_mono.title".to_owned(),
            rationale_key: "rule.low_end_mono.rationale".to_owned(),
            evidence: vec![DiagnosticEvidence {
                rule_id: RULE_LOW_END_MONO.to_owned(),
                metric_key: "low_band_correlation".to_owned(),
                measured_value: corr,
                target_low: thresholds.low_corr_warn_threshold,
                target_high: 1.0,
                deviation: -deviation,
                unit: "corr".to_owned(),
                explanation_key: "rule.low_end_mono.evidence".to_owned(),
            }],
            proposed_deltas: vec![make_delta(
                &snapshot.track_id,
                "stereo_imager",
                "low_width_percent",
                cur,
                0.0,
                0.0,
                100.0,
                "%",
            )],
            suppressed_by: None,
        });
    }
}

fn evaluate_masking(
    snapshot: &AcousticFeatureSnapshot,
    thresholds: &MixAdvisorRuleThresholds,
    current_params: &BTreeMap<String, f32>,
    out: &mut Vec<DiagnosticFinding>,
) {
    let masking = snapshot.masking_index;
    if masking > thresholds.masking_warn_threshold {
        let deviation = masking - thresholds.masking_warn_threshold;
        let severity = if masking >= 0.80 {
            DiagnosticSeverity::Warning
        } else {
            DiagnosticSeverity::Notice
        };
        let confidence_bps = compute_confidence_bps(deviation, 0.45);
        let cur = current_param(
            current_params,
            &snapshot.track_id,
            "eq_main",
            "low_mid_dip_db",
            0.0,
        );
        let dip = -(deviation * 6.0).clamp(1.0, 4.5);
        out.push(DiagnosticFinding {
            finding_id: format!("{}:{}", snapshot.track_id, RULE_FREQUENCY_MASKING),
            track_id: snapshot.track_id.clone(),
            category: DiagnosticCategory::FrequencyMasking,
            severity,
            confidence_bps,
            priority_score: compute_priority_score(severity, confidence_bps, 300),
            title_key: "rule.masking.title".to_owned(),
            rationale_key: "rule.masking.rationale".to_owned(),
            evidence: vec![DiagnosticEvidence {
                rule_id: RULE_FREQUENCY_MASKING.to_owned(),
                metric_key: "masking_index".to_owned(),
                measured_value: masking,
                target_low: 0.0,
                target_high: thresholds.masking_warn_threshold,
                deviation,
                unit: "ratio".to_owned(),
                explanation_key: "rule.masking.evidence".to_owned(),
            }],
            proposed_deltas: vec![make_delta(
                &snapshot.track_id,
                "eq_main",
                "low_mid_dip_db",
                cur,
                cur + dip,
                -12.0,
                0.0,
                "dB",
            )],
            suppressed_by: None,
        });
    }
}

fn evaluate_dynamic_range(
    snapshot: &AcousticFeatureSnapshot,
    thresholds: &MixAdvisorRuleThresholds,
    current_params: &BTreeMap<String, f32>,
    out: &mut Vec<DiagnosticFinding>,
) {
    let crest = snapshot.crest_factor_db;
    if crest < thresholds.crest_min_db {
        let deviation = thresholds.crest_min_db - crest;
        let severity = if deviation >= 3.0 {
            DiagnosticSeverity::Warning
        } else {
            DiagnosticSeverity::Notice
        };
        let confidence_bps = compute_confidence_bps(deviation, 5.0);
        let cur = current_param(
            current_params,
            &snapshot.track_id,
            "comp_main",
            "ratio",
            4.0,
        );
        let next_ratio = (cur - deviation * 0.4).max(1.5);
        out.push(DiagnosticFinding {
            finding_id: format!("{}:{}", snapshot.track_id, RULE_DYNAMIC_RANGE),
            track_id: snapshot.track_id.clone(),
            category: DiagnosticCategory::DynamicRange,
            severity,
            confidence_bps,
            priority_score: compute_priority_score(severity, confidence_bps, 250),
            title_key: "rule.dynamic_range.title".to_owned(),
            rationale_key: "rule.dynamic_range.rationale".to_owned(),
            evidence: vec![DiagnosticEvidence {
                rule_id: RULE_DYNAMIC_RANGE.to_owned(),
                metric_key: "crest_factor_db".to_owned(),
                measured_value: crest,
                target_low: thresholds.crest_min_db,
                target_high: 24.0,
                deviation: -deviation,
                unit: "dB".to_owned(),
                explanation_key: "rule.dynamic_range.evidence".to_owned(),
            }],
            proposed_deltas: vec![make_delta(
                &snapshot.track_id,
                "comp_main",
                "ratio",
                cur,
                next_ratio,
                1.0,
                20.0,
                ":1",
            )],
            suppressed_by: None,
        });
    }
}

fn evaluate_sibilance(
    snapshot: &AcousticFeatureSnapshot,
    thresholds: &MixAdvisorRuleThresholds,
    current_params: &BTreeMap<String, f32>,
    out: &mut Vec<DiagnosticFinding>,
) {
    let sib = snapshot.sibilance_ratio_db;
    if sib > thresholds.sibilance_warn_db {
        let deviation = sib - thresholds.sibilance_warn_db;
        let severity = if deviation >= 4.0 {
            DiagnosticSeverity::Warning
        } else {
            DiagnosticSeverity::Notice
        };
        let confidence_bps = compute_confidence_bps(deviation, 6.0);
        let cur = current_param(
            current_params,
            &snapshot.track_id,
            "deesser",
            "reduction_db",
            0.0,
        );
        let target_reduction = (cur + deviation * 0.75).clamp(1.0, 9.0);
        out.push(DiagnosticFinding {
            finding_id: format!("{}:{}", snapshot.track_id, RULE_SIBILANCE_CONTROL),
            track_id: snapshot.track_id.clone(),
            category: DiagnosticCategory::SibilanceControl,
            severity,
            confidence_bps,
            priority_score: compute_priority_score(severity, confidence_bps, 320),
            title_key: "rule.sibilance.title".to_owned(),
            rationale_key: "rule.sibilance.rationale".to_owned(),
            evidence: vec![DiagnosticEvidence {
                rule_id: RULE_SIBILANCE_CONTROL.to_owned(),
                metric_key: "sibilance_ratio_db".to_owned(),
                measured_value: sib,
                target_low: -30.0,
                target_high: thresholds.sibilance_warn_db,
                deviation,
                unit: "dB".to_owned(),
                explanation_key: "rule.sibilance.evidence".to_owned(),
            }],
            proposed_deltas: vec![make_delta(
                &snapshot.track_id,
                "deesser",
                "reduction_db",
                cur,
                target_reduction,
                0.0,
                12.0,
                "dB",
            )],
            suppressed_by: None,
        });
    }
}

fn evaluate_resonance(
    snapshot: &AcousticFeatureSnapshot,
    thresholds: &MixAdvisorRuleThresholds,
    current_params: &BTreeMap<String, f32>,
    out: &mut Vec<DiagnosticFinding>,
) {
    let prom = snapshot.max_resonance_prominence_db;
    if prom > thresholds.resonance_warn_db {
        let deviation = prom - thresholds.resonance_warn_db;
        let severity = if deviation >= 4.0 {
            DiagnosticSeverity::Warning
        } else {
            DiagnosticSeverity::Notice
        };
        let confidence_bps = compute_confidence_bps(deviation, 6.0);
        let cur_gain = current_param(
            current_params,
            &snapshot.track_id,
            "eq_notch",
            "gain_db",
            0.0,
        );
        let notch_cut = -(deviation * 0.7).clamp(1.5, 6.0);
        out.push(DiagnosticFinding {
            finding_id: format!("{}:{}", snapshot.track_id, RULE_RESONANCE_PEAK),
            track_id: snapshot.track_id.clone(),
            category: DiagnosticCategory::ResonancePeak,
            severity,
            confidence_bps,
            priority_score: compute_priority_score(severity, confidence_bps, 280),
            title_key: "rule.resonance.title".to_owned(),
            rationale_key: "rule.resonance.rationale".to_owned(),
            evidence: vec![DiagnosticEvidence {
                rule_id: RULE_RESONANCE_PEAK.to_owned(),
                metric_key: "max_resonance_prominence_db".to_owned(),
                measured_value: prom,
                target_low: 0.0,
                target_high: thresholds.resonance_warn_db,
                deviation,
                unit: "dB".to_owned(),
                explanation_key: "rule.resonance.evidence".to_owned(),
            }],
            proposed_deltas: vec![
                make_delta(
                    &snapshot.track_id,
                    "eq_notch",
                    "freq_hz",
                    snapshot.resonance_freq_hz,
                    snapshot.resonance_freq_hz,
                    20.0,
                    20000.0,
                    "Hz",
                ),
                make_delta(
                    &snapshot.track_id,
                    "eq_notch",
                    "gain_db",
                    cur_gain,
                    cur_gain + notch_cut,
                    -18.0,
                    0.0,
                    "dB",
                ),
            ],
            suppressed_by: None,
        });
    }
}

fn evaluate_headroom(
    snapshot: &AcousticFeatureSnapshot,
    thresholds: &MixAdvisorRuleThresholds,
    current_params: &BTreeMap<String, f32>,
    out: &mut Vec<DiagnosticFinding>,
) {
    let peak = snapshot.true_peak_dbfs;
    if peak > thresholds.true_peak_ceiling_dbfs {
        let deviation = peak - thresholds.true_peak_ceiling_dbfs;
        let severity = if peak >= 0.0 {
            DiagnosticSeverity::Critical
        } else {
            DiagnosticSeverity::Warning
        };
        let confidence_bps = compute_confidence_bps(deviation, 2.0);
        let cur_trim = current_param(current_params, &snapshot.track_id, "output", "trim_db", 0.0);
        let target_trim = cur_trim - deviation - 0.5;
        out.push(DiagnosticFinding {
            finding_id: format!("{}:{}", snapshot.track_id, RULE_HEADROOM_SAFETY),
            track_id: snapshot.track_id.clone(),
            category: DiagnosticCategory::HeadroomSafety,
            severity,
            confidence_bps,
            priority_score: compute_priority_score(severity, confidence_bps, 500),
            title_key: "rule.headroom.title".to_owned(),
            rationale_key: "rule.headroom.rationale".to_owned(),
            evidence: vec![DiagnosticEvidence {
                rule_id: RULE_HEADROOM_SAFETY.to_owned(),
                metric_key: "true_peak_dbfs".to_owned(),
                measured_value: peak,
                target_low: -60.0,
                target_high: thresholds.true_peak_ceiling_dbfs,
                deviation,
                unit: "dBTP".to_owned(),
                explanation_key: "rule.headroom.evidence".to_owned(),
            }],
            proposed_deltas: vec![make_delta(
                &snapshot.track_id,
                "output",
                "trim_db",
                cur_trim,
                target_trim,
                -24.0,
                12.0,
                "dB",
            )],
            suppressed_by: None,
        });
    }
}

pub fn evaluate_track_rules(
    snapshot: &AcousticFeatureSnapshot,
    thresholds: &MixAdvisorRuleThresholds,
    current_params: &BTreeMap<String, f32>,
) -> Vec<DiagnosticFinding> {
    let mut findings = Vec::new();
    evaluate_headroom(snapshot, thresholds, current_params, &mut findings);
    evaluate_low_end_mono(snapshot, thresholds, current_params, &mut findings);
    evaluate_sibilance(snapshot, thresholds, current_params, &mut findings);
    evaluate_masking(snapshot, thresholds, current_params, &mut findings);
    evaluate_resonance(snapshot, thresholds, current_params, &mut findings);
    evaluate_dynamic_range(snapshot, thresholds, current_params, &mut findings);
    evaluate_spectral_balance(snapshot, thresholds, current_params, &mut findings);
    findings
}
