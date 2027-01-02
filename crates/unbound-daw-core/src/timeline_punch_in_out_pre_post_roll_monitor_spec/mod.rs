use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MonitorMode {
    Off,
    InputOnly,
    TapeAuto,
    AlwaysInput,
    CueMixBlend,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PunchPhase {
    Idle,
    PreRoll,
    PunchIn,
    PostRoll,
    Completed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RollSwitchTrigger {
    TransportStart,
    CrossPunchIn,
    CrossPunchOut,
    TransportEnd,
    ManualStop,
    LoopWrap,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CrossfadeCurve {
    Linear,
    EqualPower,
    SCurve,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MonitorSource {
    Playback,
    LiveInput,
    Blended { input_ratio_bps: u16 },
    Muted,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PunchSpecError {
    InvalidSampleRate,
    InvalidPunchWindow {
        punch_in_frame: u64,
        punch_out_frame: u64,
    },
    PunchWindowTooShort {
        actual_frames: u64,
        min_frames: u64,
    },
    ExcessivePreRoll {
        actual_frames: u64,
        max_frames: u64,
    },
    ExcessivePostRoll {
        actual_frames: u64,
        max_frames: u64,
    },
    CrossfadeExceedsWindow {
        fade_in_frames: u64,
        fade_out_frames: u64,
        window_frames: u64,
    },
    CrossfadeExceedsPreRoll {
        fade_in_frames: u64,
        pre_roll_frames: u64,
    },
    CrossfadeExceedsPostRoll {
        fade_out_frames: u64,
        post_roll_frames: u64,
    },
    UnderflowStartFrame {
        punch_in_frame: u64,
        pre_roll_frames: u64,
    },
    InvalidBlendRatio {
        bps: u16,
    },
    EmptyTrackSet,
    TrackNotArmed {
        track_id: u64,
    },
    DuplicateTrack {
        track_id: u64,
    },
    InvalidLatencyCompensation {
        frames: u64,
        max_frames: u64,
    },
    LatencyUnderflow {
        punch_in_frame: u64,
        latency_frames: u64,
    },
    LoopBoundaryConflict {
        loop_start_frame: u64,
        loop_end_frame: u64,
        transport_start_frame: u64,
        transport_end_frame: u64,
    },
    InvalidTransition {
        from: PunchPhase,
        to: PunchPhase,
    },
    TimelineOverflow,
}

impl fmt::Display for PunchSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate => write!(f, "采样率必须大于零"),
            Self::InvalidPunchWindow {
                punch_in_frame,
                punch_out_frame,
            } => write!(
                f,
                "穿插录音出点帧 {punch_out_frame} 必须大于入点帧 {punch_in_frame}"
            ),
            Self::PunchWindowTooShort {
                actual_frames,
                min_frames,
            } => write!(
                f,
                "穿插录音窗口过短：当前 {actual_frames} 帧，最小要求 {min_frames} 帧"
            ),
            Self::ExcessivePreRoll {
                actual_frames,
                max_frames,
            } => write!(
                f,
                "前置预卷超出上限：当前 {actual_frames} 帧，上限 {max_frames} 帧"
            ),
            Self::ExcessivePostRoll {
                actual_frames,
                max_frames,
            } => write!(
                f,
                "后置预卷超出上限：当前 {actual_frames} 帧，上限 {max_frames} 帧"
            ),
            Self::CrossfadeExceedsWindow {
                fade_in_frames,
                fade_out_frames,
                window_frames,
            } => write!(
                f,
                "淡入 {fade_in_frames} 帧与淡出 {fade_out_frames} 帧之和超出录音窗口 {window_frames} 帧"
            ),
            Self::CrossfadeExceedsPreRoll {
                fade_in_frames,
                pre_roll_frames,
            } => write!(
                f,
                "淡入时长 {fade_in_frames} 帧超出前置预卷 {pre_roll_frames} 帧"
            ),
            Self::CrossfadeExceedsPostRoll {
                fade_out_frames,
                post_roll_frames,
            } => write!(
                f,
                "淡出时长 {fade_out_frames} 帧超出后置预卷 {post_roll_frames} 帧"
            ),
            Self::UnderflowStartFrame {
                punch_in_frame,
                pre_roll_frames,
            } => write!(
                f,
                "前置预卷 {pre_roll_frames} 帧大于入点帧 {punch_in_frame}，导致走带起点下溢"
            ),
            Self::InvalidBlendRatio { bps } => {
                write!(f, "混合监听比例 {bps} 基点无效，必须在 0 到 10000 之间")
            }
            Self::EmptyTrackSet => write!(f, "轨道配置集合不能为空"),
            Self::TrackNotArmed { track_id } => {
                write!(f, "轨道 {track_id} 未启用录音预备，无法进入穿插录音")
            }
            Self::DuplicateTrack { track_id } => write!(f, "存在重复轨道编号 {track_id}"),
            Self::InvalidLatencyCompensation { frames, max_frames } => {
                write!(f, "延迟补偿 {frames} 帧超出上限 {max_frames} 帧")
            }
            Self::LatencyUnderflow {
                punch_in_frame,
                latency_frames,
            } => write!(
                f,
                "延迟补偿 {latency_frames} 帧大于入点帧 {punch_in_frame}，导致补偿位置下溢"
            ),
            Self::LoopBoundaryConflict {
                loop_start_frame,
                loop_end_frame,
                transport_start_frame,
                transport_end_frame,
            } => write!(
                f,
                "循环区间 [{loop_start_frame}, {loop_end_frame}] 未完整覆盖走带区间 [{transport_start_frame}, {transport_end_frame}]"
            ),
            Self::InvalidTransition { from, to } => {
                write!(f, "非法的穿插录音阶段切换：{from:?} -> {to:?}")
            }
            Self::TimelineOverflow => write!(f, "时间轴帧位置计算发生溢出"),
        }
    }
}

impl std::error::Error for PunchSpecError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AutoPunchConfig {
    pub sample_rate_hz: u32,
    pub punch_in_frame: u64,
    pub punch_out_frame: u64,
    pub pre_roll_frames: u64,
    pub post_roll_frames: u64,
    pub fade_in_frames: u64,
    pub fade_out_frames: u64,
    pub fade_curve: CrossfadeCurve,
    pub loop_enabled: bool,
    pub loop_start_frame: Option<u64>,
    pub loop_end_frame: Option<u64>,
    pub latency_compensation_frames: u64,
    pub max_pre_roll_frames: u64,
    pub max_post_roll_frames: u64,
    pub min_punch_frames: u64,
    pub max_latency_frames: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackPunchProfile {
    pub track_id: u64,
    pub armed: bool,
    pub monitor_mode: MonitorMode,
    pub cue_input_ratio_bps: u16,
    pub safe_mode: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ComputedPunchWindow {
    pub transport_start_frame: u64,
    pub punch_in_frame: u64,
    pub punch_out_frame: u64,
    pub transport_end_frame: u64,
    pub compensated_in_frame: u64,
    pub compensated_out_frame: u64,
    pub pre_roll_frames: u64,
    pub post_roll_frames: u64,
    pub punch_duration_frames: u64,
    pub total_duration_frames: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MonitorSwitchEvent {
    pub at_frame: u64,
    pub track_id: u64,
    pub phase: PunchPhase,
    pub trigger: RollSwitchTrigger,
    pub source: MonitorSource,
    pub recording_active: bool,
    pub crossfade_gain_bps: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackMonitorState {
    pub track_id: u64,
    pub phase: PunchPhase,
    pub source: MonitorSource,
    pub recording_active: bool,
    pub input_gain_bps: u16,
    pub playback_gain_bps: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PunchPlanReport {
    pub window: ComputedPunchWindow,
    pub armed_tracks: BTreeSet<u64>,
    pub safe_blocked_tracks: BTreeSet<u64>,
    pub events: Vec<MonitorSwitchEvent>,
    pub track_event_counts: BTreeMap<u64, usize>,
    pub total_duration_ms: u64,
}

pub fn frames_to_ms(frames: u64, sample_rate_hz: u32) -> Result<u64, PunchSpecError> {
    if sample_rate_hz == 0 {
        return Err(PunchSpecError::InvalidSampleRate);
    }
    let scaled = frames
        .checked_mul(1000)
        .ok_or(PunchSpecError::TimelineOverflow)?;
    Ok(scaled / u64::from(sample_rate_hz))
}

pub fn ms_to_frames(ms: u64, sample_rate_hz: u32) -> Result<u64, PunchSpecError> {
    if sample_rate_hz == 0 {
        return Err(PunchSpecError::InvalidSampleRate);
    }
    let scaled = ms
        .checked_mul(u64::from(sample_rate_hz))
        .ok_or(PunchSpecError::TimelineOverflow)?;
    Ok(scaled / 1000)
}

pub fn validate_and_compute_window(
    config: &AutoPunchConfig,
) -> Result<ComputedPunchWindow, PunchSpecError> {
    if config.sample_rate_hz == 0 {
        return Err(PunchSpecError::InvalidSampleRate);
    }
    if config.punch_out_frame <= config.punch_in_frame {
        return Err(PunchSpecError::InvalidPunchWindow {
            punch_in_frame: config.punch_in_frame,
            punch_out_frame: config.punch_out_frame,
        });
    }
    let punch_duration_frames = config.punch_out_frame - config.punch_in_frame;
    if punch_duration_frames < config.min_punch_frames {
        return Err(PunchSpecError::PunchWindowTooShort {
            actual_frames: punch_duration_frames,
            min_frames: config.min_punch_frames,
        });
    }
    if config.pre_roll_frames > config.max_pre_roll_frames {
        return Err(PunchSpecError::ExcessivePreRoll {
            actual_frames: config.pre_roll_frames,
            max_frames: config.max_pre_roll_frames,
        });
    }
    if config.post_roll_frames > config.max_post_roll_frames {
        return Err(PunchSpecError::ExcessivePostRoll {
            actual_frames: config.post_roll_frames,
            max_frames: config.max_post_roll_frames,
        });
    }
    let fade_sum = config
        .fade_in_frames
        .checked_add(config.fade_out_frames)
        .ok_or(PunchSpecError::TimelineOverflow)?;
    if fade_sum > punch_duration_frames {
        return Err(PunchSpecError::CrossfadeExceedsWindow {
            fade_in_frames: config.fade_in_frames,
            fade_out_frames: config.fade_out_frames,
            window_frames: punch_duration_frames,
        });
    }
    if config.pre_roll_frames > 0 && config.fade_in_frames > config.pre_roll_frames {
        return Err(PunchSpecError::CrossfadeExceedsPreRoll {
            fade_in_frames: config.fade_in_frames,
            pre_roll_frames: config.pre_roll_frames,
        });
    }
    if config.post_roll_frames > 0 && config.fade_out_frames > config.post_roll_frames {
        return Err(PunchSpecError::CrossfadeExceedsPostRoll {
            fade_out_frames: config.fade_out_frames,
            post_roll_frames: config.post_roll_frames,
        });
    }
    let transport_start_frame = config
        .punch_in_frame
        .checked_sub(config.pre_roll_frames)
        .ok_or(PunchSpecError::UnderflowStartFrame {
            punch_in_frame: config.punch_in_frame,
            pre_roll_frames: config.pre_roll_frames,
        })?;
    let transport_end_frame = config
        .punch_out_frame
        .checked_add(config.post_roll_frames)
        .ok_or(PunchSpecError::TimelineOverflow)?;
    if config.latency_compensation_frames > config.max_latency_frames {
        return Err(PunchSpecError::InvalidLatencyCompensation {
            frames: config.latency_compensation_frames,
            max_frames: config.max_latency_frames,
        });
    }
    let compensated_in_frame = config
        .punch_in_frame
        .checked_sub(config.latency_compensation_frames)
        .ok_or(PunchSpecError::LatencyUnderflow {
            punch_in_frame: config.punch_in_frame,
            latency_frames: config.latency_compensation_frames,
        })?;
    let compensated_out_frame = config
        .punch_out_frame
        .checked_sub(config.latency_compensation_frames)
        .ok_or(PunchSpecError::LatencyUnderflow {
            punch_in_frame: config.punch_out_frame,
            latency_frames: config.latency_compensation_frames,
        })?;
    if config.loop_enabled {
        let loop_start = match config.loop_start_frame {
            Some(v) => v,
            None => 0,
        };
        let loop_end = match config.loop_end_frame {
            Some(v) => v,
            None => 0,
        };
        if loop_end <= loop_start
            || loop_start > transport_start_frame
            || loop_end < transport_end_frame
        {
            return Err(PunchSpecError::LoopBoundaryConflict {
                loop_start_frame: loop_start,
                loop_end_frame: loop_end,
                transport_start_frame,
                transport_end_frame,
            });
        }
    }
    let total_duration_frames = transport_end_frame - transport_start_frame;
    Ok(ComputedPunchWindow {
        transport_start_frame,
        punch_in_frame: config.punch_in_frame,
        punch_out_frame: config.punch_out_frame,
        transport_end_frame,
        compensated_in_frame,
        compensated_out_frame,
        pre_roll_frames: config.pre_roll_frames,
        post_roll_frames: config.post_roll_frames,
        punch_duration_frames,
        total_duration_frames,
    })
}

pub fn resolve_phase(window: &ComputedPunchWindow, frame: u64) -> PunchPhase {
    if frame < window.transport_start_frame {
        PunchPhase::Idle
    } else if frame < window.punch_in_frame {
        PunchPhase::PreRoll
    } else if frame < window.punch_out_frame {
        PunchPhase::PunchIn
    } else if frame < window.transport_end_frame {
        PunchPhase::PostRoll
    } else {
        PunchPhase::Completed
    }
}

pub fn validate_phase_transition(from: PunchPhase, to: PunchPhase) -> Result<(), PunchSpecError> {
    let valid = matches!(
        (from, to),
        (PunchPhase::Idle, PunchPhase::PreRoll)
            | (PunchPhase::Idle, PunchPhase::PunchIn)
            | (PunchPhase::PreRoll, PunchPhase::PunchIn)
            | (PunchPhase::PreRoll, PunchPhase::Idle)
            | (PunchPhase::PreRoll, PunchPhase::Completed)
            | (PunchPhase::PunchIn, PunchPhase::PostRoll)
            | (PunchPhase::PunchIn, PunchPhase::Completed)
            | (PunchPhase::PunchIn, PunchPhase::Idle)
            | (PunchPhase::PostRoll, PunchPhase::Completed)
            | (PunchPhase::PostRoll, PunchPhase::PreRoll)
            | (PunchPhase::PostRoll, PunchPhase::Idle)
            | (PunchPhase::Completed, PunchPhase::Idle)
            | (PunchPhase::Completed, PunchPhase::PreRoll)
    );
    if valid {
        Ok(())
    } else {
        Err(PunchSpecError::InvalidTransition { from, to })
    }
}

fn integer_sqrt_u128(value: u128) -> u128 {
    if value <= 1 {
        return value;
    }
    let mut x = value;
    let mut y = (x + 1) / 2;
    while y < x {
        x = y;
        y = (x + value / x) / 2;
    }
    x
}

pub fn resolve_crossfade_gain_bps(curve: CrossfadeCurve, progress_bps: u16) -> u16 {
    let clamped = if progress_bps > 10_000 {
        10_000u64
    } else {
        u64::from(progress_bps)
    };
    match curve {
        CrossfadeCurve::Linear => clamped as u16,
        CrossfadeCurve::EqualPower => {
            let scaled = u128::from(clamped) * 10_000u128;
            let root = integer_sqrt_u128(scaled);
            if root > 10_000 { 10_000 } else { root as u16 }
        }
        CrossfadeCurve::SCurve => {
            let t = u128::from(clamped);
            let t2 = t * t;
            let t3 = t2 * t;
            let num = 3 * t2 * 10_000u128 - 2 * t3;
            let out = num / 100_000_000u128;
            if out > 10_000 { 10_000 } else { out as u16 }
        }
    }
}

pub fn resolve_monitor_source(
    profile: &TrackPunchProfile,
    phase: PunchPhase,
) -> (MonitorSource, bool) {
    let can_record = profile.armed && !profile.safe_mode;
    let recording_active = can_record && phase == PunchPhase::PunchIn;
    let source = match profile.monitor_mode {
        MonitorMode::Off => match phase {
            PunchPhase::PunchIn if can_record => MonitorSource::Muted,
            _ => MonitorSource::Playback,
        },
        MonitorMode::InputOnly => {
            if can_record {
                MonitorSource::LiveInput
            } else {
                MonitorSource::Playback
            }
        }
        MonitorMode::AlwaysInput => MonitorSource::LiveInput,
        MonitorMode::TapeAuto => match phase {
            PunchPhase::PreRoll | PunchPhase::PostRoll => MonitorSource::Playback,
            PunchPhase::PunchIn | PunchPhase::Idle | PunchPhase::Completed => {
                if can_record {
                    MonitorSource::LiveInput
                } else {
                    MonitorSource::Playback
                }
            }
        },
        MonitorMode::CueMixBlend => match phase {
            PunchPhase::PreRoll | PunchPhase::PunchIn | PunchPhase::PostRoll => {
                MonitorSource::Blended {
                    input_ratio_bps: profile.cue_input_ratio_bps,
                }
            }
            PunchPhase::Idle | PunchPhase::Completed => MonitorSource::Playback,
        },
    };
    (source, recording_active)
}

fn gains_for_source(source: MonitorSource, fade_in_bps: u16) -> (u16, u16) {
    let complement = 10_000u16.saturating_sub(fade_in_bps);
    match source {
        MonitorSource::Playback => (0, 10_000),
        MonitorSource::LiveInput => (fade_in_bps, complement),
        MonitorSource::Blended { input_ratio_bps } => {
            let input_gain = (u32::from(input_ratio_bps) * u32::from(fade_in_bps)) / 10_000;
            let playback_gain = 10_000u16.saturating_sub(input_gain as u16);
            (input_gain as u16, playback_gain)
        }
        MonitorSource::Muted => (0, 0),
    }
}

pub fn build_punch_plan(
    config: &AutoPunchConfig,
    profiles: &[TrackPunchProfile],
) -> Result<PunchPlanReport, PunchSpecError> {
    if profiles.is_empty() {
        return Err(PunchSpecError::EmptyTrackSet);
    }
    let window = validate_and_compute_window(config)?;
    let mut track_map = BTreeMap::new();
    let mut armed_tracks = BTreeSet::new();
    let mut safe_blocked_tracks = BTreeSet::new();

    for profile in profiles {
        if profile.cue_input_ratio_bps > 10_000 {
            return Err(PunchSpecError::InvalidBlendRatio {
                bps: profile.cue_input_ratio_bps,
            });
        }
        if track_map
            .insert(profile.track_id, profile.clone())
            .is_some()
        {
            return Err(PunchSpecError::DuplicateTrack {
                track_id: profile.track_id,
            });
        }
        if profile.armed {
            if profile.safe_mode {
                safe_blocked_tracks.insert(profile.track_id);
            } else {
                armed_tracks.insert(profile.track_id);
            }
        }
    }

    let mut events = Vec::new();
    let mut track_event_counts = BTreeMap::new();
    let checkpoints = [
        (
            window.transport_start_frame,
            PunchPhase::PreRoll,
            RollSwitchTrigger::TransportStart,
            0u16,
        ),
        (
            window.punch_in_frame,
            PunchPhase::PunchIn,
            RollSwitchTrigger::CrossPunchIn,
            10_000u16,
        ),
        (
            window.punch_out_frame,
            PunchPhase::PostRoll,
            RollSwitchTrigger::CrossPunchOut,
            0u16,
        ),
        (
            window.transport_end_frame,
            PunchPhase::Completed,
            RollSwitchTrigger::TransportEnd,
            0u16,
        ),
    ];

    for (at_frame, phase, trigger, gain_bps) in checkpoints {
        if phase == PunchPhase::PreRoll && window.pre_roll_frames == 0 {
            continue;
        }
        if phase == PunchPhase::PostRoll && window.post_roll_frames == 0 {
            continue;
        }
        for (track_id, profile) in &track_map {
            let (source, recording_active) = resolve_monitor_source(profile, phase);
            events.push(MonitorSwitchEvent {
                at_frame,
                track_id: *track_id,
                phase,
                trigger,
                source,
                recording_active,
                crossfade_gain_bps: gain_bps,
            });
            let count = track_event_counts.entry(*track_id).or_insert(0);
            *count += 1;
        }
    }

    if config.loop_enabled {
        let loop_end = match config.loop_end_frame {
            Some(v) => v,
            None => window.transport_end_frame,
        };
        for (track_id, profile) in &track_map {
            let (source, _) = resolve_monitor_source(profile, PunchPhase::PreRoll);
            events.push(MonitorSwitchEvent {
                at_frame: loop_end,
                track_id: *track_id,
                phase: PunchPhase::PreRoll,
                trigger: RollSwitchTrigger::LoopWrap,
                source,
                recording_active: false,
                crossfade_gain_bps: 0,
            });
            let count = track_event_counts.entry(*track_id).or_insert(0);
            *count += 1;
        }
    }

    let total_duration_ms = frames_to_ms(window.total_duration_frames, config.sample_rate_hz)?;

    Ok(PunchPlanReport {
        window,
        armed_tracks,
        safe_blocked_tracks,
        events,
        track_event_counts,
        total_duration_ms,
    })
}

pub fn evaluate_frame_states(
    config: &AutoPunchConfig,
    window: &ComputedPunchWindow,
    profiles: &BTreeMap<u64, TrackPunchProfile>,
    frame: u64,
) -> BTreeMap<u64, TrackMonitorState> {
    let phase = resolve_phase(window, frame);
    let fade_progress_bps = match phase {
        PunchPhase::PunchIn => {
            let rel_in = frame.saturating_sub(window.punch_in_frame);
            let rel_out = window.punch_out_frame.saturating_sub(frame);
            if config.fade_in_frames > 0 && rel_in < config.fade_in_frames {
                let raw = (rel_in.saturating_mul(10_000)) / config.fade_in_frames;
                resolve_crossfade_gain_bps(config.fade_curve, raw as u16)
            } else if config.fade_out_frames > 0 && rel_out <= config.fade_out_frames {
                let raw = (rel_out.saturating_mul(10_000)) / config.fade_out_frames;
                resolve_crossfade_gain_bps(config.fade_curve, raw as u16)
            } else {
                10_000
            }
        }
        _ => 10_000,
    };

    let mut out = BTreeMap::new();
    for (track_id, profile) in profiles {
        let (source, recording_active) = resolve_monitor_source(profile, phase);
        let (input_gain_bps, playback_gain_bps) = gains_for_source(source, fade_progress_bps);
        out.insert(
            *track_id,
            TrackMonitorState {
                track_id: *track_id,
                phase,
                source,
                recording_active,
                input_gain_bps,
                playback_gain_bps,
            },
        );
    }
    out
}

pub fn apply_manual_stop(
    at_frame: u64,
    profiles: &BTreeMap<u64, TrackPunchProfile>,
) -> Vec<MonitorSwitchEvent> {
    let mut events = Vec::with_capacity(profiles.len());
    for (track_id, profile) in profiles {
        let (source, _) = resolve_monitor_source(profile, PunchPhase::Idle);
        events.push(MonitorSwitchEvent {
            at_frame,
            track_id: *track_id,
            phase: PunchPhase::Idle,
            trigger: RollSwitchTrigger::ManualStop,
            source,
            recording_active: false,
            crossfade_gain_bps: 0,
        });
    }
    events
}

#[cfg(test)]
mod tests;
