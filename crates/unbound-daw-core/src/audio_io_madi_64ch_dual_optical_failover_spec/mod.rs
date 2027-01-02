use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const MAX_MADI_CHANNELS_48K: u8 = 64;
const MAX_MADI_CHANNELS_96K: u8 = 32;
const MAX_MADI_CHANNELS_192K: u8 = 16;
const MIN_OPTICAL_POWER_DBM: f64 = -45.0;
const MAX_OPTICAL_POWER_DBM: f64 = 5.0;
const DEFAULT_HOLDOVER_WINDOW_MS: u32 = 2000;
const MAX_EVENT_HISTORY: usize = 256;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum OpticalLinkRole {
    Primary,
    Secondary,
}

impl OpticalLinkRole {
    pub fn standby(self) -> Self {
        match self {
            Self::Primary => Self::Secondary,
            Self::Secondary => Self::Primary,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Primary => "主光纤",
            Self::Secondary => "备光纤",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MadiFrameMode {
    Ch64At48k,
    Ch32At96k,
    Ch16At192k,
}

impl MadiFrameMode {
    pub fn max_channels(self) -> u8 {
        match self {
            Self::Ch64At48k => MAX_MADI_CHANNELS_48K,
            Self::Ch32At96k => MAX_MADI_CHANNELS_96K,
            Self::Ch16At192k => MAX_MADI_CHANNELS_192K,
        }
    }

    pub fn smux_factor(self) -> u8 {
        match self {
            Self::Ch64At48k => 1,
            Self::Ch32At96k => 2,
            Self::Ch16At192k => 4,
        }
    }

    pub fn supports_sample_rate(self, sample_rate_hz: u32) -> bool {
        match self {
            Self::Ch64At48k => sample_rate_hz == 44_100 || sample_rate_hz == 48_000,
            Self::Ch32At96k => sample_rate_hz == 88_200 || sample_rate_hz == 96_000,
            Self::Ch16At192k => sample_rate_hz == 176_400 || sample_rate_hz == 192_000,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum OpticalSignalState {
    Locked,
    Degraded,
    LossOfSignal,
    SyncError,
    ClockUnlocked,
}

impl OpticalSignalState {
    pub fn is_clock_locked(self) -> bool {
        matches!(self, Self::Locked | Self::Degraded)
    }

    pub fn is_usable(self) -> bool {
        matches!(self, Self::Locked | Self::Degraded)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ClockSourceMode {
    Internal,
    WordClock,
    MadiPrimary,
    MadiSecondary,
    PtpGrandmaster,
}

impl ClockSourceMode {
    pub fn from_optical_link(role: OpticalLinkRole) -> Self {
        match role {
            OpticalLinkRole::Primary => Self::MadiPrimary,
            OpticalLinkRole::Secondary => Self::MadiSecondary,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FailoverReason {
    LossOfSignal,
    BerThresholdExceeded,
    OpticalPowerDropExceeded,
    FrameSlipSpike,
    JitterExceeded,
    ClockUnlocked,
    SampleRateMismatch,
    ManualOverride,
    LinkRecoveryRevert,
}

impl FailoverReason {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::LossOfSignal => "光信号丢失",
            Self::BerThresholdExceeded => "误码率超限",
            Self::OpticalPowerDropExceeded => "光功率跌落超限",
            Self::FrameSlipSpike => "帧滑移激增",
            Self::JitterExceeded => "时钟抖动超限",
            Self::ClockUnlocked => "时钟失锁",
            Self::SampleRateMismatch => "采样率不匹配",
            Self::ManualOverride => "人工强制切换",
            Self::LinkRecoveryRevert => "主链路恢复回切",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ProtectionAction {
    HoldCurrentLink,
    SwitchToStandby,
    MuteAndHoldoff,
    LockInternalFallback,
    RecoverToPrimary,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ClockProtectionState {
    Normal,
    Warning,
    Holdover,
    MutedSafe,
    FallbackInternal,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MadiSpecError {
    InvalidChannelIndex {
        channel: u8,
        max_channels: u8,
    },
    InvalidActiveChannels {
        active: u8,
        max_channels: u8,
    },
    InvalidThreshold {
        field: &'static str,
        reason: &'static str,
    },
    InvalidSampleRate {
        sample_rate_hz: u32,
        mode: MadiFrameMode,
    },
    InvalidOpticalPower {
        power_dbm: i32,
    },
    DuplicatePhysicalSlot {
        slot: u8,
    },
    EmptyReasonDetail,
}

impl fmt::Display for MadiSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidChannelIndex {
                channel,
                max_channels,
            } => write!(
                f,
                "逻辑通道编号无效：{channel}，有效范围为 1..={max_channels}"
            ),
            Self::InvalidActiveChannels {
                active,
                max_channels,
            } => write!(
                f,
                "启用通道数无效：{active}，当前帧模式上限为 {max_channels}"
            ),
            Self::InvalidThreshold { field, reason } => {
                write!(f, "参数 {field} 配置无效：{reason}")
            }
            Self::InvalidSampleRate {
                sample_rate_hz,
                mode,
            } => write!(f, "采样率 {sample_rate_hz}Hz 与当前帧模式 {mode:?} 不兼容"),
            Self::InvalidOpticalPower { power_dbm } => {
                write!(f, "光功率读数超出物理量程：{power_dbm}dBm")
            }
            Self::DuplicatePhysicalSlot { slot } => {
                write!(f, "物理通道槽位重复映射：槽位 {slot}")
            }
            Self::EmptyReasonDetail => write!(f, "手动切换原因说明不能为空"),
        }
    }
}

impl std::error::Error for MadiSpecError {}

#[derive(Debug, Clone, PartialEq)]
pub struct FailoverPolicyConfig {
    pub frame_mode: MadiFrameMode,
    pub active_channels: u8,
    pub max_ber_ppm: f64,
    pub max_jitter_ns: f64,
    pub max_clock_drift_ppm: f64,
    pub max_optical_power_drop_db: f64,
    pub max_frame_slips_per_sec: u32,
    pub min_switch_holdoff_ms: u32,
    pub recovery_stable_ms: u32,
    pub holdover_window_ms: u32,
    pub crossfade_samples: u32,
    pub auto_revert_enabled: bool,
}

impl Default for FailoverPolicyConfig {
    fn default() -> Self {
        Self {
            frame_mode: MadiFrameMode::Ch64At48k,
            active_channels: MAX_MADI_CHANNELS_48K,
            max_ber_ppm: 10.0,
            max_jitter_ns: 20.0,
            max_clock_drift_ppm: 50.0,
            max_optical_power_drop_db: 6.0,
            max_frame_slips_per_sec: 2,
            min_switch_holdoff_ms: 150,
            recovery_stable_ms: 5000,
            holdover_window_ms: DEFAULT_HOLDOVER_WINDOW_MS,
            crossfade_samples: 64,
            auto_revert_enabled: true,
        }
    }
}

impl FailoverPolicyConfig {
    pub fn validate(&self) -> Result<(), MadiSpecError> {
        let max_ch = self.frame_mode.max_channels();
        if self.active_channels == 0 || self.active_channels > max_ch {
            return Err(MadiSpecError::InvalidActiveChannels {
                active: self.active_channels,
                max_channels: max_ch,
            });
        }
        validate_positive_range(self.max_ber_ppm, 1000.0, "max_ber_ppm")?;
        validate_positive_range(self.max_jitter_ns, 500.0, "max_jitter_ns")?;
        validate_positive_range(self.max_clock_drift_ppm, 200.0, "max_clock_drift_ppm")?;
        validate_positive_range(
            self.max_optical_power_drop_db,
            30.0,
            "max_optical_power_drop_db",
        )?;
        if self.crossfade_samples == 0 || self.crossfade_samples > 4096 {
            return Err(MadiSpecError::InvalidThreshold {
                field: "crossfade_samples",
                reason: "必须位于 1..=4096 采样点范围内",
            });
        }
        if self.holdover_window_ms == 0 || self.holdover_window_ms > 60_000 {
            return Err(MadiSpecError::InvalidThreshold {
                field: "holdover_window_ms",
                reason: "必须位于 1..=60000 毫秒范围内",
            });
        }
        if self.recovery_stable_ms < self.min_switch_holdoff_ms {
            return Err(MadiSpecError::InvalidThreshold {
                field: "recovery_stable_ms",
                reason: "恢复稳定确认时间不得小于最小切换防抖时间",
            });
        }
        Ok(())
    }
}

fn validate_positive_range(
    value: f64,
    upper: f64,
    field: &'static str,
) -> Result<(), MadiSpecError> {
    if !value.is_finite() || value <= 0.0 || value > upper {
        return Err(MadiSpecError::InvalidThreshold {
            field,
            reason: "必须为有限正数且不超过安全上限",
        });
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelRouteEntry {
    pub logical_channel: u8,
    pub physical_slot: u8,
    pub primary_enabled: bool,
    pub secondary_enabled: bool,
    pub mute_on_unlock: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct OpticalLinkTelemetry {
    pub role: OpticalLinkRole,
    pub signal_state: OpticalSignalState,
    pub optical_power_dbm: f64,
    pub baseline_power_dbm: f64,
    pub ber_ppm: f64,
    pub jitter_ns: f64,
    pub clock_drift_ppm: f64,
    pub frame_slips_per_sec: u32,
    pub crc_error_count: u64,
    pub sample_rate_hz: u32,
    pub consecutive_stable_ms: u32,
}

impl OpticalLinkTelemetry {
    pub fn validate(&self, mode: MadiFrameMode) -> Result<(), MadiSpecError> {
        if !self.optical_power_dbm.is_finite()
            || self.optical_power_dbm < MIN_OPTICAL_POWER_DBM
            || self.optical_power_dbm > MAX_OPTICAL_POWER_DBM
        {
            return Err(MadiSpecError::InvalidOpticalPower {
                power_dbm: self.optical_power_dbm.round() as i32,
            });
        }
        if !self.baseline_power_dbm.is_finite()
            || self.baseline_power_dbm < MIN_OPTICAL_POWER_DBM
            || self.baseline_power_dbm > MAX_OPTICAL_POWER_DBM
        {
            return Err(MadiSpecError::InvalidOpticalPower {
                power_dbm: self.baseline_power_dbm.round() as i32,
            });
        }
        if !self.ber_ppm.is_finite() || self.ber_ppm < 0.0 {
            return Err(MadiSpecError::InvalidThreshold {
                field: "ber_ppm",
                reason: "误码率必须为非负有限值",
            });
        }
        if !self.jitter_ns.is_finite() || self.jitter_ns < 0.0 {
            return Err(MadiSpecError::InvalidThreshold {
                field: "jitter_ns",
                reason: "抖动值必须为非负有限值",
            });
        }
        if !self.clock_drift_ppm.is_finite() {
            return Err(MadiSpecError::InvalidThreshold {
                field: "clock_drift_ppm",
                reason: "时钟频偏必须为有限值",
            });
        }
        if !mode.supports_sample_rate(self.sample_rate_hz) {
            return Err(MadiSpecError::InvalidSampleRate {
                sample_rate_hz: self.sample_rate_hz,
                mode,
            });
        }
        Ok(())
    }

    pub fn nominal(role: OpticalLinkRole, sample_rate_hz: u32) -> Self {
        Self {
            role,
            signal_state: OpticalSignalState::Locked,
            optical_power_dbm: -14.0,
            baseline_power_dbm: -14.0,
            ber_ppm: 0.1,
            jitter_ns: 2.5,
            clock_drift_ppm: 1.2,
            frame_slips_per_sec: 0,
            crc_error_count: 0,
            sample_rate_hz,
            consecutive_stable_ms: 10_000,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LinkHealthSnapshot {
    pub role: OpticalLinkRole,
    pub health_score: f64,
    pub power_drop_db: f64,
    pub is_healthy: bool,
    pub is_clock_locked: bool,
    pub primary_reason: Option<FailoverReason>,
    pub issues: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FailoverEvent {
    pub sequence: u64,
    pub timestamp_ms: u64,
    pub from_link: OpticalLinkRole,
    pub to_link: OpticalLinkRole,
    pub reason: FailoverReason,
    pub action: ProtectionAction,
    pub crossfade_samples: u32,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FailoverDecision {
    pub action: ProtectionAction,
    pub active_link: OpticalLinkRole,
    pub clock_source: ClockSourceMode,
    pub clock_state: ClockProtectionState,
    pub crossfade_samples: u32,
    pub output_muted: bool,
    pub switched: bool,
    pub reason: Option<FailoverReason>,
    pub active_health: LinkHealthSnapshot,
    pub standby_health: LinkHealthSnapshot,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MadiAuditReport {
    pub timestamp_ms: u64,
    pub frame_mode: MadiFrameMode,
    pub active_channels: u8,
    pub active_link: OpticalLinkRole,
    pub clock_source: ClockSourceMode,
    pub clock_state: ClockProtectionState,
    pub output_muted: bool,
    pub switch_count: u64,
    pub unlock_count: u64,
    pub muted_channel_count: usize,
    pub mapped_channel_count: usize,
    pub recent_event_count: usize,
}

pub struct DualOpticalFailoverController {
    policy: FailoverPolicyConfig,
    active_link: OpticalLinkRole,
    clock_source: ClockSourceMode,
    clock_state: ClockProtectionState,
    output_muted: bool,
    last_switch_ms: Option<u64>,
    holdover_started_ms: Option<u64>,
    switch_count: u64,
    unlock_count: u64,
    next_event_seq: u64,
    channel_routes: BTreeMap<u8, ChannelRouteEntry>,
    muted_channels: BTreeSet<u8>,
    events: Vec<FailoverEvent>,
}

impl DualOpticalFailoverController {
    pub fn new(policy: FailoverPolicyConfig) -> Result<Self, MadiSpecError> {
        policy.validate()?;
        Ok(Self {
            policy,
            active_link: OpticalLinkRole::Primary,
            clock_source: ClockSourceMode::MadiPrimary,
            clock_state: ClockProtectionState::Normal,
            output_muted: false,
            last_switch_ms: None,
            holdover_started_ms: None,
            switch_count: 0,
            unlock_count: 0,
            next_event_seq: 1,
            channel_routes: BTreeMap::new(),
            muted_channels: BTreeSet::new(),
            events: Vec::new(),
        })
    }

    pub fn policy(&self) -> &FailoverPolicyConfig {
        &self.policy
    }

    pub fn active_link(&self) -> OpticalLinkRole {
        self.active_link
    }

    pub fn clock_source(&self) -> ClockSourceMode {
        self.clock_source
    }

    pub fn clock_state(&self) -> ClockProtectionState {
        self.clock_state
    }

    pub fn is_output_muted(&self) -> bool {
        self.output_muted
    }

    pub fn switch_count(&self) -> u64 {
        self.switch_count
    }

    pub fn unlock_count(&self) -> u64 {
        self.unlock_count
    }

    pub fn muted_channels(&self) -> &BTreeSet<u8> {
        &self.muted_channels
    }

    pub fn channel_routes(&self) -> &BTreeMap<u8, ChannelRouteEntry> {
        &self.channel_routes
    }

    pub fn events(&self) -> &[FailoverEvent] {
        &self.events
    }

    pub fn configure_default_routes(&mut self) -> Result<(), MadiSpecError> {
        self.channel_routes.clear();
        for ch in 1..=self.policy.active_channels {
            self.channel_routes.insert(
                ch,
                ChannelRouteEntry {
                    logical_channel: ch,
                    physical_slot: ch,
                    primary_enabled: true,
                    secondary_enabled: true,
                    mute_on_unlock: true,
                },
            );
        }
        Ok(())
    }

    pub fn upsert_channel_route(&mut self, entry: ChannelRouteEntry) -> Result<(), MadiSpecError> {
        let max_ch = self.policy.frame_mode.max_channels();
        if entry.logical_channel == 0 || entry.logical_channel > max_ch {
            return Err(MadiSpecError::InvalidChannelIndex {
                channel: entry.logical_channel,
                max_channels: max_ch,
            });
        }
        if entry.physical_slot == 0 || entry.physical_slot > max_ch {
            return Err(MadiSpecError::InvalidChannelIndex {
                channel: entry.physical_slot,
                max_channels: max_ch,
            });
        }
        for (existing_ch, existing) in &self.channel_routes {
            if *existing_ch != entry.logical_channel
                && existing.physical_slot == entry.physical_slot
            {
                return Err(MadiSpecError::DuplicatePhysicalSlot {
                    slot: entry.physical_slot,
                });
            }
        }
        self.channel_routes.insert(entry.logical_channel, entry);
        Ok(())
    }

    pub fn set_channel_muted(
        &mut self,
        logical_channel: u8,
        muted: bool,
    ) -> Result<(), MadiSpecError> {
        let max_ch = self.policy.frame_mode.max_channels();
        if logical_channel == 0 || logical_channel > max_ch {
            return Err(MadiSpecError::InvalidChannelIndex {
                channel: logical_channel,
                max_channels: max_ch,
            });
        }
        if muted {
            self.muted_channels.insert(logical_channel);
        } else {
            self.muted_channels.remove(&logical_channel);
        }
        Ok(())
    }

    pub fn evaluate_link(
        &self,
        telemetry: &OpticalLinkTelemetry,
    ) -> Result<LinkHealthSnapshot, MadiSpecError> {
        telemetry.validate(self.policy.frame_mode)?;
        let power_drop_db = (telemetry.baseline_power_dbm - telemetry.optical_power_dbm).max(0.0);
        let mut score = 100.0_f64;
        let mut issues = Vec::new();
        let mut primary_reason = None;

        if telemetry.signal_state == OpticalSignalState::LossOfSignal {
            score = 0.0;
            primary_reason = Some(FailoverReason::LossOfSignal);
            issues.push(String::from("光信号丢失"));
        } else if telemetry.signal_state == OpticalSignalState::ClockUnlocked {
            score -= 80.0;
            primary_reason = Some(FailoverReason::ClockUnlocked);
            issues.push(String::from("时钟失锁"));
        } else if telemetry.signal_state == OpticalSignalState::SyncError {
            score -= 65.0;
            primary_reason = Some(FailoverReason::FrameSlipSpike);
            issues.push(String::from("帧同步错误"));
        } else if telemetry.signal_state == OpticalSignalState::Degraded {
            score -= 20.0;
            issues.push(String::from("光信号质量劣化"));
        }

        if power_drop_db > self.policy.max_optical_power_drop_db {
            score -= 35.0;
            if primary_reason.is_none() {
                primary_reason = Some(FailoverReason::OpticalPowerDropExceeded);
            }
            issues.push(format!(
                "光功率跌落 {power_drop_db:.2}dB 超过阈值 {:.2}dB",
                self.policy.max_optical_power_drop_db
            ));
        }

        if telemetry.ber_ppm > self.policy.max_ber_ppm {
            score -= 40.0;
            if primary_reason.is_none() {
                primary_reason = Some(FailoverReason::BerThresholdExceeded);
            }
            issues.push(format!(
                "误码率 {:.2}ppm 超过阈值 {:.2}ppm",
                telemetry.ber_ppm, self.policy.max_ber_ppm
            ));
        }

        if telemetry.jitter_ns > self.policy.max_jitter_ns {
            score -= 25.0;
            if primary_reason.is_none() {
                primary_reason = Some(FailoverReason::JitterExceeded);
            }
            issues.push(format!(
                "时钟抖动 {:.2}ns 超过阈值 {:.2}ns",
                telemetry.jitter_ns, self.policy.max_jitter_ns
            ));
        }

        let abs_drift = telemetry.clock_drift_ppm.abs();
        if abs_drift > self.policy.max_clock_drift_ppm {
            score -= 45.0;
            if primary_reason.is_none() {
                primary_reason = Some(FailoverReason::ClockUnlocked);
            }
            issues.push(format!(
                "时钟频偏 {abs_drift:.2}ppm 超过阈值 {:.2}ppm",
                self.policy.max_clock_drift_ppm
            ));
        }

        if telemetry.frame_slips_per_sec > self.policy.max_frame_slips_per_sec {
            score -= 35.0;
            if primary_reason.is_none() {
                primary_reason = Some(FailoverReason::FrameSlipSpike);
            }
            issues.push(format!(
                "每秒帧滑移 {} 次超过上限 {} 次",
                telemetry.frame_slips_per_sec, self.policy.max_frame_slips_per_sec
            ));
        }

        let clamped_score = score.clamp(0.0, 100.0);
        let is_clock_locked = telemetry.signal_state.is_clock_locked()
            && abs_drift <= self.policy.max_clock_drift_ppm;
        let is_healthy = telemetry.signal_state.is_usable()
            && is_clock_locked
            && power_drop_db <= self.policy.max_optical_power_drop_db
            && telemetry.ber_ppm <= self.policy.max_ber_ppm
            && telemetry.jitter_ns <= self.policy.max_jitter_ns
            && telemetry.frame_slips_per_sec <= self.policy.max_frame_slips_per_sec;

        Ok(LinkHealthSnapshot {
            role: telemetry.role,
            health_score: clamped_score,
            power_drop_db,
            is_healthy,
            is_clock_locked,
            primary_reason,
            issues,
        })
    }

    pub fn evaluate_links(
        &self,
        primary: &OpticalLinkTelemetry,
        secondary: &OpticalLinkTelemetry,
    ) -> Result<(LinkHealthSnapshot, LinkHealthSnapshot), MadiSpecError> {
        let p = self.evaluate_link(primary)?;
        let s = self.evaluate_link(secondary)?;
        Ok((p, s))
    }

    fn can_switch_now(&self, timestamp_ms: u64) -> bool {
        match self.last_switch_ms {
            None => true,
            Some(prev) => {
                timestamp_ms.saturating_sub(prev) >= u64::from(self.policy.min_switch_holdoff_ms)
            }
        }
    }

    fn apply_unlock_channel_mutes(&mut self) {
        let to_mute: Vec<u8> = self
            .channel_routes
            .iter()
            .filter(|(_, entry)| entry.mute_on_unlock)
            .map(|(ch, _)| *ch)
            .collect();
        for ch in to_mute {
            self.muted_channels.insert(ch);
        }
    }

    fn clear_unlock_channel_mutes(&mut self) {
        let to_unmute: Vec<u8> = self
            .channel_routes
            .iter()
            .filter(|(_, entry)| entry.mute_on_unlock)
            .map(|(ch, _)| *ch)
            .collect();
        for ch in to_unmute {
            self.muted_channels.remove(&ch);
        }
    }

    fn record_event(
        &mut self,
        timestamp_ms: u64,
        from_link: OpticalLinkRole,
        to_link: OpticalLinkRole,
        reason: FailoverReason,
        action: ProtectionAction,
        detail: String,
    ) {
        let seq = self.next_event_seq;
        self.next_event_seq = self.next_event_seq.saturating_add(1);
        if self.events.len() >= MAX_EVENT_HISTORY {
            self.events.remove(0);
        }
        self.events.push(FailoverEvent {
            sequence: seq,
            timestamp_ms,
            from_link,
            to_link,
            reason,
            action,
            crossfade_samples: self.policy.crossfade_samples,
            detail,
        });
    }

    pub fn step(
        &mut self,
        timestamp_ms: u64,
        primary: &OpticalLinkTelemetry,
        secondary: &OpticalLinkTelemetry,
    ) -> Result<FailoverDecision, MadiSpecError> {
        if primary.sample_rate_hz != secondary.sample_rate_hz {
            let active_health = self.evaluate_link(primary)?;
            let standby_health = self.evaluate_link(secondary)?;
            self.clock_state = ClockProtectionState::MutedSafe;
            self.output_muted = true;
            self.unlock_count = self.unlock_count.saturating_add(1);
            self.apply_unlock_channel_mutes();
            let detail = format!(
                "主备采样率不一致：主 {}Hz，备 {}Hz",
                primary.sample_rate_hz, secondary.sample_rate_hz
            );
            self.record_event(
                timestamp_ms,
                self.active_link,
                self.active_link,
                FailoverReason::SampleRateMismatch,
                ProtectionAction::MuteAndHoldoff,
                detail,
            );
            return Ok(FailoverDecision {
                action: ProtectionAction::MuteAndHoldoff,
                active_link: self.active_link,
                clock_source: self.clock_source,
                clock_state: self.clock_state,
                crossfade_samples: self.policy.crossfade_samples,
                output_muted: true,
                switched: false,
                reason: Some(FailoverReason::SampleRateMismatch),
                active_health,
                standby_health,
            });
        }

        let (active_tel, standby_tel) = match self.active_link {
            OpticalLinkRole::Primary => (primary, secondary),
            OpticalLinkRole::Secondary => (secondary, primary),
        };
        let active_health = self.evaluate_link(active_tel)?;
        let standby_health = self.evaluate_link(standby_tel)?;

        if active_health.is_healthy {
            if self.active_link == OpticalLinkRole::Secondary
                && self.policy.auto_revert_enabled
                && standby_health.is_healthy
                && standby_tel.consecutive_stable_ms >= self.policy.recovery_stable_ms
                && self.can_switch_now(timestamp_ms)
            {
                let from_link = self.active_link;
                self.active_link = OpticalLinkRole::Primary;
                self.clock_source = ClockSourceMode::MadiPrimary;
                self.clock_state = ClockProtectionState::Normal;
                self.output_muted = false;
                self.holdover_started_ms = None;
                self.last_switch_ms = Some(timestamp_ms);
                self.switch_count = self.switch_count.saturating_add(1);
                self.clear_unlock_channel_mutes();
                self.record_event(
                    timestamp_ms,
                    from_link,
                    OpticalLinkRole::Primary,
                    FailoverReason::LinkRecoveryRevert,
                    ProtectionAction::RecoverToPrimary,
                    String::from("主光纤连续稳定达标，已执行无缝回切"),
                );
                return Ok(FailoverDecision {
                    action: ProtectionAction::RecoverToPrimary,
                    active_link: self.active_link,
                    clock_source: self.clock_source,
                    clock_state: self.clock_state,
                    crossfade_samples: self.policy.crossfade_samples,
                    output_muted: false,
                    switched: true,
                    reason: Some(FailoverReason::LinkRecoveryRevert),
                    active_health: standby_health,
                    standby_health: active_health,
                });
            }

            if active_tel.signal_state == OpticalSignalState::Degraded {
                self.clock_state = ClockProtectionState::Warning;
            } else {
                self.clock_state = ClockProtectionState::Normal;
            }
            self.output_muted = false;
            self.holdover_started_ms = None;
            self.clock_source = ClockSourceMode::from_optical_link(self.active_link);
            return Ok(FailoverDecision {
                action: ProtectionAction::HoldCurrentLink,
                active_link: self.active_link,
                clock_source: self.clock_source,
                clock_state: self.clock_state,
                crossfade_samples: 0,
                output_muted: false,
                switched: false,
                reason: None,
                active_health,
                standby_health,
            });
        }

        let trigger_reason = active_health
            .primary_reason
            .unwrap_or(FailoverReason::ClockUnlocked);

        if standby_health.is_healthy && self.can_switch_now(timestamp_ms) {
            let from_link = self.active_link;
            let to_link = from_link.standby();
            self.active_link = to_link;
            self.clock_source = ClockSourceMode::from_optical_link(to_link);
            self.clock_state = ClockProtectionState::Normal;
            self.output_muted = false;
            self.holdover_started_ms = None;
            self.last_switch_ms = Some(timestamp_ms);
            self.switch_count = self.switch_count.saturating_add(1);
            if !active_health.is_clock_locked {
                self.unlock_count = self.unlock_count.saturating_add(1);
            }
            self.clear_unlock_channel_mutes();
            let detail = format!(
                "{}异常（{}），已切换至{}",
                from_link.label_zh(),
                trigger_reason.label_zh(),
                to_link.label_zh()
            );
            self.record_event(
                timestamp_ms,
                from_link,
                to_link,
                trigger_reason,
                ProtectionAction::SwitchToStandby,
                detail,
            );
            return Ok(FailoverDecision {
                action: ProtectionAction::SwitchToStandby,
                active_link: to_link,
                clock_source: self.clock_source,
                clock_state: self.clock_state,
                crossfade_samples: self.policy.crossfade_samples,
                output_muted: false,
                switched: true,
                reason: Some(trigger_reason),
                active_health: standby_health,
                standby_health: active_health,
            });
        }

        if !active_health.is_clock_locked && !standby_health.is_clock_locked {
            let started = *self.holdover_started_ms.get_or_insert(timestamp_ms);
            let elapsed = timestamp_ms.saturating_sub(started);
            self.unlock_count = self.unlock_count.saturating_add(1);
            self.apply_unlock_channel_mutes();
            if elapsed >= u64::from(self.policy.holdover_window_ms) {
                self.clock_source = ClockSourceMode::Internal;
                self.clock_state = ClockProtectionState::FallbackInternal;
                self.output_muted = true;
                self.record_event(
                    timestamp_ms,
                    self.active_link,
                    self.active_link,
                    FailoverReason::ClockUnlocked,
                    ProtectionAction::LockInternalFallback,
                    String::from("双光纤时钟持续失锁且超出保持窗口，已切至内部时钟并安全静音"),
                );
                return Ok(FailoverDecision {
                    action: ProtectionAction::LockInternalFallback,
                    active_link: self.active_link,
                    clock_source: self.clock_source,
                    clock_state: self.clock_state,
                    crossfade_samples: self.policy.crossfade_samples,
                    output_muted: true,
                    switched: false,
                    reason: Some(FailoverReason::ClockUnlocked),
                    active_health,
                    standby_health,
                });
            }
            self.clock_state = ClockProtectionState::Holdover;
            self.output_muted = true;
            self.record_event(
                timestamp_ms,
                self.active_link,
                self.active_link,
                FailoverReason::ClockUnlocked,
                ProtectionAction::MuteAndHoldoff,
                String::from("双光纤时钟失锁，进入保持保护窗口并执行输出静音"),
            );
            return Ok(FailoverDecision {
                action: ProtectionAction::MuteAndHoldoff,
                active_link: self.active_link,
                clock_source: self.clock_source,
                clock_state: self.clock_state,
                crossfade_samples: self.policy.crossfade_samples,
                output_muted: true,
                switched: false,
                reason: Some(FailoverReason::ClockUnlocked),
                active_health,
                standby_health,
            });
        }

        self.clock_state = ClockProtectionState::Warning;
        self.output_muted = !standby_health.is_healthy;
        if self.output_muted {
            self.apply_unlock_channel_mutes();
        }
        Ok(FailoverDecision {
            action: ProtectionAction::MuteAndHoldoff,
            active_link: self.active_link,
            clock_source: self.clock_source,
            clock_state: self.clock_state,
            crossfade_samples: self.policy.crossfade_samples,
            output_muted: self.output_muted,
            switched: false,
            reason: Some(trigger_reason),
            active_health,
            standby_health,
        })
    }

    pub fn force_failover(
        &mut self,
        timestamp_ms: u64,
        target: OpticalLinkRole,
        reason_detail: &str,
    ) -> Result<FailoverEvent, MadiSpecError> {
        let trimmed = reason_detail.trim();
        if trimmed.is_empty() {
            return Err(MadiSpecError::EmptyReasonDetail);
        }
        let from_link = self.active_link;
        self.active_link = target;
        self.clock_source = ClockSourceMode::from_optical_link(target);
        self.last_switch_ms = Some(timestamp_ms);
        if from_link != target {
            self.switch_count = self.switch_count.saturating_add(1);
        }
        let detail = format!("手动切换至{}：{}", target.label_zh(), trimmed);
        self.record_event(
            timestamp_ms,
            from_link,
            target,
            FailoverReason::ManualOverride,
            if target == OpticalLinkRole::Primary {
                ProtectionAction::RecoverToPrimary
            } else {
                ProtectionAction::SwitchToStandby
            },
            detail,
        );
        Ok(self.events[self.events.len() - 1].clone())
    }

    pub fn clear_unlock_mute(
        &mut self,
        timestamp_ms: u64,
        primary: &OpticalLinkTelemetry,
        secondary: &OpticalLinkTelemetry,
    ) -> Result<bool, MadiSpecError> {
        let (p, s) = self.evaluate_links(primary, secondary)?;
        let active_ok = match self.active_link {
            OpticalLinkRole::Primary => p.is_healthy,
            OpticalLinkRole::Secondary => s.is_healthy,
        };
        if active_ok && primary.sample_rate_hz == secondary.sample_rate_hz {
            self.output_muted = false;
            self.clock_state = ClockProtectionState::Normal;
            self.holdover_started_ms = None;
            self.clear_unlock_channel_mutes();
            self.record_event(
                timestamp_ms,
                self.active_link,
                self.active_link,
                FailoverReason::LinkRecoveryRevert,
                ProtectionAction::HoldCurrentLink,
                String::from("链路与时钟恢复正常，已解除静音保护"),
            );
            return Ok(true);
        }
        Ok(false)
    }

    pub fn build_audit_report(&self, timestamp_ms: u64) -> MadiAuditReport {
        MadiAuditReport {
            timestamp_ms,
            frame_mode: self.policy.frame_mode,
            active_channels: self.policy.active_channels,
            active_link: self.active_link,
            clock_source: self.clock_source,
            clock_state: self.clock_state,
            output_muted: self.output_muted,
            switch_count: self.switch_count,
            unlock_count: self.unlock_count,
            muted_channel_count: self.muted_channels.len(),
            mapped_channel_count: self.channel_routes.len(),
            recent_event_count: self.events.len(),
        }
    }
}

#[cfg(test)]
mod tests;
