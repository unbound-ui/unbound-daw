use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{BufferSize, Device, SampleFormat, Stream, StreamConfig};
use unbound_daw_core::timebase::SampleRate;

use crate::backend::{AudioBackend, AudioError};
use crate::bridge::AudioRenderProcessor;
use crate::ring_adapter::VariableBlockAdapter;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CpalOutputSampleFormat {
    F32,
    I32,
    I16,
    U16,
    F64,
}

impl CpalOutputSampleFormat {
    fn from_cpal(format: SampleFormat) -> Option<Self> {
        match format {
            SampleFormat::F32 => Some(Self::F32),
            SampleFormat::I32 => Some(Self::I32),
            SampleFormat::I16 => Some(Self::I16),
            SampleFormat::U16 => Some(Self::U16),
            SampleFormat::F64 => Some(Self::F64),
            _ => None,
        }
    }

    const fn priority(self) -> u8 {
        match self {
            Self::F32 => 5,
            Self::I32 => 4,
            Self::I16 => 3,
            Self::U16 => 2,
            Self::F64 => 1,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CpalOutputDeviceConfig {
    pub sample_rate: SampleRate,
    pub channels: u16,
    pub sample_format: CpalOutputSampleFormat,
    pub device_name: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OutputConfigRangeSpec {
    pub channels: u16,
    pub min_sample_rate: u32,
    pub max_sample_rate: u32,
    pub sample_format: CpalOutputSampleFormat,
}

#[derive(Clone, Copy)]
struct SelectedOutputCandidate {
    score: (u8, u8, u8, u32),
    sample_format: CpalOutputSampleFormat,
    channels: u16,
    sample_rate: SampleRate,
}

pub fn select_best_output_range(
    ranges: &[OutputConfigRangeSpec],
    preferred_sample_rate: SampleRate,
    require_exact_sample_rate: bool,
) -> Option<(CpalOutputSampleFormat, u16, SampleRate)> {
    let target_sr = preferred_sample_rate.get();
    let mut best: Option<SelectedOutputCandidate> = None;

    for range in ranges {
        if range.channels == 0
            || range.min_sample_rate == 0
            || range.min_sample_rate > range.max_sample_rate
        {
            continue;
        }
        let supports_exact =
            range.min_sample_rate <= target_sr && target_sr <= range.max_sample_rate;
        if require_exact_sample_rate && !supports_exact {
            continue;
        }
        let chosen_hz = if supports_exact {
            target_sr
        } else {
            target_sr.clamp(range.min_sample_rate, range.max_sample_rate)
        };
        let Ok(chosen_sr) = SampleRate::new(chosen_hz) else {
            continue;
        };

        let exact_score = u8::from(supports_exact);
        let channel_score = match range.channels {
            2 => 3,
            c if c > 2 => 2,
            1 => 1,
            _ => 0,
        };
        let fmt_score = range.sample_format.priority();
        let distance_score = u32::MAX - chosen_hz.abs_diff(target_sr);
        let score = (exact_score, channel_score, fmt_score, distance_score);

        if best.is_none_or(|candidate| score > candidate.score) {
            best = Some(SelectedOutputCandidate {
                score,
                sample_format: range.sample_format,
                channels: range.channels,
                sample_rate: chosen_sr,
            });
        }
    }

    best.map(|candidate| {
        (
            candidate.sample_format,
            candidate.channels,
            candidate.sample_rate,
        )
    })
}

fn device_display_name(device: &Device) -> String {
    device
        .description()
        .ok()
        .map(|d| d.name().trim().to_owned())
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| "默认音频输出设备".to_owned())
}

fn collect_supported_output_ranges(
    device: &Device,
) -> Result<Vec<OutputConfigRangeSpec>, AudioError> {
    let supported = device
        .supported_output_configs()
        .map_err(|e| AudioError::UnsupportedStreamConfig(e.to_string()))?;
    let mut specs = Vec::new();
    for range in supported {
        if let Some(sample_format) = CpalOutputSampleFormat::from_cpal(range.sample_format()) {
            specs.push(OutputConfigRangeSpec {
                channels: range.channels(),
                min_sample_rate: range.min_sample_rate(),
                max_sample_rate: range.max_sample_rate(),
                sample_format,
            });
        }
    }
    Ok(specs)
}

fn select_output_stream_config(
    device: &Device,
    target_sample_rate: SampleRate,
) -> Result<(CpalOutputSampleFormat, StreamConfig), AudioError> {
    if let Ok(default_cfg) = device.default_output_config()
        && let Some(sample_format) = CpalOutputSampleFormat::from_cpal(default_cfg.sample_format())
        && default_cfg.channels() > 0
        && default_cfg.sample_rate() == target_sample_rate.get()
    {
        return Ok((sample_format, default_cfg.into()));
    }

    let specs = collect_supported_output_ranges(device)?;
    if let Some((sample_format, channels, sample_rate)) =
        select_best_output_range(&specs, target_sample_rate, true)
    {
        return Ok((
            sample_format,
            StreamConfig {
                channels,
                sample_rate: sample_rate.get(),
                buffer_size: BufferSize::Default,
            },
        ));
    }

    Err(AudioError::UnsupportedStreamConfig(format!(
        "output device does not support {} Hz with a compatible sample format",
        target_sample_rate.get()
    )))
}

pub struct CpalBackend {
    sample_rate: SampleRate,
    processor: Option<AudioRenderProcessor>,
    stream: Option<Stream>,
    running: bool,
    active_channels: u16,
    active_format: Option<CpalOutputSampleFormat>,
    device_name: Option<String>,
}

impl CpalBackend {
    pub fn new(processor: AudioRenderProcessor) -> Self {
        let sample_rate = processor.sample_rate();
        Self {
            sample_rate,
            processor: Some(processor),
            stream: None,
            running: false,
            active_channels: 0,
            active_format: None,
            device_name: None,
        }
    }

    pub fn probe_default_output_config(
        preferred_sample_rate: SampleRate,
    ) -> Result<CpalOutputDeviceConfig, AudioError> {
        let host = cpal::default_host();
        let device = host
            .default_output_device()
            .ok_or(AudioError::NoOutputDevice)?;
        let device_name = device_display_name(&device);

        if let Ok(default_cfg) = device.default_output_config()
            && let Some(sample_format) =
                CpalOutputSampleFormat::from_cpal(default_cfg.sample_format())
            && default_cfg.channels() > 0
            && let Ok(sample_rate) = SampleRate::new(default_cfg.sample_rate())
        {
            return Ok(CpalOutputDeviceConfig {
                sample_rate,
                channels: default_cfg.channels(),
                sample_format,
                device_name,
            });
        }

        let specs = collect_supported_output_ranges(&device)?;
        let (sample_format, channels, sample_rate) =
            select_best_output_range(&specs, preferred_sample_rate, false).ok_or_else(|| {
                AudioError::UnsupportedStreamConfig(format!(
                    "device '{device_name}' exposes no compatible output stream configuration"
                ))
            })?;

        Ok(CpalOutputDeviceConfig {
            sample_rate,
            channels,
            sample_format,
            device_name,
        })
    }

    pub fn active_channels(&self) -> u16 {
        self.active_channels
    }

    pub fn active_format(&self) -> Option<CpalOutputSampleFormat> {
        self.active_format
    }

    pub fn device_name(&self) -> Option<&str> {
        self.device_name.as_deref()
    }
}

impl AudioBackend for CpalBackend {
    fn sample_rate(&self) -> SampleRate {
        self.sample_rate
    }

    fn start(&mut self) -> Result<(), AudioError> {
        if self.running {
            return Err(AudioError::BackendAlreadyRunning);
        }

        let host = cpal::default_host();
        let device = host
            .default_output_device()
            .ok_or(AudioError::NoOutputDevice)?;
        let device_name = device_display_name(&device);
        let (sample_format, config) = select_output_stream_config(&device, self.sample_rate)?;
        let channels = usize::from(config.channels);

        let mut processor = self.processor.take().ok_or(AudioError::BackendNotRunning)?;
        let mut adapter = VariableBlockAdapter::new();
        let pending_xruns = Arc::new(AtomicU64::new(0));
        let err_xruns = Arc::clone(&pending_xruns);
        let err_fn = move |_err| {
            err_xruns.fetch_add(1, Ordering::AcqRel);
        };

        let stream_res = match sample_format {
            CpalOutputSampleFormat::F32 => device.build_output_stream(
                config,
                move |data: &mut [f32], _| {
                    let xruns = pending_xruns.swap(0, Ordering::AcqRel);
                    for _ in 0..xruns {
                        processor.record_xrun();
                    }
                    adapter.fill_interleaved_timed(&mut processor, data, channels);
                },
                err_fn,
                None,
            ),
            CpalOutputSampleFormat::I16 => device.build_output_stream(
                config,
                move |data: &mut [i16], _| {
                    let xruns = pending_xruns.swap(0, Ordering::AcqRel);
                    for _ in 0..xruns {
                        processor.record_xrun();
                    }
                    adapter.fill_interleaved_i16_timed(&mut processor, data, channels);
                },
                err_fn,
                None,
            ),
            CpalOutputSampleFormat::U16 => device.build_output_stream(
                config,
                move |data: &mut [u16], _| {
                    let xruns = pending_xruns.swap(0, Ordering::AcqRel);
                    for _ in 0..xruns {
                        processor.record_xrun();
                    }
                    adapter.fill_interleaved_u16_timed(&mut processor, data, channels);
                },
                err_fn,
                None,
            ),
            CpalOutputSampleFormat::I32 => device.build_output_stream(
                config,
                move |data: &mut [i32], _| {
                    let xruns = pending_xruns.swap(0, Ordering::AcqRel);
                    for _ in 0..xruns {
                        processor.record_xrun();
                    }
                    adapter.fill_interleaved_i32_timed(&mut processor, data, channels);
                },
                err_fn,
                None,
            ),
            CpalOutputSampleFormat::F64 => device.build_output_stream(
                config,
                move |data: &mut [f64], _| {
                    let xruns = pending_xruns.swap(0, Ordering::AcqRel);
                    for _ in 0..xruns {
                        processor.record_xrun();
                    }
                    adapter.fill_interleaved_f64_timed(&mut processor, data, channels);
                },
                err_fn,
                None,
            ),
        };

        let stream = stream_res.map_err(|err| AudioError::StreamBuildFailed(err.to_string()))?;

        stream
            .play()
            .map_err(|e| AudioError::StreamPlayFailed(e.to_string()))?;

        self.stream = Some(stream);
        self.running = true;
        self.active_channels = config.channels;
        self.active_format = Some(sample_format);
        self.device_name = Some(device_name);
        Ok(())
    }

    fn stop(&mut self) -> Result<(), AudioError> {
        if !self.running {
            return Err(AudioError::BackendNotRunning);
        }
        self.stream = None;
        self.running = false;
        Ok(())
    }

    fn is_running(&self) -> bool {
        self.running
    }
}

impl Drop for CpalBackend {
    fn drop(&mut self) {
        if self.running {
            let _ = self.stop();
        }
    }
}
