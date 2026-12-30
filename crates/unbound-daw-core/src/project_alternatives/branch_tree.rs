use std::collections::{BTreeMap, BTreeSet};

use crate::bundle::sha256_hex;
use crate::model::Project;
use crate::project_alternatives::error::ProjectAlternativesError;
use crate::project_alternatives::snapshot_store::{
    store_project_blobs, verify_and_reconstruct_project,
};
use crate::project_alternatives::types::{
    AlternativeBranch, AlternativeId, AlternativeKind, MAX_ALTERNATIVE_BRANCHES,
    MAX_SNAPSHOTS_PER_BRANCH, PROJECT_ALTERNATIVES_SCHEMA_VERSION, ProjectAlternativesDocument,
    ProjectSnapshotNode, SnapshotId,
};

impl ProjectAlternativesDocument {
    pub fn initialize_from_project(
        project: &Project,
        initial_branch_name_zh: String,
    ) -> Result<Self, ProjectAlternativesError> {
        let trimmed = initial_branch_name_zh.trim();
        if trimmed.is_empty() {
            return Err(ProjectAlternativesError::EmptyLabel);
        }
        let branch_id = AlternativeId(1);
        let mut doc = Self {
            schema_version: PROJECT_ALTERNATIVES_SCHEMA_VERSION,
            active_branch_id: branch_id,
            active_snapshot_id: None,
            branches: BTreeMap::new(),
            snapshots: BTreeMap::new(),
            track_blobs: BTreeMap::new(),
            header_blobs: BTreeMap::new(),
            bus_blobs: BTreeMap::new(),
            tempo_blobs: BTreeMap::new(),
            next_id_seq: 2,
        };
        doc.branches.insert(
            branch_id,
            AlternativeBranch {
                id: branch_id,
                name_zh: trimmed.to_string(),
                kind: AlternativeKind::Arrangement,
                base_snapshot_id: None,
                head_snapshot_id: None,
                description_zh: "主工程基线方案".to_string(),
                archived: false,
            },
        );
        let mut tags = BTreeSet::new();
        tags.insert("基线".to_string());
        let _ = doc.create_snapshot(
            project,
            "初始快照".to_string(),
            "初始化多版本方案基线".to_string(),
            tags,
        )?;
        Ok(doc)
    }

    pub fn create_snapshot(
        &mut self,
        project: &Project,
        label_zh: String,
        notes_zh: String,
        tags: BTreeSet<String>,
    ) -> Result<SnapshotId, ProjectAlternativesError> {
        let trimmed = label_zh.trim();
        if trimmed.is_empty() {
            return Err(ProjectAlternativesError::EmptyLabel);
        }
        let active_branch = self.active_branch_id;
        if !self.branches.contains_key(&active_branch) {
            return Err(ProjectAlternativesError::UnknownBranch(active_branch));
        }
        let branch_count = self
            .snapshots
            .values()
            .filter(|s| s.branch_id == active_branch)
            .count();
        if branch_count >= MAX_SNAPSHOTS_PER_BRANCH {
            return Err(ProjectAlternativesError::MaxSnapshotsExceeded(
                MAX_SNAPSHOTS_PER_BRANCH,
            ));
        }

        let (header_sha256, track_hashes, bus_hashes, tempo_map_sha256) =
            store_project_blobs(self, project)?;
        let snapshot_id = self.allocate_snapshot_id();
        let parent_id = self
            .branches
            .get(&active_branch)
            .and_then(|b| b.head_snapshot_id);
        let created_seq = snapshot_id.0;

        let node = ProjectSnapshotNode {
            id: snapshot_id,
            parent_id,
            branch_id: active_branch,
            label_zh: trimmed.to_string(),
            notes_zh,
            tags,
            created_seq,
            header_sha256,
            track_hashes,
            bus_hashes,
            tempo_map_sha256,
        };
        self.snapshots.insert(snapshot_id, node);
        if let Some(branch) = self.branches.get_mut(&active_branch) {
            if branch.base_snapshot_id.is_none() {
                branch.base_snapshot_id = Some(snapshot_id);
            }
            branch.head_snapshot_id = Some(snapshot_id);
        }
        self.active_snapshot_id = Some(snapshot_id);
        Ok(snapshot_id)
    }

    pub fn create_branch_from_snapshot(
        &mut self,
        name_zh: String,
        kind: AlternativeKind,
        base_snapshot: SnapshotId,
        description_zh: String,
    ) -> Result<AlternativeId, ProjectAlternativesError> {
        let trimmed = name_zh.trim();
        if trimmed.is_empty() {
            return Err(ProjectAlternativesError::EmptyLabel);
        }
        if self.branches.len() >= MAX_ALTERNATIVE_BRANCHES {
            return Err(ProjectAlternativesError::MaxBranchesExceeded(
                MAX_ALTERNATIVE_BRANCHES,
            ));
        }
        if !self.snapshots.contains_key(&base_snapshot) {
            return Err(ProjectAlternativesError::UnknownSnapshot(base_snapshot));
        }
        let branch_id = self.allocate_branch_id();
        self.branches.insert(
            branch_id,
            AlternativeBranch {
                id: branch_id,
                name_zh: trimmed.to_string(),
                kind,
                base_snapshot_id: Some(base_snapshot),
                head_snapshot_id: Some(base_snapshot),
                description_zh,
                archived: false,
            },
        );
        Ok(branch_id)
    }

    pub fn switch_branch(
        &mut self,
        current_project: &mut Project,
        target_branch: AlternativeId,
    ) -> Result<SnapshotId, ProjectAlternativesError> {
        let target_head = self
            .branches
            .get(&target_branch)
            .ok_or(ProjectAlternativesError::UnknownBranch(target_branch))?
            .head_snapshot_id
            .ok_or(ProjectAlternativesError::EmptyBranch(target_branch))?;

        let reconstructed = self.reconstruct_project(target_head)?;

        let mut guard_tags = BTreeSet::new();
        guard_tags.insert("自动保护点".to_string());
        let _ = self.create_snapshot(
            current_project,
            "切换前自动保护点".to_string(),
            "切换版本分支前自动保存".to_string(),
            guard_tags,
        )?;

        *current_project = reconstructed;
        self.active_branch_id = target_branch;
        self.active_snapshot_id = Some(target_head);
        Ok(target_head)
    }

    pub fn rollback_to_snapshot(
        &mut self,
        current_project: &mut Project,
        target_snapshot: SnapshotId,
    ) -> Result<SnapshotId, ProjectAlternativesError> {
        let target_branch = self
            .snapshots
            .get(&target_snapshot)
            .ok_or(ProjectAlternativesError::UnknownSnapshot(target_snapshot))?
            .branch_id;

        let reconstructed = self.reconstruct_project(target_snapshot)?;

        let mut guard_tags = BTreeSet::new();
        guard_tags.insert("回滚保护点".to_string());
        let _ = self.create_snapshot(
            current_project,
            "回滚前自动保护点".to_string(),
            "原子回滚前自动保存".to_string(),
            guard_tags,
        )?;

        *current_project = reconstructed;
        self.active_branch_id = target_branch;
        self.active_snapshot_id = Some(target_snapshot);
        if let Some(branch) = self.branches.get_mut(&target_branch) {
            branch.head_snapshot_id = Some(target_snapshot);
        }
        Ok(target_snapshot)
    }

    pub fn reconstruct_project(
        &self,
        snapshot_id: SnapshotId,
    ) -> Result<Project, ProjectAlternativesError> {
        let node = self
            .snapshots
            .get(&snapshot_id)
            .ok_or(ProjectAlternativesError::UnknownSnapshot(snapshot_id))?;
        verify_and_reconstruct_project(self, node)
    }

    pub fn find_common_ancestor(&self, a: SnapshotId, b: SnapshotId) -> Option<SnapshotId> {
        if !self.snapshots.contains_key(&a) || !self.snapshots.contains_key(&b) {
            return None;
        }
        let mut ancestors_a = BTreeSet::new();
        let mut cursor = Some(a);
        while let Some(id) = cursor {
            if !ancestors_a.insert(id) {
                break;
            }
            cursor = self.snapshots.get(&id).and_then(|n| n.parent_id);
        }
        let mut cursor_b = Some(b);
        let mut visited_b = BTreeSet::new();
        while let Some(id) = cursor_b {
            if ancestors_a.contains(&id) {
                return Some(id);
            }
            if !visited_b.insert(id) {
                break;
            }
            cursor_b = self.snapshots.get(&id).and_then(|n| n.parent_id);
        }
        None
    }

    pub fn gc_unreferenced_blobs(&mut self) -> usize {
        let mut used_headers = BTreeSet::new();
        let mut used_tracks = BTreeSet::new();
        let mut used_buses = BTreeSet::new();
        let mut used_tempos = BTreeSet::new();

        for node in self.snapshots.values() {
            used_headers.insert(node.header_sha256.clone());
            used_tempos.insert(node.tempo_map_sha256.clone());
            for hash in node.track_hashes.values() {
                used_tracks.insert(hash.clone());
            }
            for hash in node.bus_hashes.values() {
                used_buses.insert(hash.clone());
            }
        }

        let before = self.header_blobs.len()
            + self.track_blobs.len()
            + self.bus_blobs.len()
            + self.tempo_blobs.len();

        self.header_blobs.retain(|k, _| used_headers.contains(k));
        self.track_blobs.retain(|k, _| used_tracks.contains(k));
        self.bus_blobs.retain(|k, _| used_buses.contains(k));
        self.tempo_blobs.retain(|k, _| used_tempos.contains(k));

        let after = self.header_blobs.len()
            + self.track_blobs.len()
            + self.bus_blobs.len()
            + self.tempo_blobs.len();

        before.saturating_sub(after)
    }

    pub fn validate_integrity(&self) -> Result<(), ProjectAlternativesError> {
        if self.schema_version != PROJECT_ALTERNATIVES_SCHEMA_VERSION {
            return Err(ProjectAlternativesError::UnsupportedSchemaVersion(
                self.schema_version,
            ));
        }
        if !self.branches.contains_key(&self.active_branch_id) {
            return Err(ProjectAlternativesError::UnknownBranch(
                self.active_branch_id,
            ));
        }
        if let Some(active_snap) = self.active_snapshot_id
            && !self.snapshots.contains_key(&active_snap)
        {
            return Err(ProjectAlternativesError::UnknownSnapshot(active_snap));
        }

        for (&branch_id, branch) in &self.branches {
            if branch.id != branch_id {
                return Err(ProjectAlternativesError::UnknownBranch(branch.id));
            }
            if let Some(base_id) = branch.base_snapshot_id
                && !self.snapshots.contains_key(&base_id)
            {
                return Err(ProjectAlternativesError::UnknownSnapshot(base_id));
            }
            if let Some(head_id) = branch.head_snapshot_id
                && !self.snapshots.contains_key(&head_id)
            {
                return Err(ProjectAlternativesError::UnknownSnapshot(head_id));
            }
        }

        for (&snap_id, node) in &self.snapshots {
            if node.id != snap_id {
                return Err(ProjectAlternativesError::UnknownSnapshot(node.id));
            }
            if !self.branches.contains_key(&node.branch_id) {
                return Err(ProjectAlternativesError::UnknownBranch(node.branch_id));
            }
            let mut seen = BTreeSet::new();
            let mut cur = Some(snap_id);
            while let Some(id) = cur {
                if !seen.insert(id) {
                    return Err(ProjectAlternativesError::CircularReference(id));
                }
                let parent = self
                    .snapshots
                    .get(&id)
                    .ok_or(ProjectAlternativesError::UnknownSnapshot(id))?
                    .parent_id;
                if let Some(pid) = parent
                    && !self.snapshots.contains_key(&pid)
                {
                    return Err(ProjectAlternativesError::UnknownSnapshot(pid));
                }
                cur = parent;
            }

            let header_json = self
                .header_blobs
                .get(&node.header_sha256)
                .ok_or_else(|| ProjectAlternativesError::MissingBlob(node.header_sha256.clone()))?;
            if sha256_hex(header_json.as_bytes()) != node.header_sha256 {
                return Err(ProjectAlternativesError::IntegrityMismatch(
                    node.header_sha256.clone(),
                ));
            }

            let tempo_json = self
                .tempo_blobs
                .get(&node.tempo_map_sha256)
                .ok_or_else(|| {
                    ProjectAlternativesError::MissingBlob(node.tempo_map_sha256.clone())
                })?;
            if sha256_hex(tempo_json.as_bytes()) != node.tempo_map_sha256 {
                return Err(ProjectAlternativesError::IntegrityMismatch(
                    node.tempo_map_sha256.clone(),
                ));
            }

            for hash in node.track_hashes.values() {
                let blob = self
                    .track_blobs
                    .get(hash)
                    .ok_or_else(|| ProjectAlternativesError::MissingBlob(hash.clone()))?;
                if blob.content_sha256 != *hash
                    || sha256_hex(blob.canonical_json.as_bytes()) != *hash
                {
                    return Err(ProjectAlternativesError::IntegrityMismatch(hash.clone()));
                }
            }

            for hash in node.bus_hashes.values() {
                let bus_json = self
                    .bus_blobs
                    .get(hash)
                    .ok_or_else(|| ProjectAlternativesError::MissingBlob(hash.clone()))?;
                if sha256_hex(bus_json.as_bytes()) != *hash {
                    return Err(ProjectAlternativesError::IntegrityMismatch(hash.clone()));
                }
            }
        }

        Ok(())
    }

    fn allocate_branch_id(&mut self) -> AlternativeId {
        let id = AlternativeId(self.next_id_seq.max(1));
        self.next_id_seq = id.0.saturating_add(1);
        id
    }

    fn allocate_snapshot_id(&mut self) -> SnapshotId {
        let id = SnapshotId(self.next_id_seq.max(1));
        self.next_id_seq = id.0.saturating_add(1);
        id
    }
}
