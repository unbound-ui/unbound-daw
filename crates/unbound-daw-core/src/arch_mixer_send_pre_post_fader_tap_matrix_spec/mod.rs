use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ChannelId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SendSlotId(pub u16);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChannelKind {
    Audio,
    Instrument,
    AuxBus,
    GroupBus,
    Master,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TapPoint {
    PreInsert,
    PreFader,
    PrePan,
    PostFader,
}

impl TapPoint {
    pub fn label_zh(self) -> &'static str {
        match self {
            TapPoint::PreInsert => "插入前",
            TapPoint::PreFader => "推子前",
            TapPoint::PrePan => "声像前",
            TapPoint::PostFader => "推子后",
        }
    }

    pub fn follows_insert(self) -> bool {
        !matches!(self, TapPoint::PreInsert)
    }

    pub fn follows_fader(self) -> bool {
        matches!(self, TapPoint::PrePan | TapPoint::PostFader)
    }

    pub fn follows_pan(self) -> bool {
        matches!(self, TapPoint::PostFader)
    }

    pub fn stage_mask(self) -> u8 {
        match self {
            TapPoint::PreInsert => 0b0001,
            TapPoint::PreFader => 0b0011,
            TapPoint::PrePan => 0b0111,
            TapPoint::PostFader => 0b1111,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MuteFollowPolicy {
    IndependentOfMute,
    FollowChannelMute,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PanLaw {
    Linear,
    EqualPowerMinus3dB,
    Minus4p5dB,
    Minus6dB,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StereoGain {
    pub left: f64,
    pub right: f64,
}

impl StereoGain {
    pub fn silent() -> Self {
        Self {
            left: 0.0,
            right: 0.0,
        }
    }

    pub fn unity() -> Self {
        Self {
            left: 1.0,
            right: 1.0,
        }
    }

    pub fn scale(self, factor: f64) -> Self {
        Self {
            left: self.left * factor,
            right: self.right * factor,
        }
    }

    pub fn multiply(self, other: StereoGain) -> Self {
        Self {
            left: self.left * other.left,
            right: self.right * other.right,
        }
    }

    pub fn add(self, other: StereoGain) -> Self {
        Self {
            left: self.left + other.left,
            right: self.right + other.right,
        }
    }

    pub fn is_silent(self) -> bool {
        self.left.abs() <= 1e-12 && self.right.abs() <= 1e-12
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChannelStripSpec {
    pub id: ChannelId,
    pub name: String,
    pub kind: ChannelKind,
    pub insert_trim_db: f64,
    pub fader_db: f64,
    pub pan: f64,
    pub pan_law: PanLaw,
    pub muted: bool,
    pub solo: bool,
    pub allow_incoming_sends: bool,
    pub max_send_slots: u16,
    pub direct_output: Option<ChannelId>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SendRouteSpec {
    pub source: ChannelId,
    pub slot: SendSlotId,
    pub destination: ChannelId,
    pub tap_point: TapPoint,
    pub send_level_db: f64,
    pub send_pan: f64,
    pub follow_source_pan: bool,
    pub mute_policy: MuteFollowPolicy,
    pub enabled: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TapEvaluation {
    pub source: ChannelId,
    pub slot: SendSlotId,
    pub destination: ChannelId,
    pub tap_point: TapPoint,
    pub effective_gain: StereoGain,
    pub effective_pan: f64,
    pub is_silenced_by_mute: bool,
    pub is_silenced_by_level: bool,
    pub applied_stage_mask: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FeedbackEdgeKind {
    DirectOutput,
    SendRoute,
}

impl FeedbackEdgeKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            FeedbackEdgeKind::DirectOutput => "直通输出",
            FeedbackEdgeKind::SendRoute => "发送路由",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FeedbackCycle {
    pub nodes: Vec<ChannelId>,
    pub edge_kinds: Vec<FeedbackEdgeKind>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TapMatrixRow {
    pub source: ChannelId,
    pub slot: SendSlotId,
    pub destination: ChannelId,
    pub tap_point: TapPoint,
    pub enabled: bool,
    pub send_level_db: f64,
    pub follow_source_pan: bool,
    pub mute_policy: MuteFollowPolicy,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TapMatrixConfig {
    pub max_channels: usize,
    pub max_routes: usize,
    pub silence_floor_db: f64,
    pub max_fader_db: f64,
    pub min_insert_trim_db: f64,
    pub max_insert_trim_db: f64,
    pub allow_pre_fader_mute_follow: bool,
    pub allow_pre_insert_to_group: bool,
}

impl Default for TapMatrixConfig {
    fn default() -> Self {
        Self {
            max_channels: 256,
            max_routes: 1024,
            silence_floor_db: -144.0,
            max_fader_db: 12.0,
            min_insert_trim_db: -48.0,
            max_insert_trim_db: 24.0,
            allow_pre_fader_mute_follow: true,
            allow_pre_insert_to_group: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum TapMatrixError {
    DuplicateChannel(ChannelId),
    UnknownChannel(ChannelId),
    InvalidChannelName(ChannelId),
    NonFiniteParameter {
        channel: ChannelId,
        field: &'static str,
    },
    ParameterOutOfRange {
        channel: ChannelId,
        field: &'static str,
        value: f64,
        min: f64,
        max: f64,
    },
    DuplicateSendSlot {
        source: ChannelId,
        slot: SendSlotId,
    },
    SendSlotOverflow {
        source: ChannelId,
        slot: SendSlotId,
        max_slots: u16,
    },
    DestinationDisallowsSends {
        source: ChannelId,
        destination: ChannelId,
    },
    SelfRouteForbidden {
        channel: ChannelId,
        kind: FeedbackEdgeKind,
    },
    MasterCannotSend {
        source: ChannelId,
    },
    MasterCannotHaveDirectOutput {
        source: ChannelId,
    },
    InvalidDirectOutput {
        source: ChannelId,
        target: ChannelId,
    },
    FeedbackCycleDetected {
        cycle: Vec<ChannelId>,
        contains_send: bool,
    },
    TapPointIncompatible {
        source: ChannelId,
        slot: SendSlotId,
        reason: String,
    },
    MatrixCapacityExceeded {
        resource: &'static str,
        limit: usize,
        actual: usize,
    },
    ChannelStillReferenced {
        channel: ChannelId,
        reference_count: usize,
    },
}

impl fmt::Display for TapMatrixError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TapMatrixError::DuplicateChannel(id) => {
                write!(f, "通道编号 {} 已存在，禁止重复注册", id.0)
            }
            TapMatrixError::UnknownChannel(id) => {
                write!(f, "未找到编号为 {} 的混音通道", id.0)
            }
            TapMatrixError::InvalidChannelName(id) => {
                write!(f, "通道 {} 的名称不能为空或仅包含空白字符", id.0)
            }
            TapMatrixError::NonFiniteParameter { channel, field } => {
                write!(f, "通道 {} 的参数「{}」不是有限数值", channel.0, field)
            }
            TapMatrixError::ParameterOutOfRange {
                channel,
                field,
                value,
                min,
                max,
            } => {
                write!(
                    f,
                    "通道 {} 的参数「{}」取值 {} 超出允许范围 [{}, {}]",
                    channel.0, field, value, min, max
                )
            }
            TapMatrixError::DuplicateSendSlot { source, slot } => {
                write!(f, "通道 {} 的发送槽位 {} 已被占用", source.0, slot.0)
            }
            TapMatrixError::SendSlotOverflow {
                source,
                slot,
                max_slots,
            } => {
                write!(
                    f,
                    "通道 {} 的发送槽位 {} 超出上限 {}",
                    source.0, slot.0, max_slots
                )
            }
            TapMatrixError::DestinationDisallowsSends {
                source,
                destination,
            } => {
                write!(
                    f,
                    "目标通道 {} 不允许接收来自通道 {} 的发送信号",
                    destination.0, source.0
                )
            }
            TapMatrixError::SelfRouteForbidden { channel, kind } => {
                write!(
                    f,
                    "禁止通道 {} 通过{}回环连接自身",
                    channel.0,
                    kind.label_zh()
                )
            }
            TapMatrixError::MasterCannotSend { source } => {
                write!(f, "主输出总线 {} 不允许配置对外发送路由", source.0)
            }
            TapMatrixError::MasterCannotHaveDirectOutput { source } => {
                write!(f, "主输出总线 {} 不允许再设置直通输出目标", source.0)
            }
            TapMatrixError::InvalidDirectOutput { source, target } => {
                write!(f, "通道 {} 的直通输出目标 {} 不存在", source.0, target.0)
            }
            TapMatrixError::FeedbackCycleDetected {
                cycle,
                contains_send,
            } => {
                let path = cycle
                    .iter()
                    .map(|c| c.0.to_string())
                    .collect::<Vec<_>>()
                    .join(" -> ");
                let tag = if *contains_send {
                    "（包含发送抽头边）"
                } else {
                    "（纯直通输出边）"
                };
                write!(f, "检测到混音反馈环路{}：{}", tag, path)
            }
            TapMatrixError::TapPointIncompatible {
                source,
                slot,
                reason,
            } => {
                write!(
                    f,
                    "通道 {} 的发送槽位 {} 抽头点配置不兼容：{}",
                    source.0, slot.0, reason
                )
            }
            TapMatrixError::MatrixCapacityExceeded {
                resource,
                limit,
                actual,
            } => {
                write!(
                    f,
                    "混音矩阵资源「{}」数量 {} 超出容量上限 {}",
                    resource, actual, limit
                )
            }
            TapMatrixError::ChannelStillReferenced {
                channel,
                reference_count,
            } => {
                write!(
                    f,
                    "通道 {} 仍被 {} 条直通或发送路由引用，无法移除",
                    channel.0, reference_count
                )
            }
        }
    }
}

impl std::error::Error for TapMatrixError {}

fn validate_finite_range(
    channel: ChannelId,
    field: &'static str,
    value: f64,
    min: f64,
    max: f64,
) -> Result<(), TapMatrixError> {
    if !value.is_finite() {
        return Err(TapMatrixError::NonFiniteParameter { channel, field });
    }
    if value < min || value > max {
        return Err(TapMatrixError::ParameterOutOfRange {
            channel,
            field,
            value,
            min,
            max,
        });
    }
    Ok(())
}

fn db_to_linear(db: f64, silence_floor_db: f64) -> f64 {
    if db <= silence_floor_db {
        0.0
    } else {
        10.0_f64.powf(db / 20.0)
    }
}

fn compute_pan_gains(pan: f64, law: PanLaw) -> StereoGain {
    let clamped = pan.clamp(-1.0, 1.0);
    let norm = (clamped + 1.0) * 0.5;
    match law {
        PanLaw::Linear => StereoGain {
            left: 1.0 - norm,
            right: norm,
        },
        PanLaw::EqualPowerMinus3dB => {
            let angle = norm * std::f64::consts::FRAC_PI_2;
            StereoGain {
                left: angle.cos(),
                right: angle.sin(),
            }
        }
        PanLaw::Minus4p5dB => {
            let angle = norm * std::f64::consts::FRAC_PI_2;
            let linear_l = 1.0 - norm;
            let linear_r = norm;
            StereoGain {
                left: (angle.cos() * linear_l).sqrt(),
                right: (angle.sin() * linear_r).sqrt(),
            }
        }
        PanLaw::Minus6dB => {
            let left = (1.0 - norm) * 2.0;
            let right = norm * 2.0;
            StereoGain {
                left: left.min(1.0),
                right: right.min(1.0),
            }
        }
    }
}

fn canonicalize_cycle(
    nodes: &[ChannelId],
    edge_kinds: &[FeedbackEdgeKind],
) -> (Vec<ChannelId>, Vec<FeedbackEdgeKind>) {
    if nodes.is_empty() {
        return (Vec::new(), Vec::new());
    }
    let mut min_idx = 0usize;
    for (idx, id) in nodes.iter().enumerate().skip(1) {
        if *id < nodes[min_idx] {
            min_idx = idx;
        }
    }
    let len = nodes.len();
    let mut out_nodes = Vec::with_capacity(len + 1);
    let mut out_edges = Vec::with_capacity(len);
    for offset in 0..len {
        let i = (min_idx + offset) % len;
        out_nodes.push(nodes[i]);
        out_edges.push(edge_kinds[i]);
    }
    out_nodes.push(nodes[min_idx]);
    (out_nodes, out_edges)
}

#[derive(Debug, Clone)]
pub struct MixerSendTapMatrix {
    config: TapMatrixConfig,
    channels: BTreeMap<ChannelId, ChannelStripSpec>,
    sends: BTreeMap<(ChannelId, SendSlotId), SendRouteSpec>,
}

impl MixerSendTapMatrix {
    pub fn new(config: TapMatrixConfig) -> Self {
        Self {
            config,
            channels: BTreeMap::new(),
            sends: BTreeMap::new(),
        }
    }

    pub fn with_default_config() -> Self {
        Self::new(TapMatrixConfig::default())
    }

    pub fn config(&self) -> &TapMatrixConfig {
        &self.config
    }

    pub fn channels_count(&self) -> usize {
        self.channels.len()
    }

    pub fn sends_count(&self) -> usize {
        self.sends.len()
    }

    pub fn channel(&self, id: ChannelId) -> Option<&ChannelStripSpec> {
        self.channels.get(&id)
    }

    pub fn send(&self, source: ChannelId, slot: SendSlotId) -> Option<&SendRouteSpec> {
        self.sends.get(&(source, slot))
    }

    pub fn validate_channel_spec(&self, spec: &ChannelStripSpec) -> Result<(), TapMatrixError> {
        if spec.name.trim().is_empty() {
            return Err(TapMatrixError::InvalidChannelName(spec.id));
        }
        validate_finite_range(
            spec.id,
            "插入增益",
            spec.insert_trim_db,
            self.config.min_insert_trim_db,
            self.config.max_insert_trim_db,
        )?;
        validate_finite_range(
            spec.id,
            "推子电平",
            spec.fader_db,
            self.config.silence_floor_db,
            self.config.max_fader_db,
        )?;
        validate_finite_range(spec.id, "声像", spec.pan, -1.0, 1.0)?;
        if let Some(target) = spec.direct_output {
            if spec.kind == ChannelKind::Master {
                return Err(TapMatrixError::MasterCannotHaveDirectOutput { source: spec.id });
            }
            if target == spec.id {
                return Err(TapMatrixError::SelfRouteForbidden {
                    channel: spec.id,
                    kind: FeedbackEdgeKind::DirectOutput,
                });
            }
        }
        Ok(())
    }

    pub fn register_channel(&mut self, spec: ChannelStripSpec) -> Result<(), TapMatrixError> {
        if self.channels.contains_key(&spec.id) {
            return Err(TapMatrixError::DuplicateChannel(spec.id));
        }
        if self.channels.len() >= self.config.max_channels {
            return Err(TapMatrixError::MatrixCapacityExceeded {
                resource: "通道",
                limit: self.config.max_channels,
                actual: self.channels.len() + 1,
            });
        }
        self.validate_channel_spec(&spec)?;
        let id = spec.id;
        self.channels.insert(id, spec);
        Ok(())
    }

    pub fn set_direct_output(
        &mut self,
        source: ChannelId,
        target: Option<ChannelId>,
    ) -> Result<(), TapMatrixError> {
        let src_kind = self
            .channels
            .get(&source)
            .ok_or(TapMatrixError::UnknownChannel(source))?
            .kind;
        if let Some(dst) = target {
            if src_kind == ChannelKind::Master {
                return Err(TapMatrixError::MasterCannotHaveDirectOutput { source });
            }
            if dst == source {
                return Err(TapMatrixError::SelfRouteForbidden {
                    channel: source,
                    kind: FeedbackEdgeKind::DirectOutput,
                });
            }
            if !self.channels.contains_key(&dst) {
                return Err(TapMatrixError::InvalidDirectOutput {
                    source,
                    target: dst,
                });
            }
            if self.would_create_cycle(dst, source) {
                return Err(TapMatrixError::FeedbackCycleDetected {
                    cycle: vec![source, dst, source],
                    contains_send: false,
                });
            }
        }
        if let Some(ch) = self.channels.get_mut(&source) {
            ch.direct_output = target;
        }
        Ok(())
    }

    pub fn remove_channel(&mut self, id: ChannelId) -> Result<ChannelStripSpec, TapMatrixError> {
        if !self.channels.contains_key(&id) {
            return Err(TapMatrixError::UnknownChannel(id));
        }
        let mut ref_count = 0usize;
        for ch in self.channels.values() {
            if ch.direct_output == Some(id) {
                ref_count += 1;
            }
        }
        for route in self.sends.values() {
            if route.source == id || route.destination == id {
                ref_count += 1;
            }
        }
        if ref_count > 0 {
            return Err(TapMatrixError::ChannelStillReferenced {
                channel: id,
                reference_count: ref_count,
            });
        }
        self.channels
            .remove(&id)
            .ok_or(TapMatrixError::UnknownChannel(id))
    }

    pub fn set_channel_fader_db(
        &mut self,
        id: ChannelId,
        fader_db: f64,
    ) -> Result<(), TapMatrixError> {
        validate_finite_range(
            id,
            "推子电平",
            fader_db,
            self.config.silence_floor_db,
            self.config.max_fader_db,
        )?;
        let ch = self
            .channels
            .get_mut(&id)
            .ok_or(TapMatrixError::UnknownChannel(id))?;
        ch.fader_db = fader_db;
        Ok(())
    }

    pub fn set_channel_pan(&mut self, id: ChannelId, pan: f64) -> Result<(), TapMatrixError> {
        validate_finite_range(id, "声像", pan, -1.0, 1.0)?;
        let ch = self
            .channels
            .get_mut(&id)
            .ok_or(TapMatrixError::UnknownChannel(id))?;
        ch.pan = pan;
        Ok(())
    }

    pub fn set_channel_muted(&mut self, id: ChannelId, muted: bool) -> Result<(), TapMatrixError> {
        let ch = self
            .channels
            .get_mut(&id)
            .ok_or(TapMatrixError::UnknownChannel(id))?;
        ch.muted = muted;
        Ok(())
    }

    pub fn validate_send_route(&self, route: &SendRouteSpec) -> Result<(), TapMatrixError> {
        let src = self
            .channels
            .get(&route.source)
            .ok_or(TapMatrixError::UnknownChannel(route.source))?;
        let dst = self
            .channels
            .get(&route.destination)
            .ok_or(TapMatrixError::UnknownChannel(route.destination))?;
        if src.kind == ChannelKind::Master {
            return Err(TapMatrixError::MasterCannotSend {
                source: route.source,
            });
        }
        if route.source == route.destination {
            return Err(TapMatrixError::SelfRouteForbidden {
                channel: route.source,
                kind: FeedbackEdgeKind::SendRoute,
            });
        }
        if route.slot.0 >= src.max_send_slots {
            return Err(TapMatrixError::SendSlotOverflow {
                source: route.source,
                slot: route.slot,
                max_slots: src.max_send_slots,
            });
        }
        if !dst.allow_incoming_sends {
            return Err(TapMatrixError::DestinationDisallowsSends {
                source: route.source,
                destination: route.destination,
            });
        }
        validate_finite_range(
            route.source,
            "发送电平",
            route.send_level_db,
            self.config.silence_floor_db,
            self.config.max_fader_db,
        )?;
        validate_finite_range(route.source, "发送声像", route.send_pan, -1.0, 1.0)?;
        if route.tap_point == TapPoint::PreInsert
            && dst.kind == ChannelKind::GroupBus
            && !self.config.allow_pre_insert_to_group
        {
            return Err(TapMatrixError::TapPointIncompatible {
                source: route.source,
                slot: route.slot,
                reason: "当前策略禁止将插入前抽头直接发送至编组总线".to_string(),
            });
        }
        if !self.config.allow_pre_fader_mute_follow
            && matches!(route.tap_point, TapPoint::PreInsert | TapPoint::PreFader)
            && route.mute_policy == MuteFollowPolicy::FollowChannelMute
        {
            return Err(TapMatrixError::TapPointIncompatible {
                source: route.source,
                slot: route.slot,
                reason: "当前策略禁止推子前或插入前抽头跟随源通道静音".to_string(),
            });
        }
        Ok(())
    }

    pub fn upsert_send(&mut self, route: SendRouteSpec) -> Result<(), TapMatrixError> {
        let key = (route.source, route.slot);
        let is_new = !self.sends.contains_key(&key);
        if is_new && self.sends.len() >= self.config.max_routes {
            return Err(TapMatrixError::MatrixCapacityExceeded {
                resource: "发送路由",
                limit: self.config.max_routes,
                actual: self.sends.len() + 1,
            });
        }
        self.validate_send_route(&route)?;
        let prev = self.sends.insert(key, route.clone());
        let cycles = self.detect_feedback_cycles();
        if let Some(first) = cycles.first() {
            if let Some(old) = prev {
                self.sends.insert(key, old);
            } else {
                self.sends.remove(&key);
            }
            let contains_send = first
                .edge_kinds
                .iter()
                .any(|k| *k == FeedbackEdgeKind::SendRoute);
            return Err(TapMatrixError::FeedbackCycleDetected {
                cycle: first.nodes.clone(),
                contains_send,
            });
        }
        Ok(())
    }

    pub fn add_send(&mut self, route: SendRouteSpec) -> Result<(), TapMatrixError> {
        let key = (route.source, route.slot);
        if self.sends.contains_key(&key) {
            return Err(TapMatrixError::DuplicateSendSlot {
                source: route.source,
                slot: route.slot,
            });
        }
        self.upsert_send(route)
    }

    pub fn remove_send(&mut self, source: ChannelId, slot: SendSlotId) -> Option<SendRouteSpec> {
        self.sends.remove(&(source, slot))
    }

    pub fn adjacency_map(&self) -> BTreeMap<ChannelId, Vec<(ChannelId, FeedbackEdgeKind)>> {
        let mut adj: BTreeMap<ChannelId, Vec<(ChannelId, FeedbackEdgeKind)>> = BTreeMap::new();
        for id in self.channels.keys() {
            adj.insert(*id, Vec::new());
        }
        for ch in self.channels.values() {
            if let Some(dst) = ch.direct_output
                && let Some(edges) = adj.get_mut(&ch.id)
            {
                edges.push((dst, FeedbackEdgeKind::DirectOutput));
            }
        }
        for route in self.sends.values() {
            if route.enabled
                && let Some(edges) = adj.get_mut(&route.source)
            {
                edges.push((route.destination, FeedbackEdgeKind::SendRoute));
            }
        }
        for edges in adj.values_mut() {
            edges.sort();
        }
        adj
    }

    pub fn would_create_cycle(&self, source: ChannelId, destination: ChannelId) -> bool {
        if source == destination {
            return true;
        }
        let adj = self.adjacency_map();
        let mut visited: BTreeSet<ChannelId> = BTreeSet::new();
        let mut stack: Vec<ChannelId> = vec![destination];
        while let Some(curr) = stack.pop() {
            if curr == source {
                return true;
            }
            if !visited.insert(curr) {
                continue;
            }
            if let Some(neighbors) = adj.get(&curr) {
                for (next, _) in neighbors {
                    if !visited.contains(next) {
                        stack.push(*next);
                    }
                }
            }
        }
        false
    }

    pub fn detect_feedback_cycles(&self) -> Vec<FeedbackCycle> {
        let adj = self.adjacency_map();
        let mut visited_global: BTreeSet<ChannelId> = BTreeSet::new();
        let mut on_stack: BTreeMap<ChannelId, usize> = BTreeMap::new();
        let mut path_nodes: Vec<ChannelId> = Vec::new();
        let mut path_edges: Vec<FeedbackEdgeKind> = Vec::new();
        let mut seen_keys: BTreeSet<(Vec<ChannelId>, Vec<FeedbackEdgeKind>)> = BTreeSet::new();
        let mut cycles: Vec<FeedbackCycle> = Vec::new();

        for start in adj.keys().copied().collect::<Vec<_>>() {
            if visited_global.contains(&start) {
                continue;
            }
            dfs_find_cycles(
                start,
                &adj,
                &mut visited_global,
                &mut on_stack,
                &mut path_nodes,
                &mut path_edges,
                &mut seen_keys,
                &mut cycles,
            );
        }
        cycles
    }

    pub fn validate_all(&self) -> Result<(), TapMatrixError> {
        for ch in self.channels.values() {
            self.validate_channel_spec(ch)?;
            if let Some(dst) = ch.direct_output
                && !self.channels.contains_key(&dst)
            {
                return Err(TapMatrixError::InvalidDirectOutput {
                    source: ch.id,
                    target: dst,
                });
            }
        }
        for route in self.sends.values() {
            self.validate_send_route(route)?;
        }
        let cycles = self.detect_feedback_cycles();
        if let Some(first) = cycles.first() {
            let contains_send = first
                .edge_kinds
                .iter()
                .any(|k| *k == FeedbackEdgeKind::SendRoute);
            return Err(TapMatrixError::FeedbackCycleDetected {
                cycle: first.nodes.clone(),
                contains_send,
            });
        }
        Ok(())
    }

    pub fn topological_process_order(&self) -> Result<Vec<ChannelId>, TapMatrixError> {
        let cycles = self.detect_feedback_cycles();
        if let Some(first) = cycles.first() {
            let contains_send = first
                .edge_kinds
                .iter()
                .any(|k| *k == FeedbackEdgeKind::SendRoute);
            return Err(TapMatrixError::FeedbackCycleDetected {
                cycle: first.nodes.clone(),
                contains_send,
            });
        }
        let adj = self.adjacency_map();
        let mut indegree: BTreeMap<ChannelId, usize> = BTreeMap::new();
        for id in self.channels.keys() {
            indegree.insert(*id, 0);
        }
        for edges in adj.values() {
            for (dst, _) in edges {
                if let Some(deg) = indegree.get_mut(dst) {
                    *deg += 1;
                }
            }
        }
        let mut ready: BTreeSet<ChannelId> = BTreeSet::new();
        for (id, deg) in &indegree {
            if *deg == 0 {
                ready.insert(*id);
            }
        }
        let mut order: Vec<ChannelId> = Vec::with_capacity(self.channels.len());
        while let Some(node) = ready.pop_first() {
            order.push(node);
            if let Some(edges) = adj.get(&node) {
                for (dst, _) in edges {
                    if let Some(deg) = indegree.get_mut(dst) {
                        *deg -= 1;
                        if *deg == 0 {
                            ready.insert(*dst);
                        }
                    }
                }
            }
        }
        Ok(order)
    }

    pub fn evaluate_send(
        &self,
        source: ChannelId,
        slot: SendSlotId,
    ) -> Result<TapEvaluation, TapMatrixError> {
        let route = self
            .sends
            .get(&(source, slot))
            .ok_or(TapMatrixError::UnknownChannel(source))?;
        let src = self
            .channels
            .get(&route.source)
            .ok_or(TapMatrixError::UnknownChannel(route.source))?;
        if !self.channels.contains_key(&route.destination) {
            return Err(TapMatrixError::UnknownChannel(route.destination));
        }

        let muted_effective = src.muted && route.mute_policy == MuteFollowPolicy::FollowChannelMute;
        let send_lin = if route.enabled {
            db_to_linear(route.send_level_db, self.config.silence_floor_db)
        } else {
            0.0
        };
        let insert_lin = if route.tap_point.follows_insert() {
            db_to_linear(src.insert_trim_db, self.config.silence_floor_db)
        } else {
            1.0
        };
        let fader_lin = if route.tap_point.follows_fader() {
            db_to_linear(src.fader_db, self.config.silence_floor_db)
        } else {
            1.0
        };
        let effective_pan = if route.tap_point.follows_pan() || route.follow_source_pan {
            src.pan
        } else {
            route.send_pan
        };

        let is_silenced_by_mute = !route.enabled || muted_effective;
        let raw_scalar = insert_lin * fader_lin * send_lin;
        let is_silenced_by_level = !is_silenced_by_mute && raw_scalar <= 1e-12;
        let gain = if is_silenced_by_mute || is_silenced_by_level {
            StereoGain::silent()
        } else {
            let pan_gain = compute_pan_gains(effective_pan, src.pan_law);
            pan_gain.scale(raw_scalar)
        };

        Ok(TapEvaluation {
            source: route.source,
            slot: route.slot,
            destination: route.destination,
            tap_point: route.tap_point,
            effective_gain: gain,
            effective_pan,
            is_silenced_by_mute,
            is_silenced_by_level,
            applied_stage_mask: route.tap_point.stage_mask(),
        })
    }

    pub fn evaluate_matrix(
        &self,
    ) -> Result<BTreeMap<(ChannelId, SendSlotId), TapEvaluation>, TapMatrixError> {
        self.validate_all()?;
        let mut results: BTreeMap<(ChannelId, SendSlotId), TapEvaluation> = BTreeMap::new();
        for (source, slot) in self.sends.keys() {
            let eval = self.evaluate_send(*source, *slot)?;
            results.insert((*source, *slot), eval);
        }
        Ok(results)
    }

    pub fn evaluate_stereo_bus_contributions(
        &self,
        destination: ChannelId,
    ) -> Result<StereoGain, TapMatrixError> {
        if !self.channels.contains_key(&destination) {
            return Err(TapMatrixError::UnknownChannel(destination));
        }
        let mut sum = StereoGain::silent();
        for route in self.sends.values() {
            if route.destination == destination {
                let eval = self.evaluate_send(route.source, route.slot)?;
                sum = sum.add(eval.effective_gain);
            }
        }
        Ok(sum)
    }

    pub fn incoming_sends(&self, destination: ChannelId) -> Vec<&SendRouteSpec> {
        self.sends
            .values()
            .filter(|r| r.destination == destination)
            .collect()
    }

    pub fn outgoing_sends(&self, source: ChannelId) -> Vec<&SendRouteSpec> {
        self.sends.values().filter(|r| r.source == source).collect()
    }

    pub fn tap_matrix_rows(&self) -> Vec<TapMatrixRow> {
        self.sends
            .values()
            .map(|r| TapMatrixRow {
                source: r.source,
                slot: r.slot,
                destination: r.destination,
                tap_point: r.tap_point,
                enabled: r.enabled,
                send_level_db: r.send_level_db,
                follow_source_pan: r.follow_source_pan,
                mute_policy: r.mute_policy,
            })
            .collect()
    }

    pub fn find_unreachable_from_master(&self, master_id: ChannelId) -> BTreeSet<ChannelId> {
        let mut rev_adj: BTreeMap<ChannelId, Vec<ChannelId>> = BTreeMap::new();
        for id in self.channels.keys() {
            rev_adj.insert(*id, Vec::new());
        }
        for (src, edges) in self.adjacency_map() {
            for (dst, _) in edges {
                if let Some(list) = rev_adj.get_mut(&dst) {
                    list.push(src);
                }
            }
        }
        let mut reachable: BTreeSet<ChannelId> = BTreeSet::new();
        if !self.channels.contains_key(&master_id) {
            return self.channels.keys().copied().collect();
        }
        let mut stack: Vec<ChannelId> = vec![master_id];
        while let Some(curr) = stack.pop() {
            if !reachable.insert(curr) {
                continue;
            }
            if let Some(parents) = rev_adj.get(&curr) {
                for p in parents {
                    if !reachable.contains(p) {
                        stack.push(*p);
                    }
                }
            }
        }
        self.channels
            .keys()
            .copied()
            .filter(|id| !reachable.contains(id))
            .collect()
    }

    pub fn build_dependency_closure(&self, root: ChannelId) -> BTreeSet<ChannelId> {
        let adj = self.adjacency_map();
        let mut visited: BTreeSet<ChannelId> = BTreeSet::new();
        if !self.channels.contains_key(&root) {
            return visited;
        }
        let mut stack: Vec<ChannelId> = vec![root];
        while let Some(curr) = stack.pop() {
            if !visited.insert(curr) {
                continue;
            }
            if let Some(edges) = adj.get(&curr) {
                for (next, _) in edges {
                    if !visited.contains(next) {
                        stack.push(*next);
                    }
                }
            }
        }
        visited
    }
}

#[allow(clippy::too_many_arguments)]
fn dfs_find_cycles(
    node: ChannelId,
    adj: &BTreeMap<ChannelId, Vec<(ChannelId, FeedbackEdgeKind)>>,
    visited_global: &mut BTreeSet<ChannelId>,
    on_stack: &mut BTreeMap<ChannelId, usize>,
    path_nodes: &mut Vec<ChannelId>,
    path_edges: &mut Vec<FeedbackEdgeKind>,
    seen_keys: &mut BTreeSet<(Vec<ChannelId>, Vec<FeedbackEdgeKind>)>,
    cycles: &mut Vec<FeedbackCycle>,
) {
    visited_global.insert(node);
    on_stack.insert(node, path_nodes.len());
    path_nodes.push(node);

    if let Some(edges) = adj.get(&node) {
        for (next, kind) in edges {
            if let Some(&start_idx) = on_stack.get(next) {
                let mut cyc_nodes = path_nodes[start_idx..].to_vec();
                let mut cyc_edges = path_edges[start_idx..].to_vec();
                cyc_edges.push(*kind);
                let (canon_nodes, canon_edges) = canonicalize_cycle(&cyc_nodes, &cyc_edges);
                let key = (canon_nodes.clone(), canon_edges.clone());
                if seen_keys.insert(key) {
                    cycles.push(FeedbackCycle {
                        nodes: canon_nodes,
                        edge_kinds: canon_edges,
                    });
                }
                cyc_nodes.clear();
            } else if !visited_global.contains(next) {
                path_edges.push(*kind);
                dfs_find_cycles(
                    *next,
                    adj,
                    visited_global,
                    on_stack,
                    path_nodes,
                    path_edges,
                    seen_keys,
                    cycles,
                );
                path_edges.pop();
            }
        }
    }

    path_nodes.pop();
    on_stack.remove(&node);
}

#[cfg(test)]
mod tests;
