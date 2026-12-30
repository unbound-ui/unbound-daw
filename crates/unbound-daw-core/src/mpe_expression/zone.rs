use std::collections::{BTreeMap, VecDeque};

use serde::{Deserialize, Serialize};

use crate::id::NoteId;
use crate::mpe_expression::error::MpeExpressionError;

pub const MPE_LOWER_MASTER_CHANNEL: u8 = 1;
pub const MPE_UPPER_MASTER_CHANNEL: u8 = 16;
pub const MPE_MAX_TOTAL_MEMBER_CHANNELS: u8 = 14;
pub const DEFAULT_MPE_PITCH_BEND_RANGE_SEMITONES: u8 = 48;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MpeZoneKind {
    Lower,
    Upper,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct MpeZoneConfig {
    pub lower_member_channels: u8,
    pub upper_member_channels: u8,
    pub pitch_bend_range_semitones: u8,
}

impl Default for MpeZoneConfig {
    fn default() -> Self {
        Self {
            lower_member_channels: MPE_MAX_TOTAL_MEMBER_CHANNELS,
            upper_member_channels: 0,
            pitch_bend_range_semitones: DEFAULT_MPE_PITCH_BEND_RANGE_SEMITONES,
        }
    }
}

impl MpeZoneConfig {
    pub fn new(
        lower_member_channels: u8,
        upper_member_channels: u8,
        pitch_bend_range_semitones: u8,
    ) -> Result<Self, MpeExpressionError> {
        let cfg = Self {
            lower_member_channels,
            upper_member_channels,
            pitch_bend_range_semitones,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn validate(&self) -> Result<(), MpeExpressionError> {
        if self.lower_member_channels > MPE_MAX_TOTAL_MEMBER_CHANNELS {
            return Err(MpeExpressionError::InvalidZoneConfiguration {
                reason: format!(
                    "lower_member_channels {} exceeds {}",
                    self.lower_member_channels, MPE_MAX_TOTAL_MEMBER_CHANNELS
                ),
            });
        }
        if self.upper_member_channels > MPE_MAX_TOTAL_MEMBER_CHANNELS {
            return Err(MpeExpressionError::InvalidZoneConfiguration {
                reason: format!(
                    "upper_member_channels {} exceeds {}",
                    self.upper_member_channels, MPE_MAX_TOTAL_MEMBER_CHANNELS
                ),
            });
        }
        if self.lower_member_channels + self.upper_member_channels > MPE_MAX_TOTAL_MEMBER_CHANNELS {
            return Err(MpeExpressionError::InvalidZoneConfiguration {
                reason: format!(
                    "lower ({}) + upper ({}) exceeds {} member channels",
                    self.lower_member_channels,
                    self.upper_member_channels,
                    MPE_MAX_TOTAL_MEMBER_CHANNELS
                ),
            });
        }
        if !(1..=48).contains(&self.pitch_bend_range_semitones) {
            return Err(MpeExpressionError::OutOfRange {
                field: "pitch_bend_range_semitones",
                value: f64::from(self.pitch_bend_range_semitones),
                min: 1.0,
                max: 48.0,
            });
        }
        Ok(())
    }

    pub fn member_channels(&self, zone: MpeZoneKind) -> Vec<u8> {
        match zone {
            MpeZoneKind::Lower => {
                if self.lower_member_channels == 0 {
                    Vec::new()
                } else {
                    (2..=1 + self.lower_member_channels).collect()
                }
            }
            MpeZoneKind::Upper => {
                if self.upper_member_channels == 0 {
                    Vec::new()
                } else {
                    let start = 16 - self.upper_member_channels;
                    (start..=15).collect()
                }
            }
        }
    }

    pub const fn master_channel(zone: MpeZoneKind) -> u8 {
        match zone {
            MpeZoneKind::Lower => MPE_LOWER_MASTER_CHANNEL,
            MpeZoneKind::Upper => MPE_UPPER_MASTER_CHANNEL,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MpeChannelAssignment {
    pub note_id: NoteId,
    pub zone: MpeZoneKind,
    pub channel: u8,
    pub stolen_note: Option<NoteId>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MpeChannelAllocator {
    config: MpeZoneConfig,
    note_to_channel: BTreeMap<NoteId, (MpeZoneKind, u8)>,
    lower_free: VecDeque<u8>,
    upper_free: VecDeque<u8>,
    lower_active_order: VecDeque<NoteId>,
    upper_active_order: VecDeque<NoteId>,
}

impl MpeChannelAllocator {
    pub fn new(config: MpeZoneConfig) -> Result<Self, MpeExpressionError> {
        config.validate()?;
        let lower_free = config.member_channels(MpeZoneKind::Lower).into();
        let upper_free = config.member_channels(MpeZoneKind::Upper).into();
        Ok(Self {
            config,
            note_to_channel: BTreeMap::new(),
            lower_free,
            upper_free,
            lower_active_order: VecDeque::new(),
            upper_active_order: VecDeque::new(),
        })
    }

    pub const fn config(&self) -> MpeZoneConfig {
        self.config
    }

    pub fn reconfigure(&mut self, config: MpeZoneConfig) -> Result<(), MpeExpressionError> {
        *self = Self::new(config)?;
        Ok(())
    }

    pub fn note_on(
        &mut self,
        zone: MpeZoneKind,
        note_id: NoteId,
    ) -> Result<MpeChannelAssignment, MpeExpressionError> {
        if let Some((existing_zone, existing_ch)) = self.note_to_channel.get(&note_id).copied() {
            return Ok(MpeChannelAssignment {
                note_id,
                zone: existing_zone,
                channel: existing_ch,
                stolen_note: None,
            });
        }

        let (free_queue, active_order) = match zone {
            MpeZoneKind::Lower => (&mut self.lower_free, &mut self.lower_active_order),
            MpeZoneKind::Upper => (&mut self.upper_free, &mut self.upper_active_order),
        };

        if let Some(channel) = free_queue.pop_front() {
            self.note_to_channel.insert(note_id, (zone, channel));
            active_order.push_back(note_id);
            return Ok(MpeChannelAssignment {
                note_id,
                zone,
                channel,
                stolen_note: None,
            });
        }

        if let Some(oldest_note) = active_order.pop_front()
            && let Some((_, channel)) = self.note_to_channel.remove(&oldest_note)
        {
            self.note_to_channel.insert(note_id, (zone, channel));
            active_order.push_back(note_id);
            return Ok(MpeChannelAssignment {
                note_id,
                zone,
                channel,
                stolen_note: Some(oldest_note),
            });
        }

        Err(MpeExpressionError::NoAvailableChannel)
    }

    pub fn note_off(&mut self, note_id: NoteId) -> Option<u8> {
        let (zone, channel) = self.note_to_channel.remove(&note_id)?;
        let (free_queue, active_order) = match zone {
            MpeZoneKind::Lower => (&mut self.lower_free, &mut self.lower_active_order),
            MpeZoneKind::Upper => (&mut self.upper_free, &mut self.upper_active_order),
        };
        if let Some(pos) = active_order.iter().position(|id| *id == note_id) {
            active_order.remove(pos);
        }
        free_queue.push_back(channel);
        Some(channel)
    }

    pub fn channel_for(&self, note_id: NoteId) -> Option<u8> {
        self.note_to_channel.get(&note_id).map(|(_, ch)| *ch)
    }

    pub fn active_count(&self) -> usize {
        self.note_to_channel.len()
    }

    pub fn active_assignments(&self) -> &BTreeMap<NoteId, (MpeZoneKind, u8)> {
        &self.note_to_channel
    }
}
