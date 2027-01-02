use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

fn silence_floor_db() -> f64 {
    -120.0
}

fn default_reference_freq_hz() -> f64 {
    1000.0
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BusKind {
    Input,
    Track,
    Stem,
    Submix,
    Aux,
    Matrix,
    Master,
    Folddown,
}

impl BusKind {
    pub fn rank(self) -> u8 {
        match self {
            BusKind::Input => 0,
            BusKind::Track => 1,
            BusKind::Stem => 2,
            BusKind::Submix => 3,
            BusKind::Aux => 3,
            BusKind::Matrix => 4,
            BusKind::Master => 5,
            BusKind::Folddown => 6,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            BusKind::Input => "输入母线",
            BusKind::Track => "轨道",
            BusKind::Stem => "分轨组",
            BusKind::Submix => "子混音",
            BusKind::Aux => "辅助发送",
            BusKind::Matrix => "矩阵母线",
            BusKind::Master => "主母线",
            BusKind::Folddown => "下混母线",
        }
    }

    pub fn allows_routing_to(self, destination: BusKind) -> bool {
        match (self, destination) {
            (BusKind::Master, BusKind::Input | BusKind::Track) => false,
            (BusKind::Folddown, BusKind::Input | BusKind::Track | BusKind::Stem) => false,
            (BusKind::Matrix, BusKind::Input) => false,
            (BusKind::Folddown, BusKind::Master) => false,
            (BusKind::Folddown, BusKind::Submix | BusKind::Aux | BusKind::Matrix) => false,
            _ => true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChannelFormat {
    Mono,
    Stereo,
    Lcr,
    Quad,
    Surround51,
    Surround71,
    Atmos714,
}

impl ChannelFormat {
    pub fn channel_count(self) -> usize {
        match self {
            ChannelFormat::Mono => 1,
            ChannelFormat::Stereo => 2,
            ChannelFormat::Lcr => 3,
            ChannelFormat::Quad => 4,
            ChannelFormat::Surround51 => 6,
            ChannelFormat::Surround71 => 8,
            ChannelFormat::Atmos714 => 12,
        }
    }

    pub fn supports_folddown_to(self, target: ChannelFormat) -> bool {
        self.channel_count() >= target.channel_count()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Polarity {
    Normal,
    Inverted,
}

impl Polarity {
    pub fn sign(self) -> f64 {
        match self {
            Polarity::Normal => 1.0,
            Polarity::Inverted => -1.0,
        }
    }

    pub fn toggled(self) -> Polarity {
        match self {
            Polarity::Normal => Polarity::Inverted,
            Polarity::Inverted => Polarity::Normal,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SendTapPoint {
    PreFader,
    PostFader,
    PostPan,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PhaseSafetyStatus {
    Aligned,
    InvertedMatch,
    PartialCancelWarning,
    SevereCancelRisk,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BusNodeSpec {
    pub id: String,
    pub name: String,
    pub kind: BusKind,
    pub format: ChannelFormat,
    pub fader_db: f64,
    pub muted: bool,
    pub solo: bool,
    pub max_output_db: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CrosspointSpec {
    pub source: String,
    pub destination: String,
    pub gain_db: f64,
    pub polarity: Polarity,
    pub enabled: bool,
    pub tap_point: SendTapPoint,
    pub delay_ms: f64,
    pub pan: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FolddownCoeff {
    pub source_format: ChannelFormat,
    pub target_format: ChannelFormat,
    pub lfe_included: bool,
    pub lfe_gain_db: f64,
    pub center_gain_db: f64,
    pub surround_gain_db: f64,
    pub height_gain_db: f64,
    pub normalize_rms: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MatrixRoutingGraph {
    pub name: String,
    pub nodes: BTreeMap<String, BusNodeSpec>,
    pub crosspoints: BTreeMap<(String, String), CrosspointSpec>,
    pub folddown_rules: Vec<FolddownCoeff>,
    pub max_fan_in: usize,
    pub max_fan_out: usize,
    pub max_crosspoint_gain_db: f64,
    pub min_crosspoint_gain_db: f64,
    pub max_summing_headroom_db: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PhaseBranchSample {
    pub source: String,
    pub gain_db: f64,
    pub polarity: Polarity,
    pub delay_ms: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PhaseCancellationReport {
    pub coherent_amplitude: f64,
    pub incoherent_rms: f64,
    pub cancellation_ratio_db: f64,
    pub status: PhaseSafetyStatus,
    pub inverted_branch_count: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PhaseWarning {
    pub destination: String,
    pub report: PhaseCancellationReport,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SubmixHeadroomReport {
    pub node_id: String,
    pub active_inputs: usize,
    pub worst_case_peak_db: f64,
    pub coherent_sum_db: f64,
    pub headroom_margin_db: f64,
    pub phase_status: PhaseSafetyStatus,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FolddownMatrixReport {
    pub source_format: ChannelFormat,
    pub target_format: ChannelFormat,
    pub normalization_scale: f64,
    pub center_linear: f64,
    pub surround_linear: f64,
    pub height_linear: f64,
    pub lfe_linear: f64,
    pub energy_norm: f64,
    pub predicted_peak_gain_db: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MatrixValidationSummary {
    pub node_count: usize,
    pub active_crosspoint_count: usize,
    pub topo_order: Vec<String>,
    pub max_predicted_bus_db: f64,
    pub critical_bus_id: Option<String>,
    pub phase_warnings: Vec<PhaseWarning>,
    pub folddown_reports: Vec<FolddownMatrixReport>,
    pub effective_solo_nodes: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum MatrixRoutingError {
    EmptyIdentifier {
        field: String,
    },
    DuplicateNode {
        node_id: String,
    },
    MissingNode {
        node_id: String,
    },
    SelfLoop {
        node_id: String,
    },
    InvalidGainDb {
        label: String,
        value: f64,
    },
    GainOutOfRange {
        label: String,
        value: f64,
        min: f64,
        max: f64,
    },
    InvalidPan {
        source: String,
        destination: String,
        pan: f64,
    },
    InvalidDelayMs {
        source: String,
        destination: String,
        delay_ms: f64,
    },
    InvalidFolddownRule {
        reason: String,
    },
    DirectFeedbackCycle {
        cycle: Vec<String>,
    },
    FanInExceeded {
        node_id: String,
        count: usize,
        limit: usize,
    },
    FanOutExceeded {
        node_id: String,
        count: usize,
        limit: usize,
    },
    InvalidDirection {
        source: String,
        source_kind: BusKind,
        destination: String,
        destination_kind: BusKind,
    },
    HeadroomOverflow {
        node_id: String,
        predicted_peak_db: f64,
        limit_db: f64,
    },
    MissingTerminalMaster,
    InvalidGraphConstraint {
        reason: String,
    },
}

impl fmt::Display for MatrixRoutingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            MatrixRoutingError::EmptyIdentifier { field } => {
                write!(f, "标识符字段不能为空：{}", field)
            }
            MatrixRoutingError::DuplicateNode { node_id } => {
                write!(f, "检测到重复母线节点：{}", node_id)
            }
            MatrixRoutingError::MissingNode { node_id } => {
                write!(f, "未找到引用的母线节点：{}", node_id)
            }
            MatrixRoutingError::SelfLoop { node_id } => {
                write!(f, "禁止母线自环反馈路由：{}", node_id)
            }
            MatrixRoutingError::InvalidGainDb { label, value } => {
                write!(f, "增益数值非法（{}）：{}", label, value)
            }
            MatrixRoutingError::GainOutOfRange {
                label,
                value,
                min,
                max,
            } => {
                write!(
                    f,
                    "增益超出允许范围（{}）：{:.2} dB（要求 {:.2}..={:.2} dB）",
                    label, value, min, max
                )
            }
            MatrixRoutingError::InvalidPan {
                source,
                destination,
                pan,
            } => {
                write!(
                    f,
                    "矩阵交点声像非法（{} -> {}）：{}（要求 -1.0..=1.0）",
                    source, destination, pan
                )
            }
            MatrixRoutingError::InvalidDelayMs {
                source,
                destination,
                delay_ms,
            } => {
                write!(
                    f,
                    "矩阵交点延迟时间非法（{} -> {}）：{} ms（要求 0.0..=500.0 ms）",
                    source, destination, delay_ms
                )
            }
            MatrixRoutingError::InvalidFolddownRule { reason } => {
                write!(f, "下混规则校验失败：{}", reason)
            }
            MatrixRoutingError::DirectFeedbackCycle { cycle } => {
                write!(f, "检测到非法反馈环路：{}", cycle.join(" -> "))
            }
            MatrixRoutingError::FanInExceeded {
                node_id,
                count,
                limit,
            } => {
                write!(
                    f,
                    "母线节点入度超出上限（{}）：{} 条（上限 {} 条）",
                    node_id, count, limit
                )
            }
            MatrixRoutingError::FanOutExceeded {
                node_id,
                count,
                limit,
            } => {
                write!(
                    f,
                    "母线节点出度超出上限（{}）：{} 条（上限 {} 条）",
                    node_id, count, limit
                )
            }
            MatrixRoutingError::InvalidDirection {
                source,
                source_kind,
                destination,
                destination_kind,
            } => {
                write!(
                    f,
                    "不允许的母线路由方向：{}（{}） -> {}（{}）",
                    source,
                    source_kind.label_zh(),
                    destination,
                    destination_kind.label_zh()
                )
            }
            MatrixRoutingError::HeadroomOverflow {
                node_id,
                predicted_peak_db,
                limit_db,
            } => {
                write!(
                    f,
                    "母线节点峰值余量溢出（{}）：预测 {:.2} dB 超过上限 {:.2} dB",
                    node_id, predicted_peak_db, limit_db
                )
            }
            MatrixRoutingError::MissingTerminalMaster => {
                write!(f, "矩阵路由图缺少至少一个主母线节点")
            }
            MatrixRoutingError::InvalidGraphConstraint { reason } => {
                write!(f, "矩阵路由图约束非法：{}", reason)
            }
        }
    }
}

impl std::error::Error for MatrixRoutingError {}

impl MatrixRoutingGraph {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            nodes: BTreeMap::new(),
            crosspoints: BTreeMap::new(),
            folddown_rules: Vec::new(),
            max_fan_in: 32,
            max_fan_out: 32,
            max_crosspoint_gain_db: 12.0,
            min_crosspoint_gain_db: -120.0,
            max_summing_headroom_db: 18.0,
        }
    }

    pub fn add_node(&mut self, node: BusNodeSpec) -> Result<(), MatrixRoutingError> {
        if node.id.trim().is_empty() {
            return Err(MatrixRoutingError::EmptyIdentifier {
                field: String::from("node.id"),
            });
        }
        if node.name.trim().is_empty() {
            return Err(MatrixRoutingError::EmptyIdentifier {
                field: String::from("node.name"),
            });
        }
        if self.nodes.contains_key(&node.id) {
            return Err(MatrixRoutingError::DuplicateNode { node_id: node.id });
        }
        validate_gain_db("node.fader_db", node.fader_db, silence_floor_db(), 24.0)?;
        validate_gain_db("node.max_output_db", node.max_output_db, -24.0, 36.0)?;
        self.nodes.insert(node.id.clone(), node);
        Ok(())
    }

    pub fn set_crosspoint(&mut self, cp: CrosspointSpec) -> Result<(), MatrixRoutingError> {
        if cp.source.trim().is_empty() {
            return Err(MatrixRoutingError::EmptyIdentifier {
                field: String::from("crosspoint.source"),
            });
        }
        if cp.destination.trim().is_empty() {
            return Err(MatrixRoutingError::EmptyIdentifier {
                field: String::from("crosspoint.destination"),
            });
        }
        if cp.source == cp.destination {
            return Err(MatrixRoutingError::SelfLoop { node_id: cp.source });
        }
        if !self.nodes.contains_key(&cp.source) {
            return Err(MatrixRoutingError::MissingNode { node_id: cp.source });
        }
        if !self.nodes.contains_key(&cp.destination) {
            return Err(MatrixRoutingError::MissingNode {
                node_id: cp.destination,
            });
        }
        validate_gain_db(
            "crosspoint.gain_db",
            cp.gain_db,
            self.min_crosspoint_gain_db,
            self.max_crosspoint_gain_db,
        )?;
        if !cp.pan.is_finite() || cp.pan < -1.0 || cp.pan > 1.0 {
            return Err(MatrixRoutingError::InvalidPan {
                source: cp.source,
                destination: cp.destination,
                pan: cp.pan,
            });
        }
        if !cp.delay_ms.is_finite() || cp.delay_ms < 0.0 || cp.delay_ms > 500.0 {
            return Err(MatrixRoutingError::InvalidDelayMs {
                source: cp.source,
                destination: cp.destination,
                delay_ms: cp.delay_ms,
            });
        }
        let key = (cp.source.clone(), cp.destination.clone());
        self.crosspoints.insert(key, cp);
        Ok(())
    }

    pub fn add_folddown_rule(&mut self, rule: FolddownCoeff) -> Result<(), MatrixRoutingError> {
        let _ = compute_folddown_matrix(&rule)?;
        self.folddown_rules.push(rule);
        Ok(())
    }
}

pub fn validate_gain_db(
    label: &str,
    value: f64,
    min: f64,
    max: f64,
) -> Result<(), MatrixRoutingError> {
    if !value.is_finite() {
        return Err(MatrixRoutingError::InvalidGainDb {
            label: label.to_string(),
            value,
        });
    }
    if value < min || value > max {
        return Err(MatrixRoutingError::GainOutOfRange {
            label: label.to_string(),
            value,
            min,
            max,
        });
    }
    Ok(())
}

pub fn db_to_linear(db: f64) -> Result<f64, MatrixRoutingError> {
    if !db.is_finite() {
        return Err(MatrixRoutingError::InvalidGainDb {
            label: String::from("db_to_linear"),
            value: db,
        });
    }
    if db <= silence_floor_db() {
        return Ok(0.0);
    }
    Ok(10.0_f64.powf(db / 20.0))
}

pub fn linear_to_db(linear: f64) -> f64 {
    let abs = linear.abs();
    if !abs.is_finite() || abs <= 1e-6 {
        return silence_floor_db();
    }
    20.0 * abs.log10()
}

pub fn crosspoint_linear_signed(cp: &CrosspointSpec) -> Result<f64, MatrixRoutingError> {
    if !cp.enabled {
        return Ok(0.0);
    }
    let linear = db_to_linear(cp.gain_db)?;
    Ok(linear * cp.polarity.sign())
}

pub fn evaluate_phase_cancellation(
    branches: &[PhaseBranchSample],
    reference_freq_hz: f64,
) -> Result<PhaseCancellationReport, MatrixRoutingError> {
    if !reference_freq_hz.is_finite() || reference_freq_hz <= 0.0 {
        return Err(MatrixRoutingError::InvalidGraphConstraint {
            reason: String::from("相位参考频率必须为正有限实数"),
        });
    }
    let mut sum_re = 0.0;
    let mut sum_im = 0.0;
    let mut energy = 0.0;
    let mut inverted_branch_count = 0usize;

    for branch in branches {
        let amp = db_to_linear(branch.gain_db)?;
        if amp == 0.0 {
            continue;
        }
        if !branch.delay_ms.is_finite() || branch.delay_ms < 0.0 {
            return Err(MatrixRoutingError::InvalidDelayMs {
                source: branch.source.clone(),
                destination: String::from("phase_eval"),
                delay_ms: branch.delay_ms,
            });
        }
        if branch.polarity == Polarity::Inverted {
            inverted_branch_count += 1;
        }
        let signed_amp = amp * branch.polarity.sign();
        let phase_rad = 2.0 * std::f64::consts::PI * reference_freq_hz * (branch.delay_ms / 1000.0);
        sum_re += signed_amp * phase_rad.cos();
        sum_im += signed_amp * phase_rad.sin();
        energy += amp * amp;
    }

    let coherent_amplitude = (sum_re * sum_re + sum_im * sum_im).sqrt();
    let incoherent_rms = energy.sqrt();
    let cancellation_ratio_db = if incoherent_rms <= 1e-9 {
        0.0
    } else if coherent_amplitude <= 1e-9 {
        silence_floor_db()
    } else {
        20.0 * (coherent_amplitude / incoherent_rms).log10()
    };

    let active_non_zero = branches
        .iter()
        .filter(|b| b.gain_db > silence_floor_db())
        .count();

    let status = if active_non_zero <= 1 {
        PhaseSafetyStatus::Aligned
    } else if cancellation_ratio_db <= -12.0 {
        PhaseSafetyStatus::SevereCancelRisk
    } else if cancellation_ratio_db <= -3.0 {
        PhaseSafetyStatus::PartialCancelWarning
    } else if inverted_branch_count == active_non_zero {
        PhaseSafetyStatus::InvertedMatch
    } else {
        PhaseSafetyStatus::Aligned
    };

    Ok(PhaseCancellationReport {
        coherent_amplitude,
        incoherent_rms,
        cancellation_ratio_db,
        status,
        inverted_branch_count,
    })
}

pub fn detect_feedback_cycles(graph: &MatrixRoutingGraph) -> Vec<Vec<String>> {
    let mut adjacency: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for id in graph.nodes.keys() {
        adjacency.insert(id.clone(), Vec::new());
    }
    for ((src, dst), cp) in &graph.crosspoints {
        if cp.enabled
            && let Some(list) = adjacency.get_mut(src)
        {
            list.push(dst.clone());
        }
    }
    for list in adjacency.values_mut() {
        list.sort();
    }

    let mut visited: BTreeSet<String> = BTreeSet::new();
    let mut on_stack: BTreeSet<String> = BTreeSet::new();
    let mut stack: Vec<String> = Vec::new();
    let mut cycles: Vec<Vec<String>> = Vec::new();
    let mut seen_signatures: BTreeSet<String> = BTreeSet::new();

    for node in graph.nodes.keys() {
        if !visited.contains(node) {
            dfs_cycles(
                node,
                &adjacency,
                &mut visited,
                &mut on_stack,
                &mut stack,
                &mut cycles,
                &mut seen_signatures,
            );
        }
    }

    cycles
}

fn dfs_cycles(
    current: &str,
    adjacency: &BTreeMap<String, Vec<String>>,
    visited: &mut BTreeSet<String>,
    on_stack: &mut BTreeSet<String>,
    stack: &mut Vec<String>,
    cycles: &mut Vec<Vec<String>>,
    seen_signatures: &mut BTreeSet<String>,
) {
    visited.insert(current.to_string());
    on_stack.insert(current.to_string());
    stack.push(current.to_string());

    if let Some(neighbors) = adjacency.get(current) {
        for next in neighbors {
            if on_stack.contains(next) {
                if let Some(pos) = stack.iter().position(|n| n == next) {
                    let mut cycle = stack[pos..].to_vec();
                    cycle.push(next.clone());
                    let sig = canonical_cycle_signature(&cycle);
                    if seen_signatures.insert(sig) {
                        cycles.push(cycle);
                    }
                }
            } else if !visited.contains(next) {
                dfs_cycles(
                    next,
                    adjacency,
                    visited,
                    on_stack,
                    stack,
                    cycles,
                    seen_signatures,
                );
            }
        }
    }

    stack.pop();
    on_stack.remove(current);
}

fn canonical_cycle_signature(cycle_with_close: &[String]) -> String {
    if cycle_with_close.len() <= 1 {
        return String::new();
    }
    let body = &cycle_with_close[..cycle_with_close.len() - 1];
    let mut best = body.join("->");
    for shift in 1..body.len() {
        let mut rotated: Vec<&str> = Vec::with_capacity(body.len());
        for idx in 0..body.len() {
            rotated.push(body[(idx + shift) % body.len()].as_str());
        }
        let candidate = rotated.join("->");
        if candidate < best {
            best = candidate;
        }
    }
    best
}

pub fn topological_order(graph: &MatrixRoutingGraph) -> Result<Vec<String>, MatrixRoutingError> {
    let cycles = detect_feedback_cycles(graph);
    if let Some(first_cycle) = cycles.into_iter().next() {
        return Err(MatrixRoutingError::DirectFeedbackCycle { cycle: first_cycle });
    }

    let mut in_degree: BTreeMap<String, usize> = BTreeMap::new();
    let mut adjacency: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for id in graph.nodes.keys() {
        in_degree.insert(id.clone(), 0);
        adjacency.insert(id.clone(), Vec::new());
    }

    for ((src, dst), cp) in &graph.crosspoints {
        if !cp.enabled {
            continue;
        }
        if let Some(list) = adjacency.get_mut(src) {
            list.push(dst.clone());
        }
        if let Some(deg) = in_degree.get_mut(dst) {
            *deg += 1;
        }
    }

    let mut ready: BTreeSet<String> = in_degree
        .iter()
        .filter(|(_, deg)| **deg == 0)
        .map(|(id, _)| id.clone())
        .collect();
    let mut order: Vec<String> = Vec::with_capacity(graph.nodes.len());

    while let Some(node) = ready.pop_first() {
        order.push(node.clone());
        if let Some(neighbors) = adjacency.get(&node) {
            for next in neighbors {
                if let Some(deg) = in_degree.get_mut(next) {
                    *deg = deg.saturating_sub(1);
                    if *deg == 0 {
                        ready.insert(next.clone());
                    }
                }
            }
        }
    }

    if order.len() != graph.nodes.len() {
        return Err(MatrixRoutingError::InvalidGraphConstraint {
            reason: String::from("拓扑排序未覆盖全部节点"),
        });
    }

    Ok(order)
}

pub fn compute_folddown_matrix(
    rule: &FolddownCoeff,
) -> Result<FolddownMatrixReport, MatrixRoutingError> {
    if !rule.source_format.supports_folddown_to(rule.target_format) {
        return Err(MatrixRoutingError::InvalidFolddownRule {
            reason: String::from("目标声道数不得高于源声道数"),
        });
    }
    validate_gain_db("folddown.center_gain_db", rule.center_gain_db, -24.0, 6.0)?;
    validate_gain_db(
        "folddown.surround_gain_db",
        rule.surround_gain_db,
        -36.0,
        6.0,
    )?;
    validate_gain_db("folddown.height_gain_db", rule.height_gain_db, -36.0, 6.0)?;
    validate_gain_db(
        "folddown.lfe_gain_db",
        rule.lfe_gain_db,
        silence_floor_db(),
        6.0,
    )?;

    let center_linear = db_to_linear(rule.center_gain_db)?;
    let surround_linear = db_to_linear(rule.surround_gain_db)?;
    let height_linear = db_to_linear(rule.height_gain_db)?;
    let lfe_linear = if rule.lfe_included {
        db_to_linear(rule.lfe_gain_db)?
    } else {
        0.0
    };

    let has_center = rule.source_format.channel_count() >= 3;
    let has_surround = rule.source_format.channel_count() >= 4;
    let has_height = matches!(rule.source_format, ChannelFormat::Atmos714);

    let mut worst_peak_linear = 1.0;
    let mut energy_sq = 1.0;

    if has_center {
        worst_peak_linear += center_linear;
        energy_sq += center_linear * center_linear;
    }
    if has_surround {
        worst_peak_linear += surround_linear;
        energy_sq += surround_linear * surround_linear;
    }
    if has_height {
        worst_peak_linear += height_linear;
        energy_sq += height_linear * height_linear;
    }
    if rule.lfe_included && rule.source_format.channel_count() >= 6 {
        worst_peak_linear += lfe_linear;
        energy_sq += lfe_linear * lfe_linear;
    }

    let energy_norm = energy_sq.sqrt();
    let normalization_scale = if rule.normalize_rms && energy_norm > 0.0 {
        1.0 / energy_norm
    } else {
        1.0
    };
    let predicted_peak_gain_db = linear_to_db(worst_peak_linear * normalization_scale);

    Ok(FolddownMatrixReport {
        source_format: rule.source_format,
        target_format: rule.target_format,
        normalization_scale,
        center_linear,
        surround_linear,
        height_linear,
        lfe_linear,
        energy_norm,
        predicted_peak_gain_db,
    })
}

pub fn compute_submix_headroom(
    graph: &MatrixRoutingGraph,
    order: &[String],
) -> Result<BTreeMap<String, SubmixHeadroomReport>, MatrixRoutingError> {
    let mut incoming: BTreeMap<String, Vec<&CrosspointSpec>> = BTreeMap::new();
    for id in graph.nodes.keys() {
        incoming.insert(id.clone(), Vec::new());
    }
    for cp in graph.crosspoints.values() {
        if cp.enabled
            && let Some(list) = incoming.get_mut(&cp.destination)
        {
            list.push(cp);
        }
    }

    let mut bus_peak_linear: BTreeMap<String, f64> = BTreeMap::new();
    let mut reports: BTreeMap<String, SubmixHeadroomReport> = BTreeMap::new();

    for node_id in order {
        let Some(node) = graph.nodes.get(node_id) else {
            return Err(MatrixRoutingError::MissingNode {
                node_id: node_id.clone(),
            });
        };
        let fader_linear = if node.muted {
            0.0
        } else {
            db_to_linear(node.fader_db)?
        };
        let edges = incoming.get(node_id).map(Vec::as_slice).unwrap_or(&[]);

        let (peak_linear, coherent_linear, phase_status, active_inputs) = if edges.is_empty() {
            let self_peak = if node.muted { 0.0 } else { fader_linear };
            (self_peak, self_peak, PhaseSafetyStatus::Aligned, 0)
        } else {
            let mut worst_sum = 0.0;
            let mut branches: Vec<PhaseBranchSample> = Vec::with_capacity(edges.len());
            let mut active = 0usize;

            for cp in edges {
                let Some(src_node) = graph.nodes.get(&cp.source) else {
                    return Err(MatrixRoutingError::MissingNode {
                        node_id: cp.source.clone(),
                    });
                };
                let src_base = match cp.tap_point {
                    SendTapPoint::PreFader => {
                        if src_node.muted {
                            0.0
                        } else {
                            1.0
                        }
                    }
                    SendTapPoint::PostFader | SendTapPoint::PostPan => {
                        bus_peak_linear.get(&cp.source).copied().unwrap_or(0.0)
                    }
                };
                let cp_mag = db_to_linear(cp.gain_db)?;
                let contrib = src_base * cp_mag;
                if contrib > 0.0 {
                    active += 1;
                }
                worst_sum += contrib;
                branches.push(PhaseBranchSample {
                    source: cp.source.clone(),
                    gain_db: linear_to_db(contrib),
                    polarity: cp.polarity,
                    delay_ms: cp.delay_ms,
                });
            }

            let eval = evaluate_phase_cancellation(&branches, default_reference_freq_hz())?;
            (
                worst_sum * fader_linear,
                eval.coherent_amplitude * fader_linear,
                eval.status,
                active,
            )
        };

        bus_peak_linear.insert(node_id.clone(), peak_linear);
        let worst_case_peak_db = linear_to_db(peak_linear);
        let coherent_sum_db = linear_to_db(coherent_linear);
        let headroom_margin_db = node.max_output_db - worst_case_peak_db;

        reports.insert(
            node_id.clone(),
            SubmixHeadroomReport {
                node_id: node_id.clone(),
                active_inputs,
                worst_case_peak_db,
                coherent_sum_db,
                headroom_margin_db,
                phase_status,
            },
        );
    }

    Ok(reports)
}

pub fn effective_solo_set(graph: &MatrixRoutingGraph) -> BTreeSet<String> {
    let mut solo_seeds: BTreeSet<String> = graph
        .nodes
        .iter()
        .filter(|(_, node)| node.solo)
        .map(|(id, _)| id.clone())
        .collect();

    if solo_seeds.is_empty() {
        return graph
            .nodes
            .iter()
            .filter(|(_, node)| !node.muted)
            .map(|(id, _)| id.clone())
            .collect();
    }

    let mut queue: Vec<String> = solo_seeds.iter().cloned().collect();
    while let Some(curr) = queue.pop() {
        for ((src, dst), cp) in &graph.crosspoints {
            if cp.enabled && src == &curr && solo_seeds.insert(dst.clone()) {
                queue.push(dst.clone());
            }
        }
    }

    solo_seeds
}

pub fn validate_matrix_graph(
    graph: &MatrixRoutingGraph,
) -> Result<MatrixValidationSummary, MatrixRoutingError> {
    if graph.name.trim().is_empty() {
        return Err(MatrixRoutingError::EmptyIdentifier {
            field: String::from("graph.name"),
        });
    }
    if graph.max_fan_in == 0 || graph.max_fan_out == 0 {
        return Err(MatrixRoutingError::InvalidGraphConstraint {
            reason: String::from("入度与出度上限必须大于 0"),
        });
    }
    if !graph.min_crosspoint_gain_db.is_finite()
        || !graph.max_crosspoint_gain_db.is_finite()
        || graph.min_crosspoint_gain_db >= graph.max_crosspoint_gain_db
    {
        return Err(MatrixRoutingError::InvalidGraphConstraint {
            reason: String::from("交点增益范围上下界非法"),
        });
    }
    if !graph.max_summing_headroom_db.is_finite() || graph.max_summing_headroom_db <= 0.0 {
        return Err(MatrixRoutingError::InvalidGraphConstraint {
            reason: String::from("求和余量上限必须为正有限实数"),
        });
    }

    let has_master = graph
        .nodes
        .values()
        .any(|node| matches!(node.kind, BusKind::Master));
    if !has_master {
        return Err(MatrixRoutingError::MissingTerminalMaster);
    }

    let mut fan_in: BTreeMap<String, usize> = BTreeMap::new();
    let mut fan_out: BTreeMap<String, usize> = BTreeMap::new();
    let mut active_crosspoint_count = 0usize;

    for ((src_key, dst_key), cp) in &graph.crosspoints {
        if src_key != &cp.source || dst_key != &cp.destination {
            return Err(MatrixRoutingError::InvalidGraphConstraint {
                reason: String::from("交点映射键与端点标识不一致"),
            });
        }
        if cp.source == cp.destination {
            return Err(MatrixRoutingError::SelfLoop {
                node_id: cp.source.clone(),
            });
        }
        let Some(src_node) = graph.nodes.get(&cp.source) else {
            return Err(MatrixRoutingError::MissingNode {
                node_id: cp.source.clone(),
            });
        };
        let Some(dst_node) = graph.nodes.get(&cp.destination) else {
            return Err(MatrixRoutingError::MissingNode {
                node_id: cp.destination.clone(),
            });
        };
        validate_gain_db(
            "crosspoint.gain_db",
            cp.gain_db,
            graph.min_crosspoint_gain_db,
            graph.max_crosspoint_gain_db,
        )?;
        if !cp.pan.is_finite() || cp.pan < -1.0 || cp.pan > 1.0 {
            return Err(MatrixRoutingError::InvalidPan {
                source: cp.source.clone(),
                destination: cp.destination.clone(),
                pan: cp.pan,
            });
        }
        if !cp.delay_ms.is_finite() || cp.delay_ms < 0.0 || cp.delay_ms > 500.0 {
            return Err(MatrixRoutingError::InvalidDelayMs {
                source: cp.source.clone(),
                destination: cp.destination.clone(),
                delay_ms: cp.delay_ms,
            });
        }
        if !cp.enabled {
            continue;
        }
        if !src_node.kind.allows_routing_to(dst_node.kind) {
            return Err(MatrixRoutingError::InvalidDirection {
                source: cp.source.clone(),
                source_kind: src_node.kind,
                destination: cp.destination.clone(),
                destination_kind: dst_node.kind,
            });
        }

        active_crosspoint_count += 1;
        *fan_out.entry(cp.source.clone()).or_insert(0) += 1;
        *fan_in.entry(cp.destination.clone()).or_insert(0) += 1;
    }

    for (node_id, count) in fan_in {
        if count > graph.max_fan_in {
            return Err(MatrixRoutingError::FanInExceeded {
                node_id,
                count,
                limit: graph.max_fan_in,
            });
        }
    }
    for (node_id, count) in fan_out {
        if count > graph.max_fan_out {
            return Err(MatrixRoutingError::FanOutExceeded {
                node_id,
                count,
                limit: graph.max_fan_out,
            });
        }
    }

    let topo_order = topological_order(graph)?;
    let headroom_map = compute_submix_headroom(graph, &topo_order)?;

    let mut max_predicted_bus_db = silence_floor_db();
    let mut critical_bus_id: Option<String> = None;
    let mut phase_warnings: Vec<PhaseWarning> = Vec::new();

    for (node_id, report) in &headroom_map {
        let Some(node) = graph.nodes.get(node_id) else {
            return Err(MatrixRoutingError::MissingNode {
                node_id: node_id.clone(),
            });
        };
        let limit_db = node.max_output_db.min(graph.max_summing_headroom_db);
        if report.worst_case_peak_db > limit_db {
            return Err(MatrixRoutingError::HeadroomOverflow {
                node_id: node_id.clone(),
                predicted_peak_db: report.worst_case_peak_db,
                limit_db,
            });
        }
        if report.worst_case_peak_db >= max_predicted_bus_db {
            max_predicted_bus_db = report.worst_case_peak_db;
            critical_bus_id = Some(node_id.clone());
        }
        if matches!(
            report.phase_status,
            PhaseSafetyStatus::PartialCancelWarning | PhaseSafetyStatus::SevereCancelRisk
        ) {
            let branches: Vec<PhaseBranchSample> = graph
                .crosspoints
                .values()
                .filter(|cp| cp.enabled && &cp.destination == node_id)
                .map(|cp| PhaseBranchSample {
                    source: cp.source.clone(),
                    gain_db: cp.gain_db,
                    polarity: cp.polarity,
                    delay_ms: cp.delay_ms,
                })
                .collect();
            let detail = evaluate_phase_cancellation(&branches, default_reference_freq_hz())?;
            let message = format!(
                "母线节点 {} 存在相位抵消风险（比值 {:.2} dB）",
                node_id, detail.cancellation_ratio_db
            );
            phase_warnings.push(PhaseWarning {
                destination: node_id.clone(),
                report: detail,
                message,
            });
        }
    }

    let mut folddown_reports: Vec<FolddownMatrixReport> =
        Vec::with_capacity(graph.folddown_rules.len());
    for rule in &graph.folddown_rules {
        folddown_reports.push(compute_folddown_matrix(rule)?);
    }

    let effective_solo_nodes = effective_solo_set(graph);

    Ok(MatrixValidationSummary {
        node_count: graph.nodes.len(),
        active_crosspoint_count,
        topo_order,
        max_predicted_bus_db,
        critical_bus_id,
        phase_warnings,
        folddown_reports,
        effective_solo_nodes,
    })
}

#[cfg(test)]
mod tests;
