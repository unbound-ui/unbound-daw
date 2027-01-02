use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MIN_SR_HZ: u32 = 8_000;
const MAX_SR_HZ: u32 = 768_000;
const SNAP_EPS: f64 = 1e-6;

type Res<T> = Result<T, AutomationModeError>;
type Out = LaneStepOutput;
type OptPunch = Option<PunchWindow>;
type OptRcpt = Option<CommitReceipt>;
type StepMap = BTreeMap<u64, LaneStepOutput>;
use AutomationMode as M;
use AutomationModeError as E;
use CommitTrigger as Ct;
use LaneWritePhase as Ph;

fn check_range(field: &'static str, v: f64, lo: f64, hi: f64) -> Res<f64> {
    if v.is_finite() && (lo..=hi).contains(&v) {
        Ok(v)
    } else {
        Err(E::OutOfRange(field, v, lo, hi))
    }
}

fn clamp_f(v: f64, lo: f64, hi: f64) -> f64 {
    if v.is_finite() { v.clamp(lo, hi) } else { 0.0 }
}

#[derive(Debug, Clone, PartialEq)]
pub enum AutomationModeError {
    OutOfRange(&'static str, f64, f64, f64),
    InvalidRange(&'static str, u64, u64),
    InvalidSampleRate(u32),
    InvalidDiscreteSteps(u16),
    NonMonotonicTime(u64, u64),
    DuplicateLaneId(u64),
    LaneNotFound(u64),
    DuplicateParameterKey(ParameterKey),
    PreviewNotActive(u64),
    TransportStateInvalid(&'static str),
    CapacityExceeded(&'static str, usize, usize),
}

impl fmt::Display for AutomationModeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::OutOfRange(k, v, lo, hi) => {
                write!(f, "字段“{k}”数值 {v} 无效，必须在 [{lo}, {hi}] 内")
            }
            Self::InvalidRange(k, s, e) => write!(f, "“{k}”区间无效：起始 {s} 与结束 {e} 顺序错误"),
            Self::InvalidSampleRate(r) => {
                write!(f, "采样率 {r} Hz 超出 [{MIN_SR_HZ}, {MAX_SR_HZ}]")
            }
            Self::InvalidDiscreteSteps(s) => write!(f, "离散阶梯数 {s} 无效，必须至少为 2"),
            Self::NonMonotonicTime(p, c) => write!(f, "时间非单调递增：上次 {p}，本次 {c}"),
            Self::DuplicateLaneId(id) => write!(f, "自动化通道 {id} 已存在"),
            Self::LaneNotFound(id) => write!(f, "未找到自动化通道 {id}"),
            Self::DuplicateParameterKey(k) => write!(
                f,
                "参数（轨道 {} / 插件槽 {} / 参数 {}）已绑定其他通道",
                k.track_id, k.plugin_slot, k.param_id
            ),
            Self::PreviewNotActive(id) => write!(f, "通道 {id} 未处于试听预览状态"),
            Self::TransportStateInvalid(m) => write!(f, "传输状态无效：{m}"),
            Self::CapacityExceeded(k, c, l) => write!(f, "资源“{k}”超限：{c}/{l}"),
        }
    }
}

impl Error for AutomationModeError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ParameterKey {
    pub track_id: u32,
    pub plugin_slot: u16,
    pub param_id: u32,
}

impl ParameterKey {
    pub fn new(track_id: u32, plugin_slot: u16, param_id: u32) -> Self {
        Self {
            track_id,
            plugin_slot,
            param_id,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AutomationMode {
    Off,
    Read,
    Touch,
    Latch,
    Write,
    TrimTouch,
    TrimLatch,
    Preview,
}

impl AutomationMode {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::Off => "关闭 (Off)",
            Self::Read => "只读 (Read)",
            Self::Touch => "触摸写入 (Touch)",
            Self::Latch => "锁存写入 (Latch)",
            Self::Write => "覆写模式 (Write)",
            Self::TrimTouch => "相对触摸叠写 (Trim-Touch)",
            Self::TrimLatch => "相对锁存叠写 (Trim-Latch)",
            Self::Preview => "试听预览 (Preview)",
        }
    }

    pub fn reads_existing_curve(self) -> bool {
        !matches!(self, Self::Off)
    }

    pub fn can_write_during_playback(self) -> bool {
        matches!(
            self,
            Self::Touch | Self::Latch | Self::Write | Self::TrimTouch | Self::TrimLatch
        )
    }

    pub fn is_trim_mode(self) -> bool {
        matches!(self, Self::TrimTouch | Self::TrimLatch)
    }

    pub fn is_latching_mode(self) -> bool {
        matches!(self, Self::Latch | Self::TrimLatch)
    }

    pub fn is_touch_glide_mode(self) -> bool {
        matches!(self, Self::Touch | Self::TrimTouch)
    }

    pub fn is_preview_mode(self) -> bool {
        matches!(self, Self::Preview)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WriteDowngradePolicy {
    DowngradeToTouch,
    DowngradeToLatch,
    DowngradeToRead,
    KeepWriteArmed,
}

impl WriteDowngradePolicy {
    pub fn target_mode(self) -> AutomationMode {
        match self {
            Self::DowngradeToTouch => M::Touch,
            Self::DowngradeToLatch => M::Latch,
            Self::DowngradeToRead => M::Read,
            Self::KeepWriteArmed => M::Write,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum GlideCurveShape {
    Linear,
    Logarithmic,
    Exponential,
    SCurveSmoothstep,
    AdjustableTension(f64),
}

impl GlideCurveShape {
    pub fn validate(self) -> Res<Self> {
        match self {
            Self::AdjustableTension(t) => {
                check_range("曲线张力", t, -1.0, 1.0).map(Self::AdjustableTension)
            }
            other => Ok(other),
        }
    }

    pub fn shape_progress(self, raw_t: f64) -> f64 {
        let t = clamp_f(raw_t, 0.0, 1.0);
        match self {
            Self::Linear => t,
            Self::Logarithmic => (1.0 + 9.0 * t).ln() / 10.0_f64.ln(),
            Self::Exponential => (10.0_f64.powf(t) - 1.0) / 9.0,
            Self::SCurveSmoothstep => t * t * (3.0 - 2.0 * t),
            Self::AdjustableTension(ten) => {
                let c = ten.clamp(-1.0, 1.0);
                if c.abs() <= SNAP_EPS {
                    t
                } else {
                    t.powf(2.0_f64.powf(-c * 2.5))
                }
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TouchReleasePolicy {
    ImmediateSnap,
    FixedDurationGlide,
    ProportionalDistanceGlide,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrimMergeStrategy {
    AdditiveClamped,
    HeadroomProportional,
    GainRatioScaled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParameterScaleKind {
    Linear,
    DecibelFader,
    LogarithmicFrequency,
    BipolarPan,
    DiscreteStepped { steps: u16 },
}

impl ParameterScaleKind {
    pub fn validate(self) -> Res<Self> {
        match self {
            Self::DiscreteStepped { steps } if steps < 2 => Err(E::InvalidDiscreteSteps(steps)),
            other => Ok(other),
        }
    }

    pub fn quantize(self, normalized: f64) -> f64 {
        let c = clamp_f(normalized, 0.0, 1.0);
        match self {
            Self::DiscreteStepped { steps } => {
                let n = (steps.saturating_sub(1)).max(1) as f64;
                (c * n).round() / n
            }
            _ => c,
        }
    }

    pub fn normalized_to_fader_db(v: f64) -> f64 {
        -96.0 + clamp_f(v, 0.0, 1.0) * 108.0
    }

    pub fn fader_db_to_normalized(db: f64) -> f64 {
        if db.is_finite() {
            clamp_f((db + 96.0) / 108.0, 0.0, 1.0)
        } else {
            0.0
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransportState {
    Stopped,
    Playing,
    Recording,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PunchWindow {
    pub punch_in_tick: u64,
    pub punch_out_tick: u64,
}

impl PunchWindow {
    pub fn new(punch_in_tick: u64, punch_out_tick: u64) -> Res<Self> {
        if punch_in_tick >= punch_out_tick {
            return Err(E::InvalidRange(
                "穿插写入窗口",
                punch_in_tick,
                punch_out_tick,
            ));
        }
        Ok(Self {
            punch_in_tick,
            punch_out_tick,
        })
    }

    pub fn contains_tick(self, tick: u64) -> bool {
        tick >= self.punch_in_tick && tick < self.punch_out_tick
    }

    pub fn has_passed_punch_out(self, tick: u64) -> bool {
        tick >= self.punch_out_tick
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AutomationPoint {
    pub tick: u64,
    pub value: f64,
    pub curve_tension: f64,
}

impl AutomationPoint {
    pub fn new(tick: u64, value: f64, curve_tension: f64) -> Res<Self> {
        Ok(Self {
            tick,
            value: check_range("关键点参数值", value, 0.0, 1.0)?,
            curve_tension: check_range("曲线张力", curve_tension, -1.0, 1.0)?,
        })
    }

    pub fn linear(tick: u64, value: f64) -> Res<Self> {
        Self::new(tick, value, 0.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GlideRampConfig {
    pub duration_ms: f64,
    pub shape: GlideCurveShape,
    pub release_policy: TouchReleasePolicy,
    pub ticks_per_second: f64,
    pub snap_epsilon: f64,
}

impl GlideRampConfig {
    pub fn new(
        duration_ms: f64,
        shape: GlideCurveShape,
        release_policy: TouchReleasePolicy,
        ticks_per_second: f64,
    ) -> Res<Self> {
        Ok(Self {
            duration_ms: check_range("回弹斜坡时长(毫秒)", duration_ms, 0.0, 30_000.0)?,
            shape: shape.validate()?,
            release_policy,
            ticks_per_second: check_range("每秒时间刻度率", ticks_per_second, 1.0, 10_000_000.0)?,
            snap_epsilon: SNAP_EPS,
        })
    }

    pub fn compute_duration_ticks(self, distance: f64) -> u64 {
        let ms = match self.release_policy {
            TouchReleasePolicy::ImmediateSnap => return 0,
            TouchReleasePolicy::FixedDurationGlide => self.duration_ms,
            TouchReleasePolicy::ProportionalDistanceGlide => {
                self.duration_ms * clamp_f(distance.abs(), 0.0, 1.0)
            }
        };
        ((ms / 1000.0) * self.ticks_per_second).round() as u64
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GlideRampState {
    pub start_tick: u64,
    pub end_tick: u64,
    pub start_value: f64,
    pub is_trim_delta: bool,
}

impl GlideRampState {
    fn start(tick: u64, val: f64, dist: f64, is_trim: bool, cfg: GlideRampConfig) -> Self {
        let (lo, hi) = if is_trim { (-1.0, 1.0) } else { (0.0, 1.0) };
        Self {
            start_tick: tick,
            end_tick: tick.saturating_add(cfg.compute_duration_ticks(dist)),
            start_value: clamp_f(val, lo, hi),
            is_trim_delta: is_trim,
        }
    }

    pub fn start_absolute(
        start_tick: u64,
        start_value: f64,
        target_hint: f64,
        cfg: GlideRampConfig,
    ) -> Self {
        Self::start(
            start_tick,
            start_value,
            (start_value - target_hint).abs(),
            false,
            cfg,
        )
    }

    pub fn start_trim_delta(start_tick: u64, start_delta: f64, cfg: GlideRampConfig) -> Self {
        Self::start(start_tick, start_delta, start_delta.abs(), true, cfg)
    }

    pub fn evaluate(self, tick: u64, target: f64, cfg: GlideRampConfig) -> (f64, bool) {
        let (lo, hi) = if self.is_trim_delta {
            (-1.0, 1.0)
        } else {
            (0.0, 1.0)
        };
        let tgt = clamp_f(target, lo, hi);
        if tick >= self.end_tick || self.end_tick <= self.start_tick {
            return (tgt, true);
        }
        let raw_t = if tick <= self.start_tick {
            0.0
        } else {
            clamp_f(
                (tick - self.start_tick) as f64 / (self.end_tick - self.start_tick) as f64,
                0.0,
                1.0,
            )
        };
        let b = clamp_f(
            self.start_value + (tgt - self.start_value) * cfg.shape.shape_progress(raw_t),
            lo,
            hi,
        );
        if (b - tgt).abs() <= cfg.snap_epsilon {
            (tgt, true)
        } else {
            (b, false)
        }
    }
}

pub fn apply_trim_delta(
    base_value: f64,
    delta: f64,
    strategy: TrimMergeStrategy,
    scale: ParameterScaleKind,
) -> (f64, bool) {
    let (base, d) = (clamp_f(base_value, 0.0, 1.0), clamp_f(delta, -1.0, 1.0));
    let raw = match strategy {
        TrimMergeStrategy::AdditiveClamped => base + d,
        TrimMergeStrategy::HeadroomProportional => {
            base + if d >= 0.0 { 1.0 - base } else { base } * d
        }
        TrimMergeStrategy::GainRatioScaled => base * 2.0_f64.powf(d * 2.0),
    };
    (
        scale.quantize(clamp_f(raw, 0.0, 1.0)),
        !(0.0..=1.0).contains(&raw),
    )
}

fn eval_samples(samples: &BTreeMap<u64, f64>, tick: u64) -> f64 {
    if let Some(&v) = samples.get(&tick) {
        return v;
    }
    match (
        samples.range(..=tick).next_back(),
        samples.range(tick..).next(),
    ) {
        (Some((&pt, &pv)), Some((&nt, &nv))) if nt > pt => {
            pv + (nv - pv) * ((tick - pt) as f64 / (nt - pt) as f64)
        }
        _ => 0.0,
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MergeSummary {
    pub start_tick: u64,
    pub end_tick: u64,
    pub points_written: usize,
    pub points_removed: usize,
    pub points_thinned: usize,
    pub clipped_count: usize,
    pub max_abs_delta: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AutomationCurve {
    default_value: f64,
    points: BTreeMap<u64, AutomationPoint>,
}

impl AutomationCurve {
    pub fn new(default_value: f64) -> Res<Self> {
        Ok(Self {
            default_value: check_range("通道默认值", default_value, 0.0, 1.0)?,
            points: BTreeMap::new(),
        })
    }

    pub fn from_points(default_value: f64, points: Vec<AutomationPoint>) -> Res<Self> {
        let mut curve = Self::new(default_value)?;
        for pt in points {
            curve.insert_point(pt)?;
        }
        Ok(curve)
    }

    pub fn len(&self) -> usize {
        self.points.len()
    }

    pub fn insert_point(&mut self, point: AutomationPoint) -> Res<()> {
        let valid = AutomationPoint::new(point.tick, point.value, point.curve_tension)?;
        if !self.points.contains_key(&valid.tick) && self.points.len() >= 65_536 {
            return Err(E::CapacityExceeded(
                "自动化曲线关键点",
                self.points.len() + 1,
                65_536,
            ));
        }
        self.points.insert(valid.tick, valid);
        Ok(())
    }

    pub fn evaluate_at(&self, tick: u64) -> f64 {
        if let Some(exact) = self.points.get(&tick) {
            return exact.value;
        }
        match (
            self.points.range(..=tick).next_back(),
            self.points.range(tick..).next(),
        ) {
            (Some((_, p)), Some((_, n))) if n.tick > p.tick => {
                let r = (tick - p.tick) as f64 / (n.tick - p.tick) as f64;
                let s = GlideCurveShape::AdjustableTension(p.curve_tension).shape_progress(r);
                clamp_f(p.value + (n.value - p.value) * s, 0.0, 1.0)
            }
            (Some((_, p)), _) | (None, Some((_, p))) => p.value,
            (None, None) => self.default_value,
        }
    }

    pub fn thin_redundant_points(&mut self, epsilon: f64, protected: &BTreeSet<u64>) -> Res<usize> {
        let eps = check_range("关键点抽稀容差", epsilon, 0.0, 0.5)?;
        if self.points.len() <= 2 {
            return Ok(0);
        }
        let pts: Vec<AutomationPoint> = self.points.values().copied().collect();
        let (mut kept, mut removed) = (vec![pts[0]], 0usize);
        for i in 1..(pts.len() - 1) {
            let (prev, curr, next) = (kept[kept.len() - 1], pts[i], pts[i + 1]);
            let can_drop = !protected.contains(&curr.tick)
                && prev.curve_tension.abs() <= SNAP_EPS
                && curr.curve_tension.abs() <= SNAP_EPS
                && next.tick > prev.tick;
            if can_drop
                && (curr.value
                    - (prev.value
                        + (next.value - prev.value)
                            * ((curr.tick - prev.tick) as f64 / (next.tick - prev.tick) as f64)))
                    .abs()
                    <= eps
            {
                removed += 1;
            } else {
                kept.push(curr);
            }
        }
        kept.push(pts[pts.len() - 1]);
        if removed > 0 {
            self.points = kept.into_iter().map(|p| (p.tick, p)).collect();
        }
        Ok(removed)
    }

    pub fn merge_staged_segment(
        &mut self,
        is_trim: bool,
        samples: &BTreeMap<u64, f64>,
        strategy: TrimMergeStrategy,
        scale: ParameterScaleKind,
        preserve_anchors: bool,
        thin_eps: f64,
    ) -> Res<MergeSummary> {
        let (Some((&s, _)), Some((&e, _))) = (samples.first_key_value(), samples.last_key_value())
        else {
            return Err(E::InvalidRange("段合并时间区间", 1, 0));
        };
        let (pre, post) = (
            self.evaluate_at(s.saturating_sub(1)),
            self.evaluate_at(e.saturating_add(1)),
        );
        let (mut merged, mut clipped_count, mut max_abs_delta) = (Vec::new(), 0usize, 0.0_f64);
        if is_trim {
            let union: BTreeSet<u64> = [s, e]
                .into_iter()
                .chain(self.points.range(s..=e).map(|(&t, _)| t))
                .chain(samples.keys().copied())
                .collect();
            for t in union {
                let d = clamp_f(eval_samples(samples, t), -1.0, 1.0);
                max_abs_delta = max_abs_delta.max(d.abs());
                let (val, clip) = apply_trim_delta(self.evaluate_at(t), d, strategy, scale);
                clipped_count += usize::from(clip);
                merged.push(AutomationPoint::new(
                    t,
                    val,
                    self.points.get(&t).map_or(0.0, |p| p.curve_tension),
                )?);
            }
        } else {
            for (&t, &v) in samples {
                merged.push(AutomationPoint::linear(t, scale.quantize(v))?);
            }
        }
        let before = self.points.len();
        self.points.retain(|&k, _| k < s || k > e);
        let points_removed = before - self.points.len();
        let mut protected: BTreeSet<u64> = [s, e].into_iter().collect();
        if preserve_anchors {
            for (t, v) in [(s.saturating_sub(1), pre), (e.saturating_add(1), post)] {
                if (t < s || t > e) && !self.points.contains_key(&t) {
                    self.insert_point(AutomationPoint::linear(t, v)?)?;
                    protected.insert(t);
                }
            }
        }
        let points_written = merged.len();
        for pt in merged {
            self.insert_point(pt)?;
        }
        let points_thinned = if thin_eps > 0.0 {
            self.thin_redundant_points(thin_eps, &protected)?
        } else {
            0
        };
        Ok(MergeSummary {
            start_tick: s,
            end_tick: e,
            points_written,
            points_removed,
            points_thinned,
            clipped_count,
            max_abs_delta,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LaneWritePhase {
    BypassedOff,
    ReadingOnly,
    ArmedWaitingTouch,
    WritingAbsolute,
    GlidingReturnToCurve,
    WritingTrimDelta,
    GlidingTrimDeltaToZero,
    PreviewAuditioning,
}

impl LaneWritePhase {
    pub fn is_actively_writing(self) -> bool {
        matches!(
            self,
            Self::WritingAbsolute
                | Self::GlidingReturnToCurve
                | Self::WritingTrimDelta
                | Self::GlidingTrimDeltaToZero
        )
    }

    pub fn is_gliding(self) -> bool {
        matches!(
            self,
            Self::GlidingReturnToCurve | Self::GlidingTrimDeltaToZero
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommitTrigger {
    TransportStop,
    PunchOut,
    LoopWrap,
    TouchGlideCompleted,
    ModeChanged,
    PreviewCommittedToRange,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CommitReceipt {
    pub lane_id: u64,
    pub pass_id: u64,
    pub mode_during_pass: AutomationMode,
    pub trigger: CommitTrigger,
    pub summary: MergeSummary,
    pub downgraded_to: Option<AutomationMode>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PreviewBuffer {
    pub captured_value: f64,
    pub captured_trim_delta: f64,
    pub use_trim_delta: bool,
    pub dirty: bool,
}

impl PreviewBuffer {
    pub fn from_absolute(v: f64, dirty: bool) -> Res<Self> {
        Ok(Self {
            captured_value: check_range("预览参数值", v, 0.0, 1.0)?,
            captured_trim_delta: 0.0,
            use_trim_delta: false,
            dirty,
        })
    }

    pub fn from_trim_delta(d: f64, base: f64) -> Res<Self> {
        let vd = check_range("预览相对偏移", d, -1.0, 1.0)?;
        Ok(Self {
            captured_value: check_range("预览基准值", base, 0.0, 1.0)?,
            captured_trim_delta: vd,
            use_trim_delta: true,
            dirty: vd.abs() > SNAP_EPS,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LaneConfig {
    pub lane_id: u64,
    pub parameter_key: ParameterKey,
    pub scale: ParameterScaleKind,
    pub mode: AutomationMode,
    pub write_downgrade_policy: WriteDowngradePolicy,
    pub trim_merge_strategy: TrimMergeStrategy,
    pub glide_config: GlideRampConfig,
    pub commit_thinning_epsilon: f64,
    pub latch_release_on_punch_out: bool,
    pub preserve_boundary_anchors: bool,
    pub auto_downgrade_write_on_loop_wrap: bool,
}

impl LaneConfig {
    pub fn validate(&self) -> Res<()> {
        let g = self.glide_config;
        self.scale.validate()?;
        g.shape.validate()?;
        check_range("回弹斜坡时长(毫秒)", g.duration_ms, 0.0, 30_000.0)?;
        check_range("每秒时间刻度率", g.ticks_per_second, 1.0, 10_000_000.0)?;
        check_range("提交抽稀容差", self.commit_thinning_epsilon, 0.0, 0.5)?;
        check_range("回弹吸附阈值", g.snap_epsilon, 0.0, 0.25)?;
        Ok(())
    }

    pub fn standard(
        lane_id: u64,
        key: ParameterKey,
        mode: M,
        glide_ms: f64,
        tps: f64,
    ) -> Res<Self> {
        let cfg = Self {
            lane_id,
            parameter_key: key,
            scale: ParameterScaleKind::Linear,
            mode,
            write_downgrade_policy: WriteDowngradePolicy::DowngradeToTouch,
            trim_merge_strategy: TrimMergeStrategy::AdditiveClamped,
            glide_config: GlideRampConfig {
                duration_ms: glide_ms,
                shape: GlideCurveShape::SCurveSmoothstep,
                release_policy: TouchReleasePolicy::FixedDurationGlide,
                ticks_per_second: tps,
                snap_epsilon: SNAP_EPS,
            },
            commit_thinning_epsilon: 1e-4,
            latch_release_on_punch_out: true,
            preserve_boundary_anchors: true,
            auto_downgrade_write_on_loop_wrap: true,
        };
        cfg.validate()?;
        Ok(cfg)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LaneStepOutput {
    pub lane_id: u64,
    pub tick: u64,
    pub mode: AutomationMode,
    pub phase: LaneWritePhase,
    pub underlying_value: f64,
    pub effective_value: f64,
    pub applied_trim_delta: f64,
    pub is_touched: bool,
    pub is_latched: bool,
    pub commit_receipt: Option<CommitReceipt>,
    pub mode_downgraded_to: Option<AutomationMode>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LaneAutomationMachine {
    cfg: LaneConfig,
    curve: AutomationCurve,
    phase: LaneWritePhase,
    manual_val: f64,
    ctrl_val: f64,
    preview: Option<PreviewBuffer>,
    touched: bool,
    latched: bool,
    touch_anchor: Option<f64>,
    trim_delta: f64,
    glide: Option<GlideRampState>,
    pending_trim: bool,
    pending: BTreeMap<u64, f64>,
    write_armed: bool,
    write_touched: bool,
    last_tick: u64,
    running: bool,
    pass_seq: u64,
    downgrades: usize,
}

impl LaneAutomationMachine {
    pub fn new(cfg: LaneConfig, curve: AutomationCurve) -> Res<Self> {
        cfg.validate()?;
        let init = curve.evaluate_at(0);
        let preview = cfg
            .mode
            .is_preview_mode()
            .then(|| PreviewBuffer::from_absolute(init, false))
            .transpose()?;
        Ok(Self {
            phase: Self::idle_phase(cfg.mode),
            cfg,
            curve,
            manual_val: init,
            ctrl_val: init,
            preview,
            touched: false,
            latched: false,
            touch_anchor: None,
            trim_delta: 0.0,
            glide: None,
            pending_trim: false,
            pending: BTreeMap::new(),
            write_armed: false,
            write_touched: false,
            last_tick: 0,
            running: false,
            pass_seq: 0,
            downgrades: 0,
        })
    }

    fn idle_phase(mode: AutomationMode) -> LaneWritePhase {
        match mode {
            M::Off => Ph::BypassedOff,
            M::Read => Ph::ReadingOnly,
            M::Preview => Ph::PreviewAuditioning,
            _ => Ph::ArmedWaitingTouch,
        }
    }

    pub fn curve(&self) -> &AutomationCurve {
        &self.curve
    }

    pub fn mode(&self) -> AutomationMode {
        self.cfg.mode
    }

    pub fn phase(&self) -> LaneWritePhase {
        self.phase
    }

    pub fn is_latched(&self) -> bool {
        self.latched
    }

    pub fn preview_buffer(&self) -> Option<PreviewBuffer> {
        self.preview
    }

    pub fn downgrade_count(&self) -> usize {
        self.downgrades
    }

    fn reset_pass(&mut self) {
        self.latched = false;
        self.glide = None;
        self.trim_delta = 0.0;
        self.touch_anchor = None;
        self.write_touched = false;
        self.phase = Self::idle_phase(self.cfg.mode);
    }

    pub fn set_manual_static_value(&mut self, value: f64) -> Res<()> {
        self.manual_val = self
            .cfg
            .scale
            .quantize(check_range("静态手动值", value, 0.0, 1.0)?);
        Ok(())
    }

    pub fn set_mode(&mut self, new_mode: AutomationMode, tick: u64) -> Res<OptRcpt> {
        if new_mode == self.cfg.mode {
            return Ok(None);
        }
        let (receipt, _) = self.commit_pending(tick, Ct::ModeChanged, false)?;
        self.cfg.mode = new_mode;
        self.reset_pass();
        self.write_armed = self.running && new_mode == M::Write;
        let u = self.curve.evaluate_at(tick);
        self.preview = new_mode
            .is_preview_mode()
            .then(|| PreviewBuffer::from_absolute(u, false))
            .transpose()?;
        Ok(receipt)
    }

    pub fn on_transport_start(&mut self, tick: u64, punch: OptPunch) -> Res<Out> {
        self.running = true;
        self.last_tick = tick;
        self.reset_pass();
        let (u, in_p) = (
            self.curve.evaluate_at(tick),
            punch.is_none_or(|p| p.contains_tick(tick)),
        );
        if self.cfg.mode == M::Write {
            self.write_armed = true;
            if in_p {
                let v = if self.touched {
                    self.ctrl_val
                } else {
                    self.manual_val
                };
                self.record_sample(tick, v, false, true)?;
                self.write_touched = true;
            }
        } else if self.cfg.mode.is_preview_mode() && self.preview.is_none() {
            self.preview = Some(PreviewBuffer::from_absolute(u, false)?);
        } else if self.touched && in_p {
            self.apply_live(tick, self.ctrl_val, u, true)?;
        }
        Ok(self.output(tick, u, None, None))
    }

    fn handle_fader(
        &mut self,
        tick: u64,
        field: &'static str,
        val: f64,
        punch: OptPunch,
        down: bool,
    ) -> Res<Out> {
        let q = self.cfg.scale.quantize(check_range(field, val, 0.0, 1.0)?);
        if down {
            self.touched = true;
            self.touch_anchor = Some(q);
        }
        self.ctrl_val = q;
        self.manual_val = q;
        let u = self.curve.evaluate_at(tick);
        if self.cfg.mode.is_preview_mode() {
            self.preview = Some(PreviewBuffer::from_absolute(q, true)?);
            self.phase = Ph::PreviewAuditioning;
        } else if self.running && punch.is_none_or(|p| p.contains_tick(tick)) {
            self.apply_live(tick, q, u, down)?;
        }
        Ok(self.output(tick, u, None, None))
    }

    pub fn on_touch_down(&mut self, tick: u64, val: f64, punch: OptPunch) -> Res<Out> {
        self.handle_fader(tick, "触摸控制值", val, punch, true)
    }

    pub fn on_control_move(&mut self, tick: u64, val: f64, punch: OptPunch) -> Res<Out> {
        self.handle_fader(tick, "推子移动值", val, punch, false)
    }

    pub fn on_trim_delta_input(&mut self, tick: u64, delta: f64, punch: OptPunch) -> Res<Out> {
        let d = check_range("相对偏移增量", delta, -1.0, 1.0)?;
        let u = self.curve.evaluate_at(tick);
        self.trim_delta = d;
        if self.cfg.mode.is_preview_mode() {
            self.preview = Some(PreviewBuffer::from_trim_delta(d, u)?);
            self.phase = Ph::PreviewAuditioning;
        } else if self.running
            && punch.is_none_or(|p| p.contains_tick(tick))
            && self.cfg.mode.is_trim_mode()
        {
            if self.cfg.mode == M::TrimTouch {
                self.touched = true;
            } else {
                self.latched = true;
            }
            self.record_sample(tick, d, true, true)?;
        }
        Ok(self.output(tick, u, None, None))
    }

    pub fn on_touch_up(&mut self, tick: u64) -> Res<Out> {
        self.touched = false;
        self.touch_anchor = None;
        let (u, mut receipt) = (self.curve.evaluate_at(tick), None);
        let ramp =
            match (self.running, self.cfg.mode, self.phase) {
                (true, M::Touch, Ph::WritingAbsolute) => Some(GlideRampState::start_absolute(
                    tick,
                    self.ctrl_val,
                    u,
                    self.cfg.glide_config,
                )),
                (true, M::TrimTouch, Ph::WritingTrimDelta) => Some(
                    GlideRampState::start_trim_delta(tick, self.trim_delta, self.cfg.glide_config),
                ),
                _ => None,
            };
        if let Some(r) = ramp {
            if r.end_tick <= r.start_tick {
                self.record_sample(
                    tick,
                    if r.is_trim_delta { 0.0 } else { u },
                    r.is_trim_delta,
                    false,
                )?;
                receipt = self.commit_pending(tick, Ct::TouchGlideCompleted, false)?.0;
                self.reset_pass();
            } else {
                self.glide = Some(r);
                self.phase = if r.is_trim_delta {
                    Ph::GlidingTrimDeltaToZero
                } else {
                    Ph::GlidingReturnToCurve
                };
            }
        }
        Ok(self.output(tick, u, receipt, None))
    }

    pub fn on_tick(&mut self, tick: u64, punch: OptPunch) -> Res<Out> {
        self.require_running(tick)?;
        let (u, mut receipt) = (self.curve.evaluate_at(tick), None);
        if let Some(w) = punch {
            if w.has_passed_punch_out(tick) && !self.pending.is_empty() {
                receipt = self
                    .commit_pending(w.punch_out_tick.min(tick), Ct::PunchOut, false)?
                    .0;
                let keep = self.latched && !self.cfg.latch_release_on_punch_out;
                self.reset_pass();
                self.latched = keep;
                return Ok(self.output(tick, u, receipt, None));
            }
            if !w.contains_tick(tick) {
                return Ok(self.output(tick, u, None, None));
            }
        }
        if self.cfg.mode == M::Write && self.write_armed && self.phase == Ph::ArmedWaitingTouch {
            let v = if self.touched {
                self.ctrl_val
            } else {
                self.manual_val
            };
            self.record_sample(tick, v, false, true)?;
            self.write_touched = true;
        }
        match self.phase {
            Ph::WritingAbsolute => self.record_sample(tick, self.ctrl_val, false, false)?,
            Ph::WritingTrimDelta => self.record_sample(tick, self.trim_delta, true, false)?,
            Ph::GlidingReturnToCurve | Ph::GlidingTrimDeltaToZero => {
                receipt = self.step_glide(tick, u)?
            }
            _ => {}
        }
        Ok(self.output(tick, u, receipt, None))
    }

    pub fn on_loop_wrap(&mut self, from_tick: u64, to_tick: u64, punch: OptPunch) -> Res<Out> {
        self.require_running(from_tick)?;
        let (receipt, down) = self.commit_pending(
            from_tick,
            Ct::LoopWrap,
            self.cfg.auto_downgrade_write_on_loop_wrap,
        )?;
        self.reset_pass();
        self.last_tick = to_tick;
        let u = self.curve.evaluate_at(to_tick);
        if punch.is_none_or(|p| p.contains_tick(to_tick))
            && (self.cfg.mode == M::Write || self.touched)
        {
            self.apply_live(to_tick, self.ctrl_val, u, true)?;
        }
        Ok(self.output(to_tick, u, receipt, down))
    }

    pub fn on_transport_stop(&mut self, tick: u64) -> Res<Out> {
        self.require_running(tick)?;
        let (receipt, down) = self.commit_pending(tick, Ct::TransportStop, true)?;
        self.running = false;
        self.write_armed = false;
        self.reset_pass();
        Ok(self.output(tick, self.curve.evaluate_at(tick), receipt, down))
    }

    pub fn commit_preview_to_range(
        &mut self,
        start_tick: u64,
        end_tick: u64,
    ) -> Res<CommitReceipt> {
        if start_tick > end_tick {
            return Err(E::InvalidRange("预览提交区间", start_tick, end_tick));
        }
        let p = self.preview.ok_or(E::PreviewNotActive(self.cfg.lane_id))?;
        let val = if p.use_trim_delta {
            p.captured_trim_delta
        } else {
            p.captured_value
        };
        let seg: BTreeMap<u64, f64> = [(start_tick, val), (end_tick, val)].into_iter().collect();
        let receipt = self.finalize_seg(
            p.use_trim_delta,
            &seg,
            M::Preview,
            Ct::PreviewCommittedToRange,
            None,
        )?;
        if let Some(b) = &mut self.preview {
            b.dirty = false;
        }
        Ok(receipt)
    }

    pub fn discard_preview(&mut self, tick: u64) -> Res<()> {
        if self.preview.is_none() {
            return Err(E::PreviewNotActive(self.cfg.lane_id));
        }
        self.preview = Some(PreviewBuffer::from_absolute(
            self.curve.evaluate_at(tick),
            false,
        )?);
        Ok(())
    }

    fn apply_live(&mut self, tick: u64, q: f64, u: f64, down: bool) -> Res<()> {
        match self.cfg.mode {
            M::Touch if down || self.touched => self.record_sample(tick, q, false, true),
            M::Latch => {
                self.latched = true;
                self.record_sample(tick, q, false, true)
            }
            M::Write => {
                self.write_touched = true;
                self.record_sample(tick, q, false, true)
            }
            M::TrimTouch if down => self.record_sample(tick, 0.0, true, true),
            M::TrimTouch if self.touched => self.record_sample(
                tick,
                clamp_f(q - self.touch_anchor.map_or(q, |a| a), -1.0, 1.0),
                true,
                true,
            ),
            M::TrimLatch => {
                self.latched = true;
                let d = if down {
                    self.trim_delta
                } else {
                    clamp_f(q - self.touch_anchor.map_or(u, |a| a), -1.0, 1.0)
                };
                self.record_sample(tick, d, true, true)
            }
            _ => Ok(()),
        }
    }

    fn step_glide(&mut self, tick: u64, u: f64) -> Res<OptRcpt> {
        let Some(ramp) = self.glide else {
            return Ok(None);
        };
        let (val, done) = ramp.evaluate(
            tick,
            if ramp.is_trim_delta { 0.0 } else { u },
            self.cfg.glide_config,
        );
        self.record_sample(tick, val, ramp.is_trim_delta, false)?;
        if !done {
            return Ok(None);
        }
        let r = self.commit_pending(tick, Ct::TouchGlideCompleted, false)?.0;
        self.reset_pass();
        Ok(r)
    }

    fn record_sample(&mut self, tick: u64, v: f64, is_trim: bool, set_writing: bool) -> Res<()> {
        let norm = if is_trim {
            clamp_f(v, -1.0, 1.0)
        } else {
            self.cfg.scale.quantize(v)
        };
        if set_writing {
            self.glide = None;
            self.phase = if is_trim {
                Ph::WritingTrimDelta
            } else {
                Ph::WritingAbsolute
            };
        }
        if is_trim {
            self.trim_delta = norm;
        } else {
            self.ctrl_val = norm;
        }
        if self.pending.is_empty() || self.pending_trim != is_trim {
            self.pending.clear();
            self.pending_trim = is_trim;
        } else if let Some((&first, _)) = self.pending.first_key_value()
            && tick < first
        {
            return Err(E::NonMonotonicTime(first, tick));
        }
        self.pending.insert(tick, norm);
        Ok(())
    }

    fn require_running(&mut self, tick: u64) -> Res<()> {
        if !self.running {
            return Err(E::TransportStateInvalid("传输引擎当前未运行"));
        }
        if tick < self.last_tick {
            return Err(E::NonMonotonicTime(self.last_tick, tick));
        }
        self.last_tick = tick;
        Ok(())
    }

    fn finalize_seg(
        &mut self,
        is_trim: bool,
        seg: &BTreeMap<u64, f64>,
        mode: M,
        trigger: Ct,
        downgraded_to: Option<M>,
    ) -> Res<CommitReceipt> {
        let summary = self.curve.merge_staged_segment(
            is_trim,
            seg,
            self.cfg.trim_merge_strategy,
            self.cfg.scale,
            self.cfg.preserve_boundary_anchors,
            self.cfg.commit_thinning_epsilon,
        )?;
        self.pass_seq += 1;
        Ok(CommitReceipt {
            lane_id: self.cfg.lane_id,
            pass_id: self.pass_seq,
            mode_during_pass: mode,
            trigger,
            summary,
            downgraded_to,
        })
    }

    fn commit_pending(
        &mut self,
        tick: u64,
        trigger: Ct,
        allow_down: bool,
    ) -> Res<(OptRcpt, Option<M>)> {
        let t = self.cfg.write_downgrade_policy.target_mode();
        let down = (allow_down && self.cfg.mode == M::Write && self.write_touched && t != M::Write)
            .then_some(t);
        let receipt = if self.pending.is_empty() {
            None
        } else {
            let mut seg = std::mem::take(&mut self.pending);
            let is_trim = self.pending_trim;
            if seg.last_key_value().is_some_and(|(&end, _)| tick > end) {
                let fb = if is_trim {
                    self.trim_delta
                } else {
                    self.ctrl_val
                };
                seg.insert(tick, seg.values().next_back().copied().map_or(fb, |v| v));
            }
            Some(self.finalize_seg(is_trim, &seg, self.cfg.mode, trigger, down)?)
        };
        if let Some(m) = down {
            self.cfg.mode = m;
            self.downgrades += 1;
            self.write_armed = false;
        }
        Ok((receipt, down))
    }

    fn output(
        &self,
        tick: u64,
        u: f64,
        commit_receipt: OptRcpt,
        mode_downgraded_to: Option<M>,
    ) -> Out {
        let trim = |d| {
            (
                apply_trim_delta(u, d, self.cfg.trim_merge_strategy, self.cfg.scale).0,
                d,
            )
        };
        let (eff, delta) = match self.phase {
            Ph::BypassedOff => (self.manual_val, 0.0),
            Ph::ReadingOnly | Ph::ArmedWaitingTouch => (self.cfg.scale.quantize(u), 0.0),
            Ph::WritingAbsolute | Ph::GlidingReturnToCurve => {
                (self.cfg.scale.quantize(self.ctrl_val), 0.0)
            }
            Ph::WritingTrimDelta | Ph::GlidingTrimDeltaToZero => trim(self.trim_delta),
            Ph::PreviewAuditioning => match self.preview {
                Some(b) if b.use_trim_delta => trim(b.captured_trim_delta),
                Some(b) => (self.cfg.scale.quantize(b.captured_value), 0.0),
                None => (self.cfg.scale.quantize(u), 0.0),
            },
        };
        Out {
            lane_id: self.cfg.lane_id,
            tick,
            mode: self.cfg.mode,
            phase: self.phase,
            underlying_value: u,
            effective_value: eff,
            applied_trim_delta: delta,
            is_touched: self.touched,
            is_latched: self.latched,
            commit_receipt,
            mode_downgraded_to,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionDiagnostics {
    pub sample_rate_hz: u32,
    pub transport_state: TransportState,
    pub current_tick: u64,
    pub total_lanes: usize,
    pub mode_histogram: BTreeMap<AutomationMode, usize>,
    pub writing_lanes: usize,
    pub gliding_lanes: usize,
    pub latched_lanes: usize,
    pub preview_dirty_lanes: usize,
    pub total_commits: usize,
    pub total_write_downgrades: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AutomationSessionCoordinator {
    sr_hz: u32,
    transport: TransportState,
    tick: u64,
    punch: OptPunch,
    lanes: BTreeMap<u64, LaneAutomationMachine>,
    history: Vec<CommitReceipt>,
}

impl AutomationSessionCoordinator {
    pub fn new(sample_rate_hz: u32) -> Res<Self> {
        if !(MIN_SR_HZ..=MAX_SR_HZ).contains(&sample_rate_hz) {
            return Err(E::InvalidSampleRate(sample_rate_hz));
        }
        Ok(Self {
            sr_hz: sample_rate_hz,
            transport: TransportState::Stopped,
            tick: 0,
            punch: None,
            lanes: BTreeMap::new(),
            history: Vec::new(),
        })
    }

    pub fn commit_history(&self) -> &[CommitReceipt] {
        &self.history
    }

    pub fn register_lane(&mut self, cfg: LaneConfig, curve: AutomationCurve) -> Res<()> {
        if self.lanes.len() >= 512 {
            return Err(E::CapacityExceeded(
                "会话自动化通道",
                self.lanes.len() + 1,
                512,
            ));
        }
        if self.lanes.contains_key(&cfg.lane_id) {
            return Err(E::DuplicateLaneId(cfg.lane_id));
        }
        if self
            .lanes
            .values()
            .any(|m| m.cfg.parameter_key == cfg.parameter_key)
        {
            return Err(E::DuplicateParameterKey(cfg.parameter_key));
        }
        self.lanes
            .insert(cfg.lane_id, LaneAutomationMachine::new(cfg, curve)?);
        Ok(())
    }

    pub fn start_transport(&mut self, start_tick: u64, recording: bool) -> Res<StepMap> {
        if self.transport != TransportState::Stopped {
            return Err(E::TransportStateInvalid("传输引擎已在运行中"));
        }
        self.transport = if recording {
            TransportState::Recording
        } else {
            TransportState::Playing
        };
        self.tick = start_tick;
        let p = self.punch;
        self.broadcast(|m| m.on_transport_start(start_tick, p))
    }

    pub fn touch_down(&mut self, id: u64, tick: u64, val: f64) -> Res<Out> {
        let (m, p) = self.lane_at(id, tick)?;
        m.on_touch_down(tick, val, p)
    }

    pub fn move_control(&mut self, id: u64, tick: u64, val: f64) -> Res<Out> {
        let (m, p) = self.lane_at(id, tick)?;
        m.on_control_move(tick, val, p)
    }

    pub fn touch_up(&mut self, id: u64, tick: u64) -> Res<Out> {
        let (m, _) = self.lane_at(id, tick)?;
        let out = m.on_touch_up(tick)?;
        if let Some(r) = out.commit_receipt {
            self.push_receipt(r);
        }
        Ok(out)
    }

    pub fn advance_to(&mut self, tick: u64) -> Res<StepMap> {
        self.advance_clock(tick, true)?;
        let p = self.punch;
        self.broadcast(|m| m.on_tick(tick, p))
    }

    pub fn stop_transport(&mut self, stop_tick: u64) -> Res<StepMap> {
        self.advance_clock(stop_tick, true)?;
        self.transport = TransportState::Stopped;
        self.broadcast(|m| m.on_transport_stop(stop_tick))
    }

    pub fn commit_all_dirty_previews(&mut self, start: u64, end: u64) -> Res<Vec<CommitReceipt>> {
        if start > end {
            return Err(E::InvalidRange("批量预览提交区间", start, end));
        }
        let mut receipts = Vec::new();
        for m in self
            .lanes
            .values_mut()
            .filter(|m| m.preview_buffer().is_some_and(|b| b.dirty))
        {
            receipts.push(m.commit_preview_to_range(start, end)?);
        }
        for &r in &receipts {
            self.push_receipt(r);
        }
        Ok(receipts)
    }

    pub fn discard_all_previews(&mut self) -> Res<usize> {
        let (t, mut n) = (self.tick, 0usize);
        for m in self
            .lanes
            .values_mut()
            .filter(|m| m.preview_buffer().is_some())
        {
            m.discard_preview(t)?;
            n += 1;
        }
        Ok(n)
    }

    pub fn diagnostics(&self) -> SessionDiagnostics {
        let mut hist = BTreeMap::new();
        let (mut w, mut g, mut l, mut pd, mut dg) = (0, 0, 0, 0, 0);
        for m in self.lanes.values() {
            *hist.entry(m.mode()).or_insert(0) += 1;
            w += usize::from(m.phase().is_actively_writing());
            g += usize::from(m.phase().is_gliding());
            l += usize::from(m.is_latched());
            pd += usize::from(m.preview_buffer().is_some_and(|b| b.dirty));
            dg += m.downgrade_count();
        }
        SessionDiagnostics {
            sample_rate_hz: self.sr_hz,
            transport_state: self.transport,
            current_tick: self.tick,
            total_lanes: self.lanes.len(),
            mode_histogram: hist,
            writing_lanes: w,
            gliding_lanes: g,
            latched_lanes: l,
            preview_dirty_lanes: pd,
            total_commits: self.history.len(),
            total_write_downgrades: dg,
        }
    }

    fn lane_at(&mut self, id: u64, tick: u64) -> Res<(&mut LaneAutomationMachine, OptPunch)> {
        self.advance_clock(tick, false)?;
        let p = self.punch;
        Ok((self.lanes.get_mut(&id).ok_or(E::LaneNotFound(id))?, p))
    }

    fn advance_clock(&mut self, tick: u64, require_running: bool) -> Res<()> {
        if require_running && self.transport == TransportState::Stopped {
            return Err(E::TransportStateInvalid("传输引擎当前未运行"));
        }
        if self.transport != TransportState::Stopped && tick < self.tick {
            return Err(E::NonMonotonicTime(self.tick, tick));
        }
        self.tick = tick;
        Ok(())
    }

    fn broadcast<F: FnMut(&mut LaneAutomationMachine) -> Res<Out>>(
        &mut self,
        mut f: F,
    ) -> Res<StepMap> {
        let (mut out, mut receipts) = (BTreeMap::new(), Vec::new());
        for (&id, m) in &mut self.lanes {
            let o = f(m)?;
            if let Some(r) = o.commit_receipt {
                receipts.push(r);
            }
            out.insert(id, o);
        }
        for r in receipts {
            self.push_receipt(r);
        }
        Ok(out)
    }

    fn push_receipt(&mut self, r: CommitReceipt) {
        if self.history.len() >= 4_096 {
            self.history.remove(0);
        }
        self.history.push(r);
    }
}

#[cfg(test)]
mod tests;
