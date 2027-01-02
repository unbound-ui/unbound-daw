use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[cfg(test)]
mod tests;

const MIN_HOST_BLOCK_FRAMES: u32 = 16;
const MAX_HOST_BLOCK_FRAMES: u32 = 4096;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const RAMP_PROBE_POINTS: u32 = 4;
const DENORMAL_GUARD_EPSILON: f64 = 1.0e-12;
const PER_SAMPLE_SIMD_CYCLES: f64 = 1.25;
const PER_SAMPLE_SCALAR_CYCLES: f64 = 4.5;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum HostBlockSize {
    Frames64,
    Frames128,
    Frames256,
    Frames512,
    Custom(u32),
}

impl HostBlockSize {
    pub fn frames(self) -> u32 {
        match self {
            Self::Frames64 => 64,
            Self::Frames128 => 128,
            Self::Frames256 => 256,
            Self::Frames512 => 512,
            Self::Custom(v) => v,
        }
    }

    pub fn validate(self) -> Result<u32, SubdivisionError> {
        let f = self.frames();
        if !(MIN_HOST_BLOCK_FRAMES..=MAX_HOST_BLOCK_FRAMES).contains(&f) {
            return Err(cfg_err("宿主主缓冲块长度", format!("{f} 超出 16..=4096")));
        }
        if !f.is_multiple_of(4) {
            return Err(cfg_err("宿主主缓冲块长度", format!("{f} 非 4 的倍数")));
        }
        Ok(f)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SimdLaneAlignment {
    Scalar1,
    Lanes4,
    Lanes8,
    Lanes16,
}

impl SimdLaneAlignment {
    pub fn lane_width(self) -> u32 {
        match self {
            Self::Scalar1 => 1,
            Self::Lanes4 => 4,
            Self::Lanes8 => 8,
            Self::Lanes16 => 16,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Scalar1 => "标量单通道（1 采样）",
            Self::Lanes4 => "四通道向量对齐（4 采样）",
            Self::Lanes8 => "八通道向量对齐（8 采样）",
            Self::Lanes16 => "十六通道向量对齐（16 采样）",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SimdAlignmentPolicy {
    ExactSplitWithScalarTail,
    StrictSnapFloor,
    HybridBoundarySnapAndTail { snap_tolerance_samples: u32 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CoalesceMode {
    Disabled,
    MergeIntoPrecedingBoundary,
    NeverCoalesceHardEvents,
    DeferSoftToAlignedBoundary,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SubdivisionSpecConfig {
    pub host_block_size: HostBlockSize,
    pub sample_rate_hz: u32,
    pub simd_alignment: SimdLaneAlignment,
    pub alignment_policy: SimdAlignmentPolicy,
    pub min_sub_block_frames: u32,
    pub coalesce_mode: CoalesceMode,
    pub max_sub_blocks_per_host_block: usize,
    pub max_interpolation_error: f64,
    pub per_slice_dispatch_cycles: u64,
    pub max_overhead_ratio: f64,
}

impl Default for SubdivisionSpecConfig {
    fn default() -> Self {
        Self {
            host_block_size: HostBlockSize::Frames256,
            sample_rate_hz: 48_000,
            simd_alignment: SimdLaneAlignment::Lanes8,
            alignment_policy: SimdAlignmentPolicy::ExactSplitWithScalarTail,
            min_sub_block_frames: 8,
            coalesce_mode: CoalesceMode::NeverCoalesceHardEvents,
            max_sub_blocks_per_host_block: 64,
            max_interpolation_error: 1.0e-6,
            per_slice_dispatch_cycles: 96,
            max_overhead_ratio: 0.35,
        }
    }
}

impl SubdivisionSpecConfig {
    pub fn validate(&self) -> Result<u32, SubdivisionError> {
        let hf = self.host_block_size.validate()?;
        let (sr, mf, w) = (
            self.sample_rate_hz,
            self.min_sub_block_frames,
            self.simd_alignment.lane_width(),
        );
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sr) {
            return Err(cfg_err("采样率", format!("{sr} 赫兹越界")));
        }
        if mf == 0 || mf > hf {
            return Err(cfg_err("防抖合并阈值", format!("{mf} 须在 1..={hf}")));
        }
        if self.max_sub_blocks_per_host_block == 0 {
            return Err(cfg_err("最大子块上限", String::from("须大于零")));
        }
        if let SimdAlignmentPolicy::HybridBoundarySnapAndTail {
            snap_tolerance_samples: t,
        } = self.alignment_policy
            && t > w
        {
            return Err(cfg_err("吸附容差", format!("{t} 大于通道宽 {w}")));
        }
        if !self.max_interpolation_error.is_finite() || self.max_interpolation_error <= 0.0 {
            return Err(cfg_err("插值误差上限", String::from("须为正有限数")));
        }
        if !self.max_overhead_ratio.is_finite() || self.max_overhead_ratio <= 0.0 {
            return Err(cfg_err("开销预算上限", String::from("须为正有限数")));
        }
        Ok(hf)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum EventCategory {
    BypassToggle,
    MidiNoteOff,
    MidiNoteOn,
    MidiControlChange,
    MidiPitchBend,
    AutomationBreakpoint,
}

impl EventCategory {
    pub fn priority_rank(self) -> u8 {
        match self {
            Self::BypassToggle => 0,
            Self::MidiNoteOff => 1,
            Self::MidiNoteOn => 2,
            Self::MidiControlChange => 3,
            Self::MidiPitchBend => 4,
            Self::AutomationBreakpoint => 5,
        }
    }

    pub fn is_hard_boundary(self) -> bool {
        matches!(
            self,
            Self::BypassToggle | Self::MidiNoteOn | Self::MidiNoteOff
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum RampCurveKind {
    Step,
    Linear,
    Exponential { tension: f64 },
    SCurve,
}

impl RampCurveKind {
    pub fn validate(self, pid: u32) -> Result<(), SubdivisionError> {
        if let Self::Exponential { tension: t } = self
            && (!t.is_finite() || t <= 0.0 || t > 16.0)
        {
            return Err(SubdivisionError::InvalidRampTension(pid, t));
        }
        Ok(())
    }

    pub fn evaluate_normalized(self, t: f64) -> f64 {
        let c = t.clamp(0.0, 1.0);
        match self {
            Self::Step => f64::from(u8::from(c >= 1.0)),
            Self::Linear => c,
            Self::Exponential { tension } => c.powf(tension),
            Self::SCurve => c * c * (3.0 - 2.0 * c),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum EventPayload {
    MidiNoteOn {
        channel: u8,
        note: u8,
        velocity: u8,
    },
    MidiNoteOff {
        channel: u8,
        note: u8,
        velocity: u8,
    },
    MidiControlChange {
        channel: u8,
        controller: u8,
        value: u8,
    },
    MidiPitchBend {
        channel: u8,
        value: i16,
    },
    AutomationBreakpoint {
        param_id: u32,
        target_value: f64,
        curve: RampCurveKind,
    },
    BypassToggle {
        bypassed: bool,
        crossfade_samples: u32,
    },
}

impl EventPayload {
    pub fn category(&self) -> EventCategory {
        match self {
            Self::BypassToggle { .. } => EventCategory::BypassToggle,
            Self::MidiNoteOff { .. } => EventCategory::MidiNoteOff,
            Self::MidiNoteOn { .. } => EventCategory::MidiNoteOn,
            Self::MidiControlChange { .. } => EventCategory::MidiControlChange,
            Self::MidiPitchBend { .. } => EventCategory::MidiPitchBend,
            Self::AutomationBreakpoint { .. } => EventCategory::AutomationBreakpoint,
        }
    }

    pub fn validate(&self, eid: u64) -> Result<(), SubdivisionError> {
        match *self {
            Self::MidiNoteOn {
                channel: c,
                note: a,
                velocity: b,
            }
            | Self::MidiNoteOff {
                channel: c,
                note: a,
                velocity: b,
            }
            | Self::MidiControlChange {
                channel: c,
                controller: a,
                value: b,
            } => {
                midi_chk(eid, "通道号", i32::from(c), 0, 15)?;
                midi_chk(eid, "数据字节一", i32::from(a), 0, 127)?;
                midi_chk(eid, "数据字节二", i32::from(b), 0, 127)
            }
            Self::MidiPitchBend {
                channel: c,
                value: v,
            } => {
                midi_chk(eid, "通道号", i32::from(c), 0, 15)?;
                midi_chk(eid, "弯音值", i32::from(v), -8192, 8191)
            }
            Self::AutomationBreakpoint {
                param_id,
                target_value,
                curve,
            } => {
                if !target_value.is_finite() {
                    return Err(SubdivisionError::NonFiniteParameterValue(
                        param_id,
                        target_value,
                    ));
                }
                curve.validate(param_id)
            }
            Self::BypassToggle { .. } => Ok(()),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ScheduledEvent {
    pub event_id: u64,
    pub node_id: u32,
    pub sample_offset: u32,
    pub ingress_sequence: u64,
    pub payload: EventPayload,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DispatchedEvent {
    pub event_id: u64,
    pub node_id: u32,
    pub scheduled_sample_offset: u32,
    pub ingress_sequence: u64,
    pub category: EventCategory,
    pub coalesced: bool,
    pub snapped_to_simd: bool,
    pub timing_jitter_samples: i32,
    pub payload: EventPayload,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParameterRamp {
    pub param_id: u32,
    pub node_id: u32,
    pub start_sample: u32,
    pub end_sample: u32,
    pub start_value: f64,
    pub end_value: f64,
    pub curve: RampCurveKind,
}

impl ParameterRamp {
    pub fn validate(&self, hf: u32) -> Result<(), SubdivisionError> {
        if self.start_sample >= self.end_sample || self.end_sample > hf {
            return Err(SubdivisionError::InvalidRampRange(
                self.param_id,
                self.start_sample,
                self.end_sample,
                hf,
            ));
        }
        for v in [self.start_value, self.end_value] {
            if !v.is_finite() {
                return Err(SubdivisionError::NonFiniteParameterValue(self.param_id, v));
            }
        }
        self.curve.validate(self.param_id)
    }

    pub fn evaluate_at_sample(&self, s: u32) -> f64 {
        if s <= self.start_sample {
            return self.start_value;
        }
        if s >= self.end_sample {
            return self.end_value;
        }
        let t = f64::from(s - self.start_sample) / f64::from(self.end_sample - self.start_sample);
        self.start_value + (self.end_value - self.start_value) * self.curve.evaluate_normalized(t)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SplitRampSegment {
    pub param_id: u32,
    pub node_id: u32,
    pub global_start_sample: u32,
    pub global_end_sample: u32,
    pub local_start_offset: u32,
    pub local_end_offset: u32,
    pub start_value: f64,
    pub end_value: f64,
    pub delta_per_sample: f64,
    pub curve: RampCurveKind,
    pub orig_span: (u32, u32),
    pub orig_vals: (f64, f64),
}

impl SplitRampSegment {
    pub fn evaluate_local_sample(&self, local_offset: u32) -> f64 {
        let d = local_offset.clamp(self.local_start_offset, self.local_end_offset)
            - self.local_start_offset;
        if matches!(self.curve, RampCurveKind::Linear) {
            return self.start_value + self.delta_per_sample * f64::from(d);
        }
        let (gs, (os, oe)) = (self.global_start_sample + d, self.orig_span);
        if gs <= os {
            return self.orig_vals.0;
        }
        if gs >= oe {
            return self.orig_vals.1;
        }
        let t = f64::from(gs - os) / f64::from(oe - os);
        self.orig_vals.0 + (self.orig_vals.1 - self.orig_vals.0) * self.curve.evaluate_normalized(t)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RampSplitVerification {
    pub param_id: u32,
    pub node_id: u32,
    pub segment_count: usize,
    pub continuity_verified: bool,
    pub boundary_fidelity_verified: bool,
    pub max_abs_error: f64,
    pub rms_error: f64,
    pub probe_sample_count: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SliceExecutionPath {
    PureSimd,
    SimdWithScalarTail,
    PureScalarFallback,
}

impl SliceExecutionPath {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::PureSimd => "纯向量化执行",
            Self::SimdWithScalarTail => "向量主段加标量尾块回退",
            Self::PureScalarFallback => "纯标量回退执行",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SubBlockSlice {
    pub slice_index: usize,
    pub start_sample: u32,
    pub end_sample: u32,
    pub frame_count: u32,
    pub simd_lane_width: u32,
    pub simd_vector_frames: u32,
    pub scalar_tail_frames: u32,
    pub execution_path: SliceExecutionPath,
    pub boundary_events: Vec<DispatchedEvent>,
    pub active_ramps: Vec<SplitRampSegment>,
    pub bypass_states: BTreeMap<u32, bool>,
}

impl SubBlockSlice {
    pub fn simd_vector_iterations(&self) -> u32 {
        self.simd_vector_frames / self.simd_lane_width.max(1)
    }

    pub fn is_start_simd_aligned(&self) -> bool {
        self.start_sample
            .is_multiple_of(self.simd_lane_width.max(1))
    }

    pub fn is_full_simd_aligned(&self) -> bool {
        self.scalar_tail_frames == 0 && self.simd_vector_frames > 0
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SubdivisionOverheadStats {
    pub slice_count: usize,
    pub coalesced_event_count: usize,
    pub snapped_event_count: usize,
    pub total_scalar_tail_frames: u32,
    pub simd_utilization_ratio: f64,
    pub scalar_fallback_ratio: f64,
    pub pure_simd_slice_count: usize,
    pub overhead_cycles: f64,
    pub overhead_ratio: f64,
    pub within_budget: bool,
}

impl SubdivisionOverheadStats {
    pub fn overhead_cycles(&self) -> f64 {
        self.overhead_cycles
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DiagnosticSeverity {
    Info,
    Warning,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DiagnosticCode {
    EventCoalesced,
    EventSnappedToSimdBoundary,
    ScalarTailFallbackTriggered,
    MaxSubBlockLimitReached,
    OverheadBudgetExceeded,
    RampContinuityVerified,
    BypassCrossfadeClamped,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiagnosticEntry {
    pub code: DiagnosticCode,
    pub severity: DiagnosticSeverity,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OrderingStabilityReceipt {
    pub total_events: usize,
    pub tie_group_count: usize,
    pub stable_order_verified: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SubBlockSchedulePlan {
    pub host_block_frames: u32,
    pub sample_rate_hz: u32,
    pub simd_alignment: SimdLaneAlignment,
    pub slices: Vec<SubBlockSlice>,
    pub ramp_verifications: Vec<RampSplitVerification>,
    pub ordering_receipt: OrderingStabilityReceipt,
    pub overhead_stats: SubdivisionOverheadStats,
    pub diagnostics: Vec<DiagnosticEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanAuditReport {
    pub partition_contiguous: bool,
    pub event_conservation_ok: bool,
    pub ordering_stability_ok: bool,
    pub ramp_continuity_ok: bool,
    pub simd_accounting_ok: bool,
    pub audit_summary_zh: String,
}

#[derive(Debug, Clone, PartialEq)]
pub enum SubdivisionError {
    InvalidConfig(String, String),
    EventOffsetOutOfRange {
        event_id: u64,
        offset: u32,
        host_block_frames: u32,
    },
    DuplicateEventId(u64),
    InvalidMidiValue {
        event_id: u64,
        field: String,
        value: i32,
        min: i32,
        max: i32,
    },
    NonFiniteParameterValue(u32, f64),
    InvalidRampRange(u32, u32, u32, u32),
    InvalidRampTension(u32, f64),
    OverlappingParamRamp {
        param_id: u32,
        node_id: u32,
        first_end: u32,
        second_start: u32,
    },
    RampInterpolationDriftExceeded(u32, f64, f64),
    ScheduleInvariantViolation(String),
}

impl fmt::Display for SubdivisionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfig(k, d) => write!(f, "配置项「{k}」无效：{d}"),
            Self::EventOffsetOutOfRange {
                event_id: e,
                offset: o,
                host_block_frames: h,
            } => {
                write!(
                    f,
                    "事件 {e} 偏移 {o} 越界，范围 0..={}",
                    h.saturating_sub(1)
                )
            }
            Self::DuplicateEventId(e) => write!(f, "重复事件编号 {e}"),
            Self::InvalidMidiValue {
                event_id: e,
                field: k,
                value: v,
                min,
                max,
            } => {
                write!(f, "事件 {e} MIDI {k} 取值 {v} 超出 {min}..={max}")
            }
            Self::NonFiniteParameterValue(p, v) => write!(f, "参数 {p} 非有限浮点值（{v}）"),
            Self::InvalidRampRange(p, s, e, h) => {
                write!(f, "参数 {p} 斜坡 [{s},{e}) 超出宿主块 {h}")
            }
            Self::InvalidRampTension(p, t) => write!(f, "参数 {p} 指数张力 {t} 不在 (0,16]"),
            Self::OverlappingParamRamp {
                param_id: p,
                node_id: n,
                first_end: e1,
                second_start: s2,
            } => {
                write!(f, "节点 {n} 参数 {p} 斜坡重叠（{e1}>{s2}）")
            }
            Self::RampInterpolationDriftExceeded(p, m, l) => {
                write!(f, "参数 {p} 误差 {m:.9} 超限 {l:.9}")
            }
            Self::ScheduleInvariantViolation(d) => write!(f, "调度不变量校验失败：{d}"),
        }
    }
}

impl Error for SubdivisionError {}

#[derive(Debug, Clone)]
pub struct DspSubBlockSubdivider {
    config: SubdivisionSpecConfig,
    host_block_frames: u32,
}

impl DspSubBlockSubdivider {
    pub fn new(config: SubdivisionSpecConfig) -> Result<Self, SubdivisionError> {
        let host_block_frames = config.validate()?;
        Ok(Self {
            config,
            host_block_frames,
        })
    }

    pub fn config(&self) -> &SubdivisionSpecConfig {
        &self.config
    }

    pub fn plan_block(
        &self,
        events: &[ScheduledEvent],
        ramps: &[ParameterRamp],
        initial_bypass_states: &BTreeMap<u32, bool>,
    ) -> Result<SubBlockSchedulePlan, SubdivisionError> {
        self.validate_inputs(events, ramps)?;
        let (mut diags, w) = (Vec::new(), self.config.simd_alignment.lane_width());

        let mut staged: Vec<DispatchedEvent> = events
            .iter()
            .map(|ev| {
                let category = ev.payload.category();
                let (adj, snapped) =
                    self.apply_alignment_policy(ev.sample_offset, category, w, &mut diags);
                DispatchedEvent {
                    event_id: ev.event_id,
                    node_id: ev.node_id,
                    scheduled_sample_offset: adj,
                    ingress_sequence: ev.ingress_sequence,
                    category,
                    coalesced: false,
                    snapped_to_simd: snapped,
                    timing_jitter_samples: (adj as i64 - ev.sample_offset as i64) as i32,
                    payload: ev.payload.clone(),
                }
            })
            .collect();

        sort_dispatched(&mut staged);
        self.apply_coalesce_window(&mut staged, w, &mut diags);
        sort_dispatched(&mut staged);

        let mut pts = BTreeSet::from([0, self.host_block_frames]);
        for ev in &staged {
            pts.insert(ev.scheduled_sample_offset);
        }
        for r in ramps {
            for s in [r.start_sample, r.end_sample] {
                if s < self.host_block_frames {
                    pts.insert(s);
                }
            }
        }
        let mut boundaries: Vec<u32> = pts.into_iter().collect();
        self.enforce_max_sub_block_cap(&mut boundaries, &mut staged, &mut diags);
        sort_dispatched(&mut staged);

        let ordering_receipt = compute_ordering_receipt(&staged);
        let mut by_offset: BTreeMap<u32, Vec<DispatchedEvent>> = BTreeMap::new();
        for ev in staged {
            by_offset
                .entry(ev.scheduled_sample_offset)
                .or_default()
                .push(ev);
        }

        let slices = self.build_slices(
            &boundaries,
            &mut by_offset,
            ramps,
            initial_bypass_states,
            w,
            &mut diags,
        )?;
        let ramp_verifications = self.verify_ramps(ramps, &slices, &mut diags)?;
        let overhead_stats = self.compute_overhead_stats(&slices, &mut diags);

        Ok(SubBlockSchedulePlan {
            host_block_frames: self.host_block_frames,
            sample_rate_hz: self.config.sample_rate_hz,
            simd_alignment: self.config.simd_alignment,
            slices,
            ramp_verifications,
            ordering_receipt,
            overhead_stats,
            diagnostics: diags,
        })
    }

    pub fn verify_plan_invariants(
        &self,
        plan: &SubBlockSchedulePlan,
        events: &[ScheduledEvent],
        ramps: &[ParameterRamp],
    ) -> Result<PlanAuditReport, SubdivisionError> {
        let (mut ok_part, mut ok_simd, mut cur, mut cnt) =
            (!plan.slices.is_empty(), true, 0_u32, 0_usize);
        let mut ids = BTreeSet::new();

        for (idx, s) in plan.slices.iter().enumerate() {
            ok_part &= s.slice_index == idx
                && s.start_sample == cur
                && s.end_sample > s.start_sample
                && s.frame_count == s.end_sample - s.start_sample;
            ok_simd &= s.simd_vector_frames + s.scalar_tail_frames == s.frame_count
                && s.simd_vector_iterations() * s.simd_lane_width == s.simd_vector_frames;
            for ev in &s.boundary_events {
                if ev.scheduled_sample_offset != s.start_sample {
                    return Err(SubdivisionError::ScheduleInvariantViolation(format!(
                        "事件 {} 偏移与起点不一致",
                        ev.event_id
                    )));
                }
                ids.insert(ev.event_id);
                cnt += 1;
            }
            cur = s.end_sample;
        }
        ok_part &= cur == plan.host_block_frames;

        let in_ids: BTreeSet<u64> = events.iter().map(|e| e.event_id).collect();
        let ok_ev = cnt == events.len() && ids == in_ids;
        let ok_ord = plan.ordering_receipt.stable_order_verified
            && plan.ordering_receipt.total_events == events.len();
        let ok_ramp = plan.ramp_verifications.len() == ramps.len()
            && plan
                .ramp_verifications
                .iter()
                .all(|v| v.continuity_verified && v.boundary_fidelity_verified);
        if !(ok_part && ok_ev && ok_ord && ok_ramp && ok_simd) {
            return Err(SubdivisionError::ScheduleInvariantViolation(format!(
                "连续={ok_part} 守恒={ok_ev} 稳定={ok_ord} 斜坡={ok_ramp} 向量={ok_simd}"
            )));
        }

        let summary = format!(
            "宿主块 {} 切分 {} 子块，事件 {}、斜坡 {} 全部通过",
            plan.host_block_frames,
            plan.slices.len(),
            events.len(),
            ramps.len()
        );
        Ok(PlanAuditReport {
            partition_contiguous: ok_part,
            event_conservation_ok: ok_ev,
            ordering_stability_ok: ok_ord,
            ramp_continuity_ok: ok_ramp,
            simd_accounting_ok: ok_simd,
            audit_summary_zh: summary,
        })
    }

    pub fn summarize_plan_zh(&self, plan: &SubBlockSchedulePlan) -> String {
        let st = &plan.overhead_stats;
        let b = if st.within_budget {
            "符合预算"
        } else {
            "超出预算"
        };
        let (u, o) = (st.simd_utilization_ratio * 100.0, st.overhead_ratio * 100.0);
        format!(
            "调度摘要：{} 采样/{} 赫兹/{}，{} 子块，向量 {u:.1}%，开销 {o:.1}%（{b}）",
            plan.host_block_frames,
            plan.sample_rate_hz,
            plan.simd_alignment.label_zh(),
            st.slice_count
        )
    }

    fn build_slices(
        &self,
        boundaries: &[u32],
        by_offset: &mut BTreeMap<u32, Vec<DispatchedEvent>>,
        ramps: &[ParameterRamp],
        init_bp: &BTreeMap<u32, bool>,
        w: u32,
        diags: &mut Vec<DiagnosticEntry>,
    ) -> Result<Vec<SubBlockSlice>, SubdivisionError> {
        let mut bypass = init_bp.clone();
        let mut slices = Vec::with_capacity(boundaries.len().saturating_sub(1));

        for (idx, win) in boundaries.windows(2).enumerate() {
            let (st, ed) = (win[0], win[1]);
            let fc = ed - st;
            let (vf, tf) = ((fc / w) * w, fc % w);
            let path = match (w == 1 || vf == 0, tf == 0) {
                (true, _) => SliceExecutionPath::PureScalarFallback,
                (false, true) => SliceExecutionPath::PureSimd,
                (false, false) => SliceExecutionPath::SimdWithScalarTail,
            };

            if tf > 0 || matches!(path, SliceExecutionPath::PureScalarFallback) {
                let msg = format!("子块 {idx}[{st},{ed}) 标量回退：向量 {vf} 尾块 {tf}");
                push_d(
                    diags,
                    DiagnosticCode::ScalarTailFallbackTriggered,
                    false,
                    msg,
                );
            }

            let boundary_events = match by_offset.remove(&st) {
                Some(list) => list,
                None => Vec::new(),
            };
            for ev in &boundary_events {
                if let EventPayload::BypassToggle {
                    bypassed,
                    crossfade_samples: xf,
                } = ev.payload
                {
                    bypass.insert(ev.node_id, bypassed);
                    if xf > fc {
                        let msg = format!("节点 {} 淡变 {xf} 超出子块 {fc}", ev.node_id);
                        push_d(diags, DiagnosticCode::BypassCrossfadeClamped, true, msg);
                    }
                }
            }

            let mut active_ramps = Vec::new();
            for r in ramps {
                let (ss, se) = (r.start_sample.max(st), r.end_sample.min(ed));
                if ss < se {
                    let (sv, ev) = (
                        sanitize(r.evaluate_at_sample(ss)),
                        sanitize(r.evaluate_at_sample(se)),
                    );
                    active_ramps.push(SplitRampSegment {
                        param_id: r.param_id,
                        node_id: r.node_id,
                        global_start_sample: ss,
                        global_end_sample: se,
                        local_start_offset: ss - st,
                        local_end_offset: se - st,
                        start_value: sv,
                        end_value: ev,
                        delta_per_sample: (ev - sv) / f64::from(se - ss),
                        curve: r.curve,
                        orig_span: (r.start_sample, r.end_sample),
                        orig_vals: (r.start_value, r.end_value),
                    });
                }
            }

            slices.push(SubBlockSlice {
                slice_index: idx,
                start_sample: st,
                end_sample: ed,
                frame_count: fc,
                simd_lane_width: w,
                simd_vector_frames: vf,
                scalar_tail_frames: tf,
                execution_path: path,
                boundary_events,
                active_ramps,
                bypass_states: bypass.clone(),
            });
        }

        if !by_offset.is_empty() {
            return Err(SubdivisionError::ScheduleInvariantViolation(String::from(
                "存在孤立事件",
            )));
        }
        Ok(slices)
    }

    fn validate_inputs(
        &self,
        events: &[ScheduledEvent],
        ramps: &[ParameterRamp],
    ) -> Result<(), SubdivisionError> {
        let mut seen = BTreeSet::new();
        for ev in events {
            if !seen.insert(ev.event_id) {
                return Err(SubdivisionError::DuplicateEventId(ev.event_id));
            }
            if ev.sample_offset >= self.host_block_frames {
                let (event_id, offset, host_block_frames) =
                    (ev.event_id, ev.sample_offset, self.host_block_frames);
                return Err(SubdivisionError::EventOffsetOutOfRange {
                    event_id,
                    offset,
                    host_block_frames,
                });
            }
            ev.payload.validate(ev.event_id)?;
        }

        let mut by_key: BTreeMap<(u32, u32), Vec<(u32, u32)>> = BTreeMap::new();
        for r in ramps {
            r.validate(self.host_block_frames)?;
            by_key
                .entry((r.node_id, r.param_id))
                .or_default()
                .push((r.start_sample, r.end_sample));
        }
        for ((node_id, param_id), mut ivs) in by_key {
            ivs.sort_by_key(|p| p.0);
            if let Some(p) = ivs.windows(2).find(|p| p[0].1 > p[1].0) {
                let (first_end, second_start) = (p[0].1, p[1].0);
                return Err(SubdivisionError::OverlappingParamRamp {
                    param_id,
                    node_id,
                    first_end,
                    second_start,
                });
            }
        }
        Ok(())
    }

    fn apply_alignment_policy(
        &self,
        offset: u32,
        cat: EventCategory,
        w: u32,
        diags: &mut Vec<DiagnosticEntry>,
    ) -> (u32, bool) {
        if w <= 1 || offset == 0 || offset.is_multiple_of(w) {
            return (offset, false);
        }
        match self.config.alignment_policy {
            SimdAlignmentPolicy::ExactSplitWithScalarTail => (offset, false),
            SimdAlignmentPolicy::StrictSnapFloor => {
                let s = (offset / w) * w;
                push_d(
                    diags,
                    DiagnosticCode::EventSnappedToSimdBoundary,
                    false,
                    format!("偏移 {offset} 吸附至 {s}"),
                );
                (s, true)
            }
            SimdAlignmentPolicy::HybridBoundarySnapAndTail {
                snap_tolerance_samples: tol,
            } => {
                if cat.is_hard_boundary() || tol == 0 {
                    return (offset, false);
                }
                let (fb, cb) = ((offset / w) * w, ((offset / w) + 1) * w);
                let (df, dc) = (offset - fb, cb.saturating_sub(offset));
                let s = if df <= dc && df <= tol {
                    fb
                } else if cb < self.host_block_frames && dc <= tol {
                    cb
                } else if df <= tol {
                    fb
                } else {
                    return (offset, false);
                };
                push_d(
                    diags,
                    DiagnosticCode::EventSnappedToSimdBoundary,
                    false,
                    format!("软事件 {offset} 吸附至 {s}"),
                );
                (s, true)
            }
        }
    }

    fn apply_coalesce_window(
        &self,
        events: &mut [DispatchedEvent],
        w: u32,
        diags: &mut Vec<DiagnosticEntry>,
    ) {
        if matches!(self.config.coalesce_mode, CoalesceMode::Disabled) {
            return;
        }
        let (min_gap, mut last_b) = (self.config.min_sub_block_frames, 0_u32);
        for ev in events.iter_mut() {
            let off = ev.scheduled_sample_offset;
            if off == last_b || off.saturating_sub(last_b) >= min_gap {
                last_b = off;
                continue;
            }
            let protect = matches!(
                self.config.coalesce_mode,
                CoalesceMode::NeverCoalesceHardEvents | CoalesceMode::DeferSoftToAlignedBoundary
            );
            if protect && ev.category.is_hard_boundary() {
                last_b = off;
                continue;
            }
            let new_off = if matches!(
                self.config.coalesce_mode,
                CoalesceMode::DeferSoftToAlignedBoundary
            ) {
                let base = last_b.saturating_add(min_gap);
                let aligned = if w > 1 && !base.is_multiple_of(w) {
                    base.saturating_add(w - (base % w))
                } else {
                    base
                };
                if aligned >= self.host_block_frames {
                    last_b
                } else {
                    aligned
                }
            } else {
                last_b
            };
            ev.timing_jitter_samples += (new_off as i64 - off as i64) as i32;
            ev.scheduled_sample_offset = new_off;
            ev.coalesced = true;
            push_d(
                diags,
                DiagnosticCode::EventCoalesced,
                false,
                format!("事件 {} 合并至 {new_off}", ev.event_id),
            );
            last_b = last_b.max(new_off);
        }
    }

    fn enforce_max_sub_block_cap(
        &self,
        boundaries: &mut Vec<u32>,
        events: &mut [DispatchedEvent],
        diags: &mut Vec<DiagnosticEntry>,
    ) {
        let max_s = self.config.max_sub_blocks_per_host_block;
        while boundaries.len().saturating_sub(1) > max_s {
            let best = match (1..(boundaries.len() - 1)).min_by_key(|&i| {
                (boundaries[i] - boundaries[i - 1]).min(boundaries[i + 1] - boundaries[i])
            }) {
                Some(i) => i,
                None => break,
            };
            let (removed, target) = (boundaries.remove(best), boundaries[best - 1]);
            for ev in events
                .iter_mut()
                .filter(|e| e.scheduled_sample_offset == removed)
            {
                ev.timing_jitter_samples += (target as i64 - removed as i64) as i32;
                ev.scheduled_sample_offset = target;
                ev.coalesced = true;
            }
            push_d(
                diags,
                DiagnosticCode::MaxSubBlockLimitReached,
                true,
                format!("超上限 {max_s}，切分点 {removed} 合并至 {target}"),
            );
        }
    }

    fn verify_ramps(
        &self,
        ramps: &[ParameterRamp],
        slices: &[SubBlockSlice],
        diags: &mut Vec<DiagnosticEntry>,
    ) -> Result<Vec<RampSplitVerification>, SubdivisionError> {
        let (limit, mut out) = (
            self.config.max_interpolation_error,
            Vec::with_capacity(ramps.len()),
        );
        for r in ramps {
            let mut segs: Vec<&SplitRampSegment> = slices
                .iter()
                .flat_map(|s| s.active_ramps.iter())
                .filter(|g| {
                    g.param_id == r.param_id
                        && g.node_id == r.node_id
                        && g.orig_span == (r.start_sample, r.end_sample)
                })
                .collect();
            segs.sort_by_key(|g| g.global_start_sample);
            if segs.is_empty() {
                return Err(SubdivisionError::ScheduleInvariantViolation(format!(
                    "节点 {} 参数 {} 斜坡缺失",
                    r.node_id, r.param_id
                )));
            }

            let (first, last) = (segs[0], segs[segs.len() - 1]);
            let (s_err, e_err) = (
                (first.start_value - r.start_value).abs(),
                (last.end_value - r.end_value).abs(),
            );
            let boundary_ok = first.global_start_sample == r.start_sample
                && last.global_end_sample == r.end_sample
                && s_err <= limit
                && e_err <= limit;
            let (mut cont_ok, mut max_err, mut sq_sum, mut probes) =
                (true, s_err.max(e_err), 0.0_f64, 0_usize);

            for p in segs.windows(2) {
                let seam = (p[0].end_value - p[1].start_value).abs();
                cont_ok &= p[0].global_end_sample == p[1].global_start_sample && seam <= limit;
                max_err = max_err.max(seam);
            }
            for seg in &segs {
                let span = seg.global_end_sample - seg.global_start_sample;
                let steps = RAMP_PROBE_POINTS.min(span).max(1);
                for p in 0..=steps {
                    let d = (span * p) / steps;
                    let err = (sanitize(seg.evaluate_local_sample(seg.local_start_offset + d))
                        - sanitize(r.evaluate_at_sample(seg.global_start_sample + d)))
                    .abs();
                    max_err = max_err.max(err);
                    sq_sum += err * err;
                    probes += 1;
                }
            }

            if max_err > limit {
                return Err(SubdivisionError::RampInterpolationDriftExceeded(
                    r.param_id, max_err, limit,
                ));
            }
            let msg = format!(
                "节点 {} 参数 {} 拆分 {} 段，误差 {max_err:.9}",
                r.node_id,
                r.param_id,
                segs.len()
            );
            push_d(diags, DiagnosticCode::RampContinuityVerified, false, msg);
            out.push(RampSplitVerification {
                param_id: r.param_id,
                node_id: r.node_id,
                segment_count: segs.len(),
                continuity_verified: cont_ok,
                boundary_fidelity_verified: boundary_ok,
                max_abs_error: max_err,
                rms_error: if probes > 0 {
                    (sq_sum / (probes as f64)).sqrt()
                } else {
                    0.0
                },
                probe_sample_count: probes,
            });
        }
        Ok(out)
    }

    fn compute_overhead_stats(
        &self,
        slices: &[SubBlockSlice],
        diags: &mut Vec<DiagnosticEntry>,
    ) -> SubdivisionOverheadStats {
        let (mut coalesced, mut snapped, mut pure_simd, mut simd_f, mut tail_f) =
            (0_usize, 0_usize, 0_usize, 0_u32, 0_u32);
        for s in slices {
            simd_f += s.simd_vector_frames;
            tail_f += s.scalar_tail_frames;
            pure_simd += usize::from(matches!(s.execution_path, SliceExecutionPath::PureSimd));
            for ev in &s.boundary_events {
                coalesced += usize::from(ev.coalesced);
                snapped += usize::from(ev.snapped_to_simd);
            }
        }
        let (host_f, sc, du) = (
            f64::from(self.host_block_frames),
            slices.len(),
            self.config.per_slice_dispatch_cycles as f64,
        );
        let baseline = du + host_f * PER_SAMPLE_SIMD_CYCLES;
        let total = (sc as f64) * du
            + f64::from(simd_f) * PER_SAMPLE_SIMD_CYCLES
            + f64::from(tail_f) * PER_SAMPLE_SCALAR_CYCLES;
        let overhead_cycles = (total - baseline).max(0.0);
        let overhead_ratio = if baseline > 0.0 {
            overhead_cycles / baseline
        } else {
            0.0
        };
        let within_budget = overhead_ratio <= self.config.max_overhead_ratio;
        if !within_budget {
            let msg = format!(
                "开销 {:.2}% 超出上限 {:.2}%",
                overhead_ratio * 100.0,
                self.config.max_overhead_ratio * 100.0
            );
            push_d(diags, DiagnosticCode::OverheadBudgetExceeded, true, msg);
        }
        SubdivisionOverheadStats {
            slice_count: sc,
            coalesced_event_count: coalesced,
            snapped_event_count: snapped,
            total_scalar_tail_frames: tail_f,
            simd_utilization_ratio: f64::from(simd_f) / host_f,
            scalar_fallback_ratio: f64::from(tail_f) / host_f,
            pure_simd_slice_count: pure_simd,
            overhead_cycles,
            overhead_ratio,
            within_budget,
        }
    }
}

fn cfg_err(field: &str, detail: String) -> SubdivisionError {
    SubdivisionError::InvalidConfig(String::from(field), detail)
}

fn push_d(list: &mut Vec<DiagnosticEntry>, code: DiagnosticCode, warn: bool, message: String) {
    let severity = if warn {
        DiagnosticSeverity::Warning
    } else {
        DiagnosticSeverity::Info
    };
    list.push(DiagnosticEntry {
        code,
        severity,
        message,
    });
}

fn midi_chk(
    event_id: u64,
    field: &str,
    value: i32,
    min: i32,
    max: i32,
) -> Result<(), SubdivisionError> {
    if value < min || value > max {
        return Err(SubdivisionError::InvalidMidiValue {
            event_id,
            field: String::from(field),
            value,
            min,
            max,
        });
    }
    Ok(())
}

fn sort_dispatched(events: &mut [DispatchedEvent]) {
    events.sort_by_key(|e| {
        (
            e.scheduled_sample_offset,
            e.category.priority_rank(),
            e.ingress_sequence,
            e.event_id,
        )
    });
}

fn compute_ordering_receipt(events: &[DispatchedEvent]) -> OrderingStabilityReceipt {
    let mut ties: BTreeMap<(u32, u8), Vec<u64>> = BTreeMap::new();
    for ev in events {
        ties.entry((ev.scheduled_sample_offset, ev.category.priority_rank()))
            .or_default()
            .push(ev.ingress_sequence);
    }
    let (mut tie_group_count, mut stable_order_verified) = (0_usize, true);
    for seqs in ties.values().filter(|s| s.len() > 1) {
        tie_group_count += 1;
        stable_order_verified &= !seqs.windows(2).any(|p| p[0] > p[1]);
    }
    OrderingStabilityReceipt {
        total_events: events.len(),
        tie_group_count,
        stable_order_verified,
    }
}

fn sanitize(value: f64) -> f64 {
    if value.abs() < DENORMAL_GUARD_EPSILON {
        0.0
    } else {
        value
    }
}
