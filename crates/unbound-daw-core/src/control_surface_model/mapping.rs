use serde::{Deserialize, Serialize};

use crate::id::{BusId, TrackId};

use super::ControlSurfaceError;
use super::layout::TransportButton;

pub const MAX_MIDI_CHANNEL: u8 = 15;
pub const MAX_MIDI_CC: u8 = 127;
pub const MAX_MIDI_NOTE: u8 = 127;
pub const MAX_NRPN_PARAM: u16 = 16_383;
pub const MIN_STEPPED_CURVE_STEPS: u16 = 2;

#[must_use]
pub fn normalize_f64(value: f64) -> f64 {
    if value == 0.0 { 0.0 } else { value }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum BindingTarget {
    TrackVolume {
        track_id: TrackId,
    },
    TrackPan {
        track_id: TrackId,
    },
    TrackMute {
        track_id: TrackId,
    },
    TrackSolo {
        track_id: TrackId,
    },
    TrackRecArm {
        track_id: TrackId,
    },
    TrackSendLevel {
        track_id: TrackId,
        send_index: u8,
    },
    BusVolume {
        bus_id: BusId,
    },
    BusPan {
        bus_id: BusId,
    },
    BusMute {
        bus_id: BusId,
    },
    PluginParameter {
        track_id: TrackId,
        slot_index: u8,
        param_index: u16,
    },
    MasterVolume,
    Transport {
        button: TransportButton,
    },
    BankStripVolume {
        strip_index: u8,
    },
    BankStripPan {
        strip_index: u8,
    },
    BankStripMute {
        strip_index: u8,
    },
    BankStripSolo {
        strip_index: u8,
    },
    BankStripRecArm {
        strip_index: u8,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum MappingSource {
    MidiCc7 { channel: u8, cc: u8 },
    MidiCc14 { channel: u8, msb_cc: u8, lsb_cc: u8 },
    MidiNrpn14 { channel: u8, parameter: u16 },
    PitchBend14 { channel: u8 },
    NoteOn { channel: u8, note: u8 },
    OscAddress { address: String, arg_index: u8 },
}

impl MappingSource {
    pub fn validate(&self) -> Result<(), ControlSurfaceError> {
        match self {
            Self::MidiCc7 { channel, cc } => {
                validate_midi_channel(*channel)?;
                if *cc > MAX_MIDI_CC {
                    return Err(ControlSurfaceError::InvalidMappingSource {
                        reason: format!("MIDI CC {cc} exceeds max {MAX_MIDI_CC}"),
                    });
                }
                Ok(())
            }
            Self::MidiCc14 {
                channel,
                msb_cc,
                lsb_cc,
            } => {
                validate_midi_channel(*channel)?;
                if *msb_cc > MAX_MIDI_CC || *lsb_cc > MAX_MIDI_CC {
                    return Err(ControlSurfaceError::InvalidMappingSource {
                        reason: format!(
                            "14-bit CC pair ({msb_cc}, {lsb_cc}) exceeds max {MAX_MIDI_CC}"
                        ),
                    });
                }
                if msb_cc == lsb_cc {
                    return Err(ControlSurfaceError::InvalidMappingSource {
                        reason: format!("14-bit CC msb_cc and lsb_cc must differ (both {msb_cc})"),
                    });
                }
                Ok(())
            }
            Self::MidiNrpn14 { channel, parameter } => {
                validate_midi_channel(*channel)?;
                if *parameter > MAX_NRPN_PARAM {
                    return Err(ControlSurfaceError::InvalidMappingSource {
                        reason: format!("NRPN parameter {parameter} exceeds max {MAX_NRPN_PARAM}"),
                    });
                }
                Ok(())
            }
            Self::PitchBend14 { channel } => validate_midi_channel(*channel),
            Self::NoteOn { channel, note } => {
                validate_midi_channel(*channel)?;
                if *note > MAX_MIDI_NOTE {
                    return Err(ControlSurfaceError::InvalidMappingSource {
                        reason: format!("MIDI note {note} exceeds max {MAX_MIDI_NOTE}"),
                    });
                }
                Ok(())
            }
            Self::OscAddress { address, .. } => validate_osc_address(address),
        }
    }

    #[must_use]
    pub const fn midi_channel(&self) -> Option<u8> {
        match self {
            Self::MidiCc7 { channel, .. }
            | Self::MidiCc14 { channel, .. }
            | Self::MidiNrpn14 { channel, .. }
            | Self::PitchBend14 { channel }
            | Self::NoteOn { channel, .. } => Some(*channel),
            Self::OscAddress { .. } => None,
        }
    }

    #[must_use]
    pub fn with_midi_channel(&self, new_channel: u8) -> Option<Self> {
        if new_channel > MAX_MIDI_CHANNEL {
            return None;
        }
        match self {
            Self::MidiCc7 { cc, .. } => Some(Self::MidiCc7 {
                channel: new_channel,
                cc: *cc,
            }),
            Self::MidiCc14 { msb_cc, lsb_cc, .. } => Some(Self::MidiCc14 {
                channel: new_channel,
                msb_cc: *msb_cc,
                lsb_cc: *lsb_cc,
            }),
            Self::MidiNrpn14 { parameter, .. } => Some(Self::MidiNrpn14 {
                channel: new_channel,
                parameter: *parameter,
            }),
            Self::PitchBend14 { .. } => Some(Self::PitchBend14 {
                channel: new_channel,
            }),
            Self::NoteOn { note, .. } => Some(Self::NoteOn {
                channel: new_channel,
                note: *note,
            }),
            Self::OscAddress { .. } => None,
        }
    }
}

fn validate_midi_channel(channel: u8) -> Result<(), ControlSurfaceError> {
    if channel > MAX_MIDI_CHANNEL {
        return Err(ControlSurfaceError::InvalidMappingSource {
            reason: format!("MIDI channel {channel} exceeds max {MAX_MIDI_CHANNEL}"),
        });
    }
    Ok(())
}

fn validate_osc_address(address: &str) -> Result<(), ControlSurfaceError> {
    if address.is_empty() || !address.starts_with('/') {
        return Err(ControlSurfaceError::InvalidMappingSource {
            reason: "OSC address must be non-empty and start with '/'".to_owned(),
        });
    }
    if address.len() > 1 && address.ends_with('/') {
        return Err(ControlSurfaceError::InvalidMappingSource {
            reason: "OSC address must not end with trailing '/'".to_owned(),
        });
    }
    if address.chars().any(char::is_whitespace) {
        return Err(ControlSurfaceError::InvalidMappingSource {
            reason: "OSC address must not contain whitespace".to_owned(),
        });
    }
    let bytes = address.as_bytes();
    if bytes
        .windows(2)
        .any(|pair| pair[0] == b'/' && pair[1] == b'/')
    {
        return Err(ControlSurfaceError::InvalidMappingSource {
            reason: "OSC address must not contain empty path segments".to_owned(),
        });
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ResponseCurve {
    Linear,
    Log,
    Exp,
    SCurve,
    Stepped { steps: u16 },
}

impl ResponseCurve {
    pub fn validate(self) -> Result<(), ControlSurfaceError> {
        if let Self::Stepped { steps } = self
            && steps < MIN_STEPPED_CURVE_STEPS
        {
            return Err(ControlSurfaceError::InvalidBinding {
                reason: format!("stepped curve steps {steps} must be >= {MIN_STEPPED_CURVE_STEPS}"),
            });
        }
        Ok(())
    }

    #[must_use]
    pub fn evaluate(self, normalized_input: f64) -> f64 {
        if !normalized_input.is_finite() {
            return 0.0;
        }
        let x = normalized_input.clamp(0.0, 1.0);
        let y = match self {
            Self::Linear => x,
            Self::Log => (1.0 + 9.0 * x).log10(),
            Self::Exp => (10.0_f64.powf(x) - 1.0) / 9.0,
            Self::SCurve => x * x * (3.0 - 2.0 * x),
            Self::Stepped { steps } => {
                if steps < MIN_STEPPED_CURVE_STEPS {
                    x
                } else {
                    let denom = f64::from(steps - 1);
                    (x * denom).round() / denom
                }
            }
        };
        normalize_f64(y.clamp(0.0, 1.0))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TakeoverMode {
    Jump,
    PickUp,
    ValueScaling,
    RelativeTwosComp,
    RelativeBinaryOffset,
    RelativeSignMag,
}

impl TakeoverMode {
    #[must_use]
    pub const fn is_relative(self) -> bool {
        matches!(
            self,
            Self::RelativeTwosComp | Self::RelativeBinaryOffset | Self::RelativeSignMag
        )
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ParameterBinding {
    pub id: String,
    pub source: MappingSource,
    pub target: BindingTarget,
    pub curve: ResponseCurve,
    pub takeover: TakeoverMode,
    pub min_value: f64,
    pub max_value: f64,
    pub inverted: bool,
    pub enabled: bool,
}

impl ParameterBinding {
    #[must_use]
    pub fn normalized(&self) -> Self {
        Self {
            id: self.id.clone(),
            source: self.source.clone(),
            target: self.target.clone(),
            curve: self.curve,
            takeover: self.takeover,
            min_value: normalize_f64(self.min_value),
            max_value: normalize_f64(self.max_value),
            inverted: self.inverted,
            enabled: self.enabled,
        }
    }

    pub fn validate(&self) -> Result<(), ControlSurfaceError> {
        if self.id.trim().is_empty() {
            return Err(ControlSurfaceError::InvalidBinding {
                reason: "binding id must not be empty".to_owned(),
            });
        }
        self.source.validate()?;
        self.curve.validate()?;
        if !self.min_value.is_finite() || !self.max_value.is_finite() {
            return Err(ControlSurfaceError::InvalidBinding {
                reason: format!("binding '{}' min/max values must be finite", self.id),
            });
        }
        if self.min_value < 0.0 || self.max_value > 1.0 || self.min_value > self.max_value {
            return Err(ControlSurfaceError::InvalidBinding {
                reason: format!(
                    "binding '{}' range [{}, {}] must satisfy 0.0 <= min <= max <= 1.0",
                    self.id, self.min_value, self.max_value
                ),
            });
        }
        Ok(())
    }

    #[must_use]
    pub fn evaluate(&self, normalized_input: f64) -> f64 {
        let clamped = if normalized_input.is_finite() {
            normalized_input.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let shaped = self.curve.evaluate(clamped);
        let oriented = if self.inverted { 1.0 - shaped } else { shaped };
        let span = self.max_value - self.min_value;
        normalize_f64((self.min_value + oriented * span).clamp(0.0, 1.0))
    }
}
