use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::podcast_denoise_profile_model::error::DenoiseProfileError;

pub const DENOISE_PROFILE_SCHEMA_VERSION: u32 = 1;
pub const DENOISE_PROFILE_EXTRA_FIELD_KEY: &str = "podcast_denoise_profile_model_v1";
pub const MAX_NOISE_BANDS: usize = 32;
pub const MAX_SPEAKER_PROFILES: usize = 16;
pub const MAX_CHAPTER_MARKERS: usize = 256;
pub const MIN_REDUCTION_DB: f32 = 0.0;
pub const MAX_REDUCTION_DB: f32 = 36.0;

const SUPPORTED_SAMPLE_RATES_HZ: &[u32] = &[44_100, 48_000, 88_200, 96_000, 176_400, 192_000];

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum PodcastDeliveryPreset {
    ApplePodcasts,
    Spotify,
    YouTubeVoice,
    BroadcastStereo,
    Custom,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct NoiseBandPoint {
    pub center_hz: f32,
    pub noise_floor_db: f32,
    pub max_reduction_db: f32,
    pub smoothing_ms: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpeakerNoiseProfile {
    pub speaker_id: String,
    pub display_name: String,
    pub sample_rate_hz: u32,
    pub capture_duration_ms: u32,
    pub global_strength: f32,
    pub residual_floor_db: f32,
    pub bands: Vec<NoiseBandPoint>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DeliveryTargetSpec {
    pub preset: PodcastDeliveryPreset,
    pub target_integrated_lufs: f32,
    pub max_true_peak_dbtp: f32,
    pub max_lra_lu: f32,
    pub mono_compatible: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PodcastDenoiseProfileSet {
    pub schema_version: u32,
    pub project_title: String,
    pub delivery_target: DeliveryTargetSpec,
    pub profiles: BTreeMap<String, SpeakerNoiseProfile>,
    pub chapter_titles: Vec<(u64, String)>,
}

impl DeliveryTargetSpec {
    pub fn from_preset(preset: PodcastDeliveryPreset) -> Self {
        match preset {
            PodcastDeliveryPreset::ApplePodcasts => Self {
                preset,
                target_integrated_lufs: -16.0,
                max_true_peak_dbtp: -1.0,
                max_lra_lu: 7.0,
                mono_compatible: true,
            },
            PodcastDeliveryPreset::Spotify => Self {
                preset,
                target_integrated_lufs: -14.0,
                max_true_peak_dbtp: -1.0,
                max_lra_lu: 8.0,
                mono_compatible: true,
            },
            PodcastDeliveryPreset::YouTubeVoice => Self {
                preset,
                target_integrated_lufs: -14.0,
                max_true_peak_dbtp: -1.0,
                max_lra_lu: 9.0,
                mono_compatible: true,
            },
            PodcastDeliveryPreset::BroadcastStereo => Self {
                preset,
                target_integrated_lufs: -23.0,
                max_true_peak_dbtp: -1.0,
                max_lra_lu: 5.0,
                mono_compatible: true,
            },
            PodcastDeliveryPreset::Custom => Self {
                preset,
                target_integrated_lufs: -16.0,
                max_true_peak_dbtp: -1.0,
                max_lra_lu: 7.0,
                mono_compatible: false,
            },
        }
    }
}

impl SpeakerNoiseProfile {
    pub fn validate(&self) -> Result<(), DenoiseProfileError> {
        if self.speaker_id.trim().is_empty() || self.display_name.trim().is_empty() {
            return Err(DenoiseProfileError::EmptyName);
        }
        if !SUPPORTED_SAMPLE_RATES_HZ.contains(&self.sample_rate_hz) {
            return Err(DenoiseProfileError::UnsupportedSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        if self.bands.is_empty() || self.bands.len() > MAX_NOISE_BANDS {
            return Err(DenoiseProfileError::InvalidBandCount {
                count: self.bands.len(),
                max: MAX_NOISE_BANDS,
            });
        }
        let mut previous_freq_hz: Option<f32> = None;
        for band in &self.bands {
            if !band.center_hz.is_finite() || band.center_hz <= 0.0 {
                return Err(DenoiseProfileError::InvalidBandFrequency {
                    freq_hz: band.center_hz,
                });
            }
            if let Some(prev) = previous_freq_hz
                && band.center_hz <= prev
            {
                return Err(DenoiseProfileError::InvalidBandFrequency {
                    freq_hz: band.center_hz,
                });
            }
            if !band.max_reduction_db.is_finite()
                || !(MIN_REDUCTION_DB..=MAX_REDUCTION_DB).contains(&band.max_reduction_db)
            {
                return Err(DenoiseProfileError::InvalidReductionDb {
                    reduction_db: band.max_reduction_db,
                });
            }
            previous_freq_hz = Some(band.center_hz);
        }
        Ok(())
    }

    pub fn interpolate_reduction_db(&self, freq_hz: f32) -> f32 {
        let Some(first) = self.bands.first() else {
            return MIN_REDUCTION_DB;
        };
        let Some(last) = self.bands.last() else {
            return MIN_REDUCTION_DB;
        };
        if !freq_hz.is_finite() || freq_hz <= 0.0 {
            return MIN_REDUCTION_DB;
        }
        let strength = if self.global_strength.is_finite() {
            self.global_strength.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let raw_db = if freq_hz <= first.center_hz {
            first.max_reduction_db
        } else if freq_hz >= last.center_hz {
            last.max_reduction_db
        } else {
            let mut interpolated = last.max_reduction_db;
            for pair in self.bands.windows(2) {
                let left = pair[0];
                let right = pair[1];
                if freq_hz >= left.center_hz && freq_hz <= right.center_hz {
                    let span = right.center_hz.ln() - left.center_hz.ln();
                    let ratio = if span.is_finite() && span > 0.0 {
                        ((freq_hz.ln() - left.center_hz.ln()) / span).clamp(0.0, 1.0)
                    } else {
                        0.0
                    };
                    interpolated = left.max_reduction_db
                        + (right.max_reduction_db - left.max_reduction_db) * ratio;
                    break;
                }
            }
            interpolated
        };
        (raw_db.clamp(MIN_REDUCTION_DB, MAX_REDUCTION_DB) * strength)
            .clamp(MIN_REDUCTION_DB, MAX_REDUCTION_DB)
    }
}

impl PodcastDenoiseProfileSet {
    pub fn new(
        project_title: impl Into<String>,
        preset: PodcastDeliveryPreset,
    ) -> Result<Self, DenoiseProfileError> {
        let project_title = project_title.into();
        if project_title.trim().is_empty() {
            return Err(DenoiseProfileError::EmptyName);
        }
        Ok(Self {
            schema_version: DENOISE_PROFILE_SCHEMA_VERSION,
            project_title,
            delivery_target: DeliveryTargetSpec::from_preset(preset),
            profiles: BTreeMap::new(),
            chapter_titles: Vec::new(),
        })
    }

    pub fn upsert_profile(
        &mut self,
        profile: SpeakerNoiseProfile,
    ) -> Result<(), DenoiseProfileError> {
        profile.validate()?;
        if !self.profiles.contains_key(&profile.speaker_id)
            && self.profiles.len() >= MAX_SPEAKER_PROFILES
        {
            return Err(DenoiseProfileError::TooManyProfiles {
                count: self.profiles.len() + 1,
                max: MAX_SPEAKER_PROFILES,
            });
        }
        self.profiles.insert(profile.speaker_id.clone(), profile);
        Ok(())
    }

    pub fn remove_profile(&mut self, speaker_id: &str) -> bool {
        self.profiles.remove(speaker_id).is_some()
    }

    pub fn validate(&self) -> Result<(), DenoiseProfileError> {
        if self.schema_version != DENOISE_PROFILE_SCHEMA_VERSION {
            return Err(DenoiseProfileError::UnsupportedSchemaVersion {
                expected: DENOISE_PROFILE_SCHEMA_VERSION,
                actual: self.schema_version,
            });
        }
        if self.project_title.trim().is_empty() {
            return Err(DenoiseProfileError::EmptyName);
        }
        if self.profiles.len() > MAX_SPEAKER_PROFILES {
            return Err(DenoiseProfileError::TooManyProfiles {
                count: self.profiles.len(),
                max: MAX_SPEAKER_PROFILES,
            });
        }
        for (key, profile) in &self.profiles {
            if key.trim().is_empty() {
                return Err(DenoiseProfileError::EmptyName);
            }
            profile.validate()?;
        }
        Ok(())
    }
}
