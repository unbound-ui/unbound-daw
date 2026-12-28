use unbound_daw_core::acoustic::{AcousticGateProfile, AcousticGateVerdict, GateVerdictStatus};
use unbound_daw_core::audio_to_patch::AudioToPatchCandidateView;
use unbound_daw_core::automix::{
    AutoMixAdjustmentScope, AutoMixCandidateView, AutoMixConfigError, AutoMixMaskingFinding,
    AutoMixProgress, AutoMixSessionSnapshot, AutoMixStage, AutoMixTarget, AutoMixTrackAdjustment,
    AutoMixTrackRole, AutoMixTrackStemSummary, SpectralBandKind,
};
use unbound_daw_core::id::{AutoMixSessionId, PreviewSessionId, ProjectRevision, TrackId};
use unbound_daw_core::patch::{FiniteF64, ParamValue};
use unbound_daw_core::preview::PreviewSlot;

use super::sample_detailed_report;

#[test]
fn automix_contracts_validate_and_roundtrip() {
    let default_target = AutoMixTarget::default();
    assert!(default_target.validate().is_ok());

    let mut bad_lufs = default_target.clone();
    bad_lufs.target_integrated_lufs = f64::NAN;
    assert!(matches!(
        bad_lufs.validate(),
        Err(AutoMixConfigError::InvalidTargetIntegratedLufs(_))
    ));

    let mut bad_peak = default_target.clone();
    bad_peak.max_true_peak_dbtp = 0.0;
    assert!(matches!(
        bad_peak.validate(),
        Err(AutoMixConfigError::InvalidMaxTruePeakDbtp(_))
    ));

    let mut bad_weight = default_target.clone();
    bad_weight.masking_penalty_weight = -0.1;
    assert!(matches!(
        bad_weight.validate(),
        Err(AutoMixConfigError::InvalidWeight {
            field: "masking_penalty_weight",
            ..
        })
    ));

    let report = sample_detailed_report();
    let verdict = AcousticGateVerdict {
        profile: AcousticGateProfile::CleanMix,
        status: GateVerdictStatus::Pass,
        findings: Vec::new(),
    };
    let finding = AutoMixMaskingFinding {
        track_a: TrackId::new(1),
        track_b: TrackId::new(2),
        band: SpectralBandKind::LowMid,
        severity: 0.62,
        overlap_db: 1.5,
        track_a_energy_dbfs: -16.0,
        track_b_energy_dbfs: -17.5,
    };
    let adjustment = AutoMixTrackAdjustment {
        scope: AutoMixAdjustmentScope::TrackGain,
        track_id: Some(TrackId::new(1)),
        bus_id: None,
        send_id: None,
        node_id: None,
        param_key: "gain_db".to_string(),
        before: ParamValue::Float(FiniteF64::new(0.0).unwrap()),
        after: ParamValue::Float(FiniteF64::new(-2.5).unwrap()),
        reason_code: "loudness_balance".to_string(),
    };
    let candidate = AutoMixCandidateView {
        candidate_index: 0,
        iteration: 2,
        loss: 0.18,
        baseline_loss: 0.72,
        improvement_ratio: 0.75,
        confidence: 0.84,
        total_masking_score: 0.4,
        baseline_masking_score: 1.1,
        gate_status: GateVerdictStatus::Pass,
        feasible: true,
        adjustments: vec![adjustment],
        masking_findings: vec![finding.clone()],
        report,
        verdict,
    };
    let snapshot = AutoMixSessionSnapshot {
        session_id: AutoMixSessionId::new(9),
        base_revision: ProjectRevision::new(4),
        stage: AutoMixStage::ReadyForReview,
        target: default_target,
        active_slot: Some(PreviewSlot::CandidateB),
        preview_session_id: Some(PreviewSessionId::new(7)),
        progress: AutoMixProgress {
            completed_iterations: 4,
            max_iterations: 20,
            elapsed_render_secs: 1.25,
            max_total_render_secs: 90.0,
            current_loss: Some(0.18),
            best_loss: Some(0.18),
            best_confidence: Some(0.84),
        },
        baseline_report: Some(report),
        baseline_masking_findings: vec![finding],
        track_stems: vec![AutoMixTrackStemSummary {
            track_id: TrackId::new(1),
            role: AutoMixTrackRole::Lead,
            integrated_lufs: -15.0,
            spectral_bands: report.spectral_bands,
        }],
        best_candidate: Some(candidate.clone()),
        candidates: vec![candidate],
        diff_overlay: None,
        stop_reason: Some("converged".to_string()),
        error_code: None,
        error_message: None,
        applied_revision: None,
        rolled_back_to_revision: None,
    };

    let json = serde_json::to_string(&snapshot).unwrap();
    let decoded: AutoMixSessionSnapshot = serde_json::from_str(&json).unwrap();
    assert_eq!(decoded, snapshot);
}

#[test]
fn audio_to_patch_candidate_view_backward_compatible_json() {
    let report = sample_detailed_report();
    let verdict = AcousticGateVerdict {
        profile: AcousticGateProfile::CleanMix,
        status: GateVerdictStatus::Pass,
        findings: Vec::new(),
    };
    let legacy_json = serde_json::json!({
        "candidate_index": 0,
        "iteration": 1,
        "distance": 0.25,
        "baseline_distance": 0.80,
        "improvement_ratio": 0.6875,
        "confidence": 0.8,
        "gate_status": "pass",
        "feasible": true,
        "param_changes": [],
        "report": report,
        "verdict": verdict
    });
    let decoded: AudioToPatchCandidateView = serde_json::from_value(legacy_json).unwrap();
    assert!(decoded.reference_band_levels.is_empty());
    assert!(decoded.candidate_band_levels.is_empty());
    assert_eq!(decoded.pitch_match_pct, None);
    assert_eq!(decoded.brightness_match_pct, None);
    assert_eq!(decoded.loudness_match_pct, None);
}
