use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::audio_clip::{
    MAX_AUDIO_ASSET_CHANNELS, MAX_AUDIO_ASSET_SAMPLE_RATE_HZ, MIN_AUDIO_ASSET_CHANNELS,
    MIN_AUDIO_ASSET_SAMPLE_RATE_HZ,
};
use crate::id::TrackId;
use crate::midi_record::MidiPortDescriptor;
use crate::patch::{FiniteF64, NonEmptyString, ValueError};
use crate::timebase::Tick;

pub const DEFAULT_AUDIO_CAPTURE_SAMPLE_RATE_HZ: u32 = 48_000;
pub const DEFAULT_AUDIO_CAPTURE_CHANNELS: u16 = 2;
pub const MAX_AUDIO_CAPTURE_CHANNELS: u16 = MAX_AUDIO_ASSET_CHANNELS;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum AudioRecordError {
    #[error("invalid audio record state transition from {from} to {to}")]
    InvalidStateTransition { from: String, to: String },
    #[error(
        "invalid audio capture sample_rate_hz {0}; allowed range {MIN_AUDIO_ASSET_SAMPLE_RATE_HZ}..={MAX_AUDIO_ASSET_SAMPLE_RATE_HZ}"
    )]
    InvalidSampleRate(u32),
    #[error(
        "invalid audio capture channels {0}; allowed range {MIN_AUDIO_ASSET_CHANNELS}..={MAX_AUDIO_ASSET_CHANNELS}"
    )]
    InvalidChannelCount(u16),
    #[error("audio capture take contains zero frames")]
    EmptyCapture,
    #[error("audio input device '{0}' not found")]
    DeviceNotFound(String),
    #[error(transparent)]
    Value(#[from] ValueError),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AudioInputDeviceInfo {
    pub device_id: NonEmptyString,
    pub name: NonEmptyString,
    pub channels: u16,
    pub default_sample_rate_hz: u32,
    pub is_default: bool,
    pub is_virtual: bool,
}

impl AudioInputDeviceInfo {
    pub fn validate(&self) -> Result<(), AudioRecordError> {
        if !(MIN_AUDIO_ASSET_SAMPLE_RATE_HZ..=MAX_AUDIO_ASSET_SAMPLE_RATE_HZ)
            .contains(&self.default_sample_rate_hz)
        {
            return Err(AudioRecordError::InvalidSampleRate(
                self.default_sample_rate_hz,
            ));
        }
        if !(MIN_AUDIO_ASSET_CHANNELS..=MAX_AUDIO_ASSET_CHANNELS).contains(&self.channels) {
            return Err(AudioRecordError::InvalidChannelCount(self.channels));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum AudioRecordState {
    #[default]
    Idle,
    Armed {
        track_id: TrackId,
        device_id: NonEmptyString,
        monitor_input: bool,
    },
    Recording {
        track_id: TrackId,
        device_id: NonEmptyString,
        start_tick: Tick,
        captured_frames: u64,
        dropped_frames: u64,
        peak_l: FiniteF64,
        peak_r: FiniteF64,
    },
    Finalizing {
        track_id: TrackId,
        captured_frames: u64,
    },
    Failed {
        reason: String,
    },
}

impl AudioRecordState {
    pub fn state_name(&self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::Armed { .. } => "armed",
            Self::Recording { .. } => "recording",
            Self::Finalizing { .. } => "finalizing",
            Self::Failed { .. } => "failed",
        }
    }

    pub fn is_armed(&self) -> bool {
        matches!(self, Self::Armed { .. })
    }

    pub fn is_recording(&self) -> bool {
        matches!(self, Self::Recording { .. })
    }

    pub fn active_track_id(&self) -> Option<TrackId> {
        match self {
            Self::Armed { track_id, .. }
            | Self::Recording { track_id, .. }
            | Self::Finalizing { track_id, .. } => Some(*track_id),
            Self::Idle | Self::Failed { .. } => None,
        }
    }

    pub fn can_transition_to(&self, next: &Self) -> bool {
        match (self, next) {
            (Self::Idle, Self::Idle | Self::Armed { .. } | Self::Failed { .. }) => true,
            (
                Self::Armed { track_id, .. },
                Self::Idle | Self::Armed { .. } | Self::Failed { .. },
            ) => {
                let _ = track_id;
                true
            }
            (
                Self::Armed { track_id, .. },
                Self::Recording {
                    track_id: next_track_id,
                    ..
                },
            ) => track_id == next_track_id,
            (
                Self::Recording { track_id, .. },
                Self::Recording {
                    track_id: next_track_id,
                    ..
                }
                | Self::Finalizing {
                    track_id: next_track_id,
                    ..
                },
            ) => track_id == next_track_id,
            (Self::Recording { .. }, Self::Failed { .. }) => true,
            (Self::Finalizing { .. }, Self::Idle | Self::Failed { .. }) => true,
            (Self::Failed { .. }, Self::Idle | Self::Failed { .. }) => true,
            _ => false,
        }
    }

    pub fn validate_transition(&self, next: &Self) -> Result<(), AudioRecordError> {
        if self.can_transition_to(next) {
            Ok(())
        } else {
            Err(AudioRecordError::InvalidStateTransition {
                from: self.state_name().to_owned(),
                to: next.state_name().to_owned(),
            })
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AudioCaptureTake {
    pub track_id: TrackId,
    pub start_tick: Tick,
    pub sample_rate_hz: u32,
    pub channels: u16,
    pub frame_count: u64,
    pub dropped_frames: u64,
    pub peak_linear: FiniteF64,
    pub asset_name: NonEmptyString,
    pub suggested_clip_name: NonEmptyString,
}

impl AudioCaptureTake {
    pub fn validate(&self) -> Result<(), AudioRecordError> {
        if !(MIN_AUDIO_ASSET_SAMPLE_RATE_HZ..=MAX_AUDIO_ASSET_SAMPLE_RATE_HZ)
            .contains(&self.sample_rate_hz)
        {
            return Err(AudioRecordError::InvalidSampleRate(self.sample_rate_hz));
        }
        if !(MIN_AUDIO_ASSET_CHANNELS..=MAX_AUDIO_ASSET_CHANNELS).contains(&self.channels) {
            return Err(AudioRecordError::InvalidChannelCount(self.channels));
        }
        if self.frame_count == 0 {
            return Err(AudioRecordError::EmptyCapture);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum MidiHotplugEvent {
    Connected {
        port: MidiPortDescriptor,
    },
    Disconnected {
        port: MidiPortDescriptor,
        was_active: bool,
    },
}
