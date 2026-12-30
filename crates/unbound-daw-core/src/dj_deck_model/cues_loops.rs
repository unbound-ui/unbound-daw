use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::{
    DjDeckModelError, MAX_COLOR_ROLE_INDEX, MAX_HOT_CUES_PER_DECK, MAX_MEMORY_CUES_PER_DECK,
};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HotCueSlot {
    pub index: u8,
    pub label: String,
    pub start_sample: u64,
    pub loop_end_sample: Option<u64>,
    pub color_role_index: u8,
}

impl HotCueSlot {
    pub fn validate(&self) -> Result<(), DjDeckModelError> {
        if usize::from(self.index) >= MAX_HOT_CUES_PER_DECK {
            return Err(DjDeckModelError::HotCueIndexOutOfRange {
                index: self.index,
                max_exclusive: MAX_HOT_CUES_PER_DECK,
            });
        }
        if let Some(end) = self.loop_end_sample
            && end <= self.start_sample
        {
            return Err(DjDeckModelError::InvalidCueLoopRange {
                start_sample: self.start_sample,
                loop_end_sample: end,
            });
        }
        if self.color_role_index > MAX_COLOR_ROLE_INDEX {
            return Err(DjDeckModelError::InvalidColorRoleIndex {
                index: self.color_role_index,
                max: MAX_COLOR_ROLE_INDEX,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MemoryCuePoint {
    pub index: u8,
    pub label: String,
    pub sample_frame: u64,
    pub color_role_index: u8,
}

impl MemoryCuePoint {
    pub fn validate(&self) -> Result<(), DjDeckModelError> {
        if usize::from(self.index) >= MAX_MEMORY_CUES_PER_DECK {
            return Err(DjDeckModelError::MemoryCueIndexOutOfRange {
                index: self.index,
                max_exclusive: MAX_MEMORY_CUES_PER_DECK,
            });
        }
        if self.color_role_index > MAX_COLOR_ROLE_INDEX {
            return Err(DjDeckModelError::InvalidColorRoleIndex {
                index: self.color_role_index,
                max: MAX_COLOR_ROLE_INDEX,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum AutoLoopLength {
    Beat1Over32,
    Beat1Over16,
    Beat1Over8,
    Beat1Over4,
    Beat1Over2,
    Beats1,
    Beats2,
    Bars1,
    Bars2,
    Bars4,
    Bars8,
    Bars16,
    Bars32,
}

impl AutoLoopLength {
    pub fn beats(self, beats_per_bar: u8) -> f64 {
        let bar = f64::from(beats_per_bar.max(1));
        match self {
            Self::Beat1Over32 => 1.0 / 32.0,
            Self::Beat1Over16 => 1.0 / 16.0,
            Self::Beat1Over8 => 1.0 / 8.0,
            Self::Beat1Over4 => 1.0 / 4.0,
            Self::Beat1Over2 => 0.5,
            Self::Beats1 => 1.0,
            Self::Beats2 => 2.0,
            Self::Bars1 => bar,
            Self::Bars2 => bar * 2.0,
            Self::Bars4 => bar * 4.0,
            Self::Bars8 => bar * 8.0,
            Self::Bars16 => bar * 16.0,
            Self::Bars32 => bar * 32.0,
        }
    }

    pub const fn halve(self) -> Self {
        match self {
            Self::Beat1Over32 | Self::Beat1Over16 => Self::Beat1Over32,
            Self::Beat1Over8 => Self::Beat1Over16,
            Self::Beat1Over4 => Self::Beat1Over8,
            Self::Beat1Over2 => Self::Beat1Over4,
            Self::Beats1 => Self::Beat1Over2,
            Self::Beats2 => Self::Beats1,
            Self::Bars1 => Self::Beats2,
            Self::Bars2 => Self::Bars1,
            Self::Bars4 => Self::Bars2,
            Self::Bars8 => Self::Bars4,
            Self::Bars16 => Self::Bars8,
            Self::Bars32 => Self::Bars16,
        }
    }

    pub const fn double(self) -> Self {
        match self {
            Self::Beat1Over32 => Self::Beat1Over16,
            Self::Beat1Over16 => Self::Beat1Over8,
            Self::Beat1Over8 => Self::Beat1Over4,
            Self::Beat1Over4 => Self::Beat1Over2,
            Self::Beat1Over2 => Self::Beats1,
            Self::Beats1 => Self::Beats2,
            Self::Beats2 => Self::Bars1,
            Self::Bars1 => Self::Bars2,
            Self::Bars2 => Self::Bars4,
            Self::Bars4 => Self::Bars8,
            Self::Bars8 => Self::Bars16,
            Self::Bars16 | Self::Bars32 => Self::Bars32,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct AutoLoopState {
    pub active: bool,
    pub length: AutoLoopLength,
    pub start_sample: u64,
    pub end_sample: u64,
}

impl Default for AutoLoopState {
    fn default() -> Self {
        Self {
            active: false,
            length: AutoLoopLength::Bars1,
            start_sample: 0,
            end_sample: 0,
        }
    }
}

impl AutoLoopState {
    pub fn validate(&self) -> Result<(), DjDeckModelError> {
        if self.active && self.end_sample <= self.start_sample {
            return Err(DjDeckModelError::InvalidCueLoopRange {
                start_sample: self.start_sample,
                loop_end_sample: self.end_sample,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct LoopRollState {
    pub active: bool,
    pub length: AutoLoopLength,
    pub roll_start_sample: u64,
    pub roll_end_sample: u64,
    pub return_slip_sample: u64,
}

impl Default for LoopRollState {
    fn default() -> Self {
        Self {
            active: false,
            length: AutoLoopLength::Beat1Over2,
            roll_start_sample: 0,
            roll_end_sample: 0,
            return_slip_sample: 0,
        }
    }
}

impl LoopRollState {
    pub fn validate(&self) -> Result<(), DjDeckModelError> {
        if self.active && self.roll_end_sample <= self.roll_start_sample {
            return Err(DjDeckModelError::InvalidCueLoopRange {
                start_sample: self.roll_start_sample,
                loop_end_sample: self.roll_end_sample,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct DeckCueLoopBank {
    pub hot_cues: BTreeMap<u8, HotCueSlot>,
    pub memory_cues: BTreeMap<u8, MemoryCuePoint>,
    pub auto_loop: AutoLoopState,
    pub loop_roll: LoopRollState,
}

impl DeckCueLoopBank {
    pub fn set_hot_cue(&mut self, slot: HotCueSlot) -> Result<(), DjDeckModelError> {
        slot.validate()?;
        self.hot_cues.insert(slot.index, slot);
        Ok(())
    }

    pub fn clear_hot_cue(&mut self, index: u8) -> Result<Option<HotCueSlot>, DjDeckModelError> {
        if usize::from(index) >= MAX_HOT_CUES_PER_DECK {
            return Err(DjDeckModelError::HotCueIndexOutOfRange {
                index,
                max_exclusive: MAX_HOT_CUES_PER_DECK,
            });
        }
        Ok(self.hot_cues.remove(&index))
    }

    pub fn set_memory_cue(&mut self, cue: MemoryCuePoint) -> Result<(), DjDeckModelError> {
        cue.validate()?;
        self.memory_cues.insert(cue.index, cue);
        Ok(())
    }

    pub fn clear_memory_cue(
        &mut self,
        index: u8,
    ) -> Result<Option<MemoryCuePoint>, DjDeckModelError> {
        if usize::from(index) >= MAX_MEMORY_CUES_PER_DECK {
            return Err(DjDeckModelError::MemoryCueIndexOutOfRange {
                index,
                max_exclusive: MAX_MEMORY_CUES_PER_DECK,
            });
        }
        Ok(self.memory_cues.remove(&index))
    }

    pub fn validate(&self) -> Result<(), DjDeckModelError> {
        for (&key, slot) in &self.hot_cues {
            if key != slot.index {
                return Err(DjDeckModelError::CueKeyMismatch {
                    key,
                    slot_index: slot.index,
                });
            }
            slot.validate()?;
        }
        for (&key, cue) in &self.memory_cues {
            if key != cue.index {
                return Err(DjDeckModelError::CueKeyMismatch {
                    key,
                    slot_index: cue.index,
                });
            }
            cue.validate()?;
        }
        self.auto_loop.validate()?;
        self.loop_roll.validate()?;
        Ok(())
    }
}
