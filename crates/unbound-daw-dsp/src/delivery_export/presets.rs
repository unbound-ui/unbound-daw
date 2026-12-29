use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use unbound_daw_core::timebase::{SampleFrame, SampleRate};

use crate::RenderSeed;

use super::error::DeliveryExportError;
use super::spec::{
    DeliveryAudioFormat, DeliveryExportMode, MAX_DELIVERY_SAMPLE_RATE_HZ, MAX_TARGET_LUFS,
    MAX_TRUE_PEAK_CEILING_DBTP, MIN_DELIVERY_SAMPLE_RATE_HZ, MIN_TARGET_LUFS,
    MIN_TRUE_PEAK_CEILING_DBTP,
};

pub const SPOTIFY_TARGET_LUFS: f64 = -14.0;
pub const SPOTIFY_CEILING_DBTP: f64 = -1.0;
pub const APPLE_MUSIC_TARGET_LUFS: f64 = -16.0;
pub const APPLE_MUSIC_CEILING_DBTP: f64 = -1.0;
pub const CLUB_TARGET_LUFS: f64 = -8.0;
pub const CLUB_CEILING_DBTP: f64 = -0.5;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum StreamingPlatformPreset {
    Spotify,
    AppleMusic,
    Club,
    Custom {
        target_lufs: f64,
        true_peak_ceiling_dbtp: f64,
    },
}

impl StreamingPlatformPreset {
    pub const fn target_lufs(self) -> f64 {
        match self {
            Self::Spotify => SPOTIFY_TARGET_LUFS,
            Self::AppleMusic => APPLE_MUSIC_TARGET_LUFS,
            Self::Club => CLUB_TARGET_LUFS,
            Self::Custom { target_lufs, .. } => target_lufs,
        }
    }

    pub const fn true_peak_ceiling_dbtp(self) -> f64 {
        match self {
            Self::Spotify => SPOTIFY_CEILING_DBTP,
            Self::AppleMusic => APPLE_MUSIC_CEILING_DBTP,
            Self::Club => CLUB_CEILING_DBTP,
            Self::Custom {
                true_peak_ceiling_dbtp,
                ..
            } => true_peak_ceiling_dbtp,
        }
    }

    pub const fn preset_id(self) -> &'static str {
        match self {
            Self::Spotify => "spotify",
            Self::AppleMusic => "apple_music",
            Self::Club => "club",
            Self::Custom { .. } => "custom",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum StreamingDeliveryFormat {
    WavPcm16,
    WavPcm24,
    WavFloat32,
    Flac16,
    Flac24,
    OggVorbis,
    Mp3,
}

impl StreamingDeliveryFormat {
    pub const ALL: [Self; 7] = [
        Self::WavPcm16,
        Self::WavPcm24,
        Self::WavFloat32,
        Self::Flac16,
        Self::Flac24,
        Self::OggVorbis,
        Self::Mp3,
    ];

    pub const fn extension(self) -> &'static str {
        match self {
            Self::WavPcm16 | Self::WavPcm24 | Self::WavFloat32 => "wav",
            Self::Flac16 | Self::Flac24 => "flac",
            Self::OggVorbis => "ogg",
            Self::Mp3 => "mp3",
        }
    }

    pub const fn bits_per_sample(self) -> u16 {
        match self {
            Self::WavPcm16 | Self::Flac16 | Self::OggVorbis | Self::Mp3 => 16,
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
            Self::OggVorbis => "ogg_vorbis",
            Self::Mp3 => "mp3_320k",
        }
    }

    pub const fn supports_dither(self) -> bool {
        matches!(
            self,
            Self::WavPcm16 | Self::WavPcm24 | Self::Flac16 | Self::Flac24
        )
    }

    pub const fn as_legacy_format(self) -> Option<DeliveryAudioFormat> {
        match self {
            Self::WavPcm16 => Some(DeliveryAudioFormat::WavPcm16),
            Self::WavPcm24 => Some(DeliveryAudioFormat::WavPcm24),
            Self::WavFloat32 => Some(DeliveryAudioFormat::WavFloat32),
            Self::Flac16 => Some(DeliveryAudioFormat::Flac16),
            Self::Flac24 => Some(DeliveryAudioFormat::Flac24),
            Self::OggVorbis | Self::Mp3 => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DitherMode {
    Off,
    Tpdf,
    TpdfNoiseShaped,
}

impl DitherMode {
    pub const ALL: [Self; 3] = [Self::Off, Self::Tpdf, Self::TpdfNoiseShaped];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Tpdf => "tpdf",
            Self::TpdfNoiseShaped => "tpdf_noise_shaped",
        }
    }
}

#[derive(Debug, Clone)]
pub struct StreamingDeliverySpec {
    pub mode: DeliveryExportMode,
    pub format: StreamingDeliveryFormat,
    pub preset: StreamingPlatformPreset,
    pub dither_mode: DitherMode,
    pub enable_true_peak_limiter: bool,
    pub sample_rate: SampleRate,
    pub start: SampleFrame,
    pub end: SampleFrame,
    pub seed: RenderSeed,
    pub output_dir: PathBuf,
    pub file_prefix: String,
    pub write_certificates: bool,
}

impl StreamingDeliverySpec {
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
        let target_lufs = self.preset.target_lufs();
        if !target_lufs.is_finite() || !(MIN_TARGET_LUFS..=MAX_TARGET_LUFS).contains(&target_lufs) {
            return Err(DeliveryExportError::InvalidLoudnessTarget(target_lufs));
        }
        let ceiling_dbtp = self.preset.true_peak_ceiling_dbtp();
        if !ceiling_dbtp.is_finite()
            || !(MIN_TRUE_PEAK_CEILING_DBTP..=MAX_TRUE_PEAK_CEILING_DBTP).contains(&ceiling_dbtp)
        {
            return Err(DeliveryExportError::InvalidTruePeakCeiling(ceiling_dbtp));
        }
        if matches!(&self.mode, DeliveryExportMode::SelectedStems(ids) if ids.is_empty()) {
            return Err(DeliveryExportError::EmptyStemSelection);
        }
        if self.output_dir.as_os_str().is_empty() {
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
