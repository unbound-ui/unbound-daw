use std::sync::Arc;

use serde::{Deserialize, Serialize};
use unbound_daw_core::acoustic::{
    AcousticDelta, AcousticGatePolicy, AcousticGateVerdict, DetailedAcousticReport,
    GateVerdictStatus, compute_acoustic_delta,
};
use unbound_daw_core::model::Project;
use unbound_daw_core::timebase::{SampleFrame, SampleRate};
use unbound_daw_dsp::{DspNodeRegistry, OfflineRenderer, RenderSeed};

use crate::telemetry_gate::{analyze_stereo_detailed_report, evaluate_acoustic_gate};

use super::types::{BatchPlanError, PreviewWindowBounds};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AcousticPreviewSnapshot {
    pub sample_rate_hz: u32,
    pub seed: u64,
    pub window: PreviewWindowBounds,
    pub baseline: DetailedAcousticReport,
    pub candidate: DetailedAcousticReport,
    pub baseline_verdict: AcousticGateVerdict,
    pub candidate_verdict: AcousticGateVerdict,
    pub delta: AcousticDelta,
    pub clip_warning_zh: Option<String>,
}

pub fn render_preview_comparison(
    baseline_project: &Arc<Project>,
    candidate_project: &Arc<Project>,
    window: PreviewWindowBounds,
    sample_rate_hz: u32,
    seed: u64,
    policy: &AcousticGatePolicy,
    dsp_registry: &DspNodeRegistry,
) -> Result<AcousticPreviewSnapshot, BatchPlanError> {
    let sample_rate =
        SampleRate::new(sample_rate_hz).map_err(|err| BatchPlanError::Timebase(err.to_string()))?;
    let render_seed = RenderSeed::new(seed);
    let start_frame = SampleFrame::new(window.start_sample);
    let end_frame = SampleFrame::new(window.end_sample);

    let baseline_buf = OfflineRenderer::render_buffer(
        baseline_project,
        sample_rate,
        render_seed,
        start_frame,
        end_frame,
        dsp_registry,
    )
    .map_err(|err| BatchPlanError::OfflineRender(err.to_string()))?;

    let candidate_buf = OfflineRenderer::render_buffer(
        candidate_project,
        sample_rate,
        render_seed,
        start_frame,
        end_frame,
        dsp_registry,
    )
    .map_err(|err| BatchPlanError::OfflineRender(err.to_string()))?;

    let baseline =
        analyze_stereo_detailed_report(&baseline_buf.left, &baseline_buf.right, sample_rate);
    let candidate =
        analyze_stereo_detailed_report(&candidate_buf.left, &candidate_buf.right, sample_rate);
    let baseline_verdict = evaluate_acoustic_gate(&baseline, policy);
    let candidate_verdict = evaluate_acoustic_gate(&candidate, policy);
    let delta = compute_acoustic_delta(&baseline, &candidate);

    let clip_warning_zh = build_clip_warning_zh(&candidate, &candidate_verdict);

    Ok(AcousticPreviewSnapshot {
        sample_rate_hz,
        seed,
        window,
        baseline,
        candidate,
        baseline_verdict,
        candidate_verdict,
        delta,
        clip_warning_zh,
    })
}

fn build_clip_warning_zh(
    candidate: &DetailedAcousticReport,
    verdict: &AcousticGateVerdict,
) -> Option<String> {
    let has_clipping = candidate.clip_ratio > 0.0
        || candidate.true_peak_dbtp > -0.1
        || verdict.status == GateVerdictStatus::Fail;
    if !has_clipping {
        return None;
    }
    Some(format!(
        "声学预演检测到过载或门控未通过：真峰值 {:.2} dBTP，削波率 {:.4}%，状态 {:?}，建议降低增益或启用限幅器后再提交审批。",
        candidate.true_peak_dbtp,
        candidate.clip_ratio * 100.0,
        verdict.status
    ))
}
