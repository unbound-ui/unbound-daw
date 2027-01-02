use core::f32::consts::{FRAC_PI_2, PI};
use core::fmt;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

const MIN_FADE_SAMPLES: u32 = 1;
const DEFAULT_FADE_SAMPLES: u32 = 256;
const DEFAULT_MAX_LATENCY_SAMPLES: u32 = 65536;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NodeId(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BypassState {
    Active,
    Bypassing,
    Bypassed,
    Engaging,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CrossfadeCurve {
    Linear,
    EqualPower,
    RaisedCosine,
    SCurve,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BypassPolicy {
    pub fade_samples: u32,
    pub curve: CrossfadeCurve,
    pub keep_dry_delay_locked: bool,
    pub silence_wet_when_bypassed: bool,
    pub max_latency_samples: u32,
}

impl Default for BypassPolicy {
    fn default() -> Self {
        Self {
            fade_samples: DEFAULT_FADE_SAMPLES,
            curve: CrossfadeCurve::RaisedCosine,
            keep_dry_delay_locked: true,
            silence_wet_when_bypassed: false,
            max_latency_samples: DEFAULT_MAX_LATENCY_SAMPLES,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BypassError {
    DuplicateNode(u64),
    NodeNotFound(u64),
    InvalidFadeSamples {
        node_id: u64,
        fade_samples: u32,
    },
    InvalidChannelCount {
        node_id: u64,
        channels: usize,
    },
    LatencyExceedsLimit {
        node_id: u64,
        latency: u32,
        limit: u32,
    },
    DelayLineCapacityTooSmall {
        node_id: u64,
        required: usize,
        capacity: usize,
    },
    ChannelBufferMismatch {
        expected: usize,
        actual: usize,
    },
    DryWetLengthMismatch {
        dry_len: usize,
        wet_len: usize,
    },
    OutputLengthMismatch {
        expected: usize,
        actual: usize,
    },
    GraphCycleDetected(u64),
    EdgeNodeMissing {
        from: u64,
        to: u64,
    },
}

impl fmt::Display for BypassError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DuplicateNode(id) => write!(f, "节点标识重复：{}", id),
            Self::NodeNotFound(id) => write!(f, "未找到指定节点：{}", id),
            Self::InvalidFadeSamples {
                node_id,
                fade_samples,
            } => write!(
                f,
                "节点 {} 的交叉淡化采样数无效：{}，至少需要 {}",
                node_id, fade_samples, MIN_FADE_SAMPLES
            ),
            Self::InvalidChannelCount { node_id, channels } => {
                write!(f, "节点 {} 的声道数无效：{}", node_id, channels)
            }
            Self::LatencyExceedsLimit {
                node_id,
                latency,
                limit,
            } => write!(
                f,
                "节点 {} 的延迟 {} 采样超出上限 {} 采样",
                node_id, latency, limit
            ),
            Self::DelayLineCapacityTooSmall {
                node_id,
                required,
                capacity,
            } => write!(
                f,
                "节点 {} 的干路延时缓冲容量不足：需要 {}，当前 {}",
                node_id, required, capacity
            ),
            Self::ChannelBufferMismatch { expected, actual } => {
                write!(f, "声道缓冲数量不匹配：预期 {}，实际 {}", expected, actual)
            }
            Self::DryWetLengthMismatch { dry_len, wet_len } => {
                write!(f, "干湿路帧长度不一致：干路 {}，湿路 {}", dry_len, wet_len)
            }
            Self::OutputLengthMismatch { expected, actual } => {
                write!(f, "输出帧长度不匹配：预期 {}，实际 {}", expected, actual)
            }
            Self::GraphCycleDetected(id) => {
                write!(f, "音频图存在环路，涉及节点：{}", id)
            }
            Self::EdgeNodeMissing { from, to } => {
                write!(f, "连线端点不存在：{} -> {}", from, to)
            }
        }
    }
}

impl std::error::Error for BypassError {}

#[derive(Clone, Debug)]
pub struct DryDelayLine {
    buffer: Vec<f32>,
    write_pos: usize,
    delay_samples: u32,
}

impl DryDelayLine {
    pub fn new(delay_samples: u32, max_delay_samples: u32) -> Self {
        let capacity = (max_delay_samples as usize).saturating_add(1).max(1);
        Self {
            buffer: vec![0.0; capacity],
            write_pos: 0,
            delay_samples,
        }
    }

    pub fn capacity(&self) -> usize {
        self.buffer.len()
    }

    pub fn delay_samples(&self) -> u32 {
        self.delay_samples
    }

    pub fn set_delay_samples(
        &mut self,
        node_id: u64,
        delay_samples: u32,
    ) -> Result<(), BypassError> {
        let required = (delay_samples as usize).saturating_add(1);
        if required > self.buffer.len() {
            return Err(BypassError::DelayLineCapacityTooSmall {
                node_id,
                required,
                capacity: self.buffer.len(),
            });
        }
        self.delay_samples = delay_samples;
        Ok(())
    }

    pub fn process_sample(&mut self, input: f32) -> f32 {
        let cap = self.buffer.len();
        self.buffer[self.write_pos] = input;
        let delay = self.delay_samples as usize;
        let read_pos = (self.write_pos + cap - delay) % cap;
        let output = self.buffer[read_pos];
        self.write_pos = (self.write_pos + 1) % cap;
        output
    }

    pub fn reset(&mut self) {
        for sample in &mut self.buffer {
            *sample = 0.0;
        }
        self.write_pos = 0;
    }
}

pub fn compute_gains(progress: f32, curve: CrossfadeCurve) -> (f32, f32) {
    let t = progress.clamp(0.0, 1.0);
    match curve {
        CrossfadeCurve::Linear => (t, 1.0 - t),
        CrossfadeCurve::EqualPower => {
            let angle = t * FRAC_PI_2;
            (angle.sin(), angle.cos())
        }
        CrossfadeCurve::RaisedCosine => {
            let c = (t * PI).cos();
            (0.5 - 0.5 * c, 0.5 + 0.5 * c)
        }
        CrossfadeCurve::SCurve => {
            let s = t * t * (3.0 - 2.0 * t);
            (s, 1.0 - s)
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BlockReport {
    pub frames_processed: usize,
    pub final_state: BypassState,
    pub fade_position: u32,
    pub dry_gain: f32,
    pub wet_gain: f32,
    pub max_step_delta: f32,
    pub wet_silent_eligible: bool,
    pub effective_latency_samples: u32,
}

#[derive(Clone, Debug)]
pub struct SoftBypassSlot {
    node_id: NodeId,
    channels: usize,
    latency_samples: u32,
    policy: BypassPolicy,
    state: BypassState,
    fade_pos: u32,
    delay_lines: Vec<DryDelayLine>,
    last_dry_gain: f32,
    last_wet_gain: f32,
    prev_output_first_ch: Option<f32>,
}

impl SoftBypassSlot {
    pub fn new(
        node_id: NodeId,
        channels: usize,
        latency_samples: u32,
        policy: BypassPolicy,
    ) -> Result<Self, BypassError> {
        if channels == 0 {
            return Err(BypassError::InvalidChannelCount {
                node_id: node_id.0,
                channels,
            });
        }
        if policy.fade_samples < MIN_FADE_SAMPLES {
            return Err(BypassError::InvalidFadeSamples {
                node_id: node_id.0,
                fade_samples: policy.fade_samples,
            });
        }
        if latency_samples > policy.max_latency_samples {
            return Err(BypassError::LatencyExceedsLimit {
                node_id: node_id.0,
                latency: latency_samples,
                limit: policy.max_latency_samples,
            });
        }
        let mut delay_lines = Vec::with_capacity(channels);
        for _ in 0..channels {
            delay_lines.push(DryDelayLine::new(
                latency_samples,
                policy.max_latency_samples,
            ));
        }
        let (dry_gain, wet_gain) = compute_gains(0.0, policy.curve);
        Ok(Self {
            node_id,
            channels,
            latency_samples,
            policy,
            state: BypassState::Active,
            fade_pos: 0,
            delay_lines,
            last_dry_gain: dry_gain,
            last_wet_gain: wet_gain,
            prev_output_first_ch: None,
        })
    }

    pub fn node_id(&self) -> NodeId {
        self.node_id
    }

    pub fn channels(&self) -> usize {
        self.channels
    }

    pub fn latency_samples(&self) -> u32 {
        self.latency_samples
    }

    pub fn effective_latency_samples(&self) -> u32 {
        if self.policy.keep_dry_delay_locked {
            self.latency_samples
        } else if self.state == BypassState::Bypassed {
            0
        } else {
            self.latency_samples
        }
    }

    pub fn state(&self) -> BypassState {
        self.state
    }

    pub fn fade_position(&self) -> u32 {
        self.fade_pos
    }

    pub fn policy(&self) -> BypassPolicy {
        self.policy
    }

    pub fn wet_silent_eligible(&self) -> bool {
        self.policy.silence_wet_when_bypassed && self.state == BypassState::Bypassed
    }

    pub fn last_gains(&self) -> (f32, f32) {
        (self.last_dry_gain, self.last_wet_gain)
    }

    pub fn request_bypass(&mut self, bypass: bool) {
        if bypass {
            match self.state {
                BypassState::Active | BypassState::Engaging => {
                    self.state = BypassState::Bypassing;
                }
                BypassState::Bypassing | BypassState::Bypassed => {}
            }
        } else {
            match self.state {
                BypassState::Bypassed | BypassState::Bypassing => {
                    self.state = BypassState::Engaging;
                }
                BypassState::Active | BypassState::Engaging => {}
            }
        }
    }

    pub fn set_latency_samples(&mut self, new_latency: u32) -> Result<i64, BypassError> {
        if new_latency > self.policy.max_latency_samples {
            return Err(BypassError::LatencyExceedsLimit {
                node_id: self.node_id.0,
                latency: new_latency,
                limit: self.policy.max_latency_samples,
            });
        }
        let delta = i64::from(new_latency) - i64::from(self.latency_samples);
        for line in &mut self.delay_lines {
            line.set_delay_samples(self.node_id.0, new_latency)?;
        }
        self.latency_samples = new_latency;
        Ok(delta)
    }

    pub fn reset_buffers(&mut self) {
        for line in &mut self.delay_lines {
            line.reset();
        }
        self.prev_output_first_ch = None;
    }

    pub fn process_block(
        &mut self,
        dry_inputs: &[&[f32]],
        wet_inputs: &[&[f32]],
        outputs: &mut [&mut [f32]],
    ) -> Result<BlockReport, BypassError> {
        if dry_inputs.len() != self.channels {
            return Err(BypassError::ChannelBufferMismatch {
                expected: self.channels,
                actual: dry_inputs.len(),
            });
        }
        if wet_inputs.len() != self.channels {
            return Err(BypassError::ChannelBufferMismatch {
                expected: self.channels,
                actual: wet_inputs.len(),
            });
        }
        if outputs.len() != self.channels {
            return Err(BypassError::ChannelBufferMismatch {
                expected: self.channels,
                actual: outputs.len(),
            });
        }

        let frames = dry_inputs[0].len();
        for ch in 0..self.channels {
            let d_len = dry_inputs[ch].len();
            let w_len = wet_inputs[ch].len();
            if d_len != frames || w_len != frames {
                return Err(BypassError::DryWetLengthMismatch {
                    dry_len: d_len,
                    wet_len: w_len,
                });
            }
            if outputs[ch].len() != frames {
                return Err(BypassError::OutputLengthMismatch {
                    expected: frames,
                    actual: outputs[ch].len(),
                });
            }
        }

        let fade_total = self.policy.fade_samples;
        let mut max_step_delta: f32 = 0.0;

        for frame_idx in 0..frames {
            match self.state {
                BypassState::Bypassing => {
                    if self.fade_pos < fade_total {
                        self.fade_pos = self.fade_pos.saturating_add(1);
                    }
                    if self.fade_pos >= fade_total {
                        self.fade_pos = fade_total;
                        self.state = BypassState::Bypassed;
                    }
                }
                BypassState::Engaging => {
                    if self.fade_pos > 0 {
                        self.fade_pos = self.fade_pos.saturating_sub(1);
                    }
                    if self.fade_pos == 0 {
                        self.state = BypassState::Active;
                    }
                }
                BypassState::Active | BypassState::Bypassed => {}
            }

            let progress = self.fade_pos as f32 / fade_total as f32;
            let (dry_gain, wet_gain) = compute_gains(progress, self.policy.curve);
            self.last_dry_gain = dry_gain;
            self.last_wet_gain = wet_gain;

            let mute_wet =
                self.policy.silence_wet_when_bypassed && self.state == BypassState::Bypassed;

            for ch in 0..self.channels {
                let dry_sample = dry_inputs[ch][frame_idx];
                let delayed_dry = if self.policy.keep_dry_delay_locked {
                    self.delay_lines[ch].process_sample(dry_sample)
                } else if self.state == BypassState::Bypassed {
                    dry_sample
                } else {
                    self.delay_lines[ch].process_sample(dry_sample)
                };
                let wet_sample = if mute_wet {
                    0.0
                } else {
                    wet_inputs[ch][frame_idx]
                };
                let mixed = delayed_dry * dry_gain + wet_sample * wet_gain;
                outputs[ch][frame_idx] = mixed;

                if ch == 0 {
                    if let Some(prev) = self.prev_output_first_ch {
                        let step = (mixed - prev).abs();
                        if step > max_step_delta {
                            max_step_delta = step;
                        }
                    }
                    self.prev_output_first_ch = Some(mixed);
                }
            }
        }

        Ok(BlockReport {
            frames_processed: frames,
            final_state: self.state,
            fade_position: self.fade_pos,
            dry_gain: self.last_dry_gain,
            wet_gain: self.last_wet_gain,
            max_step_delta,
            wet_silent_eligible: self.wet_silent_eligible(),
            effective_latency_samples: self.effective_latency_samples(),
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NodePdcTiming {
    pub node_id: NodeId,
    pub self_latency_samples: u32,
    pub upstream_max_latency_samples: u32,
    pub total_path_latency_samples: u32,
    pub keep_dry_delay_locked: bool,
    pub bypass_state: BypassState,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GraphPdcSummary {
    pub topological_order: Vec<NodeId>,
    pub node_timings: BTreeMap<NodeId, NodePdcTiming>,
    pub branch_comp_delays: BTreeMap<(NodeId, NodeId), u32>,
    pub max_graph_latency_samples: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BypassInvarianceReport {
    pub node_id: NodeId,
    pub active_path_latency: u32,
    pub bypassed_path_latency: u32,
    pub is_invariant: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GraphBypassSnapshot {
    pub total_nodes: usize,
    pub total_edges: usize,
    pub active_nodes: usize,
    pub bypassing_nodes: usize,
    pub bypassed_nodes: usize,
    pub engaging_nodes: usize,
    pub locked_delay_nodes: usize,
    pub total_declared_latency_samples: u64,
}

#[derive(Clone, Debug, Default)]
pub struct AudioGraphBypassPdcSpec {
    nodes: BTreeMap<NodeId, SoftBypassSlot>,
    edges: BTreeMap<NodeId, BTreeSet<NodeId>>,
    incoming: BTreeMap<NodeId, BTreeSet<NodeId>>,
}

impl AudioGraphBypassPdcSpec {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_node(&mut self, slot: SoftBypassSlot) -> Result<(), BypassError> {
        let id = slot.node_id();
        if self.nodes.contains_key(&id) {
            return Err(BypassError::DuplicateNode(id.0));
        }
        self.nodes.insert(id, slot);
        self.edges.entry(id).or_default();
        self.incoming.entry(id).or_default();
        Ok(())
    }

    pub fn connect_edge(&mut self, from: NodeId, to: NodeId) -> Result<(), BypassError> {
        if !self.nodes.contains_key(&from) || !self.nodes.contains_key(&to) {
            return Err(BypassError::EdgeNodeMissing {
                from: from.0,
                to: to.0,
            });
        }
        self.edges.entry(from).or_default().insert(to);
        self.incoming.entry(to).or_default().insert(from);
        if let Err(err) = self.topological_sort() {
            if let Some(set) = self.edges.get_mut(&from) {
                set.remove(&to);
            }
            if let Some(set) = self.incoming.get_mut(&to) {
                set.remove(&from);
            }
            return Err(err);
        }
        Ok(())
    }

    pub fn node_mut(&mut self, id: NodeId) -> Result<&mut SoftBypassSlot, BypassError> {
        self.nodes
            .get_mut(&id)
            .ok_or(BypassError::NodeNotFound(id.0))
    }

    pub fn node(&self, id: NodeId) -> Result<&SoftBypassSlot, BypassError> {
        self.nodes.get(&id).ok_or(BypassError::NodeNotFound(id.0))
    }

    pub fn set_node_bypass(&mut self, id: NodeId, bypass: bool) -> Result<(), BypassError> {
        let slot = self.node_mut(id)?;
        slot.request_bypass(bypass);
        Ok(())
    }

    pub fn topological_sort(&self) -> Result<Vec<NodeId>, BypassError> {
        let mut indegree: BTreeMap<NodeId, usize> = BTreeMap::new();
        for &id in self.nodes.keys() {
            let deg = self.incoming.get(&id).map_or(0, BTreeSet::len);
            indegree.insert(id, deg);
        }
        let mut queue: VecDeque<NodeId> = VecDeque::new();
        for (&id, &deg) in &indegree {
            if deg == 0 {
                queue.push_back(id);
            }
        }
        let mut order: Vec<NodeId> = Vec::with_capacity(self.nodes.len());
        while let Some(current) = queue.pop_front() {
            order.push(current);
            if let Some(neighbors) = self.edges.get(&current) {
                for &next in neighbors {
                    if let Some(deg) = indegree.get_mut(&next) {
                        *deg = deg.saturating_sub(1);
                        if *deg == 0 {
                            queue.push_back(next);
                        }
                    }
                }
            }
        }
        if order.len() != self.nodes.len() {
            let cyclic_id = indegree
                .iter()
                .find(|(_, deg)| **deg > 0)
                .map_or(0, |(id, _)| id.0);
            return Err(BypassError::GraphCycleDetected(cyclic_id));
        }
        Ok(order)
    }

    pub fn compute_path_pdc_summary(&self) -> Result<GraphPdcSummary, BypassError> {
        let order = self.topological_sort()?;
        let mut node_timings: BTreeMap<NodeId, NodePdcTiming> = BTreeMap::new();
        let mut branch_comp_delays: BTreeMap<(NodeId, NodeId), u32> = BTreeMap::new();
        let mut max_graph_latency: u32 = 0;

        for &id in &order {
            let slot = self.node(id)?;
            let mut upstream_max: u32 = 0;
            if let Some(preds) = self.incoming.get(&id) {
                for &pred in preds {
                    if let Some(pred_timing) = node_timings.get(&pred) {
                        if pred_timing.total_path_latency_samples > upstream_max {
                            upstream_max = pred_timing.total_path_latency_samples;
                        }
                    }
                }
                for &pred in preds {
                    if let Some(pred_timing) = node_timings.get(&pred) {
                        let comp =
                            upstream_max.saturating_sub(pred_timing.total_path_latency_samples);
                        branch_comp_delays.insert((pred, id), comp);
                    }
                }
            }
            let self_lat = slot.effective_latency_samples();
            let total_lat = upstream_max.saturating_add(self_lat);
            if total_lat > max_graph_latency {
                max_graph_latency = total_lat;
            }
            node_timings.insert(
                id,
                NodePdcTiming {
                    node_id: id,
                    self_latency_samples: self_lat,
                    upstream_max_latency_samples: upstream_max,
                    total_path_latency_samples: total_lat,
                    keep_dry_delay_locked: slot.policy().keep_dry_delay_locked,
                    bypass_state: slot.state(),
                },
            );
        }

        Ok(GraphPdcSummary {
            topological_order: order,
            node_timings,
            branch_comp_delays,
            max_graph_latency_samples: max_graph_latency,
        })
    }

    pub fn verify_bypass_invariance(
        &self,
        node_id: NodeId,
    ) -> Result<BypassInvarianceReport, BypassError> {
        let slot = self.node(node_id)?;
        let active_lat = slot.latency_samples();
        let bypassed_lat = if slot.policy().keep_dry_delay_locked {
            slot.latency_samples()
        } else {
            0
        };
        Ok(BypassInvarianceReport {
            node_id,
            active_path_latency: active_lat,
            bypassed_path_latency: bypassed_lat,
            is_invariant: active_lat == bypassed_lat,
        })
    }

    pub fn snapshot_metrics(&self) -> GraphBypassSnapshot {
        let mut active_nodes = 0;
        let mut bypassing_nodes = 0;
        let mut bypassed_nodes = 0;
        let mut engaging_nodes = 0;
        let mut locked_delay_nodes = 0;
        let mut total_declared_latency_samples: u64 = 0;

        for slot in self.nodes.values() {
            match slot.state() {
                BypassState::Active => active_nodes += 1,
                BypassState::Bypassing => bypassing_nodes += 1,
                BypassState::Bypassed => bypassed_nodes += 1,
                BypassState::Engaging => engaging_nodes += 1,
            }
            if slot.policy().keep_dry_delay_locked {
                locked_delay_nodes += 1;
            }
            total_declared_latency_samples =
                total_declared_latency_samples.saturating_add(u64::from(slot.latency_samples()));
        }

        let total_edges = self.edges.values().map(BTreeSet::len).sum();
        GraphBypassSnapshot {
            total_nodes: self.nodes.len(),
            total_edges,
            active_nodes,
            bypassing_nodes,
            bypassed_nodes,
            engaging_nodes,
            locked_delay_nodes,
            total_declared_latency_samples,
        }
    }
}

#[cfg(test)]
mod tests;
