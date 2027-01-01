use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const MIN_BPM: f64 = 20.0;
const MAX_BPM: f64 = 999.0;
const MAX_CURVE_SHAPE: f64 = 100.0;
const DEFAULT_DERIVATIVE_STEP: f64 = 1e-4;
const MONOTONIC_SAMPLE_COUNT: usize = 64;
const EPS_ZERO: f64 = 1e-12;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TempoCurveKind {
    Step,
    Linear,
    CubicBezier {
        p1_x: f64,
        p1_y: f64,
        p2_x: f64,
        p2_y: f64,
    },
    Exponential {
        shape: f64,
    },
    Logarithmic {
        shape: f64,
    },
}

impl TempoCurveKind {
    pub fn tag(self) -> &'static str {
        match self {
            Self::Step => "step",
            Self::Linear => "linear",
            Self::CubicBezier { .. } => "cubic_bezier",
            Self::Exponential { .. } => "exponential",
            Self::Logarithmic { .. } => "logarithmic",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TempoSegment {
    pub segment_id: u32,
    pub start_tick: u64,
    pub end_tick: u64,
    pub start_bpm: f64,
    pub end_bpm: f64,
    pub curve: TempoCurveKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeSignatureEvent {
    pub event_id: u32,
    pub start_tick: u64,
    pub numerator: u16,
    pub denominator: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct BbtPosition {
    pub bar: u64,
    pub beat: u32,
    pub tick: u64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TempoMapConfig {
    pub ppq: u32,
    pub sample_rate: u32,
    pub integration_subdivisions: usize,
    pub newton_max_iters: usize,
    pub bisection_max_iters: usize,
    pub time_tolerance_secs: f64,
    pub bpm_jump_warning_threshold: f64,
    pub slope_diff_warning_threshold: f64,
}

impl Default for TempoMapConfig {
    fn default() -> Self {
        Self {
            ppq: 960,
            sample_rate: 48_000,
            integration_subdivisions: 64,
            newton_max_iters: 32,
            bisection_max_iters: 64,
            time_tolerance_secs: 1e-9,
            bpm_jump_warning_threshold: 15.0,
            slope_diff_warning_threshold: 2.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContinuityWarningKind {
    BpmJump,
    SlopeDiscontinuity,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ContinuityWarning {
    pub kind: ContinuityWarningKind,
    pub tick: u64,
    pub from_segment_id: u32,
    pub to_segment_id: u32,
    pub delta_value: f64,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq)]
pub enum TempoRampError {
    InvalidConfig {
        field: &'static str,
        detail: String,
    },
    EmptySegments,
    EmptyTimeSignatures,
    InvalidSegmentRange {
        segment_id: u32,
        start_tick: u64,
        end_tick: u64,
    },
    BpmOutOfRange {
        segment_id: u32,
        bpm: f64,
    },
    InvalidCurveParameter {
        segment_id: u32,
        detail: String,
    },
    NonMonotonicCurve {
        segment_id: u32,
        detail: String,
    },
    NonContiguousSegments {
        required_tick: u64,
        actual_tick: u64,
        segment_id: u32,
    },
    DuplicateSegmentId {
        segment_id: u32,
    },
    InvalidTimeSignature {
        event_id: u32,
        numerator: u16,
        denominator: u16,
    },
    TimeSignatureNotAtOrigin {
        actual_tick: u64,
    },
    TimeSignatureNotStrictlyIncreasing {
        event_id: u32,
        prev_tick: u64,
        actual_tick: u64,
    },
    InvalidBbtPosition {
        bar: u64,
        beat: u32,
        tick: u64,
        detail: String,
    },
    TickOutOfRange {
        tick: u64,
        max_tick: u64,
    },
    TimeOutOfRange {
        seconds: f64,
        max_seconds: f64,
    },
    SampleOutOfRange {
        sample: u64,
        max_sample: u64,
    },
    InversionFailed {
        target_seconds: f64,
        residual_seconds: f64,
    },
}

impl TempoRampError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::InvalidConfig { .. } => "INVALID_CONFIG",
            Self::EmptySegments => "EMPTY_SEGMENTS",
            Self::EmptyTimeSignatures => "EMPTY_TIME_SIGNATURES",
            Self::InvalidSegmentRange { .. } => "INVALID_SEGMENT_RANGE",
            Self::BpmOutOfRange { .. } => "BPM_OUT_OF_RANGE",
            Self::InvalidCurveParameter { .. } => "INVALID_CURVE_PARAMETER",
            Self::NonMonotonicCurve { .. } => "NON_MONOTONIC_CURVE",
            Self::NonContiguousSegments { .. } => "NON_CONTIGUOUS_SEGMENTS",
            Self::DuplicateSegmentId { .. } => "DUPLICATE_SEGMENT_ID",
            Self::InvalidTimeSignature { .. } => "INVALID_TIME_SIGNATURE",
            Self::TimeSignatureNotAtOrigin { .. } => "TIME_SIGNATURE_NOT_AT_ORIGIN",
            Self::TimeSignatureNotStrictlyIncreasing { .. } => {
                "TIME_SIGNATURE_NOT_STRICTLY_INCREASING"
            }
            Self::InvalidBbtPosition { .. } => "INVALID_BBT_POSITION",
            Self::TickOutOfRange { .. } => "TICK_OUT_OF_RANGE",
            Self::TimeOutOfRange { .. } => "TIME_OUT_OF_RANGE",
            Self::SampleOutOfRange { .. } => "SAMPLE_OUT_OF_RANGE",
            Self::InversionFailed { .. } => "INVERSION_FAILED",
        }
    }

    pub fn message(&self) -> String {
        match self {
            Self::InvalidConfig { field, detail } => {
                format!("配置参数无效（{field}）：{detail}")
            }
            Self::EmptySegments => "速度映射段列表不能为空".to_string(),
            Self::EmptyTimeSignatures => "拍号事件列表不能为空".to_string(),
            Self::InvalidSegmentRange {
                segment_id,
                start_tick,
                end_tick,
            } => format!(
                "速度段 {segment_id} 的时间范围无效：起始 Tick {start_tick} 必须小于结束 Tick {end_tick}"
            ),
            Self::BpmOutOfRange { segment_id, bpm } => {
                format!("速度段 {segment_id} 的速度值 {bpm:.4} 超出合法范围（20.0 至 999.0 BPM）")
            }
            Self::InvalidCurveParameter { segment_id, detail } => {
                format!("速度段 {segment_id} 的曲线参数无效：{detail}")
            }
            Self::NonMonotonicCurve { segment_id, detail } => {
                format!("速度段 {segment_id} 的曲线不满足单调性要求：{detail}")
            }
            Self::NonContiguousSegments {
                required_tick,
                actual_tick,
                segment_id,
            } => format!(
                "速度段 {segment_id} 与前一段不连续：期望起始 Tick {required_tick}，实际为 {actual_tick}"
            ),
            Self::DuplicateSegmentId { segment_id } => {
                format!("存在重复的速度段标识：{segment_id}")
            }
            Self::InvalidTimeSignature {
                event_id,
                numerator,
                denominator,
            } => format!("拍号事件 {event_id} 无效：分子 {numerator}、分母 {denominator} 不合法"),
            Self::TimeSignatureNotAtOrigin { actual_tick } => {
                format!("首个拍号事件必须位于 Tick 0，实际位于 Tick {actual_tick}")
            }
            Self::TimeSignatureNotStrictlyIncreasing {
                event_id,
                prev_tick,
                actual_tick,
            } => format!(
                "拍号事件 {event_id} 的起始 Tick {actual_tick} 必须严格大于前一事件 {prev_tick}"
            ),
            Self::InvalidBbtPosition {
                bar,
                beat,
                tick,
                detail,
            } => format!("小节拍点坐标（{bar}:{beat}:{tick}）无效：{detail}"),
            Self::TickOutOfRange { tick, max_tick } => {
                format!("目标 Tick {tick} 超出时间轴有效范围（最大 {max_tick}）")
            }
            Self::TimeOutOfRange {
                seconds,
                max_seconds,
            } => format!("目标时间 {seconds:.9} 秒超出有效范围（最大 {max_seconds:.9} 秒）"),
            Self::SampleOutOfRange { sample, max_sample } => {
                format!("目标采样点 {sample} 超出有效范围（最大 {max_sample}）")
            }
            Self::InversionFailed {
                target_seconds,
                residual_seconds,
            } => format!(
                "时间 {target_seconds:.9} 秒反演拍点未收敛，残差为 {residual_seconds:.3e} 秒"
            ),
        }
    }
}

impl fmt::Display for TempoRampError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message())
    }
}

impl std::error::Error for TempoRampError {}

#[derive(Debug, Clone, PartialEq)]
pub struct SegmentIntegrationSummary {
    pub segment_id: u32,
    pub start_tick: u64,
    pub end_tick: u64,
    pub start_time_secs: f64,
    pub end_time_secs: f64,
    pub duration_secs: f64,
    pub start_sample: u64,
    pub end_sample: u64,
    pub min_bpm: f64,
    pub max_bpm: f64,
    pub entry_slope_bpm_per_beat: f64,
    pub exit_slope_bpm_per_beat: f64,
    pub curve_tag: &'static str,
}

#[derive(Debug, Clone, PartialEq)]
pub struct InversionResult {
    pub tick: u64,
    pub exact_tick: f64,
    pub exact_beat: f64,
    pub residual_secs: f64,
    pub newton_iters: usize,
    pub bisection_iters: usize,
    pub converged: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ResampleAlignment {
    pub requested_tick: u64,
    pub requested_time_secs: f64,
    pub snapped_sample: u64,
    pub snapped_time_secs: f64,
    pub aligned_tick: u64,
    pub error_secs: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ResampleGridPoint {
    pub sample: u64,
    pub time_secs: f64,
    pub tick: u64,
    pub bpm: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TempoValidationReport {
    pub is_valid: bool,
    pub segment_count: usize,
    pub time_signature_count: usize,
    pub total_ticks: u64,
    pub total_seconds: f64,
    pub total_samples: u64,
    pub min_bpm: f64,
    pub max_bpm: f64,
    pub bpm_jump_count: usize,
    pub slope_discontinuity_count: usize,
    pub warnings: Vec<ContinuityWarning>,
    pub errors: Vec<TempoRampError>,
    pub segment_summaries: BTreeMap<u32, SegmentIntegrationSummary>,
    pub unique_curve_tags: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TempoRampMap {
    config: TempoMapConfig,
    segments: Vec<TempoSegment>,
    segment_start_times: Vec<f64>,
    segment_end_times: Vec<f64>,
    time_signatures: Vec<TimeSignatureEvent>,
    total_ticks: u64,
    total_seconds: f64,
}

impl TempoRampMap {
    pub fn build(
        config: TempoMapConfig,
        segments: Vec<TempoSegment>,
        time_signatures: Vec<TimeSignatureEvent>,
    ) -> Result<Self, TempoRampError> {
        validate_config(&config)?;
        validate_segments(&segments)?;
        validate_time_signatures(&time_signatures)?;

        let mut segment_start_times = Vec::with_capacity(segments.len());
        let mut segment_end_times = Vec::with_capacity(segments.len());
        let mut acc_time = 0.0;

        for seg in &segments {
            let dur = integrate_segment_interval(seg, 0.0, 1.0, &config)?;
            segment_start_times.push(acc_time);
            acc_time += dur;
            segment_end_times.push(acc_time);
        }

        let total_ticks = segments.last().map_or(0, |s| s.end_tick);
        Ok(Self {
            config,
            segments,
            segment_start_times,
            segment_end_times,
            time_signatures,
            total_ticks,
            total_seconds: acc_time,
        })
    }

    pub fn config(&self) -> TempoMapConfig {
        self.config
    }

    pub fn total_ticks(&self) -> u64 {
        self.total_ticks
    }

    pub fn total_seconds(&self) -> f64 {
        self.total_seconds
    }

    pub fn total_samples(&self) -> u64 {
        (self.total_seconds * f64::from(self.config.sample_rate)).round() as u64
    }

    pub fn segments(&self) -> &[TempoSegment] {
        &self.segments
    }

    pub fn time_signatures(&self) -> &[TimeSignatureEvent] {
        &self.time_signatures
    }

    pub fn bpm_at_tick(&self, tick: u64) -> Result<f64, TempoRampError> {
        if tick > self.total_ticks {
            return Err(TempoRampError::TickOutOfRange {
                tick,
                max_tick: self.total_ticks,
            });
        }
        let idx = self.find_segment_index_by_tick(tick);
        let seg = &self.segments[idx];
        let u = normalized_u(seg, tick as f64);
        evaluate_segment_bpm(seg, u)
    }

    pub fn tick_to_seconds(&self, tick: u64) -> Result<f64, TempoRampError> {
        if tick > self.total_ticks {
            return Err(TempoRampError::TickOutOfRange {
                tick,
                max_tick: self.total_ticks,
            });
        }
        if tick == 0 {
            return Ok(0.0);
        }
        if tick == self.total_ticks {
            return Ok(self.total_seconds);
        }
        let idx = self.find_segment_index_by_tick(tick);
        let seg = &self.segments[idx];
        let u = normalized_u(seg, tick as f64);
        let local = integrate_segment_interval(seg, 0.0, u, &self.config)?;
        Ok(self.segment_start_times[idx] + local)
    }

    pub fn beat_to_seconds(&self, beat: f64) -> Result<f64, TempoRampError> {
        if !beat.is_finite() || beat < 0.0 {
            return Err(TempoRampError::InvalidConfig {
                field: "beat",
                detail: "拍点位置必须为有限非负数".to_string(),
            });
        }
        let exact_tick = beat * f64::from(self.config.ppq);
        let max_tick = self.total_ticks as f64;
        if exact_tick > max_tick + EPS_ZERO {
            return Err(TempoRampError::TickOutOfRange {
                tick: exact_tick.ceil() as u64,
                max_tick: self.total_ticks,
            });
        }
        let clamped_tick = exact_tick.clamp(0.0, max_tick);
        if clamped_tick == 0.0 {
            return Ok(0.0);
        }
        if clamped_tick >= max_tick {
            return Ok(self.total_seconds);
        }
        let idx = self.find_segment_index_by_exact_tick(clamped_tick);
        let seg = &self.segments[idx];
        let u = normalized_u(seg, clamped_tick);
        let local = integrate_segment_interval(seg, 0.0, u, &self.config)?;
        Ok(self.segment_start_times[idx] + local)
    }

    pub fn seconds_to_tick_detailed(
        &self,
        seconds: f64,
    ) -> Result<InversionResult, TempoRampError> {
        if !seconds.is_finite() || seconds < 0.0 || seconds > self.total_seconds + EPS_ZERO {
            return Err(TempoRampError::TimeOutOfRange {
                seconds,
                max_seconds: self.total_seconds,
            });
        }
        let target = seconds.clamp(0.0, self.total_seconds);
        if target == 0.0 {
            return Ok(InversionResult {
                tick: 0,
                exact_tick: 0.0,
                exact_beat: 0.0,
                residual_secs: 0.0,
                newton_iters: 0,
                bisection_iters: 0,
                converged: true,
            });
        }
        if target >= self.total_seconds {
            return Ok(InversionResult {
                tick: self.total_ticks,
                exact_tick: self.total_ticks as f64,
                exact_beat: self.total_ticks as f64 / f64::from(self.config.ppq),
                residual_secs: 0.0,
                newton_iters: 0,
                bisection_iters: 0,
                converged: true,
            });
        }

        let idx = self.find_segment_index_by_time(target);
        let seg = &self.segments[idx];
        let seg_start_time = self.segment_start_times[idx];
        let seg_dur = self.segment_end_times[idx] - seg_start_time;
        let local_target = (target - seg_start_time).clamp(0.0, seg_dur);

        let total_beats = (seg.end_tick - seg.start_tick) as f64 / f64::from(self.config.ppq);
        let mut lo = 0.0_f64;
        let mut hi = 1.0_f64;
        let mut u = if seg_dur > EPS_ZERO {
            (local_target / seg_dur).clamp(0.0, 1.0)
        } else {
            0.0
        };

        let mut newton_iters = 0_usize;
        let mut bisection_iters = 0_usize;
        let mut converged = false;
        let mut residual = f64::INFINITY;

        for _ in 0..self.config.newton_max_iters {
            newton_iters += 1;
            let f_val = integrate_segment_interval(seg, 0.0, u, &self.config)? - local_target;
            residual = f_val.abs();
            if f_val < 0.0 {
                lo = lo.max(u);
            } else {
                hi = hi.min(u);
            }
            if residual <= self.config.time_tolerance_secs {
                converged = true;
                break;
            }
            let bpm = evaluate_segment_bpm(seg, u)?;
            let deriv = 60.0 * total_beats / bpm;
            if !deriv.is_finite() || deriv <= EPS_ZERO {
                break;
            }
            let candidate = u - f_val / deriv;
            if candidate > lo && candidate < hi {
                u = candidate;
            } else {
                u = 0.5 * (lo + hi);
            }
        }

        if !converged {
            for _ in 0..self.config.bisection_max_iters {
                bisection_iters += 1;
                let mid = 0.5 * (lo + hi);
                let f_val = integrate_segment_interval(seg, 0.0, mid, &self.config)? - local_target;
                residual = f_val.abs();
                u = mid;
                if residual <= self.config.time_tolerance_secs || (hi - lo) <= 1e-15 {
                    converged = residual <= self.config.time_tolerance_secs.max(1e-7);
                    break;
                }
                if f_val < 0.0 {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
        }

        if !converged {
            return Err(TempoRampError::InversionFailed {
                target_seconds: target,
                residual_seconds: residual,
            });
        }

        let exact_tick = seg.start_tick as f64 + u * (seg.end_tick - seg.start_tick) as f64;
        let tick = exact_tick.round().clamp(0.0, self.total_ticks as f64) as u64;
        let exact_beat = exact_tick / f64::from(self.config.ppq);

        Ok(InversionResult {
            tick,
            exact_tick,
            exact_beat,
            residual_secs: residual,
            newton_iters,
            bisection_iters,
            converged: true,
        })
    }

    pub fn seconds_to_tick(&self, seconds: f64) -> Result<u64, TempoRampError> {
        Ok(self.seconds_to_tick_detailed(seconds)?.tick)
    }

    pub fn tick_to_sample(&self, tick: u64) -> Result<u64, TempoRampError> {
        let secs = self.tick_to_seconds(tick)?;
        Ok((secs * f64::from(self.config.sample_rate)).round() as u64)
    }

    pub fn sample_to_tick(&self, sample: u64) -> Result<u64, TempoRampError> {
        let max_sample = self.total_samples();
        if sample > max_sample {
            return Err(TempoRampError::SampleOutOfRange { sample, max_sample });
        }
        let secs = sample as f64 / f64::from(self.config.sample_rate);
        let clamped = secs.min(self.total_seconds);
        self.seconds_to_tick(clamped)
    }

    pub fn align_tick_to_sample_grid(
        &self,
        tick: u64,
    ) -> Result<ResampleAlignment, TempoRampError> {
        let requested_time_secs = self.tick_to_seconds(tick)?;
        let sr = f64::from(self.config.sample_rate);
        let snapped_sample = (requested_time_secs * sr).round() as u64;
        let snapped_time_secs = (snapped_sample as f64 / sr).min(self.total_seconds);
        let aligned_tick = self.seconds_to_tick(snapped_time_secs)?;
        Ok(ResampleAlignment {
            requested_tick: tick,
            requested_time_secs,
            snapped_sample,
            snapped_time_secs,
            aligned_tick,
            error_secs: snapped_time_secs - requested_time_secs,
        })
    }

    pub fn build_resampled_tempo_grid(
        &self,
        start_tick: u64,
        end_tick: u64,
        step_samples: u64,
    ) -> Result<Vec<ResampleGridPoint>, TempoRampError> {
        if step_samples == 0 {
            return Err(TempoRampError::InvalidConfig {
                field: "step_samples",
                detail: "重采样步长必须大于 0".to_string(),
            });
        }
        if start_tick > end_tick {
            return Err(TempoRampError::TickOutOfRange {
                tick: start_tick,
                max_tick: end_tick,
            });
        }
        let start_sample = self.tick_to_sample(start_tick)?;
        let end_sample = self.tick_to_sample(end_tick)?;
        let sr = f64::from(self.config.sample_rate);
        let mut points = Vec::new();
        let mut cur = start_sample;
        while cur <= end_sample {
            let time_secs = (cur as f64 / sr).min(self.total_seconds);
            let tick = self.seconds_to_tick(time_secs)?;
            let bpm = self.bpm_at_tick(tick)?;
            points.push(ResampleGridPoint {
                sample: cur,
                time_secs,
                tick,
                bpm,
            });
            match cur.checked_add(step_samples) {
                Some(next) if next > cur => cur = next,
                _ => break,
            }
        }
        Ok(points)
    }

    pub fn tick_to_bbt(&self, tick: u64) -> Result<BbtPosition, TempoRampError> {
        if tick > self.total_ticks {
            return Err(TempoRampError::TickOutOfRange {
                tick,
                max_tick: self.total_ticks,
            });
        }
        let mut bar_acc = 1_u64;
        for (i, ts) in self.time_signatures.iter().enumerate() {
            let beat_ticks = ticks_per_beat(self.config.ppq, ts.denominator);
            let bar_ticks = beat_ticks * u64::from(ts.numerator);
            let next_start = self
                .time_signatures
                .get(i + 1)
                .map_or(u64::MAX, |n| n.start_tick);
            if tick < next_start {
                let rel = tick - ts.start_tick;
                let bar_offset = rel / bar_ticks;
                let rem_in_bar = rel % bar_ticks;
                let beat_offset = rem_in_bar / beat_ticks;
                let sub_tick = rem_in_bar % beat_ticks;
                return Ok(BbtPosition {
                    bar: bar_acc + bar_offset,
                    beat: (beat_offset + 1) as u32,
                    tick: sub_tick,
                });
            }
            let span = next_start - ts.start_tick;
            let full_bars = span / bar_ticks;
            let remainder = span % bar_ticks;
            bar_acc += full_bars + u64::from(remainder > 0);
        }
        Err(TempoRampError::EmptyTimeSignatures)
    }

    pub fn bbt_to_tick(&self, bbt: BbtPosition) -> Result<u64, TempoRampError> {
        if bbt.bar == 0 || bbt.beat == 0 {
            return Err(TempoRampError::InvalidBbtPosition {
                bar: bbt.bar,
                beat: bbt.beat,
                tick: bbt.tick,
                detail: "小节号与拍号必须从 1 开始".to_string(),
            });
        }
        let mut bar_acc = 1_u64;
        for (i, ts) in self.time_signatures.iter().enumerate() {
            let beat_ticks = ticks_per_beat(self.config.ppq, ts.denominator);
            let bar_ticks = beat_ticks * u64::from(ts.numerator);
            let next_start = self
                .time_signatures
                .get(i + 1)
                .map_or(u64::MAX, |n| n.start_tick);
            let region_bars = if next_start == u64::MAX {
                u64::MAX
            } else {
                let span = next_start - ts.start_tick;
                (span / bar_ticks) + u64::from(span % bar_ticks > 0)
            };
            let region_end_bar = bar_acc.saturating_add(region_bars);
            if bbt.bar < region_end_bar {
                if u64::from(bbt.beat) > u64::from(ts.numerator) {
                    return Err(TempoRampError::InvalidBbtPosition {
                        bar: bbt.bar,
                        beat: bbt.beat,
                        tick: bbt.tick,
                        detail: format!("拍号超出当前小节拍数上限 {}", ts.numerator),
                    });
                }
                if bbt.tick >= beat_ticks {
                    return Err(TempoRampError::InvalidBbtPosition {
                        bar: bbt.bar,
                        beat: bbt.beat,
                        tick: bbt.tick,
                        detail: format!("子拍 Tick 必须小于每拍长度 {beat_ticks}"),
                    });
                }
                let local_bar = bbt.bar - bar_acc;
                let tick = ts.start_tick
                    + local_bar * bar_ticks
                    + u64::from(bbt.beat - 1) * beat_ticks
                    + bbt.tick;
                if tick > self.total_ticks {
                    return Err(TempoRampError::TickOutOfRange {
                        tick,
                        max_tick: self.total_ticks,
                    });
                }
                if tick >= next_start {
                    return Err(TempoRampError::InvalidBbtPosition {
                        bar: bbt.bar,
                        beat: bbt.beat,
                        tick: bbt.tick,
                        detail: "坐标落入下一拍号事件的截断区间".to_string(),
                    });
                }
                return Ok(tick);
            }
            bar_acc = region_end_bar;
        }
        Err(TempoRampError::EmptyTimeSignatures)
    }

    pub fn seconds_to_bbt(&self, seconds: f64) -> Result<BbtPosition, TempoRampError> {
        let tick = self.seconds_to_tick(seconds)?;
        self.tick_to_bbt(tick)
    }

    pub fn bbt_to_seconds(&self, bbt: BbtPosition) -> Result<f64, TempoRampError> {
        let tick = self.bbt_to_tick(bbt)?;
        self.tick_to_seconds(tick)
    }

    pub fn sample_to_bbt(&self, sample: u64) -> Result<BbtPosition, TempoRampError> {
        let tick = self.sample_to_tick(sample)?;
        self.tick_to_bbt(tick)
    }

    pub fn bbt_to_sample(&self, bbt: BbtPosition) -> Result<u64, TempoRampError> {
        let tick = self.bbt_to_tick(bbt)?;
        self.tick_to_sample(tick)
    }

    pub fn validation_report(&self) -> TempoValidationReport {
        let mut warnings = Vec::new();
        let mut segment_summaries = BTreeMap::new();
        let mut unique_curve_tags = BTreeSet::new();
        let mut min_bpm = f64::INFINITY;
        let mut max_bpm = f64::NEG_INFINITY;
        let mut bpm_jump_count = 0_usize;
        let mut slope_discontinuity_count = 0_usize;

        let ppq_f = f64::from(self.config.ppq);
        let sr_f = f64::from(self.config.sample_rate);
        let mut prev_summary: Option<SegmentIntegrationSummary> = None;

        for (idx, seg) in self.segments.iter().enumerate() {
            let start_time_secs = self.segment_start_times[idx];
            let end_time_secs = self.segment_end_times[idx];
            let duration_secs = end_time_secs - start_time_secs;
            let start_sample = (start_time_secs * sr_f).round() as u64;
            let end_sample = (end_time_secs * sr_f).round() as u64;
            let seg_min = seg.start_bpm.min(seg.end_bpm);
            let seg_max = seg.start_bpm.max(seg.end_bpm);
            min_bpm = min_bpm.min(seg_min);
            max_bpm = max_bpm.max(seg_max);

            let seg_beats = (seg.end_tick - seg.start_tick) as f64 / ppq_f;
            let entry_slope = estimate_slope_bpm_per_beat(seg, 0.0, seg_beats);
            let exit_slope = estimate_slope_bpm_per_beat(seg, 1.0, seg_beats);

            let summary = SegmentIntegrationSummary {
                segment_id: seg.segment_id,
                start_tick: seg.start_tick,
                end_tick: seg.end_tick,
                start_time_secs,
                end_time_secs,
                duration_secs,
                start_sample,
                end_sample,
                min_bpm: seg_min,
                max_bpm: seg_max,
                entry_slope_bpm_per_beat: entry_slope,
                exit_slope_bpm_per_beat: exit_slope,
                curve_tag: seg.curve.tag(),
            };

            if let Some(prev) = &prev_summary {
                let prev_seg = &self.segments[idx - 1];
                let bpm_jump = (seg.start_bpm - prev_seg.end_bpm).abs();
                if bpm_jump > self.config.bpm_jump_warning_threshold {
                    bpm_jump_count += 1;
                    warnings.push(ContinuityWarning {
                        kind: ContinuityWarningKind::BpmJump,
                        tick: seg.start_tick,
                        from_segment_id: prev.segment_id,
                        to_segment_id: seg.segment_id,
                        delta_value: bpm_jump,
                        message: format!(
                            "速度段 {} 到 {} 在 Tick {} 存在 BPM 跳变（差值 {:.3}）",
                            prev.segment_id, seg.segment_id, seg.start_tick, bpm_jump
                        ),
                    });
                } else {
                    let slope_diff = (entry_slope - prev.exit_slope_bpm_per_beat).abs();
                    if slope_diff > self.config.slope_diff_warning_threshold {
                        slope_discontinuity_count += 1;
                        warnings.push(ContinuityWarning {
                            kind: ContinuityWarningKind::SlopeDiscontinuity,
                            tick: seg.start_tick,
                            from_segment_id: prev.segment_id,
                            to_segment_id: seg.segment_id,
                            delta_value: slope_diff,
                            message: format!(
                                "速度段 {} 到 {} 在 Tick {} 存在一阶斜率不连续（差值 {:.3} BPM/拍）",
                                prev.segment_id, seg.segment_id, seg.start_tick, slope_diff
                            ),
                        });
                    }
                }
            }

            unique_curve_tags.insert(seg.curve.tag().to_string());
            segment_summaries.insert(seg.segment_id, summary.clone());
            prev_summary = Some(summary);
        }

        TempoValidationReport {
            is_valid: true,
            segment_count: self.segments.len(),
            time_signature_count: self.time_signatures.len(),
            total_ticks: self.total_ticks,
            total_seconds: self.total_seconds,
            total_samples: self.total_samples(),
            min_bpm,
            max_bpm,
            bpm_jump_count,
            slope_discontinuity_count,
            warnings,
            errors: Vec::new(),
            segment_summaries,
            unique_curve_tags,
        }
    }

    fn find_segment_index_by_tick(&self, tick: u64) -> usize {
        match self.segments.binary_search_by(|seg| {
            if tick < seg.start_tick {
                std::cmp::Ordering::Greater
            } else if tick >= seg.end_tick {
                std::cmp::Ordering::Less
            } else {
                std::cmp::Ordering::Equal
            }
        }) {
            Ok(idx) => idx,
            Err(_) => self.segments.len() - 1,
        }
    }

    fn find_segment_index_by_exact_tick(&self, exact_tick: f64) -> usize {
        for (i, seg) in self.segments.iter().enumerate() {
            if exact_tick < seg.end_tick as f64 {
                return i;
            }
        }
        self.segments.len() - 1
    }

    fn find_segment_index_by_time(&self, seconds: f64) -> usize {
        for (i, end_t) in self.segment_end_times.iter().enumerate() {
            if seconds < *end_t {
                return i;
            }
        }
        self.segments.len() - 1
    }
}

pub fn validate_tempo_ramp_report(
    config: TempoMapConfig,
    segments: Vec<TempoSegment>,
    time_signatures: Vec<TimeSignatureEvent>,
) -> TempoValidationReport {
    let segment_count = segments.len();
    let time_signature_count = time_signatures.len();
    let unique_curve_tags: BTreeSet<String> =
        segments.iter().map(|s| s.curve.tag().to_string()).collect();
    match TempoRampMap::build(config, segments, time_signatures) {
        Ok(map) => map.validation_report(),
        Err(err) => TempoValidationReport {
            is_valid: false,
            segment_count,
            time_signature_count,
            total_ticks: 0,
            total_seconds: 0.0,
            total_samples: 0,
            min_bpm: 0.0,
            max_bpm: 0.0,
            bpm_jump_count: 0,
            slope_discontinuity_count: 0,
            warnings: Vec::new(),
            errors: vec![err],
            segment_summaries: BTreeMap::new(),
            unique_curve_tags,
        },
    }
}

fn validate_config(config: &TempoMapConfig) -> Result<(), TempoRampError> {
    if config.ppq == 0 {
        return Err(TempoRampError::InvalidConfig {
            field: "ppq",
            detail: "每四分音符 Tick 数必须大于 0".to_string(),
        });
    }
    if config.sample_rate == 0 {
        return Err(TempoRampError::InvalidConfig {
            field: "sample_rate",
            detail: "采样率必须大于 0".to_string(),
        });
    }
    if config.integration_subdivisions < 4 || !config.integration_subdivisions.is_multiple_of(2) {
        return Err(TempoRampError::InvalidConfig {
            field: "integration_subdivisions",
            detail: "积分细分段数必须为不小于 4 的偶数".to_string(),
        });
    }
    if config.newton_max_iters == 0 {
        return Err(TempoRampError::InvalidConfig {
            field: "newton_max_iters",
            detail: "牛顿迭代最大次数必须大于 0".to_string(),
        });
    }
    if config.bisection_max_iters == 0 {
        return Err(TempoRampError::InvalidConfig {
            field: "bisection_max_iters",
            detail: "二分迭代最大次数必须大于 0".to_string(),
        });
    }
    if !config.time_tolerance_secs.is_finite() || config.time_tolerance_secs <= 0.0 {
        return Err(TempoRampError::InvalidConfig {
            field: "time_tolerance_secs",
            detail: "时间收敛容差必须为有限正数".to_string(),
        });
    }
    if !config.bpm_jump_warning_threshold.is_finite() || config.bpm_jump_warning_threshold < 0.0 {
        return Err(TempoRampError::InvalidConfig {
            field: "bpm_jump_warning_threshold",
            detail: "BPM 跳变告警阈值必须为有限非负数".to_string(),
        });
    }
    if !config.slope_diff_warning_threshold.is_finite() || config.slope_diff_warning_threshold < 0.0
    {
        return Err(TempoRampError::InvalidConfig {
            field: "slope_diff_warning_threshold",
            detail: "斜率不连续告警阈值必须为有限非负数".to_string(),
        });
    }
    Ok(())
}

fn validate_segments(segments: &[TempoSegment]) -> Result<(), TempoRampError> {
    if segments.is_empty() {
        return Err(TempoRampError::EmptySegments);
    }
    let mut seen_ids = BTreeSet::new();
    let mut required_start = 0_u64;

    for seg in segments {
        if !seen_ids.insert(seg.segment_id) {
            return Err(TempoRampError::DuplicateSegmentId {
                segment_id: seg.segment_id,
            });
        }
        if seg.start_tick != required_start {
            return Err(TempoRampError::NonContiguousSegments {
                required_tick: required_start,
                actual_tick: seg.start_tick,
                segment_id: seg.segment_id,
            });
        }
        if seg.end_tick <= seg.start_tick {
            return Err(TempoRampError::InvalidSegmentRange {
                segment_id: seg.segment_id,
                start_tick: seg.start_tick,
                end_tick: seg.end_tick,
            });
        }
        if !is_valid_bpm(seg.start_bpm) {
            return Err(TempoRampError::BpmOutOfRange {
                segment_id: seg.segment_id,
                bpm: seg.start_bpm,
            });
        }
        if !is_valid_bpm(seg.end_bpm) {
            return Err(TempoRampError::BpmOutOfRange {
                segment_id: seg.segment_id,
                bpm: seg.end_bpm,
            });
        }
        validate_curve(seg)?;
        validate_monotonicity(seg)?;
        required_start = seg.end_tick;
    }

    Ok(())
}

fn validate_curve(seg: &TempoSegment) -> Result<(), TempoRampError> {
    match seg.curve {
        TempoCurveKind::Step | TempoCurveKind::Linear => Ok(()),
        TempoCurveKind::CubicBezier {
            p1_x,
            p1_y,
            p2_x,
            p2_y,
        } => {
            if !p1_x.is_finite() || !p2_x.is_finite() || !p1_y.is_finite() || !p2_y.is_finite() {
                return Err(TempoRampError::InvalidCurveParameter {
                    segment_id: seg.segment_id,
                    detail: "贝塞尔控制点必须为有限数值".to_string(),
                });
            }
            if !(0.0..=1.0).contains(&p1_x) || !(0.0..=1.0).contains(&p2_x) {
                return Err(TempoRampError::InvalidCurveParameter {
                    segment_id: seg.segment_id,
                    detail: "贝塞尔控制点时间分量必须位于 0.0 至 1.0 之间".to_string(),
                });
            }
            if !(0.0..=1.0).contains(&p1_y) || !(0.0..=1.0).contains(&p2_y) {
                return Err(TempoRampError::InvalidCurveParameter {
                    segment_id: seg.segment_id,
                    detail: "贝塞尔控制点进度分量必须位于 0.0 至 1.0 之间以保证单调与范围安全"
                        .to_string(),
                });
            }
            Ok(())
        }
        TempoCurveKind::Exponential { shape } | TempoCurveKind::Logarithmic { shape } => {
            if !shape.is_finite() || shape <= 0.0 || shape > MAX_CURVE_SHAPE {
                return Err(TempoRampError::InvalidCurveParameter {
                    segment_id: seg.segment_id,
                    detail: "指数或对数曲线形状参数必须位于 (0.0, 100.0] 之间".to_string(),
                });
            }
            Ok(())
        }
    }
}

fn validate_monotonicity(seg: &TempoSegment) -> Result<(), TempoRampError> {
    if matches!(seg.curve, TempoCurveKind::Step) || (seg.end_bpm - seg.start_bpm).abs() <= EPS_ZERO
    {
        return Ok(());
    }
    let increasing = seg.end_bpm > seg.start_bpm;
    let mut prev = evaluate_segment_bpm(seg, 0.0)?;
    for i in 1..=MONOTONIC_SAMPLE_COUNT {
        let u = i as f64 / MONOTONIC_SAMPLE_COUNT as f64;
        let cur = evaluate_segment_bpm(seg, u)?;
        if !is_valid_bpm(cur) {
            return Err(TempoRampError::BpmOutOfRange {
                segment_id: seg.segment_id,
                bpm: cur,
            });
        }
        if increasing && cur + 1e-9 < prev {
            return Err(TempoRampError::NonMonotonicCurve {
                segment_id: seg.segment_id,
                detail: "渐快曲线出现局部下降".to_string(),
            });
        }
        if !increasing && cur > prev + 1e-9 {
            return Err(TempoRampError::NonMonotonicCurve {
                segment_id: seg.segment_id,
                detail: "渐慢曲线出现局部上升".to_string(),
            });
        }
        prev = cur;
    }
    Ok(())
}

fn validate_time_signatures(events: &[TimeSignatureEvent]) -> Result<(), TempoRampError> {
    if events.is_empty() {
        return Err(TempoRampError::EmptyTimeSignatures);
    }
    if events[0].start_tick != 0 {
        return Err(TempoRampError::TimeSignatureNotAtOrigin {
            actual_tick: events[0].start_tick,
        });
    }
    let mut prev_tick = 0_u64;
    for (i, ts) in events.iter().enumerate() {
        if ts.numerator == 0 || !is_valid_denominator(ts.denominator) {
            return Err(TempoRampError::InvalidTimeSignature {
                event_id: ts.event_id,
                numerator: ts.numerator,
                denominator: ts.denominator,
            });
        }
        if i > 0 {
            if ts.start_tick <= prev_tick {
                return Err(TempoRampError::TimeSignatureNotStrictlyIncreasing {
                    event_id: ts.event_id,
                    prev_tick,
                    actual_tick: ts.start_tick,
                });
            }
            prev_tick = ts.start_tick;
        }
    }
    Ok(())
}

fn is_valid_bpm(bpm: f64) -> bool {
    bpm.is_finite() && (MIN_BPM..=MAX_BPM).contains(&bpm)
}

fn is_valid_denominator(denominator: u16) -> bool {
    matches!(denominator, 1 | 2 | 4 | 8 | 16 | 32 | 64)
}

fn ticks_per_beat(ppq: u32, denominator: u16) -> u64 {
    (u64::from(ppq) * 4) / u64::from(denominator)
}

fn normalized_u(seg: &TempoSegment, exact_tick: f64) -> f64 {
    let span = (seg.end_tick - seg.start_tick) as f64;
    if span <= EPS_ZERO {
        return 0.0;
    }
    ((exact_tick - seg.start_tick as f64) / span).clamp(0.0, 1.0)
}

fn cubic_bezier_1d(p1: f64, p2: f64, t: f64) -> f64 {
    let inv = 1.0 - t;
    3.0 * inv * inv * t * p1 + 3.0 * inv * t * t * p2 + t * t * t
}

fn cubic_bezier_1d_deriv(p1: f64, p2: f64, t: f64) -> f64 {
    let inv = 1.0 - t;
    3.0 * inv * inv * p1 + 6.0 * inv * t * (p2 - p1) + 3.0 * t * t * (1.0 - p2)
}

fn solve_cubic_bezier_y(p1_x: f64, p1_y: f64, p2_x: f64, p2_y: f64, u: f64) -> f64 {
    let target = u.clamp(0.0, 1.0);
    if target <= 0.0 {
        return 0.0;
    }
    if target >= 1.0 {
        return 1.0;
    }
    let mut lo = 0.0_f64;
    let mut hi = 1.0_f64;
    let mut t = target;
    let mut converged = false;

    for _ in 0..16 {
        let x = cubic_bezier_1d(p1_x, p2_x, t);
        let diff = x - target;
        if diff.abs() <= 1e-12 {
            converged = true;
            break;
        }
        if diff < 0.0 {
            lo = lo.max(t);
        } else {
            hi = hi.min(t);
        }
        let d = cubic_bezier_1d_deriv(p1_x, p2_x, t);
        if d > EPS_ZERO {
            let next = t - diff / d;
            if next > lo && next < hi {
                t = next;
            } else {
                t = 0.5 * (lo + hi);
            }
        } else {
            t = 0.5 * (lo + hi);
        }
    }

    if !converged {
        for _ in 0..40 {
            let mid = 0.5 * (lo + hi);
            let x = cubic_bezier_1d(p1_x, p2_x, mid);
            t = mid;
            if (x - target).abs() <= 1e-12 || (hi - lo) <= 1e-15 {
                break;
            }
            if x < target {
                lo = mid;
            } else {
                hi = mid;
            }
        }
    }

    cubic_bezier_1d(p1_y, p2_y, t).clamp(0.0, 1.0)
}

pub fn evaluate_curve_progress(curve: TempoCurveKind, u: f64) -> f64 {
    let clamped = u.clamp(0.0, 1.0);
    match curve {
        TempoCurveKind::Step => {
            if clamped >= 1.0 {
                1.0
            } else {
                0.0
            }
        }
        TempoCurveKind::Linear => clamped,
        TempoCurveKind::CubicBezier {
            p1_x,
            p1_y,
            p2_x,
            p2_y,
        } => solve_cubic_bezier_y(p1_x, p1_y, p2_x, p2_y, clamped),
        TempoCurveKind::Exponential { shape } => {
            let denom = shape.exp() - 1.0;
            if denom.abs() <= EPS_ZERO {
                clamped
            } else {
                ((shape * clamped).exp() - 1.0) / denom
            }
        }
        TempoCurveKind::Logarithmic { shape } => {
            let denom = (1.0 + shape).ln();
            if denom.abs() <= EPS_ZERO {
                clamped
            } else {
                (1.0 + shape * clamped).ln() / denom
            }
        }
    }
}

pub fn evaluate_segment_bpm(seg: &TempoSegment, u: f64) -> Result<f64, TempoRampError> {
    let progress = evaluate_curve_progress(seg.curve, u);
    let bpm = seg.start_bpm + (seg.end_bpm - seg.start_bpm) * progress;
    if !bpm.is_finite() {
        return Err(TempoRampError::BpmOutOfRange {
            segment_id: seg.segment_id,
            bpm,
        });
    }
    Ok(bpm)
}

fn integrate_segment_interval(
    seg: &TempoSegment,
    u0: f64,
    u1: f64,
    config: &TempoMapConfig,
) -> Result<f64, TempoRampError> {
    if u1 <= u0 {
        return Ok(0.0);
    }
    let total_beats = (seg.end_tick - seg.start_tick) as f64 / f64::from(config.ppq);
    match seg.curve {
        TempoCurveKind::Step => Ok(60.0 * total_beats * (u1 - u0) / seg.start_bpm),
        TempoCurveKind::Linear => {
            let b0 = seg.start_bpm + (seg.end_bpm - seg.start_bpm) * u0;
            let b1 = seg.start_bpm + (seg.end_bpm - seg.start_bpm) * u1;
            let delta_bpm = b1 - b0;
            if delta_bpm.abs() <= 1e-9 {
                Ok(60.0 * total_beats * (u1 - u0) / b0)
            } else {
                Ok(60.0 * total_beats * (u1 - u0) * (b1 / b0).ln() / delta_bpm)
            }
        }
        TempoCurveKind::CubicBezier { .. }
        | TempoCurveKind::Exponential { .. }
        | TempoCurveKind::Logarithmic { .. } => {
            let n = config.integration_subdivisions;
            let h = (u1 - u0) / n as f64;
            let mut sum =
                60.0 / evaluate_segment_bpm(seg, u0)? + 60.0 / evaluate_segment_bpm(seg, u1)?;
            for i in 1..n {
                let u = u0 + h * i as f64;
                let weight = if i % 2 == 0 { 2.0 } else { 4.0 };
                sum += weight * (60.0 / evaluate_segment_bpm(seg, u)?);
            }
            Ok(total_beats * (h / 3.0) * sum)
        }
    }
}

fn estimate_slope_bpm_per_beat(seg: &TempoSegment, u: f64, seg_beats: f64) -> f64 {
    if seg_beats <= EPS_ZERO || matches!(seg.curve, TempoCurveKind::Step) {
        return 0.0;
    }
    let h = DEFAULT_DERIVATIVE_STEP;
    let (ua, ub) = if u <= h {
        (0.0, h)
    } else if u >= 1.0 - h {
        (1.0 - h, 1.0)
    } else {
        (u - h, u + h)
    };
    let pa = evaluate_curve_progress(seg.curve, ua);
    let pb = evaluate_curve_progress(seg.curve, ub);
    let ba = seg.start_bpm + (seg.end_bpm - seg.start_bpm) * pa;
    let bb = seg.start_bpm + (seg.end_bpm - seg.start_bpm) * pb;
    ((bb - ba) / (ub - ua)) / seg_beats
}

#[cfg(test)]
mod tests;
