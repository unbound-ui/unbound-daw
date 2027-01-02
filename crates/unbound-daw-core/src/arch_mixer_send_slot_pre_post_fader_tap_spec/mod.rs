use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TrackId(pub u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BusId(pub u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum NodeId {
    Track(TrackId),
    Bus(BusId),
    Master,
}

impl fmt::Display for NodeId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            NodeId::Track(id) => write!(f, "轨道({})", id.0),
            NodeId::Bus(id) => write!(f, "总线({})", id.0),
            NodeId::Master => write!(f, "主总线"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SendSlotIndex(pub u8);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SendTapPoint {
    PreInsert,
    PreFader,
    PostFader,
    PostPan,
}

impl SendTapPoint {
    pub fn label_zh(self) -> &'static str {
        match self {
            SendTapPoint::PreInsert => "效果器前",
            SendTapPoint::PreFader => "前置推子",
            SendTapPoint::PostFader => "推后",
            SendTapPoint::PostPan => "声像后",
        }
    }

    pub fn follows_channel_mute(self) -> bool {
        match self {
            SendTapPoint::PreInsert => false,
            SendTapPoint::PreFader => false,
            SendTapPoint::PostFader => true,
            SendTapPoint::PostPan => true,
        }
    }

    pub fn follows_channel_fader(self) -> bool {
        match self {
            SendTapPoint::PreInsert => false,
            SendTapPoint::PreFader => false,
            SendTapPoint::PostFader => true,
            SendTapPoint::PostPan => true,
        }
    }

    pub fn follows_channel_pan(self) -> bool {
        matches!(self, SendTapPoint::PostPan)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Polarity {
    Normal,
    Inverted,
}

impl Polarity {
    pub fn multiplier(self) -> f32 {
        match self {
            Polarity::Normal => 1.0,
            Polarity::Inverted => -1.0,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct SendSlotConfig {
    pub slot_index: SendSlotIndex,
    pub target_bus: BusId,
    pub tap_point: SendTapPoint,
    pub send_gain_db: f32,
    pub send_pan: f32,
    pub enabled: bool,
    pub muted: bool,
    pub polarity: Polarity,
    pub stereo_linked: bool,
}

impl SendSlotConfig {
    pub fn new(slot_index: u8, target_bus: BusId, tap_point: SendTapPoint) -> Self {
        Self {
            slot_index: SendSlotIndex(slot_index),
            target_bus,
            tap_point,
            send_gain_db: 0.0,
            send_pan: 0.0,
            enabled: true,
            muted: false,
            polarity: Polarity::Normal,
            stereo_linked: true,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ChannelState {
    pub node: NodeId,
    pub input_level_db: f32,
    pub post_insert_level_db: f32,
    pub fader_gain_db: f32,
    pub channel_muted: bool,
    pub channel_pan: f32,
    pub is_master: bool,
}

impl ChannelState {
    pub fn track(id: u32) -> Self {
        Self {
            node: NodeId::Track(TrackId(id)),
            input_level_db: 0.0,
            post_insert_level_db: 0.0,
            fader_gain_db: 0.0,
            channel_muted: false,
            channel_pan: 0.0,
            is_master: false,
        }
    }

    pub fn bus(id: u32) -> Self {
        Self {
            node: NodeId::Bus(BusId(id)),
            input_level_db: 0.0,
            post_insert_level_db: 0.0,
            fader_gain_db: 0.0,
            channel_muted: false,
            channel_pan: 0.0,
            is_master: false,
        }
    }

    pub fn master() -> Self {
        Self {
            node: NodeId::Master,
            input_level_db: 0.0,
            post_insert_level_db: 0.0,
            fader_gain_db: 0.0,
            channel_muted: false,
            channel_pan: 0.0,
            is_master: true,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct SendEvalResult {
    pub tap_point: SendTapPoint,
    pub source_level_db: f32,
    pub effective_gain_db: f32,
    pub effective_linear_gain: f32,
    pub left_linear_gain: f32,
    pub right_linear_gain: f32,
    pub active: bool,
    pub muted_by_channel: bool,
    pub muted_by_slot: bool,
    pub polarity_sign: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SendPolicy {
    pub max_slots_per_node: u8,
    pub max_fanout_per_node: usize,
    pub min_send_db: f32,
    pub max_send_db: f32,
    pub min_fader_db: f32,
    pub max_fader_db: f32,
    pub silence_threshold_db: f32,
}

impl Default for SendPolicy {
    fn default() -> Self {
        Self {
            max_slots_per_node: 12,
            max_fanout_per_node: 16,
            min_send_db: -144.0,
            max_send_db: 12.0,
            min_fader_db: -144.0,
            max_fader_db: 12.0,
            silence_threshold_db: -120.0,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum SendSpecError {
    SlotIndexOutOfRange {
        index: u8,
        max_slots: u8,
    },
    InvalidGainDb {
        value: f32,
        min_db: f32,
        max_db: f32,
    },
    InvalidPan {
        value: f32,
    },
    NonFiniteParameter {
        field: &'static str,
    },
    SelfSendForbidden {
        node: NodeId,
    },
    MasterSendForbidden,
    UnknownTargetBus {
        target_bus: BusId,
    },
    FanoutLimitExceeded {
        node: NodeId,
        actual: usize,
        max_fanout: usize,
    },
    FeedbackLoopDetected {
        cycle: Vec<NodeId>,
    },
    ChannelNotFound {
        node: NodeId,
    },
    SlotNotFound {
        node: NodeId,
        index: u8,
    },
    TargetBusDuplicateInNode {
        node: NodeId,
        target_bus: BusId,
    },
    InvalidBusOutput {
        bus: BusId,
        target: NodeId,
    },
}

impl fmt::Display for SendSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SendSpecError::SlotIndexOutOfRange { index, max_slots } => {
                write!(
                    f,
                    "发送槽索引超出范围：{}（最大允许槽数 {}）",
                    index, max_slots
                )
            }
            SendSpecError::InvalidGainDb {
                value,
                min_db,
                max_db,
            } => {
                write!(
                    f,
                    "发送电平超出允许范围：{:.2} dB（允许范围 {:.2} dB 至 {:.2} dB）",
                    value, min_db, max_db
                )
            }
            SendSpecError::InvalidPan { value } => {
                write!(
                    f,
                    "发送声像超出允许范围：{:.2}（允许范围 -1.00 至 1.00）",
                    value
                )
            }
            SendSpecError::NonFiniteParameter { field } => {
                write!(f, "参数包含非有限数值：{}", field)
            }
            SendSpecError::SelfSendForbidden { node } => {
                write!(f, "禁止节点向自身发送信号：{}", node)
            }
            SendSpecError::MasterSendForbidden => {
                write!(f, "禁止从主总线创建发送路由")
            }
            SendSpecError::UnknownTargetBus { target_bus } => {
                write!(f, "目标总线未注册：总线({})", target_bus.0)
            }
            SendSpecError::FanoutLimitExceeded {
                node,
                actual,
                max_fanout,
            } => {
                write!(
                    f,
                    "节点 {} 的发送扇出数量超出上限：{}（上限 {}）",
                    node, actual, max_fanout
                )
            }
            SendSpecError::FeedbackLoopDetected { cycle } => {
                let parts: Vec<String> = cycle.iter().map(ToString::to_string).collect();
                write!(f, "检测到混音器发送环路：{}", parts.join(" -> "))
            }
            SendSpecError::ChannelNotFound { node } => {
                write!(f, "未找到通道节点：{}", node)
            }
            SendSpecError::SlotNotFound { node, index } => {
                write!(f, "节点 {} 上未找到发送槽索引 {}", node, index)
            }
            SendSpecError::TargetBusDuplicateInNode { node, target_bus } => {
                write!(
                    f,
                    "节点 {} 已存在指向总线({}) 的其他发送槽",
                    node, target_bus.0
                )
            }
            SendSpecError::InvalidBusOutput { bus, target } => {
                write!(f, "总线({}) 的输出目标无效：{}", bus.0, target)
            }
        }
    }
}

impl std::error::Error for SendSpecError {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SendAuditSummary {
    pub channel_count: usize,
    pub total_send_slots: usize,
    pub active_send_slots: usize,
    pub pre_insert_count: usize,
    pub pre_fader_count: usize,
    pub post_fader_count: usize,
    pub post_pan_count: usize,
    pub bus_output_edges: usize,
    pub has_cycle: bool,
}

#[derive(Clone, Debug, Default)]
pub struct MixerSendGraph {
    policy: SendPolicy,
    channels: BTreeMap<NodeId, ChannelState>,
    sends: BTreeMap<NodeId, BTreeMap<u8, SendSlotConfig>>,
    bus_outputs: BTreeMap<BusId, NodeId>,
}

impl MixerSendGraph {
    pub fn new(policy: SendPolicy) -> Self {
        Self {
            policy,
            channels: BTreeMap::new(),
            sends: BTreeMap::new(),
            bus_outputs: BTreeMap::new(),
        }
    }

    pub fn with_default_policy() -> Self {
        Self::new(SendPolicy::default())
    }

    pub fn policy(&self) -> &SendPolicy {
        &self.policy
    }

    pub fn register_channel(&mut self, state: ChannelState) -> Result<(), SendSpecError> {
        validate_finite("input_level_db", state.input_level_db)?;
        validate_finite("post_insert_level_db", state.post_insert_level_db)?;
        validate_finite("fader_gain_db", state.fader_gain_db)?;
        validate_finite("channel_pan", state.channel_pan)?;

        if state.fader_gain_db < self.policy.min_fader_db
            || state.fader_gain_db > self.policy.max_fader_db
        {
            return Err(SendSpecError::InvalidGainDb {
                value: state.fader_gain_db,
                min_db: self.policy.min_fader_db,
                max_db: self.policy.max_fader_db,
            });
        }
        if !(-1.0..=1.0).contains(&state.channel_pan) {
            return Err(SendSpecError::InvalidPan {
                value: state.channel_pan,
            });
        }

        self.channels.insert(state.node, state);
        Ok(())
    }

    pub fn set_bus_output(&mut self, bus: BusId, target: NodeId) -> Result<(), SendSpecError> {
        let source = NodeId::Bus(bus);
        if !self.channels.contains_key(&source) {
            return Err(SendSpecError::ChannelNotFound { node: source });
        }
        if !self.channels.contains_key(&target) {
            return Err(SendSpecError::InvalidBusOutput { bus, target });
        }
        if source == target {
            return Err(SendSpecError::SelfSendForbidden { node: source });
        }
        if matches!(target, NodeId::Track(_)) {
            return Err(SendSpecError::InvalidBusOutput { bus, target });
        }

        let prev = self.bus_outputs.insert(bus, target);
        if let Some(cycle) = self.detect_feedback_cycle() {
            match prev {
                Some(old_target) => {
                    self.bus_outputs.insert(bus, old_target);
                }
                None => {
                    self.bus_outputs.remove(&bus);
                }
            }
            return Err(SendSpecError::FeedbackLoopDetected { cycle });
        }
        Ok(())
    }

    pub fn validate_slot_config(
        &self,
        source: NodeId,
        config: &SendSlotConfig,
    ) -> Result<(), SendSpecError> {
        let channel = self
            .channels
            .get(&source)
            .ok_or(SendSpecError::ChannelNotFound { node: source })?;

        if channel.is_master || matches!(source, NodeId::Master) {
            return Err(SendSpecError::MasterSendForbidden);
        }
        if config.slot_index.0 >= self.policy.max_slots_per_node {
            return Err(SendSpecError::SlotIndexOutOfRange {
                index: config.slot_index.0,
                max_slots: self.policy.max_slots_per_node,
            });
        }

        validate_finite("send_gain_db", config.send_gain_db)?;
        validate_finite("send_pan", config.send_pan)?;

        if config.send_gain_db < self.policy.min_send_db
            || config.send_gain_db > self.policy.max_send_db
        {
            return Err(SendSpecError::InvalidGainDb {
                value: config.send_gain_db,
                min_db: self.policy.min_send_db,
                max_db: self.policy.max_send_db,
            });
        }
        if !(-1.0..=1.0).contains(&config.send_pan) {
            return Err(SendSpecError::InvalidPan {
                value: config.send_pan,
            });
        }

        let target = NodeId::Bus(config.target_bus);
        if source == target {
            return Err(SendSpecError::SelfSendForbidden { node: source });
        }
        if !self.channels.contains_key(&target) {
            return Err(SendSpecError::UnknownTargetBus {
                target_bus: config.target_bus,
            });
        }

        Ok(())
    }

    pub fn add_or_replace_send(
        &mut self,
        source: NodeId,
        config: SendSlotConfig,
    ) -> Result<(), SendSpecError> {
        self.validate_slot_config(source, &config)?;

        let slot_id = config.slot_index.0;
        let target_bus = config.target_bus;

        if let Some(existing_map) = self.sends.get(&source) {
            for (idx, existing) in existing_map {
                if *idx != slot_id && existing.target_bus == target_bus {
                    return Err(SendSpecError::TargetBusDuplicateInNode {
                        node: source,
                        target_bus,
                    });
                }
            }
            let next_count = if existing_map.contains_key(&slot_id) {
                existing_map.len()
            } else {
                existing_map.len() + 1
            };
            if next_count > self.policy.max_fanout_per_node {
                return Err(SendSpecError::FanoutLimitExceeded {
                    node: source,
                    actual: next_count,
                    max_fanout: self.policy.max_fanout_per_node,
                });
            }
        } else if self.policy.max_fanout_per_node == 0 {
            return Err(SendSpecError::FanoutLimitExceeded {
                node: source,
                actual: 1,
                max_fanout: 0,
            });
        }

        let prev = self
            .sends
            .entry(source)
            .or_default()
            .insert(slot_id, config);

        if let Some(cycle) = self.detect_feedback_cycle() {
            if let Some(map) = self.sends.get_mut(&source) {
                match prev {
                    Some(old_cfg) => {
                        map.insert(slot_id, old_cfg);
                    }
                    None => {
                        map.remove(&slot_id);
                    }
                }
                if map.is_empty() {
                    self.sends.remove(&source);
                }
            }
            return Err(SendSpecError::FeedbackLoopDetected { cycle });
        }

        Ok(())
    }

    pub fn remove_send(
        &mut self,
        source: NodeId,
        slot_index: u8,
    ) -> Result<SendSlotConfig, SendSpecError> {
        let map = self
            .sends
            .get_mut(&source)
            .ok_or(SendSpecError::SlotNotFound {
                node: source,
                index: slot_index,
            })?;
        let removed = map.remove(&slot_index).ok_or(SendSpecError::SlotNotFound {
            node: source,
            index: slot_index,
        })?;
        if map.is_empty() {
            self.sends.remove(&source);
        }
        Ok(removed)
    }

    pub fn set_tap_point(
        &mut self,
        source: NodeId,
        slot_index: u8,
        tap_point: SendTapPoint,
    ) -> Result<(), SendSpecError> {
        let slot = self
            .sends
            .get_mut(&source)
            .and_then(|map| map.get_mut(&slot_index))
            .ok_or(SendSpecError::SlotNotFound {
                node: source,
                index: slot_index,
            })?;
        slot.tap_point = tap_point;
        Ok(())
    }

    pub fn get_send(&self, source: NodeId, slot_index: u8) -> Option<&SendSlotConfig> {
        self.sends.get(&source).and_then(|map| map.get(&slot_index))
    }

    pub fn evaluate_send(
        &self,
        source: NodeId,
        slot_index: u8,
    ) -> Result<SendEvalResult, SendSpecError> {
        let channel = self
            .channels
            .get(&source)
            .ok_or(SendSpecError::ChannelNotFound { node: source })?;
        let slot = self
            .get_send(source, slot_index)
            .ok_or(SendSpecError::SlotNotFound {
                node: source,
                index: slot_index,
            })?;

        let source_level_db = match slot.tap_point {
            SendTapPoint::PreInsert => channel.input_level_db,
            SendTapPoint::PreFader => channel.post_insert_level_db,
            SendTapPoint::PostFader | SendTapPoint::PostPan => {
                channel.post_insert_level_db + channel.fader_gain_db
            }
        };

        let muted_by_channel = slot.tap_point.follows_channel_mute() && channel.channel_muted;
        let muted_by_slot = slot.muted;
        let active = slot.enabled && !muted_by_channel && !muted_by_slot;

        let effective_gain_db = if active {
            source_level_db + slot.send_gain_db
        } else {
            self.policy.min_send_db
        };

        let polarity_sign = slot.polarity.multiplier();
        let magnitude = if active {
            db_to_linear(effective_gain_db, self.policy.silence_threshold_db)
        } else {
            0.0
        };
        let effective_linear_gain = magnitude * polarity_sign;

        let combined_pan = if slot.tap_point.follows_channel_pan() {
            (channel.channel_pan + slot.send_pan).clamp(-1.0, 1.0)
        } else {
            slot.send_pan
        };

        let (pan_l, pan_r) = equal_power_pan(combined_pan);
        let left_linear_gain = effective_linear_gain * pan_l;
        let right_linear_gain = effective_linear_gain * pan_r;

        Ok(SendEvalResult {
            tap_point: slot.tap_point,
            source_level_db,
            effective_gain_db,
            effective_linear_gain,
            left_linear_gain,
            right_linear_gain,
            active,
            muted_by_channel,
            muted_by_slot,
            polarity_sign,
        })
    }

    pub fn adjacency(&self) -> BTreeMap<NodeId, BTreeSet<NodeId>> {
        let mut adj: BTreeMap<NodeId, BTreeSet<NodeId>> = BTreeMap::new();
        for node in self.channels.keys() {
            adj.entry(*node).or_default();
        }
        for (src, slots) in &self.sends {
            let entry = adj.entry(*src).or_default();
            for cfg in slots.values() {
                if cfg.enabled {
                    entry.insert(NodeId::Bus(cfg.target_bus));
                }
            }
        }
        for (bus, target) in &self.bus_outputs {
            adj.entry(NodeId::Bus(*bus)).or_default().insert(*target);
        }
        adj
    }

    pub fn detect_feedback_cycle(&self) -> Option<Vec<NodeId>> {
        let adj = self.adjacency();
        let mut color: BTreeMap<NodeId, u8> = BTreeMap::new();
        let mut stack: Vec<NodeId> = Vec::new();
        let nodes: Vec<NodeId> = adj.keys().copied().collect();

        for start in nodes {
            if color.get(&start).copied().unwrap_or(0) == 0
                && let Some(cycle) = dfs_cycle(start, &adj, &mut color, &mut stack)
            {
                return Some(cycle);
            }
        }
        None
    }

    pub fn would_create_cycle(&self, from: NodeId, to: NodeId) -> Option<Vec<NodeId>> {
        let mut adj = self.adjacency();
        adj.entry(from).or_default().insert(to);
        adj.entry(to).or_default();

        let mut color: BTreeMap<NodeId, u8> = BTreeMap::new();
        let mut stack: Vec<NodeId> = Vec::new();
        let nodes: Vec<NodeId> = adj.keys().copied().collect();

        for start in nodes {
            if color.get(&start).copied().unwrap_or(0) == 0
                && let Some(cycle) = dfs_cycle(start, &adj, &mut color, &mut stack)
            {
                return Some(cycle);
            }
        }
        None
    }

    pub fn topological_order(&self) -> Result<Vec<NodeId>, SendSpecError> {
        if let Some(cycle) = self.detect_feedback_cycle() {
            return Err(SendSpecError::FeedbackLoopDetected { cycle });
        }

        let adj = self.adjacency();
        let mut indegree: BTreeMap<NodeId, usize> = adj.keys().map(|n| (*n, 0)).collect();
        for targets in adj.values() {
            for t in targets {
                *indegree.entry(*t).or_insert(0) += 1;
            }
        }

        let mut ready: BTreeSet<NodeId> = indegree
            .iter()
            .filter_map(|(node, deg)| if *deg == 0 { Some(*node) } else { None })
            .collect();
        let mut order: Vec<NodeId> = Vec::with_capacity(indegree.len());

        while let Some(node) = ready.pop_first() {
            order.push(node);
            if let Some(targets) = adj.get(&node) {
                for t in targets {
                    if let Some(deg) = indegree.get_mut(t) {
                        *deg -= 1;
                        if *deg == 0 {
                            ready.insert(*t);
                        }
                    }
                }
            }
        }

        Ok(order)
    }

    pub fn audit_graph(&self) -> SendAuditSummary {
        let mut total_send_slots = 0usize;
        let mut active_send_slots = 0usize;
        let mut pre_insert_count = 0usize;
        let mut pre_fader_count = 0usize;
        let mut post_fader_count = 0usize;
        let mut post_pan_count = 0usize;

        for (source, slots) in &self.sends {
            for idx in slots.keys() {
                total_send_slots += 1;
                if let Ok(eval) = self.evaluate_send(*source, *idx) {
                    if eval.active {
                        active_send_slots += 1;
                    }
                    match eval.tap_point {
                        SendTapPoint::PreInsert => pre_insert_count += 1,
                        SendTapPoint::PreFader => pre_fader_count += 1,
                        SendTapPoint::PostFader => post_fader_count += 1,
                        SendTapPoint::PostPan => post_pan_count += 1,
                    }
                }
            }
        }

        SendAuditSummary {
            channel_count: self.channels.len(),
            total_send_slots,
            active_send_slots,
            pre_insert_count,
            pre_fader_count,
            post_fader_count,
            post_pan_count,
            bus_output_edges: self.bus_outputs.len(),
            has_cycle: self.detect_feedback_cycle().is_some(),
        }
    }
}

fn validate_finite(field: &'static str, value: f32) -> Result<(), SendSpecError> {
    if !value.is_finite() {
        return Err(SendSpecError::NonFiniteParameter { field });
    }
    Ok(())
}

fn dfs_cycle(
    node: NodeId,
    adj: &BTreeMap<NodeId, BTreeSet<NodeId>>,
    color: &mut BTreeMap<NodeId, u8>,
    stack: &mut Vec<NodeId>,
) -> Option<Vec<NodeId>> {
    color.insert(node, 1);
    stack.push(node);

    if let Some(targets) = adj.get(&node) {
        for next in targets {
            let state = color.get(next).copied().unwrap_or(0);
            if state == 1 {
                if let Some(pos) = stack.iter().position(|n| n == next) {
                    let mut cycle = stack[pos..].to_vec();
                    cycle.push(*next);
                    return Some(cycle);
                }
            } else if state == 0
                && let Some(cycle) = dfs_cycle(*next, adj, color, stack)
            {
                return Some(cycle);
            }
        }
    }

    stack.pop();
    color.insert(node, 2);
    None
}

pub fn db_to_linear(db: f32, silence_threshold_db: f32) -> f32 {
    if !db.is_finite() || db <= silence_threshold_db {
        0.0
    } else {
        10.0_f32.powf(db / 20.0)
    }
}

pub fn equal_power_pan(pan: f32) -> (f32, f32) {
    let clamped = pan.clamp(-1.0, 1.0);
    let angle = (clamped + 1.0) * 0.25 * core::f32::consts::PI;
    (angle.cos(), angle.sin())
}

#[cfg(test)]
mod tests;
