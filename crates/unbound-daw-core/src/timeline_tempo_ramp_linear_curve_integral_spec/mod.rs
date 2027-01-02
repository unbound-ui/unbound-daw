use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const MIN_BPM: f64 = 1.0;
const MAX_BPM: f64 = 999.0;
const SECONDS_PER_MINUTE: f64 = 60.0;
const LINEAR_EPSILON_BPM: f64 = 1e-9;
const SMALL_RATIO_THRESHOLD: f64 = 1e-5;
const MAX_FRAME_INDEX_F64: f64 = (u64::MAX >> 10) as f64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RampCurveKind {
    Hold,
    Linear,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FrameRoundingMode {
    Floor,
    Nearest,
    Ceil,
}

#[derive(Debug, Clone, PartialEq)]
pub enum TempoRampError {
    InvalidPpq {
        ppq: u32,
    },
    InvalidBpm {
        bpm: f64,
    },
    InvalidSampleRate {
        sample_rate_hz: f64,
    },
    InvalidBeat {
        beat: f64,
    },
    InvalidSeconds {
        seconds: f64,
    },
    InvalidBeatRange {
        start_beat: f64,
        end_beat: f64,
    },
    OutOfSegmentBounds {
        beat: f64,
        start_beat: f64,
        end_beat: f64,
    },
    SecondsOutOfSegmentBounds {
        seconds: f64,
        max_seconds: f64,
    },
    MissingInitialAnchor,
    CannotRemoveInitialAnchor,
    NodeNotFound {
        tick: u64,
    },
    FrameOverflow {
        value: f64,
    },
    TickOverflow {
        value: f64,
    },
    NumericInstability,
}

impl fmt::Display for TempoRampError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPpq { ppq } => write!(f, "无效的每四分音符刻度数：{ppq}"),
            Self::InvalidBpm { bpm } => write!(f, "无效的速度值：{bpm} BPM"),
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(f, "无效的采样率：{sample_rate_hz} Hz")
            }
            Self::InvalidBeat { beat } => write!(f, "无效的拍数位置：{beat}"),
            Self::InvalidSeconds { seconds } => write!(f, "无效的秒数时间：{seconds}"),
            Self::InvalidBeatRange {
                start_beat,
                end_beat,
            } => write!(f, "拍数区间非法：起始 {start_beat} 大于结束 {end_beat}"),
            Self::OutOfSegmentBounds {
                beat,
                start_beat,
                end_beat,
            } => write!(
                f,
                "拍数位置 {beat} 超出变速段范围 [{start_beat}, {end_beat}]"
            ),
            Self::SecondsOutOfSegmentBounds {
                seconds,
                max_seconds,
            } => write!(f, "时间偏移 {seconds} 秒超出变速段时长 {max_seconds} 秒"),
            Self::MissingInitialAnchor => write!(f, "缺少零刻度初始速度锚点"),
            Self::CannotRemoveInitialAnchor => write!(f, "不允许删除零刻度初始速度锚点"),
            Self::NodeNotFound { tick } => write!(f, "未找到刻度 {tick} 对应的速度锚点"),
            Self::FrameOverflow { value } => write!(f, "采样帧索引溢出：{value}"),
            Self::TickOverflow { value } => write!(f, "刻度索引溢出：{value}"),
            Self::NumericInstability => write!(f, "变速积分计算出现数值不稳定"),
        }
    }
}

impl std::error::Error for TempoRampError {}

fn validate_bpm(bpm: f64) -> Result<f64, TempoRampError> {
    if !bpm.is_finite() || !(MIN_BPM..=MAX_BPM).contains(&bpm) {
        return Err(TempoRampError::InvalidBpm { bpm });
    }
    Ok(bpm)
}

fn validate_sample_rate(sample_rate_hz: f64) -> Result<f64, TempoRampError> {
    if !sample_rate_hz.is_finite() || sample_rate_hz <= 0.0 {
        return Err(TempoRampError::InvalidSampleRate { sample_rate_hz });
    }
    Ok(sample_rate_hz)
}

fn validate_non_negative_beat(beat: f64) -> Result<f64, TempoRampError> {
    if !beat.is_finite() || beat < 0.0 {
        return Err(TempoRampError::InvalidBeat { beat });
    }
    Ok(beat)
}

fn validate_non_negative_seconds(seconds: f64) -> Result<f64, TempoRampError> {
    if !seconds.is_finite() || seconds < 0.0 {
        return Err(TempoRampError::InvalidSeconds { seconds });
    }
    Ok(seconds)
}

fn round_non_negative_f64_to_u64(
    value: f64,
    rounding: FrameRoundingMode,
) -> Result<u64, TempoRampError> {
    if !value.is_finite() || value < 0.0 || value > MAX_FRAME_INDEX_F64 {
        return Err(TempoRampError::FrameOverflow { value });
    }
    let rounded = match rounding {
        FrameRoundingMode::Floor => value.floor(),
        FrameRoundingMode::Nearest => value.round(),
        FrameRoundingMode::Ceil => value.ceil(),
    };
    if !rounded.is_finite() || rounded < 0.0 || rounded > MAX_FRAME_INDEX_F64 {
        return Err(TempoRampError::FrameOverflow { value: rounded });
    }
    Ok(rounded as u64)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TempoRampNode {
    pub tick: u64,
    pub bpm: f64,
    pub curve: RampCurveKind,
}

impl TempoRampNode {
    pub fn new(tick: u64, bpm: f64, curve: RampCurveKind) -> Result<Self, TempoRampError> {
        let valid_bpm = validate_bpm(bpm)?;
        Ok(Self {
            tick,
            bpm: valid_bpm,
            curve,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LinearTempoRampSegment {
    start_beat: f64,
    end_beat: f64,
    start_bpm: f64,
    end_bpm: f64,
}

impl LinearTempoRampSegment {
    pub fn new(
        start_beat: f64,
        end_beat: f64,
        start_bpm: f64,
        end_bpm: f64,
    ) -> Result<Self, TempoRampError> {
        let sb = validate_non_negative_beat(start_beat)?;
        let eb = validate_non_negative_beat(end_beat)?;
        if eb < sb {
            return Err(TempoRampError::InvalidBeatRange {
                start_beat: sb,
                end_beat: eb,
            });
        }
        let s_bpm = validate_bpm(start_bpm)?;
        let e_bpm = validate_bpm(end_bpm)?;
        Ok(Self {
            start_beat: sb,
            end_beat: eb,
            start_bpm: s_bpm,
            end_bpm: e_bpm,
        })
    }

    pub fn start_beat(&self) -> f64 {
        self.start_beat
    }

    pub fn end_beat(&self) -> f64 {
        self.end_beat
    }

    pub fn start_bpm(&self) -> f64 {
        self.start_bpm
    }

    pub fn end_bpm(&self) -> f64 {
        self.end_bpm
    }

    pub fn duration_beats(&self) -> f64 {
        self.end_beat - self.start_beat
    }

    pub fn is_constant_tempo(&self) -> bool {
        (self.end_bpm - self.start_bpm).abs() <= LINEAR_EPSILON_BPM
            || self.duration_beats() <= LINEAR_EPSILON_BPM
    }

    pub fn is_accelerando(&self) -> bool {
        !self.is_constant_tempo() && self.end_bpm > self.start_bpm
    }

    pub fn is_ritardando(&self) -> bool {
        !self.is_constant_tempo() && self.end_bpm < self.start_bpm
    }

    pub fn slope_bpm_per_beat(&self) -> f64 {
        let span = self.duration_beats();
        if span <= LINEAR_EPSILON_BPM {
            return 0.0;
        }
        (self.end_bpm - self.start_bpm) / span
    }

    pub fn bpm_at_beat(&self, beat: f64) -> Result<f64, TempoRampError> {
        let b = validate_non_negative_beat(beat)?;
        if b < self.start_beat || b > self.end_beat {
            return Err(TempoRampError::OutOfSegmentBounds {
                beat: b,
                start_beat: self.start_beat,
                end_beat: self.end_beat,
            });
        }
        let span = self.duration_beats();
        if span <= LINEAR_EPSILON_BPM || self.is_constant_tempo() {
            return Ok(self.start_bpm);
        }
        let ratio = (b - self.start_beat) / span;
        Ok(self.start_bpm + (self.end_bpm - self.start_bpm) * ratio)
    }

    pub fn offset_beat_to_seconds(&self, beat_offset: f64) -> Result<f64, TempoRampError> {
        let db = validate_non_negative_beat(beat_offset)?;
        let span = self.duration_beats();
        if db > span + LINEAR_EPSILON_BPM {
            return Err(TempoRampError::OutOfSegmentBounds {
                beat: self.start_beat + db,
                start_beat: self.start_beat,
                end_beat: self.end_beat,
            });
        }
        let clamped_db = db.min(span);
        if clamped_db <= 0.0 {
            return Ok(0.0);
        }
        if self.is_constant_tempo() {
            let secs = SECONDS_PER_MINUTE * clamped_db / self.start_bpm;
            if !secs.is_finite() {
                return Err(TempoRampError::NumericInstability);
            }
            return Ok(secs);
        }
        let delta_bpm = self.end_bpm - self.start_bpm;
        let x = (delta_bpm / self.start_bpm) * (clamped_db / span);
        let secs = if x.abs() < SMALL_RATIO_THRESHOLD {
            let inv_slope = span / delta_bpm;
            SECONDS_PER_MINUTE * inv_slope * x.ln_1p()
        } else {
            let end_val = self.start_bpm * (1.0 + x);
            if end_val <= 0.0 || !end_val.is_finite() {
                return Err(TempoRampError::NumericInstability);
            }
            SECONDS_PER_MINUTE * (span / delta_bpm) * (end_val / self.start_bpm).ln()
        };
        if !secs.is_finite() || secs < 0.0 {
            return Err(TempoRampError::NumericInstability);
        }
        Ok(secs)
    }

    pub fn duration_seconds(&self) -> Result<f64, TempoRampError> {
        self.offset_beat_to_seconds(self.duration_beats())
    }

    pub fn offset_seconds_to_beat(&self, seconds_offset: f64) -> Result<f64, TempoRampError> {
        let dt = validate_non_negative_seconds(seconds_offset)?;
        let max_secs = self.duration_seconds()?;
        if dt > max_secs + LINEAR_EPSILON_BPM {
            return Err(TempoRampError::SecondsOutOfSegmentBounds {
                seconds: dt,
                max_seconds: max_secs,
            });
        }
        let clamped_dt = dt.min(max_secs);
        if clamped_dt <= 0.0 {
            return Ok(0.0);
        }
        if self.is_constant_tempo() {
            let db = self.start_bpm * clamped_dt / SECONDS_PER_MINUTE;
            if !db.is_finite() {
                return Err(TempoRampError::NumericInstability);
            }
            return Ok(db.min(self.duration_beats()));
        }
        let span = self.duration_beats();
        let delta_bpm = self.end_bpm - self.start_bpm;
        let k = delta_bpm / span;
        let exponent = k * clamped_dt / SECONDS_PER_MINUTE;
        let db = (self.start_bpm / k) * exponent.exp_m1();
        if !db.is_finite() || db < 0.0 {
            return Err(TempoRampError::NumericInstability);
        }
        Ok(db.min(span))
    }

    pub fn effective_average_bpm(&self) -> Result<f64, TempoRampError> {
        let span = self.duration_beats();
        if span <= LINEAR_EPSILON_BPM || self.is_constant_tempo() {
            return Ok(self.start_bpm);
        }
        let secs = self.duration_seconds()?;
        if secs <= 0.0 || !secs.is_finite() {
            return Err(TempoRampError::NumericInstability);
        }
        let avg = SECONDS_PER_MINUTE * span / secs;
        if !avg.is_finite() {
            return Err(TempoRampError::NumericInstability);
        }
        Ok(avg)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpanIntegralSummary {
    pub start_beat: f64,
    pub end_beat: f64,
    pub start_seconds: f64,
    pub end_seconds: f64,
    pub duration_seconds: f64,
    pub start_frame_exact: f64,
    pub end_frame_exact: f64,
    pub duration_frames_exact: f64,
    pub effective_bpm: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TempoRampMap {
    ppq: u32,
    nodes: BTreeMap<u64, TempoRampNode>,
}

impl TempoRampMap {
    pub fn new(ppq: u32, initial_bpm: f64) -> Result<Self, TempoRampError> {
        if ppq == 0 {
            return Err(TempoRampError::InvalidPpq { ppq });
        }
        let valid_bpm = validate_bpm(initial_bpm)?;
        let mut nodes = BTreeMap::new();
        nodes.insert(
            0,
            TempoRampNode {
                tick: 0,
                bpm: valid_bpm,
                curve: RampCurveKind::Hold,
            },
        );
        Ok(Self { ppq, nodes })
    }

    pub fn ppq(&self) -> u32 {
        self.ppq
    }

    pub fn node_count(&self) -> usize {
        self.nodes.len()
    }

    pub fn node_at(&self, tick: u64) -> Option<TempoRampNode> {
        self.nodes.get(&tick).copied()
    }

    pub fn active_ramp_ticks(&self) -> BTreeSet<u64> {
        self.nodes
            .iter()
            .filter_map(|(&tick, node)| {
                if node.curve == RampCurveKind::Linear {
                    Some(tick)
                } else {
                    None
                }
            })
            .collect()
    }

    pub fn insert_node(&mut self, node: TempoRampNode) -> Result<(), TempoRampError> {
        let valid_bpm = validate_bpm(node.bpm)?;
        let sanitized = TempoRampNode {
            tick: node.tick,
            bpm: valid_bpm,
            curve: node.curve,
        };
        self.nodes.insert(sanitized.tick, sanitized);
        Ok(())
    }

    pub fn remove_node(&mut self, tick: u64) -> Result<TempoRampNode, TempoRampError> {
        if tick == 0 {
            return Err(TempoRampError::CannotRemoveInitialAnchor);
        }
        self.nodes
            .remove(&tick)
            .ok_or(TempoRampError::NodeNotFound { tick })
    }

    pub fn validate_invariants(&self) -> Result<(), TempoRampError> {
        if self.ppq == 0 {
            return Err(TempoRampError::InvalidPpq { ppq: self.ppq });
        }
        if !self.nodes.contains_key(&0) {
            return Err(TempoRampError::MissingInitialAnchor);
        }
        for node in self.nodes.values() {
            validate_bpm(node.bpm)?;
        }
        Ok(())
    }

    fn tick_to_beat_f64(&self, tick: u64) -> f64 {
        tick as f64 / f64::from(self.ppq)
    }

    fn segment_between(
        &self,
        left: TempoRampNode,
        right: TempoRampNode,
    ) -> Result<LinearTempoRampSegment, TempoRampError> {
        let end_bpm = match left.curve {
            RampCurveKind::Hold => left.bpm,
            RampCurveKind::Linear => right.bpm,
        };
        LinearTempoRampSegment::new(
            self.tick_to_beat_f64(left.tick),
            self.tick_to_beat_f64(right.tick),
            left.bpm,
            end_bpm,
        )
    }

    pub fn bpm_at_beat(&self, beat: f64) -> Result<f64, TempoRampError> {
        self.validate_invariants()?;
        let target_beat = validate_non_negative_beat(beat)?;
        let mut iter = self.nodes.values().copied();
        let mut current = iter.next().ok_or(TempoRampError::MissingInitialAnchor)?;
        for next in iter {
            let right_beat = self.tick_to_beat_f64(next.tick);
            if target_beat < right_beat {
                let seg = self.segment_between(current, next)?;
                return seg.bpm_at_beat(target_beat);
            }
            current = next;
        }
        Ok(current.bpm)
    }

    pub fn beat_to_seconds(&self, beat: f64) -> Result<f64, TempoRampError> {
        self.validate_invariants()?;
        let target_beat = validate_non_negative_beat(beat)?;
        let mut accumulated = 0.0;
        let mut iter = self.nodes.values().copied();
        let mut current = iter.next().ok_or(TempoRampError::MissingInitialAnchor)?;
        for next in iter {
            let left_beat = self.tick_to_beat_f64(current.tick);
            let right_beat = self.tick_to_beat_f64(next.tick);
            if target_beat <= right_beat {
                let seg = self.segment_between(current, next)?;
                return Ok(accumulated + seg.offset_beat_to_seconds(target_beat - left_beat)?);
            }
            let seg = self.segment_between(current, next)?;
            accumulated += seg.duration_seconds()?;
            current = next;
        }
        let tail_beats = target_beat - self.tick_to_beat_f64(current.tick);
        let tail_seconds = SECONDS_PER_MINUTE * tail_beats / current.bpm;
        if !tail_seconds.is_finite() {
            return Err(TempoRampError::NumericInstability);
        }
        Ok(accumulated + tail_seconds)
    }

    pub fn seconds_to_beat(&self, seconds: f64) -> Result<f64, TempoRampError> {
        self.validate_invariants()?;
        let target_seconds = validate_non_negative_seconds(seconds)?;
        let mut accumulated = 0.0;
        let mut iter = self.nodes.values().copied();
        let mut current = iter.next().ok_or(TempoRampError::MissingInitialAnchor)?;
        for next in iter {
            let seg = self.segment_between(current, next)?;
            let seg_secs = seg.duration_seconds()?;
            if target_seconds <= accumulated + seg_secs {
                let local_secs = (target_seconds - accumulated).max(0.0);
                let local_beats = seg.offset_seconds_to_beat(local_secs)?;
                return Ok(self.tick_to_beat_f64(current.tick) + local_beats);
            }
            accumulated += seg_secs;
            current = next;
        }
        let remaining_secs = (target_seconds - accumulated).max(0.0);
        let tail_beats = current.bpm * remaining_secs / SECONDS_PER_MINUTE;
        if !tail_beats.is_finite() {
            return Err(TempoRampError::NumericInstability);
        }
        Ok(self.tick_to_beat_f64(current.tick) + tail_beats)
    }

    pub fn tick_to_seconds(&self, tick: u64) -> Result<f64, TempoRampError> {
        self.beat_to_seconds(self.tick_to_beat_f64(tick))
    }

    pub fn seconds_to_tick(
        &self,
        seconds: f64,
        rounding: FrameRoundingMode,
    ) -> Result<u64, TempoRampError> {
        let beat = self.seconds_to_beat(seconds)?;
        let raw_tick = beat * f64::from(self.ppq);
        round_non_negative_f64_to_u64(raw_tick, rounding)
            .map_err(|_| TempoRampError::TickOverflow { value: raw_tick })
    }

    pub fn beat_to_frame(
        &self,
        beat: f64,
        sample_rate_hz: f64,
        rounding: FrameRoundingMode,
    ) -> Result<u64, TempoRampError> {
        let sr = validate_sample_rate(sample_rate_hz)?;
        let secs = self.beat_to_seconds(beat)?;
        round_non_negative_f64_to_u64(secs * sr, rounding)
    }

    pub fn frame_to_beat(&self, frame: u64, sample_rate_hz: f64) -> Result<f64, TempoRampError> {
        let sr = validate_sample_rate(sample_rate_hz)?;
        self.seconds_to_beat(frame as f64 / sr)
    }

    pub fn tick_to_frame(
        &self,
        tick: u64,
        sample_rate_hz: f64,
        rounding: FrameRoundingMode,
    ) -> Result<u64, TempoRampError> {
        self.beat_to_frame(self.tick_to_beat_f64(tick), sample_rate_hz, rounding)
    }

    pub fn frame_to_tick(
        &self,
        frame: u64,
        sample_rate_hz: f64,
        rounding: FrameRoundingMode,
    ) -> Result<u64, TempoRampError> {
        let sr = validate_sample_rate(sample_rate_hz)?;
        self.seconds_to_tick(frame as f64 / sr, rounding)
    }

    pub fn sample_frame_delta_between_beats(
        &self,
        start_beat: f64,
        end_beat: f64,
        sample_rate_hz: f64,
    ) -> Result<f64, TempoRampError> {
        let sr = validate_sample_rate(sample_rate_hz)?;
        let sb = validate_non_negative_beat(start_beat)?;
        let eb = validate_non_negative_beat(end_beat)?;
        if eb < sb {
            return Err(TempoRampError::InvalidBeatRange {
                start_beat: sb,
                end_beat: eb,
            });
        }
        let s0 = self.beat_to_seconds(sb)?;
        let s1 = self.beat_to_seconds(eb)?;
        let frames = (s1 - s0) * sr;
        if !frames.is_finite() {
            return Err(TempoRampError::NumericInstability);
        }
        Ok(frames)
    }

    pub fn segment_span_summary(
        &self,
        start_beat: f64,
        end_beat: f64,
        sample_rate_hz: f64,
    ) -> Result<SpanIntegralSummary, TempoRampError> {
        let sr = validate_sample_rate(sample_rate_hz)?;
        let sb = validate_non_negative_beat(start_beat)?;
        let eb = validate_non_negative_beat(end_beat)?;
        if eb < sb {
            return Err(TempoRampError::InvalidBeatRange {
                start_beat: sb,
                end_beat: eb,
            });
        }
        let start_seconds = self.beat_to_seconds(sb)?;
        let end_seconds = self.beat_to_seconds(eb)?;
        let duration_seconds = end_seconds - start_seconds;
        let beat_span = eb - sb;
        let effective_bpm = if beat_span <= LINEAR_EPSILON_BPM || duration_seconds <= 0.0 {
            self.bpm_at_beat(sb)?
        } else {
            SECONDS_PER_MINUTE * beat_span / duration_seconds
        };
        Ok(SpanIntegralSummary {
            start_beat: sb,
            end_beat: eb,
            start_seconds,
            end_seconds,
            duration_seconds,
            start_frame_exact: start_seconds * sr,
            end_frame_exact: end_seconds * sr,
            duration_frames_exact: duration_seconds * sr,
            effective_bpm,
        })
    }
}

pub fn seconds_to_frame(
    seconds: f64,
    sample_rate_hz: f64,
    rounding: FrameRoundingMode,
) -> Result<u64, TempoRampError> {
    let secs = validate_non_negative_seconds(seconds)?;
    let sr = validate_sample_rate(sample_rate_hz)?;
    round_non_negative_f64_to_u64(secs * sr, rounding)
}

pub fn frame_to_seconds(frame: u64, sample_rate_hz: f64) -> Result<f64, TempoRampError> {
    let sr = validate_sample_rate(sample_rate_hz)?;
    Ok(frame as f64 / sr)
}

#[cfg(test)]
mod tests;
