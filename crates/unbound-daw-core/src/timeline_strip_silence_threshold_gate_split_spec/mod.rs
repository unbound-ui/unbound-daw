use core::fmt;
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;

const MIN_FLOOR_DB: f64 = -144.0;
const EPSILON_AMP: f64 = 1.0e-7;

#[derive(Debug, Clone, PartialEq)]
pub enum StripSilenceError {
    InvalidSampleRate,
    InvalidWindowFrames,
    InvalidThresholdOrder { open_db: f64, close_db: f64 },
    NonFiniteParameter { name: &'static str },
    InvalidDurationParameter { name: &'static str },
    EmptySourceRange,
    ClipBoundsOutOfRange { clip_id: u64 },
    ClipOrderViolation { previous_id: u64, next_id: u64 },
    UnexpectedClipOverlap { previous_id: u64, next_id: u64 },
    EmptyClipDuration { clip_id: u64 },
}

impl fmt::Display for StripSilenceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate => write!(f, "采样率必须大于零"),
            Self::InvalidWindowFrames => {
                write!(f, "分析窗口帧数必须大于零且步长不得为零或大于窗口帧数")
            }
            Self::InvalidThresholdOrder { open_db, close_db } => {
                write!(
                    f,
                    "开启门限必须大于或等于关闭门限（当前开启 {open_db:.2} dBFS，关闭 {close_db:.2} dBFS）"
                )
            }
            Self::NonFiniteParameter { name } => write!(f, "参数 {name} 必须为有限数值"),
            Self::InvalidDurationParameter { name } => write!(f, "时长参数 {name} 不得为负数"),
            Self::EmptySourceRange => write!(f, "源音频范围为空或总帧数为零"),
            Self::ClipBoundsOutOfRange { clip_id } => {
                write!(f, "片段 {clip_id} 超出源音频边界")
            }
            Self::ClipOrderViolation {
                previous_id,
                next_id,
            } => write!(f, "片段顺序异常：{previous_id} 必须早于 {next_id}"),
            Self::UnexpectedClipOverlap {
                previous_id,
                next_id,
            } => write!(f, "片段 {previous_id} 与片段 {next_id} 存在未允许的重叠"),
            Self::EmptyClipDuration { clip_id } => write!(f, "片段 {clip_id} 时长为零"),
        }
    }
}

impl Error for StripSilenceError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DetectorMode {
    Peak,
    Rms,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FadeCurveShape {
    Linear,
    EqualPower,
    SCurve,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverlapTrimMode {
    MidpointSplit,
    KeepPreviousEnd,
    KeepNextStart,
    Crossfade,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GateState {
    Closed,
    Open,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SplitEventKind {
    GateOpened,
    GateClosed,
    SilenceMerged,
    ShortActiveDropped,
    OverlapTrimmed,
}

impl SplitEventKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::GateOpened => "gate_opened",
            Self::GateClosed => "gate_closed",
            Self::SilenceMerged => "silence_merged",
            Self::ShortActiveDropped => "short_active_dropped",
            Self::OverlapTrimmed => "overlap_trimmed",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct StripSilenceConfig {
    pub sample_rate_hz: u32,
    pub open_threshold_db: f64,
    pub close_threshold_db: f64,
    pub min_active_ms: f64,
    pub min_silence_ms: f64,
    pub pre_pad_ms: f64,
    pub post_pad_ms: f64,
    pub fade_in_ms: f64,
    pub fade_out_ms: f64,
    pub fade_curve: FadeCurveShape,
    pub overlap_mode: OverlapTrimMode,
    pub detector_mode: DetectorMode,
    pub window_frames: usize,
    pub hop_frames: usize,
}

impl Default for StripSilenceConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000,
            open_threshold_db: -36.0,
            close_threshold_db: -44.0,
            min_active_ms: 80.0,
            min_silence_ms: 120.0,
            pre_pad_ms: 15.0,
            post_pad_ms: 40.0,
            fade_in_ms: 5.0,
            fade_out_ms: 12.0,
            fade_curve: FadeCurveShape::EqualPower,
            overlap_mode: OverlapTrimMode::MidpointSplit,
            detector_mode: DetectorMode::Rms,
            window_frames: 256,
            hop_frames: 128,
        }
    }
}

impl StripSilenceConfig {
    pub fn validate(&self) -> Result<(), StripSilenceError> {
        if self.sample_rate_hz == 0 {
            return Err(StripSilenceError::InvalidSampleRate);
        }
        if self.window_frames == 0 || self.hop_frames == 0 || self.hop_frames > self.window_frames {
            return Err(StripSilenceError::InvalidWindowFrames);
        }
        let finite_checks = [
            ("open_threshold_db", self.open_threshold_db),
            ("close_threshold_db", self.close_threshold_db),
            ("min_active_ms", self.min_active_ms),
            ("min_silence_ms", self.min_silence_ms),
            ("pre_pad_ms", self.pre_pad_ms),
            ("post_pad_ms", self.post_pad_ms),
            ("fade_in_ms", self.fade_in_ms),
            ("fade_out_ms", self.fade_out_ms),
        ];
        for (name, value) in finite_checks {
            if !value.is_finite() {
                return Err(StripSilenceError::NonFiniteParameter { name });
            }
        }
        if self.open_threshold_db < self.close_threshold_db {
            return Err(StripSilenceError::InvalidThresholdOrder {
                open_db: self.open_threshold_db,
                close_db: self.close_threshold_db,
            });
        }
        let duration_checks = [
            ("min_active_ms", self.min_active_ms),
            ("min_silence_ms", self.min_silence_ms),
            ("pre_pad_ms", self.pre_pad_ms),
            ("post_pad_ms", self.post_pad_ms),
            ("fade_in_ms", self.fade_in_ms),
            ("fade_out_ms", self.fade_out_ms),
        ];
        for (name, value) in duration_checks {
            if value < 0.0 {
                return Err(StripSilenceError::InvalidDurationParameter { name });
            }
        }
        Ok(())
    }

    pub fn hysteresis_db(&self) -> f64 {
        self.open_threshold_db - self.close_threshold_db
    }

    pub fn min_active_frames(&self) -> u64 {
        ms_to_frames(self.min_active_ms, self.sample_rate_hz)
    }

    pub fn min_silence_frames(&self) -> u64 {
        ms_to_frames(self.min_silence_ms, self.sample_rate_hz)
    }

    pub fn pre_pad_frames(&self) -> u64 {
        ms_to_frames(self.pre_pad_ms, self.sample_rate_hz)
    }

    pub fn post_pad_frames(&self) -> u64 {
        ms_to_frames(self.post_pad_ms, self.sample_rate_hz)
    }

    pub fn fade_in_frames(&self) -> u64 {
        ms_to_frames(self.fade_in_ms, self.sample_rate_hz)
    }

    pub fn fade_out_frames(&self) -> u64 {
        ms_to_frames(self.fade_out_ms, self.sample_rate_hz)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EnvelopeFrame {
    pub start_frame: u64,
    pub end_frame: u64,
    pub level_db: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RawActiveSpan {
    pub start_frame: u64,
    pub end_frame: u64,
    pub peak_db: f64,
    pub mean_db: f64,
}

impl RawActiveSpan {
    pub fn duration_frames(&self) -> u64 {
        self.end_frame.saturating_sub(self.start_frame)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FadeEnvelope {
    pub fade_in_frames: u64,
    pub fade_out_frames: u64,
    pub curve: FadeCurveShape,
    pub crossfade_overlap_frames: u64,
}

impl FadeEnvelope {
    pub fn gain_at(&self, clip_len: u64, offset: u64) -> f64 {
        if clip_len == 0 || offset >= clip_len {
            return 0.0;
        }
        let fade_in_gain = if self.fade_in_frames == 0 || offset >= self.fade_in_frames {
            1.0
        } else {
            let t = offset as f64 / self.fade_in_frames as f64;
            evaluate_curve(t, self.curve)
        };
        let remaining = clip_len.saturating_sub(1).saturating_sub(offset);
        let fade_out_gain = if self.fade_out_frames == 0 || remaining >= self.fade_out_frames {
            1.0
        } else {
            let t = remaining as f64 / self.fade_out_frames as f64;
            evaluate_curve(t, self.curve)
        };
        fade_in_gain.min(fade_out_gain)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TrimmedClip {
    pub clip_id: u64,
    pub core_start_frame: u64,
    pub core_end_frame: u64,
    pub start_frame: u64,
    pub end_frame: u64,
    pub peak_db: f64,
    pub mean_db: f64,
    pub pre_pad_applied_frames: u64,
    pub post_pad_applied_frames: u64,
    pub trimmed_left_overlap: bool,
    pub trimmed_right_overlap: bool,
    pub fade: FadeEnvelope,
}

impl TrimmedClip {
    pub fn duration_frames(&self) -> u64 {
        self.end_frame.saturating_sub(self.start_frame)
    }

    pub fn core_duration_frames(&self) -> u64 {
        self.core_end_frame.saturating_sub(self.core_start_frame)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SplitEvent {
    pub frame: u64,
    pub kind: SplitEventKind,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StripSilenceSummary {
    pub total_source_frames: u64,
    pub kept_frames: u64,
    pub removed_frames: u64,
    pub kept_ratio: f64,
    pub clip_count: usize,
    pub merged_gap_count: usize,
    pub dropped_short_count: usize,
    pub overlap_trim_count: usize,
    pub event_counts: BTreeMap<String, usize>,
    pub trimmed_clip_ids: BTreeSet<u64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StripSilencePlan {
    pub config: StripSilenceConfig,
    pub clips: Vec<TrimmedClip>,
    pub events: Vec<SplitEvent>,
    pub summary: StripSilenceSummary,
}

impl StripSilencePlan {
    pub fn verify_invariants(&self) -> Result<(), StripSilenceError> {
        let total = self.summary.total_source_frames;
        let mut prev: Option<&TrimmedClip> = None;
        for clip in &self.clips {
            if clip.end_frame > total || clip.start_frame > clip.end_frame {
                return Err(StripSilenceError::ClipBoundsOutOfRange {
                    clip_id: clip.clip_id,
                });
            }
            if clip.duration_frames() == 0 {
                return Err(StripSilenceError::EmptyClipDuration {
                    clip_id: clip.clip_id,
                });
            }
            if let Some(p) = prev {
                if clip.start_frame < p.start_frame {
                    return Err(StripSilenceError::ClipOrderViolation {
                        previous_id: p.clip_id,
                        next_id: clip.clip_id,
                    });
                }
                if self.config.overlap_mode != OverlapTrimMode::Crossfade
                    && clip.start_frame < p.end_frame
                {
                    return Err(StripSilenceError::UnexpectedClipOverlap {
                        previous_id: p.clip_id,
                        next_id: clip.clip_id,
                    });
                }
            }
            prev = Some(clip);
        }
        Ok(())
    }
}

pub fn amplitude_to_dbfs(amplitude: f64) -> f64 {
    if !amplitude.is_finite() || amplitude <= EPSILON_AMP {
        return MIN_FLOOR_DB;
    }
    (20.0 * amplitude.log10()).max(MIN_FLOOR_DB)
}

pub fn dbfs_to_amplitude(db: f64) -> f64 {
    if !db.is_finite() || db <= MIN_FLOOR_DB {
        return 0.0;
    }
    10.0_f64.powf(db / 20.0)
}

pub fn ms_to_frames(ms: f64, sample_rate_hz: u32) -> u64 {
    if !ms.is_finite() || ms <= 0.0 || sample_rate_hz == 0 {
        return 0;
    }
    ((ms * sample_rate_hz as f64) / 1000.0).round() as u64
}

pub fn frames_to_ms(frames: u64, sample_rate_hz: u32) -> f64 {
    if sample_rate_hz == 0 {
        return 0.0;
    }
    (frames as f64 * 1000.0) / sample_rate_hz as f64
}

fn evaluate_curve(t: f64, curve: FadeCurveShape) -> f64 {
    let clamped = t.clamp(0.0, 1.0);
    match curve {
        FadeCurveShape::Linear => clamped,
        FadeCurveShape::EqualPower => (clamped * core::f64::consts::FRAC_PI_2).sin(),
        FadeCurveShape::SCurve => clamped * clamped * (3.0 - 2.0 * clamped),
    }
}

fn compute_window_level_db(samples: &[f32], mode: DetectorMode) -> f64 {
    if samples.is_empty() {
        return MIN_FLOOR_DB;
    }
    match mode {
        DetectorMode::Peak => {
            let mut max_abs = 0.0_f64;
            for &s in samples {
                let abs = (s as f64).abs();
                if abs.is_finite() && abs > max_abs {
                    max_abs = abs;
                }
            }
            amplitude_to_dbfs(max_abs)
        }
        DetectorMode::Rms => {
            let mut sum_sq = 0.0_f64;
            let mut count = 0_usize;
            for &s in samples {
                let v = s as f64;
                if v.is_finite() {
                    sum_sq += v * v;
                    count += 1;
                }
            }
            if count == 0 {
                return MIN_FLOOR_DB;
            }
            amplitude_to_dbfs((sum_sq / count as f64).sqrt())
        }
    }
}

pub fn analyze_samples_envelope(
    samples: &[f32],
    config: &StripSilenceConfig,
) -> Result<Vec<EnvelopeFrame>, StripSilenceError> {
    config.validate()?;
    if samples.is_empty() {
        return Err(StripSilenceError::EmptySourceRange);
    }
    let mut frames = Vec::new();
    let mut start = 0_usize;
    while start < samples.len() {
        let end = (start + config.window_frames).min(samples.len());
        let level_db = compute_window_level_db(&samples[start..end], config.detector_mode);
        frames.push(EnvelopeFrame {
            start_frame: start as u64,
            end_frame: end as u64,
            level_db,
        });
        if end == samples.len() {
            break;
        }
        start = start.saturating_add(config.hop_frames);
    }
    Ok(frames)
}

pub fn detect_hysteresis_spans(
    frames: &[EnvelopeFrame],
    config: &StripSilenceConfig,
) -> Result<(Vec<RawActiveSpan>, Vec<SplitEvent>), StripSilenceError> {
    config.validate()?;
    let mut state = GateState::Closed;
    let mut active_start = 0_u64;
    let mut active_peak = MIN_FLOOR_DB;
    let mut active_sum = 0.0_f64;
    let mut active_count = 0_usize;
    let mut spans = Vec::new();
    let mut events = Vec::new();

    for frame in frames {
        let level = if frame.level_db.is_finite() {
            frame.level_db
        } else {
            MIN_FLOOR_DB
        };
        match state {
            GateState::Closed => {
                if level >= config.open_threshold_db {
                    state = GateState::Open;
                    active_start = frame.start_frame;
                    active_peak = level;
                    active_sum = level;
                    active_count = 1;
                    events.push(SplitEvent {
                        frame: frame.start_frame,
                        kind: SplitEventKind::GateOpened,
                        detail: format!(
                            "电平 {level:.2} dBFS 达到开启门限 {:.2} dBFS",
                            config.open_threshold_db
                        ),
                    });
                }
            }
            GateState::Open => {
                if level < config.close_threshold_db {
                    let end = frame.start_frame.max(active_start);
                    if end > active_start && active_count > 0 {
                        spans.push(RawActiveSpan {
                            start_frame: active_start,
                            end_frame: end,
                            peak_db: active_peak,
                            mean_db: active_sum / active_count as f64,
                        });
                    }
                    events.push(SplitEvent {
                        frame: frame.start_frame,
                        kind: SplitEventKind::GateClosed,
                        detail: format!(
                            "电平 {level:.2} dBFS 低于关闭门限 {:.2} dBFS",
                            config.close_threshold_db
                        ),
                    });
                    state = GateState::Closed;
                    active_peak = MIN_FLOOR_DB;
                    active_sum = 0.0;
                    active_count = 0;
                } else {
                    if level > active_peak {
                        active_peak = level;
                    }
                    active_sum += level;
                    active_count += 1;
                }
            }
        }
    }

    if state == GateState::Open
        && let Some(last) = frames.last()
        && last.end_frame > active_start
        && active_count > 0
    {
        spans.push(RawActiveSpan {
            start_frame: active_start,
            end_frame: last.end_frame,
            peak_db: active_peak,
            mean_db: active_sum / active_count as f64,
        });
    }

    Ok((spans, events))
}

pub fn merge_and_filter_spans(
    spans: &[RawActiveSpan],
    config: &StripSilenceConfig,
) -> (Vec<RawActiveSpan>, Vec<SplitEvent>, usize, usize) {
    let min_silence = config.min_silence_frames();
    let min_active = config.min_active_frames();
    let mut events = Vec::new();
    let mut merged: Vec<RawActiveSpan> = Vec::new();
    let mut merged_gap_count = 0_usize;

    for &span in spans {
        if span.duration_frames() == 0 {
            continue;
        }
        if let Some(last) = merged.last_mut() {
            let gap = span.start_frame.saturating_sub(last.end_frame);
            if gap < min_silence {
                let prev_dur = last.duration_frames();
                let next_dur = span.duration_frames();
                let total_dur = prev_dur.saturating_add(next_dur);
                if total_dur > 0 {
                    last.mean_db = (last.mean_db * prev_dur as f64
                        + span.mean_db * next_dur as f64)
                        / total_dur as f64;
                }
                last.end_frame = span.end_frame.max(last.end_frame);
                if span.peak_db > last.peak_db {
                    last.peak_db = span.peak_db;
                }
                merged_gap_count += 1;
                events.push(SplitEvent {
                    frame: span.start_frame,
                    kind: SplitEventKind::SilenceMerged,
                    detail: format!("静音间隔 {gap} 帧小于最短静音阈值 {min_silence} 帧，已合并"),
                });
                continue;
            }
        }
        merged.push(span);
    }

    let mut filtered = Vec::new();
    let mut dropped_short_count = 0_usize;
    for span in merged {
        let dur = span.duration_frames();
        if dur < min_active {
            dropped_short_count += 1;
            events.push(SplitEvent {
                frame: span.start_frame,
                kind: SplitEventKind::ShortActiveDropped,
                detail: format!("有效片段 {dur} 帧小于最短有效时长 {min_active} 帧，已丢弃"),
            });
        } else {
            filtered.push(span);
        }
    }

    (filtered, events, merged_gap_count, dropped_short_count)
}

fn clamp_fade_lengths(duration: u64, requested_in: u64, requested_out: u64) -> (u64, u64) {
    let total_req = requested_in.saturating_add(requested_out);
    if total_req <= duration {
        return (requested_in, requested_out);
    }
    if duration == 0 || total_req == 0 {
        return (0, 0);
    }
    let scale = duration as f64 / total_req as f64;
    let clamped_in = ((requested_in as f64) * scale).floor() as u64;
    let clamped_out = duration.saturating_sub(clamped_in).min(requested_out);
    (clamped_in, clamped_out)
}

pub fn apply_padding_and_overlap_trim(
    spans: &[RawActiveSpan],
    total_source_frames: u64,
    config: &StripSilenceConfig,
) -> (Vec<TrimmedClip>, Vec<SplitEvent>, usize) {
    let pre_pad = config.pre_pad_frames();
    let post_pad = config.post_pad_frames();
    let req_fade_in = config.fade_in_frames();
    let req_fade_out = config.fade_out_frames();
    let mut events = Vec::new();
    let mut clips = Vec::new();

    for (idx, span) in spans.iter().enumerate() {
        let start = span.start_frame.saturating_sub(pre_pad);
        let end = span
            .end_frame
            .saturating_add(post_pad)
            .min(total_source_frames);
        if end <= start {
            continue;
        }
        clips.push(TrimmedClip {
            clip_id: (idx + 1) as u64,
            core_start_frame: span.start_frame,
            core_end_frame: span.end_frame.min(total_source_frames),
            start_frame: start,
            end_frame: end,
            peak_db: span.peak_db,
            mean_db: span.mean_db,
            pre_pad_applied_frames: span.start_frame.saturating_sub(start),
            post_pad_applied_frames: end.saturating_sub(span.end_frame.min(total_source_frames)),
            trimmed_left_overlap: false,
            trimmed_right_overlap: false,
            fade: FadeEnvelope {
                fade_in_frames: req_fade_in,
                fade_out_frames: req_fade_out,
                curve: config.fade_curve,
                crossfade_overlap_frames: 0,
            },
        });
    }

    let mut overlap_trim_count = 0_usize;
    for i in 1..clips.len() {
        let prev_end = clips[i - 1].end_frame;
        let next_start = clips[i].start_frame;
        if prev_end <= next_start {
            continue;
        }
        let overlap = prev_end.saturating_sub(next_start);
        match config.overlap_mode {
            OverlapTrimMode::MidpointSplit => {
                let mid = clips[i - 1]
                    .core_end_frame
                    .saturating_add(clips[i].core_start_frame)
                    / 2;
                let cut = mid
                    .max(clips[i - 1].core_end_frame)
                    .min(clips[i].core_start_frame);
                clips[i - 1].end_frame = cut;
                clips[i].start_frame = cut;
                clips[i - 1].trimmed_right_overlap = true;
                clips[i].trimmed_left_overlap = true;
                overlap_trim_count += 1;
                events.push(SplitEvent {
                    frame: cut,
                    kind: SplitEventKind::OverlapTrimmed,
                    detail: format!("相邻预留区间重叠 {overlap} 帧，已按中点切分至帧 {cut}"),
                });
            }
            OverlapTrimMode::KeepPreviousEnd => {
                let cut = prev_end.min(clips[i].core_start_frame);
                clips[i - 1].end_frame = cut;
                clips[i].start_frame = cut;
                clips[i].trimmed_left_overlap = true;
                if cut < prev_end {
                    clips[i - 1].trimmed_right_overlap = true;
                }
                overlap_trim_count += 1;
                events.push(SplitEvent {
                    frame: cut,
                    kind: SplitEventKind::OverlapTrimmed,
                    detail: format!("相邻预留区间重叠 {overlap} 帧，已优先保留前一片段尾缓冲"),
                });
            }
            OverlapTrimMode::KeepNextStart => {
                let cut = next_start.max(clips[i - 1].core_end_frame);
                clips[i - 1].end_frame = cut;
                clips[i].start_frame = cut;
                clips[i - 1].trimmed_right_overlap = true;
                if cut > next_start {
                    clips[i].trimmed_left_overlap = true;
                }
                overlap_trim_count += 1;
                events.push(SplitEvent {
                    frame: cut,
                    kind: SplitEventKind::OverlapTrimmed,
                    detail: format!("相邻预留区间重叠 {overlap} 帧，已优先保留后一片段头缓冲"),
                });
            }
            OverlapTrimMode::Crossfade => {
                clips[i - 1].fade.crossfade_overlap_frames = overlap;
                clips[i].fade.crossfade_overlap_frames = overlap;
                overlap_trim_count += 1;
                events.push(SplitEvent {
                    frame: next_start,
                    kind: SplitEventKind::OverlapTrimmed,
                    detail: format!("相邻预留区间重叠 {overlap} 帧，已标记交叉淡化包络"),
                });
            }
        }
    }

    for clip in &mut clips {
        clip.pre_pad_applied_frames = clip.core_start_frame.saturating_sub(clip.start_frame);
        clip.post_pad_applied_frames = clip.end_frame.saturating_sub(clip.core_end_frame);
        let dur = clip.duration_frames();
        let (fade_in, fade_out) = clamp_fade_lengths(dur, req_fade_in, req_fade_out);
        clip.fade.fade_in_frames = fade_in;
        clip.fade.fade_out_frames = fade_out;
        if clip.fade.crossfade_overlap_frames > dur {
            clip.fade.crossfade_overlap_frames = dur;
        }
    }

    (clips, events, overlap_trim_count)
}

fn compute_kept_frames(clips: &[TrimmedClip]) -> u64 {
    if clips.is_empty() {
        return 0;
    }
    let mut kept = 0_u64;
    let mut cursor = 0_u64;
    for clip in clips {
        let start = clip.start_frame.max(cursor);
        if clip.end_frame > start {
            kept = kept.saturating_add(clip.end_frame - start);
            cursor = clip.end_frame;
        }
    }
    kept
}

fn build_summary(
    total_source_frames: u64,
    clips: &[TrimmedClip],
    events: &[SplitEvent],
    merged_gap_count: usize,
    dropped_short_count: usize,
    overlap_trim_count: usize,
) -> StripSilenceSummary {
    let kept_frames = compute_kept_frames(clips).min(total_source_frames);
    let removed_frames = total_source_frames.saturating_sub(kept_frames);
    let kept_ratio = if total_source_frames == 0 {
        0.0
    } else {
        kept_frames as f64 / total_source_frames as f64
    };
    let mut event_counts = BTreeMap::new();
    for event in events {
        *event_counts
            .entry(event.kind.label().to_string())
            .or_insert(0) += 1;
    }
    let mut trimmed_clip_ids = BTreeSet::new();
    for clip in clips {
        if clip.trimmed_left_overlap || clip.trimmed_right_overlap {
            trimmed_clip_ids.insert(clip.clip_id);
        }
    }
    StripSilenceSummary {
        total_source_frames,
        kept_frames,
        removed_frames,
        kept_ratio,
        clip_count: clips.len(),
        merged_gap_count,
        dropped_short_count,
        overlap_trim_count,
        event_counts,
        trimmed_clip_ids,
    }
}

pub fn plan_strip_silence_from_envelope(
    frames: &[EnvelopeFrame],
    total_source_frames: u64,
    config: &StripSilenceConfig,
) -> Result<StripSilencePlan, StripSilenceError> {
    config.validate()?;
    if total_source_frames == 0 {
        return Err(StripSilenceError::EmptySourceRange);
    }
    let (raw_spans, mut events) = detect_hysteresis_spans(frames, config)?;
    let (filtered_spans, mut merge_events, merged_gap_count, dropped_short_count) =
        merge_and_filter_spans(&raw_spans, config);
    events.append(&mut merge_events);
    let (clips, mut pad_events, overlap_trim_count) =
        apply_padding_and_overlap_trim(&filtered_spans, total_source_frames, config);
    events.append(&mut pad_events);
    let summary = build_summary(
        total_source_frames,
        &clips,
        &events,
        merged_gap_count,
        dropped_short_count,
        overlap_trim_count,
    );
    let plan = StripSilencePlan {
        config: config.clone(),
        clips,
        events,
        summary,
    };
    plan.verify_invariants()?;
    Ok(plan)
}

pub fn plan_strip_silence_from_samples(
    samples: &[f32],
    config: &StripSilenceConfig,
) -> Result<StripSilencePlan, StripSilenceError> {
    let frames = analyze_samples_envelope(samples, config)?;
    plan_strip_silence_from_envelope(&frames, samples.len() as u64, config)
}

#[cfg(test)]
mod tests;
