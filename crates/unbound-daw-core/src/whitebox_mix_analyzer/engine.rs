use crate::whitebox_mix_analyzer::error::MixAdvisorError;
use crate::whitebox_mix_analyzer::model::{
    AcousticFeatureSnapshot, DiagnosticFinding, MAX_DIAGNOSTIC_FINDINGS,
    MAX_PROPOSED_PARAMS_PER_FINDING, MixAdvisorReport, MixAdvisorRuleThresholds,
    WHITEBOX_MIX_ADVISOR_RULESET_VERSION, WHITEBOX_MIX_ADVISOR_SCHEMA_VERSION,
    sanitize_feature_snapshot,
};
use crate::whitebox_mix_analyzer::rules::{
    RULE_HEADROOM_SAFETY, RULE_SIBILANCE_CONTROL, RULE_SPECTRAL_TILT_BRIGHT,
    RULE_SPECTRAL_TILT_DARK, evaluate_track_rules,
};
use std::collections::{BTreeMap, BTreeSet};

const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;

fn validate_thresholds(thresholds: &MixAdvisorRuleThresholds) -> Result<(), MixAdvisorError> {
    let fields: [(&str, f32); 8] = [
        ("tilt_low_db_per_oct", thresholds.tilt_low_db_per_oct),
        ("tilt_high_db_per_oct", thresholds.tilt_high_db_per_oct),
        ("masking_warn_threshold", thresholds.masking_warn_threshold),
        (
            "low_corr_warn_threshold",
            thresholds.low_corr_warn_threshold,
        ),
        ("crest_min_db", thresholds.crest_min_db),
        ("sibilance_warn_db", thresholds.sibilance_warn_db),
        ("resonance_warn_db", thresholds.resonance_warn_db),
        ("true_peak_ceiling_dbfs", thresholds.true_peak_ceiling_dbfs),
    ];
    for (name, val) in fields {
        if !val.is_finite() {
            return Err(MixAdvisorError::NonFiniteFeature {
                track_id: "thresholds".to_owned(),
                field: name.to_owned(),
            });
        }
    }
    Ok(())
}

fn apply_conflict_suppression(findings: &mut [DiagnosticFinding]) -> usize {
    let mut tracks_with_headroom = BTreeSet::new();
    let mut tracks_with_sibilance = BTreeSet::new();

    for finding in findings.iter() {
        if finding.finding_id.ends_with(RULE_HEADROOM_SAFETY) {
            tracks_with_headroom.insert(finding.track_id.clone());
        }
        if finding.finding_id.ends_with(RULE_SIBILANCE_CONTROL) {
            tracks_with_sibilance.insert(finding.track_id.clone());
        }
    }

    let mut suppressed_count = 0usize;
    for finding in findings.iter_mut() {
        if finding.finding_id.ends_with(RULE_SPECTRAL_TILT_DARK)
            && tracks_with_headroom.contains(&finding.track_id)
        {
            finding.suppressed_by = Some(RULE_HEADROOM_SAFETY.to_owned());
            suppressed_count = suppressed_count.saturating_add(1);
        } else if finding.finding_id.ends_with(RULE_SPECTRAL_TILT_BRIGHT)
            && tracks_with_sibilance.contains(&finding.track_id)
        {
            finding.suppressed_by = Some(RULE_SIBILANCE_CONTROL.to_owned());
            suppressed_count = suppressed_count.saturating_add(1);
        }
    }
    suppressed_count
}

pub fn evaluate_whitebox_mix_advisor(
    snapshots: &[AcousticFeatureSnapshot],
    thresholds: &MixAdvisorRuleThresholds,
    current_params: &BTreeMap<String, f32>,
) -> Result<MixAdvisorReport, MixAdvisorError> {
    validate_thresholds(thresholds)?;

    let mut analyzed_tracks = Vec::with_capacity(snapshots.len());
    let mut findings = Vec::new();
    let mut rule_hit_counts: BTreeMap<String, u32> = BTreeMap::new();

    for raw_snapshot in snapshots {
        if raw_snapshot.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || raw_snapshot.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(MixAdvisorError::InvalidSampleRate(
                raw_snapshot.sample_rate_hz,
            ));
        }

        let clean = sanitize_feature_snapshot(raw_snapshot);
        analyzed_tracks.push(clean.track_id.clone());

        let mut track_findings = evaluate_track_rules(&clean, thresholds, current_params);
        for finding in &mut track_findings {
            if finding.proposed_deltas.len() > MAX_PROPOSED_PARAMS_PER_FINDING {
                finding
                    .proposed_deltas
                    .truncate(MAX_PROPOSED_PARAMS_PER_FINDING);
            }
            for ev in &finding.evidence {
                let count = rule_hit_counts.entry(ev.rule_id.clone()).or_insert(0);
                *count = count.saturating_add(1);
            }
        }
        findings.extend(track_findings);
    }

    let mut suppressed_count = apply_conflict_suppression(&mut findings);

    findings.sort_by(|a, b| {
        b.priority_score
            .cmp(&a.priority_score)
            .then_with(|| b.severity.cmp(&a.severity))
            .then_with(|| b.confidence_bps.cmp(&a.confidence_bps))
            .then_with(|| a.finding_id.cmp(&b.finding_id))
    });

    if findings.len() > MAX_DIAGNOSTIC_FINDINGS {
        let truncated = findings.len() - MAX_DIAGNOSTIC_FINDINGS;
        findings.truncate(MAX_DIAGNOSTIC_FINDINGS);
        suppressed_count = suppressed_count.saturating_add(truncated);
    }

    Ok(MixAdvisorReport {
        schema_version: WHITEBOX_MIX_ADVISOR_SCHEMA_VERSION,
        ruleset_version: WHITEBOX_MIX_ADVISOR_RULESET_VERSION.to_owned(),
        analyzed_tracks,
        findings,
        suppressed_count,
        rule_hit_counts,
    })
}
