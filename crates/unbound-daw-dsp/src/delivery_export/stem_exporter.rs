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

use super::error::DeliveryExportError;
use super::flac_codec::encode_flac_stereo_f32;
use super::loudness_norm::normalize_stereo_loudness;
use super::report::{DeliveryExportReport, DeliveryFileEntry};
use super::spec::{DeliveryAudioFormat, DeliveryExportMode, DeliveryExportSpec};

static DELIVERY_TMP_SEQ: AtomicU64 = AtomicU64::new(1);
const GATE_PEAK_EPSILON_DB: f64 = 1e-3;

fn build_temp_path(output_path: &Path) -> PathBuf {
    let seq = DELIVERY_TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    let file_name = output_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("delivery.bin");
    output_path.with_file_name(format!(".{file_name}.tmp.{pid}.{seq}"))
}

pub fn atomic_write_bytes(path: &Path, bytes: &[u8]) -> Result<(), DeliveryExportError> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)?;
    }
    let tmp_path = build_temp_path(path);
    let write_res = (|| -> Result<(), DeliveryExportError> {
        let mut file = File::create(&tmp_path)?;
        file.write_all(bytes)?;
        file.flush()?;
        drop(file);
        let synced = fs::OpenOptions::new().write(true).open(&tmp_path)?;
        synced.sync_all()?;
        Ok(())
    })();
    if let Err(err) = write_res {
        let _ = fs::remove_file(&tmp_path);
        return Err(err);
    }
    if let Err(err) = fs::rename(&tmp_path, path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(DeliveryExportError::Io(err));
    }
    Ok(())
}

pub fn sanitize_file_slug(raw: &str) -> String {
    let mut slug = String::with_capacity(raw.len());
    for ch in raw.chars() {
        if ch.is_ascii_alphanumeric() {
            slug.push(ch.to_ascii_lowercase());
        } else if (ch.is_whitespace() || ch == '-' || ch == '_') && !slug.ends_with('_') {
            slug.push('_');
        }
    }
    let trimmed = slug.trim_matches('_');
    if trimmed.is_empty() {
        "track".to_string()
    } else {
        trimmed.to_string()
    }
}

enum WavEncodingKind {
    Float32,
    Pcm24,
    Pcm16,
}

pub fn encode_wav_stereo_bytes(
    left: &[f32],
    right: &[f32],
    sample_rate: SampleRate,
    format: DeliveryAudioFormat,
) -> Result<Vec<u8>, DeliveryExportError> {
    let (spec, kind) = match format {
        DeliveryAudioFormat::WavFloat32 => (
            WavSpec {
                channels: 2,
                sample_rate: sample_rate.get(),
                bits_per_sample: 32,
                sample_format: SampleFormat::Float,
            },
            WavEncodingKind::Float32,
        ),
        DeliveryAudioFormat::WavPcm24 => (
            WavSpec {
                channels: 2,
                sample_rate: sample_rate.get(),
                bits_per_sample: 24,
                sample_format: SampleFormat::Int,
            },
            WavEncodingKind::Pcm24,
        ),
        DeliveryAudioFormat::WavPcm16 => (
            WavSpec {
                channels: 2,
                sample_rate: sample_rate.get(),
                bits_per_sample: 16,
                sample_format: SampleFormat::Int,
            },
            WavEncodingKind::Pcm16,
        ),
        DeliveryAudioFormat::Flac16 | DeliveryAudioFormat::Flac24 => {
            return Err(DeliveryExportError::InvalidFlacSpec(
                "wav encoder called for flac format".to_string(),
            ));
        }
    };

    let mut cursor = Cursor::new(Vec::new());
    {
        let mut writer = WavWriter::new(&mut cursor, spec)
            .map_err(|e| DeliveryExportError::Wav(e.to_string()))?;
        match kind {
            WavEncodingKind::Float32 => {
                for (&l, &r) in left.iter().zip(right.iter()) {
                    writer
                        .write_sample(l)
                        .map_err(|e| DeliveryExportError::Wav(e.to_string()))?;
                    writer
                        .write_sample(r)
                        .map_err(|e| DeliveryExportError::Wav(e.to_string()))?;
                }
            }
            WavEncodingKind::Pcm24 => {
                for (&l_in, &r_in) in left.iter().zip(right.iter()) {
                    let l = (f64::from(l_in).clamp(-1.0, 1.0) * 8_388_607.0).round() as i32;
                    let r = (f64::from(r_in).clamp(-1.0, 1.0) * 8_388_607.0).round() as i32;
                    writer
                        .write_sample(l)
                        .map_err(|e| DeliveryExportError::Wav(e.to_string()))?;
                    writer
                        .write_sample(r)
                        .map_err(|e| DeliveryExportError::Wav(e.to_string()))?;
                }
            }
            WavEncodingKind::Pcm16 => {
                for (&l_in, &r_in) in left.iter().zip(right.iter()) {
                    let l = (f64::from(l_in).clamp(-1.0, 1.0) * 32_767.0).round() as i16;
                    let r = (f64::from(r_in).clamp(-1.0, 1.0) * 32_767.0).round() as i16;
                    writer
                        .write_sample(l)
                        .map_err(|e| DeliveryExportError::Wav(e.to_string()))?;
                    writer
                        .write_sample(r)
                        .map_err(|e| DeliveryExportError::Wav(e.to_string()))?;
                }
            }
        }
        writer
            .finalize()
            .map_err(|e| DeliveryExportError::Wav(e.to_string()))?;
    }
    Ok(cursor.into_inner())
}

fn encode_delivery_bytes(
    left: &[f32],
    right: &[f32],
    sample_rate: SampleRate,
    format: DeliveryAudioFormat,
) -> Result<Vec<u8>, DeliveryExportError> {
    if format.is_flac() {
        encode_flac_stereo_f32(left, right, sample_rate.get(), format.bits_per_sample())
    } else {
        encode_wav_stereo_bytes(left, right, sample_rate, format)
    }
}

fn evaluate_gate(
    nan_inf_count: u64,
    clip_sample_count: u64,
    post_true_peak_dbtp: f64,
    ceiling_dbtp: f64,
) -> (bool, String) {
    if nan_inf_count > 0 {
        return (false, format!("detected {nan_inf_count} nan/inf samples"));
    }
    if clip_sample_count > 0 {
        return (
            false,
            format!("detected {clip_sample_count} clipped samples"),
        );
    }
    if post_true_peak_dbtp > ceiling_dbtp + GATE_PEAK_EPSILON_DB {
        return (
            false,
            format!(
                "true peak {post_true_peak_dbtp:.2} dBTP exceeds ceiling {ceiling_dbtp:.2} dBTP"
            ),
        );
    }
    (true, "ok".to_string())
}

#[allow(clippy::too_many_arguments)]
fn export_single_item(
    output_dir: &Path,
    file_name: String,
    kind: &str,
    track_id: Option<u64>,
    track_name: Option<String>,
    left: &[f32],
    right: &[f32],
    spec: &DeliveryExportSpec,
) -> Result<DeliveryFileEntry, DeliveryExportError> {
    let norm = normalize_stereo_loudness(
        left,
        right,
        spec.sample_rate,
        spec.loudness_target,
        spec.true_peak_ceiling_dbtp,
    );
    let encoded = encode_delivery_bytes(&norm.left, &norm.right, spec.sample_rate, spec.format)?;
    let byte_size = encoded.len() as u64;
    let hash = sha256_hex(&encoded);
    let target_path = output_dir.join(&file_name);
    atomic_write_bytes(&target_path, &encoded)?;

    let (passed, gate_reason) = evaluate_gate(
        norm.nan_inf_count,
        norm.clip_sample_count,
        norm.post_true_peak_dbtp,
        spec.true_peak_ceiling_dbtp,
    );

    Ok(DeliveryFileEntry {
        file_name,
        kind: kind.to_string(),
        track_id,
        track_name,
        format: spec.format.format_label().to_string(),
        sample_rate_hz: spec.sample_rate.get(),
        bits_per_sample: spec.format.bits_per_sample(),
        frame_count: norm.left.len(),
        byte_size,
        sha256_hex: hash,
        pre_lufs: norm.pre_lufs,
        post_lufs: norm.post_lufs,
        pre_true_peak_dbtp: norm.pre_true_peak_dbtp,
        post_true_peak_dbtp: norm.post_true_peak_dbtp,
        applied_gain_db: norm.applied_gain_db,
        clip_sample_count: norm.clip_sample_count,
        nan_inf_count: norm.nan_inf_count,
        passed,
        gate_reason,
    })
}

pub fn render_delivery_export(
    project: &Arc<Project>,
    spec: &DeliveryExportSpec,
    registry: &DspNodeRegistry,
    assets: &AudioAssetStore,
) -> Result<DeliveryExportReport, DeliveryExportError> {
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
                    if let (Some(src_l), Some(src_r)) = (
                        track.scratch_l.get(out_idx).and_then(|s| s.get(..take)),
                        track.scratch_r.get(out_idx).and_then(|s| s.get(..take)),
                    ) {
                        buf_l.extend(src_l.iter().map(|&v| v as f32));
                        buf_r.extend(src_r.iter().map(|&v| v as f32));
                    }
                }
            }
        }
        rendered += take;
    }

    let ext = spec.format.extension();
    let mut files = Vec::new();
    if capture_master {
        let file_name = format!("{}_master.{ext}", spec.file_prefix);
        files.push(export_single_item(
            &spec.output_dir,
            file_name,
            "master",
            None,
            None,
            &master_l,
            &master_r,
            spec,
        )?);
    }

    for (track_id, (buf_l, buf_r)) in stems {
        let track_name = project
            .tracks
            .get(&track_id)
            .map(|t| t.name.as_str().to_string())
            .unwrap_or_else(|| format!("track_{}", track_id.get()));
        let slug = sanitize_file_slug(&track_name);
        let file_name = format!("{}_stem_{}_{slug}.{ext}", spec.file_prefix, track_id.get());
        files.push(export_single_item(
            &spec.output_dir,
            file_name,
            "stem",
            Some(track_id.get()),
            Some(track_name),
            &buf_l,
            &buf_r,
            spec,
        )?);
    }

    let all_passed = files.iter().all(|f| f.passed);
    let mut report = DeliveryExportReport {
        project_name: project.name.as_str().to_string(),
        mode: spec.mode.label().to_string(),
        target_lufs: spec.loudness_target.target_lufs(),
        true_peak_ceiling_dbtp: spec.true_peak_ceiling_dbtp,
        all_passed,
        manifest_path: None,
        files,
    };

    if spec.write_manifest {
        let manifest_path = spec
            .output_dir
            .join(format!("{}_manifest.json", spec.file_prefix));
        let json = report.to_json_string();
        atomic_write_bytes(&manifest_path, json.as_bytes())?;
        report.manifest_path = Some(manifest_path);
    }

    Ok(report)
}
