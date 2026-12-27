use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{BufferSize, Device, SampleFormat, Stream, StreamConfig};
use unbound_daw_core::audio_clip::{
    MAX_AUDIO_ASSET_CHANNELS, MAX_AUDIO_ASSET_SAMPLE_RATE_HZ, MIN_AUDIO_ASSET_CHANNELS,
    MIN_AUDIO_ASSET_SAMPLE_RATE_HZ,
};
use unbound_daw_core::audio_record::{
    AudioInputDeviceInfo, DEFAULT_AUDIO_CAPTURE_CHANNELS, DEFAULT_AUDIO_CAPTURE_SAMPLE_RATE_HZ,
};
use unbound_daw_core::patch::NonEmptyString;

use crate::audio_input::{
    AudioCaptureCounters, AudioInputBackend, AudioInputBackendKind, AudioInputConfig,
    AudioInputStream, AudioRecorderTap,
};
use crate::backend::AudioError;

pub struct CpalAudioInputBackend;

impl Default for CpalAudioInputBackend {
    fn default() -> Self {
        Self::new()
    }
}

impl CpalAudioInputBackend {
    pub fn new() -> Self {
        Self
    }
}

pub struct CpalAudioInputStream {
    info: AudioInputDeviceInfo,
    sample_rate_hz: u32,
    channels: u16,
    stream: Option<Stream>,
    active: Arc<AtomicBool>,
    counters: Arc<AudioCaptureCounters>,
}

impl AudioInputStream for CpalAudioInputStream {
    fn device_info(&self) -> &AudioInputDeviceInfo {
        &self.info
    }

    fn sample_rate_hz(&self) -> u32 {
        self.sample_rate_hz
    }

    fn channels(&self) -> u16 {
        self.channels
    }

    fn is_active(&self) -> bool {
        self.stream.is_some() && self.active.load(Ordering::Acquire)
    }

    fn captured_frames(&self) -> u64 {
        self.counters.captured_frames()
    }

    fn dropped_frames(&self) -> u64 {
        self.counters.dropped_frames()
    }

    fn stop(mut self: Box<Self>) {
        self.active.store(false, Ordering::Release);
        self.stream = None;
    }
}

impl Drop for CpalAudioInputStream {
    fn drop(&mut self) {
        self.active.store(false, Ordering::Release);
        self.stream = None;
    }
}

impl AudioInputBackend for CpalAudioInputBackend {
    fn backend_kind(&self) -> AudioInputBackendKind {
        AudioInputBackendKind::NativeHardware
    }

    fn list_input_devices(&self) -> Result<Vec<AudioInputDeviceInfo>, AudioError> {
        let host = cpal::default_host();
        let default_name = host
            .default_input_device()
            .and_then(|d| device_display_name(&d));
        let devices = host
            .input_devices()
            .map_err(|e| AudioError::UnsupportedStreamConfig(e.to_string()))?;

        let mut out = Vec::new();
        for (idx, device) in devices.enumerate() {
            let display =
                device_display_name(&device).unwrap_or_else(|| format!("Audio Input {}", idx + 1));
            let is_default = default_name.as_deref() == Some(display.as_str());
            if let Some(info) = build_device_info(idx, &device, &display, is_default) {
                out.push(info);
            }
        }
        out.sort_by(|a, b| a.device_id.as_str().cmp(b.device_id.as_str()));
        Ok(out)
    }

    fn open_input_stream(
        &mut self,
        config: &AudioInputConfig,
        mut tap: AudioRecorderTap,
    ) -> Result<Box<dyn AudioInputStream>, AudioError> {
        config.validate()?;
        let host = cpal::default_host();
        let default_name = host
            .default_input_device()
            .and_then(|d| device_display_name(&d));
        let devices = host
            .input_devices()
            .map_err(|e| AudioError::UnsupportedStreamConfig(e.to_string()))?;

        let mut matched: Option<(Device, AudioInputDeviceInfo)> = None;
        for (idx, device) in devices.enumerate() {
            let display =
                device_display_name(&device).unwrap_or_else(|| format!("Audio Input {}", idx + 1));
            let candidate_id = format!("hw:audio-in:{idx}:{display}");
            if candidate_id == config.device_id {
                let is_default = default_name.as_deref() == Some(display.as_str());
                let info =
                    build_device_info(idx, &device, &display, is_default).ok_or_else(|| {
                        AudioError::UnsupportedStreamConfig(
                            "invalid input device descriptor".to_owned(),
                        )
                    })?;
                matched = Some((device, info));
                break;
            }
        }

        let (device, info) =
            matched.ok_or_else(|| AudioError::InputDeviceNotFound(config.device_id.clone()))?;

        let (sample_format, stream_config) = select_input_stream_config(&device, config)?;
        let actual_channels = stream_config.channels;
        let actual_sr = stream_config.sample_rate;
        let counters = Arc::clone(tap.counters());
        let err_counters = Arc::clone(&counters);
        let active = Arc::new(AtomicBool::new(true));
        let err_active = Arc::clone(&active);

        let err_fn = move |_err| {
            err_counters.record_stream_error();
            err_active.store(false, Ordering::Release);
        };

        let stream = match sample_format {
            SampleFormat::F32 => device
                .build_input_stream(
                    stream_config,
                    move |data: &[f32], _| {
                        let _ = tap.push_interleaved_f32(data, actual_channels);
                    },
                    err_fn,
                    None,
                )
                .map_err(|e| AudioError::StreamBuildFailed(e.to_string()))?,
            SampleFormat::I16 => device
                .build_input_stream(
                    stream_config,
                    move |data: &[i16], _| {
                        let _ = tap.push_interleaved_i16(data, actual_channels);
                    },
                    err_fn,
                    None,
                )
                .map_err(|e| AudioError::StreamBuildFailed(e.to_string()))?,
            SampleFormat::U16 => device
                .build_input_stream(
                    stream_config,
                    move |data: &[u16], _| {
                        let _ = tap.push_interleaved_u16(data, actual_channels);
                    },
                    err_fn,
                    None,
                )
                .map_err(|e| AudioError::StreamBuildFailed(e.to_string()))?,
            other => {
                return Err(AudioError::UnsupportedStreamConfig(format!(
                    "unsupported input sample format {other:?}"
                )));
            }
        };

        stream
            .play()
            .map_err(|e| AudioError::StreamPlayFailed(e.to_string()))?;

        Ok(Box::new(CpalAudioInputStream {
            info,
            sample_rate_hz: actual_sr,
            channels: actual_channels,
            stream: Some(stream),
            active,
            counters,
        }))
    }
}

fn device_display_name(device: &Device) -> Option<String> {
    let desc = device.description().ok()?;
    let trimmed = desc.name().trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_owned())
    }
}

fn build_device_info(
    idx: usize,
    device: &Device,
    display: &str,
    is_default: bool,
) -> Option<AudioInputDeviceInfo> {
    let (channels, default_sample_rate_hz) = match device.default_input_config() {
        Ok(cfg) => (
            cfg.channels()
                .clamp(MIN_AUDIO_ASSET_CHANNELS, MAX_AUDIO_ASSET_CHANNELS),
            cfg.sample_rate().clamp(
                MIN_AUDIO_ASSET_SAMPLE_RATE_HZ,
                MAX_AUDIO_ASSET_SAMPLE_RATE_HZ,
            ),
        ),
        Err(_) => (
            DEFAULT_AUDIO_CAPTURE_CHANNELS,
            DEFAULT_AUDIO_CAPTURE_SAMPLE_RATE_HZ,
        ),
    };
    let device_id = NonEmptyString::new(format!("hw:audio-in:{idx}:{display}")).ok()?;
    let name = NonEmptyString::new(display).ok()?;
    Some(AudioInputDeviceInfo {
        device_id,
        name,
        channels,
        default_sample_rate_hz,
        is_default,
        is_virtual: false,
    })
}

fn select_input_stream_config(
    device: &Device,
    config: &AudioInputConfig,
) -> Result<(SampleFormat, StreamConfig), AudioError> {
    let ranges: Vec<_> = device
        .supported_input_configs()
        .map_err(|e| AudioError::UnsupportedStreamConfig(e.to_string()))?
        .collect();

    for preferred_fmt in [SampleFormat::F32, SampleFormat::I16, SampleFormat::U16] {
        for range in &ranges {
            if range.sample_format() == preferred_fmt
                && range.channels() == config.channels
                && range.min_sample_rate() <= config.sample_rate_hz
                && range.max_sample_rate() >= config.sample_rate_hz
            {
                return Ok((
                    preferred_fmt,
                    StreamConfig {
                        channels: config.channels,
                        sample_rate: config.sample_rate_hz,
                        buffer_size: BufferSize::Default,
                    },
                ));
            }
        }
    }

    if let Ok(default_cfg) = device.default_input_config() {
        let fmt = default_cfg.sample_format();
        if matches!(
            fmt,
            SampleFormat::F32 | SampleFormat::I16 | SampleFormat::U16
        ) {
            return Ok((fmt, default_cfg.into()));
        }
    }

    Err(AudioError::UnsupportedStreamConfig(format!(
        "no supported f32/i16/u16 input config for {} ch @ {} Hz",
        config.channels, config.sample_rate_hz
    )))
}
