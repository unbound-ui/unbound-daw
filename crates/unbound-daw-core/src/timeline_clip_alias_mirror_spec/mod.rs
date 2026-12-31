use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MIN_GAIN_DB_MILLI: i32 = -60_000;
const MAX_GAIN_DB_MILLI: i32 = 24_000;
const MIN_TRANSPOSE_SEMITONES: i8 = -48;
const MAX_TRANSPOSE_SEMITONES: i8 = 48;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ClipId(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TrackId(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AliasGroupId(pub u64);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MirrorRevision(pub u64);

impl MirrorRevision {
    pub fn next(self) -> Self {
        Self(self.0.saturating_add(1))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AliasRole {
    Primary,
    Mirror,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AliasSyncMask {
    pub mirror_title: bool,
    pub mirror_duration: bool,
    pub mirror_gain: bool,
    pub mirror_transpose: bool,
    pub mirror_mute: bool,
}

impl AliasSyncMask {
    pub fn all() -> Self {
        Self {
            mirror_title: true,
            mirror_duration: true,
            mirror_gain: true,
            mirror_transpose: true,
            mirror_mute: true,
        }
    }

    pub fn timing_and_title() -> Self {
        Self {
            mirror_title: true,
            mirror_duration: true,
            mirror_gain: false,
            mirror_transpose: false,
            mirror_mute: false,
        }
    }

    pub fn has_any_enabled(self) -> bool {
        self.mirror_title
            || self.mirror_duration
            || self.mirror_gain
            || self.mirror_transpose
            || self.mirror_mute
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClipContent {
    pub title: String,
    pub duration_ticks: u64,
    pub gain_db_milli: i32,
    pub transpose_semitones: i8,
    pub muted: bool,
    pub checksum: u64,
}

impl ClipContent {
    pub fn new(
        title: String,
        duration_ticks: u64,
        gain_db_milli: i32,
        transpose_semitones: i8,
        muted: bool,
    ) -> Result<Self, AliasMirrorError> {
        let content = Self {
            title,
            duration_ticks,
            gain_db_milli,
            transpose_semitones,
            muted,
            checksum: 0,
        };
        let computed = compute_content_checksum(&content);
        let finalized = Self {
            checksum: computed,
            ..content
        };
        finalized.validate()?;
        Ok(finalized)
    }

    pub fn validate(&self) -> Result<(), AliasMirrorError> {
        if self.title.trim().is_empty() {
            return Err(AliasMirrorError::EmptyTitle);
        }
        if self.duration_ticks == 0 {
            return Err(AliasMirrorError::InvalidDuration);
        }
        if !(MIN_GAIN_DB_MILLI..=MAX_GAIN_DB_MILLI).contains(&self.gain_db_milli) {
            return Err(AliasMirrorError::GainOutOfRange(self.gain_db_milli));
        }
        if !(MIN_TRANSPOSE_SEMITONES..=MAX_TRANSPOSE_SEMITONES).contains(&self.transpose_semitones)
        {
            return Err(AliasMirrorError::TransposeOutOfRange(
                self.transpose_semitones,
            ));
        }
        let expected = compute_content_checksum(self);
        if self.checksum != expected {
            return Err(AliasMirrorError::ChecksumMismatch {
                expected,
                actual: self.checksum,
            });
        }
        Ok(())
    }

    pub fn apply_masked(&self, incoming: &Self, mask: AliasSyncMask) -> Self {
        let next = Self {
            title: if mask.mirror_title {
                incoming.title.clone()
            } else {
                self.title.clone()
            },
            duration_ticks: if mask.mirror_duration {
                incoming.duration_ticks
            } else {
                self.duration_ticks
            },
            gain_db_milli: if mask.mirror_gain {
                incoming.gain_db_milli
            } else {
                self.gain_db_milli
            },
            transpose_semitones: if mask.mirror_transpose {
                incoming.transpose_semitones
            } else {
                self.transpose_semitones
            },
            muted: if mask.mirror_mute {
                incoming.muted
            } else {
                self.muted
            },
            checksum: 0,
        };
        let checksum = compute_content_checksum(&next);
        Self { checksum, ..next }
    }
}

fn fnv1a_update(mut hash: u64, bytes: &[u8]) -> u64 {
    for &byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

fn compute_content_checksum(content: &ClipContent) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    let title_bytes = content.title.as_bytes();
    hash = fnv1a_update(hash, &(title_bytes.len() as u64).to_le_bytes());
    hash = fnv1a_update(hash, title_bytes);
    hash = fnv1a_update(hash, &content.duration_ticks.to_le_bytes());
    hash = fnv1a_update(hash, &content.gain_db_milli.to_le_bytes());
    hash = fnv1a_update(hash, &[content.transpose_semitones as u8]);
    hash = fnv1a_update(hash, &[u8::from(content.muted)]);
    hash
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClipPlacement {
    pub clip_id: ClipId,
    pub track_id: TrackId,
    pub start_tick: u64,
    pub locked: bool,
    pub role: AliasRole,
    pub local_gain_offset_db_milli: i32,
    pub local_transpose_offset: i8,
    pub content: ClipContent,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AliasGroup {
    pub group_id: AliasGroupId,
    pub primary_clip_id: ClipId,
    pub revision: MirrorRevision,
    pub sync_mask: AliasSyncMask,
    pub member_ids: BTreeSet<ClipId>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MirrorUpdateRequest {
    pub group_id: AliasGroupId,
    pub source_clip_id: ClipId,
    pub expected_revision: MirrorRevision,
    pub new_content: ClipContent,
    pub allow_mirror_write: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MirrorSyncOutcome {
    pub group_id: AliasGroupId,
    pub new_revision: MirrorRevision,
    pub updated_clips: Vec<ClipId>,
    pub skipped_locked_clips: Vec<ClipId>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AliasMirrorError {
    EmptyTitle,
    InvalidDuration,
    GainOutOfRange(i32),
    TransposeOutOfRange(i8),
    ClipNotFound(ClipId),
    ClipAlreadyExists(ClipId),
    GroupNotFound(AliasGroupId),
    GroupAlreadyExists(AliasGroupId),
    ClipAlreadyInGroup(ClipId),
    ClipNotInGroup {
        clip_id: ClipId,
        group_id: AliasGroupId,
    },
    SourceClipLocked(ClipId),
    MirrorWriteDisabled(ClipId),
    RevisionConflict {
        group_id: AliasGroupId,
        expected: MirrorRevision,
        actual: MirrorRevision,
    },
    NoSyncFieldsEnabled,
    CannotDetachPrimary(ClipId),
    ChecksumMismatch {
        expected: u64,
        actual: u64,
    },
    TickOverflow,
}

impl fmt::Display for AliasMirrorError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyTitle => write!(f, "片段标题不能为空"),
            Self::InvalidDuration => write!(f, "片段时长必须大于零"),
            Self::GainOutOfRange(value) => {
                write!(f, "增益超出允许范围（-60000 至 +24000 毫分贝）：{value}")
            }
            Self::TransposeOutOfRange(value) => {
                write!(f, "移调超出允许范围（-48 至 +48 半音）：{value}")
            }
            Self::ClipNotFound(id) => write!(f, "未找到指定片段编号：{}", id.0),
            Self::ClipAlreadyExists(id) => write!(f, "片段编号已存在：{}", id.0),
            Self::GroupNotFound(id) => write!(f, "未找到指定别名分组编号：{}", id.0),
            Self::GroupAlreadyExists(id) => write!(f, "别名分组编号已存在：{}", id.0),
            Self::ClipAlreadyInGroup(id) => write!(f, "片段已属于其他别名分组：{}", id.0),
            Self::ClipNotInGroup { clip_id, group_id } => {
                write!(f, "片段 {} 不属于别名分组 {}", clip_id.0, group_id.0)
            }
            Self::SourceClipLocked(id) => {
                write!(f, "源片段已锁定，无法发起镜像更新：{}", id.0)
            }
            Self::MirrorWriteDisabled(id) => {
                write!(f, "当前禁止通过镜像片段反向写入：{}", id.0)
            }
            Self::RevisionConflict {
                group_id,
                expected,
                actual,
            } => write!(
                f,
                "别名分组 {} 修订号冲突：期望 {}，实际 {}",
                group_id.0, expected.0, actual.0
            ),
            Self::NoSyncFieldsEnabled => write!(f, "至少需要启用一项镜像同步属性"),
            Self::CannotDetachPrimary(id) => {
                write!(f, "不能直接分离主片段 {}，请先转移主角色或解散分组", id.0)
            }
            Self::ChecksumMismatch { expected, actual } => {
                write!(f, "片段内容校验和不匹配：期望 {expected}，实际 {actual}")
            }
            Self::TickOverflow => write!(f, "片段时间位置发生正向溢出"),
        }
    }
}

impl Error for AliasMirrorError {}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AliasMirrorLedger {
    clips: BTreeMap<ClipId, ClipPlacement>,
    groups: BTreeMap<AliasGroupId, AliasGroup>,
    clip_to_group: BTreeMap<ClipId, AliasGroupId>,
}

impl AliasMirrorLedger {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_clip(
        &mut self,
        clip_id: ClipId,
        track_id: TrackId,
        start_tick: u64,
        content: ClipContent,
    ) -> Result<(), AliasMirrorError> {
        if self.clips.contains_key(&clip_id) {
            return Err(AliasMirrorError::ClipAlreadyExists(clip_id));
        }
        content.validate()?;
        start_tick
            .checked_add(content.duration_ticks)
            .ok_or(AliasMirrorError::TickOverflow)?;
        let placement = ClipPlacement {
            clip_id,
            track_id,
            start_tick,
            locked: false,
            role: AliasRole::Primary,
            local_gain_offset_db_milli: 0,
            local_transpose_offset: 0,
            content,
        };
        self.clips.insert(clip_id, placement);
        Ok(())
    }

    pub fn create_group(
        &mut self,
        group_id: AliasGroupId,
        primary_clip_id: ClipId,
        sync_mask: AliasSyncMask,
    ) -> Result<MirrorRevision, AliasMirrorError> {
        if self.groups.contains_key(&group_id) {
            return Err(AliasMirrorError::GroupAlreadyExists(group_id));
        }
        if !sync_mask.has_any_enabled() {
            return Err(AliasMirrorError::NoSyncFieldsEnabled);
        }
        if !self.clips.contains_key(&primary_clip_id) {
            return Err(AliasMirrorError::ClipNotFound(primary_clip_id));
        }
        if self.clip_to_group.contains_key(&primary_clip_id) {
            return Err(AliasMirrorError::ClipAlreadyInGroup(primary_clip_id));
        }
        if let Some(primary) = self.clips.get_mut(&primary_clip_id) {
            primary.role = AliasRole::Primary;
        }
        let mut member_ids = BTreeSet::new();
        member_ids.insert(primary_clip_id);
        let revision = MirrorRevision(1);
        self.groups.insert(
            group_id,
            AliasGroup {
                group_id,
                primary_clip_id,
                revision,
                sync_mask,
                member_ids,
            },
        );
        self.clip_to_group.insert(primary_clip_id, group_id);
        Ok(revision)
    }

    pub fn attach_mirror(
        &mut self,
        group_id: AliasGroupId,
        clip_id: ClipId,
    ) -> Result<MirrorRevision, AliasMirrorError> {
        if !self.clips.contains_key(&clip_id) {
            return Err(AliasMirrorError::ClipNotFound(clip_id));
        }
        if self.clip_to_group.contains_key(&clip_id) {
            return Err(AliasMirrorError::ClipAlreadyInGroup(clip_id));
        }
        let (primary_content, sync_mask) = {
            let group = self
                .groups
                .get(&group_id)
                .ok_or(AliasMirrorError::GroupNotFound(group_id))?;
            let primary = self
                .clips
                .get(&group.primary_clip_id)
                .ok_or(AliasMirrorError::ClipNotFound(group.primary_clip_id))?;
            (primary.content.clone(), group.sync_mask)
        };
        let target_start = self
            .clips
            .get(&clip_id)
            .ok_or(AliasMirrorError::ClipNotFound(clip_id))?
            .start_tick;
        let synced_content = self
            .clips
            .get(&clip_id)
            .ok_or(AliasMirrorError::ClipNotFound(clip_id))?
            .content
            .apply_masked(&primary_content, sync_mask);
        target_start
            .checked_add(synced_content.duration_ticks)
            .ok_or(AliasMirrorError::TickOverflow)?;
        if let Some(target) = self.clips.get_mut(&clip_id) {
            target.role = AliasRole::Mirror;
            target.content = synced_content;
        }
        let group = self
            .groups
            .get_mut(&group_id)
            .ok_or(AliasMirrorError::GroupNotFound(group_id))?;
        group.member_ids.insert(clip_id);
        group.revision = group.revision.next();
        self.clip_to_group.insert(clip_id, group_id);
        Ok(group.revision)
    }

    pub fn detach_mirror(
        &mut self,
        group_id: AliasGroupId,
        clip_id: ClipId,
    ) -> Result<MirrorRevision, AliasMirrorError> {
        let group = self
            .groups
            .get_mut(&group_id)
            .ok_or(AliasMirrorError::GroupNotFound(group_id))?;
        if !group.member_ids.contains(&clip_id) {
            return Err(AliasMirrorError::ClipNotInGroup { clip_id, group_id });
        }
        if group.primary_clip_id == clip_id {
            return Err(AliasMirrorError::CannotDetachPrimary(clip_id));
        }
        group.member_ids.remove(&clip_id);
        group.revision = group.revision.next();
        let next_revision = group.revision;
        self.clip_to_group.remove(&clip_id);
        if let Some(clip) = self.clips.get_mut(&clip_id) {
            clip.role = AliasRole::Primary;
        }
        Ok(next_revision)
    }

    pub fn promote_primary(
        &mut self,
        group_id: AliasGroupId,
        new_primary_id: ClipId,
    ) -> Result<MirrorRevision, AliasMirrorError> {
        let old_primary_id = {
            let group = self
                .groups
                .get(&group_id)
                .ok_or(AliasMirrorError::GroupNotFound(group_id))?;
            if !group.member_ids.contains(&new_primary_id) {
                return Err(AliasMirrorError::ClipNotInGroup {
                    clip_id: new_primary_id,
                    group_id,
                });
            }
            group.primary_clip_id
        };
        if let Some(old_primary) = self.clips.get_mut(&old_primary_id) {
            old_primary.role = AliasRole::Mirror;
        }
        if let Some(new_primary) = self.clips.get_mut(&new_primary_id) {
            new_primary.role = AliasRole::Primary;
        }
        let group = self
            .groups
            .get_mut(&group_id)
            .ok_or(AliasMirrorError::GroupNotFound(group_id))?;
        group.primary_clip_id = new_primary_id;
        group.revision = group.revision.next();
        Ok(group.revision)
    }

    pub fn set_clip_locked(
        &mut self,
        clip_id: ClipId,
        locked: bool,
    ) -> Result<(), AliasMirrorError> {
        let clip = self
            .clips
            .get_mut(&clip_id)
            .ok_or(AliasMirrorError::ClipNotFound(clip_id))?;
        clip.locked = locked;
        Ok(())
    }

    pub fn set_local_offsets(
        &mut self,
        clip_id: ClipId,
        gain_offset_db_milli: i32,
        transpose_offset: i8,
    ) -> Result<(), AliasMirrorError> {
        let clip = self
            .clips
            .get_mut(&clip_id)
            .ok_or(AliasMirrorError::ClipNotFound(clip_id))?;
        clip.local_gain_offset_db_milli = gain_offset_db_milli;
        clip.local_transpose_offset = transpose_offset;
        Ok(())
    }

    pub fn apply_mirror_update(
        &mut self,
        request: MirrorUpdateRequest,
    ) -> Result<MirrorSyncOutcome, AliasMirrorError> {
        request.new_content.validate()?;
        let (member_ids, sync_mask, primary_clip_id, current_revision) = {
            let group = self
                .groups
                .get(&request.group_id)
                .ok_or(AliasMirrorError::GroupNotFound(request.group_id))?;
            if !group.member_ids.contains(&request.source_clip_id) {
                return Err(AliasMirrorError::ClipNotInGroup {
                    clip_id: request.source_clip_id,
                    group_id: request.group_id,
                });
            }
            (
                group.member_ids.iter().copied().collect::<Vec<_>>(),
                group.sync_mask,
                group.primary_clip_id,
                group.revision,
            )
        };
        if current_revision != request.expected_revision {
            return Err(AliasMirrorError::RevisionConflict {
                group_id: request.group_id,
                expected: request.expected_revision,
                actual: current_revision,
            });
        }
        let source_clip = self
            .clips
            .get(&request.source_clip_id)
            .ok_or(AliasMirrorError::ClipNotFound(request.source_clip_id))?;
        if source_clip.locked {
            return Err(AliasMirrorError::SourceClipLocked(request.source_clip_id));
        }
        if request.source_clip_id != primary_clip_id && !request.allow_mirror_write {
            return Err(AliasMirrorError::MirrorWriteDisabled(
                request.source_clip_id,
            ));
        }
        let mut staged: Vec<(ClipId, ClipContent)> = Vec::new();
        let mut skipped_locked_clips: Vec<ClipId> = Vec::new();
        for member_id in member_ids {
            let clip = self
                .clips
                .get(&member_id)
                .ok_or(AliasMirrorError::ClipNotFound(member_id))?;
            if clip.locked {
                skipped_locked_clips.push(member_id);
                continue;
            }
            let next_content = if member_id == request.source_clip_id {
                request.new_content.clone()
            } else {
                clip.content.apply_masked(&request.new_content, sync_mask)
            };
            clip.start_tick
                .checked_add(next_content.duration_ticks)
                .ok_or(AliasMirrorError::TickOverflow)?;
            staged.push((member_id, next_content));
        }
        let mut updated_clips = Vec::with_capacity(staged.len());
        for (member_id, next_content) in staged {
            if let Some(clip) = self.clips.get_mut(&member_id) {
                clip.content = next_content;
                updated_clips.push(member_id);
            }
        }
        let group = self
            .groups
            .get_mut(&request.group_id)
            .ok_or(AliasMirrorError::GroupNotFound(request.group_id))?;
        group.revision = group.revision.next();
        Ok(MirrorSyncOutcome {
            group_id: request.group_id,
            new_revision: group.revision,
            updated_clips,
            skipped_locked_clips,
        })
    }

    pub fn dissolve_group(
        &mut self,
        group_id: AliasGroupId,
    ) -> Result<Vec<ClipId>, AliasMirrorError> {
        let group = self
            .groups
            .remove(&group_id)
            .ok_or(AliasMirrorError::GroupNotFound(group_id))?;
        let members: Vec<ClipId> = group.member_ids.into_iter().collect();
        for member_id in &members {
            self.clip_to_group.remove(member_id);
            if let Some(clip) = self.clips.get_mut(member_id) {
                clip.role = AliasRole::Primary;
            }
        }
        Ok(members)
    }

    pub fn find_drifted_members(
        &self,
        group_id: AliasGroupId,
    ) -> Result<Vec<ClipId>, AliasMirrorError> {
        let group = self
            .groups
            .get(&group_id)
            .ok_or(AliasMirrorError::GroupNotFound(group_id))?;
        let primary = self
            .clips
            .get(&group.primary_clip_id)
            .ok_or(AliasMirrorError::ClipNotFound(group.primary_clip_id))?;
        let mut drifted = Vec::new();
        for &member_id in &group.member_ids {
            if member_id == group.primary_clip_id {
                continue;
            }
            let member = self
                .clips
                .get(&member_id)
                .ok_or(AliasMirrorError::ClipNotFound(member_id))?;
            let expected = member
                .content
                .apply_masked(&primary.content, group.sync_mask);
            if member.content != expected {
                drifted.push(member_id);
            }
        }
        Ok(drifted)
    }

    pub fn effective_gain_db_milli(&self, clip_id: ClipId) -> Result<i32, AliasMirrorError> {
        let clip = self
            .clips
            .get(&clip_id)
            .ok_or(AliasMirrorError::ClipNotFound(clip_id))?;
        Ok(clip
            .content
            .gain_db_milli
            .saturating_add(clip.local_gain_offset_db_milli)
            .clamp(MIN_GAIN_DB_MILLI, MAX_GAIN_DB_MILLI))
    }

    pub fn effective_transpose_semitones(&self, clip_id: ClipId) -> Result<i8, AliasMirrorError> {
        let clip = self
            .clips
            .get(&clip_id)
            .ok_or(AliasMirrorError::ClipNotFound(clip_id))?;
        Ok(clip
            .content
            .transpose_semitones
            .saturating_add(clip.local_transpose_offset)
            .clamp(MIN_TRANSPOSE_SEMITONES, MAX_TRANSPOSE_SEMITONES))
    }

    pub fn clip_end_tick(&self, clip_id: ClipId) -> Result<u64, AliasMirrorError> {
        let clip = self
            .clips
            .get(&clip_id)
            .ok_or(AliasMirrorError::ClipNotFound(clip_id))?;
        clip.start_tick
            .checked_add(clip.content.duration_ticks)
            .ok_or(AliasMirrorError::TickOverflow)
    }

    pub fn get_clip(&self, clip_id: ClipId) -> Option<&ClipPlacement> {
        self.clips.get(&clip_id)
    }

    pub fn get_group(&self, group_id: AliasGroupId) -> Option<&AliasGroup> {
        self.groups.get(&group_id)
    }

    pub fn group_of_clip(&self, clip_id: ClipId) -> Option<AliasGroupId> {
        self.clip_to_group.get(&clip_id).copied()
    }

    pub fn clip_count(&self) -> usize {
        self.clips.len()
    }

    pub fn group_count(&self) -> usize {
        self.groups.len()
    }
}

#[cfg(test)]
mod tests;
