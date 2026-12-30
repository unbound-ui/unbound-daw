use std::fs::File;
use std::io::{Cursor, Read};
use std::path::Path;

use hound::{SampleFormat, WavReader};

use crate::telemetry::linear_to_dbfs;
use crate::wav_import::resample_mono_sinc;

use super::CabConvolverError;
use super::partitioned_conv::MAX_IR_SAMPLES;
use super::procedural_ir::{
    CAB_PREVIEW_POINTS, FreqResponsePoint, compute_log_frequency_response_64,
};

pub const MAX_WAV_IR_BYTES: u64 = 4 * 1024 * 1024;
pub const MIN_WAV_IR_DURATION_MS: f64 = 1.0;
pub const MAX_WAV_IR_DURATION_MS: f64 = 500.0;
pub const MAX_WAV_IR_CHANNELS: u16 = 2;
pub const MIN_WAV_IR_SAMPLE_RATE_HZ: u32 = 8_000;
pub const MAX_WAV_IR_SAMPLE_RATE_HZ: u32 = 192_000;
pub const MIN_WAV_IR_RMS_DBFS: f64 = -90.0;
pub const DEFAULT_TARGET_IR_ENERGY_DB: f64 = -6.0;
pub const DEFAULT_LEADING_SILENCE_THRESHOLD_DBFS: f64 = -80.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WavIrLoadConfig {
    pub target_sample_rate_hz: u32,
    pub max_bytes: u64,
    pub min_duration_ms: f64,
    pub max_duration_ms: f64,
    pub min_rms_dbfs: f64,
    pub normalize_rms_energy: bool,
    pub target_energy_db: f64,
    pub trim_leading_silence: bool,
    pub leading_silence_threshold_dbfs: f64,
}

impl WavIrLoadConfig {
    pub fn new(target_sample_rate_hz: u32) -> Self {
        Self {
            target_sample_rate_hz,
            max_bytes: MAX_WAV_IR_BYTES,
            min_duration_ms: MIN_WAV_IR_DURATION_MS,
            max_duration_ms: MAX_WAV_IR_DURATION_MS,
            min_rms_dbfs: MIN_WAV_IR_RMS_DBFS,
            normalize_rms_energy: true,
            target_energy_db: DEFAULT_TARGET_IR_ENERGY_DB,
            trim_leading_silence: false,
            leading_silence_threshold_dbfs: DEFAULT_LEADING_SILENCE_THRESHOLD_DBFS,
        }
    }

    pub fn validate(&self) -> Result<(), CabConvolverError> {
        if !(MIN_WAV_IR_SAMPLE_RATE_HZ..=MAX_WAV_IR_SAMPLE_RATE_HZ)
            .contains(&self.target_sample_rate_hz)
        {
            return Err(CabConvolverError::InvalidSampleRate(
                self.target_sample_rate_hz,
            ));
        }
        if self.max_bytes == 0 || self.max_bytes > MAX_WAV_IR_BYTES {
            return Err(CabConvolverError::InvalidParam {
                name: "max_bytes",
                value: self.max_bytes as f64,
            });
        }
        if !self.min_duration_ms.is_finite() || self.min_duration_ms < MIN_WAV_IR_DURATION_MS {
            return Err(CabConvolverError::InvalidParam {
                name: "min_duration_ms",
                value: self.min_duration_ms,
            });
        }
        if !self.max_duration_ms.is_finite()
            || self.max_duration_ms < self.min_duration_ms
            || self.max_duration_ms > MAX_WAV_IR_DURATION_MS
        {
            return Err(CabConvolverError::InvalidParam {
                name: "max_duration_ms",
                value: self.max_duration_ms,
            });
        }
        if !self.min_rms_dbfs.is_finite() || !(-140.0..=0.0).contains(&self.min_rms_dbfs) {
            return Err(CabConvolverError::InvalidParam {
                name: "min_rms_dbfs",
                value: self.min_rms_dbfs,
            });
        }
        if !self.target_energy_db.is_finite() || !(-36.0..=12.0).contains(&self.target_energy_db) {
            return Err(CabConvolverError::InvalidParam {
                name: "target_energy_db",
                value: self.target_energy_db,
            });
        }
        if !self.leading_silence_threshold_dbfs.is_finite()
            || !(-120.0..=-10.0).contains(&self.leading_silence_threshold_dbfs)
        {
            return Err(CabConvolverError::InvalidParam {
                name: "leading_silence_threshold_dbfs",
                value: self.leading_silence_threshold_dbfs,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LoadedWavIr {
    pub left: Vec<f64>,
    pub right: Option<Vec<f64>>,
    pub sample_rate_hz: u32,
    pub original_sample_rate_hz: u32,
    pub original_channels: u16,
    pub bits_per_sample: u16,
    pub trimmed_leading_samples: usize,
    pub original_rms_dbfs: f64,
    pub normalized_energy_linear: f64,
    pub freq_response_64: [FreqResponsePoint; CAB_PREVIEW_POINTS],
}

pub fn load_user_wav_ir(
    path: &Path,
    config: &WavIrLoadConfig,
) -> Result<LoadedWavIr, CabConvolverError> {
    config.validate()?;

    let file = File::open(path)?;
    let metadata = file.metadata()?;
    if !metadata.is_file() {
        return Err(CabConvolverError::InvalidWav(
            "wav ir path is not a regular file".to_string(),
        ));
    }
    let reported_bytes = metadata.len();
    if reported_bytes > config.max_bytes {
        return Err(CabConvolverError::FileTooLarge {
            actual_bytes: reported_bytes,
            max_bytes: config.max_bytes,
        });
    }

    let cap = usize::try_from(reported_bytes.min(64 * 1024)).unwrap_or(0);
    let mut bytes = Vec::with_capacity(cap);
    let mut limited = file.take(config.max_bytes.saturating_add(1));
    limited.read_to_end(&mut bytes)?;

    load_user_wav_ir_bytes(&bytes, config)
}

pub fn load_user_wav_ir_bytes(
    bytes: &[u8],
    config: &WavIrLoadConfig,
) -> Result<LoadedWavIr, CabConvolverError> {
    config.validate()?;

    let actual_bytes = bytes.len() as u64;
    if actual_bytes > config.max_bytes {
        return Err(CabConvolverError::FileTooLarge {
            actual_bytes,
            max_bytes: config.max_bytes,
        });
    }

    let reader = WavReader::new(Cursor::new(bytes))
        .map_err(|e| CabConvolverError::InvalidWav(e.to_string()))?;
    let spec = reader.spec();

    if spec.channels == 0 || spec.channels > MAX_WAV_IR_CHANNELS {
        return Err(CabConvolverError::UnsupportedChannels {
            channels: spec.channels,
            max_channels: MAX_WAV_IR_CHANNELS,
        });
    }
    if !(MIN_WAV_IR_SAMPLE_RATE_HZ..=MAX_WAV_IR_SAMPLE_RATE_HZ).contains(&spec.sample_rate) {
        return Err(CabConvolverError::InvalidSampleRate(spec.sample_rate));
    }

    let max_raw_frames = ((config.max_duration_ms * 1e-3) * f64::from(spec.sample_rate))
        .floor()
        .max(1.0) as usize;

    let (raw_left, raw_right) = decode_channels(reader, spec, max_raw_frames, config)?;

    let raw_duration_ms = ((raw_left.len() as f64) / f64::from(spec.sample_rate)) * 1_000.0;
    if raw_left.is_empty() || raw_duration_ms + 1e-6 < config.min_duration_ms {
        return Err(CabConvolverError::DurationTooShort {
            duration_ms: raw_duration_ms,
            min_duration_ms: config.min_duration_ms,
        });
    }
    if raw_duration_ms - 1e-6 > config.max_duration_ms {
        return Err(CabConvolverError::DurationTooLong {
            duration_ms: raw_duration_ms,
            max_duration_ms: config.max_duration_ms,
        });
    }

    let resampled_left_f32 = if spec.sample_rate != config.target_sample_rate_hz {
        resample_mono_sinc(&raw_left, spec.sample_rate, config.target_sample_rate_hz)
    } else {
        raw_left
    };
    let resampled_right_f32 = raw_right.map(|right_ch| {
        if spec.sample_rate != config.target_sample_rate_hz {
            resample_mono_sinc(&right_ch, spec.sample_rate, config.target_sample_rate_hz)
        } else {
            right_ch
        }
    });

    let mut left: Vec<f64> = resampled_left_f32.into_iter().map(f64::from).collect();
    let mut right: Option<Vec<f64>> =
        resampled_right_f32.map(|ch| ch.into_iter().map(f64::from).collect::<Vec<f64>>());

    if left.len() > MAX_IR_SAMPLES {
        left.truncate(MAX_IR_SAMPLES);
    }
    if let Some(ref mut r) = right {
        if r.len() > left.len() {
            r.truncate(left.len());
        } else if r.len() < left.len() {
            r.resize(left.len(), 0.0);
        }
    }

    let original_rms_dbfs = compute_rms_dbfs(&left, right.as_deref());
    if original_rms_dbfs < config.min_rms_dbfs {
        return Err(CabConvolverError::SilentIr {
            rms_dbfs: original_rms_dbfs,
            min_rms_dbfs: config.min_rms_dbfs,
        });
    }

    let mut trimmed_leading_samples = 0usize;
    if config.trim_leading_silence {
        let threshold = 10.0f64.powf(config.leading_silence_threshold_dbfs / 20.0);
        let first_active = find_first_active_frame(&left, right.as_deref(), threshold);
        if first_active > 0 && first_active < left.len() {
            left.drain(..first_active);
            if let Some(ref mut r) = right {
                r.drain(..first_active);
            }
            trimmed_leading_samples = first_active;
        }
    }

    let normalized_energy_linear = if config.normalize_rms_energy {
        let current_energy = compute_joint_l2_energy(&left, right.as_deref());
        let target_energy = 10.0f64.powf(config.target_energy_db / 20.0);
        if current_energy > 1e-12 {
            let scale = target_energy / current_energy;
            for s in &mut left {
                *s *= scale;
            }
            if let Some(ref mut r) = right {
                for s in r.iter_mut() {
                    *s *= scale;
                }
            }
            target_energy
        } else {
            current_energy
        }
    } else {
        compute_joint_l2_energy(&left, right.as_deref())
    };

    let preview_ir = match right.as_deref() {
        Some(r) => left
            .iter()
            .zip(r.iter())
            .map(|(&l, &rv)| 0.5 * (l + rv))
            .collect::<Vec<f64>>(),
        None => left.clone(),
    };
    let freq_response_64 =
        compute_log_frequency_response_64(&preview_ir, config.target_sample_rate_hz)?;

    Ok(LoadedWavIr {
        left,
        right,
        sample_rate_hz: config.target_sample_rate_hz,
        original_sample_rate_hz: spec.sample_rate,
        original_channels: spec.channels,
        bits_per_sample: spec.bits_per_sample,
        trimmed_leading_samples,
        original_rms_dbfs,
        normalized_energy_linear,
        freq_response_64,
    })
}

fn decode_channels(
    mut reader: WavReader<Cursor<&[u8]>>,
    spec: hound::WavSpec,
    max_raw_frames: usize,
    config: &WavIrLoadConfig,
) -> Result<(Vec<f32>, Option<Vec<f32>>), CabConvolverError> {
    match (spec.sample_format, spec.bits_per_sample) {
        (SampleFormat::Int, 16) => collect_channels(
            reader
                .samples::<i16>()
                .map(|r| r.map(|s| f32::from(s) / 32_768.0)),
            spec.channels,
            spec.sample_rate,
            max_raw_frames,
            config,
        ),
        (SampleFormat::Int, 24) => collect_channels(
            reader
                .samples::<i32>()
                .map(|r| r.map(|s| (f64::from(s) / 8_388_608.0) as f32)),
            spec.channels,
            spec.sample_rate,
            max_raw_frames,
            config,
        ),
        (SampleFormat::Int, 32) => collect_channels(
            reader
                .samples::<i32>()
                .map(|r| r.map(|s| (f64::from(s) / 2_147_483_648.0) as f32)),
            spec.channels,
            spec.sample_rate,
            max_raw_frames,
            config,
        ),
        (SampleFormat::Float, 32) => collect_channels(
            reader.samples::<f32>(),
            spec.channels,
            spec.sample_rate,
            max_raw_frames,
            config,
        ),
        (format, bits_per_sample) => Err(CabConvolverError::UnsupportedSampleFormat {
            format,
            bits_per_sample,
        }),
    }
}

fn collect_channels<I>(
    mut samples: I,
    channels: u16,
    sample_rate_hz: u32,
    max_raw_frames: usize,
    config: &WavIrLoadConfig,
) -> Result<(Vec<f32>, Option<Vec<f32>>), CabConvolverError>
where
    I: Iterator<Item = Result<f32, hound::Error>>,
{
    let is_stereo = channels == 2;
    let init_cap = max_raw_frames.min(16_384);
    let mut left = Vec::with_capacity(init_cap);
    let mut right = if is_stereo {
        Some(Vec::with_capacity(init_cap))
    } else {
        None
    };

    while let Some(first_res) = samples.next() {
        let frame_idx = left.len();
        if frame_idx >= max_raw_frames {
            let duration_ms = (((frame_idx + 1) as f64) / f64::from(sample_rate_hz)) * 1_000.0;
            return Err(CabConvolverError::DurationTooLong {
                duration_ms,
                max_duration_ms: config.max_duration_ms,
            });
        }

        let s_left = first_res.map_err(|e| CabConvolverError::InvalidWav(e.to_string()))?;
        if !s_left.is_finite() {
            return Err(CabConvolverError::NonFiniteSample { index: frame_idx });
        }

        if is_stereo {
            let Some(second_res) = samples.next() else {
                break;
            };
            let s_right = second_res.map_err(|e| CabConvolverError::InvalidWav(e.to_string()))?;
            if !s_right.is_finite() {
                return Err(CabConvolverError::NonFiniteSample { index: frame_idx });
            }
            left.push(s_left);
            if let Some(ref mut r) = right {
                r.push(s_right);
            }
        } else {
            left.push(s_left);
        }
    }

    Ok((left, right))
}

fn compute_rms_dbfs(left: &[f64], right: Option<&[f64]>) -> f64 {
    if left.is_empty() {
        return linear_to_dbfs(0.0);
    }
    let sum_sq_l: f64 = left.iter().map(|&v| v * v).sum();
    let (total_sq, total_count) = match right {
        Some(r) => {
            let sum_sq_r: f64 = r.iter().map(|&v| v * v).sum();
            (sum_sq_l + sum_sq_r, left.len() + r.len())
        }
        None => (sum_sq_l, left.len()),
    };
    let rms = (total_sq / (total_count as f64)).sqrt();
    linear_to_dbfs(rms)
}

fn compute_joint_l2_energy(left: &[f64], right: Option<&[f64]>) -> f64 {
    let sum_sq_l: f64 = left.iter().map(|&v| v * v).sum();
    match right {
        Some(r) => {
            let sum_sq_r: f64 = r.iter().map(|&v| v * v).sum();
            (0.5 * (sum_sq_l + sum_sq_r)).sqrt()
        }
        None => sum_sq_l.sqrt(),
    }
}

fn find_first_active_frame(left: &[f64], right: Option<&[f64]>, threshold: f64) -> usize {
    for (i, &sample_l) in left.iter().enumerate() {
        let peak_l = sample_l.abs();
        let peak_r = right.and_then(|r| r.get(i).copied()).unwrap_or(0.0).abs();
        if peak_l >= threshold || peak_r >= threshold {
            return i;
        }
    }
    0
}
