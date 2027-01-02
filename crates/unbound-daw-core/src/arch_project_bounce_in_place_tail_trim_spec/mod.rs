use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const MIN_THRESHOLD_DB: f64 = -144.0;
const MAX_THRESHOLD_DB: f64 = 0.0;
const MAX_CHANNELS: u16 = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SourceDisableMode {
    KeepActive,
    MuteOnly,
    DisableAndBypass,
    HideAndDisable,
}

impl SourceDisableMode {
    pub fn disables_track(self) -> bool {
        matches!(self, Self::DisableAndBypass | Self::HideAndDisable)
    }

    pub fn bypasses_plugins(self) -> bool {
        matches!(self, Self::DisableAndBypass | Self::HideAndDisable)
    }

    pub fn mutes_track(self) -> bool {
        matches!(
            self,
            Self::MuteOnly | Self::DisableAndBypass | Self::HideAndDisable
        )
    }

    pub fn hides_track(self) -> bool {
        matches!(self, Self::HideAndDisable)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TailTrimPolicy {
    pub enabled: bool,
    pub threshold_db: f64,
    pub min_silence_frames: u64,
    pub safety_padding_frames: u64,
    pub max_tail_frames: u64,
    pub fade_out_frames: u64,
}

impl TailTrimPolicy {
    pub fn default_music() -> Self {
        Self {
            enabled: true,
            threshold_db: -60.0,
            min_silence_frames: 480,
            safety_padding_frames: 240,
            max_tail_frames: 480_000,
            fade_out_frames: 120,
        }
    }

    pub fn disabled() -> Self {
        Self {
            enabled: false,
            threshold_db: -60.0,
            min_silence_frames: 0,
            safety_padding_frames: 0,
            max_tail_frames: 480_000,
            fade_out_frames: 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BounceRequest {
    pub request_id: String,
    pub source_track_id: String,
    pub source_track_name: String,
    pub target_track_id: String,
    pub target_clip_id: String,
    pub sample_rate_hz: u32,
    pub channels: u16,
    pub region_start_frame: u64,
    pub region_end_frame: u64,
    pub include_tail: bool,
    pub policy: TailTrimPolicy,
    pub disable_mode: SourceDisableMode,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WindowEnergy {
    pub start_frame: u64,
    pub end_frame: u64,
    pub peak_linear: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TailTrimOutcome {
    TrimDisabled,
    TailExcluded,
    TrimmedToSilence,
    CappedByMaxTail,
    KeptFullTail,
    FallbackToRegionEnd,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceTrackState {
    pub track_id: String,
    pub muted: bool,
    pub disabled: bool,
    pub plugins_bypassed: bool,
    pub hidden: bool,
    pub retained_as_backup: bool,
}

impl SourceTrackState {
    pub fn active(track_id: impl Into<String>) -> Self {
        Self {
            track_id: track_id.into(),
            muted: false,
            disabled: false,
            plugins_bypassed: false,
            hidden: false,
            retained_as_backup: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BounceTrimReport {
    pub request_id: String,
    pub source_track_id: String,
    pub target_track_id: String,
    pub target_clip_id: String,
    pub region_start_frame: u64,
    pub region_end_frame: u64,
    pub trimmed_end_frame: u64,
    pub tail_frames_kept: u64,
    pub tail_frames_trimmed: u64,
    pub fade_out_applied_frames: u64,
    pub threshold_linear: f64,
    pub outcome: TailTrimOutcome,
    pub source_state: SourceTrackState,
}

impl BounceTrimReport {
    pub fn total_duration_frames(&self) -> u64 {
        self.trimmed_end_frame
            .saturating_sub(self.region_start_frame)
    }

    pub fn tail_duration_ms(&self, sample_rate_hz: u32) -> f64 {
        if sample_rate_hz == 0 {
            return 0.0;
        }
        (self.tail_frames_kept as f64) * 1000.0 / (sample_rate_hz as f64)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum BounceTrimError {
    EmptyIdentifier {
        field: &'static str,
    },
    SameSourceAndTargetTrack {
        track_id: String,
    },
    SourceStateMismatch {
        expected: String,
        actual: String,
    },
    InvalidSampleRate {
        value: u32,
    },
    InvalidChannelCount {
        value: u16,
    },
    InvalidRegionRange {
        start: u64,
        end: u64,
    },
    InvalidThresholdDb {
        value: f64,
    },
    InvalidMaxTailFrames {
        value: u64,
    },
    InvalidFadeOutFrames {
        fade_out: u64,
        max_allowed: u64,
    },
    InvalidWindowBounds {
        index: usize,
        start: u64,
        end: u64,
    },
    InvalidWindowPeak {
        index: usize,
        peak: f64,
    },
    NonContiguousWindow {
        index: usize,
        expected_start: u64,
        actual_start: u64,
    },
    WindowOutOfRange {
        index: usize,
        window_end: u64,
        max_end: u64,
    },
    DuplicateRequestId {
        request_id: String,
    },
    SourceTrackNotFound {
        source_track_id: String,
    },
}

impl fmt::Display for BounceTrimError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyIdentifier { field } => {
                write!(f, "标识字段不能为空：{field}")
            }
            Self::SameSourceAndTargetTrack { track_id } => {
                write!(f, "源轨与目标轨标识不能相同：{track_id}")
            }
            Self::SourceStateMismatch { expected, actual } => {
                write!(f, "源轨状态标识不匹配：期望 {expected}，实际 {actual}")
            }
            Self::InvalidSampleRate { value } => {
                write!(f, "采样率必须大于 0，当前值：{value}")
            }
            Self::InvalidChannelCount { value } => {
                write!(f, "声道数必须在 1 到 {MAX_CHANNELS} 之间，当前值：{value}")
            }
            Self::InvalidRegionRange { start, end } => {
                write!(f, "选区范围无效：起点 {start} 必须小于终点 {end}")
            }
            Self::InvalidThresholdDb { value } => {
                write!(
                    f,
                    "静音门限分贝值必须在 {MIN_THRESHOLD_DB} 到 {MAX_THRESHOLD_DB} 的有限范围内，当前值：{value}"
                )
            }
            Self::InvalidMaxTailFrames { value } => {
                write!(f, "最大尾音帧数必须大于 0，当前值：{value}")
            }
            Self::InvalidFadeOutFrames {
                fade_out,
                max_allowed,
            } => {
                write!(f, "淡出帧数 {fade_out} 超出允许上限 {max_allowed}")
            }
            Self::InvalidWindowBounds { index, start, end } => {
                write!(
                    f,
                    "第 {index} 个分析窗口边界无效：起点 {start} 必须小于终点 {end}"
                )
            }
            Self::InvalidWindowPeak { index, peak } => {
                write!(f, "第 {index} 个分析窗口峰值无效（须为有限非负数）：{peak}")
            }
            Self::NonContiguousWindow {
                index,
                expected_start,
                actual_start,
            } => {
                write!(
                    f,
                    "第 {index} 个分析窗口不连续：期望起点 {expected_start}，实际起点 {actual_start}"
                )
            }
            Self::WindowOutOfRange {
                index,
                window_end,
                max_end,
            } => {
                write!(
                    f,
                    "第 {index} 个分析窗口终点 {window_end} 超出最大允许终点 {max_end}"
                )
            }
            Self::DuplicateRequestId { request_id } => {
                write!(f, "原位并轨请求标识已存在：{request_id}")
            }
            Self::SourceTrackNotFound { source_track_id } => {
                write!(f, "未找到可恢复的源轨快照：{source_track_id}")
            }
        }
    }
}

impl std::error::Error for BounceTrimError {}

pub fn db_to_linear(db: f64) -> Result<f64, BounceTrimError> {
    if !db.is_finite() || db < MIN_THRESHOLD_DB || db > MAX_THRESHOLD_DB {
        return Err(BounceTrimError::InvalidThresholdDb { value: db });
    }
    Ok(10_f64.powf(db / 20.0))
}

pub fn validate_policy(policy: &TailTrimPolicy) -> Result<f64, BounceTrimError> {
    let threshold_linear = db_to_linear(policy.threshold_db)?;
    if policy.max_tail_frames == 0 {
        return Err(BounceTrimError::InvalidMaxTailFrames {
            value: policy.max_tail_frames,
        });
    }
    if policy.fade_out_frames > policy.max_tail_frames {
        return Err(BounceTrimError::InvalidFadeOutFrames {
            fade_out: policy.fade_out_frames,
            max_allowed: policy.max_tail_frames,
        });
    }
    Ok(threshold_linear)
}

pub fn validate_request(request: &BounceRequest) -> Result<f64, BounceTrimError> {
    require_non_empty(&request.request_id, "request_id")?;
    require_non_empty(&request.source_track_id, "source_track_id")?;
    require_non_empty(&request.source_track_name, "source_track_name")?;
    require_non_empty(&request.target_track_id, "target_track_id")?;
    require_non_empty(&request.target_clip_id, "target_clip_id")?;
    if request.source_track_id == request.target_track_id {
        return Err(BounceTrimError::SameSourceAndTargetTrack {
            track_id: request.source_track_id.clone(),
        });
    }
    if request.sample_rate_hz == 0 {
        return Err(BounceTrimError::InvalidSampleRate {
            value: request.sample_rate_hz,
        });
    }
    if request.channels == 0 || request.channels > MAX_CHANNELS {
        return Err(BounceTrimError::InvalidChannelCount {
            value: request.channels,
        });
    }
    if request.region_start_frame >= request.region_end_frame {
        return Err(BounceTrimError::InvalidRegionRange {
            start: request.region_start_frame,
            end: request.region_end_frame,
        });
    }
    validate_policy(&request.policy)
}

fn require_non_empty(value: &str, field: &'static str) -> Result<(), BounceTrimError> {
    if value.trim().is_empty() {
        return Err(BounceTrimError::EmptyIdentifier { field });
    }
    Ok(())
}

pub fn apply_source_disable_mode(
    current: &SourceTrackState,
    mode: SourceDisableMode,
) -> SourceTrackState {
    match mode {
        SourceDisableMode::KeepActive => current.clone(),
        SourceDisableMode::MuteOnly => SourceTrackState {
            track_id: current.track_id.clone(),
            muted: true,
            disabled: current.disabled,
            plugins_bypassed: current.plugins_bypassed,
            hidden: current.hidden,
            retained_as_backup: true,
        },
        SourceDisableMode::DisableAndBypass => SourceTrackState {
            track_id: current.track_id.clone(),
            muted: true,
            disabled: true,
            plugins_bypassed: true,
            hidden: current.hidden,
            retained_as_backup: true,
        },
        SourceDisableMode::HideAndDisable => SourceTrackState {
            track_id: current.track_id.clone(),
            muted: true,
            disabled: true,
            plugins_bypassed: true,
            hidden: true,
            retained_as_backup: true,
        },
    }
}

fn validate_tail_windows(
    region_end_frame: u64,
    tail_windows: &[WindowEnergy],
) -> Result<(), BounceTrimError> {
    let mut expected_start = region_end_frame;
    for (index, window) in tail_windows.iter().enumerate() {
        if window.start_frame >= window.end_frame {
            return Err(BounceTrimError::InvalidWindowBounds {
                index,
                start: window.start_frame,
                end: window.end_frame,
            });
        }
        if !window.peak_linear.is_finite() || window.peak_linear < 0.0 {
            return Err(BounceTrimError::InvalidWindowPeak {
                index,
                peak: window.peak_linear,
            });
        }
        if window.start_frame != expected_start {
            return Err(BounceTrimError::NonContiguousWindow {
                index,
                expected_start,
                actual_start: window.start_frame,
            });
        }
        expected_start = window.end_frame;
    }
    Ok(())
}

pub fn evaluate_bounce_tail_trim(
    request: &BounceRequest,
    tail_windows: &[WindowEnergy],
    current_source: &SourceTrackState,
) -> Result<BounceTrimReport, BounceTrimError> {
    let threshold_linear = validate_request(request)?;
    if current_source.track_id != request.source_track_id {
        return Err(BounceTrimError::SourceStateMismatch {
            expected: request.source_track_id.clone(),
            actual: current_source.track_id.clone(),
        });
    }
    validate_tail_windows(request.region_end_frame, tail_windows)?;

    let source_state = apply_source_disable_mode(current_source, request.disable_mode);
    let max_end_frame = request
        .region_end_frame
        .saturating_add(request.policy.max_tail_frames);

    let raw_tail_end = tail_windows
        .last()
        .map_or(request.region_end_frame, |w| w.end_frame);

    if !request.include_tail {
        return Ok(BounceTrimReport {
            request_id: request.request_id.clone(),
            source_track_id: request.source_track_id.clone(),
            target_track_id: request.target_track_id.clone(),
            target_clip_id: request.target_clip_id.clone(),
            region_start_frame: request.region_start_frame,
            region_end_frame: request.region_end_frame,
            trimmed_end_frame: request.region_end_frame,
            tail_frames_kept: 0,
            tail_frames_trimmed: raw_tail_end.saturating_sub(request.region_end_frame),
            fade_out_applied_frames: 0,
            threshold_linear,
            outcome: TailTrimOutcome::TailExcluded,
            source_state,
        });
    }

    if !request.policy.enabled {
        let capped_end = raw_tail_end.min(max_end_frame);
        let tail_kept = capped_end.saturating_sub(request.region_end_frame);
        let tail_trimmed = raw_tail_end.saturating_sub(capped_end);
        let outcome = if raw_tail_end > max_end_frame {
            TailTrimOutcome::CappedByMaxTail
        } else {
            TailTrimOutcome::TrimDisabled
        };
        return Ok(BounceTrimReport {
            request_id: request.request_id.clone(),
            source_track_id: request.source_track_id.clone(),
            target_track_id: request.target_track_id.clone(),
            target_clip_id: request.target_clip_id.clone(),
            region_start_frame: request.region_start_frame,
            region_end_frame: request.region_end_frame,
            trimmed_end_frame: capped_end,
            tail_frames_kept: tail_kept,
            tail_frames_trimmed: tail_trimmed,
            fade_out_applied_frames: 0,
            threshold_linear,
            outcome,
            source_state,
        });
    }

    if tail_windows.is_empty() {
        return Ok(BounceTrimReport {
            request_id: request.request_id.clone(),
            source_track_id: request.source_track_id.clone(),
            target_track_id: request.target_track_id.clone(),
            target_clip_id: request.target_clip_id.clone(),
            region_start_frame: request.region_start_frame,
            region_end_frame: request.region_end_frame,
            trimmed_end_frame: request.region_end_frame,
            tail_frames_kept: 0,
            tail_frames_trimmed: 0,
            fade_out_applied_frames: 0,
            threshold_linear,
            outcome: TailTrimOutcome::FallbackToRegionEnd,
            source_state,
        });
    }

    let mut last_audible_end: Option<u64> = None;
    let mut consecutive_silence_frames: u64 = 0;
    let mut silence_trim_candidate: Option<u64> = None;

    for (index, window) in tail_windows.iter().enumerate() {
        if window.end_frame > max_end_frame {
            return Err(BounceTrimError::WindowOutOfRange {
                index,
                window_end: window.end_frame,
                max_end: max_end_frame,
            });
        }
        let window_len = window.end_frame.saturating_sub(window.start_frame);
        if window.peak_linear >= threshold_linear {
            last_audible_end = Some(window.end_frame);
            consecutive_silence_frames = 0;
        } else {
            consecutive_silence_frames = consecutive_silence_frames.saturating_add(window_len);
            if consecutive_silence_frames >= request.policy.min_silence_frames
                && let Some(audible_end) = last_audible_end
            {
                let padded = audible_end
                    .saturating_add(request.policy.safety_padding_frames)
                    .min(raw_tail_end)
                    .min(max_end_frame);
                silence_trim_candidate = Some(padded);
                break;
            }
        }
    }

    let (trimmed_end_frame, outcome) = match silence_trim_candidate {
        Some(cut_frame) => (cut_frame, TailTrimOutcome::TrimmedToSilence),
        None => match last_audible_end {
            None => (
                request.region_end_frame,
                TailTrimOutcome::FallbackToRegionEnd,
            ),
            Some(audible_end) => {
                if consecutive_silence_frames >= request.policy.min_silence_frames {
                    let padded = audible_end
                        .saturating_add(request.policy.safety_padding_frames)
                        .min(raw_tail_end)
                        .min(max_end_frame);
                    (padded, TailTrimOutcome::TrimmedToSilence)
                } else {
                    (raw_tail_end, TailTrimOutcome::KeptFullTail)
                }
            }
        },
    };

    let tail_frames_kept = trimmed_end_frame.saturating_sub(request.region_end_frame);
    let tail_frames_trimmed = raw_tail_end.saturating_sub(trimmed_end_frame);
    let fade_out_applied_frames = if tail_frames_kept > 0 {
        request.policy.fade_out_frames.min(tail_frames_kept)
    } else {
        0
    };

    Ok(BounceTrimReport {
        request_id: request.request_id.clone(),
        source_track_id: request.source_track_id.clone(),
        target_track_id: request.target_track_id.clone(),
        target_clip_id: request.target_clip_id.clone(),
        region_start_frame: request.region_start_frame,
        region_end_frame: request.region_end_frame,
        trimmed_end_frame,
        tail_frames_kept,
        tail_frames_trimmed,
        fade_out_applied_frames,
        threshold_linear,
        outcome,
        source_state,
    })
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct BounceLedger {
    reports: BTreeMap<String, BounceTrimReport>,
    disabled_sources: BTreeSet<String>,
    source_snapshots: BTreeMap<String, SourceTrackState>,
}

impl BounceLedger {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn record_bounce(
        &mut self,
        request: &BounceRequest,
        tail_windows: &[WindowEnergy],
        current_source: &SourceTrackState,
    ) -> Result<BounceTrimReport, BounceTrimError> {
        if self.reports.contains_key(&request.request_id) {
            return Err(BounceTrimError::DuplicateRequestId {
                request_id: request.request_id.clone(),
            });
        }
        let report = evaluate_bounce_tail_trim(request, tail_windows, current_source)?;
        self.source_snapshots
            .entry(request.source_track_id.clone())
            .or_insert_with(|| current_source.clone());
        if report.source_state.disabled {
            self.disabled_sources
                .insert(request.source_track_id.clone());
        } else {
            self.disabled_sources.remove(&request.source_track_id);
        }
        self.reports
            .insert(request.request_id.clone(), report.clone());
        Ok(report)
    }

    pub fn get_report(&self, request_id: &str) -> Option<&BounceTrimReport> {
        self.reports.get(request_id)
    }

    pub fn report_count(&self) -> usize {
        self.reports.len()
    }

    pub fn is_source_disabled(&self, source_track_id: &str) -> bool {
        self.disabled_sources.contains(source_track_id)
    }

    pub fn disabled_sources(&self) -> &BTreeSet<String> {
        &self.disabled_sources
    }

    pub fn restore_source_track(
        &mut self,
        source_track_id: &str,
    ) -> Result<SourceTrackState, BounceTrimError> {
        let snapshot = self
            .source_snapshots
            .remove(source_track_id)
            .ok_or_else(|| BounceTrimError::SourceTrackNotFound {
                source_track_id: source_track_id.to_owned(),
            })?;
        self.disabled_sources.remove(source_track_id);
        Ok(snapshot)
    }
}

#[cfg(test)]
mod tests;
