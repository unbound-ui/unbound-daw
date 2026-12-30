use std::collections::{BTreeMap, BTreeSet};

use crate::content_pack::PackVersion;
use crate::pack_registry::types::{
    ConflictResolutionPolicy, DiskQuotaConfig, DiskQuotaStatus, InstalledPackRecord,
    MAX_ROLLBACK_VERSIONS, PACK_REGISTRY_SCHEMA_VERSION_V1, PackConflictItem, PackConflictKind,
    PackConflictReport, PackInstallOutcome, PackInstallRequest, PackRegistryError,
    PackRegistryIndexV1, PackVersionSnapshot,
};

#[must_use]
pub fn compute_fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}

impl PackRegistryIndexV1 {
    #[must_use]
    pub fn new(quota: DiskQuotaConfig, builtin_preset_ids: BTreeSet<String>) -> Self {
        let mut index = Self {
            schema_version: PACK_REGISTRY_SCHEMA_VERSION_V1,
            packs: BTreeMap::new(),
            builtin_preset_ids,
            quota,
            checksum_fnv1a: 0,
        };
        index.refresh_checksum();
        index
    }

    #[must_use]
    pub fn total_disk_bytes(&self) -> u64 {
        self.packs
            .values()
            .map(InstalledPackRecord::total_disk_bytes)
            .sum()
    }

    #[must_use]
    pub fn quota_status(&self) -> DiskQuotaStatus {
        let used_bytes = self.total_disk_bytes();
        DiskQuotaStatus {
            used_bytes,
            soft_warn_bytes: self.quota.soft_warn_bytes,
            hard_limit_bytes: self.quota.hard_limit_bytes,
            soft_exceeded: used_bytes >= self.quota.soft_warn_bytes,
            hard_exceeded: used_bytes > self.quota.hard_limit_bytes,
        }
    }

    #[must_use]
    pub fn active_preset_ids(&self) -> BTreeSet<String> {
        let mut ids = BTreeSet::new();
        for record in self.packs.values() {
            ids.extend(record.active.asset_ids.iter().cloned());
        }
        ids
    }

    #[must_use]
    pub fn scan_conflicts(&self, request: &PackInstallRequest) -> PackConflictReport {
        let mut conflicts = Vec::new();
        let current_used = self.total_disk_bytes();

        let evicted_bytes = self
            .packs
            .get(&request.pack_id)
            .and_then(|rec| {
                if rec.rollback_history.len() >= MAX_ROLLBACK_VERSIONS {
                    rec.rollback_history.first().map(|old| old.disk_bytes)
                } else {
                    None
                }
            })
            .unwrap_or(0);

        let projected_used_bytes = current_used
            .saturating_sub(evicted_bytes)
            .saturating_add(request.disk_bytes);

        let quota_overflow_bytes = projected_used_bytes.saturating_sub(self.quota.hard_limit_bytes);
        if quota_overflow_bytes > 0 {
            conflicts.push(PackConflictItem {
                kind: PackConflictKind::DiskQuotaExceeded,
                asset_id: None,
                detail: format!("quota overflow {quota_overflow_bytes} bytes"),
            });
        }

        if let Some(existing) = self.packs.get(&request.pack_id) {
            if existing.active.semver == request.semver {
                conflicts.push(PackConflictItem {
                    kind: PackConflictKind::DuplicateSameVersion,
                    asset_id: None,
                    detail: format!("same version {} already installed", request.semver),
                });
            } else if request.semver < existing.active.semver {
                conflicts.push(PackConflictItem {
                    kind: PackConflictKind::DowngradeAttempt,
                    asset_id: None,
                    detail: format!(
                        "downgrade from {} to {}",
                        existing.active.semver, request.semver
                    ),
                });
            }
        }

        let mut other_pack_assets = BTreeSet::new();
        for (pid, rec) in &self.packs {
            if pid != &request.pack_id {
                other_pack_assets.extend(rec.active.asset_ids.iter().cloned());
            }
        }

        for asset_id in &request.asset_ids {
            if self.builtin_preset_ids.contains(asset_id) {
                conflicts.push(PackConflictItem {
                    kind: PackConflictKind::BuiltinPresetProtected,
                    asset_id: Some(asset_id.clone()),
                    detail: format!("builtin preset '{asset_id}' is read-only"),
                });
            } else if other_pack_assets.contains(asset_id) {
                conflicts.push(PackConflictItem {
                    kind: PackConflictKind::InstalledPresetCollision,
                    asset_id: Some(asset_id.clone()),
                    detail: format!("preset '{asset_id}' collides with installed pack"),
                });
            }
        }

        PackConflictReport {
            conflicts,
            projected_used_bytes,
            quota_overflow_bytes,
        }
    }

    pub fn install_or_upgrade(
        &mut self,
        request: PackInstallRequest,
        policy: ConflictResolutionPolicy,
    ) -> Result<PackInstallOutcome, PackRegistryError> {
        let report = self.scan_conflicts(&request);
        if report.quota_overflow_bytes > 0 {
            return Err(PackRegistryError::DiskQuotaExceeded {
                overflow_bytes: report.quota_overflow_bytes,
                hard_limit_bytes: self.quota.hard_limit_bytes,
            });
        }

        for item in &report.conflicts {
            if item.kind == PackConflictKind::BuiltinPresetProtected
                && let Some(asset_id) = &item.asset_id
                && policy == ConflictResolutionPolicy::OverwriteExisting
            {
                return Err(PackRegistryError::BuiltinPresetProtected(asset_id.clone()));
            }
        }

        let mut other_pack_assets = BTreeSet::new();
        for (pid, rec) in &self.packs {
            if pid != &request.pack_id {
                other_pack_assets.extend(rec.active.asset_ids.iter().cloned());
            }
        }

        let mut resolved_asset_ids = BTreeSet::new();
        let mut skipped_asset_ids = BTreeSet::new();
        let mut renamed_assets = BTreeMap::new();

        for asset_id in &request.asset_ids {
            let is_builtin = self.builtin_preset_ids.contains(asset_id);
            let is_other_collision = other_pack_assets.contains(asset_id);
            if is_builtin || is_other_collision {
                match policy {
                    ConflictResolutionPolicy::SkipConflicting => {
                        skipped_asset_ids.insert(asset_id.clone());
                    }
                    ConflictResolutionPolicy::KeepRenamedCopy => {
                        let renamed = format!("{asset_id}@{}", request.pack_id);
                        renamed_assets.insert(asset_id.clone(), renamed.clone());
                        resolved_asset_ids.insert(renamed);
                    }
                    ConflictResolutionPolicy::OverwriteExisting => {
                        if is_builtin {
                            return Err(PackRegistryError::BuiltinPresetProtected(
                                asset_id.clone(),
                            ));
                        }
                        for (pid, rec) in &mut self.packs {
                            if pid != &request.pack_id {
                                rec.active.asset_ids.remove(asset_id);
                            }
                        }
                        resolved_asset_ids.insert(asset_id.clone());
                    }
                }
            } else {
                resolved_asset_ids.insert(asset_id.clone());
            }
        }

        let snapshot = PackVersionSnapshot {
            semver: request.semver,
            manifest_sha256: request.manifest_sha256,
            installed_at_unix_ms: request.installed_at_unix_ms,
            disk_bytes: request.disk_bytes,
            asset_ids: resolved_asset_ids.clone(),
            rollback_dir_rel: format!(".rollback/{}/{}", request.pack_id, request.semver),
        };

        if let Some(existing) = self.packs.get_mut(&request.pack_id) {
            let prev = std::mem::replace(&mut existing.active, snapshot);
            existing.display_name_zh = request.display_name_zh;
            existing.publisher_zh = request.publisher_zh;
            existing.rollback_history.push(prev);
            while existing.rollback_history.len() > MAX_ROLLBACK_VERSIONS {
                existing.rollback_history.remove(0);
            }
        } else {
            self.packs.insert(
                request.pack_id.clone(),
                InstalledPackRecord {
                    pack_id: request.pack_id.clone(),
                    display_name_zh: request.display_name_zh,
                    publisher_zh: request.publisher_zh,
                    active: snapshot,
                    rollback_history: Vec::new(),
                },
            );
        }

        self.refresh_checksum();
        Ok(PackInstallOutcome {
            pack_id: request.pack_id,
            active_version: request.semver,
            resolved_asset_ids,
            skipped_asset_ids,
            renamed_assets,
            quota_status: self.quota_status(),
        })
    }

    pub fn rollback_to_previous(
        &mut self,
        pack_id: &str,
    ) -> Result<PackVersion, PackRegistryError> {
        let record = self
            .packs
            .get_mut(pack_id)
            .ok_or_else(|| PackRegistryError::PackNotInstalled(pack_id.to_string()))?;
        let previous = record
            .rollback_history
            .pop()
            .ok_or_else(|| PackRegistryError::NoRollbackAvailable(pack_id.to_string()))?;
        let restored_version = previous.semver;
        record.active = previous;
        self.refresh_checksum();
        Ok(restored_version)
    }

    pub fn rollback_to_version(
        &mut self,
        pack_id: &str,
        target_version: PackVersion,
    ) -> Result<PackVersion, PackRegistryError> {
        let record = self
            .packs
            .get_mut(pack_id)
            .ok_or_else(|| PackRegistryError::PackNotInstalled(pack_id.to_string()))?;
        let idx = record
            .rollback_history
            .iter()
            .position(|snap| snap.semver == target_version)
            .ok_or_else(|| PackRegistryError::RollbackVersionNotFound {
                pack_id: pack_id.to_string(),
                version: target_version,
            })?;
        let chosen = record.rollback_history.remove(idx);
        record.active = chosen;
        self.refresh_checksum();
        Ok(target_version)
    }

    pub fn uninstall(&mut self, pack_id: &str) -> Result<u64, PackRegistryError> {
        let removed = self
            .packs
            .remove(pack_id)
            .ok_or_else(|| PackRegistryError::PackNotInstalled(pack_id.to_string()))?;
        let freed = removed.total_disk_bytes();
        self.refresh_checksum();
        Ok(freed)
    }

    #[must_use]
    pub fn compute_current_checksum(&self) -> u64 {
        let mut clone = self.clone();
        clone.checksum_fnv1a = 0;
        let bytes = serde_json::to_vec(&clone).unwrap_or_default();
        compute_fnv1a_64(&bytes)
    }

    pub fn refresh_checksum(&mut self) {
        self.checksum_fnv1a = self.compute_current_checksum();
    }

    pub fn to_verified_json(&mut self) -> Result<String, PackRegistryError> {
        self.refresh_checksum();
        Ok(serde_json::to_string_pretty(self)?)
    }

    pub fn from_verified_json(raw: &str) -> Result<Self, PackRegistryError> {
        let parsed: Self = serde_json::from_str(raw)?;
        if parsed.schema_version != PACK_REGISTRY_SCHEMA_VERSION_V1 {
            return Err(PackRegistryError::UnsupportedSchemaVersion(
                parsed.schema_version,
            ));
        }
        let expected = parsed.checksum_fnv1a;
        let actual = parsed.compute_current_checksum();
        if expected != actual {
            return Err(PackRegistryError::ChecksumMismatch { expected, actual });
        }
        Ok(parsed)
    }
}
