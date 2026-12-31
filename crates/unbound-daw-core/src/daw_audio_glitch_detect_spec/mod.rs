use std::fmt;

const DEFAULT_SAMPLE_RATE_HZ: u32 = 48_000;
const DEFAULT_SLOPE_JUMP_THRESHOLD: f32 = 0.65;
const DEFAULT_SILENCE_EPSILON: f32 = 1.0e-6;
const DEFAULT_MIN_DROPOUT_FRAMES: usize = 64;
const DEFAULT_DC_WINDOW_FRAMES: usize = 512;
const DEFAULT_DC_OFFSET_WARN_THRESHOLD: f32 = 0.02;
const DEFAULT_DC_DRIFT_WARN_THRESHOLD: f32 = 0.015;
const DEFAULT_CLIP_THRESHOLD: f32 = 0.999;
const DEFAULT_MIN_CLIP_FRAMES: usize = 3;
const DEFAULT_FAIL_SLOPE_JUMP_COUNT: usize = 4;
const DEFAULT_BLOCKER_SLOPE_JUMP_COUNT: usize = 16;
const DEFAULT_FAIL_DROPOUT_FRAMES: usize = 512;
const DEFAULT_FAIL_CLIP_FRAMES: usize = 16;
const DEFAULT_MAX_CHANNELS: usize = 128;
const DEFAULT_REGRESSION_SLOPE_BUDGET: usize = 0;
const DEFAULT_REGRESSION_DROPOUT_FRAME_BUDGET: usize = 0;
const DEFAULT_REGRESSION_CLIP_FRAME_BUDGET: usize = 0;
const DEFAULT_REGRESSION_DC_WARN_BUDGET: usize = 0;
const DEFAULT_MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const DEFAULT_MAX_SAMPLE_RATE_HZ: u32 = 384_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ReportGrade {
    Pass,
    Notice,
    Warn,
    Fail,
    Blocker,
}

impl ReportGrade {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Pass => "通过",
            Self::Notice => "提示",
            Self::Warn => "告警",
            Self::Fail => "失败",
            Self::Blocker => "阻断",
        }
    }

    pub fn blocks_release(self) -> bool {
        matches!(self, Self::Fail | Self::Blocker)
    }

    pub fn escalate(self, other: Self) -> Self {
        if other > self { other } else { self }
    }
}

impl fmt::Display for ReportGrade {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label_zh())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GlitchSpecError {
    InvalidSampleRate {
        value: u32,
    },
    InvalidChannelCount {
        value: usize,
    },
    InvalidInterleavedLength {
        total_samples: usize,
        channels: usize,
    },
    EmptyAudioBuffer,
    ChannelLengthMismatch {
        expected: usize,
        actual: usize,
        channel: usize,
    },
    InvalidSlopeThreshold {
        reason: &'static str,
    },
    InvalidSilenceEpsilon {
        reason: &'static str,
    },
    InvalidMinDropoutFrames,
    InvalidDcWindowFrames,
    InvalidDcThreshold {
        reason: &'static str,
    },
    InvalidClipThreshold {
        reason: &'static str,
    },
    InvalidMinClipFrames,
    InvalidGradingThresholds {
        reason: &'static str,
    },
}

impl fmt::Display for GlitchSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { value } => {
                write!(
                    f,
                    "采样率超出支持范围：{value} Hz（允许 {DEFAULT_MIN_SAMPLE_RATE_HZ}..={DEFAULT_MAX_SAMPLE_RATE_HZ} Hz）"
                )
            }
            Self::InvalidChannelCount { value } => {
                write!(f, "声道数无效：{value}（允许 1..={DEFAULT_MAX_CHANNELS}）")
            }
            Self::InvalidInterleavedLength {
                total_samples,
                channels,
            } => {
                write!(
                    f,
                    "交错采样长度 {total_samples} 不能被声道数 {channels} 整除"
                )
            }
            Self::EmptyAudioBuffer => f.write_str("音频缓冲为空，无法执行毛刺检测"),
            Self::ChannelLengthMismatch {
                expected,
                actual,
                channel,
            } => {
                write!(
                    f,
                    "第 {channel} 声道帧数不一致：预期 {expected}，实际 {actual}"
                )
            }
            Self::InvalidSlopeThreshold { reason } => {
                write!(f, "一阶差分斜率突变阈值无效：{reason}")
            }
            Self::InvalidSilenceEpsilon { reason } => {
                write!(f, "静音零值容差无效：{reason}")
            }
            Self::InvalidMinDropoutFrames => f.write_str("连续零值静音断流最小帧数必须大于 0"),
            Self::InvalidDcWindowFrames => f.write_str("直流偏置检测窗口帧数必须大于 0"),
            Self::InvalidDcThreshold { reason } => {
                write!(f, "直流偏置告警阈值无效：{reason}")
            }
            Self::InvalidClipThreshold { reason } => {
                write!(f, "削波判定阈值无效：{reason}")
            }
            Self::InvalidMinClipFrames => f.write_str("连续削波最小帧数必须大于 0"),
            Self::InvalidGradingThresholds { reason } => {
                write!(f, "回归报告分级阈值无效：{reason}")
            }
        }
    }
}

impl std::error::Error for GlitchSpecError {}

#[derive(Debug, Clone, PartialEq)]
pub struct GlitchDetectConfig {
    pub sample_rate_hz: u32,
    pub slope_jump_threshold: f32,
    pub silence_epsilon: f32,
    pub min_dropout_frames: usize,
    pub dc_window_frames: usize,
    pub dc_offset_warn_threshold: f32,
    pub dc_drift_warn_threshold: f32,
    pub clip_threshold: f32,
    pub min_clip_frames: usize,
    pub fail_slope_jump_count: usize,
    pub blocker_slope_jump_count: usize,
    pub fail_dropout_frames: usize,
    pub fail_clip_frames: usize,
}

impl Default for GlitchDetectConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            slope_jump_threshold: DEFAULT_SLOPE_JUMP_THRESHOLD,
            silence_epsilon: DEFAULT_SILENCE_EPSILON,
            min_dropout_frames: DEFAULT_MIN_DROPOUT_FRAMES,
            dc_window_frames: DEFAULT_DC_WINDOW_FRAMES,
            dc_offset_warn_threshold: DEFAULT_DC_OFFSET_WARN_THRESHOLD,
            dc_drift_warn_threshold: DEFAULT_DC_DRIFT_WARN_THRESHOLD,
            clip_threshold: DEFAULT_CLIP_THRESHOLD,
            min_clip_frames: DEFAULT_MIN_CLIP_FRAMES,
            fail_slope_jump_count: DEFAULT_FAIL_SLOPE_JUMP_COUNT,
            blocker_slope_jump_count: DEFAULT_BLOCKER_SLOPE_JUMP_COUNT,
            fail_dropout_frames: DEFAULT_FAIL_DROPOUT_FRAMES,
            fail_clip_frames: DEFAULT_FAIL_CLIP_FRAMES,
        }
    }
}

impl GlitchDetectConfig {
    pub fn validate(&self) -> Result<(), GlitchSpecError> {
        if !(DEFAULT_MIN_SAMPLE_RATE_HZ..=DEFAULT_MAX_SAMPLE_RATE_HZ).contains(&self.sample_rate_hz)
        {
            return Err(GlitchSpecError::InvalidSampleRate {
                value: self.sample_rate_hz,
            });
        }
        if !self.slope_jump_threshold.is_finite() || self.slope_jump_threshold <= 0.0 {
            return Err(GlitchSpecError::InvalidSlopeThreshold {
                reason: "必须为有限正数",
            });
        }
        if !self.silence_epsilon.is_finite() || self.silence_epsilon < 0.0 {
            return Err(GlitchSpecError::InvalidSilenceEpsilon {
                reason: "必须为有限非负数",
            });
        }
        if self.min_dropout_frames == 0 {
            return Err(GlitchSpecError::InvalidMinDropoutFrames);
        }
        if self.dc_window_frames == 0 {
            return Err(GlitchSpecError::InvalidDcWindowFrames);
        }
        if !self.dc_offset_warn_threshold.is_finite() || self.dc_offset_warn_threshold <= 0.0 {
            return Err(GlitchSpecError::InvalidDcThreshold {
                reason: "直流偏置绝对值阈值必须为有限正数",
            });
        }
        if !self.dc_drift_warn_threshold.is_finite() || self.dc_drift_warn_threshold <= 0.0 {
            return Err(GlitchSpecError::InvalidDcThreshold {
                reason: "直流偏置漂移阈值必须为有限正数",
            });
        }
        if !self.clip_threshold.is_finite()
            || self.clip_threshold <= 0.0
            || self.clip_threshold > 1.0
        {
            return Err(GlitchSpecError::InvalidClipThreshold {
                reason: "必须位于 (0.0, 1.0] 区间内",
            });
        }
        if self.min_clip_frames == 0 {
            return Err(GlitchSpecError::InvalidMinClipFrames);
        }
        if self.fail_slope_jump_count == 0
            || self.blocker_slope_jump_count < self.fail_slope_jump_count
        {
            return Err(GlitchSpecError::InvalidGradingThresholds {
                reason: "阻断阶跃次数必须大于或等于失败阶跃次数且均大于 0",
            });
        }
        if self.fail_dropout_frames == 0 || self.fail_clip_frames == 0 {
            return Err(GlitchSpecError::InvalidGradingThresholds {
                reason: "失败断流帧数与失败削波帧数必须大于 0",
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SlopeJumpEvent {
    pub channel: usize,
    pub frame_index: usize,
    pub prev_sample: f32,
    pub curr_sample: f32,
    pub abs_delta: f32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DropoutSpan {
    pub channel: usize,
    pub start_frame: usize,
    pub end_frame: usize,
    pub frame_count: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DcOffsetWarning {
    pub channel: usize,
    pub window_start_frame: usize,
    pub window_end_frame: usize,
    pub mean_offset: f32,
    pub drift_delta: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClipSpan {
    pub channel: usize,
    pub start_frame: usize,
    pub end_frame: usize,
    pub frame_count: usize,
    pub peak_abs: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GlitchDetectReport {
    pub sample_rate_hz: u32,
    pub channel_count: usize,
    pub total_frames: usize,
    pub slope_jumps: Vec<SlopeJumpEvent>,
    pub max_slope_jump: f32,
    pub dropout_spans: Vec<DropoutSpan>,
    pub total_dropout_frames: usize,
    pub dc_warnings: Vec<DcOffsetWarning>,
    pub max_abs_dc_offset: f32,
    pub max_dc_drift: f32,
    pub clip_spans: Vec<ClipSpan>,
    pub total_clip_frames: usize,
    pub non_finite_count: usize,
    pub grade: ReportGrade,
    pub reasons: Vec<String>,
}

impl GlitchDetectReport {
    pub fn summary_zh(&self) -> String {
        format!(
            "分级={} | 声道={} 帧数={} | 阶跃突变={} (最大={:.4}) | 静音断流段={} ({} 帧) | 直流告警={} (最大偏置={:.4} 最大漂移={:.4}) | 削波段={} ({} 帧) | 非有限值={}",
            self.grade,
            self.channel_count,
            self.total_frames,
            self.slope_jumps.len(),
            self.max_slope_jump,
            self.dropout_spans.len(),
            self.total_dropout_frames,
            self.dc_warnings.len(),
            self.max_abs_dc_offset,
            self.max_dc_drift,
            self.clip_spans.len(),
            self.total_clip_frames,
            self.non_finite_count,
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RegressionBudget {
    pub max_extra_slope_jumps: usize,
    pub max_extra_dropout_frames: usize,
    pub max_extra_clip_frames: usize,
    pub max_extra_dc_warnings: usize,
}

impl Default for RegressionBudget {
    fn default() -> Self {
        Self {
            max_extra_slope_jumps: DEFAULT_REGRESSION_SLOPE_BUDGET,
            max_extra_dropout_frames: DEFAULT_REGRESSION_DROPOUT_FRAME_BUDGET,
            max_extra_clip_frames: DEFAULT_REGRESSION_CLIP_FRAME_BUDGET,
            max_extra_dc_warnings: DEFAULT_REGRESSION_DC_WARN_BUDGET,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegressionComparison {
    pub delta_slope_jumps: isize,
    pub delta_dropout_frames: isize,
    pub delta_clip_frames: isize,
    pub delta_dc_warnings: isize,
    pub delta_non_finite: isize,
    pub grade: ReportGrade,
    pub reasons: Vec<String>,
}

pub fn inspect_interleaved(
    samples: &[f32],
    channels: usize,
    config: &GlitchDetectConfig,
) -> Result<GlitchDetectReport, GlitchSpecError> {
    config.validate()?;
    if channels == 0 || channels > DEFAULT_MAX_CHANNELS {
        return Err(GlitchSpecError::InvalidChannelCount { value: channels });
    }
    if samples.is_empty() {
        return Err(GlitchSpecError::EmptyAudioBuffer);
    }
    if !samples.len().is_multiple_of(channels) {
        return Err(GlitchSpecError::InvalidInterleavedLength {
            total_samples: samples.len(),
            channels,
        });
    }

    let total_frames = samples.len() / channels;
    let mut planar: Vec<Vec<f32>> = vec![Vec::with_capacity(total_frames); channels];
    for frame in samples.chunks_exact(channels) {
        for (ch, &sample) in frame.iter().enumerate() {
            planar[ch].push(sample);
        }
    }
    let refs: Vec<&[f32]> = planar.iter().map(Vec::as_slice).collect();
    inspect_planar(&refs, config)
}

pub fn inspect_planar(
    channels: &[&[f32]],
    config: &GlitchDetectConfig,
) -> Result<GlitchDetectReport, GlitchSpecError> {
    config.validate()?;
    if channels.is_empty() || channels.len() > DEFAULT_MAX_CHANNELS {
        return Err(GlitchSpecError::InvalidChannelCount {
            value: channels.len(),
        });
    }
    let total_frames = channels[0].len();
    if total_frames == 0 {
        return Err(GlitchSpecError::EmptyAudioBuffer);
    }
    for (idx, lane) in channels.iter().enumerate().skip(1) {
        if lane.len() != total_frames {
            return Err(GlitchSpecError::ChannelLengthMismatch {
                expected: total_frames,
                actual: lane.len(),
                channel: idx,
            });
        }
    }

    let mut slope_jumps = Vec::new();
    let mut max_slope_jump = 0.0_f32;
    let mut dropout_spans = Vec::new();
    let mut total_dropout_frames = 0_usize;
    let mut dc_warnings = Vec::new();
    let mut max_abs_dc_offset = 0.0_f32;
    let mut max_dc_drift = 0.0_f32;
    let mut clip_spans = Vec::new();
    let mut total_clip_frames = 0_usize;
    let mut non_finite_count = 0_usize;

    for (ch, &lane) in channels.iter().enumerate() {
        scan_slope_jumps(
            lane,
            ch,
            config,
            &mut slope_jumps,
            &mut max_slope_jump,
            &mut non_finite_count,
        );
        scan_dropout_spans(
            lane,
            ch,
            config,
            &mut dropout_spans,
            &mut total_dropout_frames,
        );
        scan_dc_offset(
            lane,
            ch,
            config,
            &mut dc_warnings,
            &mut max_abs_dc_offset,
            &mut max_dc_drift,
        );
        scan_clip_spans(lane, ch, config, &mut clip_spans, &mut total_clip_frames);
    }

    let (grade, reasons) = evaluate_grade(
        config,
        slope_jumps.len(),
        total_dropout_frames,
        dc_warnings.len(),
        total_clip_frames,
        non_finite_count,
    );

    Ok(GlitchDetectReport {
        sample_rate_hz: config.sample_rate_hz,
        channel_count: channels.len(),
        total_frames,
        slope_jumps,
        max_slope_jump,
        dropout_spans,
        total_dropout_frames,
        dc_warnings,
        max_abs_dc_offset,
        max_dc_drift,
        clip_spans,
        total_clip_frames,
        non_finite_count,
        grade,
        reasons,
    })
}

pub fn compare_reports(
    baseline: &GlitchDetectReport,
    candidate: &GlitchDetectReport,
    budget: &RegressionBudget,
) -> RegressionComparison {
    let delta_slope_jumps =
        candidate.slope_jumps.len() as isize - baseline.slope_jumps.len() as isize;
    let delta_dropout_frames =
        candidate.total_dropout_frames as isize - baseline.total_dropout_frames as isize;
    let delta_clip_frames =
        candidate.total_clip_frames as isize - baseline.total_clip_frames as isize;
    let delta_dc_warnings =
        candidate.dc_warnings.len() as isize - baseline.dc_warnings.len() as isize;
    let delta_non_finite = candidate.non_finite_count as isize - baseline.non_finite_count as isize;

    let mut grade = candidate.grade;
    let mut reasons = Vec::new();

    if delta_non_finite > 0 {
        grade = grade.escalate(ReportGrade::Blocker);
        reasons.push(format!("非有限值数量较基线增加 {delta_non_finite} 处"));
    }
    if delta_slope_jumps > budget.max_extra_slope_jumps as isize {
        grade = grade.escalate(ReportGrade::Fail);
        reasons.push(format!(
            "一阶差分阶跃突变较基线增加 {delta_slope_jumps} 次（预算 {}）",
            budget.max_extra_slope_jumps
        ));
    }
    if delta_dropout_frames > budget.max_extra_dropout_frames as isize {
        grade = grade.escalate(ReportGrade::Fail);
        reasons.push(format!(
            "连续静音断流帧数较基线增加 {delta_dropout_frames} 帧（预算 {}）",
            budget.max_extra_dropout_frames
        ));
    }
    if delta_clip_frames > budget.max_extra_clip_frames as isize {
        grade = grade.escalate(ReportGrade::Fail);
        reasons.push(format!(
            "连续削波帧数较基线增加 {delta_clip_frames} 帧（预算 {}）",
            budget.max_extra_clip_frames
        ));
    }
    if delta_dc_warnings > budget.max_extra_dc_warnings as isize {
        grade = grade.escalate(ReportGrade::Warn);
        reasons.push(format!(
            "直流偏置漂移告警较基线增加 {delta_dc_warnings} 次（预算 {}）",
            budget.max_extra_dc_warnings
        ));
    }

    if reasons.is_empty() && grade == ReportGrade::Pass {
        reasons.push("未检测到相对基线的音频质量回归".to_string());
    }

    RegressionComparison {
        delta_slope_jumps,
        delta_dropout_frames,
        delta_clip_frames,
        delta_dc_warnings,
        delta_non_finite,
        grade,
        reasons,
    }
}

fn scan_slope_jumps(
    lane: &[f32],
    channel: usize,
    config: &GlitchDetectConfig,
    events: &mut Vec<SlopeJumpEvent>,
    max_slope_jump: &mut f32,
    non_finite_count: &mut usize,
) {
    let mut prev_finite: Option<f32> = None;
    for (idx, &sample) in lane.iter().enumerate() {
        if !sample.is_finite() {
            *non_finite_count += 1;
            prev_finite = None;
            continue;
        }
        if let Some(prev) = prev_finite {
            let abs_delta = (sample - prev).abs();
            if abs_delta > *max_slope_jump {
                *max_slope_jump = abs_delta;
            }
            if abs_delta > config.slope_jump_threshold {
                events.push(SlopeJumpEvent {
                    channel,
                    frame_index: idx,
                    prev_sample: prev,
                    curr_sample: sample,
                    abs_delta,
                });
            }
        }
        prev_finite = Some(sample);
    }
}

fn scan_dropout_spans(
    lane: &[f32],
    channel: usize,
    config: &GlitchDetectConfig,
    spans: &mut Vec<DropoutSpan>,
    total_dropout_frames: &mut usize,
) {
    let mut run_start: Option<usize> = None;
    for (idx, &sample) in lane.iter().enumerate() {
        let is_silent = sample.is_finite() && sample.abs() <= config.silence_epsilon;
        if is_silent {
            if run_start.is_none() {
                run_start = Some(idx);
            }
        } else if let Some(start) = run_start.take() {
            let count = idx - start;
            if count >= config.min_dropout_frames {
                *total_dropout_frames += count;
                spans.push(DropoutSpan {
                    channel,
                    start_frame: start,
                    end_frame: idx - 1,
                    frame_count: count,
                });
            }
        }
    }
    if let Some(start) = run_start {
        let count = lane.len() - start;
        if count >= config.min_dropout_frames {
            *total_dropout_frames += count;
            spans.push(DropoutSpan {
                channel,
                start_frame: start,
                end_frame: lane.len() - 1,
                frame_count: count,
            });
        }
    }
}

fn scan_dc_offset(
    lane: &[f32],
    channel: usize,
    config: &GlitchDetectConfig,
    warnings: &mut Vec<DcOffsetWarning>,
    max_abs_dc_offset: &mut f32,
    max_dc_drift: &mut f32,
) {
    let mut prev_mean: Option<f32> = None;
    let mut start = 0_usize;
    while start < lane.len() {
        let end = (start + config.dc_window_frames).min(lane.len());
        let mut sum = 0.0_f64;
        let mut count = 0_usize;
        for &sample in &lane[start..end] {
            if sample.is_finite() {
                sum += f64::from(sample);
                count += 1;
            }
        }
        if count > 0 {
            let mean = (sum / count as f64) as f32;
            let abs_mean = mean.abs();
            if abs_mean > *max_abs_dc_offset {
                *max_abs_dc_offset = abs_mean;
            }
            let drift_delta = match prev_mean {
                Some(prev) => (mean - prev).abs(),
                None => 0.0,
            };
            if drift_delta > *max_dc_drift {
                *max_dc_drift = drift_delta;
            }
            if abs_mean >= config.dc_offset_warn_threshold
                || drift_delta >= config.dc_drift_warn_threshold
            {
                warnings.push(DcOffsetWarning {
                    channel,
                    window_start_frame: start,
                    window_end_frame: end - 1,
                    mean_offset: mean,
                    drift_delta,
                });
            }
            prev_mean = Some(mean);
        }
        start = end;
    }
}

fn scan_clip_spans(
    lane: &[f32],
    channel: usize,
    config: &GlitchDetectConfig,
    spans: &mut Vec<ClipSpan>,
    total_clip_frames: &mut usize,
) {
    let mut run_start: Option<usize> = None;
    let mut run_peak = 0.0_f32;
    for (idx, &sample) in lane.iter().enumerate() {
        let abs_val = sample.abs();
        let is_clip = sample.is_finite() && abs_val >= config.clip_threshold;
        if is_clip {
            if run_start.is_none() {
                run_start = Some(idx);
                run_peak = abs_val;
            } else if abs_val > run_peak {
                run_peak = abs_val;
            }
        } else if let Some(start) = run_start.take() {
            let count = idx - start;
            if count >= config.min_clip_frames {
                *total_clip_frames += count;
                spans.push(ClipSpan {
                    channel,
                    start_frame: start,
                    end_frame: idx - 1,
                    frame_count: count,
                    peak_abs: run_peak,
                });
            }
            run_peak = 0.0;
        }
    }
    if let Some(start) = run_start {
        let count = lane.len() - start;
        if count >= config.min_clip_frames {
            *total_clip_frames += count;
            spans.push(ClipSpan {
                channel,
                start_frame: start,
                end_frame: lane.len() - 1,
                frame_count: count,
                peak_abs: run_peak,
            });
        }
    }
}

fn evaluate_grade(
    config: &GlitchDetectConfig,
    slope_jump_count: usize,
    total_dropout_frames: usize,
    dc_warning_count: usize,
    total_clip_frames: usize,
    non_finite_count: usize,
) -> (ReportGrade, Vec<String>) {
    let mut grade = ReportGrade::Pass;
    let mut reasons = Vec::new();

    if non_finite_count > 0 {
        grade = grade.escalate(ReportGrade::Blocker);
        reasons.push(format!(
            "检测到 {non_finite_count} 个非有限采样值（NaN/Inf）"
        ));
    }

    if slope_jump_count >= config.blocker_slope_jump_count {
        grade = grade.escalate(ReportGrade::Blocker);
        reasons.push(format!(
            "一阶差分阶跃突变达 {slope_jump_count} 次，达到阻断阈值 {}",
            config.blocker_slope_jump_count
        ));
    } else if slope_jump_count >= config.fail_slope_jump_count {
        grade = grade.escalate(ReportGrade::Fail);
        reasons.push(format!(
            "一阶差分阶跃突变达 {slope_jump_count} 次，达到失败阈值 {}",
            config.fail_slope_jump_count
        ));
    } else if slope_jump_count > 0 {
        grade = grade.escalate(ReportGrade::Warn);
        reasons.push(format!("检测到 {slope_jump_count} 次一阶差分阶跃突变"));
    }

    if total_dropout_frames >= config.fail_dropout_frames {
        grade = grade.escalate(ReportGrade::Fail);
        reasons.push(format!(
            "连续静音断流累计 {total_dropout_frames} 帧，达到失败阈值 {}",
            config.fail_dropout_frames
        ));
    } else if total_dropout_frames > 0 {
        grade = grade.escalate(ReportGrade::Warn);
        reasons.push(format!("检测到连续静音断流累计 {total_dropout_frames} 帧"));
    }

    if total_clip_frames >= config.fail_clip_frames {
        grade = grade.escalate(ReportGrade::Fail);
        reasons.push(format!(
            "连续削波累计 {total_clip_frames} 帧，达到失败阈值 {}",
            config.fail_clip_frames
        ));
    } else if total_clip_frames > 0 {
        grade = grade.escalate(ReportGrade::Warn);
        reasons.push(format!("检测到连续削波累计 {total_clip_frames} 帧"));
    }

    if dc_warning_count > 0 {
        grade = grade.escalate(ReportGrade::Notice);
        reasons.push(format!(
            "检测到 {dc_warning_count} 个直流偏置或漂移告警窗口"
        ));
    }

    if reasons.is_empty() {
        reasons.push("全部声学毛刺与断流指标均在正常范围内".to_string());
    }

    (grade, reasons)
}

#[cfg(test)]
mod tests;
