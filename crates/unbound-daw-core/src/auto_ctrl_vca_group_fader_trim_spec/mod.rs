use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const MIN_GAIN_DB: f64 = -144.0;
const MAX_GAIN_DB: f64 = 24.0;
const MIN_TRIM_DB: f64 = -60.0;
const MAX_TRIM_DB: f64 = 60.0;
const DEFAULT_EPSILON_DB: f64 = 1e-6;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum VcaGroupSpecError {
    InvalidGroupId,
    InvalidMemberId,
    EmptyGroup,
    MemberKeyMismatch {
        key: String,
        member_id: String,
    },
    NonFiniteDb {
        field: &'static str,
    },
    GainOutOfRange {
        field: &'static str,
        value_tenth_db: i32,
        min_tenth_db: i32,
        max_tenth_db: i32,
    },
    InvalidTolerance {
        field: &'static str,
    },
    ExcessiveNesting {
        group_id: String,
        depth: u8,
        max_depth: u8,
    },
    CycleDetected {
        group_id: String,
    },
    UnknownGroup {
        group_id: String,
    },
    OffsetDriftExceeded {
        member_id: String,
        expected_tenth_db: i32,
        actual_tenth_db: i32,
        max_drift_tenth_db: i32,
    },
    MutePriorityViolation {
        member_id: String,
        detail: String,
    },
    EmptyAutomationLane,
    UnsortedAutomationFrame {
        prev_frame: u64,
        next_frame: u64,
    },
    UnsupportedTrimMode,
}

impl fmt::Display for VcaGroupSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidGroupId => write!(f, "VCA 编组标识为空或包含空白字符"),
            Self::InvalidMemberId => write!(f, "VCA 成员通道标识为空或包含空白字符"),
            Self::EmptyGroup => write!(f, "VCA 编组至少需要包含一个成员通道"),
            Self::MemberKeyMismatch { key, member_id } => {
                write!(f, "成员键名 {key} 与成员标识 {member_id} 不一致")
            }
            Self::NonFiniteDb { field } => write!(f, "字段 {field} 包含非有限分贝值"),
            Self::GainOutOfRange {
                field,
                value_tenth_db,
                min_tenth_db,
                max_tenth_db,
            } => write!(
                f,
                "字段 {field} 的值 {value_tenth_db}（0.1 dB 单位）超出允许范围 [{min_tenth_db}, {max_tenth_db}]"
            ),
            Self::InvalidTolerance { field } => {
                write!(f, "字段 {field} 的容差值必须为非负有限数")
            }
            Self::ExcessiveNesting {
                group_id,
                depth,
                max_depth,
            } => write!(
                f,
                "VCA 编组 {group_id} 嵌套深度 {depth} 超出最大限制 {max_depth}"
            ),
            Self::CycleDetected { group_id } => {
                write!(f, "检测到 VCA 编组 {group_id} 存在循环依赖")
            }
            Self::UnknownGroup { group_id } => {
                write!(f, "引用了不存在的 VCA 编组 {group_id}")
            }
            Self::OffsetDriftExceeded {
                member_id,
                expected_tenth_db,
                actual_tenth_db,
                max_drift_tenth_db,
            } => write!(
                f,
                "成员通道 {member_id} 相对偏移发生漂移：期望 {expected_tenth_db}，实际 {actual_tenth_db}，容差上限 {max_drift_tenth_db}（0.1 dB 单位）"
            ),
            Self::MutePriorityViolation { member_id, detail } => {
                write!(f, "成员通道 {member_id} 静音优先级校验失败：{detail}")
            }
            Self::EmptyAutomationLane => write!(f, "VCA 主推子自动化曲线不能为空"),
            Self::UnsortedAutomationFrame {
                prev_frame,
                next_frame,
            } => write!(
                f,
                "自动化采样帧顺序无效：前帧 {prev_frame} 大于后帧 {next_frame}"
            ),
            Self::UnsupportedTrimMode => write!(f, "不支持的 VCA 推子微调模式"),
        }
    }
}

impl std::error::Error for VcaGroupSpecError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum VcaMutePriority {
    SoloOverridesGroupMute,
    GroupMuteOverridesMemberSolo,
    MemberMuteOnly,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum VcaTrimMode {
    RelativeOffsetLock,
    UnityNormalized,
    CoalesceOnCommit,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum VcaMuteReason {
    Audible,
    SoloProtected,
    MemberMuted,
    GroupMuted,
    ParentGroupMuted,
    BypassedGroupMute,
}

#[derive(Clone, Debug, PartialEq)]
pub struct VcaMasterAutomationPoint {
    pub sample_frame: u64,
    pub master_gain_db: f64,
    pub master_muted: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct VcaMemberChannel {
    pub member_id: String,
    pub base_gain_db: f64,
    pub trim_offset_db: f64,
    pub member_muted: bool,
    pub member_soloed: bool,
    pub bypass_vca_link: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct VcaGroupSpec {
    pub group_id: String,
    pub display_name: String,
    pub master_gain_db: f64,
    pub master_muted: bool,
    pub trim_mode: VcaTrimMode,
    pub mute_priority: VcaMutePriority,
    pub max_offset_drift_db: f64,
    pub members: BTreeMap<String, VcaMemberChannel>,
    pub nested_parent_id: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct VcaResolvedMemberState {
    pub member_id: String,
    pub effective_gain_db: f64,
    pub relative_offset_db: f64,
    pub effective_muted: bool,
    pub mute_reason: VcaMuteReason,
    pub link_applied: bool,
    pub clamped_to_rail: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct VcaGroupEvaluationReport {
    pub group_id: String,
    pub effective_master_gain_db: f64,
    pub effective_master_muted: bool,
    pub resolved_members: BTreeMap<String, VcaResolvedMemberState>,
    pub max_observed_drift_db: f64,
    pub offset_preserved: bool,
    pub mute_priority_valid: bool,
    pub audible_member_count: usize,
    pub muted_member_count: usize,
    pub clamped_member_count: usize,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct VcaNestingGraph {
    pub groups: BTreeMap<String, VcaGroupSpec>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct VcaCoalescePreview {
    pub group_id: String,
    pub committed_master_gain_db: f64,
    pub updated_member_bases_db: BTreeMap<String, f64>,
    pub cleared_trim_offsets: BTreeSet<String>,
}

fn to_tenth_db(value: f64) -> i32 {
    (value * 10.0).round() as i32
}

fn validate_id(id: &str) -> bool {
    !id.is_empty() && !id.chars().any(char::is_whitespace)
}

fn validate_gain_range(
    field: &'static str,
    value: f64,
    min_db: f64,
    max_db: f64,
) -> Result<(), VcaGroupSpecError> {
    if !value.is_finite() {
        return Err(VcaGroupSpecError::NonFiniteDb { field });
    }
    if value < min_db || value > max_db {
        return Err(VcaGroupSpecError::GainOutOfRange {
            field,
            value_tenth_db: to_tenth_db(value),
            min_tenth_db: to_tenth_db(min_db),
            max_tenth_db: to_tenth_db(max_db),
        });
    }
    Ok(())
}

fn clamp_gain(value: f64) -> (f64, bool) {
    if value < MIN_GAIN_DB {
        (MIN_GAIN_DB, true)
    } else if value > MAX_GAIN_DB {
        (MAX_GAIN_DB, true)
    } else {
        (value, false)
    }
}

fn resolve_mute_state(
    priority: VcaMutePriority,
    member: &VcaMemberChannel,
    group_muted: bool,
    inherited_parent_muted: bool,
) -> (bool, VcaMuteReason) {
    if member.member_muted {
        return (true, VcaMuteReason::MemberMuted);
    }
    if member.bypass_vca_link {
        if group_muted || inherited_parent_muted {
            return (false, VcaMuteReason::BypassedGroupMute);
        }
        return (false, VcaMuteReason::Audible);
    }
    match priority {
        VcaMutePriority::MemberMuteOnly => (false, VcaMuteReason::Audible),
        VcaMutePriority::SoloOverridesGroupMute => {
            if member.member_soloed {
                if group_muted || inherited_parent_muted {
                    (false, VcaMuteReason::SoloProtected)
                } else {
                    (false, VcaMuteReason::Audible)
                }
            } else if inherited_parent_muted {
                (true, VcaMuteReason::ParentGroupMuted)
            } else if group_muted {
                (true, VcaMuteReason::GroupMuted)
            } else {
                (false, VcaMuteReason::Audible)
            }
        }
        VcaMutePriority::GroupMuteOverridesMemberSolo => {
            if inherited_parent_muted {
                (true, VcaMuteReason::ParentGroupMuted)
            } else if group_muted {
                (true, VcaMuteReason::GroupMuted)
            } else {
                (false, VcaMuteReason::Audible)
            }
        }
    }
}

fn validate_mute_resolution(
    priority: VcaMutePriority,
    member: &VcaMemberChannel,
    group_muted: bool,
    inherited_parent_muted: bool,
    effective_muted: bool,
) -> Result<(), VcaGroupSpecError> {
    if member.member_muted && !effective_muted {
        return Err(VcaGroupSpecError::MutePriorityViolation {
            member_id: member.member_id.clone(),
            detail: String::from("成员自身静音必须始终生效"),
        });
    }
    if !member.member_muted && !member.bypass_vca_link {
        let any_group_muted = group_muted || inherited_parent_muted;
        if priority == VcaMutePriority::GroupMuteOverridesMemberSolo
            && any_group_muted
            && !effective_muted
        {
            return Err(VcaGroupSpecError::MutePriorityViolation {
                member_id: member.member_id.clone(),
                detail: String::from("编组静音优先模式下独奏不能解除静音"),
            });
        }
        if priority == VcaMutePriority::SoloOverridesGroupMute
            && member.member_soloed
            && effective_muted
        {
            return Err(VcaGroupSpecError::MutePriorityViolation {
                member_id: member.member_id.clone(),
                detail: String::from("独奏优先模式下编组静音不能压制独奏"),
            });
        }
    }
    Ok(())
}

pub fn validate_group_spec(spec: &VcaGroupSpec) -> Result<(), VcaGroupSpecError> {
    if !validate_id(&spec.group_id) {
        return Err(VcaGroupSpecError::InvalidGroupId);
    }
    if spec.members.is_empty() {
        return Err(VcaGroupSpecError::EmptyGroup);
    }
    validate_gain_range(
        "master_gain_db",
        spec.master_gain_db,
        MIN_GAIN_DB,
        MAX_GAIN_DB,
    )?;
    if !spec.max_offset_drift_db.is_finite() || spec.max_offset_drift_db < 0.0 {
        return Err(VcaGroupSpecError::InvalidTolerance {
            field: "max_offset_drift_db",
        });
    }
    for (key, member) in &spec.members {
        if !validate_id(key) || !validate_id(&member.member_id) {
            return Err(VcaGroupSpecError::InvalidMemberId);
        }
        if key != &member.member_id {
            return Err(VcaGroupSpecError::MemberKeyMismatch {
                key: key.clone(),
                member_id: member.member_id.clone(),
            });
        }
        validate_gain_range(
            "base_gain_db",
            member.base_gain_db,
            MIN_GAIN_DB,
            MAX_GAIN_DB,
        )?;
        validate_gain_range(
            "trim_offset_db",
            member.trim_offset_db,
            MIN_TRIM_DB,
            MAX_TRIM_DB,
        )?;
    }
    if let Some(parent_id) = &spec.nested_parent_id {
        if !validate_id(parent_id) {
            return Err(VcaGroupSpecError::InvalidGroupId);
        }
        if parent_id == &spec.group_id {
            return Err(VcaGroupSpecError::CycleDetected {
                group_id: spec.group_id.clone(),
            });
        }
    }
    Ok(())
}

pub fn validate_nesting_graph(
    graph: &VcaNestingGraph,
    max_depth: u8,
) -> Result<BTreeMap<String, u8>, VcaGroupSpecError> {
    for (key, spec) in &graph.groups {
        if key != &spec.group_id {
            return Err(VcaGroupSpecError::InvalidGroupId);
        }
        validate_group_spec(spec)?;
    }
    let mut depths: BTreeMap<String, u8> = BTreeMap::new();
    for group_id in graph.groups.keys() {
        let mut visited: BTreeSet<String> = BTreeSet::new();
        let mut current = group_id.clone();
        let mut depth: u8 = 0;
        loop {
            if !visited.insert(current.clone()) {
                return Err(VcaGroupSpecError::CycleDetected { group_id: current });
            }
            let spec = match graph.groups.get(&current) {
                Some(item) => item,
                None => {
                    return Err(VcaGroupSpecError::UnknownGroup { group_id: current });
                }
            };
            match &spec.nested_parent_id {
                Some(parent_id) => {
                    if !graph.groups.contains_key(parent_id) {
                        return Err(VcaGroupSpecError::UnknownGroup {
                            group_id: parent_id.clone(),
                        });
                    }
                    depth = depth.saturating_add(1);
                    if depth > max_depth {
                        return Err(VcaGroupSpecError::ExcessiveNesting {
                            group_id: group_id.clone(),
                            depth,
                            max_depth,
                        });
                    }
                    current = parent_id.clone();
                }
                None => break,
            }
        }
        depths.insert(group_id.clone(), depth);
    }
    Ok(depths)
}

fn evaluate_with_inherited_state(
    spec: &VcaGroupSpec,
    extra_master_gain_db: f64,
    inherited_parent_muted: bool,
) -> Result<VcaGroupEvaluationReport, VcaGroupSpecError> {
    validate_group_spec(spec)?;
    if !extra_master_gain_db.is_finite() {
        return Err(VcaGroupSpecError::NonFiniteDb {
            field: "extra_master_gain_db",
        });
    }
    let effective_master_gain_db = match spec.trim_mode {
        VcaTrimMode::RelativeOffsetLock | VcaTrimMode::CoalesceOnCommit => {
            spec.master_gain_db + extra_master_gain_db
        }
        VcaTrimMode::UnityNormalized => {
            let (clamped, _) = clamp_gain(spec.master_gain_db + extra_master_gain_db);
            clamped
        }
    };
    let effective_master_muted = spec.master_muted || inherited_parent_muted;
    let mut resolved_members: BTreeMap<String, VcaResolvedMemberState> = BTreeMap::new();
    let mut max_observed_drift_db = 0.0_f64;
    let mut audible_member_count = 0usize;
    let mut muted_member_count = 0usize;
    let mut clamped_member_count = 0usize;
    for (member_id, member) in &spec.members {
        let local_gain_db = member.base_gain_db + member.trim_offset_db;
        let (raw_effective, link_applied) = if member.bypass_vca_link {
            (local_gain_db, false)
        } else {
            (local_gain_db + effective_master_gain_db, true)
        };
        let (effective_gain_db, clamped_to_rail) = clamp_gain(raw_effective);
        if clamped_to_rail {
            clamped_member_count = clamped_member_count.saturating_add(1);
        }
        let expected_offset_db = member.trim_offset_db;
        let actual_offset_db = if link_applied {
            effective_gain_db - member.base_gain_db - effective_master_gain_db
        } else {
            effective_gain_db - member.base_gain_db
        };
        let drift_db = (actual_offset_db - expected_offset_db).abs();
        if !clamped_to_rail {
            if drift_db > max_observed_drift_db {
                max_observed_drift_db = drift_db;
            }
            if drift_db > spec.max_offset_drift_db + DEFAULT_EPSILON_DB {
                return Err(VcaGroupSpecError::OffsetDriftExceeded {
                    member_id: member_id.clone(),
                    expected_tenth_db: to_tenth_db(expected_offset_db),
                    actual_tenth_db: to_tenth_db(actual_offset_db),
                    max_drift_tenth_db: to_tenth_db(spec.max_offset_drift_db),
                });
            }
        }
        let (effective_muted, mute_reason) = resolve_mute_state(
            spec.mute_priority,
            member,
            spec.master_muted,
            inherited_parent_muted,
        );
        validate_mute_resolution(
            spec.mute_priority,
            member,
            spec.master_muted,
            inherited_parent_muted,
            effective_muted,
        )?;
        if effective_muted {
            muted_member_count = muted_member_count.saturating_add(1);
        } else {
            audible_member_count = audible_member_count.saturating_add(1);
        }
        resolved_members.insert(
            member_id.clone(),
            VcaResolvedMemberState {
                member_id: member_id.clone(),
                effective_gain_db,
                relative_offset_db: actual_offset_db,
                effective_muted,
                mute_reason,
                link_applied,
                clamped_to_rail,
            },
        );
    }
    Ok(VcaGroupEvaluationReport {
        group_id: spec.group_id.clone(),
        effective_master_gain_db,
        effective_master_muted,
        resolved_members,
        max_observed_drift_db,
        offset_preserved: max_observed_drift_db <= spec.max_offset_drift_db + DEFAULT_EPSILON_DB,
        mute_priority_valid: true,
        audible_member_count,
        muted_member_count,
        clamped_member_count,
    })
}

pub fn evaluate_vca_group(
    spec: &VcaGroupSpec,
    master_delta_db: f64,
) -> Result<VcaGroupEvaluationReport, VcaGroupSpecError> {
    evaluate_with_inherited_state(spec, master_delta_db, false)
}

pub fn evaluate_nested_vca_graph(
    graph: &VcaNestingGraph,
    max_depth: u8,
) -> Result<BTreeMap<String, VcaGroupEvaluationReport>, VcaGroupSpecError> {
    let depths = validate_nesting_graph(graph, max_depth)?;
    let mut by_depth: Vec<(u8, String)> = depths
        .iter()
        .map(|(group_id, depth)| (*depth, group_id.clone()))
        .collect();
    by_depth.sort();
    let mut inherited_gain: BTreeMap<String, f64> = BTreeMap::new();
    let mut inherited_mute: BTreeMap<String, bool> = BTreeMap::new();
    let mut reports: BTreeMap<String, VcaGroupEvaluationReport> = BTreeMap::new();
    for (_, group_id) in by_depth {
        let spec = match graph.groups.get(&group_id) {
            Some(item) => item,
            None => return Err(VcaGroupSpecError::UnknownGroup { group_id }),
        };
        let (parent_gain, parent_mute) = match &spec.nested_parent_id {
            Some(parent_id) => {
                let gain = inherited_gain.get(parent_id).copied().unwrap_or(0.0);
                let muted = inherited_mute.get(parent_id).copied().unwrap_or(false);
                (gain, muted)
            }
            None => (0.0, false),
        };
        let report = evaluate_with_inherited_state(spec, parent_gain, parent_mute)?;
        inherited_gain.insert(group_id.clone(), report.effective_master_gain_db);
        inherited_mute.insert(group_id.clone(), report.effective_master_muted);
        reports.insert(group_id, report);
    }
    Ok(reports)
}

pub fn preview_coalesce_vca_trim(
    spec: &VcaGroupSpec,
) -> Result<VcaCoalescePreview, VcaGroupSpecError> {
    validate_group_spec(spec)?;
    let mut updated_member_bases_db: BTreeMap<String, f64> = BTreeMap::new();
    let mut cleared_trim_offsets: BTreeSet<String> = BTreeSet::new();
    for (member_id, member) in &spec.members {
        let baked_raw = if member.bypass_vca_link {
            member.base_gain_db + member.trim_offset_db
        } else {
            member.base_gain_db + member.trim_offset_db + spec.master_gain_db
        };
        let (clamped, _) = clamp_gain(baked_raw);
        updated_member_bases_db.insert(member_id.clone(), clamped);
        if member.trim_offset_db.abs() > 0.0 {
            cleared_trim_offsets.insert(member_id.clone());
        }
    }
    Ok(VcaCoalescePreview {
        group_id: spec.group_id.clone(),
        committed_master_gain_db: 0.0,
        updated_member_bases_db,
        cleared_trim_offsets,
    })
}

pub fn sample_master_automation_at(
    points: &[VcaMasterAutomationPoint],
    sample_frame: u64,
) -> Result<(f64, bool), VcaGroupSpecError> {
    if points.is_empty() {
        return Err(VcaGroupSpecError::EmptyAutomationLane);
    }
    let mut prev_frame: Option<u64> = None;
    for pt in points {
        validate_gain_range(
            "master_gain_db",
            pt.master_gain_db,
            MIN_GAIN_DB,
            MAX_GAIN_DB,
        )?;
        if let Some(prev) = prev_frame
            && pt.sample_frame < prev
        {
            return Err(VcaGroupSpecError::UnsortedAutomationFrame {
                prev_frame: prev,
                next_frame: pt.sample_frame,
            });
        }
        prev_frame = Some(pt.sample_frame);
    }
    if sample_frame <= points[0].sample_frame {
        return Ok((points[0].master_gain_db, points[0].master_muted));
    }
    let last_idx = points.len().saturating_sub(1);
    if sample_frame >= points[last_idx].sample_frame {
        return Ok((
            points[last_idx].master_gain_db,
            points[last_idx].master_muted,
        ));
    }
    for pair in points.windows(2) {
        let left = &pair[0];
        let right = &pair[1];
        if sample_frame >= left.sample_frame && sample_frame <= right.sample_frame {
            let span = right.sample_frame.saturating_sub(left.sample_frame);
            if span == 0 {
                return Ok((right.master_gain_db, right.master_muted));
            }
            let ratio = sample_frame.saturating_sub(left.sample_frame) as f64 / span as f64;
            let gain = left.master_gain_db + (right.master_gain_db - left.master_gain_db) * ratio;
            return Ok((gain, left.master_muted));
        }
    }
    Ok((
        points[last_idx].master_gain_db,
        points[last_idx].master_muted,
    ))
}

pub fn verify_relative_offset_invariance(
    before: &VcaGroupEvaluationReport,
    after: &VcaGroupEvaluationReport,
    tolerance_db: f64,
) -> Result<(), VcaGroupSpecError> {
    if !tolerance_db.is_finite() || tolerance_db < 0.0 {
        return Err(VcaGroupSpecError::InvalidTolerance {
            field: "tolerance_db",
        });
    }
    let expected_delta = after.effective_master_gain_db - before.effective_master_gain_db;
    for (member_id, before_state) in &before.resolved_members {
        if let Some(after_state) = after.resolved_members.get(member_id)
            && before_state.link_applied
            && after_state.link_applied
            && !before_state.clamped_to_rail
            && !after_state.clamped_to_rail
        {
            let actual_delta = after_state.effective_gain_db - before_state.effective_gain_db;
            if (actual_delta - expected_delta).abs() > tolerance_db + DEFAULT_EPSILON_DB {
                return Err(VcaGroupSpecError::OffsetDriftExceeded {
                    member_id: member_id.clone(),
                    expected_tenth_db: to_tenth_db(expected_delta),
                    actual_tenth_db: to_tenth_db(actual_delta),
                    max_drift_tenth_db: to_tenth_db(tolerance_db),
                });
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
