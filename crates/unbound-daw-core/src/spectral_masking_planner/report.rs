use serde::{Deserialize, Serialize};

use crate::autosave::fnv1a_64;

use super::MASKING_BAND_COUNT;
use super::masking_detector::{MaskingCollisionBand, MaskingSeverity};
use super::resonance_diagnoser::ResonanceHotspot;
use super::suggestion_planner::{PlannerSuggestionKind, SmartDynamicsSuggestion};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MaskingDiagnosisReport {
    pub overall_clarity_score: f64,
    pub collision_bands: [MaskingCollisionBand; MASKING_BAND_COUNT],
    pub hotspots: Vec<ResonanceHotspot>,
    pub suggestions: Vec<SmartDynamicsSuggestion>,
    pub report_fnv1a: u64,
}

pub fn build_diagnosis_report(
    collision_bands: [MaskingCollisionBand; MASKING_BAND_COUNT],
    hotspots: Vec<ResonanceHotspot>,
    suggestions: Vec<SmartDynamicsSuggestion>,
) -> MaskingDiagnosisReport {
    let overall_clarity_score = compute_overall_clarity_score(&collision_bands, &hotspots);
    let report_fnv1a = compute_report_fnv1a(
        overall_clarity_score,
        &collision_bands,
        &hotspots,
        &suggestions,
    );

    MaskingDiagnosisReport {
        overall_clarity_score,
        collision_bands,
        hotspots,
        suggestions,
        report_fnv1a,
    }
}

pub fn compute_overall_clarity_score(
    collision_bands: &[MaskingCollisionBand; MASKING_BAND_COUNT],
    hotspots: &[ResonanceHotspot],
) -> f64 {
    let mut sev_sum = 0.0;
    let mut max_sev = 0.0_f64;
    let mut overlap_factor_sum = 0.0;

    for band in collision_bands {
        sev_sum += band.severity_norm;
        if band.severity_norm > max_sev {
            max_sev = band.severity_norm;
        }
        if band.masking_overlap_db > 0.0 {
            overlap_factor_sum += band.masking_overlap_db / (band.masking_overlap_db + 24.0);
        }
    }

    let band_count = MASKING_BAND_COUNT as f64;
    let mean_sev = sev_sum / band_count;
    let mean_overlap_factor = overlap_factor_sum / band_count;
    let collision_penalty =
        (mean_sev * 55.0 + max_sev * 20.0 + mean_overlap_factor * 15.0).min(85.0);

    let mut resonance_acc = 0.0;
    for hotspot in hotspots {
        resonance_acc += hotspot.prominence_db / (hotspot.prominence_db + 12.0);
    }
    let resonance_penalty = (resonance_acc * 6.0).min(15.0);

    (100.0 - collision_penalty - resonance_penalty).clamp(0.0, 100.0)
}

pub fn format_report_summary_zh(report: &MaskingDiagnosisReport) -> String {
    let severe_count = report
        .collision_bands
        .iter()
        .filter(|b| b.severity == MaskingSeverity::Severe)
        .count();
    let hotspot_count = report.hotspots.len();
    let suggestion_count = report.suggestions.len();
    let clarity = report.overall_clarity_score.round() as u32;

    format!(
        "当前频谱清晰度评分为 {clarity} 分，检测到 {severe_count} 处严重掩蔽冲突频段、{hotspot_count} 处持续共振热点，已生成 {suggestion_count} 条动态处理建议。"
    )
}

fn compute_report_fnv1a(
    overall_clarity_score: f64,
    collision_bands: &[MaskingCollisionBand; MASKING_BAND_COUNT],
    hotspots: &[ResonanceHotspot],
    suggestions: &[SmartDynamicsSuggestion],
) -> u64 {
    let mut bytes = Vec::with_capacity(1024);
    push_f64(&mut bytes, overall_clarity_score);

    for band in collision_bands {
        bytes.extend_from_slice(&(band.band_index as u64).to_le_bytes());
        push_f64(&mut bytes, band.center_hz);
        push_f64(&mut bytes, band.masking_overlap_db);
        push_f64(&mut bytes, band.severity_norm);
        bytes.push(severity_tag(band.severity));
    }

    bytes.extend_from_slice(&(hotspots.len() as u64).to_le_bytes());
    for hotspot in hotspots {
        push_f64(&mut bytes, hotspot.center_hz);
        push_f64(&mut bytes, hotspot.prominence_db);
        push_f64(&mut bytes, hotspot.suggested_q);
        push_f64(&mut bytes, hotspot.suggested_depth_db);
    }

    bytes.extend_from_slice(&(suggestions.len() as u64).to_le_bytes());
    for suggestion in suggestions {
        bytes.push(suggestion.suggestion_id);
        bytes.push(kind_tag(suggestion.kind));
        push_str(&mut bytes, &suggestion.title_zh);
        push_str(&mut bytes, &suggestion.rationale_zh);
        push_f64(&mut bytes, suggestion.target_freq_hz);
        push_f64(&mut bytes, suggestion.target_q);
        push_f64(&mut bytes, suggestion.recommended_dynamic_db);
        push_f64(&mut bytes, suggestion.recommended_transient_db);
        push_f64(&mut bytes, suggestion.confidence_score);
    }

    fnv1a_64(&bytes)
}

fn push_f64(buf: &mut Vec<u8>, value: f64) {
    let normalized = if value == 0.0 { 0.0 } else { value };
    buf.extend_from_slice(&normalized.to_le_bytes());
}

fn push_str(buf: &mut Vec<u8>, text: &str) {
    buf.extend_from_slice(&(text.len() as u64).to_le_bytes());
    buf.extend_from_slice(text.as_bytes());
}

fn severity_tag(severity: MaskingSeverity) -> u8 {
    match severity {
        MaskingSeverity::Clear => 0,
        MaskingSeverity::Mild => 1,
        MaskingSeverity::Moderate => 2,
        MaskingSeverity::Severe => 3,
    }
}

fn kind_tag(kind: PlannerSuggestionKind) -> u8 {
    match kind {
        PlannerSuggestionKind::DynamicEqDuck => 0,
        PlannerSuggestionKind::ResonanceWeightBoost => 1,
        PlannerSuggestionKind::TransientYield => 2,
    }
}
