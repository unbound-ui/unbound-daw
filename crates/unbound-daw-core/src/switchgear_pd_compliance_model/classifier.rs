use super::{ComplianceDefectClass, PdClassificationResult, PdComplianceError, PrpdFeatureVector};

struct DefectPrototype {
    class: ComplianceDefectClass,
    pos_phase_deg: f64,
    neg_phase_deg: f64,
    phase_sigma_deg: f64,
    ratio_center: f64,
    ratio_sigma: f64,
    spread_deg: f64,
    spread_sigma_deg: f64,
    skewness: f64,
    skew_sigma: f64,
    kurtosis: f64,
    kurt_sigma: f64,
    log_rate_center: f64,
    log_rate_sigma: f64,
    log_charge_center: f64,
    log_charge_sigma: f64,
}

const DEFECT_PROTOTYPES: [DefectPrototype; 5] = [
    DefectPrototype {
        class: ComplianceDefectClass::InternalVoid,
        pos_phase_deg: 45.0,
        neg_phase_deg: 225.0,
        phase_sigma_deg: 28.0,
        ratio_center: 1.0,
        ratio_sigma: 0.30,
        spread_deg: 48.0,
        spread_sigma_deg: 18.0,
        skewness: 0.20,
        skew_sigma: 0.55,
        kurtosis: 3.0,
        kurt_sigma: 1.1,
        log_rate_center: 4.4,
        log_rate_sigma: 1.3,
        log_charge_center: 5.0,
        log_charge_sigma: 1.4,
    },
    DefectPrototype {
        class: ComplianceDefectClass::SurfaceCreeping,
        pos_phase_deg: 60.0,
        neg_phase_deg: 240.0,
        phase_sigma_deg: 32.0,
        ratio_center: 1.45,
        ratio_sigma: 0.45,
        spread_deg: 86.0,
        spread_sigma_deg: 22.0,
        skewness: 1.30,
        skew_sigma: 0.60,
        kurtosis: 4.8,
        kurt_sigma: 1.5,
        log_rate_center: 4.7,
        log_rate_sigma: 1.3,
        log_charge_center: 5.4,
        log_charge_sigma: 1.4,
    },
    DefectPrototype {
        class: ComplianceDefectClass::CoronaTip,
        pos_phase_deg: 90.0,
        neg_phase_deg: 270.0,
        phase_sigma_deg: 24.0,
        ratio_center: 0.15,
        ratio_sigma: 0.22,
        spread_deg: 18.0,
        spread_sigma_deg: 12.0,
        skewness: -0.10,
        skew_sigma: 0.55,
        kurtosis: 5.5,
        kurt_sigma: 1.8,
        log_rate_center: 5.6,
        log_rate_sigma: 1.2,
        log_charge_center: 4.1,
        log_charge_sigma: 1.4,
    },
    DefectPrototype {
        class: ComplianceDefectClass::FloatingPotential,
        pos_phase_deg: 80.0,
        neg_phase_deg: 260.0,
        phase_sigma_deg: 24.0,
        ratio_center: 1.0,
        ratio_sigma: 0.25,
        spread_deg: 12.0,
        spread_sigma_deg: 10.0,
        skewness: -0.20,
        skew_sigma: 0.55,
        kurtosis: 7.5,
        kurt_sigma: 2.0,
        log_rate_center: 3.9,
        log_rate_sigma: 1.2,
        log_charge_center: 6.5,
        log_charge_sigma: 1.3,
    },
    DefectPrototype {
        class: ComplianceDefectClass::FreeMetallicParticle,
        pos_phase_deg: 105.0,
        neg_phase_deg: 285.0,
        phase_sigma_deg: 95.0,
        ratio_center: 1.0,
        ratio_sigma: 0.35,
        spread_deg: 145.0,
        spread_sigma_deg: 28.0,
        skewness: 2.20,
        skew_sigma: 0.75,
        kurtosis: 2.1,
        kurt_sigma: 1.0,
        log_rate_center: 3.1,
        log_rate_sigma: 1.4,
        log_charge_center: 4.6,
        log_charge_sigma: 1.5,
    },
];

fn normalize_deg(deg: f64) -> f64 {
    deg.rem_euclid(360.0)
}

fn circular_distance_deg(a: f64, b: f64) -> f64 {
    let diff = (normalize_deg(a) - normalize_deg(b)).abs();
    if diff > 180.0 { 360.0 - diff } else { diff }
}

pub fn validate_features(features: &PrpdFeatureVector) -> Result<(), PdComplianceError> {
    let all_finite = features.positive_peak_phase_deg.is_finite()
        && features.negative_peak_phase_deg.is_finite()
        && features.positive_negative_ratio.is_finite()
        && features.phase_cluster_spread_deg.is_finite()
        && features.charge_skewness.is_finite()
        && features.charge_kurtosis.is_finite()
        && features.repetition_rate_pps.is_finite()
        && features.peak_apparent_charge_pc.is_finite();
    if !all_finite {
        return Err(PdComplianceError::NonFiniteFeature);
    }
    if features.positive_negative_ratio < 0.0
        || features.phase_cluster_spread_deg < 0.0
        || features.repetition_rate_pps < 0.0
        || features.peak_apparent_charge_pc < 0.0
    {
        return Err(PdComplianceError::NonFiniteFeature);
    }
    Ok(())
}

pub fn classify_prpd_features(
    features: &PrpdFeatureVector,
) -> Result<PdClassificationResult, PdComplianceError> {
    validate_features(features)?;

    let pos_phase = f64::from(features.positive_peak_phase_deg);
    let neg_phase = f64::from(features.negative_peak_phase_deg);
    let ratio = f64::from(features.positive_negative_ratio);
    let spread = f64::from(features.phase_cluster_spread_deg);
    let skew = f64::from(features.charge_skewness);
    let kurt = f64::from(features.charge_kurtosis);
    let log_rate = (f64::from(features.repetition_rate_pps) + 1.0).ln();
    let log_charge = (f64::from(features.peak_apparent_charge_pc) + 1.0).ln();

    let mut log_weights = [0.0f64; 5];
    let mut max_log_weight = f64::NEG_INFINITY;

    for (idx, proto) in DEFECT_PROTOTYPES.iter().enumerate() {
        let d_pos = circular_distance_deg(pos_phase, proto.pos_phase_deg) / proto.phase_sigma_deg;
        let d_neg = circular_distance_deg(neg_phase, proto.neg_phase_deg) / proto.phase_sigma_deg;
        let effective_ratio =
            if matches!(proto.class, ComplianceDefectClass::CoronaTip) && ratio > 1.0 {
                1.0 / ratio
            } else {
                ratio
            };
        let d_ratio = (effective_ratio - proto.ratio_center) / proto.ratio_sigma;
        let d_spread = (spread - proto.spread_deg) / proto.spread_sigma_deg;
        let d_skew = (skew - proto.skewness) / proto.skew_sigma;
        let d_kurt = (kurt - proto.kurtosis) / proto.kurt_sigma;
        let d_rate = (log_rate - proto.log_rate_center) / proto.log_rate_sigma;
        let d_charge = (log_charge - proto.log_charge_center) / proto.log_charge_sigma;

        let sq_dist = 0.8 * (d_pos * d_pos + d_neg * d_neg)
            + 1.6 * d_ratio * d_ratio
            + 1.8 * d_spread * d_spread
            + 1.2 * d_skew * d_skew
            + 1.2 * d_kurt * d_kurt
            + 0.6 * d_rate * d_rate
            + 0.7 * d_charge * d_charge;

        let lw = -0.35 * sq_dist;
        log_weights[idx] = lw;
        if lw > max_log_weight {
            max_log_weight = lw;
        }
    }

    let mut exp_weights = [0.0f64; 5];
    let mut sum_exp = 0.0f64;
    for idx in 0..5 {
        let val = (log_weights[idx] - max_log_weight).exp();
        exp_weights[idx] = val;
        sum_exp += val;
    }

    let mut defect_scores = [0.2f32; 5];
    if sum_exp > 0.0 && sum_exp.is_finite() {
        for idx in 0..5 {
            defect_scores[idx] = (exp_weights[idx] / sum_exp) as f32;
        }
    }

    let mut best_idx = 0usize;
    let mut best_score = defect_scores[0];
    for (idx, &score) in defect_scores.iter().enumerate().skip(1) {
        if score > best_score {
            best_score = score;
            best_idx = idx;
        }
    }

    let predicted_defect = DEFECT_PROTOTYPES[best_idx].class;
    let confidence_pct = (best_score * 100.0).clamp(0.0, 100.0);
    let summary_zh = format!(
        "相位分辨局放图谱特征判定为{}，综合置信度{:.1}%，正半周峰值相位{:.1}度，负半周峰值相位{:.1}度",
        predicted_defect.label_zh(),
        confidence_pct,
        normalize_deg(pos_phase),
        normalize_deg(neg_phase),
    );

    Ok(PdClassificationResult {
        predicted_defect,
        confidence_pct,
        defect_scores,
        summary_zh,
    })
}
