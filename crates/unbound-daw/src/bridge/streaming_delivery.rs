use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

use unbound_daw_core::id::TrackId;
use unbound_daw_core::model::Project;
use unbound_daw_core::timebase::{RoundingMode, SampleFrame, SampleRate, Tick};
use unbound_daw_dsp::audio_clip::AudioAssetStore;
use unbound_daw_dsp::delivery_export::{
    DeliveryExportMode, DitherMode, LoudnessComplianceCertificate, StreamingBundleResult,
    StreamingDeliveryFormat, StreamingDeliverySpec, StreamingPlatformPreset,
    render_streaming_delivery_bundle,
};
use unbound_daw_dsp::streaming_stem_export::{
    DEFAULT_CHUNK_FRAMES, DiskSpaceProbe, ExportCancellationToken, ExportPass, ExportProgressEvent,
    ExportStage as DspExportStage, LoudnessTarget, StemTargetDescriptor, StreamDitherMode,
    StreamingBitDepth, StreamingStemExportReport, StreamingStemExportSpec, StreamingStemPipeline,
    StreamingStemSource, TailTrimConfig,
};
use unbound_daw_dsp::{DspNodeRegistry, OfflineRenderer, RenderSeed};

use crate::bridge::{
    BridgeError, DEFAULT_RENDER_SEED, DEFAULT_SAMPLE_RATE_HZ, LOOP_LENGTH_TICKS, ShellEngineBridge,
    UiEngineBridge,
};
use crate::views::crash_recovery_ui::export_progress::{
    DiskPreflightStatus, ExportStage as UiExportStage, StemExportProgressItem, StemExportStatus,
    StreamingExportMonitorState,
};
use crate::views::streaming_delivery::copy::{
    COPY_PRESET_CLUB_LOUD, COPY_PRESET_HIRES_STREAMING, COPY_PRESET_STREAMING_STD,
};
use crate::views::streaming_delivery::{
    CertificateFilePreview, ComplianceBadgePreview, ComplianceCertificatePreview,
    DeliveryProgressState, DitherModeOption, StemExportScopeOption, StemSelectionItem,
    StreamingDeliveryRequest, StreamingDeliveryWizardState, StreamingFormatOption,
    StreamingPresetOption,
};

pub fn compute_project_export_frames(project: &Project, sample_rate: SampleRate) -> u64 {
    let mut max_tick = 0_u64;
    for track in project.tracks.values() {
        for clip in track.clips.values() {
            max_tick = max_tick.max(clip.start.get().saturating_add(clip.duration.get()));
        }
        for audio_clip in track.audio_clips.values() {
            max_tick = max_tick.max(
                audio_clip
                    .start
                    .get()
                    .saturating_add(audio_clip.duration.get()),
            );
        }
    }
    if max_tick == 0 {
        max_tick = project
            .loop_region
            .map_or(LOOP_LENGTH_TICKS, |region| region.end().get());
    }
    let effective_tick = max_tick.max(1);
    project
        .timebase
        .tick_to_sample(Tick::new(effective_tick), sample_rate, RoundingMode::Ceil)
        .map_or(u64::from(sample_rate.get()), |frame| frame.get().max(256))
}

pub struct ProjectStreamingStemSource {
    master_project: Arc<Project>,
    stem_projects: BTreeMap<String, Arc<Project>>,
    sample_rate: SampleRate,
    seed: RenderSeed,
    registry: DspNodeRegistry,
    audio_assets: AudioAssetStore,
}

impl ProjectStreamingStemSource {
    #[must_use]
    pub fn new(
        project: Arc<Project>,
        stems: &[StemTargetDescriptor],
        sample_rate: SampleRate,
        seed: RenderSeed,
        registry: DspNodeRegistry,
        audio_assets: AudioAssetStore,
    ) -> Self {
        let mut stem_projects = BTreeMap::new();
        for stem in stems {
            if !stem.is_master
                && let Some(track_id) = stem.track_id
            {
                let mut isolated = (*project).clone();
                for (&tid, track) in &mut isolated.tracks {
                    track.mute = tid != track_id;
                    track.solo = false;
                }
                stem_projects.insert(stem.stem_id.clone(), Arc::new(isolated));
            }
        }
        Self {
            master_project: project,
            stem_projects,
            sample_rate,
            seed,
            registry,
            audio_assets,
        }
    }
}

impl StreamingStemSource for ProjectStreamingStemSource {
    fn begin_pass(
        &mut self,
        _stem: &StemTargetDescriptor,
        _pass: ExportPass,
    ) -> Result<(), unbound_daw_dsp::streaming_stem_export::StreamingStemExportError> {
        Ok(())
    }

    fn render_chunk(
        &mut self,
        stem: &StemTargetDescriptor,
        frame_offset: u64,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), unbound_daw_dsp::streaming_stem_export::StreamingStemExportError> {
        let frames = left.len().min(right.len());
        if frames == 0 {
            return Ok(());
        }
        let target_project = if stem.is_master {
            &self.master_project
        } else {
            self.stem_projects
                .get(&stem.stem_id)
                .unwrap_or(&self.master_project)
        };
        let start = SampleFrame::new(frame_offset);
        let end = SampleFrame::new(frame_offset.saturating_add(frames as u64));
        let rendered = OfflineRenderer::render_buffer_with_assets(
            target_project,
            self.sample_rate,
            self.seed,
            start,
            end,
            &self.registry,
            &self.audio_assets,
        )
        .map_err(|err| {
            unbound_daw_dsp::streaming_stem_export::StreamingStemExportError::RenderSourceFailed {
                stem_id: stem.stem_id.clone(),
                reason: err.to_string(),
            }
        })?;
        let copy_len = frames.min(rendered.left.len()).min(rendered.right.len());
        left[..copy_len].copy_from_slice(&rendered.left[..copy_len]);
        right[..copy_len].copy_from_slice(&rendered.right[..copy_len]);
        if copy_len < frames {
            left[copy_len..frames].fill(0.0);
            right[copy_len..frames].fill(0.0);
        }
        Ok(())
    }
}

fn map_preset(
    option: StreamingPresetOption,
    target_lufs: f64,
    ceiling_dbtp: f64,
) -> StreamingPlatformPreset {
    match option {
        StreamingPresetOption::SpotifyStandard => StreamingPlatformPreset::Spotify,
        StreamingPresetOption::AppleMusicStandard => StreamingPlatformPreset::AppleMusic,
        StreamingPresetOption::ClubHighLoudness => StreamingPlatformPreset::Club,
        StreamingPresetOption::Custom => StreamingPlatformPreset::Custom {
            target_lufs,
            true_peak_ceiling_dbtp: ceiling_dbtp,
        },
    }
}

fn map_format(option: StreamingFormatOption) -> StreamingDeliveryFormat {
    match option {
        StreamingFormatOption::Wav16 => StreamingDeliveryFormat::WavPcm16,
        StreamingFormatOption::Wav24 => StreamingDeliveryFormat::WavPcm24,
        StreamingFormatOption::Wav32f => StreamingDeliveryFormat::WavFloat32,
        StreamingFormatOption::Flac16 => StreamingDeliveryFormat::Flac16,
        StreamingFormatOption::Flac24 => StreamingDeliveryFormat::Flac24,
        StreamingFormatOption::OggVorbis => StreamingDeliveryFormat::OggVorbis,
        StreamingFormatOption::Mp3 => StreamingDeliveryFormat::Mp3,
    }
}

fn map_dither(option: DitherModeOption) -> DitherMode {
    match option {
        DitherModeOption::Off => DitherMode::Off,
        DitherModeOption::Tpdf => DitherMode::Tpdf,
        DitherModeOption::TpdfNoiseShaped => DitherMode::TpdfNoiseShaped,
    }
}

fn map_stream_dither(option: DitherModeOption) -> StreamDitherMode {
    match option {
        DitherModeOption::Off => StreamDitherMode::Off,
        DitherModeOption::Tpdf => StreamDitherMode::Tpdf,
        DitherModeOption::TpdfNoiseShaped => StreamDitherMode::TpdfNoiseShaped,
    }
}

fn map_stream_bit_depth(option: StreamingFormatOption) -> StreamingBitDepth {
    match option {
        StreamingFormatOption::Wav16 | StreamingFormatOption::Flac16 => StreamingBitDepth::Pcm16,
        StreamingFormatOption::Wav24 | StreamingFormatOption::Flac24 => StreamingBitDepth::Pcm24,
        StreamingFormatOption::Wav32f
        | StreamingFormatOption::OggVorbis
        | StreamingFormatOption::Mp3 => StreamingBitDepth::Float32,
    }
}

fn map_scope(option: StemExportScopeOption, selected_ids: &[u64]) -> DeliveryExportMode {
    match option {
        StemExportScopeOption::MasterOnly => DeliveryExportMode::MasterMix,
        StemExportScopeOption::SelectedStems => DeliveryExportMode::SelectedStems(
            selected_ids.iter().copied().map(TrackId::new).collect(),
        ),
        StemExportScopeOption::AllStemsAndMaster => DeliveryExportMode::AllTracksAndMaster,
    }
}

fn build_stem_targets(
    project: &Project,
    request: &StreamingDeliveryRequest,
) -> Vec<StemTargetDescriptor> {
    let mut stems = Vec::new();
    match request.config.scope {
        StemExportScopeOption::MasterOnly => {
            stems.push(StemTargetDescriptor {
                stem_id: "master".to_string(),
                display_name: "立体声母带".to_string(),
                track_id: None,
                is_master: true,
            });
        }
        StemExportScopeOption::SelectedStems => {
            for &raw_id in &request.selected_stem_ids {
                let tid = TrackId::new(raw_id);
                if let Some(track) = project.tracks.get(&tid) {
                    stems.push(StemTargetDescriptor {
                        stem_id: format!("track_{raw_id}"),
                        display_name: track.name.as_str().to_string(),
                        track_id: Some(tid),
                        is_master: false,
                    });
                }
            }
            if stems.is_empty() {
                stems.push(StemTargetDescriptor {
                    stem_id: "master".to_string(),
                    display_name: "立体声母带".to_string(),
                    track_id: None,
                    is_master: true,
                });
            }
        }
        StemExportScopeOption::AllStemsAndMaster => {
            for (&tid, track) in &project.tracks {
                stems.push(StemTargetDescriptor {
                    stem_id: format!("track_{}", tid.get()),
                    display_name: track.name.as_str().to_string(),
                    track_id: Some(tid),
                    is_master: false,
                });
            }
            stems.push(StemTargetDescriptor {
                stem_id: "master".to_string(),
                display_name: "立体声母带".to_string(),
                track_id: None,
                is_master: true,
            });
        }
    }
    stems
}

fn map_progress_stage(stage: DspExportStage) -> UiExportStage {
    match stage {
        DspExportStage::Preflight => UiExportStage::Preflight,
        DspExportStage::Pass1LoudnessScan => UiExportStage::LoudnessScan,
        DspExportStage::Pass2StreamRender => UiExportStage::StreamRendering,
        DspExportStage::Finalizing => UiExportStage::Finalizing,
        DspExportStage::Cancelled => UiExportStage::Cancelled,
        DspExportStage::Completed => UiExportStage::Completed,
    }
}

fn sync_monitor_event(
    monitor: &mut StreamingExportMonitorState,
    wizard: &mut StreamingDeliveryWizardState,
    event: &ExportProgressEvent,
) {
    monitor.begin_stage(map_progress_stage(event.stage));
    monitor.update_stem_progress(
        event.stem_index,
        event.completed_frames,
        event.total_frames,
        0.0,
        0.0,
        event.bytes_written,
    );
    wizard.progress = match event.stage {
        DspExportStage::Completed => DeliveryProgressState::Completed,
        DspExportStage::Cancelled => {
            DeliveryProgressState::Failed("导出已安全取消并清理临时文件".to_string())
        }
        _ => DeliveryProgressState::Running {
            progress_percent: (event.progress_percent as f32).clamp(0.0, 100.0),
            current_label: event
                .stem_id
                .clone()
                .unwrap_or_else(|| "流式分轨导出".to_string()),
        },
    };
}

fn platform_label_zh(platform_id: &str) -> &'static str {
    match platform_id {
        "spotify" => COPY_PRESET_STREAMING_STD,
        "apple_music" => COPY_PRESET_HIRES_STREAMING,
        "club" => COPY_PRESET_CLUB_LOUD,
        _ => COPY_PRESET_STREAMING_STD,
    }
}

fn kind_label_zh(kind: &str) -> &'static str {
    match kind {
        "master" => "立体声母带",
        _ => "独立分轨",
    }
}

pub fn certificate_to_preview(
    cert: &LoudnessComplianceCertificate,
) -> ComplianceCertificatePreview {
    let badges = cert
        .platform_badges
        .iter()
        .map(|b| ComplianceBadgePreview {
            platform_label: platform_label_zh(&b.platform_id).to_string(),
            target_lufs: b.target_lufs,
            ceiling_dbtp: b.ceiling_dbtp,
            loudness_delta_lu: b.loudness_delta_lu,
            true_peak_margin_db: b.true_peak_margin_db,
            compliant: b.compliant,
        })
        .collect();

    let files = cert
        .files
        .iter()
        .map(|f| CertificateFilePreview {
            file_name: f.file_name.clone(),
            kind_label: kind_label_zh(&f.kind).to_string(),
            byte_size: f.byte_size,
            post_lufs: f.post_lufs,
            post_true_peak_dbtp: f.post_true_peak_dbtp,
            sha256_prefix: f.sha256_hex.chars().take(12).collect(),
            passed: f.passed,
        })
        .collect();

    ComplianceCertificatePreview {
        project_name: cert.project_name.clone(),
        integrated_lufs: cert.master_metrics.integrated_lufs,
        short_term_max_lufs: cert.master_metrics.short_term_max_lufs,
        loudness_range_lu: cert.master_metrics.loudness_range_lu,
        true_peak_dbtp: cert.master_metrics.true_peak_dbtp,
        all_passed: cert.all_passed,
        badges,
        files,
    }
}

impl ShellEngineBridge {
    pub fn sync_streaming_delivery_stems(&self, wizard: &mut StreamingDeliveryWizardState) {
        let project = self.host.bus().snapshot();
        wizard.stems = project
            .tracks
            .iter()
            .map(|(&track_id, track)| StemSelectionItem {
                track_id: track_id.get(),
                track_name: track.name.as_str().to_string(),
                selected: true,
            })
            .collect();
        wizard.revision = wizard.revision.wrapping_add(1);
    }

    pub fn execute_streaming_stem_pipeline(
        &mut self,
        output_dir: &Path,
        wizard: &mut StreamingDeliveryWizardState,
        monitor: &mut StreamingExportMonitorState,
        request: &StreamingDeliveryRequest,
        disk_probe: &dyn DiskSpaceProbe,
        cancel_token: &ExportCancellationToken,
    ) -> Result<StreamingStemExportReport, BridgeError> {
        let project = self.host.bus().snapshot();
        run_streaming_stem_pipeline_core(
            project,
            self.sample_rate,
            self.host.registry().clone(),
            self.audio_assets.clone(),
            output_dir,
            wizard,
            monitor,
            request,
            disk_probe,
            cancel_token,
        )
    }

    pub fn execute_streaming_delivery_export(
        &mut self,
        output_dir: &Path,
        wizard: &mut StreamingDeliveryWizardState,
        request: &StreamingDeliveryRequest,
    ) -> Result<StreamingBundleResult, BridgeError> {
        let project = self.host.bus().snapshot();
        let frames = compute_project_export_frames(&project, self.sample_rate);
        let spec = StreamingDeliverySpec {
            mode: map_scope(request.config.scope, &request.selected_stem_ids),
            format: map_format(request.config.format),
            preset: map_preset(
                request.config.preset,
                request.config.target_lufs,
                request.config.true_peak_ceiling_dbtp,
            ),
            dither_mode: map_dither(request.config.dither_mode),
            enable_true_peak_limiter: request.config.enable_true_peak_limiter,
            sample_rate: self.sample_rate,
            start: SampleFrame::new(0),
            end: SampleFrame::new(frames),
            seed: DEFAULT_RENDER_SEED,
            output_dir: output_dir.to_path_buf(),
            file_prefix: request.config.output_title.clone(),
            write_certificates: request.config.write_certificates,
        };

        wizard.progress = DeliveryProgressState::Running {
            progress_percent: 0.0,
            current_label: request.config.output_title.clone(),
        };

        let result = render_streaming_delivery_bundle(
            &project,
            &spec,
            self.host.registry(),
            &self.audio_assets,
        )
        .map_err(|err| {
            let msg = err.to_string();
            wizard.progress = DeliveryProgressState::Failed(msg.clone());
            wizard.status_message = "导出失败已安全回滚".to_string();
            BridgeError::InvalidParam(msg)
        })?;

        let preview = certificate_to_preview(&result.certificate);
        wizard.certificate_preview = Some(preview);
        wizard.progress = DeliveryProgressState::Completed;
        wizard.status_message = format!(
            "商业交付完成，共生成 {} 个音频文件",
            result.certificate.files.len()
        );
        wizard.revision = wizard.revision.wrapping_add(1);
        Ok(result)
    }
}

pub fn sync_streaming_delivery_stems_from_bridge(
    bridge: &dyn UiEngineBridge,
    wizard: &mut StreamingDeliveryWizardState,
) {
    let project = bridge.active_project();
    wizard.stems = project
        .tracks
        .iter()
        .map(|(&track_id, track)| StemSelectionItem {
            track_id: track_id.get(),
            track_name: track.name.as_str().to_string(),
            selected: true,
        })
        .collect();
    wizard.revision = wizard.revision.wrapping_add(1);
}

#[allow(clippy::too_many_arguments)]
pub fn execute_streaming_stem_pipeline_from_bridge(
    bridge: &dyn UiEngineBridge,
    output_dir: &Path,
    wizard: &mut StreamingDeliveryWizardState,
    monitor: &mut StreamingExportMonitorState,
    request: &StreamingDeliveryRequest,
    disk_probe: &dyn DiskSpaceProbe,
    cancel_token: &ExportCancellationToken,
) -> Result<StreamingStemExportReport, BridgeError> {
    let project = bridge.active_project();
    let sample_rate_hz = bridge.snapshot().sample_rate_hz.max(8_000);
    let sample_rate = SampleRate::new(sample_rate_hz)
        .or_else(|_| SampleRate::new(DEFAULT_SAMPLE_RATE_HZ))
        .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
    run_streaming_stem_pipeline_core(
        project,
        sample_rate,
        DspNodeRegistry::new(),
        bridge.audio_assets_store(),
        output_dir,
        wizard,
        monitor,
        request,
        disk_probe,
        cancel_token,
    )
}

#[allow(clippy::too_many_arguments)]
fn run_streaming_stem_pipeline_core(
    project: Arc<Project>,
    sample_rate: SampleRate,
    registry: DspNodeRegistry,
    audio_assets: AudioAssetStore,
    output_dir: &Path,
    wizard: &mut StreamingDeliveryWizardState,
    monitor: &mut StreamingExportMonitorState,
    request: &StreamingDeliveryRequest,
    disk_probe: &dyn DiskSpaceProbe,
    cancel_token: &ExportCancellationToken,
) -> Result<StreamingStemExportReport, BridgeError> {
    let total_frames = compute_project_export_frames(&project, sample_rate);
    let stems = build_stem_targets(&project, request);
    let ui_stems: Vec<StemExportProgressItem> = stems
        .iter()
        .map(|s| StemExportProgressItem {
            stem_name: s.display_name.clone(),
            status: StemExportStatus::Pending,
            completed_frames: 0,
            total_frames,
            in_checkpoint: false,
        })
        .collect();
    monitor.set_stems(ui_stems);
    monitor.begin_stage(UiExportStage::Preflight);

    let spec = StreamingStemExportSpec {
        chunk_frames: DEFAULT_CHUNK_FRAMES,
        sample_rate,
        start: SampleFrame::new(0),
        end: SampleFrame::new(total_frames),
        bit_depth: map_stream_bit_depth(request.config.format),
        dither_mode: map_stream_dither(request.config.dither_mode),
        loudness_target: LoudnessTarget::CustomLufs(request.config.target_lufs),
        true_peak_ceiling_dbtp: request.config.true_peak_ceiling_dbtp,
        tail_trim: TailTrimConfig::disabled(),
        disk_safety_margin_percent: 10,
        seed: DEFAULT_RENDER_SEED,
        output_dir: output_dir.to_path_buf(),
        file_prefix: request.config.output_title.clone(),
        stems: stems.clone(),
        resume_from_checkpoint: true,
    };

    let mut source = ProjectStreamingStemSource::new(
        project,
        &stems,
        sample_rate,
        DEFAULT_RENDER_SEED,
        registry,
        audio_assets,
    );

    let report = StreamingStemPipeline::execute(&spec, &mut source, disk_probe, cancel_token, |ev| {
        sync_monitor_event(monitor, wizard, &ev);
    });

    match report {
        Ok(ok_report) => {
            monitor.apply_preflight_result(DiskPreflightStatus::Passed {
                required_bytes: ok_report.precheck.required_bytes,
                available_bytes: ok_report.precheck.available_bytes,
            });
            monitor.mark_completed(true);
            wizard.progress = DeliveryProgressState::Completed;
            wizard.status_message = format!(
                "流式分轨导出完成，共生成 {} 个文件",
                ok_report.artifacts.len()
            );
            wizard.revision = wizard.revision.wrapping_add(1);
            Ok(ok_report)
        }
        Err(err) => {
            match &err {
                unbound_daw_dsp::streaming_stem_export::StreamingStemExportError::InsufficientDiskSpace {
                    required_bytes,
                    available_bytes,
                } => {
                    monitor.apply_preflight_result(DiskPreflightStatus::InsufficientSpace {
                        required_bytes: *required_bytes,
                        available_bytes: *available_bytes,
                        deficit_bytes: required_bytes.saturating_sub(*available_bytes),
                    });
                }
                unbound_daw_dsp::streaming_stem_export::StreamingStemExportError::Cancelled { .. } => {
                    monitor.mark_cancelled_with_checkpoint();
                }
                _ => {
                    monitor.mark_failed(err.to_string());
                }
            }
            let msg = err.to_string();
            wizard.progress = DeliveryProgressState::Failed(msg.clone());
            wizard.status_message = "导出已中止并清理临时文件".to_string();
            wizard.revision = wizard.revision.wrapping_add(1);
            Err(BridgeError::ExportIo(msg))
        }
    }
}

pub fn execute_streaming_delivery_export_from_bridge(
    bridge: &dyn UiEngineBridge,
    output_dir: &Path,
    wizard: &mut StreamingDeliveryWizardState,
    request: &StreamingDeliveryRequest,
) -> Result<StreamingBundleResult, BridgeError> {
    let project = bridge.active_project();
    let sample_rate_hz = bridge.snapshot().sample_rate_hz.max(8_000);
    let sample_rate = SampleRate::new(sample_rate_hz)
        .or_else(|_| SampleRate::new(DEFAULT_SAMPLE_RATE_HZ))
        .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
    let frames = compute_project_export_frames(&project, sample_rate);
    let spec = StreamingDeliverySpec {
        mode: map_scope(request.config.scope, &request.selected_stem_ids),
        format: map_format(request.config.format),
        preset: map_preset(
            request.config.preset,
            request.config.target_lufs,
            request.config.true_peak_ceiling_dbtp,
        ),
        dither_mode: map_dither(request.config.dither_mode),
        enable_true_peak_limiter: request.config.enable_true_peak_limiter,
        sample_rate,
        start: SampleFrame::new(0),
        end: SampleFrame::new(frames),
        seed: DEFAULT_RENDER_SEED,
        output_dir: output_dir.to_path_buf(),
        file_prefix: request.config.output_title.clone(),
        write_certificates: request.config.write_certificates,
    };

    wizard.progress = DeliveryProgressState::Running {
        progress_percent: 0.0,
        current_label: request.config.output_title.clone(),
    };

    let registry = DspNodeRegistry::new();
    let audio_assets = bridge.audio_assets_store();
    let result = render_streaming_delivery_bundle(&project, &spec, &registry, &audio_assets)
        .map_err(|err| {
            let msg = err.to_string();
            wizard.progress = DeliveryProgressState::Failed(msg.clone());
            wizard.status_message = "导出失败已安全回滚".to_string();
            BridgeError::InvalidParam(msg)
        })?;

    let preview = certificate_to_preview(&result.certificate);
    wizard.certificate_preview = Some(preview);
    wizard.progress = DeliveryProgressState::Completed;
    wizard.status_message = format!(
        "商业交付完成，共生成 {} 个音频文件",
        result.certificate.files.len()
    );
    wizard.revision = wizard.revision.wrapping_add(1);
    Ok(result)
}
