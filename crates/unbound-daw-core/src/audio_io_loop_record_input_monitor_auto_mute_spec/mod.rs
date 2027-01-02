use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MIN_SAMPLE_RATE_HZ: u32 = 44_100;
const MAX_SAMPLE_RATE_HZ: u32 = 192_000;
const MAX_FADE_DURATION_MS: f64 = 50.0;
const MAX_HOLD_DURATION_MS: f64 = 500.0;
const MIN_FEEDBACK_THRESHOLD_DB: f64 = -24.0;
const MAX_FEEDBACK_THRESHOLD_DB: f64 = 0.0;
const MIN_INPUT_LEVEL_DB: f64 = -144.0;
const MAX_INPUT_LEVEL_DB: f64 = 24.0;
const DEFAULT_FADE_OUT_MS: f64 = 5.0;
const DEFAULT_FADE_IN_MS: f64 = 8.0;
const DEFAULT_HOLD_AFTER_STOP_MS: f64 = 20.0;
const DEFAULT_LOOP_WRAP_GUARD_MS: f64 = 6.0;
const DEFAULT_FEEDBACK_THRESHOLD_DB: f64 = -3.0;
const DEFAULT_SAMPLE_RATE_HZ: u32 = 48_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MonitorMode {
    Off,
    Auto,
    InputOnly,
    TapeStyle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TransportPhase {
    Stopped,
    Playing,
    LoopPlaying,
    LoopRecording,
    PreRoll,
    PostRoll,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MuteReason {
    None,
    ModeOff,
    UserMuted,
    PlaybackAutoMute,
    ExistingClipOverlap,
    LoopWrapGuard,
    FeedbackProtection,
    PreRollMuted,
    PostRollMuted,
    HoldCooldown,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AutoMutePolicy {
    pub fade_out_ms: f64,
    pub fade_in_ms: f64,
    pub loop_wrap_guard_ms: f64,
    pub hold_after_record_stop_ms: f64,
    pub feedback_threshold_db: f64,
    pub sample_rate_hz: u32,
    pub mute_on_loop_wrap: bool,
    pub mute_when_clip_exists: bool,
    pub mute_on_feedback_risk: bool,
    pub mute_in_pre_roll: bool,
    pub mute_in_post_roll: bool,
    pub allow_manual_override: bool,
}

impl Default for AutoMutePolicy {
    fn default() -> Self {
        Self {
            fade_out_ms: DEFAULT_FADE_OUT_MS,
            fade_in_ms: DEFAULT_FADE_IN_MS,
            loop_wrap_guard_ms: DEFAULT_LOOP_WRAP_GUARD_MS,
            hold_after_record_stop_ms: DEFAULT_HOLD_AFTER_STOP_MS,
            feedback_threshold_db: DEFAULT_FEEDBACK_THRESHOLD_DB,
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            mute_on_loop_wrap: true,
            mute_when_clip_exists: true,
            mute_on_feedback_risk: true,
            mute_in_pre_roll: false,
            mute_in_post_roll: true,
            allow_manual_override: true,
        }
    }
}

impl AutoMutePolicy {
    pub fn validate(&self) -> Result<(), AutoMuteError> {
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&self.sample_rate_hz) {
            return Err(AutoMuteError::InvalidSampleRate {
                rate_hz: self.sample_rate_hz,
            });
        }
        validate_fade("淡出时长", self.fade_out_ms)?;
        validate_fade("淡入时长", self.fade_in_ms)?;
        validate_fade("循环回卷保护时长", self.loop_wrap_guard_ms)?;
        if !self.hold_after_record_stop_ms.is_finite()
            || self.hold_after_record_stop_ms < 0.0
            || self.hold_after_record_stop_ms > MAX_HOLD_DURATION_MS
        {
            return Err(AutoMuteError::InvalidHoldDuration {
                value_ms: self.hold_after_record_stop_ms,
            });
        }
        if !self.feedback_threshold_db.is_finite()
            || self.feedback_threshold_db < MIN_FEEDBACK_THRESHOLD_DB
            || self.feedback_threshold_db > MAX_FEEDBACK_THRESHOLD_DB
        {
            return Err(AutoMuteError::InvalidFeedbackThreshold {
                value_db: self.feedback_threshold_db,
            });
        }
        Ok(())
    }

    pub fn ms_to_frames(&self, duration_ms: f64) -> u32 {
        if !duration_ms.is_finite() || duration_ms <= 0.0 {
            return 0;
        }
        let frames = (duration_ms * f64::from(self.sample_rate_hz) / 1000.0).round();
        if frames <= 0.0 {
            0
        } else if frames >= f64::from(u32::MAX) {
            u32::MAX
        } else {
            frames as u32
        }
    }
}

fn validate_fade(field: &'static str, value_ms: f64) -> Result<(), AutoMuteError> {
    if !value_ms.is_finite() || value_ms < 0.0 || value_ms > MAX_FADE_DURATION_MS {
        return Err(AutoMuteError::InvalidFadeDuration { field, value_ms });
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChannelMonitorConfig {
    pub channel_id: u32,
    pub mode: MonitorMode,
    pub record_armed: bool,
    pub solo: bool,
    pub user_muted: bool,
    pub manual_override_unmute: bool,
    pub has_existing_clip_at_playhead: bool,
    pub input_level_db: f64,
    pub feedback_risk: bool,
}

impl ChannelMonitorConfig {
    pub fn new(channel_id: u32, mode: MonitorMode) -> Self {
        Self {
            channel_id,
            mode,
            record_armed: false,
            solo: false,
            user_muted: false,
            manual_override_unmute: false,
            has_existing_clip_at_playhead: false,
            input_level_db: -60.0,
            feedback_risk: false,
        }
    }

    pub fn validate(&self) -> Result<(), AutoMuteError> {
        if !self.input_level_db.is_finite()
            || self.input_level_db < MIN_INPUT_LEVEL_DB
            || self.input_level_db > MAX_INPUT_LEVEL_DB
        {
            return Err(AutoMuteError::InvalidInputLevel {
                channel_id: self.channel_id,
                value_db: self.input_level_db,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MonitorDecision {
    pub channel_id: u32,
    pub effective_muted: bool,
    pub target_gain: f64,
    pub ramp_frames: u32,
    pub reason: MuteReason,
    pub loop_wrap_epoch: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MonitorTransition {
    pub channel_id: u32,
    pub timestamp_ms: f64,
    pub from_muted: bool,
    pub to_muted: bool,
    pub reason: MuteReason,
    pub loop_wrap_epoch: u64,
    pub ramp_frames: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ControllerSummary {
    pub total_channels: usize,
    pub muted_channels: usize,
    pub active_monitor_channels: usize,
    pub armed_channels: usize,
    pub loop_wrap_epoch: u64,
    pub transition_count: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub enum AutoMuteError {
    InvalidSampleRate { rate_hz: u32 },
    InvalidFadeDuration { field: &'static str, value_ms: f64 },
    InvalidHoldDuration { value_ms: f64 },
    InvalidFeedbackThreshold { value_db: f64 },
    InvalidInputLevel { channel_id: u32, value_db: f64 },
    ChannelNotFound { channel_id: u32 },
    InvalidTimestamp { timestamp_ms: f64 },
    NonMonotonicTimestamp { previous_ms: f64, current_ms: f64 },
}

impl fmt::Display for AutoMuteError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { rate_hz } => {
                write!(
                    f,
                    "采样率 {rate_hz} Hz 超出支持范围（{MIN_SAMPLE_RATE_HZ}..={MAX_SAMPLE_RATE_HZ} Hz）"
                )
            }
            Self::InvalidFadeDuration { field, value_ms } => {
                write!(
                    f,
                    "{field} {value_ms} ms 无效，必须在 0.0..={MAX_FADE_DURATION_MS} ms 范围内"
                )
            }
            Self::InvalidHoldDuration { value_ms } => {
                write!(
                    f,
                    "录音停止冷却时长 {value_ms} ms 无效，必须在 0.0..={MAX_HOLD_DURATION_MS} ms 范围内"
                )
            }
            Self::InvalidFeedbackThreshold { value_db } => {
                write!(
                    f,
                    "反馈保护阈值 {value_db} dB 无效，必须在 {MIN_FEEDBACK_THRESHOLD_DB}..={MAX_FEEDBACK_THRESHOLD_DB} dB 范围内"
                )
            }
            Self::InvalidInputLevel {
                channel_id,
                value_db,
            } => {
                write!(
                    f,
                    "声道 {channel_id} 输入电平 {value_db} dB 无效，必须在 {MIN_INPUT_LEVEL_DB}..={MAX_INPUT_LEVEL_DB} dB 范围内"
                )
            }
            Self::ChannelNotFound { channel_id } => {
                write!(f, "未找到声道 {channel_id} 的监听配置")
            }
            Self::InvalidTimestamp { timestamp_ms } => {
                write!(f, "时间戳 {timestamp_ms} ms 非法，必须为有限非负数")
            }
            Self::NonMonotonicTimestamp {
                previous_ms,
                current_ms,
            } => {
                write!(
                    f,
                    "时间戳未单调递增：上次为 {previous_ms} ms，本次为 {current_ms} ms"
                )
            }
        }
    }
}

impl Error for AutoMuteError {}

#[derive(Debug, Clone)]
pub struct LoopRecordMonitorController {
    policy: AutoMutePolicy,
    phase: TransportPhase,
    channels: BTreeMap<u32, ChannelMonitorConfig>,
    last_decisions: BTreeMap<u32, MonitorDecision>,
    transitions: Vec<MonitorTransition>,
    loop_wrap_epoch: u64,
    last_loop_wrap_ms: Option<f64>,
    last_record_stop_ms: Option<f64>,
    last_timestamp_ms: Option<f64>,
}

impl LoopRecordMonitorController {
    pub fn new(policy: AutoMutePolicy) -> Result<Self, AutoMuteError> {
        policy.validate()?;
        Ok(Self {
            policy,
            phase: TransportPhase::Stopped,
            channels: BTreeMap::new(),
            last_decisions: BTreeMap::new(),
            transitions: Vec::new(),
            loop_wrap_epoch: 0,
            last_loop_wrap_ms: None,
            last_record_stop_ms: None,
            last_timestamp_ms: None,
        })
    }

    pub fn policy(&self) -> &AutoMutePolicy {
        &self.policy
    }

    pub fn update_policy(&mut self, policy: AutoMutePolicy) -> Result<(), AutoMuteError> {
        policy.validate()?;
        self.policy = policy;
        Ok(())
    }

    pub fn phase(&self) -> TransportPhase {
        self.phase
    }

    pub fn loop_wrap_epoch(&self) -> u64 {
        self.loop_wrap_epoch
    }

    pub fn upsert_channel(&mut self, config: ChannelMonitorConfig) -> Result<(), AutoMuteError> {
        config.validate()?;
        self.channels.insert(config.channel_id, config);
        Ok(())
    }

    pub fn remove_channel(
        &mut self,
        channel_id: u32,
    ) -> Result<ChannelMonitorConfig, AutoMuteError> {
        let removed = self
            .channels
            .remove(&channel_id)
            .ok_or(AutoMuteError::ChannelNotFound { channel_id })?;
        self.last_decisions.remove(&channel_id);
        Ok(removed)
    }

    pub fn set_transport_phase(
        &mut self,
        next_phase: TransportPhase,
        now_ms: f64,
    ) -> Result<(), AutoMuteError> {
        self.record_timestamp(now_ms)?;
        if self.phase == TransportPhase::LoopRecording
            && next_phase != TransportPhase::LoopRecording
        {
            self.last_record_stop_ms = Some(now_ms);
        }
        self.phase = next_phase;
        Ok(())
    }

    pub fn notify_loop_wrap(&mut self, now_ms: f64) -> Result<u64, AutoMuteError> {
        self.record_timestamp(now_ms)?;
        self.loop_wrap_epoch = self.loop_wrap_epoch.saturating_add(1);
        self.last_loop_wrap_ms = Some(now_ms);
        Ok(self.loop_wrap_epoch)
    }

    pub fn evaluate_channel(
        &self,
        channel_id: u32,
        now_ms: f64,
    ) -> Result<MonitorDecision, AutoMuteError> {
        validate_timestamp(now_ms)?;
        let config = self
            .channels
            .get(&channel_id)
            .ok_or(AutoMuteError::ChannelNotFound { channel_id })?;
        Ok(self.compute_decision(config, now_ms))
    }

    pub fn evaluate_all(
        &mut self,
        now_ms: f64,
    ) -> Result<BTreeMap<u32, MonitorDecision>, AutoMuteError> {
        self.record_timestamp(now_ms)?;
        let mut results = BTreeMap::new();
        for (&channel_id, config) in &self.channels {
            let decision = self.compute_decision(config, now_ms);
            if let Some(prev) = self.last_decisions.get(&channel_id)
                && prev.effective_muted != decision.effective_muted
            {
                self.transitions.push(MonitorTransition {
                    channel_id,
                    timestamp_ms: now_ms,
                    from_muted: prev.effective_muted,
                    to_muted: decision.effective_muted,
                    reason: decision.reason,
                    loop_wrap_epoch: self.loop_wrap_epoch,
                    ramp_frames: decision.ramp_frames,
                });
            }
            self.last_decisions.insert(channel_id, decision.clone());
            results.insert(channel_id, decision);
        }
        Ok(results)
    }

    pub fn muted_channel_ids(&self) -> BTreeSet<u32> {
        self.last_decisions
            .iter()
            .filter_map(|(&id, decision)| decision.effective_muted.then_some(id))
            .collect()
    }

    pub fn active_monitor_ids(&self) -> BTreeSet<u32> {
        self.last_decisions
            .iter()
            .filter_map(|(&id, decision)| (!decision.effective_muted).then_some(id))
            .collect()
    }

    pub fn transitions(&self) -> &[MonitorTransition] {
        &self.transitions
    }

    pub fn summary(&self) -> ControllerSummary {
        let muted_channels = self
            .last_decisions
            .values()
            .filter(|d| d.effective_muted)
            .count();
        let active_monitor_channels = self.last_decisions.len().saturating_sub(muted_channels);
        let armed_channels = self.channels.values().filter(|c| c.record_armed).count();
        ControllerSummary {
            total_channels: self.channels.len(),
            muted_channels,
            active_monitor_channels,
            armed_channels,
            loop_wrap_epoch: self.loop_wrap_epoch,
            transition_count: self.transitions.len() as u64,
        }
    }

    fn record_timestamp(&mut self, now_ms: f64) -> Result<(), AutoMuteError> {
        validate_timestamp(now_ms)?;
        if let Some(prev) = self.last_timestamp_ms
            && now_ms < prev
        {
            return Err(AutoMuteError::NonMonotonicTimestamp {
                previous_ms: prev,
                current_ms: now_ms,
            });
        }
        self.last_timestamp_ms = Some(now_ms);
        Ok(())
    }

    fn in_loop_wrap_guard(&self, now_ms: f64) -> bool {
        if !self.policy.mute_on_loop_wrap || self.policy.loop_wrap_guard_ms <= 0.0 {
            return false;
        }
        match self.last_loop_wrap_ms {
            Some(wrap_ms) => {
                now_ms >= wrap_ms && (now_ms - wrap_ms) < self.policy.loop_wrap_guard_ms
            }
            None => false,
        }
    }

    fn in_hold_cooldown(&self, now_ms: f64) -> bool {
        if self.policy.hold_after_record_stop_ms <= 0.0 {
            return false;
        }
        if self.phase == TransportPhase::LoopRecording {
            return false;
        }
        match self.last_record_stop_ms {
            Some(stop_ms) => {
                now_ms >= stop_ms && (now_ms - stop_ms) < self.policy.hold_after_record_stop_ms
            }
            None => false,
        }
    }

    fn compute_decision(&self, config: &ChannelMonitorConfig, now_ms: f64) -> MonitorDecision {
        let reason = self.determine_mute_reason(config, now_ms);
        let effective_muted = reason != MuteReason::None;
        let ramp_ms = if effective_muted {
            self.policy.fade_out_ms
        } else {
            self.policy.fade_in_ms
        };
        MonitorDecision {
            channel_id: config.channel_id,
            effective_muted,
            target_gain: if effective_muted { 0.0 } else { 1.0 },
            ramp_frames: self.policy.ms_to_frames(ramp_ms),
            reason,
            loop_wrap_epoch: self.loop_wrap_epoch,
        }
    }

    fn determine_mute_reason(&self, config: &ChannelMonitorConfig, now_ms: f64) -> MuteReason {
        if config.user_muted {
            return MuteReason::UserMuted;
        }
        if config.mode == MonitorMode::Off {
            return MuteReason::ModeOff;
        }
        if self.policy.mute_on_feedback_risk
            && (config.feedback_risk || config.input_level_db >= self.policy.feedback_threshold_db)
        {
            return MuteReason::FeedbackProtection;
        }
        if self.in_loop_wrap_guard(now_ms) {
            return MuteReason::LoopWrapGuard;
        }
        if self.policy.allow_manual_override && config.manual_override_unmute {
            return MuteReason::None;
        }
        if self.in_hold_cooldown(now_ms) {
            return MuteReason::HoldCooldown;
        }
        match config.mode {
            MonitorMode::Off => MuteReason::ModeOff,
            MonitorMode::InputOnly => MuteReason::None,
            MonitorMode::Auto => self.auto_mode_reason(config),
            MonitorMode::TapeStyle => self.tape_style_reason(config),
        }
    }

    fn auto_mode_reason(&self, config: &ChannelMonitorConfig) -> MuteReason {
        match self.phase {
            TransportPhase::Stopped => MuteReason::None,
            TransportPhase::LoopRecording => {
                if config.record_armed {
                    MuteReason::None
                } else {
                    MuteReason::PlaybackAutoMute
                }
            }
            TransportPhase::PreRoll => {
                if self.policy.mute_in_pre_roll {
                    MuteReason::PreRollMuted
                } else {
                    MuteReason::None
                }
            }
            TransportPhase::PostRoll => {
                if self.policy.mute_in_post_roll {
                    MuteReason::PostRollMuted
                } else {
                    MuteReason::None
                }
            }
            TransportPhase::Playing | TransportPhase::LoopPlaying => {
                if self.policy.mute_when_clip_exists && config.has_existing_clip_at_playhead {
                    MuteReason::ExistingClipOverlap
                } else {
                    MuteReason::PlaybackAutoMute
                }
            }
        }
    }

    fn tape_style_reason(&self, config: &ChannelMonitorConfig) -> MuteReason {
        match self.phase {
            TransportPhase::Stopped | TransportPhase::LoopRecording => {
                if config.record_armed {
                    MuteReason::None
                } else {
                    MuteReason::PlaybackAutoMute
                }
            }
            TransportPhase::PreRoll => {
                if self.policy.mute_in_pre_roll {
                    MuteReason::PreRollMuted
                } else {
                    MuteReason::None
                }
            }
            TransportPhase::PostRoll => {
                if self.policy.mute_in_post_roll {
                    MuteReason::PostRollMuted
                } else {
                    MuteReason::None
                }
            }
            TransportPhase::Playing | TransportPhase::LoopPlaying => {
                if self.policy.mute_when_clip_exists && config.has_existing_clip_at_playhead {
                    MuteReason::ExistingClipOverlap
                } else if config.record_armed {
                    MuteReason::None
                } else {
                    MuteReason::PlaybackAutoMute
                }
            }
        }
    }
}

fn validate_timestamp(timestamp_ms: f64) -> Result<(), AutoMuteError> {
    if !timestamp_ms.is_finite() || timestamp_ms < 0.0 {
        return Err(AutoMuteError::InvalidTimestamp { timestamp_ms });
    }
    Ok(())
}

#[cfg(test)]
mod tests;
