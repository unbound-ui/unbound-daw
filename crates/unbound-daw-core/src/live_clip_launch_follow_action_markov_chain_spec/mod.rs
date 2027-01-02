use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::error::Error;
use std::fmt::{self, Display, Formatter, Write as FmtWrite};

const DEFAULT_PPQN: u64 = 960;
const DEFAULT_MAX_CHAIN_DEPTH: u32 = 32;
const DEFAULT_MAX_SAME_TICK_HOPS: u32 = 8;
const WEIGHT_SCALE_BPS: u64 = 10_000;
const ZERO_PROB: RationalProb = RationalProb {
    numerator: 0,
    denominator: 1,
};
const ONE_PROB: RationalProb = RationalProb {
    numerator: 1,
    denominator: 1,
};

pub fn default_ppqn() -> u64 {
    DEFAULT_PPQN
}

pub fn default_max_chain_depth() -> u32 {
    DEFAULT_MAX_CHAIN_DEPTH
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MarkovSpecError {
    InvalidPpqn(u64),
    InvalidTimeSignature(u8, u8),
    EmptyTrackDeck,
    ZeroClipLength(u32),
    InvalidFollowWeightSum(u32),
    InvalidJumpTarget(u32, u32),
    UnknownSlot(u32),
    InvalidGuardrailLimit(&'static str),
    TickOverflow(&'static str),
    SimulationStepLimitZero,
    UnsortedManualPreemption(u64, u64),
}

impl Display for MarkovSpecError {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPpqn(p) => write!(f, "每拍脉冲数无效（{p}）"),
            Self::InvalidTimeSignature(n, d) => write!(f, "拍号无效（{n}/{d}）"),
            Self::EmptyTrackDeck => write!(f, "片段槽位列表为空"),
            Self::ZeroClipLength(id) => write!(f, "槽位 #{id} 长度不能为 0"),
            Self::InvalidFollowWeightSum(id) => write!(f, "槽位 #{id} 通道权重之和不能为 0"),
            Self::InvalidJumpTarget(a, b) => write!(f, "槽位 #{a} 跳转目标槽位 #{b} 不存在"),
            Self::UnknownSlot(id) => write!(f, "未找到片段槽位 #{id}"),
            Self::InvalidGuardrailLimit(k) => write!(f, "{k}护栏阈值必须大于 0"),
            Self::TickOverflow(ctx) => write!(f, "脉冲计算溢出：{ctx}"),
            Self::SimulationStepLimitZero => write!(f, "演进仿真最大步数必须大于 0"),
            Self::UnsortedManualPreemption(a, b) => write!(f, "手动抢占未升序：{a}->{b}"),
        }
    }
}

impl Error for MarkovSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct TimeSignature {
    pub beats_per_bar: u8,
    pub beat_unit: u8,
}

impl TimeSignature {
    pub fn new(beats_per_bar: u8, beat_unit: u8) -> Result<Self, MarkovSpecError> {
        if beats_per_bar == 0 || !matches!(beat_unit, 1 | 2 | 4 | 8 | 16) {
            return Err(MarkovSpecError::InvalidTimeSignature(
                beats_per_bar,
                beat_unit,
            ));
        }
        Ok(Self {
            beats_per_bar,
            beat_unit,
        })
    }

    pub fn common_four_four() -> Self {
        Self {
            beats_per_bar: 4,
            beat_unit: 4,
        }
    }

    pub fn bar_ticks(&self, ppqn: u64) -> Result<u64, MarkovSpecError> {
        if ppqn == 0 || !ppqn.is_multiple_of(4) {
            return Err(MarkovSpecError::InvalidPpqn(ppqn));
        }
        let whole = ppqn
            .checked_mul(4)
            .ok_or(MarkovSpecError::TickOverflow("全音符"))?;
        (whole / u64::from(self.beat_unit))
            .checked_mul(u64::from(self.beats_per_bar))
            .ok_or(MarkovSpecError::TickOverflow("单小节"))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LaunchQuantization {
    Immediate,
    Sixteenth,
    Quarter,
    OneBar,
    FourBars,
}

impl LaunchQuantization {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Immediate => "立即触发",
            Self::Sixteenth => "1/16 量化网格",
            Self::Quarter => "1/4 拍量化网格",
            Self::OneBar => "1 小节量化网格",
            Self::FourBars => "4 小节量化网格",
        }
    }

    pub fn grid_step_ticks(&self, ppqn: u64, sig: TimeSignature) -> Result<u64, MarkovSpecError> {
        if ppqn == 0 || !ppqn.is_multiple_of(4) {
            return Err(MarkovSpecError::InvalidPpqn(ppqn));
        }
        match self {
            Self::Immediate => Ok(0),
            Self::Sixteenth => Ok(ppqn / 4),
            Self::Quarter => Ok(ppqn),
            Self::OneBar => sig.bar_ticks(ppqn),
            Self::FourBars => sig
                .bar_ticks(ppqn)?
                .checked_mul(4)
                .ok_or(MarkovSpecError::TickOverflow("四小节")),
        }
    }

    pub fn align_tick(
        &self,
        now: u64,
        ppqn: u64,
        sig: TimeSignature,
    ) -> Result<u64, MarkovSpecError> {
        let step = self.grid_step_ticks(ppqn, sig)?;
        if step == 0 || now.is_multiple_of(step) {
            return Ok(now);
        }
        now.checked_add(step - (now % step))
            .ok_or(MarkovSpecError::TickOverflow("量化对齐"))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PhaseContinuationMode {
    ResetToStart,
    Legato,
}

impl PhaseContinuationMode {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::ResetToStart => "从头复位播放",
            Self::Legato => "连奏相位延续",
        }
    }

    pub fn compute_start_phase(&self, departing: u64, target_len: u64) -> u64 {
        match self {
            Self::ResetToStart => 0,
            Self::Legato if target_len > 0 => departing % target_len,
            Self::Legato => 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FollowActionKind {
    NoAction,
    PlayNext,
    PlayPrev,
    PlayFirst,
    PlayLast,
    PlayAny,
    PlayOther,
    Stop,
    JumpTo(u32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FollowChannel {
    ChannelA,
    ChannelB,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DualChannelFollowAction {
    pub enabled: bool,
    pub follow_after_ticks: u64,
    pub action_a: FollowActionKind,
    pub weight_a: u32,
    pub action_b: FollowActionKind,
    pub weight_b: u32,
    pub quantization_override: Option<LaunchQuantization>,
    pub phase_mode_override: Option<PhaseContinuationMode>,
}

impl DualChannelFollowAction {
    pub fn disabled() -> Self {
        Self {
            enabled: false,
            ..Self::new(
                0,
                FollowActionKind::NoAction,
                0,
                FollowActionKind::NoAction,
                0,
            )
        }
    }

    pub fn new(
        after: u64,
        action_a: FollowActionKind,
        weight_a: u32,
        action_b: FollowActionKind,
        weight_b: u32,
    ) -> Self {
        Self {
            enabled: true,
            follow_after_ticks: after,
            action_a,
            weight_a,
            action_b,
            weight_b,
            quantization_override: None,
            phase_mode_override: None,
        }
    }

    pub fn total_weight(&self) -> u64 {
        u64::from(self.weight_a) + u64::from(self.weight_b)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipSlotSpec {
    pub slot_id: u32,
    pub name: String,
    pub length_ticks: u64,
    pub launch_quantization: LaunchQuantization,
    pub phase_mode: PhaseContinuationMode,
    pub follow_action: DualChannelFollowAction,
}

impl ClipSlotSpec {
    pub fn validate(&self) -> Result<(), MarkovSpecError> {
        if self.length_ticks == 0 {
            return Err(MarkovSpecError::ZeroClipLength(self.slot_id));
        }
        if self.follow_action.enabled && self.follow_action.total_weight() == 0 {
            return Err(MarkovSpecError::InvalidFollowWeightSum(self.slot_id));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DeterministicPrng {
    state: u64,
}

impl DeterministicPrng {
    pub fn from_seed(seed: u64) -> Self {
        Self { state: seed }
    }

    pub fn current_state(&self) -> u64 {
        self.state
    }

    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    pub fn next_bounded(&mut self, bound: u64) -> u64 {
        if bound <= 1 {
            return 0;
        }
        let threshold = (u64::MAX - bound + 1) % bound;
        loop {
            let v = self.next_u64();
            if v >= threshold {
                return v % bound;
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MarkovState {
    PlayingClip(u32),
    Stopped,
}

impl MarkovState {
    pub fn label_zh(&self) -> String {
        match self {
            Self::PlayingClip(id) => format!("播放槽位 #{id}"),
            Self::Stopped => "已停止".to_string(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct RationalProb {
    pub numerator: u64,
    pub denominator: u64,
}

impl RationalProb {
    pub fn new_reduced(num: u64, den: u64) -> Self {
        if num == 0 || den == 0 {
            return ZERO_PROB;
        }
        let d = gcd_u128(u128::from(num), u128::from(den)) as u64;
        Self {
            numerator: num / d,
            denominator: den / d,
        }
    }

    pub fn add_prob(&self, other: &Self) -> Self {
        if self.numerator == 0 {
            return *other;
        }
        if other.numerator == 0 {
            return *self;
        }
        let (a, b, c, d) = (
            u128::from(self.numerator),
            u128::from(self.denominator),
            u128::from(other.numerator),
            u128::from(other.denominator),
        );
        let (num, den) = (a * d + c * b, b * d);
        let g = gcd_u128(num, den);
        Self {
            numerator: (num / g) as u64,
            denominator: (den / g) as u64,
        }
    }

    pub fn to_bps(&self) -> u32 {
        if self.numerator == 0 || self.denominator == 0 {
            return 0;
        }
        let (num, den) = (
            u128::from(self.numerator) * u128::from(WEIGHT_SCALE_BPS),
            u128::from(self.denominator),
        );
        ((num + den / 2) / den).min(u128::from(WEIGHT_SCALE_BPS)) as u32
    }
}

fn gcd_u128(mut a: u128, mut b: u128) -> u128 {
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a.max(1)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MarkovTransitionMatrix {
    pub rows: BTreeMap<MarkovState, BTreeMap<MarkovState, RationalProb>>,
}

impl MarkovTransitionMatrix {
    pub fn transition_prob(&self, from: MarkovState, to: MarkovState) -> RationalProb {
        self.rows
            .get(&from)
            .and_then(|r| r.get(&to))
            .copied()
            .unwrap_or(ZERO_PROB)
    }

    pub fn row_sum_bps(&self, from: MarkovState) -> u32 {
        self.rows.get(&from).map_or(0, |r| {
            r.values().fold(ZERO_PROB, |a, p| a.add_prob(p)).to_bps()
        })
    }

    pub fn outgoing_states(&self, from: MarkovState) -> BTreeSet<MarkovState> {
        self.rows.get(&from).map_or_else(BTreeSet::new, |r| {
            r.iter()
                .filter(|(_, p)| p.numerator > 0)
                .map(|(&s, _)| s)
                .collect()
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DiagnosticSeverity {
    Info,
    Warning,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GraphDiagnostic {
    pub severity: DiagnosticSeverity,
    pub code: &'static str,
    pub message_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GraphAnalysisReport {
    pub entry_slots: BTreeSet<u32>,
    pub reachable_slots: BTreeSet<u32>,
    pub unreachable_slots: BTreeSet<u32>,
    pub dead_loop_sccs: Vec<BTreeSet<u32>>,
    pub zero_tick_cycle_slots: BTreeSet<u32>,
    pub can_reach_stop: BTreeSet<u32>,
    pub diagnostics: Vec<GraphDiagnostic>,
}

impl GraphAnalysisReport {
    pub fn has_blocking_issues(&self) -> bool {
        !self.zero_tick_cycle_slots.is_empty()
            || self
                .diagnostics
                .iter()
                .any(|d| d.severity == DiagnosticSeverity::Error)
    }

    pub fn render_report_zh(&self) -> String {
        let (e, r, u) = (
            self.entry_slots.len(),
            self.reachable_slots.len(),
            self.unreachable_slots.len(),
        );
        let (dl, zc, st) = (
            self.dead_loop_sccs.len(),
            self.zero_tick_cycle_slots.len(),
            self.can_reach_stop.len(),
        );
        let mut out = format!(
            "状态图诊断：入口 {e}，可达 {r}，不可达 {u}，封闭死循环 {dl}，零脉冲环 {zc}，可停机 {st}。\n"
        );
        for d in &self.diagnostics {
            let sev = match d.severity {
                DiagnosticSeverity::Info => "提示",
                DiagnosticSeverity::Warning => "警告",
                DiagnosticSeverity::Error => "错误",
            };
            let _ = writeln!(out, "[{sev}][{}] {}", d.code, d.message_zh);
        }
        out
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum GuardrailAction {
    StopTrack,
    HoldCurrentClip,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ManualPreemptionPolicy {
    CancelPendingAndQuantize,
    ImmediateOverride,
    DeferUntilQuantizedBoundary,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ManualPreemptionCommand {
    pub request_tick: u64,
    pub target: MarkovState,
    pub policy: ManualPreemptionPolicy,
    pub quantization: LaunchQuantization,
    pub phase_mode: PhaseContinuationMode,
    pub reason_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MarkovEngineConfig {
    pub ppqn: u64,
    pub time_signature: TimeSignature,
    pub max_chain_depth: u32,
    pub max_same_tick_hops: u32,
    pub guardrail_action: GuardrailAction,
    pub wrap_around_edges: bool,
}

impl MarkovEngineConfig {
    pub fn default_live() -> Self {
        Self {
            ppqn: DEFAULT_PPQN,
            time_signature: TimeSignature::common_four_four(),
            max_chain_depth: DEFAULT_MAX_CHAIN_DEPTH,
            max_same_tick_hops: DEFAULT_MAX_SAME_TICK_HOPS,
            guardrail_action: GuardrailAction::StopTrack,
            wrap_around_edges: true,
        }
    }

    pub fn validate(&self) -> Result<(), MarkovSpecError> {
        self.time_signature.bar_ticks(self.ppqn)?;
        TimeSignature::new(
            self.time_signature.beats_per_bar,
            self.time_signature.beat_unit,
        )?;
        if self.max_chain_depth == 0 {
            return Err(MarkovSpecError::InvalidGuardrailLimit("最大连跳深度"));
        }
        if self.max_same_tick_hops == 0 {
            return Err(MarkovSpecError::InvalidGuardrailLimit("同拍连跳深度"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipDeckSpec {
    pub config: MarkovEngineConfig,
    pub slots: BTreeMap<u32, ClipSlotSpec>,
}

impl ClipDeckSpec {
    pub fn new(config: MarkovEngineConfig) -> Result<Self, MarkovSpecError> {
        config.validate()?;
        Ok(Self {
            config,
            slots: BTreeMap::new(),
        })
    }

    pub fn insert_slot(&mut self, slot: ClipSlotSpec) -> Result<(), MarkovSpecError> {
        slot.validate()?;
        self.slots.insert(slot.slot_id, slot);
        Ok(())
    }

    pub fn validate(&self) -> Result<(), MarkovSpecError> {
        self.config.validate()?;
        if self.slots.is_empty() {
            return Err(MarkovSpecError::EmptyTrackDeck);
        }
        for (&id, slot) in &self.slots {
            slot.validate()?;
            let fa = &slot.follow_action;
            if !fa.enabled {
                continue;
            }
            for (act, w) in [(fa.action_a, fa.weight_a), (fa.action_b, fa.weight_b)] {
                if w > 0
                    && let FollowActionKind::JumpTo(t) = act
                    && !self.slots.contains_key(&t)
                {
                    return Err(MarkovSpecError::InvalidJumpTarget(id, t));
                }
            }
        }
        Ok(())
    }

    fn resolve_targets(&self, curr: u32, action: FollowActionKind) -> Vec<MarkovState> {
        use FollowActionKind::*;
        use MarkovState::{PlayingClip, Stopped};
        let ids: Vec<u32> = self.slots.keys().copied().collect();
        let Some(pos) = ids.iter().position(|&id| id == curr) else {
            return vec![Stopped];
        };
        let n = ids.len();
        match action {
            NoAction => vec![PlayingClip(curr)],
            Stop => vec![Stopped],
            PlayFirst => vec![PlayingClip(ids[0])],
            PlayLast => vec![PlayingClip(ids[n - 1])],
            PlayNext if pos + 1 < n => vec![PlayingClip(ids[pos + 1])],
            PlayNext if self.config.wrap_around_edges => vec![PlayingClip(ids[0])],
            PlayNext => vec![Stopped],
            PlayPrev if pos > 0 => vec![PlayingClip(ids[pos - 1])],
            PlayPrev if self.config.wrap_around_edges => vec![PlayingClip(ids[n - 1])],
            PlayPrev => vec![Stopped],
            PlayAny => ids.into_iter().map(PlayingClip).collect(),
            PlayOther => {
                let others: Vec<_> = ids
                    .into_iter()
                    .filter(|&x| x != curr)
                    .map(PlayingClip)
                    .collect();
                if others.is_empty() {
                    vec![PlayingClip(curr)]
                } else {
                    others
                }
            }
            JumpTo(t) if self.slots.contains_key(&t) => vec![PlayingClip(t)],
            JumpTo(_) => vec![Stopped],
        }
    }

    pub fn build_transition_matrix(&self) -> Result<MarkovTransitionMatrix, MarkovSpecError> {
        self.validate()?;
        let mut rows: BTreeMap<MarkovState, BTreeMap<MarkovState, RationalProb>> = BTreeMap::new();
        for (&id, slot) in &self.slots {
            let from = MarkovState::PlayingClip(id);
            let mut row: BTreeMap<MarkovState, RationalProb> = BTreeMap::new();
            let fa = &slot.follow_action;
            if !fa.enabled {
                row.insert(from, ONE_PROB);
                rows.insert(from, row);
                continue;
            }
            let total_w = fa.total_weight();
            for (act, w) in [
                (fa.action_a, u64::from(fa.weight_a)),
                (fa.action_b, u64::from(fa.weight_b)),
            ] {
                if w == 0 {
                    continue;
                }
                let targets = self.resolve_targets(id, act);
                let den = total_w
                    .checked_mul(targets.len() as u64)
                    .ok_or(MarkovSpecError::TickOverflow("分母"))?;
                let p = RationalProb::new_reduced(w, den);
                for t in targets {
                    let e = row.entry(t).or_insert(ZERO_PROB);
                    *e = e.add_prob(&p);
                }
            }
            rows.insert(from, row);
        }
        rows.insert(
            MarkovState::Stopped,
            BTreeMap::from([(MarkovState::Stopped, ONE_PROB)]),
        );
        Ok(MarkovTransitionMatrix { rows })
    }

    pub fn analyze_graph(
        &self,
        entry_slots: &[u32],
    ) -> Result<GraphAnalysisReport, MarkovSpecError> {
        let matrix = self.build_transition_matrix()?;
        let mut entry_set = BTreeSet::new();
        for &id in entry_slots {
            if !self.slots.contains_key(&id) {
                return Err(MarkovSpecError::UnknownSlot(id));
            }
            entry_set.insert(id);
        }
        let mut reachable = entry_set.clone();
        let mut q: VecDeque<u32> = entry_set.iter().copied().collect();
        while let Some(curr) = q.pop_front() {
            for next in matrix.outgoing_states(MarkovState::PlayingClip(curr)) {
                if let MarkovState::PlayingClip(nid) = next
                    && reachable.insert(nid)
                {
                    q.push_back(nid);
                }
            }
        }
        let all: BTreeSet<u32> = self.slots.keys().copied().collect();
        let unreachable: BTreeSet<u32> = all.difference(&reachable).copied().collect();
        let can_reach_stop = compute_stop_reachable(&matrix);
        let dead_loop_sccs = compute_dead_loop_sccs(&all, &matrix);
        let zero_tick_cycle_slots = self.detect_zero_tick_cycles(&matrix);

        use DiagnosticSeverity::{Error as E, Info as I, Warning as W};
        let fmt_ids = |s: &BTreeSet<u32>| {
            s.iter()
                .map(|id| format!("#{id}"))
                .collect::<Vec<_>>()
                .join("、")
        };
        let mut diagnostics = Vec::new();
        for &id in &unreachable {
            diagnostics.push(diag(
                W,
                "UNREACHABLE_CLIP_SLOT",
                format!("槽位 #{id} 从入口不可达，自动跟随不会触发"),
            ));
        }
        for scc in &dead_loop_sccs {
            let msg = format!("检测到封闭死循环分量 {{{}}}，无停机或逃逸边", fmt_ids(scc));
            diagnostics.push(diag(W, "DEAD_LOOP_CLOSED_SCC", msg));
        }
        if !zero_tick_cycle_slots.is_empty() {
            let msg = format!(
                "检测到零脉冲立即连跳环 {{{}}}",
                fmt_ids(&zero_tick_cycle_slots)
            );
            diagnostics.push(diag(E, "ZERO_TICK_IMMEDIATE_CYCLE", msg));
        }
        if diagnostics.is_empty() {
            diagnostics.push(diag(
                I,
                "MARKOV_GRAPH_HEALTHY",
                "状态图检测通过：全部槽位可达且无封闭死循环与零脉冲环".into(),
            ));
        }
        Ok(GraphAnalysisReport {
            entry_slots: entry_set,
            reachable_slots: reachable,
            unreachable_slots: unreachable,
            dead_loop_sccs,
            zero_tick_cycle_slots,
            can_reach_stop,
            diagnostics,
        })
    }

    fn detect_zero_tick_cycles(&self, matrix: &MarkovTransitionMatrix) -> BTreeSet<u32> {
        let mut adj: BTreeMap<u32, BTreeSet<u32>> = BTreeMap::new();
        for (&id, slot) in &self.slots {
            let fa = &slot.follow_action;
            let q = fa.quantization_override.unwrap_or(slot.launch_quantization);
            let noop = fa.action_a == FollowActionKind::NoAction
                && fa.action_b == FollowActionKind::NoAction;
            if fa.enabled
                && fa.follow_after_ticks == 0
                && q == LaunchQuantization::Immediate
                && !noop
            {
                let ts = matrix
                    .outgoing_states(MarkovState::PlayingClip(id))
                    .into_iter()
                    .filter_map(|s| {
                        if let MarkovState::PlayingClip(t) = s {
                            Some(t)
                        } else {
                            None
                        }
                    })
                    .collect();
                adj.insert(id, ts);
            }
        }
        let mut result = BTreeSet::new();
        for &start in adj.keys() {
            let mut seen = BTreeSet::new();
            let mut q = VecDeque::from([start]);
            while let Some(curr) = q.pop_front() {
                for &h in adj.get(&curr).into_iter().flatten() {
                    if h == start {
                        result.insert(start);
                        q.clear();
                        break;
                    }
                    if seen.insert(h) {
                        q.push_back(h);
                    }
                }
            }
        }
        result
    }
}

fn compute_stop_reachable(matrix: &MarkovTransitionMatrix) -> BTreeSet<u32> {
    let mut rev: BTreeMap<MarkovState, BTreeSet<MarkovState>> = BTreeMap::new();
    for (&from, targets) in &matrix.rows {
        for (&to, prob) in targets {
            if prob.numerator > 0 {
                rev.entry(to).or_default().insert(from);
            }
        }
    }
    let mut seen = BTreeSet::from([MarkovState::Stopped]);
    let mut q = VecDeque::from([MarkovState::Stopped]);
    while let Some(st) = q.pop_front() {
        for &p in rev.get(&st).into_iter().flatten() {
            if seen.insert(p) {
                q.push_back(p);
            }
        }
    }
    seen.into_iter()
        .filter_map(|s| match s {
            MarkovState::PlayingClip(id) => Some(id),
            MarkovState::Stopped => None,
        })
        .collect()
}

type TarjanState = (
    u32,
    BTreeMap<u32, u32>,
    BTreeMap<u32, u32>,
    Vec<u32>,
    BTreeSet<u32>,
    Vec<BTreeSet<u32>>,
);

fn compute_dead_loop_sccs(
    all: &BTreeSet<u32>,
    matrix: &MarkovTransitionMatrix,
) -> Vec<BTreeSet<u32>> {
    let mut ctx = (
        0u32,
        BTreeMap::new(),
        BTreeMap::new(),
        Vec::new(),
        BTreeSet::new(),
        Vec::new(),
    );
    for &n in all {
        if !ctx.1.contains_key(&n) {
            tarjan_visit(n, matrix, &mut ctx);
        }
    }
    let mut dead = Vec::new();
    for scc in ctx.5 {
        let (mut has_in, mut has_out) = (false, false);
        for &node in &scc {
            for target in matrix.outgoing_states(MarkovState::PlayingClip(node)) {
                match target {
                    MarkovState::PlayingClip(t) if scc.contains(&t) => has_in = true,
                    _ => has_out = true,
                }
            }
        }
        if has_in && !has_out {
            dead.push(scc);
        }
    }
    dead
}

fn tarjan_visit(v: u32, matrix: &MarkovTransitionMatrix, ctx: &mut TarjanState) {
    let cur = ctx.0;
    ctx.0 += 1;
    ctx.1.insert(v, cur);
    ctx.2.insert(v, cur);
    ctx.3.push(v);
    ctx.4.insert(v);
    for target in matrix.outgoing_states(MarkovState::PlayingClip(v)) {
        let MarkovState::PlayingClip(w) = target else {
            continue;
        };
        if !ctx.1.contains_key(&w) {
            tarjan_visit(w, matrix, ctx);
            let lv = ctx.2.get(&v).copied().unwrap_or(cur);
            let lw = ctx.2.get(&w).copied().unwrap_or(cur);
            ctx.2.insert(v, lv.min(lw));
        } else if ctx.4.contains(&w) {
            let lv = ctx.2.get(&v).copied().unwrap_or(cur);
            let iw = ctx.1.get(&w).copied().unwrap_or(cur);
            ctx.2.insert(v, lv.min(iw));
        }
    }
    if ctx.2.get(&v) == ctx.1.get(&v) {
        let mut scc = BTreeSet::new();
        while let Some(m) = ctx.3.pop() {
            ctx.4.remove(&m);
            scc.insert(m);
            if m == v {
                break;
            }
        }
        ctx.5.push(scc);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TransitionTrigger {
    InitialLaunch,
    FollowAction,
    ManualPreemption,
    ChainDepthGuardrail,
    SameTickHopGuardrail,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrajectoryStep {
    pub step_index: usize,
    pub request_tick: u64,
    pub effective_tick: u64,
    pub from_state: MarkovState,
    pub to_state: MarkovState,
    pub trigger: TransitionTrigger,
    pub chosen_channel: Option<FollowChannel>,
    pub chosen_action: Option<FollowActionKind>,
    pub quantization: LaunchQuantization,
    pub phase_mode: PhaseContinuationMode,
    pub start_phase_ticks: u64,
    pub chain_depth_after: u32,
    pub canceled_pending_follow: bool,
    pub note_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrajectoryReplayReport {
    pub seed: u64,
    pub initial_slot: u32,
    pub final_state: MarkovState,
    pub final_tick: u64,
    pub total_steps: usize,
    pub follow_transitions: u64,
    pub manual_preemptions: u64,
    pub guardrail_triggers: u64,
    pub max_observed_chain_depth: u32,
    pub clip_visit_counts: BTreeMap<u32, u64>,
    pub transition_counts: BTreeMap<(MarkovState, MarkovState), u64>,
    pub steps: Vec<TrajectoryStep>,
    pub diagnostics: Vec<GraphDiagnostic>,
}

impl TrajectoryReplayReport {
    pub fn render_summary_zh(&self) -> String {
        let fs = self.final_state.label_zh();
        let mut out = format!(
            "演进轨迹重放报告（种子={}，初始=#{}）：步数={}，终态={fs}，终态时刻={}，跟随={}，抢占={}，护栏={}，最大连跳={}。\n",
            self.seed,
            self.initial_slot,
            self.total_steps,
            self.final_tick,
            self.follow_transitions,
            self.manual_preemptions,
            self.guardrail_triggers,
            self.max_observed_chain_depth
        );
        use TransitionTrigger::*;
        for s in &self.steps {
            let trig = match s.trigger {
                InitialLaunch => "初始触发",
                FollowAction => "自动跟随",
                ManualPreemption => "手动抢占",
                ChainDepthGuardrail => "连跳护栏",
                SameTickHopGuardrail => "同拍护栏",
            };
            let (i, rq, ef) = (s.step_index, s.request_tick, s.effective_tick);
            let (fr, to, ph, dp) = (
                s.from_state.label_zh(),
                s.to_state.label_zh(),
                s.start_phase_ticks,
                s.chain_depth_after,
            );
            let _ = writeln!(
                out,
                "#{i:02} [{rq}->{ef}] {fr}->{to} | {trig} | 相位={ph} | 连跳={dp} | {}",
                s.note_zh
            );
        }
        out
    }
}

#[derive(Debug, Clone)]
pub struct LiveFollowActionEngine {
    deck: ClipDeckSpec,
    seed: u64,
}

impl LiveFollowActionEngine {
    pub fn new(deck: ClipDeckSpec, seed: u64) -> Result<Self, MarkovSpecError> {
        deck.validate()?;
        Ok(Self { deck, seed })
    }

    pub fn simulate(
        &mut self,
        initial_slot: u32,
        max_steps: usize,
        manual_commands: &[ManualPreemptionCommand],
    ) -> Result<TrajectoryReplayReport, MarkovSpecError> {
        use MarkovState::{PlayingClip, Stopped};
        if max_steps == 0 {
            return Err(MarkovSpecError::SimulationStepLimitZero);
        }
        self.deck.validate()?;
        let init = self
            .deck
            .slots
            .get(&initial_slot)
            .ok_or(MarkovSpecError::UnknownSlot(initial_slot))?;
        for w in manual_commands.windows(2) {
            if w[1].request_tick < w[0].request_tick {
                return Err(MarkovSpecError::UnsortedManualPreemption(
                    w[0].request_tick,
                    w[1].request_tick,
                ));
            }
        }
        for c in manual_commands {
            if let PlayingClip(id) = c.target
                && !self.deck.slots.contains_key(&id)
            {
                return Err(MarkovSpecError::UnknownSlot(id));
            }
        }

        let cfg = &self.deck.config;
        let m_tick = |t: u64, c: &ManualPreemptionCommand| -> Result<u64, MarkovSpecError> {
            let b = c.request_tick.max(t);
            if c.policy == ManualPreemptionPolicy::ImmediateOverride {
                Ok(b)
            } else {
                c.quantization.align_tick(b, cfg.ppqn, cfg.time_signature)
            }
        };
        let c_phase =
            |to: MarkovState, eff: u64, ent: u64, ep: u64, m: PhaseContinuationMode| -> u64 {
                let PlayingClip(tid) = to else {
                    return 0;
                };
                self.deck.slots.get(&tid).map_or(0, |t| {
                    m.compute_start_phase(
                        ep.saturating_add(eff.saturating_sub(ent)),
                        t.length_ticks,
                    )
                })
            };
        let mut prng = DeterministicPrng::from_seed(self.seed);
        let (mut state, mut tick, mut entered, mut entry_phase) =
            (PlayingClip(initial_slot), 0u64, 0u64, 0u64);
        let (mut hops, mut same_hops, mut last_tick, mut paused) = (0u32, 0u32, Some(0u64), false);
        let mut visits = BTreeMap::from([(initial_slot, 1u64)]);
        let mut trans = BTreeMap::from([((Stopped, state), 1u64)]);
        let mut diagnostics = Vec::new();
        let (mut follow_n, mut manual_n, mut guard_n, mut max_depth) = (0u64, 0u64, 0u64, 0u32);
        let mut steps = vec![TrajectoryStep {
            step_index: 0,
            request_tick: 0,
            effective_tick: 0,
            from_state: Stopped,
            to_state: state,
            trigger: TransitionTrigger::InitialLaunch,
            chosen_channel: None,
            chosen_action: None,
            quantization: init.launch_quantization,
            phase_mode: init.phase_mode,
            start_phase_ticks: 0,
            chain_depth_after: 0,
            canceled_pending_follow: false,
            note_zh: format!("初始启动「{}」（槽位 #{initial_slot}）", init.name),
        }];

        let mut cursor = 0usize;
        while steps.len() < max_steps {
            let pending = pending_follow(&self.deck, state, tick, entered, paused)?;
            let next_cmd = manual_commands.get(cursor);
            let run_manual = match (pending, next_cmd) {
                (None, None) => break,
                (None, Some(_)) => true,
                (Some(_), None) => false,
                (Some((_, f_eff, _)), Some(c)) => {
                    let m_eff = m_tick(tick, c)?;
                    match c.policy {
                        ManualPreemptionPolicy::ImmediateOverride
                        | ManualPreemptionPolicy::CancelPendingAndQuantize => {
                            c.request_tick <= f_eff
                        }
                        ManualPreemptionPolicy::DeferUntilQuantizedBoundary => {
                            c.request_tick <= f_eff && m_eff <= f_eff
                        }
                    }
                }
            };

            let from = state;
            let (req, eff, to, trigger, ch_opt, act_opt, quant, pmode, phase, canceled, note) =
                if run_manual {
                    let Some(c) = manual_commands.get(cursor) else {
                        break;
                    };
                    let eff = m_tick(tick, c)?;
                    let phase = c_phase(c.target, eff, entered, entry_phase, c.phase_mode);
                    (state, tick, entered, entry_phase) = (c.target, eff, eff, phase);
                    (hops, same_hops, last_tick, paused) = (0, 0, Some(eff), false);
                    manual_n += 1;
                    cursor += 1;
                    let reason = if c.reason_zh.is_empty() {
                        "现场手动触发"
                    } else {
                        &c.reason_zh
                    };
                    let note = format!("{reason}（连跳归零）");
                    let trig = TransitionTrigger::ManualPreemption;
                    (
                        c.request_tick,
                        eff,
                        c.target,
                        trig,
                        None,
                        None,
                        c.quantization,
                        c.phase_mode,
                        phase,
                        pending.is_some(),
                        note,
                    )
                } else {
                    let Some((raw_f, f_eff, f_quant)) = pending else {
                        break;
                    };
                    let PlayingClip(curr_id) = state else {
                        break;
                    };
                    let slot = self
                        .deck
                        .slots
                        .get(&curr_id)
                        .ok_or(MarkovSpecError::UnknownSlot(curr_id))?;
                    let same_hit = last_tick == Some(f_eff) && same_hops >= cfg.max_same_tick_hops;
                    if same_hit || hops >= cfg.max_chain_depth {
                        let (trig, code, prefix) = if same_hit {
                            (
                                TransitionTrigger::SameTickHopGuardrail,
                                "GUARDRAIL_SAME_TICK_HOP_LIMIT",
                                format!("同拍连跳达上限 {}", cfg.max_same_tick_hops),
                            )
                        } else {
                            (
                                TransitionTrigger::ChainDepthGuardrail,
                                "GUARDRAIL_MAX_CHAIN_DEPTH",
                                format!("连续跟随达上限 {}", cfg.max_chain_depth),
                            )
                        };
                        let (to, act_zh) = match cfg.guardrail_action {
                            GuardrailAction::StopTrack => (Stopped, "停止轨道"),
                            GuardrailAction::HoldCurrentClip => (from, "保持当前片段"),
                        };
                        let note = format!("{prefix}，执行：{act_zh}");
                        diagnostics.push(diag(DiagnosticSeverity::Warning, code, note.clone()));
                        (state, tick, last_tick, paused) = (to, f_eff, Some(f_eff), true);
                        guard_n += 1;
                        (
                            raw_f,
                            f_eff,
                            to,
                            trig,
                            None,
                            None,
                            f_quant,
                            slot.phase_mode,
                            0,
                            false,
                            note,
                        )
                    } else {
                        let fa = &slot.follow_action;
                        let (ch, act) =
                            if prng.next_bounded(fa.total_weight()) < u64::from(fa.weight_a) {
                                (FollowChannel::ChannelA, fa.action_a)
                            } else {
                                (FollowChannel::ChannelB, fa.action_b)
                            };
                        let cands = self.deck.resolve_targets(curr_id, act);
                        let to = if cands.len() <= 1 {
                            cands.first().copied().unwrap_or(Stopped)
                        } else {
                            cands
                                .get(prng.next_bounded(cands.len() as u64) as usize)
                                .copied()
                                .unwrap_or(Stopped)
                        };
                        let pmode = fa.phase_mode_override.unwrap_or(slot.phase_mode);
                        let phase = c_phase(to, f_eff, entered, entry_phase, pmode);
                        same_hops = if last_tick == Some(f_eff) {
                            same_hops + 1
                        } else {
                            0
                        };
                        hops += 1;
                        max_depth = max_depth.max(hops);
                        (state, tick, entered, entry_phase) = (to, f_eff, f_eff, phase);
                        (last_tick, paused) = (Some(f_eff), act == FollowActionKind::NoAction);
                        follow_n += 1;
                        let ch_zh = if ch == FollowChannel::ChannelA {
                            "通道 A"
                        } else {
                            "通道 B"
                        };
                        let note = format!(
                            "命中{ch_zh}，按{}跳转至{}",
                            f_quant.label_zh(),
                            to.label_zh()
                        );
                        (
                            raw_f,
                            f_eff,
                            to,
                            TransitionTrigger::FollowAction,
                            Some(ch),
                            Some(act),
                            f_quant,
                            pmode,
                            phase,
                            false,
                            note,
                        )
                    }
                };
            if let PlayingClip(id) = to {
                *visits.entry(id).or_insert(0) += 1;
            }
            *trans.entry((from, to)).or_insert(0) += 1;
            steps.push(TrajectoryStep {
                step_index: steps.len(),
                request_tick: req,
                effective_tick: eff,
                from_state: from,
                to_state: to,
                trigger,
                chosen_channel: ch_opt,
                chosen_action: act_opt,
                quantization: quant,
                phase_mode: pmode,
                start_phase_ticks: phase,
                chain_depth_after: hops,
                canceled_pending_follow: canceled,
                note_zh: note,
            });
        }

        Ok(TrajectoryReplayReport {
            seed: self.seed,
            initial_slot,
            final_state: state,
            final_tick: tick,
            total_steps: steps.len(),
            follow_transitions: follow_n,
            manual_preemptions: manual_n,
            guardrail_triggers: guard_n,
            max_observed_chain_depth: max_depth,
            clip_visit_counts: visits,
            transition_counts: trans,
            steps,
            diagnostics,
        })
    }

    pub fn verify_deterministic_replay(
        deck: &ClipDeckSpec,
        seed: u64,
        init: u32,
        max_steps: usize,
        cmds: &[ManualPreemptionCommand],
    ) -> Result<bool, MarkovSpecError> {
        let r1 = Self::new(deck.clone(), seed)?.simulate(init, max_steps, cmds)?;
        let r2 = Self::new(deck.clone(), seed)?.simulate(init, max_steps, cmds)?;
        Ok(r1 == r2)
    }
}

fn pending_follow(
    d: &ClipDeckSpec,
    st: MarkovState,
    tick: u64,
    ent: u64,
    paused: bool,
) -> Result<Option<(u64, u64, LaunchQuantization)>, MarkovSpecError> {
    let MarkovState::PlayingClip(id) = st else {
        return Ok(None);
    };
    let slot = d.slots.get(&id).ok_or(MarkovSpecError::UnknownSlot(id))?;
    let fa = &slot.follow_action;
    if paused || !fa.enabled {
        return Ok(None);
    }
    let raw = ent
        .checked_add(fa.follow_after_ticks)
        .ok_or(MarkovSpecError::TickOverflow("跟随"))?;
    let q = fa.quantization_override.unwrap_or(slot.launch_quantization);
    let eff = q.align_tick(raw, d.config.ppqn, d.config.time_signature)?;
    Ok(Some((raw, eff.max(tick), q)))
}

fn diag(severity: DiagnosticSeverity, code: &'static str, message_zh: String) -> GraphDiagnostic {
    GraphDiagnostic {
        severity,
        code,
        message_zh,
    }
}

#[cfg(test)]
mod tests;
