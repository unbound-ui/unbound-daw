use std::fs::{self, File};
use std::io::{BufWriter, Cursor, Read};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use hound::{SampleFormat, WavReader, WavSpec, WavWriter};
use unbound_daw_core::model::Project;
use unbound_daw_core::timebase::{SampleFrame, SampleRate};

use crate::audio_clip::AudioAssetStore;
use crate::kernel::{BlockOutput, RenderKernel};
use crate::plan::CompiledRenderPlan;
use crate::registry::DspNodeRegistry;
use crate::telemetry::{
    AcousticReport, DetailedAcousticReport, analyze_stereo_slices, analyze_stereo_slices_detailed,
};
use crate::{BLOCK_FRAMES, DspError, RenderSeed};

static TEMP_FILE_SEQ: AtomicU64 = AtomicU64::new(1);

pub const MAX_OFFLINE_WAV_BYTES: u64 = 256 * 1024 * 1024;
pub const MIN_OFFLINE_WAV_SAMPLE_RATE_HZ: u32 = 8_000;
pub const MAX_OFFLINE_WAV_SAMPLE_RATE_HZ: u32 = 192_000;
pub const MAX_OFFLINE_WAV_FRAMES: usize = 33_554_432;
const INITIAL_WAV_CAPACITY_CAP_FRAMES: usize = 65_536;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WavFormat {
    Float32,
    Pcm24,
    Pcm16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OfflineRenderConfig {
    pub sample_rate: SampleRate,
    pub seed: RenderSeed,
    pub start: SampleFrame,
    pub end: SampleFrame,
    pub format: WavFormat,
}

#[derive(Debug, Clone)]
pub struct RenderedStereoBuffer {
    pub sample_rate: SampleRate,
    pub left: Vec<f32>,
    pub right: Vec<f32>,
    pub report: AcousticReport,
}

#[derive(Debug, Clone)]
pub struct RenderedDetailedStereoBuffer {
    pub sample_rate: SampleRate,
    pub left: Vec<f32>,
    pub right: Vec<f32>,
    pub report: DetailedAcousticReport,
}

pub struct OfflineRenderer;

impl OfflineRenderer {
    fn render_raw_stereo(
        project: &Arc<Project>,
        sample_rate: SampleRate,
        seed: RenderSeed,
        start: SampleFrame,
        end: SampleFrame,
        registry: &DspNodeRegistry,
        assets: &AudioAssetStore,
    ) -> Result<(Vec<f32>, Vec<f32>), DspError> {
        if end.get() <= start.get() {
            return Err(DspError::InvalidRenderRange {
                start: start.get(),
                end: end.get(),
            });
        }
        let total_frames =
            usize::try_from(end.get() - start.get()).map_err(|_| DspError::InvalidRenderRange {
                start: start.get(),
                end: end.get(),
            })?;

        let mut plan =
            CompiledRenderPlan::compile_with_assets(project, sample_rate, seed, registry, assets)?;
        let mut kernel = RenderKernel::new(start);
        let mut block = BlockOutput::zeroed();
        let mut left = Vec::with_capacity(total_frames);
        let mut right = Vec::with_capacity(total_frames);

        let mut rendered = 0usize;
        while rendered < total_frames {
            kernel.process_block(&mut plan, true, &[], &mut block);
            let take = (total_frames - rendered).min(BLOCK_FRAMES);
            left.extend_from_slice(&block.left[..take]);
            right.extend_from_slice(&block.right[..take]);
            rendered += take;
        }
        Ok((left, right))
    }

    pub fn render_buffer(
        project: &Arc<Project>,
        sample_rate: SampleRate,
        seed: RenderSeed,
        start: SampleFrame,
        end: SampleFrame,
        registry: &DspNodeRegistry,
    ) -> Result<RenderedStereoBuffer, DspError> {
        Self::render_buffer_with_assets(
            project,
            sample_rate,
            seed,
            start,
            end,
            registry,
            &AudioAssetStore::new(),
        )
    }

    pub fn render_buffer_with_assets(
        project: &Arc<Project>,
        sample_rate: SampleRate,
        seed: RenderSeed,
        start: SampleFrame,
        end: SampleFrame,
        registry: &DspNodeRegistry,
        assets: &AudioAssetStore,
    ) -> Result<RenderedStereoBuffer, DspError> {
        let (left, right) =
            Self::render_raw_stereo(project, sample_rate, seed, start, end, registry, assets)?;
        let report = analyze_stereo_slices(&left, &right, sample_rate);
        Ok(RenderedStereoBuffer {
            sample_rate,
            left,
            right,
            report,
        })
    }

    pub fn render_buffer_detailed(
        project: &Arc<Project>,
        sample_rate: SampleRate,
        seed: RenderSeed,
        start: SampleFrame,
        end: SampleFrame,
        registry: &DspNodeRegistry,
    ) -> Result<RenderedDetailedStereoBuffer, DspError> {
        Self::render_buffer_detailed_with_assets(
            project,
            sample_rate,
            seed,
            start,
            end,
            registry,
            &AudioAssetStore::new(),
        )
    }

    pub fn render_buffer_detailed_with_assets(
        project: &Arc<Project>,
        sample_rate: SampleRate,
        seed: RenderSeed,
        start: SampleFrame,
        end: SampleFrame,
        registry: &DspNodeRegistry,
        assets: &AudioAssetStore,
    ) -> Result<RenderedDetailedStereoBuffer, DspError> {
        let (left, right) =
            Self::render_raw_stereo(project, sample_rate, seed, start, end, registry, assets)?;
        let report = analyze_stereo_slices_detailed(&left, &right, sample_rate);
        Ok(RenderedDetailedStereoBuffer {
            sample_rate,
            left,
            right,
            report,
        })
    }

    pub fn render_to_wav(
        project: &Arc<Project>,
        config: OfflineRenderConfig,
        output_path: &Path,
        registry: &DspNodeRegistry,
    ) -> Result<AcousticReport, DspError> {
        Self::render_to_wav_with_assets(
            project,
            config,
            output_path,
            registry,
            &AudioAssetStore::new(),
        )
    }

    pub fn render_to_wav_with_assets(
        project: &Arc<Project>,
        config: OfflineRenderConfig,
        output_path: &Path,
        registry: &DspNodeRegistry,
        assets: &AudioAssetStore,
    ) -> Result<AcousticReport, DspError> {
        let buffer = Self::render_buffer_with_assets(
            project,
            config.sample_rate,
            config.seed,
            config.start,
            config.end,
            registry,
            assets,
        )?;
        write_wav_atomic(
            output_path,
            config.sample_rate,
            config.format,
            &buffer.left,
            &buffer.right,
        )?;
        Ok(buffer.report)
    }

    pub fn render_to_wav_detailed(
        project: &Arc<Project>,
        config: OfflineRenderConfig,
        output_path: &Path,
        registry: &DspNodeRegistry,
    ) -> Result<DetailedAcousticReport, DspError> {
        Self::render_to_wav_detailed_with_assets(
            project,
            config,
            output_path,
            registry,
            &AudioAssetStore::new(),
        )
    }

    pub fn render_to_wav_detailed_with_assets(
        project: &Arc<Project>,
        config: OfflineRenderConfig,
        output_path: &Path,
        registry: &DspNodeRegistry,
        assets: &AudioAssetStore,
    ) -> Result<DetailedAcousticReport, DspError> {
        let buffer = Self::render_buffer_detailed_with_assets(
            project,
            config.sample_rate,
            config.seed,
            config.start,
            config.end,
            registry,
            assets,
        )?;
        write_wav_atomic(
            output_path,
            config.sample_rate,
            config.format,
            &buffer.left,
            &buffer.right,
        )?;
        Ok(buffer.report)
    }
}

pub fn read_wav_stereo(path: &Path) -> Result<(SampleRate, Vec<f32>, Vec<f32>), DspError> {
    let file = File::open(path)?;
    let metadata = file.metadata()?;
    if !metadata.is_file() {
        return Err(DspError::Wav("wav path is not a regular file".to_string()));
    }
    let reported_bytes = metadata.len();
    if reported_bytes > MAX_OFFLINE_WAV_BYTES {
        return Err(DspError::Wav(format!(
            "wav file size {reported_bytes} bytes exceeds limit {MAX_OFFLINE_WAV_BYTES} bytes"
        )));
    }

    let initial_buf_cap = usize::try_from(reported_bytes.min(64 * 1024)).unwrap_or(0);
    let mut bytes = Vec::with_capacity(initial_buf_cap);
    let mut limited = file.take(MAX_OFFLINE_WAV_BYTES.saturating_add(1));
    limited.read_to_end(&mut bytes)?;
    let actual_bytes = bytes.len() as u64;
    if actual_bytes > MAX_OFFLINE_WAV_BYTES {
        return Err(DspError::Wav(format!(
            "wav file size {actual_bytes} bytes exceeds limit {MAX_OFFLINE_WAV_BYTES} bytes"
        )));
    }

    let mut reader =
        WavReader::new(Cursor::new(bytes.as_slice())).map_err(|e| DspError::Wav(e.to_string()))?;
    let spec = reader.spec();
    if spec.channels != 2 {
        return Err(DspError::Wav(format!(
            "expected 2 channels, got {}",
            spec.channels
        )));
    }
    if !(MIN_OFFLINE_WAV_SAMPLE_RATE_HZ..=MAX_OFFLINE_WAV_SAMPLE_RATE_HZ)
        .contains(&spec.sample_rate)
    {
        return Err(DspError::Wav(format!(
            "unsupported wav sample rate {} Hz; allowed {MIN_OFFLINE_WAV_SAMPLE_RATE_HZ}..={MAX_OFFLINE_WAV_SAMPLE_RATE_HZ} Hz",
            spec.sample_rate
        )));
    }
    let sample_rate = SampleRate::new(spec.sample_rate)?;
    let frame_count = usize::try_from(reader.len())
        .map_err(|_| DspError::Wav("wav frame count overflow".to_string()))?
        / 2;
    if frame_count > MAX_OFFLINE_WAV_FRAMES {
        return Err(DspError::Wav(format!(
            "wav frame count {frame_count} exceeds limit {MAX_OFFLINE_WAV_FRAMES}"
        )));
    }
    let initial_cap = frame_count.min(INITIAL_WAV_CAPACITY_CAP_FRAMES);
    let mut left = Vec::with_capacity(initial_cap);
    let mut right = Vec::with_capacity(initial_cap);

    match (spec.sample_format, spec.bits_per_sample) {
        (SampleFormat::Float, 32) => {
            let mut iter = reader.samples::<f32>();
            while let Some(l_res) = iter.next() {
                if left.len() >= MAX_OFFLINE_WAV_FRAMES {
                    return Err(DspError::Wav(format!(
                        "wav frame count exceeds limit {MAX_OFFLINE_WAV_FRAMES}"
                    )));
                }
                let lv = l_res.map_err(|e| DspError::Wav(e.to_string()))?;
                let r_res = iter
                    .next()
                    .ok_or_else(|| DspError::Wav("truncated stereo wav frame".to_string()))?;
                let rv = r_res.map_err(|e| DspError::Wav(e.to_string()))?;
                if !lv.is_finite() || !rv.is_finite() {
                    return Err(DspError::Wav(format!(
                        "non-finite wav sample at frame {}",
                        left.len()
                    )));
                }
                left.push(lv);
                right.push(rv);
            }
        }
        (SampleFormat::Int, 24) => {
            let scale = 1.0 / 8_388_607.0_f32;
            let mut iter = reader.samples::<i32>();
            while let Some(l_res) = iter.next() {
                if left.len() >= MAX_OFFLINE_WAV_FRAMES {
                    return Err(DspError::Wav(format!(
                        "wav frame count exceeds limit {MAX_OFFLINE_WAV_FRAMES}"
                    )));
                }
                let lv = l_res.map_err(|e| DspError::Wav(e.to_string()))? as f32 * scale;
                let r_res = iter
                    .next()
                    .ok_or_else(|| DspError::Wav("truncated stereo wav frame".to_string()))?;
                let rv = r_res.map_err(|e| DspError::Wav(e.to_string()))? as f32 * scale;
                left.push(lv);
                right.push(rv);
            }
        }
        (SampleFormat::Int, 16) => {
            let scale = 1.0 / 32_767.0_f32;
            let mut iter = reader.samples::<i16>();
            while let Some(l_res) = iter.next() {
                if left.len() >= MAX_OFFLINE_WAV_FRAMES {
                    return Err(DspError::Wav(format!(
                        "wav frame count exceeds limit {MAX_OFFLINE_WAV_FRAMES}"
                    )));
                }
                let lv = f32::from(l_res.map_err(|e| DspError::Wav(e.to_string()))?) * scale;
                let r_res = iter
                    .next()
                    .ok_or_else(|| DspError::Wav("truncated stereo wav frame".to_string()))?;
                let rv = f32::from(r_res.map_err(|e| DspError::Wav(e.to_string()))?) * scale;
                left.push(lv);
                right.push(rv);
            }
        }
        (fmt, bits) => {
            return Err(DspError::Wav(format!(
                "unsupported wav format {:?} ({} bits)",
                fmt, bits
            )));
        }
    }

    Ok((sample_rate, left, right))
}

fn write_wav_atomic(
    output_path: &Path,
    sample_rate: SampleRate,
    format: WavFormat,
    left: &[f32],
    right: &[f32],
) -> Result<(), DspError> {
    let parent = output_path.parent().unwrap_or_else(|| Path::new("."));
    if !parent.as_os_str().is_empty() {
        fs::create_dir_all(parent)?;
    }

    let tmp_path = build_temp_path(output_path);
    let write_res = write_wav_file(&tmp_path, sample_rate, format, left, right);
    if let Err(err) = write_res {
        let _ = fs::remove_file(&tmp_path);
        return Err(err);
    }

    if let Err(err) = sync_file(&tmp_path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(err);
    }

    if let Err(err) = fs::rename(&tmp_path, output_path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(DspError::Io(err));
    }

    Ok(())
}

fn write_wav_file(
    path: &Path,
    sample_rate: SampleRate,
    format: WavFormat,
    left: &[f32],
    right: &[f32],
) -> Result<(), DspError> {
    let spec = match format {
        WavFormat::Float32 => WavSpec {
            channels: 2,
            sample_rate: sample_rate.get(),
            bits_per_sample: 32,
            sample_format: SampleFormat::Float,
        },
        WavFormat::Pcm24 => WavSpec {
            channels: 2,
            sample_rate: sample_rate.get(),
            bits_per_sample: 24,
            sample_format: SampleFormat::Int,
        },
        WavFormat::Pcm16 => WavSpec {
            channels: 2,
            sample_rate: sample_rate.get(),
            bits_per_sample: 16,
            sample_format: SampleFormat::Int,
        },
    };

    let file = File::create(path)?;
    let buf_writer = BufWriter::new(file);
    let mut writer = WavWriter::new(buf_writer, spec).map_err(|e| DspError::Wav(e.to_string()))?;

    match format {
        WavFormat::Float32 => {
            for (&l, &r) in left.iter().zip(right.iter()) {
                writer
                    .write_sample(l)
                    .map_err(|e| DspError::Wav(e.to_string()))?;
                writer
                    .write_sample(r)
                    .map_err(|e| DspError::Wav(e.to_string()))?;
            }
        }
        WavFormat::Pcm24 => {
            for (&l_in, &r_in) in left.iter().zip(right.iter()) {
                let l = (f64::from(l_in).clamp(-1.0, 1.0) * 8_388_607.0).round() as i32;
                let r = (f64::from(r_in).clamp(-1.0, 1.0) * 8_388_607.0).round() as i32;
                writer
                    .write_sample(l)
                    .map_err(|e| DspError::Wav(e.to_string()))?;
                writer
                    .write_sample(r)
                    .map_err(|e| DspError::Wav(e.to_string()))?;
            }
        }
        WavFormat::Pcm16 => {
            for (&l_in, &r_in) in left.iter().zip(right.iter()) {
                let l = (f64::from(l_in).clamp(-1.0, 1.0) * 32_767.0).round() as i16;
                let r = (f64::from(r_in).clamp(-1.0, 1.0) * 32_767.0).round() as i16;
                writer
                    .write_sample(l)
                    .map_err(|e| DspError::Wav(e.to_string()))?;
                writer
                    .write_sample(r)
                    .map_err(|e| DspError::Wav(e.to_string()))?;
            }
        }
    }

    writer
        .finalize()
        .map_err(|e| DspError::Wav(e.to_string()))?;
    Ok(())
}

fn sync_file(path: &Path) -> Result<(), DspError> {
    let file = fs::OpenOptions::new().write(true).open(path)?;
    file.sync_all()?;
    Ok(())
}

fn build_temp_path(output_path: &Path) -> PathBuf {
    let seq = TEMP_FILE_SEQ.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    let file_name = output_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("render.wav");
    let tmp_name = format!(".{file_name}.tmp.{pid}.{seq}");
    output_path.with_file_name(tmp_name)
}
