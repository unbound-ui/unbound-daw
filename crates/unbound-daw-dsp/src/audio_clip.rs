use std::collections::BTreeMap;
use std::f64::consts::FRAC_PI_2;
use std::fs::File;
use std::io::{Cursor, Read};
use std::path::Path;
use std::sync::Arc;

use hound::{SampleFormat, WavReader};
use thiserror::Error;
use unbound_daw_core::audio_clip::{
    AudioFadeCurve, MAX_AUDIO_ASSET_CHANNELS, MAX_AUDIO_ASSET_SAMPLE_RATE_HZ,
    MIN_AUDIO_ASSET_CHANNELS, MIN_AUDIO_ASSET_SAMPLE_RATE_HZ, WaveformPeaks,
};
use unbound_daw_core::autosave::fnv1a_64;
use unbound_daw_core::id::{AudioAssetId, AudioClipId};

use crate::BLOCK_FRAMES;
use crate::wav_import::resample_mono_sinc;
use crate::waveform::build_waveform_peaks;

pub const MAX_AUDIO_CLIP_WAV_BYTES: u64 = 128 * 1024 * 1024;
pub const MAX_AUDIO_CLIP_DURATION_SECS: f64 = 600.0;
const INITIAL_CAPACITY_CAP_FRAMES: usize = 65_536;

#[derive(Debug, Error)]
pub enum AudioClipLoadError {
    #[error("failed to read audio clip wav file: {0}")]
    Io(#[from] std::io::Error),
    #[error("audio clip wav size {actual_bytes} bytes exceeds limit {max_bytes} bytes")]
    FileTooLarge { actual_bytes: u64, max_bytes: u64 },
    #[error("malformed or unsupported audio clip wav container: {0}")]
    InvalidWav(String),
    #[error(
        "unsupported channel count {channels}; allowed {MIN_AUDIO_ASSET_CHANNELS}..={MAX_AUDIO_ASSET_CHANNELS}"
    )]
    UnsupportedChannels { channels: u16 },
    #[error(
        "unsupported sample rate {sample_rate_hz} Hz; allowed {MIN_AUDIO_ASSET_SAMPLE_RATE_HZ}..={MAX_AUDIO_ASSET_SAMPLE_RATE_HZ} Hz"
    )]
    UnsupportedSampleRate { sample_rate_hz: u32 },
    #[error("unsupported sample format {format:?} with {bits_per_sample} bits per sample")]
    UnsupportedSampleFormat {
        format: SampleFormat,
        bits_per_sample: u16,
    },
    #[error("non-finite audio sample detected at frame {frame}, channel {channel}")]
    NonFiniteSample { frame: usize, channel: u16 },
    #[error("audio clip wav contains zero frames")]
    EmptyAudio,
    #[error("audio clip duration {duration_secs:.3}s exceeds maximum {max_duration_secs:.3}s")]
    DurationExceeded {
        duration_secs: f64,
        max_duration_secs: f64,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct DecodedAudioAsset {
    pub asset_id: AudioAssetId,
    pub sample_rate_hz: u32,
    pub original_channels: u16,
    pub left: Arc<[f32]>,
    pub right: Arc<[f32]>,
    pub content_fnv1a_64: u64,
    pub peaks: WaveformPeaks,
}

impl DecodedAudioAsset {
    pub fn from_stereo_samples(
        asset_id: AudioAssetId,
        sample_rate_hz: u32,
        original_channels: u16,
        left: Vec<f32>,
        right: Vec<f32>,
        content_fnv1a_64: u64,
    ) -> Self {
        let len = left.len().min(right.len());
        let left_trimmed = if left.len() == len {
            left
        } else {
            left[..len].to_vec()
        };
        let right_trimmed = if right.len() == len {
            right
        } else {
            right[..len].to_vec()
        };
        let peaks = build_waveform_peaks(
            &left_trimmed,
            &right_trimmed,
            sample_rate_hz,
            original_channels,
        );
        Self {
            asset_id,
            sample_rate_hz,
            original_channels,
            left: Arc::from(left_trimmed),
            right: Arc::from(right_trimmed),
            content_fnv1a_64,
            peaks,
        }
    }

    pub fn frame_count(&self) -> u64 {
        self.left.len().min(self.right.len()) as u64
    }
}

#[derive(Debug, Clone, Default)]
pub struct AudioAssetStore {
    assets: BTreeMap<AudioAssetId, Arc<DecodedAudioAsset>>,
}

impl AudioAssetStore {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn insert(&mut self, asset: Arc<DecodedAudioAsset>) -> Option<Arc<DecodedAudioAsset>> {
        self.assets.insert(asset.asset_id, asset)
    }

    pub fn get(&self, asset_id: AudioAssetId) -> Option<&Arc<DecodedAudioAsset>> {
        self.assets.get(&asset_id)
    }

    pub fn remove(&mut self, asset_id: AudioAssetId) -> Option<Arc<DecodedAudioAsset>> {
        self.assets.remove(&asset_id)
    }

    pub fn contains(&self, asset_id: AudioAssetId) -> bool {
        self.assets.contains_key(&asset_id)
    }

    pub fn len(&self) -> usize {
        self.assets.len()
    }

    pub fn is_empty(&self) -> bool {
        self.assets.is_empty()
    }

    pub fn iter(&self) -> impl Iterator<Item = (&AudioAssetId, &Arc<DecodedAudioAsset>)> {
        self.assets.iter()
    }
}

#[derive(Debug, Clone)]
pub struct CompiledAudioClip {
    pub clip_id: AudioClipId,
    pub start_frame: u64,
    pub end_frame: u64,
    pub source_offset_frames: u64,
    pub gain_linear: f64,
    pub fade_in_frames: u64,
    pub fade_out_frames: u64,
    pub fade_curve: AudioFadeCurve,
    pub left: Arc<[f32]>,
    pub right: Arc<[f32]>,
}

impl CompiledAudioClip {
    pub fn mix_into(
        &self,
        seg_start_frame: u64,
        block_offset: usize,
        len: usize,
        out_l: &mut [f64; BLOCK_FRAMES],
        out_r: &mut [f64; BLOCK_FRAMES],
    ) {
        if len == 0 || self.end_frame <= self.start_frame {
            return;
        }
        let seg_end_frame = seg_start_frame.saturating_add(len as u64);
        let ov_start = seg_start_frame.max(self.start_frame);
        let ov_end = seg_end_frame.min(self.end_frame);
        if ov_start >= ov_end {
            return;
        }

        let clip_frames = self.end_frame - self.start_frame;
        let src_len = self.left.len().min(self.right.len()) as u64;

        for abs_frame in ov_start..ov_end {
            let rel_frame = abs_frame - self.start_frame;
            let src_frame = self.source_offset_frames.saturating_add(rel_frame);
            if src_frame >= src_len {
                break;
            }
            let fade = evaluate_fade_gain(
                rel_frame,
                clip_frames,
                self.fade_in_frames,
                self.fade_out_frames,
                self.fade_curve,
            );
            let gain = self.gain_linear * fade;
            let dst_idx = block_offset + ((abs_frame - seg_start_frame) as usize);
            let src_idx = src_frame as usize;
            if let (Some(dst_l), Some(dst_r), Some(&src_l), Some(&src_r)) = (
                out_l.get_mut(dst_idx),
                out_r.get_mut(dst_idx),
                self.left.get(src_idx),
                self.right.get(src_idx),
            ) {
                *dst_l += f64::from(src_l) * gain;
                *dst_r += f64::from(src_r) * gain;
            }
        }
    }
}

pub fn evaluate_fade_gain(
    rel_frame: u64,
    clip_frames: u64,
    fade_in_frames: u64,
    fade_out_frames: u64,
    curve: AudioFadeCurve,
) -> f64 {
    if clip_frames == 0 || rel_frame >= clip_frames {
        return 0.0;
    }

    let in_gain = if fade_in_frames == 0 || rel_frame >= fade_in_frames {
        1.0
    } else if fade_in_frames == 1 {
        0.0
    } else {
        let t = (rel_frame as f64) / ((fade_in_frames - 1) as f64);
        match curve {
            AudioFadeCurve::Linear => t,
            AudioFadeCurve::EqualPower => (FRAC_PI_2 * t).sin(),
            AudioFadeCurve::Exponential => t * t,
        }
    };

    let fade_out_start = clip_frames.saturating_sub(fade_out_frames);
    let out_gain = if fade_out_frames == 0 || rel_frame < fade_out_start {
        1.0
    } else if fade_out_frames == 1 || rel_frame + 1 >= clip_frames {
        0.0
    } else {
        let u = ((rel_frame - fade_out_start) as f64) / ((fade_out_frames - 1) as f64);
        match curve {
            AudioFadeCurve::Linear => (1.0 - u).max(0.0),
            AudioFadeCurve::EqualPower => (FRAC_PI_2 * u).cos().max(0.0),
            AudioFadeCurve::Exponential => {
                let rem = (1.0 - u).max(0.0);
                rem * rem
            }
        }
    };

    in_gain * out_gain
}

pub fn resample_stereo_sinc(
    left: &[f32],
    right: &[f32],
    src_rate_hz: u32,
    dst_rate_hz: u32,
) -> (Vec<f32>, Vec<f32>) {
    let out_l = resample_mono_sinc(left, src_rate_hz, dst_rate_hz);
    let out_r = resample_mono_sinc(right, src_rate_hz, dst_rate_hz);
    (out_l, out_r)
}

pub fn decode_audio_asset_wav(
    asset_id: AudioAssetId,
    path: &Path,
) -> Result<DecodedAudioAsset, AudioClipLoadError> {
    let file = File::open(path)?;
    let metadata = file.metadata()?;
    if !metadata.is_file() {
        return Err(AudioClipLoadError::InvalidWav(
            "audio clip wav path is not a regular file".to_string(),
        ));
    }
    let reported_bytes = metadata.len();
    if reported_bytes > MAX_AUDIO_CLIP_WAV_BYTES {
        return Err(AudioClipLoadError::FileTooLarge {
            actual_bytes: reported_bytes,
            max_bytes: MAX_AUDIO_CLIP_WAV_BYTES,
        });
    }
    let initial_buf_cap = usize::try_from(reported_bytes.min(64 * 1024)).unwrap_or(0);
    let mut bytes = Vec::with_capacity(initial_buf_cap);
    let mut limited = file.take(MAX_AUDIO_CLIP_WAV_BYTES.saturating_add(1));
    limited.read_to_end(&mut bytes)?;
    let actual_bytes = bytes.len() as u64;
    if actual_bytes > MAX_AUDIO_CLIP_WAV_BYTES {
        return Err(AudioClipLoadError::FileTooLarge {
            actual_bytes,
            max_bytes: MAX_AUDIO_CLIP_WAV_BYTES,
        });
    }
    decode_audio_asset_wav_bytes(asset_id, &bytes)
}

pub fn decode_audio_asset_wav_bytes(
    asset_id: AudioAssetId,
    bytes: &[u8],
) -> Result<DecodedAudioAsset, AudioClipLoadError> {
    let actual_bytes = bytes.len() as u64;
    if actual_bytes > MAX_AUDIO_CLIP_WAV_BYTES {
        return Err(AudioClipLoadError::FileTooLarge {
            actual_bytes,
            max_bytes: MAX_AUDIO_CLIP_WAV_BYTES,
        });
    }

    let reader = WavReader::new(Cursor::new(bytes))
        .map_err(|e| AudioClipLoadError::InvalidWav(e.to_string()))?;
    let spec = reader.spec();

    if !(MIN_AUDIO_ASSET_CHANNELS..=MAX_AUDIO_ASSET_CHANNELS).contains(&spec.channels) {
        return Err(AudioClipLoadError::UnsupportedChannels {
            channels: spec.channels,
        });
    }
    if !(MIN_AUDIO_ASSET_SAMPLE_RATE_HZ..=MAX_AUDIO_ASSET_SAMPLE_RATE_HZ)
        .contains(&spec.sample_rate)
    {
        return Err(AudioClipLoadError::UnsupportedSampleRate {
            sample_rate_hz: spec.sample_rate,
        });
    }

    let max_allowed_frames =
        ((MAX_AUDIO_CLIP_DURATION_SECS * f64::from(spec.sample_rate)).floor() as usize).max(1);
    let header_frames = (reader.len() as usize) / usize::from(spec.channels);
    let initial_cap = header_frames
        .min(max_allowed_frames)
        .min(INITIAL_CAPACITY_CAP_FRAMES);

    let (left, right) = match (spec.sample_format, spec.bits_per_sample) {
        (SampleFormat::Int, 8) => collect_stereo_frames(
            reader
                .into_samples::<i8>()
                .map(|r| r.map(|s| f32::from(s) / 128.0)),
            spec.channels,
            spec.sample_rate,
            max_allowed_frames,
            initial_cap,
        )?,
        (SampleFormat::Int, 16) => collect_stereo_frames(
            reader
                .into_samples::<i16>()
                .map(|r| r.map(|s| f32::from(s) / 32_768.0)),
            spec.channels,
            spec.sample_rate,
            max_allowed_frames,
            initial_cap,
        )?,
        (SampleFormat::Int, 24) => collect_stereo_frames(
            reader
                .into_samples::<i32>()
                .map(|r| r.map(|s| (s as f32) / 8_388_608.0)),
            spec.channels,
            spec.sample_rate,
            max_allowed_frames,
            initial_cap,
        )?,
        (SampleFormat::Int, 32) => collect_stereo_frames(
            reader
                .into_samples::<i32>()
                .map(|r| r.map(|s| (f64::from(s) / 2_147_483_648.0) as f32)),
            spec.channels,
            spec.sample_rate,
            max_allowed_frames,
            initial_cap,
        )?,
        (SampleFormat::Float, 32) => collect_stereo_frames(
            reader.into_samples::<f32>(),
            spec.channels,
            spec.sample_rate,
            max_allowed_frames,
            initial_cap,
        )?,
        (format, bits_per_sample) => {
            return Err(AudioClipLoadError::UnsupportedSampleFormat {
                format,
                bits_per_sample,
            });
        }
    };

    if left.is_empty() {
        return Err(AudioClipLoadError::EmptyAudio);
    }

    let content_fnv1a_64 = fnv1a_64(bytes);
    Ok(DecodedAudioAsset::from_stereo_samples(
        asset_id,
        spec.sample_rate,
        spec.channels,
        left,
        right,
        content_fnv1a_64,
    ))
}

fn collect_stereo_frames<I>(
    mut samples: I,
    channels: u16,
    sample_rate_hz: u32,
    max_allowed_frames: usize,
    initial_cap: usize,
) -> Result<(Vec<f32>, Vec<f32>), AudioClipLoadError>
where
    I: Iterator<Item = Result<f32, hound::Error>>,
{
    let mut left = Vec::with_capacity(initial_cap);
    let mut right = Vec::with_capacity(initial_cap);

    let even_count = usize::from(channels).div_ceil(2) as f64;
    let odd_count = (usize::from(channels) / 2).max(1) as f64;

    while let Some(first_res) = samples.next() {
        let frame_idx = left.len();
        if frame_idx >= max_allowed_frames {
            let duration_secs = ((frame_idx + 1) as f64) / f64::from(sample_rate_hz);
            return Err(AudioClipLoadError::DurationExceeded {
                duration_secs,
                max_duration_secs: MAX_AUDIO_CLIP_DURATION_SECS,
            });
        }

        let first = first_res.map_err(|e| AudioClipLoadError::InvalidWav(e.to_string()))?;
        if !first.is_finite() {
            return Err(AudioClipLoadError::NonFiniteSample {
                frame: frame_idx,
                channel: 0,
            });
        }

        if channels == 1 {
            left.push(first);
            right.push(first);
            continue;
        }

        if channels == 2 {
            let Some(second_res) = samples.next() else {
                break;
            };
            let second = second_res.map_err(|e| AudioClipLoadError::InvalidWav(e.to_string()))?;
            if !second.is_finite() {
                return Err(AudioClipLoadError::NonFiniteSample {
                    frame: frame_idx,
                    channel: 1,
                });
            }
            left.push(first);
            right.push(second);
            continue;
        }

        let mut acc_l = f64::from(first);
        let mut acc_r = 0.0_f64;
        let mut complete_frame = true;
        for ch in 1..channels {
            let Some(next_res) = samples.next() else {
                complete_frame = false;
                break;
            };
            let sample = next_res.map_err(|e| AudioClipLoadError::InvalidWav(e.to_string()))?;
            if !sample.is_finite() {
                return Err(AudioClipLoadError::NonFiniteSample {
                    frame: frame_idx,
                    channel: ch,
                });
            }
            if ch % 2 == 0 {
                acc_l += f64::from(sample);
            } else {
                acc_r += f64::from(sample);
            }
        }
        if !complete_frame {
            break;
        }
        left.push((acc_l / even_count) as f32);
        right.push((acc_r / odd_count) as f32);
    }

    Ok((left, right))
}
