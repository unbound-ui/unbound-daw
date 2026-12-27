use serde::{Deserialize, Serialize};
use unbound_daw_core::timebase::SampleRate;
use unbound_daw_dsp::telemetry::analyze_stereo_slices_detailed;

pub use unbound_daw_core::acoustic::{
    AcousticDelta, AcousticGatePolicy, AcousticGateProfile, AcousticGateVerdict,
    AcousticPolicyError, AcousticReport, BandAssertion, BandAssertions, BandEnergies,
    BandEnergyDeltas, CLEAN_MIX_MAX_LUFS, CLEAN_MIX_MAX_TRUE_PEAK_DBTP, CLEAN_MIX_MIN_LUFS,
    DEFAULT_MAX_DC_OFFSET, DEFAULT_MIN_RMS_DBFS, DetailedAcousticReport, EnvelopeProfile,
    ExportAcousticSummary, ExtendedAcousticFeatures, GateFinding, GateFindingSeverity,
    GateVerdictStatus, PitchEstimate, SATURATED_MAX_CLIP_RATIO, SATURATED_MAX_LUFS,
    SATURATED_MAX_TRUE_PEAK_DBTP, SATURATED_MIN_LUFS, SILENCE_DBFS, SpectralBandProfile,
    compute_acoustic_delta,
};

pub const DEFAULT_MAX_RENDER_DURATION_SECS: f64 = 60.0;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TelemetryRenderOutcome {
    pub target: String,
    pub sample_rate_hz: u32,
    pub seed: u64,
    pub start_tick: u64,
    pub end_tick: u64,
    pub report: DetailedAcousticReport,
    pub verdict: AcousticGateVerdict,
    pub export_summary: ExportAcousticSummary,
    pub compact_loudness: String,
}

impl TelemetryRenderOutcome {
    pub fn new(
        target: impl Into<String>,
        sample_rate_hz: u32,
        seed: u64,
        start_tick: u64,
        end_tick: u64,
        report: DetailedAcousticReport,
        verdict: AcousticGateVerdict,
    ) -> Self {
        let export_summary = ExportAcousticSummary::from_detailed_report(&report, &verdict);
        let compact_loudness = export_summary.format_compact_loudness();
        Self {
            target: target.into(),
            sample_rate_hz,
            seed,
            start_tick,
            end_tick,
            report,
            verdict,
            export_summary,
            compact_loudness,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PreviewAcousticComparison {
    pub sample_rate_hz: u32,
    pub seed: u64,
    pub start_tick: u64,
    pub end_tick: u64,
    pub baseline_a: DetailedAcousticReport,
    pub baseline_verdict: AcousticGateVerdict,
    pub baseline_export_summary: ExportAcousticSummary,
    pub candidate_b: DetailedAcousticReport,
    pub candidate_verdict: AcousticGateVerdict,
    pub candidate_export_summary: ExportAcousticSummary,
    pub delta: AcousticDelta,
}

pub fn evaluate_acoustic_gate(
    report: &DetailedAcousticReport,
    policy: &AcousticGatePolicy,
) -> AcousticGateVerdict {
    policy.evaluate(report)
}

pub fn build_export_acoustic_summary(
    report: &DetailedAcousticReport,
    verdict: &AcousticGateVerdict,
) -> ExportAcousticSummary {
    ExportAcousticSummary::from_detailed_report(report, verdict)
}

pub fn analyze_stereo_detailed_report(
    left: &[f32],
    right: &[f32],
    sample_rate: SampleRate,
) -> DetailedAcousticReport {
    analyze_stereo_slices_detailed(left, right, sample_rate)
}

pub fn extract_extended_acoustic_features(
    left: &[f32],
    right: &[f32],
    sample_rate: SampleRate,
) -> Option<ExtendedAcousticFeatures> {
    analyze_stereo_slices_detailed(left, right, sample_rate).acoustic_features
}
