use std::collections::BTreeMap;

use serde::Serialize;

use crate::foley_ucs_batch::error::FoleyBatchError;
use crate::foley_ucs_batch::loudness_qc::{
    ConsistencyVerdict, FoleyBatchConsistencyReport, VariationNormalizedOutcome,
};
use crate::foley_ucs_batch::scheduler::FoleyBatchRenderJob;

fn escape_csv_field(value: &str) -> String {
    let needs_quotes = value
        .chars()
        .any(|ch| matches!(ch, ',' | '"' | '\n' | '\r'));
    if !needs_quotes {
        return value.to_string();
    }
    let mut escaped = String::with_capacity(value.len() + 2);
    escaped.push('"');
    for ch in value.chars() {
        if ch == '"' {
            escaped.push('"');
            escaped.push('"');
        } else {
            escaped.push(ch);
        }
    }
    escaped.push('"');
    escaped
}

fn verdict_label(verdict: ConsistencyVerdict) -> &'static str {
    match verdict {
        ConsistencyVerdict::Pass => "Pass",
        ConsistencyVerdict::Warn => "Warn",
        ConsistencyVerdict::Fail => "Fail",
    }
}

pub fn export_ucs_manifest_csv(
    jobs: &[FoleyBatchRenderJob],
    report: &FoleyBatchConsistencyReport,
) -> String {
    let outcome_map: BTreeMap<u16, &VariationNormalizedOutcome> = report
        .items
        .iter()
        .map(|item| (item.variation_index, item))
        .collect();

    let mut out = String::with_capacity(jobs.len() * 192 + 160);
    out.push_str(
        "variation_index,output_filename,ucs_cat_id,derived_seed,bwf_description,ixml_keywords,applied_gain_db,final_true_peak_dbtp,final_integrated_lufs,ceiling_clamped,verdict\n",
    );

    for job in jobs {
        let (applied_gain, final_tp, final_lufs, clamped, verdict) =
            match outcome_map.get(&job.variation_index) {
                Some(item) => (
                    format!("{:.4}", item.applied_gain_db),
                    format!("{:.4}", item.final_true_peak_dbtp),
                    format!("{:.4}", item.final_integrated_lufs),
                    if item.ceiling_clamped {
                        "true"
                    } else {
                        "false"
                    },
                    verdict_label(item.verdict),
                ),
                None => (String::new(), String::new(), String::new(), "false", "Fail"),
            };

        let fields = [
            job.variation_index.to_string(),
            escape_csv_field(&job.output_filename),
            escape_csv_field(&job.ucs_cat_id),
            job.derived_seed.to_string(),
            escape_csv_field(&job.bwf_description),
            escape_csv_field(&job.ixml_keywords),
            applied_gain,
            final_tp,
            final_lufs,
            clamped.to_string(),
            verdict.to_string(),
        ];
        out.push_str(&fields.join(","));
        out.push('\n');
    }

    out
}

#[derive(Debug, Serialize)]
struct ManifestJsonEntry<'a> {
    variation_index: u16,
    derived_seed: u64,
    output_filename: &'a str,
    ucs_cat_id: &'a str,
    bwf_description: &'a str,
    ixml_keywords: &'a str,
    outcome: Option<&'a VariationNormalizedOutcome>,
}

#[derive(Debug, Serialize)]
struct ManifestJsonDocument<'a> {
    ucs_spec_version: &'a str,
    manifest_sha256: &'a str,
    total_variations: usize,
    passed_count: usize,
    warned_count: usize,
    failed_count: usize,
    mean_lufs: f64,
    min_lufs: f64,
    max_lufs: f64,
    lufs_spread_lu: f64,
    max_true_peak_dbtp: f64,
    overall_verdict: ConsistencyVerdict,
    entries: Vec<ManifestJsonEntry<'a>>,
}

pub fn export_ucs_manifest_json(
    jobs: &[FoleyBatchRenderJob],
    report: &FoleyBatchConsistencyReport,
) -> Result<String, FoleyBatchError> {
    let outcome_map: BTreeMap<u16, &VariationNormalizedOutcome> = report
        .items
        .iter()
        .map(|item| (item.variation_index, item))
        .collect();

    let entries = jobs
        .iter()
        .map(|job| ManifestJsonEntry {
            variation_index: job.variation_index,
            derived_seed: job.derived_seed,
            output_filename: &job.output_filename,
            ucs_cat_id: &job.ucs_cat_id,
            bwf_description: &job.bwf_description,
            ixml_keywords: &job.ixml_keywords,
            outcome: outcome_map.get(&job.variation_index).copied(),
        })
        .collect();

    let doc = ManifestJsonDocument {
        ucs_spec_version: &report.ucs_spec_version,
        manifest_sha256: &report.manifest_sha256,
        total_variations: report.total_variations,
        passed_count: report.passed_count,
        warned_count: report.warned_count,
        failed_count: report.failed_count,
        mean_lufs: report.mean_lufs,
        min_lufs: report.min_lufs,
        max_lufs: report.max_lufs,
        lufs_spread_lu: report.lufs_spread_lu,
        max_true_peak_dbtp: report.max_true_peak_dbtp,
        overall_verdict: report.overall_verdict,
        entries,
    };

    serde_json::to_string_pretty(&doc).map_err(|err| FoleyBatchError::Serialization {
        reason: err.to_string(),
    })
}
