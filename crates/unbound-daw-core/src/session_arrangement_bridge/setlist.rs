use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::timebase::{BpmMilli, TimeSignature};

use super::dto::BRIDGE_SCHEMA_VERSION_V1;
use super::error::SessionBridgeError;
use super::snapshot::PerformanceSnapshot;

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[serde(tag = "mode", rename_all = "snake_case")]
pub enum SetlistTransitionPolicy {
    #[default]
    Manual,
    AutoOnSceneEnd,
    QuantizedNextBar,
    ImmediateCrossfade {
        crossfade_ticks: u64,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SetlistEntry {
    pub entry_id: u32,
    pub title: String,
    pub start_scene_index: u16,
    pub end_scene_index: u16,
    pub target_bpm_milli: BpmMilli,
    pub target_time_signature: TimeSignature,
    pub transition_policy: SetlistTransitionPolicy,
    pub cue_notes: String,
    pub snapshot_id: Option<u64>,
}

impl SetlistEntry {
    pub fn validate(&self) -> Result<(), SessionBridgeError> {
        if self.title.trim().is_empty() {
            return Err(SessionBridgeError::InvalidSetlistEntryTitle(self.entry_id));
        }
        if self.start_scene_index > self.end_scene_index {
            return Err(SessionBridgeError::InvalidSceneRange {
                entry_id: self.entry_id,
                start_scene: self.start_scene_index,
                end_scene: self.end_scene_index,
            });
        }
        Ok(())
    }

    pub const fn scene_count(&self) -> u16 {
        self.end_scene_index
            .saturating_sub(self.start_scene_index)
            .saturating_add(1)
    }

    pub const fn contains_scene(&self, scene_index: u16) -> bool {
        scene_index >= self.start_scene_index && scene_index <= self.end_scene_index
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LiveSetlist {
    pub schema_version: u32,
    pub name: String,
    pub entries: Vec<SetlistEntry>,
    pub snapshots: BTreeMap<u64, PerformanceSnapshot>,
}

impl LiveSetlist {
    pub fn new(name: impl Into<String>) -> Result<Self, SessionBridgeError> {
        let name_str = name.into();
        if name_str.trim().is_empty() {
            return Err(SessionBridgeError::InvalidSetlistName);
        }
        Ok(Self {
            schema_version: BRIDGE_SCHEMA_VERSION_V1,
            name: name_str,
            entries: Vec::new(),
            snapshots: BTreeMap::new(),
        })
    }

    pub fn add_entry(&mut self, entry: SetlistEntry) -> Result<(), SessionBridgeError> {
        entry.validate()?;
        if self.entries.iter().any(|e| e.entry_id == entry.entry_id) {
            return Err(SessionBridgeError::DuplicateSetlistEntryId(entry.entry_id));
        }
        self.entries.push(entry);
        Ok(())
    }

    pub fn remove_entry(&mut self, entry_id: u32) -> Result<SetlistEntry, SessionBridgeError> {
        let pos = self
            .entries
            .iter()
            .position(|e| e.entry_id == entry_id)
            .ok_or(SessionBridgeError::SetlistEntryNotFound(entry_id))?;
        Ok(self.entries.remove(pos))
    }

    pub fn reorder_entry(
        &mut self,
        from_index: usize,
        to_index: usize,
    ) -> Result<(), SessionBridgeError> {
        let len = self.entries.len();
        if from_index >= len {
            return Err(SessionBridgeError::SetlistEntryIndexOutOfBounds {
                index: from_index,
                len,
            });
        }
        if to_index >= len {
            return Err(SessionBridgeError::SetlistEntryIndexOutOfBounds {
                index: to_index,
                len,
            });
        }
        let item = self.entries.remove(from_index);
        self.entries.insert(to_index, item);
        Ok(())
    }

    pub fn register_snapshot(
        &mut self,
        snapshot: PerformanceSnapshot,
    ) -> Result<(), SessionBridgeError> {
        snapshot.validate()?;
        self.snapshots.insert(snapshot.snapshot_id, snapshot);
        Ok(())
    }

    pub fn validate(&self) -> Result<(), SessionBridgeError> {
        if self.name.trim().is_empty() {
            return Err(SessionBridgeError::InvalidSetlistName);
        }
        if self.entries.is_empty() {
            return Err(SessionBridgeError::EmptySetlist);
        }
        let mut seen = BTreeSet::new();
        for entry in &self.entries {
            entry.validate()?;
            if !seen.insert(entry.entry_id) {
                return Err(SessionBridgeError::DuplicateSetlistEntryId(entry.entry_id));
            }
        }
        for snapshot in self.snapshots.values() {
            snapshot.validate()?;
        }
        Ok(())
    }

    pub fn to_canonical_json(&self) -> Result<String, SessionBridgeError> {
        self.validate()?;
        serde_json::to_string(self).map_err(|err| SessionBridgeError::Json(err.to_string()))
    }

    pub fn from_canonical_json(json: &str) -> Result<Self, SessionBridgeError> {
        let parsed: Self =
            serde_json::from_str(json).map_err(|err| SessionBridgeError::Json(err.to_string()))?;
        parsed.validate()?;
        Ok(parsed)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SetlistProgress {
    pub current_index: usize,
    pub total_entries: usize,
    pub completed_entry_ids: BTreeSet<u32>,
    pub active_scene_index: u16,
    pub entry_scene_offset: u16,
    pub entry_scene_total: u16,
    pub completion_permille: u16,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SetlistTransitionAction {
    pub target_entry_id: u32,
    pub target_scene_index: u16,
    pub target_bpm_milli: BpmMilli,
    pub target_time_signature: TimeSignature,
    pub transition_policy: SetlistTransitionPolicy,
    pub linked_snapshot_id: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SetlistController {
    setlist: LiveSetlist,
    current_index: usize,
    active_scene_index: u16,
    queued_index: Option<usize>,
    completed_entry_ids: BTreeSet<u32>,
    visited_history: Vec<u32>,
}

impl SetlistController {
    pub fn new(setlist: LiveSetlist) -> Result<Self, SessionBridgeError> {
        setlist.validate()?;
        let first = setlist
            .entries
            .first()
            .ok_or(SessionBridgeError::EmptySetlist)?;
        let active_scene_index = first.start_scene_index;
        let first_id = first.entry_id;
        Ok(Self {
            setlist,
            current_index: 0,
            active_scene_index,
            queued_index: None,
            completed_entry_ids: BTreeSet::new(),
            visited_history: vec![first_id],
        })
    }

    pub const fn setlist(&self) -> &LiveSetlist {
        &self.setlist
    }

    pub const fn current_index(&self) -> usize {
        self.current_index
    }

    pub const fn active_scene_index(&self) -> u16 {
        self.active_scene_index
    }

    pub const fn queued_index(&self) -> Option<usize> {
        self.queued_index
    }

    pub fn visited_history(&self) -> &[u32] {
        &self.visited_history
    }

    pub fn current_entry(&self) -> Result<&SetlistEntry, SessionBridgeError> {
        self.setlist.entries.get(self.current_index).ok_or(
            SessionBridgeError::SetlistEntryIndexOutOfBounds {
                index: self.current_index,
                len: self.setlist.entries.len(),
            },
        )
    }

    pub fn current_snapshot(&self) -> Option<&PerformanceSnapshot> {
        let entry = self.setlist.entries.get(self.current_index)?;
        let sid = entry.snapshot_id?;
        self.setlist.snapshots.get(&sid)
    }

    pub fn next_entry(&mut self) -> Result<Option<SetlistTransitionAction>, SessionBridgeError> {
        let len = self.setlist.entries.len();
        if self.current_index.saturating_add(1) >= len {
            if let Some(curr) = self.setlist.entries.get(self.current_index) {
                self.completed_entry_ids.insert(curr.entry_id);
            }
            return Ok(None);
        }
        let prev_id = self.current_entry()?.entry_id;
        self.completed_entry_ids.insert(prev_id);
        let next_idx = self.current_index.saturating_add(1);
        let action = self.activate_index(next_idx)?;
        Ok(Some(action))
    }

    pub fn previous_entry(
        &mut self,
    ) -> Result<Option<SetlistTransitionAction>, SessionBridgeError> {
        if self.current_index == 0 {
            return Ok(None);
        }
        let prev_idx = self.current_index.saturating_sub(1);
        let action = self.activate_index(prev_idx)?;
        Ok(Some(action))
    }

    pub fn jump_to_index(
        &mut self,
        index: usize,
    ) -> Result<SetlistTransitionAction, SessionBridgeError> {
        let len = self.setlist.entries.len();
        if index >= len {
            return Err(SessionBridgeError::SetlistEntryIndexOutOfBounds { index, len });
        }
        if index != self.current_index
            && let Some(curr) = self.setlist.entries.get(self.current_index)
        {
            self.completed_entry_ids.insert(curr.entry_id);
        }
        self.activate_index(index)
    }

    pub fn jump_to_entry_id(
        &mut self,
        entry_id: u32,
    ) -> Result<SetlistTransitionAction, SessionBridgeError> {
        let idx = self
            .setlist
            .entries
            .iter()
            .position(|e| e.entry_id == entry_id)
            .ok_or(SessionBridgeError::SetlistEntryNotFound(entry_id))?;
        self.jump_to_index(idx)
    }

    pub fn queue_next_index(&mut self, index: usize) -> Result<(), SessionBridgeError> {
        let len = self.setlist.entries.len();
        if index >= len {
            return Err(SessionBridgeError::SetlistEntryIndexOutOfBounds { index, len });
        }
        self.queued_index = Some(index);
        Ok(())
    }

    pub fn commit_queued(&mut self) -> Result<Option<SetlistTransitionAction>, SessionBridgeError> {
        let Some(target) = self.queued_index.take() else {
            return Ok(None);
        };
        let action = self.jump_to_index(target)?;
        Ok(Some(action))
    }

    pub fn advance_scene_in_current_entry(&mut self) -> Result<Option<u16>, SessionBridgeError> {
        let entry = self.current_entry()?;
        if self.active_scene_index >= entry.end_scene_index {
            return Ok(None);
        }
        self.active_scene_index = self.active_scene_index.saturating_add(1);
        Ok(Some(self.active_scene_index))
    }

    pub fn progress(&self) -> Result<SetlistProgress, SessionBridgeError> {
        let entry = self.current_entry()?;
        let total_entries = self.setlist.entries.len();
        let entry_scene_total = entry.scene_count();
        let entry_scene_offset = self
            .active_scene_index
            .saturating_sub(entry.start_scene_index)
            .min(entry_scene_total.saturating_sub(1));

        let completed_count = self.completed_entry_ids.len() as u64;
        let total_u64 = (total_entries as u64).max(1);
        let completion_permille =
            ((completed_count.saturating_mul(1000)) / total_u64).min(1000) as u16;

        Ok(SetlistProgress {
            current_index: self.current_index,
            total_entries,
            completed_entry_ids: self.completed_entry_ids.clone(),
            active_scene_index: self.active_scene_index,
            entry_scene_offset,
            entry_scene_total,
            completion_permille,
        })
    }

    pub fn reset(&mut self) -> Result<(), SessionBridgeError> {
        let first = self
            .setlist
            .entries
            .first()
            .ok_or(SessionBridgeError::EmptySetlist)?;
        self.current_index = 0;
        self.active_scene_index = first.start_scene_index;
        self.queued_index = None;
        self.completed_entry_ids.clear();
        self.visited_history.clear();
        self.visited_history.push(first.entry_id);
        Ok(())
    }

    fn activate_index(
        &mut self,
        index: usize,
    ) -> Result<SetlistTransitionAction, SessionBridgeError> {
        let entry = self.setlist.entries.get(index).ok_or(
            SessionBridgeError::SetlistEntryIndexOutOfBounds {
                index,
                len: self.setlist.entries.len(),
            },
        )?;
        self.current_index = index;
        self.active_scene_index = entry.start_scene_index;
        self.queued_index = None;
        self.visited_history.push(entry.entry_id);
        Ok(SetlistTransitionAction {
            target_entry_id: entry.entry_id,
            target_scene_index: entry.start_scene_index,
            target_bpm_milli: entry.target_bpm_milli,
            target_time_signature: entry.target_time_signature,
            transition_policy: entry.transition_policy,
            linked_snapshot_id: entry.snapshot_id,
        })
    }
}
