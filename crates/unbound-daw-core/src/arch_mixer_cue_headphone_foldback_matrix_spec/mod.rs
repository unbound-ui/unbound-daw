use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const DEFAULT_MAX_BUSES: usize = 16;
const DEFAULT_MAX_CHANNELS: usize = 128;
const DEFAULT_MIN_GAIN_DB: f64 = -96.0;
const DEFAULT_MAX_GAIN_DB: f64 = 12.0;
const DEFAULT_MAX_LATENCY_SAMPLES: u32 = 48000;
const MIN_SILENCE_DB: f64 = -96.0;
const FNV_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x100000001b3;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct CueBusId(pub u32);

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct SourceChannelId(pub u32);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SendTapPoint {
    PreFader,
    PreInsert,
    PostFader,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CueMixMode {
    Independent,
    FollowMainFader,
    FollowMainPan,
    FollowMainBoth,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DelayBypassMode {
    Compensated,
    DirectZeroLatency,
    LowLatencyThreshold { max_samples: u32 },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TalkbackMode {
    Dimmed,
    Replace,
    Summing,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StereoMode {
    Stereo,
    DualMono,
    MonoSum,
}

#[derive(Clone, Debug, PartialEq)]
pub enum CueError {
    InvalidMatrixConfig,
    BusLimitExceeded { max_buses: usize },
    ChannelLimitExceeded { max_channels: usize },
    DuplicateBus { bus_id: u32 },
    BusNotFound { bus_id: u32 },
    DuplicateChannel { channel_id: u32 },
    ChannelNotFound { channel_id: u32 },
    InvalidGainValue,
    InvalidGainRange { db: i32, min_db: i32, max_db: i32 },
    InvalidPanValue,
    InvalidTalkbackDuckDb,
    InvalidSafetyCeilingDb,
    InvalidLatencySamples { samples: u32, max_samples: u32 },
    HardwareOutputConflict { output_port: u16, existing_bus: u32 },
    RouteNotFound { bus_id: u32, channel_id: u32 },
    EmptyBusName,
    EmptyChannelName,
    SnapshotChecksumMismatch { expected: u64, actual: u64 },
}

impl fmt::Display for CueError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidMatrixConfig => write!(f, "返听矩阵配置参数无效"),
            Self::BusLimitExceeded { max_buses } => {
                write!(f, "返听母线数量超出上限 {max_buses}")
            }
            Self::ChannelLimitExceeded { max_channels } => {
                write!(f, "源通道数量超出上限 {max_channels}")
            }
            Self::DuplicateBus { bus_id } => write!(f, "返听母线编号 {bus_id} 重复"),
            Self::BusNotFound { bus_id } => write!(f, "未找到返听母线编号 {bus_id}"),
            Self::DuplicateChannel { channel_id } => {
                write!(f, "源通道编号 {channel_id} 重复")
            }
            Self::ChannelNotFound { channel_id } => {
                write!(f, "未找到源通道编号 {channel_id}")
            }
            Self::InvalidGainValue => write!(f, "增益数值必须为有限实数"),
            Self::InvalidGainRange { db, min_db, max_db } => {
                write!(f, "增益 {db} 分贝超出允许范围 {min_db} 至 {max_db} 分贝")
            }
            Self::InvalidPanValue => write!(f, "声像数值必须位于负一至正一之间"),
            Self::InvalidTalkbackDuckDb => {
                write!(f, "对讲闪避衰减必须位于负六十至零分贝之间")
            }
            Self::InvalidSafetyCeilingDb => {
                write!(f, "耳机保护限幅上限必须位于负十二至零分贝之间")
            }
            Self::InvalidLatencySamples {
                samples,
                max_samples,
            } => {
                write!(f, "延迟采样数 {samples} 超出上限 {max_samples}")
            }
            Self::HardwareOutputConflict {
                output_port,
                existing_bus,
            } => {
                write!(
                    f,
                    "物理输出端口 {output_port} 已被返听母线 {existing_bus} 占用"
                )
            }
            Self::RouteNotFound { bus_id, channel_id } => {
                write!(f, "未找到母线 {bus_id} 与通道 {channel_id} 的发送路由")
            }
            Self::EmptyBusName => write!(f, "返听母线名称不能为空"),
            Self::EmptyChannelName => write!(f, "源通道名称不能为空"),
            Self::SnapshotChecksumMismatch { expected, actual } => {
                write!(f, "快照校验和不匹配，期望 {expected}，实际 {actual}")
            }
        }
    }
}

impl Error for CueError {}

#[derive(Clone, Debug, PartialEq)]
pub struct MatrixConfig {
    pub max_cue_buses: usize,
    pub max_channels: usize,
    pub min_gain_db: f64,
    pub max_gain_db: f64,
    pub max_latency_samples: u32,
    pub allow_shared_output_ports: bool,
}

impl Default for MatrixConfig {
    fn default() -> Self {
        Self {
            max_cue_buses: DEFAULT_MAX_BUSES,
            max_channels: DEFAULT_MAX_CHANNELS,
            min_gain_db: DEFAULT_MIN_GAIN_DB,
            max_gain_db: DEFAULT_MAX_GAIN_DB,
            max_latency_samples: DEFAULT_MAX_LATENCY_SAMPLES,
            allow_shared_output_ports: false,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct CueBusConfig {
    pub bus_id: CueBusId,
    pub name: String,
    pub output_port: u16,
    pub stereo_mode: StereoMode,
    pub mix_mode: CueMixMode,
    pub bypass_mode: DelayBypassMode,
    pub master_gain_db: f64,
    pub master_pan: f64,
    pub muted: bool,
    pub solo: bool,
    pub talkback_enabled: bool,
    pub talkback_mode: TalkbackMode,
    pub talkback_duck_db: f64,
    pub safety_ceiling_db: f64,
    pub max_bypass_latency_samples: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SourceChannelSpec {
    pub channel_id: SourceChannelId,
    pub name: String,
    pub main_gain_db: f64,
    pub main_pan: f64,
    pub insert_latency_samples: u32,
    pub hardware_input_latency_samples: u32,
    pub record_armed: bool,
    pub main_muted: bool,
    pub is_click_or_guide: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CueSendRoute {
    pub bus_id: CueBusId,
    pub channel_id: SourceChannelId,
    pub enabled: bool,
    pub gain_db: f64,
    pub pan: f64,
    pub tap_point: SendTapPoint,
    pub muted: bool,
    pub invert_phase: bool,
    pub force_low_latency: bool,
    pub bypass_inserts_in_cue: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ResolvedRouteState {
    pub bus_id: CueBusId,
    pub channel_id: SourceChannelId,
    pub effective_gain_db: f64,
    pub effective_gain_linear: f64,
    pub effective_pan: f64,
    pub left_weight: f64,
    pub right_weight: f64,
    pub phase_sign: f64,
    pub active: bool,
    pub bypassed_latency_samples: u32,
    pub effective_latency_samples: u32,
    pub talkback_duck_applied_db: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CueBusEvaluation {
    pub bus_id: CueBusId,
    pub active_routes: Vec<ResolvedRouteState>,
    pub bypassed_channel_ids: BTreeSet<SourceChannelId>,
    pub max_effective_latency_samples: u32,
    pub total_saved_latency_samples: u32,
    pub master_gain_linear: f64,
    pub safety_ceiling_linear: f64,
    pub talkback_active: bool,
    pub has_solo_override: bool,
    pub audit_checksum: u64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MatrixSummary {
    pub bus_count: usize,
    pub channel_count: usize,
    pub route_count: usize,
    pub soloed_bus_count: usize,
    pub bypassed_bus_count: usize,
    pub talkback_pressed: bool,
    pub revision: u64,
}

#[derive(Clone, Debug)]
pub struct CueFoldbackMatrix {
    config: MatrixConfig,
    buses: BTreeMap<CueBusId, CueBusConfig>,
    channels: BTreeMap<SourceChannelId, SourceChannelSpec>,
    routes: BTreeMap<(CueBusId, SourceChannelId), CueSendRoute>,
    talkback_pressed: bool,
    revision: u64,
}

fn db_to_linear(db: f64) -> f64 {
    if db <= MIN_SILENCE_DB {
        0.0
    } else {
        10.0_f64.powf(db / 20.0)
    }
}

fn pan_to_weights(pan: f64, stereo_mode: StereoMode) -> (f64, f64) {
    match stereo_mode {
        StereoMode::MonoSum => (1.0, 1.0),
        StereoMode::DualMono => {
            let clamped = pan.clamp(-1.0, 1.0);
            let left = ((1.0 - clamped) * 0.5).clamp(0.0, 1.0);
            let right = ((1.0 + clamped) * 0.5).clamp(0.0, 1.0);
            (left, right)
        }
        StereoMode::Stereo => {
            let angle = (pan.clamp(-1.0, 1.0) + 1.0) * core::f64::consts::FRAC_PI_4;
            (angle.cos(), angle.sin())
        }
    }
}

fn fnv_update_bytes(state: &mut u64, bytes: &[u8]) {
    for byte in bytes {
        *state ^= u64::from(*byte);
        *state = state.wrapping_mul(FNV_PRIME);
    }
}

fn fnv_update_u64(state: &mut u64, value: u64) {
    fnv_update_bytes(state, &value.to_le_bytes());
}

fn fnv_update_f64(state: &mut u64, value: f64) {
    fnv_update_u64(state, value.to_bits());
}

fn validate_gain(db: f64, min_db: f64, max_db: f64) -> Result<(), CueError> {
    if !db.is_finite() {
        return Err(CueError::InvalidGainValue);
    }
    if db < min_db || db > max_db {
        return Err(CueError::InvalidGainRange {
            db: db.round() as i32,
            min_db: min_db.round() as i32,
            max_db: max_db.round() as i32,
        });
    }
    Ok(())
}

fn validate_pan(pan: f64) -> Result<(), CueError> {
    if !pan.is_finite() || !(-1.0..=1.0).contains(&pan) {
        return Err(CueError::InvalidPanValue);
    }
    Ok(())
}

fn validate_config(config: &MatrixConfig) -> Result<(), CueError> {
    if config.max_cue_buses == 0 || config.max_channels == 0 {
        return Err(CueError::InvalidMatrixConfig);
    }
    if !config.min_gain_db.is_finite()
        || !config.max_gain_db.is_finite()
        || config.min_gain_db >= config.max_gain_db
    {
        return Err(CueError::InvalidMatrixConfig);
    }
    Ok(())
}

impl CueFoldbackMatrix {
    pub fn new(config: MatrixConfig) -> Result<Self, CueError> {
        validate_config(&config)?;
        Ok(Self {
            config,
            buses: BTreeMap::new(),
            channels: BTreeMap::new(),
            routes: BTreeMap::new(),
            talkback_pressed: false,
            revision: 0,
        })
    }

    pub fn default_studio() -> Self {
        Self {
            config: MatrixConfig::default(),
            buses: BTreeMap::new(),
            channels: BTreeMap::new(),
            routes: BTreeMap::new(),
            talkback_pressed: false,
            revision: 0,
        }
    }

    pub fn config(&self) -> &MatrixConfig {
        &self.config
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn talkback_pressed(&self) -> bool {
        self.talkback_pressed
    }

    pub fn set_talkback_pressed(&mut self, pressed: bool) {
        if self.talkback_pressed != pressed {
            self.talkback_pressed = pressed;
            self.revision = self.revision.saturating_add(1);
        }
    }

    pub fn register_bus(&mut self, bus: CueBusConfig) -> Result<(), CueError> {
        if self.buses.len() >= self.config.max_cue_buses {
            return Err(CueError::BusLimitExceeded {
                max_buses: self.config.max_cue_buses,
            });
        }
        if self.buses.contains_key(&bus.bus_id) {
            return Err(CueError::DuplicateBus {
                bus_id: bus.bus_id.0,
            });
        }
        if bus.name.trim().is_empty() {
            return Err(CueError::EmptyBusName);
        }
        validate_gain(
            bus.master_gain_db,
            self.config.min_gain_db,
            self.config.max_gain_db,
        )?;
        validate_pan(bus.master_pan)?;
        if !bus.talkback_duck_db.is_finite() || !(-60.0..=0.0).contains(&bus.talkback_duck_db) {
            return Err(CueError::InvalidTalkbackDuckDb);
        }
        if !bus.safety_ceiling_db.is_finite() || !(-12.0..=0.0).contains(&bus.safety_ceiling_db) {
            return Err(CueError::InvalidSafetyCeilingDb);
        }
        if bus.max_bypass_latency_samples > self.config.max_latency_samples {
            return Err(CueError::InvalidLatencySamples {
                samples: bus.max_bypass_latency_samples,
                max_samples: self.config.max_latency_samples,
            });
        }
        if let DelayBypassMode::LowLatencyThreshold { max_samples } = bus.bypass_mode
            && max_samples > self.config.max_latency_samples
        {
            return Err(CueError::InvalidLatencySamples {
                samples: max_samples,
                max_samples: self.config.max_latency_samples,
            });
        }
        if !self.config.allow_shared_output_ports {
            for existing in self.buses.values() {
                if existing.output_port == bus.output_port {
                    return Err(CueError::HardwareOutputConflict {
                        output_port: bus.output_port,
                        existing_bus: existing.bus_id.0,
                    });
                }
            }
        }
        self.buses.insert(bus.bus_id, bus);
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn remove_bus(&mut self, bus_id: CueBusId) -> Result<CueBusConfig, CueError> {
        let removed = self
            .buses
            .remove(&bus_id)
            .ok_or(CueError::BusNotFound { bus_id: bus_id.0 })?;
        self.routes.retain(|(b, _), _| *b != bus_id);
        self.revision = self.revision.saturating_add(1);
        Ok(removed)
    }

    pub fn register_channel(&mut self, channel: SourceChannelSpec) -> Result<(), CueError> {
        if self.channels.len() >= self.config.max_channels {
            return Err(CueError::ChannelLimitExceeded {
                max_channels: self.config.max_channels,
            });
        }
        if self.channels.contains_key(&channel.channel_id) {
            return Err(CueError::DuplicateChannel {
                channel_id: channel.channel_id.0,
            });
        }
        if channel.name.trim().is_empty() {
            return Err(CueError::EmptyChannelName);
        }
        validate_gain(
            channel.main_gain_db,
            self.config.min_gain_db,
            self.config.max_gain_db,
        )?;
        validate_pan(channel.main_pan)?;
        if channel.insert_latency_samples > self.config.max_latency_samples {
            return Err(CueError::InvalidLatencySamples {
                samples: channel.insert_latency_samples,
                max_samples: self.config.max_latency_samples,
            });
        }
        if channel.hardware_input_latency_samples > self.config.max_latency_samples {
            return Err(CueError::InvalidLatencySamples {
                samples: channel.hardware_input_latency_samples,
                max_samples: self.config.max_latency_samples,
            });
        }
        self.channels.insert(channel.channel_id, channel);
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn remove_channel(
        &mut self,
        channel_id: SourceChannelId,
    ) -> Result<SourceChannelSpec, CueError> {
        let removed = self.channels.remove(&channel_id).ok_or({
            CueError::ChannelNotFound {
                channel_id: channel_id.0,
            }
        })?;
        self.routes.retain(|(_, c), _| *c != channel_id);
        self.revision = self.revision.saturating_add(1);
        Ok(removed)
    }

    pub fn set_route(&mut self, route: CueSendRoute) -> Result<(), CueError> {
        if !self.buses.contains_key(&route.bus_id) {
            return Err(CueError::BusNotFound {
                bus_id: route.bus_id.0,
            });
        }
        if !self.channels.contains_key(&route.channel_id) {
            return Err(CueError::ChannelNotFound {
                channel_id: route.channel_id.0,
            });
        }
        validate_gain(
            route.gain_db,
            self.config.min_gain_db,
            self.config.max_gain_db,
        )?;
        validate_pan(route.pan)?;
        self.routes.insert((route.bus_id, route.channel_id), route);
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn set_route_mute(
        &mut self,
        bus_id: CueBusId,
        channel_id: SourceChannelId,
        muted: bool,
    ) -> Result<(), CueError> {
        let route = self
            .routes
            .get_mut(&(bus_id, channel_id))
            .ok_or(CueError::RouteNotFound {
                bus_id: bus_id.0,
                channel_id: channel_id.0,
            })?;
        route.muted = muted;
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn set_bus_bypass_mode(
        &mut self,
        bus_id: CueBusId,
        mode: DelayBypassMode,
    ) -> Result<(), CueError> {
        if let DelayBypassMode::LowLatencyThreshold { max_samples } = mode
            && max_samples > self.config.max_latency_samples
        {
            return Err(CueError::InvalidLatencySamples {
                samples: max_samples,
                max_samples: self.config.max_latency_samples,
            });
        }
        let bus = self
            .buses
            .get_mut(&bus_id)
            .ok_or(CueError::BusNotFound { bus_id: bus_id.0 })?;
        bus.bypass_mode = mode;
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn copy_main_mix_to_bus(
        &mut self,
        bus_id: CueBusId,
        tap_point: SendTapPoint,
    ) -> Result<usize, CueError> {
        if !self.buses.contains_key(&bus_id) {
            return Err(CueError::BusNotFound { bus_id: bus_id.0 });
        }
        let mut count = 0usize;
        for (channel_id, channel) in &self.channels {
            let route = CueSendRoute {
                bus_id,
                channel_id: *channel_id,
                enabled: true,
                gain_db: channel.main_gain_db,
                pan: channel.main_pan,
                tap_point,
                muted: channel.main_muted,
                invert_phase: false,
                force_low_latency: channel.record_armed,
                bypass_inserts_in_cue: channel.record_armed,
            };
            self.routes.insert((bus_id, *channel_id), route);
            count += 1;
        }
        self.revision = self.revision.saturating_add(1);
        Ok(count)
    }

    pub fn clone_bus_mix(&mut self, from: CueBusId, to: CueBusId) -> Result<usize, CueError> {
        if !self.buses.contains_key(&from) {
            return Err(CueError::BusNotFound { bus_id: from.0 });
        }
        if !self.buses.contains_key(&to) {
            return Err(CueError::BusNotFound { bus_id: to.0 });
        }
        let cloned: Vec<CueSendRoute> = self
            .routes
            .iter()
            .filter(|((b, _), _)| *b == from)
            .map(|((_, _), route)| {
                let mut next = route.clone();
                next.bus_id = to;
                next
            })
            .collect();
        let count = cloned.len();
        self.routes.retain(|(b, _), _| *b != to);
        for route in cloned {
            self.routes.insert((to, route.channel_id), route);
        }
        self.revision = self.revision.saturating_add(1);
        Ok(count)
    }

    fn resolve_latency(
        bus: &CueBusConfig,
        channel: &SourceChannelSpec,
        route: &CueSendRoute,
    ) -> (u32, u32) {
        let base_insert = match route.tap_point {
            SendTapPoint::PreInsert => 0,
            SendTapPoint::PreFader | SendTapPoint::PostFader => channel.insert_latency_samples,
        };
        let bypass_insert = route.bypass_inserts_in_cue
            || route.force_low_latency
            || match bus.bypass_mode {
                DelayBypassMode::Compensated => false,
                DelayBypassMode::DirectZeroLatency => channel.record_armed,
                DelayBypassMode::LowLatencyThreshold { max_samples } => {
                    let total = base_insert.saturating_add(channel.hardware_input_latency_samples);
                    total > max_samples
                }
            };
        if bypass_insert {
            (base_insert, channel.hardware_input_latency_samples)
        } else {
            (
                0,
                base_insert.saturating_add(channel.hardware_input_latency_samples),
            )
        }
    }

    pub fn evaluate_bus(&self, bus_id: CueBusId) -> Result<CueBusEvaluation, CueError> {
        let bus = self
            .buses
            .get(&bus_id)
            .ok_or(CueError::BusNotFound { bus_id: bus_id.0 })?;
        let any_solo = self.buses.values().any(|item| item.solo);
        let bus_silenced = bus.muted || (any_solo && !bus.solo);
        let talkback_active = self.talkback_pressed && bus.talkback_enabled && !bus_silenced;
        let talkback_duck_applied_db = match (talkback_active, bus.talkback_mode) {
            (true, TalkbackMode::Dimmed) => bus.talkback_duck_db,
            (true, TalkbackMode::Replace) => MIN_SILENCE_DB,
            (true, TalkbackMode::Summing) | (false, _) => 0.0,
        };

        let mut active_routes = Vec::new();
        let mut bypassed_channel_ids = BTreeSet::new();
        let mut max_effective_latency_samples = 0u32;
        let mut total_saved_latency_samples = 0u32;
        let mut checksum = FNV_OFFSET_BASIS;
        fnv_update_u64(&mut checksum, u64::from(bus.bus_id.0));
        fnv_update_u64(&mut checksum, self.revision);

        for ((route_bus_id, channel_id), route) in &self.routes {
            if *route_bus_id != bus_id {
                continue;
            }
            let channel = match self.channels.get(channel_id) {
                Some(ch) => ch,
                None => continue,
            };
            let mute_from_main = route.tap_point == SendTapPoint::PostFader && channel.main_muted;
            let active = !bus_silenced && route.enabled && !route.muted && !mute_from_main;

            let base_gain_db = match (bus.mix_mode, route.tap_point) {
                (CueMixMode::FollowMainFader | CueMixMode::FollowMainBoth, _)
                | (_, SendTapPoint::PostFader) => channel.main_gain_db + route.gain_db,
                _ => route.gain_db,
            };
            let effective_gain_db = (base_gain_db + talkback_duck_applied_db)
                .clamp(self.config.min_gain_db, self.config.max_gain_db);
            let effective_gain_linear = if active {
                db_to_linear(effective_gain_db)
            } else {
                0.0
            };

            let effective_pan = match bus.mix_mode {
                CueMixMode::FollowMainPan | CueMixMode::FollowMainBoth => {
                    (channel.main_pan + route.pan).clamp(-1.0, 1.0)
                }
                CueMixMode::Independent | CueMixMode::FollowMainFader => route.pan.clamp(-1.0, 1.0),
            };
            let (left_weight, right_weight) = pan_to_weights(effective_pan, bus.stereo_mode);
            let phase_sign = if route.invert_phase { -1.0 } else { 1.0 };

            let (bypassed_latency_samples, effective_latency_samples) =
                Self::resolve_latency(bus, channel, route);
            if bypassed_latency_samples > 0 {
                bypassed_channel_ids.insert(*channel_id);
                total_saved_latency_samples =
                    total_saved_latency_samples.saturating_add(bypassed_latency_samples);
            }
            if active && effective_latency_samples > max_effective_latency_samples {
                max_effective_latency_samples = effective_latency_samples;
            }

            let resolved = ResolvedRouteState {
                bus_id,
                channel_id: *channel_id,
                effective_gain_db,
                effective_gain_linear,
                effective_pan,
                left_weight,
                right_weight,
                phase_sign,
                active,
                bypassed_latency_samples,
                effective_latency_samples,
                talkback_duck_applied_db,
            };

            fnv_update_u64(&mut checksum, u64::from(channel_id.0));
            fnv_update_u64(&mut checksum, u64::from(u8::from(active)));
            fnv_update_f64(&mut checksum, effective_gain_linear);
            fnv_update_f64(&mut checksum, effective_pan);
            fnv_update_u64(&mut checksum, u64::from(effective_latency_samples));
            active_routes.push(resolved);
        }

        let master_gain_linear = if bus_silenced {
            0.0
        } else {
            db_to_linear(bus.master_gain_db)
        };
        let safety_ceiling_linear = db_to_linear(bus.safety_ceiling_db);
        fnv_update_f64(&mut checksum, master_gain_linear);
        fnv_update_f64(&mut checksum, safety_ceiling_linear);

        Ok(CueBusEvaluation {
            bus_id,
            active_routes,
            bypassed_channel_ids,
            max_effective_latency_samples,
            total_saved_latency_samples,
            master_gain_linear,
            safety_ceiling_linear,
            talkback_active,
            has_solo_override: any_solo,
            audit_checksum: checksum,
        })
    }

    pub fn evaluate_all(&self) -> Result<BTreeMap<CueBusId, CueBusEvaluation>, CueError> {
        let mut results = BTreeMap::new();
        for bus_id in self.buses.keys() {
            let eval = self.evaluate_bus(*bus_id)?;
            results.insert(*bus_id, eval);
        }
        Ok(results)
    }

    pub fn mix_frame(
        &self,
        bus_id: CueBusId,
        inputs: &BTreeMap<SourceChannelId, (f64, f64)>,
        talkback_sample: f64,
    ) -> Result<(f64, f64), CueError> {
        let bus = self
            .buses
            .get(&bus_id)
            .ok_or(CueError::BusNotFound { bus_id: bus_id.0 })?;
        let eval = self.evaluate_bus(bus_id)?;
        let mut sum_l = 0.0_f64;
        let mut sum_r = 0.0_f64;

        for route in &eval.active_routes {
            if !route.active {
                continue;
            }
            if let Some((in_l, in_r)) = inputs.get(&route.channel_id) {
                let sample_l = if in_l.is_finite() { *in_l } else { 0.0 };
                let sample_r = if in_r.is_finite() { *in_r } else { 0.0 };
                let gain = route.effective_gain_linear * route.phase_sign;
                match bus.stereo_mode {
                    StereoMode::MonoSum => {
                        let mono = (sample_l + sample_r) * 0.5 * gain;
                        sum_l += mono;
                        sum_r += mono;
                    }
                    StereoMode::Stereo | StereoMode::DualMono => {
                        sum_l += sample_l * gain * route.left_weight;
                        sum_r += sample_r * gain * route.right_weight;
                    }
                }
            }
        }

        if eval.talkback_active && talkback_sample.is_finite() {
            sum_l += talkback_sample;
            sum_r += talkback_sample;
        }

        let (master_l, master_r) = pan_to_weights(bus.master_pan, bus.stereo_mode);
        let out_l = (sum_l * eval.master_gain_linear * master_l)
            .clamp(-eval.safety_ceiling_linear, eval.safety_ceiling_linear);
        let out_r = (sum_r * eval.master_gain_linear * master_r)
            .clamp(-eval.safety_ceiling_linear, eval.safety_ceiling_linear);
        Ok((out_l, out_r))
    }

    pub fn checksum(&self) -> u64 {
        let mut state = FNV_OFFSET_BASIS;
        fnv_update_u64(&mut state, self.revision);
        fnv_update_u64(&mut state, u64::from(u8::from(self.talkback_pressed)));
        for (bus_id, bus) in &self.buses {
            fnv_update_u64(&mut state, u64::from(bus_id.0));
            fnv_update_u64(&mut state, u64::from(bus.output_port));
            fnv_update_f64(&mut state, bus.master_gain_db);
            fnv_update_f64(&mut state, bus.master_pan);
            fnv_update_u64(&mut state, u64::from(u8::from(bus.muted)));
            fnv_update_u64(&mut state, u64::from(u8::from(bus.solo)));
        }
        for (channel_id, channel) in &self.channels {
            fnv_update_u64(&mut state, u64::from(channel_id.0));
            fnv_update_f64(&mut state, channel.main_gain_db);
            fnv_update_u64(&mut state, u64::from(channel.insert_latency_samples));
            fnv_update_u64(&mut state, u64::from(u8::from(channel.record_armed)));
        }
        for ((bus_id, channel_id), route) in &self.routes {
            fnv_update_u64(&mut state, u64::from(bus_id.0));
            fnv_update_u64(&mut state, u64::from(channel_id.0));
            fnv_update_f64(&mut state, route.gain_db);
            fnv_update_f64(&mut state, route.pan);
            fnv_update_u64(&mut state, u64::from(u8::from(route.enabled)));
            fnv_update_u64(&mut state, u64::from(u8::from(route.muted)));
        }
        state
    }

    pub fn verify_checksum(&self, expected: u64) -> Result<(), CueError> {
        let actual = self.checksum();
        if actual != expected {
            return Err(CueError::SnapshotChecksumMismatch { expected, actual });
        }
        Ok(())
    }

    pub fn summary(&self) -> MatrixSummary {
        let soloed_bus_count = self.buses.values().filter(|b| b.solo).count();
        let bypassed_bus_count = self
            .buses
            .values()
            .filter(|b| !matches!(b.bypass_mode, DelayBypassMode::Compensated))
            .count();
        MatrixSummary {
            bus_count: self.buses.len(),
            channel_count: self.channels.len(),
            route_count: self.routes.len(),
            soloed_bus_count,
            bypassed_bus_count,
            talkback_pressed: self.talkback_pressed,
            revision: self.revision,
        }
    }
}

#[cfg(test)]
mod tests;
