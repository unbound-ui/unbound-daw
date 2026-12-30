use std::sync::Arc;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{BufferSize, Device, Error as CpalError, ErrorKind, SampleFormat, Stream, StreamConfig};
use unbound_daw_core::timebase::SampleRate;

use crate::backend::{AudioBackend, AudioError};
use crate::bridge::AudioRenderProcessor;
use crate::direct_monitor::{BufferTier, DirectMonitorBus};
use crate::hotplug::{
    ProcessorReturnSlot, ReclaimableProcessor, StreamErrorSignal, StreamFaultClass,
};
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

pub fn classify_cpal_stream_error(err: &CpalError) -> StreamFaultClass {
    match err.kind() {
        ErrorKind::Xrun => StreamFaultClass::TransientXrun,
        ErrorKind::DeviceNotAvailable | ErrorKind::HostUnavailable => {
            StreamFaultClass::DeviceDisconnected
        }
        ErrorKind::StreamInvalidated => StreamFaultClass::StreamInvalidated,
        ErrorKind::DeviceChanged => StreamFaultClass::DeviceRerouted,
        ErrorKind::PermissionDenied
        | ErrorKind::UnsupportedConfig
        | ErrorKind::UnsupportedOperation => StreamFaultClass::PermissionOrConfig,
        _ => StreamFaultClass::BackendFatal,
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
    require_exact_sample_rate: bool,
    requested_buffer_frames: Option<u32>,
) -> Result<(CpalOutputSampleFormat, StreamConfig), AudioError> {
    let buffer_size = match requested_buffer_frames {
        Some(frames) if frames > 0 => BufferSize::Fixed(frames),
        _ => BufferSize::Default,
    };

    if let Ok(default_cfg) = device.default_output_config()
        && let Some(sample_format) = CpalOutputSampleFormat::from_cpal(default_cfg.sample_format())
        && default_cfg.channels() > 0
        && default_cfg.sample_rate() == target_sample_rate.get()
    {
        let mut cfg: StreamConfig = default_cfg.into();
        cfg.buffer_size = buffer_size;
        return Ok((sample_format, cfg));
    }

    let specs = collect_supported_output_ranges(device)?;
    if let Some((sample_format, channels, sample_rate)) =
        select_best_output_range(&specs, target_sample_rate, require_exact_sample_rate)
    {
        return Ok((
            sample_format,
            StreamConfig {
                channels,
                sample_rate: sample_rate.get(),
                buffer_size,
            },
        ));
    }

    if !require_exact_sample_rate
        && let Ok(default_cfg) = device.default_output_config()
        && let Some(sample_format) = CpalOutputSampleFormat::from_cpal(default_cfg.sample_format())
        && default_cfg.channels() > 0
    {
        let mut cfg: StreamConfig = default_cfg.into();
        cfg.buffer_size = buffer_size;
        return Ok((sample_format, cfg));
    }

    Err(AudioError::UnsupportedStreamConfig(format!(
        "output device does not support {} Hz with a compatible sample format",
        target_sample_rate.get()
    )))
}

pub struct CpalBackend {
    sample_rate: SampleRate,
    processor: Option<AudioRenderProcessor>,
    return_slot: Option<ProcessorReturnSlot>,
    error_signal: Arc<StreamErrorSignal>,
    stream: Option<Stream>,
    running: bool,
    allow_adaptive_sample_rate: bool,
    requested_buffer_frames: Option<u32>,
    direct_monitor: Option<DirectMonitorBus>,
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
            return_slot: None,
            error_signal: Arc::new(StreamErrorSignal::new()),
            stream: None,
            running: false,
            allow_adaptive_sample_rate: false,
            requested_buffer_frames: None,
            direct_monitor: None,
            active_channels: 0,
            active_format: None,
            device_name: None,
        }
    }

    pub fn with_adaptive_sample_rate(mut self, allow: bool) -> Self {
        self.allow_adaptive_sample_rate = allow;
        self
    }

    pub fn with_buffer_tier(mut self, tier: BufferTier) -> Self {
        self.requested_buffer_frames = Some(tier.frames());
        self
    }

    pub fn with_fixed_buffer_frames(mut self, frames: u32) -> Self {
        self.requested_buffer_frames = Some(frames.max(32));
        self
    }

    pub fn with_direct_monitor_bus(mut self, bus: DirectMonitorBus) -> Self {
        self.direct_monitor = Some(bus);
        self
    }

    pub const fn requested_buffer_frames(&self) -> Option<u32> {
        self.requested_buffer_frames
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

    pub fn error_signal(&self) -> Arc<StreamErrorSignal> {
        Arc::clone(&self.error_signal)
    }

    pub fn last_fault(&self) -> Option<StreamFaultClass> {
        self.error_signal.last_fault()
    }

    pub fn callback_heartbeats(&self) -> u64 {
        self.error_signal.callback_heartbeats()
    }

    pub fn start_with_policy(
        &mut self,
        require_exact_sample_rate: bool,
    ) -> Result<SampleRate, AudioError> {
        if self.running {
            return Err(AudioError::BackendAlreadyRunning);
        }

        self.reclaim_returned_processor();
        let host = cpal::default_host();
        let device = host
            .default_output_device()
            .ok_or(AudioError::NoOutputDevice)?;
        let device_name = device_display_name(&device);
        let (sample_format, config) = select_output_stream_config(
            &device,
            self.sample_rate,
            require_exact_sample_rate,
            self.requested_buffer_frames,
        )?;
        let negotiated_sr = SampleRate::new(config.sample_rate).map_err(|_| {
            AudioError::UnsupportedStreamConfig(format!(
                "invalid negotiated sample rate {}",
                config.sample_rate
            ))
        })?;
        let channels = usize::from(config.channels);

        let processor = self.processor.take().ok_or(AudioError::BackendNotRunning)?;
        let (return_slot, return_handle) = ProcessorReturnSlot::pair();
        self.return_slot = Some(return_slot);
        let mut reclaimable = ReclaimableProcessor::new(processor, return_handle);
        let mut adapter = match self
            .requested_buffer_frames
            .and_then(|frames| BufferTier::from_frames(frames).ok())
        {
            Some(tier) => VariableBlockAdapter::with_buffer_tier(negotiated_sr.get(), tier),
            None => VariableBlockAdapter::new(),
        };
        if let Some(bus) = self.direct_monitor.take() {
            adapter.attach_direct_monitor(bus);
        }
        self.error_signal.reset();
        let cb_signal = Arc::clone(&self.error_signal);
        let err_signal = Arc::clone(&self.error_signal);
        let err_fn = move |err: CpalError| {
            let fault = classify_cpal_stream_error(&err);
            err_signal.record_fault(fault);
        };

        let stream_res = match sample_format {
            CpalOutputSampleFormat::F32 => device.build_output_stream(
                config,
                move |data: &mut [f32], _| {
                    if let Some(processor) = reclaimable.processor_mut() {
                        let xruns = cb_signal.take_pending_xruns();
                        if xruns > 0 {
                            processor.record_xruns(xruns);
                        }
                        adapter.fill_interleaved_timed(processor, data, channels);
                        cb_signal.record_callback_heartbeat();
                    }
                },
                err_fn,
                None,
            ),
            CpalOutputSampleFormat::I16 => device.build_output_stream(
                config,
                move |data: &mut [i16], _| {
                    if let Some(processor) = reclaimable.processor_mut() {
                        let xruns = cb_signal.take_pending_xruns();
                        if xruns > 0 {
                            processor.record_xruns(xruns);
                        }
                        adapter.fill_interleaved_i16_timed(processor, data, channels);
                        cb_signal.record_callback_heartbeat();
                    }
                },
                err_fn,
                None,
            ),
            CpalOutputSampleFormat::U16 => device.build_output_stream(
                config,
                move |data: &mut [u16], _| {
                    if let Some(processor) = reclaimable.processor_mut() {
                        let xruns = cb_signal.take_pending_xruns();
                        if xruns > 0 {
                            processor.record_xruns(xruns);
                        }
                        adapter.fill_interleaved_u16_timed(processor, data, channels);
                        cb_signal.record_callback_heartbeat();
                    }
                },
                err_fn,
                None,
            ),
            CpalOutputSampleFormat::I32 => device.build_output_stream(
                config,
                move |data: &mut [i32], _| {
                    if let Some(processor) = reclaimable.processor_mut() {
                        let xruns = cb_signal.take_pending_xruns();
                        if xruns > 0 {
                            processor.record_xruns(xruns);
                        }
                        adapter.fill_interleaved_i32_timed(processor, data, channels);
                        cb_signal.record_callback_heartbeat();
                    }
                },
                err_fn,
                None,
            ),
            CpalOutputSampleFormat::F64 => device.build_output_stream(
                config,
                move |data: &mut [f64], _| {
                    if let Some(processor) = reclaimable.processor_mut() {
                        let xruns = cb_signal.take_pending_xruns();
                        if xruns > 0 {
                            processor.record_xruns(xruns);
                        }
                        adapter.fill_interleaved_f64_timed(processor, data, channels);
                        cb_signal.record_callback_heartbeat();
                    }
                },
                err_fn,
                None,
            ),
        };

        let stream = match stream_res {
            Ok(stream) => stream,
            Err(err) => {
                self.reclaim_returned_processor();
                return Err(AudioError::StreamBuildFailed(err.to_string()));
            }
        };

        if let Err(err) = stream.play() {
            drop(stream);
            self.reclaim_returned_processor();
            return Err(AudioError::StreamPlayFailed(err.to_string()));
        }

        self.stream = Some(stream);
        self.running = true;
        self.sample_rate = negotiated_sr;
        self.active_channels = config.channels;
        self.active_format = Some(sample_format);
        self.device_name = Some(device_name);
        Ok(negotiated_sr)
    }

    pub fn take_processor(&mut self) -> Result<AudioRenderProcessor, AudioError> {
        if self.running {
            let _ = self.stop();
        }
        self.reclaim_returned_processor();
        self.processor.take().ok_or(AudioError::BackendNotRunning)
    }

    pub fn replace_processor(&mut self, processor: AudioRenderProcessor) -> Result<(), AudioError> {
        if self.running {
            return Err(AudioError::BackendAlreadyRunning);
        }
        self.sample_rate = processor.sample_rate();
        self.processor = Some(processor);
        Ok(())
    }

    pub fn into_processor(mut self) -> Option<AudioRenderProcessor> {
        if self.running {
            let _ = self.stop();
        }
        self.reclaim_returned_processor();
        self.processor.take()
    }

    fn reclaim_returned_processor(&mut self) {
        if self.processor.is_none()
            && let Some(slot) = self.return_slot.as_mut()
            && let Some(returned) = slot.take()
        {
            self.processor = Some(returned);
            self.return_slot = None;
        }
    }
}

impl AudioBackend for CpalBackend {
    fn sample_rate(&self) -> SampleRate {
        self.sample_rate
    }

    fn start(&mut self) -> Result<(), AudioError> {
        let require_exact = !self.allow_adaptive_sample_rate;
        self.start_with_policy(require_exact).map(|_| ())
    }

    fn stop(&mut self) -> Result<(), AudioError> {
        if !self.running {
            return Err(AudioError::BackendNotRunning);
        }
        self.stream = None;
        self.running = false;
        self.reclaim_returned_processor();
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
        } else {
            self.stream = None;
            self.reclaim_returned_processor();
        }
    }
}
