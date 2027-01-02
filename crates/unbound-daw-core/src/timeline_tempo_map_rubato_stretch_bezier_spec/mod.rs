use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TempoMapError {
    InvalidPpq(u32),
    InvalidBpmBounds {
        min_bpm_milli: u64,
        max_bpm_milli: u64,
    },
    BpmOutOfRange {
        bpm: String,
        min_bpm: String,
        max_bpm: String,
    },
    NonFiniteValue {
        field: &'static str,
    },
    InvalidBezierControlPoint {
        field: &'static str,
        value: String,
    },
    DuplicateTick(u64),
    EmptyTempoMap,
    MissingInitialNode,
    NonMonotonicSeconds {
        prev: String,
        next: String,
    },
    NonMonotonicTicks {
        prev: u64,
        next: u64,
    },
    NegativeInput {
        field: &'static str,
    },
    InvalidRange {
        start: String,
        end: String,
    },
    InvalidIntegrationSteps(usize),
    InvalidTolerance(String),
    InvalidMaxIterations(usize),
    InversionNotConverged {
        target_seconds: String,
    },
    RubatoEnvelopeEmpty,
    RubatoAnchorInvalid {
        reason: String,
    },
    RubatoFactorOutOfRange {
        factor: String,
    },
    RubatoConservationFailed {
        target_seconds: String,
        actual_seconds: String,
    },
    InvalidSampleCount(usize),
}

impl fmt::Display for TempoMapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPpq(ppq) => {
                write!(f, "PPQ 分辨率无效：{ppq}，允许范围为 24 至 96000")
            }
            Self::InvalidBpmBounds {
                min_bpm_milli,
                max_bpm_milli,
            } => {
                write!(
                    f,
                    "BPM 边界配置无效：下限 {min_bpm_milli} 毫拍/分，上限 {max_bpm_milli} 毫拍/分"
                )
            }
            Self::BpmOutOfRange {
                bpm,
                min_bpm,
                max_bpm,
            } => {
                write!(f, "速度值 {bpm} BPM 超出允许范围 [{min_bpm}, {max_bpm}]")
            }
            Self::NonFiniteValue { field } => {
                write!(f, "参数「{field}」不是有限数值")
            }
            Self::InvalidBezierControlPoint { field, value } => {
                write!(
                    f,
                    "贝塞尔控制点「{field}」数值无效：{value}，必须位于 [0.0, 1.0]"
                )
            }
            Self::DuplicateTick(tick) => {
                write!(f, "速度映射表中存在重复的节拍位置：tick={tick}")
            }
            Self::EmptyTempoMap => write!(f, "速度映射表为空，至少需要一个起始速度节点"),
            Self::MissingInitialNode => write!(f, "速度映射表缺少 tick=0 的起始速度节点"),
            Self::NonMonotonicSeconds { prev, next } => {
                write!(
                    f,
                    "绝对秒时间轴未保持严格单调递增：前一节点 {prev}s，当前节点 {next}s"
                )
            }
            Self::NonMonotonicTicks { prev, next } => {
                write!(
                    f,
                    "节拍时间轴未保持严格单调递增：前一节点 {prev}，当前节点 {next}"
                )
            }
            Self::NegativeInput { field } => {
                write!(f, "参数「{field}」不能为负数")
            }
            Self::InvalidRange { start, end } => {
                write!(f, "区间范围无效：起点 {start} 必须小于终点 {end}")
            }
            Self::InvalidIntegrationSteps(steps) => {
                write!(
                    f,
                    "辛普森数值积分分段数无效：{steps}，必须为大于等于 2 的偶数"
                )
            }
            Self::InvalidTolerance(tol) => {
                write!(f, "收敛容差无效：{tol}，必须为有限正数")
            }
            Self::InvalidMaxIterations(iters) => {
                write!(f, "最大迭代次数无效：{iters}，必须至少为 8")
            }
            Self::InversionNotConverged { target_seconds } => {
                write!(
                    f,
                    "绝对秒 {target_seconds}s 的二分反演在最大迭代次数内未收敛"
                )
            }
            Self::RubatoEnvelopeEmpty => {
                write!(f, "Rubato 弹性速度包络至少需要两个锚点")
            }
            Self::RubatoAnchorInvalid { reason } => {
                write!(f, "Rubato 弹性速度包络锚点无效：{reason}")
            }
            Self::RubatoFactorOutOfRange { factor } => {
                write!(f, "Rubato 补偿缩放系数 {factor} 超出允许范围")
            }
            Self::RubatoConservationFailed {
                target_seconds,
                actual_seconds,
            } => {
                write!(
                    f,
                    "Rubato 总时长守恒补偿未收敛：目标 {target_seconds}s，实际 {actual_seconds}s"
                )
            }
            Self::InvalidSampleCount(count) => {
                write!(f, "采样节点数量无效：{count}，必须至少为 2")
            }
        }
    }
}

impl std::error::Error for TempoMapError {}

#[derive(Debug, Clone, PartialEq)]
pub struct TempoMapConfig {
    pub ppq: u32,
    pub min_bpm: f64,
    pub max_bpm: f64,
    pub simpson_subdivisions: usize,
    pub inversion_tolerance_sec: f64,
    pub inversion_max_iterations: usize,
    pub rubato_min_scale: f64,
    pub rubato_max_scale: f64,
    pub rubato_tolerance_sec: f64,
    pub rubato_max_iterations: usize,
}

impl Default for TempoMapConfig {
    fn default() -> Self {
        Self {
            ppq: 960,
            min_bpm: 1.0,
            max_bpm: 1000.0,
            simpson_subdivisions: 64,
            inversion_tolerance_sec: 1e-9,
            inversion_max_iterations: 128,
            rubato_min_scale: 0.25,
            rubato_max_scale: 4.0,
            rubato_tolerance_sec: 1e-9,
            rubato_max_iterations: 96,
        }
    }
}

impl TempoMapConfig {
    pub fn validate(&self) -> Result<(), TempoMapError> {
        if !(24..=96_000).contains(&self.ppq) {
            return Err(TempoMapError::InvalidPpq(self.ppq));
        }
        if !self.min_bpm.is_finite() {
            return Err(TempoMapError::NonFiniteValue { field: "min_bpm" });
        }
        if !self.max_bpm.is_finite() {
            return Err(TempoMapError::NonFiniteValue { field: "max_bpm" });
        }
        if self.min_bpm <= 0.0 || self.max_bpm < self.min_bpm {
            let min_bpm_milli = if self.min_bpm > 0.0 {
                (self.min_bpm * 1000.0).round() as u64
            } else {
                0
            };
            let max_bpm_milli = if self.max_bpm > 0.0 {
                (self.max_bpm * 1000.0).round() as u64
            } else {
                0
            };
            return Err(TempoMapError::InvalidBpmBounds {
                min_bpm_milli,
                max_bpm_milli,
            });
        }
        if self.simpson_subdivisions < 2 || !self.simpson_subdivisions.is_multiple_of(2) {
            return Err(TempoMapError::InvalidIntegrationSteps(
                self.simpson_subdivisions,
            ));
        }
        if !self.inversion_tolerance_sec.is_finite() || self.inversion_tolerance_sec <= 0.0 {
            return Err(TempoMapError::InvalidTolerance(format!(
                "{:.3e}",
                self.inversion_tolerance_sec
            )));
        }
        if self.inversion_max_iterations < 8 {
            return Err(TempoMapError::InvalidMaxIterations(
                self.inversion_max_iterations,
            ));
        }
        if !self.rubato_min_scale.is_finite()
            || !self.rubato_max_scale.is_finite()
            || self.rubato_min_scale <= 0.0
            || self.rubato_max_scale < self.rubato_min_scale
        {
            return Err(TempoMapError::RubatoFactorOutOfRange {
                factor: format!(
                    "[{:.4}, {:.4}]",
                    self.rubato_min_scale, self.rubato_max_scale
                ),
            });
        }
        if !self.rubato_tolerance_sec.is_finite() || self.rubato_tolerance_sec <= 0.0 {
            return Err(TempoMapError::InvalidTolerance(format!(
                "{:.3e}",
                self.rubato_tolerance_sec
            )));
        }
        if self.rubato_max_iterations < 8 {
            return Err(TempoMapError::InvalidMaxIterations(
                self.rubato_max_iterations,
            ));
        }
        Ok(())
    }

    pub fn validate_bpm(&self, bpm: f64) -> Result<f64, TempoMapError> {
        if !bpm.is_finite() {
            return Err(TempoMapError::NonFiniteValue { field: "bpm" });
        }
        if bpm < self.min_bpm || bpm > self.max_bpm {
            return Err(TempoMapError::BpmOutOfRange {
                bpm: format!("{bpm:.6}"),
                min_bpm: format!("{:.6}", self.min_bpm),
                max_bpm: format!("{:.6}", self.max_bpm),
            });
        }
        Ok(bpm)
    }

    pub fn clamp_bpm(&self, bpm: f64) -> (f64, bool) {
        if !bpm.is_finite() || bpm <= 0.0 {
            return (self.min_bpm, true);
        }
        if bpm < self.min_bpm {
            return (self.min_bpm, true);
        }
        if bpm > self.max_bpm {
            return (self.max_bpm, true);
        }
        (bpm, false)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CubicBezierHandle {
    pub p1_x: f64,
    pub p1_y: f64,
    pub p2_x: f64,
    pub p2_y: f64,
}

impl CubicBezierHandle {
    pub fn ease_in_out() -> Self {
        Self {
            p1_x: 0.42,
            p1_y: 0.0,
            p2_x: 0.58,
            p2_y: 1.0,
        }
    }

    pub fn ease_in() -> Self {
        Self {
            p1_x: 0.42,
            p1_y: 0.0,
            p2_x: 1.0,
            p2_y: 1.0,
        }
    }

    pub fn ease_out() -> Self {
        Self {
            p1_x: 0.0,
            p1_y: 0.0,
            p2_x: 0.58,
            p2_y: 1.0,
        }
    }

    pub fn new(p1_x: f64, p1_y: f64, p2_x: f64, p2_y: f64) -> Result<Self, TempoMapError> {
        let handle = Self {
            p1_x,
            p1_y,
            p2_x,
            p2_y,
        };
        handle.validate()?;
        Ok(handle)
    }

    pub fn validate(&self) -> Result<(), TempoMapError> {
        let checks = [
            ("p1_x", self.p1_x),
            ("p1_y", self.p1_y),
            ("p2_x", self.p2_x),
            ("p2_y", self.p2_y),
        ];
        for (field, value) in checks {
            if !value.is_finite() {
                return Err(TempoMapError::NonFiniteValue { field });
            }
            if !(0.0..=1.0).contains(&value) {
                return Err(TempoMapError::InvalidBezierControlPoint {
                    field,
                    value: format!("{value:.6}"),
                });
            }
        }
        Ok(())
    }

    pub fn sample_x(&self, u: f64) -> f64 {
        let uc = u.clamp(0.0, 1.0);
        let inv = 1.0 - uc;
        3.0 * inv * inv * uc * self.p1_x + 3.0 * inv * uc * uc * self.p2_x + uc * uc * uc
    }

    pub fn sample_dx(&self, u: f64) -> f64 {
        let uc = u.clamp(0.0, 1.0);
        let inv = 1.0 - uc;
        3.0 * inv * inv * self.p1_x
            + 6.0 * inv * uc * (self.p2_x - self.p1_x)
            + 3.0 * uc * uc * (1.0 - self.p2_x)
    }

    pub fn sample_y(&self, u: f64) -> f64 {
        let uc = u.clamp(0.0, 1.0);
        let inv = 1.0 - uc;
        3.0 * inv * inv * uc * self.p1_y + 3.0 * inv * uc * uc * self.p2_y + uc * uc * uc
    }

    pub fn eval_for_x(&self, x: f64) -> f64 {
        let target = x.clamp(0.0, 1.0);
        if target <= 0.0 {
            return 0.0;
        }
        if target >= 1.0 {
            return 1.0;
        }
        let mut lo = 0.0_f64;
        let mut hi = 1.0_f64;
        let mut u = target;
        for _ in 0..24 {
            let cur = self.sample_x(u);
            let err = cur - target;
            if err.abs() <= 1e-12 {
                return self.sample_y(u).clamp(0.0, 1.0);
            }
            if err < 0.0 {
                lo = u;
            } else {
                hi = u;
            }
            let dx = self.sample_dx(u);
            if dx > 1e-9 {
                let next = u - err / dx;
                if next > lo && next < hi {
                    u = next;
                } else {
                    u = 0.5 * (lo + hi);
                }
            } else {
                u = 0.5 * (lo + hi);
            }
        }
        for _ in 0..64 {
            let mid = 0.5 * (lo + hi);
            let cur = self.sample_x(mid);
            if (cur - target).abs() <= 1e-13 {
                return self.sample_y(mid).clamp(0.0, 1.0);
            }
            if cur < target {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        self.sample_y(0.5 * (lo + hi)).clamp(0.0, 1.0)
    }

    pub fn is_x_monotonic(&self, samples: usize) -> bool {
        let count = samples.max(8);
        let mut prev = 0.0_f64;
        for i in 1..=count {
            let u = (i as f64) / (count as f64);
            let cur = self.sample_x(u);
            if cur + 1e-12 < prev {
                return false;
            }
            prev = cur;
        }
        true
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TempoCurveKind {
    Step,
    Linear,
    CubicBezier(CubicBezierHandle),
}

impl TempoCurveKind {
    pub fn validate(&self) -> Result<(), TempoMapError> {
        match self {
            Self::Step | Self::Linear => Ok(()),
            Self::CubicBezier(handle) => handle.validate(),
        }
    }

    pub fn eval_factor(&self, progress: f64) -> f64 {
        let t = progress.clamp(0.0, 1.0);
        match self {
            Self::Step => {
                if t >= 1.0 {
                    1.0
                } else {
                    0.0
                }
            }
            Self::Linear => t,
            Self::CubicBezier(handle) => handle.eval_for_x(t),
        }
    }

    pub fn eval_bpm(&self, start_bpm: f64, end_bpm: f64, progress: f64) -> f64 {
        let factor = match self {
            Self::Step => return start_bpm,
            Self::Linear => progress.clamp(0.0, 1.0),
            Self::CubicBezier(handle) => handle.eval_for_x(progress),
        };
        start_bpm + (end_bpm - start_bpm) * factor
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TempoNode {
    pub tick: u64,
    pub bpm: f64,
    pub curve_to_next: TempoCurveKind,
}

impl TempoNode {
    pub fn new(tick: u64, bpm: f64, curve_to_next: TempoCurveKind) -> Self {
        Self {
            tick,
            bpm,
            curve_to_next,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TempoSegment {
    pub start_tick: u64,
    pub end_tick: Option<u64>,
    pub start_bpm: f64,
    pub end_bpm: f64,
    pub start_seconds: f64,
    pub end_seconds: Option<f64>,
    pub curve: TempoCurveKind,
}

impl TempoSegment {
    pub fn duration_ticks(&self) -> Option<u64> {
        self.end_tick.map(|end| end.saturating_sub(self.start_tick))
    }

    pub fn duration_seconds(&self) -> Option<f64> {
        self.end_seconds.map(|end| end - self.start_seconds)
    }

    pub fn bpm_at_tick_f64(&self, tick: f64, config: &TempoMapConfig) -> f64 {
        let raw = match self.end_tick {
            None => self.start_bpm,
            Some(end_tick) => {
                let span = (end_tick.saturating_sub(self.start_tick)) as f64;
                if span <= 0.0 {
                    self.start_bpm
                } else {
                    let progress = ((tick - (self.start_tick as f64)) / span).clamp(0.0, 1.0);
                    self.curve.eval_bpm(self.start_bpm, self.end_bpm, progress)
                }
            }
        };
        let (clamped, _) = config.clamp_bpm(raw);
        clamped
    }

    fn integrate_offset_seconds(&self, offset_ticks: f64, config: &TempoMapConfig) -> f64 {
        let clamped_offset = offset_ticks.max(0.0);
        if clamped_offset <= 0.0 {
            return 0.0;
        }
        let ppq_f = config.ppq as f64;
        match (self.end_tick, self.curve) {
            (None, _) | (_, TempoCurveKind::Step) => {
                clamped_offset * 60.0 / (self.start_bpm * ppq_f)
            }
            (Some(end_tick), curve) => {
                let span = end_tick.saturating_sub(self.start_tick) as f64;
                if span <= 0.0 {
                    return 0.0;
                }
                let upper = clamped_offset.min(span);
                let steps = config.simpson_subdivisions;
                let h = upper / (steps as f64);
                let mut sum = 0.0_f64;
                for i in 0..=steps {
                    let dt = if i == steps { upper } else { h * (i as f64) };
                    let progress = (dt / span).clamp(0.0, 1.0);
                    let raw_bpm = curve.eval_bpm(self.start_bpm, self.end_bpm, progress);
                    let (bpm, _) = config.clamp_bpm(raw_bpm);
                    let integrand = 60.0 / (bpm * ppq_f);
                    let weight = if i == 0 || i == steps {
                        1.0
                    } else if i % 2 == 1 {
                        4.0
                    } else {
                        2.0
                    };
                    sum += weight * integrand;
                }
                sum * h / 3.0
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MonotonicityReport {
    pub segment_count: usize,
    pub ticks_strictly_increasing: bool,
    pub seconds_strictly_increasing: bool,
    pub min_effective_bpm: f64,
    pub max_effective_bpm: f64,
    pub total_finite_duration_sec: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RubatoAnchor {
    pub norm_pos: f64,
    pub ratio: f64,
    pub curve_to_next: TempoCurveKind,
}

impl RubatoAnchor {
    pub fn new(
        norm_pos: f64,
        ratio: f64,
        curve_to_next: TempoCurveKind,
    ) -> Result<Self, TempoMapError> {
        if !norm_pos.is_finite() || !(0.0..=1.0).contains(&norm_pos) {
            return Err(TempoMapError::RubatoAnchorInvalid {
                reason: format!("归一化位置 {norm_pos} 超出 [0.0, 1.0]"),
            });
        }
        if !ratio.is_finite() || ratio <= 0.0 {
            return Err(TempoMapError::RubatoAnchorInvalid {
                reason: format!("弹性速度倍率 {ratio} 必须为有限正数"),
            });
        }
        curve_to_next.validate()?;
        Ok(Self {
            norm_pos,
            ratio,
            curve_to_next,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RubatoEnvelope {
    pub start_tick: u64,
    pub end_tick: u64,
    pub anchors: Vec<RubatoAnchor>,
}

impl RubatoEnvelope {
    pub fn new(
        start_tick: u64,
        end_tick: u64,
        anchors: Vec<RubatoAnchor>,
    ) -> Result<Self, TempoMapError> {
        if end_tick <= start_tick {
            return Err(TempoMapError::InvalidRange {
                start: start_tick.to_string(),
                end: end_tick.to_string(),
            });
        }
        if anchors.len() < 2 {
            return Err(TempoMapError::RubatoEnvelopeEmpty);
        }
        if let Some(first) = anchors.first()
            && first.norm_pos.abs() > 1e-12
        {
            return Err(TempoMapError::RubatoAnchorInvalid {
                reason: "首个锚点的归一化位置必须为 0.0".to_string(),
            });
        }
        if let Some(last) = anchors.last()
            && (last.norm_pos - 1.0).abs() > 1e-12
        {
            return Err(TempoMapError::RubatoAnchorInvalid {
                reason: "末尾锚点的归一化位置必须为 1.0".to_string(),
            });
        }
        let mut prev_pos = -1.0_f64;
        for anchor in &anchors {
            if !anchor.norm_pos.is_finite() || !(0.0..=1.0).contains(&anchor.norm_pos) {
                return Err(TempoMapError::RubatoAnchorInvalid {
                    reason: format!("归一化位置 {} 超出 [0.0, 1.0]", anchor.norm_pos),
                });
            }
            if anchor.norm_pos <= prev_pos {
                return Err(TempoMapError::RubatoAnchorInvalid {
                    reason: "锚点归一化位置必须严格递增".to_string(),
                });
            }
            if !anchor.ratio.is_finite() || anchor.ratio <= 0.0 {
                return Err(TempoMapError::RubatoAnchorInvalid {
                    reason: format!("弹性速度倍率 {} 必须为有限正数", anchor.ratio),
                });
            }
            anchor.curve_to_next.validate()?;
            prev_pos = anchor.norm_pos;
        }
        Ok(Self {
            start_tick,
            end_tick,
            anchors,
        })
    }

    pub fn eval_ratio(&self, norm_pos: f64) -> f64 {
        let pos = norm_pos.clamp(0.0, 1.0);
        if self.anchors.len() < 2 {
            return 1.0;
        }
        let mut idx = 0usize;
        while idx + 2 < self.anchors.len() && self.anchors[idx + 1].norm_pos <= pos {
            idx += 1;
        }
        let a = &self.anchors[idx];
        let b = &self.anchors[idx + 1];
        let span = b.norm_pos - a.norm_pos;
        if span <= 0.0 {
            return a.ratio;
        }
        let local_t = ((pos - a.norm_pos) / span).clamp(0.0, 1.0);
        match a.curve_to_next {
            TempoCurveKind::Step => {
                if local_t >= 1.0 {
                    b.ratio
                } else {
                    a.ratio
                }
            }
            TempoCurveKind::Linear => a.ratio + (b.ratio - a.ratio) * local_t,
            TempoCurveKind::CubicBezier(handle) => {
                let factor = handle.eval_for_x(local_t);
                a.ratio + (b.ratio - a.ratio) * factor
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RubatoCompensationReport {
    pub compensation_factor: f64,
    pub reference_duration_sec: f64,
    pub raw_rubato_duration_sec: f64,
    pub compensated_duration_sec: f64,
    pub residual_error_sec: f64,
    pub iterations: usize,
    pub clamped_samples: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TempoMap {
    config: TempoMapConfig,
    segments: Vec<TempoSegment>,
}

impl TempoMap {
    pub fn from_nodes(
        config: TempoMapConfig,
        nodes: Vec<TempoNode>,
    ) -> Result<Self, TempoMapError> {
        config.validate()?;
        if nodes.is_empty() {
            return Err(TempoMapError::EmptyTempoMap);
        }
        let mut by_tick: BTreeMap<u64, TempoNode> = BTreeMap::new();
        for node in nodes {
            config.validate_bpm(node.bpm)?;
            node.curve_to_next.validate()?;
            if by_tick.contains_key(&node.tick) {
                return Err(TempoMapError::DuplicateTick(node.tick));
            }
            by_tick.insert(node.tick, node);
        }
        if !by_tick.contains_key(&0) {
            return Err(TempoMapError::MissingInitialNode);
        }
        let ordered: Vec<TempoNode> = by_tick.into_values().collect();
        let mut segments: Vec<TempoSegment> = Vec::with_capacity(ordered.len());
        let mut acc_seconds = 0.0_f64;

        for idx in 0..ordered.len() {
            let cur = ordered[idx];
            if idx + 1 < ordered.len() {
                let next = ordered[idx + 1];
                if next.tick <= cur.tick {
                    return Err(TempoMapError::NonMonotonicTicks {
                        prev: cur.tick,
                        next: next.tick,
                    });
                }
                let mut seg = TempoSegment {
                    start_tick: cur.tick,
                    end_tick: Some(next.tick),
                    start_bpm: cur.bpm,
                    end_bpm: next.bpm,
                    start_seconds: acc_seconds,
                    end_seconds: None,
                    curve: cur.curve_to_next,
                };
                let span = (next.tick - cur.tick) as f64;
                let seg_dur = seg.integrate_offset_seconds(span, &config);
                let end_sec = acc_seconds + seg_dur;
                if !end_sec.is_finite() || end_sec <= acc_seconds {
                    return Err(TempoMapError::NonMonotonicSeconds {
                        prev: format!("{acc_seconds:.9}"),
                        next: format!("{end_sec:.9}"),
                    });
                }
                seg.end_seconds = Some(end_sec);
                acc_seconds = end_sec;
                segments.push(seg);
            } else {
                segments.push(TempoSegment {
                    start_tick: cur.tick,
                    end_tick: None,
                    start_bpm: cur.bpm,
                    end_bpm: cur.bpm,
                    start_seconds: acc_seconds,
                    end_seconds: None,
                    curve: TempoCurveKind::Step,
                });
            }
        }

        Ok(Self { config, segments })
    }

    pub fn config(&self) -> &TempoMapConfig {
        &self.config
    }

    pub fn segments(&self) -> &[TempoSegment] {
        &self.segments
    }

    pub fn build_tick_index(&self) -> BTreeMap<u64, usize> {
        let mut index = BTreeMap::new();
        for (i, seg) in self.segments.iter().enumerate() {
            index.insert(seg.start_tick, i);
        }
        index
    }

    pub fn unique_bpm_bands(&self) -> BTreeSet<u64> {
        let mut bands = BTreeSet::new();
        for seg in &self.segments {
            bands.insert((seg.start_bpm * 1000.0).round() as u64);
            bands.insert((seg.end_bpm * 1000.0).round() as u64);
        }
        bands
    }

    fn find_segment_index_for_tick(&self, tick: f64) -> usize {
        let mut lo = 0usize;
        let mut hi = self.segments.len();
        while lo + 1 < hi {
            let mid = lo + (hi - lo) / 2;
            if (self.segments[mid].start_tick as f64) <= tick {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        lo
    }

    fn find_segment_index_for_seconds(&self, seconds: f64) -> usize {
        let mut lo = 0usize;
        let mut hi = self.segments.len();
        while lo + 1 < hi {
            let mid = lo + (hi - lo) / 2;
            if self.segments[mid].start_seconds <= seconds {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        lo
    }

    pub fn bpm_at_tick_f64(&self, tick: f64) -> Result<f64, TempoMapError> {
        if !tick.is_finite() {
            return Err(TempoMapError::NonFiniteValue { field: "tick" });
        }
        if tick < 0.0 {
            return Err(TempoMapError::NegativeInput { field: "tick" });
        }
        let idx = self.find_segment_index_for_tick(tick);
        Ok(self.segments[idx].bpm_at_tick_f64(tick, &self.config))
    }

    pub fn tick_to_seconds_f64(&self, tick: f64) -> Result<f64, TempoMapError> {
        if !tick.is_finite() {
            return Err(TempoMapError::NonFiniteValue { field: "tick" });
        }
        if tick < 0.0 {
            return Err(TempoMapError::NegativeInput { field: "tick" });
        }
        let idx = self.find_segment_index_for_tick(tick);
        let seg = &self.segments[idx];
        let offset = tick - (seg.start_tick as f64);
        let dt_sec = seg.integrate_offset_seconds(offset, &self.config);
        Ok(seg.start_seconds + dt_sec)
    }

    pub fn tick_to_seconds(&self, tick: u64) -> Result<f64, TempoMapError> {
        self.tick_to_seconds_f64(tick as f64)
    }

    pub fn seconds_to_tick_f64(&self, seconds: f64) -> Result<f64, TempoMapError> {
        if !seconds.is_finite() {
            return Err(TempoMapError::NonFiniteValue { field: "seconds" });
        }
        if seconds < 0.0 {
            return Err(TempoMapError::NegativeInput { field: "seconds" });
        }
        if seconds == 0.0 {
            return Ok(0.0);
        }
        let idx = self.find_segment_index_for_seconds(seconds);
        let seg = &self.segments[idx];
        let delta_sec = seconds - seg.start_seconds;
        let ppq_f = self.config.ppq as f64;
        if delta_sec <= 0.0 {
            return Ok(seg.start_tick as f64);
        }
        match (seg.end_tick, seg.curve) {
            (None, _) | (_, TempoCurveKind::Step) => {
                let delta_ticks = delta_sec * seg.start_bpm * ppq_f / 60.0;
                Ok((seg.start_tick as f64) + delta_ticks)
            }
            (Some(end_tick), _) => {
                let span = (end_tick.saturating_sub(seg.start_tick)) as f64;
                let mut lo = 0.0_f64;
                let mut hi = span;
                for _ in 0..self.config.inversion_max_iterations {
                    let mid = 0.5 * (lo + hi);
                    let cur_sec = seg.integrate_offset_seconds(mid, &self.config);
                    let err = cur_sec - delta_sec;
                    if err.abs() <= self.config.inversion_tolerance_sec {
                        return Ok((seg.start_tick as f64) + mid);
                    }
                    if cur_sec < delta_sec {
                        lo = mid;
                    } else {
                        hi = mid;
                    }
                }
                let final_mid = 0.5 * (lo + hi);
                let final_sec = seg.integrate_offset_seconds(final_mid, &self.config);
                if (final_sec - delta_sec).abs() <= self.config.inversion_tolerance_sec * 10.0 {
                    Ok((seg.start_tick as f64) + final_mid)
                } else {
                    Err(TempoMapError::InversionNotConverged {
                        target_seconds: format!("{seconds:.9}"),
                    })
                }
            }
        }
    }

    pub fn seconds_to_tick_round(&self, seconds: f64) -> Result<u64, TempoMapError> {
        let tick = self.seconds_to_tick_f64(seconds)?;
        Ok(tick.round().max(0.0) as u64)
    }

    pub fn integrate_rubato_duration(
        &self,
        envelope: &RubatoEnvelope,
        scale_factor: f64,
    ) -> Result<(f64, usize), TempoMapError> {
        if !scale_factor.is_finite() || scale_factor <= 0.0 {
            return Err(TempoMapError::RubatoFactorOutOfRange {
                factor: format!("{scale_factor:.6}"),
            });
        }
        let span = (envelope.end_tick.saturating_sub(envelope.start_tick)) as f64;
        if span <= 0.0 {
            return Err(TempoMapError::InvalidRange {
                start: envelope.start_tick.to_string(),
                end: envelope.end_tick.to_string(),
            });
        }
        let steps = self.config.simpson_subdivisions;
        let h = span / (steps as f64);
        let ppq_f = self.config.ppq as f64;
        let mut sum = 0.0_f64;
        let mut clamped_samples = 0usize;

        for i in 0..=steps {
            let offset = if i == steps { span } else { h * (i as f64) };
            let tick = (envelope.start_tick as f64) + offset;
            let norm_pos = (offset / span).clamp(0.0, 1.0);
            let base_bpm = self.bpm_at_tick_f64(tick)?;
            let ratio = envelope.eval_ratio(norm_pos);
            let (effective_bpm, was_clamped) =
                self.config.clamp_bpm(base_bpm * ratio * scale_factor);
            if was_clamped {
                clamped_samples += 1;
            }
            let integrand = 60.0 / (effective_bpm * ppq_f);
            let weight = if i == 0 || i == steps {
                1.0
            } else if i % 2 == 1 {
                4.0
            } else {
                2.0
            };
            sum += weight * integrand;
        }
        Ok((sum * h / 3.0, clamped_samples))
    }

    pub fn solve_rubato_compensation(
        &self,
        envelope: &RubatoEnvelope,
    ) -> Result<RubatoCompensationReport, TempoMapError> {
        let start_sec = self.tick_to_seconds(envelope.start_tick)?;
        let end_sec = self.tick_to_seconds(envelope.end_tick)?;
        let ref_dur = end_sec - start_sec;
        if ref_dur <= 0.0 || !ref_dur.is_finite() {
            return Err(TempoMapError::InvalidRange {
                start: format!("{start_sec:.9}"),
                end: format!("{end_sec:.9}"),
            });
        }
        let (raw_dur, _) = self.integrate_rubato_duration(envelope, 1.0)?;
        let mut lo = self.config.rubato_min_scale;
        let mut hi = self.config.rubato_max_scale;
        let (dur_at_lo, _) = self.integrate_rubato_duration(envelope, lo)?;
        let (dur_at_hi, _) = self.integrate_rubato_duration(envelope, hi)?;
        if ref_dur > dur_at_lo + self.config.rubato_tolerance_sec {
            return Err(TempoMapError::RubatoConservationFailed {
                target_seconds: format!("{ref_dur:.9}"),
                actual_seconds: format!("{dur_at_lo:.9}"),
            });
        }
        if ref_dur + self.config.rubato_tolerance_sec < dur_at_hi {
            return Err(TempoMapError::RubatoConservationFailed {
                target_seconds: format!("{ref_dur:.9}"),
                actual_seconds: format!("{dur_at_hi:.9}"),
            });
        }

        let mut best_k = 1.0_f64;
        let mut best_dur = raw_dur;
        let mut best_clamped = 0usize;
        let mut iterations = 0usize;

        for iter in 1..=self.config.rubato_max_iterations {
            iterations = iter;
            let mid = 0.5 * (lo + hi);
            let (cur_dur, cur_clamped) = self.integrate_rubato_duration(envelope, mid)?;
            let err = cur_dur - ref_dur;
            best_k = mid;
            best_dur = cur_dur;
            best_clamped = cur_clamped;
            if err.abs() <= self.config.rubato_tolerance_sec {
                return Ok(RubatoCompensationReport {
                    compensation_factor: best_k,
                    reference_duration_sec: ref_dur,
                    raw_rubato_duration_sec: raw_dur,
                    compensated_duration_sec: best_dur,
                    residual_error_sec: err.abs(),
                    iterations,
                    clamped_samples: best_clamped,
                });
            }
            if cur_dur > ref_dur {
                lo = mid;
            } else {
                hi = mid;
            }
        }

        let residual = (best_dur - ref_dur).abs();
        if residual <= self.config.rubato_tolerance_sec * 100.0 {
            Ok(RubatoCompensationReport {
                compensation_factor: best_k,
                reference_duration_sec: ref_dur,
                raw_rubato_duration_sec: raw_dur,
                compensated_duration_sec: best_dur,
                residual_error_sec: residual,
                iterations,
                clamped_samples: best_clamped,
            })
        } else {
            Err(TempoMapError::RubatoConservationFailed {
                target_seconds: format!("{ref_dur:.9}"),
                actual_seconds: format!("{best_dur:.9}"),
            })
        }
    }

    pub fn apply_rubato_envelope(
        &self,
        envelope: &RubatoEnvelope,
        sample_count: usize,
    ) -> Result<(TempoMap, RubatoCompensationReport), TempoMapError> {
        if sample_count < 2 {
            return Err(TempoMapError::InvalidSampleCount(sample_count));
        }
        let report = self.solve_rubato_compensation(envelope)?;
        let span = envelope.end_tick.saturating_sub(envelope.start_tick);
        let mut by_tick: BTreeMap<u64, TempoNode> = BTreeMap::new();

        for seg in &self.segments {
            if seg.start_tick < envelope.start_tick || seg.start_tick > envelope.end_tick {
                by_tick.insert(
                    seg.start_tick,
                    TempoNode::new(seg.start_tick, seg.start_bpm, seg.curve),
                );
            }
        }

        for i in 0..sample_count {
            let norm = (i as f64) / ((sample_count - 1) as f64);
            let tick_offset = ((span as f64) * norm).round() as u64;
            let tick = envelope.start_tick.saturating_add(tick_offset.min(span));
            let base_bpm = self.bpm_at_tick_f64(tick as f64)?;
            let ratio = envelope.eval_ratio(norm);
            let (effective_bpm, _) = self
                .config
                .clamp_bpm(base_bpm * ratio * report.compensation_factor);
            if i + 1 < sample_count {
                by_tick.insert(
                    tick,
                    TempoNode::new(tick, effective_bpm, TempoCurveKind::Linear),
                );
            } else {
                if span > (sample_count as u64) {
                    let pre_end = envelope.end_tick.saturating_sub(1);
                    if pre_end > envelope.start_tick && !by_tick.contains_key(&pre_end) {
                        by_tick.insert(
                            pre_end,
                            TempoNode::new(pre_end, effective_bpm, TempoCurveKind::Step),
                        );
                    }
                }
                let tail_idx = self.find_segment_index_for_tick(envelope.end_tick as f64);
                let tail_bpm = self.bpm_at_tick_f64(envelope.end_tick as f64)?;
                by_tick.insert(
                    envelope.end_tick,
                    TempoNode::new(envelope.end_tick, tail_bpm, self.segments[tail_idx].curve),
                );
            }
        }

        if !by_tick.contains_key(&0) {
            let init_bpm = self.bpm_at_tick_f64(0.0)?;
            by_tick.insert(0, TempoNode::new(0, init_bpm, TempoCurveKind::Step));
        }

        let new_nodes: Vec<TempoNode> = by_tick.into_values().collect();
        let new_map = TempoMap::from_nodes(self.config.clone(), new_nodes)?;
        Ok((new_map, report))
    }

    pub fn audit_monotonicity(&self) -> Result<MonotonicityReport, TempoMapError> {
        let mut ticks_strictly_increasing = true;
        let mut seconds_strictly_increasing = true;
        let mut min_bpm = self.config.max_bpm;
        let mut max_bpm = self.config.min_bpm;
        let mut total_finite_duration_sec = 0.0_f64;

        let mut prev_tick: Option<u64> = None;
        let mut prev_sec: Option<f64> = None;

        for seg in &self.segments {
            if let Some(pt) = prev_tick
                && seg.start_tick <= pt
            {
                ticks_strictly_increasing = false;
            }
            if let Some(ps) = prev_sec
                && seg.start_seconds <= ps
            {
                seconds_strictly_increasing = false;
            }
            prev_tick = Some(seg.start_tick);
            prev_sec = Some(seg.start_seconds);

            if seg.start_bpm < min_bpm {
                min_bpm = seg.start_bpm;
            }
            if seg.start_bpm > max_bpm {
                max_bpm = seg.start_bpm;
            }
            if seg.end_bpm < min_bpm {
                min_bpm = seg.end_bpm;
            }
            if seg.end_bpm > max_bpm {
                max_bpm = seg.end_bpm;
            }
            if let Some(end_sec) = seg.end_seconds {
                total_finite_duration_sec = end_sec;
            }
        }

        Ok(MonotonicityReport {
            segment_count: self.segments.len(),
            ticks_strictly_increasing,
            seconds_strictly_increasing,
            min_effective_bpm: min_bpm,
            max_effective_bpm: max_bpm,
            total_finite_duration_sec,
        })
    }

    pub fn summary_fingerprint(&self) -> String {
        let mut hash: u64 = 0xcbf29ce484222325;
        let prime: u64 = 0x100000001b3;
        let mut feed = |bytes: &[u8]| {
            for b in bytes {
                hash ^= u64::from(*b);
                hash = hash.wrapping_mul(prime);
            }
        };
        feed(&self.config.ppq.to_le_bytes());
        for seg in &self.segments {
            feed(&seg.start_tick.to_le_bytes());
            feed(&seg.start_bpm.to_bits().to_le_bytes());
            feed(&seg.end_bpm.to_bits().to_le_bytes());
            feed(&seg.start_seconds.to_bits().to_le_bytes());
        }
        format!("tm-rubato-v1:{hash:016x}")
    }
}

#[cfg(test)]
mod tests;
