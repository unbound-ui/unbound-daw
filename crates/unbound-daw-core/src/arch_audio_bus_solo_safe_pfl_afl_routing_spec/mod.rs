use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt;

#[cfg(test)]
mod tests;

const MIN_GAIN_DB: i32 = -12000;
const MAX_GAIN_DB: i32 = 2400;
const MIN_DIM_DB: i32 = -6000;
const MAX_DIM_DB: i32 = 0;
const MIN_PAN: i32 = -100;
const MAX_PAN: i32 = 100;
const MIN_TRIM_DB: i32 = -4800;
const MAX_TRIM_DB: i32 = 2400;
const MIN_CEILING_DB: i32 = -1200;
const MAX_CEILING_DB: i32 = 1200;
const SILENCE_DB: i32 = -11900;
const MIN_SR: u32 = 8000;
const MAX_SR: u32 = 384000;
const MIN_BLOCK: usize = 16;
const MAX_BLOCK: usize = 16384;
const HALF_PI: f64 = core::f64::consts::FRAC_PI_2;
const INV_SQRT_2: f64 = core::f64::consts::FRAC_1_SQRT_2;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub struct BusNodeId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub struct SoloBusId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub struct RouteEdgeId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub struct SnapshotId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub struct AuditEventId(pub u64);

impl fmt::Display for BusNodeId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "母线#{}", self.0)
    }
}

impl fmt::Display for SoloBusId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "独奏总线#{}", self.0)
    }
}

impl fmt::Display for RouteEdgeId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "路由边#{}", self.0)
    }
}

impl fmt::Display for SnapshotId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "快照#{}", self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BusKind {
    AudioTrack,
    InstrumentTrack,
    AuxFxReturn,
    SubgroupBus,
    VcaMaster,
    MasterOut,
    ListenBus,
    ControlRoom,
}

impl BusKind {
    pub fn is_fx_return(self) -> bool {
        self == Self::AuxFxReturn
    }
    pub fn is_master(self) -> bool {
        self == Self::MasterOut
    }
    pub fn is_vca(self) -> bool {
        self == Self::VcaMaster
    }
    pub fn is_monitoring(self) -> bool {
        matches!(self, Self::ListenBus | Self::ControlRoom)
    }
    pub fn can_carry_audio(self) -> bool {
        self != Self::VcaMaster
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::AudioTrack => "音频轨道",
            Self::InstrumentTrack => "乐器轨道",
            Self::AuxFxReturn => "效果返回母线",
            Self::SubgroupBus => "编组母线",
            Self::VcaMaster => "VCA控制母线",
            Self::MasterOut => "主输出母线",
            Self::ListenBus => "监听独奏总线",
            Self::ControlRoom => "控制室母线",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SoloMode {
    Sip,
    Pfl,
    Afl,
    ExclusiveSip,
}

impl SoloMode {
    pub fn code(self) -> u8 {
        match self {
            Self::Sip => 0,
            Self::Pfl => 1,
            Self::Afl => 2,
            Self::ExclusiveSip => 3,
        }
    }
    pub fn is_destructive_main(self) -> bool {
        matches!(self, Self::Sip | Self::ExclusiveSip)
    }
    pub fn uses_listen_bus(self) -> bool {
        matches!(self, Self::Pfl | Self::Afl)
    }
    pub fn default_tap_point(self) -> FaderTapPoint {
        match self {
            Self::Pfl => FaderTapPoint::PostInsertPreFader,
            Self::Afl => FaderTapPoint::PostFaderPostPan,
            Self::Sip | Self::ExclusiveSip => FaderTapPoint::PostMute,
        }
    }
    pub fn is_tap_compatible(self, tap: FaderTapPoint) -> bool {
        match self {
            Self::Pfl => matches!(
                tap,
                FaderTapPoint::PreInsertPreFader | FaderTapPoint::PostInsertPreFader
            ),
            Self::Afl => matches!(
                tap,
                FaderTapPoint::PostFaderPrePan
                    | FaderTapPoint::PostFaderPostPan
                    | FaderTapPoint::PostMute
            ),
            Self::Sip | Self::ExclusiveSip => true,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Sip => "原位独奏SIP",
            Self::Pfl => "推子前监听PFL",
            Self::Afl => "推子后监听AFL",
            Self::ExclusiveSip => "排他原位独奏",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SoloSafePolicy {
    Disabled,
    ManualLocked,
    AutoProtectedFxReturn,
    AutoProtectedMaster,
    AutoProtectedListenBus,
    TemporaryBypass,
}

impl SoloSafePolicy {
    pub fn is_protected(self) -> bool {
        matches!(
            self,
            Self::ManualLocked
                | Self::AutoProtectedFxReturn
                | Self::AutoProtectedMaster
                | Self::AutoProtectedListenBus
        )
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Disabled => "未保护",
            Self::ManualLocked => "手动锁定保护",
            Self::AutoProtectedFxReturn => "效果返回自动保护",
            Self::AutoProtectedMaster => "主输出自动保护",
            Self::AutoProtectedListenBus => "监听总线自动保护",
            Self::TemporaryBypass => "临时旁路保护",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FaderTapPoint {
    PreInsertPreFader,
    PostInsertPreFader,
    PostFaderPrePan,
    PostFaderPostPan,
    PostMute,
}

impl FaderTapPoint {
    pub fn code(self) -> u8 {
        match self {
            Self::PreInsertPreFader => 0,
            Self::PostInsertPreFader => 1,
            Self::PostFaderPrePan => 2,
            Self::PostFaderPostPan => 3,
            Self::PostMute => 4,
        }
    }
    pub fn includes_fader(self) -> bool {
        matches!(
            self,
            Self::PostFaderPrePan | Self::PostFaderPostPan | Self::PostMute
        )
    }
    pub fn includes_pan(self) -> bool {
        matches!(self, Self::PostFaderPostPan | Self::PostMute)
    }
    pub fn includes_mute(self) -> bool {
        self == Self::PostMute
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::PreInsertPreFader => "插入前推子前",
            Self::PostInsertPreFader => "插入后推子前",
            Self::PostFaderPrePan => "推子后声像前",
            Self::PostFaderPostPan => "推子后声像后",
            Self::PostMute => "静音门控后",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MuteReason {
    UserMute,
    SoloInPlaceImplicit,
    ParentBusMuted,
    VcaMuted,
    SafetyClamp,
}

impl MuteReason {
    pub fn label(self) -> &'static str {
        match self {
            Self::UserMute => "用户手动静音",
            Self::SoloInPlaceImplicit => "原位独奏隐式静音",
            Self::ParentBusMuted => "上级编组静音",
            Self::VcaMuted => "VCA控制静音",
            Self::SafetyClamp => "安全限幅保护",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ListenBusRouteMode {
    ControlRoomDim,
    ControlRoomSwitch,
    DedicatedPhones,
    DualCueAndRoom,
}

impl ListenBusRouteMode {
    pub fn dims_main_in_room(self) -> bool {
        self == Self::ControlRoomDim
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::ControlRoomDim => "控制室衰减叠加",
            Self::ControlRoomSwitch => "控制室硬切换",
            Self::DedicatedPhones => "独立耳机监听",
            Self::DualCueAndRoom => "监听室与耳机双路",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RoutingEdgeKind {
    MainFeed,
    AuxSendPreFader,
    AuxSendPostFader,
    SubgroupFeed,
    VcaControl,
    PflTap,
    AflTap,
    SoloBusSum,
}

impl RoutingEdgeKind {
    pub fn is_audio_edge(self) -> bool {
        self != Self::VcaControl
    }
    pub fn is_aux_send(self) -> bool {
        matches!(self, Self::AuxSendPreFader | Self::AuxSendPostFader)
    }
    pub fn default_tap(self) -> FaderTapPoint {
        match self {
            Self::AuxSendPreFader | Self::PflTap => FaderTapPoint::PostInsertPreFader,
            Self::AuxSendPostFader | Self::AflTap => FaderTapPoint::PostFaderPostPan,
            Self::MainFeed | Self::SubgroupFeed | Self::SoloBusSum => FaderTapPoint::PostMute,
            Self::VcaControl => FaderTapPoint::PostFaderPrePan,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::MainFeed => "主输出馈送",
            Self::AuxSendPreFader => "推子前辅助发送",
            Self::AuxSendPostFader => "推子后辅助发送",
            Self::SubgroupFeed => "编组馈送",
            Self::VcaControl => "VCA控制链路",
            Self::PflTap => "PFL推子前抽头",
            Self::AflTap => "AFL推子后抽头",
            Self::SoloBusSum => "独奏总线汇合",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AuditEventKind {
    SoloActivated,
    SoloCleared,
    SoloModeSwitched,
    SoloSafeUpdated,
    ListenTapAttached,
    ListenTapDetached,
    DimStateChanged,
    MeterFrameComputed,
    TopologyValidated,
    SnapshotSaved,
    SnapshotRestored,
    SafetyClampTriggered,
    ExclusiveOverride,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RoutingSpecError {
    EmptyBusName,
    EmptySoloBusName,
    EmptySnapshotLabel,
    DuplicateBusId(u64),
    UnknownBusId(u64),
    DuplicateRouteEdgeId(u64),
    UnknownRouteEdgeId(u64),
    DuplicateSoloBusId(u64),
    UnknownSoloBusId(u64),
    SelfLoopForbidden(u64),
    CycleDetected {
        from: u64,
        to: u64,
    },
    BusLimitExceeded {
        limit: usize,
    },
    EdgeLimitExceeded {
        limit: usize,
    },
    SoloBusLimitExceeded {
        limit: usize,
    },
    MasterCannotBeRemoved(u64),
    InvalidGainDb(i32),
    InvalidDimAttenuationDb(i32),
    InvalidPan(i32),
    InvalidTrimDb(i32),
    InvalidSafetyCeilingDb(i32),
    InvalidSampleRate(u32),
    InvalidBlockSize(usize),
    SnapshotNotFound(u64),
    SnapshotLimitExceeded {
        limit: usize,
    },
    InvalidTapPointForMode {
        mode_code: u8,
        tap_code: u8,
    },
    SoloSafeConflict {
        bus_id: u64,
        reason: String,
    },
    VcaCannotHaveAudioTap(u64),
    ControlRoomCannotSolo(u64),
    IncompatibleBusKindForSoloBus(u64),
    EmptyListenTargets,
    SampleLengthMismatch {
        target_len: usize,
        actual_len: usize,
    },
    NonFiniteSampleDetected {
        bus_id: u64,
        frame: usize,
    },
    RouteAlreadyExists {
        source: u64,
        target: u64,
    },
}

impl fmt::Display for RoutingSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyBusName => write!(f, "母线名称不能为空"),
            Self::EmptySoloBusName => write!(f, "独奏总线名称不能为空"),
            Self::EmptySnapshotLabel => write!(f, "快照标签不能为空"),
            Self::DuplicateBusId(id) => write!(f, "母线标识重复：{}", id),
            Self::UnknownBusId(id) => write!(f, "未找到母线标识：{}", id),
            Self::DuplicateRouteEdgeId(id) => write!(f, "路由边标识重复：{}", id),
            Self::UnknownRouteEdgeId(id) => write!(f, "未找到路由边标识：{}", id),
            Self::DuplicateSoloBusId(id) => write!(f, "独奏总线标识重复：{}", id),
            Self::UnknownSoloBusId(id) => write!(f, "未找到独奏总线标识：{}", id),
            Self::SelfLoopForbidden(id) => write!(f, "禁止母线自环连接：{}", id),
            Self::CycleDetected { from, to } => write!(f, "检测到路由环路：{} -> {}", from, to),
            Self::BusLimitExceeded { limit } => write!(f, "母线数量超过上限：{}", limit),
            Self::EdgeLimitExceeded { limit } => write!(f, "路由边数量超过上限：{}", limit),
            Self::SoloBusLimitExceeded { limit } => write!(f, "独奏总线数量超过上限：{}", limit),
            Self::MasterCannotBeRemoved(id) => write!(f, "主输出母线禁止移除：{}", id),
            Self::InvalidGainDb(db) => write!(f, "增益超出范围：{}", db),
            Self::InvalidDimAttenuationDb(db) => write!(f, "衰减超出范围：{}", db),
            Self::InvalidPan(pan) => write!(f, "声像超出范围：{}", pan),
            Self::InvalidTrimDb(db) => write!(f, "微调超出范围：{}", db),
            Self::InvalidSafetyCeilingDb(db) => write!(f, "限幅阈值超出范围：{}", db),
            Self::InvalidSampleRate(sr) => write!(f, "采样率超出范围：{}", sr),
            Self::InvalidBlockSize(sz) => write!(f, "块大小超出范围：{}", sz),
            Self::SnapshotNotFound(id) => write!(f, "未找到快照：{}", id),
            Self::SnapshotLimitExceeded { limit } => write!(f, "快照数量超限：{}", limit),
            Self::InvalidTapPointForMode {
                mode_code,
                tap_code,
            } => {
                write!(f, "模式({})与抽头({})不兼容", mode_code, tap_code)
            }
            Self::SoloSafeConflict { bus_id, reason } => {
                write!(f, "母线{}保护冲突：{}", bus_id, reason)
            }
            Self::VcaCannotHaveAudioTap(id) => write!(f, "VCA母线不能挂载音频抽头：{}", id),
            Self::ControlRoomCannotSolo(id) => write!(f, "控制室禁止独奏：{}", id),
            Self::IncompatibleBusKindForSoloBus(id) => write!(f, "母线类型不兼容独奏总线：{}", id),
            Self::EmptyListenTargets => write!(f, "独奏总线缺少监听目标"),
            Self::SampleLengthMismatch {
                target_len,
                actual_len,
            } => {
                write!(f, "缓冲长度不一致：{} != {}", target_len, actual_len)
            }
            Self::NonFiniteSampleDetected { bus_id, frame } => {
                write!(f, "母线{}帧{}存在非有限值", bus_id, frame)
            }
            Self::RouteAlreadyExists { source, target } => {
                write!(f, "重复路由：{} -> {}", source, target)
            }
        }
    }
}

impl std::error::Error for RoutingSpecError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SoloEngineConfig {
    pub default_mode: SoloMode,
    pub global_solo_safe_for_fx_returns: bool,
    pub auto_protect_master_bus: bool,
    pub auto_protect_listen_bus: bool,
    pub auto_protect_control_room: bool,
    pub sip_preserves_send_to_safe_fx: bool,
    pub exclusive_solo_clears_others: bool,
    pub pfl_monaural_sum: bool,
    pub pfl_default_trim_db_hundredths: i32,
    pub afl_default_trim_db_hundredths: i32,
    pub control_room_dim_db_hundredths: i32,
    pub crossfade_ms_tenths: u32,
    pub meter_peak_hold_frames: u32,
    pub safety_ceiling_db_hundredths: i32,
    pub max_buses: usize,
    pub max_edges: usize,
    pub max_solo_buses: usize,
    pub max_snapshots: usize,
    pub max_audit_events: usize,
}

impl Default for SoloEngineConfig {
    fn default() -> Self {
        Self {
            default_mode: SoloMode::Sip,
            global_solo_safe_for_fx_returns: true,
            auto_protect_master_bus: true,
            auto_protect_listen_bus: true,
            auto_protect_control_room: true,
            sip_preserves_send_to_safe_fx: true,
            exclusive_solo_clears_others: true,
            pfl_monaural_sum: false,
            pfl_default_trim_db_hundredths: 0,
            afl_default_trim_db_hundredths: 0,
            control_room_dim_db_hundredths: -1800,
            crossfade_ms_tenths: 50,
            meter_peak_hold_frames: 4096,
            safety_ceiling_db_hundredths: 600,
            max_buses: 512,
            max_edges: 2048,
            max_solo_buses: 16,
            max_snapshots: 64,
            max_audit_events: 2048,
        }
    }
}

impl SoloEngineConfig {
    pub fn validate(&self) -> Result<(), RoutingSpecError> {
        validate_trim_db(self.pfl_default_trim_db_hundredths)?;
        validate_trim_db(self.afl_default_trim_db_hundredths)?;
        validate_dim_db(self.control_room_dim_db_hundredths)?;
        validate_safety_ceiling_db(self.safety_ceiling_db_hundredths)?;
        if self.max_buses == 0 {
            return Err(RoutingSpecError::BusLimitExceeded { limit: 0 });
        }
        if self.max_edges == 0 {
            return Err(RoutingSpecError::EdgeLimitExceeded { limit: 0 });
        }
        if self.max_solo_buses == 0 {
            return Err(RoutingSpecError::SoloBusLimitExceeded { limit: 0 });
        }
        if self.max_snapshots == 0 {
            return Err(RoutingSpecError::SnapshotLimitExceeded { limit: 0 });
        }
        Ok(())
    }
}

pub fn validate_gain_db(v: i32) -> Result<(), RoutingSpecError> {
    if !(MIN_GAIN_DB..=MAX_GAIN_DB).contains(&v) {
        return Err(RoutingSpecError::InvalidGainDb(v));
    }
    Ok(())
}

pub fn validate_dim_db(v: i32) -> Result<(), RoutingSpecError> {
    if !(MIN_DIM_DB..=MAX_DIM_DB).contains(&v) {
        return Err(RoutingSpecError::InvalidDimAttenuationDb(v));
    }
    Ok(())
}

pub fn validate_pan(v: i32) -> Result<(), RoutingSpecError> {
    if !(MIN_PAN..=MAX_PAN).contains(&v) {
        return Err(RoutingSpecError::InvalidPan(v));
    }
    Ok(())
}

pub fn validate_trim_db(v: i32) -> Result<(), RoutingSpecError> {
    if !(MIN_TRIM_DB..=MAX_TRIM_DB).contains(&v) {
        return Err(RoutingSpecError::InvalidTrimDb(v));
    }
    Ok(())
}

pub fn validate_safety_ceiling_db(v: i32) -> Result<(), RoutingSpecError> {
    if !(MIN_CEILING_DB..=MAX_CEILING_DB).contains(&v) {
        return Err(RoutingSpecError::InvalidSafetyCeilingDb(v));
    }
    Ok(())
}

pub fn validate_sample_rate(sr: u32) -> Result<(), RoutingSpecError> {
    if !(MIN_SR..=MAX_SR).contains(&sr) {
        return Err(RoutingSpecError::InvalidSampleRate(sr));
    }
    Ok(())
}

pub fn validate_block_size(sz: usize) -> Result<(), RoutingSpecError> {
    if !(MIN_BLOCK..=MAX_BLOCK).contains(&sz) {
        return Err(RoutingSpecError::InvalidBlockSize(sz));
    }
    Ok(())
}

pub fn db_hundredths_to_linear(db_hundredths: i32) -> f64 {
    if db_hundredths <= SILENCE_DB {
        return 0.0;
    }
    10.0_f64.powf((f64::from(db_hundredths) / 100.0) / 20.0)
}

pub fn linear_to_db_hundredths(linear: f64) -> i32 {
    if !linear.is_finite() || linear <= 0.0 {
        return MIN_GAIN_DB;
    }
    let scaled = (20.0 * linear.log10() * 100.0).round();
    if scaled < f64::from(MIN_GAIN_DB) {
        MIN_GAIN_DB
    } else if scaled > f64::from(MAX_GAIN_DB) {
        MAX_GAIN_DB
    } else {
        scaled as i32
    }
}

pub fn equal_power_pan_gains(pan: i32) -> (f64, f64) {
    let clamped = pan.clamp(MIN_PAN, MAX_PAN);
    if clamped == 0 {
        return (INV_SQRT_2, INV_SQRT_2);
    }
    let angle = ((f64::from(clamped) + 100.0) / 200.0) * HALF_PI;
    (angle.cos(), angle.sin())
}

pub fn apply_safety_clamp(sample: f64, ceiling: f64) -> (f64, bool) {
    if !sample.is_finite() {
        return (0.0, true);
    }
    let limit = if ceiling.is_finite() && ceiling > 0.0 {
        ceiling
    } else {
        1.0
    };
    if sample > limit {
        (limit, true)
    } else if sample < -limit {
        (-limit, true)
    } else {
        (sample, false)
    }
}

pub fn crossfade_samples_for_ms_tenths(sr: u32, ms_tenths: u32) -> usize {
    (u64::from(sr).saturating_mul(u64::from(ms_tenths)) / 10000) as usize
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelStripState {
    pub id: BusNodeId,
    pub name: String,
    pub kind: BusKind,
    pub user_muted: bool,
    pub solo_active: bool,
    pub solo_mode: SoloMode,
    pub solo_safe: SoloSafePolicy,
    pub fader_db_hundredths: i32,
    pub trim_db_hundredths: i32,
    pub pan_hundredths: i32,
    pub tap_point_override: Option<FaderTapPoint>,
    pub parent_group: Option<BusNodeId>,
    pub vca_group: Option<BusNodeId>,
    pub assigned_solo_bus: Option<SoloBusId>,
    pub last_updated_tick: u64,
}

impl ChannelStripState {
    pub fn combined_fader_db_hundredths(&self) -> i32 {
        self.fader_db_hundredths
            .saturating_add(self.trim_db_hundredths)
            .clamp(MIN_GAIN_DB, MAX_GAIN_DB)
    }
    pub fn effective_tap_point(&self) -> FaderTapPoint {
        match self.tap_point_override {
            Some(t) => t,
            None => self.solo_mode.default_tap_point(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoutingEdge {
    pub id: RouteEdgeId,
    pub source: BusNodeId,
    pub target: BusNodeId,
    pub kind: RoutingEdgeKind,
    pub send_level_db_hundredths: i32,
    pub send_pan_hundredths: i32,
    pub enabled: bool,
    pub tap_point: FaderTapPoint,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SoloBusDescriptor {
    pub id: SoloBusId,
    pub name: String,
    pub route_mode: ListenBusRouteMode,
    pub target_control_room: Option<BusNodeId>,
    pub target_phones: Option<BusNodeId>,
    pub trim_db_hundredths: i32,
    pub dim_db_hundredths: i32,
    pub mono_folddown: bool,
    pub active_tap_sources: BTreeSet<BusNodeId>,
}

impl SoloBusDescriptor {
    pub fn is_engaged(&self) -> bool {
        !self.active_tap_sources.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct EffectiveBusRoutingDecision {
    pub bus_id: BusNodeId,
    pub is_audible_on_main: bool,
    pub is_tapped_to_solo_bus: bool,
    pub effective_solo_safe: bool,
    pub effective_tap_point: FaderTapPoint,
    pub implicit_muted_by_sip: bool,
    pub mute_reasons: BTreeSet<MuteReason>,
    pub effective_gain_linear: f64,
    pub pan_left_gain: f64,
    pub pan_right_gain: f64,
    pub downstream_safe_fx_targets: BTreeSet<BusNodeId>,
    pub solo_bus_id: Option<SoloBusId>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BusStereoMeter {
    pub bus_id: BusNodeId,
    pub peak_left: f64,
    pub peak_right: f64,
    pub rms_left: f64,
    pub rms_right: f64,
    pub peak_hold_left: f64,
    pub peak_hold_right: f64,
    pub hold_remaining_frames: u32,
    pub clipped_samples: u64,
    pub clamped_samples: u64,
}

impl BusStereoMeter {
    pub fn zeroed(bus_id: BusNodeId) -> Self {
        Self {
            bus_id,
            peak_left: 0.0,
            peak_right: 0.0,
            rms_left: 0.0,
            rms_right: 0.0,
            peak_hold_left: 0.0,
            peak_hold_right: 0.0,
            hold_remaining_frames: 0,
            clipped_samples: 0,
            clamped_samples: 0,
        }
    }
    pub fn reset_peak_hold(&mut self) {
        self.peak_hold_left = 0.0;
        self.peak_hold_right = 0.0;
        self.hold_remaining_frames = 0;
    }
    pub fn update_from_block(&mut self, left: &[f64], right: &[f64], hold: u32, clamped: u64) {
        let len = left.len().min(right.len());
        if len == 0 {
            return;
        }
        let (mut p_l, mut p_r, mut sum_l, mut sum_r, mut clips) =
            (0.0_f64, 0.0_f64, 0.0_f64, 0.0_f64, 0_u64);
        for idx in 0..len {
            let (sl, sr) = (left[idx].abs(), right[idx].abs());
            if sl > p_l {
                p_l = sl;
            }
            if sr > p_r {
                p_r = sr;
            }
            sum_l += sl * sl;
            sum_r += sr * sr;
            if sl > 1.0 || sr > 1.0 {
                clips += 1;
            }
        }
        self.peak_left = p_l;
        self.peak_right = p_r;
        self.rms_left = (sum_l / (len as f64)).sqrt();
        self.rms_right = (sum_r / (len as f64)).sqrt();
        self.clipped_samples = self.clipped_samples.saturating_add(clips);
        self.clamped_samples = self.clamped_samples.saturating_add(clamped);
        let len_u32 = match u32::try_from(len) {
            Ok(v) => v,
            Err(_) => u32::MAX,
        };
        if p_l >= self.peak_hold_left || p_r >= self.peak_hold_right {
            self.peak_hold_left = self.peak_hold_left.max(p_l);
            self.peak_hold_right = self.peak_hold_right.max(p_r);
            self.hold_remaining_frames = hold;
        } else if self.hold_remaining_frames > len_u32 {
            self.hold_remaining_frames -= len_u32;
        } else {
            self.hold_remaining_frames = 0;
            self.peak_hold_left = p_l;
            self.peak_hold_right = p_r;
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct StereoBlock {
    pub left: Vec<f64>,
    pub right: Vec<f64>,
}

impl StereoBlock {
    pub fn silence(frames: usize) -> Self {
        Self {
            left: vec![0.0; frames],
            right: vec![0.0; frames],
        }
    }
    pub fn from_constant(frames: usize, l: f64, r: f64) -> Self {
        Self {
            left: vec![l; frames],
            right: vec![r; frames],
        }
    }
    pub fn len(&self) -> usize {
        self.left.len().min(self.right.len())
    }
    pub fn mix_scaled(&mut self, other: &Self, lg: f64, rg: f64) {
        let count = self.len().min(other.len());
        for idx in 0..count {
            self.left[idx] += other.left[idx] * lg;
            self.right[idx] += other.right[idx] * rg;
        }
    }
    pub fn mix_mono_folded(&mut self, other: &Self, g: f64) {
        let count = self.len().min(other.len());
        for idx in 0..count {
            let m = 0.5 * (other.left[idx] + other.right[idx]) * g;
            self.left[idx] += m;
            self.right[idx] += m;
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MixEvaluationOutput {
    pub main_out: StereoBlock,
    pub solo_bus_outputs: BTreeMap<SoloBusId, StereoBlock>,
    pub control_room_out: StereoBlock,
    pub phones_out: StereoBlock,
    pub control_room_dimmed: bool,
    pub listen_override_active: bool,
    pub meter_map: BTreeMap<BusNodeId, BusStereoMeter>,
    pub decision_map: BTreeMap<BusNodeId, EffectiveBusRoutingDecision>,
    pub clamped_count: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoutingSnapshot {
    pub id: SnapshotId,
    pub label: String,
    pub created_tick: u64,
    pub global_mode: SoloMode,
    pub buses: BTreeMap<BusNodeId, ChannelStripState>,
    pub edges: BTreeMap<RouteEdgeId, RoutingEdge>,
    pub solo_buses: BTreeMap<SoloBusId, SoloBusDescriptor>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditEvent {
    pub id: AuditEventId,
    pub tick: u64,
    pub kind: AuditEventKind,
    pub bus_id: Option<BusNodeId>,
    pub solo_bus_id: Option<SoloBusId>,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TopologyDiagnostic {
    pub total_buses: usize,
    pub total_edges: usize,
    pub total_solo_buses: usize,
    pub active_solo_buses: usize,
    pub solo_safe_protected_buses: usize,
    pub implicit_muted_buses: usize,
    pub orphan_buses: BTreeSet<BusNodeId>,
    pub disconnected_from_master: BTreeSet<BusNodeId>,
    pub topological_order: Vec<BusNodeId>,
    pub cycles_detected: bool,
    pub control_room_dimmed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CrossfadeEnvelope {
    pub from_gain: f64,
    pub to_gain: f64,
    pub duration_samples: usize,
    pub elapsed_samples: usize,
}

impl CrossfadeEnvelope {
    pub fn instant(target: f64) -> Self {
        Self {
            from_gain: target,
            to_gain: target,
            duration_samples: 0,
            elapsed_samples: 0,
        }
    }
    pub fn new(from_gain: f64, to_gain: f64, duration_samples: usize) -> Self {
        Self {
            from_gain,
            to_gain,
            duration_samples,
            elapsed_samples: 0,
        }
    }
    pub fn next_gain(&mut self) -> f64 {
        if self.duration_samples == 0 || self.elapsed_samples >= self.duration_samples {
            return self.to_gain;
        }
        let ratio = (self.elapsed_samples as f64) / (self.duration_samples as f64);
        let smooth = 0.5 - 0.5 * (ratio * core::f64::consts::PI).cos();
        self.elapsed_samples = self.elapsed_samples.saturating_add(1);
        self.from_gain + (self.to_gain - self.from_gain) * smooth
    }
}

#[derive(Debug, Clone)]
pub struct BusRoutingEngine {
    config: SoloEngineConfig,
    global_mode: SoloMode,
    current_tick: u64,
    next_audit_id: u64,
    next_snapshot_id: u64,
    master_bus_id: Option<BusNodeId>,
    buses: BTreeMap<BusNodeId, ChannelStripState>,
    edges: BTreeMap<RouteEdgeId, RoutingEdge>,
    solo_buses: BTreeMap<SoloBusId, SoloBusDescriptor>,
    meters: BTreeMap<BusNodeId, BusStereoMeter>,
    gain_envelopes: BTreeMap<BusNodeId, CrossfadeEnvelope>,
    snapshots: BTreeMap<SnapshotId, RoutingSnapshot>,
    audit_log: VecDeque<AuditEvent>,
}

impl BusRoutingEngine {
    pub fn new(config: SoloEngineConfig) -> Result<Self, RoutingSpecError> {
        config.validate()?;
        let default_mode = config.default_mode;
        Ok(Self {
            config,
            global_mode: default_mode,
            current_tick: 0,
            next_audit_id: 1,
            next_snapshot_id: 1,
            master_bus_id: None,
            buses: BTreeMap::new(),
            edges: BTreeMap::new(),
            solo_buses: BTreeMap::new(),
            meters: BTreeMap::new(),
            gain_envelopes: BTreeMap::new(),
            snapshots: BTreeMap::new(),
            audit_log: VecDeque::new(),
        })
    }

    pub fn global_mode(&self) -> SoloMode {
        self.global_mode
    }
    pub fn current_tick(&self) -> u64 {
        self.current_tick
    }
    pub fn master_bus_id(&self) -> Option<BusNodeId> {
        self.master_bus_id
    }
    pub fn advance_tick(&mut self, delta: u64) {
        self.current_tick = self.current_tick.saturating_add(delta);
    }
    pub fn bus_count(&self) -> usize {
        self.buses.len()
    }
    pub fn edge_count(&self) -> usize {
        self.edges.len()
    }
    pub fn snapshot_count(&self) -> usize {
        self.snapshots.len()
    }
    pub fn bus(&self, id: BusNodeId) -> Option<&ChannelStripState> {
        self.buses.get(&id)
    }
    pub fn audit_log(&self) -> &VecDeque<AuditEvent> {
        &self.audit_log
    }

    pub fn register_bus(
        &mut self,
        id: BusNodeId,
        name: impl Into<String>,
        kind: BusKind,
    ) -> Result<(), RoutingSpecError> {
        if self.buses.len() >= self.config.max_buses {
            return Err(RoutingSpecError::BusLimitExceeded {
                limit: self.config.max_buses,
            });
        }
        if self.buses.contains_key(&id) {
            return Err(RoutingSpecError::DuplicateBusId(id.0));
        }
        let name_str = name.into();
        if name_str.trim().is_empty() {
            return Err(RoutingSpecError::EmptyBusName);
        }
        let solo_safe = self.initial_solo_safe_policy(kind);
        if kind.is_master() && self.master_bus_id.is_none() {
            self.master_bus_id = Some(id);
        }
        self.buses.insert(
            id,
            ChannelStripState {
                id,
                name: name_str,
                kind,
                user_muted: false,
                solo_active: false,
                solo_mode: self.global_mode,
                solo_safe,
                fader_db_hundredths: 0,
                trim_db_hundredths: 0,
                pan_hundredths: 0,
                tap_point_override: None,
                parent_group: None,
                vca_group: None,
                assigned_solo_bus: None,
                last_updated_tick: self.current_tick,
            },
        );
        self.meters.insert(id, BusStereoMeter::zeroed(id));
        self.gain_envelopes
            .insert(id, CrossfadeEnvelope::instant(1.0));
        Ok(())
    }

    pub fn remove_bus(&mut self, id: BusNodeId) -> Result<ChannelStripState, RoutingSpecError> {
        let is_primary_master = self
            .buses
            .get(&id)
            .ok_or(RoutingSpecError::UnknownBusId(id.0))?
            .kind
            .is_master()
            && self.master_bus_id == Some(id);
        if is_primary_master {
            return Err(RoutingSpecError::MasterCannotBeRemoved(id.0));
        }
        let removed = self
            .buses
            .remove(&id)
            .ok_or(RoutingSpecError::UnknownBusId(id.0))?;
        self.meters.remove(&id);
        self.gain_envelopes.remove(&id);
        self.edges.retain(|_, e| e.source != id && e.target != id);
        for sb in self.solo_buses.values_mut() {
            sb.active_tap_sources.remove(&id);
            if sb.target_control_room == Some(id) {
                sb.target_control_room = None;
            }
            if sb.target_phones == Some(id) {
                sb.target_phones = None;
            }
        }
        for other in self.buses.values_mut() {
            if other.parent_group == Some(id) {
                other.parent_group = None;
            }
            if other.vca_group == Some(id) {
                other.vca_group = None;
            }
        }
        Ok(removed)
    }

    pub fn register_solo_bus(
        &mut self,
        id: SoloBusId,
        name: impl Into<String>,
        route_mode: ListenBusRouteMode,
        target_cr: Option<BusNodeId>,
        target_phones: Option<BusNodeId>,
    ) -> Result<(), RoutingSpecError> {
        if self.solo_buses.len() >= self.config.max_solo_buses {
            return Err(RoutingSpecError::SoloBusLimitExceeded {
                limit: self.config.max_solo_buses,
            });
        }
        if self.solo_buses.contains_key(&id) {
            return Err(RoutingSpecError::DuplicateSoloBusId(id.0));
        }
        let name_str = name.into();
        if name_str.trim().is_empty() {
            return Err(RoutingSpecError::EmptySoloBusName);
        }
        if target_cr.is_none() && target_phones.is_none() {
            return Err(RoutingSpecError::EmptyListenTargets);
        }
        if let Some(cr_id) = target_cr {
            let b = self
                .buses
                .get(&cr_id)
                .ok_or(RoutingSpecError::UnknownBusId(cr_id.0))?;
            if !matches!(b.kind, BusKind::ControlRoom | BusKind::ListenBus) {
                return Err(RoutingSpecError::IncompatibleBusKindForSoloBus(cr_id.0));
            }
        }
        if let Some(hp_id) = target_phones {
            let b = self
                .buses
                .get(&hp_id)
                .ok_or(RoutingSpecError::UnknownBusId(hp_id.0))?;
            if !matches!(
                b.kind,
                BusKind::ListenBus | BusKind::ControlRoom | BusKind::SubgroupBus
            ) {
                return Err(RoutingSpecError::IncompatibleBusKindForSoloBus(hp_id.0));
            }
        }
        self.solo_buses.insert(
            id,
            SoloBusDescriptor {
                id,
                name: name_str,
                route_mode,
                target_control_room: target_cr,
                target_phones,
                trim_db_hundredths: 0,
                dim_db_hundredths: self.config.control_room_dim_db_hundredths,
                mono_folddown: self.config.pfl_monaural_sum,
                active_tap_sources: BTreeSet::new(),
            },
        );
        Ok(())
    }

    pub fn set_solo_bus_trim_db(
        &mut self,
        id: SoloBusId,
        trim_db: i32,
    ) -> Result<(), RoutingSpecError> {
        validate_trim_db(trim_db)?;
        self.solo_buses
            .get_mut(&id)
            .ok_or(RoutingSpecError::UnknownSoloBusId(id.0))?
            .trim_db_hundredths = trim_db;
        Ok(())
    }

    pub fn set_solo_bus_dim_db(
        &mut self,
        id: SoloBusId,
        dim_db: i32,
    ) -> Result<(), RoutingSpecError> {
        validate_dim_db(dim_db)?;
        self.solo_buses
            .get_mut(&id)
            .ok_or(RoutingSpecError::UnknownSoloBusId(id.0))?
            .dim_db_hundredths = dim_db;
        self.record_audit(
            AuditEventKind::DimStateChanged,
            None,
            Some(id),
            format!("监听衰减：{}", dim_db),
        );
        Ok(())
    }

    pub fn set_solo_bus_mono_folddown(
        &mut self,
        id: SoloBusId,
        enabled: bool,
    ) -> Result<(), RoutingSpecError> {
        self.solo_buses
            .get_mut(&id)
            .ok_or(RoutingSpecError::UnknownSoloBusId(id.0))?
            .mono_folddown = enabled;
        Ok(())
    }

    pub fn assign_bus_to_solo_bus(
        &mut self,
        bus_id: BusNodeId,
        sb_id: Option<SoloBusId>,
    ) -> Result<(), RoutingSpecError> {
        if let Some(id) = sb_id
            && !self.solo_buses.contains_key(&id)
        {
            return Err(RoutingSpecError::UnknownSoloBusId(id.0));
        }
        let prev = {
            let s = self
                .buses
                .get_mut(&bus_id)
                .ok_or(RoutingSpecError::UnknownBusId(bus_id.0))?;
            if s.kind.is_vca() && sb_id.is_some() {
                return Err(RoutingSpecError::VcaCannotHaveAudioTap(bus_id.0));
            }
            let p = s.assigned_solo_bus;
            s.assigned_solo_bus = sb_id;
            s.last_updated_tick = self.current_tick;
            p
        };
        if let Some(old) = prev
            && let Some(d) = self.solo_buses.get_mut(&old)
        {
            d.active_tap_sources.remove(&bus_id);
        }
        self.sync_listen_taps_for_bus(bus_id);
        Ok(())
    }

    pub fn add_route_edge(
        &mut self,
        id: RouteEdgeId,
        source: BusNodeId,
        target: BusNodeId,
        kind: RoutingEdgeKind,
        send_db: i32,
        send_pan: i32,
    ) -> Result<(), RoutingSpecError> {
        if self.edges.len() >= self.config.max_edges {
            return Err(RoutingSpecError::EdgeLimitExceeded {
                limit: self.config.max_edges,
            });
        }
        if self.edges.contains_key(&id) {
            return Err(RoutingSpecError::DuplicateRouteEdgeId(id.0));
        }
        if source == target {
            return Err(RoutingSpecError::SelfLoopForbidden(source.0));
        }
        validate_gain_db(send_db)?;
        validate_pan(send_pan)?;
        let src_kind = self
            .buses
            .get(&source)
            .ok_or(RoutingSpecError::UnknownBusId(source.0))?
            .kind;
        let dst_kind = self
            .buses
            .get(&target)
            .ok_or(RoutingSpecError::UnknownBusId(target.0))?
            .kind;
        if kind.is_audio_edge() && (src_kind.is_vca() || dst_kind.is_vca()) {
            return Err(RoutingSpecError::VcaCannotHaveAudioTap(
                if src_kind.is_vca() {
                    source.0
                } else {
                    target.0
                },
            ));
        }
        if self
            .edges
            .values()
            .any(|e| e.source == source && e.target == target && e.kind == kind)
        {
            return Err(RoutingSpecError::RouteAlreadyExists {
                source: source.0,
                target: target.0,
            });
        }
        if kind.is_audio_edge() && self.would_create_audio_cycle(source, target) {
            return Err(RoutingSpecError::CycleDetected {
                from: source.0,
                to: target.0,
            });
        }
        self.edges.insert(
            id,
            RoutingEdge {
                id,
                source,
                target,
                kind,
                send_level_db_hundredths: send_db,
                send_pan_hundredths: send_pan,
                enabled: true,
                tap_point: kind.default_tap(),
            },
        );
        if kind == RoutingEdgeKind::VcaControl
            && let Some(dst) = self.buses.get_mut(&target)
        {
            dst.vca_group = Some(source);
        }
        if kind == RoutingEdgeKind::SubgroupFeed
            && let Some(src) = self.buses.get_mut(&source)
        {
            src.parent_group = Some(target);
        }
        Ok(())
    }

    pub fn set_edge_enabled(
        &mut self,
        id: RouteEdgeId,
        enabled: bool,
    ) -> Result<(), RoutingSpecError> {
        self.edges
            .get_mut(&id)
            .ok_or(RoutingSpecError::UnknownRouteEdgeId(id.0))?
            .enabled = enabled;
        Ok(())
    }

    pub fn set_edge_send_level_db(
        &mut self,
        id: RouteEdgeId,
        send_db: i32,
    ) -> Result<(), RoutingSpecError> {
        validate_gain_db(send_db)?;
        self.edges
            .get_mut(&id)
            .ok_or(RoutingSpecError::UnknownRouteEdgeId(id.0))?
            .send_level_db_hundredths = send_db;
        Ok(())
    }

    pub fn set_bus_fader_db(&mut self, id: BusNodeId, db: i32) -> Result<(), RoutingSpecError> {
        validate_gain_db(db)?;
        let s = self
            .buses
            .get_mut(&id)
            .ok_or(RoutingSpecError::UnknownBusId(id.0))?;
        s.fader_db_hundredths = db;
        s.last_updated_tick = self.current_tick;
        Ok(())
    }

    pub fn set_bus_trim_db(&mut self, id: BusNodeId, db: i32) -> Result<(), RoutingSpecError> {
        validate_trim_db(db)?;
        let s = self
            .buses
            .get_mut(&id)
            .ok_or(RoutingSpecError::UnknownBusId(id.0))?;
        s.trim_db_hundredths = db;
        s.last_updated_tick = self.current_tick;
        Ok(())
    }

    pub fn set_bus_pan(&mut self, id: BusNodeId, pan: i32) -> Result<(), RoutingSpecError> {
        validate_pan(pan)?;
        let s = self
            .buses
            .get_mut(&id)
            .ok_or(RoutingSpecError::UnknownBusId(id.0))?;
        s.pan_hundredths = pan;
        s.last_updated_tick = self.current_tick;
        Ok(())
    }

    pub fn set_bus_mute(&mut self, id: BusNodeId, muted: bool) -> Result<(), RoutingSpecError> {
        let s = self
            .buses
            .get_mut(&id)
            .ok_or(RoutingSpecError::UnknownBusId(id.0))?;
        s.user_muted = muted;
        s.last_updated_tick = self.current_tick;
        Ok(())
    }

    pub fn set_bus_solo_safe(
        &mut self,
        id: BusNodeId,
        policy: SoloSafePolicy,
    ) -> Result<(), RoutingSpecError> {
        let sb = {
            let s = self
                .buses
                .get_mut(&id)
                .ok_or(RoutingSpecError::UnknownBusId(id.0))?;
            if s.kind.is_master() && policy == SoloSafePolicy::TemporaryBypass {
                return Err(RoutingSpecError::SoloSafeConflict {
                    bus_id: id.0,
                    reason: "主输出母线不允许临时旁路独奏保护".to_string(),
                });
            }
            s.solo_safe = policy;
            s.last_updated_tick = self.current_tick;
            s.assigned_solo_bus
        };
        self.record_audit(
            AuditEventKind::SoloSafeUpdated,
            Some(id),
            sb,
            format!("保护：{}", policy.label()),
        );
        Ok(())
    }

    pub fn set_bus_tap_override(
        &mut self,
        id: BusNodeId,
        tap: Option<FaderTapPoint>,
    ) -> Result<(), RoutingSpecError> {
        let s = self
            .buses
            .get_mut(&id)
            .ok_or(RoutingSpecError::UnknownBusId(id.0))?;
        if let Some(t) = tap
            && !s.solo_mode.is_tap_compatible(t)
        {
            return Err(RoutingSpecError::InvalidTapPointForMode {
                mode_code: s.solo_mode.code(),
                tap_code: t.code(),
            });
        }
        s.tap_point_override = tap;
        s.last_updated_tick = self.current_tick;
        Ok(())
    }

    pub fn set_global_solo_mode(&mut self, mode: SoloMode) {
        self.global_mode = mode;
        let ids: Vec<BusNodeId> = self.buses.keys().copied().collect();
        for id in ids {
            if let Some(s) = self.buses.get_mut(&id) {
                s.solo_mode = mode;
                if let Some(t) = s.tap_point_override
                    && !mode.is_tap_compatible(t)
                {
                    s.tap_point_override = None;
                }
                s.last_updated_tick = self.current_tick;
            }
            self.sync_listen_taps_for_bus(id);
        }
        self.record_audit(
            AuditEventKind::SoloModeSwitched,
            None,
            None,
            format!("模式：{}", mode.label()),
        );
    }

    pub fn set_bus_solo(
        &mut self,
        bus_id: BusNodeId,
        active: bool,
        mode_override: Option<SoloMode>,
    ) -> Result<(), RoutingSpecError> {
        let (kind, cur_mode) = {
            let s = self
                .buses
                .get(&bus_id)
                .ok_or(RoutingSpecError::UnknownBusId(bus_id.0))?;
            (s.kind, s.solo_mode)
        };
        if active && kind == BusKind::ControlRoom {
            return Err(RoutingSpecError::ControlRoomCannotSolo(bus_id.0));
        }
        let target_mode = match mode_override {
            Some(m) => m,
            None => cur_mode,
        };
        if active
            && target_mode == SoloMode::ExclusiveSip
            && self.config.exclusive_solo_clears_others
        {
            let others: Vec<BusNodeId> = self
                .buses
                .iter()
                .filter(|(o, s)| **o != bus_id && s.solo_active)
                .map(|(o, _)| *o)
                .collect();
            for oid in others {
                if let Some(o) = self.buses.get_mut(&oid) {
                    o.solo_active = false;
                    o.last_updated_tick = self.current_tick;
                }
                self.sync_listen_taps_for_bus(oid);
            }
            self.record_audit(
                AuditEventKind::ExclusiveOverride,
                Some(bus_id),
                None,
                "排他独奏清除其余".to_string(),
            );
        }
        let (sb, prev) = {
            let s = self
                .buses
                .get_mut(&bus_id)
                .ok_or(RoutingSpecError::UnknownBusId(bus_id.0))?;
            let p = s.solo_active;
            s.solo_active = active;
            s.solo_mode = target_mode;
            if let Some(t) = s.tap_point_override
                && !target_mode.is_tap_compatible(t)
            {
                s.tap_point_override = None;
            }
            s.last_updated_tick = self.current_tick;
            (s.assigned_solo_bus, p)
        };
        self.sync_listen_taps_for_bus(bus_id);
        if active && !prev {
            self.record_audit(
                AuditEventKind::SoloActivated,
                Some(bus_id),
                sb,
                format!("激活独奏：{}", target_mode.label()),
            );
        } else if !active && prev {
            self.record_audit(
                AuditEventKind::SoloCleared,
                Some(bus_id),
                sb,
                "解除独奏".to_string(),
            );
        }
        Ok(())
    }

    pub fn clear_all_solos(&mut self) -> usize {
        let active_ids: Vec<BusNodeId> = self
            .buses
            .iter()
            .filter(|(_, s)| s.solo_active)
            .map(|(id, _)| *id)
            .collect();
        let count = active_ids.len();
        for id in active_ids {
            if let Some(s) = self.buses.get_mut(&id) {
                s.solo_active = false;
                s.last_updated_tick = self.current_tick;
            }
            self.sync_listen_taps_for_bus(id);
        }
        if count > 0 {
            self.record_audit(
                AuditEventKind::SoloCleared,
                None,
                None,
                format!("清除 {} 条独奏", count),
            );
        }
        count
    }

    pub fn active_solo_ids(&self) -> BTreeSet<BusNodeId> {
        self.buses
            .iter()
            .filter(|(_, s)| s.solo_active)
            .map(|(id, _)| *id)
            .collect()
    }

    pub fn compute_effective_decisions(&self) -> BTreeMap<BusNodeId, EffectiveBusRoutingDecision> {
        let sip_ids: BTreeSet<BusNodeId> = self
            .buses
            .iter()
            .filter(|(_, s)| s.solo_active && s.solo_mode.is_destructive_main())
            .map(|(id, _)| *id)
            .collect();
        let any_sip = !sip_ids.is_empty();
        let preserved_down = self.compute_preserved_downstream(&sip_ids);
        let preserved_up = self.compute_upstream_ancestors(&sip_ids);
        let mut decisions = BTreeMap::new();
        for (bus_id, s) in &self.buses {
            let safe = s.solo_safe.is_protected();
            let mut mute_reasons = BTreeSet::new();
            if s.user_muted {
                mute_reasons.insert(MuteReason::UserMute);
            }
            if let Some(pid) = s.parent_group
                && self.is_ancestor_user_muted(pid)
            {
                mute_reasons.insert(MuteReason::ParentBusMuted);
            }
            if let Some(vid) = s.vca_group
                && self.buses.get(&vid).is_some_and(|v| v.user_muted)
            {
                mute_reasons.insert(MuteReason::VcaMuted);
            }
            let preserved_fx =
                self.config.sip_preserves_send_to_safe_fx && preserved_down.contains(bus_id);
            let implicit_muted = if any_sip
                && !sip_ids.contains(bus_id)
                && !safe
                && !preserved_fx
                && !preserved_up.contains(bus_id)
                && !s.kind.is_master()
                && !s.kind.is_monitoring()
            {
                mute_reasons.insert(MuteReason::SoloInPlaceImplicit);
                true
            } else {
                false
            };
            let audible = mute_reasons.is_empty() && s.kind.can_carry_audio();
            let tapped = s.solo_active && s.solo_mode.uses_listen_bus() && s.kind.can_carry_audio();
            let vca_gain = match s.vca_group {
                Some(vid) => match self.buses.get(&vid) {
                    Some(v) => db_hundredths_to_linear(v.combined_fader_db_hundredths()),
                    None => 1.0,
                },
                None => 1.0,
            };
            let gain = if audible {
                db_hundredths_to_linear(s.combined_fader_db_hundredths()) * vca_gain
            } else {
                0.0
            };
            let (pan_l, pan_r) = equal_power_pan_gains(s.pan_hundredths);
            decisions.insert(
                *bus_id,
                EffectiveBusRoutingDecision {
                    bus_id: *bus_id,
                    is_audible_on_main: audible,
                    is_tapped_to_solo_bus: tapped,
                    effective_solo_safe: safe,
                    effective_tap_point: s.effective_tap_point(),
                    implicit_muted_by_sip: implicit_muted,
                    mute_reasons,
                    effective_gain_linear: gain,
                    pan_left_gain: pan_l,
                    pan_right_gain: pan_r,
                    downstream_safe_fx_targets: self.collect_safe_fx_targets(*bus_id),
                    solo_bus_id: s.assigned_solo_bus,
                },
            );
        }
        decisions
    }

    pub fn validate_topology(&mut self) -> TopologyDiagnostic {
        let decisions = self.compute_effective_decisions();
        let (order, cycles) = self.compute_topological_order();
        let mut connected = BTreeSet::new();
        for e in self.edges.values().filter(|e| e.enabled) {
            connected.insert(e.source);
            connected.insert(e.target);
        }
        let orphan_buses = self
            .buses
            .iter()
            .filter(|(id, s)| {
                !connected.contains(id) && !s.kind.is_master() && !s.kind.is_monitoring()
            })
            .map(|(id, _)| *id)
            .collect();
        let disconnected_from_master = match self.master_bus_id {
            Some(mid) => {
                let reach = self.compute_upstream_ancestors(&BTreeSet::from([mid]));
                self.buses
                    .iter()
                    .filter(|(id, s)| {
                        **id != mid
                            && s.kind.can_carry_audio()
                            && !s.kind.is_monitoring()
                            && !reach.contains(id)
                    })
                    .map(|(id, _)| *id)
                    .collect()
            }
            None => BTreeSet::new(),
        };
        let implicit_muted_buses = decisions
            .values()
            .filter(|d| d.implicit_muted_by_sip)
            .count();
        self.record_audit(
            AuditEventKind::TopologyValidated,
            None,
            None,
            format!("拓扑校验：环路={}，静音={}", cycles, implicit_muted_buses),
        );
        TopologyDiagnostic {
            total_buses: self.buses.len(),
            total_edges: self.edges.len(),
            total_solo_buses: self.solo_buses.len(),
            active_solo_buses: self
                .solo_buses
                .values()
                .filter(|sb| sb.is_engaged())
                .count(),
            solo_safe_protected_buses: decisions.values().filter(|d| d.effective_solo_safe).count(),
            implicit_muted_buses,
            orphan_buses,
            disconnected_from_master,
            topological_order: order,
            cycles_detected: cycles,
            control_room_dimmed: self.is_control_room_dimmed(),
        }
    }

    pub fn is_control_room_dimmed(&self) -> bool {
        self.solo_buses
            .values()
            .any(|sb| sb.is_engaged() && sb.route_mode.dims_main_in_room())
    }

    pub fn evaluate_mix_block(
        &mut self,
        sample_rate: u32,
        frames: usize,
        bus_inputs: &BTreeMap<BusNodeId, StereoBlock>,
    ) -> Result<MixEvaluationOutput, RoutingSpecError> {
        validate_sample_rate(sample_rate)?;
        validate_block_size(frames)?;
        for (bid, blk) in bus_inputs {
            if !self.buses.contains_key(bid) {
                return Err(RoutingSpecError::UnknownBusId(bid.0));
            }
            if blk.left.len() != frames || blk.right.len() != frames {
                return Err(RoutingSpecError::SampleLengthMismatch {
                    target_len: frames,
                    actual_len: blk.len(),
                });
            }
            for i in 0..frames {
                if !blk.left[i].is_finite() || !blk.right[i].is_finite() {
                    return Err(RoutingSpecError::NonFiniteSampleDetected {
                        bus_id: bid.0,
                        frame: i,
                    });
                }
            }
        }
        let decisions = self.compute_effective_decisions();
        let ceiling = db_hundredths_to_linear(self.config.safety_ceiling_db_hundredths);
        let fade = crossfade_samples_for_ms_tenths(sample_rate, self.config.crossfade_ms_tenths);
        let mut main_out = StereoBlock::silence(frames);
        let mut solo_outs: BTreeMap<SoloBusId, StereoBlock> = self
            .solo_buses
            .keys()
            .map(|id| (*id, StereoBlock::silence(frames)))
            .collect();
        let mut total_clamped = 0_u64;
        for (bid, strip) in &self.buses {
            let dec = match decisions.get(bid) {
                Some(d) => d,
                None => continue,
            };
            let silence = StereoBlock::silence(frames);
            let input = match bus_inputs.get(bid) {
                Some(b) => b,
                None => &silence,
            };
            let target_gain = if dec.is_audible_on_main {
                dec.effective_gain_linear
            } else {
                0.0
            };
            let env = self
                .gain_envelopes
                .entry(*bid)
                .or_insert_with(|| CrossfadeEnvelope::instant(target_gain));
            if (env.to_gain - target_gain).abs() > 1.0e-9 {
                let cur = env.next_gain();
                *env = CrossfadeEnvelope::new(cur, target_gain, fade);
            }
            let mut buf = StereoBlock::silence(frames);
            let mut clamped_bus = 0_u64;
            for i in 0..frames {
                let eg = env.next_gain();
                let (cl, wl) = apply_safety_clamp(input.left[i] * eg * dec.pan_left_gain, ceiling);
                let (cr, wr) =
                    apply_safety_clamp(input.right[i] * eg * dec.pan_right_gain, ceiling);
                if wl {
                    clamped_bus += 1;
                }
                if wr {
                    clamped_bus += 1;
                }
                buf.left[i] = cl;
                buf.right[i] = cr;
            }
            total_clamped = total_clamped.saturating_add(clamped_bus);
            if !strip.kind.is_monitoring() && !strip.kind.is_master() {
                main_out.mix_scaled(&buf, 1.0, 1.0);
            }
            if dec.is_tapped_to_solo_bus
                && let Some(sb_id) = dec.solo_bus_id
                && let Some(sb_desc) = self.solo_buses.get(&sb_id)
                && let Some(sb_buf) = solo_outs.get_mut(&sb_id)
            {
                let tap = self.extract_tap_block(input, strip, dec.effective_tap_point);
                let mode_trim = match strip.solo_mode {
                    SoloMode::Pfl => self.config.pfl_default_trim_db_hundredths,
                    SoloMode::Afl => self.config.afl_default_trim_db_hundredths,
                    SoloMode::Sip | SoloMode::ExclusiveSip => 0,
                };
                let tg =
                    db_hundredths_to_linear(mode_trim.saturating_add(sb_desc.trim_db_hundredths));
                if sb_desc.mono_folddown {
                    sb_buf.mix_mono_folded(&tap, tg);
                } else {
                    sb_buf.mix_scaled(&tap, tg, tg);
                }
            }
            if let Some(m) = self.meters.get_mut(bid) {
                m.update_from_block(
                    &buf.left,
                    &buf.right,
                    self.config.meter_peak_hold_frames,
                    clamped_bus,
                );
            }
        }
        let (mut cr_dimmed, mut override_active) = (false, false);
        let (mut cr_out, mut hp_out) = (main_out.clone(), main_out.clone());
        for (sb_id, sb_desc) in &self.solo_buses {
            if !sb_desc.is_engaged() {
                continue;
            }
            let sb_buf = match solo_outs.get(sb_id) {
                Some(b) => b,
                None => continue,
            };
            match sb_desc.route_mode {
                ListenBusRouteMode::ControlRoomDim => {
                    let dg = db_hundredths_to_linear(sb_desc.dim_db_hundredths);
                    let mut d = StereoBlock::silence(frames);
                    d.mix_scaled(&main_out, dg, dg);
                    d.mix_scaled(sb_buf, 1.0, 1.0);
                    cr_out = d;
                    cr_dimmed = true;
                    override_active = true;
                }
                ListenBusRouteMode::ControlRoomSwitch => {
                    cr_out = sb_buf.clone();
                    override_active = true;
                }
                ListenBusRouteMode::DedicatedPhones => {
                    hp_out = sb_buf.clone();
                    override_active = true;
                }
                ListenBusRouteMode::DualCueAndRoom => {
                    cr_out = sb_buf.clone();
                    hp_out = sb_buf.clone();
                    override_active = true;
                }
            }
        }
        if let Some(mid) = self.master_bus_id
            && let Some(mm) = self.meters.get_mut(&mid)
        {
            mm.update_from_block(
                &main_out.left,
                &main_out.right,
                self.config.meter_peak_hold_frames,
                0,
            );
        }
        if total_clamped > 0 {
            self.record_audit(
                AuditEventKind::SafetyClampTriggered,
                None,
                None,
                format!("限幅 {} 次", total_clamped),
            );
        }
        self.record_audit(
            AuditEventKind::MeterFrameComputed,
            None,
            None,
            format!("评估 {} 帧", frames),
        );
        Ok(MixEvaluationOutput {
            main_out,
            solo_bus_outputs: solo_outs,
            control_room_out: cr_out,
            phones_out: hp_out,
            control_room_dimmed: cr_dimmed,
            listen_override_active: override_active,
            meter_map: self.meters.clone(),
            decision_map: decisions,
            clamped_count: total_clamped,
        })
    }

    pub fn save_snapshot(
        &mut self,
        label: impl Into<String>,
    ) -> Result<SnapshotId, RoutingSpecError> {
        let lbl = label.into();
        if lbl.trim().is_empty() {
            return Err(RoutingSpecError::EmptySnapshotLabel);
        }
        if self.snapshots.len() >= self.config.max_snapshots {
            return Err(RoutingSpecError::SnapshotLimitExceeded {
                limit: self.config.max_snapshots,
            });
        }
        let id = SnapshotId(self.next_snapshot_id);
        self.next_snapshot_id = self.next_snapshot_id.saturating_add(1);
        self.snapshots.insert(
            id,
            RoutingSnapshot {
                id,
                label: lbl.clone(),
                created_tick: self.current_tick,
                global_mode: self.global_mode,
                buses: self.buses.clone(),
                edges: self.edges.clone(),
                solo_buses: self.solo_buses.clone(),
            },
        );
        self.record_audit(
            AuditEventKind::SnapshotSaved,
            None,
            None,
            format!("保存快照：{}", lbl),
        );
        Ok(id)
    }

    pub fn restore_snapshot(&mut self, id: SnapshotId) -> Result<(), RoutingSpecError> {
        let snap = self
            .snapshots
            .get(&id)
            .ok_or(RoutingSpecError::SnapshotNotFound(id.0))?
            .clone();
        self.global_mode = snap.global_mode;
        self.buses = snap.buses;
        self.edges = snap.edges;
        self.solo_buses = snap.solo_buses;
        self.meters.retain(|bid, _| self.buses.contains_key(bid));
        for bid in self.buses.keys() {
            self.meters
                .entry(*bid)
                .or_insert_with(|| BusStereoMeter::zeroed(*bid));
            self.gain_envelopes
                .entry(*bid)
                .or_insert_with(|| CrossfadeEnvelope::instant(1.0));
        }
        self.master_bus_id = self
            .buses
            .iter()
            .find(|(_, s)| s.kind.is_master())
            .map(|(id, _)| *id);
        self.record_audit(
            AuditEventKind::SnapshotRestored,
            None,
            None,
            format!("恢复快照：{}", snap.label),
        );
        Ok(())
    }

    pub fn delete_snapshot(&mut self, id: SnapshotId) -> Result<RoutingSnapshot, RoutingSpecError> {
        self.snapshots
            .remove(&id)
            .ok_or(RoutingSpecError::SnapshotNotFound(id.0))
    }

    pub fn reset_all_meters(&mut self) {
        for m in self.meters.values_mut() {
            m.reset_peak_hold();
            m.clipped_samples = 0;
            m.clamped_samples = 0;
        }
    }

    pub fn diff_implicit_mutes(
        &self,
        before: &BTreeMap<BusNodeId, EffectiveBusRoutingDecision>,
        after: &BTreeMap<BusNodeId, EffectiveBusRoutingDecision>,
    ) -> (BTreeSet<BusNodeId>, BTreeSet<BusNodeId>) {
        let (mut muted, mut released) = (BTreeSet::new(), BTreeSet::new());
        for (id, a) in after {
            let was = before.get(id).is_some_and(|d| d.implicit_muted_by_sip);
            if a.implicit_muted_by_sip && !was {
                muted.insert(*id);
            } else if !a.implicit_muted_by_sip && was {
                released.insert(*id);
            }
        }
        (muted, released)
    }

    pub fn export_routing_summary(&self) -> Vec<String> {
        let decs = self.compute_effective_decisions();
        self.buses
            .iter()
            .map(|(id, s)| {
                let d = decs.get(id);
                format!(
                    "{} [{}] 独奏={} 保护={} 主输出={} 抽头={} 点位={}",
                    s.name,
                    s.kind.label(),
                    s.solo_active,
                    d.is_some_and(|x| x.effective_solo_safe),
                    d.is_some_and(|x| x.is_audible_on_main),
                    d.is_some_and(|x| x.is_tapped_to_solo_bus),
                    s.effective_tap_point().label()
                )
            })
            .collect()
    }

    fn initial_solo_safe_policy(&self, kind: BusKind) -> SoloSafePolicy {
        match kind {
            BusKind::MasterOut if self.config.auto_protect_master_bus => {
                SoloSafePolicy::AutoProtectedMaster
            }
            BusKind::AuxFxReturn if self.config.global_solo_safe_for_fx_returns => {
                SoloSafePolicy::AutoProtectedFxReturn
            }
            BusKind::ListenBus if self.config.auto_protect_listen_bus => {
                SoloSafePolicy::AutoProtectedListenBus
            }
            BusKind::ControlRoom if self.config.auto_protect_control_room => {
                SoloSafePolicy::AutoProtectedListenBus
            }
            _ => SoloSafePolicy::Disabled,
        }
    }

    fn sync_listen_taps_for_bus(&mut self, bus_id: BusNodeId) {
        let (should_tap, assigned) = match self.buses.get(&bus_id) {
            Some(s) => (
                s.solo_active && s.solo_mode.uses_listen_bus() && s.kind.can_carry_audio(),
                s.assigned_solo_bus,
            ),
            None => return,
        };
        let (mut attached, mut detached) = (None, None);
        for (sb_id, d) in &mut self.solo_buses {
            if should_tap && assigned == Some(*sb_id) {
                if d.active_tap_sources.insert(bus_id) {
                    attached = Some(*sb_id);
                }
            } else if d.active_tap_sources.remove(&bus_id) {
                detached = Some(*sb_id);
            }
        }
        if let Some(sb) = attached {
            self.record_audit(
                AuditEventKind::ListenTapAttached,
                Some(bus_id),
                Some(sb),
                "抽头接入".to_string(),
            );
        }
        if let Some(sb) = detached {
            self.record_audit(
                AuditEventKind::ListenTapDetached,
                Some(bus_id),
                Some(sb),
                "抽头断开".to_string(),
            );
        }
    }

    fn extract_tap_block(
        &self,
        input: &StereoBlock,
        s: &ChannelStripState,
        tap: FaderTapPoint,
    ) -> StereoBlock {
        let frames = input.len();
        let gain = if tap.includes_fader() {
            db_hundredths_to_linear(s.combined_fader_db_hundredths())
        } else {
            1.0
        };
        let (pl, pr) = if tap.includes_pan() {
            equal_power_pan_gains(s.pan_hundredths)
        } else {
            (1.0, 1.0)
        };
        let ms = if tap.includes_mute() && s.user_muted {
            0.0
        } else {
            1.0
        };
        let mut out = StereoBlock::silence(frames);
        for i in 0..frames {
            out.left[i] = input.left[i] * gain * pl * ms;
            out.right[i] = input.right[i] * gain * pr * ms;
        }
        out
    }

    fn is_ancestor_user_muted(&self, start: BusNodeId) -> bool {
        let (mut seen, mut cur) = (BTreeSet::new(), Some(start));
        while let Some(id) = cur {
            if !seen.insert(id) {
                break;
            }
            match self.buses.get(&id) {
                Some(s) if s.user_muted => return true,
                Some(s) => cur = s.parent_group,
                None => break,
            }
        }
        false
    }

    fn would_create_audio_cycle(&self, source: BusNodeId, target: BusNodeId) -> bool {
        let (mut stack, mut seen) = (vec![target], BTreeSet::new());
        while let Some(n) = stack.pop() {
            if n == source {
                return true;
            }
            if !seen.insert(n) {
                continue;
            }
            for e in self
                .edges
                .values()
                .filter(|e| e.enabled && e.kind.is_audio_edge() && e.source == n)
            {
                stack.push(e.target);
            }
        }
        false
    }

    fn compute_preserved_downstream(&self, seeds: &BTreeSet<BusNodeId>) -> BTreeSet<BusNodeId> {
        let mut preserved = BTreeSet::new();
        let mut q: VecDeque<BusNodeId> = seeds.iter().copied().collect();
        while let Some(n) = q.pop_front() {
            for e in self
                .edges
                .values()
                .filter(|e| e.enabled && e.source == n && e.kind.is_audio_edge())
            {
                let ok = self
                    .buses
                    .get(&e.target)
                    .is_some_and(|t| t.solo_safe.is_protected() || t.kind.is_fx_return());
                if ok && preserved.insert(e.target) {
                    q.push_back(e.target);
                }
            }
        }
        preserved
    }

    fn compute_upstream_ancestors(&self, seeds: &BTreeSet<BusNodeId>) -> BTreeSet<BusNodeId> {
        let mut anc = BTreeSet::new();
        let mut q: VecDeque<BusNodeId> = seeds.iter().copied().collect();
        while let Some(n) = q.pop_front() {
            for e in self
                .edges
                .values()
                .filter(|e| e.enabled && e.target == n && e.kind.is_audio_edge())
            {
                if !seeds.contains(&e.source) && anc.insert(e.source) {
                    q.push_back(e.source);
                }
            }
        }
        anc
    }

    fn collect_safe_fx_targets(&self, bus_id: BusNodeId) -> BTreeSet<BusNodeId> {
        self.edges
            .values()
            .filter(|e| e.enabled && e.source == bus_id && e.kind.is_aux_send())
            .filter(|e| {
                self.buses
                    .get(&e.target)
                    .is_some_and(|d| d.solo_safe.is_protected() || d.kind.is_fx_return())
            })
            .map(|e| e.target)
            .collect()
    }

    fn compute_topological_order(&self) -> (Vec<BusNodeId>, bool) {
        let mut deg: BTreeMap<BusNodeId, usize> = self.buses.keys().map(|id| (*id, 0)).collect();
        for e in self
            .edges
            .values()
            .filter(|e| e.enabled && e.kind.is_audio_edge())
        {
            if let Some(d) = deg.get_mut(&e.target) {
                *d += 1;
            }
        }
        let mut q: VecDeque<BusNodeId> = deg
            .iter()
            .filter(|(_, d)| **d == 0)
            .map(|(id, _)| *id)
            .collect();
        let mut order = Vec::new();
        while let Some(n) = q.pop_front() {
            order.push(n);
            for e in self
                .edges
                .values()
                .filter(|e| e.enabled && e.kind.is_audio_edge() && e.source == n)
            {
                if let Some(d) = deg.get_mut(&e.target) {
                    *d = d.saturating_sub(1);
                    if *d == 0 {
                        q.push_back(e.target);
                    }
                }
            }
        }
        let has_cycle = order.len() != self.buses.len();
        (order, has_cycle)
    }

    fn record_audit(
        &mut self,
        kind: AuditEventKind,
        bus_id: Option<BusNodeId>,
        sb_id: Option<SoloBusId>,
        detail: String,
    ) {
        let id = AuditEventId(self.next_audit_id);
        self.next_audit_id = self.next_audit_id.saturating_add(1);
        while self.audit_log.len() >= self.config.max_audit_events {
            self.audit_log.pop_front();
        }
        self.audit_log.push_back(AuditEvent {
            id,
            tick: self.current_tick,
            kind,
            bus_id,
            solo_bus_id: sb_id,
            detail,
        });
    }
}
