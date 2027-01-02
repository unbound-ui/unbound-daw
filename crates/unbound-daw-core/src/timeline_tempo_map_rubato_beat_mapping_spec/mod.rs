use std::collections::BTreeMap;
use std::fmt;

const MIN_PPQ: u32 = 24;
const MAX_PPQ: u32 = 96_000;
const MIN_SAMPLE_RATE: u32 = 8_000;
const MAX_SAMPLE_RATE: u32 = 768_000;
const MIN_SAFE_BPM: f64 = 10.0;
const MAX_SAFE_BPM: f64 = 480.0;
const DEFAULT_MAX_BPM_JUMP_RATIO: f64 = 2.5;
const DEFAULT_MAX_BPM_DELTA_PER_BEAT: f64 = 120.0;
const LINEAR_EPSILON: f64 = 1e-9;
const BEZIER_INTEGRATION_STEPS: usize = 64;
const INVERSE_MAX_ITER: usize = 80;
const INVERSE_TOLERANCE: f64 = 1e-11;
const MIN_REGION_DURATION_SEC: f64 = 0.001;
const MIN_REGION_DURATION_TICKS: i64 = 1;
const SECONDS_PER_MINUTE: f64 = 60.0;
const MILLISECONDS_PER_SECOND: f64 = 1000.0;

#[derive(Debug, Clone, PartialEq)]
pub enum RubatoMappingError {
    InvalidSampleRate {
        rate: u32,
    },
    InvalidBpm {
        bpm: f64,
    },
    InvalidTimeSignature {
        numerator: u8,
        denominator: u8,
    },
    InvalidBarBeatPosition {
        bar: u32,
        beat: u32,
    },
    InvalidRampControlPoint {
        u: f64,
        v: f64,
    },
    DuplicateAnchorId {
        id: u64,
    },
    NonMonotonicAnchorSequence {
        index: usize,
    },
    BpmJumpClampViolation {
        segment_index: usize,
        prev_bpm: f64,
        next_bpm: f64,
    },
    EmptyTempoMap,
    ProtectedRegionConflict {
        region_id: u64,
        detail: String,
    },
    Validation {
        detail: String,
    },
}

impl fmt::Display for RubatoMappingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { rate } => write!(f, "采样率无效：{rate}"),
            Self::InvalidBpm { bpm } => write!(f, "速度值无效：{bpm:.4}"),
            Self::InvalidTimeSignature {
                numerator,
                denominator,
            } => write!(f, "拍号无效：{numerator}/{denominator}"),
            Self::InvalidBarBeatPosition { bar, beat } => {
                write!(f, "小节或拍位置无效：{bar}:{beat}")
            }
            Self::InvalidRampControlPoint { u, v } => {
                write!(f, "贝塞尔控制点越界：({u:.4}, {v:.4})")
            }
            Self::DuplicateAnchorId { id } => write!(f, "自由速度锚点编号重复：{id}"),
            Self::NonMonotonicAnchorSequence { index } => {
                write!(f, "锚点序列在索引 {index} 处不单调")
            }
            Self::BpmJumpClampViolation {
                segment_index,
                prev_bpm,
                next_bpm,
            } => write!(
                f,
                "第 {segment_index} 段速度突变超限：{prev_bpm:.2}->{next_bpm:.2}"
            ),
            Self::EmptyTempoMap => write!(f, "速度图不能为空"),
            Self::ProtectedRegionConflict { region_id, detail } => {
                write!(f, "受保护区域 {region_id} 冲突：{detail}")
            }
            Self::Validation { detail } => write!(f, "{detail}"),
        }
    }
}

impl std::error::Error for RubatoMappingError {}

fn push_conflict(conflicts: &mut Vec<RetimeConflict>, region_id: RegionId, message: String) {
    conflicts.push(RetimeConflict { region_id, message });
}

fn val_err(detail: String) -> RubatoMappingError {
    RubatoMappingError::Validation { detail }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AnchorId(pub u64);
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RegionId(pub u64);

fn check_non_neg(value: i64, field: &str) -> Result<i64, RubatoMappingError> {
    if value < 0 {
        return Err(val_err(format!(
            "刻度字段 {} 不允许为负：{value}",
            field.to_string()
        )));
    }
    Ok(value)
}

fn check_time(value: f64, field: &str) -> Result<f64, RubatoMappingError> {
    if !value.is_finite() {
        return Err(val_err(format!(
            "字段 {} 包含非有限数值",
            field.to_string(),
        )));
    }
    if value < 0.0 {
        return Err(val_err(format!(
            "时间字段 {} 不允许为负：{value}",
            field.to_string()
        )));
    }
    Ok(value)
}

fn validate_sample_rate(rate: u32) -> Result<(), RubatoMappingError> {
    if !(MIN_SAMPLE_RATE..=MAX_SAMPLE_RATE).contains(&rate) {
        return Err(RubatoMappingError::InvalidSampleRate { rate });
    }
    Ok(())
}

fn validate_bpm(bpm: f64) -> Result<(), RubatoMappingError> {
    if !bpm.is_finite() {
        return Err(val_err(format!(
            "字段 {} 包含非有限数值",
            "速度值".to_string(),
        )));
    }
    if !(MIN_SAFE_BPM..=MAX_SAFE_BPM).contains(&bpm) {
        return Err(RubatoMappingError::InvalidBpm { bpm });
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MusicalPosition {
    pub bar: u32,
    pub beat: u32,
    pub tick_in_beat: u32,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeSignature {
    pub numerator: u8,
    pub denominator: u8,
}

impl TimeSignature {
    pub fn new(numerator: u8, denominator: u8) -> Result<Self, RubatoMappingError> {
        if numerator == 0 || numerator > 64 || !matches!(denominator, 1 | 2 | 4 | 8 | 16 | 32) {
            return Err(RubatoMappingError::InvalidTimeSignature {
                numerator,
                denominator,
            });
        }
        Ok(Self {
            numerator,
            denominator,
        })
    }
    pub fn common_time() -> Self {
        Self {
            numerator: 4,
            denominator: 4,
        }
    }
    pub fn waltz_time() -> Self {
        Self {
            numerator: 3,
            denominator: 4,
        }
    }
    pub fn ticks_per_beat(self, ppq: u32) -> i64 {
        ((u64::from(ppq) * 4) / u64::from(self.denominator)).max(1) as i64
    }
    pub fn ticks_per_bar(self, ppq: u32) -> i64 {
        self.ticks_per_beat(ppq) * i64::from(self.numerator)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeSignatureEvent {
    pub start_bar: u32,
    pub start_tick: i64,
    pub signature: TimeSignature,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MusicalGrid {
    ppq: u32,
    events: BTreeMap<i64, TimeSignatureEvent>,
}

impl MusicalGrid {
    pub fn new(ppq: u32, initial_signature: TimeSignature) -> Result<Self, RubatoMappingError> {
        if !(MIN_PPQ..=MAX_PPQ).contains(&ppq) {
            return Err(val_err(format!("每拍刻度数无效：{ppq}")));
        }
        let mut events = BTreeMap::new();
        events.insert(
            0,
            TimeSignatureEvent {
                start_bar: 1,
                start_tick: 0,
                signature: initial_signature,
            },
        );
        Ok(Self { ppq, events })
    }

    pub fn add_time_signature_at_bar(
        &mut self,
        bar: u32,
        signature: TimeSignature,
    ) -> Result<i64, RubatoMappingError> {
        if bar == 0 {
            return Err(RubatoMappingError::InvalidBarBeatPosition { bar, beat: 1 });
        }
        let start_tick = self.bar_beat_to_tick(bar, 1, 0)?;
        if self.events.contains_key(&start_tick) {
            return Err(val_err(format!("刻度 {} 已存在拍号事件", start_tick)));
        }
        self.events.insert(
            start_tick,
            TimeSignatureEvent {
                start_bar: bar,
                start_tick,
                signature,
            },
        );
        let mut rebuilt = BTreeMap::new();
        let (mut cur_bar, mut prev_tick, mut prev_sig, mut first) =
            (1u32, 0i64, TimeSignature::common_time(), true);
        for (&tick, ev) in &self.events {
            if !first {
                cur_bar = cur_bar.saturating_add(
                    (tick.saturating_sub(prev_tick) / prev_sig.ticks_per_bar(self.ppq)) as u32,
                );
            }
            rebuilt.insert(
                tick,
                TimeSignatureEvent {
                    start_bar: cur_bar,
                    start_tick: tick,
                    signature: ev.signature,
                },
            );
            prev_tick = tick;
            prev_sig = ev.signature;
            first = false;
        }
        self.events = rebuilt;
        Ok(start_tick)
    }

    pub fn signature_at_tick(&self, tick: i64) -> Result<TimeSignatureEvent, RubatoMappingError> {
        let _ = check_non_neg(tick, "拍号查询刻度")?;
        self.events
            .range(..=tick)
            .next_back()
            .map(|(_, ev)| *ev)
            .ok_or(val_err(format!("刻度 {tick} 超出速度图范围")))
    }

    pub fn bar_beat_to_tick(
        &self,
        bar: u32,
        beat: u32,
        tick_in_beat: u32,
    ) -> Result<i64, RubatoMappingError> {
        if bar == 0 || beat == 0 {
            return Err(RubatoMappingError::InvalidBarBeatPosition { bar, beat });
        }
        let ev = self
            .events
            .values()
            .take_while(|e| e.start_bar <= bar)
            .last()
            .ok_or(RubatoMappingError::InvalidBarBeatPosition { bar, beat })?;
        let beat_ticks = ev.signature.ticks_per_beat(self.ppq);
        if beat > u32::from(ev.signature.numerator) || i64::from(tick_in_beat) >= beat_ticks {
            return Err(RubatoMappingError::InvalidBarBeatPosition { bar, beat });
        }
        Ok(ev.start_tick
            + i64::from(bar - ev.start_bar) * ev.signature.ticks_per_bar(self.ppq)
            + i64::from(beat - 1) * beat_ticks
            + i64::from(tick_in_beat))
    }

    pub fn tick_to_bar_beat(&self, tick: i64) -> Result<MusicalPosition, RubatoMappingError> {
        let ev = self.signature_at_tick(tick)?;
        let (bt, bart, rel) = (
            ev.signature.ticks_per_beat(self.ppq),
            ev.signature.ticks_per_bar(self.ppq),
            tick - ev.start_tick,
        );
        Ok(MusicalPosition {
            bar: ev.start_bar + (rel / bart) as u32,
            beat: 1 + ((rel % bart) / bt) as u32,
            tick_in_beat: ((rel % bart) % bt) as u32,
        })
    }

    pub fn subdivision_ticks(
        &self,
        tick: i64,
        subdivision: SnapSubdivision,
    ) -> Result<i64, RubatoMappingError> {
        let ev = self.signature_at_tick(tick)?;
        let bt = ev.signature.ticks_per_beat(self.ppq);
        Ok(match subdivision {
            SnapSubdivision::Bar => ev.signature.ticks_per_bar(self.ppq),
            SnapSubdivision::Beat => bt,
            SnapSubdivision::HalfBeat => (bt / 2).max(1),
            SnapSubdivision::QuarterBeat => (bt / 4).max(1),
            SnapSubdivision::EighthBeat => (bt / 8).max(1),
            SnapSubdivision::SixteenthBeat => (bt / 16).max(1),
            SnapSubdivision::TripletBeat => (bt / 3).max(1),
        })
    }

    pub fn snap_tick_to_subdivision(
        &self,
        tick: i64,
        subdivision: SnapSubdivision,
    ) -> Result<i64, RubatoMappingError> {
        let ev = self.signature_at_tick(tick)?;
        let step = self.subdivision_ticks(tick, subdivision)?;
        Ok(
            (ev.start_tick + ((tick - ev.start_tick) as f64 / step as f64).round() as i64 * step)
                .max(0),
        )
    }

    pub fn beat_grid_ticks_in_range(
        &self,
        start_tick: i64,
        end_tick: i64,
        subdivision: SnapSubdivision,
    ) -> Result<Vec<i64>, RubatoMappingError> {
        if start_tick < 0 || end_tick < start_tick {
            return Err(val_err(format!(
                "第 {} 段区间无效：{start_tick}..{end_tick}",
                0
            )));
        }
        let (mut ticks, mut cursor) = (Vec::new(), start_tick);
        while cursor <= end_tick {
            let snapped = self.snap_tick_to_subdivision(cursor, subdivision)?;
            if snapped >= start_tick && snapped <= end_tick && ticks.last() != Some(&snapped) {
                ticks.push(snapped);
            }
            let next = cursor.saturating_add(self.subdivision_ticks(cursor, subdivision)?);
            if next <= cursor {
                break;
            }
            cursor = next;
        }
        Ok(ticks)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SnapSubdivision {
    Bar,
    Beat,
    HalfBeat,
    QuarterBeat,
    EighthBeat,
    SixteenthBeat,
    TripletBeat,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RampKind {
    Step,
    Linear,
    Bezier,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RampDirection {
    Steady,
    Accelerando,
    Ritardando,
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BezierControlPoints {
    pub p1_u: f64,
    pub p1_v: f64,
    pub p2_u: f64,
    pub p2_v: f64,
}

impl BezierControlPoints {
    pub fn ease_in_out() -> Self {
        Self {
            p1_u: 0.42,
            p1_v: 0.0,
            p2_u: 0.58,
            p2_v: 1.0,
        }
    }
    pub fn smooth_accel() -> Self {
        Self {
            p1_u: 0.65,
            p1_v: 0.1,
            p2_u: 0.85,
            p2_v: 0.85,
        }
    }
    pub fn smooth_ritard() -> Self {
        Self {
            p1_u: 0.15,
            p1_v: 0.25,
            p2_u: 0.35,
            p2_v: 0.95,
        }
    }

    pub fn new(p1_u: f64, p1_v: f64, p2_u: f64, p2_v: f64) -> Result<Self, RubatoMappingError> {
        let ctrl = Self {
            p1_u,
            p1_v,
            p2_u,
            p2_v,
        };
        ctrl.validate()?;
        Ok(ctrl)
    }

    pub fn validate(&self) -> Result<(), RubatoMappingError> {
        for &(u, v) in &[(self.p1_u, self.p1_v), (self.p2_u, self.p2_v)] {
            if !u.is_finite() || !v.is_finite() {
                return Err(val_err(format!(
                    "字段 {} 包含非有限数值",
                    "贝塞尔控制点".to_string(),
                )));
            }
            if !(0.0..=1.0).contains(&u) || !(0.0..=1.0).contains(&v) {
                return Err(RubatoMappingError::InvalidRampControlPoint { u, v });
            }
        }
        let mut prev_u = -1.0;
        for idx in 0..=64usize {
            let curr_u = self.eval_u((idx as f64) / 64.0);
            if curr_u < prev_u {
                return Err(val_err(format!("贝塞尔曲线在采样 {} 处不单调", idx)));
            }
            prev_u = curr_u;
        }
        Ok(())
    }

    pub fn eval_u(&self, t: f64) -> f64 {
        let inv = 1.0 - t;
        3.0 * inv * inv * t * self.p1_u + 3.0 * inv * t * t * self.p2_u + t * t * t
    }
    pub fn eval_v(&self, t: f64) -> f64 {
        let inv = 1.0 - t;
        3.0 * inv * inv * t * self.p1_v + 3.0 * inv * t * t * self.p2_v + t * t * t
    }

    pub fn eval_v_at_u(&self, u: f64) -> f64 {
        let target = u.clamp(0.0, 1.0);
        if target <= 0.0 || target >= 1.0 {
            return target;
        }
        let (mut low, mut high) = (0.0, 1.0);
        for _ in 0..60 {
            let mid = 0.5 * (low + high);
            let mu = self.eval_u(mid);
            if (mu - target).abs() <= INVERSE_TOLERANCE {
                return self.eval_v(mid);
            }
            if mu < target {
                low = mid;
            } else {
                high = mid;
            }
        }
        self.eval_v(0.5 * (low + high))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BpmClampPolicy {
    pub min_bpm: f64,
    pub max_bpm: f64,
    pub max_jump_ratio: f64,
    pub max_delta_per_beat: f64,
    pub auto_clamp: bool,
}

impl BpmClampPolicy {
    pub fn standard() -> Self {
        Self {
            min_bpm: MIN_SAFE_BPM,
            max_bpm: MAX_SAFE_BPM,
            max_jump_ratio: DEFAULT_MAX_BPM_JUMP_RATIO,
            max_delta_per_beat: DEFAULT_MAX_BPM_DELTA_PER_BEAT,
            auto_clamp: true,
        }
    }
    pub fn strict() -> Self {
        Self {
            min_bpm: 20.0,
            max_bpm: 360.0,
            max_jump_ratio: 1.8,
            max_delta_per_beat: 60.0,
            auto_clamp: false,
        }
    }

    pub fn validate(&self) -> Result<(), RubatoMappingError> {
        if !self.min_bpm.is_finite()
            || !self.max_bpm.is_finite()
            || self.min_bpm < MIN_SAFE_BPM
            || self.max_bpm > MAX_SAFE_BPM
            || self.min_bpm > self.max_bpm
        {
            return Err(RubatoMappingError::InvalidBpm { bpm: self.min_bpm });
        }
        if !self.max_jump_ratio.is_finite() || self.max_jump_ratio < 1.0 {
            return Err(val_err(format!(
                "吸附参数 {} 无效：{:.4}",
                "最大速度跳转倍率".to_string(),
                self.max_jump_ratio,
            )));
        }
        if !self.max_delta_per_beat.is_finite() || self.max_delta_per_beat <= 0.0 {
            return Err(val_err(format!(
                "吸附参数 {} 无效：{:.4}",
                "每拍最大速度斜率".to_string(),
                self.max_delta_per_beat,
            )));
        }
        Ok(())
    }

    pub fn apply_to_bpm(
        &self,
        segment_index: usize,
        prev_bpm: Option<f64>,
        requested_bpm: f64,
        span_beats: f64,
        records: &mut Vec<String>,
    ) -> Result<f64, RubatoMappingError> {
        if !requested_bpm.is_finite() {
            return Err(val_err(format!(
                "字段 {} 包含非有限数值",
                "目标速度".to_string(),
            )));
        }
        let mut applied = requested_bpm;
        if applied < self.min_bpm || applied > self.max_bpm {
            if !self.auto_clamp {
                return Err(RubatoMappingError::InvalidBpm { bpm: applied });
            }
            let clamped = applied.clamp(self.min_bpm, self.max_bpm);
            records.push(format!("段{}: {}", segment_index, "速度超出安全绝对范围"));
            applied = clamped;
        }
        if let Some(prev) = prev_bpm {
            let (low, high) = (
                (prev / self.max_jump_ratio).max(self.min_bpm),
                (prev * self.max_jump_ratio).min(self.max_bpm),
            );
            if applied < low || applied > high {
                if !self.auto_clamp {
                    return Err(RubatoMappingError::BpmJumpClampViolation {
                        segment_index,
                        prev_bpm: prev,
                        next_bpm: applied,
                    });
                }
                let clamped = applied.clamp(low, high);
                records.push(format!("段{}: {}", segment_index, "速度突变倍率超限"));
                applied = clamped;
            }
            if span_beats > LINEAR_EPSILON
                && (applied - prev).abs() / span_beats > self.max_delta_per_beat
            {
                let slope = (applied - prev).abs() / span_beats;
                if !self.auto_clamp {
                    return Err(val_err(format!(
                        "第 {segment_index} 段速度斜率超限：{:.2}",
                        slope
                    )));
                }
                let cap = self.max_delta_per_beat * span_beats;
                let clamped = if applied > prev {
                    (prev + cap).min(self.max_bpm)
                } else {
                    (prev - cap).max(self.min_bpm)
                };
                records.push(format!("段{}: {}", segment_index, "每拍速度变化斜率超限"));
                applied = clamped;
            }
        }
        Ok(applied)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TempoRampSegment {
    pub index: usize,
    pub start_tick: i64,
    pub end_tick: i64,
    pub start_sec: f64,
    pub start_bpm: f64,
    pub end_bpm: f64,
    pub kind: RampKind,
    pub bezier: Option<BezierControlPoints>,
}

impl TempoRampSegment {
    pub fn validate(&self) -> Result<(), RubatoMappingError> {
        if self.start_tick < 0 || self.end_tick <= self.start_tick {
            return Err(val_err(format!(
                "第 {} 段区间无效：{}..{}",
                self.index, self.start_tick, self.end_tick,
            )));
        }
        let _ = check_time(self.start_sec, "速度段起始时间")?;
        validate_bpm(self.start_bpm)?;
        validate_bpm(self.end_bpm)?;
        if matches!(self.kind, RampKind::Bezier) {
            self.bezier
                .unwrap_or_else(BezierControlPoints::ease_in_out)
                .validate()?;
        }
        Ok(())
    }

    pub fn direction(&self) -> RampDirection {
        if matches!(self.kind, RampKind::Step) || (self.end_bpm - self.start_bpm).abs() < 1e-6 {
            RampDirection::Steady
        } else if self.end_bpm > self.start_bpm {
            RampDirection::Accelerando
        } else {
            RampDirection::Ritardando
        }
    }

    pub fn instantaneous_bpm_at_u(&self, u: f64) -> f64 {
        let cu = u.clamp(0.0, 1.0);
        match self.kind {
            RampKind::Step => self.start_bpm,
            RampKind::Linear => self.start_bpm + (self.end_bpm - self.start_bpm) * cu,
            RampKind::Bezier => {
                self.start_bpm
                    + (self.end_bpm - self.start_bpm)
                        * self
                            .bezier
                            .unwrap_or_else(BezierControlPoints::ease_in_out)
                            .eval_v_at_u(cu)
            }
        }
    }

    pub fn instantaneous_bpm_at_tick(&self, tick: f64) -> f64 {
        let len = (self.end_tick - self.start_tick) as f64;
        if len <= 0.0 {
            self.start_bpm
        } else {
            self.instantaneous_bpm_at_u((tick - self.start_tick as f64) / len)
        }
    }

    pub fn elapsed_seconds_at_u(&self, u: f64, ppq: u32) -> f64 {
        let cu = u.clamp(0.0, 1.0);
        if cu <= 0.0 {
            return 0.0;
        }
        let factor = SECONDS_PER_MINUTE * (self.end_tick - self.start_tick) as f64 / f64::from(ppq);
        match self.kind {
            RampKind::Step => factor * cu / self.start_bpm,
            RampKind::Linear => {
                let d = self.end_bpm - self.start_bpm;
                if d.abs() < LINEAR_EPSILON {
                    factor * cu / self.start_bpm
                } else {
                    factor / d * ((self.start_bpm + d * cu) / self.start_bpm).ln()
                }
            }
            RampKind::Bezier => {
                let h = cu / (BEZIER_INTEGRATION_STEPS as f64);
                let mut sum =
                    1.0 / self.instantaneous_bpm_at_u(0.0) + 1.0 / self.instantaneous_bpm_at_u(cu);
                for idx in 1..BEZIER_INTEGRATION_STEPS {
                    sum += (if idx % 2 == 0 { 2.0 } else { 4.0 })
                        / self.instantaneous_bpm_at_u(h * (idx as f64));
                }
                factor * (h / 3.0) * sum
            }
        }
    }

    pub fn duration_seconds(&self, ppq: u32) -> f64 {
        self.elapsed_seconds_at_u(1.0, ppq)
    }
    pub fn end_sec(&self, ppq: u32) -> f64 {
        self.start_sec + self.duration_seconds(ppq)
    }

    pub fn u_at_elapsed_seconds(
        &self,
        elapsed_sec: f64,
        ppq: u32,
    ) -> Result<f64, RubatoMappingError> {
        let total = self.duration_seconds(ppq);
        if elapsed_sec <= 0.0 {
            return Ok(0.0);
        }
        if elapsed_sec >= total {
            return Ok(1.0);
        }
        let factor = SECONDS_PER_MINUTE * (self.end_tick - self.start_tick) as f64 / f64::from(ppq);
        match self.kind {
            RampKind::Step => Ok((elapsed_sec * self.start_bpm / factor).clamp(0.0, 1.0)),
            RampKind::Linear => {
                let d = self.end_bpm - self.start_bpm;
                if d.abs() < LINEAR_EPSILON {
                    Ok((elapsed_sec * self.start_bpm / factor).clamp(0.0, 1.0))
                } else {
                    Ok(
                        ((self.start_bpm * (elapsed_sec * d / factor).exp() - self.start_bpm) / d)
                            .clamp(0.0, 1.0),
                    )
                }
            }
            RampKind::Bezier => {
                let (mut low, mut high, mut est) =
                    (0.0, 1.0, (elapsed_sec / total).clamp(0.0, 1.0));
                for _ in 0..INVERSE_MAX_ITER {
                    let f_val = self.elapsed_seconds_at_u(est, ppq) - elapsed_sec;
                    if f_val.abs() <= INVERSE_TOLERANCE {
                        return Ok(est.clamp(0.0, 1.0));
                    }
                    if f_val < 0.0 {
                        low = est;
                    } else {
                        high = est;
                    }
                    let deriv = factor / self.instantaneous_bpm_at_u(est);
                    let next = if deriv > LINEAR_EPSILON {
                        est - f_val / deriv
                    } else {
                        0.5 * (low + high)
                    };
                    est = if next > low && next < high {
                        next
                    } else {
                        0.5 * (low + high)
                    };
                }
                let residual = (self.elapsed_seconds_at_u(est, ppq) - elapsed_sec).abs();
                if residual <= 1e-6 {
                    Ok(est.clamp(0.0, 1.0))
                } else {
                    Err(val_err(format!(
                        "积分反演未收敛：目标 {:.6} 残差 {residual:.3e}",
                        elapsed_sec
                    )))
                }
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnchorLockState {
    Unlocked,
    Pinned,
    Reference,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnchorSource {
    ManualTap,
    TransientAnalysis,
    MidiPerformance,
    ImportedWarpMarker,
}
#[derive(Debug, Clone, PartialEq)]
pub struct RubatoAnchor {
    pub id: AnchorId,
    pub tick: i64,
    pub seconds: f64,
    pub confidence: f64,
    pub lock_state: AnchorLockState,
    pub source: AnchorSource,
}

impl RubatoAnchor {
    pub fn new(
        id: AnchorId,
        tick: i64,
        seconds: f64,
        confidence: f64,
        lock_state: AnchorLockState,
        source: AnchorSource,
        _label: impl Into<String>,
    ) -> Result<Self, RubatoMappingError> {
        let _ = check_non_neg(tick, "锚点刻度")?;
        let _ = check_time(seconds, "锚点时间")?;
        if !confidence.is_finite() || !(0.0..=1.0).contains(&confidence) {
            return Err(val_err(format!(
                "吸附参数 {} 无效：{:.4}",
                "锚点置信度".to_string(),
                confidence,
            )));
        }
        Ok(Self {
            id,
            tick,
            seconds,
            confidence,
            lock_state,
            source,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AnchorAlignmentReport {
    pub total_anchors: usize,
    pub max_abs_error_ms: f64,
    pub rms_error_ms: f64,
}
#[derive(Debug, Clone, PartialEq, Default)]
pub struct AnchorSet {
    anchors: BTreeMap<AnchorId, RubatoAnchor>,
}

impl AnchorSet {
    pub fn new() -> Self {
        Self {
            anchors: BTreeMap::new(),
        }
    }
    pub fn get(&self, id: AnchorId) -> Option<&RubatoAnchor> {
        self.anchors.get(&id)
    }

    pub fn insert(&mut self, anchor: RubatoAnchor) -> Result<(), RubatoMappingError> {
        if self.anchors.contains_key(&anchor.id) {
            return Err(RubatoMappingError::DuplicateAnchorId { id: anchor.id.0 });
        }
        for ex in self.anchors.values() {
            if ex.tick == anchor.tick {
                return Err(val_err(format!("节拍刻度重复：{}", anchor.tick)));
            }
            if (ex.seconds - anchor.seconds).abs() < 1e-9 {
                return Err(val_err(format!("物理时间重复：{:.6}", anchor.seconds,)));
            }
        }
        self.anchors.insert(anchor.id, anchor);
        self.validate_monotonic()
    }

    pub fn update_anchor_time(
        &mut self,
        id: AnchorId,
        new_seconds: f64,
    ) -> Result<(), RubatoMappingError> {
        let _ = check_time(new_seconds, "更新后锚点时间")?;
        let previous = self
            .anchors
            .get(&id)
            .cloned()
            .ok_or(val_err(format!("未找到锚点 {}", id.0)))?;
        if matches!(previous.lock_state, AnchorLockState::Reference) {
            return Err(RubatoMappingError::ProtectedRegionConflict {
                region_id: id.0,
                detail: "参考锁定锚点禁止修改时间".to_string(),
            });
        }
        if let Some(entry) = self.anchors.get_mut(&id) {
            entry.seconds = new_seconds;
        }
        if let Err(err) = self.validate_monotonic() {
            self.anchors.insert(id, previous);
            return Err(err);
        }
        Ok(())
    }

    pub fn sorted_by_tick(&self) -> Vec<RubatoAnchor> {
        let mut items: Vec<RubatoAnchor> = self.anchors.values().cloned().collect();
        items.sort_by_key(|item| item.tick);
        items
    }

    pub fn validate_monotonic(&self) -> Result<(), RubatoMappingError> {
        let sorted = self.sorted_by_tick();
        for idx in 1..sorted.len() {
            if sorted[idx].tick <= sorted[idx - 1].tick
                || sorted[idx].seconds <= sorted[idx - 1].seconds
            {
                return Err(RubatoMappingError::NonMonotonicAnchorSequence { index: idx });
            }
        }
        Ok(())
    }

    pub fn derive_segments(
        &self,
        ppq: u32,
        ramp_kind: RampKind,
        bezier: Option<BezierControlPoints>,
        policy: &BpmClampPolicy,
    ) -> Result<(Vec<TempoRampSegment>, Vec<String>), RubatoMappingError> {
        if !(MIN_PPQ..=MAX_PPQ).contains(&ppq) {
            return Err(val_err(format!("每拍刻度数无效：{ppq}")));
        }
        policy.validate()?;
        let sorted = self.sorted_by_tick();
        if sorted.len() < 2 {
            return Err(RubatoMappingError::EmptyTempoMap);
        }
        self.validate_monotonic()?;
        let raw_bpms: Vec<f64> = (0..(sorted.len() - 1))
            .map(|i| {
                SECONDS_PER_MINUTE * ((sorted[i + 1].tick - sorted[i].tick) as f64 / f64::from(ppq))
                    / (sorted[i + 1].seconds - sorted[i].seconds)
            })
            .collect();
        let (mut records, mut segments, mut running_sec, mut prev_bpm) = (
            Vec::new(),
            Vec::with_capacity(sorted.len() - 1),
            sorted[0].seconds,
            None,
        );
        for i in 0..(sorted.len() - 1) {
            let span_beats = (sorted[i + 1].tick - sorted[i].tick) as f64 / f64::from(ppq);
            let start_bpm =
                policy.apply_to_bpm(i, prev_bpm, raw_bpms[i], span_beats, &mut records)?;
            let end_bpm = if matches!(ramp_kind, RampKind::Step) || i + 1 >= raw_bpms.len() {
                start_bpm
            } else {
                policy.apply_to_bpm(
                    i + 1,
                    Some(start_bpm),
                    raw_bpms[i + 1],
                    span_beats,
                    &mut records,
                )?
            };
            let seg = TempoRampSegment {
                index: i,
                start_tick: sorted[i].tick,
                end_tick: sorted[i + 1].tick,
                start_sec: running_sec,
                start_bpm,
                end_bpm,
                kind: ramp_kind,
                bezier: if matches!(ramp_kind, RampKind::Bezier) {
                    Some(bezier.unwrap_or_else(BezierControlPoints::ease_in_out))
                } else {
                    None
                },
            };
            seg.validate()?;
            running_sec = seg.end_sec(ppq);
            prev_bpm = Some(end_bpm);
            segments.push(seg);
        }
        Ok((segments, records))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SnapResult {
    pub snapped_frame: i64,
    pub snapped_sec: f64,
    pub target_tick: i64,
    pub delta_ms: f64,
    pub applied_strength: f64,
}
#[derive(Debug, Clone, PartialEq)]
pub struct RubatoTempoMap {
    ppq: u32,
    sample_rate: u32,
    grid: MusicalGrid,
    segments: Vec<TempoRampSegment>,
    anchors: AnchorSet,
    clamp_records: Vec<String>,
    revision: u64,
}

impl RubatoTempoMap {
    pub fn from_constant_bpm(
        bpm: f64,
        total_bars: u32,
        ppq: u32,
        sample_rate: u32,
        signature: TimeSignature,
    ) -> Result<Self, RubatoMappingError> {
        validate_sample_rate(sample_rate)?;
        validate_bpm(bpm)?;
        if total_bars == 0 {
            return Err(RubatoMappingError::InvalidBarBeatPosition { bar: 0, beat: 1 });
        }
        let seg = TempoRampSegment {
            index: 0,
            start_tick: 0,
            end_tick: i64::from(total_bars) * signature.ticks_per_bar(ppq),
            start_sec: 0.0,
            start_bpm: bpm,
            end_bpm: bpm,
            kind: RampKind::Step,
            bezier: None,
        };
        seg.validate()?;
        Ok(Self {
            ppq,
            sample_rate,
            grid: MusicalGrid::new(ppq, signature)?,
            segments: vec![seg],
            anchors: AnchorSet::new(),
            clamp_records: Vec::new(),
            revision: 1,
        })
    }

    pub fn from_segments(
        ppq: u32,
        sample_rate: u32,
        signature: TimeSignature,
        policy: BpmClampPolicy,
        raw_segments: Vec<TempoRampSegment>,
    ) -> Result<Self, RubatoMappingError> {
        validate_sample_rate(sample_rate)?;
        policy.validate()?;
        let grid = MusicalGrid::new(ppq, signature)?;
        if raw_segments.is_empty() {
            return Err(RubatoMappingError::EmptyTempoMap);
        }
        let (mut records, mut built, mut running_sec, mut prev_end, mut prev_bpm) = (
            Vec::new(),
            Vec::with_capacity(raw_segments.len()),
            raw_segments[0].start_sec.max(0.0),
            None,
            None,
        );
        for (idx, mut seg) in raw_segments.into_iter().enumerate() {
            seg.index = idx;
            if prev_end.is_some_and(|p| seg.start_tick != p) || seg.end_tick <= seg.start_tick {
                return Err(val_err(format!(
                    "第 {} 段区间无效：{}..{}",
                    idx, seg.start_tick, seg.end_tick,
                )));
            }
            let sb = (seg.end_tick - seg.start_tick) as f64 / f64::from(ppq);
            seg.start_bpm = policy.apply_to_bpm(idx, prev_bpm, seg.start_bpm, sb, &mut records)?;
            seg.end_bpm = if matches!(seg.kind, RampKind::Step) {
                seg.start_bpm
            } else {
                policy.apply_to_bpm(idx, Some(seg.start_bpm), seg.end_bpm, sb, &mut records)?
            };
            seg.start_sec = running_sec;
            seg.validate()?;
            running_sec = seg.end_sec(ppq);
            prev_end = Some(seg.end_tick);
            prev_bpm = Some(seg.end_bpm);
            built.push(seg);
        }
        Ok(Self {
            ppq,
            sample_rate,
            grid,
            segments: built,
            anchors: AnchorSet::new(),
            clamp_records: records,
            revision: 1,
        })
    }

    pub fn from_anchors(
        ppq: u32,
        sample_rate: u32,
        signature: TimeSignature,
        policy: BpmClampPolicy,
        anchors: AnchorSet,
        ramp_kind: RampKind,
        bezier: Option<BezierControlPoints>,
    ) -> Result<Self, RubatoMappingError> {
        validate_sample_rate(sample_rate)?;
        let (segments, clamp_records) = anchors.derive_segments(ppq, ramp_kind, bezier, &policy)?;
        Ok(Self {
            ppq,
            sample_rate,
            grid: MusicalGrid::new(ppq, signature)?,
            segments,
            anchors,
            clamp_records,
            revision: 1,
        })
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }
    pub fn segments(&self) -> &[TempoRampSegment] {
        &self.segments
    }
    pub fn clamp_records(&self) -> &[String] {
        &self.clamp_records
    }
    pub fn start_tick(&self) -> i64 {
        self.segments.first().map(|s| s.start_tick).unwrap_or(0)
    }
    pub fn end_tick(&self) -> i64 {
        self.segments.last().map(|s| s.end_tick).unwrap_or(0)
    }
    pub fn start_sec(&self) -> f64 {
        self.segments.first().map(|s| s.start_sec).unwrap_or(0.0)
    }
    pub fn end_sec(&self) -> f64 {
        self.segments
            .last()
            .map(|s| s.end_sec(self.ppq))
            .unwrap_or(0.0)
    }

    pub fn find_segment_for_tick(
        &self,
        tick: i64,
    ) -> Result<&TempoRampSegment, RubatoMappingError> {
        let first = self
            .segments
            .first()
            .ok_or(RubatoMappingError::EmptyTempoMap)?;
        let last = self
            .segments
            .last()
            .ok_or(RubatoMappingError::EmptyTempoMap)?;
        if tick < first.start_tick || tick > last.end_tick {
            return Err(val_err(format!("刻度 {tick} 超出速度图范围")));
        }
        self.segments
            .iter()
            .find(|s| tick >= s.start_tick && tick <= s.end_tick)
            .ok_or(val_err(format!("刻度 {tick} 超出速度图范围")))
    }

    pub fn tick_to_seconds(&self, tick: i64) -> Result<f64, RubatoMappingError> {
        let seg = self.find_segment_for_tick(tick)?;
        Ok(seg.start_sec
            + seg.elapsed_seconds_at_u(
                (tick - seg.start_tick) as f64 / (seg.end_tick - seg.start_tick) as f64,
                self.ppq,
            ))
    }

    pub fn seconds_to_tick_exact(&self, seconds: f64) -> Result<f64, RubatoMappingError> {
        let _ = check_time(seconds, "物理时间")?;
        if self.segments.is_empty() {
            return Err(RubatoMappingError::EmptyTempoMap);
        }
        if seconds <= self.start_sec() {
            return Ok(self.start_tick() as f64);
        }
        if seconds >= self.end_sec() {
            return Ok(self.end_tick() as f64);
        }
        for seg in &self.segments {
            if seconds >= seg.start_sec && seconds <= seg.end_sec(self.ppq) {
                return Ok(seg.start_tick as f64
                    + seg.u_at_elapsed_seconds(seconds - seg.start_sec, self.ppq)?
                        * (seg.end_tick - seg.start_tick) as f64);
            }
        }
        Ok(self.end_tick() as f64)
    }

    pub fn seconds_to_tick(&self, seconds: f64) -> Result<i64, RubatoMappingError> {
        Ok(self.seconds_to_tick_exact(seconds)?.round() as i64)
    }
    pub fn seconds_to_sample_frame(&self, seconds: f64) -> Result<i64, RubatoMappingError> {
        Ok((check_time(seconds, "采样换算时间")? * f64::from(self.sample_rate)).round() as i64)
    }
    pub fn sample_frame_to_seconds(&self, frame: i64) -> Result<f64, RubatoMappingError> {
        Ok(check_non_neg(frame, "采样帧")? as f64 / f64::from(self.sample_rate))
    }
    pub fn tick_to_sample_frame(&self, tick: i64) -> Result<i64, RubatoMappingError> {
        self.seconds_to_sample_frame(self.tick_to_seconds(tick)?)
    }
    pub fn sample_frame_to_tick(&self, frame: i64) -> Result<i64, RubatoMappingError> {
        self.seconds_to_tick(self.sample_frame_to_seconds(frame)?)
    }
    pub fn bpm_at_tick(&self, tick: i64) -> Result<f64, RubatoMappingError> {
        Ok(self
            .find_segment_for_tick(tick)?
            .instantaneous_bpm_at_tick(tick as f64))
    }
    pub fn bpm_at_seconds(&self, seconds: f64) -> Result<f64, RubatoMappingError> {
        let t = self.seconds_to_tick_exact(seconds)?;
        Ok(self
            .find_segment_for_tick(t.round() as i64)?
            .instantaneous_bpm_at_tick(t))
    }
    pub fn roundtrip_tick_error_ticks(&self, tick: i64) -> Result<i64, RubatoMappingError> {
        Ok((self.seconds_to_tick(self.tick_to_seconds(tick)?)? - tick).abs())
    }

    pub fn roundtrip_second_error_ms(&self, seconds: f64) -> Result<f64, RubatoMappingError> {
        let exact = self.seconds_to_tick_exact(seconds)?;
        let seg = self.find_segment_for_tick(exact.round() as i64)?;
        Ok(((seg.start_sec
            + seg.elapsed_seconds_at_u(
                (exact - seg.start_tick as f64) / (seg.end_tick - seg.start_tick) as f64,
                self.ppq,
            ))
            - seconds)
            .abs()
            * MILLISECONDS_PER_SECOND)
    }

    pub fn snap_seconds_to_grid(
        &self,
        seconds: f64,
        subdivision: SnapSubdivision,
        strength: f64,
        max_window_ms: f64,
    ) -> Result<SnapResult, RubatoMappingError> {
        let _ = check_time(seconds, "待吸附时间")?;
        if !strength.is_finite() || !(0.0..=1.0).contains(&strength) {
            return Err(val_err(format!(
                "吸附参数 {} 无效：{:.4}",
                "吸附强度".to_string(),
                strength,
            )));
        }
        if !max_window_ms.is_finite() || max_window_ms <= 0.0 {
            return Err(val_err(format!(
                "吸附参数 {} 无效：{:.4}",
                "吸附窗口毫秒".to_string(),
                max_window_ms,
            )));
        }
        let target_tick = self
            .grid
            .snap_tick_to_subdivision(self.seconds_to_tick(seconds)?, subdivision)?
            .clamp(self.start_tick(), self.end_tick());
        let grid_sec = self.tick_to_seconds(target_tick)?;
        let (snapped_sec, applied_strength) =
            if (grid_sec - seconds).abs() * MILLISECONDS_PER_SECOND <= max_window_ms {
                (seconds + (grid_sec - seconds) * strength, strength)
            } else {
                (seconds, 0.0)
            };
        Ok(SnapResult {
            snapped_frame: self.seconds_to_sample_frame(snapped_sec)?,
            snapped_sec,
            target_tick,
            delta_ms: (snapped_sec - seconds) * MILLISECONDS_PER_SECOND,
            applied_strength,
        })
    }

    pub fn snap_sample_frame_to_grid(
        &self,
        frame: i64,
        subdivision: SnapSubdivision,
        strength: f64,
        max_window_ms: f64,
    ) -> Result<SnapResult, RubatoMappingError> {
        self.snap_seconds_to_grid(
            self.sample_frame_to_seconds(frame)?,
            subdivision,
            strength,
            max_window_ms,
        )
    }

    pub fn evaluate_anchor_alignment(&self) -> Result<AnchorAlignmentReport, RubatoMappingError> {
        let sorted = self.anchors.sorted_by_tick();
        if sorted.is_empty() {
            return Ok(AnchorAlignmentReport {
                total_anchors: 0,
                max_abs_error_ms: 0.0,
                rms_error_ms: 0.0,
            });
        }
        let (mut max_abs, mut sum_sq) = (0.0f64, 0.0f64);
        for a in &sorted {
            let expected_sec = self.tick_to_seconds(a.tick)?;
            let error_ms = (expected_sec - a.seconds) * MILLISECONDS_PER_SECOND;
            max_abs = max_abs.max(error_ms.abs());
            sum_sq += error_ms * error_ms;
        }
        let n = sorted.len() as f64;
        Ok(AnchorAlignmentReport {
            total_anchors: sorted.len(),
            max_abs_error_ms: max_abs,
            rms_error_ms: (sum_sq / n).sqrt(),
        })
    }

    pub fn sample_tempo_curve(
        &self,
        start_tick: i64,
        end_tick: i64,
        steps: usize,
    ) -> Result<Vec<(i64, f64, f64)>, RubatoMappingError> {
        if steps == 0 {
            return Err(val_err(format!("批处理采样数无效：{}", steps)));
        }
        if start_tick < self.start_tick() || end_tick > self.end_tick() || end_tick < start_tick {
            return Err(val_err(format!(
                "第 {} 段区间无效：{start_tick}..{end_tick}",
                0
            )));
        }
        let mut points = Vec::with_capacity(steps + 1);
        for idx in 0..=steps {
            let tick = (start_tick as f64
                + (end_tick - start_tick) as f64 * (idx as f64 / steps as f64))
                .round() as i64;
            points.push((tick, self.tick_to_seconds(tick)?, self.bpm_at_tick(tick)?));
        }
        Ok(points)
    }

    pub fn to_canonical_digest(&self) -> String {
        format!(
            "版本={};PPQ={};采样率={};段数={};钳位={};总时长秒={:.6}",
            self.revision,
            self.ppq,
            self.sample_rate,
            self.segments.len(),
            self.clamp_records.len(),
            self.end_sec()
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RegionMediaKind {
    Audio,
    Midi,
    Automation,
    MarkerTrack,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RegionProtectionMode {
    BeatLocked,
    TimeLocked,
    AnchorPinned,
    Frozen,
}
#[derive(Debug, Clone, PartialEq)]
pub struct TimelineRegion {
    pub id: RegionId,
    pub track_id: u32,
    pub kind: RegionMediaKind,
    pub protection: RegionProtectionMode,
    pub start_tick: i64,
    pub end_tick: i64,
    pub start_sec: f64,
    pub end_sec: f64,
}

impl TimelineRegion {
    pub fn from_tempo_map(
        id: RegionId,
        track_id: u32,
        kind: RegionMediaKind,
        protection: RegionProtectionMode,
        start_tick: i64,
        end_tick: i64,
        _label: impl Into<String>,
        map: &RubatoTempoMap,
    ) -> Result<Self, RubatoMappingError> {
        if start_tick < 0 || end_tick <= start_tick {
            return Err(val_err(format!(
                "区域 {} 跨度无效：{start_tick}..{end_tick}",
                id.0
            )));
        }
        Ok(Self {
            id,
            track_id,
            kind,
            protection,
            start_tick,
            end_tick,
            start_sec: map.tick_to_seconds(start_tick)?,
            end_sec: map.tick_to_seconds(end_tick)?,
        })
    }
    pub fn duration_ticks(&self) -> i64 {
        self.end_tick - self.start_tick
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RetimedRegionDelta {
    pub region_id: RegionId,
    pub new_start_tick: i64,
    pub new_end_tick: i64,
    pub new_start_sec: f64,
    pub new_end_sec: f64,
}
#[derive(Debug, Clone, PartialEq)]
pub struct RetimeConflict {
    pub region_id: RegionId,
    pub message: String,
}
#[derive(Debug, Clone, PartialEq)]
pub struct RetimePlan {
    pub deltas: Vec<RetimedRegionDelta>,
    pub conflicts: Vec<RetimeConflict>,
    pub dry_run: bool,
}
impl RetimePlan {
    pub fn has_conflicts(&self) -> bool {
        !self.conflicts.is_empty()
    }
}
#[derive(Debug, Clone, PartialEq, Default)]
pub struct RegionRegistry {
    regions: BTreeMap<RegionId, TimelineRegion>,
}

impl RegionRegistry {
    pub fn new() -> Self {
        Self {
            regions: BTreeMap::new(),
        }
    }
    pub fn get(&self, id: RegionId) -> Option<&TimelineRegion> {
        self.regions.get(&id)
    }

    pub fn insert(&mut self, region: TimelineRegion) -> Result<(), RubatoMappingError> {
        if self.regions.contains_key(&region.id) {
            return Err(val_err(format!("区域编号重复：{}", region.id.0)));
        }
        if region.end_tick <= region.start_tick || region.end_sec <= region.start_sec {
            return Err(val_err(format!(
                "区域 {} 跨度无效：{}..{}",
                region.id.0, region.start_tick, region.end_tick,
            )));
        }
        self.regions.insert(region.id, region);
        Ok(())
    }

    pub fn plan_retime(
        &self,
        _old_map: &RubatoTempoMap,
        new_map: &RubatoTempoMap,
        dry_run: bool,
    ) -> Result<RetimePlan, RubatoMappingError> {
        let (mut deltas, mut conflicts) = (Vec::with_capacity(self.regions.len()), Vec::new());
        let mut projected: BTreeMap<u32, Vec<(RegionId, i64, i64)>> = BTreeMap::new();
        for r in self.regions.values() {
            let (ns_t, ne_t, ns_s, ne_s) = match r.protection {
                RegionProtectionMode::BeatLocked => {
                    let st = r.start_tick.clamp(new_map.start_tick(), new_map.end_tick());
                    let et = r
                        .end_tick
                        .clamp(st + MIN_REGION_DURATION_TICKS, new_map.end_tick());
                    (
                        st,
                        et,
                        new_map.tick_to_seconds(st)?,
                        new_map.tick_to_seconds(et)?,
                    )
                }
                RegionProtectionMode::TimeLocked => {
                    let ss = r.start_sec.clamp(new_map.start_sec(), new_map.end_sec());
                    let es = r
                        .end_sec
                        .clamp(ss + MIN_REGION_DURATION_SEC, new_map.end_sec());
                    let st = new_map.seconds_to_tick(ss)?;
                    (
                        st,
                        new_map
                            .seconds_to_tick(es)?
                            .max(st + MIN_REGION_DURATION_TICKS),
                        ss,
                        es,
                    )
                }
                RegionProtectionMode::AnchorPinned => {
                    let ss = r.start_sec.clamp(new_map.start_sec(), new_map.end_sec());
                    let st = new_map.seconds_to_tick(ss)?;
                    let et = (st + r.duration_ticks())
                        .clamp(st + MIN_REGION_DURATION_TICKS, new_map.end_tick());
                    (st, et, ss, new_map.tick_to_seconds(et)?)
                }
                RegionProtectionMode::Frozen => {
                    let drift_ms =
                        (new_map.tick_to_seconds(r.start_tick).unwrap_or(-1.0) - r.start_sec).abs()
                            * MILLISECONDS_PER_SECOND;
                    if drift_ms > 0.5 {
                        push_conflict(
                            &mut conflicts,
                            r.id,
                            format!("冻结区域 {} 漂移 {drift_ms:.3} 毫秒", r.id.0),
                        );
                    }
                    (r.start_tick, r.end_tick, r.start_sec, r.end_sec)
                }
            };
            projected
                .entry(r.track_id)
                .or_default()
                .push((r.id, ns_t, ne_t));
            deltas.push(RetimedRegionDelta {
                region_id: r.id,
                new_start_tick: ns_t,
                new_end_tick: ne_t,
                new_start_sec: ns_s,
                new_end_sec: ne_s,
            });
        }
        for (&track_id, list) in &mut projected {
            list.sort_by_key(|item| (item.1, item.0.0));
            for i in 1..list.len() {
                if list[i].1 < list[i - 1].2 {
                    push_conflict(
                        &mut conflicts,
                        list[i].0,
                        format!(
                            "重定时后轨道 {track_id} 重叠：{} 与 {}",
                            list[i - 1].0.0,
                            list[i].0.0
                        ),
                    );
                }
            }
        }
        Ok(RetimePlan {
            deltas,
            conflicts,
            dry_run,
        })
    }

    pub fn apply_retime_plan(
        &mut self,
        plan: &RetimePlan,
        _new_map: &RubatoTempoMap,
    ) -> Result<usize, RubatoMappingError> {
        if plan.dry_run {
            return Ok(0);
        }
        if let Some(first) = plan.conflicts.first() {
            return Err(RubatoMappingError::ProtectedRegionConflict {
                region_id: first.region_id.0,
                detail: first.message.clone(),
            });
        }
        let mut updated = 0usize;
        for d in &plan.deltas {
            if let Some(r) = self.regions.get_mut(&d.region_id) {
                (r.start_tick, r.end_tick, r.start_sec, r.end_sec) = (
                    d.new_start_tick,
                    d.new_end_tick,
                    d.new_start_sec,
                    d.new_end_sec,
                );
                updated += 1;
            }
        }
        Ok(updated)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TempoMapSnapshot {
    pub snapshot_id: u64,
    pub tempo_map: RubatoTempoMap,
    pub regions: RegionRegistry,
}
#[derive(Debug, Clone)]
pub struct RubatoSessionManager {
    active_map: RubatoTempoMap,
    regions: RegionRegistry,
    undo_stack: Vec<TempoMapSnapshot>,
    redo_stack: Vec<TempoMapSnapshot>,
    next_snapshot_id: u64,
}

impl RubatoSessionManager {
    pub fn new(initial_map: RubatoTempoMap) -> Self {
        Self {
            active_map: initial_map,
            regions: RegionRegistry::new(),
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            next_snapshot_id: 1,
        }
    }
    pub fn active_map(&self) -> &RubatoTempoMap {
        &self.active_map
    }
    pub fn regions_mut(&mut self) -> &mut RegionRegistry {
        &mut self.regions
    }
    pub fn undo_depth(&self) -> usize {
        self.undo_stack.len()
    }
    pub fn redo_depth(&self) -> usize {
        self.redo_stack.len()
    }

    fn make_snap(&mut self, _label: impl Into<String>) -> TempoMapSnapshot {
        let id = self.next_snapshot_id;
        self.next_snapshot_id = self.next_snapshot_id.saturating_add(1);
        TempoMapSnapshot {
            snapshot_id: id,
            tempo_map: self.active_map.clone(),
            regions: self.regions.clone(),
        }
    }

    pub fn undo(&mut self) -> Result<u64, RubatoMappingError> {
        let prev = self
            .undo_stack
            .pop()
            .ok_or_else(|| val_err(format!("历史栈为空，无法{}", "撤销".to_string(),)))?;
        let cur = self.make_snap("撤销前状态");
        self.redo_stack.push(cur);
        self.active_map = prev.tempo_map;
        self.regions = prev.regions;
        Ok(prev.snapshot_id)
    }

    pub fn redo(&mut self) -> Result<u64, RubatoMappingError> {
        let next = self
            .redo_stack
            .pop()
            .ok_or_else(|| val_err(format!("历史栈为空，无法{}", "重做".to_string(),)))?;
        let cur = self.make_snap("重做前状态");
        self.undo_stack.push(cur);
        self.active_map = next.tempo_map;
        self.regions = next.regions;
        Ok(next.snapshot_id)
    }

    pub fn apply_tempo_map_with_retime(
        &mut self,
        mut next_map: RubatoTempoMap,
        label: impl Into<String>,
        dry_run: bool,
    ) -> Result<RetimePlan, RubatoMappingError> {
        next_map.revision = self.active_map.revision().saturating_add(1);
        let plan = self
            .regions
            .plan_retime(&self.active_map, &next_map, dry_run)?;
        if dry_run || plan.has_conflicts() {
            return Ok(plan);
        }
        let snap = self.make_snap(label);
        self.undo_stack.push(snap);
        self.redo_stack.clear();
        let _ = self.regions.apply_retime_plan(&plan, &next_map)?;
        self.active_map = next_map;
        Ok(plan)
    }
}

#[cfg(test)]
mod tests;
