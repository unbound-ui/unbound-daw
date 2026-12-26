use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{BufferSize, SampleFormat, Stream, StreamConfig};
use unbound_daw_core::timebase::SampleRate;

use crate::backend::{AudioBackend, AudioError};
use crate::bridge::AudioRenderProcessor;
use crate::ring_adapter::VariableBlockAdapter;

pub struct CpalBackend {
    sample_rate: SampleRate,
    processor: Option<AudioRenderProcessor>,
    stream: Option<Stream>,
    running: bool,
}

impl CpalBackend {
    pub fn new(processor: AudioRenderProcessor) -> Self {
        let sample_rate = processor.sample_rate();
        Self {
            sample_rate,
            processor: Some(processor),
            stream: None,
            running: false,
        }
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

        let target_sr = self.sample_rate.get();
        let supported_ranges = device
            .supported_output_configs()
            .map_err(|e| AudioError::UnsupportedStreamConfig(e.to_string()))?;

        let mut matched_f32_stereo = false;
        for range in supported_ranges {
            if range.sample_format() == SampleFormat::F32
                && range.channels() == 2
                && range.min_sample_rate() <= target_sr
                && range.max_sample_rate() >= target_sr
            {
                matched_f32_stereo = true;
                break;
            }
        }
        if !matched_f32_stereo {
            return Err(AudioError::UnsupportedStreamConfig(format!(
                "device does not support f32 stereo at {} Hz",
                target_sr
            )));
        }

        let config = StreamConfig {
            channels: 2,
            sample_rate: target_sr,
            buffer_size: BufferSize::Default,
        };

        let mut processor = self.processor.take().ok_or(AudioError::BackendNotRunning)?;
        let mut adapter = VariableBlockAdapter::new();
        let pending_xruns = Arc::new(AtomicU64::new(0));
        let err_xruns = Arc::clone(&pending_xruns);

        let stream_res = device.build_output_stream(
            config,
            move |data: &mut [f32], _| {
                let xruns = pending_xruns.swap(0, Ordering::AcqRel);
                for _ in 0..xruns {
                    processor.record_xrun();
                }
                adapter.fill_interleaved_stereo_timed(&mut processor, data);
            },
            move |_err| {
                err_xruns.fetch_add(1, Ordering::AcqRel);
            },
            None,
        );

        let stream = match stream_res {
            Ok(stream) => stream,
            Err(err) => {
                return Err(AudioError::StreamBuildFailed(err.to_string()));
            }
        };

        stream
            .play()
            .map_err(|e| AudioError::StreamPlayFailed(e.to_string()))?;

        self.stream = Some(stream);
        self.running = true;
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
