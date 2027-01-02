use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TrackGroupId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TrackId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ClipId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum EditLinkFeature {
    Selection,
    Trim,
    Move,
    Split,
    Fade,
    PhaseLock,
}

impl EditLinkFeature {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Selection => "选区联动",
            Self::Trim => "裁剪联动",
            Self::Move => "移动联动",
            Self::Split => "切分联动",
            Self::Fade => "淡入淡出联动",
            Self::PhaseLock => "相位锁定",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PhaseLockMode {
    Off,
    SampleAccurate,
    TransientAligned,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackGroupMember {
    pub track_id: TrackId,
    pub is_guide: bool,
    pub phase_offset_samples: i64,
    pub mute_locked: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackEditGroupSpec {
    pub group_id: TrackGroupId,
    pub name: String,
    pub enabled: bool,
    pub phase_lock: PhaseLockMode,
    pub max_phase_drift_samples: u64,
    pub linked_features: BTreeSet<EditLinkFeature>,
    pub members: BTreeMap<TrackId, TrackGroupMember>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipTrimWindow {
    pub clip_id: ClipId,
    pub track_id: TrackId,
    pub start_sample: u64,
    pub end_sample: u64,
    pub source_length_samples: u64,
    pub source_offset_samples: u64,
    pub fade_in_samples: u64,
    pub fade_out_samples: u64,
    pub phase_offset_samples: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrimEdge {
    Left,
    Right,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GroupTrimRequest {
    pub group_id: TrackGroupId,
    pub anchor_track_id: TrackId,
    pub edge: TrimEdge,
    pub delta_samples: i64,
    pub bypass_link: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipTrimPlanEntry {
    pub clip_id: ClipId,
    pub track_id: TrackId,
    pub next_start_sample: u64,
    pub next_end_sample: u64,
    pub next_source_offset_samples: u64,
    pub phase_drift_samples: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GroupTrimPlan {
    pub group_id: TrackGroupId,
    pub edge: TrimEdge,
    pub applied_delta_samples: i64,
    pub phase_locked: bool,
    pub entries: Vec<ClipTrimPlanEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EditLinkSpecError {
    EmptyGroupName {
        group_id: TrackGroupId,
    },
    InsufficientMembers {
        group_id: TrackGroupId,
        count: usize,
    },
    MultipleGuideTracks {
        group_id: TrackGroupId,
    },
    MissingGuideTrack {
        group_id: TrackGroupId,
    },
    ExcessivePhaseDriftLimit {
        group_id: TrackGroupId,
        limit: u64,
    },
    MemberKeyMismatch {
        group_id: TrackGroupId,
        key: TrackId,
        actual: TrackId,
    },
    GroupDisabled {
        group_id: TrackGroupId,
    },
    FeatureNotLinked {
        group_id: TrackGroupId,
        feature: EditLinkFeature,
    },
    AnchorTrackNotInGroup {
        group_id: TrackGroupId,
        track_id: TrackId,
    },
    MissingClipForTrack {
        group_id: TrackGroupId,
        track_id: TrackId,
    },
    InvalidClipWindow {
        clip_id: ClipId,
        start: u64,
        end: u64,
    },
    SourceBoundsExceeded {
        clip_id: ClipId,
        needed: u64,
        available: u64,
    },
    FadeExceedsClipLength {
        clip_id: ClipId,
        fade_total: u64,
        length: u64,
    },
    TrimOutOfRange {
        clip_id: ClipId,
    },
    PhaseLockDriftExceeded {
        group_id: TrackGroupId,
        track_id: TrackId,
        drift: u64,
        limit: u64,
    },
    SampleArithmeticOverflow {
        clip_id: ClipId,
    },
}

impl fmt::Display for EditLinkSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyGroupName { group_id } => {
                write!(f, "轨道编组 {} 名称不能为空", group_id.0)
            }
            Self::InsufficientMembers { group_id, count } => {
                write!(
                    f,
                    "轨道编组 {} 至少需要 2 条成员轨道，当前仅有 {} 条",
                    group_id.0, count
                )
            }
            Self::MultipleGuideTracks { group_id } => {
                write!(f, "轨道编组 {} 不能配置多条参考主轨道", group_id.0)
            }
            Self::MissingGuideTrack { group_id } => {
                write!(
                    f,
                    "瞬态对齐模式下轨道编组 {} 必须指定参考主轨道",
                    group_id.0
                )
            }
            Self::ExcessivePhaseDriftLimit { group_id, limit } => {
                write!(
                    f,
                    "轨道编组 {} 采样级相位锁定容差 {} 超出上限 48000",
                    group_id.0, limit
                )
            }
            Self::MemberKeyMismatch {
                group_id,
                key,
                actual,
            } => {
                write!(
                    f,
                    "轨道编组 {} 成员索引键 {} 与实际轨道编号 {} 不一致",
                    group_id.0, key.0, actual.0
                )
            }
            Self::GroupDisabled { group_id } => {
                write!(
                    f,
                    "轨道编组 {} 当前处于停用状态，无法执行联动编辑",
                    group_id.0
                )
            }
            Self::FeatureNotLinked { group_id, feature } => {
                write!(f, "轨道编组 {} 未开启{}", group_id.0, feature.label_zh())
            }
            Self::AnchorTrackNotInGroup { group_id, track_id } => {
                write!(f, "锚点轨道 {} 不属于轨道编组 {}", track_id.0, group_id.0)
            }
            Self::MissingClipForTrack { group_id, track_id } => {
                write!(
                    f,
                    "轨道编组 {} 缺少轨道 {} 对应的待裁剪片段",
                    group_id.0, track_id.0
                )
            }
            Self::InvalidClipWindow {
                clip_id,
                start,
                end,
            } => {
                write!(
                    f,
                    "片段 {} 时间窗口非法：起点 {} 必须小于终点 {}",
                    clip_id.0, start, end
                )
            }
            Self::SourceBoundsExceeded {
                clip_id,
                needed,
                available,
            } => {
                write!(
                    f,
                    "片段 {} 超出源音频长度：需要 {} 采样点，可用 {} 采样点",
                    clip_id.0, needed, available
                )
            }
            Self::FadeExceedsClipLength {
                clip_id,
                fade_total,
                length,
            } => {
                write!(
                    f,
                    "片段 {} 淡入淡出总长度 {} 超过片段长度 {}",
                    clip_id.0, fade_total, length
                )
            }
            Self::TrimOutOfRange { clip_id } => {
                write!(f, "片段 {} 裁剪结果越界或长度不为正", clip_id.0)
            }
            Self::PhaseLockDriftExceeded {
                group_id,
                track_id,
                drift,
                limit,
            } => {
                write!(
                    f,
                    "轨道编组 {} 中轨道 {} 相位偏移 {} 超过允许上限 {}",
                    group_id.0, track_id.0, drift, limit
                )
            }
            Self::SampleArithmeticOverflow { clip_id } => {
                write!(f, "片段 {} 采样位置计算发生溢出", clip_id.0)
            }
        }
    }
}

impl std::error::Error for EditLinkSpecError {}

pub fn is_phase_locked(spec: &TrackEditGroupSpec) -> bool {
    spec.phase_lock != PhaseLockMode::Off
        && spec.linked_features.contains(&EditLinkFeature::PhaseLock)
}

pub fn validate_group_spec(spec: &TrackEditGroupSpec) -> Result<(), EditLinkSpecError> {
    if spec.name.trim().is_empty() {
        return Err(EditLinkSpecError::EmptyGroupName {
            group_id: spec.group_id,
        });
    }
    if spec.members.len() < 2 {
        return Err(EditLinkSpecError::InsufficientMembers {
            group_id: spec.group_id,
            count: spec.members.len(),
        });
    }
    let mut guide_count: usize = 0;
    for (key, member) in &spec.members {
        if *key != member.track_id {
            return Err(EditLinkSpecError::MemberKeyMismatch {
                group_id: spec.group_id,
                key: *key,
                actual: member.track_id,
            });
        }
        if member.is_guide {
            guide_count = guide_count.saturating_add(1);
        }
    }
    if guide_count > 1 {
        return Err(EditLinkSpecError::MultipleGuideTracks {
            group_id: spec.group_id,
        });
    }
    if spec.phase_lock == PhaseLockMode::TransientAligned && guide_count == 0 {
        return Err(EditLinkSpecError::MissingGuideTrack {
            group_id: spec.group_id,
        });
    }
    if spec.phase_lock == PhaseLockMode::SampleAccurate && spec.max_phase_drift_samples > 48_000 {
        return Err(EditLinkSpecError::ExcessivePhaseDriftLimit {
            group_id: spec.group_id,
            limit: spec.max_phase_drift_samples,
        });
    }
    Ok(())
}

pub fn validate_clip_window(clip: &ClipTrimWindow) -> Result<(), EditLinkSpecError> {
    if clip.start_sample >= clip.end_sample {
        return Err(EditLinkSpecError::InvalidClipWindow {
            clip_id: clip.clip_id,
            start: clip.start_sample,
            end: clip.end_sample,
        });
    }
    let clip_len = clip.end_sample - clip.start_sample;
    let needed = clip.source_offset_samples.checked_add(clip_len).ok_or(
        EditLinkSpecError::SampleArithmeticOverflow {
            clip_id: clip.clip_id,
        },
    )?;
    if needed > clip.source_length_samples {
        return Err(EditLinkSpecError::SourceBoundsExceeded {
            clip_id: clip.clip_id,
            needed,
            available: clip.source_length_samples,
        });
    }
    let fade_total = clip
        .fade_in_samples
        .checked_add(clip.fade_out_samples)
        .ok_or(EditLinkSpecError::SampleArithmeticOverflow {
            clip_id: clip.clip_id,
        })?;
    if fade_total > clip_len {
        return Err(EditLinkSpecError::FadeExceedsClipLength {
            clip_id: clip.clip_id,
            fade_total,
            length: clip_len,
        });
    }
    Ok(())
}

pub fn compute_phase_drift(
    anchor_offset: i64,
    member_offset: i64,
    target_relative_offset: i64,
) -> Option<u64> {
    let actual_rel = member_offset.checked_sub(anchor_offset)?;
    let diff = actual_rel.checked_sub(target_relative_offset)?;
    Some(diff.unsigned_abs())
}

fn apply_signed_delta(base: u64, delta: i64, clip_id: ClipId) -> Result<u64, EditLinkSpecError> {
    if delta >= 0 {
        base.checked_add(delta.unsigned_abs())
            .ok_or(EditLinkSpecError::SampleArithmeticOverflow { clip_id })
    } else {
        base.checked_sub(delta.unsigned_abs())
            .ok_or(EditLinkSpecError::TrimOutOfRange { clip_id })
    }
}

pub fn plan_group_trim(
    spec: &TrackEditGroupSpec,
    request: &GroupTrimRequest,
    clips: &BTreeMap<TrackId, ClipTrimWindow>,
) -> Result<GroupTrimPlan, EditLinkSpecError> {
    validate_group_spec(spec)?;
    if !spec.enabled {
        return Err(EditLinkSpecError::GroupDisabled {
            group_id: spec.group_id,
        });
    }
    if !request.bypass_link && !spec.linked_features.contains(&EditLinkFeature::Trim) {
        return Err(EditLinkSpecError::FeatureNotLinked {
            group_id: spec.group_id,
            feature: EditLinkFeature::Trim,
        });
    }
    let anchor_member = spec.members.get(&request.anchor_track_id).ok_or(
        EditLinkSpecError::AnchorTrackNotInGroup {
            group_id: spec.group_id,
            track_id: request.anchor_track_id,
        },
    )?;
    let anchor_clip =
        clips
            .get(&request.anchor_track_id)
            .ok_or(EditLinkSpecError::MissingClipForTrack {
                group_id: spec.group_id,
                track_id: request.anchor_track_id,
            })?;
    validate_clip_window(anchor_clip)?;

    let enforce_phase = !request.bypass_link && is_phase_locked(spec);
    let target_tracks: Vec<TrackId> = if request.bypass_link {
        vec![request.anchor_track_id]
    } else {
        spec.members.keys().copied().collect()
    };

    let mut entries = Vec::with_capacity(target_tracks.len());
    for track_id in target_tracks {
        let clip = clips
            .get(&track_id)
            .ok_or(EditLinkSpecError::MissingClipForTrack {
                group_id: spec.group_id,
                track_id,
            })?;
        validate_clip_window(clip)?;

        let (next_start, next_end, next_source_offset) = match request.edge {
            TrimEdge::Left => (
                apply_signed_delta(clip.start_sample, request.delta_samples, clip.clip_id)?,
                clip.end_sample,
                apply_signed_delta(
                    clip.source_offset_samples,
                    request.delta_samples,
                    clip.clip_id,
                )?,
            ),
            TrimEdge::Right => (
                clip.start_sample,
                apply_signed_delta(clip.end_sample, request.delta_samples, clip.clip_id)?,
                clip.source_offset_samples,
            ),
        };

        if next_start >= next_end {
            return Err(EditLinkSpecError::TrimOutOfRange {
                clip_id: clip.clip_id,
            });
        }
        let next_len = next_end - next_start;
        let needed = next_source_offset.checked_add(next_len).ok_or(
            EditLinkSpecError::SampleArithmeticOverflow {
                clip_id: clip.clip_id,
            },
        )?;
        if needed > clip.source_length_samples {
            return Err(EditLinkSpecError::SourceBoundsExceeded {
                clip_id: clip.clip_id,
                needed,
                available: clip.source_length_samples,
            });
        }
        let fade_total = clip
            .fade_in_samples
            .checked_add(clip.fade_out_samples)
            .ok_or(EditLinkSpecError::SampleArithmeticOverflow {
                clip_id: clip.clip_id,
            })?;
        if fade_total > next_len {
            return Err(EditLinkSpecError::FadeExceedsClipLength {
                clip_id: clip.clip_id,
                fade_total,
                length: next_len,
            });
        }

        let drift = if enforce_phase {
            let member =
                spec.members
                    .get(&track_id)
                    .ok_or(EditLinkSpecError::AnchorTrackNotInGroup {
                        group_id: spec.group_id,
                        track_id,
                    })?;
            let target_rel = member
                .phase_offset_samples
                .checked_sub(anchor_member.phase_offset_samples)
                .ok_or(EditLinkSpecError::SampleArithmeticOverflow {
                    clip_id: clip.clip_id,
                })?;
            let measured = compute_phase_drift(
                anchor_clip.phase_offset_samples,
                clip.phase_offset_samples,
                target_rel,
            )
            .ok_or(EditLinkSpecError::SampleArithmeticOverflow {
                clip_id: clip.clip_id,
            })?;
            if measured > spec.max_phase_drift_samples {
                return Err(EditLinkSpecError::PhaseLockDriftExceeded {
                    group_id: spec.group_id,
                    track_id,
                    drift: measured,
                    limit: spec.max_phase_drift_samples,
                });
            }
            measured
        } else {
            0
        };

        entries.push(ClipTrimPlanEntry {
            clip_id: clip.clip_id,
            track_id,
            next_start_sample: next_start,
            next_end_sample: next_end,
            next_source_offset_samples: next_source_offset,
            phase_drift_samples: drift,
        });
    }

    Ok(GroupTrimPlan {
        group_id: spec.group_id,
        edge: request.edge,
        applied_delta_samples: request.delta_samples,
        phase_locked: enforce_phase,
        entries,
    })
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct EditLinkRegistry {
    groups: BTreeMap<TrackGroupId, TrackEditGroupSpec>,
}

impl EditLinkRegistry {
    pub fn new() -> Self {
        Self {
            groups: BTreeMap::new(),
        }
    }

    pub fn register(&mut self, spec: TrackEditGroupSpec) -> Result<(), EditLinkSpecError> {
        validate_group_spec(&spec)?;
        self.groups.insert(spec.group_id, spec);
        Ok(())
    }

    pub fn remove(&mut self, group_id: TrackGroupId) -> Option<TrackEditGroupSpec> {
        self.groups.remove(&group_id)
    }

    pub fn get(&self, group_id: TrackGroupId) -> Option<&TrackEditGroupSpec> {
        self.groups.get(&group_id)
    }

    pub fn groups(&self) -> &BTreeMap<TrackGroupId, TrackEditGroupSpec> {
        &self.groups
    }

    pub fn groups_for_track(&self, track_id: TrackId) -> Vec<TrackGroupId> {
        self.groups
            .iter()
            .filter_map(|(id, spec)| {
                if spec.members.contains_key(&track_id) {
                    Some(*id)
                } else {
                    None
                }
            })
            .collect()
    }

    pub fn plan_trim(
        &self,
        request: &GroupTrimRequest,
        clips: &BTreeMap<TrackId, ClipTrimWindow>,
    ) -> Result<GroupTrimPlan, EditLinkSpecError> {
        let spec =
            self.groups
                .get(&request.group_id)
                .ok_or(EditLinkSpecError::AnchorTrackNotInGroup {
                    group_id: request.group_id,
                    track_id: request.anchor_track_id,
                })?;
        plan_group_trim(spec, request, clips)
    }
}

#[cfg(test)]
mod tests;
