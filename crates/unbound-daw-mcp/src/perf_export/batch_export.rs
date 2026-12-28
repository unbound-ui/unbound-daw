use std::collections::BTreeSet;
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use unbound_app::control_plane::{CancellationToken, JobProgressReporter};
use unbound_daw_core::id::TrackId;
use unbound_daw_core::model::Project;
use unbound_daw_core::persistence::write_bytes_atomic;
use unbound_daw_core::timebase::{SampleFrame, SampleRate};
use unbound_daw_dsp::RenderSeed;
use unbound_daw_dsp::audio_clip::AudioAssetStore;
use unbound_daw_dsp::freeze::{compute_wav_sha256_hex, encode_stereo_f32_wav_bytes};
use unbound_daw_dsp::offline::OfflineRenderer;
use unbound_daw_dsp::registry::DspNodeRegistry;
use unbound_daw_dsp::telemetry::analyze_stereo_slices_detailed;

use crate::error::McpError;

const MAX_EXPORT_DURATION_SECS: f64 = 60.0;
const DEFAULT_TARGET_LUFS: f64 = -14.0;
const DEFAULT_MAX_TRUE_PEAK_DBTP: f64 = -1.0;
const MAX_ABS_DC_OFFSET: f64 = 0.02;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StemExportMode {
    #[default]
    AllTracks,
    SelectedTracks,
    MasterOnly,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StemExportOptions {
    pub output_dir: PathBuf,
    pub export_mode: StemExportMode,
    pub track_ids: Vec<TrackId>,
    pub include_master: bool,
    pub sample_rate_hz: u32,
    pub duration_secs: f64,
    pub target_lufs: f64,
    pub max_true_peak_dbtp: f64,
    pub seed: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct OfflineMixdownOptions {
    pub output_path: PathBuf,
    pub sample_rate_hz: u32,
    pub duration_secs: f64,
    pub target_lufs: f64,
    pub max_true_peak_dbtp: f64,
    pub seed: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExportedStemAudit {
    pub kind: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub track_id: Option<TrackId>,
    pub label: String,
    pub file_path: String,
    pub byte_len: usize,
    pub sha256: String,
    pub integrated_lufs: f64,
    pub lufs_gated: bool,
    pub true_peak_dbtp: f64,
    pub rms_dbfs: f64,
    pub peak_dbfs: f64,
    pub dc_offset_l: f64,
    pub dc_offset_r: f64,
    pub clip_sample_count: u64,
    pub nan_inf_count: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target_lufs_delta_db: Option<f64>,
    pub passed: bool,
    pub findings: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BatchStemDeliveryReport {
    pub output_dir: String,
    pub export_mode: StemExportMode,
    pub sample_rate_hz: u32,
    pub total_frames: usize,
    pub target_lufs: f64,
    pub max_true_peak_dbtp: f64,
    pub files_written: usize,
    pub total_bytes: usize,
    pub all_passed: bool,
    pub stems: Vec<ExportedStemAudit>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OfflineMixdownReport {
    pub output_path: String,
    pub sample_rate_hz: u32,
    pub total_frames: usize,
    pub target_lufs: f64,
    pub max_true_peak_dbtp: f64,
    pub passed: bool,
    pub mixdown: ExportedStemAudit,
}

pub fn default_target_lufs() -> f64 {
    DEFAULT_TARGET_LUFS
}

pub fn default_max_true_peak_dbtp() -> f64 {
    DEFAULT_MAX_TRUE_PEAK_DBTP
}

fn validate_safe_path(path: &Path, field: &str) -> Result<(), McpError> {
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

fn validate_export_audio_params(
    sample_rate_hz: u32,
    duration_secs: f64,
    target_lufs: f64,
    max_true_peak_dbtp: f64,
) -> Result<(SampleRate, usize), McpError> {
    let sample_rate = SampleRate::new(sample_rate_hz)?;
    if !duration_secs.is_finite()
        || duration_secs <= 0.0
        || duration_secs > MAX_EXPORT_DURATION_SECS
    {
        return Err(McpError::invalid_field(
            "duration_secs",
            format!("duration_secs must be finite and in (0, {MAX_EXPORT_DURATION_SECS}]"),
        ));
    }
    if !target_lufs.is_finite() || target_lufs > 0.0 || target_lufs < -60.0 {
        return Err(McpError::invalid_field(
            "target_lufs",
            "target_lufs must be finite and in [-60.0, 0.0]",
        ));
    }
    if !max_true_peak_dbtp.is_finite() || max_true_peak_dbtp > 6.0 || max_true_peak_dbtp < -24.0 {
        return Err(McpError::invalid_field(
            "max_true_peak_dbtp",
            "max_true_peak_dbtp must be finite and in [-24.0, 6.0]",
        ));
    }
    let total_frames = (duration_secs * sample_rate.get() as f64).round() as usize;
    if total_frames == 0 {
        return Err(McpError::invalid_field(
            "duration_secs",
            "duration_secs must produce at least one sample frame",
        ));
    }
    Ok((sample_rate, total_frames))
}

pub fn validate_stem_export_options(
    project: &Arc<Project>,
    options: &StemExportOptions,
) -> Result<(SampleRate, usize, BTreeSet<TrackId>), McpError> {
    validate_safe_path(&options.output_dir, "output_dir")?;
    let (sample_rate, total_frames) = validate_export_audio_params(
        options.sample_rate_hz,
        options.duration_secs,
        options.target_lufs,
        options.max_true_peak_dbtp,
    )?;

    let selected_ids: BTreeSet<TrackId> = match options.export_mode {
        StemExportMode::AllTracks => project.tracks.keys().copied().collect(),
        StemExportMode::SelectedTracks => {
            if options.track_ids.is_empty() {
                return Err(McpError::invalid_field(
                    "track_ids",
                    "track_ids must not be empty when export_mode is selected_tracks",
                ));
            }
            for &id in &options.track_ids {
                if !project.tracks.contains_key(&id) {
                    return Err(McpError::EntityNotFound(format!(
                        "track {} not found",
                        id.get()
                    )));
                }
            }
            options.track_ids.iter().copied().collect()
        }
        StemExportMode::MasterOnly => BTreeSet::new(),
    };

    Ok((sample_rate, total_frames, selected_ids))
}

pub fn validate_offline_mixdown_options(
    options: &OfflineMixdownOptions,
) -> Result<(SampleRate, usize), McpError> {
    validate_safe_path(&options.output_path, "output_path")?;
    if options.output_path.file_name().is_none() {
        return Err(McpError::invalid_field(
            "output_path",
            "output_path must include a file name",
        ));
    }
    validate_export_audio_params(
        options.sample_rate_hz,
        options.duration_secs,
        options.target_lufs,
        options.max_true_peak_dbtp,
    )
}

fn sanitize_file_stem(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        if ch.is_ascii_alphanumeric() || ch == '_' || ch == '-' {
            out.push(ch.to_ascii_lowercase());
        } else if ch.is_whitespace() {
            out.push('_');
        }
    }
    let trimmed = out.trim_matches('_');
    if trimmed.is_empty() {
        "track".to_string()
    } else {
        trimmed.to_string()
    }
}

#[allow(clippy::too_many_arguments)]
fn write_and_audit_wav_path(
    file_path: &Path,
    kind: &str,
    track_id: Option<TrackId>,
    label: &str,
    sample_rate: SampleRate,
    left: &[f32],
    right: &[f32],
    target_lufs: f64,
    max_true_peak_dbtp: f64,
) -> Result<ExportedStemAudit, McpError> {
    let wav_bytes = encode_stereo_f32_wav_bytes(sample_rate, left, right)
        .map_err(|err| McpError::Internal(err.to_string()))?;
    let sha256 = compute_wav_sha256_hex(&wav_bytes);
    write_bytes_atomic(file_path, &wav_bytes).map_err(|err| {
        McpError::Internal(format!("failed to write {}: {err}", file_path.display()))
    })?;

    let report = analyze_stereo_slices_detailed(left, right, sample_rate);
    let mut findings = Vec::new();
    if report.core.nan_inf_count > 0 {
        findings.push(format!(
            "detected {} NaN/Inf samples",
            report.core.nan_inf_count
        ));
    }
    if report.core.clip_sample_count > 0 {
        findings.push(format!(
            "detected {} clipped samples",
            report.core.clip_sample_count
        ));
    }
    if report.true_peak_dbtp > max_true_peak_dbtp {
        findings.push(format!(
            "true peak {:.2} dBTP exceeds limit {:.2} dBTP",
            report.true_peak_dbtp, max_true_peak_dbtp
        ));
    }
    if report.core.dc_offset_l.abs() > MAX_ABS_DC_OFFSET
        || report.core.dc_offset_r.abs() > MAX_ABS_DC_OFFSET
    {
        findings.push(format!(
            "DC offset (L={:.4}, R={:.4}) exceeds {:.4}",
            report.core.dc_offset_l, report.core.dc_offset_r, MAX_ABS_DC_OFFSET
        ));
    }

    let target_lufs_delta_db = if report.lufs_gated {
        Some(report.integrated_lufs - target_lufs)
    } else {
        None
    };

    let passed = findings.is_empty();

    Ok(ExportedStemAudit {
        kind: kind.to_string(),
        track_id,
        label: label.to_string(),
        file_path: file_path.to_string_lossy().to_string(),
        byte_len: wav_bytes.len(),
        sha256,
        integrated_lufs: report.integrated_lufs,
        lufs_gated: report.lufs_gated,
        true_peak_dbtp: report.true_peak_dbtp,
        rms_dbfs: report.core.rms_dbfs,
        peak_dbfs: report.core.peak_dbfs,
        dc_offset_l: report.core.dc_offset_l,
        dc_offset_r: report.core.dc_offset_r,
        clip_sample_count: report.core.clip_sample_count,
        nan_inf_count: report.core.nan_inf_count,
        target_lufs_delta_db,
        passed,
        findings,
    })
}

fn check_cancelled(cancel: Option<&CancellationToken>) -> Result<(), McpError> {
    if cancel.is_some_and(CancellationToken::is_cancelled) {
        return Err(McpError::Internal("export job cancelled".to_string()));
    }
    Ok(())
}

pub fn execute_batch_stem_export(
    project: &Arc<Project>,
    registry: &DspNodeRegistry,
    options: StemExportOptions,
) -> Result<BatchStemDeliveryReport, McpError> {
    execute_batch_stem_export_with_progress(project, registry, options, None, None)
}

pub fn execute_batch_stem_export_with_progress(
    project: &Arc<Project>,
    registry: &DspNodeRegistry,
    options: StemExportOptions,
    cancel: Option<&CancellationToken>,
    progress: Option<&JobProgressReporter>,
) -> Result<BatchStemDeliveryReport, McpError> {
    let (sample_rate, total_frames, selected_ids) =
        validate_stem_export_options(project, &options)?;
    check_cancelled(cancel)?;

    let assets = AudioAssetStore::new();
    let seed = RenderSeed::new(options.seed);
    let start = SampleFrame::new(0);
    let end = SampleFrame::new(total_frames as u64);

    let export_master = options.export_mode == StemExportMode::MasterOnly || options.include_master;
    let total_steps = selected_ids.len() + usize::from(export_master);
    let mut completed_steps = 0usize;

    if let Some(reporter) = progress {
        reporter.report(
            0.0,
            Some("preparing".to_string()),
            Some(format!("preparing {total_steps} export unit(s)")),
        );
    }

    let mut stems = Vec::new();
    let mut total_bytes = 0usize;

    for &track_id in &selected_ids {
        check_cancelled(cancel)?;
        let track_name = project
            .tracks
            .get(&track_id)
            .ok_or_else(|| McpError::EntityNotFound(format!("track {} not found", track_id.get())))?
            .name
            .as_str()
            .to_string();

        let mut isolated = project.as_ref().clone();
        for track in isolated.tracks.values_mut() {
            if track.id == track_id {
                track.mute = false;
                track.solo = true;
            } else {
                track.mute = true;
                track.solo = false;
            }
        }
        let isolated_arc = Arc::new(isolated);
        let rendered = OfflineRenderer::render_buffer_with_assets(
            &isolated_arc,
            sample_rate,
            seed,
            start,
            end,
            registry,
            &assets,
        )?;
        check_cancelled(cancel)?;
        let file_name = format!(
            "stem_{}_{}.wav",
            track_id.get(),
            sanitize_file_stem(&track_name)
        );
        let file_path = options.output_dir.join(&file_name);
        let audit = write_and_audit_wav_path(
            &file_path,
            "track_stem",
            Some(track_id),
            &track_name,
            sample_rate,
            &rendered.left,
            &rendered.right,
            options.target_lufs,
            options.max_true_peak_dbtp,
        )?;
        total_bytes += audit.byte_len;
        stems.push(audit);

        completed_steps += 1;
        if let Some(reporter) = progress {
            let ratio = if total_steps > 0 {
                completed_steps as f32 / total_steps as f32
            } else {
                1.0
            };
            reporter.report(
                ratio,
                Some("rendering_stems".to_string()),
                Some(format!(
                    "exported stem {completed_steps}/{total_steps}: {track_name}"
                )),
            );
        }
    }

    if export_master {
        check_cancelled(cancel)?;
        let rendered = OfflineRenderer::render_buffer_with_assets(
            project,
            sample_rate,
            seed,
            start,
            end,
            registry,
            &assets,
        )?;
        check_cancelled(cancel)?;
        let file_path = options.output_dir.join("master.wav");
        let audit = write_and_audit_wav_path(
            &file_path,
            "master",
            None,
            "Master",
            sample_rate,
            &rendered.left,
            &rendered.right,
            options.target_lufs,
            options.max_true_peak_dbtp,
        )?;
        total_bytes += audit.byte_len;
        stems.push(audit);

        completed_steps += 1;
        if let Some(reporter) = progress {
            let ratio = if total_steps > 0 {
                completed_steps as f32 / total_steps as f32
            } else {
                1.0
            };
            reporter.report(
                ratio,
                Some("rendering_master".to_string()),
                Some(format!("exported master {completed_steps}/{total_steps}")),
            );
        }
    }

    if let Some(reporter) = progress {
        reporter.report(
            1.0,
            Some("completed".to_string()),
            Some(format!("exported {} file(s)", stems.len())),
        );
    }

    let all_passed = stems.iter().all(|item| item.passed);

    Ok(BatchStemDeliveryReport {
        output_dir: options.output_dir.to_string_lossy().to_string(),
        export_mode: options.export_mode,
        sample_rate_hz: sample_rate.get(),
        total_frames,
        target_lufs: options.target_lufs,
        max_true_peak_dbtp: options.max_true_peak_dbtp,
        files_written: stems.len(),
        total_bytes,
        all_passed,
        stems,
    })
}

pub fn execute_offline_mixdown(
    project: &Arc<Project>,
    registry: &DspNodeRegistry,
    options: OfflineMixdownOptions,
) -> Result<OfflineMixdownReport, McpError> {
    execute_offline_mixdown_with_progress(project, registry, options, None, None)
}

pub fn execute_offline_mixdown_with_progress(
    project: &Arc<Project>,
    registry: &DspNodeRegistry,
    options: OfflineMixdownOptions,
    cancel: Option<&CancellationToken>,
    progress: Option<&JobProgressReporter>,
) -> Result<OfflineMixdownReport, McpError> {
    let (sample_rate, total_frames) = validate_offline_mixdown_options(&options)?;
    check_cancelled(cancel)?;

    if let Some(reporter) = progress {
        reporter.report(
            0.1,
            Some("rendering_mixdown".to_string()),
            Some("rendering offline stereo mixdown".to_string()),
        );
    }

    let assets = AudioAssetStore::new();
    let seed = RenderSeed::new(options.seed);
    let start = SampleFrame::new(0);
    let end = SampleFrame::new(total_frames as u64);

    let rendered = OfflineRenderer::render_buffer_with_assets(
        project,
        sample_rate,
        seed,
        start,
        end,
        registry,
        &assets,
    )?;
    check_cancelled(cancel)?;

    if let Some(reporter) = progress {
        reporter.report(
            0.75,
            Some("writing_wav".to_string()),
            Some("encoding WAV and running acoustic audit".to_string()),
        );
    }

    let mixdown = write_and_audit_wav_path(
        &options.output_path,
        "mixdown",
        None,
        "Offline Mixdown",
        sample_rate,
        &rendered.left,
        &rendered.right,
        options.target_lufs,
        options.max_true_peak_dbtp,
    )?;

    if let Some(reporter) = progress {
        reporter.report(
            1.0,
            Some("completed".to_string()),
            Some(format!("wrote {} bytes", mixdown.byte_len)),
        );
    }

    let passed = mixdown.passed;
    Ok(OfflineMixdownReport {
        output_path: options.output_path.to_string_lossy().to_string(),
        sample_rate_hz: sample_rate.get(),
        total_frames,
        target_lufs: options.target_lufs,
        max_true_peak_dbtp: options.max_true_peak_dbtp,
        passed,
        mixdown,
    })
}
