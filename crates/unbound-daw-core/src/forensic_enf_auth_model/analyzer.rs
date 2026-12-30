use std::collections::BTreeMap;
use std::f64::consts::{PI, TAU};

use super::types::{
    EnfDetectionThresholds, FORENSIC_ENF_SCHEMA_VERSION, ForensicAuthVerdict, ForensicEnfAuthError,
    ForensicEnfAuthPlan, ForensicEnfAuthReport, GridTimeMatchResult, MAX_ENF_FRAMES,
    MAX_GRID_REF_FRAMES, PowerGridNominalStandard, TamperAnomalyFinding, TamperAnomalyKind,
};

const MIN_ENF_FRAMES: usize = 8;

pub fn nominal_frequency_hz(standard: PowerGridNominalStandard) -> f64 {
    match standard {
        PowerGridNominalStandard::Grid50Hz => 50.0,
        PowerGridNominalStandard::Grid60Hz => 60.0,
    }
}

pub fn default_enf_detection_thresholds() -> EnfDetectionThresholds {
    EnfDetectionThresholds {
        min_ncc_match: 0.75,
        min_mean_enf_snr_db: 6.0,
        max_freq_step_mhz: 25.0,
        max_phase_jump_rad: 0.45,
        max_noise_floor_jump_db: 6.0,
        max_dc_shift_linear: 0.02,
    }
}

fn is_positive_finite(value: f64) -> bool {
    value.is_finite() && value > 0.0
}

fn index_to_u32(idx: usize) -> u32 {
    u32::try_from(idx).unwrap_or(u32::MAX)
}

pub fn validate_enf_auth_plan(plan: &ForensicEnfAuthPlan) -> Result<(), ForensicEnfAuthError> {
    if plan.schema_version != FORENSIC_ENF_SCHEMA_VERSION {
        return Err(ForensicEnfAuthError::UnsupportedSchemaVersion {
            expected: FORENSIC_ENF_SCHEMA_VERSION,
            actual: plan.schema_version,
        });
    }

    let enf_len = plan.extracted_enf.len();
    if !(MIN_ENF_FRAMES..=MAX_ENF_FRAMES).contains(&enf_len) {
        return Err(ForensicEnfAuthError::InvalidEnfLength);
    }

    let ref_len = plan.reference_grid_hz.len();
    if ref_len > MAX_GRID_REF_FRAMES || (ref_len > 0 && ref_len < enf_len) {
        return Err(ForensicEnfAuthError::InvalidReferenceGridLength);
    }

    let t = &plan.thresholds;
    if !is_positive_finite(plan.frame_hop_sec)
        || !is_positive_finite(t.min_ncc_match)
        || t.min_ncc_match > 1.0
        || !is_positive_finite(t.min_mean_enf_snr_db)
        || !is_positive_finite(t.max_freq_step_mhz)
        || !is_positive_finite(t.max_phase_jump_rad)
        || !is_positive_finite(t.max_noise_floor_jump_db)
        || !is_positive_finite(t.max_dc_shift_linear)
    {
        return Err(ForensicEnfAuthError::InvalidThresholdOrHop);
    }

    for point in &plan.extracted_enf {
        if !point.time_sec.is_finite()
            || !point.freq_hz.is_finite()
            || !point.phase_rad.is_finite()
            || !point.snr_db.is_finite()
            || !point.noise_floor_dbfs.is_finite()
            || !point.dc_offset_linear.is_finite()
        {
            return Err(ForensicEnfAuthError::NonFiniteSample {
                frame_index: point.frame_index,
            });
        }
    }

    for (idx, value) in plan.reference_grid_hz.iter().enumerate() {
        if !value.is_finite() {
            return Err(ForensicEnfAuthError::NonFiniteSample {
                frame_index: index_to_u32(idx),
            });
        }
    }

    Ok(())
}

pub fn match_enf_against_grid_reference(
    extracted_hz: &[f64],
    reference_hz: &[f64],
    ref_start_epoch_s: u64,
    frame_hop_sec: f64,
    min_ncc_match: f64,
) -> Result<GridTimeMatchResult, ForensicEnfAuthError> {
    let ext_len = extracted_hz.len();
    if !(MIN_ENF_FRAMES..=MAX_ENF_FRAMES).contains(&ext_len) {
        return Err(ForensicEnfAuthError::InvalidEnfLength);
    }

    let ref_len = reference_hz.len();
    if ref_len < ext_len || ref_len > MAX_GRID_REF_FRAMES {
        return Err(ForensicEnfAuthError::InvalidReferenceGridLength);
    }

    if !is_positive_finite(frame_hop_sec)
        || !is_positive_finite(min_ncc_match)
        || min_ncc_match > 1.0
    {
        return Err(ForensicEnfAuthError::InvalidThresholdOrHop);
    }

    let mut ext_sum = 0.0_f64;
    for (idx, &val) in extracted_hz.iter().enumerate() {
        if !val.is_finite() {
            return Err(ForensicEnfAuthError::NonFiniteSample {
                frame_index: index_to_u32(idx),
            });
        }
        ext_sum += val;
    }

    for (idx, &val) in reference_hz.iter().enumerate() {
        if !val.is_finite() {
            return Err(ForensicEnfAuthError::NonFiniteSample {
                frame_index: index_to_u32(idx),
            });
        }
    }

    let ext_len_f = ext_len as f64;
    let ext_mean = ext_sum / ext_len_f;
    let mut ext_centered = Vec::with_capacity(ext_len);
    let mut ext_norm_sq = 0.0_f64;
    for &val in extracted_hz {
        let diff = val - ext_mean;
        ext_centered.push(diff);
        ext_norm_sq += diff * diff;
    }
    let ext_norm = ext_norm_sq.sqrt();

    let max_offset = ref_len - ext_len;
    let mut best_offset: usize = 0;
    let mut best_ncc = f64::NEG_INFINITY;
    let mut best_mae_mhz = f64::INFINITY;

    for offset in 0..=max_offset {
        let window = &reference_hz[offset..offset + ext_len];
        let mut win_sum = 0.0_f64;
        for &val in window {
            win_sum += val;
        }
        let win_mean = win_sum / ext_len_f;

        let mut dot = 0.0_f64;
        let mut win_norm_sq = 0.0_f64;
        let mut abs_err_sum = 0.0_f64;

        for (idx, &ref_val) in window.iter().enumerate() {
            let win_diff = ref_val - win_mean;
            dot += ext_centered[idx] * win_diff;
            win_norm_sq += win_diff * win_diff;
            abs_err_sum += (extracted_hz[idx] - ref_val).abs();
        }

        let denom = ext_norm * win_norm_sq.sqrt();
        let ncc = if denom > 1e-18 {
            (dot / denom).clamp(-1.0, 1.0)
        } else {
            0.0
        };
        let mae_mhz = (abs_err_sum / ext_len_f) * 1000.0;

        let is_better =
            ncc > best_ncc + 1e-12 || ((ncc - best_ncc).abs() <= 1e-12 && mae_mhz < best_mae_mhz);
        if is_better {
            best_offset = offset;
            best_ncc = ncc;
            best_mae_mhz = mae_mhz;
        }
    }

    let elapsed_sec = (best_offset as f64 * frame_hop_sec).round().max(0.0) as u64;
    let estimated_start_epoch_s = ref_start_epoch_s.saturating_add(elapsed_sec);
    let correlation_confident = best_ncc >= min_ncc_match;

    Ok(GridTimeMatchResult {
        matched_offset_frames: best_offset,
        estimated_start_epoch_s,
        normalized_cross_corr: best_ncc,
        mean_abs_error_mhz: best_mae_mhz,
        correlation_confident,
    })
}

fn severity_score(measured_delta: f64, threshold: f64) -> u8 {
    let ratio = measured_delta / threshold;
    let score = (50.0 + (ratio - 1.0).max(0.0) * 50.0)
        .clamp(1.0, 100.0)
        .round();
    score as u8
}

fn wrapped_phase_abs_diff(prev_rad: f64, curr_rad: f64) -> f64 {
    let raw = (curr_rad - prev_rad).rem_euclid(TAU);
    if raw > PI {
        (raw - TAU).abs()
    } else {
        raw.abs()
    }
}

pub fn analyze_forensic_enf_authenticity(
    plan: &ForensicEnfAuthPlan,
) -> Result<ForensicEnfAuthReport, ForensicEnfAuthError> {
    validate_enf_auth_plan(plan)?;

    let mut snr_sum = 0.0_f64;
    let mut extracted_hz = Vec::with_capacity(plan.extracted_enf.len());
    for point in &plan.extracted_enf {
        snr_sum += point.snr_db;
        extracted_hz.push(point.freq_hz);
    }
    let mean_enf_snr_db = snr_sum / plan.extracted_enf.len() as f64;

    let grid_match = if plan.reference_grid_hz.is_empty() {
        None
    } else {
        Some(match_enf_against_grid_reference(
            &extracted_hz,
            &plan.reference_grid_hz,
            plan.ref_start_epoch_s,
            plan.frame_hop_sec,
            plan.thresholds.min_ncc_match,
        )?)
    };

    let thresholds = &plan.thresholds;
    let mut anomalies = Vec::new();
    let mut anomaly_counts: BTreeMap<TamperAnomalyKind, usize> = BTreeMap::new();

    for pair in plan.extracted_enf.windows(2) {
        let prev = pair[0];
        let curr = pair[1];

        let freq_step_mhz = (curr.freq_hz - prev.freq_hz).abs() * 1000.0;
        if freq_step_mhz > thresholds.max_freq_step_mhz {
            let kind = TamperAnomalyKind::EnfFrequencyStep;
            *anomaly_counts.entry(kind).or_insert(0) += 1;
            anomalies.push(TamperAnomalyFinding {
                frame_index: curr.frame_index,
                time_sec: curr.time_sec,
                kind,
                measured_delta: freq_step_mhz,
                threshold: thresholds.max_freq_step_mhz,
                severity_score_0_100: severity_score(freq_step_mhz, thresholds.max_freq_step_mhz),
                description_zh: format!(
                    "第 {} 帧检出电网频率突变 {:.2} 毫赫兹，超过阈值 {:.2} 毫赫兹",
                    curr.frame_index, freq_step_mhz, thresholds.max_freq_step_mhz
                ),
            });
        }

        let phase_jump = wrapped_phase_abs_diff(prev.phase_rad, curr.phase_rad);
        if phase_jump > thresholds.max_phase_jump_rad {
            let kind = TamperAnomalyKind::EnfPhaseDiscontinuity;
            *anomaly_counts.entry(kind).or_insert(0) += 1;
            anomalies.push(TamperAnomalyFinding {
                frame_index: curr.frame_index,
                time_sec: curr.time_sec,
                kind,
                measured_delta: phase_jump,
                threshold: thresholds.max_phase_jump_rad,
                severity_score_0_100: severity_score(phase_jump, thresholds.max_phase_jump_rad),
                description_zh: format!(
                    "第 {} 帧检出相位不连续跳变 {:.3} 弧度，超过阈值 {:.3} 弧度",
                    curr.frame_index, phase_jump, thresholds.max_phase_jump_rad
                ),
            });
        }

        let noise_jump_db = (curr.noise_floor_dbfs - prev.noise_floor_dbfs).abs();
        if noise_jump_db > thresholds.max_noise_floor_jump_db {
            let kind = TamperAnomalyKind::NoiseFloorJump;
            *anomaly_counts.entry(kind).or_insert(0) += 1;
            anomalies.push(TamperAnomalyFinding {
                frame_index: curr.frame_index,
                time_sec: curr.time_sec,
                kind,
                measured_delta: noise_jump_db,
                threshold: thresholds.max_noise_floor_jump_db,
                severity_score_0_100: severity_score(
                    noise_jump_db,
                    thresholds.max_noise_floor_jump_db,
                ),
                description_zh: format!(
                    "第 {} 帧检出本底噪声突变 {:.2} 分贝，超过阈值 {:.2} 分贝",
                    curr.frame_index, noise_jump_db, thresholds.max_noise_floor_jump_db
                ),
            });
        }

        let dc_shift = (curr.dc_offset_linear - prev.dc_offset_linear).abs();
        if dc_shift > thresholds.max_dc_shift_linear {
            let kind = TamperAnomalyKind::DcOffsetShift;
            *anomaly_counts.entry(kind).or_insert(0) += 1;
            anomalies.push(TamperAnomalyFinding {
                frame_index: curr.frame_index,
                time_sec: curr.time_sec,
                kind,
                measured_delta: dc_shift,
                threshold: thresholds.max_dc_shift_linear,
                severity_score_0_100: severity_score(dc_shift, thresholds.max_dc_shift_linear),
                description_zh: format!(
                    "第 {} 帧检出直流偏置台阶 {:.4}，超过阈值 {:.4}",
                    curr.frame_index, dc_shift, thresholds.max_dc_shift_linear
                ),
            });
        }
    }

    let verdict = if !anomalies.is_empty() {
        ForensicAuthVerdict::SuspectedTampering
    } else if mean_enf_snr_db < thresholds.min_mean_enf_snr_db {
        ForensicAuthVerdict::InconclusiveWeakEnf
    } else {
        match &grid_match {
            Some(result) if result.correlation_confident => {
                ForensicAuthVerdict::AuthenticGridMatched
            }
            _ => ForensicAuthVerdict::InconclusiveWeakEnf,
        }
    };

    Ok(ForensicEnfAuthReport {
        exhibit_id: plan.exhibit_id.clone(),
        nominal_standard: plan.nominal_standard,
        evaluated_frames: plan.extracted_enf.len(),
        mean_enf_snr_db,
        grid_match,
        anomaly_counts,
        anomalies,
        verdict,
    })
}

fn anomaly_kind_label_zh(kind: TamperAnomalyKind) -> &'static str {
    match kind {
        TamperAnomalyKind::EnfFrequencyStep => "电网频率台阶",
        TamperAnomalyKind::EnfPhaseDiscontinuity => "电网相位断层",
        TamperAnomalyKind::NoiseFloorJump => "本底噪声突变",
        TamperAnomalyKind::DcOffsetShift => "直流偏置台阶",
    }
}

fn verdict_label_zh(verdict: ForensicAuthVerdict) -> &'static str {
    match verdict {
        ForensicAuthVerdict::AuthenticGridMatched => "电网轨迹匹配且连续完整",
        ForensicAuthVerdict::InconclusiveWeakEnf => "电网信号偏弱待复核",
        ForensicAuthVerdict::SuspectedTampering => "检出疑似剪辑或相位断层",
    }
}

fn csv_escape(raw: &str) -> String {
    if raw.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", raw.replace('"', "\"\""))
    } else {
        raw.to_string()
    }
}

pub fn export_enf_auth_report_csv(
    plan: &ForensicEnfAuthPlan,
) -> Result<String, ForensicEnfAuthError> {
    let report = analyze_forensic_enf_authenticity(plan)?;
    let mut lines = Vec::with_capacity(report.anomalies.len() + 2);
    lines.push("检材编号,鉴真结论,帧序号,时间秒,异常类型,实测变化量,阈值,严重度,说明".to_string());

    let verdict_text = verdict_label_zh(report.verdict);
    if report.anomalies.is_empty() {
        lines.push(format!(
            "{},{},0,0.000,无异常,0.0000,0.0000,0,未检出剪辑或相位断层异常",
            csv_escape(&report.exhibit_id),
            verdict_text
        ));
    } else {
        for finding in &report.anomalies {
            lines.push(format!(
                "{},{},{},{:.3},{},{:.4},{:.4},{},{}",
                csv_escape(&report.exhibit_id),
                verdict_text,
                finding.frame_index,
                finding.time_sec,
                anomaly_kind_label_zh(finding.kind),
                finding.measured_delta,
                finding.threshold,
                finding.severity_score_0_100,
                csv_escape(&finding.description_zh)
            ));
        }
    }

    Ok(lines.join("\n"))
}
