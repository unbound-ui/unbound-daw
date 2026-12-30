use super::diff::{compute_version_diff, item_intersects_window};
use super::error::PlaylistVersionError;
use super::types::{
    MAX_ITEMS_PER_VERSION, MAX_VERSIONS_PER_TRACK, PlaylistTrackId, PlaylistVersionId,
    PlaylistVersionSnapshot, PlaylistVersionStore, PromotePlan, TrackPlaylistBank,
    VersionClipPlacement, VersionDiffReport,
};
use std::collections::{BTreeMap, BTreeSet};

impl Default for PlaylistVersionStore {
    fn default() -> Self {
        Self::new()
    }
}

impl PlaylistVersionStore {
    pub fn new() -> Self {
        Self {
            banks: BTreeMap::new(),
            next_version_seq: 1,
        }
    }

    fn allocate_version_id(&mut self) -> PlaylistVersionId {
        let current = self.next_version_seq.max(1);
        self.next_version_seq = current.saturating_add(1);
        PlaylistVersionId(current)
    }

    pub fn register_track(
        &mut self,
        track_id: PlaylistTrackId,
        initial_name: &str,
    ) -> Result<PlaylistVersionId, PlaylistVersionError> {
        let version_id = self.allocate_version_id();
        let snapshot = PlaylistVersionSnapshot {
            version_id,
            name: initial_name.to_owned(),
            parent_version: None,
            pinned: false,
            items: BTreeMap::new(),
        };
        let mut versions = BTreeMap::new();
        versions.insert(version_id, snapshot);
        let bank = TrackPlaylistBank {
            track_id,
            active_version: version_id,
            versions,
        };
        self.banks.insert(track_id, bank);
        Ok(version_id)
    }

    pub fn clone_version(
        &mut self,
        track_id: PlaylistTrackId,
        source: PlaylistVersionId,
        name: &str,
    ) -> Result<PlaylistVersionId, PlaylistVersionError> {
        let (version_count, cloned_items) = {
            let bank = self
                .banks
                .get(&track_id)
                .ok_or(PlaylistVersionError::TrackNotFound(track_id))?;
            let source_snap = bank
                .versions
                .get(&source)
                .ok_or(PlaylistVersionError::VersionNotFound(source))?;
            (bank.versions.len(), source_snap.items.clone())
        };

        if version_count >= MAX_VERSIONS_PER_TRACK {
            return Err(PlaylistVersionError::VersionLimitExceeded(
                version_count.saturating_add(1),
            ));
        }

        let new_id = self.allocate_version_id();
        let new_snapshot = PlaylistVersionSnapshot {
            version_id: new_id,
            name: name.to_owned(),
            parent_version: Some(source),
            pinned: false,
            items: cloned_items,
        };

        let bank = self
            .banks
            .get_mut(&track_id)
            .ok_or(PlaylistVersionError::TrackNotFound(track_id))?;
        bank.versions.insert(new_id, new_snapshot);
        Ok(new_id)
    }

    pub fn switch_active(
        &mut self,
        track_id: PlaylistTrackId,
        target: PlaylistVersionId,
    ) -> Result<(), PlaylistVersionError> {
        let bank = self
            .banks
            .get_mut(&track_id)
            .ok_or(PlaylistVersionError::TrackNotFound(track_id))?;
        if !bank.versions.contains_key(&target) {
            return Err(PlaylistVersionError::VersionNotFound(target));
        }
        bank.active_version = target;
        Ok(())
    }

    pub fn set_pinned(
        &mut self,
        track_id: PlaylistTrackId,
        version_id: PlaylistVersionId,
        pinned: bool,
    ) -> Result<(), PlaylistVersionError> {
        let bank = self
            .banks
            .get_mut(&track_id)
            .ok_or(PlaylistVersionError::TrackNotFound(track_id))?;
        let snapshot = bank
            .versions
            .get_mut(&version_id)
            .ok_or(PlaylistVersionError::VersionNotFound(version_id))?;
        snapshot.pinned = pinned;
        Ok(())
    }

    pub fn remove_version(
        &mut self,
        track_id: PlaylistTrackId,
        version_id: PlaylistVersionId,
    ) -> Result<(), PlaylistVersionError> {
        let bank = self
            .banks
            .get_mut(&track_id)
            .ok_or(PlaylistVersionError::TrackNotFound(track_id))?;
        if bank.active_version == version_id {
            return Err(PlaylistVersionError::CannotDeleteActiveVersion(version_id));
        }
        let snapshot = bank
            .versions
            .get(&version_id)
            .ok_or(PlaylistVersionError::VersionNotFound(version_id))?;
        if snapshot.pinned {
            return Err(PlaylistVersionError::CannotDeletePinnedVersion(version_id));
        }
        bank.versions.remove(&version_id);
        Ok(())
    }

    pub fn put_item(
        &mut self,
        track_id: PlaylistTrackId,
        version_id: PlaylistVersionId,
        item: VersionClipPlacement,
    ) -> Result<(), PlaylistVersionError> {
        let bank = self
            .banks
            .get_mut(&track_id)
            .ok_or(PlaylistVersionError::TrackNotFound(track_id))?;
        let snapshot = bank
            .versions
            .get_mut(&version_id)
            .ok_or(PlaylistVersionError::VersionNotFound(version_id))?;
        if !snapshot.items.contains_key(&item.item_id)
            && snapshot.items.len() >= MAX_ITEMS_PER_VERSION
        {
            return Err(PlaylistVersionError::ItemLimitExceeded(
                snapshot.items.len().saturating_add(1),
            ));
        }
        snapshot.items.insert(item.item_id, item);
        Ok(())
    }

    pub fn diff_versions(
        &self,
        track_id: PlaylistTrackId,
        base: PlaylistVersionId,
        target: PlaylistVersionId,
    ) -> Result<VersionDiffReport, PlaylistVersionError> {
        compute_version_diff(self, track_id, base, target)
    }

    pub fn plan_promote_window(
        &self,
        track_id: PlaylistTrackId,
        from: PlaylistVersionId,
        to: PlaylistVersionId,
        window_start: u64,
        window_len: u64,
    ) -> Result<PromotePlan, PlaylistVersionError> {
        if window_len == 0 || window_start.checked_add(window_len).is_none() {
            return Err(PlaylistVersionError::InvalidPromoteWindow {
                start: window_start,
                len: window_len,
            });
        }
        if from == to {
            return Err(PlaylistVersionError::SameVersion(from));
        }
        let bank = self
            .banks
            .get(&track_id)
            .ok_or(PlaylistVersionError::TrackNotFound(track_id))?;
        let from_snap = bank
            .versions
            .get(&from)
            .ok_or(PlaylistVersionError::VersionNotFound(from))?;
        let to_snap = bank
            .versions
            .get(&to)
            .ok_or(PlaylistVersionError::VersionNotFound(to))?;

        let mut replaced_items = BTreeSet::new();
        for (item_id, item) in &to_snap.items {
            if item_intersects_window(item, window_start, window_len) {
                replaced_items.insert(*item_id);
            }
        }

        let mut inserted_items = Vec::new();
        for item in from_snap.items.values() {
            if item_intersects_window(item, window_start, window_len) {
                inserted_items.push(item.clone());
            }
        }

        Ok(PromotePlan {
            track_id,
            from_version: from,
            to_version: to,
            window_start,
            window_len,
            replaced_items,
            inserted_items,
        })
    }

    pub fn apply_promote_plan(&mut self, plan: &PromotePlan) -> Result<(), PlaylistVersionError> {
        if plan.window_len == 0 || plan.window_start.checked_add(plan.window_len).is_none() {
            return Err(PlaylistVersionError::InvalidPromoteWindow {
                start: plan.window_start,
                len: plan.window_len,
            });
        }
        if plan.from_version == plan.to_version {
            return Err(PlaylistVersionError::SameVersion(plan.from_version));
        }
        let bank = self
            .banks
            .get_mut(&plan.track_id)
            .ok_or(PlaylistVersionError::TrackNotFound(plan.track_id))?;
        if !bank.versions.contains_key(&plan.from_version) {
            return Err(PlaylistVersionError::VersionNotFound(plan.from_version));
        }
        let to_snap = bank
            .versions
            .get_mut(&plan.to_version)
            .ok_or(PlaylistVersionError::VersionNotFound(plan.to_version))?;

        let mut projected_ids = BTreeSet::new();
        for item_id in to_snap.items.keys() {
            if !plan.replaced_items.contains(item_id) {
                projected_ids.insert(*item_id);
            }
        }
        for item in &plan.inserted_items {
            projected_ids.insert(item.item_id);
        }
        if projected_ids.len() > MAX_ITEMS_PER_VERSION {
            return Err(PlaylistVersionError::ItemLimitExceeded(projected_ids.len()));
        }

        for item_id in &plan.replaced_items {
            to_snap.items.remove(item_id);
        }
        for item in &plan.inserted_items {
            to_snap.items.insert(item.item_id, item.clone());
        }
        Ok(())
    }

    pub fn to_json_value(&self) -> Result<serde_json::Value, PlaylistVersionError> {
        serde_json::to_value(self).map_err(|err| PlaylistVersionError::Codec(err.to_string()))
    }

    pub fn from_json_value(value: &serde_json::Value) -> Result<Self, PlaylistVersionError> {
        serde_json::from_value(value.clone())
            .map_err(|err| PlaylistVersionError::Codec(err.to_string()))
    }
}
