use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use unbound_daw_core::id::TrackId;
use unbound_daw_core::timebase::{SampleFrame, SampleRate};

use crate::RenderSeed;

use super::error::DeliveryExportError;

pub const DEFAULT_TRUE_PEAK_CEILING_DBTP: f64 = -1.0;
pub const STREAMING_TARGET_LUFS: f64 = -14.0;
pub const RELEASE_TARGET_LUFS: f64 = -9.0;
pub const MIN_DELIVERY_SAMPLE_RATE_HZ: u32 = 8_000;
pub const MAX_DELIVERY_SAMPLE_RATE_HZ: u32 = 192_000;
pub const MIN_TARGET_LUFS: f64 = -70.0;
pub const MAX_TARGET_LUFS: f64 = -0.1;
pub const MIN_TRUE_PEAK_CEILING_DBTP: f64 = -48.0;
pub const MAX_TRUE_PEAK_CEILING_DBTP: f64 = 0.0;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum DeliveryExportMode {
    MasterMix,
    SelectedStems(Vec<TrackId>),
    AllTracksAndMaster,
}

impl DeliveryExportMode {
    pub fn label(&self) -> &'static str {
        match self {
            Self::MasterMix => "master_mix",
            Self::SelectedStems(_) => "selected_stems",
            Self::AllTracksAndMaster => "all_tracks_and_master",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DeliveryAudioFormat {
    WavPcm16,
    WavPcm24,
    WavFloat32,
    Flac16,
    Flac24,
}

impl DeliveryAudioFormat {
    pub const fn extension(self) -> &'static str {
        match self {
            Self::WavPcm16 | Self::WavPcm24 | Self::WavFloat32 => "wav",
            Self::Flac16 | Self::Flac24 => "flac",
        }
    }

    pub const fn bits_per_sample(self) -> u16 {
        match self {
            Self::WavPcm16 | Self::Flac16 => 16,
            Self::WavPcm24 | Self::Flac24 => 24,
            Self::WavFloat32 => 32,
        }
    }

    pub const fn format_label(self) -> &'static str {
        match self {
            Self::WavPcm16 => "wav_pcm16",
            Self::WavPcm24 => "wav_pcm24",
            Self::WavFloat32 => "wav_float32",
            Self::Flac16 => "flac_16",
            Self::Flac24 => "flac_24",
        }
    }

    pub const fn is_flac(self) -> bool {
        matches!(self, Self::Flac16 | Self::Flac24)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum LoudnessNormalizationTarget {
    StreamingMinus14,
    ReleaseMinus9,
    CustomLufs(f64),
    Bypass,
}

impl LoudnessNormalizationTarget {
    pub const fn target_lufs(self) -> Option<f64> {
        match self {
            Self::StreamingMinus14 => Some(STREAMING_TARGET_LUFS),
            Self::ReleaseMinus9 => Some(RELEASE_TARGET_LUFS),
            Self::CustomLufs(value) => Some(value),
            Self::Bypass => None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct DeliveryExportSpec {
    pub mode: DeliveryExportMode,
    pub format: DeliveryAudioFormat,
    pub sample_rate: SampleRate,
    pub start: SampleFrame,
    pub end: SampleFrame,
    pub seed: RenderSeed,
    pub loudness_target: LoudnessNormalizationTarget,
    pub true_peak_ceiling_dbtp: f64,
    pub output_dir: PathBuf,
    pub file_prefix: String,
    pub write_manifest: bool,
}

impl DeliveryExportSpec {
    pub fn validate(&self) -> Result<(), DeliveryExportError> {
        if self.end.get() <= self.start.get() {
            return Err(DeliveryExportError::InvalidRenderRange {
                start: self.start.get(),
                end: self.end.get(),
            });
        }
        let sr = self.sample_rate.get();
        if !(MIN_DELIVERY_SAMPLE_RATE_HZ..=MAX_DELIVERY_SAMPLE_RATE_HZ).contains(&sr) {
            return Err(DeliveryExportError::InvalidSampleRate(sr));
        }
        if let Some(target_lufs) = self.loudness_target.target_lufs()
            && (!target_lufs.is_finite()
                || !(MIN_TARGET_LUFS..=MAX_TARGET_LUFS).contains(&target_lufs))
        {
            return Err(DeliveryExportError::InvalidLoudnessTarget(target_lufs));
        }
        if !self.true_peak_ceiling_dbtp.is_finite()
            || !(MIN_TRUE_PEAK_CEILING_DBTP..=MAX_TRUE_PEAK_CEILING_DBTP)
                .contains(&self.true_peak_ceiling_dbtp)
        {
            return Err(DeliveryExportError::InvalidTruePeakCeiling(
                self.true_peak_ceiling_dbtp,
            ));
        }
        if matches!(&self.mode, DeliveryExportMode::SelectedStems(ids) if ids.is_empty()) {
            return Err(DeliveryExportError::EmptyStemSelection);
        }
        let dir_str = self.output_dir.as_os_str();
        if dir_str.is_empty() {
            return Err(DeliveryExportError::InvalidOutputDir);
        }
        if self.file_prefix.trim().is_empty()
            || self
                .file_prefix
                .chars()
                .any(|c| c == '/' || c == '\\' || c == ':' || c == '\0')
        {
            return Err(DeliveryExportError::InvalidFilePrefix(
                self.file_prefix.clone(),
            ));
        }
        Ok(())
    }
}
