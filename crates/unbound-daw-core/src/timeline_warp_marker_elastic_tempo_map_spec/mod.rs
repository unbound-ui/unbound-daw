use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 768_000.0;
const MIN_PPQ: u32 = 24;
const MAX_PPQ: u32 = 96_000;
const MIN_POWER_EXPONENT: f64 = 0.1;
const MAX_POWER_EXPONENT: f64 = 10.0;
const FLOAT_EPS: f64 = 1.0e-12;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;

const GL8_NODES: [f64; 8] = [
    -0.960_289_856_497_536_3,
    -0.796_666_477_413_626_7,
    -0.525_532_409_916_329,
    -0.183_434_642_495_649_8,
    0.183_434_642_495_649_8,
    0.525_532_409_916_329,
    0.796_666_477_413_626_7,
    0.960_289_856_497_536_3,
];

const GL8_WEIGHTS: [f64; 8] = [
    0.101_228_536_290_376_3,
    0.222_381_034_453_374_5,
    0.313_706_645_877_887_3,
    0.362_683_783_378_362,
    0.362_683_783_378_362,
    0.313_706_645_877_887_3,
    0.222_381_034_453_374_5,
    0.101_228_536_290_376_3,
];

#[derive(Debug, Clone, PartialEq)]
pub enum WarpTempoError {
    InvalidTimebase(String),
    InvalidSpacingPolicy(String),
    InvalidMarker(String),
    DuplicateMarkerId(u64),
    MarkerNotFound(u64),
    NonMonotonicMarkers(String),
    MinimumGapViolated(String),
    InsufficientMarkers(usize),
    OutOfRangeQuery(String),
    InvalidTempoBounds(String),
    InvalidTempoPoint(String),
    EmptyTempoMap,
    PinnedMarkerBlocked(u64),
    InvalidSnapGrid(String),
    InvalidAuditConfig(String),
    NumericalConvergenceFailure(String),
}

impl fmt::Display for WarpTempoError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidTimebase(msg) => write!(f, "时间基准参数无效：{msg}"),
            Self::InvalidSpacingPolicy(msg) => write!(f, "锚点间隔与伸缩策略无效：{msg}"),
            Self::InvalidMarker(msg) => write!(f, "变速锚点参数无效：{msg}"),
            Self::DuplicateMarkerId(id) => write!(f, "变速锚点编号重复：{id}"),
            Self::MarkerNotFound(id) => write!(f, "未找到指定变速锚点：{id}"),
            Self::NonMonotonicMarkers(msg) => write!(f, "变速锚点违反严格单调性：{msg}"),
            Self::MinimumGapViolated(msg) => write!(f, "变速锚点违反最小间隔保护：{msg}"),
            Self::InsufficientMarkers(count) => {
                write!(
                    f,
                    "有效变速锚点数量不足，至少需要 2 个，当前仅有 {count} 个"
                )
            }
            Self::OutOfRangeQuery(msg) => write!(f, "查询位置超出有效范围：{msg}"),
            Self::InvalidTempoBounds(msg) => write!(f, "速度图 BPM 上下限配置无效：{msg}"),
            Self::InvalidTempoPoint(msg) => write!(f, "速度图节点配置无效：{msg}"),
            Self::EmptyTempoMap => write!(f, "速度图不能为空，至少需要 1 个速度节点"),
            Self::PinnedMarkerBlocked(id) => {
                write!(f, "操作被锁定锚点 {id} 阻断，无法越过或移动已锁定锚点")
            }
            Self::InvalidSnapGrid(msg) => write!(f, "节拍吸附网格配置无效：{msg}"),
            Self::InvalidAuditConfig(msg) => write!(f, "时间误差审计参数无效：{msg}"),
            Self::NumericalConvergenceFailure(msg) => write!(f, "速度图数值反解未收敛：{msg}"),
        }
    }
}

impl std::error::Error for WarpTempoError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WarpTimebase {
    pub sample_rate_hz: f64,
    pub ppq: u32,
}

impl WarpTimebase {
    pub fn new(sample_rate_hz: f64, ppq: u32) -> Result<Self, WarpTempoError> {
        if !sample_rate_hz.is_finite()
            || !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz)
        {
            return Err(WarpTempoError::InvalidTimebase(format!(
                "采样率必须为有限值且位于 {MIN_SAMPLE_RATE_HZ} 至 {MAX_SAMPLE_RATE_HZ} Hz 之间，当前为 {sample_rate_hz}"
            )));
        }
        if !(MIN_PPQ..=MAX_PPQ).contains(&ppq) {
            return Err(WarpTempoError::InvalidTimebase(format!(
                "每拍脉冲数 PPQ 必须位于 {MIN_PPQ} 至 {MAX_PPQ} 之间，当前为 {ppq}"
            )));
        }
        Ok(Self {
            sample_rate_hz,
            ppq,
        })
    }

    pub fn beat_to_tick(&self, beat: f64) -> Result<f64, WarpTempoError> {
        if !beat.is_finite() {
            return Err(WarpTempoError::OutOfRangeQuery(
                "拍位必须为有限数值".to_string(),
            ));
        }
        Ok(beat * f64::from(self.ppq))
    }

    pub fn tick_to_beat(&self, tick: f64) -> Result<f64, WarpTempoError> {
        if !tick.is_finite() {
            return Err(WarpTempoError::OutOfRangeQuery(
                "Tick 必须为有限数值".to_string(),
            ));
        }
        Ok(tick / f64::from(self.ppq))
    }

    pub fn samples_to_seconds(&self, samples: f64) -> Result<f64, WarpTempoError> {
        if !samples.is_finite() {
            return Err(WarpTempoError::OutOfRangeQuery(
                "采样位置必须为有限数值".to_string(),
            ));
        }
        Ok(samples / self.sample_rate_hz)
    }

    pub fn seconds_to_samples(&self, seconds: f64) -> Result<f64, WarpTempoError> {
        if !seconds.is_finite() {
            return Err(WarpTempoError::OutOfRangeQuery(
                "时间秒数必须为有限数值".to_string(),
            ));
        }
        Ok(seconds * self.sample_rate_hz)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WarpSpacingPolicy {
    pub min_source_sample_gap: f64,
    pub min_beat_gap: f64,
    pub min_stretch_ratio: f64,
    pub max_stretch_ratio: f64,
    pub max_ratio_jump_factor: f64,
}

impl Default for WarpSpacingPolicy {
    fn default() -> Self {
        Self {
            min_source_sample_gap: 64.0,
            min_beat_gap: 1.0 / 64.0,
            min_stretch_ratio: 0.25,
            max_stretch_ratio: 4.0,
            max_ratio_jump_factor: 1.5,
        }
    }
}

impl WarpSpacingPolicy {
    pub fn validate(&self) -> Result<(), WarpTempoError> {
        if !self.min_source_sample_gap.is_finite() || self.min_source_sample_gap <= 0.0 {
            return Err(WarpTempoError::InvalidSpacingPolicy(
                "最小源采样间隔必须为大于 0 的有限值".to_string(),
            ));
        }
        if !self.min_beat_gap.is_finite() || self.min_beat_gap <= 0.0 {
            return Err(WarpTempoError::InvalidSpacingPolicy(
                "最小拍位间隔必须为大于 0 的有限值".to_string(),
            ));
        }
        if !self.min_stretch_ratio.is_finite()
            || !self.max_stretch_ratio.is_finite()
            || self.min_stretch_ratio <= 0.0
            || self.min_stretch_ratio >= self.max_stretch_ratio
        {
            return Err(WarpTempoError::InvalidSpacingPolicy(
                "伸缩比率上下限必须为正有限值且下限严格小于上限".to_string(),
            ));
        }
        if !self.max_ratio_jump_factor.is_finite() || self.max_ratio_jump_factor <= 1.0 {
            return Err(WarpTempoError::InvalidSpacingPolicy(
                "相邻段伸缩比率突变告警阈值必须大于 1.0".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoundaryMode {
    Clamp,
    ExtrapolateSegment,
    Reject,
}

#[derive(Debug, Clone, PartialEq)]
pub struct WarpMarker {
    pub id: u64,
    pub source_sample: f64,
    pub beat_position: f64,
    pub pinned: bool,
    pub label: String,
}

impl WarpMarker {
    pub fn new(
        id: u64,
        source_sample: f64,
        beat_position: f64,
        pinned: bool,
        label: impl Into<String>,
    ) -> Result<Self, WarpTempoError> {
        if !source_sample.is_finite() || source_sample < 0.0 {
            return Err(WarpTempoError::InvalidMarker(format!(
                "锚点 {id} 的源采样位置必须为非负有限值，当前为 {source_sample}"
            )));
        }
        if !beat_position.is_finite() || beat_position < 0.0 {
            return Err(WarpTempoError::InvalidMarker(format!(
                "锚点 {id} 的音乐拍位必须为非负有限值，当前为 {beat_position}"
            )));
        }
        Ok(Self {
            id,
            source_sample,
            beat_position,
            pinned,
            label: label.into(),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TempoCurveShape {
    Hold,
    Linear,
    Logarithmic,
    Power { exponent: f64 },
}

impl TempoCurveShape {
    pub fn validate(&self) -> Result<(), WarpTempoError> {
        match *self {
            Self::Hold | Self::Linear | Self::Logarithmic => Ok(()),
            Self::Power { exponent } => {
                if !exponent.is_finite()
                    || !(MIN_POWER_EXPONENT..=MAX_POWER_EXPONENT).contains(&exponent)
                {
                    return Err(WarpTempoError::InvalidTempoPoint(format!(
                        "幂曲线指数必须为有限值且位于 {MIN_POWER_EXPONENT} 至 {MAX_POWER_EXPONENT} 之间，当前为 {exponent}"
                    )));
                }
                Ok(())
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TempoBounds {
    pub min_bpm: f64,
    pub max_bpm: f64,
}

impl Default for TempoBounds {
    fn default() -> Self {
        Self {
            min_bpm: 20.0,
            max_bpm: 360.0,
        }
    }
}

impl TempoBounds {
    pub fn new(min_bpm: f64, max_bpm: f64) -> Result<Self, WarpTempoError> {
        if !min_bpm.is_finite() || !max_bpm.is_finite() || min_bpm <= 0.0 || min_bpm >= max_bpm {
            return Err(WarpTempoError::InvalidTempoBounds(format!(
                "BPM 范围无效：下限 {min_bpm} 必须大于 0 且严格小于上限 {max_bpm}"
            )));
        }
        Ok(Self { min_bpm, max_bpm })
    }

    pub fn check_bpm(&self, bpm: f64) -> Result<(), WarpTempoError> {
        if !bpm.is_finite() || bpm < self.min_bpm || bpm > self.max_bpm {
            return Err(WarpTempoError::InvalidTempoPoint(format!(
                "速度值 {bpm} BPM 超出允许范围 [{}, {}]",
                self.min_bpm, self.max_bpm
            )));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TempoPoint {
    pub beat: f64,
    pub bpm: f64,
    pub curve_to_next: TempoCurveShape,
}

impl TempoPoint {
    pub fn new(
        beat: f64,
        bpm: f64,
        curve_to_next: TempoCurveShape,
    ) -> Result<Self, WarpTempoError> {
        if !beat.is_finite() || beat < 0.0 {
            return Err(WarpTempoError::InvalidTempoPoint(format!(
                "速度节点拍位必须为非负有限值，当前为 {beat}"
            )));
        }
        if !bpm.is_finite() || bpm <= 0.0 {
            return Err(WarpTempoError::InvalidTempoPoint(format!(
                "速度节点 BPM 必须为大于 0 的有限值，当前为 {bpm}"
            )));
        }
        curve_to_next.validate()?;
        Ok(Self {
            beat,
            bpm,
            curve_to_next,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TempoMap {
    bounds: TempoBounds,
    points: Vec<TempoPoint>,
    cumulative_seconds: Vec<f64>,
}

impl TempoMap {
    pub fn new(points: Vec<TempoPoint>, bounds: TempoBounds) -> Result<Self, WarpTempoError> {
        TempoBounds::new(bounds.min_bpm, bounds.max_bpm)?;
        if points.is_empty() {
            return Err(WarpTempoError::EmptyTempoMap);
        }
        for point in &points {
            if !point.beat.is_finite() || point.beat < 0.0 {
                return Err(WarpTempoError::InvalidTempoPoint(format!(
                    "速度节点拍位无效：{}",
                    point.beat
                )));
            }
            bounds.check_bpm(point.bpm)?;
            point.curve_to_next.validate()?;
        }
        for pair in points.windows(2) {
            if pair[1].beat <= pair[0].beat {
                return Err(WarpTempoError::InvalidTempoPoint(format!(
                    "速度节点拍位必须严格递增：{} 之后出现 {}",
                    pair[0].beat, pair[1].beat
                )));
            }
        }
        let mut cumulative_seconds = Vec::with_capacity(points.len());
        let first_sec = if points[0].beat > 0.0 {
            60.0 * points[0].beat / points[0].bpm
        } else {
            0.0
        };
        cumulative_seconds.push(first_sec);
        let mut acc = first_sec;
        for idx in 0..points.len().saturating_sub(1) {
            let p0 = points[idx];
            let p1 = points[idx + 1];
            let seg_sec = integrate_segment_seconds(p0, p1, p1.beat)?;
            acc += seg_sec;
            cumulative_seconds.push(acc);
        }
        Ok(Self {
            bounds,
            points,
            cumulative_seconds,
        })
    }

    pub fn bounds(&self) -> TempoBounds {
        self.bounds
    }

    pub fn points(&self) -> &[TempoPoint] {
        &self.points
    }

    pub fn cumulative_seconds(&self) -> &[f64] {
        &self.cumulative_seconds
    }

    pub fn bpm_at_beat(&self, beat: f64) -> Result<f64, WarpTempoError> {
        if !beat.is_finite() || beat < 0.0 {
            return Err(WarpTempoError::OutOfRangeQuery(format!(
                "查询拍位必须为非负有限值，当前为 {beat}"
            )));
        }
        let first = self.points[0];
        if beat <= first.beat {
            return Ok(first.bpm);
        }
        let last_idx = self.points.len() - 1;
        if beat >= self.points[last_idx].beat {
            return Ok(self.points[last_idx].bpm);
        }
        let seg_idx = find_segment_by_beat(&self.points, beat);
        let p0 = self.points[seg_idx];
        let p1 = self.points[seg_idx + 1];
        Ok(evaluate_segment_bpm(p0, p1, beat))
    }

    pub fn beat_to_seconds(&self, beat: f64) -> Result<f64, WarpTempoError> {
        if !beat.is_finite() || beat < 0.0 {
            return Err(WarpTempoError::OutOfRangeQuery(format!(
                "拍位必须为非负有限值，当前为 {beat}"
            )));
        }
        let first = self.points[0];
        if beat <= first.beat {
            return Ok(60.0 * beat / first.bpm);
        }
        let last_idx = self.points.len() - 1;
        let last = self.points[last_idx];
        if beat >= last.beat {
            return Ok(self.cumulative_seconds[last_idx] + 60.0 * (beat - last.beat) / last.bpm);
        }
        let seg_idx = find_segment_by_beat(&self.points, beat);
        let p0 = self.points[seg_idx];
        let p1 = self.points[seg_idx + 1];
        let delta_sec = integrate_segment_seconds(p0, p1, beat)?;
        Ok(self.cumulative_seconds[seg_idx] + delta_sec)
    }

    pub fn seconds_to_beat(&self, seconds: f64) -> Result<f64, WarpTempoError> {
        if !seconds.is_finite() || seconds < 0.0 {
            return Err(WarpTempoError::OutOfRangeQuery(format!(
                "时间秒数必须为非负有限值，当前为 {seconds}"
            )));
        }
        let first = self.points[0];
        let first_sec = self.cumulative_seconds[0];
        if seconds <= first_sec {
            return Ok(seconds * first.bpm / 60.0);
        }
        let last_idx = self.points.len() - 1;
        let last = self.points[last_idx];
        let last_sec = self.cumulative_seconds[last_idx];
        if seconds >= last_sec {
            return Ok(last.beat + (seconds - last_sec) * last.bpm / 60.0);
        }
        let seg_idx = find_segment_by_seconds(&self.cumulative_seconds, seconds);
        let p0 = self.points[seg_idx];
        let p1 = self.points[seg_idx + 1];
        let target_delta = seconds - self.cumulative_seconds[seg_idx];
        solve_segment_beat(p0, p1, target_delta)
    }

    pub fn bpm_at_seconds(&self, seconds: f64) -> Result<f64, WarpTempoError> {
        let beat = self.seconds_to_beat(seconds)?;
        self.bpm_at_beat(beat)
    }

    pub fn tick_to_seconds(
        &self,
        tick: f64,
        timebase: &WarpTimebase,
    ) -> Result<f64, WarpTempoError> {
        let beat = timebase.tick_to_beat(tick)?;
        self.beat_to_seconds(beat)
    }

    pub fn seconds_to_tick(
        &self,
        seconds: f64,
        timebase: &WarpTimebase,
    ) -> Result<f64, WarpTempoError> {
        let beat = self.seconds_to_beat(seconds)?;
        timebase.beat_to_tick(beat)
    }
}

fn find_segment_by_beat(points: &[TempoPoint], beat: f64) -> usize {
    let mut lo = 0usize;
    let mut hi = points.len().saturating_sub(1);
    while lo + 1 < hi {
        let mid = lo + (hi - lo) / 2;
        if points[mid].beat <= beat {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    lo
}

fn find_segment_by_seconds(cumulative_seconds: &[f64], seconds: f64) -> usize {
    let mut lo = 0usize;
    let mut hi = cumulative_seconds.len().saturating_sub(1);
    while lo + 1 < hi {
        let mid = lo + (hi - lo) / 2;
        if cumulative_seconds[mid] <= seconds {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    lo
}

fn evaluate_segment_bpm(p0: TempoPoint, p1: TempoPoint, beat: f64) -> f64 {
    let span = p1.beat - p0.beat;
    if span <= FLOAT_EPS {
        return p0.bpm;
    }
    let u = ((beat - p0.beat) / span).clamp(0.0, 1.0);
    match p0.curve_to_next {
        TempoCurveShape::Hold => p0.bpm,
        TempoCurveShape::Linear => p0.bpm + (p1.bpm - p0.bpm) * u,
        TempoCurveShape::Logarithmic => {
            if (p1.bpm - p0.bpm).abs() <= FLOAT_EPS {
                p0.bpm
            } else {
                p0.bpm * (p1.bpm / p0.bpm).powf(u)
            }
        }
        TempoCurveShape::Power { exponent } => p0.bpm + (p1.bpm - p0.bpm) * u.powf(exponent),
    }
}

fn integrate_power_u(b0: f64, b1: f64, span: f64, exponent: f64, u_end: f64) -> f64 {
    if u_end <= 0.0 {
        return 0.0;
    }
    let sub_intervals = 4usize;
    let step = u_end / (sub_intervals as f64);
    let mut integral_u = 0.0;
    for sub in 0..sub_intervals {
        let a = (sub as f64) * step;
        let b = a + step;
        let half = 0.5 * (b - a);
        let mid = 0.5 * (a + b);
        let mut local = 0.0;
        for idx in 0..GL8_NODES.len() {
            let u = mid + half * GL8_NODES[idx];
            let bpm = b0 + (b1 - b0) * u.powf(exponent);
            local += GL8_WEIGHTS[idx] * (1.0 / bpm);
        }
        integral_u += half * local;
    }
    60.0 * span * integral_u
}

fn integrate_segment_seconds(
    p0: TempoPoint,
    p1: TempoPoint,
    target_beat: f64,
) -> Result<f64, WarpTempoError> {
    let span = p1.beat - p0.beat;
    let delta_beat = target_beat - p0.beat;
    if delta_beat <= 0.0 {
        return Ok(0.0);
    }
    match p0.curve_to_next {
        TempoCurveShape::Hold => Ok(60.0 * delta_beat / p0.bpm),
        TempoCurveShape::Linear => {
            let diff = p1.bpm - p0.bpm;
            if diff.abs() <= 1.0e-9 {
                Ok(60.0 * delta_beat / p0.bpm)
            } else {
                let slope = diff / span;
                let bpm_end = p0.bpm + slope * delta_beat;
                Ok((60.0 / slope) * (bpm_end / p0.bpm).ln())
            }
        }
        TempoCurveShape::Logarithmic => {
            let ratio = p1.bpm / p0.bpm;
            if (ratio - 1.0).abs() <= 1.0e-9 {
                Ok(60.0 * delta_beat / p0.bpm)
            } else {
                let u = (delta_beat / span).clamp(0.0, 1.0);
                let ln_r = ratio.ln();
                Ok((60.0 * span / (p0.bpm * ln_r)) * (1.0 - ratio.powf(-u)))
            }
        }
        TempoCurveShape::Power { exponent } => {
            let u = (delta_beat / span).clamp(0.0, 1.0);
            Ok(integrate_power_u(p0.bpm, p1.bpm, span, exponent, u))
        }
    }
}

fn solve_segment_beat(
    p0: TempoPoint,
    p1: TempoPoint,
    target_delta_sec: f64,
) -> Result<f64, WarpTempoError> {
    if target_delta_sec <= 0.0 {
        return Ok(p0.beat);
    }
    let span = p1.beat - p0.beat;
    match p0.curve_to_next {
        TempoCurveShape::Hold => Ok(p0.beat + target_delta_sec * p0.bpm / 60.0),
        TempoCurveShape::Linear => {
            let diff = p1.bpm - p0.bpm;
            if diff.abs() <= 1.0e-9 {
                Ok(p0.beat + target_delta_sec * p0.bpm / 60.0)
            } else {
                let slope = diff / span;
                let factor = (slope * target_delta_sec / 60.0).exp() - 1.0;
                Ok(p0.beat + (p0.bpm / slope) * factor)
            }
        }
        TempoCurveShape::Logarithmic => {
            let ratio = p1.bpm / p0.bpm;
            if (ratio - 1.0).abs() <= 1.0e-9 {
                Ok(p0.beat + target_delta_sec * p0.bpm / 60.0)
            } else {
                let ln_r = ratio.ln();
                let term = 1.0 - (target_delta_sec * p0.bpm * ln_r) / (60.0 * span);
                if term <= 0.0 {
                    return Err(WarpTempoError::NumericalConvergenceFailure(
                        "对数速度段反解项非正，无法求取拍位".to_string(),
                    ));
                }
                let u = (-term.ln() / ln_r).clamp(0.0, 1.0);
                Ok(p0.beat + u * span)
            }
        }
        TempoCurveShape::Power { exponent } => {
            let total = integrate_power_u(p0.bpm, p1.bpm, span, exponent, 1.0);
            if target_delta_sec >= total {
                return Ok(p1.beat);
            }
            let mut lo = 0.0f64;
            let mut hi = 1.0f64;
            let mut u = (target_delta_sec / total).clamp(0.0, 1.0);
            for _ in 0..48 {
                let f_val = integrate_power_u(p0.bpm, p1.bpm, span, exponent, u) - target_delta_sec;
                if f_val.abs() <= 1.0e-13 {
                    return Ok(p0.beat + u * span);
                }
                if f_val < 0.0 {
                    lo = u;
                } else {
                    hi = u;
                }
                let bpm_u = p0.bpm + (p1.bpm - p0.bpm) * u.powf(exponent);
                let deriv = 60.0 * span / bpm_u;
                let cand = u - f_val / deriv;
                u = if cand > lo && cand < hi {
                    cand
                } else {
                    0.5 * (lo + hi)
                };
            }
            let residual =
                (integrate_power_u(p0.bpm, p1.bpm, span, exponent, u) - target_delta_sec).abs();
            if residual > 1.0e-9 {
                return Err(WarpTempoError::NumericalConvergenceFailure(format!(
                    "幂曲线速度段反解残差过大：{residual}"
                )));
            }
            Ok(p0.beat + u * span)
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StretchAlertSeverity {
    Warning,
    Critical,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SegmentStretchMetrics {
    pub start_marker_id: u64,
    pub end_marker_id: u64,
    pub start_beat: f64,
    pub end_beat: f64,
    pub source_duration_sec: f64,
    pub musical_duration_sec: f64,
    pub stretch_ratio: f64,
    pub effective_bpm: f64,
    pub out_of_bounds: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StretchRatioAlert {
    pub marker_id: u64,
    pub beat_position: f64,
    pub previous_ratio: f64,
    pub next_ratio: f64,
    pub jump_factor: f64,
    pub severity: StretchAlertSeverity,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StretchAnalysisReport {
    pub segments: Vec<SegmentStretchMetrics>,
    pub alerts: Vec<StretchRatioAlert>,
    pub min_observed_ratio: f64,
    pub max_observed_ratio: f64,
    pub max_jump_factor: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RipplePolicy {
    LocalOnly,
    RippleRightToNextPin,
    RippleRightAll,
    ProportionalBetweenPins,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MarkerDragOutcome {
    pub moved_markers: BTreeMap<u64, f64>,
    pub blocked_by_pin_id: Option<u64>,
    pub alerts: Vec<StretchRatioAlert>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BeatSnapGrid {
    pub subdivision_per_beat: u32,
    pub swing_ratio: f64,
    pub strength: f64,
    pub max_snap_distance_beats: f64,
    pub respect_pinned: bool,
}

impl BeatSnapGrid {
    pub fn validate(&self) -> Result<(), WarpTempoError> {
        if self.subdivision_per_beat == 0 || self.subdivision_per_beat > 64 {
            return Err(WarpTempoError::InvalidSnapGrid(format!(
                "每拍细分网格数必须位于 1 至 64 之间，当前为 {}",
                self.subdivision_per_beat
            )));
        }
        if !self.swing_ratio.is_finite() || !(0.5..=0.75).contains(&self.swing_ratio) {
            return Err(WarpTempoError::InvalidSnapGrid(format!(
                "摇摆比例必须位于 0.5 至 0.75 之间，当前为 {}",
                self.swing_ratio
            )));
        }
        if !self.strength.is_finite() || !(0.0..=1.0).contains(&self.strength) {
            return Err(WarpTempoError::InvalidSnapGrid(format!(
                "吸附强度必须位于 0.0 至 1.0 之间，当前为 {}",
                self.strength
            )));
        }
        if !self.max_snap_distance_beats.is_finite() || self.max_snap_distance_beats < 0.0 {
            return Err(WarpTempoError::InvalidSnapGrid(format!(
                "最大吸附半径必须为非负有限值，当前为 {}",
                self.max_snap_distance_beats
            )));
        }
        Ok(())
    }

    pub fn nearest_grid_beat(&self, beat: f64) -> f64 {
        let sub = f64::from(self.subdivision_per_beat);
        let pair_step = 2.0 / sub;
        if (self.swing_ratio - 0.5).abs() <= FLOAT_EPS || self.subdivision_per_beat < 2 {
            (beat * sub).round() / sub
        } else {
            let pair_idx = (beat / pair_step).floor();
            let base = pair_idx * pair_step;
            let c0 = base;
            let c1 = base + pair_step * self.swing_ratio;
            let c2 = base + pair_step;
            let d0 = (beat - c0).abs();
            let d1 = (beat - c1).abs();
            let d2 = (beat - c2).abs();
            if d0 <= d1 && d0 <= d2 {
                c0
            } else if d1 <= d2 {
                c1
            } else {
                c2
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BeatSnapAdjustment {
    pub marker_id: u64,
    pub original_beat: f64,
    pub snapped_beat: f64,
    pub delta_beat: f64,
    pub skipped_reason: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BeatSnapPlan {
    pub adjustments: Vec<BeatSnapAdjustment>,
    pub applied_count: usize,
    pub skipped_count: usize,
    pub max_abs_delta_beat: f64,
    pub resulting_track: WarpMarkerTrack,
}

#[derive(Debug, Clone, PartialEq)]
pub struct WarpMarkerTrack {
    timebase: WarpTimebase,
    policy: WarpSpacingPolicy,
    boundary_mode: BoundaryMode,
    markers: Vec<WarpMarker>,
}

impl WarpMarkerTrack {
    pub fn new(
        timebase: WarpTimebase,
        policy: WarpSpacingPolicy,
        boundary_mode: BoundaryMode,
        markers: Vec<WarpMarker>,
    ) -> Result<Self, WarpTempoError> {
        WarpTimebase::new(timebase.sample_rate_hz, timebase.ppq)?;
        policy.validate()?;
        validate_markers(&markers, &policy)?;
        Ok(Self {
            timebase,
            policy,
            boundary_mode,
            markers,
        })
    }

    pub fn timebase(&self) -> WarpTimebase {
        self.timebase
    }

    pub fn policy(&self) -> WarpSpacingPolicy {
        self.policy
    }

    pub fn boundary_mode(&self) -> BoundaryMode {
        self.boundary_mode
    }

    pub fn markers(&self) -> &[WarpMarker] {
        &self.markers
    }

    pub fn insert_marker(&mut self, marker: WarpMarker) -> Result<(), WarpTempoError> {
        if self.markers.iter().any(|m| m.id == marker.id) {
            return Err(WarpTempoError::DuplicateMarkerId(marker.id));
        }
        let mut next = self.markers.clone();
        let insert_pos = match next
            .iter()
            .position(|m| m.source_sample > marker.source_sample)
        {
            Some(pos) => pos,
            None => next.len(),
        };
        next.insert(insert_pos, marker);
        validate_markers(&next, &self.policy)?;
        self.markers = next;
        Ok(())
    }

    pub fn remove_marker(&mut self, marker_id: u64) -> Result<WarpMarker, WarpTempoError> {
        let idx = self
            .markers
            .iter()
            .position(|m| m.id == marker_id)
            .ok_or(WarpTempoError::MarkerNotFound(marker_id))?;
        if self.markers[idx].pinned {
            return Err(WarpTempoError::PinnedMarkerBlocked(marker_id));
        }
        if self.markers.len() <= 2 {
            return Err(WarpTempoError::InsufficientMarkers(self.markers.len() - 1));
        }
        let removed = self.markers.remove(idx);
        Ok(removed)
    }

    pub fn set_pin(&mut self, marker_id: u64, pinned: bool) -> Result<(), WarpTempoError> {
        let marker = self
            .markers
            .iter_mut()
            .find(|m| m.id == marker_id)
            .ok_or(WarpTempoError::MarkerNotFound(marker_id))?;
        marker.pinned = pinned;
        Ok(())
    }

    pub fn source_sample_to_beat(&self, sample: f64) -> Result<f64, WarpTempoError> {
        if !sample.is_finite() {
            return Err(WarpTempoError::OutOfRangeQuery(
                "源采样位置必须为有限数值".to_string(),
            ));
        }
        let first = &self.markers[0];
        let last = &self.markers[self.markers.len() - 1];
        if sample < first.source_sample {
            return match self.boundary_mode {
                BoundaryMode::Clamp => Ok(first.beat_position),
                BoundaryMode::Reject => Err(WarpTempoError::OutOfRangeQuery(format!(
                    "源采样位置 {sample} 小于首个锚点位置 {}",
                    first.source_sample
                ))),
                BoundaryMode::ExtrapolateSegment => {
                    let second = &self.markers[1];
                    let slope = (second.beat_position - first.beat_position)
                        / (second.source_sample - first.source_sample);
                    Ok(first.beat_position + (sample - first.source_sample) * slope)
                }
            };
        }
        if sample > last.source_sample {
            return match self.boundary_mode {
                BoundaryMode::Clamp => Ok(last.beat_position),
                BoundaryMode::Reject => Err(WarpTempoError::OutOfRangeQuery(format!(
                    "源采样位置 {sample} 大于末尾锚点位置 {}",
                    last.source_sample
                ))),
                BoundaryMode::ExtrapolateSegment => {
                    let prev = &self.markers[self.markers.len() - 2];
                    let slope = (last.beat_position - prev.beat_position)
                        / (last.source_sample - prev.source_sample);
                    Ok(last.beat_position + (sample - last.source_sample) * slope)
                }
            };
        }
        let idx = find_marker_segment_by_sample(&self.markers, sample);
        let m0 = &self.markers[idx];
        let m1 = &self.markers[idx + 1];
        let t = (sample - m0.source_sample) / (m1.source_sample - m0.source_sample);
        Ok(m0.beat_position + t * (m1.beat_position - m0.beat_position))
    }

    pub fn beat_to_source_sample(&self, beat: f64) -> Result<f64, WarpTempoError> {
        if !beat.is_finite() {
            return Err(WarpTempoError::OutOfRangeQuery(
                "音乐拍位必须为有限数值".to_string(),
            ));
        }
        let first = &self.markers[0];
        let last = &self.markers[self.markers.len() - 1];
        if beat < first.beat_position {
            return match self.boundary_mode {
                BoundaryMode::Clamp => Ok(first.source_sample),
                BoundaryMode::Reject => Err(WarpTempoError::OutOfRangeQuery(format!(
                    "音乐拍位 {beat} 小于首个锚点拍位 {}",
                    first.beat_position
                ))),
                BoundaryMode::ExtrapolateSegment => {
                    let second = &self.markers[1];
                    let slope = (second.source_sample - first.source_sample)
                        / (second.beat_position - first.beat_position);
                    Ok(first.source_sample + (beat - first.beat_position) * slope)
                }
            };
        }
        if beat > last.beat_position {
            return match self.boundary_mode {
                BoundaryMode::Clamp => Ok(last.source_sample),
                BoundaryMode::Reject => Err(WarpTempoError::OutOfRangeQuery(format!(
                    "音乐拍位 {beat} 大于末尾锚点拍位 {}",
                    last.beat_position
                ))),
                BoundaryMode::ExtrapolateSegment => {
                    let prev = &self.markers[self.markers.len() - 2];
                    let slope = (last.source_sample - prev.source_sample)
                        / (last.beat_position - prev.beat_position);
                    Ok(last.source_sample + (beat - last.beat_position) * slope)
                }
            };
        }
        let idx = find_marker_segment_by_beat(&self.markers, beat);
        let m0 = &self.markers[idx];
        let m1 = &self.markers[idx + 1];
        let t = (beat - m0.beat_position) / (m1.beat_position - m0.beat_position);
        Ok(m0.source_sample + t * (m1.source_sample - m0.source_sample))
    }

    pub fn source_sample_to_tick(&self, sample: f64) -> Result<f64, WarpTempoError> {
        let beat = self.source_sample_to_beat(sample)?;
        self.timebase.beat_to_tick(beat)
    }

    pub fn tick_to_source_sample(&self, tick: f64) -> Result<f64, WarpTempoError> {
        let beat = self.timebase.tick_to_beat(tick)?;
        self.beat_to_source_sample(beat)
    }

    pub fn derive_tempo_map(
        &self,
        bounds: TempoBounds,
        curve_shape: TempoCurveShape,
    ) -> Result<TempoMap, WarpTempoError> {
        curve_shape.validate()?;
        let mut points = Vec::with_capacity(self.markers.len());
        let mut last_bpm = 120.0;
        for idx in 0..self.markers.len().saturating_sub(1) {
            let m0 = &self.markers[idx];
            let m1 = &self.markers[idx + 1];
            let source_sec = (m1.source_sample - m0.source_sample) / self.timebase.sample_rate_hz;
            let delta_beat = m1.beat_position - m0.beat_position;
            let bpm = 60.0 * delta_beat / source_sec;
            bounds.check_bpm(bpm)?;
            last_bpm = bpm;
            points.push(TempoPoint::new(m0.beat_position, bpm, curve_shape)?);
        }
        let tail = &self.markers[self.markers.len() - 1];
        points.push(TempoPoint::new(
            tail.beat_position,
            last_bpm,
            TempoCurveShape::Hold,
        )?);
        TempoMap::new(points, bounds)
    }

    pub fn analyze_stretch_ratios(
        &self,
        tempo_map: &TempoMap,
    ) -> Result<StretchAnalysisReport, WarpTempoError> {
        let mut segments = Vec::with_capacity(self.markers.len().saturating_sub(1));
        let mut alerts = Vec::new();
        let mut min_ratio = f64::INFINITY;
        let mut max_ratio = 0.0f64;
        let mut max_jump = 1.0f64;

        for pair in self.markers.windows(2) {
            let m0 = &pair[0];
            let m1 = &pair[1];
            let source_sec = (m1.source_sample - m0.source_sample) / self.timebase.sample_rate_hz;
            let t0 = tempo_map.beat_to_seconds(m0.beat_position)?;
            let t1 = tempo_map.beat_to_seconds(m1.beat_position)?;
            let musical_sec = t1 - t0;
            let stretch_ratio = musical_sec / source_sec;
            let effective_bpm = 60.0 * (m1.beat_position - m0.beat_position) / source_sec;
            let out_of_bounds = stretch_ratio < self.policy.min_stretch_ratio
                || stretch_ratio > self.policy.max_stretch_ratio;
            if stretch_ratio < min_ratio {
                min_ratio = stretch_ratio;
            }
            if stretch_ratio > max_ratio {
                max_ratio = stretch_ratio;
            }
            if out_of_bounds {
                alerts.push(StretchRatioAlert {
                    marker_id: m0.id,
                    beat_position: m0.beat_position,
                    previous_ratio: stretch_ratio,
                    next_ratio: stretch_ratio,
                    jump_factor: 1.0,
                    severity: StretchAlertSeverity::Critical,
                    message: format!(
                        "锚点 {} 到 {} 区段伸缩比率 {:.3} 超出允许范围 [{:.3}, {:.3}]",
                        m0.id,
                        m1.id,
                        stretch_ratio,
                        self.policy.min_stretch_ratio,
                        self.policy.max_stretch_ratio
                    ),
                });
            }
            segments.push(SegmentStretchMetrics {
                start_marker_id: m0.id,
                end_marker_id: m1.id,
                start_beat: m0.beat_position,
                end_beat: m1.beat_position,
                source_duration_sec: source_sec,
                musical_duration_sec: musical_sec,
                stretch_ratio,
                effective_bpm,
                out_of_bounds,
            });
        }

        for pair in segments.windows(2) {
            let prev = &pair[0];
            let next = &pair[1];
            let jump = if prev.stretch_ratio >= next.stretch_ratio {
                prev.stretch_ratio / next.stretch_ratio
            } else {
                next.stretch_ratio / prev.stretch_ratio
            };
            if jump > max_jump {
                max_jump = jump;
            }
            if jump > self.policy.max_ratio_jump_factor {
                let severity = if jump > self.policy.max_ratio_jump_factor * 1.5 {
                    StretchAlertSeverity::Critical
                } else {
                    StretchAlertSeverity::Warning
                };
                alerts.push(StretchRatioAlert {
                    marker_id: prev.end_marker_id,
                    beat_position: prev.end_beat,
                    previous_ratio: prev.stretch_ratio,
                    next_ratio: next.stretch_ratio,
                    jump_factor: jump,
                    severity,
                    message: format!(
                        "锚点 {} 处伸缩比率发生突变：由 {:.3} 跳变至 {:.3}（倍率 {:.3}x）",
                        prev.end_marker_id, prev.stretch_ratio, next.stretch_ratio, jump
                    ),
                });
            }
        }

        Ok(StretchAnalysisReport {
            segments,
            alerts,
            min_observed_ratio: min_ratio,
            max_observed_ratio: max_ratio,
            max_jump_factor: max_jump,
        })
    }

    pub fn drag_marker_beat(
        &mut self,
        marker_id: u64,
        new_beat: f64,
        ripple: RipplePolicy,
        tempo_map: &TempoMap,
    ) -> Result<MarkerDragOutcome, WarpTempoError> {
        if !new_beat.is_finite() || new_beat < 0.0 {
            return Err(WarpTempoError::InvalidMarker(format!(
                "目标拍位必须为非负有限值，当前为 {new_beat}"
            )));
        }
        let idx = self
            .markers
            .iter()
            .position(|m| m.id == marker_id)
            .ok_or(WarpTempoError::MarkerNotFound(marker_id))?;
        if self.markers[idx].pinned {
            return Err(WarpTempoError::PinnedMarkerBlocked(marker_id));
        }

        let old_beat = self.markers[idx].beat_position;
        let delta = new_beat - old_beat;
        let mut candidate = self.markers.clone();
        let mut moved = BTreeMap::new();
        let mut blocked_by_pin_id = None;

        match ripple {
            RipplePolicy::LocalOnly => {
                candidate[idx].beat_position = new_beat;
                moved.insert(candidate[idx].id, delta);
            }
            RipplePolicy::RippleRightToNextPin => {
                candidate[idx].beat_position = new_beat;
                moved.insert(candidate[idx].id, delta);
                for item in candidate.iter_mut().skip(idx + 1) {
                    if item.pinned {
                        blocked_by_pin_id = Some(item.id);
                        break;
                    }
                    item.beat_position += delta;
                    moved.insert(item.id, delta);
                }
            }
            RipplePolicy::RippleRightAll => {
                if let Some(pin) = candidate.iter().skip(idx + 1).find(|m| m.pinned) {
                    return Err(WarpTempoError::PinnedMarkerBlocked(pin.id));
                }
                for item in candidate.iter_mut().skip(idx) {
                    item.beat_position += delta;
                    moved.insert(item.id, delta);
                }
            }
            RipplePolicy::ProportionalBetweenPins => {
                let left_anchor = match (0..idx).rev().find(|&i| candidate[i].pinned) {
                    Some(i) => i,
                    None => 0,
                };
                let right_anchor = match ((idx + 1)..candidate.len()).find(|&i| candidate[i].pinned)
                {
                    Some(i) => i,
                    None => candidate.len() - 1,
                };
                if idx == left_anchor || idx == right_anchor {
                    candidate[idx].beat_position = new_beat;
                    moved.insert(candidate[idx].id, delta);
                } else {
                    if candidate[right_anchor].pinned {
                        blocked_by_pin_id = Some(candidate[right_anchor].id);
                    }
                    let left_beat = candidate[left_anchor].beat_position;
                    let right_beat = candidate[right_anchor].beat_position;
                    if new_beat <= left_beat || new_beat >= right_beat {
                        return Err(WarpTempoError::NonMonotonicMarkers(
                            "目标拍位超出左右锁定锚点构成的区间".to_string(),
                        ));
                    }
                    let old_left_span = old_beat - left_beat;
                    let new_left_span = new_beat - left_beat;
                    for item in &mut candidate[(left_anchor + 1)..idx] {
                        let frac = (item.beat_position - left_beat) / old_left_span;
                        let updated = left_beat + frac * new_left_span;
                        let diff = updated - item.beat_position;
                        item.beat_position = updated;
                        moved.insert(item.id, diff);
                    }
                    candidate[idx].beat_position = new_beat;
                    moved.insert(candidate[idx].id, delta);
                    let old_right_span = right_beat - old_beat;
                    let new_right_span = right_beat - new_beat;
                    for item in &mut candidate[(idx + 1)..right_anchor] {
                        let frac = (right_beat - item.beat_position) / old_right_span;
                        let updated = right_beat - frac * new_right_span;
                        let diff = updated - item.beat_position;
                        item.beat_position = updated;
                        moved.insert(item.id, diff);
                    }
                }
            }
        }

        validate_markers(&candidate, &self.policy)?;
        let preview = Self {
            timebase: self.timebase,
            policy: self.policy,
            boundary_mode: self.boundary_mode,
            markers: candidate.clone(),
        };
        let report = preview.analyze_stretch_ratios(tempo_map)?;
        self.markers = candidate;
        Ok(MarkerDragOutcome {
            moved_markers: moved,
            blocked_by_pin_id,
            alerts: report.alerts,
        })
    }

    pub fn plan_beat_snap(&self, grid: &BeatSnapGrid) -> Result<BeatSnapPlan, WarpTempoError> {
        grid.validate()?;
        let mut candidate = self.markers.clone();
        let mut adjustments = Vec::with_capacity(self.markers.len());
        let mut applied_count = 0usize;
        let mut skipped_count = 0usize;
        let mut max_abs_delta_beat = 0.0f64;

        for idx in 0..candidate.len() {
            let orig = candidate[idx].beat_position;
            let marker_id = candidate[idx].id;
            if grid.respect_pinned && candidate[idx].pinned {
                skipped_count += 1;
                adjustments.push(BeatSnapAdjustment {
                    marker_id,
                    original_beat: orig,
                    snapped_beat: orig,
                    delta_beat: 0.0,
                    skipped_reason: Some("锚点已锁定，跳过节拍吸附".to_string()),
                });
                continue;
            }
            let target_grid = grid.nearest_grid_beat(orig);
            let dist = (target_grid - orig).abs();
            if dist > grid.max_snap_distance_beats {
                skipped_count += 1;
                adjustments.push(BeatSnapAdjustment {
                    marker_id,
                    original_beat: orig,
                    snapped_beat: orig,
                    delta_beat: 0.0,
                    skipped_reason: Some(format!(
                        "距最近网格 {dist:.4} 拍，超过最大吸附半径 {:.4} 拍",
                        grid.max_snap_distance_beats
                    )),
                });
                continue;
            }
            let proposed = orig + (target_grid - orig) * grid.strength;
            let min_allowed = if idx > 0 {
                candidate[idx - 1].beat_position + self.policy.min_beat_gap
            } else {
                0.0
            };
            let max_allowed = if idx + 1 < candidate.len() {
                let next_beat = candidate[idx + 1].beat_position;
                if grid.respect_pinned && candidate[idx + 1].pinned {
                    next_beat - self.policy.min_beat_gap
                } else {
                    let next_grid = grid.nearest_grid_beat(next_beat);
                    let next_est = if (next_grid - next_beat).abs() <= grid.max_snap_distance_beats
                    {
                        next_beat + (next_grid - next_beat) * grid.strength
                    } else {
                        next_beat
                    };
                    next_est.min(next_beat) - self.policy.min_beat_gap
                }
            } else {
                f64::INFINITY
            };
            if proposed < min_allowed || proposed > max_allowed {
                skipped_count += 1;
                adjustments.push(BeatSnapAdjustment {
                    marker_id,
                    original_beat: orig,
                    snapped_beat: orig,
                    delta_beat: 0.0,
                    skipped_reason: Some("吸附后将违反相邻锚点最小拍位间隔保护".to_string()),
                });
                continue;
            }
            let delta = proposed - orig;
            candidate[idx].beat_position = proposed;
            if delta.abs() > max_abs_delta_beat {
                max_abs_delta_beat = delta.abs();
            }
            applied_count += 1;
            adjustments.push(BeatSnapAdjustment {
                marker_id,
                original_beat: orig,
                snapped_beat: proposed,
                delta_beat: delta,
                skipped_reason: None,
            });
        }

        let resulting_track = Self::new(self.timebase, self.policy, self.boundary_mode, candidate)?;
        Ok(BeatSnapPlan {
            adjustments,
            applied_count,
            skipped_count,
            max_abs_delta_beat,
            resulting_track,
        })
    }
}

fn validate_markers(
    markers: &[WarpMarker],
    policy: &WarpSpacingPolicy,
) -> Result<(), WarpTempoError> {
    if markers.len() < 2 {
        return Err(WarpTempoError::InsufficientMarkers(markers.len()));
    }
    let mut seen_ids = BTreeSet::new();
    for marker in markers {
        if !seen_ids.insert(marker.id) {
            return Err(WarpTempoError::DuplicateMarkerId(marker.id));
        }
        if !marker.source_sample.is_finite() || marker.source_sample < 0.0 {
            return Err(WarpTempoError::InvalidMarker(format!(
                "锚点 {} 源采样位置无效：{}",
                marker.id, marker.source_sample
            )));
        }
        if !marker.beat_position.is_finite() || marker.beat_position < 0.0 {
            return Err(WarpTempoError::InvalidMarker(format!(
                "锚点 {} 拍位无效：{}",
                marker.id, marker.beat_position
            )));
        }
    }
    for pair in markers.windows(2) {
        let a = &pair[0];
        let b = &pair[1];
        let ds = b.source_sample - a.source_sample;
        let db = b.beat_position - a.beat_position;
        if ds <= 0.0 {
            return Err(WarpTempoError::NonMonotonicMarkers(format!(
                "锚点 {} 到 {} 的源采样位置未严格递增（{} -> {}）",
                a.id, b.id, a.source_sample, b.source_sample
            )));
        }
        if db <= 0.0 {
            return Err(WarpTempoError::NonMonotonicMarkers(format!(
                "锚点 {} 到 {} 的音乐拍位未严格递增（{} -> {}）",
                a.id, b.id, a.beat_position, b.beat_position
            )));
        }
        if ds < policy.min_source_sample_gap {
            return Err(WarpTempoError::MinimumGapViolated(format!(
                "锚点 {} 到 {} 源采样间隔 {ds:.3} 小于最小保护阈值 {:.3}",
                a.id, b.id, policy.min_source_sample_gap
            )));
        }
        if db < policy.min_beat_gap {
            return Err(WarpTempoError::MinimumGapViolated(format!(
                "锚点 {} 到 {} 拍位间隔 {db:.6} 小于最小保护阈值 {:.6}",
                a.id, b.id, policy.min_beat_gap
            )));
        }
    }
    Ok(())
}

fn find_marker_segment_by_sample(markers: &[WarpMarker], sample: f64) -> usize {
    let mut lo = 0usize;
    let mut hi = markers.len() - 1;
    while lo + 1 < hi {
        let mid = lo + (hi - lo) / 2;
        if markers[mid].source_sample <= sample {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    lo
}

fn find_marker_segment_by_beat(markers: &[WarpMarker], beat: f64) -> usize {
    let mut lo = 0usize;
    let mut hi = markers.len() - 1;
    while lo + 1 < hi {
        let mid = lo + (hi - lo) / 2;
        if markers[mid].beat_position <= beat {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    lo
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TimingAuditThresholds {
    pub max_sample_roundtrip_error: f64,
    pub max_beat_roundtrip_error: f64,
    pub max_time_error_ms: f64,
}

impl Default for TimingAuditThresholds {
    fn default() -> Self {
        Self {
            max_sample_roundtrip_error: 1.0e-6,
            max_beat_roundtrip_error: 1.0e-8,
            max_time_error_ms: 1.0e-4,
        }
    }
}

impl TimingAuditThresholds {
    pub fn validate(&self) -> Result<(), WarpTempoError> {
        if !self.max_sample_roundtrip_error.is_finite() || self.max_sample_roundtrip_error <= 0.0 {
            return Err(WarpTempoError::InvalidAuditConfig(
                "最大采样往返误差阈值必须为大于 0 的有限值".to_string(),
            ));
        }
        if !self.max_beat_roundtrip_error.is_finite() || self.max_beat_roundtrip_error <= 0.0 {
            return Err(WarpTempoError::InvalidAuditConfig(
                "最大拍位往返误差阈值必须为大于 0 的有限值".to_string(),
            ));
        }
        if !self.max_time_error_ms.is_finite() || self.max_time_error_ms <= 0.0 {
            return Err(WarpTempoError::InvalidAuditConfig(
                "最大毫秒时间误差阈值必须为大于 0 的有限值".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TimingAuditProbe {
    pub probe_index: usize,
    pub source_sample: f64,
    pub mapped_beat: f64,
    pub roundtrip_source_sample: f64,
    pub sample_roundtrip_error: f64,
    pub mapped_seconds: f64,
    pub roundtrip_beat_via_tempo: f64,
    pub beat_roundtrip_error: f64,
    pub time_error_ms: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TimingErrorAuditReport {
    pub probe_count: usize,
    pub max_sample_roundtrip_error: f64,
    pub rms_sample_roundtrip_error: f64,
    pub max_beat_roundtrip_error: f64,
    pub rms_beat_roundtrip_error: f64,
    pub max_time_error_ms: f64,
    pub passed: bool,
    pub violations: Vec<String>,
    pub probes: Vec<TimingAuditProbe>,
    pub deterministic_digest: u64,
}

pub fn audit_timing_accuracy(
    track: &WarpMarkerTrack,
    tempo_map: &TempoMap,
    probe_count: usize,
    thresholds: &TimingAuditThresholds,
) -> Result<TimingErrorAuditReport, WarpTempoError> {
    if probe_count < 2 {
        return Err(WarpTempoError::InvalidAuditConfig(format!(
            "审计采样点数量至少为 2，当前为 {probe_count}"
        )));
    }
    thresholds.validate()?;
    let markers = track.markers();
    let start_sample = markers[0].source_sample;
    let end_sample = markers[markers.len() - 1].source_sample;

    let mut probes = Vec::with_capacity(probe_count);
    let mut max_sample_err = 0.0f64;
    let mut sum_sq_sample_err = 0.0f64;
    let mut max_beat_err = 0.0f64;
    let mut sum_sq_beat_err = 0.0f64;
    let mut max_time_err_ms = 0.0f64;
    let mut digest = FNV_OFFSET_BASIS;

    digest = fnv_mix_u64(digest, markers.len() as u64);
    digest = fnv_mix_u64(digest, tempo_map.points().len() as u64);
    digest = fnv_mix_u64(digest, probe_count as u64);

    for idx in 0..probe_count {
        let ratio = (idx as f64) / ((probe_count - 1) as f64);
        let sample = start_sample + ratio * (end_sample - start_sample);
        let beat = track.source_sample_to_beat(sample)?;
        let rt_sample = track.beat_to_source_sample(beat)?;
        let sample_err = (rt_sample - sample).abs();

        let seconds = tempo_map.beat_to_seconds(beat)?;
        let rt_beat = tempo_map.seconds_to_beat(seconds)?;
        let beat_err = (rt_beat - beat).abs();
        let rt_seconds = tempo_map.beat_to_seconds(rt_beat)?;
        let time_err_ms = (rt_seconds - seconds).abs() * 1000.0;

        if sample_err > max_sample_err {
            max_sample_err = sample_err;
        }
        if beat_err > max_beat_err {
            max_beat_err = beat_err;
        }
        if time_err_ms > max_time_err_ms {
            max_time_err_ms = time_err_ms;
        }
        sum_sq_sample_err += sample_err * sample_err;
        sum_sq_beat_err += beat_err * beat_err;

        digest = fnv_mix_u64(digest, quantize_f64(sample, 1.0e3));
        digest = fnv_mix_u64(digest, quantize_f64(beat, 1.0e6));
        digest = fnv_mix_u64(digest, quantize_f64(seconds, 1.0e6));

        probes.push(TimingAuditProbe {
            probe_index: idx,
            source_sample: sample,
            mapped_beat: beat,
            roundtrip_source_sample: rt_sample,
            sample_roundtrip_error: sample_err,
            mapped_seconds: seconds,
            roundtrip_beat_via_tempo: rt_beat,
            beat_roundtrip_error: beat_err,
            time_error_ms: time_err_ms,
        });
    }

    let rms_sample_err = (sum_sq_sample_err / (probe_count as f64)).sqrt();
    let rms_beat_err = (sum_sq_beat_err / (probe_count as f64)).sqrt();

    let mut violations = Vec::new();
    if max_sample_err > thresholds.max_sample_roundtrip_error {
        violations.push(format!(
            "最大采样往返误差 {:.3e} 超过阈值 {:.3e}",
            max_sample_err, thresholds.max_sample_roundtrip_error
        ));
    }
    if max_beat_err > thresholds.max_beat_roundtrip_error {
        violations.push(format!(
            "最大拍位往返误差 {:.3e} 超过阈值 {:.3e}",
            max_beat_err, thresholds.max_beat_roundtrip_error
        ));
    }
    if max_time_err_ms > thresholds.max_time_error_ms {
        violations.push(format!(
            "最大毫秒时间误差 {:.3e} ms 超过阈值 {:.3e} ms",
            max_time_err_ms, thresholds.max_time_error_ms
        ));
    }

    Ok(TimingErrorAuditReport {
        probe_count,
        max_sample_roundtrip_error: max_sample_err,
        rms_sample_roundtrip_error: rms_sample_err,
        max_beat_roundtrip_error: max_beat_err,
        rms_beat_roundtrip_error: rms_beat_err,
        max_time_error_ms: max_time_err_ms,
        passed: violations.is_empty(),
        violations,
        probes,
        deterministic_digest: digest,
    })
}

fn fnv_mix_u64(mut hash: u64, value: u64) -> u64 {
    for byte in value.to_le_bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

fn quantize_f64(value: f64, scale: f64) -> u64 {
    let scaled = (value * scale).round();
    if scaled <= 0.0 { 0 } else { scaled as u64 }
}

#[cfg(test)]
mod tests;
