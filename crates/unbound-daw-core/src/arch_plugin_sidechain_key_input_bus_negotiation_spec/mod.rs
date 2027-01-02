use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PluginFormat {
    Vst3,
    AudioUnit,
    Clap,
}

impl PluginFormat {
    pub fn label(self) -> &'static str {
        match self {
            Self::Vst3 => "VST3",
            Self::AudioUnit => "AU",
            Self::Clap => "CLAP",
        }
    }

    pub fn activation_prefix(self) -> &'static str {
        match self {
            Self::Vst3 => "vst3.aux_in.active",
            Self::AudioUnit => "au.sidechain.scope_input",
            Self::Clap => "clap.audio_ports.aux_in",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChannelLayout {
    Mono,
    Stereo,
    Lcr,
    Quad,
    Surround51,
    Surround71,
}

impl ChannelLayout {
    pub fn channel_count(self) -> usize {
        match self {
            Self::Mono => 1,
            Self::Stereo => 2,
            Self::Lcr => 3,
            Self::Quad => 4,
            Self::Surround51 => 6,
            Self::Surround71 => 8,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Mono => "单声道(1.0)",
            Self::Stereo => "立体声(2.0)",
            Self::Lcr => "左中右(3.0)",
            Self::Quad => "四声道(4.0)",
            Self::Surround51 => "环绕声(5.1)",
            Self::Surround71 => "环绕声(7.1)",
        }
    }

    pub fn select_strategy(self, target: ChannelLayout) -> DownmixStrategy {
        if self == target {
            return DownmixStrategy::PassThrough;
        }
        match (self, target) {
            (Self::Mono, Self::Stereo) => DownmixStrategy::UpmixDuplicateMono,
            (Self::Stereo, Self::Mono) => DownmixStrategy::StereoToMono,
            (Self::Lcr | Self::Quad | Self::Surround51 | Self::Surround71, Self::Stereo) => {
                DownmixStrategy::SurroundToStereo
            }
            (Self::Lcr | Self::Quad | Self::Surround51 | Self::Surround71, Self::Mono) => {
                DownmixStrategy::SurroundToMono
            }
            _ => {
                if self.channel_count() > target.channel_count() {
                    DownmixStrategy::ChannelDropFallback
                } else {
                    DownmixStrategy::MonoSumAverage
                }
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DownmixStrategy {
    PassThrough,
    UpmixDuplicateMono,
    StereoToMono,
    SurroundToStereo,
    SurroundToMono,
    MonoSumAverage,
    ChannelDropFallback,
}

impl DownmixStrategy {
    pub fn is_lossless(self) -> bool {
        matches!(self, Self::PassThrough | Self::UpmixDuplicateMono)
    }

    pub fn gain_db_attenuation(self) -> f64 {
        match self {
            Self::PassThrough | Self::UpmixDuplicateMono => 0.0,
            Self::StereoToMono => -3.0103,
            Self::SurroundToStereo => -4.7712,
            Self::SurroundToMono => -6.0206,
            Self::MonoSumAverage => -3.0103,
            Self::ChannelDropFallback => 0.0,
        }
    }

    pub fn apply_frame(
        self,
        source_layout: ChannelLayout,
        target_layout: ChannelLayout,
        samples: &[f64],
    ) -> Result<Vec<f64>, SidechainError> {
        let required_count = source_layout.channel_count();
        if samples.len() != required_count {
            return Err(SidechainError::ChannelSampleMismatch {
                layout: source_layout,
                required_count,
                actual_count: samples.len(),
            });
        }

        let target_count = target_layout.channel_count();
        let output = match self {
            Self::PassThrough => samples.to_vec(),
            Self::UpmixDuplicateMono => {
                let first = samples.first().copied().unwrap_or(0.0);
                vec![first; target_count]
            }
            Self::StereoToMono => {
                let left = samples.first().copied().unwrap_or(0.0);
                let right = samples.get(1).copied().unwrap_or(0.0);
                vec![(left + right) * 0.5]
            }
            Self::SurroundToStereo => {
                let mut left_acc = 0.0;
                let mut right_acc = 0.0;
                let mut left_weight = 0.0;
                let mut right_weight = 0.0;
                for (index, sample) in samples.iter().copied().enumerate() {
                    match source_layout {
                        ChannelLayout::Lcr => match index {
                            0 => {
                                left_acc += sample;
                                left_weight += 1.0;
                            }
                            1 => {
                                right_acc += sample;
                                right_weight += 1.0;
                            }
                            _ => {
                                left_acc += sample * 0.7071;
                                right_acc += sample * 0.7071;
                                left_weight += 0.7071;
                                right_weight += 0.7071;
                            }
                        },
                        ChannelLayout::Quad => {
                            if index % 2 == 0 {
                                left_acc += sample;
                                left_weight += 1.0;
                            } else {
                                right_acc += sample;
                                right_weight += 1.0;
                            }
                        }
                        ChannelLayout::Surround51 | ChannelLayout::Surround71 => match index {
                            0 => {
                                left_acc += sample;
                                left_weight += 1.0;
                            }
                            1 => {
                                right_acc += sample;
                                right_weight += 1.0;
                            }
                            2 => {
                                left_acc += sample * 0.7071;
                                right_acc += sample * 0.7071;
                                left_weight += 0.7071;
                                right_weight += 0.7071;
                            }
                            3 => {
                                left_acc += sample * 0.5;
                                right_acc += sample * 0.5;
                                left_weight += 0.5;
                                right_weight += 0.5;
                            }
                            _ => {
                                if index % 2 == 0 {
                                    left_acc += sample * 0.7071;
                                    left_weight += 0.7071;
                                } else {
                                    right_acc += sample * 0.7071;
                                    right_weight += 0.7071;
                                }
                            }
                        },
                        _ => {
                            left_acc += sample;
                            right_acc += sample;
                            left_weight += 1.0;
                            right_weight += 1.0;
                        }
                    }
                }
                let out_l = if left_weight > 0.0 {
                    left_acc / left_weight
                } else {
                    0.0
                };
                let out_r = if right_weight > 0.0 {
                    right_acc / right_weight
                } else {
                    0.0
                };
                vec![out_l, out_r]
            }
            Self::SurroundToMono | Self::MonoSumAverage => {
                let sum: f64 = samples.iter().copied().sum();
                let avg = if required_count > 0 {
                    sum / (required_count as f64)
                } else {
                    0.0
                };
                vec![avg; target_count]
            }
            Self::ChannelDropFallback => {
                let mut truncated = Vec::with_capacity(target_count);
                for index in 0..target_count {
                    truncated.push(samples.get(index).copied().unwrap_or(0.0));
                }
                truncated
            }
        };

        Ok(output)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuxBusDescriptor {
    pub bus_id: String,
    pub plugin_format: PluginFormat,
    pub display_name: String,
    pub supported_layouts: BTreeSet<ChannelLayout>,
    pub preferred_layout: ChannelLayout,
    pub allow_implicit_downmix: bool,
    pub is_default_active: bool,
}

impl AuxBusDescriptor {
    pub fn validate(&self) -> Result<(), SidechainError> {
        if self.bus_id.trim().is_empty() {
            return Err(SidechainError::EmptyIdentifier { field: "bus_id" });
        }
        if self.display_name.trim().is_empty() {
            return Err(SidechainError::EmptyIdentifier {
                field: "display_name",
            });
        }
        if self.supported_layouts.is_empty() {
            return Err(SidechainError::EmptySupportedLayouts {
                bus_id: self.bus_id.clone(),
            });
        }
        if !self.supported_layouts.contains(&self.preferred_layout) {
            return Err(SidechainError::LayoutNegotiationFailed {
                bus_id: self.bus_id.clone(),
                plugin_format: self.plugin_format,
                source_layout: self.preferred_layout,
                preferred_layout: self.preferred_layout,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct NegotiatedBusConfig {
    pub bus_id: String,
    pub plugin_format: PluginFormat,
    pub source_layout: ChannelLayout,
    pub target_layout: ChannelLayout,
    pub strategy: DownmixStrategy,
    pub requires_activation_flag: bool,
    pub format_activation_key: String,
    pub attenuation_db: f64,
}

pub fn negotiate_bus_layout(
    descriptor: &AuxBusDescriptor,
    source_layout: ChannelLayout,
) -> Result<NegotiatedBusConfig, SidechainError> {
    descriptor.validate()?;

    let (target_layout, strategy) = if descriptor.supported_layouts.contains(&source_layout) {
        (source_layout, DownmixStrategy::PassThrough)
    } else if descriptor.allow_implicit_downmix {
        let chosen = descriptor.preferred_layout;
        let selected = source_layout.select_strategy(chosen);
        (chosen, selected)
    } else {
        return Err(SidechainError::LayoutNegotiationFailed {
            bus_id: descriptor.bus_id.clone(),
            plugin_format: descriptor.plugin_format,
            source_layout,
            preferred_layout: descriptor.preferred_layout,
        });
    };

    let requires_activation_flag = !descriptor.is_default_active;
    let format_activation_key = format!(
        "{}:{}",
        descriptor.plugin_format.activation_prefix(),
        descriptor.bus_id
    );

    Ok(NegotiatedBusConfig {
        bus_id: descriptor.bus_id.clone(),
        plugin_format: descriptor.plugin_format,
        source_layout,
        target_layout,
        strategy,
        requires_activation_flag,
        format_activation_key,
        attenuation_db: strategy.gain_db_attenuation(),
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TapPoint {
    PreInsert,
    PreFader,
    PostFader,
    PostPan,
}

impl TapPoint {
    pub fn includes_track_inserts(self) -> bool {
        !matches!(self, Self::PreInsert)
    }

    pub fn includes_track_fader(self) -> bool {
        matches!(self, Self::PostFader | Self::PostPan)
    }

    pub fn includes_track_pan(self) -> bool {
        matches!(self, Self::PostPan)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::PreInsert => "插入前",
            Self::PreFader => "推子前",
            Self::PostFader => "推子后",
            Self::PostPan => "声像后",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SidechainRoute {
    pub route_id: String,
    pub source_track_id: String,
    pub target_track_id: String,
    pub target_plugin_id: String,
    pub target_bus_id: String,
    pub tap_point: TapPoint,
    pub source_layout: ChannelLayout,
    pub send_gain_db: f64,
    pub enabled: bool,
    pub extra_lookahead_samples: u64,
}

impl SidechainRoute {
    pub fn validate(&self) -> Result<(), SidechainError> {
        if self.route_id.trim().is_empty() {
            return Err(SidechainError::EmptyIdentifier { field: "route_id" });
        }
        if self.source_track_id.trim().is_empty() {
            return Err(SidechainError::EmptyIdentifier {
                field: "source_track_id",
            });
        }
        if self.target_track_id.trim().is_empty() {
            return Err(SidechainError::EmptyIdentifier {
                field: "target_track_id",
            });
        }
        if self.target_plugin_id.trim().is_empty() {
            return Err(SidechainError::EmptyIdentifier {
                field: "target_plugin_id",
            });
        }
        if self.target_bus_id.trim().is_empty() {
            return Err(SidechainError::EmptyIdentifier {
                field: "target_bus_id",
            });
        }
        if !self.send_gain_db.is_finite() || self.send_gain_db < -144.0 || self.send_gain_db > 24.0
        {
            return Err(SidechainError::InvalidGainDb {
                route_id: self.route_id.clone(),
                gain_db: self.send_gain_db,
            });
        }
        if self.source_track_id == self.target_track_id {
            return Err(SidechainError::SelfLoopForbidden {
                track_id: self.source_track_id.clone(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackLatencyProfile {
    pub track_id: String,
    pub base_latency_samples: u64,
    pub insert_latency_samples: u64,
    pub plugin_lookahead_samples: u64,
    pub fader_stage_latency_samples: u64,
}

impl TrackLatencyProfile {
    pub fn tap_latency(&self, tap_point: TapPoint) -> u64 {
        match tap_point {
            TapPoint::PreInsert => self.base_latency_samples,
            TapPoint::PreFader => self
                .base_latency_samples
                .saturating_add(self.insert_latency_samples),
            TapPoint::PostFader | TapPoint::PostPan => self
                .base_latency_samples
                .saturating_add(self.insert_latency_samples)
                .saturating_add(self.fader_stage_latency_samples),
        }
    }

    pub fn total_output_latency(&self) -> u64 {
        self.base_latency_samples
            .saturating_add(self.insert_latency_samples)
            .saturating_add(self.plugin_lookahead_samples)
            .saturating_add(self.fader_stage_latency_samples)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AlignmentBudget {
    pub max_compensation_samples: u64,
    pub sample_rate_hz: u32,
}

impl AlignmentBudget {
    pub fn validate(&self) -> Result<(), SidechainError> {
        if self.sample_rate_hz == 0 {
            return Err(SidechainError::InvalidBudget {
                reason: "采样率必须大于 0 Hz".to_string(),
            });
        }
        if self.max_compensation_samples == 0 {
            return Err(SidechainError::InvalidBudget {
                reason: "最大补偿采样数必须大于 0".to_string(),
            });
        }
        Ok(())
    }

    pub fn latency_ms(&self, samples: u64) -> f64 {
        if self.sample_rate_hz == 0 {
            return 0.0;
        }
        (samples as f64) * 1000.0 / (self.sample_rate_hz as f64)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LatencyCompensationPlan {
    pub route_id: String,
    pub source_tap_latency_samples: u64,
    pub target_main_arrival_samples: u64,
    pub key_extra_lookahead_samples: u64,
    pub signed_delta_samples: i128,
    pub key_delay_compensation_samples: u64,
    pub main_delay_compensation_samples: u64,
    pub aligned_arrival_samples: u64,
    pub exceeds_budget: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SidechainExecutionPlan {
    pub ordered_tracks: Vec<String>,
    pub negotiated_buses: BTreeMap<String, NegotiatedBusConfig>,
    pub latency_plans: BTreeMap<String, LatencyCompensationPlan>,
    pub max_applied_compensation_samples: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub enum SidechainError {
    EmptyIdentifier {
        field: &'static str,
    },
    InvalidBudget {
        reason: String,
    },
    InvalidGainDb {
        route_id: String,
        gain_db: f64,
    },
    DuplicateBus {
        plugin_id: String,
        bus_id: String,
    },
    BusNotFound {
        plugin_id: String,
        bus_id: String,
    },
    EmptySupportedLayouts {
        bus_id: String,
    },
    LayoutNegotiationFailed {
        bus_id: String,
        plugin_format: PluginFormat,
        source_layout: ChannelLayout,
        preferred_layout: ChannelLayout,
    },
    ChannelSampleMismatch {
        layout: ChannelLayout,
        required_count: usize,
        actual_count: usize,
    },
    DuplicateRoute {
        route_id: String,
    },
    RouteNotFound {
        route_id: String,
    },
    MissingTrackLatency {
        track_id: String,
    },
    SelfLoopForbidden {
        track_id: String,
    },
    FeedbackCycleDetected {
        cycle_path: String,
    },
    CompensationBudgetExceeded {
        route_id: String,
        required_samples: u64,
        max_samples: u64,
    },
}

impl fmt::Display for SidechainError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyIdentifier { field } => {
                write!(f, "标识符字段不能为空: {field}")
            }
            Self::InvalidBudget { reason } => {
                write!(f, "延迟补偿预算配置无效: {reason}")
            }
            Self::InvalidGainDb { route_id, gain_db } => {
                write!(
                    f,
                    "路由 {route_id} 的发送增益无效 ({gain_db} dB)，允许范围为 -144.0 至 24.0 dB"
                )
            }
            Self::DuplicateBus { plugin_id, bus_id } => {
                write!(f, "插件 {plugin_id} 的辅输入母线 {bus_id} 已存在")
            }
            Self::BusNotFound { plugin_id, bus_id } => {
                write!(f, "未找到插件 {plugin_id} 的辅输入母线 {bus_id}")
            }
            Self::EmptySupportedLayouts { bus_id } => {
                write!(f, "辅输入母线 {bus_id} 未声明任何受支持的通道布局")
            }
            Self::LayoutNegotiationFailed {
                bus_id,
                plugin_format,
                source_layout,
                preferred_layout,
            } => {
                write!(
                    f,
                    "母线 {bus_id}（{}）无法协商通道布局：源布局 {}，首选布局 {}，且未允许隐式降混",
                    plugin_format.label(),
                    source_layout.label(),
                    preferred_layout.label()
                )
            }
            Self::ChannelSampleMismatch {
                layout,
                required_count,
                actual_count,
            } => {
                write!(
                    f,
                    "通道采样数量与布局 {} 不匹配：期望 {required_count}，实际 {actual_count}",
                    layout.label()
                )
            }
            Self::DuplicateRoute { route_id } => {
                write!(f, "侧链路由 {route_id} 已存在")
            }
            Self::RouteNotFound { route_id } => {
                write!(f, "未找到侧链路由 {route_id}")
            }
            Self::MissingTrackLatency { track_id } => {
                write!(f, "缺少轨道 {track_id} 的延迟参数配置")
            }
            Self::SelfLoopForbidden { track_id } => {
                write!(f, "禁止轨道 {track_id} 建立自环侧链路由")
            }
            Self::FeedbackCycleDetected { cycle_path } => {
                write!(f, "检测到侧链反馈环路，已阻断路由: {cycle_path}")
            }
            Self::CompensationBudgetExceeded {
                route_id,
                required_samples,
                max_samples,
            } => {
                write!(
                    f,
                    "路由 {route_id} 所需延迟补偿采样数 {required_samples} 超出预算上限 {max_samples}"
                )
            }
        }
    }
}

impl std::error::Error for SidechainError {}

#[derive(Debug, Clone)]
pub struct SidechainGraph {
    buses: BTreeMap<(String, String), AuxBusDescriptor>,
    latencies: BTreeMap<String, TrackLatencyProfile>,
    routes: BTreeMap<String, SidechainRoute>,
    budget: AlignmentBudget,
}

impl SidechainGraph {
    pub fn new(budget: AlignmentBudget) -> Result<Self, SidechainError> {
        budget.validate()?;
        Ok(Self {
            buses: BTreeMap::new(),
            latencies: BTreeMap::new(),
            routes: BTreeMap::new(),
            budget,
        })
    }

    pub fn budget(&self) -> AlignmentBudget {
        self.budget
    }

    pub fn route_count(&self) -> usize {
        self.routes.len()
    }

    pub fn register_bus(
        &mut self,
        plugin_id: impl Into<String>,
        descriptor: AuxBusDescriptor,
    ) -> Result<(), SidechainError> {
        let plugin_id = plugin_id.into();
        if plugin_id.trim().is_empty() {
            return Err(SidechainError::EmptyIdentifier { field: "plugin_id" });
        }
        descriptor.validate()?;
        let key = (plugin_id.clone(), descriptor.bus_id.clone());
        if self.buses.contains_key(&key) {
            return Err(SidechainError::DuplicateBus {
                plugin_id,
                bus_id: descriptor.bus_id,
            });
        }
        self.buses.insert(key, descriptor);
        Ok(())
    }

    pub fn set_track_latency(
        &mut self,
        profile: TrackLatencyProfile,
    ) -> Result<(), SidechainError> {
        if profile.track_id.trim().is_empty() {
            return Err(SidechainError::EmptyIdentifier { field: "track_id" });
        }
        self.latencies.insert(profile.track_id.clone(), profile);
        Ok(())
    }

    pub fn add_route(
        &mut self,
        route: SidechainRoute,
    ) -> Result<NegotiatedBusConfig, SidechainError> {
        route.validate()?;
        if self.routes.contains_key(&route.route_id) {
            return Err(SidechainError::DuplicateRoute {
                route_id: route.route_id,
            });
        }

        let bus_key = (route.target_plugin_id.clone(), route.target_bus_id.clone());
        let descriptor = self
            .buses
            .get(&bus_key)
            .ok_or_else(|| SidechainError::BusNotFound {
                plugin_id: route.target_plugin_id.clone(),
                bus_id: route.target_bus_id.clone(),
            })?;
        let negotiated = negotiate_bus_layout(descriptor, route.source_layout)?;

        if route.enabled {
            let mut candidate_adjacency = self.build_adjacency();
            candidate_adjacency
                .entry(route.source_track_id.clone())
                .or_default()
                .insert(route.target_track_id.clone());
            candidate_adjacency
                .entry(route.target_track_id.clone())
                .or_default();

            if let Some(cycle) = find_cycle_in_adjacency(&candidate_adjacency) {
                return Err(SidechainError::FeedbackCycleDetected {
                    cycle_path: cycle.join(" -> "),
                });
            }
        }

        self.routes.insert(route.route_id.clone(), route);
        Ok(negotiated)
    }

    pub fn remove_route(&mut self, route_id: &str) -> Result<SidechainRoute, SidechainError> {
        self.routes
            .remove(route_id)
            .ok_or_else(|| SidechainError::RouteNotFound {
                route_id: route_id.to_string(),
            })
    }

    pub fn get_route(&self, route_id: &str) -> Option<&SidechainRoute> {
        self.routes.get(route_id)
    }

    pub fn detect_cycle(&self) -> Option<Vec<String>> {
        let adjacency = self.build_adjacency();
        find_cycle_in_adjacency(&adjacency)
    }

    pub fn topological_order(&self) -> Result<Vec<String>, SidechainError> {
        let adjacency = self.build_adjacency();
        if let Some(cycle) = find_cycle_in_adjacency(&adjacency) {
            return Err(SidechainError::FeedbackCycleDetected {
                cycle_path: cycle.join(" -> "),
            });
        }

        let mut indegree: BTreeMap<String, usize> = BTreeMap::new();
        for node in adjacency.keys() {
            indegree.entry(node.clone()).or_insert(0);
        }
        for targets in adjacency.values() {
            for target in targets {
                let count = indegree.entry(target.clone()).or_insert(0);
                *count += 1;
            }
        }

        let mut ready: BTreeSet<String> = indegree
            .iter()
            .filter_map(|(node, degree)| {
                if *degree == 0 {
                    Some(node.clone())
                } else {
                    None
                }
            })
            .collect();

        let mut order = Vec::with_capacity(adjacency.len());
        while let Some(node) = ready.pop_first() {
            order.push(node.clone());
            if let Some(targets) = adjacency.get(&node) {
                for target in targets {
                    if let Some(degree) = indegree.get_mut(target) {
                        *degree -= 1;
                        if *degree == 0 {
                            ready.insert(target.clone());
                        }
                    }
                }
            }
        }

        Ok(order)
    }

    pub fn compute_latency_plan(
        &self,
        route_id: &str,
    ) -> Result<LatencyCompensationPlan, SidechainError> {
        let route = self
            .routes
            .get(route_id)
            .ok_or_else(|| SidechainError::RouteNotFound {
                route_id: route_id.to_string(),
            })?;

        let source_profile = self.latencies.get(&route.source_track_id).ok_or_else(|| {
            SidechainError::MissingTrackLatency {
                track_id: route.source_track_id.clone(),
            }
        })?;
        let target_profile = self.latencies.get(&route.target_track_id).ok_or_else(|| {
            SidechainError::MissingTrackLatency {
                track_id: route.target_track_id.clone(),
            }
        })?;

        let source_tap_latency = source_profile.tap_latency(route.tap_point);
        let key_effective_arrival =
            source_tap_latency.saturating_add(route.extra_lookahead_samples);
        let target_main_arrival = target_profile
            .base_latency_samples
            .saturating_add(target_profile.insert_latency_samples);

        let signed_delta = (target_main_arrival as i128) - (key_effective_arrival as i128);
        let (key_comp, main_comp) = if signed_delta >= 0 {
            (signed_delta as u64, 0)
        } else {
            (0, (-signed_delta) as u64)
        };
        let required_max = key_comp.max(main_comp);
        let exceeds_budget = required_max > self.budget.max_compensation_samples;
        let aligned_arrival = target_main_arrival.max(key_effective_arrival);

        Ok(LatencyCompensationPlan {
            route_id: route.route_id.clone(),
            source_tap_latency_samples: source_tap_latency,
            target_main_arrival_samples: target_main_arrival,
            key_extra_lookahead_samples: route.extra_lookahead_samples,
            signed_delta_samples: signed_delta,
            key_delay_compensation_samples: key_comp,
            main_delay_compensation_samples: main_comp,
            aligned_arrival_samples: aligned_arrival,
            exceeds_budget,
        })
    }

    pub fn build_execution_plan(&self) -> Result<SidechainExecutionPlan, SidechainError> {
        let ordered_tracks = self.topological_order()?;
        let mut negotiated_buses = BTreeMap::new();
        let mut latency_plans = BTreeMap::new();
        let mut max_applied = 0u64;

        for (route_id, route) in &self.routes {
            if !route.enabled {
                continue;
            }
            let bus_key = (route.target_plugin_id.clone(), route.target_bus_id.clone());
            let descriptor =
                self.buses
                    .get(&bus_key)
                    .ok_or_else(|| SidechainError::BusNotFound {
                        plugin_id: route.target_plugin_id.clone(),
                        bus_id: route.target_bus_id.clone(),
                    })?;
            let negotiated = negotiate_bus_layout(descriptor, route.source_layout)?;
            let plan = self.compute_latency_plan(route_id)?;
            if plan.exceeds_budget {
                let required = plan
                    .key_delay_compensation_samples
                    .max(plan.main_delay_compensation_samples);
                return Err(SidechainError::CompensationBudgetExceeded {
                    route_id: route_id.clone(),
                    required_samples: required,
                    max_samples: self.budget.max_compensation_samples,
                });
            }
            let route_max = plan
                .key_delay_compensation_samples
                .max(plan.main_delay_compensation_samples);
            if route_max > max_applied {
                max_applied = route_max;
            }
            negotiated_buses.insert(route_id.clone(), negotiated);
            latency_plans.insert(route_id.clone(), plan);
        }

        Ok(SidechainExecutionPlan {
            ordered_tracks,
            negotiated_buses,
            latency_plans,
            max_applied_compensation_samples: max_applied,
        })
    }

    fn build_adjacency(&self) -> BTreeMap<String, BTreeSet<String>> {
        let mut adjacency: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for route in self.routes.values() {
            if !route.enabled {
                continue;
            }
            adjacency
                .entry(route.source_track_id.clone())
                .or_default()
                .insert(route.target_track_id.clone());
            adjacency.entry(route.target_track_id.clone()).or_default();
        }
        adjacency
    }
}

fn find_cycle_in_adjacency(adjacency: &BTreeMap<String, BTreeSet<String>>) -> Option<Vec<String>> {
    let mut visited = BTreeSet::new();
    let mut active_stack = BTreeSet::new();
    let mut trail = Vec::new();

    for node in adjacency.keys() {
        if !visited.contains(node) {
            if let Some(cycle) =
                dfs_cycle(node, adjacency, &mut visited, &mut active_stack, &mut trail)
            {
                return Some(cycle);
            }
        }
    }
    None
}

fn dfs_cycle(
    current: &str,
    adjacency: &BTreeMap<String, BTreeSet<String>>,
    visited: &mut BTreeSet<String>,
    active_stack: &mut BTreeSet<String>,
    trail: &mut Vec<String>,
) -> Option<Vec<String>> {
    visited.insert(current.to_string());
    active_stack.insert(current.to_string());
    trail.push(current.to_string());

    if let Some(neighbors) = adjacency.get(current) {
        for next in neighbors {
            if active_stack.contains(next.as_str()) {
                let start_index = trail.iter().position(|item| item == next).unwrap_or(0);
                let mut cycle = trail[start_index..].to_vec();
                cycle.push(next.clone());
                return Some(cycle);
            }
            if !visited.contains(next.as_str()) {
                if let Some(cycle) = dfs_cycle(next, adjacency, visited, active_stack, trail) {
                    return Some(cycle);
                }
            }
        }
    }

    trail.pop();
    active_stack.remove(current);
    None
}

#[cfg(test)]
mod tests;
