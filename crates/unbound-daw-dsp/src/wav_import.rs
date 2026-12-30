use std::f64::consts::{PI, TAU};
use std::fs::File;
use std::io::{Cursor, Read};
use std::path::Path;

use hound::{SampleFormat, WavReader};
use thiserror::Error;
use unbound_daw_core::acoustic::DEFAULT_MIN_RMS_DBFS;
use unbound_daw_core::audio_to_patch::{ReferenceAudioMeta, ReferenceWavSampleFormat};
use unbound_daw_core::timebase::SampleRate;

use crate::telemetry::{analyze_stereo_slices_detailed, linear_to_dbfs};

pub const MAX_REFERENCE_WAV_BYTES: u64 = 32 * 1024 * 1024;
pub const HARD_MAX_REFERENCE_WAV_BYTES: u64 = 64 * 1024 * 1024;
pub const MIN_REFERENCE_WAV_DURATION_SECS: f64 = 0.05;
pub const DEFAULT_MAX_REFERENCE_WAV_DURATION_SECS: f64 = 15.0;
pub const HARD_MAX_REFERENCE_WAV_DURATION_SECS: f64 = 30.0;
pub const MAX_REFERENCE_WAV_CHANNELS: u16 = 8;
pub const MIN_REFERENCE_WAV_SAMPLE_RATE_HZ: u32 = 8_000;
pub const MAX_REFERENCE_WAV_SAMPLE_RATE_HZ: u32 = 192_000;
pub const DEFAULT_ANALYSIS_SAMPLE_RATE_HZ: u32 = 48_000;

const SINC_HALF_TAPS: isize = 8;
const INITIAL_CAPACITY_CAP_FRAMES: usize = 65_536;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ReferenceWavImportConfig {
    pub max_bytes: u64,
    pub min_duration_secs: f64,
    pub max_duration_secs: f64,
    pub max_channels: u16,
    pub min_sample_rate_hz: u32,
    pub max_sample_rate_hz: u32,
    pub target_sample_rate: SampleRate,
    pub min_rms_dbfs: f64,
    pub truncate_on_duration_exceeded: bool,
}

fn default_analysis_sample_rate() -> SampleRate {
    match SampleRate::new(DEFAULT_ANALYSIS_SAMPLE_RATE_HZ) {
        Ok(rate) => rate,
        Err(_) => std::process::abort(),
    }
}

impl Default for ReferenceWavImportConfig {
    fn default() -> Self {
        Self {
            max_bytes: MAX_REFERENCE_WAV_BYTES,
            min_duration_secs: MIN_REFERENCE_WAV_DURATION_SECS,
            max_duration_secs: DEFAULT_MAX_REFERENCE_WAV_DURATION_SECS,
            max_channels: MAX_REFERENCE_WAV_CHANNELS,
            min_sample_rate_hz: MIN_REFERENCE_WAV_SAMPLE_RATE_HZ,
            max_sample_rate_hz: MAX_REFERENCE_WAV_SAMPLE_RATE_HZ,
            target_sample_rate: default_analysis_sample_rate(),
            min_rms_dbfs: DEFAULT_MIN_RMS_DBFS,
            truncate_on_duration_exceeded: false,
        }
    }
}

impl ReferenceWavImportConfig {
    pub fn validate(&self) -> Result<(), WavImportError> {
        if self.max_bytes == 0 || self.max_bytes > HARD_MAX_REFERENCE_WAV_BYTES {
            return Err(WavImportError::InvalidConfig(format!(
                "max_bytes must be within 1..={HARD_MAX_REFERENCE_WAV_BYTES}"
            )));
        }
        if !self.min_duration_secs.is_finite() || self.min_duration_secs <= 0.0 {
            return Err(WavImportError::InvalidConfig(
                "min_duration_secs must be finite and greater than zero".to_string(),
            ));
        }
        if !self.max_duration_secs.is_finite()
            || self.max_duration_secs < self.min_duration_secs
            || self.max_duration_secs > HARD_MAX_REFERENCE_WAV_DURATION_SECS
        {
            return Err(WavImportError::InvalidConfig(format!(
                "max_duration_secs must be finite and within {}..={HARD_MAX_REFERENCE_WAV_DURATION_SECS}",
                self.min_duration_secs
            )));
        }
        if self.max_channels == 0 || self.max_channels > MAX_REFERENCE_WAV_CHANNELS {
            return Err(WavImportError::InvalidConfig(format!(
                "max_channels must be within 1..={MAX_REFERENCE_WAV_CHANNELS}"
            )));
        }
        if self.min_sample_rate_hz < MIN_REFERENCE_WAV_SAMPLE_RATE_HZ
            || self.max_sample_rate_hz > MAX_REFERENCE_WAV_SAMPLE_RATE_HZ
            || self.min_sample_rate_hz > self.max_sample_rate_hz
        {
            return Err(WavImportError::InvalidConfig(format!(
                "sample rate bounds must lie within {MIN_REFERENCE_WAV_SAMPLE_RATE_HZ}..={MAX_REFERENCE_WAV_SAMPLE_RATE_HZ} Hz"
            )));
        }
        if !self.min_rms_dbfs.is_finite() {
            return Err(WavImportError::InvalidConfig(
                "min_rms_dbfs must be finite".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ImportedReferenceAudio {
    pub meta: ReferenceAudioMeta,
    pub mono_samples: Vec<f32>,
}

#[derive(Debug, Error)]
pub enum WavImportError {
    #[error("invalid wav import config: {0}")]
    InvalidConfig(String),
    #[error("failed to read wav file: {0}")]
    Io(#[from] std::io::Error),
    #[error("wav file size {actual_bytes} bytes exceeds limit {max_bytes} bytes")]
    FileTooLarge { actual_bytes: u64, max_bytes: u64 },
    #[error("malformed or unsupported wav container: {0}")]
    InvalidWav(String),
    #[error("unsupported channel count {channels}; allowed 1..={max_channels}")]
    UnsupportedChannels { channels: u16, max_channels: u16 },
    #[error("unsupported sample rate {sample_rate_hz} Hz; allowed {min_hz}..={max_hz} Hz")]
    UnsupportedSampleRate {
        sample_rate_hz: u32,
        min_hz: u32,
        max_hz: u32,
    },
    #[error("unsupported sample format {format:?} with {bits_per_sample} bits per sample")]
    UnsupportedSampleFormat {
        format: SampleFormat,
        bits_per_sample: u16,
    },
    #[error("non-finite audio sample detected at frame {frame}, channel {channel}")]
    NonFiniteSample { frame: usize, channel: u16 },
    #[error("wav duration {duration_secs:.3}s is shorter than minimum {min_duration_secs:.3}s")]
    DurationTooShort {
        duration_secs: f64,
        min_duration_secs: f64,
    },
    #[error("wav duration {duration_secs:.3}s exceeds maximum {max_duration_secs:.3}s")]
    DurationExceeded {
        duration_secs: f64,
        max_duration_secs: f64,
    },
    #[error("reference wav is effectively silent: rms {rms_dbfs:.2} dBFS < {min_rms_dbfs:.2} dBFS")]
    SilentAudio { rms_dbfs: f64, min_rms_dbfs: f64 },
}

impl WavImportError {
    pub fn machine_code(&self) -> &'static str {
        match self {
            Self::InvalidConfig(_) => "reference_wav_invalid_config",
            Self::Io(_) => "reference_wav_io_error",
            Self::FileTooLarge { .. } => "reference_wav_too_large",
            Self::InvalidWav(_) => "reference_wav_invalid",
            Self::UnsupportedChannels { .. } => "reference_wav_unsupported_channels",
            Self::UnsupportedSampleRate { .. } => "reference_wav_unsupported_sample_rate",
            Self::UnsupportedSampleFormat { .. } => "reference_wav_unsupported_format",
            Self::NonFiniteSample { .. } => "reference_wav_non_finite",
            Self::DurationTooShort { .. } => "reference_wav_duration_too_short",
            Self::DurationExceeded { .. } => "reference_wav_duration_exceeded",
            Self::SilentAudio { .. } => "reference_wav_silent",
        }
    }
}

pub fn import_reference_wav(
    path: &Path,
    config: &ReferenceWavImportConfig,
) -> Result<ImportedReferenceAudio, WavImportError> {
    config.validate()?;

    let file = File::open(path)?;
    let metadata = file.metadata()?;
    if !metadata.is_file() {
        return Err(WavImportError::InvalidWav(
            "reference wav path is not a regular file".to_string(),
        ));
    }
    let reported_bytes = metadata.len();
    if reported_bytes > config.max_bytes {
        return Err(WavImportError::FileTooLarge {
            actual_bytes: reported_bytes,
            max_bytes: config.max_bytes,
        });
    }

    let initial_buf_cap = usize::try_from(reported_bytes.min(64 * 1024)).unwrap_or(0);
    let mut bytes = Vec::with_capacity(initial_buf_cap);
    let mut limited = file.take(config.max_bytes.saturating_add(1));
    limited.read_to_end(&mut bytes)?;
    let file_size_bytes = bytes.len() as u64;
    if file_size_bytes > config.max_bytes {
        return Err(WavImportError::FileTooLarge {
            actual_bytes: file_size_bytes,
            max_bytes: config.max_bytes,
        });
    }

    let reader = WavReader::new(Cursor::new(bytes))
        .map_err(|e| WavImportError::InvalidWav(e.to_string()))?;
    let spec = reader.spec();

    if spec.channels == 0 || spec.channels > config.max_channels {
        return Err(WavImportError::UnsupportedChannels {
            channels: spec.channels,
            max_channels: config.max_channels,
        });
    }
    if spec.sample_rate < config.min_sample_rate_hz || spec.sample_rate > config.max_sample_rate_hz
    {
        return Err(WavImportError::UnsupportedSampleRate {
            sample_rate_hz: spec.sample_rate,
            min_hz: config.min_sample_rate_hz,
            max_hz: config.max_sample_rate_hz,
        });
    }

    let sample_format = match (spec.sample_format, spec.bits_per_sample) {
        (SampleFormat::Int, 8) => ReferenceWavSampleFormat::Pcm8,
        (SampleFormat::Int, 16) => ReferenceWavSampleFormat::Pcm16,
        (SampleFormat::Int, 24) => ReferenceWavSampleFormat::Pcm24,
        (SampleFormat::Int, 32) => ReferenceWavSampleFormat::Pcm32,
        (SampleFormat::Float, 32) => ReferenceWavSampleFormat::Float32,
        (format, bits_per_sample) => {
            return Err(WavImportError::UnsupportedSampleFormat {
                format,
                bits_per_sample,
            });
        }
    };

    let max_allowed_frames =
        ((config.max_duration_secs * f64::from(spec.sample_rate)).floor() as usize).max(1);
    let header_frames = (reader.len() as usize) / usize::from(spec.channels);
    let initial_cap = header_frames
        .min(max_allowed_frames)
        .min(INITIAL_CAPACITY_CAP_FRAMES);

    let (raw_mono, truncated) = decode_streaming_mono(
        reader,
        sample_format,
        spec.channels,
        spec.sample_rate,
        max_allowed_frames,
        initial_cap,
        config,
    )?;

    let raw_duration_secs = (raw_mono.len() as f64) / f64::from(spec.sample_rate);
    if raw_mono.is_empty() || raw_duration_secs + 1e-9 < config.min_duration_secs {
        return Err(WavImportError::DurationTooShort {
            duration_secs: raw_duration_secs,
            min_duration_secs: config.min_duration_secs,
        });
    }

    let target_rate_hz = config.target_sample_rate.get();
    let resampled = spec.sample_rate != target_rate_hz;
    let mono_samples = if resampled {
        resample_mono_sinc(&raw_mono, spec.sample_rate, target_rate_hz)
    } else {
        raw_mono
    };

    let (peak_dbfs, rms_dbfs) = compute_mono_levels_dbfs(&mono_samples);
    if rms_dbfs < config.min_rms_dbfs {
        return Err(WavImportError::SilentAudio {
            rms_dbfs,
            min_rms_dbfs: config.min_rms_dbfs,
        });
    }

    let detailed_report =
        analyze_stereo_slices_detailed(&mono_samples, &mono_samples, config.target_sample_rate);
    let frame_count = mono_samples.len();
    let duration_secs = (frame_count as f64) / f64::from(target_rate_hz);
    let file_name = path
        .file_name()
        .and_then(|s| s.to_str())
        .filter(|s| !s.is_empty())
        .unwrap_or("reference.wav")
        .to_string();

    let meta = ReferenceAudioMeta {
        file_name,
        source_path: Some(path.to_string_lossy().into_owned()),
        original_sample_rate_hz: spec.sample_rate,
        analysis_sample_rate_hz: target_rate_hz,
        original_channels: spec.channels,
        sample_format,
        bits_per_sample: spec.bits_per_sample,
        file_size_bytes,
        frame_count,
        duration_secs,
        peak_dbfs,
        rms_dbfs,
        resampled,
        downmixed_to_mono: spec.channels > 1,
        truncated,
        detailed_report,
    };

    Ok(ImportedReferenceAudio { meta, mono_samples })
}

fn decode_streaming_mono(
    mut reader: WavReader<Cursor<Vec<u8>>>,
    sample_format: ReferenceWavSampleFormat,
    channels: u16,
    sample_rate_hz: u32,
    max_allowed_frames: usize,
    initial_cap: usize,
    config: &ReferenceWavImportConfig,
) -> Result<(Vec<f32>, bool), WavImportError> {
    match sample_format {
        ReferenceWavSampleFormat::Pcm8 => collect_mono_frames(
            reader
                .samples::<i8>()
                .map(|r| r.map(|s| f32::from(s) / 128.0)),
            channels,
            sample_rate_hz,
            max_allowed_frames,
            initial_cap,
            config,
        ),
        ReferenceWavSampleFormat::Pcm16 => collect_mono_frames(
            reader
                .samples::<i16>()
                .map(|r| r.map(|s| f32::from(s) / 32_768.0)),
            channels,
            sample_rate_hz,
            max_allowed_frames,
            initial_cap,
            config,
        ),
        ReferenceWavSampleFormat::Pcm24 => collect_mono_frames(
            reader
                .samples::<i32>()
                .map(|r| r.map(|s| (s as f32) / 8_388_608.0)),
            channels,
            sample_rate_hz,
            max_allowed_frames,
            initial_cap,
            config,
        ),
        ReferenceWavSampleFormat::Pcm32 => collect_mono_frames(
            reader
                .samples::<i32>()
                .map(|r| r.map(|s| (f64::from(s) / 2_147_483_648.0) as f32)),
            channels,
            sample_rate_hz,
            max_allowed_frames,
            initial_cap,
            config,
        ),
        ReferenceWavSampleFormat::Float32 => collect_mono_frames(
            reader.samples::<f32>(),
            channels,
            sample_rate_hz,
            max_allowed_frames,
            initial_cap,
            config,
        ),
    }
}

fn collect_mono_frames<I>(
    mut samples: I,
    channels: u16,
    sample_rate_hz: u32,
    max_allowed_frames: usize,
    initial_cap: usize,
    config: &ReferenceWavImportConfig,
) -> Result<(Vec<f32>, bool), WavImportError>
where
    I: Iterator<Item = Result<f32, hound::Error>>,
{
    let ch_count = usize::from(channels);
    let inv_ch = 1.0 / (ch_count as f64);
    let mut mono = Vec::with_capacity(initial_cap);
    let mut truncated = false;

    while let Some(first_res) = samples.next() {
        let frame_idx = mono.len();
        if frame_idx >= max_allowed_frames {
            if config.truncate_on_duration_exceeded {
                truncated = true;
                break;
            }
            let duration_secs = ((frame_idx + 1) as f64) / f64::from(sample_rate_hz);
            return Err(WavImportError::DurationExceeded {
                duration_secs,
                max_duration_secs: config.max_duration_secs,
            });
        }

        let first = first_res.map_err(|e| WavImportError::InvalidWav(e.to_string()))?;
        if !first.is_finite() {
            return Err(WavImportError::NonFiniteSample {
                frame: frame_idx,
                channel: 0,
            });
        }

        let mut acc = f64::from(first);
        let mut complete_frame = true;
        for ch in 1..channels {
            let Some(next_res) = samples.next() else {
                complete_frame = false;
                break;
            };
            let sample = next_res.map_err(|e| WavImportError::InvalidWav(e.to_string()))?;
            if !sample.is_finite() {
                return Err(WavImportError::NonFiniteSample {
                    frame: frame_idx,
                    channel: ch,
                });
            }
            acc += f64::from(sample);
        }
        if !complete_frame {
            break;
        }
        mono.push((acc * inv_ch) as f32);
    }

    Ok((mono, truncated))
}

pub fn resample_mono_sinc(input: &[f32], src_rate_hz: u32, dst_rate_hz: u32) -> Vec<f32> {
    if input.is_empty() || src_rate_hz == 0 || dst_rate_hz == 0 {
        return Vec::new();
    }
    if src_rate_hz == dst_rate_hz {
        return input.to_vec();
    }

    let src_f = f64::from(src_rate_hz);
    let dst_f = f64::from(dst_rate_hz);
    let ratio = dst_f / src_f;
    let out_len = ((input.len() as f64) * ratio).round().max(1.0) as usize;
    let cutoff = if dst_rate_hz < src_rate_hz {
        0.45 * (dst_f / src_f)
    } else {
        0.45
    };
    let half_taps_f = SINC_HALF_TAPS as f64;
    let two_half_taps_f = 2.0 * half_taps_f;
    let input_len = input.len() as isize;

    let mut output = Vec::with_capacity(out_len);
    for out_idx in 0..out_len {
        let src_pos = (out_idx as f64) * (src_f / dst_f);
        let center = src_pos.floor() as isize;
        let start_k = center - (SINC_HALF_TAPS - 1);
        let end_k = center + SINC_HALF_TAPS;

        let mut acc = 0.0_f64;
        let mut weight_sum = 0.0_f64;

        for k in start_k..=end_k {
            if k < 0 || k >= input_len {
                continue;
            }
            let x = src_pos - (k as f64);
            if x.abs() >= half_taps_f {
                continue;
            }
            let sinc_arg = 2.0 * cutoff * x;
            let sinc = if sinc_arg.abs() < 1e-12 {
                1.0
            } else {
                let pi_arg = PI * sinc_arg;
                pi_arg.sin() / pi_arg
            };
            let u = (x + half_taps_f) / two_half_taps_f;
            let window = 0.42 - 0.5 * (TAU * u).cos() + 0.08 * (2.0 * TAU * u).cos();
            let weight = sinc * window;
            if let Some(&sample) = input.get(k as usize) {
                acc += f64::from(sample) * weight;
                weight_sum += weight;
            }
        }

        let sample = if weight_sum.abs() > 1e-12 {
            (acc / weight_sum) as f32
        } else {
            0.0
        };
        output.push(sample);
    }

    output
}

fn compute_mono_levels_dbfs(samples: &[f32]) -> (f64, f64) {
    if samples.is_empty() {
        return (linear_to_dbfs(0.0), linear_to_dbfs(0.0));
    }
    let mut peak_abs = 0.0_f64;
    let mut sum_sq = 0.0_f64;
    for &sample in samples {
        let v = f64::from(sample);
        let a = v.abs();
        if a > peak_abs {
            peak_abs = a;
        }
        sum_sq += v * v;
    }
    let rms_abs = (sum_sq / (samples.len() as f64)).sqrt();
    (linear_to_dbfs(peak_abs), linear_to_dbfs(rms_abs))
}
