use std::collections::BTreeSet;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use unbound_daw_core::id::TrackId;
use unbound_daw_core::timebase::{SampleFrame, SampleRate};

use crate::RenderSeed;

use super::error::StreamingStemExportError;

pub const DEFAULT_CHUNK_FRAMES: usize = 4_096;
pub const MIN_CHUNK_FRAMES: usize = 64;
pub const MAX_CHUNK_FRAMES: usize = 65_536;
pub const DEFAULT_TRUE_PEAK_CEILING_DBTP: f64 = -1.0;
pub const DEFAULT_DISK_SAFETY_MARGIN_PERCENT: u32 = 15;
pub const MAX_DISK_SAFETY_MARGIN_PERCENT: u32 = 200;
pub const STREAMING_TARGET_LUFS: f64 = -14.0;
pub const RELEASE_TARGET_LUFS: f64 = -9.0;
pub const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
pub const MAX_SAMPLE_RATE_HZ: u32 = 192_000;
pub const MIN_TARGET_LUFS: f64 = -70.0;
pub const MAX_TARGET_LUFS: f64 = -0.1;
pub const MIN_TRUE_PEAK_CEILING_DBTP: f64 = -48.0;
pub const MAX_TRUE_PEAK_CEILING_DBTP: f64 = 0.0;
pub const DEFAULT_TAIL_THRESHOLD_DBFS: f64 = -80.0;
pub const DEFAULT_MAX_TAIL_SECS: f64 = 10.0;
pub const DEFAULT_SILENCE_HOLD_MS: f64 = 150.0;
pub const DEFAULT_FADE_OUT_MS: f64 = 25.0;
pub const MAX_ALLOWED_TAIL_SECS: f64 = 60.0;
pub const PEAK_BUFFER_BUDGET_BYTES: usize = 32 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum StreamingBitDepth {
    Pcm16,
    Pcm24,
    Float32,
}

impl StreamingBitDepth {
    pub const fn bits_per_sample(self) -> u16 {
        match self {
            Self::Pcm16 => 16,
            Self::Pcm24 => 24,
            Self::Float32 => 32,
        }
    }

    pub const fn bytes_per_sample(self) -> u64 {
        match self {
            Self::Pcm16 => 2,
            Self::Pcm24 => 3,
            Self::Float32 => 4,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Pcm16 => "pcm16",
            Self::Pcm24 => "pcm24",
            Self::Float32 => "float32",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum StreamDitherMode {
    Off,
    Tpdf,
    TpdfNoiseShaped,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum LoudnessTarget {
    StreamingMinus14,
    ReleaseMinus9,
    CustomLufs(f64),
    Bypass,
}

impl LoudnessTarget {
    pub const fn target_lufs(self) -> Option<f64> {
        match self {
            Self::StreamingMinus14 => Some(STREAMING_TARGET_LUFS),
            Self::ReleaseMinus9 => Some(RELEASE_TARGET_LUFS),
            Self::CustomLufs(v) => Some(v),
            Self::Bypass => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct TailTrimConfig {
    pub enabled: bool,
    pub threshold_dbfs: f64,
    pub max_tail_secs: f64,
    pub silence_hold_ms: f64,
    pub fade_out_ms: f64,
}

impl TailTrimConfig {
    pub const fn disabled() -> Self {
        Self {
            enabled: false,
            threshold_dbfs: DEFAULT_TAIL_THRESHOLD_DBFS,
            max_tail_secs: 0.0,
            silence_hold_ms: 0.0,
            fade_out_ms: 0.0,
        }
    }

    pub const fn default_reverb_tail() -> Self {
        Self {
            enabled: true,
            threshold_dbfs: DEFAULT_TAIL_THRESHOLD_DBFS,
            max_tail_secs: DEFAULT_MAX_TAIL_SECS,
            silence_hold_ms: DEFAULT_SILENCE_HOLD_MS,
            fade_out_ms: DEFAULT_FADE_OUT_MS,
        }
    }

    pub fn validate(&self) -> Result<(), StreamingStemExportError> {
        if !self.enabled {
            return Ok(());
        }
        if !self.threshold_dbfs.is_finite() || !(-144.0..=-12.0).contains(&self.threshold_dbfs) {
            return Err(StreamingStemExportError::InvalidTailTrimConfig(format!(
                "threshold_dbfs {} out of [-144.0, -12.0]",
                self.threshold_dbfs
            )));
        }
        if !self.max_tail_secs.is_finite()
            || !(0.0..=MAX_ALLOWED_TAIL_SECS).contains(&self.max_tail_secs)
        {
            return Err(StreamingStemExportError::InvalidTailTrimConfig(format!(
                "max_tail_secs {} out of [0.0, {}]",
                self.max_tail_secs, MAX_ALLOWED_TAIL_SECS
            )));
        }
        if !self.silence_hold_ms.is_finite() || !(0.0..=10_000.0).contains(&self.silence_hold_ms) {
            return Err(StreamingStemExportError::InvalidTailTrimConfig(format!(
                "silence_hold_ms {} out of [0.0, 10000.0]",
                self.silence_hold_ms
            )));
        }
        if !self.fade_out_ms.is_finite() || !(0.0..=5_000.0).contains(&self.fade_out_ms) {
            return Err(StreamingStemExportError::InvalidTailTrimConfig(format!(
                "fade_out_ms {} out of [0.0, 5000.0]",
                self.fade_out_ms
            )));
        }
        Ok(())
    }

    pub fn max_tail_frames(&self, sample_rate: SampleRate) -> u64 {
        if !self.enabled {
            return 0;
        }
        (self.max_tail_secs.max(0.0) * f64::from(sample_rate.get())).round() as u64
    }

    pub fn silence_hold_frames(&self, sample_rate: SampleRate) -> u64 {
        if !self.enabled {
            return 0;
        }
        ((self.silence_hold_ms.max(0.0) * 0.001) * f64::from(sample_rate.get())).round() as u64
    }

    pub fn fade_out_frames(&self, sample_rate: SampleRate) -> u64 {
        if !self.enabled {
            return 0;
        }
        ((self.fade_out_ms.max(0.0) * 0.001) * f64::from(sample_rate.get())).round() as u64
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StemTargetDescriptor {
    pub stem_id: String,
    pub display_name: String,
    pub is_master: bool,
    pub track_id: Option<TrackId>,
}

impl StemTargetDescriptor {
    pub fn master() -> Self {
        Self {
            stem_id: String::from("master"),
            display_name: String::from("Master"),
            is_master: true,
            track_id: None,
        }
    }

    pub fn track(
        stem_id: impl Into<String>,
        display_name: impl Into<String>,
        track_id: TrackId,
    ) -> Self {
        Self {
            stem_id: stem_id.into(),
            display_name: display_name.into(),
            is_master: false,
            track_id: Some(track_id),
        }
    }
}

#[derive(Debug, Clone)]
pub struct StreamingStemExportSpec {
    pub chunk_frames: usize,
    pub sample_rate: SampleRate,
    pub start: SampleFrame,
    pub end: SampleFrame,
    pub bit_depth: StreamingBitDepth,
    pub dither_mode: StreamDitherMode,
    pub loudness_target: LoudnessTarget,
    pub true_peak_ceiling_dbtp: f64,
    pub tail_trim: TailTrimConfig,
    pub disk_safety_margin_percent: u32,
    pub seed: RenderSeed,
    pub output_dir: PathBuf,
    pub file_prefix: String,
    pub stems: Vec<StemTargetDescriptor>,
    pub resume_from_checkpoint: bool,
}

impl StreamingStemExportSpec {
    pub fn nominal_frames(&self) -> u64 {
        self.end.get().saturating_sub(self.start.get())
    }

    pub fn max_frames_per_stem(&self) -> u64 {
        self.nominal_frames()
            .saturating_add(self.tail_trim.max_tail_frames(self.sample_rate))
    }

    pub fn validate(&self) -> Result<(), StreamingStemExportError> {
        if !(MIN_CHUNK_FRAMES..=MAX_CHUNK_FRAMES).contains(&self.chunk_frames) {
            return Err(StreamingStemExportError::InvalidChunkFrames {
                chunk_frames: self.chunk_frames,
                min: MIN_CHUNK_FRAMES,
                max: MAX_CHUNK_FRAMES,
            });
        }
        if self.end.get() <= self.start.get() {
            return Err(StreamingStemExportError::InvalidRenderRange {
                start: self.start.get(),
                end: self.end.get(),
            });
        }
        let sr = self.sample_rate.get();
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sr) {
            return Err(StreamingStemExportError::InvalidSampleRate(sr));
        }
        if let Some(target_lufs) = self.loudness_target.target_lufs()
            && (!target_lufs.is_finite()
                || !(MIN_TARGET_LUFS..=MAX_TARGET_LUFS).contains(&target_lufs))
        {
            return Err(StreamingStemExportError::InvalidLoudnessTarget(target_lufs));
        }
        if !self.true_peak_ceiling_dbtp.is_finite()
            || !(MIN_TRUE_PEAK_CEILING_DBTP..=MAX_TRUE_PEAK_CEILING_DBTP)
                .contains(&self.true_peak_ceiling_dbtp)
        {
            return Err(StreamingStemExportError::InvalidTruePeakCeiling(
                self.true_peak_ceiling_dbtp,
            ));
        }
        self.tail_trim.validate()?;
        if self.disk_safety_margin_percent > MAX_DISK_SAFETY_MARGIN_PERCENT {
            return Err(StreamingStemExportError::InvalidDiskSafetyMargin(
                self.disk_safety_margin_percent,
            ));
        }
        if self.output_dir.as_os_str().is_empty() {
            return Err(StreamingStemExportError::InvalidOutputDir);
        }
        if self.file_prefix.trim().is_empty()
            || self
                .file_prefix
                .chars()
                .any(|c| c == '/' || c == '\\' || c == ':' || c == '\0')
        {
            return Err(StreamingStemExportError::InvalidFilePrefix(
                self.file_prefix.clone(),
            ));
        }
        if self.stems.is_empty() {
            return Err(StreamingStemExportError::EmptyStemList);
        }
        let mut seen = BTreeSet::new();
        for stem in &self.stems {
            if stem.stem_id.trim().is_empty() {
                return Err(StreamingStemExportError::InvalidFilePrefix(
                    stem.stem_id.clone(),
                ));
            }
            if !seen.insert(stem.stem_id.clone()) {
                return Err(StreamingStemExportError::DuplicateStemId(
                    stem.stem_id.clone(),
                ));
            }
        }
        Ok(())
    }
}
