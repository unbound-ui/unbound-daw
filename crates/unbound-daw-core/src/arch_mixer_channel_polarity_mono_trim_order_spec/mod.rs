use std::collections::{BTreeMap, BTreeSet, VecDeque};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum StageKind {
    InputTrim,
    PolarityInvert,
    MonoFold,
    InsertRack,
}

impl StageKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::InputTrim => "前置微调",
            Self::PolarityInvert => "极性反转",
            Self::MonoFold => "单声道折叠",
            Self::InsertRack => "下游插入链",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChannelLayout {
    Mono,
    Stereo,
    DualMono,
    MidSide,
}

impl ChannelLayout {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Mono => "单声道",
            Self::Stereo => "立体声",
            Self::DualMono => "双单声道",
            Self::MidSide => "中侧声道",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PolarityMode {
    Normal,
    InvertAll,
    InvertLeftOnly,
    InvertRightOnly,
}

impl PolarityMode {
    pub fn is_active(self) -> bool {
        !matches!(self, Self::Normal)
    }

    pub fn is_asymmetric(self) -> bool {
        matches!(self, Self::InvertLeftOnly | Self::InvertRightOnly)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MonoFoldLaw {
    EqualPower,
    LinearAverage,
    LeftOnly,
    RightOnly,
    MidExtract,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FoldPlacementPolicy {
    TrimThenPolarityThenFold,
    PolarityThenTrimThenFold,
    TrimThenFoldThenPolarity,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DiagnosticSeverity {
    Error,
    Warning,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum OrderViolationKind {
    EmptyChannelId,
    EmptyStageId,
    DuplicateStageId,
    DuplicateStageKind,
    MissingRequiredStage,
    StageCapacityExceeded,
    UnregisteredEdgeTarget,
    SelfLoopEdge,
    CycleDetected,
    DisconnectedGraph,
    NonFiniteParameter,
    InvalidTrimRange,
    InvalidFoldGainDb,
    InsertBeforeConditioning,
    FoldBeforeAsymmetricPolarity,
    TrimAfterFoldRisk,
    LayoutPolarityMismatch,
    MidSideFoldOrderHazard,
    BypassWithActiveMode,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StageNode {
    pub id: String,
    pub kind: StageKind,
    pub enabled: bool,
    pub trim_db: f64,
    pub polarity: PolarityMode,
    pub mono_law: MonoFoldLaw,
    pub fold_gain_db: f64,
    pub headroom_db: f64,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct TopologyEdge {
    pub from: String,
    pub to: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChannelSpec {
    pub channel_id: String,
    pub layout: ChannelLayout,
    pub policy: FoldPlacementPolicy,
    pub max_trim_abs_db: f64,
    pub min_fold_gain_db: f64,
    pub max_fold_gain_db: f64,
    pub max_stage_count: usize,
    pub stages: Vec<StageNode>,
    pub edges: Vec<TopologyEdge>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OrderViolation {
    pub kind: OrderViolationKind,
    pub severity: DiagnosticSeverity,
    pub stage_id: String,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TrimMetrics {
    pub effective_trim_db: f64,
    pub projected_peak_db: f64,
    pub mono_sum_delta_db: f64,
    pub phase_inversion_active: bool,
    pub asymmetric_polarity: bool,
    pub cancellation_risk: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ValidationReport {
    pub channel_id: String,
    pub valid: bool,
    pub ordered_stage_ids: Vec<String>,
    pub ordered_kinds: Vec<StageKind>,
    pub violations: Vec<OrderViolation>,
    pub metrics: TrimMetrics,
}

pub fn canonical_stage_order(policy: FoldPlacementPolicy) -> Vec<StageKind> {
    match policy {
        FoldPlacementPolicy::TrimThenPolarityThenFold => vec![
            StageKind::InputTrim,
            StageKind::PolarityInvert,
            StageKind::MonoFold,
            StageKind::InsertRack,
        ],
        FoldPlacementPolicy::PolarityThenTrimThenFold => vec![
            StageKind::PolarityInvert,
            StageKind::InputTrim,
            StageKind::MonoFold,
            StageKind::InsertRack,
        ],
        FoldPlacementPolicy::TrimThenFoldThenPolarity => vec![
            StageKind::InputTrim,
            StageKind::MonoFold,
            StageKind::PolarityInvert,
            StageKind::InsertRack,
        ],
    }
}

pub fn expected_mono_fold_delta_db(law: MonoFoldLaw, layout: ChannelLayout) -> f64 {
    if matches!(layout, ChannelLayout::Mono) {
        return 0.0;
    }
    match law {
        MonoFoldLaw::EqualPower => -3.01,
        MonoFoldLaw::LinearAverage => -6.02,
        MonoFoldLaw::LeftOnly | MonoFoldLaw::RightOnly => 0.0,
        MonoFoldLaw::MidExtract => -3.01,
    }
}

pub fn default_channel_spec(channel_id: &str, layout: ChannelLayout) -> ChannelSpec {
    let stages = vec![
        StageNode {
            id: String::from("trim"),
            kind: StageKind::InputTrim,
            enabled: true,
            trim_db: 0.0,
            polarity: PolarityMode::Normal,
            mono_law: MonoFoldLaw::EqualPower,
            fold_gain_db: 0.0,
            headroom_db: 6.0,
        },
        StageNode {
            id: String::from("polarity"),
            kind: StageKind::PolarityInvert,
            enabled: true,
            trim_db: 0.0,
            polarity: PolarityMode::Normal,
            mono_law: MonoFoldLaw::EqualPower,
            fold_gain_db: 0.0,
            headroom_db: 6.0,
        },
        StageNode {
            id: String::from("mono_fold"),
            kind: StageKind::MonoFold,
            enabled: false,
            trim_db: 0.0,
            polarity: PolarityMode::Normal,
            mono_law: MonoFoldLaw::EqualPower,
            fold_gain_db: expected_mono_fold_delta_db(MonoFoldLaw::EqualPower, layout),
            headroom_db: 6.0,
        },
        StageNode {
            id: String::from("inserts"),
            kind: StageKind::InsertRack,
            enabled: true,
            trim_db: 0.0,
            polarity: PolarityMode::Normal,
            mono_law: MonoFoldLaw::EqualPower,
            fold_gain_db: 0.0,
            headroom_db: 6.0,
        },
    ];
    let edges = vec![
        TopologyEdge {
            from: String::from("trim"),
            to: String::from("polarity"),
        },
        TopologyEdge {
            from: String::from("polarity"),
            to: String::from("mono_fold"),
        },
        TopologyEdge {
            from: String::from("mono_fold"),
            to: String::from("inserts"),
        },
    ];
    ChannelSpec {
        channel_id: String::from(channel_id),
        layout,
        policy: FoldPlacementPolicy::TrimThenPolarityThenFold,
        max_trim_abs_db: 24.0,
        min_fold_gain_db: -12.0,
        max_fold_gain_db: 0.0,
        max_stage_count: 16,
        stages,
        edges,
    }
}

fn push_violation(
    violations: &mut Vec<OrderViolation>,
    kind: OrderViolationKind,
    severity: DiagnosticSeverity,
    stage_id: &str,
    message: String,
) {
    violations.push(OrderViolation {
        kind,
        severity,
        stage_id: String::from(stage_id),
        message,
    });
}

fn compute_topological_order(
    spec: &ChannelSpec,
    node_map: &BTreeMap<String, &StageNode>,
    violations: &mut Vec<OrderViolation>,
) -> Vec<String> {
    let mut indegree: BTreeMap<String, usize> = BTreeMap::new();
    let mut adjacency: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for id in node_map.keys() {
        indegree.insert(id.clone(), 0);
        adjacency.insert(id.clone(), BTreeSet::new());
    }

    for edge in &spec.edges {
        if !node_map.contains_key(&edge.from) || !node_map.contains_key(&edge.to) {
            push_violation(
                violations,
                OrderViolationKind::UnregisteredEdgeTarget,
                DiagnosticSeverity::Error,
                &edge.from,
                format!("拓扑边 {} -> {} 引用了未注册的节点", edge.from, edge.to),
            );
            continue;
        }
        if edge.from == edge.to {
            push_violation(
                violations,
                OrderViolationKind::SelfLoopEdge,
                DiagnosticSeverity::Error,
                &edge.from,
                format!("节点 {} 存在非法自环连接", edge.from),
            );
            continue;
        }
        if let Some(targets) = adjacency.get_mut(&edge.from)
            && targets.insert(edge.to.clone())
            && let Some(count) = indegree.get_mut(&edge.to)
        {
            *count += 1;
        }
    }

    let mut queue: VecDeque<String> = VecDeque::new();
    for (id, degree) in &indegree {
        if *degree == 0 {
            queue.push_back(id.clone());
        }
    }

    let mut ordered: Vec<String> = Vec::new();
    while let Some(current) = queue.pop_front() {
        ordered.push(current.clone());
        if let Some(targets) = adjacency.get(&current) {
            for next in targets {
                if let Some(count) = indegree.get_mut(next) {
                    *count = count.saturating_sub(1);
                    if *count == 0 {
                        queue.push_back(next.clone());
                    }
                }
            }
        }
    }

    if ordered.len() < node_map.len() {
        push_violation(
            violations,
            OrderViolationKind::CycleDetected,
            DiagnosticSeverity::Error,
            "",
            String::from("混音器通道拓扑中存在环路，无法建立合法拓扑序"),
        );
    }

    if node_map.len() > 1 && ordered.len() == node_map.len() {
        let mut reachable: BTreeSet<String> = BTreeSet::new();
        let mut undirected: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for id in node_map.keys() {
            undirected.insert(id.clone(), BTreeSet::new());
        }
        for edge in &spec.edges {
            if node_map.contains_key(&edge.from)
                && node_map.contains_key(&edge.to)
                && edge.from != edge.to
            {
                if let Some(set) = undirected.get_mut(&edge.from) {
                    set.insert(edge.to.clone());
                }
                if let Some(set) = undirected.get_mut(&edge.to) {
                    set.insert(edge.from.clone());
                }
            }
        }
        if let Some(start) = ordered.first() {
            let mut bfs: VecDeque<String> = VecDeque::new();
            reachable.insert(start.clone());
            bfs.push_back(start.clone());
            while let Some(curr) = bfs.pop_front() {
                if let Some(neighbors) = undirected.get(&curr) {
                    for next in neighbors {
                        if reachable.insert(next.clone()) {
                            bfs.push_back(next.clone());
                        }
                    }
                }
            }
        }
        if reachable.len() < node_map.len() {
            push_violation(
                violations,
                OrderViolationKind::DisconnectedGraph,
                DiagnosticSeverity::Error,
                "",
                String::from("混音器通道拓扑存在孤立或断开的子图"),
            );
        }
    }

    ordered
}

pub fn validate_channel_topology(spec: &ChannelSpec) -> ValidationReport {
    let mut violations: Vec<OrderViolation> = Vec::new();

    if spec.channel_id.trim().is_empty() {
        push_violation(
            &mut violations,
            OrderViolationKind::EmptyChannelId,
            DiagnosticSeverity::Error,
            "",
            String::from("通道标识不能为空"),
        );
    }

    if spec.stages.len() > spec.max_stage_count {
        push_violation(
            &mut violations,
            OrderViolationKind::StageCapacityExceeded,
            DiagnosticSeverity::Error,
            "",
            format!(
                "通道节点数量 {} 超出上限 {}",
                spec.stages.len(),
                spec.max_stage_count
            ),
        );
    }

    let mut node_map: BTreeMap<String, &StageNode> = BTreeMap::new();
    let mut seen_kinds: BTreeSet<StageKind> = BTreeSet::new();

    for node in &spec.stages {
        if node.id.trim().is_empty() {
            push_violation(
                &mut violations,
                OrderViolationKind::EmptyStageId,
                DiagnosticSeverity::Error,
                "",
                String::from("节点标识不能为空"),
            );
            continue;
        }
        if node_map.contains_key(&node.id) {
            push_violation(
                &mut violations,
                OrderViolationKind::DuplicateStageId,
                DiagnosticSeverity::Error,
                &node.id,
                format!("检测到重复节点标识：{}", node.id),
            );
            continue;
        }
        if !seen_kinds.insert(node.kind) {
            push_violation(
                &mut violations,
                OrderViolationKind::DuplicateStageKind,
                DiagnosticSeverity::Error,
                &node.id,
                format!("检测到重复的阶段类型：{}", node.kind.label_zh()),
            );
        }
        node_map.insert(node.id.clone(), node);

        if !node.trim_db.is_finite()
            || !node.fold_gain_db.is_finite()
            || !node.headroom_db.is_finite()
        {
            push_violation(
                &mut violations,
                OrderViolationKind::NonFiniteParameter,
                DiagnosticSeverity::Error,
                &node.id,
                format!("节点 {} 存在非有限数值参数", node.id),
            );
        } else {
            if matches!(node.kind, StageKind::InputTrim)
                && node.trim_db.abs() > spec.max_trim_abs_db
            {
                push_violation(
                    &mut violations,
                    OrderViolationKind::InvalidTrimRange,
                    DiagnosticSeverity::Error,
                    &node.id,
                    format!(
                        "前置微调增益 {:.2} dB 超出允许范围 ±{:.2} dB",
                        node.trim_db, spec.max_trim_abs_db
                    ),
                );
            }
            if matches!(node.kind, StageKind::MonoFold)
                && (node.fold_gain_db < spec.min_fold_gain_db
                    || node.fold_gain_db > spec.max_fold_gain_db)
            {
                push_violation(
                    &mut violations,
                    OrderViolationKind::InvalidFoldGainDb,
                    DiagnosticSeverity::Error,
                    &node.id,
                    format!(
                        "单声道折叠增益 {:.2} dB 超出允许范围 [{:.2}, {:.2}] dB",
                        node.fold_gain_db, spec.min_fold_gain_db, spec.max_fold_gain_db
                    ),
                );
            }
        }

        if matches!(node.kind, StageKind::PolarityInvert) {
            if matches!(spec.layout, ChannelLayout::Mono) && node.polarity.is_asymmetric() {
                push_violation(
                    &mut violations,
                    OrderViolationKind::LayoutPolarityMismatch,
                    DiagnosticSeverity::Error,
                    &node.id,
                    String::from("单声道布局禁止启用单侧极性反转模式"),
                );
            }
            if !node.enabled && node.polarity.is_active() {
                push_violation(
                    &mut violations,
                    OrderViolationKind::BypassWithActiveMode,
                    DiagnosticSeverity::Warning,
                    &node.id,
                    String::from("极性反转节点已旁路，但仍保留非默认极性配置"),
                );
            }
        }
    }

    for required in [
        StageKind::InputTrim,
        StageKind::PolarityInvert,
        StageKind::MonoFold,
    ] {
        if !seen_kinds.contains(&required) {
            push_violation(
                &mut violations,
                OrderViolationKind::MissingRequiredStage,
                DiagnosticSeverity::Error,
                "",
                format!("缺少必需的前置调理阶段：{}", required.label_zh()),
            );
        }
    }

    let ordered_stage_ids = compute_topological_order(spec, &node_map, &mut violations);
    let mut ordered_kinds: Vec<StageKind> = Vec::new();
    let mut kind_pos: BTreeMap<StageKind, usize> = BTreeMap::new();

    for (idx, id) in ordered_stage_ids.iter().enumerate() {
        if let Some(node) = node_map.get(id) {
            ordered_kinds.push(node.kind);
            kind_pos.insert(node.kind, idx);
        }
    }

    if let Some(&insert_idx) = kind_pos.get(&StageKind::InsertRack) {
        for conditioning in [
            StageKind::InputTrim,
            StageKind::PolarityInvert,
            StageKind::MonoFold,
        ] {
            if let Some(&cond_idx) = kind_pos.get(&conditioning)
                && insert_idx < cond_idx
            {
                push_violation(
                    &mut violations,
                    OrderViolationKind::InsertBeforeConditioning,
                    DiagnosticSeverity::Error,
                    "",
                    format!("下游插入链不能置于{}之前", conditioning.label_zh()),
                );
            }
        }
    }

    let mut effective_trim_db = 0.0;
    let mut mono_sum_delta_db = 0.0;
    let mut phase_inversion_active = false;
    let mut asymmetric_polarity = false;
    let mut fold_active = false;
    let mut active_fold_law = MonoFoldLaw::EqualPower;
    let mut min_headroom_db = f64::INFINITY;

    for node in &spec.stages {
        if node.headroom_db.is_finite() && node.headroom_db < min_headroom_db {
            min_headroom_db = node.headroom_db;
        }
        if !node.enabled {
            continue;
        }
        match node.kind {
            StageKind::InputTrim => {
                if node.trim_db.is_finite() {
                    effective_trim_db += node.trim_db;
                }
            }
            StageKind::PolarityInvert => {
                if node.polarity.is_active() {
                    phase_inversion_active = true;
                }
                if node.polarity.is_asymmetric() {
                    asymmetric_polarity = true;
                }
            }
            StageKind::MonoFold => {
                fold_active = true;
                active_fold_law = node.mono_law;
                if node.fold_gain_db.is_finite() {
                    mono_sum_delta_db += node.fold_gain_db;
                }
            }
            StageKind::InsertRack => {}
        }
    }

    if let (Some(&pol_idx), Some(&fold_idx)) = (
        kind_pos.get(&StageKind::PolarityInvert),
        kind_pos.get(&StageKind::MonoFold),
    ) && fold_idx < pol_idx
        && asymmetric_polarity
    {
        push_violation(
            &mut violations,
            OrderViolationKind::FoldBeforeAsymmetricPolarity,
            DiagnosticSeverity::Error,
            "",
            String::from("单侧极性反转必须位于单声道折叠之前，避免破坏相位语义"),
        );
    }

    if let (Some(&trim_idx), Some(&fold_idx)) = (
        kind_pos.get(&StageKind::InputTrim),
        kind_pos.get(&StageKind::MonoFold),
    ) && fold_idx < trim_idx
    {
        push_violation(
            &mut violations,
            OrderViolationKind::TrimAfterFoldRisk,
            DiagnosticSeverity::Error,
            "",
            String::from("前置微调不得置于单声道折叠之后，以免丧失折叠前削波余量"),
        );
    }

    if matches!(spec.layout, ChannelLayout::MidSide) && fold_active {
        let is_safe_ms_law = matches!(active_fold_law, MonoFoldLaw::MidExtract);
        if asymmetric_polarity || !is_safe_ms_law {
            push_violation(
                &mut violations,
                OrderViolationKind::MidSideFoldOrderHazard,
                DiagnosticSeverity::Error,
                "",
                String::from("中侧声道布局折叠时须禁用单侧反相并使用中频提取律"),
            );
        }
    }

    let base_headroom = if min_headroom_db.is_finite() {
        min_headroom_db
    } else {
        0.0
    };
    let projected_peak_db = -base_headroom + effective_trim_db + mono_sum_delta_db;
    let cancellation_risk = fold_active
        && asymmetric_polarity
        && matches!(
            active_fold_law,
            MonoFoldLaw::EqualPower | MonoFoldLaw::LinearAverage
        );

    let valid = !violations
        .iter()
        .any(|v| matches!(v.severity, DiagnosticSeverity::Error));

    ValidationReport {
        channel_id: spec.channel_id.clone(),
        valid,
        ordered_stage_ids,
        ordered_kinds,
        violations,
        metrics: TrimMetrics {
            effective_trim_db,
            projected_peak_db,
            mono_sum_delta_db,
            phase_inversion_active,
            asymmetric_polarity,
            cancellation_risk,
        },
    }
}

pub fn build_canonical_topology(spec: &ChannelSpec) -> Result<ChannelSpec, String> {
    if spec.channel_id.trim().is_empty() {
        return Err(String::from("通道标识不能为空，无法构建标准拓扑"));
    }
    let mut by_kind: BTreeMap<StageKind, StageNode> = BTreeMap::new();
    for node in &spec.stages {
        if by_kind.contains_key(&node.kind) {
            return Err(format!(
                "存在重复阶段类型 {}，无法自动重排为标准拓扑",
                node.kind.label_zh()
            ));
        }
        by_kind.insert(node.kind, node.clone());
    }

    let desired_order = canonical_stage_order(spec.policy);
    let mut ordered_stages: Vec<StageNode> = Vec::new();
    for kind in desired_order {
        if let Some(node) = by_kind.remove(&kind) {
            ordered_stages.push(node);
        } else if !matches!(kind, StageKind::InsertRack) {
            return Err(format!(
                "缺少必需阶段 {}，无法构建标准拓扑",
                kind.label_zh()
            ));
        }
    }

    let mut edges: Vec<TopologyEdge> = Vec::new();
    for pair in ordered_stages.windows(2) {
        edges.push(TopologyEdge {
            from: pair[0].id.clone(),
            to: pair[1].id.clone(),
        });
    }

    Ok(ChannelSpec {
        channel_id: spec.channel_id.clone(),
        layout: spec.layout,
        policy: spec.policy,
        max_trim_abs_db: spec.max_trim_abs_db,
        min_fold_gain_db: spec.min_fold_gain_db,
        max_fold_gain_db: spec.max_fold_gain_db,
        max_stage_count: spec.max_stage_count,
        stages: ordered_stages,
        edges,
    })
}

pub fn summarize_batch(specs: &[ChannelSpec]) -> BTreeMap<String, ValidationReport> {
    let mut reports: BTreeMap<String, ValidationReport> = BTreeMap::new();
    for spec in specs {
        let report = validate_channel_topology(spec);
        reports.insert(spec.channel_id.clone(), report);
    }
    reports
}

pub fn collect_error_count(report: &ValidationReport) -> usize {
    report
        .violations
        .iter()
        .filter(|v| matches!(v.severity, DiagnosticSeverity::Error))
        .count()
}

pub fn collect_warning_count(report: &ValidationReport) -> usize {
    report
        .violations
        .iter()
        .filter(|v| matches!(v.severity, DiagnosticSeverity::Warning))
        .count()
}

pub fn format_report_zh(report: &ValidationReport) -> String {
    let status = if report.valid { "通过" } else { "失败" };
    let error_count = collect_error_count(report);
    let warning_count = collect_warning_count(report);
    let path = report
        .ordered_kinds
        .iter()
        .map(|k| k.label_zh())
        .collect::<Vec<&str>>()
        .join(" -> ");
    format!(
        "通道 {} 校验{}：错误 {} 项，警告 {} 项，拓扑序 [{}]",
        report.channel_id, status, error_count, warning_count, path
    )
}

#[cfg(test)]
mod tests;
