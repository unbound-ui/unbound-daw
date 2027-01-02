use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChainNodeKind {
    TrackSource,
    InsertPlugin,
    SendBranch,
    ReturnBus,
    GroupBus,
    MasterBus,
    HardwareInsert,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DeclickStrategy {
    Immediate,
    ZeroCrossingWait,
    LinearCrossfade,
    EqualPowerCrossfade,
    SilenceRampMute,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TopologyChangeKind {
    NodeAdded,
    NodeRemoved,
    LatencyChanged,
    BypassToggled,
    EdgeAdded,
    EdgeRemoved,
    SampleRateChanged,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LatencyNode {
    pub id: String,
    pub label: String,
    pub kind: ChainNodeKind,
    pub reported_samples: u64,
    pub bypassed: bool,
    pub min_step_samples: u64,
    pub max_reported_samples: u64,
    pub supports_zero_crossing: bool,
}

impl LatencyNode {
    pub fn effective_samples(&self) -> u64 {
        if self.bypassed {
            0
        } else {
            self.reported_samples
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ChainEdge {
    pub from_id: String,
    pub to_id: String,
    pub sidechain: bool,
    pub send_gain_db_milli: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PdcChainSnapshot {
    pub revision: u64,
    pub sample_rate_hz: u32,
    pub max_project_pdc_samples: u64,
    pub click_free_delta_threshold_samples: u64,
    pub nodes: BTreeMap<String, LatencyNode>,
    pub edges: BTreeSet<ChainEdge>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AntiPopBudget {
    pub sample_rate_hz: u32,
    pub micro_fade_samples: u64,
    pub standard_fade_samples: u64,
    pub max_fade_samples: u64,
    pub transport_stop_delta_samples: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NodeLatencyDiff {
    pub node_id: String,
    pub before_samples: u64,
    pub after_samples: u64,
    pub delta_samples: i64,
    pub before_bypassed: bool,
    pub after_bypassed: bool,
    pub change_kind: TopologyChangeKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BranchCompensation {
    pub node_id: String,
    pub path_latency_samples: u64,
    pub compensation_samples: u64,
    pub aligned_total_samples: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeclickPlan {
    pub strategy: DeclickStrategy,
    pub fade_samples: u64,
    pub hold_mute_samples: u64,
    pub requires_transport_stop: bool,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PdcDiffEvent {
    pub sequence: u64,
    pub change_kind: TopologyChangeKind,
    pub subject_id: String,
    pub delta_samples: i64,
    pub summary: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PdcChainDiffReport {
    pub from_revision: u64,
    pub to_revision: u64,
    pub sample_rate_changed: bool,
    pub before_critical_samples: u64,
    pub after_critical_samples: u64,
    pub critical_delta_samples: i64,
    pub before_compensation: BTreeMap<String, BranchCompensation>,
    pub after_compensation: BTreeMap<String, BranchCompensation>,
    pub node_diffs: Vec<NodeLatencyDiff>,
    pub added_edges: Vec<ChainEdge>,
    pub removed_edges: Vec<ChainEdge>,
    pub max_single_jump_samples: u64,
    pub events: Vec<PdcDiffEvent>,
    pub declick_plan: DeclickPlan,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PdcSpecError {
    EmptyNodeId,
    EmptyNodeLabel {
        node_id: String,
    },
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    NodeIdMismatch {
        map_key: String,
        node_id: String,
    },
    SelfLoopEdge {
        node_id: String,
    },
    DanglingEdgeSource {
        from_id: String,
        to_id: String,
    },
    DanglingEdgeTarget {
        from_id: String,
        to_id: String,
    },
    CycleDetected {
        remaining_nodes: usize,
    },
    ReportedLatencyOverflow {
        total_samples: u64,
        limit_samples: u64,
    },
    InvalidLatencyBounds {
        node_id: String,
        reported_samples: u64,
        max_reported_samples: u64,
    },
    RevisionRegression {
        current_revision: u64,
        next_revision: u64,
    },
    ThresholdZero,
    InvalidCrossfadeBudget,
    BudgetSampleRateMismatch {
        budget_hz: u32,
        snapshot_hz: u32,
    },
    CompensationMismatch {
        node_id: String,
        aligned_samples: u64,
        critical_samples: u64,
    },
}

impl fmt::Display for PdcSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyNodeId => write!(f, "节点标识不能为空"),
            Self::EmptyNodeLabel { node_id } => {
                write!(f, "节点 {node_id} 的显示名称不能为空")
            }
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(f, "无效的采样率：{sample_rate_hz} Hz")
            }
            Self::NodeIdMismatch { map_key, node_id } => {
                write!(f, "节点键名 {map_key} 与内部标识 {node_id} 不一致")
            }
            Self::SelfLoopEdge { node_id } => {
                write!(f, "检测到节点 {node_id} 存在自环连接")
            }
            Self::DanglingEdgeSource { from_id, to_id } => {
                write!(f, "连接 {from_id} -> {to_id} 的源节点不存在")
            }
            Self::DanglingEdgeTarget { from_id, to_id } => {
                write!(f, "连接 {from_id} -> {to_id} 的目标节点不存在")
            }
            Self::CycleDetected { remaining_nodes } => {
                write!(f, "延迟上报链拓扑存在环路，受影响节点数：{remaining_nodes}")
            }
            Self::ReportedLatencyOverflow {
                total_samples,
                limit_samples,
            } => write!(
                f,
                "关键路径总延迟 {total_samples} 采样点超出工程上限 {limit_samples}"
            ),
            Self::InvalidLatencyBounds {
                node_id,
                reported_samples,
                max_reported_samples,
            } => write!(
                f,
                "节点 {node_id} 上报延迟 {reported_samples} 超过自身上限 {max_reported_samples}"
            ),
            Self::RevisionRegression {
                current_revision,
                next_revision,
            } => write!(
                f,
                "拓扑快照版本号回退：当前 {current_revision}，新版本 {next_revision}"
            ),
            Self::ThresholdZero => write!(f, "防爆音跳变阈值必须大于零"),
            Self::InvalidCrossfadeBudget => {
                write!(f, "防爆音淡变预算参数顺序非法或为零")
            }
            Self::BudgetSampleRateMismatch {
                budget_hz,
                snapshot_hz,
            } => write!(
                f,
                "防爆音预算采样率 {budget_hz} Hz 与快照采样率 {snapshot_hz} Hz 不一致"
            ),
            Self::CompensationMismatch {
                node_id,
                aligned_samples,
                critical_samples,
            } => write!(
                f,
                "节点 {node_id} 补偿后总延迟 {aligned_samples} 与关键路径 {critical_samples} 未对齐"
            ),
        }
    }
}

impl Error for PdcSpecError {}

pub fn ms_to_samples(sample_rate_hz: u32, millis: u64) -> Result<u64, PdcSpecError> {
    if sample_rate_hz == 0 {
        return Err(PdcSpecError::InvalidSampleRate { sample_rate_hz });
    }
    let numerator = u128::from(sample_rate_hz)
        .checked_mul(u128::from(millis))
        .ok_or(PdcSpecError::ReportedLatencyOverflow {
            total_samples: u64::MAX,
            limit_samples: u64::MAX,
        })?;
    let samples = numerator / 1000;
    u64::try_from(samples).map_err(|_| PdcSpecError::ReportedLatencyOverflow {
        total_samples: u64::MAX,
        limit_samples: u64::MAX,
    })
}

pub fn samples_to_micros(sample_rate_hz: u32, samples: u64) -> Result<u64, PdcSpecError> {
    if sample_rate_hz == 0 {
        return Err(PdcSpecError::InvalidSampleRate { sample_rate_hz });
    }
    let numerator = u128::from(samples).checked_mul(1_000_000).ok_or(
        PdcSpecError::ReportedLatencyOverflow {
            total_samples: u64::MAX,
            limit_samples: u64::MAX,
        },
    )?;
    let micros = numerator / u128::from(sample_rate_hz);
    u64::try_from(micros).map_err(|_| PdcSpecError::ReportedLatencyOverflow {
        total_samples: u64::MAX,
        limit_samples: u64::MAX,
    })
}

pub fn validate_budget(budget: &AntiPopBudget) -> Result<(), PdcSpecError> {
    if budget.sample_rate_hz == 0 {
        return Err(PdcSpecError::InvalidSampleRate {
            sample_rate_hz: budget.sample_rate_hz,
        });
    }
    if budget.micro_fade_samples == 0
        || budget.standard_fade_samples < budget.micro_fade_samples
        || budget.max_fade_samples < budget.standard_fade_samples
        || budget.transport_stop_delta_samples == 0
    {
        return Err(PdcSpecError::InvalidCrossfadeBudget);
    }
    Ok(())
}

pub fn validate_snapshot(snapshot: &PdcChainSnapshot) -> Result<Vec<String>, PdcSpecError> {
    if snapshot.sample_rate_hz == 0 {
        return Err(PdcSpecError::InvalidSampleRate {
            sample_rate_hz: snapshot.sample_rate_hz,
        });
    }
    if snapshot.click_free_delta_threshold_samples == 0 {
        return Err(PdcSpecError::ThresholdZero);
    }
    for (key, node) in &snapshot.nodes {
        if key.trim().is_empty() || node.id.trim().is_empty() {
            return Err(PdcSpecError::EmptyNodeId);
        }
        if key != &node.id {
            return Err(PdcSpecError::NodeIdMismatch {
                map_key: key.clone(),
                node_id: node.id.clone(),
            });
        }
        if node.label.trim().is_empty() {
            return Err(PdcSpecError::EmptyNodeLabel {
                node_id: node.id.clone(),
            });
        }
        if node.reported_samples > node.max_reported_samples {
            return Err(PdcSpecError::InvalidLatencyBounds {
                node_id: node.id.clone(),
                reported_samples: node.reported_samples,
                max_reported_samples: node.max_reported_samples,
            });
        }
    }

    let mut in_degree: BTreeMap<String, usize> = BTreeMap::new();
    let mut adjacency: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for id in snapshot.nodes.keys() {
        in_degree.insert(id.clone(), 0);
        adjacency.insert(id.clone(), BTreeSet::new());
    }

    for edge in &snapshot.edges {
        if edge.from_id == edge.to_id {
            return Err(PdcSpecError::SelfLoopEdge {
                node_id: edge.from_id.clone(),
            });
        }
        if !snapshot.nodes.contains_key(&edge.from_id) {
            return Err(PdcSpecError::DanglingEdgeSource {
                from_id: edge.from_id.clone(),
                to_id: edge.to_id.clone(),
            });
        }
        if !snapshot.nodes.contains_key(&edge.to_id) {
            return Err(PdcSpecError::DanglingEdgeTarget {
                from_id: edge.from_id.clone(),
                to_id: edge.to_id.clone(),
            });
        }
        if let Some(targets) = adjacency.get_mut(&edge.from_id)
            && targets.insert(edge.to_id.clone())
            && let Some(degree) = in_degree.get_mut(&edge.to_id)
        {
            *degree += 1;
        }
    }

    let mut queue: VecDeque<String> = VecDeque::new();
    for (id, degree) in &in_degree {
        if *degree == 0 {
            queue.push_back(id.clone());
        }
    }

    let mut ordered: Vec<String> = Vec::with_capacity(snapshot.nodes.len());
    while let Some(current) = queue.pop_front() {
        if let Some(targets) = adjacency.get(&current) {
            for next in targets {
                if let Some(degree) = in_degree.get_mut(next) {
                    *degree = degree.saturating_sub(1);
                    if *degree == 0 {
                        queue.push_back(next.clone());
                    }
                }
            }
        }
        ordered.push(current);
    }

    if ordered.len() != snapshot.nodes.len() {
        return Err(PdcSpecError::CycleDetected {
            remaining_nodes: snapshot.nodes.len().saturating_sub(ordered.len()),
        });
    }

    Ok(ordered)
}

pub fn compute_compensation_map(
    snapshot: &PdcChainSnapshot,
) -> Result<(u64, BTreeMap<String, BranchCompensation>), PdcSpecError> {
    let ordered = validate_snapshot(snapshot)?;
    let mut incoming: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for id in snapshot.nodes.keys() {
        incoming.insert(id.clone(), BTreeSet::new());
    }
    for edge in &snapshot.edges {
        if let Some(sources) = incoming.get_mut(&edge.to_id) {
            sources.insert(edge.from_id.clone());
        }
    }

    let mut path_latency: BTreeMap<String, u64> = BTreeMap::new();
    let mut critical_samples: u64 = 0;

    for id in &ordered {
        let Some(node) = snapshot.nodes.get(id) else {
            continue;
        };
        let mut upstream_max: u64 = 0;
        if let Some(sources) = incoming.get(id) {
            for src in sources {
                if let Some(src_lat) = path_latency.get(src) {
                    upstream_max = upstream_max.max(*src_lat);
                }
            }
        }
        let total = upstream_max.checked_add(node.effective_samples()).ok_or(
            PdcSpecError::ReportedLatencyOverflow {
                total_samples: u64::MAX,
                limit_samples: snapshot.max_project_pdc_samples,
            },
        )?;
        if total > snapshot.max_project_pdc_samples {
            return Err(PdcSpecError::ReportedLatencyOverflow {
                total_samples: total,
                limit_samples: snapshot.max_project_pdc_samples,
            });
        }
        critical_samples = critical_samples.max(total);
        path_latency.insert(id.clone(), total);
    }

    let mut compensations: BTreeMap<String, BranchCompensation> = BTreeMap::new();
    for (id, path_lat) in path_latency {
        let comp = critical_samples.saturating_sub(path_lat);
        let aligned = path_lat.saturating_add(comp);
        compensations.insert(
            id.clone(),
            BranchCompensation {
                node_id: id,
                path_latency_samples: path_lat,
                compensation_samples: comp,
                aligned_total_samples: aligned,
            },
        );
    }

    Ok((critical_samples, compensations))
}

fn saturating_delta(before: u64, after: u64) -> i64 {
    if after >= before {
        match i64::try_from(after - before) {
            Ok(v) => v,
            Err(_) => i64::MAX,
        }
    } else {
        let magnitude = match i64::try_from(before - after) {
            Ok(v) => v,
            Err(_) => i64::MAX,
        };
        magnitude.saturating_neg()
    }
}

pub fn plan_declick(
    max_jump: u64,
    critical_delta: i64,
    sample_rate_changed: bool,
    threshold: u64,
    zero_crossing_ready: bool,
    budget: &AntiPopBudget,
) -> DeclickPlan {
    let abs_critical = critical_delta.unsigned_abs();
    let peak = max_jump.max(abs_critical);

    if sample_rate_changed {
        return DeclickPlan {
            strategy: DeclickStrategy::SilenceRampMute,
            fade_samples: budget.max_fade_samples,
            hold_mute_samples: budget.max_fade_samples,
            requires_transport_stop: true,
            reason: "采样率变化触发全链重建，需静音淡出并暂停走带".to_string(),
        };
    }

    if peak == 0 {
        return DeclickPlan {
            strategy: DeclickStrategy::Immediate,
            fade_samples: 0,
            hold_mute_samples: 0,
            requires_transport_stop: false,
            reason: "无有效延迟跳变，可直接应用新拓扑".to_string(),
        };
    }

    if peak >= budget.transport_stop_delta_samples {
        return DeclickPlan {
            strategy: DeclickStrategy::SilenceRampMute,
            fade_samples: budget.max_fade_samples,
            hold_mute_samples: budget.standard_fade_samples,
            requires_transport_stop: true,
            reason: format!("单次跳变 {peak} 采样点超过硬上限，执行静音坡道并建议停走带"),
        };
    }

    if peak > threshold {
        return DeclickPlan {
            strategy: DeclickStrategy::EqualPowerCrossfade,
            fade_samples: budget.max_fade_samples,
            hold_mute_samples: 0,
            requires_transport_stop: false,
            reason: format!("延迟跳变 {peak} 采样点超过无感阈值 {threshold}，启用等功率交叉淡化"),
        };
    }

    if zero_crossing_ready && peak <= budget.micro_fade_samples {
        return DeclickPlan {
            strategy: DeclickStrategy::ZeroCrossingWait,
            fade_samples: budget.micro_fade_samples,
            hold_mute_samples: 0,
            requires_transport_stop: false,
            reason: format!("小幅跳变 {peak} 采样点且支持过零点切换，等待过零点执行平滑切换"),
        };
    }

    DeclickPlan {
        strategy: DeclickStrategy::LinearCrossfade,
        fade_samples: budget.standard_fade_samples,
        hold_mute_samples: 0,
        requires_transport_stop: false,
        reason: format!("延迟跳变 {peak} 采样点位于可控阈值内，启用线性交叉淡化"),
    }
}

pub fn format_audit_line(event: &PdcDiffEvent) -> String {
    let kind_label = match event.change_kind {
        TopologyChangeKind::NodeAdded => "新增节点",
        TopologyChangeKind::NodeRemoved => "移除节点",
        TopologyChangeKind::LatencyChanged => "延迟变化",
        TopologyChangeKind::BypassToggled => "旁通切换",
        TopologyChangeKind::EdgeAdded => "新增连线",
        TopologyChangeKind::EdgeRemoved => "移除连线",
        TopologyChangeKind::SampleRateChanged => "采样率变化",
    };
    format!(
        "#{:04} [{}] {} delta={}: {}",
        event.sequence, kind_label, event.subject_id, event.delta_samples, event.summary
    )
}

pub fn verify_alignment(report: &PdcChainDiffReport) -> Result<(), PdcSpecError> {
    for (id, comp) in &report.after_compensation {
        if comp.aligned_total_samples != report.after_critical_samples {
            return Err(PdcSpecError::CompensationMismatch {
                node_id: id.clone(),
                aligned_samples: comp.aligned_total_samples,
                critical_samples: report.after_critical_samples,
            });
        }
    }
    Ok(())
}

pub fn diff_snapshots(
    before: &PdcChainSnapshot,
    after: &PdcChainSnapshot,
    budget: &AntiPopBudget,
    start_sequence: u64,
) -> Result<PdcChainDiffReport, PdcSpecError> {
    validate_budget(budget)?;
    if after.revision < before.revision {
        return Err(PdcSpecError::RevisionRegression {
            current_revision: before.revision,
            next_revision: after.revision,
        });
    }
    if budget.sample_rate_hz != after.sample_rate_hz {
        return Err(PdcSpecError::BudgetSampleRateMismatch {
            budget_hz: budget.sample_rate_hz,
            snapshot_hz: after.sample_rate_hz,
        });
    }

    let (before_critical, before_compensation) = compute_compensation_map(before)?;
    let (after_critical, after_compensation) = compute_compensation_map(after)?;
    let critical_delta = saturating_delta(before_critical, after_critical);
    let sample_rate_changed = before.sample_rate_hz != after.sample_rate_hz;

    let mut all_ids: BTreeSet<String> = BTreeSet::new();
    for id in before.nodes.keys() {
        all_ids.insert(id.clone());
    }
    for id in after.nodes.keys() {
        all_ids.insert(id.clone());
    }

    let mut node_diffs: Vec<NodeLatencyDiff> = Vec::new();
    let mut events: Vec<PdcDiffEvent> = Vec::new();
    let mut seq = start_sequence;
    let mut max_single_jump: u64 = 0;
    let mut all_zero_crossing_ready = true;

    if sample_rate_changed {
        let delta = saturating_delta(
            u64::from(before.sample_rate_hz),
            u64::from(after.sample_rate_hz),
        );
        events.push(PdcDiffEvent {
            sequence: seq,
            change_kind: TopologyChangeKind::SampleRateChanged,
            subject_id: "project".to_string(),
            delta_samples: delta,
            summary: format!(
                "采样率由 {} Hz 变更为 {} Hz",
                before.sample_rate_hz, after.sample_rate_hz
            ),
        });
        seq = seq.saturating_add(1);
    }

    for id in all_ids {
        match (before.nodes.get(&id), after.nodes.get(&id)) {
            (None, Some(after_node)) => {
                let eff = after_node.effective_samples();
                let delta = saturating_delta(0, eff);
                max_single_jump = max_single_jump.max(eff);
                if !after_node.supports_zero_crossing {
                    all_zero_crossing_ready = false;
                }
                node_diffs.push(NodeLatencyDiff {
                    node_id: id.clone(),
                    before_samples: 0,
                    after_samples: eff,
                    delta_samples: delta,
                    before_bypassed: false,
                    after_bypassed: after_node.bypassed,
                    change_kind: TopologyChangeKind::NodeAdded,
                });
                events.push(PdcDiffEvent {
                    sequence: seq,
                    change_kind: TopologyChangeKind::NodeAdded,
                    subject_id: id.clone(),
                    delta_samples: delta,
                    summary: format!("新增节点 {}，有效延迟 {eff} 采样点", after_node.label),
                });
                seq = seq.saturating_add(1);
            }
            (Some(before_node), None) => {
                let eff = before_node.effective_samples();
                let delta = saturating_delta(eff, 0);
                max_single_jump = max_single_jump.max(eff);
                if !before_node.supports_zero_crossing {
                    all_zero_crossing_ready = false;
                }
                node_diffs.push(NodeLatencyDiff {
                    node_id: id.clone(),
                    before_samples: eff,
                    after_samples: 0,
                    delta_samples: delta,
                    before_bypassed: before_node.bypassed,
                    after_bypassed: false,
                    change_kind: TopologyChangeKind::NodeRemoved,
                });
                events.push(PdcDiffEvent {
                    sequence: seq,
                    change_kind: TopologyChangeKind::NodeRemoved,
                    subject_id: id.clone(),
                    delta_samples: delta,
                    summary: format!("移除节点 {}，释放延迟 {eff} 采样点", before_node.label),
                });
                seq = seq.saturating_add(1);
            }
            (Some(before_node), Some(after_node)) => {
                let b_eff = before_node.effective_samples();
                let a_eff = after_node.effective_samples();
                let bypass_changed = before_node.bypassed != after_node.bypassed;
                let latency_changed = b_eff != a_eff;
                if bypass_changed || latency_changed {
                    let delta = saturating_delta(b_eff, a_eff);
                    let jump = delta.unsigned_abs();
                    max_single_jump = max_single_jump.max(jump);
                    if !after_node.supports_zero_crossing {
                        all_zero_crossing_ready = false;
                    }
                    let change_kind = if bypass_changed {
                        TopologyChangeKind::BypassToggled
                    } else {
                        TopologyChangeKind::LatencyChanged
                    };
                    let summary = if bypass_changed {
                        format!(
                            "节点 {} 旁通状态变更为 {}，有效延迟 {} -> {}",
                            after_node.label, after_node.bypassed, b_eff, a_eff
                        )
                    } else {
                        format!(
                            "节点 {} 上报有效延迟 {} -> {} 采样点",
                            after_node.label, b_eff, a_eff
                        )
                    };
                    node_diffs.push(NodeLatencyDiff {
                        node_id: id.clone(),
                        before_samples: b_eff,
                        after_samples: a_eff,
                        delta_samples: delta,
                        before_bypassed: before_node.bypassed,
                        after_bypassed: after_node.bypassed,
                        change_kind,
                    });
                    events.push(PdcDiffEvent {
                        sequence: seq,
                        change_kind,
                        subject_id: id.clone(),
                        delta_samples: delta,
                        summary,
                    });
                    seq = seq.saturating_add(1);
                }
            }
            (None, None) => {}
        }
    }

    let mut added_edges: Vec<ChainEdge> = Vec::new();
    let mut removed_edges: Vec<ChainEdge> = Vec::new();
    for edge in after.edges.difference(&before.edges) {
        added_edges.push(edge.clone());
        events.push(PdcDiffEvent {
            sequence: seq,
            change_kind: TopologyChangeKind::EdgeAdded,
            subject_id: format!("{}->{}", edge.from_id, edge.to_id),
            delta_samples: 0,
            summary: format!("新增拓扑连线 {} -> {}", edge.from_id, edge.to_id),
        });
        seq = seq.saturating_add(1);
    }
    for edge in before.edges.difference(&after.edges) {
        removed_edges.push(edge.clone());
        events.push(PdcDiffEvent {
            sequence: seq,
            change_kind: TopologyChangeKind::EdgeRemoved,
            subject_id: format!("{}->{}", edge.from_id, edge.to_id),
            delta_samples: 0,
            summary: format!("移除拓扑连线 {} -> {}", edge.from_id, edge.to_id),
        });
        seq = seq.saturating_add(1);
    }

    let declick_plan = plan_declick(
        max_single_jump,
        critical_delta,
        sample_rate_changed,
        after.click_free_delta_threshold_samples,
        all_zero_crossing_ready && !node_diffs.is_empty(),
        budget,
    );

    let report = PdcChainDiffReport {
        from_revision: before.revision,
        to_revision: after.revision,
        sample_rate_changed,
        before_critical_samples: before_critical,
        after_critical_samples: after_critical,
        critical_delta_samples: critical_delta,
        before_compensation,
        after_compensation,
        node_diffs,
        added_edges,
        removed_edges,
        max_single_jump_samples: max_single_jump,
        events,
        declick_plan,
    };
    verify_alignment(&report)?;
    Ok(report)
}

#[derive(Debug, Clone)]
pub struct PdcChainDiffCoordinator {
    active_snapshot: PdcChainSnapshot,
    budget: AntiPopBudget,
    next_sequence: u64,
    audit_log: Vec<PdcDiffEvent>,
}

impl PdcChainDiffCoordinator {
    pub fn new(initial: PdcChainSnapshot, budget: AntiPopBudget) -> Result<Self, PdcSpecError> {
        validate_budget(&budget)?;
        if budget.sample_rate_hz != initial.sample_rate_hz {
            return Err(PdcSpecError::BudgetSampleRateMismatch {
                budget_hz: budget.sample_rate_hz,
                snapshot_hz: initial.sample_rate_hz,
            });
        }
        let _ = compute_compensation_map(&initial)?;
        Ok(Self {
            active_snapshot: initial,
            budget,
            next_sequence: 1,
            audit_log: Vec::new(),
        })
    }

    pub fn active_snapshot(&self) -> &PdcChainSnapshot {
        &self.active_snapshot
    }

    pub fn audit_log(&self) -> &[PdcDiffEvent] {
        &self.audit_log
    }

    pub fn compute_diff(
        &self,
        next: &PdcChainSnapshot,
    ) -> Result<PdcChainDiffReport, PdcSpecError> {
        diff_snapshots(
            &self.active_snapshot,
            next,
            &self.budget,
            self.next_sequence,
        )
    }

    pub fn apply_snapshot(
        &mut self,
        next: PdcChainSnapshot,
    ) -> Result<PdcChainDiffReport, PdcSpecError> {
        let report = self.compute_diff(&next)?;
        let count = match u64::try_from(report.events.len()) {
            Ok(v) => v,
            Err(_) => u64::MAX,
        };
        self.next_sequence = self.next_sequence.saturating_add(count);
        self.audit_log.extend(report.events.iter().cloned());
        self.active_snapshot = next;
        Ok(report)
    }
}

#[cfg(test)]
mod tests;
