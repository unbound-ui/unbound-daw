use core::fmt::{self, Write};
use core::sync::atomic::{AtomicU64, Ordering};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

const FNV_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;
const NS_PER_SEC: u64 = 1_000_000_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TelemetryRingError {
    InvalidParameter(&'static str, u64),
    InvalidRingCapacity(usize),
    InvalidBatchLimit(usize),
    InvalidThresholdOrdering(&'static str, u32, u32),
    InvalidNodeIdentifier(u64),
    DuplicateNodeSample(u64),
    InvalidPercentileQuery(u32),
    HistogramSchemaMismatch(usize, usize),
    InvalidTimestampRegression(u64, u64),
    ExportQueueFull(usize),
    ChecksumMismatch(u64, u64),
    EmptyExportSnapshot,
}

impl fmt::Display for TelemetryRingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidParameter(k, v) => write!(f, "参数非法（{}）：{}", k, v),
            Self::InvalidRingCapacity(c) => write!(f, "容量非法：{}，须为 2 的幂", c),
            Self::InvalidBatchLimit(n) => write!(f, "批量消费上限非法：{}", n),
            Self::InvalidThresholdOrdering(k, lo, hi) => {
                write!(f, "阈值非法（{}）：{}>={}", k, lo, hi)
            }
            Self::InvalidNodeIdentifier(id) => write!(f, "节点标识非法：{}", id),
            Self::DuplicateNodeSample(id) => write!(f, "重复节点采样：{}", id),
            Self::InvalidPercentileQuery(q) => write!(f, "分位数非法：{} ppm", q),
            Self::HistogramSchemaMismatch(l, r) => write!(f, "直方图桶数不一致：{}/{}", l, r),
            Self::InvalidTimestampRegression(p, c) => write!(f, "时间戳回退：{}->{}", p, c),
            Self::ExportQueueFull(c) => write!(f, "导出队列已满（{}）", c),
            Self::ChecksumMismatch(e, a) => write!(f, "校验和错误：{:x}!={:x}", e, a),
            Self::EmptyExportSnapshot => write!(f, "尚无遥测样本，无法导出"),
        }
    }
}

impl std::error::Error for TelemetryRingError {}

pub fn compute_fnv1a_64(bytes: &[u8]) -> u64 {
    let mut h = FNV_OFFSET;
    for &b in bytes {
        h = (h ^ u64::from(b)).wrapping_mul(FNV_PRIME);
    }
    h
}

fn mix_u64(mut h: u64, v: u64) -> u64 {
    for b in v.to_le_bytes() {
        h = (h ^ u64::from(b)).wrapping_mul(FNV_PRIME);
    }
    h
}

fn sat_shl(v: u64, s: u32) -> u64 {
    match v.checked_shl(s) {
        Some(x) => x,
        None => u64::MAX,
    }
}

fn add64(dst: &mut u64, d: u64) {
    *dst = dst.saturating_add(d);
}

fn inc32(dst: &mut u32) {
    *dst = dst.saturating_add(1);
}

fn chk_range(k: &'static str, v: u64, lo: u64, hi: u64) -> Result<(), TelemetryRingError> {
    if v < lo || v > hi {
        return Err(TelemetryRingError::InvalidParameter(k, v));
    }
    Ok(())
}

fn chk_order(k: &'static str, lo: u32, hi: u32) -> Result<(), TelemetryRingError> {
    if lo == 0 || lo >= hi {
        return Err(TelemetryRingError::InvalidThresholdOrdering(k, lo, hi));
    }
    Ok(())
}

fn permille(num: u64, den: u64) -> u32 {
    if den == 0 {
        return 0;
    }
    ((u128::from(num) * 1_000) / u128::from(den)).min(u128::from(u32::MAX)) as u32
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AudioClockContext {
    pub sample_rate_hz: u32,
    pub buffer_frames: u32,
    pub channel_count: u16,
    pub deadline_headroom_permille: u32,
}

impl AudioClockContext {
    pub fn new(sr: u32, frames: u32, ch: u16, headroom: u32) -> Result<Self, TelemetryRingError> {
        chk_range("采样率", u64::from(sr), 8_000, 384_000)?;
        chk_range("缓冲区帧数", u64::from(frames), 16, 8_192)?;
        chk_range("声道数", u64::from(ch), 1, 256)?;
        chk_range("净空比例", u64::from(headroom), 1, 1_000)?;
        Ok(Self {
            sample_rate_hz: sr,
            buffer_frames: frames,
            channel_count: ch,
            deadline_headroom_permille: headroom,
        })
    }

    pub fn callback_period_ns(&self) -> u64 {
        (u128::from(self.buffer_frames) * u128::from(NS_PER_SEC) / u128::from(self.sample_rate_hz))
            as u64
    }

    pub fn effective_deadline_ns(&self) -> u64 {
        (u128::from(self.callback_period_ns()) * u128::from(self.deadline_headroom_permille)
            / 1_000) as u64
    }

    pub fn nominal_callbacks_per_second(&self) -> f64 {
        f64::from(self.sample_rate_hz) / f64::from(self.buffer_frames)
    }

    pub fn duration_to_load_permille(&self, ns: u64) -> u32 {
        permille(ns, self.callback_period_ns().max(1))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverflowStrategy {
    DropNewest,
    OverwriteOldest,
    PrioritizeXRunOverRoutine,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HdrBucketSpec {
    pub lowest_discernible_ns: u64,
    pub highest_trackable_ns: u64,
    pub significant_digits: u8,
}

impl HdrBucketSpec {
    pub fn new(lo: u64, hi: u64, sig: u8) -> Result<Self, TelemetryRingError> {
        if lo == 0 || lo >= hi {
            return Err(TelemetryRingError::InvalidParameter("HDR 耗时上下限", lo));
        }
        chk_range("HDR 有效数字", u64::from(sig), 1, 3)?;
        Ok(Self {
            lowest_discernible_ns: lo,
            highest_trackable_ns: hi,
            significant_digits: sig,
        })
    }

    fn half_mag(&self) -> u32 {
        match self.significant_digits {
            1 => 4,
            2 => 7,
            _ => 10,
        }
    }

    pub fn total_slots(&self) -> usize {
        let half = 1usize << self.half_mag();
        let scaled = self
            .highest_trackable_ns
            .div_ceil(self.lowest_discernible_ns);
        let mut idx = 0usize;
        while sat_shl((half * 2) as u64, idx as u32) < scaled && idx < 48 {
            idx += 1;
        }
        (idx + 2) * half
    }

    pub fn value_to_slot(&self, ns: u64) -> usize {
        let hm = self.half_mag();
        let half = 1usize << hm;
        let scaled = ns.clamp(self.lowest_discernible_ns, self.highest_trackable_ns)
            / self.lowest_discernible_ns;
        let last = self.total_slots().saturating_sub(1);
        if scaled < (half * 2) as u64 {
            return (scaled as usize).min(last);
        }
        let b = 63u32
            .saturating_sub(scaled.leading_zeros())
            .saturating_sub(hm) as usize;
        let sub = (scaled >> (b as u32)) as usize;
        (b + 1)
            .saturating_mul(half)
            .saturating_add(sub.saturating_sub(half))
            .min(last)
    }

    pub fn slot_bounds_ns(&self, slot: usize) -> (u64, u64) {
        let half = 1usize << self.half_mag();
        let (low_s, w_s) = if slot < half * 2 {
            (slot as u64, 1u64)
        } else {
            let sh = ((slot / half).saturating_sub(1) as u32).min(48);
            (sat_shl(((slot % half) + half) as u64, sh), sat_shl(1, sh))
        };
        let u = self.lowest_discernible_ns;
        let lo = low_s.saturating_mul(u);
        let hi = low_s
            .saturating_add(w_s)
            .saturating_mul(u)
            .min(self.highest_trackable_ns);
        (lo, hi)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct HdrPercentiles {
    pub sample_count: u64,
    pub min_ns: u64,
    pub mean_ns: u64,
    pub p50_ns: u64,
    pub p95_ns: u64,
    pub p99_ns: u64,
    pub max_ns: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HdrHistogram {
    spec: HdrBucketSpec,
    counts: Vec<u64>,
    total_count: u64,
    sum_ns: u128,
    min_ns: u64,
    max_ns: u64,
    clamped_low: u64,
    clamped_high: u64,
}

impl HdrHistogram {
    pub fn new(spec: HdrBucketSpec) -> Self {
        Self {
            spec,
            counts: vec![0; spec.total_slots()],
            total_count: 0,
            sum_ns: 0,
            min_ns: u64::MAX,
            max_ns: 0,
            clamped_low: 0,
            clamped_high: 0,
        }
    }

    pub fn total_count(&self) -> u64 {
        self.total_count
    }

    pub fn clamped_counts(&self) -> (u64, u64) {
        (self.clamped_low, self.clamped_high)
    }

    pub fn record_ns(&mut self, ns: u64) {
        if ns < self.spec.lowest_discernible_ns {
            add64(&mut self.clamped_low, 1);
        } else if ns > self.spec.highest_trackable_ns {
            add64(&mut self.clamped_high, 1);
        }
        if let Some(e) = self.counts.get_mut(self.spec.value_to_slot(ns)) {
            add64(e, 1);
        }
        add64(&mut self.total_count, 1);
        self.sum_ns = self.sum_ns.saturating_add(u128::from(ns));
        self.min_ns = self.min_ns.min(ns);
        self.max_ns = self.max_ns.max(ns);
    }

    pub fn quantile_ns(&self, ppm: u32) -> Result<u64, TelemetryRingError> {
        if ppm > 1_000_000 {
            return Err(TelemetryRingError::InvalidPercentileQuery(ppm));
        }
        if self.total_count == 0 {
            return Ok(0);
        }
        let target =
            ((u128::from(self.total_count) * u128::from(ppm)).div_ceil(1_000_000) as u64).max(1);
        let mut cum = 0u64;
        for (slot, &c) in self.counts.iter().enumerate() {
            add64(&mut cum, c);
            if cum >= target {
                let hi = self.spec.slot_bounds_ns(slot).1;
                return Ok(hi.min(self.max_ns).max(self.min_ns));
            }
        }
        Ok(self.max_ns)
    }

    fn q(&self, ppm: u32) -> u64 {
        match self.quantile_ns(ppm) {
            Ok(v) => v,
            Err(_) => self.max_ns,
        }
    }

    pub fn percentiles(&self) -> HdrPercentiles {
        if self.total_count == 0 {
            return HdrPercentiles::default();
        }
        HdrPercentiles {
            sample_count: self.total_count,
            min_ns: self.min_ns,
            mean_ns: (self.sum_ns / u128::from(self.total_count)) as u64,
            p50_ns: self.q(500_000),
            p95_ns: self.q(950_000),
            p99_ns: self.q(990_000),
            max_ns: self.max_ns,
        }
    }

    pub fn breach_ratio_permille(&self, threshold_ns: u64) -> u32 {
        let mut exc = 0u64;
        for (s, &c) in self.counts.iter().enumerate() {
            if c > 0 && self.spec.slot_bounds_ns(s).1 > threshold_ns {
                exc = exc.saturating_add(c);
            }
        }
        permille(exc, self.total_count).min(1_000)
    }

    fn same_schema(&self, o: &Self) -> Result<(), TelemetryRingError> {
        if self.spec != o.spec || self.counts.len() != o.counts.len() {
            let (l, r) = (self.counts.len(), o.counts.len());
            return Err(TelemetryRingError::HistogramSchemaMismatch(l, r));
        }
        Ok(())
    }

    pub fn merge_from(&mut self, o: &Self) -> Result<(), TelemetryRingError> {
        self.same_schema(o)?;
        for (dst, &src) in self.counts.iter_mut().zip(&o.counts) {
            add64(dst, src);
        }
        add64(&mut self.total_count, o.total_count);
        self.sum_ns = self.sum_ns.saturating_add(o.sum_ns);
        if o.total_count > 0 {
            self.min_ns = self.min_ns.min(o.min_ns);
            self.max_ns = self.max_ns.max(o.max_ns);
        }
        add64(&mut self.clamped_low, o.clamped_low);
        add64(&mut self.clamped_high, o.clamped_high);
        Ok(())
    }
}

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum AudioNodeKind {
    #[default]
    AudioInput = 1,
    SynthInstrument = 2,
    InsertEffect = 3,
    SendBus = 4,
    MasterBus = 5,
    PluginSandboxBridge = 6,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NodeBudgetQuota {
    pub node_id: u64,
    pub node_name: String,
    pub kind: AudioNodeKind,
    pub budget_share_permille: u32,
}

impl NodeBudgetQuota {
    pub fn new(
        node_id: u64,
        name: impl Into<String>,
        kind: AudioNodeKind,
        share: u32,
    ) -> Result<Self, TelemetryRingError> {
        if node_id == 0 {
            return Err(TelemetryRingError::InvalidNodeIdentifier(node_id));
        }
        chk_range("节点预算占比", u64::from(share), 1, 1_000)?;
        Ok(Self {
            node_id,
            node_name: name.into(),
            kind,
            budget_share_permille: share,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NodeTimingSample {
    pub node_id: u64,
    pub kind: AudioNodeKind,
    pub exec_ns: u64,
    pub wait_ns: u64,
    pub alloc_violations: u32,
    pub lock_contentions: u32,
}

impl NodeTimingSample {
    pub fn total_ns(&self) -> u64 {
        self.exec_ns.saturating_add(self.wait_ns)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NodeCpuProfile {
    pub node_id: u64,
    pub node_name: String,
    pub kind: AudioNodeKind,
    pub sample_count: u64,
    pub allocated_budget_permille: u32,
    pub ema_load_permille: u32,
    pub peak_load_permille: u32,
    pub budget_overrun_count: u64,
    pub total_alloc_violations: u64,
    pub total_lock_contentions: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GraphBudgetReport {
    pub callback_period_ns: u64,
    pub total_allocated_permille: u32,
    pub aggregate_ema_load_permille: u32,
    pub over_budget_node_count: usize,
    pub rt_violation_node_count: usize,
    pub hotspots: Vec<NodeCpuProfile>,
}

#[derive(Debug, Clone)]
pub struct NodeBudgetTracker {
    clock: AudioClockContext,
    alpha: u32,
    nodes: BTreeMap<u64, NodeCpuProfile>,
}

impl NodeBudgetTracker {
    pub fn new(clock: AudioClockContext, alpha: u32) -> Result<Self, TelemetryRingError> {
        chk_range("平滑系数", u64::from(alpha), 1, 1_000)?;
        Ok(Self {
            clock,
            alpha,
            nodes: BTreeMap::new(),
        })
    }

    pub fn register_quota(&mut self, q: NodeBudgetQuota) {
        let e = self
            .nodes
            .entry(q.node_id)
            .or_insert_with(|| NodeCpuProfile {
                node_id: q.node_id,
                ..NodeCpuProfile::default()
            });
        e.node_name = q.node_name;
        e.kind = q.kind;
        e.allocated_budget_permille = q.budget_share_permille;
    }

    pub fn ingest_callback_samples(
        &mut self,
        samples: &[NodeTimingSample],
    ) -> Result<(), TelemetryRingError> {
        let mut seen = BTreeSet::new();
        for s in samples {
            if s.node_id == 0 {
                return Err(TelemetryRingError::InvalidNodeIdentifier(s.node_id));
            }
            if !seen.insert(s.node_id) {
                return Err(TelemetryRingError::DuplicateNodeSample(s.node_id));
            }
        }
        let a = u64::from(self.alpha);
        for s in samples {
            let load = self.clock.duration_to_load_permille(s.total_ns());
            let e = self
                .nodes
                .entry(s.node_id)
                .or_insert_with(|| NodeCpuProfile {
                    node_id: s.node_id,
                    node_name: format!("节点-{}", s.node_id),
                    kind: s.kind,
                    allocated_budget_permille: 100,
                    ..NodeCpuProfile::default()
                });
            e.ema_load_permille = if e.sample_count == 0 {
                load
            } else {
                let n = a * u64::from(load) + (1_000 - a) * u64::from(e.ema_load_permille);
                (n / 1_000).min(u64::from(u32::MAX)) as u32
            };
            add64(&mut e.sample_count, 1);
            e.peak_load_permille = e.peak_load_permille.max(load);
            if load > e.allocated_budget_permille {
                add64(&mut e.budget_overrun_count, 1);
            }
            add64(&mut e.total_alloc_violations, u64::from(s.alloc_violations));
            add64(&mut e.total_lock_contentions, u64::from(s.lock_contentions));
        }
        Ok(())
    }

    pub fn build_report(&self, top_n: usize) -> GraphBudgetReport {
        let mut profiles: Vec<NodeCpuProfile> = self.nodes.values().cloned().collect();
        let (mut alloc, mut ema, mut over, mut rt_v) = (0u32, 0u32, 0usize, 0usize);
        for p in &profiles {
            alloc = alloc.saturating_add(p.allocated_budget_permille);
            ema = ema.saturating_add(p.ema_load_permille);
            over += usize::from(p.budget_overrun_count > 0);
            rt_v += usize::from(p.total_alloc_violations > 0 || p.total_lock_contentions > 0);
        }
        profiles.sort_by(|a, b| {
            b.ema_load_permille
                .cmp(&a.ema_load_permille)
                .then_with(|| b.peak_load_permille.cmp(&a.peak_load_permille))
                .then_with(|| a.node_id.cmp(&b.node_id))
        });
        if top_n > 0 {
            profiles.truncate(top_n);
        }
        GraphBudgetReport {
            callback_period_ns: self.clock.callback_period_ns(),
            total_allocated_permille: alloc,
            aggregate_ema_load_permille: ema,
            over_budget_node_count: over,
            rt_violation_node_count: rt_v,
            hotspots: profiles,
        }
    }

    pub fn node_profile(&self, node_id: u64) -> Option<NodeCpuProfile> {
        self.nodes.get(&node_id).cloned()
    }
}

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum XRunKind {
    BufferUnderrun = 1,
    BufferOverrun = 2,
    SoftDeadlineMiss = 3,
    DriverCallbackStall = 4,
}

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum XRunRootCause {
    RealtimeHeapAllocation = 1,
    PluginLockContention = 2,
    SingleNodeCpuSpike = 3,
    DspGraphOverBudget = 4,
    OsSchedulerPreemption = 5,
    DriverJitterBurst = 6,
    UnknownTransient = 7,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct XRunContextSnapshot {
    pub snapshot_id: u64,
    pub callback_index: u64,
    pub timestamp_ns: u64,
    pub callback_duration_ns: u64,
    pub deadline_ns: u64,
    pub overrun_margin_ns: u64,
    pub kind: XRunKind,
    pub root_cause: XRunRootCause,
    pub top_offenders: Vec<NodeTimingSample>,
    pub checksum: u64,
}

impl XRunContextSnapshot {
    pub fn compute_checksum(&self) -> u64 {
        let mut h = [
            self.snapshot_id,
            self.callback_index,
            self.timestamp_ns,
            self.callback_duration_ns,
            self.deadline_ns,
            self.overrun_margin_ns,
            u64::from(self.kind as u8),
            u64::from(self.root_cause as u8),
        ]
        .into_iter()
        .fold(FNV_OFFSET, mix_u64);
        for o in &self.top_offenders {
            h = [
                o.node_id,
                u64::from(o.kind as u8),
                o.total_ns(),
                u64::from(o.alloc_violations),
                u64::from(o.lock_contentions),
            ]
            .into_iter()
            .fold(h, mix_u64);
        }
        h
    }

    pub fn verify_checksum(&self) -> Result<(), TelemetryRingError> {
        let actual = self.compute_checksum();
        if actual != self.checksum {
            return Err(TelemetryRingError::ChecksumMismatch(self.checksum, actual));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct XRunCapturePolicy {
    pub max_offenders_per_snapshot: usize,
    pub single_node_spike_share_permille: u32,
    pub scheduler_preemption_gap_permille: u32,
    pub max_retained_snapshots: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CallbackTelemetryInput {
    pub callback_index: u64,
    pub timestamp_ns: u64,
    pub callback_duration_ns: u64,
    pub callback_gap_ns: u64,
    pub buffer_fill_permille: u16,
    pub explicit_xrun: Option<XRunKind>,
    pub node_samples: Vec<NodeTimingSample>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct XRunAttributionSummary {
    pub total_xruns: u64,
    pub counts_by_kind: BTreeMap<XRunKind, u64>,
    pub counts_by_cause: BTreeMap<XRunRootCause, u64>,
    pub worst_overrun_margin_ns: u64,
}

#[derive(Debug, Clone)]
pub struct XRunAttributionEngine {
    clock: AudioClockContext,
    policy: XRunCapturePolicy,
    next_id: u64,
    summary: XRunAttributionSummary,
    recent: VecDeque<XRunContextSnapshot>,
}

impl XRunAttributionEngine {
    pub fn new(clock: AudioClockContext, p: XRunCapturePolicy) -> Result<Self, TelemetryRingError> {
        chk_range("归因节点上限", p.max_offenders_per_snapshot as u64, 1, 16)?;
        chk_range(
            "单节点尖峰",
            u64::from(p.single_node_spike_share_permille),
            1,
            1_000,
        )?;
        chk_range(
            "抢占阈值",
            u64::from(p.scheduler_preemption_gap_permille),
            1,
            1_000,
        )?;
        chk_range("快照保留上限", p.max_retained_snapshots as u64, 1, 1_024)?;
        Ok(Self {
            clock,
            policy: p,
            next_id: 1,
            summary: XRunAttributionSummary::default(),
            recent: VecDeque::with_capacity(p.max_retained_snapshots),
        })
    }

    pub fn detect_and_capture(
        &mut self,
        inp: &CallbackTelemetryInput,
    ) -> Option<XRunContextSnapshot> {
        let (period, deadline) = (
            self.clock.callback_period_ns(),
            self.clock.effective_deadline_ns(),
        );
        let kind = inp.explicit_xrun.or_else(|| {
            if inp.callback_duration_ns > period {
                Some(if inp.buffer_fill_permille >= 950 {
                    XRunKind::BufferOverrun
                } else {
                    XRunKind::BufferUnderrun
                })
            } else if inp.callback_gap_ns > period.saturating_mul(2) {
                Some(XRunKind::DriverCallbackStall)
            } else if inp.callback_duration_ns > deadline {
                Some(XRunKind::SoftDeadlineMiss)
            } else {
                None
            }
        })?;
        let root_cause = self.classify(inp, period, deadline, kind);
        let mut offenders = inp.node_samples.clone();
        offenders.sort_by(|a, b| {
            b.total_ns()
                .cmp(&a.total_ns())
                .then_with(|| b.lock_contentions.cmp(&a.lock_contentions))
                .then_with(|| a.node_id.cmp(&b.node_id))
        });
        offenders.truncate(self.policy.max_offenders_per_snapshot);
        let overrun = inp.callback_duration_ns.saturating_sub(deadline);
        let snapshot_id = self.next_id;
        add64(&mut self.next_id, 1);
        let mut snap = XRunContextSnapshot {
            snapshot_id,
            callback_index: inp.callback_index,
            timestamp_ns: inp.timestamp_ns,
            callback_duration_ns: inp.callback_duration_ns,
            deadline_ns: deadline,
            overrun_margin_ns: overrun,
            kind,
            root_cause,
            top_offenders: offenders,
            checksum: 0,
        };
        snap.checksum = snap.compute_checksum();
        let s = &mut self.summary;
        add64(&mut s.total_xruns, 1);
        s.worst_overrun_margin_ns = s.worst_overrun_margin_ns.max(overrun);
        *s.counts_by_kind.entry(kind).or_insert(0) += 1;
        *s.counts_by_cause.entry(root_cause).or_insert(0) += 1;
        if self.recent.len() >= self.policy.max_retained_snapshots {
            self.recent.pop_front();
        }
        self.recent.push_back(snap.clone());
        Some(snap)
    }

    fn classify(
        &self,
        inp: &CallbackTelemetryInput,
        period: u64,
        dl: u64,
        kind: XRunKind,
    ) -> XRunRootCause {
        let (mut allocs, mut locks, mut sum_ns, mut max_ns) = (0u64, 0u64, 0u64, 0u64);
        for s in &inp.node_samples {
            add64(&mut allocs, u64::from(s.alloc_violations));
            add64(&mut locks, u64::from(s.lock_contentions));
            let n = s.total_ns();
            add64(&mut sum_ns, n);
            max_ns = max_ns.max(n);
        }
        let gap_r = self
            .clock
            .duration_to_load_permille(inp.callback_gap_ns.saturating_sub(period));
        if allocs > 0 {
            XRunRootCause::RealtimeHeapAllocation
        } else if locks > 0 {
            XRunRootCause::PluginLockContention
        } else if kind == XRunKind::DriverCallbackStall && inp.callback_duration_ns <= dl {
            XRunRootCause::DriverJitterBurst
        } else if gap_r >= self.policy.scheduler_preemption_gap_permille && sum_ns < dl {
            XRunRootCause::OsSchedulerPreemption
        } else if sum_ns > 0
            && permille(max_ns, sum_ns) >= self.policy.single_node_spike_share_permille
        {
            XRunRootCause::SingleNodeCpuSpike
        } else if sum_ns >= dl || inp.callback_duration_ns >= dl {
            XRunRootCause::DspGraphOverBudget
        } else {
            XRunRootCause::UnknownTransient
        }
    }

    pub fn recent_snapshots(&self) -> Vec<XRunContextSnapshot> {
        self.recent.iter().cloned().collect()
    }

    pub fn summary(&self) -> XRunAttributionSummary {
        self.summary.clone()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoutineCallbackRecord {
    pub callback_index: u64,
    pub callback_duration_ns: u64,
    pub node_samples: Vec<NodeTimingSample>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TelemetryEventPayload {
    RoutineCallback(RoutineCallbackRecord),
    XRunCaptured(XRunContextSnapshot),
}

impl TelemetryEventPayload {
    pub fn is_xrun(&self) -> bool {
        matches!(self, Self::XRunCaptured(_))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TelemetryEnvelope {
    pub sequence_no: u64,
    pub payload: TelemetryEventPayload,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WriteOutcome {
    Enqueued {
        sequence_no: u64,
        occupancy: usize,
    },
    OverwroteOldest {
        sequence_no: u64,
        evicted_sequence_no: u64,
        evicted_was_xrun: bool,
    },
    PreemptedRoutineForXRun {
        sequence_no: u64,
        evicted_sequence_no: u64,
    },
    DroppedNewest {
        sequence_no: u64,
        was_xrun: bool,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct RingDropCounters {
    pub total_attempted_writes: u64,
    pub total_drained: u64,
    pub dropped_newest_routine: u64,
    pub dropped_newest_xrun: u64,
    pub overwritten_oldest_routine: u64,
    pub overwritten_oldest_xrun: u64,
    pub preempted_routine_for_xrun: u64,
}

impl RingDropCounters {
    pub fn total_lost_events(&self) -> u64 {
        self.dropped_newest_routine
            .saturating_add(self.dropped_newest_xrun)
            .saturating_add(self.overwritten_oldest_routine)
            .saturating_add(self.overwritten_oldest_xrun)
            .saturating_add(self.preempted_routine_for_xrun)
    }

    pub fn drop_rate_permille(&self) -> u32 {
        permille(self.total_lost_events(), self.total_attempted_writes).min(1_000)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DrainBatch {
    pub events: Vec<TelemetryEnvelope>,
    pub remaining_in_ring: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RingHealthMetrics {
    pub capacity: usize,
    pub current_occupancy: usize,
    pub high_watermark_occupancy: usize,
    pub drop_counters: RingDropCounters,
}

pub struct LockFreeTelemetryRing {
    capacity: usize,
    mask: usize,
    strategy: OverflowStrategy,
    slots: Vec<Option<TelemetryEnvelope>>,
    prod: AtomicU64,
    cons: AtomicU64,
    next_seq: AtomicU64,
    watermark: AtomicU64,
    counters: RingDropCounters,
}

impl LockFreeTelemetryRing {
    pub fn new(capacity: usize, strategy: OverflowStrategy) -> Result<Self, TelemetryRingError> {
        if !(8..=65_536).contains(&capacity) || !capacity.is_power_of_two() {
            return Err(TelemetryRingError::InvalidRingCapacity(capacity));
        }
        let mut slots = Vec::with_capacity(capacity);
        slots.resize_with(capacity, || None);
        Ok(Self {
            capacity,
            mask: capacity - 1,
            strategy,
            slots,
            prod: AtomicU64::new(0),
            cons: AtomicU64::new(0),
            next_seq: AtomicU64::new(1),
            watermark: AtomicU64::new(0),
            counters: RingDropCounters::default(),
        })
    }

    fn set_slot(&mut self, idx: usize, sequence_no: u64, payload: TelemetryEventPayload) {
        if let Some(s) = self.slots.get_mut(idx) {
            *s = Some(TelemetryEnvelope {
                sequence_no,
                payload,
            });
        }
    }

    pub fn try_publish_rt(&mut self, payload: TelemetryEventPayload) -> WriteOutcome {
        add64(&mut self.counters.total_attempted_writes, 1);
        let seq = self.next_seq.fetch_add(1, Ordering::Relaxed);
        let is_xrun = payload.is_xrun();
        let prod = self.prod.load(Ordering::Relaxed);
        let cons = self.cons.load(Ordering::Acquire);
        let len = prod.saturating_sub(cons) as usize;
        if len < self.capacity {
            self.set_slot((prod as usize) & self.mask, seq, payload);
            self.prod.store(prod.saturating_add(1), Ordering::Release);
            let occ = len + 1;
            if (occ as u64) > self.watermark.load(Ordering::Relaxed) {
                self.watermark.store(occ as u64, Ordering::Relaxed);
            }
            return WriteOutcome::Enqueued {
                sequence_no: seq,
                occupancy: occ,
            };
        }
        match self.strategy {
            OverflowStrategy::DropNewest => self.drop_newest(seq, is_xrun),
            OverflowStrategy::OverwriteOldest => {
                let idx = (cons as usize) & self.mask;
                let (ev_seq, ev_xrun) = match self.slots.get(idx) {
                    Some(Some(e)) => (e.sequence_no, e.payload.is_xrun()),
                    _ => (0, false),
                };
                self.cons.store(cons.saturating_add(1), Ordering::Release);
                self.set_slot(idx, seq, payload);
                self.prod.store(prod.saturating_add(1), Ordering::Release);
                let c = &mut self.counters;
                add64(
                    if ev_xrun {
                        &mut c.overwritten_oldest_xrun
                    } else {
                        &mut c.overwritten_oldest_routine
                    },
                    1,
                );
                self.watermark
                    .store(self.capacity as u64, Ordering::Relaxed);
                WriteOutcome::OverwroteOldest {
                    sequence_no: seq,
                    evicted_sequence_no: ev_seq,
                    evicted_was_xrun: ev_xrun,
                }
            }
            OverflowStrategy::PrioritizeXRunOverRoutine => {
                if !is_xrun {
                    return self.drop_newest(seq, false);
                }
                let victim = (0..self.capacity).find_map(|off| {
                    let idx = ((cons.saturating_add(off as u64)) as usize) & self.mask;
                    match self.slots.get(idx) {
                        Some(Some(e)) if !e.payload.is_xrun() => Some((idx, e.sequence_no)),
                        _ => None,
                    }
                });
                if let Some((idx, ev_seq)) = victim {
                    self.set_slot(idx, seq, payload);
                    add64(&mut self.counters.preempted_routine_for_xrun, 1);
                    WriteOutcome::PreemptedRoutineForXRun {
                        sequence_no: seq,
                        evicted_sequence_no: ev_seq,
                    }
                } else {
                    self.drop_newest(seq, true)
                }
            }
        }
    }

    fn drop_newest(&mut self, sequence_no: u64, was_xrun: bool) -> WriteOutcome {
        let c = &mut self.counters;
        add64(
            if was_xrun {
                &mut c.dropped_newest_xrun
            } else {
                &mut c.dropped_newest_routine
            },
            1,
        );
        WriteOutcome::DroppedNewest {
            sequence_no,
            was_xrun,
        }
    }

    pub fn drain_batch_ui(&mut self, max_events: usize) -> Result<DrainBatch, TelemetryRingError> {
        if max_events == 0 || max_events > self.capacity {
            return Err(TelemetryRingError::InvalidBatchLimit(max_events));
        }
        let prod = self.prod.load(Ordering::Acquire);
        let mut cons = self.cons.load(Ordering::Relaxed);
        let n = (prod.saturating_sub(cons) as usize).min(max_events);
        let mut events = Vec::with_capacity(n);
        for _ in 0..n {
            if let Some(slot) = self.slots.get_mut((cons as usize) & self.mask)
                && let Some(env) = slot.take()
            {
                events.push(env);
            }
            cons = cons.saturating_add(1);
        }
        self.cons.store(cons, Ordering::Release);
        let c = &mut self.counters;
        c.total_drained = c.total_drained.saturating_add(events.len() as u64);
        Ok(DrainBatch {
            events,
            remaining_in_ring: prod.saturating_sub(cons) as usize,
        })
    }

    pub fn health_metrics(&self) -> RingHealthMetrics {
        let prod = self.prod.load(Ordering::Acquire);
        let cons = self.cons.load(Ordering::Acquire);
        RingHealthMetrics {
            capacity: self.capacity,
            current_occupancy: prod.saturating_sub(cons) as usize,
            high_watermark_occupancy: self.watermark.load(Ordering::Relaxed) as usize,
            drop_counters: self.counters,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AlertSeverity {
    Nominal,
    Warning,
    Critical,
    Emergency,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AlertState {
    Normal,
    ElevatedWarning,
    CriticalOverload,
    SustainedXRunStorm,
    RecoveryCooldown,
}

impl AlertState {
    pub fn severity(&self) -> AlertSeverity {
        match self {
            Self::Normal => AlertSeverity::Nominal,
            Self::ElevatedWarning | Self::RecoveryCooldown => AlertSeverity::Warning,
            Self::CriticalOverload => AlertSeverity::Critical,
            Self::SustainedXRunStorm => AlertSeverity::Emergency,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AlertTriggerReason {
    LoadThresholdBreached,
    XRunBurstDetected,
    RingDropRateExceeded,
    RealtimeSafetyViolation,
    SustainedRecoveryConfirmed,
    CooldownCompleted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AlertThresholds {
    pub p99_load_warn_permille: u32,
    pub p99_load_critical_permille: u32,
    pub xrun_burst_warn_count: u32,
    pub xrun_storm_count: u32,
    pub drop_rate_warn_permille: u32,
    pub drop_rate_critical_permille: u32,
    pub enter_confirm_windows: u32,
    pub recovery_confirm_windows: u32,
    pub cooldown_windows: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AlertWindowMetrics {
    pub timestamp_ns: u64,
    pub p99_load_permille: u32,
    pub window_xrun_count: u32,
    pub window_drop_rate_permille: u32,
    pub window_rt_violations: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlertTransition {
    pub from_state: AlertState,
    pub to_state: AlertState,
    pub severity: AlertSeverity,
    pub reason: AlertTriggerReason,
    pub timestamp_ns: u64,
    pub diagnostic_message: String,
}

#[derive(Debug, Clone)]
pub struct AlertStateMachine {
    t: AlertThresholds,
    state: AlertState,
    warn_streak: u32,
    crit_streak: u32,
    clean_streak: u32,
    cooldown_left: u32,
    max_history: usize,
    history: VecDeque<AlertTransition>,
}

impl AlertStateMachine {
    pub fn new(t: AlertThresholds, max_history: usize) -> Result<Self, TelemetryRingError> {
        let (lw, lc) = (t.p99_load_warn_permille, t.p99_load_critical_permille);
        let (dw, dc) = (t.drop_rate_warn_permille, t.drop_rate_critical_permille);
        chk_order("P99 负载", lw, lc)?;
        chk_range("P99 严重负载", u64::from(lc), 1, 1_000)?;
        chk_order("XRun 阈值", t.xrun_burst_warn_count, t.xrun_storm_count)?;
        chk_order("丢弃率", dw, dc)?;
        chk_range("严重丢弃率", u64::from(dc), 1, 1_000)?;
        if t.enter_confirm_windows == 0
            || t.recovery_confirm_windows == 0
            || t.cooldown_windows == 0
        {
            return Err(TelemetryRingError::InvalidParameter("窗口数", 0));
        }
        chk_range("告警历史上限", max_history as u64, 1, 65_536)?;
        Ok(Self {
            t,
            state: AlertState::Normal,
            warn_streak: 0,
            crit_streak: 0,
            clean_streak: 0,
            cooldown_left: 0,
            max_history,
            history: VecDeque::with_capacity(max_history.min(128)),
        })
    }

    pub fn state(&self) -> AlertState {
        self.state
    }

    pub fn history(&self) -> Vec<AlertTransition> {
        self.history.iter().cloned().collect()
    }

    pub fn evaluate(&mut self, m: AlertWindowMetrics) -> Option<AlertTransition> {
        let (t, ts, is_rt) = (self.t, m.timestamp_ns, m.window_rt_violations > 0);
        let (p99, drop, xr) = (
            m.p99_load_permille,
            m.window_drop_rate_permille,
            m.window_xrun_count,
        );
        let is_crit =
            p99 >= t.p99_load_critical_permille || drop >= t.drop_rate_critical_permille || is_rt;
        let is_warn = p99 >= t.p99_load_warn_permille
            || xr >= t.xrun_burst_warn_count
            || drop >= t.drop_rate_warn_permille;

        if xr >= t.xrun_storm_count {
            self.clean_streak = 0;
            self.cooldown_left = 0;
            return (self.state != AlertState::SustainedXRunStorm).then(|| {
                let msg = format!("单窗口 {xr} 次 XRun，触发风暴告警");
                self.go(
                    AlertState::SustainedXRunStorm,
                    AlertTriggerReason::XRunBurstDetected,
                    ts,
                    msg,
                )
            });
        }
        if is_crit {
            inc32(&mut self.crit_streak);
            inc32(&mut self.warn_streak);
            self.clean_streak = 0;
            self.cooldown_left = 0;
            let enter = (is_rt || self.crit_streak >= t.enter_confirm_windows)
                && self.state != AlertState::CriticalOverload;
            return enter.then(|| {
                let r = if is_rt {
                    AlertTriggerReason::RealtimeSafetyViolation
                } else if drop >= t.drop_rate_critical_permille {
                    AlertTriggerReason::RingDropRateExceeded
                } else {
                    AlertTriggerReason::LoadThresholdBreached
                };
                let v = m.window_rt_violations;
                let msg = format!("P99={p99}‰ 丢弃={drop}‰ 违规={v}");
                self.go(AlertState::CriticalOverload, r, ts, msg)
            });
        }
        self.crit_streak = 0;
        if is_warn {
            inc32(&mut self.warn_streak);
            self.clean_streak = 0;
            let enter = (self.state == AlertState::Normal
                && self.warn_streak >= t.enter_confirm_windows)
                || self.state == AlertState::RecoveryCooldown;
            return enter.then(|| {
                self.cooldown_left = 0;
                let r = if xr >= t.xrun_burst_warn_count {
                    AlertTriggerReason::XRunBurstDetected
                } else if drop >= t.drop_rate_warn_permille {
                    AlertTriggerReason::RingDropRateExceeded
                } else {
                    AlertTriggerReason::LoadThresholdBreached
                };
                let w = self.warn_streak;
                self.go(
                    AlertState::ElevatedWarning,
                    r,
                    ts,
                    format!("连续 {w} 窗口预警"),
                )
            });
        }
        self.warn_streak = 0;
        inc32(&mut self.clean_streak);
        match self.state {
            AlertState::Normal => None,
            AlertState::RecoveryCooldown => {
                self.cooldown_left = self.cooldown_left.saturating_sub(1);
                (self.cooldown_left == 0).then(|| {
                    self.go(
                        AlertState::Normal,
                        AlertTriggerReason::CooldownCompleted,
                        ts,
                        String::from("冷却期满恢复"),
                    )
                })
            }
            _ if self.clean_streak >= t.recovery_confirm_windows => {
                self.cooldown_left = t.cooldown_windows;
                Some(self.go(
                    AlertState::RecoveryCooldown,
                    AlertTriggerReason::SustainedRecoveryConfirmed,
                    ts,
                    String::from("进入恢复冷却"),
                ))
            }
            _ => None,
        }
    }

    fn go(
        &mut self,
        to: AlertState,
        reason: AlertTriggerReason,
        ts: u64,
        msg: String,
    ) -> AlertTransition {
        let tr = AlertTransition {
            from_state: self.state,
            to_state: to,
            severity: to.severity(),
            reason,
            timestamp_ns: ts,
            diagnostic_message: msg,
        };
        self.state = to;
        if self.history.len() >= self.max_history {
            self.history.pop_front();
        }
        self.history.push_back(tr.clone());
        tr
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportTriggerKind {
    ManualUserRequest,
    AutomaticXRunStorm,
    AutomaticCriticalAlert,
    PeriodicHealthSnapshot,
}

impl ExportTriggerKind {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::ManualUserRequest => "用户手动导出",
            Self::AutomaticXRunStorm => "XRun 风暴自动触发",
            Self::AutomaticCriticalAlert => "严重告警自动触发",
            Self::PeriodicHealthSnapshot => "周期健康快照",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DiagnosticExportPolicy {
    pub min_interval_ns: u64,
    pub max_bundle_bytes: usize,
    pub max_xrun_snapshots: usize,
    pub max_hotspot_nodes: usize,
    pub max_pending_exports: usize,
    pub allow_manual_bypass_cooldown: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiagnosticExportBundle {
    pub bundle_id: u64,
    pub generated_at_ns: u64,
    pub trigger: ExportTriggerKind,
    pub payload_text: String,
    pub truncated: bool,
    pub payload_checksum: u64,
}

impl DiagnosticExportBundle {
    pub fn verify_integrity(&self) -> Result<(), TelemetryRingError> {
        let actual = compute_fnv1a_64(self.payload_text.as_bytes());
        if actual != self.payload_checksum {
            return Err(TelemetryRingError::ChecksumMismatch(
                self.payload_checksum,
                actual,
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ExportStats {
    pub total_generated: u64,
    pub total_suppressed_by_cooldown: u64,
    pub total_completed_writes: u64,
}

fn truncate_utf8(text: &str, max_bytes: usize) -> (String, bool) {
    if text.len() <= max_bytes {
        return (text.to_string(), false);
    }
    let mut end = max_bytes;
    while end > 0 && !text.is_char_boundary(end) {
        end -= 1;
    }
    (text[..end].to_string(), true)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TelemetryPolicyConfig {
    pub ring_capacity: usize,
    pub overflow_strategy: OverflowStrategy,
    pub ui_batch_drain_limit: usize,
    pub histogram_spec: HdrBucketSpec,
    pub node_ema_alpha_permille: u32,
    pub xrun_capture_policy: XRunCapturePolicy,
    pub alert_thresholds: AlertThresholds,
    pub export_policy: DiagnosticExportPolicy,
}

impl TelemetryPolicyConfig {
    pub fn default_low_latency(clock: AudioClockContext) -> Result<Self, TelemetryRingError> {
        let period = clock.callback_period_ns().max(100_000);
        Ok(Self {
            ring_capacity: 256,
            overflow_strategy: OverflowStrategy::PrioritizeXRunOverRoutine,
            ui_batch_drain_limit: 64,
            histogram_spec: HdrBucketSpec::new(1_000, period.saturating_mul(8), 2)?,
            node_ema_alpha_permille: 250,
            xrun_capture_policy: XRunCapturePolicy {
                max_offenders_per_snapshot: 4,
                single_node_spike_share_permille: 550,
                scheduler_preemption_gap_permille: 350,
                max_retained_snapshots: 64,
            },
            alert_thresholds: AlertThresholds {
                p99_load_warn_permille: 700,
                p99_load_critical_permille: 900,
                xrun_burst_warn_count: 1,
                xrun_storm_count: 3,
                drop_rate_warn_permille: 10,
                drop_rate_critical_permille: 100,
                enter_confirm_windows: 2,
                recovery_confirm_windows: 2,
                cooldown_windows: 2,
            },
            export_policy: DiagnosticExportPolicy {
                min_interval_ns: 5_000_000_000,
                max_bundle_bytes: 8_192,
                max_xrun_snapshots: 16,
                max_hotspot_nodes: 8,
                max_pending_exports: 8,
                allow_manual_bypass_cooldown: true,
            },
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UiTelemetryFrame {
    pub drained_event_count: usize,
    pub remaining_in_ring: usize,
    pub percentiles: HdrPercentiles,
    pub budget_report: GraphBudgetReport,
    pub ring_health: RingHealthMetrics,
    pub xrun_summary: XRunAttributionSummary,
    pub alert_state: AlertState,
    pub alert_transition: Option<AlertTransition>,
    pub auto_export_bundle: Option<DiagnosticExportBundle>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoordinatorAuditReport {
    pub event_conservation_ok: bool,
    pub histogram_alignment_ok: bool,
    pub checksum_integrity_ok: bool,
    pub total_callbacks_recorded: u64,
    pub total_events_drained: u64,
    pub total_events_lost: u64,
    pub verified_xrun_snapshots: usize,
}

pub struct AudioTelemetrySpecCoordinator {
    clock: AudioClockContext,
    config: TelemetryPolicyConfig,
    ring: LockFreeTelemetryRing,
    hist: HdrHistogram,
    budget: NodeBudgetTracker,
    xrun: XRunAttributionEngine,
    alert: AlertStateMachine,
    next_export_id: u64,
    last_export_ns: Option<u64>,
    pending_exports: VecDeque<DiagnosticExportBundle>,
    export_stats: ExportStats,
    last_rt_ts: Option<u64>,
    total_cbs: u64,
}

impl AudioTelemetrySpecCoordinator {
    pub fn new(
        clock: AudioClockContext,
        config: TelemetryPolicyConfig,
    ) -> Result<Self, TelemetryRingError> {
        let ring = LockFreeTelemetryRing::new(config.ring_capacity, config.overflow_strategy)?;
        if config.ui_batch_drain_limit == 0 || config.ui_batch_drain_limit > config.ring_capacity {
            return Err(TelemetryRingError::InvalidBatchLimit(
                config.ui_batch_drain_limit,
            ));
        }
        let h = config.histogram_spec;
        let spec = HdrBucketSpec::new(
            h.lowest_discernible_ns,
            h.highest_trackable_ns,
            h.significant_digits,
        )?;
        let ep = config.export_policy;
        chk_range("导出字节上限", ep.max_bundle_bytes as u64, 256, 16_777_216)?;
        chk_range("导出队列容量", ep.max_pending_exports as u64, 1, 64)?;
        if ep.max_xrun_snapshots == 0 || ep.max_hotspot_nodes == 0 {
            return Err(TelemetryRingError::InvalidParameter("导出条目上限", 0));
        }
        Ok(Self {
            clock,
            config,
            ring,
            hist: HdrHistogram::new(spec),
            budget: NodeBudgetTracker::new(clock, config.node_ema_alpha_permille)?,
            xrun: XRunAttributionEngine::new(clock, config.xrun_capture_policy)?,
            alert: AlertStateMachine::new(config.alert_thresholds, 64)?,
            next_export_id: 1,
            last_export_ns: None,
            pending_exports: VecDeque::with_capacity(ep.max_pending_exports),
            export_stats: ExportStats::default(),
            last_rt_ts: None,
            total_cbs: 0,
        })
    }

    pub fn register_node_quota(&mut self, quota: NodeBudgetQuota) {
        self.budget.register_quota(quota);
    }

    pub fn record_rt_callback(
        &mut self,
        input: CallbackTelemetryInput,
    ) -> Result<WriteOutcome, TelemetryRingError> {
        if let Some(prev) = self.last_rt_ts
            && input.timestamp_ns < prev
        {
            return Err(TelemetryRingError::InvalidTimestampRegression(
                prev,
                input.timestamp_ns,
            ));
        }
        let mut seen = BTreeSet::new();
        for s in &input.node_samples {
            if s.node_id == 0 {
                return Err(TelemetryRingError::InvalidNodeIdentifier(s.node_id));
            }
            if !seen.insert(s.node_id) {
                return Err(TelemetryRingError::DuplicateNodeSample(s.node_id));
            }
        }
        self.last_rt_ts = Some(input.timestamp_ns);
        add64(&mut self.total_cbs, 1);
        let payload = match self.xrun.detect_and_capture(&input) {
            Some(snap) => TelemetryEventPayload::XRunCaptured(snap),
            None => TelemetryEventPayload::RoutineCallback(RoutineCallbackRecord {
                callback_index: input.callback_index,
                callback_duration_ns: input.callback_duration_ns,
                node_samples: input.node_samples,
            }),
        };
        Ok(self.ring.try_publish_rt(payload))
    }

    pub fn poll_ui_batch(&mut self, now_ns: u64) -> Result<UiTelemetryFrame, TelemetryRingError> {
        let batch = self.ring.drain_batch_ui(self.config.ui_batch_drain_limit)?;
        let (mut win_xruns, mut win_rt_v) = (0u32, 0u32);
        let mut durs = Vec::with_capacity(batch.events.len());
        for env in &batch.events {
            let (dur, samples) = match &env.payload {
                TelemetryEventPayload::RoutineCallback(r) => {
                    (r.callback_duration_ns, r.node_samples.as_slice())
                }
                TelemetryEventPayload::XRunCaptured(s) => {
                    inc32(&mut win_xruns);
                    (s.callback_duration_ns, s.top_offenders.as_slice())
                }
            };
            self.hist.record_ns(dur);
            durs.push(dur);
            for s in samples {
                win_rt_v = win_rt_v.saturating_add(s.alloc_violations + s.lock_contentions);
            }
            self.budget.ingest_callback_samples(samples)?;
        }
        durs.sort_unstable();
        let win_p99 = match durs.len() {
            0 => self.hist.percentiles().p99_ns,
            n => durs[(n * 99).div_ceil(100).saturating_sub(1).min(n - 1)],
        };
        let ring_health = self.ring.health_metrics();
        let alert_transition = self.alert.evaluate(AlertWindowMetrics {
            timestamp_ns: now_ns,
            p99_load_permille: self.clock.duration_to_load_permille(win_p99),
            window_xrun_count: win_xruns,
            window_drop_rate_permille: ring_health.drop_counters.drop_rate_permille(),
            window_rt_violations: win_rt_v,
        });
        let percentiles = self.hist.percentiles();
        let budget_report = self
            .budget
            .build_report(self.config.export_policy.max_hotspot_nodes);
        let alert_state = self.alert.state();
        let auto_export_bundle = alert_transition.as_ref().and_then(|tr| {
            let trig = match tr.to_state {
                AlertState::SustainedXRunStorm => ExportTriggerKind::AutomaticXRunStorm,
                AlertState::CriticalOverload => ExportTriggerKind::AutomaticCriticalAlert,
                _ => return None,
            };
            self.request_diagnostic_export(trig, now_ns).ok().flatten()
        });
        Ok(UiTelemetryFrame {
            drained_event_count: batch.events.len(),
            remaining_in_ring: batch.remaining_in_ring,
            percentiles,
            budget_report,
            ring_health,
            xrun_summary: self.xrun.summary(),
            alert_state,
            alert_transition,
            auto_export_bundle,
        })
    }

    pub fn request_diagnostic_export(
        &mut self,
        trigger: ExportTriggerKind,
        now_ns: u64,
    ) -> Result<Option<DiagnosticExportBundle>, TelemetryRingError> {
        let pct = self.hist.percentiles();
        if pct.sample_count == 0 {
            return Err(TelemetryRingError::EmptyExportSnapshot);
        }
        let ep = self.config.export_policy;
        let bypass =
            ep.allow_manual_bypass_cooldown && trigger == ExportTriggerKind::ManualUserRequest;
        if !bypass
            && let Some(prev) = self.last_export_ns
            && now_ns.saturating_sub(prev) < ep.min_interval_ns
        {
            add64(&mut self.export_stats.total_suppressed_by_cooldown, 1);
            return Ok(None);
        }
        if self.pending_exports.len() >= ep.max_pending_exports {
            return Err(TelemetryRingError::ExportQueueFull(ep.max_pending_exports));
        }
        let hs = self.budget.build_report(ep.max_hotspot_nodes).hotspots;
        let snaps = self.xrun.recent_snapshots();
        let xs = &snaps[snaps.len().saturating_sub(ep.max_xrun_snapshots)..];
        let lost = self.ring.health_metrics().drop_counters.total_lost_events();
        let (t, a) = (trigger.label_zh(), self.alert.state());
        let (p50, p99) = (pct.p50_ns, pct.p99_ns);
        let mut raw = String::new();
        let _ = write!(
            raw,
            "{{\"trigger\":\"{t}\",\"ts\":{now_ns},\"alert\":\"{a:?}\","
        );
        let _ = write!(raw, "\"p50\":{p50},\"p99\":{p99},\"lost\":{lost},\"h\":[");
        for (i, n) in hs.iter().enumerate() {
            let (id, ema) = (n.node_id, n.ema_load_permille);
            if i > 0 {
                raw.push(',');
            }
            let _ = write!(raw, "{{\"id\":{id},\"ema\":{ema}}}");
        }
        raw.push_str("],\"x\":[");
        for (i, x) in xs.iter().enumerate() {
            let (id, k, c) = (x.snapshot_id, x.kind, x.root_cause);
            if i > 0 {
                raw.push(',');
            }
            let _ = write!(raw, "{{\"id\":{id},\"k\":\"{k:?}\",\"c\":\"{c:?}\"}}");
        }
        raw.push_str("]}");
        let (payload_text, truncated) = truncate_utf8(&raw, ep.max_bundle_bytes);
        let bundle = DiagnosticExportBundle {
            bundle_id: self.next_export_id,
            generated_at_ns: now_ns,
            trigger,
            payload_checksum: compute_fnv1a_64(payload_text.as_bytes()),
            payload_text,
            truncated,
        };
        add64(&mut self.next_export_id, 1);
        self.last_export_ns = Some(now_ns);
        add64(&mut self.export_stats.total_generated, 1);
        self.pending_exports.push_back(bundle.clone());
        Ok(Some(bundle))
    }

    pub fn pop_export_for_io_worker(&mut self) -> Option<DiagnosticExportBundle> {
        let item = self.pending_exports.pop_front();
        if item.is_some() {
            add64(&mut self.export_stats.total_completed_writes, 1);
        }
        item
    }

    pub fn export_stats(&self) -> ExportStats {
        self.export_stats
    }

    pub fn recent_xruns(&self) -> Vec<XRunContextSnapshot> {
        self.xrun.recent_snapshots()
    }

    pub fn node_profile(&self, node_id: u64) -> Option<NodeCpuProfile> {
        self.budget.node_profile(node_id)
    }

    pub fn audit_invariants(&self) -> CoordinatorAuditReport {
        let h = self.ring.health_metrics();
        let d = h.drop_counters;
        let lost = d.total_lost_events();
        let acc = d
            .total_drained
            .saturating_add(h.current_occupancy as u64)
            .saturating_add(lost);
        let snaps = self.xrun.recent_snapshots();
        CoordinatorAuditReport {
            event_conservation_ok: acc == d.total_attempted_writes
                && d.total_attempted_writes == self.total_cbs,
            histogram_alignment_ok: self.hist.total_count() == d.total_drained,
            checksum_integrity_ok: snaps.iter().all(|s| s.verify_checksum().is_ok()),
            total_callbacks_recorded: self.total_cbs,
            total_events_drained: d.total_drained,
            total_events_lost: lost,
            verified_xrun_snapshots: snaps.len(),
        }
    }
}

#[cfg(test)]
mod tests;
