use std::error::Error;
use std::fmt;

const MIN_SAMPLE_RATE_HZ: u32 = 44_100;
const MAX_SAMPLE_RATE_HZ: u32 = 192_000;
const MIN_CHANNELS: u16 = 1;
const MAX_CHANNELS: u16 = 64;
const MIN_CROSSFADE_MS: f64 = 1.0;
const MAX_CROSSFADE_MS: f64 = 200.0;
const DEFAULT_CROSSFADE_MS: f64 = 8.0;
const MIN_MUTE_FADE_MS: f64 = 1.0;
const MAX_MUTE_FADE_MS: f64 = 500.0;
const DEFAULT_MUTE_FADE_MS: f64 = 12.0;
const MIN_SYNC_DRIFT_SAMPLES: u32 = 1;
const MAX_SYNC_DRIFT_SAMPLES: u32 = 512;
const DEFAULT_SYNC_DRIFT_SAMPLES: u32 = 16;
const MIN_PILOT_FREQ_HZ: f64 = 100.0;
const MAX_PILOT_FREQ_HZ: f64 = 20_000.0;
const DEFAULT_PILOT_FREQ_HZ: f64 = 1_000.0;
const MIN_PILOT_LEVEL_DBFS: f64 = -60.0;
const MAX_PILOT_LEVEL_DBFS: f64 = -3.0;
const DEFAULT_PILOT_LEVEL_DBFS: f64 = -18.0;
const MIN_CONTINUITY_HOLD_MS: f64 = 5.0;
const MAX_CONTINUITY_HOLD_MS: f64 = 5_000.0;
const DEFAULT_CONTINUITY_HOLD_MS: f64 = 50.0;
const MAX_AUDIT_RECORDS: usize = 64;
const MAX_TRACK_ID_LEN: usize = 64;
const CONFIG_SCHEMA_TAG: &str = "live_backing_track_redundancy_v1";
const EPSILON: f64 = 1e-12;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BackingRedundancyError {
    InvalidTrackId {
        reason: &'static str,
    },
    InvalidSampleRate {
        value: u32,
    },
    InvalidChannelCount {
        value: u16,
    },
    InvalidFadeDuration {
        field: &'static str,
        value_tenths_ms: i64,
    },
    InvalidSyncDrift {
        value: u32,
    },
    InvalidPilotFrequency {
        value_hz: i64,
    },
    InvalidPilotLevel {
        value_tenths_db: i64,
    },
    InvalidContinuityHold {
        value_tenths_ms: i64,
    },
    InvalidSignalSample {
        field: &'static str,
    },
    InvalidStateTransition {
        from: &'static str,
        to: &'static str,
    },
    StandbyUnavailable,
    SwitchLocked,
    BothDecksLost,
    ClockDriftExceeded {
        drift_samples: u32,
        max_allowed: u32,
    },
    InvalidCodecFormat {
        detail: &'static str,
    },
}

impl fmt::Display for BackingRedundancyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidTrackId { reason } => write!(f, "伴奏音轨标识无效：{reason}"),
            Self::InvalidSampleRate { value } => {
                write!(f, "采样率 {value} 超出有效范围（44100 至 192000）")
            }
            Self::InvalidChannelCount { value } => {
                write!(f, "通道数 {value} 超出有效范围（1 至 64）")
            }
            Self::InvalidFadeDuration {
                field,
                value_tenths_ms,
            } => {
                write!(
                    f,
                    "淡入淡出参数 {field} 无效：{value_tenths_ms} 十分之一毫秒"
                )
            }
            Self::InvalidSyncDrift { value } => {
                write!(f, "同步漂移阈值 {value} 超出有效范围（1 至 512 采样点）")
            }
            Self::InvalidPilotFrequency { value_hz } => {
                write!(f, "导频频率 {value_hz} 赫兹超出有效范围（100 至 20000）")
            }
            Self::InvalidPilotLevel { value_tenths_db } => {
                write!(
                    f,
                    "导频门限 {value_tenths_db} 十分之一分贝超出有效范围（-600 至 -30）"
                )
            }
            Self::InvalidContinuityHold { value_tenths_ms } => {
                write!(
                    f,
                    "导通保持时长 {value_tenths_ms} 十分之一毫秒超出有效范围（50 至 50000）"
                )
            }
            Self::InvalidSignalSample { field } => write!(f, "信号字段 {field} 包含非有限数值"),
            Self::InvalidStateTransition { from, to } => {
                write!(f, "状态迁移非法：无法从 {from} 切换至 {to}")
            }
            Self::StandbyUnavailable => write!(f, "备用音轨当前不可用，无法执行切换"),
            Self::SwitchLocked => write!(f, "当前策略已锁定主轨，禁止切换至备轨"),
            Self::BothDecksLost => write!(f, "主备伴奏音轨同时失联，已进入紧急静音"),
            Self::ClockDriftExceeded {
                drift_samples,
                max_allowed,
            } => {
                write!(
                    f,
                    "主备同步偏差 {drift_samples} 采样点超过上限 {max_allowed}"
                )
            }
            Self::InvalidCodecFormat { detail } => write!(f, "配置编码格式错误：{detail}"),
        }
    }
}

impl Error for BackingRedundancyError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeckRole {
    Primary,
    Standby,
}

impl DeckRole {
    pub fn opposite(self) -> Self {
        match self {
            Self::Primary => Self::Standby,
            Self::Standby => Self::Primary,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Primary => "主轨",
            Self::Standby => "备轨",
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::Primary => "primary",
            Self::Standby => "standby",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FadeCurve {
    EqualPower,
    Linear,
    SCurve,
}

impl FadeCurve {
    pub fn code(self) -> &'static str {
        match self {
            Self::EqualPower => "equal_power",
            Self::Linear => "linear",
            Self::SCurve => "s_curve",
        }
    }

    pub fn from_code(raw: &str) -> Result<Self, BackingRedundancyError> {
        match raw {
            "equal_power" => Ok(Self::EqualPower),
            "linear" => Ok(Self::Linear),
            "s_curve" => Ok(Self::SCurve),
            _ => Err(BackingRedundancyError::InvalidCodecFormat {
                detail: "未知的淡化曲线标识",
            }),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MuteState {
    Unmuted,
    FadingToMute,
    Muted,
    FadingFromMute,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SwitchPolicy {
    AutoOnFault,
    ManualConfirm,
    LockedPrimary,
}

impl SwitchPolicy {
    pub fn code(self) -> &'static str {
        match self {
            Self::AutoOnFault => "auto_on_fault",
            Self::ManualConfirm => "manual_confirm",
            Self::LockedPrimary => "locked_primary",
        }
    }

    pub fn from_code(raw: &str) -> Result<Self, BackingRedundancyError> {
        match raw {
            "auto_on_fault" => Ok(Self::AutoOnFault),
            "manual_confirm" => Ok(Self::ManualConfirm),
            "locked_primary" => Ok(Self::LockedPrimary),
            _ => Err(BackingRedundancyError::InvalidCodecFormat {
                detail: "未知的切换策略标识",
            }),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SwitchReason {
    ManualCommand,
    PilotToneLost,
    SignalDropout,
    ClockDriftFault,
    PrimaryRestored,
    EmergencyMute,
}

impl SwitchReason {
    pub fn label(self) -> &'static str {
        match self {
            Self::ManualCommand => "人工切换指令",
            Self::PilotToneLost => "导频信号丢失",
            Self::SignalDropout => "音频电平跌落",
            Self::ClockDriftFault => "主备时钟漂移超限",
            Self::PrimaryRestored => "主轨恢复健康",
            Self::EmergencyMute => "双轨失联紧急静音",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContinuityStatus {
    Healthy,
    Degraded,
    Lost,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeckHealth {
    Online,
    Warning,
    Offline,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EnginePhase {
    Normal,
    Crossfading,
    StandbyActive,
    EmergencyMuted,
}

impl EnginePhase {
    pub fn label(self) -> &'static str {
        match self {
            Self::Normal => "主轨运行中",
            Self::Crossfading => "主备交叉淡化中",
            Self::StandbyActive => "备轨接管中",
            Self::EmergencyMuted => "紧急静音保护",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct RedundancySpecConfig {
    pub track_id: String,
    pub sample_rate_hz: u32,
    pub channel_count: u16,
    pub crossfade_ms: f64,
    pub mute_fade_ms: f64,
    pub fade_curve: FadeCurve,
    pub max_sync_drift_samples: u32,
    pub pilot_freq_hz: f64,
    pub pilot_threshold_dbfs: f64,
    pub continuity_hold_ms: f64,
    pub switch_policy: SwitchPolicy,
}

impl RedundancySpecConfig {
    pub fn default_for_track(track_id: &str) -> Result<Self, BackingRedundancyError> {
        validate_track_id(track_id)?;
        Ok(Self {
            track_id: track_id.to_owned(),
            sample_rate_hz: 48_000,
            channel_count: 2,
            crossfade_ms: DEFAULT_CROSSFADE_MS,
            mute_fade_ms: DEFAULT_MUTE_FADE_MS,
            fade_curve: FadeCurve::EqualPower,
            max_sync_drift_samples: DEFAULT_SYNC_DRIFT_SAMPLES,
            pilot_freq_hz: DEFAULT_PILOT_FREQ_HZ,
            pilot_threshold_dbfs: DEFAULT_PILOT_LEVEL_DBFS,
            continuity_hold_ms: DEFAULT_CONTINUITY_HOLD_MS,
            switch_policy: SwitchPolicy::AutoOnFault,
        })
    }

    pub fn validate(&self) -> Result<(), BackingRedundancyError> {
        validate_track_id(&self.track_id)?;
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&self.sample_rate_hz) {
            return Err(BackingRedundancyError::InvalidSampleRate {
                value: self.sample_rate_hz,
            });
        }
        if !(MIN_CHANNELS..=MAX_CHANNELS).contains(&self.channel_count) {
            return Err(BackingRedundancyError::InvalidChannelCount {
                value: self.channel_count,
            });
        }
        if !self.crossfade_ms.is_finite()
            || !(MIN_CROSSFADE_MS..=MAX_CROSSFADE_MS).contains(&self.crossfade_ms)
        {
            return Err(BackingRedundancyError::InvalidFadeDuration {
                field: "交叉淡化时长",
                value_tenths_ms: (self.crossfade_ms * 10.0).round() as i64,
            });
        }
        if !self.mute_fade_ms.is_finite()
            || !(MIN_MUTE_FADE_MS..=MAX_MUTE_FADE_MS).contains(&self.mute_fade_ms)
        {
            return Err(BackingRedundancyError::InvalidFadeDuration {
                field: "静音淡化时长",
                value_tenths_ms: (self.mute_fade_ms * 10.0).round() as i64,
            });
        }
        if !(MIN_SYNC_DRIFT_SAMPLES..=MAX_SYNC_DRIFT_SAMPLES).contains(&self.max_sync_drift_samples)
        {
            return Err(BackingRedundancyError::InvalidSyncDrift {
                value: self.max_sync_drift_samples,
            });
        }
        if !self.pilot_freq_hz.is_finite()
            || !(MIN_PILOT_FREQ_HZ..=MAX_PILOT_FREQ_HZ).contains(&self.pilot_freq_hz)
        {
            return Err(BackingRedundancyError::InvalidPilotFrequency {
                value_hz: self.pilot_freq_hz.round() as i64,
            });
        }
        if !self.pilot_threshold_dbfs.is_finite()
            || !(MIN_PILOT_LEVEL_DBFS..=MAX_PILOT_LEVEL_DBFS).contains(&self.pilot_threshold_dbfs)
        {
            return Err(BackingRedundancyError::InvalidPilotLevel {
                value_tenths_db: (self.pilot_threshold_dbfs * 10.0).round() as i64,
            });
        }
        if !self.continuity_hold_ms.is_finite()
            || !(MIN_CONTINUITY_HOLD_MS..=MAX_CONTINUITY_HOLD_MS).contains(&self.continuity_hold_ms)
        {
            return Err(BackingRedundancyError::InvalidContinuityHold {
                value_tenths_ms: (self.continuity_hold_ms * 10.0).round() as i64,
            });
        }
        Ok(())
    }

    pub fn crossfade_samples(&self) -> u32 {
        ms_to_samples(self.crossfade_ms, self.sample_rate_hz)
    }

    pub fn mute_fade_samples(&self) -> u32 {
        ms_to_samples(self.mute_fade_ms, self.sample_rate_hz)
    }

    pub fn continuity_hold_samples(&self) -> u32 {
        ms_to_samples(self.continuity_hold_ms, self.sample_rate_hz)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FadeGains {
    pub primary_gain: f64,
    pub standby_gain: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ContinuityProbeFrame {
    pub deck: DeckRole,
    pub sample_index: u64,
    pub pilot_level_dbfs: f64,
    pub audio_rms_dbfs: f64,
    pub sync_offset_samples: i64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ContinuityEvaluation {
    pub status: ContinuityStatus,
    pub pilot_present: bool,
    pub drift_samples: u32,
    pub drift_exceeded: bool,
    pub lost_duration_ms: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SyncAlignmentReport {
    pub primary_sample: u64,
    pub standby_sample: u64,
    pub drift_samples: u32,
    pub standby_leads: bool,
    pub within_budget: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SwitchDecision {
    pub from_deck: DeckRole,
    pub to_deck: DeckRole,
    pub reason: SwitchReason,
    pub requires_confirmation: bool,
    pub at_sample: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SwitchAuditRecord {
    pub sequence: u64,
    pub from_deck: DeckRole,
    pub to_deck: DeckRole,
    pub reason: SwitchReason,
    pub at_sample: u64,
}

#[derive(Clone, Copy, Debug)]
struct DeckContinuityTracker {
    lost_samples: u64,
    health: DeckHealth,
}

impl DeckContinuityTracker {
    fn new() -> Self {
        Self {
            lost_samples: 0,
            health: DeckHealth::Online,
        }
    }

    fn evaluate(
        &mut self,
        frame: ContinuityProbeFrame,
        frame_samples: u32,
        config: &RedundancySpecConfig,
    ) -> Result<ContinuityEvaluation, BackingRedundancyError> {
        if !frame.pilot_level_dbfs.is_finite() {
            return Err(BackingRedundancyError::InvalidSignalSample {
                field: "导频电平"
            });
        }
        if !frame.audio_rms_dbfs.is_finite() {
            return Err(BackingRedundancyError::InvalidSignalSample {
                field: "音频均方根电平",
            });
        }
        let drift_u64 = frame.sync_offset_samples.unsigned_abs();
        let drift_samples = saturate_u64_to_u32(drift_u64);
        let drift_exceeded = drift_samples > config.max_sync_drift_samples;
        let pilot_present = frame.pilot_level_dbfs >= config.pilot_threshold_dbfs;
        let hold_samples = u64::from(config.continuity_hold_samples());

        if pilot_present && !drift_exceeded {
            self.lost_samples = 0;
            self.health = DeckHealth::Online;
        } else {
            self.lost_samples = self.lost_samples.saturating_add(u64::from(frame_samples));
            if self.lost_samples >= hold_samples {
                self.health = DeckHealth::Offline;
            } else {
                self.health = DeckHealth::Warning;
            }
        }

        let status = match self.health {
            DeckHealth::Online => ContinuityStatus::Healthy,
            DeckHealth::Warning => ContinuityStatus::Degraded,
            DeckHealth::Offline => ContinuityStatus::Lost,
        };
        let lost_duration_ms =
            (self.lost_samples as f64 / f64::from(config.sample_rate_hz)) * 1000.0;

        Ok(ContinuityEvaluation {
            status,
            pilot_present,
            drift_samples,
            drift_exceeded,
            lost_duration_ms,
        })
    }
}

pub struct BackingTrackRedundancyEngine {
    config: RedundancySpecConfig,
    active_deck: DeckRole,
    transition_from: DeckRole,
    transition_target: DeckRole,
    phase: EnginePhase,
    mute_state: MuteState,
    crossfade_progress: f64,
    mute_progress: f64,
    primary_tracker: DeckContinuityTracker,
    standby_tracker: DeckContinuityTracker,
    pending_manual_target: Option<DeckRole>,
    audit_sequence: u64,
    audit_records: Vec<SwitchAuditRecord>,
}

impl BackingTrackRedundancyEngine {
    pub fn new(config: RedundancySpecConfig) -> Result<Self, BackingRedundancyError> {
        config.validate()?;
        Ok(Self {
            config,
            active_deck: DeckRole::Primary,
            transition_from: DeckRole::Primary,
            transition_target: DeckRole::Primary,
            phase: EnginePhase::Normal,
            mute_state: MuteState::Unmuted,
            crossfade_progress: 1.0,
            mute_progress: 0.0,
            primary_tracker: DeckContinuityTracker::new(),
            standby_tracker: DeckContinuityTracker::new(),
            pending_manual_target: None,
            audit_sequence: 0,
            audit_records: Vec::new(),
        })
    }

    pub fn config(&self) -> &RedundancySpecConfig {
        &self.config
    }

    pub fn active_deck(&self) -> DeckRole {
        self.active_deck
    }

    pub fn phase(&self) -> EnginePhase {
        self.phase
    }

    pub fn mute_state(&self) -> MuteState {
        self.mute_state
    }

    pub fn deck_health(&self, deck: DeckRole) -> DeckHealth {
        match deck {
            DeckRole::Primary => self.primary_tracker.health,
            DeckRole::Standby => self.standby_tracker.health,
        }
    }

    pub fn pending_manual_target(&self) -> Option<DeckRole> {
        self.pending_manual_target
    }

    pub fn audit_records(&self) -> &[SwitchAuditRecord] {
        &self.audit_records
    }

    pub fn current_gains(&self) -> FadeGains {
        let mute_factor = match self.mute_state {
            MuteState::Unmuted => 1.0,
            MuteState::Muted => 0.0,
            MuteState::FadingToMute => {
                match compute_mute_gain(self.mute_progress, self.config.fade_curve, true) {
                    Ok(value) => value,
                    Err(_) => 0.0,
                }
            }
            MuteState::FadingFromMute => {
                match compute_mute_gain(self.mute_progress, self.config.fade_curve, false) {
                    Ok(value) => value,
                    Err(_) => 1.0,
                }
            }
        };

        let base = if self.phase == EnginePhase::Crossfading {
            let pair =
                match compute_crossfade_gains(self.crossfade_progress, self.config.fade_curve) {
                    Ok(value) => value,
                    Err(_) => FadeGains {
                        primary_gain: 1.0,
                        standby_gain: 0.0,
                    },
                };
            match (self.transition_from, self.transition_target) {
                (DeckRole::Primary, DeckRole::Standby) => pair,
                (DeckRole::Standby, DeckRole::Primary) => FadeGains {
                    primary_gain: pair.standby_gain,
                    standby_gain: pair.primary_gain,
                },
                (DeckRole::Primary, DeckRole::Primary) => FadeGains {
                    primary_gain: 1.0,
                    standby_gain: 0.0,
                },
                (DeckRole::Standby, DeckRole::Standby) => FadeGains {
                    primary_gain: 0.0,
                    standby_gain: 1.0,
                },
            }
        } else if self.phase == EnginePhase::EmergencyMuted {
            FadeGains {
                primary_gain: 0.0,
                standby_gain: 0.0,
            }
        } else {
            match self.active_deck {
                DeckRole::Primary => FadeGains {
                    primary_gain: 1.0,
                    standby_gain: 0.0,
                },
                DeckRole::Standby => FadeGains {
                    primary_gain: 0.0,
                    standby_gain: 1.0,
                },
            }
        };

        FadeGains {
            primary_gain: base.primary_gain * mute_factor,
            standby_gain: base.standby_gain * mute_factor,
        }
    }

    pub fn ingest_probe(
        &mut self,
        frame: ContinuityProbeFrame,
        frame_samples: u32,
    ) -> Result<Option<SwitchDecision>, BackingRedundancyError> {
        let eval = match frame.deck {
            DeckRole::Primary => {
                self.primary_tracker
                    .evaluate(frame, frame_samples, &self.config)?
            }
            DeckRole::Standby => {
                self.standby_tracker
                    .evaluate(frame, frame_samples, &self.config)?
            }
        };

        let primary_lost = self.primary_tracker.health == DeckHealth::Offline;
        let standby_lost = self.standby_tracker.health == DeckHealth::Offline;

        if primary_lost && standby_lost {
            self.phase = EnginePhase::EmergencyMuted;
            self.mute_state = MuteState::FadingToMute;
            self.mute_progress = 0.0;
            self.record_audit(
                self.active_deck,
                self.active_deck,
                SwitchReason::EmergencyMute,
                frame.sample_index,
            );
            return Err(BackingRedundancyError::BothDecksLost);
        }

        if frame.deck == self.active_deck && eval.status == ContinuityStatus::Lost {
            let target = frame.deck.opposite();
            let reason = if eval.drift_exceeded {
                SwitchReason::ClockDriftFault
            } else if !eval.pilot_present {
                SwitchReason::PilotToneLost
            } else {
                SwitchReason::SignalDropout
            };

            return match self.config.switch_policy {
                SwitchPolicy::LockedPrimary if self.active_deck == DeckRole::Primary => {
                    Err(BackingRedundancyError::SwitchLocked)
                }
                SwitchPolicy::ManualConfirm => {
                    self.pending_manual_target = Some(target);
                    Ok(Some(SwitchDecision {
                        from_deck: self.active_deck,
                        to_deck: target,
                        reason,
                        requires_confirmation: true,
                        at_sample: frame.sample_index,
                    }))
                }
                _ => {
                    self.begin_crossfade(target, reason, frame.sample_index)?;
                    Ok(Some(SwitchDecision {
                        from_deck: frame.deck,
                        to_deck: target,
                        reason,
                        requires_confirmation: false,
                        at_sample: frame.sample_index,
                    }))
                }
            };
        }

        if self.phase == EnginePhase::EmergencyMuted && (!primary_lost || !standby_lost) {
            let recover_deck = if !primary_lost {
                DeckRole::Primary
            } else {
                DeckRole::Standby
            };
            self.active_deck = recover_deck;
            self.phase = if recover_deck == DeckRole::Primary {
                EnginePhase::Normal
            } else {
                EnginePhase::StandbyActive
            };
            self.mute_state = MuteState::FadingFromMute;
            self.mute_progress = 0.0;
        }

        Ok(None)
    }

    pub fn request_manual_switch(
        &mut self,
        target: DeckRole,
        sample_index: u64,
    ) -> Result<SwitchDecision, BackingRedundancyError> {
        if self.config.switch_policy == SwitchPolicy::LockedPrimary && target == DeckRole::Standby {
            return Err(BackingRedundancyError::SwitchLocked);
        }
        if target == self.active_deck && self.phase != EnginePhase::Crossfading {
            return Err(BackingRedundancyError::InvalidStateTransition {
                from: self.active_deck.label(),
                to: target.label(),
            });
        }
        if self.deck_health(target) == DeckHealth::Offline {
            return Err(BackingRedundancyError::StandbyUnavailable);
        }
        let from_deck = self.active_deck;
        let reason = if target == DeckRole::Primary {
            SwitchReason::PrimaryRestored
        } else {
            SwitchReason::ManualCommand
        };
        self.pending_manual_target = None;
        self.begin_crossfade(target, reason, sample_index)?;
        Ok(SwitchDecision {
            from_deck,
            to_deck: target,
            reason,
            requires_confirmation: false,
            at_sample: sample_index,
        })
    }

    pub fn confirm_pending_switch(
        &mut self,
        sample_index: u64,
    ) -> Result<SwitchDecision, BackingRedundancyError> {
        let Some(target) = self.pending_manual_target.take() else {
            return Err(BackingRedundancyError::InvalidStateTransition {
                from: self.phase.label(),
                to: "待确认目标",
            });
        };
        self.request_manual_switch(target, sample_index)
    }

    pub fn trigger_mute_fade(
        &mut self,
        mute: bool,
        sample_index: u64,
    ) -> Result<(), BackingRedundancyError> {
        if mute {
            if self.mute_state == MuteState::Muted {
                return Ok(());
            }
            self.mute_state = MuteState::FadingToMute;
            self.mute_progress = 0.0;
            self.record_audit(
                self.active_deck,
                self.active_deck,
                SwitchReason::EmergencyMute,
                sample_index,
            );
        } else {
            if self.phase == EnginePhase::EmergencyMuted {
                return Err(BackingRedundancyError::BothDecksLost);
            }
            if self.mute_state == MuteState::Unmuted {
                return Ok(());
            }
            self.mute_state = MuteState::FadingFromMute;
            self.mute_progress = 0.0;
        }
        Ok(())
    }

    pub fn advance_samples(&mut self, samples: u32) -> Result<(), BackingRedundancyError> {
        if self.phase == EnginePhase::Crossfading {
            let total = f64::from(self.config.crossfade_samples().max(1));
            self.crossfade_progress =
                (self.crossfade_progress + f64::from(samples) / total).min(1.0);
            if self.crossfade_progress >= 1.0 - EPSILON {
                self.crossfade_progress = 1.0;
                self.active_deck = self.transition_target;
                self.transition_from = self.active_deck;
                self.phase = match self.active_deck {
                    DeckRole::Primary => EnginePhase::Normal,
                    DeckRole::Standby => EnginePhase::StandbyActive,
                };
            }
        }

        match self.mute_state {
            MuteState::FadingToMute => {
                let total = f64::from(self.config.mute_fade_samples().max(1));
                self.mute_progress = (self.mute_progress + f64::from(samples) / total).min(1.0);
                if self.mute_progress >= 1.0 - EPSILON {
                    self.mute_progress = 1.0;
                    self.mute_state = MuteState::Muted;
                }
            }
            MuteState::FadingFromMute => {
                let total = f64::from(self.config.mute_fade_samples().max(1));
                self.mute_progress = (self.mute_progress + f64::from(samples) / total).min(1.0);
                if self.mute_progress >= 1.0 - EPSILON {
                    self.mute_progress = 1.0;
                    self.mute_state = MuteState::Unmuted;
                }
            }
            MuteState::Unmuted | MuteState::Muted => {}
        }

        Ok(())
    }

    pub fn sync_alignment_delta(
        &self,
        primary_sample: u64,
        standby_sample: u64,
    ) -> Result<SyncAlignmentReport, BackingRedundancyError> {
        let standby_leads = standby_sample > primary_sample;
        let abs_diff = primary_sample.abs_diff(standby_sample);
        let drift_samples = saturate_u64_to_u32(abs_diff);
        let within_budget = drift_samples <= self.config.max_sync_drift_samples;
        let report = SyncAlignmentReport {
            primary_sample,
            standby_sample,
            drift_samples,
            standby_leads,
            within_budget,
        };
        if !within_budget {
            return Err(BackingRedundancyError::ClockDriftExceeded {
                drift_samples,
                max_allowed: self.config.max_sync_drift_samples,
            });
        }
        Ok(report)
    }

    fn begin_crossfade(
        &mut self,
        target: DeckRole,
        reason: SwitchReason,
        sample_index: u64,
    ) -> Result<(), BackingRedundancyError> {
        if self.deck_health(target) == DeckHealth::Offline {
            return Err(BackingRedundancyError::StandbyUnavailable);
        }
        self.transition_from = self.active_deck;
        self.transition_target = target;
        self.phase = EnginePhase::Crossfading;
        self.crossfade_progress = 0.0;
        self.record_audit(self.transition_from, target, reason, sample_index);
        Ok(())
    }

    fn record_audit(
        &mut self,
        from_deck: DeckRole,
        to_deck: DeckRole,
        reason: SwitchReason,
        at_sample: u64,
    ) {
        self.audit_sequence = self.audit_sequence.saturating_add(1);
        if self.audit_records.len() >= MAX_AUDIT_RECORDS {
            self.audit_records.remove(0);
        }
        self.audit_records.push(SwitchAuditRecord {
            sequence: self.audit_sequence,
            from_deck,
            to_deck,
            reason,
            at_sample,
        });
    }
}

pub fn compute_crossfade_gains(
    progress: f64,
    curve: FadeCurve,
) -> Result<FadeGains, BackingRedundancyError> {
    if !progress.is_finite() {
        return Err(BackingRedundancyError::InvalidSignalSample {
            field: "淡化进度"
        });
    }
    let t = progress.clamp(0.0, 1.0);
    let (outgoing, incoming) = match curve {
        FadeCurve::EqualPower => {
            let theta = t * std::f64::consts::FRAC_PI_2;
            (theta.cos(), theta.sin())
        }
        FadeCurve::Linear => (1.0 - t, t),
        FadeCurve::SCurve => {
            let shaped = t * t * (3.0 - 2.0 * t);
            (1.0 - shaped, shaped)
        }
    };
    Ok(FadeGains {
        primary_gain: outgoing,
        standby_gain: incoming,
    })
}

pub fn compute_mute_gain(
    progress: f64,
    curve: FadeCurve,
    fading_to_mute: bool,
) -> Result<f64, BackingRedundancyError> {
    let gains = compute_crossfade_gains(progress, curve)?;
    Ok(if fading_to_mute {
        gains.primary_gain
    } else {
        gains.standby_gain
    })
}

pub fn encode_config_line(config: &RedundancySpecConfig) -> Result<String, BackingRedundancyError> {
    config.validate()?;
    Ok(format!(
        "{}|{}|{}|{}|{:.3}|{:.3}|{}|{}|{:.3}|{:.3}|{:.3}|{}",
        CONFIG_SCHEMA_TAG,
        config.track_id,
        config.sample_rate_hz,
        config.channel_count,
        config.crossfade_ms,
        config.mute_fade_ms,
        config.fade_curve.code(),
        config.max_sync_drift_samples,
        config.pilot_freq_hz,
        config.pilot_threshold_dbfs,
        config.continuity_hold_ms,
        config.switch_policy.code(),
    ))
}

pub fn decode_config_line(line: &str) -> Result<RedundancySpecConfig, BackingRedundancyError> {
    let parts: Vec<&str> = line.trim().split('|').collect();
    if parts.len() != 12 {
        return Err(BackingRedundancyError::InvalidCodecFormat {
            detail: "字段数量不符合规范要求",
        });
    }
    if parts[0] != CONFIG_SCHEMA_TAG {
        return Err(BackingRedundancyError::InvalidCodecFormat {
            detail: "协议版本标识不匹配",
        });
    }
    let sample_rate_hz =
        parts[2]
            .parse::<u32>()
            .map_err(|_| BackingRedundancyError::InvalidCodecFormat {
                detail: "采样率解析失败",
            })?;
    let channel_count =
        parts[3]
            .parse::<u16>()
            .map_err(|_| BackingRedundancyError::InvalidCodecFormat {
                detail: "通道数解析失败",
            })?;
    let crossfade_ms =
        parts[4]
            .parse::<f64>()
            .map_err(|_| BackingRedundancyError::InvalidCodecFormat {
                detail: "交叉淡化时长解析失败",
            })?;
    let mute_fade_ms =
        parts[5]
            .parse::<f64>()
            .map_err(|_| BackingRedundancyError::InvalidCodecFormat {
                detail: "静音淡化时长解析失败",
            })?;
    let fade_curve = FadeCurve::from_code(parts[6])?;
    let max_sync_drift_samples =
        parts[7]
            .parse::<u32>()
            .map_err(|_| BackingRedundancyError::InvalidCodecFormat {
                detail: "同步漂移阈值解析失败",
            })?;
    let pilot_freq_hz =
        parts[8]
            .parse::<f64>()
            .map_err(|_| BackingRedundancyError::InvalidCodecFormat {
                detail: "导频频率解析失败",
            })?;
    let pilot_threshold_dbfs =
        parts[9]
            .parse::<f64>()
            .map_err(|_| BackingRedundancyError::InvalidCodecFormat {
                detail: "导频门限解析失败",
            })?;
    let continuity_hold_ms =
        parts[10]
            .parse::<f64>()
            .map_err(|_| BackingRedundancyError::InvalidCodecFormat {
                detail: "导通保持时长解析失败",
            })?;
    let switch_policy = SwitchPolicy::from_code(parts[11])?;

    let config = RedundancySpecConfig {
        track_id: parts[1].to_owned(),
        sample_rate_hz,
        channel_count,
        crossfade_ms,
        mute_fade_ms,
        fade_curve,
        max_sync_drift_samples,
        pilot_freq_hz,
        pilot_threshold_dbfs,
        continuity_hold_ms,
        switch_policy,
    };
    config.validate()?;
    Ok(config)
}

fn validate_track_id(track_id: &str) -> Result<(), BackingRedundancyError> {
    if track_id.is_empty() {
        return Err(BackingRedundancyError::InvalidTrackId {
            reason: "标识不能为空",
        });
    }
    if track_id.len() > MAX_TRACK_ID_LEN {
        return Err(BackingRedundancyError::InvalidTrackId {
            reason: "标识长度超过 64 字节上限",
        });
    }
    if track_id.contains('|') || track_id.chars().any(char::is_whitespace) {
        return Err(BackingRedundancyError::InvalidTrackId {
            reason: "标识不能包含竖线或空白字符",
        });
    }
    Ok(())
}

fn saturate_u64_to_u32(value: u64) -> u32 {
    match u32::try_from(value) {
        Ok(converted) => converted,
        Err(_) => u32::MAX,
    }
}

fn ms_to_samples(duration_ms: f64, sample_rate_hz: u32) -> u32 {
    let raw = (duration_ms * f64::from(sample_rate_hz) / 1000.0).round();
    if raw <= 1.0 {
        1
    } else if raw >= f64::from(u32::MAX) {
        u32::MAX
    } else {
        raw as u32
    }
}

#[cfg(test)]
mod tests;
