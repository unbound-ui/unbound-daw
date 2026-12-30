use std::ops::Range;

use serde::{Deserialize, Serialize};

use super::ControlSurfaceError;

pub const DEFAULT_BANK_SIZE: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct BankWindow {
    pub offset: usize,
    pub size: usize,
}

impl Default for BankWindow {
    fn default() -> Self {
        Self::standard_8ch()
    }
}

impl BankWindow {
    pub fn new(offset: usize, size: usize) -> Result<Self, ControlSurfaceError> {
        if size == 0 {
            return Err(ControlSurfaceError::InvalidBankWindow {
                reason: "bank window size must be greater than zero".to_owned(),
            });
        }
        Ok(Self { offset, size })
    }

    #[must_use]
    pub const fn standard_8ch() -> Self {
        Self {
            offset: 0,
            size: DEFAULT_BANK_SIZE,
        }
    }

    pub fn validate(&self) -> Result<(), ControlSurfaceError> {
        if self.size == 0 {
            return Err(ControlSurfaceError::InvalidBankWindow {
                reason: "bank window size must be greater than zero".to_owned(),
            });
        }
        Ok(())
    }

    #[must_use]
    pub const fn max_offset(&self, total_tracks: usize) -> usize {
        if self.size == 0 {
            return 0;
        }
        total_tracks.saturating_sub(self.size)
    }

    #[must_use]
    pub const fn clamped(&self, total_tracks: usize) -> Self {
        let max_off = self.max_offset(total_tracks);
        let offset = if self.offset > max_off {
            max_off
        } else {
            self.offset
        };
        Self {
            offset,
            size: self.size,
        }
    }

    pub fn clamp_in_place(&mut self, total_tracks: usize) -> usize {
        let clamped = self.clamped(total_tracks);
        self.offset = clamped.offset;
        self.offset
    }

    pub fn bank_next(&mut self, total_tracks: usize) -> usize {
        let max_off = self.max_offset(total_tracks);
        let next = self.offset.saturating_add(self.size);
        self.offset = next.min(max_off);
        self.offset
    }

    pub fn bank_prev(&mut self, total_tracks: usize) -> usize {
        let max_off = self.max_offset(total_tracks);
        let prev = self.offset.saturating_sub(self.size);
        self.offset = prev.min(max_off);
        self.offset
    }

    pub fn nudge_next(&mut self, total_tracks: usize) -> usize {
        let max_off = self.max_offset(total_tracks);
        let next = self.offset.saturating_add(1);
        self.offset = next.min(max_off);
        self.offset
    }

    pub fn nudge_prev(&mut self, total_tracks: usize) -> usize {
        let max_off = self.max_offset(total_tracks);
        let prev = self.offset.saturating_sub(1);
        self.offset = prev.min(max_off);
        self.offset
    }

    pub fn nudge_by(&mut self, delta: isize, total_tracks: usize) -> usize {
        let max_off = self.max_offset(total_tracks);
        let shifted = if delta >= 0 {
            self.offset.saturating_add(delta.unsigned_abs())
        } else {
            self.offset.saturating_sub(delta.unsigned_abs())
        };
        self.offset = shifted.min(max_off);
        self.offset
    }

    #[must_use]
    pub fn visible_range(&self, total_tracks: usize) -> Range<usize> {
        if total_tracks == 0 || self.size == 0 {
            return 0..0;
        }
        let start = self.clamped(total_tracks).offset;
        let end = start.saturating_add(self.size).min(total_tracks);
        start..end
    }

    #[must_use]
    pub fn strip_to_track_index(&self, strip_index: usize, total_tracks: usize) -> Option<usize> {
        if strip_index >= self.size || total_tracks == 0 {
            return None;
        }
        let start = self.clamped(total_tracks).offset;
        let track_index = start.checked_add(strip_index)?;
        if track_index < total_tracks {
            Some(track_index)
        } else {
            None
        }
    }

    #[must_use]
    pub fn track_to_strip_index(&self, track_index: usize, total_tracks: usize) -> Option<usize> {
        let range = self.visible_range(total_tracks);
        if range.contains(&track_index) {
            Some(track_index - range.start)
        } else {
            None
        }
    }

    #[must_use]
    pub const fn page_count(&self, total_tracks: usize) -> usize {
        if total_tracks == 0 || self.size == 0 {
            return 0;
        }
        total_tracks.div_ceil(self.size)
    }

    #[must_use]
    pub const fn can_bank_prev(&self, total_tracks: usize) -> bool {
        self.clamped(total_tracks).offset > 0
    }

    #[must_use]
    pub const fn can_bank_next(&self, total_tracks: usize) -> bool {
        let clamped = self.clamped(total_tracks);
        clamped.offset < self.max_offset(total_tracks)
    }
}
