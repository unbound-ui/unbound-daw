use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use unbound_daw_core::audio_record::{AudioCaptureTake, AudioRecordError};
use unbound_daw_core::id::TrackId;
use unbound_daw_core::patch::{FiniteF64, NonEmptyString};
use unbound_daw_core::timebase::Tick;

use crate::audio_input::{AudioCaptureConsumer, AudioInputStream, sanitize_peak};
use crate::hotplug::error::StreamFaultClass;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecordingInterruptionReason {
    DeviceDisconnected,
    StreamError(StreamFaultClass),
    StreamInactive,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PartialTakeSeal {
    pub take: AudioCaptureTake,
    pub left: Vec<f32>,
    pub right: Vec<f32>,
    pub reason: RecordingInterruptionReason,
    pub sealed_frames: u64,
    pub dropped_frames: u64,
    pub is_partial: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum PartialTakeOutcome {
    StillRecording { drained_frames: usize },
    Sealed(Box<PartialTakeSeal>),
    EmptyInterrupted { reason: RecordingInterruptionReason },
}

pub struct RecordingHotplugGuard {
    track_id: TrackId,
    start_tick: Tick,
    sample_rate_hz: u32,
    channels: u16,
    asset_name: NonEmptyString,
    clip_name: NonEmptyString,
    stream: Option<Box<dyn AudioInputStream>>,
    consumer: AudioCaptureConsumer,
    interrupted_flag: Arc<AtomicBool>,
    interrupted: bool,
    left: Vec<f32>,
    right: Vec<f32>,
    peak_l: f32,
    peak_r: f32,
}

impl RecordingHotplugGuard {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        track_id: TrackId,
        start_tick: Tick,
        sample_rate_hz: u32,
        channels: u16,
        asset_name: NonEmptyString,
        clip_name: NonEmptyString,
        stream: Box<dyn AudioInputStream>,
        consumer: AudioCaptureConsumer,
        interrupted_flag: Arc<AtomicBool>,
    ) -> Self {
        Self {
            track_id,
            start_tick,
            sample_rate_hz,
            channels,
            asset_name,
            clip_name,
            stream: Some(stream),
            consumer,
            interrupted_flag,
            interrupted: false,
            left: Vec::new(),
            right: Vec::new(),
            peak_l: 0.0,
            peak_r: 0.0,
        }
    }

    pub fn is_interrupted(&self) -> bool {
        self.interrupted || self.interrupted_flag.load(Ordering::Acquire)
    }

    pub fn buffered_frames(&self) -> usize {
        self.left.len().min(self.right.len())
    }

    pub fn poll(
        &mut self,
        fault: Option<StreamFaultClass>,
    ) -> Result<PartialTakeOutcome, AudioRecordError> {
        let drained_frames = self.drain_sanitized();
        let telemetry = self.consumer.telemetry();
        let stream_inactive = self
            .stream
            .as_ref()
            .is_none_or(|stream| !stream.is_active());
        let flag_interrupted = self.interrupted_flag.load(Ordering::Acquire);
        let fatal_fault = fault.filter(|f| f.requires_recovery());

        if fatal_fault.is_some()
            || flag_interrupted
            || stream_inactive
            || telemetry.stream_errors > 0
        {
            let reason = if let Some(f) = fatal_fault {
                RecordingInterruptionReason::StreamError(f)
            } else if flag_interrupted {
                RecordingInterruptionReason::DeviceDisconnected
            } else {
                RecordingInterruptionReason::StreamInactive
            };
            return self.seal_partial_take(reason);
        }

        Ok(PartialTakeOutcome::StillRecording { drained_frames })
    }

    pub fn force_interrupt_and_seal(
        &mut self,
        reason: RecordingInterruptionReason,
    ) -> Result<PartialTakeOutcome, AudioRecordError> {
        self.interrupted_flag.store(true, Ordering::Release);
        self.seal_partial_take(reason)
    }

    fn drain_sanitized(&mut self) -> usize {
        let before = self.left.len();
        let drained = self.consumer.drain_stereo(&mut self.left, &mut self.right);
        let end = self.left.len().min(self.right.len());
        self.left.truncate(end);
        self.right.truncate(end);
        for sample in &mut self.left[before..end] {
            if !sample.is_finite() {
                *sample = 0.0;
            }
            self.peak_l = self.peak_l.max(sample.abs());
        }
        for sample in &mut self.right[before..end] {
            if !sample.is_finite() {
                *sample = 0.0;
            }
            self.peak_r = self.peak_r.max(sample.abs());
        }
        drained
    }

    fn seal_partial_take(
        &mut self,
        reason: RecordingInterruptionReason,
    ) -> Result<PartialTakeOutcome, AudioRecordError> {
        self.interrupted = true;
        self.interrupted_flag.store(true, Ordering::Release);
        if let Some(stream) = self.stream.take() {
            stream.stop();
        }
        let _ = self.drain_sanitized();
        let telemetry = self.consumer.telemetry();
        let sealed_frames = self.buffered_frames() as u64;
        if sealed_frames == 0 {
            return Ok(PartialTakeOutcome::EmptyInterrupted { reason });
        }

        let peak_linear = FiniteF64::new(f64::from(
            sanitize_peak(self.peak_l).max(sanitize_peak(self.peak_r)),
        ))?;
        let take = AudioCaptureTake {
            track_id: self.track_id,
            start_tick: self.start_tick,
            sample_rate_hz: self.sample_rate_hz,
            channels: self.channels,
            frame_count: sealed_frames,
            dropped_frames: telemetry.dropped_frames,
            peak_linear,
            asset_name: self.asset_name.clone(),
            suggested_clip_name: self.clip_name.clone(),
        };
        take.validate()?;

        let left = std::mem::take(&mut self.left);
        let right = std::mem::take(&mut self.right);
        Ok(PartialTakeOutcome::Sealed(Box::new(PartialTakeSeal {
            take,
            left,
            right,
            reason,
            sealed_frames,
            dropped_frames: telemetry.dropped_frames,
            is_partial: true,
        })))
    }
}
