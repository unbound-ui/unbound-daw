use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PipeWireNegotiateError {
    InvalidQuantum { value: u32 },
    InvalidSampleRate { value: u32 },
    EmptyNodeGraph,
    UnknownNode { node_id: u32 },
    DuplicateNode { node_id: u32 },
    DuplicateEdge { from: u32, to: u32 },
    CycleDetected { node_id: u32 },
    InvalidLatencyBounds { min_quantum: u32, max_quantum: u32 },
    InvalidRateRange { min_rate: u32, max_rate: u32 },
    InvalidWindowSize { size: usize },
    PortMappingConflict { name: String },
    InvalidPortName { name: String },
}

impl fmt::Display for PipeWireNegotiateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidQuantum { value } => {
                write!(f, "无效量子帧数 {value}：必须为 16 至 8192 之间的 2 的幂")
            }
            Self::InvalidSampleRate { value } => {
                write!(f, "不受支持的采样率 {value} Hz")
            }
            Self::EmptyNodeGraph => write!(f, "节点图不能为空"),
            Self::UnknownNode { node_id } => {
                write!(f, "节点图中未找到节点编号 {node_id}")
            }
            Self::DuplicateNode { node_id } => {
                write!(f, "节点图中存在重复节点编号 {node_id}")
            }
            Self::DuplicateEdge { from, to } => {
                write!(f, "节点图中存在重复有向边 {from} -> {to}")
            }
            Self::CycleDetected { node_id } => {
                write!(f, "节点图在节点 {node_id} 处检测到循环依赖，无法传播延迟")
            }
            Self::InvalidLatencyBounds {
                min_quantum,
                max_quantum,
            } => {
                write!(f, "最小量子 {min_quantum} 不得大于最大量子 {max_quantum}")
            }
            Self::InvalidRateRange { min_rate, max_rate } => {
                write!(
                    f,
                    "最小采样率 {min_rate} Hz 不得大于最大采样率 {max_rate} Hz"
                )
            }
            Self::InvalidWindowSize { size } => {
                write!(f, "滑动窗口大小无效：{size}，必须大于零")
            }
            Self::PortMappingConflict { name } => {
                write!(f, "JACK 兼容桥接端口名称冲突：{name}")
            }
            Self::InvalidPortName { name } => {
                write!(f, "端口或客户端名称无效（为空或含空白字符）：{name}")
            }
        }
    }
}

impl std::error::Error for PipeWireNegotiateError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClockForceDirective {
    pub force_quantum: Option<u32>,
    pub force_rate: Option<u32>,
    pub allowed_min_quantum: u32,
    pub allowed_max_quantum: u32,
    pub allowed_min_rate: u32,
    pub allowed_max_rate: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClientClockRequest {
    pub node_id: u32,
    pub client_name: String,
    pub requested_quantum: u32,
    pub requested_rate: u32,
    pub priority: u32,
    pub is_realtime: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArbitratedClockPlan {
    pub active_quantum: u32,
    pub active_rate: u32,
    pub quantum_winner_node: Option<u32>,
    pub rate_winner_node: Option<u32>,
    pub forced_quantum_applied: bool,
    pub forced_rate_applied: bool,
    pub cycle_duration_us: u64,
    pub clamped_clients: BTreeSet<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SpaLatencyDirection {
    Input,
    Output,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpaLatencyParam {
    pub direction: SpaLatencyDirection,
    pub min_quantum_milli: u32,
    pub max_quantum_milli: u32,
    pub min_rate_frames: u32,
    pub max_rate_frames: u32,
    pub min_ns: u64,
    pub max_ns: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GraphNodeLatencySpec {
    pub node_id: u32,
    pub node_name: String,
    pub internal_input_frames: u32,
    pub internal_output_frames: u32,
    pub internal_input_ns: u64,
    pub internal_output_ns: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct GraphEdge {
    pub from_node: u32,
    pub to_node: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PropagatedNodeLatency {
    pub node_id: u32,
    pub input_param: SpaLatencyParam,
    pub output_param: SpaLatencyParam,
    pub total_roundtrip_frames: u32,
    pub total_roundtrip_ns: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum JackPortKind {
    AudioInput,
    AudioOutput,
    MidiInput,
    MidiOutput,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PipeWirePortDescriptor {
    pub node_id: u32,
    pub pipewire_port_id: u32,
    pub client_name: String,
    pub port_name: String,
    pub kind: JackPortKind,
    pub is_physical: bool,
    pub channel_index: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JackBridgePortMapping {
    pub pipewire_port_id: u32,
    pub node_id: u32,
    pub jack_full_name: String,
    pub jack_alias: String,
    pub kind: JackPortKind,
    pub is_physical: bool,
    pub is_monitor: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct XRunSample {
    pub timestamp_ms: u64,
    pub xrun_count: u32,
    pub dsp_load_percent: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum XRunDowngradeLevel {
    Stable,
    Observe,
    StepUpQuantum,
    EmergencyFallback,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct XRunWindowConfig {
    pub window_size: usize,
    pub observe_threshold: u32,
    pub step_up_threshold: u32,
    pub emergency_threshold: u32,
    pub high_load_percent: u8,
    pub max_quantum: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct XRunRecommendation {
    pub level: XRunDowngradeLevel,
    pub total_xruns_in_window: u32,
    pub peak_dsp_load_percent: u8,
    pub current_quantum: u32,
    pub recommended_quantum: u32,
    pub reason: String,
}

pub fn is_power_of_two_quantum(quantum: u32) -> bool {
    (16..=8192).contains(&quantum) && quantum.is_power_of_two()
}

pub fn is_supported_rate(rate: u32) -> bool {
    matches!(rate, 44_100 | 48_000 | 88_200 | 96_000 | 176_400 | 192_000)
}

fn clamp_quantum_to_bounds(value: u32, min_q: u32, max_q: u32) -> u32 {
    if value < min_q {
        min_q
    } else if value > max_q {
        max_q
    } else {
        value
    }
}

fn clamp_rate_to_bounds(value: u32, min_r: u32, max_r: u32) -> u32 {
    if value < min_r {
        min_r
    } else if value > max_r {
        max_r
    } else {
        value
    }
}

pub fn arbitrate_clock_plan(
    directive: &ClockForceDirective,
    requests: &[ClientClockRequest],
) -> Result<ArbitratedClockPlan, PipeWireNegotiateError> {
    if !is_power_of_two_quantum(directive.allowed_min_quantum) {
        return Err(PipeWireNegotiateError::InvalidQuantum {
            value: directive.allowed_min_quantum,
        });
    }
    if !is_power_of_two_quantum(directive.allowed_max_quantum) {
        return Err(PipeWireNegotiateError::InvalidQuantum {
            value: directive.allowed_max_quantum,
        });
    }
    if directive.allowed_min_quantum > directive.allowed_max_quantum {
        return Err(PipeWireNegotiateError::InvalidLatencyBounds {
            min_quantum: directive.allowed_min_quantum,
            max_quantum: directive.allowed_max_quantum,
        });
    }
    if !is_supported_rate(directive.allowed_min_rate) {
        return Err(PipeWireNegotiateError::InvalidSampleRate {
            value: directive.allowed_min_rate,
        });
    }
    if !is_supported_rate(directive.allowed_max_rate) {
        return Err(PipeWireNegotiateError::InvalidSampleRate {
            value: directive.allowed_max_rate,
        });
    }
    if directive.allowed_min_rate > directive.allowed_max_rate {
        return Err(PipeWireNegotiateError::InvalidRateRange {
            min_rate: directive.allowed_min_rate,
            max_rate: directive.allowed_max_rate,
        });
    }
    if let Some(forced_q) = directive.force_quantum
        && !is_power_of_two_quantum(forced_q)
    {
        return Err(PipeWireNegotiateError::InvalidQuantum { value: forced_q });
    }
    if let Some(forced_r) = directive.force_rate
        && !is_supported_rate(forced_r)
    {
        return Err(PipeWireNegotiateError::InvalidSampleRate { value: forced_r });
    }

    for req in requests {
        if !is_power_of_two_quantum(req.requested_quantum) {
            return Err(PipeWireNegotiateError::InvalidQuantum {
                value: req.requested_quantum,
            });
        }
        if !is_supported_rate(req.requested_rate) {
            return Err(PipeWireNegotiateError::InvalidSampleRate {
                value: req.requested_rate,
            });
        }
    }

    let (active_quantum, quantum_winner_node, forced_quantum_applied) =
        if let Some(forced_q) = directive.force_quantum {
            (forced_q, None, true)
        } else {
            let mut best: Option<&ClientClockRequest> = None;
            for req in requests {
                let replace = match best {
                    None => true,
                    Some(cur) => {
                        req.requested_quantum < cur.requested_quantum
                            || (req.requested_quantum == cur.requested_quantum
                                && (req.priority > cur.priority
                                    || (req.priority == cur.priority && req.node_id < cur.node_id)))
                    }
                };
                if replace {
                    best = Some(req);
                }
            }
            match best {
                Some(winner) => (
                    clamp_quantum_to_bounds(
                        winner.requested_quantum,
                        directive.allowed_min_quantum,
                        directive.allowed_max_quantum,
                    ),
                    Some(winner.node_id),
                    false,
                ),
                None => (directive.allowed_max_quantum, None, false),
            }
        };

    let (active_rate, rate_winner_node, forced_rate_applied) =
        if let Some(forced_r) = directive.force_rate {
            (forced_r, None, true)
        } else {
            let mut best: Option<&ClientClockRequest> = None;
            for req in requests {
                let replace = match best {
                    None => true,
                    Some(cur) => {
                        (req.is_realtime && !cur.is_realtime)
                            || (req.is_realtime == cur.is_realtime
                                && (req.priority > cur.priority
                                    || (req.priority == cur.priority
                                        && (req.requested_rate > cur.requested_rate
                                            || (req.requested_rate == cur.requested_rate
                                                && req.node_id < cur.node_id)))))
                    }
                };
                if replace {
                    best = Some(req);
                }
            }
            match best {
                Some(winner) => (
                    clamp_rate_to_bounds(
                        winner.requested_rate,
                        directive.allowed_min_rate,
                        directive.allowed_max_rate,
                    ),
                    Some(winner.node_id),
                    false,
                ),
                None => (directive.allowed_min_rate, None, false),
            }
        };

    let mut clamped_clients = BTreeSet::new();
    for req in requests {
        if req.requested_quantum != active_quantum || req.requested_rate != active_rate {
            clamped_clients.insert(req.node_id);
        }
    }

    let cycle_duration_us = (u64::from(active_quantum) * 1_000_000) / u64::from(active_rate);

    Ok(ArbitratedClockPlan {
        active_quantum,
        active_rate,
        quantum_winner_node,
        rate_winner_node,
        forced_quantum_applied,
        forced_rate_applied,
        cycle_duration_us,
        clamped_clients,
    })
}

pub fn format_pipewire_clock_metadata(plan: &ArbitratedClockPlan) -> BTreeMap<String, String> {
    let mut meta = BTreeMap::new();
    if plan.forced_quantum_applied {
        meta.insert(
            String::from("clock.force-quantum"),
            plan.active_quantum.to_string(),
        );
    } else {
        meta.insert(String::from("clock.force-quantum"), String::from("0"));
    }
    if plan.forced_rate_applied {
        meta.insert(
            String::from("clock.force-rate"),
            plan.active_rate.to_string(),
        );
    } else {
        meta.insert(String::from("clock.force-rate"), String::from("0"));
    }
    meta.insert(
        String::from("clock.quantum-limit"),
        plan.active_quantum.to_string(),
    );
    meta.insert(String::from("clock.rate"), plan.active_rate.to_string());
    meta.insert(
        String::from("clock.cycle-us"),
        plan.cycle_duration_us.to_string(),
    );
    meta
}

fn frames_to_milli_quantum(frames: u32, active_quantum: u32) -> u32 {
    let scaled = u64::from(frames).saturating_mul(1000);
    let rounded = scaled / u64::from(active_quantum);
    if rounded > u64::from(u32::MAX) {
        u32::MAX
    } else {
        rounded as u32
    }
}

pub fn propagate_spa_latency(
    nodes: &[GraphNodeLatencySpec],
    edges: &[GraphEdge],
    active_quantum: u32,
    active_rate: u32,
) -> Result<BTreeMap<u32, PropagatedNodeLatency>, PipeWireNegotiateError> {
    if nodes.is_empty() {
        return Err(PipeWireNegotiateError::EmptyNodeGraph);
    }
    if !is_power_of_two_quantum(active_quantum) {
        return Err(PipeWireNegotiateError::InvalidQuantum {
            value: active_quantum,
        });
    }
    if !is_supported_rate(active_rate) {
        return Err(PipeWireNegotiateError::InvalidSampleRate { value: active_rate });
    }

    let mut node_map: BTreeMap<u32, &GraphNodeLatencySpec> = BTreeMap::new();
    let mut incoming: BTreeMap<u32, BTreeSet<u32>> = BTreeMap::new();
    let mut outgoing: BTreeMap<u32, BTreeSet<u32>> = BTreeMap::new();
    let mut in_degree: BTreeMap<u32, usize> = BTreeMap::new();

    for node in nodes {
        if node_map.contains_key(&node.node_id) {
            return Err(PipeWireNegotiateError::DuplicateNode {
                node_id: node.node_id,
            });
        }
        node_map.insert(node.node_id, node);
        incoming.insert(node.node_id, BTreeSet::new());
        outgoing.insert(node.node_id, BTreeSet::new());
        in_degree.insert(node.node_id, 0);
    }

    let mut seen_edges = BTreeSet::new();
    for edge in edges {
        if !node_map.contains_key(&edge.from_node) {
            return Err(PipeWireNegotiateError::UnknownNode {
                node_id: edge.from_node,
            });
        }
        if !node_map.contains_key(&edge.to_node) {
            return Err(PipeWireNegotiateError::UnknownNode {
                node_id: edge.to_node,
            });
        }
        if edge.from_node == edge.to_node {
            return Err(PipeWireNegotiateError::CycleDetected {
                node_id: edge.from_node,
            });
        }
        if !seen_edges.insert(*edge) {
            return Err(PipeWireNegotiateError::DuplicateEdge {
                from: edge.from_node,
                to: edge.to_node,
            });
        }
        if let Some(out_set) = outgoing.get_mut(&edge.from_node) {
            out_set.insert(edge.to_node);
        }
        if let Some(in_set) = incoming.get_mut(&edge.to_node) {
            in_set.insert(edge.from_node);
        }
        if let Some(deg) = in_degree.get_mut(&edge.to_node) {
            *deg += 1;
        }
    }

    let mut ready = BTreeSet::new();
    for (id, deg) in &in_degree {
        if *deg == 0 {
            ready.insert(*id);
        }
    }

    let mut topo_order = Vec::with_capacity(nodes.len());
    while let Some(current) = ready.pop_first() {
        topo_order.push(current);
        if let Some(neighbors) = outgoing.get(&current) {
            for next in neighbors {
                if let Some(deg) = in_degree.get_mut(next) {
                    *deg -= 1;
                    if *deg == 0 {
                        ready.insert(*next);
                    }
                }
            }
        }
    }

    if topo_order.len() != nodes.len() {
        let cycle_id = in_degree
            .iter()
            .find(|(_, deg)| **deg > 0)
            .map(|(id, _)| *id)
            .unwrap_or(0);
        return Err(PipeWireNegotiateError::CycleDetected { node_id: cycle_id });
    }

    let mut input_accum: BTreeMap<u32, (u32, u32, u64, u64)> = BTreeMap::new();
    for node_id in &topo_order {
        let spec = match node_map.get(node_id) {
            Some(s) => *s,
            None => return Err(PipeWireNegotiateError::UnknownNode { node_id: *node_id }),
        };
        let preds = incoming.get(node_id);
        let (base_min_f, base_max_f, base_min_ns, base_max_ns) = match preds {
            Some(set) if !set.is_empty() => {
                let mut min_f = u32::MAX;
                let mut max_f = 0u32;
                let mut min_ns = u64::MAX;
                let mut max_ns = 0u64;
                for p in set {
                    if let Some(&(p_min_f, p_max_f, p_min_ns, p_max_ns)) = input_accum.get(p) {
                        if p_min_f < min_f {
                            min_f = p_min_f;
                        }
                        if p_max_f > max_f {
                            max_f = p_max_f;
                        }
                        if p_min_ns < min_ns {
                            min_ns = p_min_ns;
                        }
                        if p_max_ns > max_ns {
                            max_ns = p_max_ns;
                        }
                    }
                }
                (min_f, max_f, min_ns, max_ns)
            }
            _ => (0, 0, 0, 0),
        };
        input_accum.insert(
            *node_id,
            (
                base_min_f.saturating_add(spec.internal_input_frames),
                base_max_f.saturating_add(spec.internal_input_frames),
                base_min_ns.saturating_add(spec.internal_input_ns),
                base_max_ns.saturating_add(spec.internal_input_ns),
            ),
        );
    }

    let mut output_accum: BTreeMap<u32, (u32, u32, u64, u64)> = BTreeMap::new();
    for node_id in topo_order.iter().rev() {
        let spec = match node_map.get(node_id) {
            Some(s) => *s,
            None => return Err(PipeWireNegotiateError::UnknownNode { node_id: *node_id }),
        };
        let succs = outgoing.get(node_id);
        let (base_min_f, base_max_f, base_min_ns, base_max_ns) = match succs {
            Some(set) if !set.is_empty() => {
                let mut min_f = u32::MAX;
                let mut max_f = 0u32;
                let mut min_ns = u64::MAX;
                let mut max_ns = 0u64;
                for s in set {
                    if let Some(&(s_min_f, s_max_f, s_min_ns, s_max_ns)) = output_accum.get(s) {
                        if s_min_f < min_f {
                            min_f = s_min_f;
                        }
                        if s_max_f > max_f {
                            max_f = s_max_f;
                        }
                        if s_min_ns < min_ns {
                            min_ns = s_min_ns;
                        }
                        if s_max_ns > max_ns {
                            max_ns = s_max_ns;
                        }
                    }
                }
                (min_f, max_f, min_ns, max_ns)
            }
            _ => (0, 0, 0, 0),
        };
        output_accum.insert(
            *node_id,
            (
                base_min_f.saturating_add(spec.internal_output_frames),
                base_max_f.saturating_add(spec.internal_output_frames),
                base_min_ns.saturating_add(spec.internal_output_ns),
                base_max_ns.saturating_add(spec.internal_output_ns),
            ),
        );
    }

    let mut result = BTreeMap::new();
    for node_id in topo_order {
        let (in_min_f, in_max_f, in_min_ns, in_max_ns) =
            input_accum.get(&node_id).copied().unwrap_or((0, 0, 0, 0));
        let (out_min_f, out_max_f, out_min_ns, out_max_ns) =
            output_accum.get(&node_id).copied().unwrap_or((0, 0, 0, 0));
        let input_param = SpaLatencyParam {
            direction: SpaLatencyDirection::Input,
            min_quantum_milli: frames_to_milli_quantum(in_min_f, active_quantum),
            max_quantum_milli: frames_to_milli_quantum(in_max_f, active_quantum),
            min_rate_frames: in_min_f,
            max_rate_frames: in_max_f,
            min_ns: in_min_ns,
            max_ns: in_max_ns,
        };
        let output_param = SpaLatencyParam {
            direction: SpaLatencyDirection::Output,
            min_quantum_milli: frames_to_milli_quantum(out_min_f, active_quantum),
            max_quantum_milli: frames_to_milli_quantum(out_max_f, active_quantum),
            min_rate_frames: out_min_f,
            max_rate_frames: out_max_f,
            min_ns: out_min_ns,
            max_ns: out_max_ns,
        };
        result.insert(
            node_id,
            PropagatedNodeLatency {
                node_id,
                input_param,
                output_param,
                total_roundtrip_frames: in_max_f.saturating_add(out_max_f),
                total_roundtrip_ns: in_max_ns.saturating_add(out_max_ns),
            },
        );
    }
    Ok(result)
}

fn is_valid_name(raw: &str) -> bool {
    !raw.is_empty() && !raw.chars().any(char::is_whitespace)
}

pub fn build_jack_bridge_port_map(
    ports: &[PipeWirePortDescriptor],
) -> Result<BTreeMap<String, JackBridgePortMapping>, PipeWireNegotiateError> {
    let mut map = BTreeMap::new();
    let mut alias_seen = BTreeSet::new();
    for port in ports {
        if !is_valid_name(&port.client_name) {
            return Err(PipeWireNegotiateError::InvalidPortName {
                name: port.client_name.clone(),
            });
        }
        if !is_valid_name(&port.port_name) {
            return Err(PipeWireNegotiateError::InvalidPortName {
                name: port.port_name.clone(),
            });
        }
        let full_name = format!("{}:{}", port.client_name, port.port_name);
        if map.contains_key(&full_name) {
            return Err(PipeWireNegotiateError::PortMappingConflict { name: full_name });
        }
        let channel_num = port.channel_index.saturating_add(1);
        let alias = match (port.is_physical, port.kind) {
            (true, JackPortKind::AudioInput) => format!("system:capture_{channel_num}"),
            (true, JackPortKind::AudioOutput) => format!("system:playback_{channel_num}"),
            (true, JackPortKind::MidiInput) => format!("system:midi_capture_{channel_num}"),
            (true, JackPortKind::MidiOutput) => format!("system:midi_playback_{channel_num}"),
            (false, _) => full_name.clone(),
        };
        if !alias_seen.insert(alias.clone()) {
            return Err(PipeWireNegotiateError::PortMappingConflict { name: alias });
        }
        let is_monitor = port.port_name.starts_with("monitor_");
        map.insert(
            full_name.clone(),
            JackBridgePortMapping {
                pipewire_port_id: port.pipewire_port_id,
                node_id: port.node_id,
                jack_full_name: full_name,
                jack_alias: alias,
                kind: port.kind,
                is_physical: port.is_physical,
                is_monitor,
            },
        );
    }
    Ok(map)
}

pub fn evaluate_xrun_window(
    samples: &[XRunSample],
    current_quantum: u32,
    config: &XRunWindowConfig,
) -> Result<XRunRecommendation, PipeWireNegotiateError> {
    if config.window_size == 0 {
        return Err(PipeWireNegotiateError::InvalidWindowSize { size: 0 });
    }
    if !is_power_of_two_quantum(current_quantum) {
        return Err(PipeWireNegotiateError::InvalidQuantum {
            value: current_quantum,
        });
    }
    if !is_power_of_two_quantum(config.max_quantum) {
        return Err(PipeWireNegotiateError::InvalidQuantum {
            value: config.max_quantum,
        });
    }

    let start = samples.len().saturating_sub(config.window_size);
    let window = &samples[start..];

    let mut total_xruns = 0u32;
    let mut peak_load = 0u8;
    for sample in window {
        total_xruns = total_xruns.saturating_add(sample.xrun_count);
        if sample.dsp_load_percent > peak_load {
            peak_load = sample.dsp_load_percent;
        }
    }

    let (level, recommended_quantum, reason) = if total_xruns >= config.emergency_threshold {
        (
            XRunDowngradeLevel::EmergencyFallback,
            config.max_quantum,
            format!(
                "滑动窗口内累计 XRun {total_xruns} 次达到紧急阈值 {}，建议直接回退至最大量子 {}",
                config.emergency_threshold, config.max_quantum
            ),
        )
    } else if total_xruns >= config.step_up_threshold
        || (total_xruns >= config.observe_threshold && peak_load >= config.high_load_percent)
    {
        let next_quantum = current_quantum.saturating_mul(2).min(config.max_quantum);
        (
            XRunDowngradeLevel::StepUpQuantum,
            next_quantum,
            format!(
                "滑动窗口内累计 XRun {total_xruns} 次且峰值负载 {peak_load}%，建议上调量子至 {next_quantum}"
            ),
        )
    } else if total_xruns >= config.observe_threshold {
        (
            XRunDowngradeLevel::Observe,
            current_quantum,
            format!(
                "滑动窗口内累计 XRun {total_xruns} 次达到观察阈值 {}，保持当前量子 {current_quantum} 并持续监控",
                config.observe_threshold
            ),
        )
    } else {
        (
            XRunDowngradeLevel::Stable,
            current_quantum,
            format!(
                "滑动窗口内累计 XRun {total_xruns} 次低于观察阈值，维持当前量子 {current_quantum}"
            ),
        )
    };

    Ok(XRunRecommendation {
        level,
        total_xruns_in_window: total_xruns,
        peak_dsp_load_percent: peak_load,
        current_quantum,
        recommended_quantum,
        reason,
    })
}

#[cfg(test)]
mod tests;
