use serde::{Deserialize, Serialize};

use super::masking_detector::{CollisionCluster, MaskingSeverity};
use super::resonance_diagnoser::ResonanceHotspot;
use super::{MAX_SUGGESTIONS, MaskingPlannerConfig};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum PlannerSuggestionKind {
    DynamicEqDuck,
    ResonanceWeightBoost,
    TransientYield,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SmartDynamicsSuggestion {
    pub suggestion_id: u8,
    pub kind: PlannerSuggestionKind,
    pub title_zh: String,
    pub rationale_zh: String,
    pub target_freq_hz: f64,
    pub target_q: f64,
    pub recommended_dynamic_db: f64,
    pub recommended_transient_db: f64,
    pub confidence_score: f64,
}

struct RankedCandidate {
    priority: f64,
    suggestion: SmartDynamicsSuggestion,
}

pub fn plan_smart_suggestions(
    clusters: &[CollisionCluster],
    hotspots: &[ResonanceHotspot],
    config: &MaskingPlannerConfig,
) -> Vec<SmartDynamicsSuggestion> {
    let mut candidates = Vec::new();

    for cluster in clusters {
        let width_bands = (cluster.end_band - cluster.start_band + 1) as f64;
        let target_q = (4.8 / width_bands.sqrt()).clamp(1.0, 8.0);
        let dynamic_db = -(cluster.max_severity_norm * 5.5 + 1.5).clamp(1.5, 9.0);
        let confidence = (0.45 + 0.50 * cluster.max_severity_norm).clamp(0.0, 1.0);
        let rounded_hz = cluster.center_hz.round() as u32;
        let region_zh = frequency_region_zh(cluster.center_hz);
        let severity_zh = severity_label_zh(cluster.severity);

        let title_zh = format!("{region_zh}动态避让建议（{rounded_hz} 赫兹）");
        let rationale_zh = format!(
            "主轨与参考轨在 {rounded_hz} 赫兹附近的{region_zh}区间存在{severity_zh}频谱重叠，建议动态衰减 {:.1} 分贝以提升层次清晰度。",
            dynamic_db.abs()
        );

        let priority = cluster.max_severity_norm * 100.0 + cluster.max_overlap_db * 0.5;
        candidates.push(RankedCandidate {
            priority,
            suggestion: SmartDynamicsSuggestion {
                suggestion_id: 0,
                kind: PlannerSuggestionKind::DynamicEqDuck,
                title_zh,
                rationale_zh,
                target_freq_hz: cluster.center_hz,
                target_q,
                recommended_dynamic_db: dynamic_db,
                recommended_transient_db: 0.0,
                confidence_score: confidence,
            },
        });

        if cluster.max_crest_db >= config.transient_crest_threshold_db
            && cluster.severity >= MaskingSeverity::Moderate
        {
            let crest_norm = ((cluster.max_crest_db - config.transient_crest_threshold_db) / 12.0)
                .clamp(0.0, 1.0);
            let transient_db =
                -(cluster.max_severity_norm * 4.0 + 1.5 + crest_norm).clamp(1.5, 7.5);
            let tr_confidence =
                (0.40 + 0.42 * cluster.max_severity_norm + 0.12 * crest_norm).clamp(0.0, 1.0);
            let tr_title_zh = format!("{region_zh}瞬态冲击让位（{rounded_hz} 赫兹）");
            let tr_rationale_zh = format!(
                "主轨与参考轨在 {rounded_hz} 赫兹附近存在强瞬态重叠，建议收紧 {:.1} 分贝瞬态冲击以避免起音互相遮蔽。",
                transient_db.abs()
            );

            let tr_priority = cluster.max_severity_norm * 85.0 + crest_norm * 12.0;
            candidates.push(RankedCandidate {
                priority: tr_priority,
                suggestion: SmartDynamicsSuggestion {
                    suggestion_id: 0,
                    kind: PlannerSuggestionKind::TransientYield,
                    title_zh: tr_title_zh,
                    rationale_zh: tr_rationale_zh,
                    target_freq_hz: cluster.center_hz,
                    target_q: 1.6,
                    recommended_dynamic_db: 0.0,
                    recommended_transient_db: transient_db,
                    confidence_score: tr_confidence,
                },
            });
        }
    }

    for hotspot in hotspots {
        let rounded_hz = hotspot.center_hz.round() as u32;
        let region_zh = frequency_region_zh(hotspot.center_hz);
        let confidence = (0.45 + (hotspot.prominence_db / 18.0) * 0.50).clamp(0.0, 1.0);
        let title_zh = format!("{region_zh}共振抑制增强（{rounded_hz} 赫兹）");
        let rationale_zh = format!(
            "在 {rounded_hz} 赫兹附近的{region_zh}区间检测到高出周边包络 {:.1} 分贝的持续窄带共振，建议提升该处抑制权重并动态衰减 {:.1} 分贝。",
            hotspot.prominence_db,
            hotspot.suggested_depth_db.abs()
        );

        let priority = (hotspot.prominence_db / 12.0).clamp(0.0, 1.5) * 90.0;
        candidates.push(RankedCandidate {
            priority,
            suggestion: SmartDynamicsSuggestion {
                suggestion_id: 0,
                kind: PlannerSuggestionKind::ResonanceWeightBoost,
                title_zh,
                rationale_zh,
                target_freq_hz: hotspot.center_hz,
                target_q: hotspot.suggested_q,
                recommended_dynamic_db: hotspot.suggested_depth_db,
                recommended_transient_db: 0.0,
                confidence_score: confidence,
            },
        });
    }

    candidates.sort_by(|a, b| {
        b.priority
            .total_cmp(&a.priority)
            .then_with(|| a.suggestion.kind.cmp(&b.suggestion.kind))
            .then_with(|| {
                a.suggestion
                    .target_freq_hz
                    .total_cmp(&b.suggestion.target_freq_hz)
            })
    });

    let mut result = Vec::with_capacity(candidates.len().min(MAX_SUGGESTIONS));
    for (idx, mut item) in candidates.into_iter().take(MAX_SUGGESTIONS).enumerate() {
        item.suggestion.suggestion_id = (idx + 1) as u8;
        result.push(item.suggestion);
    }

    result
}

fn frequency_region_zh(freq_hz: f64) -> &'static str {
    if freq_hz < 60.0 {
        "超低频"
    } else if freq_hz < 250.0 {
        "低频"
    } else if freq_hz < 800.0 {
        "中低频"
    } else if freq_hz < 2500.0 {
        "中频"
    } else if freq_hz < 6000.0 {
        "中高频"
    } else {
        "高频"
    }
}

fn severity_label_zh(severity: MaskingSeverity) -> &'static str {
    match severity {
        MaskingSeverity::Clear => "轻微",
        MaskingSeverity::Mild => "轻度",
        MaskingSeverity::Moderate => "中度",
        MaskingSeverity::Severe => "严重",
    }
}
