pub mod mastering;
pub mod planner;
pub mod preview_ab;
pub mod reference;

use std::sync::Arc;

use unbound_daw_core::acoustic::{DetailedAcousticReport, SpectralBandProfile};
use unbound_daw_core::arrangement::ReferenceAcousticProfile;
use unbound_daw_core::model::Project;
use unbound_daw_core::timebase::{RoundingMode, SampleRate, TickRange};
use unbound_daw_dsp::{DspNodeRegistry, OfflineRenderer, RenderSeed, TempoIntegrator};

use crate::error::McpError;
use crate::service::McpSessionHost;
use crate::telemetry_gate::analyze_stereo_detailed_report;

pub(crate) fn validate_reference_profile(
    profile: &ReferenceAcousticProfile,
) -> Result<(), McpError> {
    if profile.source_hash.trim().is_empty() {
        return Err(McpError::invalid_field(
            "reference_profile.source_hash",
            "source_hash must not be empty",
        ));
    }
    if profile.sample_rate_hz == 0 {
        return Err(McpError::invalid_field(
            "reference_profile.sample_rate_hz",
            "sample_rate_hz must be positive",
        ));
    }
    if !profile.duration_secs.is_finite() || profile.duration_secs <= 0.0 {
        return Err(McpError::invalid_field(
            "reference_profile.duration_secs",
            "duration_secs must be finite and positive",
        ));
    }
    if !profile.integrated_lufs.is_finite()
        || !profile.true_peak_dbtp.is_finite()
        || !profile.lra_lu.is_finite()
    {
        return Err(McpError::invalid_field(
            "reference_profile",
            "acoustic metrics must be finite",
        ));
    }
    Ok(())
}

pub(crate) fn resolve_reference_profile(
    host: &McpSessionHost,
    reference_hash: Option<String>,
    reference_profile: Option<ReferenceAcousticProfile>,
) -> Result<ReferenceAcousticProfile, McpError> {
    match (reference_hash, reference_profile) {
        (Some(hash), None) => host.get_reference_profile(&hash).cloned().ok_or_else(|| {
            McpError::EntityNotFound(format!("reference profile '{hash}' not found"))
        }),
        (None, Some(profile)) => {
            validate_reference_profile(&profile)?;
            Ok(profile)
        }
        (Some(_), Some(_)) => Err(McpError::invalid_params(
            "reference_hash and reference_profile are mutually exclusive",
        )),
        (None, None) => Err(McpError::invalid_params(
            "exactly one of reference_hash or reference_profile must be provided",
        )),
    }
}

pub(crate) fn render_project_detailed_report(
    project: &Arc<Project>,
    sample_rate: SampleRate,
    seed: RenderSeed,
    tick_range: TickRange,
    max_duration_secs: f64,
    registry: &DspNodeRegistry,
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
        let range = project.timebase.tick_range_to_sample_range(
            tick_range,
            sample_rate,
            RoundingMode::Nearest,
        )?;
        (range.start(), range.end())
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
        registry,
    )?;
    Ok(analyze_stereo_detailed_report(
        &buffer.left,
        &buffer.right,
        sample_rate,
    ))
}

pub(crate) fn spectral_profile_from_report(report: &DetailedAcousticReport) -> SpectralBandProfile {
    report.spectral_bands
}

pub(crate) fn compute_spectral_similarity(a: SpectralBandProfile, b: SpectralBandProfile) -> f64 {
    let va = [
        a.sub_bass_dbfs,
        a.bass_dbfs,
        a.low_mid_dbfs,
        a.high_mid_dbfs,
        a.presence_dbfs,
        a.brilliance_dbfs,
    ];
    let vb = [
        b.sub_bass_dbfs,
        b.bass_dbfs,
        b.low_mid_dbfs,
        b.high_mid_dbfs,
        b.presence_dbfs,
        b.brilliance_dbfs,
    ];
    let mut sum_abs = 0.0_f64;
    for (x, y) in va.iter().zip(vb.iter()) {
        sum_abs += (x - y).abs();
    }
    let mean_diff_db = sum_abs / 6.0;
    (1.0 / (1.0 + mean_diff_db / 12.0)).clamp(0.0, 1.0)
}
