use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::dj_sync_harmonic_planner::DjPlannerError;
use crate::dj_sync_harmonic_planner::beat_sync::compute_best_octave_fold;
use crate::dj_sync_harmonic_planner::camelot_wheel::{
    CamelotKey, HarmonicMatchReport, HarmonicRelation, evaluate_harmonic_compatibility,
};
use crate::dj_sync_harmonic_planner::transition_planner::TransitionStyle;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SetTrackEntry {
    pub track_id: String,
    pub title: String,
    pub artist: String,
    pub bpm: f64,
    pub key: CamelotKey,
    pub duration_seconds: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TransitionDiagnosis {
    pub from_index: usize,
    pub to_index: usize,
    pub from_track_id: String,
    pub to_track_id: String,
    pub raw_bpm_delta: f64,
    pub folded_bpm_delta: f64,
    pub octave_fold_factor: f64,
    pub harmonic: HarmonicMatchReport,
    pub recommended_style: TransitionStyle,
    pub cue_start_seconds: f64,
    pub notes: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SetCueSheetReport {
    pub tracks: Vec<SetTrackEntry>,
    pub transitions: Vec<TransitionDiagnosis>,
    pub unique_keys: BTreeSet<String>,
    pub average_harmonic_score: f64,
    pub max_folded_bpm_delta: f64,
    pub metadata: BTreeMap<String, String>,
}

fn pick_recommended_style(
    harmonic: &HarmonicMatchReport,
    folded_bpm_delta: f64,
) -> TransitionStyle {
    if folded_bpm_delta > 8.0 {
        return TransitionStyle::EchoOut;
    }
    match harmonic.relation_code {
        HarmonicRelation::SameKey | HarmonicRelation::AdjacentFifth => TransitionStyle::BassSwap,
        HarmonicRelation::RelativeMajorMinor | HarmonicRelation::EnergyBoost => {
            TransitionStyle::FilterSweep
        }
        HarmonicRelation::Diagonal => TransitionStyle::StemAcapellaDrop,
        HarmonicRelation::Clash => TransitionStyle::EchoOut,
    }
}

fn style_label(style: TransitionStyle) -> &'static str {
    match style {
        TransitionStyle::BassSwap => "BassSwap",
        TransitionStyle::EchoOut => "EchoOut",
        TransitionStyle::StemAcapellaDrop => "StemAcapellaDrop",
        TransitionStyle::FilterSweep => "FilterSweep",
    }
}

fn csv_escape(value: &str) -> String {
    if value.contains(',') || value.contains('"') || value.contains('\n') || value.contains('\r') {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value.to_string()
    }
}

pub fn analyze_set_cuesheet(tracks: &[SetTrackEntry]) -> Result<SetCueSheetReport, DjPlannerError> {
    if tracks.is_empty() {
        return Err(DjPlannerError::EmptySet);
    }

    let mut unique_keys = BTreeSet::new();
    for (index, track) in tracks.iter().enumerate() {
        if track.track_id.trim().is_empty() {
            return Err(DjPlannerError::InvalidSetTrack {
                index,
                reason: "track_id must not be empty",
            });
        }
        if !track.bpm.is_finite() || track.bpm <= 0.0 {
            return Err(DjPlannerError::InvalidSetTrack {
                index,
                reason: "bpm must be finite and positive",
            });
        }
        if !track.duration_seconds.is_finite() || track.duration_seconds <= 0.0 {
            return Err(DjPlannerError::InvalidSetTrack {
                index,
                reason: "duration_seconds must be finite and positive",
            });
        }
        unique_keys.insert(track.key.to_camelot_str());
    }

    let mut transitions = Vec::with_capacity(tracks.len().saturating_sub(1));
    let mut cumulative_seconds = 0.0_f64;
    let mut score_sum = 0.0_f64;
    let mut max_folded_bpm_delta = 0.0_f64;

    for pair_idx in 0..tracks.len().saturating_sub(1) {
        let from = &tracks[pair_idx];
        let to = &tracks[pair_idx + 1];
        cumulative_seconds += from.duration_seconds;

        let octave_fold_factor = compute_best_octave_fold(from.bpm, to.bpm)?;
        let raw_bpm_delta = (to.bpm - from.bpm).abs();
        let folded_bpm_delta = (to.bpm * octave_fold_factor - from.bpm).abs();
        if folded_bpm_delta > max_folded_bpm_delta {
            max_folded_bpm_delta = folded_bpm_delta;
        }

        let harmonic = evaluate_harmonic_compatibility(from.key, to.key);
        score_sum += f64::from(harmonic.score_0_to_100);
        let recommended_style = pick_recommended_style(&harmonic, folded_bpm_delta);

        let mut notes = BTreeMap::new();
        notes.insert("from_key".to_string(), from.key.to_camelot_str());
        notes.insert("to_key".to_string(), to.key.to_camelot_str());
        if harmonic.recommended_key_shift_semitones != 0 {
            notes.insert(
                "key_shift_hint".to_string(),
                format!(
                    "shift incoming by {:+} semitones for score {}",
                    harmonic.recommended_key_shift_semitones, harmonic.shifted_score_0_to_100
                ),
            );
        }
        if (octave_fold_factor - 1.0).abs() > f64::EPSILON {
            notes.insert(
                "bpm_fold_hint".to_string(),
                format!("applied {}x tempo fold", octave_fold_factor),
            );
        }

        transitions.push(TransitionDiagnosis {
            from_index: pair_idx,
            to_index: pair_idx + 1,
            from_track_id: from.track_id.clone(),
            to_track_id: to.track_id.clone(),
            raw_bpm_delta,
            folded_bpm_delta,
            octave_fold_factor,
            harmonic,
            recommended_style,
            cue_start_seconds: cumulative_seconds,
            notes,
        });
    }

    let average_harmonic_score = if transitions.is_empty() {
        100.0
    } else {
        score_sum / (transitions.len() as f64)
    };

    let mut metadata = BTreeMap::new();
    metadata.insert("schema".to_string(), "dj_set_cuesheet_v1".to_string());
    metadata.insert("track_count".to_string(), tracks.len().to_string());
    metadata.insert(
        "transition_count".to_string(),
        transitions.len().to_string(),
    );

    Ok(SetCueSheetReport {
        tracks: tracks.to_vec(),
        transitions,
        unique_keys,
        average_harmonic_score,
        max_folded_bpm_delta,
        metadata,
    })
}

pub fn export_cuesheet_json(report: &SetCueSheetReport) -> Result<String, DjPlannerError> {
    serde_json::to_string_pretty(report)
        .map_err(|err| DjPlannerError::SerializationFailed(err.to_string()))
}

#[must_use]
pub fn export_cuesheet_csv(report: &SetCueSheetReport) -> String {
    let mut lines = Vec::with_capacity(report.transitions.len() + 1);
    lines.push(
        "from_index,to_index,from_track_id,to_track_id,cue_start_seconds,raw_bpm_delta,folded_bpm_delta,octave_fold_factor,harmonic_score,key_shift_semitones,shifted_score,recommended_style"
            .to_string(),
    );

    for t in &report.transitions {
        lines.push(format!(
            "{},{},{},{},{:.3},{:.3},{:.3},{:.2},{},{},{},{}",
            t.from_index,
            t.to_index,
            csv_escape(&t.from_track_id),
            csv_escape(&t.to_track_id),
            t.cue_start_seconds,
            t.raw_bpm_delta,
            t.folded_bpm_delta,
            t.octave_fold_factor,
            t.harmonic.score_0_to_100,
            t.harmonic.recommended_key_shift_semitones,
            t.harmonic.shifted_score_0_to_100,
            style_label(t.recommended_style),
        ));
    }

    lines.join("\n")
}
