use std::path::Path;

use unbound_daw_core::id::TrackId;
use unbound_daw_core::timebase::{SampleFrame, SampleRate};
use unbound_daw_dsp::DspNodeRegistry;
use unbound_daw_dsp::audio_clip::AudioAssetStore;
use unbound_daw_dsp::delivery_export::{
    DeliveryExportMode, DitherMode, LoudnessComplianceCertificate, StreamingBundleResult,
    StreamingDeliveryFormat, StreamingDeliverySpec, StreamingPlatformPreset,
    render_streaming_delivery_bundle,
};

use crate::bridge::{
    BridgeError, DEFAULT_RENDER_SEED, DEFAULT_SAMPLE_RATE_HZ, ShellEngineBridge, UiEngineBridge,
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

pub const DEFAULT_STREAMING_EXPORT_DURATION_SECS: f64 = 1.0;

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

fn map_scope(option: StemExportScopeOption, selected_ids: &[u64]) -> DeliveryExportMode {
    match option {
        StemExportScopeOption::MasterOnly => DeliveryExportMode::MasterMix,
        StemExportScopeOption::SelectedStems => DeliveryExportMode::SelectedStems(
            selected_ids.iter().copied().map(TrackId::new).collect(),
        ),
        StemExportScopeOption::AllStemsAndMaster => DeliveryExportMode::AllTracksAndMaster,
    }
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

    pub fn execute_streaming_delivery_export(
        &mut self,
        output_dir: &Path,
        wizard: &mut StreamingDeliveryWizardState,
        request: &StreamingDeliveryRequest,
    ) -> Result<StreamingBundleResult, BridgeError> {
        let project = self.host.bus().snapshot();
        let frames =
            ((DEFAULT_SAMPLE_RATE_HZ as f64) * DEFAULT_STREAMING_EXPORT_DURATION_SECS) as u64;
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
            end: SampleFrame::new(frames.max(256)),
            seed: DEFAULT_RENDER_SEED,
            output_dir: output_dir.to_path_buf(),
            file_prefix: request.config.output_title.clone(),
            write_certificates: request.config.write_certificates,
        };

        wizard.progress = DeliveryProgressState::Running {
            progress_percent: 40.0,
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
    let frames = ((sample_rate.get() as f64) * DEFAULT_STREAMING_EXPORT_DURATION_SECS) as u64;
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
        end: SampleFrame::new(frames.max(256)),
        seed: DEFAULT_RENDER_SEED,
        output_dir: output_dir.to_path_buf(),
        file_prefix: request.config.output_title.clone(),
        write_certificates: request.config.write_certificates,
    };

    wizard.progress = DeliveryProgressState::Running {
        progress_percent: 40.0,
        current_label: request.config.output_title.clone(),
    };

    let registry = DspNodeRegistry::new();
    let audio_assets = AudioAssetStore::new();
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
