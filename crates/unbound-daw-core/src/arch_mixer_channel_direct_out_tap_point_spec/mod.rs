use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DirectOutTapPoint {
    PreInsert,
    PreEq,
    PreFader,
    PostFader,
    PostPan,
}

impl DirectOutTapPoint {
    pub fn stage_order(self) -> u8 {
        match self {
            Self::PreInsert => 0,
            Self::PreEq => 1,
            Self::PreFader => 2,
            Self::PostFader => 3,
            Self::PostPan => 4,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::PreInsert => "插入前",
            Self::PreEq => "均衡前",
            Self::PreFader => "推子前",
            Self::PostFader => "推子后",
            Self::PostPan => "声像后",
        }
    }

    pub fn includes_insert(self) -> bool {
        self.stage_order() >= Self::PreEq.stage_order()
    }

    pub fn includes_eq(self) -> bool {
        self.stage_order() >= Self::PreFader.stage_order()
    }

    pub fn includes_fader(self) -> bool {
        self.stage_order() >= Self::PostFader.stage_order()
    }

    pub fn includes_pan(self) -> bool {
        self == Self::PostPan
    }

    pub fn requires_stereo_bus(self) -> bool {
        self == Self::PostPan
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DirectOutMuteLinkPolicy {
    FollowMute,
    Independent,
}

impl DirectOutMuteLinkPolicy {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::FollowMute => "跟随静音",
            Self::Independent => "独立静音",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DirectOutSummingMode {
    Exclusive,
    MultiSumming,
}

impl DirectOutSummingMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Exclusive => "单选独占",
            Self::MultiSumming => "并行汇总",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DirectOutRouteTarget {
    pub target_id: String,
    pub bus_channels: u8,
    pub trim_db: f32,
    pub enabled: bool,
    pub allow_trim_override: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChannelSignalState {
    pub channel_id: String,
    pub channel_muted: bool,
    pub channel_soloed: bool,
    pub any_other_soloed: bool,
    pub fader_db: f32,
    pub pan: f32,
    pub insert_active: bool,
    pub eq_active: bool,
    pub available_max_stage: DirectOutTapPoint,
    pub solo_safe: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DirectOutSpec {
    pub channel_id: String,
    pub tap_point: DirectOutTapPoint,
    pub mute_link: DirectOutMuteLinkPolicy,
    pub summing_mode: DirectOutSummingMode,
    pub channel_trim_db: f32,
    pub min_trim_db: f32,
    pub max_trim_db: f32,
    pub targets: Vec<DirectOutRouteTarget>,
    pub max_parallel_targets: usize,
    pub max_combined_trim_db: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub enum DirectOutSpecError {
    EmptyChannelId,
    ChannelIdMismatch {
        spec_channel_id: String,
        state_channel_id: String,
    },
    MissingChannelState {
        channel_id: String,
    },
    DuplicateChannelSpec {
        channel_id: String,
    },
    EmptyTargetId {
        index: usize,
    },
    DuplicateTargetId {
        target_id: String,
    },
    InvalidTrimRange {
        min_db: f32,
        max_db: f32,
    },
    InvalidCombinedTrimLimit {
        limit_db: f32,
    },
    ChannelTrimOutOfRange {
        trim_db: f32,
        min_db: f32,
        max_db: f32,
    },
    TargetTrimOutOfRange {
        target_id: String,
        trim_db: f32,
        min_db: f32,
        max_db: f32,
    },
    NonFiniteSignalValue {
        field: &'static str,
    },
    PanOutOfRange {
        pan: f32,
    },
    InvalidBusChannelCount {
        target_id: String,
        bus_channels: u8,
    },
    TapPointUnavailable {
        requested: DirectOutTapPoint,
        max_available: DirectOutTapPoint,
    },
    PostPanRequiresStereoTarget {
        target_id: String,
        bus_channels: u8,
    },
    ExclusiveModeMultipleActiveTargets {
        active_count: usize,
    },
    InvalidParallelLimit,
    ParallelTargetLimitExceeded {
        active_count: usize,
        limit: usize,
    },
    TrimConflictInExclusiveMode {
        target_id: String,
        channel_trim_db: f32,
        target_trim_db: f32,
    },
    CombinedTrimExceedsLimit {
        target_id: String,
        combined_db: f32,
        limit_db: f32,
    },
    MultiSummingHeadroomConflict {
        active_count: usize,
        total_linear_gain: f32,
        max_linear_gain: f32,
    },
}

impl fmt::Display for DirectOutSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyChannelId => write!(f, "通道标识不能为空"),
            Self::ChannelIdMismatch {
                spec_channel_id,
                state_channel_id,
            } => write!(
                f,
                "直出规范通道标识（{spec_channel_id}）与通道状态标识（{state_channel_id}）不一致"
            ),
            Self::MissingChannelState { channel_id } => {
                write!(f, "缺少通道（{channel_id}）的信号状态数据")
            }
            Self::DuplicateChannelSpec { channel_id } => {
                write!(f, "通道（{channel_id}）存在重复的直出规范配置")
            }
            Self::EmptyTargetId { index } => {
                write!(f, "第 {index} 个直出目标标识不能为空")
            }
            Self::DuplicateTargetId { target_id } => {
                write!(f, "直出目标标识（{target_id}）重复")
            }
            Self::InvalidTrimRange { min_db, max_db } => {
                write!(
                    f,
                    "直出微调增益范围无效：最小值 {min_db:.2} dB，最大值 {max_db:.2} dB"
                )
            }
            Self::InvalidCombinedTrimLimit { limit_db } => {
                write!(f, "组合微调增益上限无效：{limit_db:.2} dB")
            }
            Self::ChannelTrimOutOfRange {
                trim_db,
                min_db,
                max_db,
            } => write!(
                f,
                "通道直出微调增益 {trim_db:.2} dB 超出允许范围 [{min_db:.2}, {max_db:.2}] dB"
            ),
            Self::TargetTrimOutOfRange {
                target_id,
                trim_db,
                min_db,
                max_db,
            } => write!(
                f,
                "目标（{target_id}）微调增益 {trim_db:.2} dB 超出允许范围 [{min_db:.2}, {max_db:.2}] dB"
            ),
            Self::NonFiniteSignalValue { field } => {
                write!(f, "信号参数字段（{field}）必须为有限数值")
            }
            Self::PanOutOfRange { pan } => {
                write!(f, "通道声像值 {pan:.3} 超出有效范围 [-1.0, 1.0]")
            }
            Self::InvalidBusChannelCount {
                target_id,
                bus_channels,
            } => write!(
                f,
                "目标（{target_id}）总线声道数无效：{bus_channels}，必须为 1 至 64 之间"
            ),
            Self::TapPointUnavailable {
                requested,
                max_available,
            } => write!(
                f,
                "直出抽头位置（{}）不可用，当前通道最高可用抽头位置为（{}）",
                requested.label_zh(),
                max_available.label_zh()
            ),
            Self::PostPanRequiresStereoTarget {
                target_id,
                bus_channels,
            } => write!(
                f,
                "声像后直出目标（{target_id}）至少需要双声道总线，当前声道数为 {bus_channels}"
            ),
            Self::ExclusiveModeMultipleActiveTargets { active_count } => write!(
                f,
                "单选独占模式下仅允许启用 1 个直出目标，当前已启用 {active_count} 个"
            ),
            Self::InvalidParallelLimit => {
                write!(f, "并行汇总模式的目标数量上限必须至少为 1")
            }
            Self::ParallelTargetLimitExceeded {
                active_count,
                limit,
            } => write!(
                f,
                "并行汇总模式启用目标数（{active_count}）超过上限（{limit}）"
            ),
            Self::TrimConflictInExclusiveMode {
                target_id,
                channel_trim_db,
                target_trim_db,
            } => write!(
                f,
                "单选独占模式下目标（{target_id}）微调增益（{target_trim_db:.2} dB）与通道微调增益（{channel_trim_db:.2} dB）冲突且未允许覆盖"
            ),
            Self::CombinedTrimExceedsLimit {
                target_id,
                combined_db,
                limit_db,
            } => write!(
                f,
                "目标（{target_id}）叠加微调增益 {combined_db:.2} dB 超过安全上限 {limit_db:.2} dB"
            ),
            Self::MultiSummingHeadroomConflict {
                active_count,
                total_linear_gain,
                max_linear_gain,
            } => write!(
                f,
                "并行汇总模式下 {active_count} 个活动目标的线性总增益 {total_linear_gain:.3} 超过余量上限 {max_linear_gain:.3}"
            ),
        }
    }
}

impl Error for DirectOutSpecError {}

#[derive(Debug, Clone, PartialEq)]
pub struct DirectOutRouteEvaluation {
    pub target_id: String,
    pub effective_muted: bool,
    pub applied_fader_db: f32,
    pub applied_pan: f32,
    pub effective_trim_db: f32,
    pub effective_gain_db: f32,
    pub effective_linear_gain: f32,
    pub muted_reason: Option<&'static str>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DirectOutPlanReport {
    pub channel_id: String,
    pub tap_point: DirectOutTapPoint,
    pub mute_link: DirectOutMuteLinkPolicy,
    pub summing_mode: DirectOutSummingMode,
    pub channel_silenced_by_mute_or_solo: bool,
    pub active_target_count: usize,
    pub total_linear_gain: f32,
    pub routes: BTreeMap<String, DirectOutRouteEvaluation>,
    pub warnings: Vec<String>,
}

pub fn db_to_linear(db: f32) -> f32 {
    if !db.is_finite() {
        return 0.0;
    }
    if db <= -120.0 {
        return 0.0;
    }
    10.0_f32.powf(db / 20.0)
}

pub fn validate_tap_point(
    requested: DirectOutTapPoint,
    state: &ChannelSignalState,
) -> Result<(), DirectOutSpecError> {
    if requested.stage_order() > state.available_max_stage.stage_order() {
        return Err(DirectOutSpecError::TapPointUnavailable {
            requested,
            max_available: state.available_max_stage,
        });
    }
    Ok(())
}

pub fn compute_effective_mute(
    policy: DirectOutMuteLinkPolicy,
    state: &ChannelSignalState,
) -> (bool, Option<&'static str>) {
    let silenced_by_other_solo =
        state.any_other_soloed && !state.channel_soloed && !state.solo_safe;
    match policy {
        DirectOutMuteLinkPolicy::FollowMute => {
            if state.channel_muted {
                (true, Some("跟随通道静音"))
            } else if silenced_by_other_solo {
                (true, Some("其他通道独奏导致静音"))
            } else {
                (false, None)
            }
        }
        DirectOutMuteLinkPolicy::Independent => (false, None),
    }
}

pub fn validate_direct_out_spec(
    spec: &DirectOutSpec,
    state: &ChannelSignalState,
) -> Result<DirectOutPlanReport, DirectOutSpecError> {
    if spec.channel_id.trim().is_empty() {
        return Err(DirectOutSpecError::EmptyChannelId);
    }
    if spec.channel_id != state.channel_id {
        return Err(DirectOutSpecError::ChannelIdMismatch {
            spec_channel_id: spec.channel_id.clone(),
            state_channel_id: state.channel_id.clone(),
        });
    }
    if !spec.channel_trim_db.is_finite() {
        return Err(DirectOutSpecError::NonFiniteSignalValue {
            field: "channel_trim_db",
        });
    }
    if !spec.min_trim_db.is_finite() {
        return Err(DirectOutSpecError::NonFiniteSignalValue {
            field: "min_trim_db",
        });
    }
    if !spec.max_trim_db.is_finite() {
        return Err(DirectOutSpecError::NonFiniteSignalValue {
            field: "max_trim_db",
        });
    }
    if !spec.max_combined_trim_db.is_finite() {
        return Err(DirectOutSpecError::NonFiniteSignalValue {
            field: "max_combined_trim_db",
        });
    }
    if !state.fader_db.is_finite() {
        return Err(DirectOutSpecError::NonFiniteSignalValue { field: "fader_db" });
    }
    if !state.pan.is_finite() {
        return Err(DirectOutSpecError::NonFiniteSignalValue { field: "pan" });
    }
    if state.pan < -1.0 || state.pan > 1.0 {
        return Err(DirectOutSpecError::PanOutOfRange { pan: state.pan });
    }
    if spec.min_trim_db > spec.max_trim_db {
        return Err(DirectOutSpecError::InvalidTrimRange {
            min_db: spec.min_trim_db,
            max_db: spec.max_trim_db,
        });
    }
    if spec.max_combined_trim_db < 0.0
        || spec.max_combined_trim_db > spec.max_trim_db.max(0.0) + 24.0
    {
        return Err(DirectOutSpecError::InvalidCombinedTrimLimit {
            limit_db: spec.max_combined_trim_db,
        });
    }
    if spec.channel_trim_db < spec.min_trim_db || spec.channel_trim_db > spec.max_trim_db {
        return Err(DirectOutSpecError::ChannelTrimOutOfRange {
            trim_db: spec.channel_trim_db,
            min_db: spec.min_trim_db,
            max_db: spec.max_trim_db,
        });
    }
    if spec.max_parallel_targets == 0 {
        return Err(DirectOutSpecError::InvalidParallelLimit);
    }

    validate_tap_point(spec.tap_point, state)?;

    let mut seen_targets = BTreeSet::new();
    let mut active_count = 0usize;
    for (index, target) in spec.targets.iter().enumerate() {
        if target.target_id.trim().is_empty() {
            return Err(DirectOutSpecError::EmptyTargetId { index });
        }
        if !seen_targets.insert(target.target_id.clone()) {
            return Err(DirectOutSpecError::DuplicateTargetId {
                target_id: target.target_id.clone(),
            });
        }
        if !target.trim_db.is_finite() {
            return Err(DirectOutSpecError::NonFiniteSignalValue {
                field: "target.trim_db",
            });
        }
        if target.trim_db < spec.min_trim_db || target.trim_db > spec.max_trim_db {
            return Err(DirectOutSpecError::TargetTrimOutOfRange {
                target_id: target.target_id.clone(),
                trim_db: target.trim_db,
                min_db: spec.min_trim_db,
                max_db: spec.max_trim_db,
            });
        }
        if target.bus_channels == 0 || target.bus_channels > 64 {
            return Err(DirectOutSpecError::InvalidBusChannelCount {
                target_id: target.target_id.clone(),
                bus_channels: target.bus_channels,
            });
        }
        if target.enabled {
            active_count += 1;
            if spec.tap_point.requires_stereo_bus() && target.bus_channels < 2 {
                return Err(DirectOutSpecError::PostPanRequiresStereoTarget {
                    target_id: target.target_id.clone(),
                    bus_channels: target.bus_channels,
                });
            }
        }
    }

    match spec.summing_mode {
        DirectOutSummingMode::Exclusive => {
            if active_count > 1 {
                return Err(DirectOutSpecError::ExclusiveModeMultipleActiveTargets {
                    active_count,
                });
            }
        }
        DirectOutSummingMode::MultiSumming => {
            if active_count > spec.max_parallel_targets {
                return Err(DirectOutSpecError::ParallelTargetLimitExceeded {
                    active_count,
                    limit: spec.max_parallel_targets,
                });
            }
        }
    }

    let (channel_silenced, muted_reason) = compute_effective_mute(spec.mute_link, state);
    let applied_fader_db = if spec.tap_point.includes_fader() {
        state.fader_db
    } else {
        0.0
    };
    let applied_pan = if spec.tap_point.includes_pan() {
        state.pan
    } else {
        0.0
    };

    let mut warnings = Vec::new();
    if spec.tap_point.includes_insert() && !state.insert_active {
        warnings.push("当前抽头位于插入效果之后，但通道插入效果未启用".to_string());
    }
    if spec.tap_point.includes_eq() && !state.eq_active {
        warnings.push("当前抽头位于均衡器之后，但通道均衡器未启用".to_string());
    }
    if spec.mute_link == DirectOutMuteLinkPolicy::Independent
        && (state.channel_muted
            || (state.any_other_soloed && !state.channel_soloed && !state.solo_safe))
    {
        warnings.push("通道已静音或被独奏抑制，但直出处于独立静音模式仍将输出信号".to_string());
    }

    let mut routes = BTreeMap::new();
    let mut total_linear_gain = 0.0_f32;
    for target in &spec.targets {
        let effective_trim_db = if spec.summing_mode == DirectOutSummingMode::Exclusive {
            if target.enabled
                && !target.allow_trim_override
                && target.trim_db.abs() > f32::EPSILON
                && spec.channel_trim_db.abs() > f32::EPSILON
                && (target.trim_db - spec.channel_trim_db).abs() > f32::EPSILON
            {
                return Err(DirectOutSpecError::TrimConflictInExclusiveMode {
                    target_id: target.target_id.clone(),
                    channel_trim_db: spec.channel_trim_db,
                    target_trim_db: target.trim_db,
                });
            }
            if target.allow_trim_override && target.trim_db.abs() > f32::EPSILON {
                target.trim_db
            } else {
                spec.channel_trim_db + target.trim_db
            }
        } else {
            spec.channel_trim_db + target.trim_db
        };

        if target.enabled && effective_trim_db > spec.max_combined_trim_db {
            return Err(DirectOutSpecError::CombinedTrimExceedsLimit {
                target_id: target.target_id.clone(),
                combined_db: effective_trim_db,
                limit_db: spec.max_combined_trim_db,
            });
        }

        let (effective_muted, reason) = if !target.enabled {
            (true, Some("目标路由已禁用"))
        } else if channel_silenced {
            (true, muted_reason)
        } else {
            (false, None)
        };

        let effective_gain_db = applied_fader_db + effective_trim_db;
        let effective_linear_gain = if effective_muted {
            0.0
        } else {
            db_to_linear(effective_gain_db)
        };

        if !effective_muted {
            total_linear_gain += effective_linear_gain;
        }

        routes.insert(
            target.target_id.clone(),
            DirectOutRouteEvaluation {
                target_id: target.target_id.clone(),
                effective_muted,
                applied_fader_db,
                applied_pan,
                effective_trim_db,
                effective_gain_db,
                effective_linear_gain,
                muted_reason: reason,
            },
        );
    }

    if spec.summing_mode == DirectOutSummingMode::MultiSumming && active_count > 1 {
        let max_linear_gain = db_to_linear(spec.max_combined_trim_db) * 2.0;
        if total_linear_gain > max_linear_gain {
            return Err(DirectOutSpecError::MultiSummingHeadroomConflict {
                active_count,
                total_linear_gain,
                max_linear_gain,
            });
        }
    }

    Ok(DirectOutPlanReport {
        channel_id: spec.channel_id.clone(),
        tap_point: spec.tap_point,
        mute_link: spec.mute_link,
        summing_mode: spec.summing_mode,
        channel_silenced_by_mute_or_solo: channel_silenced,
        active_target_count: active_count,
        total_linear_gain,
        routes,
        warnings,
    })
}

pub fn summarize_direct_out_matrix(
    specs: &[DirectOutSpec],
    states: &BTreeMap<String, ChannelSignalState>,
) -> Result<BTreeMap<String, DirectOutPlanReport>, DirectOutSpecError> {
    let mut reports = BTreeMap::new();
    for spec in specs {
        if reports.contains_key(&spec.channel_id) {
            return Err(DirectOutSpecError::DuplicateChannelSpec {
                channel_id: spec.channel_id.clone(),
            });
        }
        let state = states.get(&spec.channel_id).ok_or_else(|| {
            DirectOutSpecError::MissingChannelState {
                channel_id: spec.channel_id.clone(),
            }
        })?;
        let report = validate_direct_out_spec(spec, state)?;
        reports.insert(spec.channel_id.clone(), report);
    }
    Ok(reports)
}

#[cfg(test)]
mod tests;
