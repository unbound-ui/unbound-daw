use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use super::crosstalk_matrix::{CrosstalkSummary, summarize_crosstalk_matrix};
use super::gain_staging::{GainStagingSummary, OverloadRiskTier, TrackGainStage};
use super::harmonic_sweep::{
    FrequencyResponsePoint, HarmonicFeatureSummary, summarize_harmonic_sweep,
};
use super::{
    AnalogCalibrationPlan, CalibrationError, CalibrationProfile, Fnv1aHasher, round_deterministic,
};

const HIGHLIGHT_ANCHOR_HZ: [u32; 6] = [55, 85, 130, 1000, 10_000, 16_000];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CalibrationSnapshot {
    pub snapshot_id: String,
    pub fingerprint_fnv1a_64: u64,
    pub profile: CalibrationProfile,
    pub gain_staging: GainStagingSummary,
    pub crosstalk_summary: CrosstalkSummary,
    pub harmonic_summary: HarmonicFeatureSummary,
    pub frequency_highlights_db: BTreeMap<u32, f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TrackGainDelta {
    pub track_id: u32,
    pub delta_input_trim_db: f64,
    pub delta_headroom_db: f64,
    pub delta_output_makeup_db: f64,
    pub delta_perceived_error_db: f64,
    pub risk_before: Option<OverloadRiskTier>,
    pub risk_after: Option<OverloadRiskTier>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CalibrationSnapshotDiff {
    pub snapshot_a_id: String,
    pub snapshot_b_id: String,
    pub fingerprint_a: u64,
    pub fingerprint_b: u64,
    pub identical: bool,
    pub delta_reference_dbfs: f64,
    pub delta_thd_percent: f64,
    pub delta_h2_db: f64,
    pub delta_h3_db: f64,
    pub delta_head_bump_peak_db: f64,
    pub delta_max_crosstalk_row_sum: f64,
    pub delta_max_crosstalk_edge_db: f64,
    pub track_deltas: Vec<TrackGainDelta>,
    pub frequency_deltas_db: BTreeMap<u32, f64>,
}

fn nearest_frequency_magnitude(points: &[FrequencyResponsePoint], target_hz: u32) -> f64 {
    let target = f64::from(target_hz);
    let mut best_dist = f64::INFINITY;
    let mut best_mag = 0.0_f64;
    for pt in points {
        let dist = (pt.freq_hz - target).abs();
        if dist < best_dist {
            best_dist = dist;
            best_mag = pt.magnitude_db;
        }
    }
    round_deterministic(best_mag, 1_000_000.0)
}

fn compute_snapshot_fingerprint(
    plan_fingerprint: u64,
    crosstalk: &CrosstalkSummary,
    harmonic: &HarmonicFeatureSummary,
    highlights: &BTreeMap<u32, f64>,
) -> u64 {
    let mut hasher = Fnv1aHasher::new();
    hasher.update_str("calibration_snapshot_v1");
    hasher.update_u64(plan_fingerprint);
    hasher.update_u64(crosstalk.track_count as u64);
    hasher.update_u64(crosstalk.edge_count as u64);
    hasher.update_f64(crosstalk.max_row_sum);
    hasher.update_f64(crosstalk.max_edge_db);
    hasher.update_f64(harmonic.thd_percent);
    hasher.update_f64(harmonic.h2_db);
    hasher.update_f64(harmonic.h3_db);
    hasher.update_f64(harmonic.head_bump_peak_db);
    for (&freq, &mag) in highlights {
        hasher.update_u32(freq);
        hasher.update_f64(mag);
    }
    hasher.finish()
}

pub fn build_calibration_snapshot(
    snapshot_id: impl Into<String>,
    plan: &AnalogCalibrationPlan,
) -> CalibrationSnapshot {
    let crosstalk_summary = summarize_crosstalk_matrix(&plan.crosstalk_matrix);
    let harmonic_summary = summarize_harmonic_sweep(&plan.harmonic_sweep);
    let mut frequency_highlights_db = BTreeMap::new();
    for &anchor_hz in &HIGHLIGHT_ANCHOR_HZ {
        frequency_highlights_db.insert(
            anchor_hz,
            nearest_frequency_magnitude(&plan.harmonic_sweep.frequency_response, anchor_hz),
        );
    }
    let fingerprint_fnv1a_64 = compute_snapshot_fingerprint(
        plan.fingerprint_fnv1a_64,
        &crosstalk_summary,
        &harmonic_summary,
        &frequency_highlights_db,
    );

    CalibrationSnapshot {
        snapshot_id: snapshot_id.into(),
        fingerprint_fnv1a_64,
        profile: plan.profile.clone(),
        gain_staging: plan.gain_staging.clone(),
        crosstalk_summary,
        harmonic_summary,
        frequency_highlights_db,
    }
}

pub fn diff_snapshots(a: &CalibrationSnapshot, b: &CalibrationSnapshot) -> CalibrationSnapshotDiff {
    let map_a: BTreeMap<u32, &TrackGainStage> = a
        .gain_staging
        .stages
        .iter()
        .map(|s| (s.track_id, s))
        .collect();
    let map_b: BTreeMap<u32, &TrackGainStage> = b
        .gain_staging
        .stages
        .iter()
        .map(|s| (s.track_id, s))
        .collect();

    let mut all_track_ids = BTreeSet::new();
    for &id in map_a.keys() {
        all_track_ids.insert(id);
    }
    for &id in map_b.keys() {
        all_track_ids.insert(id);
    }

    let mut track_deltas = Vec::with_capacity(all_track_ids.len());
    for track_id in all_track_ids {
        let sa = map_a.get(&track_id).copied();
        let sb = map_b.get(&track_id).copied();
        let trim_a = sa.map_or(0.0, |s| s.input_trim_db);
        let trim_b = sb.map_or(0.0, |s| s.input_trim_db);
        let head_a = sa.map_or(0.0, |s| s.tape_drive_headroom_db);
        let head_b = sb.map_or(0.0, |s| s.tape_drive_headroom_db);
        let makeup_a = sa.map_or(0.0, |s| s.output_makeup_db);
        let makeup_b = sb.map_or(0.0, |s| s.output_makeup_db);
        let err_a = sa.map_or(0.0, |s| s.perceived_level_error_db);
        let err_b = sb.map_or(0.0, |s| s.perceived_level_error_db);

        track_deltas.push(TrackGainDelta {
            track_id,
            delta_input_trim_db: round_deterministic(trim_b - trim_a, 1_000_000.0),
            delta_headroom_db: round_deterministic(head_b - head_a, 1_000_000.0),
            delta_output_makeup_db: round_deterministic(makeup_b - makeup_a, 1_000_000.0),
            delta_perceived_error_db: round_deterministic(err_b - err_a, 1_000_000.0),
            risk_before: sa.map(|s| s.overload_risk),
            risk_after: sb.map(|s| s.overload_risk),
        });
    }

    let mut all_freqs = BTreeSet::new();
    for &hz in a.frequency_highlights_db.keys() {
        all_freqs.insert(hz);
    }
    for &hz in b.frequency_highlights_db.keys() {
        all_freqs.insert(hz);
    }

    let mut frequency_deltas_db = BTreeMap::new();
    for hz in all_freqs {
        let ma = a.frequency_highlights_db.get(&hz).copied().unwrap_or(0.0);
        let mb = b.frequency_highlights_db.get(&hz).copied().unwrap_or(0.0);
        frequency_deltas_db.insert(hz, round_deterministic(mb - ma, 1_000_000.0));
    }

    CalibrationSnapshotDiff {
        snapshot_a_id: a.snapshot_id.clone(),
        snapshot_b_id: b.snapshot_id.clone(),
        fingerprint_a: a.fingerprint_fnv1a_64,
        fingerprint_b: b.fingerprint_fnv1a_64,
        identical: a.fingerprint_fnv1a_64 == b.fingerprint_fnv1a_64,
        delta_reference_dbfs: round_deterministic(
            b.gain_staging.reference_dbfs - a.gain_staging.reference_dbfs,
            1_000_000.0,
        ),
        delta_thd_percent: round_deterministic(
            b.harmonic_summary.thd_percent - a.harmonic_summary.thd_percent,
            1_000_000.0,
        ),
        delta_h2_db: round_deterministic(
            b.harmonic_summary.h2_db - a.harmonic_summary.h2_db,
            1_000_000.0,
        ),
        delta_h3_db: round_deterministic(
            b.harmonic_summary.h3_db - a.harmonic_summary.h3_db,
            1_000_000.0,
        ),
        delta_head_bump_peak_db: round_deterministic(
            b.harmonic_summary.head_bump_peak_db - a.harmonic_summary.head_bump_peak_db,
            1_000_000.0,
        ),
        delta_max_crosstalk_row_sum: round_deterministic(
            b.crosstalk_summary.max_row_sum - a.crosstalk_summary.max_row_sum,
            1_000_000.0,
        ),
        delta_max_crosstalk_edge_db: round_deterministic(
            b.crosstalk_summary.max_edge_db - a.crosstalk_summary.max_edge_db,
            1_000_000.0,
        ),
        track_deltas,
        frequency_deltas_db,
    }
}

pub fn export_snapshot_json(snapshot: &CalibrationSnapshot) -> Result<String, CalibrationError> {
    serde_json::to_string_pretty(snapshot)
        .map_err(|err| CalibrationError::SerializationFailed(err.to_string()))
}

pub fn export_diff_json(diff: &CalibrationSnapshotDiff) -> Result<String, CalibrationError> {
    serde_json::to_string_pretty(diff)
        .map_err(|err| CalibrationError::SerializationFailed(err.to_string()))
}

fn sanitize_csv_cell(text: &str) -> String {
    text.replace([',', '\n', '\r', '"'], " ")
}

pub fn export_snapshot_csv(snapshot: &CalibrationSnapshot) -> String {
    let mut out = String::new();
    out.push_str("section,key,v1,v2,v3,v4,v5\n");
    out.push_str(&format!(
        "meta,fingerprint,{:016x},{:.6},{:.6},{:.6},{:.6}\n",
        snapshot.fingerprint_fnv1a_64,
        snapshot.gain_staging.reference_dbfs,
        snapshot.harmonic_summary.thd_percent,
        snapshot.harmonic_summary.h2_db,
        snapshot.harmonic_summary.h3_db
    ));
    out.push_str(&format!(
        "crosstalk,summary,{},{},{:.6},{:.6},{}\n",
        snapshot.crosstalk_summary.track_count,
        snapshot.crosstalk_summary.edge_count,
        snapshot.crosstalk_summary.max_row_sum,
        snapshot.crosstalk_summary.max_edge_db,
        snapshot.crosstalk_summary.energy_conserved
    ));
    for stage in &snapshot.gain_staging.stages {
        out.push_str(&format!(
            "gain_stage,{},{},{:.6},{:.6},{:.6},{}\n",
            stage.track_id,
            sanitize_csv_cell(&stage.label),
            stage.input_trim_db,
            stage.tape_drive_headroom_db,
            stage.output_makeup_db,
            stage.overload_risk.as_str()
        ));
    }
    for (&hz, &mag_db) in &snapshot.frequency_highlights_db {
        out.push_str(&format!("freq_highlight,{hz},{mag_db:.6},0,0,0,0\n"));
    }
    out
}

pub fn export_diff_csv(diff: &CalibrationSnapshotDiff) -> String {
    let mut out = String::new();
    out.push_str("section,key,delta_1,delta_2,delta_3,delta_4\n");
    out.push_str(&format!(
        "summary,global,{:.6},{:.6},{:.6},{:.6}\n",
        diff.delta_reference_dbfs, diff.delta_thd_percent, diff.delta_h2_db, diff.delta_h3_db
    ));
    out.push_str(&format!(
        "summary,crosstalk_headbump,{:.6},{:.6},{:.6},{}\n",
        diff.delta_head_bump_peak_db,
        diff.delta_max_crosstalk_row_sum,
        diff.delta_max_crosstalk_edge_db,
        diff.identical
    ));
    for td in &diff.track_deltas {
        out.push_str(&format!(
            "track_delta,{},{:.6},{:.6},{:.6},{:.6}\n",
            td.track_id,
            td.delta_input_trim_db,
            td.delta_headroom_db,
            td.delta_output_makeup_db,
            td.delta_perceived_error_db
        ));
    }
    for (&hz, &delta_db) in &diff.frequency_deltas_db {
        out.push_str(&format!("freq_delta,{hz},{delta_db:.6},0,0,0\n"));
    }
    out
}
