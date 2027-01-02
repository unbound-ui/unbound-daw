use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VcaTrimSpecError {
    EmptyGroupId,
    EmptyChannelId,
    DuplicateGroup(String),
    DuplicateChannel(String),
    GroupNotFound(String),
    ChannelNotFound(String),
    ChannelAlreadyAssigned {
        channel_id: String,
        group_id: String,
    },
    NonFiniteValue(String),
    InvalidTrimRange {
        min_db_x100: i32,
        max_db_x100: i32,
    },
    InvalidHeadroomLimit {
        limit_db_x100: i32,
    },
    InvalidCoalesceWindow {
        window_ticks: u64,
    },
    InvalidDeadzone {
        deadzone_db_x100: i32,
    },
    InvalidMemberLimit {
        max_members: usize,
    },
    MemberLimitExceeded {
        group_id: String,
        max_members: usize,
    },
    TimestampRegression {
        previous_tick: u64,
        current_tick: u64,
    },
    SpillProtectionTriggered {
        channel_id: String,
        requested_db_x100: i32,
        ceiling_db_x100: i32,
    },
    TrimRangeExceeded {
        channel_id: String,
        requested_db_x100: i32,
        bound_db_x100: i32,
    },
}

impl VcaTrimSpecError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::EmptyGroupId => "VCA_EMPTY_GROUP_ID",
            Self::EmptyChannelId => "VCA_EMPTY_CHANNEL_ID",
            Self::DuplicateGroup(_) => "VCA_DUPLICATE_GROUP",
            Self::DuplicateChannel(_) => "VCA_DUPLICATE_CHANNEL",
            Self::GroupNotFound(_) => "VCA_GROUP_NOT_FOUND",
            Self::ChannelNotFound(_) => "VCA_CHANNEL_NOT_FOUND",
            Self::ChannelAlreadyAssigned { .. } => "VCA_CHANNEL_ALREADY_ASSIGNED",
            Self::NonFiniteValue(_) => "VCA_NON_FINITE_VALUE",
            Self::InvalidTrimRange { .. } => "VCA_INVALID_TRIM_RANGE",
            Self::InvalidHeadroomLimit { .. } => "VCA_INVALID_HEADROOM_LIMIT",
            Self::InvalidCoalesceWindow { .. } => "VCA_INVALID_COALESCE_WINDOW",
            Self::InvalidDeadzone { .. } => "VCA_INVALID_DEADZONE",
            Self::InvalidMemberLimit { .. } => "VCA_INVALID_MEMBER_LIMIT",
            Self::MemberLimitExceeded { .. } => "VCA_MEMBER_LIMIT_EXCEEDED",
            Self::TimestampRegression { .. } => "VCA_TIMESTAMP_REGRESSION",
            Self::SpillProtectionTriggered { .. } => "VCA_SPILL_PROTECTION_TRIGGERED",
            Self::TrimRangeExceeded { .. } => "VCA_TRIM_RANGE_EXCEEDED",
        }
    }
}

impl fmt::Display for VcaTrimSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyGroupId => write!(f, "VCA 编组标识不能为空"),
            Self::EmptyChannelId => write!(f, "声道标识不能为空"),
            Self::DuplicateGroup(id) => write!(f, "VCA 编组已存在：{id}"),
            Self::DuplicateChannel(id) => write!(f, "声道已存在：{id}"),
            Self::GroupNotFound(id) => write!(f, "未找到指定 VCA 编组：{id}"),
            Self::ChannelNotFound(id) => write!(f, "未找到指定声道：{id}"),
            Self::ChannelAlreadyAssigned {
                channel_id,
                group_id,
            } => write!(
                f,
                "声道已归属其他编组，禁止重复绑定：{channel_id} -> {group_id}"
            ),
            Self::NonFiniteValue(field) => write!(f, "检测到非法非有限数值：{field}"),
            Self::InvalidTrimRange {
                min_db_x100,
                max_db_x100,
            } => write!(
                f,
                "Trim 偏置范围无效：下限 {min_db_x100}（百分子分贝）高于上限 {max_db_x100}"
            ),
            Self::InvalidHeadroomLimit { limit_db_x100 } => {
                write!(f, "声道溢出保护上限无效：{limit_db_x100}（百分子分贝）")
            }
            Self::InvalidCoalesceWindow { window_ticks } => {
                write!(
                    f,
                    "Coalesce 合并窗口无效：必须大于 0，实际为 {window_ticks}"
                )
            }
            Self::InvalidDeadzone { deadzone_db_x100 } => {
                write!(
                    f,
                    "Coalesce 变化死区无效：不能为负数，实际为 {deadzone_db_x100}"
                )
            }
            Self::InvalidMemberLimit { max_members } => {
                write!(f, "编组成员上限无效：必须大于 0，实际为 {max_members}")
            }
            Self::MemberLimitExceeded {
                group_id,
                max_members,
            } => write!(f, "编组 {group_id} 成员数已达上限 {max_members}"),
            Self::TimestampRegression {
                previous_tick,
                current_tick,
            } => write!(
                f,
                "自动化事件时间戳倒退：上一次 {previous_tick}，当前 {current_tick}"
            ),
            Self::SpillProtectionTriggered {
                channel_id,
                requested_db_x100,
                ceiling_db_x100,
            } => write!(
                f,
                "声道溢出保护触发：{channel_id} 请求 {requested_db_x100}（百分子分贝），超过上限 {ceiling_db_x100}"
            ),
            Self::TrimRangeExceeded {
                channel_id,
                requested_db_x100,
                bound_db_x100,
            } => write!(
                f,
                "声道 Trim 偏置越界：{channel_id} 请求 {requested_db_x100}（百分子分贝），边界 {bound_db_x100}"
            ),
        }
    }
}

impl std::error::Error for VcaTrimSpecError {}

fn to_x100(value: f64) -> i32 {
    (value * 100.0).round() as i32
}

fn validate_finite(value: f64, field: &str) -> Result<f64, VcaTrimSpecError> {
    if value.is_finite() {
        Ok(value)
    } else {
        Err(VcaTrimSpecError::NonFiniteValue(field.to_string()))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpillProtectionMode {
    Clamp,
    ProportionalFold,
    Reject,
}

impl SpillProtectionMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Clamp => "单声道限幅钳位",
            Self::ProportionalFold => "同组等比例回缩",
            Self::Reject => "严格拒绝写入",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CoalescePolicy {
    pub window_ticks: u64,
    pub min_delta_db: f64,
    pub preserve_boundary_points: bool,
    pub max_pending_events: usize,
}

impl Default for CoalescePolicy {
    fn default() -> Self {
        Self {
            window_ticks: 240,
            min_delta_db: 0.05,
            preserve_boundary_points: true,
            max_pending_events: 4096,
        }
    }
}

impl CoalescePolicy {
    pub fn validate(&self) -> Result<(), VcaTrimSpecError> {
        if self.window_ticks == 0 {
            return Err(VcaTrimSpecError::InvalidCoalesceWindow {
                window_ticks: self.window_ticks,
            });
        }
        let deadzone = validate_finite(self.min_delta_db, "min_delta_db")?;
        if deadzone < 0.0 {
            return Err(VcaTrimSpecError::InvalidDeadzone {
                deadzone_db_x100: to_x100(deadzone),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TrimOffsetBounds {
    pub min_trim_db: f64,
    pub max_trim_db: f64,
    pub channel_ceiling_db: f64,
    pub group_master_floor_db: f64,
    pub group_master_ceiling_db: f64,
}

impl Default for TrimOffsetBounds {
    fn default() -> Self {
        Self {
            min_trim_db: -24.0,
            max_trim_db: 12.0,
            channel_ceiling_db: 6.0,
            group_master_floor_db: -60.0,
            group_master_ceiling_db: 12.0,
        }
    }
}

impl TrimOffsetBounds {
    pub fn validate(&self) -> Result<(), VcaTrimSpecError> {
        let min_trim = validate_finite(self.min_trim_db, "min_trim_db")?;
        let max_trim = validate_finite(self.max_trim_db, "max_trim_db")?;
        if min_trim > max_trim {
            return Err(VcaTrimSpecError::InvalidTrimRange {
                min_db_x100: to_x100(min_trim),
                max_db_x100: to_x100(max_trim),
            });
        }
        let ceiling = validate_finite(self.channel_ceiling_db, "channel_ceiling_db")?;
        if ceiling <= -120.0 {
            return Err(VcaTrimSpecError::InvalidHeadroomLimit {
                limit_db_x100: to_x100(ceiling),
            });
        }
        let floor = validate_finite(self.group_master_floor_db, "group_master_floor_db")?;
        let master_ceil = validate_finite(self.group_master_ceiling_db, "group_master_ceiling_db")?;
        if floor > master_ceil {
            return Err(VcaTrimSpecError::InvalidTrimRange {
                min_db_x100: to_x100(floor),
                max_db_x100: to_x100(master_ceil),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChannelTrimState {
    pub channel_id: String,
    pub base_fader_db: f64,
    pub existing_auto_db: f64,
    pub accumulated_trim_db: f64,
    pub spill_clamped: bool,
    pub muted: bool,
}

impl ChannelTrimState {
    pub fn new(
        channel_id: impl Into<String>,
        base_fader_db: f64,
        existing_auto_db: f64,
    ) -> Result<Self, VcaTrimSpecError> {
        let id = channel_id.into();
        if id.trim().is_empty() {
            return Err(VcaTrimSpecError::EmptyChannelId);
        }
        let base = validate_finite(base_fader_db, "base_fader_db")?;
        let auto_db = validate_finite(existing_auto_db, "existing_auto_db")?;
        Ok(Self {
            channel_id: id,
            base_fader_db: base,
            existing_auto_db: auto_db,
            accumulated_trim_db: 0.0,
            spill_clamped: false,
            muted: false,
        })
    }

    pub fn effective_db(&self) -> f64 {
        self.base_fader_db + self.existing_auto_db + self.accumulated_trim_db
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct VcaGroupSpec {
    pub group_id: String,
    pub master_trim_db: f64,
    pub master_locked: bool,
    pub spill_mode: SpillProtectionMode,
    pub max_members: usize,
    pub member_ids: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TrimWriteEvent {
    pub tick: u64,
    pub channel_id: String,
    pub delta_db: f64,
    pub source_group_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CoalescedWritePoint {
    pub start_tick: u64,
    pub end_tick: u64,
    pub channel_id: String,
    pub accumulated_delta_db: f64,
    pub source_count: usize,
    pub preserved_boundary: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChannelApplicationResult {
    pub channel_id: String,
    pub previous_effective_db: f64,
    pub requested_effective_db: f64,
    pub applied_effective_db: f64,
    pub applied_trim_db: f64,
    pub overflow_delta_db: f64,
    pub protected: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GroupTrimCommitReport {
    pub group_id: String,
    pub requested_delta_db: f64,
    pub effective_group_scale: f64,
    pub channel_results: BTreeMap<String, ChannelApplicationResult>,
    pub protected_channel_count: usize,
}

#[derive(Debug, Clone)]
pub struct VcaSpillTrimEngine {
    bounds: TrimOffsetBounds,
    coalesce_policy: CoalescePolicy,
    groups: BTreeMap<String, VcaGroupSpec>,
    channels: BTreeMap<String, ChannelTrimState>,
    channel_to_group: BTreeMap<String, String>,
    pending_events: BTreeMap<String, Vec<TrimWriteEvent>>,
    last_event_tick: BTreeMap<String, u64>,
}

impl VcaSpillTrimEngine {
    pub fn new(
        bounds: TrimOffsetBounds,
        coalesce_policy: CoalescePolicy,
    ) -> Result<Self, VcaTrimSpecError> {
        bounds.validate()?;
        coalesce_policy.validate()?;
        Ok(Self {
            bounds,
            coalesce_policy,
            groups: BTreeMap::new(),
            channels: BTreeMap::new(),
            channel_to_group: BTreeMap::new(),
            pending_events: BTreeMap::new(),
            last_event_tick: BTreeMap::new(),
        })
    }

    pub fn bounds(&self) -> &TrimOffsetBounds {
        &self.bounds
    }

    pub fn coalesce_policy(&self) -> &CoalescePolicy {
        &self.coalesce_policy
    }

    pub fn register_channel(&mut self, state: ChannelTrimState) -> Result<(), VcaTrimSpecError> {
        if state.channel_id.trim().is_empty() {
            return Err(VcaTrimSpecError::EmptyChannelId);
        }
        validate_finite(state.base_fader_db, "base_fader_db")?;
        validate_finite(state.existing_auto_db, "existing_auto_db")?;
        validate_finite(state.accumulated_trim_db, "accumulated_trim_db")?;
        if self.channels.contains_key(&state.channel_id) {
            return Err(VcaTrimSpecError::DuplicateChannel(state.channel_id));
        }
        self.channels.insert(state.channel_id.clone(), state);
        Ok(())
    }

    pub fn create_group(
        &mut self,
        group_id: impl Into<String>,
        spill_mode: SpillProtectionMode,
        max_members: usize,
    ) -> Result<(), VcaTrimSpecError> {
        let id = group_id.into();
        if id.trim().is_empty() {
            return Err(VcaTrimSpecError::EmptyGroupId);
        }
        if max_members == 0 {
            return Err(VcaTrimSpecError::InvalidMemberLimit { max_members });
        }
        if self.groups.contains_key(&id) {
            return Err(VcaTrimSpecError::DuplicateGroup(id));
        }
        self.groups.insert(
            id.clone(),
            VcaGroupSpec {
                group_id: id,
                master_trim_db: 0.0,
                master_locked: false,
                spill_mode,
                max_members,
                member_ids: BTreeSet::new(),
            },
        );
        Ok(())
    }

    pub fn assign_channel_to_group(
        &mut self,
        group_id: &str,
        channel_id: &str,
    ) -> Result<(), VcaTrimSpecError> {
        if !self.channels.contains_key(channel_id) {
            return Err(VcaTrimSpecError::ChannelNotFound(channel_id.to_string()));
        }
        if let Some(existing_group) = self.channel_to_group.get(channel_id)
            && existing_group != group_id
        {
            return Err(VcaTrimSpecError::ChannelAlreadyAssigned {
                channel_id: channel_id.to_string(),
                group_id: existing_group.clone(),
            });
        }
        let group = self
            .groups
            .get_mut(group_id)
            .ok_or_else(|| VcaTrimSpecError::GroupNotFound(group_id.to_string()))?;
        if !group.member_ids.contains(channel_id) && group.member_ids.len() >= group.max_members {
            return Err(VcaTrimSpecError::MemberLimitExceeded {
                group_id: group_id.to_string(),
                max_members: group.max_members,
            });
        }
        group.member_ids.insert(channel_id.to_string());
        self.channel_to_group
            .insert(channel_id.to_string(), group_id.to_string());
        Ok(())
    }

    pub fn remove_channel_from_group(
        &mut self,
        group_id: &str,
        channel_id: &str,
    ) -> Result<(), VcaTrimSpecError> {
        let group = self
            .groups
            .get_mut(group_id)
            .ok_or_else(|| VcaTrimSpecError::GroupNotFound(group_id.to_string()))?;
        if group.member_ids.remove(channel_id) {
            self.channel_to_group.remove(channel_id);
        }
        Ok(())
    }

    pub fn set_group_locked(
        &mut self,
        group_id: &str,
        locked: bool,
    ) -> Result<(), VcaTrimSpecError> {
        let group = self
            .groups
            .get_mut(group_id)
            .ok_or_else(|| VcaTrimSpecError::GroupNotFound(group_id.to_string()))?;
        group.master_locked = locked;
        Ok(())
    }

    pub fn set_channel_muted(
        &mut self,
        channel_id: &str,
        muted: bool,
    ) -> Result<(), VcaTrimSpecError> {
        let channel = self
            .channels
            .get_mut(channel_id)
            .ok_or_else(|| VcaTrimSpecError::ChannelNotFound(channel_id.to_string()))?;
        channel.muted = muted;
        Ok(())
    }

    pub fn channel_state(&self, channel_id: &str) -> Result<&ChannelTrimState, VcaTrimSpecError> {
        self.channels
            .get(channel_id)
            .ok_or_else(|| VcaTrimSpecError::ChannelNotFound(channel_id.to_string()))
    }

    pub fn group_spec(&self, group_id: &str) -> Result<&VcaGroupSpec, VcaTrimSpecError> {
        self.groups
            .get(group_id)
            .ok_or_else(|| VcaTrimSpecError::GroupNotFound(group_id.to_string()))
    }

    pub fn effective_channel_db(&self, channel_id: &str) -> Result<f64, VcaTrimSpecError> {
        Ok(self.channel_state(channel_id)?.effective_db())
    }

    pub fn spill_protected_channels(&self) -> BTreeSet<String> {
        self.channels
            .values()
            .filter(|ch| ch.spill_clamped)
            .map(|ch| ch.channel_id.clone())
            .collect()
    }

    pub fn apply_vca_trim_delta(
        &mut self,
        group_id: &str,
        tick: u64,
        delta_db: f64,
    ) -> Result<GroupTrimCommitReport, VcaTrimSpecError> {
        let requested_delta = validate_finite(delta_db, "delta_db")?;
        let (spill_mode, master_locked, member_ids, master_trim_db) = {
            let group = self
                .groups
                .get(group_id)
                .ok_or_else(|| VcaTrimSpecError::GroupNotFound(group_id.to_string()))?;
            (
                group.spill_mode,
                group.master_locked,
                group.member_ids.clone(),
                group.master_trim_db,
            )
        };

        if master_locked || requested_delta == 0.0 {
            return Ok(GroupTrimCommitReport {
                group_id: group_id.to_string(),
                requested_delta_db: requested_delta,
                effective_group_scale: 0.0,
                channel_results: BTreeMap::new(),
                protected_channel_count: 0,
            });
        }

        for member_id in &member_ids {
            if let Some(prev_tick) = self.last_event_tick.get(member_id)
                && tick < *prev_tick
            {
                return Err(VcaTrimSpecError::TimestampRegression {
                    previous_tick: *prev_tick,
                    current_tick: tick,
                });
            }
        }

        let effective_scale = match spill_mode {
            SpillProtectionMode::Clamp => 1.0,
            SpillProtectionMode::Reject => {
                self.check_reject_spill(&member_ids, requested_delta)?;
                1.0
            }
            SpillProtectionMode::ProportionalFold => {
                self.compute_proportional_scale(&member_ids, requested_delta)?
            }
        };

        let applied_group_delta = requested_delta * effective_scale;
        let mut channel_results = BTreeMap::new();
        let mut protected_count = 0usize;
        let mut pending_to_record = Vec::new();

        for member_id in &member_ids {
            let Some(channel) = self.channels.get_mut(member_id) else {
                continue;
            };
            if channel.muted {
                continue;
            }
            let prev_eff = channel.effective_db();
            let req_trim = channel.accumulated_trim_db + requested_delta;
            let req_eff = channel.base_fader_db + channel.existing_auto_db + req_trim;

            let mut target_trim = channel.accumulated_trim_db + applied_group_delta;
            let mut protected = effective_scale < 1.0;

            if target_trim > self.bounds.max_trim_db {
                target_trim = self.bounds.max_trim_db;
                protected = true;
            } else if target_trim < self.bounds.min_trim_db {
                target_trim = self.bounds.min_trim_db;
                protected = true;
            }

            let raw_eff = channel.base_fader_db + channel.existing_auto_db + target_trim;
            if raw_eff > self.bounds.channel_ceiling_db {
                target_trim = self.bounds.channel_ceiling_db
                    - channel.base_fader_db
                    - channel.existing_auto_db;
                protected = true;
            }

            let applied_delta = target_trim - channel.accumulated_trim_db;
            channel.accumulated_trim_db = target_trim;
            let applied_eff = channel.effective_db();
            let overflow_delta = req_eff - applied_eff;
            if protected {
                channel.spill_clamped = true;
                protected_count += 1;
            }

            channel_results.insert(
                member_id.clone(),
                ChannelApplicationResult {
                    channel_id: member_id.clone(),
                    previous_effective_db: prev_eff,
                    requested_effective_db: req_eff,
                    applied_effective_db: applied_eff,
                    applied_trim_db: target_trim,
                    overflow_delta_db: overflow_delta,
                    protected,
                },
            );

            pending_to_record.push(TrimWriteEvent {
                tick,
                channel_id: member_id.clone(),
                delta_db: applied_delta,
                source_group_id: Some(group_id.to_string()),
            });
        }

        if let Some(group) = self.groups.get_mut(group_id) {
            let next_master = (master_trim_db + applied_group_delta).clamp(
                self.bounds.group_master_floor_db,
                self.bounds.group_master_ceiling_db,
            );
            group.master_trim_db = next_master;
        }

        for event in pending_to_record {
            self.record_channel_trim_event(event)?;
        }

        Ok(GroupTrimCommitReport {
            group_id: group_id.to_string(),
            requested_delta_db: requested_delta,
            effective_group_scale: effective_scale,
            channel_results,
            protected_channel_count: protected_count,
        })
    }

    fn check_reject_spill(
        &self,
        member_ids: &BTreeSet<String>,
        requested_delta: f64,
    ) -> Result<(), VcaTrimSpecError> {
        for member_id in member_ids {
            let Some(channel) = self.channels.get(member_id) else {
                continue;
            };
            if channel.muted {
                continue;
            }
            let req_trim = channel.accumulated_trim_db + requested_delta;
            if req_trim > self.bounds.max_trim_db {
                return Err(VcaTrimSpecError::TrimRangeExceeded {
                    channel_id: member_id.clone(),
                    requested_db_x100: to_x100(req_trim),
                    bound_db_x100: to_x100(self.bounds.max_trim_db),
                });
            }
            if req_trim < self.bounds.min_trim_db {
                return Err(VcaTrimSpecError::TrimRangeExceeded {
                    channel_id: member_id.clone(),
                    requested_db_x100: to_x100(req_trim),
                    bound_db_x100: to_x100(self.bounds.min_trim_db),
                });
            }
            let req_eff = channel.base_fader_db + channel.existing_auto_db + req_trim;
            if req_eff > self.bounds.channel_ceiling_db {
                return Err(VcaTrimSpecError::SpillProtectionTriggered {
                    channel_id: member_id.clone(),
                    requested_db_x100: to_x100(req_eff),
                    ceiling_db_x100: to_x100(self.bounds.channel_ceiling_db),
                });
            }
        }
        Ok(())
    }

    fn compute_proportional_scale(
        &self,
        member_ids: &BTreeSet<String>,
        requested_delta: f64,
    ) -> Result<f64, VcaTrimSpecError> {
        let mut scale = 1.0_f64;
        for member_id in member_ids {
            let Some(channel) = self.channels.get(member_id) else {
                continue;
            };
            if channel.muted {
                continue;
            }
            if requested_delta > 0.0 {
                let trim_headroom =
                    (self.bounds.max_trim_db - channel.accumulated_trim_db).max(0.0);
                let ceil_headroom =
                    (self.bounds.channel_ceiling_db - channel.effective_db()).max(0.0);
                let allowed = trim_headroom.min(ceil_headroom);
                let member_scale = (allowed / requested_delta).clamp(0.0, 1.0);
                scale = scale.min(member_scale);
            } else if requested_delta < 0.0 {
                let trim_room = (channel.accumulated_trim_db - self.bounds.min_trim_db).max(0.0);
                let member_scale = (trim_room / (-requested_delta)).clamp(0.0, 1.0);
                scale = scale.min(member_scale);
            }
        }
        Ok(scale)
    }

    pub fn record_channel_trim_event(
        &mut self,
        event: TrimWriteEvent,
    ) -> Result<(), VcaTrimSpecError> {
        if event.channel_id.trim().is_empty() {
            return Err(VcaTrimSpecError::EmptyChannelId);
        }
        validate_finite(event.delta_db, "delta_db")?;
        if let Some(prev_tick) = self.last_event_tick.get(&event.channel_id)
            && event.tick < *prev_tick
        {
            return Err(VcaTrimSpecError::TimestampRegression {
                previous_tick: *prev_tick,
                current_tick: event.tick,
            });
        }
        self.last_event_tick
            .insert(event.channel_id.clone(), event.tick);
        let queue = self
            .pending_events
            .entry(event.channel_id.clone())
            .or_default();
        if self.coalesce_policy.max_pending_events > 0
            && queue.len() >= self.coalesce_policy.max_pending_events
            && let Some(last) = queue.last_mut()
        {
            last.delta_db += event.delta_db;
            last.tick = event.tick;
            return Ok(());
        }
        queue.push(event);
        Ok(())
    }

    pub fn flush_coalesced_writeback(&mut self) -> BTreeMap<String, Vec<CoalescedWritePoint>> {
        let mut output = BTreeMap::new();
        let policy = &self.coalesce_policy;

        for (channel_id, events) in std::mem::take(&mut self.pending_events) {
            if events.is_empty() {
                continue;
            }
            let total_events = events.len();
            let mut merged = Vec::new();
            let mut iter = events.into_iter().enumerate();
            let Some((_, first)) = iter.next() else {
                continue;
            };
            let mut current = CoalescedWritePoint {
                start_tick: first.tick,
                end_tick: first.tick,
                channel_id: channel_id.clone(),
                accumulated_delta_db: first.delta_db,
                source_count: 1,
                preserved_boundary: policy.preserve_boundary_points,
            };

            for (idx, event) in iter {
                let is_last = idx + 1 == total_events;
                let within_window =
                    event.tick.saturating_sub(current.start_tick) <= policy.window_ticks;
                if within_window {
                    current.end_tick = event.tick;
                    current.accumulated_delta_db += event.delta_db;
                    current.source_count += 1;
                    if is_last && policy.preserve_boundary_points {
                        current.preserved_boundary = true;
                    }
                } else {
                    if current.preserved_boundary
                        || current.accumulated_delta_db.abs() >= policy.min_delta_db
                    {
                        merged.push(current);
                    }
                    current = CoalescedWritePoint {
                        start_tick: event.tick,
                        end_tick: event.tick,
                        channel_id: channel_id.clone(),
                        accumulated_delta_db: event.delta_db,
                        source_count: 1,
                        preserved_boundary: is_last && policy.preserve_boundary_points,
                    };
                }
            }

            if current.preserved_boundary
                || current.accumulated_delta_db.abs() >= policy.min_delta_db
            {
                merged.push(current);
            }

            if !merged.is_empty() {
                output.insert(channel_id, merged);
            }
        }

        output
    }
}

#[cfg(test)]
mod tests;
