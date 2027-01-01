#[cfg(test)]
mod tests;

use std::fmt;

const DEFAULT_PPQ: u32 = 960;
const MIN_BPM: f64 = 20.0;
const MAX_BPM: f64 = 400.0;
const SECONDS_PER_MINUTE: f64 = 60.0;
const SMALL_RATIO_EPSILON: f64 = 1e-8;
const BISECTION_MAX_ITERATIONS: usize = 80;
const BISECTION_REL_TOLERANCE: f64 = 1e-13;

pub fn default_ppq() -> u32 {
    DEFAULT_PPQ
}

pub fn min_bpm() -> f64 {
    MIN_BPM
}

pub fn max_bpm() -> f64 {
    MAX_BPM
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TempoCurveKind {
    Hold,
    LinearRamp,
    ExponentialRamp,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TempoNode {
    pub tick: u64,
    pub bpm: f64,
    pub curve: TempoCurveKind,
}

impl TempoNode {
    pub fn new(tick: u64, bpm: f64, curve: TempoCurveKind) -> Self {
        Self { tick, bpm, curve }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TempoSegment {
    pub start_tick: u64,
    pub end_tick: u64,
    pub start_bpm: f64,
    pub end_bpm: f64,
    pub curve: TempoCurveKind,
    pub start_seconds: f64,
    pub end_seconds: f64,
}

impl TempoSegment {
    pub fn duration_ticks(&self) -> u64 {
        self.end_tick.saturating_sub(self.start_tick)
    }

    pub fn duration_seconds(&self) -> f64 {
        self.end_seconds - self.start_seconds
    }

    pub fn bpm_at_tick(&self, tick: f64) -> f64 {
        let start = self.start_tick as f64;
        let span = self.duration_ticks() as f64;
        if span <= 0.0 {
            return self.start_bpm;
        }
        let u = ((tick - start) / span).clamp(0.0, 1.0);
        match self.curve {
            TempoCurveKind::Hold => self.start_bpm,
            TempoCurveKind::LinearRamp => self.start_bpm + (self.end_bpm - self.start_bpm) * u,
            TempoCurveKind::ExponentialRamp => {
                let ratio = self.end_bpm / self.start_bpm;
                self.start_bpm * ratio.powf(u)
            }
        }
    }

    pub fn elapsed_seconds_at_tick(&self, tick: f64, ppq: u32) -> f64 {
        let start = self.start_tick as f64;
        let span = self.duration_ticks() as f64;
        let delta_tick = (tick - start).clamp(0.0, span);
        if delta_tick <= 0.0 {
            return 0.0;
        }
        integrate_segment_seconds(
            delta_tick,
            span,
            self.start_bpm,
            self.end_bpm,
            self.curve,
            ppq,
        )
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum TempoMapError {
    InvalidPpq {
        ppq: u32,
    },
    EmptyTempoMap,
    MissingOriginNode {
        first_tick: u64,
    },
    NonIncreasingNodeTick {
        index: usize,
        previous_tick: u64,
        current_tick: u64,
    },
    NonFiniteValue {
        field: &'static str,
    },
    BpmOutOfRange {
        index: usize,
        bpm: f64,
        min_bpm: f64,
        max_bpm: f64,
    },
    NegativeTick {
        tick: f64,
    },
    NegativeSeconds {
        seconds: f64,
    },
    NegativeSamples {
        samples: f64,
    },
    NegativeBeat {
        beat: f64,
    },
    InvalidSampleRate {
        sample_rate_hz: f64,
    },
    NumericOverflow {
        operation: &'static str,
    },
}

impl fmt::Display for TempoMapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPpq { ppq } => {
                write!(f, "每四分音符脉冲数必须为正整数，当前值为 {ppq}")
            }
            Self::EmptyTempoMap => {
                write!(f, "速度映射表不能为空，至少需要包含零脉冲起点节点")
            }
            Self::MissingOriginNode { first_tick } => {
                write!(
                    f,
                    "速度映射表首个节点必须位于 0 脉冲起点，当前首个节点为 {first_tick}"
                )
            }
            Self::NonIncreasingNodeTick {
                index,
                previous_tick,
                current_tick,
            } => {
                write!(
                    f,
                    "第 {index} 个速度节点的脉冲位置必须严格递增：前序为 {previous_tick}，当前为 {current_tick}"
                )
            }
            Self::NonFiniteValue { field } => {
                write!(f, "字段「{field}」包含非有限数值")
            }
            Self::BpmOutOfRange {
                index,
                bpm,
                min_bpm,
                max_bpm,
            } => {
                write!(
                    f,
                    "第 {index} 个速度节点的每分钟拍数 {bpm} 超出合法区间 [{min_bpm}, {max_bpm}]"
                )
            }
            Self::NegativeTick { tick } => {
                write!(f, "脉冲位置不能为负数，当前值为 {tick}")
            }
            Self::NegativeSeconds { seconds } => {
                write!(f, "时间秒数不能为负数，当前值为 {seconds}")
            }
            Self::NegativeSamples { samples } => {
                write!(f, "采样位置不能为负数，当前值为 {samples}")
            }
            Self::NegativeBeat { beat } => {
                write!(f, "拍号位置不能为负数，当前值为 {beat}")
            }
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(f, "采样率必须为正有限数值，当前值为 {sample_rate_hz}")
            }
            Self::NumericOverflow { operation } => {
                write!(f, "执行「{operation}」时发生数值溢出或非有限结果")
            }
        }
    }
}

impl std::error::Error for TempoMapError {}

#[derive(Debug, Clone, PartialEq)]
pub struct TempoMap {
    ppq: u32,
    nodes: Vec<TempoNode>,
    segments: Vec<TempoSegment>,
    tail_tick: u64,
    tail_seconds: f64,
    tail_bpm: f64,
}

impl TempoMap {
    pub fn new(ppq: u32, nodes: Vec<TempoNode>) -> Result<Self, TempoMapError> {
        if ppq == 0 {
            return Err(TempoMapError::InvalidPpq { ppq });
        }
        let Some(first) = nodes.first() else {
            return Err(TempoMapError::EmptyTempoMap);
        };
        if first.tick != 0 {
            return Err(TempoMapError::MissingOriginNode {
                first_tick: first.tick,
            });
        }

        for (index, node) in nodes.iter().enumerate() {
            validate_bpm(index, node.bpm)?;
            if index > 0 {
                let previous_tick = nodes[index - 1].tick;
                if node.tick <= previous_tick {
                    return Err(TempoMapError::NonIncreasingNodeTick {
                        index,
                        previous_tick,
                        current_tick: node.tick,
                    });
                }
            }
        }

        let mut segments = Vec::with_capacity(nodes.len().saturating_sub(1));
        let mut cumulative_seconds = 0.0;

        for pair in nodes.windows(2) {
            let start = pair[0];
            let end = pair[1];
            let span = (end.tick - start.tick) as f64;
            let duration_seconds =
                integrate_segment_seconds(span, span, start.bpm, end.bpm, start.curve, ppq);
            let end_seconds = cumulative_seconds + duration_seconds;
            if !duration_seconds.is_finite() || !end_seconds.is_finite() {
                return Err(TempoMapError::NumericOverflow {
                    operation: "构建分段速度积分表",
                });
            }
            segments.push(TempoSegment {
                start_tick: start.tick,
                end_tick: end.tick,
                start_bpm: start.bpm,
                end_bpm: end.bpm,
                curve: start.curve,
                start_seconds: cumulative_seconds,
                end_seconds,
            });
            cumulative_seconds = end_seconds;
        }

        let last = nodes[nodes.len() - 1];
        Ok(Self {
            ppq,
            nodes,
            segments,
            tail_tick: last.tick,
            tail_seconds: cumulative_seconds,
            tail_bpm: last.bpm,
        })
    }

    pub fn with_default_ppq(nodes: Vec<TempoNode>) -> Result<Self, TempoMapError> {
        Self::new(DEFAULT_PPQ, nodes)
    }

    pub fn constant(ppq: u32, bpm: f64) -> Result<Self, TempoMapError> {
        Self::new(ppq, vec![TempoNode::new(0, bpm, TempoCurveKind::Hold)])
    }

    pub fn ppq(&self) -> u32 {
        self.ppq
    }

    pub fn nodes(&self) -> &[TempoNode] {
        &self.nodes
    }

    pub fn segments(&self) -> &[TempoSegment] {
        &self.segments
    }

    pub fn total_mapped_ticks(&self) -> u64 {
        self.tail_tick
    }

    pub fn total_mapped_seconds(&self) -> f64 {
        self.tail_seconds
    }

    pub fn bpm_at_tick(&self, tick: f64) -> Result<f64, TempoMapError> {
        let tick = validate_non_negative_tick(tick)?;
        if tick >= self.tail_tick as f64 || self.segments.is_empty() {
            return Ok(self.tail_bpm);
        }
        let seg_index = self.find_segment_index_for_tick(tick);
        let seg = self.segments[seg_index];
        Ok(seg.bpm_at_tick(tick))
    }

    pub fn bpm_at_seconds(&self, seconds: f64) -> Result<f64, TempoMapError> {
        let tick = self.seconds_to_tick(seconds)?;
        self.bpm_at_tick(tick)
    }

    pub fn tick_to_seconds(&self, tick: f64) -> Result<f64, TempoMapError> {
        let tick = validate_non_negative_tick(tick)?;
        if tick == 0.0 {
            return Ok(0.0);
        }

        let tail_tick_f = self.tail_tick as f64;
        if tick >= tail_tick_f || self.segments.is_empty() {
            let delta = tick - tail_tick_f;
            let seconds = self.tail_seconds
                + (delta * SECONDS_PER_MINUTE) / (self.ppq as f64 * self.tail_bpm);
            if !seconds.is_finite() {
                return Err(TempoMapError::NumericOverflow {
                    operation: "脉冲转秒",
                });
            }
            return Ok(seconds);
        }

        let seg_index = self.find_segment_index_for_tick(tick);
        let seg = self.segments[seg_index];
        let seconds = seg.start_seconds + seg.elapsed_seconds_at_tick(tick, self.ppq);
        if !seconds.is_finite() {
            return Err(TempoMapError::NumericOverflow {
                operation: "脉冲转秒",
            });
        }
        Ok(seconds)
    }

    pub fn seconds_to_tick(&self, seconds: f64) -> Result<f64, TempoMapError> {
        let seconds = validate_non_negative_seconds(seconds)?;
        if seconds == 0.0 {
            return Ok(0.0);
        }

        if seconds >= self.tail_seconds || self.segments.is_empty() {
            let delta_seconds = seconds - self.tail_seconds;
            let tick = self.tail_tick as f64
                + (delta_seconds * self.ppq as f64 * self.tail_bpm) / SECONDS_PER_MINUTE;
            if !tick.is_finite() {
                return Err(TempoMapError::NumericOverflow {
                    operation: "秒转脉冲",
                });
            }
            return Ok(tick);
        }

        let seg_index = self.find_segment_index_for_seconds(seconds);
        let seg = self.segments[seg_index];
        if seconds <= seg.start_seconds {
            return Ok(seg.start_tick as f64);
        }
        if seconds >= seg.end_seconds {
            return Ok(seg.end_tick as f64);
        }

        let target_elapsed = seconds - seg.start_seconds;
        let tick = bisect_segment_tick(&seg, target_elapsed, self.ppq);
        if !tick.is_finite() {
            return Err(TempoMapError::NumericOverflow {
                operation: "秒转脉冲",
            });
        }
        Ok(tick)
    }

    pub fn tick_to_samples(&self, tick: f64, sample_rate_hz: f64) -> Result<f64, TempoMapError> {
        validate_sample_rate(sample_rate_hz)?;
        let seconds = self.tick_to_seconds(tick)?;
        let samples = seconds * sample_rate_hz;
        if !samples.is_finite() {
            return Err(TempoMapError::NumericOverflow {
                operation: "脉冲转采样",
            });
        }
        Ok(samples)
    }

    pub fn samples_to_tick(&self, samples: f64, sample_rate_hz: f64) -> Result<f64, TempoMapError> {
        validate_sample_rate(sample_rate_hz)?;
        let samples = validate_non_negative_samples(samples)?;
        if samples == 0.0 {
            return Ok(0.0);
        }
        let seconds = samples / sample_rate_hz;
        if !seconds.is_finite() {
            return Err(TempoMapError::NumericOverflow {
                operation: "采样转脉冲",
            });
        }
        self.seconds_to_tick(seconds)
    }

    pub fn tick_to_sample_frame(
        &self,
        tick: f64,
        sample_rate_hz: f64,
    ) -> Result<u64, TempoMapError> {
        let samples = self.tick_to_samples(tick, sample_rate_hz)?;
        let rounded = samples.round();
        if !rounded.is_finite() || rounded < 0.0 || rounded > u64::MAX as f64 {
            return Err(TempoMapError::NumericOverflow {
                operation: "脉冲转采样帧索引",
            });
        }
        Ok(rounded as u64)
    }

    pub fn beat_to_seconds(&self, beat: f64) -> Result<f64, TempoMapError> {
        let beat = validate_non_negative_beat(beat)?;
        let tick = beat * self.ppq as f64;
        if !tick.is_finite() {
            return Err(TempoMapError::NumericOverflow {
                operation: "拍号转秒",
            });
        }
        self.tick_to_seconds(tick)
    }

    pub fn seconds_to_beat(&self, seconds: f64) -> Result<f64, TempoMapError> {
        let tick = self.seconds_to_tick(seconds)?;
        let beat = tick / self.ppq as f64;
        if !beat.is_finite() {
            return Err(TempoMapError::NumericOverflow {
                operation: "秒转拍号",
            });
        }
        Ok(beat)
    }

    fn find_segment_index_for_tick(&self, tick: f64) -> usize {
        let idx = self
            .segments
            .partition_point(|seg| (seg.end_tick as f64) <= tick);
        idx.min(self.segments.len().saturating_sub(1))
    }

    fn find_segment_index_for_seconds(&self, seconds: f64) -> usize {
        let idx = self
            .segments
            .partition_point(|seg| seg.end_seconds <= seconds);
        idx.min(self.segments.len().saturating_sub(1))
    }
}

fn validate_bpm(index: usize, bpm: f64) -> Result<(), TempoMapError> {
    if !bpm.is_finite() {
        return Err(TempoMapError::NonFiniteValue {
            field: "每分钟拍数",
        });
    }
    if !(MIN_BPM..=MAX_BPM).contains(&bpm) {
        return Err(TempoMapError::BpmOutOfRange {
            index,
            bpm,
            min_bpm: MIN_BPM,
            max_bpm: MAX_BPM,
        });
    }
    Ok(())
}

fn validate_non_negative_tick(tick: f64) -> Result<f64, TempoMapError> {
    if !tick.is_finite() {
        return Err(TempoMapError::NonFiniteValue {
            field: "脉冲位置"
        });
    }
    if tick < 0.0 {
        return Err(TempoMapError::NegativeTick { tick });
    }
    if tick == 0.0 {
        return Ok(0.0);
    }
    Ok(tick)
}

fn validate_non_negative_seconds(seconds: f64) -> Result<f64, TempoMapError> {
    if !seconds.is_finite() {
        return Err(TempoMapError::NonFiniteValue {
            field: "时间秒数"
        });
    }
    if seconds < 0.0 {
        return Err(TempoMapError::NegativeSeconds { seconds });
    }
    if seconds == 0.0 {
        return Ok(0.0);
    }
    Ok(seconds)
}

fn validate_non_negative_samples(samples: f64) -> Result<f64, TempoMapError> {
    if !samples.is_finite() {
        return Err(TempoMapError::NonFiniteValue {
            field: "采样位置"
        });
    }
    if samples < 0.0 {
        return Err(TempoMapError::NegativeSamples { samples });
    }
    if samples == 0.0 {
        return Ok(0.0);
    }
    Ok(samples)
}

fn validate_non_negative_beat(beat: f64) -> Result<f64, TempoMapError> {
    if !beat.is_finite() {
        return Err(TempoMapError::NonFiniteValue {
            field: "拍号位置"
        });
    }
    if beat < 0.0 {
        return Err(TempoMapError::NegativeBeat { beat });
    }
    if beat == 0.0 {
        return Ok(0.0);
    }
    Ok(beat)
}

fn validate_sample_rate(sample_rate_hz: f64) -> Result<(), TempoMapError> {
    if !sample_rate_hz.is_finite() {
        return Err(TempoMapError::NonFiniteValue { field: "采样率" });
    }
    if sample_rate_hz <= 0.0 {
        return Err(TempoMapError::InvalidSampleRate { sample_rate_hz });
    }
    Ok(())
}

fn integrate_segment_seconds(
    delta_tick: f64,
    span_ticks: f64,
    start_bpm: f64,
    end_bpm: f64,
    curve: TempoCurveKind,
    ppq: u32,
) -> f64 {
    if delta_tick <= 0.0 || span_ticks <= 0.0 {
        return 0.0;
    }
    let base_seconds = (delta_tick * SECONDS_PER_MINUTE) / (ppq as f64 * start_bpm);
    match curve {
        TempoCurveKind::Hold => base_seconds,
        TempoCurveKind::LinearRamp => {
            let u = delta_tick / span_ticks;
            let r = ((end_bpm - start_bpm) * u) / start_bpm;
            let factor = if r.abs() <= SMALL_RATIO_EPSILON {
                1.0 - r * (0.5 - r * (1.0 / 3.0 - r * 0.25))
            } else {
                r.ln_1p() / r
            };
            base_seconds * factor
        }
        TempoCurveKind::ExponentialRamp => {
            let u = delta_tick / span_ticks;
            let z = u * (end_bpm / start_bpm).ln();
            let factor = if z.abs() <= SMALL_RATIO_EPSILON {
                1.0 - z * (0.5 - z * (1.0 / 6.0 - z / 24.0))
            } else {
                -((-z).exp_m1()) / z
            };
            base_seconds * factor
        }
    }
}

fn bisect_segment_tick(seg: &TempoSegment, target_elapsed: f64, ppq: u32) -> f64 {
    let mut lo = seg.start_tick as f64;
    let mut hi = seg.end_tick as f64;

    for _ in 0..BISECTION_MAX_ITERATIONS {
        let mid = 0.5 * (lo + hi);
        if (hi - lo) <= BISECTION_REL_TOLERANCE * hi.max(1.0) {
            return mid;
        }
        let mid_elapsed = seg.elapsed_seconds_at_tick(mid, ppq);
        if mid_elapsed < target_elapsed {
            lo = mid;
        } else {
            hi = mid;
        }
    }

    0.5 * (lo + hi)
}
