use super::error::LiveSetlistError;
use super::model::{
    LiveSetlistDocument, PreloadSlotState, SetlistSectionCue, SetlistSongEntry, SongTransitionMode,
    validate_song_entry,
};

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum SetlistTransitionEvent {
    None,
    WaitingForBoundary {
        armed_index: usize,
        mode: SongTransitionMode,
    },
    Switched {
        from_index: Option<usize>,
        to_index: usize,
        song_id: String,
        crossfade_ms: u32,
        at_tick: u64,
    },
    ReachedEndOfSetlist {
        last_index: usize,
        at_tick: u64,
    },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LiveSetlistEngine {
    doc: LiveSetlistDocument,
    preload_slots: Vec<PreloadSlotState>,
    last_tick: u64,
}

impl LiveSetlistEngine {
    pub fn new(doc: LiveSetlistDocument) -> Result<Self, LiveSetlistError> {
        doc.validate()?;
        let mut preload_slots = vec![PreloadSlotState::Empty; doc.songs.len()];
        if let Some(active) = doc.active_index
            && let Some(slot) = preload_slots.get_mut(active)
        {
            *slot = PreloadSlotState::Active;
        }
        Ok(Self {
            doc,
            preload_slots,
            last_tick: 0,
        })
    }

    pub fn document(&self) -> &LiveSetlistDocument {
        &self.doc
    }

    pub fn song_count(&self) -> usize {
        self.doc.songs.len()
    }

    pub fn active_index(&self) -> Option<usize> {
        self.doc.active_index
    }

    pub fn armed_index(&self) -> Option<usize> {
        self.doc.armed_index
    }

    pub fn is_show_locked(&self) -> bool {
        self.doc.show_locked
    }

    pub fn set_show_locked(&mut self, locked: bool) {
        self.doc.show_locked = locked;
    }

    pub fn preload_state(&self, index: usize) -> Result<PreloadSlotState, LiveSetlistError> {
        self.preload_slots
            .get(index)
            .copied()
            .ok_or(LiveSetlistError::IndexOutOfBounds {
                index,
                len: self.preload_slots.len(),
            })
    }

    pub fn update_preload_state(
        &mut self,
        index: usize,
        state: PreloadSlotState,
    ) -> Result<(), LiveSetlistError> {
        state.validate()?;
        let len = self.preload_slots.len();
        let slot = self
            .preload_slots
            .get_mut(index)
            .ok_or(LiveSetlistError::IndexOutOfBounds { index, len })?;
        *slot = state;
        Ok(())
    }

    pub fn arm_song(&mut self, index: usize) -> Result<(), LiveSetlistError> {
        let len = self.doc.songs.len();
        if index >= len {
            return Err(LiveSetlistError::IndexOutOfBounds { index, len });
        }
        self.doc.armed_index = Some(index);
        if let Some(slot) = self.preload_slots.get_mut(index)
            && *slot == PreloadSlotState::Empty
        {
            *slot = PreloadSlotState::Preloading {
                progress_permille: 0,
            };
        }
        Ok(())
    }

    pub fn arm_next(&mut self) -> Result<Option<usize>, LiveSetlistError> {
        let len = self.doc.songs.len();
        if len == 0 {
            return Err(LiveSetlistError::EmptySetlist);
        }
        let next = match self.doc.active_index {
            None => Some(0),
            Some(current) if current + 1 < len => Some(current + 1),
            Some(_) => None,
        };
        if let Some(index) = next {
            self.arm_song(index)?;
        }
        Ok(next)
    }

    pub fn clear_arm(&mut self) {
        self.doc.armed_index = None;
    }

    pub fn trigger_manual_switch(&mut self, current_tick: u64) -> SetlistTransitionEvent {
        let Some(target) = self.doc.armed_index else {
            return SetlistTransitionEvent::None;
        };
        self.execute_switch(target, current_tick)
    }

    pub fn advance_tick(
        &mut self,
        current_tick: u64,
        bar_boundary: bool,
        song_ended: bool,
    ) -> SetlistTransitionEvent {
        let previous_tick = self.last_tick;
        self.last_tick = current_tick;

        let Some(target) = self.doc.armed_index else {
            if song_ended && let Some(active) = self.doc.active_index {
                return SetlistTransitionEvent::ReachedEndOfSetlist {
                    last_index: active,
                    at_tick: current_tick,
                };
            }
            return SetlistTransitionEvent::None;
        };

        let mode = self
            .doc
            .active_index
            .and_then(|idx| self.doc.songs.get(idx))
            .map(|song| song.transition_mode)
            .unwrap_or(SongTransitionMode::Immediate);

        let should_switch = match mode {
            SongTransitionMode::Immediate => true,
            SongTransitionMode::BarQuantized => bar_boundary || song_ended,
            SongTransitionMode::EndOfSection => {
                song_ended || self.crossed_section_end(previous_tick, current_tick)
            }
            SongTransitionMode::EndOfSong => song_ended,
            SongTransitionMode::ManualArmOnly => false,
        };

        if should_switch {
            self.execute_switch(target, current_tick)
        } else {
            SetlistTransitionEvent::WaitingForBoundary {
                armed_index: target,
                mode,
            }
        }
    }

    pub fn reorder_song(&mut self, from: usize, to: usize) -> Result<(), LiveSetlistError> {
        if self.doc.show_locked {
            return Err(LiveSetlistError::ShowLocked);
        }
        let len = self.doc.songs.len();
        if from >= len {
            return Err(LiveSetlistError::IndexOutOfBounds { index: from, len });
        }
        if to >= len {
            return Err(LiveSetlistError::IndexOutOfBounds { index: to, len });
        }
        if from == to {
            return Ok(());
        }
        let song = self.doc.songs.remove(from);
        self.doc.songs.insert(to, song);
        let slot = self.preload_slots.remove(from);
        self.preload_slots.insert(to, slot);
        self.doc.active_index = self
            .doc
            .active_index
            .map(|idx| remap_after_move(idx, from, to));
        self.doc.armed_index = self
            .doc
            .armed_index
            .map(|idx| remap_after_move(idx, from, to));
        Ok(())
    }

    pub fn add_song(&mut self, entry: SetlistSongEntry) -> Result<usize, LiveSetlistError> {
        if self.doc.show_locked {
            return Err(LiveSetlistError::ShowLocked);
        }
        validate_song_entry(&entry)?;
        if self
            .doc
            .songs
            .iter()
            .any(|existing| existing.song_id == entry.song_id)
        {
            return Err(LiveSetlistError::DuplicateSongId {
                song_id: entry.song_id,
            });
        }
        let index = self.doc.songs.len();
        self.doc.songs.push(entry);
        self.preload_slots.push(PreloadSlotState::Empty);
        Ok(index)
    }

    pub fn remove_song(&mut self, index: usize) -> Result<SetlistSongEntry, LiveSetlistError> {
        if self.doc.show_locked {
            return Err(LiveSetlistError::ShowLocked);
        }
        let len = self.doc.songs.len();
        if index >= len {
            return Err(LiveSetlistError::IndexOutOfBounds { index, len });
        }
        let removed = self.doc.songs.remove(index);
        self.preload_slots.remove(index);
        self.doc.active_index = remap_after_remove(self.doc.active_index, index);
        self.doc.armed_index = remap_after_remove(self.doc.armed_index, index);
        Ok(removed)
    }

    pub fn current_cue_at_tick(&self, current_tick: u64) -> Option<(usize, &SetlistSectionCue)> {
        let active = self.doc.active_index?;
        let song = self.doc.songs.get(active)?;
        song.cues
            .iter()
            .enumerate()
            .find(|(_, cue)| current_tick >= cue.start_tick && current_tick < cue.end_tick)
    }

    pub fn jump_to_cue(&mut self, cue_id: &str) -> Result<SetlistSectionCue, LiveSetlistError> {
        let active = self
            .doc
            .active_index
            .ok_or(LiveSetlistError::NoActiveSong)?;
        let song = self
            .doc
            .songs
            .get(active)
            .ok_or(LiveSetlistError::IndexOutOfBounds {
                index: active,
                len: self.doc.songs.len(),
            })?;
        let cue = song
            .cues
            .iter()
            .find(|item| item.cue_id == cue_id)
            .ok_or_else(|| LiveSetlistError::CueNotFound {
                cue_id: cue_id.to_owned(),
            })?;
        if !cue.jump_allowed {
            return Err(LiveSetlistError::CueJumpNotAllowed {
                cue_id: cue.cue_id.clone(),
            });
        }
        self.last_tick = cue.start_tick;
        Ok(cue.clone())
    }

    fn execute_switch(&mut self, target: usize, current_tick: u64) -> SetlistTransitionEvent {
        let Some(target_song) = self.doc.songs.get(target) else {
            self.doc.armed_index = None;
            return SetlistTransitionEvent::None;
        };
        let from_index = self.doc.active_index;
        if let Some(prev) = from_index
            && prev != target
            && let Some(prev_slot) = self.preload_slots.get_mut(prev)
        {
            *prev_slot = PreloadSlotState::Cooldown;
        }
        if let Some(next_slot) = self.preload_slots.get_mut(target) {
            *next_slot = PreloadSlotState::Active;
        }
        let song_id = target_song.song_id.clone();
        let crossfade_ms = target_song.crossfade_ms;
        self.doc.active_index = Some(target);
        self.doc.armed_index = None;
        self.last_tick = current_tick;
        SetlistTransitionEvent::Switched {
            from_index,
            to_index: target,
            song_id,
            crossfade_ms,
            at_tick: current_tick,
        }
    }

    fn crossed_section_end(&self, previous_tick: u64, current_tick: u64) -> bool {
        let Some(active) = self.doc.active_index else {
            return false;
        };
        let Some(song) = self.doc.songs.get(active) else {
            return false;
        };
        song.cues
            .iter()
            .any(|cue| previous_tick < cue.end_tick && current_tick >= cue.end_tick)
    }
}

fn remap_after_move(current: usize, from: usize, to: usize) -> usize {
    if current == from {
        to
    } else if from < to && current > from && current <= to {
        current - 1
    } else if to < from && current >= to && current < from {
        current + 1
    } else {
        current
    }
}

fn remap_after_remove(current: Option<usize>, removed: usize) -> Option<usize> {
    match current {
        None => None,
        Some(idx) if idx == removed => None,
        Some(idx) if idx > removed => Some(idx - 1),
        Some(idx) => Some(idx),
    }
}
