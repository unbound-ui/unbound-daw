use std::sync::Arc;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};

use rtrb::{Consumer, Producer, RingBuffer};
use unbound_daw_core::audio_clip::{
    MAX_AUDIO_ASSET_CHANNELS, MAX_AUDIO_ASSET_SAMPLE_RATE_HZ, MIN_AUDIO_ASSET_CHANNELS,
    MIN_AUDIO_ASSET_SAMPLE_RATE_HZ,
};
use unbound_daw_core::audio_record::AudioInputDeviceInfo;

use crate::backend::AudioError;
use crate::direct_monitor::DirectMonitorInputProducer;

pub const DEFAULT_AUDIO_CAPTURE_RING_FRAMES: usize = 65_536;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AudioInputBackendKind {
    VirtualLoopback,
    NativeHardware,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioInputConfig {
    pub device_id: String,
    pub sample_rate_hz: u32,
    pub channels: u16,
    pub ring_capacity_frames: usize,
}

impl AudioInputConfig {
    pub fn validate(&self) -> Result<(), AudioError> {
        if self.device_id.trim().is_empty() {
            return Err(AudioError::UnsupportedStreamConfig(
                "audio input device_id must not be empty".to_owned(),
            ));
        }
        if !(MIN_AUDIO_ASSET_SAMPLE_RATE_HZ..=MAX_AUDIO_ASSET_SAMPLE_RATE_HZ)
            .contains(&self.sample_rate_hz)
        {
            return Err(AudioError::UnsupportedStreamConfig(format!(
                "invalid sample_rate_hz {}",
                self.sample_rate_hz
            )));
        }
        if !(MIN_AUDIO_ASSET_CHANNELS..=MAX_AUDIO_ASSET_CHANNELS).contains(&self.channels) {
            return Err(AudioError::UnsupportedStreamConfig(format!(
                "invalid channel count {}",
                self.channels
            )));
        }
        if self.ring_capacity_frames == 0 {
            return Err(AudioError::UnsupportedStreamConfig(
                "ring_capacity_frames must be non-zero".to_owned(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AudioCaptureTelemetry {
    pub captured_frames: u64,
    pub dropped_frames: u64,
    pub peak_l: f32,
    pub peak_r: f32,
    pub stream_errors: u64,
}

#[derive(Debug, Default)]
pub struct AudioCaptureCounters {
    captured_frames: AtomicU64,
    dropped_frames: AtomicU64,
    stream_errors: AtomicU64,
    peak_l_bits: AtomicU32,
    peak_r_bits: AtomicU32,
}

impl AudioCaptureCounters {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn captured_frames(&self) -> u64 {
        self.captured_frames.load(Ordering::Acquire)
    }

    pub fn dropped_frames(&self) -> u64 {
        self.dropped_frames.load(Ordering::Acquire)
    }

    pub fn stream_errors(&self) -> u64 {
        self.stream_errors.load(Ordering::Acquire)
    }

    pub fn peak_l(&self) -> f32 {
        f32::from_bits(self.peak_l_bits.load(Ordering::Acquire))
    }

    pub fn peak_r(&self) -> f32 {
        f32::from_bits(self.peak_r_bits.load(Ordering::Acquire))
    }

    pub fn snapshot(&self) -> AudioCaptureTelemetry {
        AudioCaptureTelemetry {
            captured_frames: self.captured_frames(),
            dropped_frames: self.dropped_frames(),
            peak_l: self.peak_l(),
            peak_r: self.peak_r(),
            stream_errors: self.stream_errors(),
        }
    }

    pub fn take_peaks(&self) -> (f32, f32) {
        let l = f32::from_bits(self.peak_l_bits.swap(0, Ordering::AcqRel));
        let r = f32::from_bits(self.peak_r_bits.swap(0, Ordering::AcqRel));
        (l, r)
    }

    pub fn record_stream_error(&self) {
        self.stream_errors.fetch_add(1, Ordering::AcqRel);
    }

    fn record_block(&self, pushed: u64, dropped: u64, max_l: f32, max_r: f32) {
        if pushed > 0 {
            self.captured_frames.fetch_add(pushed, Ordering::AcqRel);
        }
        if dropped > 0 {
            self.dropped_frames.fetch_add(dropped, Ordering::AcqRel);
        }
        let l_bits = sanitize_peak(max_l).to_bits();
        let r_bits = sanitize_peak(max_r).to_bits();
        if l_bits > 0 {
            self.peak_l_bits.fetch_max(l_bits, Ordering::AcqRel);
        }
        if r_bits > 0 {
            self.peak_r_bits.fetch_max(r_bits, Ordering::AcqRel);
        }
    }
}

pub struct AudioRecorderTap {
    producer: Producer<f32>,
    counters: Arc<AudioCaptureCounters>,
    direct_monitor: Option<DirectMonitorInputProducer>,
}

impl AudioRecorderTap {
    pub fn counters(&self) -> &Arc<AudioCaptureCounters> {
        &self.counters
    }

    pub fn attach_direct_monitor(&mut self, producer: DirectMonitorInputProducer) {
        self.direct_monitor = Some(producer);
    }

    pub fn take_direct_monitor(&mut self) -> Option<DirectMonitorInputProducer> {
        self.direct_monitor.take()
    }

    pub fn push_interleaved_f32(&mut self, samples: &[f32], input_channels: u16) -> usize {
        let ch = usize::from(input_channels);
        if ch == 0 {
            return 0;
        }
        let mut pushed: u64 = 0;
        let mut dropped: u64 = 0;
        let mut max_l: f32 = 0.0;
        let mut max_r: f32 = 0.0;

        for frame in samples.chunks_exact(ch) {
            let (l, r) = fold_frame_to_stereo_f32(frame);
            max_l = max_l.max(l.abs());
            max_r = max_r.max(r.abs());
            if let Some(mon) = self.direct_monitor.as_mut() {
                let _ = mon.push_planar_stereo(&[l], &[r]);
            }
            if self.producer.slots() >= 2 {
                let _ = self.producer.push(l);
                let _ = self.producer.push(r);
                pushed += 1;
            } else {
                dropped += 1;
            }
        }

        self.counters.record_block(pushed, dropped, max_l, max_r);
        usize::try_from(pushed).unwrap_or(usize::MAX)
    }

    pub fn push_interleaved_i16(&mut self, samples: &[i16], input_channels: u16) -> usize {
        let ch = usize::from(input_channels);
        if ch == 0 {
            return 0;
        }
        let mut pushed: u64 = 0;
        let mut dropped: u64 = 0;
        let mut max_l: f32 = 0.0;
        let mut max_r: f32 = 0.0;

        for frame in samples.chunks_exact(ch) {
            let (l, r) = fold_frame_to_stereo_i16(frame);
            max_l = max_l.max(l.abs());
            max_r = max_r.max(r.abs());
            if let Some(mon) = self.direct_monitor.as_mut() {
                let _ = mon.push_planar_stereo(&[l], &[r]);
            }
            if self.producer.slots() >= 2 {
                let _ = self.producer.push(l);
                let _ = self.producer.push(r);
                pushed += 1;
            } else {
                dropped += 1;
            }
        }

        self.counters.record_block(pushed, dropped, max_l, max_r);
        usize::try_from(pushed).unwrap_or(usize::MAX)
    }

    pub fn push_interleaved_u16(&mut self, samples: &[u16], input_channels: u16) -> usize {
        let ch = usize::from(input_channels);
        if ch == 0 {
            return 0;
        }
        let mut pushed: u64 = 0;
        let mut dropped: u64 = 0;
        let mut max_l: f32 = 0.0;
        let mut max_r: f32 = 0.0;

        for frame in samples.chunks_exact(ch) {
            let (l, r) = fold_frame_to_stereo_u16(frame);
            max_l = max_l.max(l.abs());
            max_r = max_r.max(r.abs());
            if let Some(mon) = self.direct_monitor.as_mut() {
                let _ = mon.push_planar_stereo(&[l], &[r]);
            }
            if self.producer.slots() >= 2 {
                let _ = self.producer.push(l);
                let _ = self.producer.push(r);
                pushed += 1;
            } else {
                dropped += 1;
            }
        }

        self.counters.record_block(pushed, dropped, max_l, max_r);
        usize::try_from(pushed).unwrap_or(usize::MAX)
    }
}

pub struct AudioCaptureConsumer {
    consumer: Consumer<f32>,
    counters: Arc<AudioCaptureCounters>,
}

impl AudioCaptureConsumer {
    pub fn counters(&self) -> &Arc<AudioCaptureCounters> {
        &self.counters
    }

    pub fn telemetry(&self) -> AudioCaptureTelemetry {
        self.counters.snapshot()
    }

    pub fn take_peaks(&self) -> (f32, f32) {
        self.counters.take_peaks()
    }

    pub fn drain_stereo(&mut self, left: &mut Vec<f32>, right: &mut Vec<f32>) -> usize {
        let available_frames = self.consumer.slots() / 2;
        if available_frames == 0 {
            return 0;
        }
        left.reserve(available_frames);
        right.reserve(available_frames);
        let mut drained = 0;
        for _ in 0..available_frames {
            let Ok(l) = self.consumer.pop() else {
                break;
            };
            let Ok(r) = self.consumer.pop() else {
                break;
            };
            left.push(l);
            right.push(r);
            drained += 1;
        }
        drained
    }
}

pub fn create_audio_capture_ring(
    capacity_frames: usize,
) -> (AudioRecorderTap, AudioCaptureConsumer) {
    let frames = capacity_frames.max(64);
    let (producer, consumer) = RingBuffer::<f32>::new(frames.saturating_mul(2));
    let counters = Arc::new(AudioCaptureCounters::new());
    (
        AudioRecorderTap {
            producer,
            counters: Arc::clone(&counters),
            direct_monitor: None,
        },
        AudioCaptureConsumer { consumer, counters },
    )
}

pub trait AudioInputStream: Send {
    fn device_info(&self) -> &AudioInputDeviceInfo;
    fn sample_rate_hz(&self) -> u32;
    fn channels(&self) -> u16;
    fn is_active(&self) -> bool;
    fn captured_frames(&self) -> u64;
    fn dropped_frames(&self) -> u64;
    fn stop(self: Box<Self>);
}

pub trait AudioInputBackend {
    fn backend_kind(&self) -> AudioInputBackendKind;
    fn list_input_devices(&self) -> Result<Vec<AudioInputDeviceInfo>, AudioError>;
    fn open_input_stream(
        &mut self,
        config: &AudioInputConfig,
        tap: AudioRecorderTap,
    ) -> Result<Box<dyn AudioInputStream>, AudioError>;
}

#[inline]
fn sanitize_sample(sample: f32) -> f32 {
    if sample.is_finite() { sample } else { 0.0 }
}

#[inline]
pub(crate) fn sanitize_peak(peak: f32) -> f32 {
    if peak.is_finite() && peak > 0.0 {
        peak
    } else {
        0.0
    }
}

#[inline]
fn fold_frame_to_stereo_f32(frame: &[f32]) -> (f32, f32) {
    match frame.len() {
        1 => {
            let s = sanitize_sample(frame[0]);
            (s, s)
        }
        2 => (sanitize_sample(frame[0]), sanitize_sample(frame[1])),
        _ => {
            let mut sum_l = 0.0_f32;
            let mut sum_r = 0.0_f32;
            let mut cnt_l = 0_u32;
            let mut cnt_r = 0_u32;
            for (idx, &raw) in frame.iter().enumerate() {
                let s = sanitize_sample(raw);
                if idx % 2 == 0 {
                    sum_l += s;
                    cnt_l += 1;
                } else {
                    sum_r += s;
                    cnt_r += 1;
                }
            }
            let l = if cnt_l > 0 { sum_l / cnt_l as f32 } else { 0.0 };
            let r = if cnt_r > 0 { sum_r / cnt_r as f32 } else { l };
            (l, r)
        }
    }
}

#[inline]
fn i16_to_f32(sample: i16) -> f32 {
    (f32::from(sample) * (1.0 / 32_768.0)).clamp(-1.0, 1.0)
}

#[inline]
fn u16_to_f32(sample: u16) -> f32 {
    ((f32::from(sample) * (1.0 / 32_768.0)) - 1.0).clamp(-1.0, 1.0)
}

#[inline]
fn fold_frame_to_stereo_i16(frame: &[i16]) -> (f32, f32) {
    match frame.len() {
        1 => {
            let s = i16_to_f32(frame[0]);
            (s, s)
        }
        2 => (i16_to_f32(frame[0]), i16_to_f32(frame[1])),
        _ => {
            let mut sum_l = 0.0_f32;
            let mut sum_r = 0.0_f32;
            let mut cnt_l = 0_u32;
            let mut cnt_r = 0_u32;
            for (idx, &raw) in frame.iter().enumerate() {
                let s = i16_to_f32(raw);
                if idx % 2 == 0 {
                    sum_l += s;
                    cnt_l += 1;
                } else {
                    sum_r += s;
                    cnt_r += 1;
                }
            }
            let l = if cnt_l > 0 { sum_l / cnt_l as f32 } else { 0.0 };
            let r = if cnt_r > 0 { sum_r / cnt_r as f32 } else { l };
            (l, r)
        }
    }
}

#[inline]
fn fold_frame_to_stereo_u16(frame: &[u16]) -> (f32, f32) {
    match frame.len() {
        1 => {
            let s = u16_to_f32(frame[0]);
            (s, s)
        }
        2 => (u16_to_f32(frame[0]), u16_to_f32(frame[1])),
        _ => {
            let mut sum_l = 0.0_f32;
            let mut sum_r = 0.0_f32;
            let mut cnt_l = 0_u32;
            let mut cnt_r = 0_u32;
            for (idx, &raw) in frame.iter().enumerate() {
                let s = u16_to_f32(raw);
                if idx % 2 == 0 {
                    sum_l += s;
                    cnt_l += 1;
                } else {
                    sum_r += s;
                    cnt_r += 1;
                }
            }
            let l = if cnt_l > 0 { sum_l / cnt_l as f32 } else { 0.0 };
            let r = if cnt_r > 0 { sum_r / cnt_r as f32 } else { l };
            (l, r)
        }
    }
}
