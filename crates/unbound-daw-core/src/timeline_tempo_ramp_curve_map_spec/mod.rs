use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt::{Display, Formatter, Result as FmtResult};

#[cfg(test)]
mod tests;

const MIN_BPM: f64 = 20.0;
const MAX_BPM: f64 = 999.0;
const MIN_SAMPLE_RATE: u32 = 8_000;
const MAX_SAMPLE_RATE: u32 = 768_000;
const DEFAULT_PPQ: u32 = 960;
const FLAT_BPM_EPSILON: f64 = 1e-12;
const BOUNDARY_EPSILON: f64 = 1e-11;

pub fn min_bpm() -> f64 {
    MIN_BPM
}

pub fn max_bpm() -> f64 {
    MAX_BPM
}

pub fn min_sample_rate() -> u32 {
    MIN_SAMPLE_RATE
}

pub fn max_sample_rate() -> u32 {
    MAX_SAMPLE_RATE
}

pub fn default_ppq() -> u32 {
    DEFAULT_PPQ
}

#[derive(Debug, Clone, PartialEq)]
pub enum TimelineTempoError {
    EmptyTempoNodes,
    FirstTempoNodeNotZero {
        beat: f64,
    },
    NonFiniteValue {
        field: &'static str,
    },
    NegativeBeat {
        beat: f64,
    },
    NonMonotonicTempoBeat {
        prev_beat: f64,
        next_beat: f64,
    },
    BpmOutOfRange {
        bpm: f64,
        min: f64,
        max: f64,
    },
    InvalidSampleRate {
        sample_rate: u32,
    },
    NegativeSeconds {
        seconds: f64,
    },
    EmptyTimeSignatures,
    FirstTimeSignatureNotZero {
        bar: u64,
    },
    NonMonotonicTimeSignatureBar {
        prev_bar: u64,
        next_bar: u64,
    },
    InvalidTimeSignature {
        numerator: u16,
        denominator: u16,
    },
    InvalidPpq {
        ppq: u32,
    },
    InvalidBbt {
        bar: u64,
        beat_in_bar: u16,
        tick: u32,
        max_beats: u16,
        ppq: u32,
    },
    InvalidRange {
        start: f64,
        end: f64,
    },
    InvalidSubdivision {
        subdivisions_per_beat: u16,
    },
    InvalidEventDuration {
        event_id: u64,
        duration: f64,
    },
    DuplicateEventId {
        event_id: u64,
    },
}

impl Display for TimelineTempoError {
    fn fmt(&self, f: &mut Formatter<'_>) -> FmtResult {
        match self {
            Self::EmptyTempoNodes => write!(f, "变速节点列表不能为空"),
            Self::FirstTempoNodeNotZero { beat } => {
                write!(f, "首个变速节点必须锚定在 0.0 拍处，当前为 {beat}")
            }
            Self::NonFiniteValue { field } => {
                write!(f, "字段「{field}」必须为有限数值")
            }
            Self::NegativeBeat { beat } => {
                write!(f, "拍位置不能为负数：{beat}")
            }
            Self::NonMonotonicTempoBeat {
                prev_beat,
                next_beat,
            } => write!(
                f,
                "变速节点拍位置必须严格单调递增：前值 {prev_beat}，后值 {next_beat}"
            ),
            Self::BpmOutOfRange { bpm, min, max } => {
                write!(f, "速度值 {bpm} 超出允许范围 [{min}, {max}]")
            }
            Self::InvalidSampleRate { sample_rate } => {
                write!(
                    f,
                    "采样率 {sample_rate} 超出有效范围 [{MIN_SAMPLE_RATE}, {MAX_SAMPLE_RATE}]"
                )
            }
            Self::NegativeSeconds { seconds } => {
                write!(f, "时间秒数不能为负数：{seconds}")
            }
            Self::EmptyTimeSignatures => write!(f, "拍号变更表不能为空"),
            Self::FirstTimeSignatureNotZero { bar } => {
                write!(f, "首个拍号变更必须锚定在第 0 小节，当前为第 {bar} 小节")
            }
            Self::NonMonotonicTimeSignatureBar { prev_bar, next_bar } => write!(
                f,
                "拍号变更小节序号必须严格单调递增：前值 {prev_bar}，后值 {next_bar}"
            ),
            Self::InvalidTimeSignature {
                numerator,
                denominator,
            } => write!(
                f,
                "无效拍号 {numerator}/{denominator}：分子须大于 0，分母须为 1 至 64 之间的 2 的幂"
            ),
            Self::InvalidPpq { ppq } => {
                write!(f, "每拍刻度数（PPQ）必须大于 0，当前为 {ppq}")
            }
            Self::InvalidBbt {
                bar,
                beat_in_bar,
                tick,
                max_beats,
                ppq,
            } => write!(
                f,
                "无效的小节拍刻度坐标 {bar}:{beat_in_bar}:{tick}（小节拍数上限 {max_beats}，PPQ={ppq}）"
            ),
            Self::InvalidRange { start, end } => {
                write!(f, "区间范围无效：起点 {start} 大于终点 {end}")
            }
            Self::InvalidSubdivision {
                subdivisions_per_beat,
            } => write!(
                f,
                "每拍网格细分数量必须大于 0，当前为 {subdivisions_per_beat}"
            ),
            Self::InvalidEventDuration { event_id, duration } => {
                write!(f, "事件 {event_id} 时长无效（须为非负有限数）：{duration}")
            }
            Self::DuplicateEventId { event_id } => {
                write!(f, "事件编号重复：{event_id}")
            }
        }
    }
}

impl Error for TimelineTempoError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TempoCurveKind {
    Step,
    LinearRamp,
    ExponentialRamp,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TempoNode {
    pub beat: f64,
    pub bpm: f64,
    pub curve: TempoCurveKind,
}

impl TempoNode {
    pub fn new(beat: f64, bpm: f64, curve: TempoCurveKind) -> Self {
        Self { beat, bpm, curve }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct TempoSegment {
    start_beat: f64,
    end_beat: Option<f64>,
    start_bpm: f64,
    end_bpm: f64,
    curve: TempoCurveKind,
    start_seconds: f64,
    end_seconds: Option<f64>,
}

impl TempoSegment {
    fn bpm_at(&self, beat: f64) -> f64 {
        let Some(end_beat) = self.end_beat else {
            return self.start_bpm;
        };
        let delta_b = end_beat - self.start_beat;
        let u = (beat - self.start_beat).clamp(0.0, delta_b);
        match self.curve {
            TempoCurveKind::Step => self.start_bpm,
            TempoCurveKind::LinearRamp => {
                let ratio = u / delta_b;
                self.start_bpm + (self.end_bpm - self.start_bpm) * ratio
            }
            TempoCurveKind::ExponentialRamp => {
                if (self.end_bpm - self.start_bpm).abs() <= FLAT_BPM_EPSILON {
                    self.start_bpm
                } else {
                    let alpha = (self.end_bpm / self.start_bpm).ln() / delta_b;
                    self.start_bpm * (alpha * u).exp()
                }
            }
        }
    }

    fn elapsed_seconds(&self, beat: f64) -> f64 {
        let u = (beat - self.start_beat).max(0.0);
        let Some(end_beat) = self.end_beat else {
            return 60.0 * u / self.start_bpm;
        };
        let delta_b = end_beat - self.start_beat;
        let u_clamped = u.clamp(0.0, delta_b);
        let bpm_diff = self.end_bpm - self.start_bpm;
        match self.curve {
            TempoCurveKind::Step => 60.0 * u_clamped / self.start_bpm,
            TempoCurveKind::LinearRamp => {
                if bpm_diff.abs() <= FLAT_BPM_EPSILON {
                    60.0 * u_clamped / self.start_bpm
                } else {
                    let ratio = (bpm_diff * u_clamped) / (self.start_bpm * delta_b);
                    (60.0 * delta_b / bpm_diff) * ratio.ln_1p()
                }
            }
            TempoCurveKind::ExponentialRamp => {
                if bpm_diff.abs() <= FLAT_BPM_EPSILON {
                    60.0 * u_clamped / self.start_bpm
                } else {
                    let alpha = (self.end_bpm / self.start_bpm).ln() / delta_b;
                    -(60.0 / (self.start_bpm * alpha)) * (-alpha * u_clamped).exp_m1()
                }
            }
        }
    }

    fn beat_from_elapsed_seconds(&self, delta_t: f64) -> f64 {
        let dt = delta_t.max(0.0);
        let Some(end_beat) = self.end_beat else {
            return self.start_beat + dt * self.start_bpm / 60.0;
        };
        let delta_b = end_beat - self.start_beat;
        let bpm_diff = self.end_bpm - self.start_bpm;
        let u = match self.curve {
            TempoCurveKind::Step => dt * self.start_bpm / 60.0,
            TempoCurveKind::LinearRamp => {
                if bpm_diff.abs() <= FLAT_BPM_EPSILON {
                    dt * self.start_bpm / 60.0
                } else {
                    let exponent = (bpm_diff * dt) / (60.0 * delta_b);
                    (self.start_bpm * delta_b / bpm_diff) * exponent.exp_m1()
                }
            }
            TempoCurveKind::ExponentialRamp => {
                if bpm_diff.abs() <= FLAT_BPM_EPSILON {
                    dt * self.start_bpm / 60.0
                } else {
                    let alpha = (self.end_bpm / self.start_bpm).ln() / delta_b;
                    let arg = -(self.start_bpm * alpha * dt) / 60.0;
                    if arg <= -1.0 {
                        delta_b
                    } else {
                        -(arg.ln_1p()) / alpha
                    }
                }
            }
        };
        self.start_beat + u.clamp(0.0, delta_b)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TempoMap {
    nodes: Vec<TempoNode>,
    segments: Vec<TempoSegment>,
}

impl TempoMap {
    pub fn new(nodes: Vec<TempoNode>) -> Result<Self, TimelineTempoError> {
        if nodes.is_empty() {
            return Err(TimelineTempoError::EmptyTempoNodes);
        }
        for (idx, node) in nodes.iter().enumerate() {
            if !node.beat.is_finite() {
                return Err(TimelineTempoError::NonFiniteValue {
                    field: "变速节点拍位置",
                });
            }
            if !node.bpm.is_finite() {
                return Err(TimelineTempoError::NonFiniteValue {
                    field: "变速节点速度",
                });
            }
            if node.beat < 0.0 {
                return Err(TimelineTempoError::NegativeBeat { beat: node.beat });
            }
            if node.bpm < MIN_BPM || node.bpm > MAX_BPM {
                return Err(TimelineTempoError::BpmOutOfRange {
                    bpm: node.bpm,
                    min: MIN_BPM,
                    max: MAX_BPM,
                });
            }
            if idx == 0 && node.beat.abs() > FLAT_BPM_EPSILON {
                return Err(TimelineTempoError::FirstTempoNodeNotZero { beat: node.beat });
            }
            if idx > 0 {
                let prev = nodes[idx - 1].beat;
                if node.beat <= prev {
                    return Err(TimelineTempoError::NonMonotonicTempoBeat {
                        prev_beat: prev,
                        next_beat: node.beat,
                    });
                }
            }
        }

        let mut segments = Vec::with_capacity(nodes.len());
        let mut cursor_seconds = 0.0;
        for idx in 0..nodes.len() {
            let current = nodes[idx];
            if idx + 1 < nodes.len() {
                let next = nodes[idx + 1];
                let mut seg = TempoSegment {
                    start_beat: current.beat,
                    end_beat: Some(next.beat),
                    start_bpm: current.bpm,
                    end_bpm: next.bpm,
                    curve: current.curve,
                    start_seconds: cursor_seconds,
                    end_seconds: None,
                };
                let duration = seg.elapsed_seconds(next.beat);
                cursor_seconds += duration;
                seg.end_seconds = Some(cursor_seconds);
                segments.push(seg);
            } else {
                segments.push(TempoSegment {
                    start_beat: current.beat,
                    end_beat: None,
                    start_bpm: current.bpm,
                    end_bpm: current.bpm,
                    curve: TempoCurveKind::Step,
                    start_seconds: cursor_seconds,
                    end_seconds: None,
                });
            }
        }

        Ok(Self { nodes, segments })
    }

    pub fn constant(bpm: f64) -> Result<Self, TimelineTempoError> {
        Self::new(vec![TempoNode::new(0.0, bpm, TempoCurveKind::Step)])
    }

    pub fn nodes(&self) -> &[TempoNode] {
        &self.nodes
    }

    fn segment_index_for_beat(&self, beat: f64) -> usize {
        let pos = self.segments.partition_point(|seg| seg.start_beat <= beat);
        pos.saturating_sub(1)
    }

    fn segment_index_for_seconds(&self, seconds: f64) -> usize {
        let pos = self
            .segments
            .partition_point(|seg| seg.start_seconds <= seconds);
        pos.saturating_sub(1)
    }

    pub fn bpm_at_beat(&self, beat: f64) -> Result<f64, TimelineTempoError> {
        validate_non_negative_beat(beat)?;
        let idx = self.segment_index_for_beat(beat);
        Ok(self.segments[idx].bpm_at(beat))
    }

    pub fn beat_to_seconds(&self, beat: f64) -> Result<f64, TimelineTempoError> {
        validate_non_negative_beat(beat)?;
        let idx = self.segment_index_for_beat(beat);
        let seg = &self.segments[idx];
        Ok(seg.start_seconds + seg.elapsed_seconds(beat))
    }

    pub fn seconds_to_beat(&self, seconds: f64) -> Result<f64, TimelineTempoError> {
        validate_non_negative_seconds(seconds)?;
        let idx = self.segment_index_for_seconds(seconds);
        let seg = &self.segments[idx];
        Ok(seg.beat_from_elapsed_seconds(seconds - seg.start_seconds))
    }

    pub fn bpm_at_seconds(&self, seconds: f64) -> Result<f64, TimelineTempoError> {
        let beat = self.seconds_to_beat(seconds)?;
        self.bpm_at_beat(beat)
    }

    pub fn beat_to_sample_f64(
        &self,
        beat: f64,
        sample_rate: u32,
    ) -> Result<f64, TimelineTempoError> {
        validate_sample_rate(sample_rate)?;
        let seconds = self.beat_to_seconds(beat)?;
        Ok(seconds * f64::from(sample_rate))
    }

    pub fn beat_to_sample(&self, beat: f64, sample_rate: u32) -> Result<u64, TimelineTempoError> {
        let sample_f64 = self.beat_to_sample_f64(beat, sample_rate)?;
        Ok(sample_f64.max(0.0).round() as u64)
    }

    pub fn sample_to_beat(&self, sample: u64, sample_rate: u32) -> Result<f64, TimelineTempoError> {
        validate_sample_rate(sample_rate)?;
        let seconds = (sample as f64) / f64::from(sample_rate);
        self.seconds_to_beat(seconds)
    }

    pub fn sample_f64_to_beat(
        &self,
        sample: f64,
        sample_rate: u32,
    ) -> Result<f64, TimelineTempoError> {
        validate_sample_rate(sample_rate)?;
        if !sample.is_finite() {
            return Err(TimelineTempoError::NonFiniteValue {
                field: "采样帧位置",
            });
        }
        if sample < 0.0 {
            return Err(TimelineTempoError::NegativeSeconds {
                seconds: sample / f64::from(sample_rate),
            });
        }
        self.seconds_to_beat(sample / f64::from(sample_rate))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct TimeSignature {
    pub numerator: u16,
    pub denominator: u16,
}

impl TimeSignature {
    pub fn new(numerator: u16, denominator: u16) -> Result<Self, TimelineTempoError> {
        if numerator == 0 || denominator == 0 || denominator > 64 || !denominator.is_power_of_two()
        {
            return Err(TimelineTempoError::InvalidTimeSignature {
                numerator,
                denominator,
            });
        }
        Ok(Self {
            numerator,
            denominator,
        })
    }

    pub fn is_compound(self) -> bool {
        self.numerator >= 6 && self.numerator % 3 == 0 && self.denominator >= 8
    }

    pub fn compound_pulses_per_bar(self) -> Option<u16> {
        if self.is_compound() {
            Some(self.numerator / 3)
        } else {
            None
        }
    }

    pub fn quarter_notes_per_notated_beat(self) -> f64 {
        4.0 / f64::from(self.denominator)
    }

    pub fn quarter_notes_per_bar(self) -> f64 {
        f64::from(self.numerator) * self.quarter_notes_per_notated_beat()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeSignatureChange {
    pub bar: u64,
    pub signature: TimeSignature,
}

impl TimeSignatureChange {
    pub fn new(bar: u64, signature: TimeSignature) -> Self {
        Self { bar, signature }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct BarBeatTick {
    pub bar: u64,
    pub beat_in_bar: u16,
    pub tick: u32,
}

impl BarBeatTick {
    pub fn new(bar: u64, beat_in_bar: u16, tick: u32) -> Self {
        Self {
            bar,
            beat_in_bar,
            tick,
        }
    }

    pub fn display_one_based(self) -> String {
        format!("{}:{}:{:03}", self.bar + 1, self.beat_in_bar + 1, self.tick)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct TimeSignatureSegment {
    start_bar: u64,
    end_bar: Option<u64>,
    start_beat: f64,
    signature: TimeSignature,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TimeSignatureMap {
    changes: Vec<TimeSignatureChange>,
    segments: Vec<TimeSignatureSegment>,
}

impl TimeSignatureMap {
    pub fn new(changes: Vec<TimeSignatureChange>) -> Result<Self, TimelineTempoError> {
        if changes.is_empty() {
            return Err(TimelineTempoError::EmptyTimeSignatures);
        }
        for (idx, change) in changes.iter().enumerate() {
            let _ = TimeSignature::new(change.signature.numerator, change.signature.denominator)?;
            if idx == 0 && change.bar != 0 {
                return Err(TimelineTempoError::FirstTimeSignatureNotZero { bar: change.bar });
            }
            if idx > 0 {
                let prev = changes[idx - 1].bar;
                if change.bar <= prev {
                    return Err(TimelineTempoError::NonMonotonicTimeSignatureBar {
                        prev_bar: prev,
                        next_bar: change.bar,
                    });
                }
            }
        }

        let mut segments = Vec::with_capacity(changes.len());
        let mut cursor_beat = 0.0;
        for idx in 0..changes.len() {
            let current = changes[idx];
            let end_bar = if idx + 1 < changes.len() {
                Some(changes[idx + 1].bar)
            } else {
                None
            };
            segments.push(TimeSignatureSegment {
                start_bar: current.bar,
                end_bar,
                start_beat: cursor_beat,
                signature: current.signature,
            });
            if let Some(next_bar) = end_bar {
                let bar_count = next_bar - current.bar;
                cursor_beat += (bar_count as f64) * current.signature.quarter_notes_per_bar();
            }
        }

        Ok(Self { changes, segments })
    }

    pub fn common_time() -> Result<Self, TimelineTempoError> {
        let sig = TimeSignature::new(4, 4)?;
        Self::new(vec![TimeSignatureChange::new(0, sig)])
    }

    pub fn changes(&self) -> &[TimeSignatureChange] {
        &self.changes
    }

    fn segment_index_for_bar(&self, bar: u64) -> usize {
        let pos = self.segments.partition_point(|seg| seg.start_bar <= bar);
        pos.saturating_sub(1)
    }

    fn segment_index_for_beat(&self, beat: f64) -> usize {
        let pos = self
            .segments
            .partition_point(|seg| seg.start_beat <= beat + BOUNDARY_EPSILON);
        pos.saturating_sub(1)
    }

    pub fn signature_at_bar(&self, bar: u64) -> TimeSignature {
        let idx = self.segment_index_for_bar(bar);
        self.segments[idx].signature
    }

    pub fn signature_at_beat(&self, beat: f64) -> Result<TimeSignature, TimelineTempoError> {
        validate_non_negative_beat(beat)?;
        let idx = self.segment_index_for_beat(beat);
        Ok(self.segments[idx].signature)
    }

    pub fn bar_to_start_beat(&self, bar: u64) -> f64 {
        let idx = self.segment_index_for_bar(bar);
        let seg = &self.segments[idx];
        let bars_into = bar - seg.start_bar;
        seg.start_beat + (bars_into as f64) * seg.signature.quarter_notes_per_bar()
    }

    pub fn bbt_to_beat(&self, bbt: BarBeatTick, ppq: u32) -> Result<f64, TimelineTempoError> {
        validate_ppq(ppq)?;
        let idx = self.segment_index_for_bar(bbt.bar);
        let seg = &self.segments[idx];
        if bbt.beat_in_bar >= seg.signature.numerator || bbt.tick >= ppq {
            return Err(TimelineTempoError::InvalidBbt {
                bar: bbt.bar,
                beat_in_bar: bbt.beat_in_bar,
                tick: bbt.tick,
                max_beats: seg.signature.numerator,
                ppq,
            });
        }
        let bar_start = self.bar_to_start_beat(bbt.bar);
        let beat_offset = (f64::from(bbt.beat_in_bar) + f64::from(bbt.tick) / f64::from(ppq))
            * seg.signature.quarter_notes_per_notated_beat();
        Ok(bar_start + beat_offset)
    }

    pub fn beat_to_bbt(&self, beat: f64, ppq: u32) -> Result<BarBeatTick, TimelineTempoError> {
        validate_non_negative_beat(beat)?;
        validate_ppq(ppq)?;
        let idx = self.segment_index_for_beat(beat);
        let seg = &self.segments[idx];
        let rel_qn = (beat - seg.start_beat).max(0.0);
        let notated_beats = rel_qn / seg.signature.quarter_notes_per_notated_beat();
        let total_ticks = (notated_beats * f64::from(ppq)).round() as u64;
        let ticks_per_beat = u64::from(ppq);
        let ticks_per_bar = u64::from(seg.signature.numerator) * ticks_per_beat;
        let bars_offset = total_ticks / ticks_per_bar;
        let rem_ticks = total_ticks % ticks_per_bar;
        let bar = seg.start_bar + bars_offset;

        if let Some(end_bar) = seg.end_bar
            && bar >= end_bar
        {
            return Ok(BarBeatTick::new(end_bar, 0, 0));
        }

        let beat_in_bar = (rem_ticks / ticks_per_beat) as u16;
        let tick = (rem_ticks % ticks_per_beat) as u32;
        Ok(BarBeatTick::new(bar, beat_in_bar, tick))
    }

    pub fn is_bar_boundary(&self, beat: f64) -> Result<bool, TimelineTempoError> {
        validate_non_negative_beat(beat)?;
        let bbt = self.beat_to_bbt(beat, DEFAULT_PPQ)?;
        let bar_start = self.bar_to_start_beat(bbt.bar);
        Ok((beat - bar_start).abs() <= BOUNDARY_EPSILON)
    }

    pub fn align_to_next_bar(&self, beat: f64) -> Result<f64, TimelineTempoError> {
        validate_non_negative_beat(beat)?;
        let bbt = self.beat_to_bbt(beat, DEFAULT_PPQ)?;
        let bar_start = self.bar_to_start_beat(bbt.bar);
        if (beat - bar_start).abs() <= BOUNDARY_EPSILON {
            Ok(bar_start)
        } else {
            Ok(self.bar_to_start_beat(bbt.bar + 1))
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum GridKind {
    Bar,
    Beat,
    Subdivision,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GridPoint {
    pub beat: f64,
    pub seconds: f64,
    pub sample: u64,
    pub bbt: BarBeatTick,
    pub kind: GridKind,
    pub bpm: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TimelineTempoMap {
    tempo_map: TempoMap,
    time_signatures: TimeSignatureMap,
    sample_rate: u32,
    ppq: u32,
}

impl TimelineTempoMap {
    pub fn new(
        tempo_map: TempoMap,
        time_signatures: TimeSignatureMap,
        sample_rate: u32,
        ppq: u32,
    ) -> Result<Self, TimelineTempoError> {
        validate_sample_rate(sample_rate)?;
        validate_ppq(ppq)?;
        Ok(Self {
            tempo_map,
            time_signatures,
            sample_rate,
            ppq,
        })
    }

    pub fn tempo_map(&self) -> &TempoMap {
        &self.tempo_map
    }

    pub fn time_signatures(&self) -> &TimeSignatureMap {
        &self.time_signatures
    }

    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    pub fn ppq(&self) -> u32 {
        self.ppq
    }

    pub fn beat_to_seconds(&self, beat: f64) -> Result<f64, TimelineTempoError> {
        self.tempo_map.beat_to_seconds(beat)
    }

    pub fn seconds_to_beat(&self, seconds: f64) -> Result<f64, TimelineTempoError> {
        self.tempo_map.seconds_to_beat(seconds)
    }

    pub fn beat_to_sample(&self, beat: f64) -> Result<u64, TimelineTempoError> {
        self.tempo_map.beat_to_sample(beat, self.sample_rate)
    }

    pub fn sample_to_beat(&self, sample: u64) -> Result<f64, TimelineTempoError> {
        self.tempo_map.sample_to_beat(sample, self.sample_rate)
    }

    pub fn bbt_to_beat(&self, bbt: BarBeatTick) -> Result<f64, TimelineTempoError> {
        self.time_signatures.bbt_to_beat(bbt, self.ppq)
    }

    pub fn beat_to_bbt(&self, beat: f64) -> Result<BarBeatTick, TimelineTempoError> {
        self.time_signatures.beat_to_bbt(beat, self.ppq)
    }

    pub fn bbt_to_seconds(&self, bbt: BarBeatTick) -> Result<f64, TimelineTempoError> {
        let beat = self.bbt_to_beat(bbt)?;
        self.beat_to_seconds(beat)
    }

    pub fn seconds_to_bbt(&self, seconds: f64) -> Result<BarBeatTick, TimelineTempoError> {
        let beat = self.seconds_to_beat(seconds)?;
        self.beat_to_bbt(beat)
    }

    pub fn bbt_to_sample(&self, bbt: BarBeatTick) -> Result<u64, TimelineTempoError> {
        let beat = self.bbt_to_beat(bbt)?;
        self.beat_to_sample(beat)
    }

    pub fn sample_to_bbt(&self, sample: u64) -> Result<BarBeatTick, TimelineTempoError> {
        let beat = self.sample_to_beat(sample)?;
        self.beat_to_bbt(beat)
    }

    pub fn iter_grid(
        &self,
        start_beat: f64,
        end_beat: f64,
        subdivisions_per_beat: u16,
    ) -> Result<TimelineGridIter<'_>, TimelineTempoError> {
        validate_non_negative_beat(start_beat)?;
        validate_non_negative_beat(end_beat)?;
        if start_beat > end_beat {
            return Err(TimelineTempoError::InvalidRange {
                start: start_beat,
                end: end_beat,
            });
        }
        if subdivisions_per_beat == 0 {
            return Err(TimelineTempoError::InvalidSubdivision {
                subdivisions_per_beat,
            });
        }

        let start_bbt = self.beat_to_bbt(start_beat)?;
        Ok(TimelineGridIter {
            map: self,
            start_beat,
            end_beat,
            subdivisions_per_beat,
            current_bar: start_bbt.bar,
            current_beat_in_bar: 0,
            current_sub: 0,
            finished: false,
        })
    }
}

pub struct TimelineGridIter<'a> {
    map: &'a TimelineTempoMap,
    start_beat: f64,
    end_beat: f64,
    subdivisions_per_beat: u16,
    current_bar: u64,
    current_beat_in_bar: u16,
    current_sub: u16,
    finished: bool,
}

impl Iterator for TimelineGridIter<'_> {
    type Item = GridPoint;

    fn next(&mut self) -> Option<Self::Item> {
        if self.finished {
            return None;
        }
        loop {
            let sig = self.map.time_signatures.signature_at_bar(self.current_bar);
            let bar_start = self.map.time_signatures.bar_to_start_beat(self.current_bar);
            let beat_step = sig.quarter_notes_per_notated_beat();
            let sub_fraction = f64::from(self.current_sub) / f64::from(self.subdivisions_per_beat);
            let beat = bar_start + (f64::from(self.current_beat_in_bar) + sub_fraction) * beat_step;

            let kind = if self.current_beat_in_bar == 0 && self.current_sub == 0 {
                GridKind::Bar
            } else if self.current_sub == 0 {
                GridKind::Beat
            } else {
                GridKind::Subdivision
            };

            let tick = ((sub_fraction * f64::from(self.map.ppq)).round() as u32)
                .min(self.map.ppq.saturating_sub(1));
            let bbt = BarBeatTick::new(self.current_bar, self.current_beat_in_bar, tick);

            self.current_sub += 1;
            if self.current_sub >= self.subdivisions_per_beat {
                self.current_sub = 0;
                self.current_beat_in_bar += 1;
                if self.current_beat_in_bar >= sig.numerator {
                    self.current_beat_in_bar = 0;
                    self.current_bar += 1;
                }
            }

            if beat > self.end_beat + BOUNDARY_EPSILON {
                self.finished = true;
                return None;
            }
            if beat + BOUNDARY_EPSILON < self.start_beat {
                continue;
            }

            let clamped_beat = beat.max(0.0);
            let Ok(seconds) = self.map.beat_to_seconds(clamped_beat) else {
                self.finished = true;
                return None;
            };
            let Ok(sample) = self.map.beat_to_sample(clamped_beat) else {
                self.finished = true;
                return None;
            };
            let Ok(bpm) = self.map.tempo_map.bpm_at_beat(clamped_beat) else {
                self.finished = true;
                return None;
            };

            return Some(GridPoint {
                beat: clamped_beat,
                seconds,
                sample,
                bbt,
                kind,
                bpm,
            });
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TimeAnchorMode {
    MusicalBeats,
    LinearSeconds,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TimelineEvent {
    pub event_id: u64,
    pub anchor_mode: TimeAnchorMode,
    pub start_beat: f64,
    pub duration_beats: f64,
}

impl TimelineEvent {
    pub fn new(
        event_id: u64,
        anchor_mode: TimeAnchorMode,
        start_beat: f64,
        duration_beats: f64,
    ) -> Self {
        Self {
            event_id,
            anchor_mode,
            start_beat,
            duration_beats,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ReanchoredEvent {
    pub event_id: u64,
    pub anchor_mode: TimeAnchorMode,
    pub start_beat: f64,
    pub duration_beats: f64,
    pub start_seconds: f64,
    pub duration_seconds: f64,
    pub start_sample: u64,
    pub duration_samples: u64,
    pub start_bbt: BarBeatTick,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ReanchorBatchResult {
    pub events: BTreeMap<u64, ReanchoredEvent>,
    pub counts_by_mode: BTreeMap<TimeAnchorMode, usize>,
    pub touched_bars: BTreeSet<u64>,
}

pub fn reanchor_events(
    old_map: &TimelineTempoMap,
    new_map: &TimelineTempoMap,
    events: &[TimelineEvent],
) -> Result<ReanchorBatchResult, TimelineTempoError> {
    let mut result_events = BTreeMap::new();
    let mut counts_by_mode = BTreeMap::new();
    let mut touched_bars = BTreeSet::new();

    for event in events {
        validate_non_negative_beat(event.start_beat)?;
        if !event.duration_beats.is_finite() || event.duration_beats < 0.0 {
            return Err(TimelineTempoError::InvalidEventDuration {
                event_id: event.event_id,
                duration: event.duration_beats,
            });
        }
        if result_events.contains_key(&event.event_id) {
            return Err(TimelineTempoError::DuplicateEventId {
                event_id: event.event_id,
            });
        }

        let reanchored = match event.anchor_mode {
            TimeAnchorMode::MusicalBeats => {
                let start_beat = event.start_beat;
                let end_beat = event.start_beat + event.duration_beats;
                let start_seconds = new_map.beat_to_seconds(start_beat)?;
                let end_seconds = new_map.beat_to_seconds(end_beat)?;
                let start_sample = new_map.beat_to_sample(start_beat)?;
                let end_sample = new_map.beat_to_sample(end_beat)?;
                let start_bbt = new_map.beat_to_bbt(start_beat)?;
                ReanchoredEvent {
                    event_id: event.event_id,
                    anchor_mode: event.anchor_mode,
                    start_beat,
                    duration_beats: event.duration_beats,
                    start_seconds,
                    duration_seconds: (end_seconds - start_seconds).max(0.0),
                    start_sample,
                    duration_samples: end_sample.saturating_sub(start_sample),
                    start_bbt,
                }
            }
            TimeAnchorMode::LinearSeconds => {
                let old_start_sec = old_map.beat_to_seconds(event.start_beat)?;
                let old_end_sec =
                    old_map.beat_to_seconds(event.start_beat + event.duration_beats)?;
                let duration_seconds = (old_end_sec - old_start_sec).max(0.0);
                let new_start_beat = new_map.seconds_to_beat(old_start_sec)?;
                let new_end_beat = new_map.seconds_to_beat(old_end_sec)?;
                let start_sample = (old_start_sec * f64::from(new_map.sample_rate()))
                    .max(0.0)
                    .round() as u64;
                let end_sample = (old_end_sec * f64::from(new_map.sample_rate()))
                    .max(0.0)
                    .round() as u64;
                let start_bbt = new_map.beat_to_bbt(new_start_beat)?;
                ReanchoredEvent {
                    event_id: event.event_id,
                    anchor_mode: event.anchor_mode,
                    start_beat: new_start_beat,
                    duration_beats: (new_end_beat - new_start_beat).max(0.0),
                    start_seconds: old_start_sec,
                    duration_seconds,
                    start_sample,
                    duration_samples: end_sample.saturating_sub(start_sample),
                    start_bbt,
                }
            }
        };

        touched_bars.insert(reanchored.start_bbt.bar);
        *counts_by_mode.entry(event.anchor_mode).or_insert(0) += 1;
        result_events.insert(event.event_id, reanchored);
    }

    Ok(ReanchorBatchResult {
        events: result_events,
        counts_by_mode,
        touched_bars,
    })
}

fn validate_non_negative_beat(beat: f64) -> Result<(), TimelineTempoError> {
    if !beat.is_finite() {
        return Err(TimelineTempoError::NonFiniteValue { field: "拍位置" });
    }
    if beat < 0.0 {
        return Err(TimelineTempoError::NegativeBeat { beat });
    }
    Ok(())
}

fn validate_non_negative_seconds(seconds: f64) -> Result<(), TimelineTempoError> {
    if !seconds.is_finite() {
        return Err(TimelineTempoError::NonFiniteValue {
            field: "时间秒数"
        });
    }
    if seconds < 0.0 {
        return Err(TimelineTempoError::NegativeSeconds { seconds });
    }
    Ok(())
}

fn validate_sample_rate(sample_rate: u32) -> Result<(), TimelineTempoError> {
    if !(MIN_SAMPLE_RATE..=MAX_SAMPLE_RATE).contains(&sample_rate) {
        return Err(TimelineTempoError::InvalidSampleRate { sample_rate });
    }
    Ok(())
}

fn validate_ppq(ppq: u32) -> Result<(), TimelineTempoError> {
    if ppq == 0 {
        return Err(TimelineTempoError::InvalidPpq { ppq });
    }
    Ok(())
}
