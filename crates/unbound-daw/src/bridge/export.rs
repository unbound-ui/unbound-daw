use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use unbound_daw_core::acoustic::{AcousticGatePolicy, ExportAcousticSummary};
use unbound_daw_core::model::Project;
use unbound_daw_core::timebase::{SampleFrame, SampleRate};
use unbound_daw_dsp::{
    AcousticReport, DetailedAcousticReport, DspNodeRegistry, OfflineRenderConfig, OfflineRenderer,
    WavFormat, analyze_stereo_slices_detailed, read_wav_stereo,
};

use crate::bridge::types::{BridgeError, DEFAULT_RENDER_SEED, EXPORT_DURATION_SECS};
use crate::views::layout::format_export_acoustic_badge;

pub const ACOUSTIC_REPORT_FILE_NAME: &str = "acoustic-report.json";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExportAcousticArtifact {
    pub file: String,
    pub bytes: u64,
    pub sample_rate_hz: u32,
    pub frame_count: usize,
    pub integrated_lufs: f64,
    pub peak_dbfs: f64,
    pub true_peak_dbtp: f64,
    pub rms_dbfs: f64,
    pub clip_sample_count: u64,
    pub nan_inf_count: u64,
    pub acoustic_summary: ExportAcousticSummary,
    pub report: DetailedAcousticReport,
}

pub fn format_export_toast_detail(bytes: u64, report: Option<&DetailedAcousticReport>) -> String {
    if let Some(detailed) = report {
        let summary = ExportAcousticSummary::from_detailed_report_with_policy(
            detailed,
            &AcousticGatePolicy::clean_mix(),
        );
        format_export_acoustic_badge(bytes, &summary)
    } else {
        format!("{} KB", bytes / 1024)
    }
}

pub(crate) fn export_wav_file(
    project: &Arc<Project>,
    registry: &DspNodeRegistry,
    sample_rate: SampleRate,
    output_dir: &Path,
    file_name: &str,
) -> Result<(PathBuf, u64, AcousticReport, DetailedAcousticReport), BridgeError> {
    fs::create_dir_all(output_dir)
        .map_err(|err| BridgeError::ExportIo(format!("创建导出目录失败：{err}")))?;

    let sanitized_name = if file_name.trim().is_empty() {
        "unbound-daw-mixdown.wav".to_string()
    } else if file_name.ends_with(".wav") {
        file_name.to_string()
    } else {
        format!("{file_name}.wav")
    };
    let target_path = output_dir.join(&sanitized_name);

    let total_frames = (f64::from(sample_rate.get()) * EXPORT_DURATION_SECS).round() as u64;
    let config = OfflineRenderConfig {
        sample_rate,
        seed: DEFAULT_RENDER_SEED,
        start: SampleFrame::ZERO,
        end: SampleFrame::new(total_frames),
        format: WavFormat::Pcm16,
    };
    let report = OfflineRenderer::render_to_wav(project, config, &target_path, registry)?;
    if report.nan_inf_count > 0 {
        return Err(BridgeError::ExportIo(format!(
            "离线渲染检测到异常采样值（{}）",
            report.nan_inf_count
        )));
    }
    if report.clip_sample_count > 0 {
        return Err(BridgeError::ExportIo(format!(
            "离线渲染检测到削波采样（{}）",
            report.clip_sample_count
        )));
    }

    let (sr, left, right) = read_wav_stereo(&target_path)?;
    let detailed = analyze_stereo_slices_detailed(&left, &right, sr);
    let bytes = fs::metadata(&target_path)
        .map_err(|err| BridgeError::ExportIo(format!("读取导出文件元信息失败：{err}")))?
        .len();

    let acoustic_summary = ExportAcousticSummary::from_detailed_report_with_policy(
        &detailed,
        &AcousticGatePolicy::clean_mix(),
    );
    let artifact = ExportAcousticArtifact {
        file: sanitized_name,
        bytes,
        sample_rate_hz: detailed.sample_rate_hz,
        frame_count: detailed.core.frame_count,
        integrated_lufs: detailed.integrated_lufs,
        peak_dbfs: detailed.core.peak_dbfs,
        true_peak_dbtp: detailed.true_peak_dbtp,
        rms_dbfs: detailed.core.rms_dbfs,
        clip_sample_count: detailed.core.clip_sample_count,
        nan_inf_count: detailed.core.nan_inf_count,
        acoustic_summary,
        report: detailed,
    };
    write_acoustic_report_json(output_dir, &artifact)?;

    Ok((target_path, bytes, detailed.core, detailed))
}

fn write_acoustic_report_json(
    output_dir: &Path,
    artifact: &ExportAcousticArtifact,
) -> Result<(), BridgeError> {
    let report_path = output_dir.join(ACOUSTIC_REPORT_FILE_NAME);
    let payload = serde_json::to_vec_pretty(artifact)
        .map_err(|err| BridgeError::ExportIo(format!("序列化声学报告失败：{err}")))?;
    let mut file = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .open(&report_path)
        .map_err(|err| BridgeError::ExportIo(format!("写入声学报告失败：{err}")))?;
    file.write_all(&payload)
        .map_err(|err| BridgeError::ExportIo(format!("写入声学报告失败：{err}")))?;
    file.sync_all()
        .map_err(|err| BridgeError::ExportIo(format!("落盘声学报告失败：{err}")))?;
    Ok(())
}
