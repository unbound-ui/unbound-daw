use std::sync::Arc;

use unbound_daw_core::model::Project;
use unbound_daw_core::timebase::{RoundingMode, SampleRate, TickRange};
use unbound_daw_dsp::{OfflineRenderer, RenderSeed, TempoIntegrator};

use crate::error::McpError;
use crate::service::McpSessionHost;
use crate::telemetry_gate::{
    AcousticGatePolicy, DetailedAcousticReport, ExportAcousticSummary, PreviewAcousticComparison,
    TelemetryRenderOutcome, analyze_stereo_detailed_report, compute_acoustic_delta,
    evaluate_acoustic_gate,
};
use crate::tools::telemetry::RenderTarget;

impl McpSessionHost {
    fn render_snapshot_report(
        &self,
        project: &Arc<Project>,
        sample_rate: SampleRate,
        seed: RenderSeed,
        tick_range: TickRange,
        max_duration_secs: f64,
    ) -> Result<DetailedAcousticReport, McpError> {
        let (start_sample, end_sample) = if let Some(tempo_map) = &project.tempo_map {
            let integrator = TempoIntegrator::compile(tempo_map.clone(), sample_rate)
                .map_err(|err| McpError::TelemetryInvalid(format!("invalid tempo map: {err}")))?;
            let start = integrator
                .tick_to_sample(tick_range.start(), RoundingMode::Nearest)
                .map_err(|err| McpError::TelemetryInvalid(format!("invalid tempo map: {err}")))?;
            let end = integrator
                .tick_to_sample(tick_range.end(), RoundingMode::Nearest)
                .map_err(|err| McpError::TelemetryInvalid(format!("invalid tempo map: {err}")))?;
            (start, end)
        } else {
            let sample_range = project.timebase.tick_range_to_sample_range(
                tick_range,
                sample_rate,
                RoundingMode::Nearest,
            )?;
            (sample_range.start(), sample_range.end())
        };

        let frame_count = end_sample.get().saturating_sub(start_sample.get());
        if frame_count == 0 {
            return Err(McpError::TelemetryInvalid(
                "render sample range resolved to zero frames".to_string(),
            ));
        }
        let duration_secs = (frame_count as f64) / (sample_rate.get() as f64);
        if duration_secs > max_duration_secs {
            return Err(McpError::TelemetryInvalid(format!(
                "render duration {duration_secs:.3}s exceeds limit {max_duration_secs:.3}s"
            )));
        }
        let buffer = OfflineRenderer::render_buffer(
            project,
            sample_rate,
            seed,
            start_sample,
            end_sample,
            &self.registry,
        )?;
        Ok(analyze_stereo_detailed_report(
            &buffer.left,
            &buffer.right,
            sample_rate,
        ))
    }

    pub fn render_telemetry(
        &mut self,
        target: RenderTarget,
        sample_rate: SampleRate,
        seed: RenderSeed,
        tick_range: TickRange,
        max_duration_secs: f64,
        policy: &AcousticGatePolicy,
    ) -> Result<TelemetryRenderOutcome, McpError> {
        let snapshot = match target {
            RenderTarget::Current => self.bus.snapshot(),
            RenderTarget::PreviewA => self
                .active_preview
                .as_ref()
                .ok_or(McpError::PreviewSessionMissing)?
                .baseline_snapshot(),
            RenderTarget::PreviewB => self
                .active_preview
                .as_ref()
                .ok_or(McpError::PreviewSessionMissing)?
                .candidate_snapshot(),
        };

        let report = self.render_snapshot_report(
            &snapshot,
            sample_rate,
            seed,
            tick_range,
            max_duration_secs,
        )?;
        let verdict = evaluate_acoustic_gate(&report, policy);
        let outcome = TelemetryRenderOutcome::new(
            target.as_str(),
            sample_rate.get(),
            seed.get(),
            tick_range.start().get(),
            tick_range.end().get(),
            report,
            verdict,
        );
        self.last_telemetry = Some(outcome.clone());
        Ok(outcome)
    }

    pub fn compare_preview_acoustics(
        &mut self,
        sample_rate: SampleRate,
        seed: RenderSeed,
        tick_range: TickRange,
        max_duration_secs: f64,
        policy: &AcousticGatePolicy,
    ) -> Result<PreviewAcousticComparison, McpError> {
        let session = self
            .active_preview
            .as_ref()
            .ok_or(McpError::PreviewSessionMissing)?;
        let baseline_snapshot = session.baseline_snapshot();
        let candidate_snapshot = session.candidate_snapshot();

        let baseline_a = self.render_snapshot_report(
            &baseline_snapshot,
            sample_rate,
            seed,
            tick_range,
            max_duration_secs,
        )?;
        let candidate_b = self.render_snapshot_report(
            &candidate_snapshot,
            sample_rate,
            seed,
            tick_range,
            max_duration_secs,
        )?;
        let baseline_verdict = evaluate_acoustic_gate(&baseline_a, policy);
        let candidate_verdict = evaluate_acoustic_gate(&candidate_b, policy);
        let baseline_export_summary =
            ExportAcousticSummary::from_detailed_report(&baseline_a, &baseline_verdict);
        let candidate_export_summary =
            ExportAcousticSummary::from_detailed_report(&candidate_b, &candidate_verdict);
        let delta = compute_acoustic_delta(&baseline_a, &candidate_b);

        self.last_telemetry = Some(TelemetryRenderOutcome::new(
            RenderTarget::PreviewB.as_str(),
            sample_rate.get(),
            seed.get(),
            tick_range.start().get(),
            tick_range.end().get(),
            candidate_b,
            candidate_verdict.clone(),
        ));

        Ok(PreviewAcousticComparison {
            sample_rate_hz: sample_rate.get(),
            seed: seed.get(),
            start_tick: tick_range.start().get(),
            end_tick: tick_range.end().get(),
            baseline_a,
            baseline_verdict,
            baseline_export_summary,
            candidate_b,
            candidate_verdict,
            candidate_export_summary,
            delta,
        })
    }
}
