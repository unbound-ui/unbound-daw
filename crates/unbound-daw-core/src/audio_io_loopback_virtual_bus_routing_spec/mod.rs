use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt;

const MAX_VIRTUAL_BUS_CHANNELS: u16 = 128;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 768_000;
const MAX_DRIFT_PPM_LIMIT: f64 = 1_000.0;
const MIN_GAIN_DB: f64 = -144.0;
const MAX_GAIN_DB: f64 = 24.0;
const DEFAULT_SAFE_LOOP_GAIN_CEILING_DB: f64 = -12.0;
const DEFAULT_ATTENUATE_FLOOR_DB: f64 = -60.0;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0000_0100_0000_01b3;

#[derive(Debug, Clone, PartialEq)]
pub enum LoopbackRoutingError {
    EmptyIdentifier(&'static str),
    DuplicateIdentifier(&'static str, String),
    MissingReference(&'static str, String),
    InvalidNumericValue(&'static str, String),
    FeedbackCycleBlocked(Vec<String>, f64),
    MatrixCrosspointOutOfRange(u16, u16, u16, u16),
    MatrixOutputOverload(u16, f64, f64),
    ChannelPoolExhausted(String, u16, u16),
    SubmixGroupFull(String, u16),
    AsyncRingBufferUnderrunRisk(String, u32, u32),
    LatencyBudgetExceeded(f64, f64),
}

impl fmt::Display for LoopbackRoutingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyIdentifier(k) => write!(f, "字段 {} 不能为空", k),
            Self::DuplicateIdentifier(k, id) => write!(f, "重复{}：{}", k, id),
            Self::MissingReference(k, id) => write!(f, "缺少{}：{}", k, id),
            Self::InvalidNumericValue(k, d) => write!(f, "参数 {} 非法：{}", k, d),
            Self::FeedbackCycleBlocked(ns, g) => write!(
                f,
                "环路 [{}]（{:.2} dB），严格阻断策略拒绝",
                ns.join("->"),
                g
            ),
            Self::MatrixCrosspointOutOfRange(i, o, il, ol) => {
                write!(f, "交叉点({}->{})越界({}/{})", i, o, il, ol)
            }
            Self::MatrixOutputOverload(c, s, m) => {
                write!(f, "通道 {} 增益 {:.3} 超出削波上限 {:.3}", c, s, m)
            }
            Self::ChannelPoolExhausted(a, r, rem) => {
                write!(f, "通道配额不足：{} 需 {} 剩 {}", a, r, rem)
            }
            Self::SubmixGroupFull(g, m) => write!(f, "子混音组 {} 已达上限 {}", g, m),
            Self::AsyncRingBufferUnderrunRisk(id, r, c) => {
                write!(f, "桥接 {} 欠载风险：需 {} 帧仅 {} 帧", id, r, c)
            }
            Self::LatencyBudgetExceeded(t, b) => {
                write!(f, "总延迟 {:.3} ms 超出预算 {:.3} ms", t, b)
            }
        }
    }
}

impl std::error::Error for LoopbackRoutingError {}

type E = LoopbackRoutingError;
type AK = MonitorProtectionActionKind;
type MPM = MonitorProtectionMode;
type FRL = FeedbackRiskLevel;
type DS = DiagnosticSeverity;
type AIM = AppIsolationMode;
type REK = RoutingEdgeKind;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RoutingNodeKind {
    HardwareInput,
    HardwareOutput,
    VirtualLoopbackBus,
    DawTrack,
    SystemAppCapture,
    MonitorBus,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RoutingNodeSpec {
    pub id: String,
    pub kind: RoutingNodeKind,
    pub channel_count: u16,
    pub clock_domain_id: String,
    pub record_armed: bool,
    pub input_monitor_enabled: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RoutingEdgeKind {
    DirectSend,
    LoopbackTap,
    MonitorFeed,
    SystemMixReturn,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RoutingEdgeSpec {
    pub id: String,
    pub from_node: String,
    pub to_node: String,
    pub kind: RoutingEdgeKind,
    pub gain_db: f64,
    pub muted: bool,
    pub latency_samples: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FeedbackRiskLevel {
    SafeAttenuated,
    ElevatedResonance,
    CriticalHowling,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DetectedFeedbackCycle {
    pub node_ids: Vec<String>,
    pub edge_ids: Vec<String>,
    pub is_self_loop: bool,
    pub loop_gain_db: f64,
    pub risk_level: FeedbackRiskLevel,
    pub suggested_cut_edge_id: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CycleAnalysisReport {
    pub is_acyclic: bool,
    pub topological_order: Vec<String>,
    pub scc_groups: Vec<Vec<String>>,
    pub cycles: Vec<DetectedFeedbackCycle>,
    pub active_howling_cycle_count: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MonitorProtectionMode {
    StrictBlock,
    AutoMuteMonitor,
    AttenuateToSafeFloor,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AutoMonitorProtectionPolicy {
    pub mode: MonitorProtectionMode,
    pub safe_loop_gain_ceiling_db: f64,
    pub attenuate_floor_db: f64,
    pub disable_hardware_direct_monitor_on_record_arm: bool,
}

impl Default for AutoMonitorProtectionPolicy {
    fn default() -> Self {
        Self {
            mode: MPM::AutoMuteMonitor,
            safe_loop_gain_ceiling_db: DEFAULT_SAFE_LOOP_GAIN_CEILING_DB,
            attenuate_floor_db: DEFAULT_ATTENUATE_FLOOR_DB,
            disable_hardware_direct_monitor_on_record_arm: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TrackMonitorState {
    pub track_node_id: String,
    pub record_armed: bool,
    pub software_monitor_enabled: bool,
    pub hardware_direct_monitor_enabled: bool,
    pub monitor_gain_db: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MonitorProtectionActionKind {
    MuteMonitorEdge,
    MuteTrackInputMonitor,
    AttenuateMonitorEdge,
    DisableHardwareDirectMonitor,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MonitorProtectionAction {
    pub target_id: String,
    pub kind: MonitorProtectionActionKind,
    pub applied_gain_db: Option<f64>,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MonitorProtectionPlan {
    pub howling_prevented: bool,
    pub actions: Vec<MonitorProtectionAction>,
    pub mitigated_edges: Vec<RoutingEdgeSpec>,
    pub updated_tracks: Vec<TrackMonitorState>,
    pub remaining_active_howling_cycles: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChannelLayoutSpec {
    Mono,
    Stereo,
    Quad,
    Surround51,
    Surround71,
    Custom(u16),
}

impl ChannelLayoutSpec {
    pub fn channel_count(self) -> u16 {
        match self {
            Self::Mono => 1,
            Self::Stereo => 2,
            Self::Quad => 4,
            Self::Surround51 => 6,
            Self::Surround71 => 8,
            Self::Custom(n) => n,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DownmixPolicy {
    UnitySum,
    ConstantPowerMinus3Db,
    ItuBs775,
    CustomMatrix,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MatrixCrosspoint {
    pub input_channel: u16,
    pub output_channel: u16,
    pub gain_db: f64,
    pub phase_invert: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChannelMappingMatrix {
    pub id: String,
    pub input_layout: ChannelLayoutSpec,
    pub output_layout: ChannelLayoutSpec,
    pub downmix_policy: DownmixPolicy,
    pub max_output_gain_linear: f64,
    pub crosspoints: Vec<MatrixCrosspoint>,
}

fn mk_cp(i: u16, o: u16, g: f64) -> MatrixCrosspoint {
    MatrixCrosspoint {
        input_channel: i,
        output_channel: o,
        gain_db: g,
        phase_invert: false,
    }
}

impl ChannelMappingMatrix {
    pub fn identity(id: impl Into<String>, layout: ChannelLayoutSpec) -> Self {
        let crosspoints = (0..layout.channel_count())
            .map(|c| mk_cp(c, c, 0.0))
            .collect();
        Self {
            id: id.into(),
            input_layout: layout,
            output_layout: layout,
            downmix_policy: DownmixPolicy::UnitySum,
            max_output_gain_linear: 1.05,
            crosspoints,
        }
    }

    pub fn stereo_to_mono(id: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            input_layout: ChannelLayoutSpec::Stereo,
            output_layout: ChannelLayoutSpec::Mono,
            downmix_policy: DownmixPolicy::ConstantPowerMinus3Db,
            max_output_gain_linear: 1.5,
            crosspoints: vec![mk_cp(0, 0, -3.0103), mk_cp(1, 0, -3.0103)],
        }
    }

    pub fn mono_to_stereo_dual(id: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            input_layout: ChannelLayoutSpec::Mono,
            output_layout: ChannelLayoutSpec::Stereo,
            downmix_policy: DownmixPolicy::ConstantPowerMinus3Db,
            max_output_gain_linear: 1.05,
            crosspoints: vec![mk_cp(0, 0, -3.0103), mk_cp(0, 1, -3.0103)],
        }
    }

    pub fn surround51_to_stereo_itu(id: impl Into<String>) -> Self {
        let crosspoints = vec![
            mk_cp(0, 0, 0.0),
            mk_cp(1, 1, 0.0),
            mk_cp(2, 0, -3.0103),
            mk_cp(2, 1, -3.0103),
            mk_cp(4, 0, -3.0103),
            mk_cp(5, 1, -3.0103),
        ];
        Self {
            id: id.into(),
            input_layout: ChannelLayoutSpec::Surround51,
            output_layout: ChannelLayoutSpec::Stereo,
            downmix_policy: DownmixPolicy::ItuBs775,
            max_output_gain_linear: 2.5,
            crosspoints,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChannelLoadSummary {
    pub output_channel: u16,
    pub active_inputs: Vec<u16>,
    pub summed_linear_gain: f64,
    pub peak_headroom_db: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MatrixAuditSummary {
    pub matrix_id: String,
    pub input_channels: u16,
    pub output_channels: u16,
    pub active_crosspoint_count: usize,
    pub unmapped_inputs: Vec<u16>,
    pub unmapped_outputs: Vec<u16>,
    pub channel_loads: Vec<ChannelLoadSummary>,
    pub max_output_linear_gain: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SystemCaptureBackend {
    CoreAudioProcessTap,
    WasapiProcessLoopback,
    PipeWireNodeIsolate,
    VirtualAudioDriver,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AppIsolationMode {
    ExclusiveChannelBlock,
    SharedSubmixGroup(String),
    ExcludeFromSystemMix,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppCaptureRequest {
    pub app_id: String,
    pub process_id: u32,
    pub display_name: String,
    pub requested_channels: u16,
    pub isolation_mode: AppIsolationMode,
    pub priority: u8,
    pub exclude_from_system_mix: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VirtualBusChannelPoolSpec {
    pub bus_id: String,
    pub backend: SystemCaptureBackend,
    pub total_channels: u16,
    pub reserved_system_channels: u16,
    pub alignment_step: u16,
    pub allow_dynamic_reclaim: bool,
    pub max_apps_per_submix: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppChannelAllocation {
    pub app_id: String,
    pub process_id: u32,
    pub isolation_mode: AppIsolationMode,
    pub start_channel: u16,
    pub channel_count: u16,
    pub isolated_from_crosstalk: bool,
    pub excluded_from_system_mix: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppCaptureAllocationPlan {
    pub bus_id: String,
    pub backend: SystemCaptureBackend,
    pub allocations: Vec<AppChannelAllocation>,
    pub excluded_pids_from_system_mix: Vec<u32>,
    pub reclaimed_app_ids: Vec<String>,
    pub used_channels: u16,
    pub remaining_channels: u16,
    pub zero_crosstalk_verified: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AsrcQualityProfile {
    ZeroLatencyLinear,
    BalancedPolyphase,
    MasteringSinc,
}

impl AsrcQualityProfile {
    pub fn fractional_group_delay_samples(self) -> f64 {
        match self {
            Self::ZeroLatencyLinear => 0.5,
            Self::BalancedPolyphase => 15.5,
            Self::MasteringSinc => 63.5,
        }
    }

    pub fn safety_margin_frames(self) -> u32 {
        match self {
            Self::ZeroLatencyLinear => 16,
            Self::BalancedPolyphase => 48,
            Self::MasteringSinc => 128,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClockDomainSpec {
    pub domain_id: String,
    pub nominal_sample_rate_hz: u32,
    pub buffer_frames: u32,
    pub drift_ppm: f64,
    pub jitter_ms: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AsyncRateBridgeSpec {
    pub bridge_id: String,
    pub source_domain_id: String,
    pub target_domain_id: String,
    pub quality_profile: AsrcQualityProfile,
    pub ring_buffer_frames: u32,
    pub target_fill_ratio: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BridgeLatencyReport {
    pub bridge_id: String,
    pub source_rate_hz: u32,
    pub target_rate_hz: u32,
    pub asrc_bypassed: bool,
    pub nominal_ratio: f64,
    pub effective_drift_ppm: f64,
    pub min_safe_ring_frames: u32,
    pub ring_buffer_latency_ms: f64,
    pub filter_group_delay_ms: f64,
    pub total_bridge_latency_ms: f64,
    pub pdc_integer_samples: u32,
    pub pdc_fractional_residual_samples: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EndToEndLatencyContract {
    pub master_sample_rate_hz: u32,
    pub bridge_reports: Vec<BridgeLatencyReport>,
    pub total_pdc_samples: u32,
    pub total_fractional_residual_samples: f64,
    pub total_latency_ms: f64,
    pub max_latency_budget_ms: f64,
    pub within_budget: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DiagnosticSeverity {
    Info,
    Warning,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoutingDiagnostic {
    pub severity: DiagnosticSeverity,
    pub code: String,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LoopbackRoutingSpec {
    pub spec_id: String,
    pub master_clock_domain_id: String,
    pub max_end_to_end_latency_budget_ms: f64,
    pub nodes: Vec<RoutingNodeSpec>,
    pub edges: Vec<RoutingEdgeSpec>,
    pub track_monitors: Vec<TrackMonitorState>,
    pub monitor_policy: AutoMonitorProtectionPolicy,
    pub matrices: Vec<ChannelMappingMatrix>,
    pub channel_pool: VirtualBusChannelPoolSpec,
    pub app_requests: Vec<AppCaptureRequest>,
    pub clock_domains: Vec<ClockDomainSpec>,
    pub rate_bridges: Vec<AsyncRateBridgeSpec>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LoopbackRoutingAuditReport {
    pub spec_id: String,
    pub initial_cycles: CycleAnalysisReport,
    pub monitor_plan: MonitorProtectionPlan,
    pub matrix_audits: Vec<MatrixAuditSummary>,
    pub allocation_plan: AppCaptureAllocationPlan,
    pub latency_contract: EndToEndLatencyContract,
    pub diagnostics: Vec<RoutingDiagnostic>,
    pub audit_fingerprint: u64,
}

fn db_to_lin(db: f64) -> f64 {
    if db <= MIN_GAIN_DB {
        0.0
    } else {
        10.0_f64.powf(db / 20.0)
    }
}

fn lin_to_db(lin: f64) -> f64 {
    if lin <= 1e-12 {
        MIN_GAIN_DB
    } else {
        20.0 * lin.log10()
    }
}

fn valid_gain(db: f64) -> bool {
    db.is_finite() && (MIN_GAIN_DB..=MAX_GAIN_DB).contains(&db)
}

fn non_empty(val: &str, field: &'static str) -> Result<(), E> {
    if val.trim().is_empty() {
        Err(E::EmptyIdentifier(field))
    } else {
        Ok(())
    }
}

fn classify_risk(gain_db: f64, ceiling_db: f64) -> FRL {
    if gain_db >= -3.0 {
        FRL::CriticalHowling
    } else if gain_db > ceiling_db {
        FRL::ElevatedResonance
    } else {
        FRL::SafeAttenuated
    }
}

fn canonicalize_cycle(nodes: &[String], edges: &[String]) -> (Vec<String>, Vec<String>) {
    let min_i = (0..nodes.len()).min_by(|&a, &b| nodes[a].cmp(&nodes[b]));
    let start = match min_i {
        Some(i) => i,
        None => 0,
    };
    let mut cn = nodes.to_vec();
    let mut ce = edges.to_vec();
    if !cn.is_empty() {
        cn.rotate_left(start);
    }
    if ce.len() == cn.len() && !ce.is_empty() {
        ce.rotate_left(start);
    }
    (cn, ce)
}

fn kahn_sort(ids: &[String], by_src: &BTreeMap<String, Vec<&RoutingEdgeSpec>>) -> Vec<String> {
    let idx_of: BTreeMap<&str, usize> = ids
        .iter()
        .enumerate()
        .map(|(i, s)| (s.as_str(), i))
        .collect();
    let mut indeg = vec![0usize; ids.len()];
    let mut adj: Vec<BTreeSet<usize>> = vec![BTreeSet::new(); ids.len()];
    for (src, es) in by_src {
        if let Some(&u) = idx_of.get(src.as_str()) {
            for e in es {
                if let Some(&v) = idx_of.get(e.to_node.as_str()) {
                    if adj[u].insert(v) {
                        indeg[v] += 1;
                    }
                }
            }
        }
    }
    let mut ready: BTreeSet<usize> = (0..ids.len()).filter(|&i| indeg[i] == 0).collect();
    let mut ord = Vec::with_capacity(ids.len());
    while let Some(u) = ready.pop_first() {
        ord.push(ids[u].clone());
        for &v in &adj[u] {
            indeg[v] = indeg[v].saturating_sub(1);
            if indeg[v] == 0 {
                ready.insert(v);
            }
        }
    }
    ord
}

fn pick_cut_edge(eids: &[String], emap: &BTreeMap<String, &RoutingEdgeSpec>) -> String {
    let best = eids.iter().min_by_key(|id| match emap.get(*id) {
        Some(e) => {
            let p = match e.kind {
                REK::MonitorFeed => 0u8,
                REK::LoopbackTap => 1,
                REK::SystemMixReturn => 2,
                REK::DirectSend => 3,
            };
            (p, -(e.gain_db * 1000.0).round() as i64, e.id.as_str())
        }
        None => (255u8, i64::MAX, id.as_str()),
    });
    match best {
        Some(s) => s.clone(),
        None => String::new(),
    }
}

pub fn analyze_routing_cycles(
    nodes: &[RoutingNodeSpec],
    edges: &[RoutingEdgeSpec],
    ceiling_db: f64,
) -> Result<CycleAnalysisReport, E> {
    if !valid_gain(ceiling_db) {
        return Err(E::InvalidNumericValue(
            "safe_loop_gain_ceiling_db",
            format!("{:.2} dB 越界", ceiling_db),
        ));
    }
    let mut nset = BTreeSet::new();
    for n in nodes {
        non_empty(&n.id, "node.id")?;
        if !nset.insert(n.id.clone()) {
            return Err(E::DuplicateIdentifier("路由节点", n.id.clone()));
        }
        if n.channel_count == 0 || n.channel_count > MAX_VIRTUAL_BUS_CHANNELS {
            return Err(E::InvalidNumericValue(
                "node.channel_count",
                format!("节点 {} 通道数非法", n.id),
            ));
        }
    }
    let mut emap: BTreeMap<String, &RoutingEdgeSpec> = BTreeMap::new();
    let mut by_src: BTreeMap<String, Vec<&RoutingEdgeSpec>> = BTreeMap::new();
    let mut seen: BTreeSet<(Vec<String>, Vec<String>)> = BTreeSet::new();
    let mut cycles = Vec::new();
    for e in edges {
        non_empty(&e.id, "edge.id")?;
        if emap.insert(e.id.clone(), e).is_some() {
            return Err(E::DuplicateIdentifier("路由边", e.id.clone()));
        }
        if !nset.contains(&e.from_node) {
            return Err(E::MissingReference("源节点", e.from_node.clone()));
        }
        if !nset.contains(&e.to_node) {
            return Err(E::MissingReference("目标节点", e.to_node.clone()));
        }
        if !valid_gain(e.gain_db) {
            return Err(E::InvalidNumericValue(
                "edge.gain_db",
                format!("边 {} 增益越界", e.id),
            ));
        }
        if !e.muted && e.gain_db > MIN_GAIN_DB {
            by_src.entry(e.from_node.clone()).or_default().push(e);
            if e.from_node == e.to_node {
                let key = (vec![e.from_node.clone()], vec![e.id.clone()]);
                if seen.insert(key.clone()) {
                    cycles.push(DetectedFeedbackCycle {
                        node_ids: key.0,
                        edge_ids: key.1,
                        is_self_loop: true,
                        loop_gain_db: e.gain_db,
                        risk_level: classify_risk(e.gain_db, ceiling_db),
                        suggested_cut_edge_id: e.id.clone(),
                    });
                }
            }
        }
    }
    for v in by_src.values_mut() {
        v.sort_by(|a, b| a.to_node.cmp(&b.to_node).then_with(|| a.id.cmp(&b.id)));
    }
    let sorted: Vec<String> = nset.into_iter().collect();

    type Adj<'a> = BTreeMap<String, Vec<&'a RoutingEdgeSpec>>;
    type EMap<'a> = BTreeMap<String, &'a RoutingEdgeSpec>;
    fn dfs(
        start: &str,
        cur: &str,
        gain: f64,
        g: (&Adj<'_>, &EMap<'_>, f64),
        st: (&mut BTreeSet<String>, &mut Vec<String>, &mut Vec<String>),
        out: (
            &mut BTreeSet<(Vec<String>, Vec<String>)>,
            &mut Vec<DetectedFeedbackCycle>,
        ),
    ) {
        if out.1.len() >= 64 {
            return;
        }
        if let Some(es) = g.0.get(cur) {
            for e in es {
                if e.from_node == e.to_node || e.to_node.as_str() < start {
                    continue;
                }
                let ng = gain + e.gain_db;
                if e.to_node == start {
                    let mut ce = st.2.clone();
                    ce.push(e.id.clone());
                    let (cn, ce_n) = canonicalize_cycle(st.1, &ce);
                    if out.0.insert((cn.clone(), ce_n.clone())) {
                        let cut = pick_cut_edge(&ce_n, g.1);
                        out.1.push(DetectedFeedbackCycle {
                            node_ids: cn,
                            edge_ids: ce_n,
                            is_self_loop: false,
                            loop_gain_db: ng,
                            risk_level: classify_risk(ng, g.2),
                            suggested_cut_edge_id: cut,
                        });
                    }
                } else if st.0.insert(e.to_node.clone()) {
                    st.1.push(e.to_node.clone());
                    st.2.push(e.id.clone());
                    dfs(start, &e.to_node, ng, g, (st.0, st.1, st.2), (out.0, out.1));
                    st.2.pop();
                    st.1.pop();
                    st.0.remove(&e.to_node);
                }
            }
        }
    }
    for start in &sorted {
        let (mut vis, mut pn, mut pe) = (
            BTreeSet::from([start.clone()]),
            vec![start.clone()],
            Vec::new(),
        );
        dfs(
            start,
            start,
            0.0,
            (&by_src, &emap, ceiling_db),
            (&mut vis, &mut pn, &mut pe),
            (&mut seen, &mut cycles),
        );
    }
    cycles.sort_by(|a, b| {
        b.risk_level
            .cmp(&a.risk_level)
            .then_with(|| a.node_ids.cmp(&b.node_ids))
            .then_with(|| a.edge_ids.cmp(&b.edge_ids))
    });
    let scc_groups: Vec<Vec<String>> = cycles.iter().map(|c| c.node_ids.clone()).collect();
    let active_howling_cycle_count = cycles
        .iter()
        .filter(|c| c.risk_level != FRL::SafeAttenuated)
        .count();
    let is_acyclic = cycles.is_empty();
    let topological_order = if is_acyclic {
        kahn_sort(&sorted, &by_src)
    } else {
        Vec::new()
    };
    Ok(CycleAnalysisReport {
        is_acyclic,
        topological_order,
        scc_groups,
        cycles,
        active_howling_cycle_count,
    })
}

fn reaches_loopback(
    start: &str,
    kinds: &BTreeMap<String, RoutingNodeKind>,
    edges: &[RoutingEdgeSpec],
) -> bool {
    let mut vis = BTreeSet::from([start]);
    let mut q = VecDeque::from([start]);
    while let Some(cur) = q.pop_front() {
        if cur != start && kinds.get(cur) == Some(&RoutingNodeKind::VirtualLoopbackBus) {
            return true;
        }
        for e in edges
            .iter()
            .filter(|e| !e.muted && e.gain_db > MIN_GAIN_DB && e.from_node == cur)
        {
            if vis.insert(e.to_node.as_str()) {
                q.push_back(e.to_node.as_str());
            }
        }
    }
    false
}

fn push_act(
    actions: &mut Vec<MonitorProtectionAction>,
    id: &str,
    kind: AK,
    gain: Option<f64>,
    reason: String,
) {
    actions.push(MonitorProtectionAction {
        target_id: id.into(),
        kind,
        applied_gain_db: gain,
        reason,
    });
}

pub fn evaluate_monitor_protection(
    nodes: &[RoutingNodeSpec],
    edges: &[RoutingEdgeSpec],
    tracks: &[TrackMonitorState],
    policy: &AutoMonitorProtectionPolicy,
) -> Result<MonitorProtectionPlan, E> {
    if !valid_gain(policy.safe_loop_gain_ceiling_db)
        || !valid_gain(policy.attenuate_floor_db)
        || policy.attenuate_floor_db > policy.safe_loop_gain_ceiling_db
    {
        return Err(E::InvalidNumericValue(
            "monitor_policy",
            "环路安全阈值或衰减底线非法".into(),
        ));
    }
    let init = analyze_routing_cycles(nodes, edges, policy.safe_loop_gain_ceiling_db)?;
    let kinds: BTreeMap<String, RoutingNodeKind> =
        nodes.iter().map(|n| (n.id.clone(), n.kind)).collect();
    let (mut mitigated, mut upd_tracks, mut actions) =
        (edges.to_vec(), tracks.to_vec(), Vec::new());
    let cyc_nodes: BTreeSet<&str> = init
        .cycles
        .iter()
        .filter(|c| c.risk_level != FRL::SafeAttenuated)
        .flat_map(|c| c.node_ids.iter().map(String::as_str))
        .collect();
    for tr in &mut upd_tracks {
        non_empty(&tr.track_node_id, "track.track_node_id")?;
        if !kinds.contains_key(&tr.track_node_id) {
            return Err(E::MissingReference(
                "监听轨道节点",
                tr.track_node_id.clone(),
            ));
        }
        let hits = cyc_nodes.contains(tr.track_node_id.as_str())
            || reaches_loopback(&tr.track_node_id, &kinds, &mitigated);
        if policy.disable_hardware_direct_monitor_on_record_arm
            && tr.record_armed
            && tr.hardware_direct_monitor_enabled
            && hits
        {
            tr.hardware_direct_monitor_enabled = false;
            push_act(
                &mut actions,
                &tr.track_node_id,
                AK::DisableHardwareDirectMonitor,
                None,
                format!("轨道 {} 关闭硬件直通监听", tr.track_node_id),
            );
        }
    }
    let mut handled = BTreeSet::new();
    for c in &init.cycles {
        if c.risk_level == FRL::SafeAttenuated {
            continue;
        }
        match policy.mode {
            MPM::StrictBlock => {
                return Err(E::FeedbackCycleBlocked(c.node_ids.clone(), c.loop_gain_db));
            }
            MPM::AutoMuteMonitor => {
                if handled.insert(c.suggested_cut_edge_id.clone()) {
                    if let Some(e) = mitigated
                        .iter_mut()
                        .find(|e| e.id == c.suggested_cut_edge_id)
                    {
                        e.muted = true;
                        push_act(
                            &mut actions,
                            &e.id,
                            AK::MuteMonitorEdge,
                            None,
                            format!("自动静音反馈割边 {}", e.id),
                        );
                    }
                }
                for tr in &mut upd_tracks {
                    if c.node_ids.contains(&tr.track_node_id) && tr.software_monitor_enabled {
                        tr.software_monitor_enabled = false;
                        push_act(
                            &mut actions,
                            &tr.track_node_id,
                            AK::MuteTrackInputMonitor,
                            None,
                            format!("关闭轨道 {} 输入监听", tr.track_node_id),
                        );
                    }
                }
            }
            MPM::AttenuateToSafeFloor => {
                let drop = (c.loop_gain_db - policy.safe_loop_gain_ceiling_db).max(0.0);
                if handled.insert(c.suggested_cut_edge_id.clone()) {
                    if let Some(e) = mitigated
                        .iter_mut()
                        .find(|e| e.id == c.suggested_cut_edge_id)
                    {
                        let g = (e.gain_db - drop - 0.5)
                            .min(policy.attenuate_floor_db)
                            .max(MIN_GAIN_DB);
                        e.gain_db = g;
                        push_act(
                            &mut actions,
                            &e.id,
                            AK::AttenuateMonitorEdge,
                            Some(g),
                            format!("割边 {} 衰减至 {:.2} dB", e.id, g),
                        );
                    }
                }
                for tr in &mut upd_tracks {
                    if c.node_ids.contains(&tr.track_node_id)
                        && tr.monitor_gain_db > policy.attenuate_floor_db
                    {
                        tr.monitor_gain_db = policy.attenuate_floor_db;
                    }
                }
            }
        }
    }
    let post = analyze_routing_cycles(nodes, &mitigated, policy.safe_loop_gain_ceiling_db)?;
    Ok(MonitorProtectionPlan {
        howling_prevented: post.active_howling_cycle_count == 0,
        actions,
        mitigated_edges: mitigated,
        updated_tracks: upd_tracks,
        remaining_active_howling_cycles: post.active_howling_cycle_count,
    })
}

pub fn validate_channel_mapping_matrix(
    matrix: &ChannelMappingMatrix,
) -> Result<MatrixAuditSummary, E> {
    non_empty(&matrix.id, "matrix.id")?;
    let (in_ch, out_ch) = (
        matrix.input_layout.channel_count(),
        matrix.output_layout.channel_count(),
    );
    if in_ch == 0
        || in_ch > MAX_VIRTUAL_BUS_CHANNELS
        || out_ch == 0
        || out_ch > MAX_VIRTUAL_BUS_CHANNELS
        || !matrix.max_output_gain_linear.is_finite()
        || matrix.max_output_gain_linear <= 0.0
    {
        return Err(E::InvalidNumericValue(
            "matrix",
            format!("矩阵 {} 维度或增益上限非法", matrix.id),
        ));
    }
    let (mut pairs, mut m_in, mut m_out) = (BTreeSet::new(), BTreeSet::new(), BTreeSet::new());
    let (mut out_in, mut out_sum): (BTreeMap<u16, Vec<u16>>, BTreeMap<u16, f64>) =
        (BTreeMap::new(), BTreeMap::new());
    for cp in &matrix.crosspoints {
        if cp.input_channel >= in_ch || cp.output_channel >= out_ch {
            return Err(E::MatrixCrosspointOutOfRange(
                cp.input_channel,
                cp.output_channel,
                in_ch,
                out_ch,
            ));
        }
        if !valid_gain(cp.gain_db) {
            return Err(E::InvalidNumericValue(
                "crosspoint.gain_db",
                format!("{:.2} dB 非法", cp.gain_db),
            ));
        }
        if !pairs.insert((cp.input_channel, cp.output_channel)) {
            return Err(E::DuplicateIdentifier(
                "矩阵交叉点",
                format!("{}->{}", cp.input_channel, cp.output_channel),
            ));
        }
        let lin = db_to_lin(cp.gain_db);
        if lin > 0.0 {
            m_in.insert(cp.input_channel);
            m_out.insert(cp.output_channel);
            out_in
                .entry(cp.output_channel)
                .or_default()
                .push(cp.input_channel);
            *out_sum.entry(cp.output_channel).or_insert(0.0) += lin;
        }
    }
    let (mut loads, mut max_obs) = (Vec::with_capacity(out_ch as usize), 0.0_f64);
    for ch in 0..out_ch {
        let sum = match out_sum.get(&ch) {
            Some(v) => *v,
            None => 0.0,
        };
        if sum > matrix.max_output_gain_linear + 1e-6 {
            return Err(E::MatrixOutputOverload(
                ch,
                sum,
                matrix.max_output_gain_linear,
            ));
        }
        max_obs = max_obs.max(sum);
        let mut ins = match out_in.remove(&ch) {
            Some(v) => v,
            None => Vec::new(),
        };
        ins.sort();
        let hr = if sum <= 1e-12 {
            MAX_GAIN_DB
        } else {
            lin_to_db(matrix.max_output_gain_linear / sum)
        };
        loads.push(ChannelLoadSummary {
            output_channel: ch,
            active_inputs: ins,
            summed_linear_gain: sum,
            peak_headroom_db: hr,
        });
    }
    Ok(MatrixAuditSummary {
        matrix_id: matrix.id.clone(),
        input_channels: in_ch,
        output_channels: out_ch,
        active_crosspoint_count: pairs.len(),
        unmapped_inputs: (0..in_ch).filter(|c| !m_in.contains(c)).collect(),
        unmapped_outputs: (0..out_ch).filter(|c| !m_out.contains(c)).collect(),
        channel_loads: loads,
        max_output_linear_gain: max_obs,
    })
}

fn align_up(v: u16, step: u16) -> u16 {
    if step <= 1 || v % step == 0 {
        v
    } else {
        v.saturating_add(step - v % step)
    }
}

pub fn allocate_app_capture_channels(
    pool: &VirtualBusChannelPoolSpec,
    requests: &[AppCaptureRequest],
) -> Result<AppCaptureAllocationPlan, E> {
    non_empty(&pool.bus_id, "pool.bus_id")?;
    if pool.total_channels == 0
        || pool.total_channels > MAX_VIRTUAL_BUS_CHANNELS
        || pool.reserved_system_channels >= pool.total_channels
        || pool.alignment_step == 0
        || pool.alignment_step > 16
        || pool.max_apps_per_submix == 0
    {
        return Err(E::InvalidNumericValue(
            "pool",
            "虚拟总线通道池配置非法".into(),
        ));
    }
    let mut seen = BTreeSet::new();
    for r in requests {
        non_empty(&r.app_id, "app_id")?;
        non_empty(&r.display_name, "display_name")?;
        if !seen.insert(r.app_id.clone()) {
            return Err(E::DuplicateIdentifier("应用采集请求", r.app_id.clone()));
        }
        if r.process_id == 0
            || (r.isolation_mode != AIM::ExcludeFromSystemMix
                && (r.requested_channels == 0 || r.requested_channels > MAX_VIRTUAL_BUS_CHANNELS))
        {
            return Err(E::InvalidNumericValue(
                "app_request",
                format!("应用 {} PID 或通道数非法", r.app_id),
            ));
        }
    }
    let mut ordered: Vec<&AppCaptureRequest> = requests.iter().collect();
    ordered.sort_by(|a, b| {
        b.priority
            .cmp(&a.priority)
            .then_with(|| a.app_id.cmp(&b.app_id))
    });
    let mut cur = align_up(pool.reserved_system_channels, pool.alignment_step);
    let (mut allocs, mut submix, mut excl, mut reclaimed): (
        Vec<AppChannelAllocation>,
        BTreeMap<String, (u16, u16, u16)>,
        BTreeSet<u32>,
        Vec<String>,
    ) = (Vec::new(), BTreeMap::new(), BTreeSet::new(), Vec::new());
    for r in ordered {
        if r.exclude_from_system_mix || r.isolation_mode == AIM::ExcludeFromSystemMix {
            excl.insert(r.process_id);
        }
        let (start_ch, cnt, iso, exc) = match &r.isolation_mode {
            AIM::ExcludeFromSystemMix => (0, 0, true, true),
            AIM::SharedSubmixGroup(gid) => {
                non_empty(gid, "group_id")?;
                if let Some((st, w, c)) = submix.get_mut(gid) {
                    if *c >= pool.max_apps_per_submix {
                        return Err(E::SubmixGroupFull(gid.clone(), pool.max_apps_per_submix));
                    }
                    if r.requested_channels > *w {
                        return Err(E::ChannelPoolExhausted(
                            r.app_id.clone(),
                            r.requested_channels,
                            *w,
                        ));
                    }
                    *c += 1;
                    (*st, r.requested_channels, false, r.exclude_from_system_mix)
                } else {
                    let blk = align_up(r.requested_channels, pool.alignment_step);
                    if cur.saturating_add(blk) > pool.total_channels {
                        return Err(E::ChannelPoolExhausted(
                            r.app_id.clone(),
                            r.requested_channels,
                            pool.total_channels.saturating_sub(cur),
                        ));
                    }
                    let st = cur;
                    cur = cur.saturating_add(blk);
                    submix.insert(gid.clone(), (st, blk, 1));
                    (st, r.requested_channels, false, r.exclude_from_system_mix)
                }
            }
            AIM::ExclusiveChannelBlock => {
                let blk = align_up(r.requested_channels, pool.alignment_step);
                if cur.saturating_add(blk) > pool.total_channels {
                    let pos = if pool.allow_dynamic_reclaim {
                        allocs.iter().rposition(|a| {
                            a.isolation_mode == AIM::ExclusiveChannelBlock
                                && a.channel_count >= r.requested_channels
                        })
                    } else {
                        None
                    };
                    match pos {
                        Some(p) => {
                            let vic = allocs.remove(p);
                            reclaimed.push(vic.app_id);
                            (
                                vic.start_channel,
                                r.requested_channels,
                                true,
                                r.exclude_from_system_mix,
                            )
                        }
                        None => {
                            return Err(E::ChannelPoolExhausted(
                                r.app_id.clone(),
                                r.requested_channels,
                                pool.total_channels.saturating_sub(cur),
                            ));
                        }
                    }
                } else {
                    let st = cur;
                    cur = cur.saturating_add(blk);
                    (st, r.requested_channels, true, r.exclude_from_system_mix)
                }
            }
        };
        allocs.push(AppChannelAllocation {
            app_id: r.app_id.clone(),
            process_id: r.process_id,
            isolation_mode: r.isolation_mode.clone(),
            start_channel: start_ch,
            channel_count: cnt,
            isolated_from_crosstalk: iso,
            excluded_from_system_mix: exc,
        });
    }
    let mut used_exc = BTreeSet::new();
    let zero_xtalk = allocs
        .iter()
        .filter(|a| a.isolation_mode == AIM::ExclusiveChannelBlock)
        .flat_map(|a| a.start_channel..a.start_channel.saturating_add(a.channel_count))
        .all(|c| used_exc.insert(c));
    allocs.sort_by(|a, b| {
        a.start_channel
            .cmp(&b.start_channel)
            .then_with(|| a.app_id.cmp(&b.app_id))
    });
    Ok(AppCaptureAllocationPlan {
        bus_id: pool.bus_id.clone(),
        backend: pool.backend,
        allocations: allocs,
        excluded_pids_from_system_mix: excl.into_iter().collect(),
        reclaimed_app_ids: reclaimed,
        used_channels: cur,
        remaining_channels: pool.total_channels.saturating_sub(cur),
        zero_crosstalk_verified: zero_xtalk,
    })
}

fn get_dom<'a>(
    map: &BTreeMap<String, &'a ClockDomainSpec>,
    kind: &'static str,
    id: &str,
) -> Result<&'a ClockDomainSpec, E> {
    match map.get(id) {
        Some(d) => Ok(*d),
        None => Err(E::MissingReference(kind, id.into())),
    }
}

pub fn evaluate_async_rate_bridges(
    master_id: &str,
    domains: &[ClockDomainSpec],
    bridges: &[AsyncRateBridgeSpec],
    budget_ms: f64,
) -> Result<EndToEndLatencyContract, E> {
    non_empty(master_id, "master_clock_domain_id")?;
    if !budget_ms.is_finite() || budget_ms <= 0.0 {
        return Err(E::InvalidNumericValue(
            "max_latency_budget_ms",
            "预算须为正有限值".into(),
        ));
    }
    let mut dmap: BTreeMap<String, &ClockDomainSpec> = BTreeMap::new();
    for d in domains {
        non_empty(&d.domain_id, "domain_id")?;
        if dmap.insert(d.domain_id.clone(), d).is_some() {
            return Err(E::DuplicateIdentifier("时钟域", d.domain_id.clone()));
        }
        let ok = (MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&d.nominal_sample_rate_hz)
            && d.buffer_frames > 0
            && d.buffer_frames <= 16_384
            && d.drift_ppm.is_finite()
            && d.drift_ppm.abs() <= MAX_DRIFT_PPM_LIMIT
            && d.jitter_ms.is_finite()
            && (0.0..=50.0).contains(&d.jitter_ms);
        if !ok {
            return Err(E::InvalidNumericValue(
                "clock_domain",
                format!("时钟域 {} 参数越界", d.domain_id),
            ));
        }
    }
    let master = get_dom(&dmap, "主时钟域", master_id)?;
    let (mut seen, mut reports, mut total_ms) =
        (BTreeSet::new(), Vec::with_capacity(bridges.len()), 0.0_f64);
    for b in bridges {
        non_empty(&b.bridge_id, "bridge_id")?;
        if !seen.insert(b.bridge_id.clone()) {
            return Err(E::DuplicateIdentifier("异步桥接", b.bridge_id.clone()));
        }
        let (src, dst) = (
            get_dom(&dmap, "源时钟域", &b.source_domain_id)?,
            get_dom(&dmap, "目标时钟域", &b.target_domain_id)?,
        );
        if !b.target_fill_ratio.is_finite() || !(0.2..=0.8).contains(&b.target_fill_ratio) {
            return Err(E::InvalidNumericValue(
                "target_fill_ratio",
                "水位比须在 0.2..=0.8".into(),
            ));
        }
        let same = src.domain_id == dst.domain_id;
        let (ratio, drift, min_ring, ring_ms, flt_ms, b_ms, pint, pfrac) = if same {
            (1.0, 0.0, 0, 0.0, 0.0, 0.0, 0, 0.0)
        } else {
            let dst_r = f64::from(dst.nominal_sample_rate_hz);
            let drf = (src.drift_ppm - dst.drift_ppm).abs();
            let jit_f = ((src.jitter_ms + dst.jitter_ms) * dst_r / 1000.0).ceil() as u32;
            let drf_f = (drf * 1e-6 * dst_r * 0.5).ceil() as u32;
            let mr = src
                .buffer_frames
                .max(dst.buffer_frames)
                .saturating_add(jit_f * 2)
                .saturating_add(drf_f * 2)
                .saturating_add(b.quality_profile.safety_margin_frames());
            if b.ring_buffer_frames < mr {
                return Err(E::AsyncRingBufferUnderrunRisk(
                    b.bridge_id.clone(),
                    mr,
                    b.ring_buffer_frames,
                ));
            }
            let rm = f64::from(b.ring_buffer_frames) * b.target_fill_ratio * 1000.0 / dst_r;
            let fm = b.quality_profile.fractional_group_delay_samples() * 1000.0 / dst_r;
            let bm = rm + fm;
            let ms = bm * f64::from(master.nominal_sample_rate_hz) / 1000.0;
            let pi = ms.floor() as u32;
            total_ms += bm;
            (
                dst_r / f64::from(src.nominal_sample_rate_hz),
                drf,
                mr,
                rm,
                fm,
                bm,
                pi,
                ms - f64::from(pi),
            )
        };
        reports.push(BridgeLatencyReport {
            bridge_id: b.bridge_id.clone(),
            source_rate_hz: src.nominal_sample_rate_hz,
            target_rate_hz: dst.nominal_sample_rate_hz,
            asrc_bypassed: same,
            nominal_ratio: ratio,
            effective_drift_ppm: drift,
            min_safe_ring_frames: min_ring,
            ring_buffer_latency_ms: ring_ms,
            filter_group_delay_ms: flt_ms,
            total_bridge_latency_ms: b_ms,
            pdc_integer_samples: pint,
            pdc_fractional_residual_samples: pfrac,
        });
    }
    let tsmp = total_ms * f64::from(master.nominal_sample_rate_hz) / 1000.0;
    let tpdc = tsmp.floor() as u32;
    if total_ms > budget_ms + 1e-6 {
        return Err(E::LatencyBudgetExceeded(total_ms, budget_ms));
    }
    Ok(EndToEndLatencyContract {
        master_sample_rate_hz: master.nominal_sample_rate_hz,
        bridge_reports: reports,
        total_pdc_samples: tpdc,
        total_fractional_residual_samples: tsmp - f64::from(tpdc),
        total_latency_ms: total_ms,
        max_latency_budget_ms: budget_ms,
        within_budget: true,
    })
}

fn fnv1a(mut h: u64, bytes: &[u8]) -> u64 {
    for &b in bytes {
        h ^= u64::from(b);
        h = h.wrapping_mul(FNV1A_PRIME);
    }
    h
}

fn push_diag(diags: &mut Vec<RoutingDiagnostic>, severity: DS, code: &str, message: String) {
    diags.push(RoutingDiagnostic {
        severity,
        code: code.into(),
        message,
    });
}

pub fn evaluate_loopback_routing_spec(
    spec: &LoopbackRoutingSpec,
) -> Result<LoopbackRoutingAuditReport, E> {
    non_empty(&spec.spec_id, "spec.spec_id")?;
    let initial_cycles = analyze_routing_cycles(
        &spec.nodes,
        &spec.edges,
        spec.monitor_policy.safe_loop_gain_ceiling_db,
    )?;
    let monitor_plan = evaluate_monitor_protection(
        &spec.nodes,
        &spec.edges,
        &spec.track_monitors,
        &spec.monitor_policy,
    )?;
    let (mut mids, mut matrix_audits) = (BTreeSet::new(), Vec::with_capacity(spec.matrices.len()));
    for m in &spec.matrices {
        if !mids.insert(m.id.clone()) {
            return Err(E::DuplicateIdentifier("通道映射矩阵", m.id.clone()));
        }
        matrix_audits.push(validate_channel_mapping_matrix(m)?);
    }
    let allocation_plan = allocate_app_capture_channels(&spec.channel_pool, &spec.app_requests)?;
    let latency_contract = evaluate_async_rate_bridges(
        &spec.master_clock_domain_id,
        &spec.clock_domains,
        &spec.rate_bridges,
        spec.max_end_to_end_latency_budget_ms,
    )?;
    let mut diagnostics = Vec::new();
    if !initial_cycles.is_acyclic {
        push_diag(
            &mut diagnostics,
            DS::Warning,
            "LOOPBACK_CYCLE_MITIGATED",
            format!(
                "检测到 {} 条环路，已生成 {} 项防护",
                initial_cycles.cycles.len(),
                monitor_plan.actions.len()
            ),
        );
    } else {
        push_diag(
            &mut diagnostics,
            DS::Info,
            "LOOPBACK_GRAPH_ACYCLIC",
            format!(
                "路由无环，共 {} 节点",
                initial_cycles.topological_order.len()
            ),
        );
    }
    for ma in &matrix_audits {
        if !ma.unmapped_inputs.is_empty() || !ma.unmapped_outputs.is_empty() {
            push_diag(
                &mut diagnostics,
                DS::Warning,
                "MATRIX_UNMAPPED_CHANNELS",
                format!("矩阵 {} 存在未映射通道", ma.matrix_id),
            );
        }
    }
    if !allocation_plan.reclaimed_app_ids.is_empty() {
        push_diag(
            &mut diagnostics,
            DS::Warning,
            "APP_CHANNEL_RECLAIMED",
            format!("总线 {} 触发低优先级回收", allocation_plan.bus_id),
        );
    }
    for br in &latency_contract.bridge_reports {
        if br.asrc_bypassed {
            push_diag(
                &mut diagnostics,
                DS::Info,
                "ASRC_SAME_DOMAIN_BYPASS",
                format!("桥接 {} 同域零延迟旁路", br.bridge_id),
            );
        }
    }
    let mut fp = fnv1a(FNV1A_OFFSET_BASIS, spec.spec_id.as_bytes());
    for v in [
        initial_cycles.cycles.len() as u64,
        monitor_plan.actions.len() as u64,
        u64::from(latency_contract.master_sample_rate_hz),
        u64::from(latency_contract.total_pdc_samples),
    ] {
        fp = fnv1a(fp, &v.to_le_bytes());
    }
    for m in &matrix_audits {
        fp = fnv1a(fp, m.matrix_id.as_bytes());
    }
    for a in &allocation_plan.allocations {
        fp = fnv1a(fp, a.app_id.as_bytes());
    }
    let audit_fingerprint = fp;
    Ok(LoopbackRoutingAuditReport {
        spec_id: spec.spec_id.clone(),
        initial_cycles,
        monitor_plan,
        matrix_audits,
        allocation_plan,
        latency_contract,
        diagnostics,
        audit_fingerprint,
    })
}

#[cfg(test)]
mod tests;
