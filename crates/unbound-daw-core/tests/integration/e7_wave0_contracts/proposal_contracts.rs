use unbound_daw_core::{
    AcousticDelta, ArrangementAction, ArrangementError, ArrangementProposalDiff,
    ArrangementTrackSuggestion, AutoMixTrackRole, BandEnergies, BandEnergyDeltas, BeatUnit,
    ExportAcousticSummary, FiniteF64, GateFinding, GateFindingSeverity, GateVerdictStatus,
    MAX_MASTERING_TRUE_PEAK_CEILING_DBTP, MasteringParamChange, MasteringProposalDiff,
    MasteringStageProposal, ParamValue, ProjectRevision, ProposalAbPreviewMetrics, ProposalId,
    ProposalKind, ProposalStatus, ReferenceAcousticProfile, ReferenceSectionEnvelope,
    SpectralBandKind, SpectralBandProfile, TempoMap, TempoMapWriteDiff, Timebase, TrackId,
};

use super::{bpm, roundtrip, ts};

#[test]
fn arrangement_and_mastering_proposal_contracts_and_ceiling_invariant() {
    assert_eq!(ProposalId::new(0), Err(ArrangementError::ZeroProposalId));
    let proposal_id = ProposalId::new(42).unwrap();
    assert_eq!(ProposalStatus::default(), ProposalStatus::Draft);
    assert_eq!(
        serde_json::to_string(&ProposalKind::Mastering).unwrap(),
        "\"mastering\""
    );

    let profile = ReferenceAcousticProfile {
        source_hash: "sha256:abcdef0123456789".to_string(),
        sample_rate_hz: 48_000,
        duration_secs: 180.5,
        integrated_lufs: -12.4,
        true_peak_dbtp: -1.2,
        lra_lu: 6.5,
        spectral_profile: SpectralBandProfile::silence(),
        sections: vec![ReferenceSectionEnvelope {
            start_bar: 1,
            end_bar: 9,
            rms_lufs: -14.0,
            crest_db: 9.5,
            band_energies: BandEnergies {
                low_dbfs: -18.0,
                mid_dbfs: -16.0,
                high_dbfs: -22.0,
            },
            density_score_milli: 640,
        }],
        estimated_bpm_milli: Some(124_000),
    };
    roundtrip(&profile);

    let arrangement = ArrangementProposalDiff {
        proposal_id,
        base_revision: ProjectRevision::new(3),
        reference_hash: profile.source_hash.clone(),
        suggestions: vec![ArrangementTrackSuggestion {
            track_id: TrackId::new(1),
            role: AutoMixTrackRole::Pad,
            actions: vec![
                ArrangementAction::AdjustTrackGainDb { delta_db: -2.0 },
                ArrangementAction::CarveSpectralBand {
                    band: SpectralBandKind::LowMid,
                    gain_delta_db: -1.5,
                },
            ],
            rationale: "clear low-mid space".to_string(),
        }],
        commands: Vec::new(),
        expected_band_deltas: BandEnergyDeltas {
            low_dbfs: -0.5,
            mid_dbfs: -1.2,
            high_dbfs: 0.2,
        },
        safety_findings: Vec::new(),
    };
    roundtrip(&arrangement);

    let mut mastering = MasteringProposalDiff {
        proposal_id,
        base_revision: ProjectRevision::new(3),
        reference_hash: profile.source_hash.clone(),
        stages: vec![MasteringStageProposal {
            stage_name: "Limiter".to_string(),
            node_kind: "fx.soft_limiter".to_string(),
            changes: vec![MasteringParamChange {
                param_key: "ceiling_db".to_string(),
                before: ParamValue::Float(FiniteF64::new(-0.3).unwrap()),
                after: ParamValue::Float(FiniteF64::new(-1.0).unwrap()),
            }],
            rationale: "enforce true peak ceiling".to_string(),
        }],
        commands: Vec::new(),
        target_lufs: -14.0,
        true_peak_ceiling_dbtp: MAX_MASTERING_TRUE_PEAK_CEILING_DBTP,
        safety_findings: vec![GateFinding {
            code: "TP_OK".to_string(),
            severity: GateFindingSeverity::Warning,
            metric: "true_peak_dbtp".to_string(),
            actual: -1.0,
            limit: -1.0,
            message: "within ceiling".to_string(),
        }],
    };
    assert!(mastering.validate().is_ok());
    mastering.true_peak_ceiling_dbtp = -0.9;
    assert!(matches!(
        mastering.validate(),
        Err(ArrangementError::InvalidTruePeakCeilingDbtp(_))
    ));
    mastering.true_peak_ceiling_dbtp = f64::NAN;
    assert!(matches!(
        mastering.validate(),
        Err(ArrangementError::InvalidTruePeakCeilingDbtp(_))
    ));

    let summary = ExportAcousticSummary {
        sample_rate_hz: 48_000,
        frame_count: 96_000,
        integrated_lufs: -14.0,
        lufs_gated: true,
        true_peak_dbtp: -1.1,
        sample_peak_dbfs: -1.2,
        rms_dbfs: -16.0,
        clip_sample_count: 0,
        nan_inf_count: 0,
        gate_status: GateVerdictStatus::Pass,
    };
    let preview = ProposalAbPreviewMetrics {
        proposal_id,
        baseline: summary,
        candidate: summary,
        delta: AcousticDelta {
            delta_integrated_lufs: 0.0,
            delta_true_peak_dbtp: 0.0,
            delta_rms_dbfs: 0.0,
            delta_clip_sample_count: 0,
            delta_band_energies: BandEnergyDeltas {
                low_dbfs: 0.0,
                mid_dbfs: 0.0,
                high_dbfs: 0.0,
            },
        },
        gate_passed: true,
        findings: Vec::new(),
    };
    roundtrip(&preview);
    let map = TempoMap::constant(Timebase::new(bpm(120_000), ts(4, BeatUnit::Quarter)));
    assert!(TempoMapWriteDiff::compute(map.clone(), map).is_empty());
}
