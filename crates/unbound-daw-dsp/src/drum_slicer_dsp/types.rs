use crate::smoother::flush_denormal;
use serde::{Deserialize, Serialize};

pub const MAX_SLICES: usize = 16;
pub const MAX_EXPORTED_MIDI_EVENTS: usize = 64;
pub const DEFAULT_FFT_SIZE: usize = 512;
pub const MIN_FFT_SIZE: usize = 64;
pub const MAX_FFT_SIZE: usize = 2048;
pub const DEFAULT_BASE_MIDI_PITCH: u8 = 36;
pub const DEFAULT_SAMPLE_RATE: u32 = 44_100;
pub const MIN_SAMPLE_RATE: u32 = 8_000;
pub const MAX_SAMPLE_RATE: u32 = 384_000;
pub const DEFAULT_BPM_MILLI: u32 = 120_000;
pub const MIN_BPM_MILLI: u32 = 20_000;
pub const MAX_BPM_MILLI: u32 = 400_000;
pub const MIN_STRETCH_RATIO: f32 = 0.25;
pub const MAX_STRETCH_RATIO: f32 = 4.0;
pub const MAX_ANALYSIS_FRAMES: usize = 4096;
pub const MAX_WSOLA_WINDOW: usize = 2048;
pub const SILENCE_FLOOR_LINEAR: f32 = 1e-4;

#[inline]
pub fn sanitize_f32(value: f32) -> f32 {
    if value.is_finite() {
        flush_denormal(f64::from(value)) as f32
    } else {
        0.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct DrumSlicerConfig {
    pub sample_rate: u32,
    pub sensitivity: f32,
    pub flux_weight: f32,
    pub min_slice_ms: f32,
    pub zero_cross_window_ms: f32,
    pub max_slices: u8,
    pub source_bpm_milli: u32,
    pub target_bpm_milli: u32,
}

impl Default for DrumSlicerConfig {
    fn default() -> Self {
        Self {
            sample_rate: DEFAULT_SAMPLE_RATE,
            sensitivity: 0.55,
            flux_weight: 0.55,
            min_slice_ms: 60.0,
            zero_cross_window_ms: 2.0,
            max_slices: MAX_SLICES as u8,
            source_bpm_milli: DEFAULT_BPM_MILLI,
            target_bpm_milli: DEFAULT_BPM_MILLI,
        }
    }
}

impl DrumSlicerConfig {
    pub fn sanitized(&self) -> Self {
        let sample_rate = if self.sample_rate == 0 {
            DEFAULT_SAMPLE_RATE
        } else {
            self.sample_rate.clamp(MIN_SAMPLE_RATE, MAX_SAMPLE_RATE)
        };
        let source_bpm_milli = if self.source_bpm_milli == 0 {
            DEFAULT_BPM_MILLI
        } else {
            self.source_bpm_milli.clamp(MIN_BPM_MILLI, MAX_BPM_MILLI)
        };
        let target_bpm_milli = if self.target_bpm_milli == 0 {
            source_bpm_milli
        } else {
            self.target_bpm_milli.clamp(MIN_BPM_MILLI, MAX_BPM_MILLI)
        };
        Self {
            sample_rate,
            sensitivity: sanitize_f32(self.sensitivity).clamp(0.0, 1.0),
            flux_weight: sanitize_f32(self.flux_weight).clamp(0.0, 1.0),
            min_slice_ms: sanitize_f32(self.min_slice_ms).clamp(5.0, 2_000.0),
            zero_cross_window_ms: sanitize_f32(self.zero_cross_window_ms).clamp(0.0, 20.0),
            max_slices: self.max_slices.clamp(1, MAX_SLICES as u8),
            source_bpm_milli,
            target_bpm_milli,
        }
    }

    pub fn stretch_ratio(&self) -> f32 {
        let s = self.sanitized();
        let ratio = (f64::from(s.source_bpm_milli) / f64::from(s.target_bpm_milli)) as f32;
        sanitize_f32(ratio).clamp(MIN_STRETCH_RATIO, MAX_STRETCH_RATIO)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct DetectedDrumSlice {
    pub index: u8,
    pub start_frame: usize,
    pub end_frame: usize,
    pub transient_strength: f32,
    pub peak_linear: f32,
    pub assigned_pad: u8,
    pub assigned_midi_pitch: u8,
}

impl DetectedDrumSlice {
    pub const fn len_frames(&self) -> usize {
        self.end_frame.saturating_sub(self.start_frame)
    }

    pub const fn is_empty(&self) -> bool {
        self.end_frame <= self.start_frame
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct DrumSliceAutoMapResult {
    pub slices: [DetectedDrumSlice; MAX_SLICES],
    pub slice_count: u8,
    pub detected_bar_count: u8,
}

impl Default for DrumSliceAutoMapResult {
    fn default() -> Self {
        Self {
            slices: [DetectedDrumSlice::default(); MAX_SLICES],
            slice_count: 0,
            detected_bar_count: 0,
        }
    }
}

impl DrumSliceAutoMapResult {
    pub fn active_slices(&self) -> &[DetectedDrumSlice] {
        let count = usize::from(self.slice_count).min(MAX_SLICES);
        &self.slices[..count]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct ExportedSliceMidiEvent {
    pub tick: i64,
    pub duration_ticks: i64,
    pub midi_pitch: u8,
    pub velocity: u8,
    pub slice_index: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SlicePlaybackState {
    pub active_slice_index: Option<u8>,
    pub output_cursor: usize,
}
