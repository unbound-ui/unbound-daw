use std::error::Error;
use std::fmt;

#[cfg(test)]
mod tests;

const MIN_VALID_BPM: f64 = 1.0;
const MAX_VALID_BPM: f64 = 1000.0;
const LINEAR_EPSILON: f64 = 1e-9;
const SIMPSON_SUBINTERVALS: usize = 64;
const BISECTION_STEPS: usize = 64;

#[derive(Debug, Clone, PartialEq)]
pub enum TempoCurveSnapError {
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidBpm {
        bpm: f64,
    },
    InvalidBpmBounds {
        min_bpm: f64,
        max_bpm: f64,
    },
    InvalidBeat {
        beat: f64,
    },
    InvalidGrid {
        grid_beats: f64,
    },
    InvalidTolerance {
        tolerance_beats: f64,
    },
    InvalidBpmStep {
        bpm_step: f64,
    },
    InvalidDuration {
        seconds: f64,
    },
    EmptyCurve,
    NonMonotonicBeats {
        index: usize,
        previous_beat: f64,
        current_beat: f64,
    },
    InvalidCurveCurvature {
        curvature: f64,
    },
    InvalidParabolicBpm {
        index: usize,
        sample_bpm: f64,
    },
    InvalidBlockRange {
        start_sample: u64,
        end_sample: u64,
    },
    NumericalOverflow,
}

impl fmt::Display for TempoCurveSnapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(f, "采样率必须大于零，当前值为 {sample_rate_hz}")
            }
            Self::InvalidBpm { bpm } => {
                write!(f, "拍速必须为有限正数，当前值为 {bpm}")
            }
            Self::InvalidBpmBounds { min_bpm, max_bpm } => {
                write!(f, "拍速上下界非法：下界 {min_bpm}，上界 {max_bpm}")
            }
            Self::InvalidBeat { beat } => {
                write!(f, "拍号必须为有限非负数，当前值为 {beat}")
            }
            Self::InvalidGrid { grid_beats } => {
                write!(f, "吸附网格步长必须为有限正数，当前值为 {grid_beats}")
            }
            Self::InvalidTolerance { tolerance_beats } => {
                write!(f, "吸附容差必须为有限非负数，当前值为 {tolerance_beats}")
            }
            Self::InvalidBpmStep { bpm_step } => {
                write!(f, "拍速吸附步长必须为有限正数，当前值为 {bpm_step}")
            }
            Self::InvalidDuration { seconds } => {
                write!(f, "时间秒数必须为有限非负数，当前值为 {seconds}")
            }
            Self::EmptyCurve => write!(f, "变速曲线节点列表不能为空"),
            Self::NonMonotonicBeats {
                index,
                previous_beat,
                current_beat,
            } => write!(
                f,
                "第 {index} 个节点拍号必须严格递增：前一拍 {previous_beat}，当前拍 {current_beat}"
            ),
            Self::InvalidCurveCurvature { curvature } => {
                write!(f, "抛物线曲率必须为有限数值，当前值为 {curvature}")
            }
            Self::InvalidParabolicBpm { index, sample_bpm } => {
                write!(f, "第 {index} 段抛物线拍速采样非法：{sample_bpm}")
            }
            Self::InvalidBlockRange {
                start_sample,
                end_sample,
            } => write!(
                f,
                "采样区间非法：起始采样点 {start_sample} 大于结束采样点 {end_sample}"
            ),
            Self::NumericalOverflow => write!(f, "时间或采样点换算发生数值溢出"),
        }
    }
}

impl Error for TempoCurveSnapError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CurveSegmentKind {
    Step,
    Linear,
    Parabolic { curvature: f64 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SnapMode {
    Off,
    Nearest,
    Floor,
    Ceil,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SampleRoundingMode {
    Nearest,
    Floor,
    Ceil,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TempoSnapConfig {
    pub grid_beats: f64,
    pub tolerance_beats: f64,
    pub mode: SnapMode,
    pub bpm_step: Option<f64>,
}

impl TempoSnapConfig {
    pub fn new(
        grid_beats: f64,
        tolerance_beats: f64,
        mode: SnapMode,
        bpm_step: Option<f64>,
    ) -> Result<Self, TempoCurveSnapError> {
        let config = Self {
            grid_beats,
            tolerance_beats,
            mode,
            bpm_step,
        };
        config.validate()?;
        Ok(config)
    }

    pub fn validate(&self) -> Result<(), TempoCurveSnapError> {
        if !self.grid_beats.is_finite() || self.grid_beats <= 0.0 {
            return Err(TempoCurveSnapError::InvalidGrid {
                grid_beats: self.grid_beats,
            });
        }
        if !self.tolerance_beats.is_finite() || self.tolerance_beats < 0.0 {
            return Err(TempoCurveSnapError::InvalidTolerance {
                tolerance_beats: self.tolerance_beats,
            });
        }
        if let Some(step) = self.bpm_step
            && (!step.is_finite() || step <= 0.0)
        {
            return Err(TempoCurveSnapError::InvalidBpmStep { bpm_step: step });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TempoNode {
    pub beat: f64,
    pub bpm: f64,
    pub segment_kind: CurveSegmentKind,
}

impl TempoNode {
    pub fn new(beat: f64, bpm: f64, segment_kind: CurveSegmentKind) -> Self {
        Self {
            beat,
            bpm,
            segment_kind,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SnapNodeResult {
    pub original_beat: f64,
    pub snapped_beat: f64,
    pub original_bpm: f64,
    pub snapped_bpm: f64,
    pub beat_snapped: bool,
    pub bpm_snapped: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlayheadConversion {
    pub seconds: f64,
    pub beat: f64,
    pub sample_index: u64,
    pub bpm: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SampleRangeConversion {
    pub start_sample: u64,
    pub end_sample: u64,
    pub start_seconds: f64,
    pub end_seconds: f64,
    pub start_beat: f64,
    pub end_beat: f64,
    pub frame_count: u64,
}

pub fn snap_beat(beat: f64, config: &TempoSnapConfig) -> Result<(f64, bool), TempoCurveSnapError> {
    if !beat.is_finite() || beat < 0.0 {
        return Err(TempoCurveSnapError::InvalidBeat { beat });
    }
    config.validate()?;
    if config.mode == SnapMode::Off {
        return Ok((beat, false));
    }
    let ratio = beat / config.grid_beats;
    let snapped_ratio = match config.mode {
        SnapMode::Off => ratio,
        SnapMode::Nearest => ratio.round(),
        SnapMode::Floor => ratio.floor(),
        SnapMode::Ceil => ratio.ceil(),
    };
    let candidate = (snapped_ratio * config.grid_beats).max(0.0);
    if (candidate - beat).abs() <= config.tolerance_beats {
        Ok((candidate, (candidate - beat).abs() > 0.0))
    } else {
        Ok((beat, false))
    }
}

pub fn snap_bpm(
    bpm: f64,
    bpm_step: Option<f64>,
    min_bpm: f64,
    max_bpm: f64,
) -> Result<(f64, bool), TempoCurveSnapError> {
    validate_bpm_bounds(min_bpm, max_bpm)?;
    if !bpm.is_finite() || bpm < min_bpm || bpm > max_bpm {
        return Err(TempoCurveSnapError::InvalidBpm { bpm });
    }
    let Some(step) = bpm_step else {
        return Ok((bpm, false));
    };
    if !step.is_finite() || step <= 0.0 {
        return Err(TempoCurveSnapError::InvalidBpmStep { bpm_step: step });
    }
    let candidate = ((bpm / step).round() * step).clamp(min_bpm, max_bpm);
    Ok((candidate, (candidate - bpm).abs() > 0.0))
}

pub fn snap_node(
    node: &TempoNode,
    config: &TempoSnapConfig,
    min_bpm: f64,
    max_bpm: f64,
) -> Result<SnapNodeResult, TempoCurveSnapError> {
    let (snapped_beat, beat_snapped) = snap_beat(node.beat, config)?;
    let (snapped_bpm, bpm_snapped) = snap_bpm(node.bpm, config.bpm_step, min_bpm, max_bpm)?;
    Ok(SnapNodeResult {
        original_beat: node.beat,
        snapped_beat,
        original_bpm: node.bpm,
        snapped_bpm,
        beat_snapped,
        bpm_snapped,
    })
}

fn validate_bpm_bounds(min_bpm: f64, max_bpm: f64) -> Result<(), TempoCurveSnapError> {
    if !min_bpm.is_finite() || !max_bpm.is_finite() || min_bpm <= 0.0 || min_bpm > max_bpm {
        return Err(TempoCurveSnapError::InvalidBpmBounds { min_bpm, max_bpm });
    }
    Ok(())
}

fn eval_segment_bpm(start_bpm: f64, end_bpm: f64, kind: CurveSegmentKind, t: f64) -> f64 {
    match kind {
        CurveSegmentKind::Step => start_bpm,
        CurveSegmentKind::Linear => start_bpm + (end_bpm - start_bpm) * t,
        CurveSegmentKind::Parabolic { curvature } => {
            start_bpm + (end_bpm - start_bpm) * t + curvature * t * (1.0 - t)
        }
    }
}

fn integrate_segment_seconds(
    index: usize,
    delta_beat: f64,
    start_bpm: f64,
    end_bpm: f64,
    kind: CurveSegmentKind,
) -> Result<f64, TempoCurveSnapError> {
    if delta_beat <= 0.0 {
        return Ok(0.0);
    }
    let seconds = match kind {
        CurveSegmentKind::Step => 60.0 * delta_beat / start_bpm,
        CurveSegmentKind::Linear => {
            let diff = end_bpm - start_bpm;
            if diff.abs() <= LINEAR_EPSILON {
                60.0 * delta_beat / (0.5 * (start_bpm + end_bpm))
            } else {
                60.0 * delta_beat * (end_bpm / start_bpm).ln() / diff
            }
        }
        CurveSegmentKind::Parabolic { curvature } => {
            let n = SIMPSON_SUBINTERVALS;
            let h = 1.0 / (n as f64);
            let mut sum = 0.0;
            for step in 0..=n {
                let t = (step as f64) * h;
                let bpm = eval_segment_bpm(
                    start_bpm,
                    end_bpm,
                    CurveSegmentKind::Parabolic { curvature },
                    t,
                );
                if !bpm.is_finite() || bpm <= 0.0 {
                    return Err(TempoCurveSnapError::InvalidParabolicBpm {
                        index,
                        sample_bpm: bpm,
                    });
                }
                let weight = if step == 0 || step == n {
                    1.0
                } else if step % 2 == 1 {
                    4.0
                } else {
                    2.0
                };
                sum += weight / bpm;
            }
            60.0 * delta_beat * (h / 3.0) * sum
        }
    };
    if !seconds.is_finite() || seconds < 0.0 {
        return Err(TempoCurveSnapError::NumericalOverflow);
    }
    Ok(seconds)
}

#[derive(Debug, Clone, PartialEq)]
pub struct TempoCurveSpec {
    nodes: Vec<TempoNode>,
    sample_rate_hz: u32,
    min_bpm: f64,
    max_bpm: f64,
    prefix_seconds: Vec<f64>,
}

impl TempoCurveSpec {
    pub fn new(nodes: Vec<TempoNode>, sample_rate_hz: u32) -> Result<Self, TempoCurveSnapError> {
        Self::with_bpm_bounds(nodes, sample_rate_hz, MIN_VALID_BPM, MAX_VALID_BPM)
    }

    pub fn with_bpm_bounds(
        nodes: Vec<TempoNode>,
        sample_rate_hz: u32,
        min_bpm: f64,
        max_bpm: f64,
    ) -> Result<Self, TempoCurveSnapError> {
        if sample_rate_hz == 0 {
            return Err(TempoCurveSnapError::InvalidSampleRate { sample_rate_hz });
        }
        validate_bpm_bounds(min_bpm, max_bpm)?;
        if nodes.is_empty() {
            return Err(TempoCurveSnapError::EmptyCurve);
        }
        for (index, node) in nodes.iter().enumerate() {
            if !node.beat.is_finite() || node.beat < 0.0 {
                return Err(TempoCurveSnapError::InvalidBeat { beat: node.beat });
            }
            if !node.bpm.is_finite() || node.bpm < min_bpm || node.bpm > max_bpm {
                return Err(TempoCurveSnapError::InvalidBpm { bpm: node.bpm });
            }
            if let CurveSegmentKind::Parabolic { curvature } = node.segment_kind
                && !curvature.is_finite()
            {
                return Err(TempoCurveSnapError::InvalidCurveCurvature { curvature });
            }
            if index > 0 {
                let prev = nodes[index - 1].beat;
                if node.beat <= prev {
                    return Err(TempoCurveSnapError::NonMonotonicBeats {
                        index,
                        previous_beat: prev,
                        current_beat: node.beat,
                    });
                }
            }
        }
        let mut prefix_seconds = Vec::with_capacity(nodes.len());
        let first_seconds = 60.0 * nodes[0].beat / nodes[0].bpm;
        if !first_seconds.is_finite() || first_seconds < 0.0 {
            return Err(TempoCurveSnapError::NumericalOverflow);
        }
        prefix_seconds.push(first_seconds);
        for index in 0..nodes.len() - 1 {
            let left = nodes[index];
            let right = nodes[index + 1];
            let delta = integrate_segment_seconds(
                index,
                right.beat - left.beat,
                left.bpm,
                right.bpm,
                left.segment_kind,
            )?;
            let next_total = prefix_seconds[index] + delta;
            if !next_total.is_finite() {
                return Err(TempoCurveSnapError::NumericalOverflow);
            }
            prefix_seconds.push(next_total);
        }
        Ok(Self {
            nodes,
            sample_rate_hz,
            min_bpm,
            max_bpm,
            prefix_seconds,
        })
    }

    pub fn nodes(&self) -> &[TempoNode] {
        &self.nodes
    }

    pub fn sample_rate_hz(&self) -> u32 {
        self.sample_rate_hz
    }

    pub fn snap_all_nodes(
        &self,
        config: &TempoSnapConfig,
    ) -> Result<Vec<SnapNodeResult>, TempoCurveSnapError> {
        let mut results = Vec::with_capacity(self.nodes.len());
        for node in &self.nodes {
            results.push(snap_node(node, config, self.min_bpm, self.max_bpm)?);
        }
        Ok(results)
    }

    pub fn bpm_at_beat(&self, beat: f64) -> Result<f64, TempoCurveSnapError> {
        if !beat.is_finite() || beat < 0.0 {
            return Err(TempoCurveSnapError::InvalidBeat { beat });
        }
        let first = self.nodes[0];
        if beat <= first.beat {
            return Ok(first.bpm);
        }
        let last_index = self.nodes.len() - 1;
        let last = self.nodes[last_index];
        if beat >= last.beat {
            return Ok(last.bpm);
        }
        let seg = self.find_segment_by_beat(beat);
        let left = self.nodes[seg];
        let right = self.nodes[seg + 1];
        let t = (beat - left.beat) / (right.beat - left.beat);
        let bpm = eval_segment_bpm(left.bpm, right.bpm, left.segment_kind, t);
        if !bpm.is_finite() || bpm <= 0.0 {
            return Err(TempoCurveSnapError::InvalidParabolicBpm {
                index: seg,
                sample_bpm: bpm,
            });
        }
        Ok(bpm)
    }

    pub fn seconds_at_beat(&self, beat: f64) -> Result<f64, TempoCurveSnapError> {
        if !beat.is_finite() || beat < 0.0 {
            return Err(TempoCurveSnapError::InvalidBeat { beat });
        }
        let first = self.nodes[0];
        if beat <= first.beat {
            let seconds = 60.0 * beat / first.bpm;
            if !seconds.is_finite() {
                return Err(TempoCurveSnapError::NumericalOverflow);
            }
            return Ok(seconds);
        }
        let last_index = self.nodes.len() - 1;
        let last = self.nodes[last_index];
        if beat >= last.beat {
            let extra = 60.0 * (beat - last.beat) / last.bpm;
            let total = self.prefix_seconds[last_index] + extra;
            if !total.is_finite() {
                return Err(TempoCurveSnapError::NumericalOverflow);
            }
            return Ok(total);
        }
        let seg = self.find_segment_by_beat(beat);
        let left = self.nodes[seg];
        let right = self.nodes[seg + 1];
        let local_beat = beat - left.beat;
        let span = right.beat - left.beat;
        let partial_bpm = match left.segment_kind {
            CurveSegmentKind::Step => left.bpm,
            CurveSegmentKind::Linear => {
                eval_segment_bpm(left.bpm, right.bpm, left.segment_kind, local_beat / span)
            }
            CurveSegmentKind::Parabolic { curvature } => {
                let u = local_beat / span;
                let scaled_curvature = curvature * u * u;
                let end_bpm = eval_segment_bpm(left.bpm, right.bpm, left.segment_kind, u);
                let delta = integrate_segment_seconds(
                    seg,
                    local_beat,
                    left.bpm,
                    end_bpm,
                    CurveSegmentKind::Parabolic {
                        curvature: scaled_curvature,
                    },
                )?;
                return Ok(self.prefix_seconds[seg] + delta);
            }
        };
        let delta =
            integrate_segment_seconds(seg, local_beat, left.bpm, partial_bpm, left.segment_kind)?;
        let total = self.prefix_seconds[seg] + delta;
        if !total.is_finite() {
            return Err(TempoCurveSnapError::NumericalOverflow);
        }
        Ok(total)
    }

    pub fn beat_at_seconds(&self, seconds: f64) -> Result<f64, TempoCurveSnapError> {
        if !seconds.is_finite() || seconds < 0.0 {
            return Err(TempoCurveSnapError::InvalidDuration { seconds });
        }
        let first_sec = self.prefix_seconds[0];
        let first_node = self.nodes[0];
        if seconds <= first_sec {
            return Ok(seconds * first_node.bpm / 60.0);
        }
        let last_index = self.nodes.len() - 1;
        let last_sec = self.prefix_seconds[last_index];
        let last_node = self.nodes[last_index];
        if seconds >= last_sec {
            return Ok(last_node.beat + (seconds - last_sec) * last_node.bpm / 60.0);
        }
        let seg = self.find_segment_by_seconds(seconds);
        let left = self.nodes[seg];
        let right = self.nodes[seg + 1];
        let target_delta = seconds - self.prefix_seconds[seg];
        if let CurveSegmentKind::Step = left.segment_kind {
            return Ok(left.beat + target_delta * left.bpm / 60.0);
        }
        let mut lo = left.beat;
        let mut hi = right.beat;
        for _ in 0..BISECTION_STEPS {
            let mid = 0.5 * (lo + hi);
            let mid_sec = self.seconds_at_beat(mid)?;
            if mid_sec < seconds {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        Ok(0.5 * (lo + hi))
    }

    pub fn seconds_to_sample(
        &self,
        seconds: f64,
        rounding: SampleRoundingMode,
    ) -> Result<u64, TempoCurveSnapError> {
        if !seconds.is_finite() || seconds < 0.0 {
            return Err(TempoCurveSnapError::InvalidDuration { seconds });
        }
        let exact = seconds * (self.sample_rate_hz as f64);
        let rounded = match rounding {
            SampleRoundingMode::Nearest => exact.round(),
            SampleRoundingMode::Floor => exact.floor(),
            SampleRoundingMode::Ceil => exact.ceil(),
        };
        if !rounded.is_finite() || rounded < 0.0 || rounded > (u64::MAX as f64) {
            return Err(TempoCurveSnapError::NumericalOverflow);
        }
        Ok(rounded as u64)
    }

    pub fn sample_to_seconds(&self, sample_index: u64) -> Result<f64, TempoCurveSnapError> {
        let seconds = (sample_index as f64) / (self.sample_rate_hz as f64);
        if !seconds.is_finite() {
            return Err(TempoCurveSnapError::NumericalOverflow);
        }
        Ok(seconds)
    }

    pub fn beat_to_playhead(
        &self,
        beat: f64,
        rounding: SampleRoundingMode,
    ) -> Result<PlayheadConversion, TempoCurveSnapError> {
        let seconds = self.seconds_at_beat(beat)?;
        let sample_index = self.seconds_to_sample(seconds, rounding)?;
        let bpm = self.bpm_at_beat(beat)?;
        Ok(PlayheadConversion {
            seconds,
            beat,
            sample_index,
            bpm,
        })
    }

    pub fn sample_to_playhead(
        &self,
        sample_index: u64,
    ) -> Result<PlayheadConversion, TempoCurveSnapError> {
        let seconds = self.sample_to_seconds(sample_index)?;
        let beat = self.beat_at_seconds(seconds)?;
        let bpm = self.bpm_at_beat(beat)?;
        Ok(PlayheadConversion {
            seconds,
            beat,
            sample_index,
            bpm,
        })
    }

    pub fn convert_sample_range(
        &self,
        start_sample: u64,
        end_sample: u64,
    ) -> Result<SampleRangeConversion, TempoCurveSnapError> {
        if start_sample > end_sample {
            return Err(TempoCurveSnapError::InvalidBlockRange {
                start_sample,
                end_sample,
            });
        }
        let start_seconds = self.sample_to_seconds(start_sample)?;
        let end_seconds = self.sample_to_seconds(end_sample)?;
        let start_beat = self.beat_at_seconds(start_seconds)?;
        let end_beat = self.beat_at_seconds(end_seconds)?;
        Ok(SampleRangeConversion {
            start_sample,
            end_sample,
            start_seconds,
            end_seconds,
            start_beat,
            end_beat,
            frame_count: end_sample - start_sample,
        })
    }

    pub fn checksum_fnv1a64(&self) -> u64 {
        let mut hash: u64 = 0xcbf29ce484222325;
        let prime: u64 = 0x100000001b3;
        let mut feed = |bytes: &[u8]| {
            for &byte in bytes {
                hash ^= u64::from(byte);
                hash = hash.wrapping_mul(prime);
            }
        };
        feed(&self.sample_rate_hz.to_le_bytes());
        feed(&self.min_bpm.to_bits().to_le_bytes());
        feed(&self.max_bpm.to_bits().to_le_bytes());
        for (node, prefix) in self.nodes.iter().zip(self.prefix_seconds.iter()) {
            feed(&node.beat.to_bits().to_le_bytes());
            feed(&node.bpm.to_bits().to_le_bytes());
            match node.segment_kind {
                CurveSegmentKind::Step => feed(&[0u8]),
                CurveSegmentKind::Linear => feed(&[1u8]),
                CurveSegmentKind::Parabolic { curvature } => {
                    feed(&[2u8]);
                    feed(&curvature.to_bits().to_le_bytes());
                }
            }
            feed(&prefix.to_bits().to_le_bytes());
        }
        hash
    }

    fn find_segment_by_beat(&self, beat: f64) -> usize {
        let mut lo = 0usize;
        let mut hi = self.nodes.len() - 1;
        while lo + 1 < hi {
            let mid = lo + (hi - lo) / 2;
            if self.nodes[mid].beat <= beat {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        lo
    }

    fn find_segment_by_seconds(&self, seconds: f64) -> usize {
        let mut lo = 0usize;
        let mut hi = self.prefix_seconds.len() - 1;
        while lo + 1 < hi {
            let mid = lo + (hi - lo) / 2;
            if self.prefix_seconds[mid] <= seconds {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        lo
    }
}
