use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::id::{PatchNodeId, TrackId};

use super::fingerprint::{fnv1a_64_bytes, fnv1a_64_update};
use super::persistence::TRACK_FREEZE_BUS_SCHEMA_VERSION;
use super::{FreezeDependencyFingerprint, FreezeOrchestratorError, FreezeScopeMode};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrackFreezeLedgerEntry {
    pub track_id: TrackId,
    pub scope: FreezeScopeMode,
    pub bypassed_node_ids: Vec<PatchNodeId>,
    pub fingerprint: FreezeDependencyFingerprint,
    pub asset_sha256_hex: String,
    pub control_room_bypass_verified: bool,
    pub entry_fnv1a: u64,
}

impl TrackFreezeLedgerEntry {
    #[must_use]
    pub fn new(
        track_id: TrackId,
        scope: FreezeScopeMode,
        mut bypassed_node_ids: Vec<PatchNodeId>,
        fingerprint: FreezeDependencyFingerprint,
        asset_sha256_hex: String,
        control_room_bypass_verified: bool,
    ) -> Self {
        bypassed_node_ids.sort_unstable();
        bypassed_node_ids.dedup();
        let mut entry = Self {
            track_id,
            scope,
            bypassed_node_ids,
            fingerprint,
            asset_sha256_hex,
            control_room_bypass_verified,
            entry_fnv1a: 0,
        };
        entry.entry_fnv1a = entry.compute_checksum();
        entry
    }

    #[must_use]
    pub fn compute_checksum(&self) -> u64 {
        let mut hash = fnv1a_64_bytes(b"freeze_ledger_entry_v1");
        hash = fnv1a_64_update(hash, &self.track_id.get().to_le_bytes());
        match self.scope {
            FreezeScopeMode::FullTrackPreFader => {
                hash = fnv1a_64_update(hash, &[0]);
            }
            FreezeScopeMode::UpToInsertSlot { last_frozen_slot } => {
                hash = fnv1a_64_update(hash, &[1]);
                hash = fnv1a_64_update(hash, &last_frozen_slot.to_le_bytes());
            }
            FreezeScopeMode::InstrumentOnly => {
                hash = fnv1a_64_update(hash, &[2]);
            }
        }
        for node_id in &self.bypassed_node_ids {
            hash = fnv1a_64_update(hash, &node_id.get().to_le_bytes());
        }
        hash = fnv1a_64_update(hash, &self.fingerprint.combined_fnv1a.to_le_bytes());
        hash = fnv1a_64_update(hash, self.asset_sha256_hex.as_bytes());
        hash = fnv1a_64_update(hash, &[u8::from(self.control_room_bypass_verified)]);
        hash
    }

    pub fn verify_integrity(&self) -> Result<(), FreezeOrchestratorError> {
        let actual = self.compute_checksum();
        if actual != self.entry_fnv1a {
            return Err(FreezeOrchestratorError::LedgerCorrupted {
                track_id: self.track_id,
                expected: self.entry_fnv1a,
                actual,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrackFreezeLedger {
    pub schema_version: u32,
    pub entries: BTreeMap<TrackId, TrackFreezeLedgerEntry>,
    pub ledger_fnv1a: u64,
}

impl Default for TrackFreezeLedger {
    fn default() -> Self {
        let mut ledger = Self {
            schema_version: TRACK_FREEZE_BUS_SCHEMA_VERSION,
            entries: BTreeMap::new(),
            ledger_fnv1a: 0,
        };
        ledger.recompute_checksum();
        ledger
    }
}

impl TrackFreezeLedger {
    #[must_use]
    pub fn compute_checksum(&self) -> u64 {
        let mut hash = fnv1a_64_bytes(b"freeze_ledger_v1");
        hash = fnv1a_64_update(hash, &self.schema_version.to_le_bytes());
        for (track_id, entry) in &self.entries {
            hash = fnv1a_64_update(hash, &track_id.get().to_le_bytes());
            hash = fnv1a_64_update(hash, &entry.entry_fnv1a.to_le_bytes());
        }
        hash
    }

    pub fn recompute_checksum(&mut self) {
        self.ledger_fnv1a = self.compute_checksum();
    }

    pub fn upsert_entry(&mut self, entry: TrackFreezeLedgerEntry) {
        self.entries.insert(entry.track_id, entry);
        self.recompute_checksum();
    }

    pub fn remove_entry(&mut self, track_id: TrackId) -> Option<TrackFreezeLedgerEntry> {
        let removed = self.entries.remove(&track_id);
        self.recompute_checksum();
        removed
    }

    #[must_use]
    pub fn get(&self, track_id: TrackId) -> Option<&TrackFreezeLedgerEntry> {
        self.entries.get(&track_id)
    }

    #[must_use]
    pub fn is_checksum_valid(&self) -> bool {
        self.schema_version == TRACK_FREEZE_BUS_SCHEMA_VERSION
            && self.ledger_fnv1a == self.compute_checksum()
            && self
                .entries
                .values()
                .all(|entry| entry.verify_integrity().is_ok())
    }
}
