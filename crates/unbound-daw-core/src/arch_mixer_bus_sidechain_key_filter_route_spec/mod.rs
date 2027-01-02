use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const MIN_CHANNELS: u16 = 1;
const MAX_CHANNELS: u16 = 64;
const MIN_TRIM_DB: f32 = -60.0;
const MAX_TRIM_DB: f32 = 24.0;
const MIN_FREQ_HZ: f32 = 20.0;
const MAX_FREQ_HZ: f32 = 20_000.0;
const MIN_BELL_GAIN_DB: f32 = -24.0;
const MAX_BELL_GAIN_DB: f32 = 24.0;
const MIN_Q_FACTOR: f32 = 0.1;
const MAX_Q_FACTOR: f32 = 20.0;
const MIN_DIM_DB: f32 = -36.0;
const MAX_DIM_DB: f32 = 0.0;

#[derive(Debug, Clone, PartialEq)]
pub enum SidechainRouteError {
    EmptyIdentifier {
        field: &'static str,
    },
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidChannelCount {
        channels: u16,
    },
    EmptyChannelSelection,
    ChannelIndexOutOfRange {
        channel: u16,
        available: u16,
    },
    InvalidChannelPair {
        left: u16,
        right: u16,
        available: u16,
    },
    InvalidTrimDb {
        value_db: String,
    },
    InvalidDimDb {
        value_db: String,
    },
    InvalidFrequencyHz {
        kind: &'static str,
        freq_hz: String,
        min_hz: f32,
        max_hz: f32,
    },
    InvalidFilterOrder {
        hpf_hz: f32,
        lpf_hz: f32,
    },
    InvalidBellGainDb {
        gain_db: String,
    },
    InvalidQFactor {
        q: String,
    },
    InvalidMaxInputs {
        max_inputs: usize,
    },
    DuplicateNode {
        node_id: String,
    },
    DuplicateRoute {
        route_id: String,
    },
    SourceNotFound {
        source_id: String,
    },
    TargetNotFound {
        target_id: String,
    },
    RouteNotFound {
        route_id: String,
    },
    SelfFeedbackLoop {
        node_id: String,
    },
    CycleDetected {
        path: Vec<String>,
    },
    ChannelCapacityExceeded {
        target_id: String,
        max_inputs: usize,
    },
    InvalidRevision {
        expected: u64,
        actual: u64,
    },
    AuditionConflict {
        active_route_id: String,
    },
    MasterCannotBeSidechainSource {
        node_id: String,
    },
}

impl fmt::Display for SidechainRouteError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyIdentifier { field } => {
                write!(f, "字段 {field} 不能为空或仅包含空白字符")
            }
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(
                    f,
                    "采样率 {sample_rate_hz} Hz 超出支持范围 {MIN_SAMPLE_RATE_HZ}..={MAX_SAMPLE_RATE_HZ} Hz"
                )
            }
            Self::InvalidChannelCount { channels } => {
                write!(
                    f,
                    "通道数 {channels} 无效，必须在 {MIN_CHANNELS}..={MAX_CHANNELS} 范围内"
                )
            }
            Self::EmptyChannelSelection => {
                write!(f, "侧链通道选择集合不能为空")
            }
            Self::ChannelIndexOutOfRange { channel, available } => {
                write!(
                    f,
                    "通道索引 {channel} 越界，源节点仅包含 {available} 个通道"
                )
            }
            Self::InvalidChannelPair {
                left,
                right,
                available,
            } => {
                write!(
                    f,
                    "立体声通道对 ({left}, {right}) 无效，必须互不相同且小于 {available}"
                )
            }
            Self::InvalidTrimDb { value_db } => {
                write!(
                    f,
                    "侧链修剪增益 {value_db} dB 无效，必须是有限数值且位于 {MIN_TRIM_DB}..={MAX_TRIM_DB} dB"
                )
            }
            Self::InvalidDimDb { value_db } => {
                write!(
                    f,
                    "监听衰减值 {value_db} dB 无效，必须是有限数值且位于 {MIN_DIM_DB}..={MAX_DIM_DB} dB"
                )
            }
            Self::InvalidFrequencyHz {
                kind,
                freq_hz,
                min_hz,
                max_hz,
            } => {
                write!(
                    f,
                    "{kind} 频率 {freq_hz} Hz 无效，必须是有限数值且位于 {min_hz}..={max_hz} Hz"
                )
            }
            Self::InvalidFilterOrder { hpf_hz, lpf_hz } => {
                write!(
                    f,
                    "键控滤波频段倒置：高通频率 {hpf_hz} Hz 必须低于低通频率 {lpf_hz} Hz"
                )
            }
            Self::InvalidBellGainDb { gain_db } => {
                write!(
                    f,
                    "键控钟形均衡增益 {gain_db} dB 无效，必须是有限数值且位于 {MIN_BELL_GAIN_DB}..={MAX_BELL_GAIN_DB} dB"
                )
            }
            Self::InvalidQFactor { q } => {
                write!(
                    f,
                    "键控滤波器 Q 值 {q} 无效，必须是有限数值且位于 {MIN_Q_FACTOR}..={MAX_Q_FACTOR}"
                )
            }
            Self::InvalidMaxInputs { max_inputs } => {
                write!(
                    f,
                    "目标节点最大侧链输入数量 {max_inputs} 无效，必须至少为 1"
                )
            }
            Self::DuplicateNode { node_id } => {
                write!(f, "混音节点 {node_id} 已存在，无法重复注册")
            }
            Self::DuplicateRoute { route_id } => {
                write!(f, "侧链路由 {route_id} 已存在，无法重复添加")
            }
            Self::SourceNotFound { source_id } => {
                write!(f, "未找到侧链源节点 {source_id}")
            }
            Self::TargetNotFound { target_id } => {
                write!(f, "未找到侧链目标节点 {target_id}")
            }
            Self::RouteNotFound { route_id } => {
                write!(f, "未找到侧链路由 {route_id}")
            }
            Self::SelfFeedbackLoop { node_id } => {
                write!(f, "禁止自环侧链路由：节点 {node_id} 不能作为自身的侧链输入")
            }
            Self::CycleDetected { path } => {
                write!(f, "检测到侧链反馈环路：{}", path.join(" -> "))
            }
            Self::ChannelCapacityExceeded {
                target_id,
                max_inputs,
            } => {
                write!(
                    f,
                    "目标节点 {target_id} 的侧链输入数量已达上限 {max_inputs}"
                )
            }
            Self::InvalidRevision { expected, actual } => {
                write!(f, "路由修订号冲突：期望 {expected}，实际为 {actual}")
            }
            Self::AuditionConflict { active_route_id } => {
                write!(f, "独占监听模式下存在已激活的试听路由 {active_route_id}")
            }
            Self::MasterCannotBeSidechainSource { node_id } => {
                write!(f, "主输出总线 {node_id} 不允许作为外部侧链键控源")
            }
        }
    }
}

impl Error for SidechainRouteError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BusKind {
    AudioTrack,
    InstrumentTrack,
    AuxBus,
    GroupBus,
    MasterBus,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SidechainNode {
    pub id: String,
    pub label: String,
    pub kind: BusKind,
    pub channel_count: u16,
}

impl SidechainNode {
    pub fn validate(&self) -> Result<(), SidechainRouteError> {
        ensure_non_empty(&self.id, "node.id")?;
        ensure_non_empty(&self.label, "node.label")?;
        if self.channel_count < MIN_CHANNELS || self.channel_count > MAX_CHANNELS {
            return Err(SidechainRouteError::InvalidChannelCount {
                channels: self.channel_count,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TapPoint {
    PreInsert,
    PreFader,
    PostFader,
    PostPan,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChannelSelection {
    MonoChannel(u16),
    StereoPair { left: u16, right: u16 },
    SumAll,
    LeftRightMid,
    LeftRightSide,
    CustomSubset(BTreeSet<u16>),
}

impl ChannelSelection {
    pub fn validate_for_channels(&self, available: u16) -> Result<(), SidechainRouteError> {
        if available < MIN_CHANNELS || available > MAX_CHANNELS {
            return Err(SidechainRouteError::InvalidChannelCount {
                channels: available,
            });
        }
        match self {
            Self::MonoChannel(ch) => {
                if *ch >= available {
                    return Err(SidechainRouteError::ChannelIndexOutOfRange {
                        channel: *ch,
                        available,
                    });
                }
            }
            Self::StereoPair { left, right } => {
                if *left == *right || *left >= available || *right >= available {
                    return Err(SidechainRouteError::InvalidChannelPair {
                        left: *left,
                        right: *right,
                        available,
                    });
                }
            }
            Self::SumAll => {}
            Self::LeftRightMid | Self::LeftRightSide => {
                if available < 2 {
                    return Err(SidechainRouteError::InvalidChannelPair {
                        left: 0,
                        right: 1,
                        available,
                    });
                }
            }
            Self::CustomSubset(channels) => {
                if channels.is_empty() {
                    return Err(SidechainRouteError::EmptyChannelSelection);
                }
                for ch in channels {
                    if *ch >= available {
                        return Err(SidechainRouteError::ChannelIndexOutOfRange {
                            channel: *ch,
                            available,
                        });
                    }
                }
            }
        }
        Ok(())
    }

    pub fn resolve_indices(&self, available: u16) -> Result<Vec<u16>, SidechainRouteError> {
        self.validate_for_channels(available)?;
        let resolved = match self {
            Self::MonoChannel(ch) => vec![*ch],
            Self::StereoPair { left, right } => vec![*left, *right],
            Self::SumAll => (0..available).collect(),
            Self::LeftRightMid | Self::LeftRightSide => vec![0, 1],
            Self::CustomSubset(channels) => channels.iter().copied().collect(),
        };
        Ok(resolved)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FilterSlope {
    Slope12Db,
    Slope24Db,
    Slope36Db,
    Slope48Db,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SidechainKeyFilter {
    pub hpf_enabled: bool,
    pub hpf_freq_hz: f32,
    pub hpf_slope: FilterSlope,
    pub lpf_enabled: bool,
    pub lpf_freq_hz: f32,
    pub lpf_slope: FilterSlope,
    pub bell_enabled: bool,
    pub bell_freq_hz: f32,
    pub bell_gain_db: f32,
    pub bell_q: f32,
}

impl Default for SidechainKeyFilter {
    fn default() -> Self {
        Self {
            hpf_enabled: false,
            hpf_freq_hz: 80.0,
            hpf_slope: FilterSlope::Slope12Db,
            lpf_enabled: false,
            lpf_freq_hz: 12_000.0,
            lpf_slope: FilterSlope::Slope12Db,
            bell_enabled: false,
            bell_freq_hz: 1_000.0,
            bell_gain_db: 0.0,
            bell_q: 1.0,
        }
    }
}

impl SidechainKeyFilter {
    pub fn validate(&self) -> Result<(), SidechainRouteError> {
        validate_freq("高通滤波器", self.hpf_freq_hz)?;
        validate_freq("低通滤波器", self.lpf_freq_hz)?;
        validate_freq("钟形滤波器", self.bell_freq_hz)?;
        if !self.bell_gain_db.is_finite()
            || self.bell_gain_db < MIN_BELL_GAIN_DB
            || self.bell_gain_db > MAX_BELL_GAIN_DB
        {
            return Err(SidechainRouteError::InvalidBellGainDb {
                gain_db: format!("{:.2}", self.bell_gain_db),
            });
        }
        if !self.bell_q.is_finite() || self.bell_q < MIN_Q_FACTOR || self.bell_q > MAX_Q_FACTOR {
            return Err(SidechainRouteError::InvalidQFactor {
                q: format!("{:.2}", self.bell_q),
            });
        }
        if self.hpf_enabled && self.lpf_enabled && self.hpf_freq_hz >= self.lpf_freq_hz {
            return Err(SidechainRouteError::InvalidFilterOrder {
                hpf_hz: self.hpf_freq_hz,
                lpf_hz: self.lpf_freq_hz,
            });
        }
        Ok(())
    }

    pub fn is_active(&self) -> bool {
        self.hpf_enabled || self.lpf_enabled || (self.bell_enabled && self.bell_gain_db.abs() > 0.0)
    }

    pub fn clamp_to_nyquist(&self, sample_rate_hz: u32) -> (f32, f32) {
        let nyquist_limit = (sample_rate_hz as f32 * 0.49).max(MIN_FREQ_HZ);
        let safe_hpf = self.hpf_freq_hz.clamp(MIN_FREQ_HZ, nyquist_limit);
        let safe_lpf = self.lpf_freq_hz.clamp(MIN_FREQ_HZ, nyquist_limit);
        (safe_hpf, safe_lpf)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PolarityInvert {
    Normal,
    Inverted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum KeyAuditionMode {
    Off,
    PreFilterKey,
    PostFilterKey,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AuditionOutputBus {
    ControlRoomMonitor,
    CueHeadphone(u8),
    DedicatedSoloBus,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuditionPolicy {
    ExclusiveSingle,
    AllowMultiMix,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SidechainRouteSpec {
    pub route_id: String,
    pub source_id: String,
    pub target_id: String,
    pub tap_point: TapPoint,
    pub selection: ChannelSelection,
    pub trim_db: f32,
    pub polarity: PolarityInvert,
    pub filter: SidechainKeyFilter,
    pub enabled: bool,
    pub delay_compensation_samples: u32,
    pub revision: u64,
}

impl SidechainRouteSpec {
    pub fn validate_local(&self) -> Result<(), SidechainRouteError> {
        ensure_non_empty(&self.route_id, "route.route_id")?;
        ensure_non_empty(&self.source_id, "route.source_id")?;
        ensure_non_empty(&self.target_id, "route.target_id")?;
        if self.source_id == self.target_id {
            return Err(SidechainRouteError::SelfFeedbackLoop {
                node_id: self.source_id.clone(),
            });
        }
        if !self.trim_db.is_finite() || self.trim_db < MIN_TRIM_DB || self.trim_db > MAX_TRIM_DB {
            return Err(SidechainRouteError::InvalidTrimDb {
                value_db: format!("{:.2}", self.trim_db),
            });
        }
        self.filter.validate()
    }

    pub fn linear_gain(&self) -> f32 {
        let magnitude = 10.0_f32.powf(self.trim_db / 20.0);
        match self.polarity {
            PolarityInvert::Normal => magnitude,
            PolarityInvert::Inverted => -magnitude,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AuditionState {
    pub active_routes: BTreeMap<String, KeyAuditionMode>,
    pub output_bus: AuditionOutputBus,
    pub policy: AuditionPolicy,
    pub monitor_dim_db: f32,
}

impl AuditionState {
    pub fn new(
        policy: AuditionPolicy,
        output_bus: AuditionOutputBus,
        monitor_dim_db: f32,
    ) -> Result<Self, SidechainRouteError> {
        if !monitor_dim_db.is_finite() || monitor_dim_db < MIN_DIM_DB || monitor_dim_db > MAX_DIM_DB
        {
            return Err(SidechainRouteError::InvalidDimDb {
                value_db: format!("{:.2}", monitor_dim_db),
            });
        }
        Ok(Self {
            active_routes: BTreeMap::new(),
            output_bus,
            policy,
            monitor_dim_db,
        })
    }

    pub fn is_active(&self) -> bool {
        !self.active_routes.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct EffectiveKeyPlan {
    pub route_id: String,
    pub source_id: String,
    pub target_id: String,
    pub tap_point: TapPoint,
    pub resolved_channels: Vec<u16>,
    pub linear_gain: f32,
    pub filter_active: bool,
    pub audition_mode: KeyAuditionMode,
    pub is_audition_monitored: bool,
    pub nyquist_safe_hpf_hz: f32,
    pub nyquist_safe_lpf_hz: f32,
    pub delay_compensation_samples: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AuditEventKind {
    NodeRegistered,
    RouteAdded,
    RouteUpdated,
    RouteRemoved,
    TapChanged,
    SelectionChanged,
    FilterChanged,
    AuditionToggled,
    AuditionCleared,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditEntry {
    pub seq: u64,
    pub kind: AuditEventKind,
    pub entity_id: String,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoutingSummary {
    pub total_nodes: usize,
    pub total_routes: usize,
    pub enabled_routes: usize,
    pub filtered_routes: usize,
    pub auditioned_routes: usize,
    pub counts_by_tap: BTreeMap<TapPoint, usize>,
    pub fan_in_by_target: BTreeMap<String, usize>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SidechainRoutingTable {
    sample_rate_hz: u32,
    max_inputs_per_target: usize,
    nodes: BTreeMap<String, SidechainNode>,
    routes: BTreeMap<String, SidechainRouteSpec>,
    audition: AuditionState,
    audit_log: Vec<AuditEntry>,
    next_seq: u64,
}

impl SidechainRoutingTable {
    pub fn new(
        sample_rate_hz: u32,
        max_inputs_per_target: usize,
        policy: AuditionPolicy,
        output_bus: AuditionOutputBus,
        monitor_dim_db: f32,
    ) -> Result<Self, SidechainRouteError> {
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
            return Err(SidechainRouteError::InvalidSampleRate { sample_rate_hz });
        }
        if max_inputs_per_target == 0 {
            return Err(SidechainRouteError::InvalidMaxInputs {
                max_inputs: max_inputs_per_target,
            });
        }
        let audition = AuditionState::new(policy, output_bus, monitor_dim_db)?;
        Ok(Self {
            sample_rate_hz,
            max_inputs_per_target,
            nodes: BTreeMap::new(),
            routes: BTreeMap::new(),
            audition,
            audit_log: Vec::new(),
            next_seq: 1,
        })
    }

    pub fn sample_rate_hz(&self) -> u32 {
        self.sample_rate_hz
    }

    pub fn audition_state(&self) -> &AuditionState {
        &self.audition
    }

    pub fn audit_log(&self) -> &[AuditEntry] {
        &self.audit_log
    }

    pub fn get_route(&self, route_id: &str) -> Option<&SidechainRouteSpec> {
        self.routes.get(route_id)
    }

    pub fn register_node(&mut self, node: SidechainNode) -> Result<(), SidechainRouteError> {
        node.validate()?;
        if self.nodes.contains_key(&node.id) {
            return Err(SidechainRouteError::DuplicateNode { node_id: node.id });
        }
        let id = node.id.clone();
        let detail = format!("通道数={}", node.channel_count);
        self.nodes.insert(id.clone(), node);
        self.record_audit(AuditEventKind::NodeRegistered, id, detail);
        Ok(())
    }

    pub fn add_route(&mut self, mut route: SidechainRouteSpec) -> Result<(), SidechainRouteError> {
        route.validate_local()?;
        if self.routes.contains_key(&route.route_id) {
            return Err(SidechainRouteError::DuplicateRoute {
                route_id: route.route_id,
            });
        }
        let source = self.nodes.get(&route.source_id).ok_or_else(|| {
            SidechainRouteError::SourceNotFound {
                source_id: route.source_id.clone(),
            }
        })?;
        if source.kind == BusKind::MasterBus {
            return Err(SidechainRouteError::MasterCannotBeSidechainSource {
                node_id: source.id.clone(),
            });
        }
        if !self.nodes.contains_key(&route.target_id) {
            return Err(SidechainRouteError::TargetNotFound {
                target_id: route.target_id.clone(),
            });
        }
        route
            .selection
            .validate_for_channels(source.channel_count)?;

        let current_fan_in = self
            .routes
            .values()
            .filter(|r| r.target_id == route.target_id)
            .count();
        if current_fan_in >= self.max_inputs_per_target {
            return Err(SidechainRouteError::ChannelCapacityExceeded {
                target_id: route.target_id.clone(),
                max_inputs: self.max_inputs_per_target,
            });
        }

        self.check_cycle_after_insert(&route.source_id, &route.target_id)?;
        route.revision = 1;
        let id = route.route_id.clone();
        let detail = format!("{}->{}", route.source_id, route.target_id);
        self.routes.insert(id.clone(), route);
        self.record_audit(AuditEventKind::RouteAdded, id, detail);
        Ok(())
    }

    pub fn update_route(
        &mut self,
        route_id: &str,
        expected_revision: u64,
        mut updated: SidechainRouteSpec,
    ) -> Result<(), SidechainRouteError> {
        updated.validate_local()?;
        let existing =
            self.routes
                .get(route_id)
                .ok_or_else(|| SidechainRouteError::RouteNotFound {
                    route_id: route_id.to_owned(),
                })?;
        if existing.revision != expected_revision {
            return Err(SidechainRouteError::InvalidRevision {
                expected: expected_revision,
                actual: existing.revision,
            });
        }
        let source = self.nodes.get(&updated.source_id).ok_or_else(|| {
            SidechainRouteError::SourceNotFound {
                source_id: updated.source_id.clone(),
            }
        })?;
        if source.kind == BusKind::MasterBus {
            return Err(SidechainRouteError::MasterCannotBeSidechainSource {
                node_id: source.id.clone(),
            });
        }
        if !self.nodes.contains_key(&updated.target_id) {
            return Err(SidechainRouteError::TargetNotFound {
                target_id: updated.target_id.clone(),
            });
        }
        updated
            .selection
            .validate_for_channels(source.channel_count)?;

        if updated.target_id != existing.target_id {
            let fan_in = self
                .routes
                .values()
                .filter(|r| r.route_id != route_id && r.target_id == updated.target_id)
                .count();
            if fan_in >= self.max_inputs_per_target {
                return Err(SidechainRouteError::ChannelCapacityExceeded {
                    target_id: updated.target_id.clone(),
                    max_inputs: self.max_inputs_per_target,
                });
            }
        }

        self.check_cycle_after_replace(route_id, &updated.source_id, &updated.target_id)?;
        updated.route_id = route_id.to_owned();
        updated.revision = expected_revision.saturating_add(1);
        let detail = format!("rev={}", updated.revision);
        self.routes.insert(route_id.to_owned(), updated);
        self.record_audit(AuditEventKind::RouteUpdated, route_id.to_owned(), detail);
        Ok(())
    }

    pub fn remove_route(
        &mut self,
        route_id: &str,
    ) -> Result<SidechainRouteSpec, SidechainRouteError> {
        let removed =
            self.routes
                .remove(route_id)
                .ok_or_else(|| SidechainRouteError::RouteNotFound {
                    route_id: route_id.to_owned(),
                })?;
        self.audition.active_routes.remove(route_id);
        self.record_audit(
            AuditEventKind::RouteRemoved,
            route_id.to_owned(),
            format!("{}->{}", removed.source_id, removed.target_id),
        );
        Ok(removed)
    }

    pub fn set_tap_point(
        &mut self,
        route_id: &str,
        expected_revision: u64,
        tap_point: TapPoint,
    ) -> Result<(), SidechainRouteError> {
        let route =
            self.routes
                .get_mut(route_id)
                .ok_or_else(|| SidechainRouteError::RouteNotFound {
                    route_id: route_id.to_owned(),
                })?;
        if route.revision != expected_revision {
            return Err(SidechainRouteError::InvalidRevision {
                expected: expected_revision,
                actual: route.revision,
            });
        }
        route.tap_point = tap_point;
        route.revision = expected_revision.saturating_add(1);
        self.record_audit(
            AuditEventKind::TapChanged,
            route_id.to_owned(),
            format!("{tap_point:?}"),
        );
        Ok(())
    }

    pub fn set_channel_selection(
        &mut self,
        route_id: &str,
        expected_revision: u64,
        selection: ChannelSelection,
    ) -> Result<(), SidechainRouteError> {
        let source_id = {
            let route =
                self.routes
                    .get(route_id)
                    .ok_or_else(|| SidechainRouteError::RouteNotFound {
                        route_id: route_id.to_owned(),
                    })?;
            if route.revision != expected_revision {
                return Err(SidechainRouteError::InvalidRevision {
                    expected: expected_revision,
                    actual: route.revision,
                });
            }
            route.source_id.clone()
        };
        let available = self
            .nodes
            .get(&source_id)
            .ok_or_else(|| SidechainRouteError::SourceNotFound { source_id })?
            .channel_count;
        selection.validate_for_channels(available)?;
        if let Some(route) = self.routes.get_mut(route_id) {
            route.selection = selection;
            route.revision = expected_revision.saturating_add(1);
        }
        self.record_audit(
            AuditEventKind::SelectionChanged,
            route_id.to_owned(),
            format!("rev={}", expected_revision.saturating_add(1)),
        );
        Ok(())
    }

    pub fn set_filter(
        &mut self,
        route_id: &str,
        expected_revision: u64,
        filter: SidechainKeyFilter,
    ) -> Result<(), SidechainRouteError> {
        filter.validate()?;
        let route =
            self.routes
                .get_mut(route_id)
                .ok_or_else(|| SidechainRouteError::RouteNotFound {
                    route_id: route_id.to_owned(),
                })?;
        if route.revision != expected_revision {
            return Err(SidechainRouteError::InvalidRevision {
                expected: expected_revision,
                actual: route.revision,
            });
        }
        let active = filter.is_active();
        route.filter = filter;
        route.revision = expected_revision.saturating_add(1);
        self.record_audit(
            AuditEventKind::FilterChanged,
            route_id.to_owned(),
            format!("active={active}"),
        );
        Ok(())
    }

    pub fn set_audition(
        &mut self,
        route_id: &str,
        mode: KeyAuditionMode,
    ) -> Result<(), SidechainRouteError> {
        if !self.routes.contains_key(route_id) {
            return Err(SidechainRouteError::RouteNotFound {
                route_id: route_id.to_owned(),
            });
        }
        if mode == KeyAuditionMode::Off {
            self.audition.active_routes.remove(route_id);
        } else {
            if self.audition.policy == AuditionPolicy::ExclusiveSingle {
                if let Some((active_id, _)) = self
                    .audition
                    .active_routes
                    .iter()
                    .find(|(id, _)| id.as_str() != route_id)
                {
                    return Err(SidechainRouteError::AuditionConflict {
                        active_route_id: active_id.clone(),
                    });
                }
            }
            self.audition
                .active_routes
                .insert(route_id.to_owned(), mode);
        }
        self.record_audit(
            AuditEventKind::AuditionToggled,
            route_id.to_owned(),
            format!("{mode:?}"),
        );
        Ok(())
    }

    pub fn clear_audition(&mut self) -> usize {
        let cleared = self.audition.active_routes.len();
        self.audition.active_routes.clear();
        if cleared > 0 {
            self.record_audit(
                AuditEventKind::AuditionCleared,
                "audition".to_owned(),
                format!("cleared={cleared}"),
            );
        }
        cleared
    }

    pub fn build_execution_plan(&self) -> Result<Vec<EffectiveKeyPlan>, SidechainRouteError> {
        let mut plan = Vec::with_capacity(self.routes.len());
        for route in self.routes.values() {
            if !route.enabled {
                continue;
            }
            let source = self.nodes.get(&route.source_id).ok_or_else(|| {
                SidechainRouteError::SourceNotFound {
                    source_id: route.source_id.clone(),
                }
            })?;
            let resolved_channels = route.selection.resolve_indices(source.channel_count)?;
            let (nyquist_safe_hpf_hz, nyquist_safe_lpf_hz) =
                route.filter.clamp_to_nyquist(self.sample_rate_hz);
            let audition_mode = self
                .audition
                .active_routes
                .get(&route.route_id)
                .copied()
                .unwrap_or(KeyAuditionMode::Off);
            plan.push(EffectiveKeyPlan {
                route_id: route.route_id.clone(),
                source_id: route.source_id.clone(),
                target_id: route.target_id.clone(),
                tap_point: route.tap_point,
                resolved_channels,
                linear_gain: route.linear_gain(),
                filter_active: route.filter.is_active(),
                audition_mode,
                is_audition_monitored: audition_mode != KeyAuditionMode::Off,
                nyquist_safe_hpf_hz,
                nyquist_safe_lpf_hz,
                delay_compensation_samples: route.delay_compensation_samples,
            });
        }
        Ok(plan)
    }

    pub fn summary(&self) -> RoutingSummary {
        let mut enabled_routes = 0usize;
        let mut filtered_routes = 0usize;
        let mut counts_by_tap = BTreeMap::new();
        let mut fan_in_by_target = BTreeMap::new();
        for route in self.routes.values() {
            if route.enabled {
                enabled_routes += 1;
            }
            if route.filter.is_active() {
                filtered_routes += 1;
            }
            *counts_by_tap.entry(route.tap_point).or_insert(0) += 1;
            *fan_in_by_target.entry(route.target_id.clone()).or_insert(0) += 1;
        }
        RoutingSummary {
            total_nodes: self.nodes.len(),
            total_routes: self.routes.len(),
            enabled_routes,
            filtered_routes,
            auditioned_routes: self.audition.active_routes.len(),
            counts_by_tap,
            fan_in_by_target,
        }
    }

    fn check_cycle_after_insert(
        &self,
        new_source: &str,
        new_target: &str,
    ) -> Result<(), SidechainRouteError> {
        let mut adjacency: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for route in self.routes.values() {
            adjacency
                .entry(route.source_id.clone())
                .or_default()
                .insert(route.target_id.clone());
        }
        adjacency
            .entry(new_source.to_owned())
            .or_default()
            .insert(new_target.to_owned());
        if let Some(path) = find_path(&adjacency, new_target, new_source) {
            let mut full = vec![new_source.to_owned()];
            full.extend(path);
            return Err(SidechainRouteError::CycleDetected { path: full });
        }
        Ok(())
    }

    fn check_cycle_after_replace(
        &self,
        replaced_id: &str,
        new_source: &str,
        new_target: &str,
    ) -> Result<(), SidechainRouteError> {
        let mut adjacency: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for route in self.routes.values() {
            if route.route_id == replaced_id {
                continue;
            }
            adjacency
                .entry(route.source_id.clone())
                .or_default()
                .insert(route.target_id.clone());
        }
        adjacency
            .entry(new_source.to_owned())
            .or_default()
            .insert(new_target.to_owned());
        if let Some(path) = find_path(&adjacency, new_target, new_source) {
            let mut full = vec![new_source.to_owned()];
            full.extend(path);
            return Err(SidechainRouteError::CycleDetected { path: full });
        }
        Ok(())
    }

    fn record_audit(&mut self, kind: AuditEventKind, entity_id: String, detail: String) {
        let seq = self.next_seq;
        self.next_seq = self.next_seq.saturating_add(1);
        self.audit_log.push(AuditEntry {
            seq,
            kind,
            entity_id,
            detail,
        });
    }
}

fn find_path(
    adjacency: &BTreeMap<String, BTreeSet<String>>,
    start: &str,
    goal: &str,
) -> Option<Vec<String>> {
    let mut visited = BTreeSet::new();
    let mut stack = vec![vec![start.to_owned()]];
    while let Some(path) = stack.pop() {
        let current = path.last()?;
        if current == goal {
            return Some(path);
        }
        if !visited.insert(current.clone()) {
            continue;
        }
        if let Some(neighbors) = adjacency.get(current) {
            for next in neighbors {
                if !visited.contains(next) {
                    let mut next_path = path.clone();
                    next_path.push(next.clone());
                    stack.push(next_path);
                }
            }
        }
    }
    None
}

fn ensure_non_empty(value: &str, field: &'static str) -> Result<(), SidechainRouteError> {
    if value.trim().is_empty() {
        return Err(SidechainRouteError::EmptyIdentifier { field });
    }
    Ok(())
}

fn validate_freq(kind: &'static str, freq_hz: f32) -> Result<(), SidechainRouteError> {
    if !freq_hz.is_finite() || freq_hz < MIN_FREQ_HZ || freq_hz > MAX_FREQ_HZ {
        return Err(SidechainRouteError::InvalidFrequencyHz {
            kind,
            freq_hz: format!("{:.2}", freq_hz),
            min_hz: MIN_FREQ_HZ,
            max_hz: MAX_FREQ_HZ,
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests;
