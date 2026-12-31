use std::error::Error;
use std::fmt;

const SECONDS_PER_MINUTE: f64 = 60.0;
const MIN_TEMPO_BPM: f64 = 1.0;
const MAX_TEMPO_BPM: f64 = 999.0;
const FLAT_RATIO_EPS: f64 = 1e-9;
const CONTINUITY_BEAT_EPS: f64 = 1e-9;
const CONTINUITY_TIME_EPS: f64 = 1e-9;
const BOUNDARY_EPS: f64 = 1e-9;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TempoRampCurve {
    #[default]
    Linear,
    Logarithmic,
}

#[derive(Debug, Clone, PartialEq)]
pub enum TempoRampError {
    InvalidBeatRange { start_beat: f64, end_beat: f64 },
    InvalidTempo { bpm: f64 },
    InvalidTime { time_sec: f64 },
    InvalidSampleRate { sample_rate_hz: f64 },
    EmptyMap,
    NonContiguousSegment { expected: f64, actual: f64 },
    OutOfRange { value: f64, min: f64, max: f64 },
    NumericOverflow,
}

impl fmt::Display for TempoRampError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidBeatRange {
                start_beat,
                end_beat,
            } => write!(
                f,
                "拍号区间无效：起始拍 {start_beat} 与结束拍 {end_beat} 必须为有限数值且满足结束拍大于起始拍"
            ),
            Self::InvalidTempo { bpm } => write!(
                f,
                "速度值无效：{bpm} BPM 必须为有限数值且位于 [{MIN_TEMPO_BPM}, {MAX_TEMPO_BPM}] 范围内"
            ),
            Self::InvalidTime { time_sec } => {
                write!(f, "时间值无效：{time_sec} 秒必须为非负有限数值")
            }
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(f, "采样率无效：{sample_rate_hz} Hz 必须为正的有限数值")
            }
            Self::EmptyMap => write!(f, "速度映射表不能为空"),
            Self::NonContiguousSegment { expected, actual } => write!(
                f,
                "速度斜坡分段不连续：期望衔接值 {expected}，实际值 {actual}"
            ),
            Self::OutOfRange { value, min, max } => {
                write!(f, "查询值 {value} 超出有效范围 [{min}, {max}]")
            }
            Self::NumericOverflow => write!(f, "速度斜坡积分映射发生数值溢出或非有限结果"),
        }
    }
}

impl Error for TempoRampError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TempoRampSegment {
    start_beat: f64,
    end_beat: f64,
    start_time_sec: f64,
    duration_sec: f64,
    start_bpm: f64,
    end_bpm: f64,
    curve: TempoRampCurve,
}

impl TempoRampSegment {
    pub fn new(
        start_beat: f64,
        end_beat: f64,
        start_time_sec: f64,
        start_bpm: f64,
        end_bpm: f64,
        curve: TempoRampCurve,
    ) -> Result<Self, TempoRampError> {
        validate_beat_range(start_beat, end_beat)?;
        validate_time(start_time_sec)?;
        validate_tempo(start_bpm)?;
        validate_tempo(end_bpm)?;
        let beat_len = end_beat - start_beat;
        let duration_sec = integrate_normalized_duration(beat_len, start_bpm, end_bpm, curve, 1.0)?;
        let end_time_sec = start_time_sec + duration_sec;
        if !duration_sec.is_finite() || duration_sec <= 0.0 || !end_time_sec.is_finite() {
            return Err(TempoRampError::NumericOverflow);
        }
        Ok(Self {
            start_beat,
            end_beat,
            start_time_sec,
            duration_sec,
            start_bpm,
            end_bpm,
            curve,
        })
    }

    pub fn start_beat(&self) -> f64 {
        self.start_beat
    }

    pub fn end_beat(&self) -> f64 {
        self.end_beat
    }

    pub fn beat_len(&self) -> f64 {
        self.end_beat - self.start_beat
    }

    pub fn start_time_sec(&self) -> f64 {
        self.start_time_sec
    }

    pub fn end_time_sec(&self) -> f64 {
        self.start_time_sec + self.duration_sec
    }

    pub fn duration_sec(&self) -> f64 {
        self.duration_sec
    }

    pub fn start_bpm(&self) -> f64 {
        self.start_bpm
    }

    pub fn end_bpm(&self) -> f64 {
        self.end_bpm
    }

    pub fn curve(&self) -> TempoRampCurve {
        self.curve
    }

    pub fn average_bpm(&self) -> f64 {
        SECONDS_PER_MINUTE * self.beat_len() / self.duration_sec
    }

    pub fn tempo_at_beat(&self, beat: f64) -> Result<f64, TempoRampError> {
        let u = self.normalized_beat(beat)?;
        Ok(evaluate_tempo_at_u(
            self.start_bpm,
            self.end_bpm,
            self.curve,
            u,
        ))
    }

    pub fn beat_to_seconds(&self, beat: f64) -> Result<f64, TempoRampError> {
        let u = self.normalized_beat(beat)?;
        if u == 0.0 {
            return Ok(self.start_time_sec);
        }
        if u == 1.0 {
            return Ok(self.end_time_sec());
        }
        let dt = integrate_normalized_duration(
            self.beat_len(),
            self.start_bpm,
            self.end_bpm,
            self.curve,
            u,
        )?;
        let time_sec = self.start_time_sec + dt;
        if !time_sec.is_finite() {
            return Err(TempoRampError::NumericOverflow);
        }
        Ok(time_sec)
    }

    pub fn seconds_to_beat(&self, time_sec: f64) -> Result<f64, TempoRampError> {
        validate_time(time_sec)?;
        let end_time_sec = self.end_time_sec();
        if time_sec < self.start_time_sec - BOUNDARY_EPS || time_sec > end_time_sec + BOUNDARY_EPS {
            return Err(TempoRampError::OutOfRange {
                value: time_sec,
                min: self.start_time_sec,
                max: end_time_sec,
            });
        }
        if time_sec <= self.start_time_sec {
            return Ok(self.start_beat);
        }
        if time_sec >= end_time_sec {
            return Ok(self.end_beat);
        }
        let dt = time_sec - self.start_time_sec;
        let u = invert_normalized_duration(
            self.beat_len(),
            self.start_bpm,
            self.end_bpm,
            self.curve,
            dt,
        )?;
        let beat = self.start_beat + u.clamp(0.0, 1.0) * self.beat_len();
        if !beat.is_finite() {
            return Err(TempoRampError::NumericOverflow);
        }
        Ok(beat)
    }

    pub fn tempo_at_seconds(&self, time_sec: f64) -> Result<f64, TempoRampError> {
        let beat = self.seconds_to_beat(time_sec)?;
        self.tempo_at_beat(beat)
    }

    pub fn split_at_beat(&self, split_beat: f64) -> Result<(Self, Self), TempoRampError> {
        if !split_beat.is_finite() || split_beat <= self.start_beat || split_beat >= self.end_beat {
            return Err(TempoRampError::OutOfRange {
                value: split_beat,
                min: self.start_beat,
                max: self.end_beat,
            });
        }
        let split_bpm = self.tempo_at_beat(split_beat)?;
        let split_time = self.beat_to_seconds(split_beat)?;
        let left = Self::new(
            self.start_beat,
            split_beat,
            self.start_time_sec,
            self.start_bpm,
            split_bpm,
            self.curve,
        )?;
        let right = Self::new(
            split_beat,
            self.end_beat,
            split_time,
            split_bpm,
            self.end_bpm,
            self.curve,
        )?;
        Ok((left, right))
    }

    fn normalized_beat(&self, beat: f64) -> Result<f64, TempoRampError> {
        if !beat.is_finite() {
            return Err(TempoRampError::OutOfRange {
                value: beat,
                min: self.start_beat,
                max: self.end_beat,
            });
        }
        if beat < self.start_beat - BOUNDARY_EPS || beat > self.end_beat + BOUNDARY_EPS {
            return Err(TempoRampError::OutOfRange {
                value: beat,
                min: self.start_beat,
                max: self.end_beat,
            });
        }
        if beat <= self.start_beat {
            return Ok(0.0);
        }
        if beat >= self.end_beat {
            return Ok(1.0);
        }
        Ok(((beat - self.start_beat) / self.beat_len()).clamp(0.0, 1.0))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TempoRampAnchor {
    beat: f64,
    bpm: f64,
    curve_to_next: TempoRampCurve,
}

impl TempoRampAnchor {
    pub fn new(beat: f64, bpm: f64, curve_to_next: TempoRampCurve) -> Result<Self, TempoRampError> {
        if !beat.is_finite() {
            return Err(TempoRampError::InvalidBeatRange {
                start_beat: beat,
                end_beat: beat,
            });
        }
        validate_tempo(bpm)?;
        Ok(Self {
            beat,
            bpm,
            curve_to_next,
        })
    }

    pub fn beat(&self) -> f64 {
        self.beat
    }

    pub fn bpm(&self) -> f64 {
        self.bpm
    }

    pub fn curve_to_next(&self) -> TempoRampCurve {
        self.curve_to_next
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TempoRampMap {
    start_beat: f64,
    start_time_sec: f64,
    tail_bpm: f64,
    segments: Vec<TempoRampSegment>,
}

impl TempoRampMap {
    pub fn from_anchors(
        start_time_sec: f64,
        anchors: &[TempoRampAnchor],
    ) -> Result<Self, TempoRampError> {
        validate_time(start_time_sec)?;
        let Some(first) = anchors.first() else {
            return Err(TempoRampError::EmptyMap);
        };
        let mut segments = Vec::with_capacity(anchors.len().saturating_sub(1));
        let mut current_time = start_time_sec;
        let mut prev = *first;
        for anchor in anchors.iter().skip(1) {
            let segment = TempoRampSegment::new(
                prev.beat,
                anchor.beat,
                current_time,
                prev.bpm,
                anchor.bpm,
                prev.curve_to_next,
            )?;
            current_time = segment.end_time_sec();
            segments.push(segment);
            prev = *anchor;
        }
        Ok(Self {
            start_beat: first.beat,
            start_time_sec,
            tail_bpm: prev.bpm,
            segments,
        })
    }

    pub fn from_segments(segments: Vec<TempoRampSegment>) -> Result<Self, TempoRampError> {
        let Some(first) = segments.first() else {
            return Err(TempoRampError::EmptyMap);
        };
        let Some(last) = segments.last() else {
            return Err(TempoRampError::EmptyMap);
        };
        let map = Self {
            start_beat: first.start_beat(),
            start_time_sec: first.start_time_sec(),
            tail_bpm: last.end_bpm(),
            segments,
        };
        map.validate_continuity()?;
        Ok(map)
    }

    pub fn segments(&self) -> &[TempoRampSegment] {
        &self.segments
    }

    pub fn start_beat(&self) -> f64 {
        self.start_beat
    }

    pub fn start_time_sec(&self) -> f64 {
        self.start_time_sec
    }

    pub fn end_beat(&self) -> f64 {
        self.segments
            .last()
            .map_or(self.start_beat, TempoRampSegment::end_beat)
    }

    pub fn end_time_sec(&self) -> f64 {
        self.segments
            .last()
            .map_or(self.start_time_sec, TempoRampSegment::end_time_sec)
    }

    pub fn tail_bpm(&self) -> f64 {
        self.tail_bpm
    }

    pub fn validate_continuity(&self) -> Result<(), TempoRampError> {
        for pair in self.segments.windows(2) {
            let left = pair[0];
            let right = pair[1];
            if (right.start_beat() - left.end_beat()).abs() > CONTINUITY_BEAT_EPS {
                return Err(TempoRampError::NonContiguousSegment {
                    expected: left.end_beat(),
                    actual: right.start_beat(),
                });
            }
            if (right.start_time_sec() - left.end_time_sec()).abs() > CONTINUITY_TIME_EPS {
                return Err(TempoRampError::NonContiguousSegment {
                    expected: left.end_time_sec(),
                    actual: right.start_time_sec(),
                });
            }
        }
        Ok(())
    }

    pub fn beat_to_seconds(&self, beat: f64) -> Result<f64, TempoRampError> {
        if !beat.is_finite() {
            return Err(TempoRampError::OutOfRange {
                value: beat,
                min: self.start_beat,
                max: f64::INFINITY,
            });
        }
        if beat < self.start_beat - BOUNDARY_EPS {
            return Err(TempoRampError::OutOfRange {
                value: beat,
                min: self.start_beat,
                max: f64::INFINITY,
            });
        }
        if beat <= self.start_beat {
            return Ok(self.start_time_sec);
        }
        let end_beat = self.end_beat();
        if beat >= end_beat {
            let time_sec =
                self.end_time_sec() + (beat - end_beat) * SECONDS_PER_MINUTE / self.tail_bpm;
            if !time_sec.is_finite() {
                return Err(TempoRampError::NumericOverflow);
            }
            return Ok(time_sec);
        }
        let idx = self.segments.partition_point(|seg| seg.end_beat() <= beat);
        let seg_index = idx.min(self.segments.len().saturating_sub(1));
        self.segments[seg_index].beat_to_seconds(beat)
    }

    pub fn seconds_to_beat(&self, time_sec: f64) -> Result<f64, TempoRampError> {
        validate_time(time_sec)?;
        if time_sec < self.start_time_sec - BOUNDARY_EPS {
            return Err(TempoRampError::OutOfRange {
                value: time_sec,
                min: self.start_time_sec,
                max: f64::INFINITY,
            });
        }
        if time_sec <= self.start_time_sec {
            return Ok(self.start_beat);
        }
        let end_time_sec = self.end_time_sec();
        if time_sec >= end_time_sec {
            let beat =
                self.end_beat() + (time_sec - end_time_sec) * self.tail_bpm / SECONDS_PER_MINUTE;
            if !beat.is_finite() {
                return Err(TempoRampError::NumericOverflow);
            }
            return Ok(beat);
        }
        let idx = self
            .segments
            .partition_point(|seg| seg.end_time_sec() <= time_sec);
        let seg_index = idx.min(self.segments.len().saturating_sub(1));
        self.segments[seg_index].seconds_to_beat(time_sec)
    }

    pub fn tempo_at_beat(&self, beat: f64) -> Result<f64, TempoRampError> {
        if !beat.is_finite() || beat < self.start_beat - BOUNDARY_EPS {
            return Err(TempoRampError::OutOfRange {
                value: beat,
                min: self.start_beat,
                max: f64::INFINITY,
            });
        }
        if beat >= self.end_beat() {
            return Ok(self.tail_bpm);
        }
        let idx = self.segments.partition_point(|seg| seg.end_beat() <= beat);
        let seg_index = idx.min(self.segments.len().saturating_sub(1));
        self.segments[seg_index].tempo_at_beat(beat)
    }

    pub fn tempo_at_seconds(&self, time_sec: f64) -> Result<f64, TempoRampError> {
        let beat = self.seconds_to_beat(time_sec)?;
        self.tempo_at_beat(beat)
    }

    pub fn beat_to_sample(&self, beat: f64, sample_rate_hz: f64) -> Result<u64, TempoRampError> {
        validate_sample_rate(sample_rate_hz)?;
        let time_sec = self.beat_to_seconds(beat)?;
        let sample = (time_sec * sample_rate_hz).round();
        if !sample.is_finite() || sample < 0.0 || sample > u64::MAX as f64 {
            return Err(TempoRampError::NumericOverflow);
        }
        Ok(sample as u64)
    }

    pub fn sample_to_beat(
        &self,
        sample_index: u64,
        sample_rate_hz: f64,
    ) -> Result<f64, TempoRampError> {
        validate_sample_rate(sample_rate_hz)?;
        let time_sec = sample_index as f64 / sample_rate_hz;
        self.seconds_to_beat(time_sec)
    }

    pub fn integrate_beats_duration(
        &self,
        start_beat: f64,
        end_beat: f64,
    ) -> Result<f64, TempoRampError> {
        validate_beat_range(start_beat, end_beat)?;
        let t0 = self.beat_to_seconds(start_beat)?;
        let t1 = self.beat_to_seconds(end_beat)?;
        let duration = t1 - t0;
        if !duration.is_finite() || duration < 0.0 {
            return Err(TempoRampError::NumericOverflow);
        }
        Ok(duration)
    }

    pub fn round_trip_error_sec(&self, beat: f64) -> Result<f64, TempoRampError> {
        let t = self.beat_to_seconds(beat)?;
        let b_back = self.seconds_to_beat(t)?;
        let t_back = self.beat_to_seconds(b_back)?;
        Ok((t_back - t).abs())
    }
}

fn validate_beat_range(start_beat: f64, end_beat: f64) -> Result<(), TempoRampError> {
    if !start_beat.is_finite() || !end_beat.is_finite() || end_beat <= start_beat {
        return Err(TempoRampError::InvalidBeatRange {
            start_beat,
            end_beat,
        });
    }
    Ok(())
}

fn validate_tempo(bpm: f64) -> Result<(), TempoRampError> {
    if !bpm.is_finite() || !(MIN_TEMPO_BPM..=MAX_TEMPO_BPM).contains(&bpm) {
        return Err(TempoRampError::InvalidTempo { bpm });
    }
    Ok(())
}

fn validate_time(time_sec: f64) -> Result<(), TempoRampError> {
    if !time_sec.is_finite() || time_sec < 0.0 {
        return Err(TempoRampError::InvalidTime { time_sec });
    }
    Ok(())
}

fn validate_sample_rate(sample_rate_hz: f64) -> Result<(), TempoRampError> {
    if !sample_rate_hz.is_finite() || sample_rate_hz <= 0.0 {
        return Err(TempoRampError::InvalidSampleRate { sample_rate_hz });
    }
    Ok(())
}

fn evaluate_tempo_at_u(start_bpm: f64, end_bpm: f64, curve: TempoRampCurve, u: f64) -> f64 {
    match curve {
        TempoRampCurve::Linear => start_bpm + (end_bpm - start_bpm) * u,
        TempoRampCurve::Logarithmic => {
            let alpha = (end_bpm / start_bpm).ln();
            start_bpm * (alpha * u).exp()
        }
    }
}

fn integrate_normalized_duration(
    beat_len: f64,
    start_bpm: f64,
    end_bpm: f64,
    curve: TempoRampCurve,
    u: f64,
) -> Result<f64, TempoRampError> {
    let dt = match curve {
        TempoRampCurve::Linear => {
            let delta = end_bpm - start_bpm;
            let rel = delta / start_bpm;
            if rel.abs() <= FLAT_RATIO_EPS {
                let r = rel * u;
                (SECONDS_PER_MINUTE * beat_len * u / start_bpm) * (1.0 - r * 0.5 + r * r / 3.0)
            } else {
                let r = (delta * u) / start_bpm;
                (SECONDS_PER_MINUTE * beat_len / delta) * r.ln_1p()
            }
        }
        TempoRampCurve::Logarithmic => {
            let alpha = (end_bpm / start_bpm).ln();
            if alpha.abs() <= FLAT_RATIO_EPS {
                let x = alpha * u;
                (SECONDS_PER_MINUTE * beat_len * u / start_bpm) * (1.0 - x * 0.5 + x * x / 6.0)
            } else {
                let neg_exp_m1 = -(-alpha * u).exp_m1();
                (SECONDS_PER_MINUTE * beat_len / (start_bpm * alpha)) * neg_exp_m1
            }
        }
    };
    if !dt.is_finite() || dt < 0.0 {
        return Err(TempoRampError::NumericOverflow);
    }
    Ok(dt)
}

fn invert_normalized_duration(
    beat_len: f64,
    start_bpm: f64,
    end_bpm: f64,
    curve: TempoRampCurve,
    dt: f64,
) -> Result<f64, TempoRampError> {
    let u = match curve {
        TempoRampCurve::Linear => {
            let delta = end_bpm - start_bpm;
            let rel = delta / start_bpm;
            let w = (delta * dt) / (SECONDS_PER_MINUTE * beat_len);
            if rel.abs() <= FLAT_RATIO_EPS {
                (start_bpm * dt / (SECONDS_PER_MINUTE * beat_len)) * (1.0 + w * 0.5 + w * w / 6.0)
            } else {
                (start_bpm / delta) * w.exp_m1()
            }
        }
        TempoRampCurve::Logarithmic => {
            let alpha = (end_bpm / start_bpm).ln();
            let q = (start_bpm * alpha * dt) / (SECONDS_PER_MINUTE * beat_len);
            if alpha.abs() <= FLAT_RATIO_EPS {
                (start_bpm * dt / (SECONDS_PER_MINUTE * beat_len)) * (1.0 + q * 0.5 + q * q / 3.0)
            } else {
                if q >= 1.0 {
                    return Err(TempoRampError::NumericOverflow);
                }
                -(-q).ln_1p() / alpha
            }
        }
    };
    if !u.is_finite() {
        return Err(TempoRampError::NumericOverflow);
    }
    Ok(u)
}

#[cfg(test)]
mod tests;
