use std::path::{Component, Path};
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use unbound_daw_core::acoustic::SpectralBandProfile;
use unbound_daw_core::model::Project;
use unbound_daw_core::timebase::{RoundingMode, SampleRate, TickRange};
use unbound_daw_dsp::audio_clip::AudioAssetStore;
use unbound_daw_dsp::offline::{OfflineRenderer, read_wav_stereo};
use unbound_daw_dsp::{
    DspNodeRegistry, ReferenceWavImportConfig, RenderSeed, TempoIntegrator, import_reference_wav,
};

use crate::error::McpError;
use crate::telemetry_gate::analyze_stereo_detailed_report;

const BAND_CENTERS_HZ: [f64; 6] = [40.0, 125.0, 375.0, 1_100.0, 3_500.0, 10_000.0];
const MAX_INLINE_DURATION_SECS: f64 = 120.0;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RefAcousticProfile {
    pub source_hash: String,
    pub sample_rate_hz: u32,
    pub duration_secs: f64,
    pub spectral_bands: SpectralBandProfile,
    pub spectral_tilt_db_per_oct: f64,
    pub integrated_lufs: f64,
    pub lufs_gated: bool,
    pub true_peak_dbtp: f64,
    pub lra_lu: f64,
    pub crest_factor_db: f64,
    pub rms_dbfs: f64,
    pub peak_dbfs: f64,
    pub stereo_correlation: f64,
    pub mid_side_ratio_db: f64,
    pub stereo_width: f64,
    pub nan_inf_count: u64,
    pub clip_sample_count: u64,
}

pub fn validate_safe_wav_path(path: &Path, field: &str) -> Result<(), McpError> {
    if path.as_os_str().is_empty() {
        return Err(McpError::invalid_field(field, "path must not be empty"));
    }
    for component in path.components() {
        if matches!(component, Component::ParentDir) {
            return Err(McpError::invalid_field(
                field,
                "path must not contain parent directory traversal ('..')",
            ));
        }
    }
    Ok(())
}

pub fn load_stereo_wav(path: &Path) -> Result<(Vec<f32>, Vec<f32>, SampleRate), McpError> {
    validate_safe_wav_path(path, "source.path")?;
    if let Ok((sr, left, right)) = read_wav_stereo(path) {
        return Ok((left, right, sr));
    }
    let imported = import_reference_wav(path, &ReferenceWavImportConfig::default())
        .map_err(|err| McpError::TelemetryInvalid(format!("failed to import wav: {err}")))?;
    let sr = SampleRate::new(imported.meta.analysis_sample_rate_hz).map_err(|err| {
        McpError::TelemetryInvalid(format!("invalid analyzed sample rate: {err}"))
    })?;
    let left = imported.mono_samples.clone();
    Ok((left, imported.mono_samples, sr))
}

pub fn render_project_pcm(
    project: &Arc<Project>,
    sample_rate: SampleRate,
    seed: RenderSeed,
    tick_range: TickRange,
    max_duration_secs: f64,
    registry: &DspNodeRegistry,
    assets: &AudioAssetStore,
) -> Result<(Vec<f32>, Vec<f32>), McpError> {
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
    let duration_secs = (frame_count as f64) / f64::from(sample_rate.get());
    if duration_secs > max_duration_secs {
        return Err(McpError::TelemetryInvalid(format!(
            "render duration {duration_secs:.3}s exceeds limit {max_duration_secs:.3}s"
        )));
    }
    let buffer = OfflineRenderer::render_buffer_with_assets(
        project,
        sample_rate,
        seed,
        start_sample,
        end_sample,
        registry,
        assets,
    )?;
    Ok((buffer.left, buffer.right))
}

fn compute_pcm_fnv1a_hash(left: &[f32], right: &[f32], sample_rate_hz: u32) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let prime: u64 = 0x0100_0000_01b3;
    let mut mix = |bytes: &[u8]| {
        for &byte in bytes {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(prime);
        }
    };
    mix(&sample_rate_hz.to_le_bytes());
    mix(&(left.len() as u64).to_le_bytes());
    for (&l, &r) in left.iter().zip(right.iter()) {
        mix(&l.to_bits().to_le_bytes());
        mix(&r.to_bits().to_le_bytes());
    }
    format!("{hash:016x}")
}

fn compute_spectral_tilt_db_per_oct(bands: SpectralBandProfile) -> f64 {
    let ys = [
        bands.sub_bass_dbfs,
        bands.bass_dbfs,
        bands.low_mid_dbfs,
        bands.high_mid_dbfs,
        bands.presence_dbfs,
        bands.brilliance_dbfs,
    ];
    let mut xs = [0.0_f64; 6];
    let mut sum_x = 0.0_f64;
    let mut sum_y = 0.0_f64;
    let mut count = 0.0_f64;
    for i in 0..6 {
        if ys[i].is_finite() {
            let x = BAND_CENTERS_HZ[i].log2();
            xs[i] = x;
            sum_x += x;
            sum_y += ys[i];
            count += 1.0;
        }
    }
    if count < 2.0 {
        return 0.0;
    }
    let mean_x = sum_x / count;
    let mean_y = sum_y / count;
    let mut num = 0.0_f64;
    let mut den = 0.0_f64;
    for i in 0..6 {
        if ys[i].is_finite() {
            let dx = xs[i] - mean_x;
            num += dx * (ys[i] - mean_y);
            den += dx * dx;
        }
    }
    if den.abs() <= 1e-12 {
        0.0
    } else {
        (num / den).clamp(-24.0, 24.0)
    }
}

fn compute_windowed_lra_lu(left: &[f32], right: &[f32], sample_rate: SampleRate) -> f64 {
    let target_win = ((f64::from(sample_rate.get()) * 0.4).round() as usize).max(256);
    let win = target_win.min(left.len() / 2).max(256);
    if left.len() < win * 2 {
        return 0.0;
    }
    let hop = (win / 2).max(128);
    let mut lufs_samples = Vec::new();
    let mut idx = 0usize;
    while idx + win <= left.len() {
        let rep = analyze_stereo_detailed_report(
            &left[idx..idx + win],
            &right[idx..idx + win],
            sample_rate,
        );
        if rep.integrated_lufs.is_finite() && rep.integrated_lufs > -70.0 {
            lufs_samples.push(rep.integrated_lufs);
        }
        idx += hop;
    }
    if lufs_samples.len() < 2 {
        return 0.0;
    }
    lufs_samples.sort_by(f64::total_cmp);
    let n = lufs_samples.len();
    let p10_idx = ((n - 1) as f64 * 0.10).round() as usize;
    let p95_idx = ((n - 1) as f64 * 0.95).round() as usize;
    (lufs_samples[p95_idx] - lufs_samples[p10_idx]).clamp(0.0, 40.0)
}

fn compute_stereo_metrics(left: &[f32], right: &[f32]) -> (f64, f64, f64) {
    let n = left.len().min(right.len());
    if n == 0 {
        return (1.0, 60.0, 0.0);
    }
    let mut sum_lr = 0.0_f64;
    let mut sum_ll = 0.0_f64;
    let mut sum_rr = 0.0_f64;
    let mut sum_mid_sq = 0.0_f64;
    let mut sum_side_sq = 0.0_f64;
    for (&l_raw, &r_raw) in left.iter().zip(right.iter()) {
        let l = f64::from(l_raw);
        let r = f64::from(r_raw);
        sum_lr += l * r;
        sum_ll += l * l;
        sum_rr += r * r;
        let mid = 0.5 * (l + r);
        let side = 0.5 * (l - r);
        sum_mid_sq += mid * mid;
        sum_side_sq += side * side;
    }
    let denom = (sum_ll * sum_rr).sqrt();
    let correlation = if denom > 1e-12 {
        (sum_lr / denom).clamp(-1.0, 1.0)
    } else {
        0.0
    };
    let rms_mid = (sum_mid_sq / (n as f64)).sqrt();
    let rms_side = (sum_side_sq / (n as f64)).sqrt();
    let mid_side_ratio_db =
        (20.0 * ((rms_mid + 1e-9) / (rms_side + 1e-9)).log10()).clamp(-60.0, 60.0);
    let stereo_width = if rms_mid + rms_side > 1e-12 {
        (rms_side / (rms_mid + rms_side)).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (correlation, mid_side_ratio_db, stereo_width)
}

pub fn extract_profile_from_pcm(
    left: &[f32],
    right: &[f32],
    sample_rate: SampleRate,
) -> Result<RefAcousticProfile, McpError> {
    if left.is_empty() || left.len() != right.len() {
        return Err(McpError::invalid_field(
            "source",
            "pcm left and right must be non-empty and equal length",
        ));
    }
    if left.iter().chain(right.iter()).any(|s| !s.is_finite()) {
        return Err(McpError::invalid_field(
            "source",
            "pcm samples must all be finite",
        ));
    }
    let duration_secs = (left.len() as f64) / f64::from(sample_rate.get());
    if duration_secs > MAX_INLINE_DURATION_SECS {
        return Err(McpError::TelemetryInvalid(format!(
            "audio duration {duration_secs:.2}s exceeds {MAX_INLINE_DURATION_SECS:.1}s"
        )));
    }
    let report = analyze_stereo_detailed_report(left, right, sample_rate);
    let spectral_tilt_db_per_oct = compute_spectral_tilt_db_per_oct(report.spectral_bands);
    let lra_lu = compute_windowed_lra_lu(left, right, sample_rate);
    let crest_factor_db = if report.core.peak_dbfs.is_finite() && report.core.rms_dbfs.is_finite() {
        (report.core.peak_dbfs - report.core.rms_dbfs).max(0.0)
    } else {
        0.0
    };
    let (stereo_correlation, mid_side_ratio_db, stereo_width) = compute_stereo_metrics(left, right);
    let source_hash = compute_pcm_fnv1a_hash(left, right, sample_rate.get());

    Ok(RefAcousticProfile {
        source_hash,
        sample_rate_hz: sample_rate.get(),
        duration_secs,
        spectral_bands: report.spectral_bands,
        spectral_tilt_db_per_oct,
        integrated_lufs: report.integrated_lufs,
        lufs_gated: report.lufs_gated,
        true_peak_dbtp: report.true_peak_dbtp,
        lra_lu,
        crest_factor_db,
        rms_dbfs: report.core.rms_dbfs,
        peak_dbfs: report.core.peak_dbfs,
        stereo_correlation,
        mid_side_ratio_db,
        stereo_width,
        nan_inf_count: report.core.nan_inf_count,
        clip_sample_count: report.core.clip_sample_count,
    })
}
