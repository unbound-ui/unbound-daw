use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{Cursor, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use hound::{SampleFormat, WavSpec, WavWriter};
use unbound_daw_core::id::TrackId;
use unbound_daw_core::model::Project;
use unbound_daw_core::sha256_hex;
use unbound_daw_core::timebase::SampleRate;

use crate::BLOCK_FRAMES;
use crate::audio_clip::AudioAssetStore;
use crate::kernel::{BlockOutput, RenderKernel};
use crate::plan::CompiledRenderPlan;
use crate::registry::DspNodeRegistry;

use super::certificate::{
    CertificateFileChecksum, LoudnessComplianceCertificate, LoudnessMetrics,
    compute_loudness_metrics, evaluate_platform_compliance_badges,
};
use super::dither::quantize_stereo_with_dither;
use super::error::DeliveryExportError;
use super::flac_codec::encode_flac_stereo_pcm;
use super::loudness_norm::normalize_stereo_loudness;
use super::mp3_codec::{MP3_DEFAULT_BITRATE_KBPS, encode_mp3_stereo};
use super::presets::{
    DitherMode, StreamingDeliveryFormat, StreamingDeliverySpec, StreamingPlatformPreset,
};
use super::spec::{DeliveryAudioFormat, DeliveryExportMode, LoudnessNormalizationTarget};
use super::stem_exporter::{encode_wav_stereo_bytes, sanitize_file_slug};
use super::true_peak_limiter::{TruePeakLimiterConfig, apply_oversampled_lookahead_limiter};
use super::vorbis_codec::encode_ogg_vorbis_stereo;

static BUNDLE_TMP_SEQ: AtomicU64 = AtomicU64::new(1);
const GATE_PEAK_EPSILON_DB: f64 = 1e-2;

#[derive(Debug, Clone)]
pub struct StreamingBundleResult {
    pub certificate: LoudnessComplianceCertificate,
    pub json_certificate_path: Option<PathBuf>,
    pub markdown_certificate_path: Option<PathBuf>,
    pub written_paths: Vec<PathBuf>,
}

fn encode_wav_pcm_dithered(
    left: &[f32],
    right: &[f32],
    sample_rate: SampleRate,
    bit_depth: u16,
    dither_mode: DitherMode,
    seed: u64,
) -> Result<Vec<u8>, DeliveryExportError> {
    let (pcm_l, pcm_r) = quantize_stereo_with_dither(left, right, bit_depth, dither_mode, seed);
    let spec = WavSpec {
        channels: 2,
        sample_rate: sample_rate.get(),
        bits_per_sample: bit_depth,
        sample_format: SampleFormat::Int,
    };
    let mut cursor = Cursor::new(Vec::new());
    {
        let mut writer = WavWriter::new(&mut cursor, spec)
            .map_err(|e| DeliveryExportError::Wav(e.to_string()))?;
        if bit_depth == 16 {
            for (&l, &r) in pcm_l.iter().zip(pcm_r.iter()) {
                writer
                    .write_sample(l as i16)
                    .map_err(|e| DeliveryExportError::Wav(e.to_string()))?;
                writer
                    .write_sample(r as i16)
                    .map_err(|e| DeliveryExportError::Wav(e.to_string()))?;
            }
        } else {
            for (&l, &r) in pcm_l.iter().zip(pcm_r.iter()) {
                writer
                    .write_sample(l)
                    .map_err(|e| DeliveryExportError::Wav(e.to_string()))?;
                writer
                    .write_sample(r)
                    .map_err(|e| DeliveryExportError::Wav(e.to_string()))?;
            }
        }
        writer
            .finalize()
            .map_err(|e| DeliveryExportError::Wav(e.to_string()))?;
    }
    Ok(cursor.into_inner())
}

pub fn encode_streaming_audio_bytes(
    left: &[f32],
    right: &[f32],
    sample_rate: SampleRate,
    format: StreamingDeliveryFormat,
    dither_mode: DitherMode,
    seed: u64,
) -> Result<Vec<u8>, DeliveryExportError> {
    match format {
        StreamingDeliveryFormat::WavPcm16 => {
            encode_wav_pcm_dithered(left, right, sample_rate, 16, dither_mode, seed)
        }
        StreamingDeliveryFormat::WavPcm24 => {
            encode_wav_pcm_dithered(left, right, sample_rate, 24, dither_mode, seed)
        }
        StreamingDeliveryFormat::WavFloat32 => {
            encode_wav_stereo_bytes(left, right, sample_rate, DeliveryAudioFormat::WavFloat32)
        }
        StreamingDeliveryFormat::Flac16 => {
            let (pcm_l, pcm_r) = quantize_stereo_with_dither(left, right, 16, dither_mode, seed);
            encode_flac_stereo_pcm(&pcm_l, &pcm_r, sample_rate.get(), 16)
        }
        StreamingDeliveryFormat::Flac24 => {
            let (pcm_l, pcm_r) = quantize_stereo_with_dither(left, right, 24, dither_mode, seed);
            encode_flac_stereo_pcm(&pcm_l, &pcm_r, sample_rate.get(), 24)
        }
        StreamingDeliveryFormat::OggVorbis => {
            encode_ogg_vorbis_stereo(left, right, sample_rate.get())
        }
        StreamingDeliveryFormat::Mp3 => {
            encode_mp3_stereo(left, right, sample_rate.get(), MP3_DEFAULT_BITRATE_KBPS)
        }
    }
}

struct PreparedDeliveryArtifact {
    final_path: PathBuf,
    bytes: Vec<u8>,
}

fn build_staged_tmp_path(final_path: &Path) -> PathBuf {
    let seq = BUNDLE_TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    let file_name = final_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("bundle.bin");
    final_path.with_file_name(format!(".{file_name}.stage.{pid}.{seq}"))
}

fn commit_artifacts_atomically(
    output_dir: &Path,
    artifacts: &[PreparedDeliveryArtifact],
) -> Result<Vec<PathBuf>, DeliveryExportError> {
    fs::create_dir_all(output_dir)?;
    let mut staged: Vec<(PathBuf, PathBuf)> = Vec::with_capacity(artifacts.len());

    for artifact in artifacts {
        let tmp_path = build_staged_tmp_path(&artifact.final_path);
        let write_result = (|| -> Result<(), std::io::Error> {
            let mut file = File::create(&tmp_path)?;
            file.write_all(&artifact.bytes)?;
            file.flush()?;
            drop(file);
            let synced = fs::OpenOptions::new().write(true).open(&tmp_path)?;
            synced.sync_all()?;
            Ok(())
        })();
        if let Err(err) = write_result {
            let _ = fs::remove_file(&tmp_path);
            for (old_tmp, _) in &staged {
                let _ = fs::remove_file(old_tmp);
            }
            return Err(DeliveryExportError::AtomicBundleRollback(err.to_string()));
        }
        staged.push((tmp_path, artifact.final_path.clone()));
    }

    let mut committed: Vec<PathBuf> = Vec::with_capacity(staged.len());
    for (idx, (tmp_path, final_path)) in staged.iter().enumerate() {
        if let Err(err) = fs::rename(tmp_path, final_path) {
            for (rem_tmp, _) in staged.iter().skip(idx) {
                let _ = fs::remove_file(rem_tmp);
            }
            for done_path in &committed {
                let _ = fs::remove_file(done_path);
            }
            return Err(DeliveryExportError::AtomicBundleRollback(err.to_string()));
        }
        committed.push(final_path.clone());
    }

    Ok(committed)
}

fn evaluate_item_gate(metrics: LoudnessMetrics, ceiling_dbtp: f64) -> (bool, String) {
    if metrics.nan_inf_count > 0 {
        return (
            false,
            format!("detected {} nan/inf samples", metrics.nan_inf_count),
        );
    }
    if metrics.clip_sample_count > 0 {
        return (
            false,
            format!("detected {} clipped samples", metrics.clip_sample_count),
        );
    }
    if metrics.true_peak_dbtp > ceiling_dbtp + GATE_PEAK_EPSILON_DB {
        return (
            false,
            format!(
                "true peak {:.2} dBTP exceeds ceiling {:.2} dBTP",
                metrics.true_peak_dbtp, ceiling_dbtp
            ),
        );
    }
    (true, "ok".to_string())
}

struct StreamingItemInput<'a> {
    output_dir: &'a Path,
    file_name: String,
    kind: &'a str,
    track_id: Option<u64>,
    track_name: Option<String>,
    left: &'a [f32],
    right: &'a [f32],
    spec: &'a StreamingDeliverySpec,
    dither_seed: u64,
}

fn prepare_single_streaming_item(
    input: StreamingItemInput<'_>,
) -> Result<
    (
        CertificateFileChecksum,
        LoudnessMetrics,
        PreparedDeliveryArtifact,
    ),
    DeliveryExportError,
> {
    let StreamingItemInput {
        output_dir,
        file_name,
        kind,
        track_id,
        track_name,
        left,
        right,
        spec,
        dither_seed,
    } = input;
    let target_lufs = spec.preset.target_lufs();
    let ceiling_dbtp = spec.preset.true_peak_ceiling_dbtp();

    let norm = normalize_stereo_loudness(
        left,
        right,
        spec.sample_rate,
        LoudnessNormalizationTarget::CustomLufs(target_lufs),
        ceiling_dbtp,
    );

    let (final_l, final_r, max_limiter_reduction_db) = if spec.enable_true_peak_limiter {
        let limited = apply_oversampled_lookahead_limiter(
            &norm.left,
            &norm.right,
            spec.sample_rate,
            TruePeakLimiterConfig::for_ceiling(ceiling_dbtp),
        );
        (limited.left, limited.right, limited.max_gain_reduction_db)
    } else {
        (norm.left, norm.right, 0.0)
    };

    let metrics = compute_loudness_metrics(&final_l, &final_r, spec.sample_rate);
    let effective_dither = if spec.format.supports_dither() {
        spec.dither_mode
    } else {
        DitherMode::Off
    };

    let encoded = encode_streaming_audio_bytes(
        &final_l,
        &final_r,
        spec.sample_rate,
        spec.format,
        effective_dither,
        dither_seed,
    )?;
    let byte_size = encoded.len() as u64;
    let hash = sha256_hex(&encoded);
    let (passed, gate_reason) = evaluate_item_gate(metrics, ceiling_dbtp);

    let entry = CertificateFileChecksum {
        file_name: file_name.clone(),
        kind: kind.to_string(),
        track_id,
        track_name,
        format: spec.format.format_label().to_string(),
        sample_rate_hz: spec.sample_rate.get(),
        bits_per_sample: spec.format.bits_per_sample(),
        frame_count: final_l.len(),
        byte_size,
        sha256_hex: hash,
        pre_lufs: norm.pre_lufs,
        post_lufs: metrics.integrated_lufs,
        short_term_max_lufs: metrics.short_term_max_lufs,
        loudness_range_lu: metrics.loudness_range_lu,
        post_true_peak_dbtp: metrics.true_peak_dbtp,
        applied_gain_db: norm.applied_gain_db,
        max_limiter_reduction_db,
        dither_mode: effective_dither.label().to_string(),
        passed,
        gate_reason,
    };

    let artifact = PreparedDeliveryArtifact {
        final_path: output_dir.join(file_name),
        bytes: encoded,
    };

    Ok((entry, metrics, artifact))
}

pub fn render_streaming_delivery_bundle(
    project: &Arc<Project>,
    spec: &StreamingDeliverySpec,
    registry: &DspNodeRegistry,
    assets: &AudioAssetStore,
) -> Result<StreamingBundleResult, DeliveryExportError> {
    spec.validate()?;

    let selected_ids: Option<Vec<TrackId>> = match &spec.mode {
        DeliveryExportMode::MasterMix => None,
        DeliveryExportMode::SelectedStems(ids) => {
            for id in ids {
                if !project.tracks.contains_key(id) {
                    return Err(DeliveryExportError::UnknownTrackId(id.get()));
                }
            }
            Some(ids.clone())
        }
        DeliveryExportMode::AllTracksAndMaster => Some(project.tracks.keys().copied().collect()),
    };

    let total_frames = usize::try_from(spec.end.get() - spec.start.get()).map_err(|_| {
        DeliveryExportError::InvalidRenderRange {
            start: spec.start.get(),
            end: spec.end.get(),
        }
    })?;

    let mut plan = CompiledRenderPlan::compile_with_assets(
        project,
        spec.sample_rate,
        spec.seed,
        registry,
        assets,
    )
    .map_err(|e| DeliveryExportError::Dsp(e.to_string()))?;

    let mut kernel = RenderKernel::new(spec.start);
    let mut block = BlockOutput::zeroed();

    let capture_master = !matches!(spec.mode, DeliveryExportMode::SelectedStems(_));
    let mut master_l = if capture_master {
        Vec::with_capacity(total_frames)
    } else {
        Vec::new()
    };
    let mut master_r = if capture_master {
        Vec::with_capacity(total_frames)
    } else {
        Vec::new()
    };

    let mut stems: BTreeMap<TrackId, (Vec<f32>, Vec<f32>)> = BTreeMap::new();
    if let Some(ids) = &selected_ids {
        for &id in ids {
            stems.insert(
                id,
                (
                    Vec::with_capacity(total_frames),
                    Vec::with_capacity(total_frames),
                ),
            );
        }
    }

    let mut rendered = 0usize;
    while rendered < total_frames {
        kernel.process_block(&mut plan, true, &[], &mut block);
        let take = (total_frames - rendered).min(BLOCK_FRAMES);
        if capture_master {
            master_l.extend_from_slice(&block.left[..take]);
            master_r.extend_from_slice(&block.right[..take]);
        }
        if !stems.is_empty() {
            for track in &plan.tracks {
                if let Some((buf_l, buf_r)) = stems.get_mut(&track.id) {
                    let out_idx = track.output_buffer_idx;
                    let src_l = &track.scratch_l[out_idx][..take];
                    let src_r = &track.scratch_r[out_idx][..take];
                    buf_l.extend(src_l.iter().map(|&v| v as f32));
                    buf_r.extend(src_r.iter().map(|&v| v as f32));
                }
            }
        }
        rendered += take;
    }

    let ext = spec.format.extension();
    let mut file_entries = Vec::new();
    let mut artifacts = Vec::new();
    let mut master_metrics: Option<LoudnessMetrics> = None;

    if capture_master {
        let file_name = format!("{}_master.{ext}", spec.file_prefix);
        let (entry, metrics, artifact) = prepare_single_streaming_item(StreamingItemInput {
            output_dir: &spec.output_dir,
            file_name,
            kind: "master",
            track_id: None,
            track_name: None,
            left: &master_l,
            right: &master_r,
            spec,
            dither_seed: spec.seed.0,
        })?;
        master_metrics = Some(metrics);
        file_entries.push(entry);
        artifacts.push(artifact);
    }

    for (track_id, (buf_l, buf_r)) in stems {
        let track_name = project
            .tracks
            .get(&track_id)
            .map(|t| t.name.as_str().to_string())
            .unwrap_or_else(|| format!("track_{}", track_id.get()));
        let slug = sanitize_file_slug(&track_name);
        let file_name = format!("{}_stem_{}_{slug}.{ext}", spec.file_prefix, track_id.get());
        let (entry, metrics, artifact) = prepare_single_streaming_item(StreamingItemInput {
            output_dir: &spec.output_dir,
            file_name,
            kind: "stem",
            track_id: Some(track_id.get()),
            track_name: Some(track_name),
            left: &buf_l,
            right: &buf_r,
            spec,
            dither_seed: spec.seed.0.wrapping_add(track_id.get()),
        })?;
        if master_metrics.is_none() {
            master_metrics = Some(metrics);
        }
        file_entries.push(entry);
        artifacts.push(artifact);
    }

    let summary_metrics = master_metrics.unwrap_or(LoudnessMetrics {
        integrated_lufs: -144.0,
        short_term_max_lufs: -144.0,
        loudness_range_lu: 0.0,
        true_peak_dbtp: -144.0,
        clip_sample_count: 0,
        nan_inf_count: 0,
    });
    let platform_badges = evaluate_platform_compliance_badges(summary_metrics);
    let all_passed = file_entries.iter().all(|f| f.passed);

    let certificate = LoudnessComplianceCertificate {
        project_name: project.name.as_str().to_string(),
        preset_id: spec.preset.preset_id().to_string(),
        target_lufs: spec.preset.target_lufs(),
        true_peak_ceiling_dbtp: spec.preset.true_peak_ceiling_dbtp(),
        format: spec.format.format_label().to_string(),
        dither_mode: spec.dither_mode.label().to_string(),
        true_peak_limiter_enabled: spec.enable_true_peak_limiter,
        master_metrics: summary_metrics,
        platform_badges,
        files: file_entries,
        all_passed,
    };

    let mut json_certificate_path = None;
    let mut markdown_certificate_path = None;
    if spec.write_certificates {
        let json_path = spec
            .output_dir
            .join(format!("{}_compliance_certificate.json", spec.file_prefix));
        let md_path = spec
            .output_dir
            .join(format!("{}_compliance_certificate.md", spec.file_prefix));
        artifacts.push(PreparedDeliveryArtifact {
            final_path: json_path.clone(),
            bytes: certificate.to_json_string().into_bytes(),
        });
        artifacts.push(PreparedDeliveryArtifact {
            final_path: md_path.clone(),
            bytes: certificate.to_markdown_string().into_bytes(),
        });
        json_certificate_path = Some(json_path);
        markdown_certificate_path = Some(md_path);
    }

    let written_paths = commit_artifacts_atomically(&spec.output_dir, &artifacts)?;

    Ok(StreamingBundleResult {
        certificate,
        json_certificate_path,
        markdown_certificate_path,
        written_paths,
    })
}

pub fn preset_from_id(id: &str) -> StreamingPlatformPreset {
    match id {
        "apple_music" => StreamingPlatformPreset::AppleMusic,
        "club" => StreamingPlatformPreset::Club,
        _ => StreamingPlatformPreset::Spotify,
    }
}
