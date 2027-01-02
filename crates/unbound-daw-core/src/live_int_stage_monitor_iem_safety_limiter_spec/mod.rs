use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const MIN_LINEAR_FLOOR: f64 = 1.0e-12;
const MIN_DBFS_FLOOR: f64 = -120.0;
const MICROSECONDS_PER_SECOND: f64 = 1_000_000.0;
const MILLISECONDS_PER_SECOND: f64 = 1_000.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SafetySeverity {
    Info,
    Warning,
    Critical,
    Trip,
}

impl SafetySeverity {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Info => "信息",
            Self::Warning => "警告",
            Self::Critical => "严重",
            Self::Trip => "熔断",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CircuitState {
    Armed,
    MutedHold,
    Recovering,
    LatchedMute,
}

impl CircuitState {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Armed => "就绪",
            Self::MutedHold => "静音保持",
            Self::Recovering => "渐进恢复",
            Self::LatchedMute => "锁定静音",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SafetyEventKind {
    ChannelRegistered,
    ChannelRemoved,
    NonFiniteSanitized,
    PeakClipDetected,
    SplWarning,
    SplCritical,
    CircuitTripped,
    CircuitLatched,
    RecoveryStarted,
    RecoveryCompleted,
    ManualReset,
    DoseReset,
}

impl SafetyEventKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::ChannelRegistered => "通道已注册",
            Self::ChannelRemoved => "通道已移除",
            Self::NonFiniteSanitized => "非有限采样清洗",
            Self::PeakClipDetected => "峰值削波检测",
            Self::SplWarning => "声压级警告",
            Self::SplCritical => "声压级严重",
            Self::CircuitTripped => "爆音熔断静音",
            Self::CircuitLatched => "熔断锁定静音",
            Self::RecoveryStarted => "恢复斜坡启动",
            Self::RecoveryCompleted => "恢复斜坡完成",
            Self::ManualReset => "手动复位",
            Self::DoseReset => "剂量清零",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum IemSafetyError {
    InvalidConfig(String),
    DuplicateChannel(u32),
    ChannelNotFound(u32),
    InvalidSampleRate,
    InvalidBlockSize,
    InvalidSplReference,
    NotRecoverable(u32),
    AuditLimitInvalid,
}

impl fmt::Display for IemSafetyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfig(msg) => write!(f, "安全配置无效: {msg}"),
            Self::DuplicateChannel(id) => write!(f, "耳返通道重复注册: {id}"),
            Self::ChannelNotFound(id) => write!(f, "耳返通道不存在: {id}"),
            Self::InvalidSampleRate => write!(f, "采样率必须大于 0 Hz"),
            Self::InvalidBlockSize => write!(f, "音频块长度必须大于 0"),
            Self::InvalidSplReference => write!(f, "参考声压级参数无效"),
            Self::NotRecoverable(id) => write!(f, "通道 {id} 处于不可手动复位状态"),
            Self::AuditLimitInvalid => write!(f, "审计日志上限必须大于 0"),
        }
    }
}

impl std::error::Error for IemSafetyError {}

#[derive(Debug, Clone, PartialEq)]
pub struct IemSafetyConfig {
    pub sample_rate_hz: u32,
    pub max_audit_events: usize,
    pub reference_spl_db: f64,
    pub limiter_ceiling_dbfs: f64,
    pub trip_peak_dbfs: f64,
    pub trip_burst_samples: usize,
    pub hold_ms: f64,
    pub recovery_ramp_ms: f64,
    pub latch_after_trips: u32,
    pub dose_reference_db: f64,
    pub dose_exchange_rate_db: f64,
    pub dose_reference_duration_sec: f64,
    pub dose_warning_pct: f64,
    pub dose_critical_pct: f64,
    pub spl_warning_db: f64,
    pub spl_critical_db: f64,
}

impl IemSafetyConfig {
    pub fn default_stage() -> Self {
        Self {
            sample_rate_hz: 48_000,
            max_audit_events: 512,
            reference_spl_db: 118.0,
            limiter_ceiling_dbfs: -1.0,
            trip_peak_dbfs: 0.0,
            trip_burst_samples: 4,
            hold_ms: 250.0,
            recovery_ramp_ms: 500.0,
            latch_after_trips: 3,
            dose_reference_db: 85.0,
            dose_exchange_rate_db: 3.0,
            dose_reference_duration_sec: 28_800.0,
            dose_warning_pct: 50.0,
            dose_critical_pct: 100.0,
            spl_warning_db: 95.0,
            spl_critical_db: 105.0,
        }
    }

    pub fn validate(&self) -> Result<(), IemSafetyError> {
        if self.sample_rate_hz == 0 {
            return Err(IemSafetyError::InvalidSampleRate);
        }
        if self.max_audit_events == 0 {
            return Err(IemSafetyError::AuditLimitInvalid);
        }
        if !self.reference_spl_db.is_finite() || self.reference_spl_db <= 0.0 {
            return Err(IemSafetyError::InvalidSplReference);
        }
        if !self.limiter_ceiling_dbfs.is_finite() || self.limiter_ceiling_dbfs > 0.0 {
            return Err(IemSafetyError::InvalidConfig(
                "限幅天花板必须为有限值且不高于 0 dBFS".to_string(),
            ));
        }
        if !self.trip_peak_dbfs.is_finite() || self.trip_peak_dbfs < self.limiter_ceiling_dbfs {
            return Err(IemSafetyError::InvalidConfig(
                "熔断峰值阈值必须为有限值且不低于限幅天花板".to_string(),
            ));
        }
        if self.trip_burst_samples == 0 {
            return Err(IemSafetyError::InvalidConfig(
                "连续爆音触发采样数必须大于 0".to_string(),
            ));
        }
        if !self.hold_ms.is_finite() || self.hold_ms < 0.0 {
            return Err(IemSafetyError::InvalidConfig(
                "静音保持时长必须为非负有限值".to_string(),
            ));
        }
        if !self.recovery_ramp_ms.is_finite() || self.recovery_ramp_ms <= 0.0 {
            return Err(IemSafetyError::InvalidConfig(
                "渐进恢复斜坡时长必须为正有限值".to_string(),
            ));
        }
        if self.latch_after_trips == 0 {
            return Err(IemSafetyError::InvalidConfig(
                "锁定熔断次数阈值必须大于 0".to_string(),
            ));
        }
        if !self.dose_reference_db.is_finite()
            || !self.dose_exchange_rate_db.is_finite()
            || self.dose_exchange_rate_db <= 0.0
            || !self.dose_reference_duration_sec.is_finite()
            || self.dose_reference_duration_sec <= 0.0
        {
            return Err(IemSafetyError::InvalidConfig(
                "剂量基准声压级、交换率与参考时长必须合法".to_string(),
            ));
        }
        if !self.dose_warning_pct.is_finite()
            || !self.dose_critical_pct.is_finite()
            || self.dose_warning_pct <= 0.0
            || self.dose_critical_pct < self.dose_warning_pct
        {
            return Err(IemSafetyError::InvalidConfig(
                "剂量告警阈值必须满足 0 < 警告阈值 <= 严重阈值".to_string(),
            ));
        }
        if !self.spl_warning_db.is_finite()
            || !self.spl_critical_db.is_finite()
            || self.spl_critical_db < self.spl_warning_db
        {
            return Err(IemSafetyError::InvalidConfig(
                "声压级告警阈值必须满足警告阈值 <= 严重阈值".to_string(),
            ));
        }
        Ok(())
    }

    fn hold_samples(&self) -> usize {
        ((self.sample_rate_hz as f64) * self.hold_ms / MILLISECONDS_PER_SECOND).round() as usize
    }

    fn recovery_samples(&self) -> usize {
        let count = ((self.sample_rate_hz as f64) * self.recovery_ramp_ms / MILLISECONDS_PER_SECOND)
            .round() as usize;
        if count == 0 { 1 } else { count }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct IemChannelSnapshot {
    pub channel_id: u32,
    pub label: String,
    pub state: CircuitState,
    pub current_gain: f64,
    pub peak_dbfs: f64,
    pub rms_spl_db: f64,
    pub dose_pct: f64,
    pub cumulative_exposure_sec: f64,
    pub non_finite_count: u64,
    pub clip_count: u64,
    pub trip_count: u32,
    pub consecutive_clip_samples: usize,
    pub hold_remaining_samples: usize,
    pub recovery_progress: f64,
    pub dose_warning_emitted: bool,
    pub dose_critical_emitted: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SafetyAuditEvent {
    pub sequence_id: u64,
    pub timestamp_us: u64,
    pub channel_id: u32,
    pub kind: SafetyEventKind,
    pub severity: SafetySeverity,
    pub spl_db: f64,
    pub gain_linear: f64,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BlockProcessReport {
    pub channel_id: u32,
    pub processed_samples: usize,
    pub sanitized_non_finite_count: u64,
    pub clipped_sample_count: u64,
    pub peak_input_dbfs: f64,
    pub rms_spl_db: f64,
    pub dose_pct: f64,
    pub final_state: CircuitState,
    pub final_gain: f64,
    pub tripped: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SafetyAuditSummary {
    pub total_events: usize,
    pub by_severity: BTreeMap<SafetySeverity, usize>,
    pub by_kind: BTreeMap<SafetyEventKind, usize>,
    pub affected_channels: BTreeSet<u32>,
}

#[derive(Debug, Clone)]
struct ChannelState {
    label: String,
    state: CircuitState,
    current_gain: f64,
    peak_dbfs: f64,
    rms_spl_db: f64,
    dose_pct: f64,
    cumulative_exposure_sec: f64,
    non_finite_count: u64,
    clip_count: u64,
    trip_count: u32,
    consecutive_clip_samples: usize,
    hold_remaining_samples: usize,
    recovery_elapsed_samples: usize,
    recovery_total_samples: usize,
    dose_warning_emitted: bool,
    dose_critical_emitted: bool,
}

impl ChannelState {
    fn new(label: String, recovery_total_samples: usize) -> Self {
        Self {
            label,
            state: CircuitState::Armed,
            current_gain: 1.0,
            peak_dbfs: MIN_DBFS_FLOOR,
            rms_spl_db: 0.0,
            dose_pct: 0.0,
            cumulative_exposure_sec: 0.0,
            non_finite_count: 0,
            clip_count: 0,
            trip_count: 0,
            consecutive_clip_samples: 0,
            hold_remaining_samples: 0,
            recovery_elapsed_samples: 0,
            recovery_total_samples,
            dose_warning_emitted: false,
            dose_critical_emitted: false,
        }
    }

    fn recovery_progress(&self) -> f64 {
        match self.state {
            CircuitState::Armed => 1.0,
            CircuitState::MutedHold | CircuitState::LatchedMute => 0.0,
            CircuitState::Recovering => {
                if self.recovery_total_samples == 0 {
                    1.0
                } else {
                    (self.recovery_elapsed_samples as f64 / self.recovery_total_samples as f64)
                        .clamp(0.0, 1.0)
                }
            }
        }
    }

    fn to_snapshot(&self, channel_id: u32) -> IemChannelSnapshot {
        IemChannelSnapshot {
            channel_id,
            label: self.label.clone(),
            state: self.state,
            current_gain: self.current_gain,
            peak_dbfs: self.peak_dbfs,
            rms_spl_db: self.rms_spl_db,
            dose_pct: self.dose_pct,
            cumulative_exposure_sec: self.cumulative_exposure_sec,
            non_finite_count: self.non_finite_count,
            clip_count: self.clip_count,
            trip_count: self.trip_count,
            consecutive_clip_samples: self.consecutive_clip_samples,
            hold_remaining_samples: self.hold_remaining_samples,
            recovery_progress: self.recovery_progress(),
            dose_warning_emitted: self.dose_warning_emitted,
            dose_critical_emitted: self.dose_critical_emitted,
        }
    }
}

#[derive(Debug, Clone)]
pub struct IemSafetyEngine {
    config: IemSafetyConfig,
    channels: BTreeMap<u32, ChannelState>,
    audit_log: Vec<SafetyAuditEvent>,
    next_sequence_id: u64,
    current_time_us: u64,
}

impl IemSafetyEngine {
    pub fn new(config: IemSafetyConfig) -> Result<Self, IemSafetyError> {
        config.validate()?;
        Ok(Self {
            config,
            channels: BTreeMap::new(),
            audit_log: Vec::new(),
            next_sequence_id: 1,
            current_time_us: 0,
        })
    }

    pub fn config(&self) -> &IemSafetyConfig {
        &self.config
    }

    pub fn register_channel(&mut self, channel_id: u32, label: &str) -> Result<(), IemSafetyError> {
        if self.channels.contains_key(&channel_id) {
            return Err(IemSafetyError::DuplicateChannel(channel_id));
        }
        let recovery_total = self.config.recovery_samples();
        let clean_label = if label.trim().is_empty() {
            format!("耳返通道-{channel_id}")
        } else {
            label.trim().to_string()
        };
        self.channels.insert(
            channel_id,
            ChannelState::new(clean_label.clone(), recovery_total),
        );
        self.record_event(
            channel_id,
            SafetyEventKind::ChannelRegistered,
            SafetySeverity::Info,
            0.0,
            1.0,
            format!("已注册耳返通道 {channel_id}（{clean_label}）"),
        );
        Ok(())
    }

    pub fn remove_channel(&mut self, channel_id: u32) -> Result<(), IemSafetyError> {
        if self.channels.remove(&channel_id).is_none() {
            return Err(IemSafetyError::ChannelNotFound(channel_id));
        }
        self.record_event(
            channel_id,
            SafetyEventKind::ChannelRemoved,
            SafetySeverity::Info,
            0.0,
            0.0,
            format!("已移除耳返通道 {channel_id}"),
        );
        Ok(())
    }

    pub fn channel_ids(&self) -> Vec<u32> {
        self.channels.keys().copied().collect()
    }

    pub fn channel_snapshot(&self, channel_id: u32) -> Result<IemChannelSnapshot, IemSafetyError> {
        let ch = self
            .channels
            .get(&channel_id)
            .ok_or(IemSafetyError::ChannelNotFound(channel_id))?;
        Ok(ch.to_snapshot(channel_id))
    }

    pub fn process_block(
        &mut self,
        channel_id: u32,
        samples: &mut [f64],
    ) -> Result<BlockProcessReport, IemSafetyError> {
        if samples.is_empty() {
            return Err(IemSafetyError::InvalidBlockSize);
        }
        if !self.channels.contains_key(&channel_id) {
            return Err(IemSafetyError::ChannelNotFound(channel_id));
        }

        let ceiling_linear = dbfs_to_linear(self.config.limiter_ceiling_dbfs);
        let trip_linear = dbfs_to_linear(self.config.trip_peak_dbfs);
        let hold_samples = self.config.hold_samples();
        let recovery_samples = self.config.recovery_samples();
        let latch_after_trips = self.config.latch_after_trips;
        let trip_burst_samples = self.config.trip_burst_samples;
        let sample_rate_hz = self.config.sample_rate_hz as f64;
        let reference_spl_db = self.config.reference_spl_db;
        let dose_ref_db = self.config.dose_reference_db;
        let dose_exchange_db = self.config.dose_exchange_rate_db;
        let dose_ref_dur = self.config.dose_reference_duration_sec;
        let dose_warning_pct = self.config.dose_warning_pct;
        let dose_critical_pct = self.config.dose_critical_pct;
        let spl_warning_db = self.config.spl_warning_db;
        let spl_critical_db = self.config.spl_critical_db;

        let mut block_sanitized: u64 = 0;
        let mut block_clipped: u64 = 0;
        let mut block_peak_linear: f64 = 0.0;
        let mut block_sum_sq: f64 = 0.0;
        let mut tripped_this_block = false;
        let mut latched_this_block = false;
        let mut recovery_started_this_block = false;
        let mut recovery_completed_this_block = false;
        let mut pending_events: Vec<(SafetyEventKind, SafetySeverity, f64, f64, String)> =
            Vec::new();

        let (final_state, final_gain, rms_spl_db, dose_pct) = {
            let ch = match self.channels.get_mut(&channel_id) {
                Some(c) => c,
                None => return Err(IemSafetyError::ChannelNotFound(channel_id)),
            };
            ch.recovery_total_samples = recovery_samples;

            for sample in samples.iter_mut() {
                let raw = *sample;
                if !raw.is_finite() {
                    *sample = 0.0;
                    block_sanitized += 1;
                    ch.non_finite_count += 1;
                    ch.consecutive_clip_samples = 0;
                    if ch.state != CircuitState::LatchedMute {
                        ch.trip_count = ch.trip_count.saturating_add(1);
                        tripped_this_block = true;
                        ch.current_gain = 0.0;
                        if ch.trip_count >= latch_after_trips {
                            ch.state = CircuitState::LatchedMute;
                            ch.hold_remaining_samples = 0;
                            ch.recovery_elapsed_samples = 0;
                            latched_this_block = true;
                        } else {
                            ch.state = CircuitState::MutedHold;
                            ch.hold_remaining_samples = hold_samples;
                            ch.recovery_elapsed_samples = 0;
                        }
                    }
                    continue;
                }

                let abs_raw = raw.abs();
                if abs_raw > block_peak_linear {
                    block_peak_linear = abs_raw;
                }

                let mut trigger_trip = false;
                if abs_raw >= trip_linear {
                    block_clipped += 1;
                    ch.clip_count += 1;
                    ch.consecutive_clip_samples = ch.consecutive_clip_samples.saturating_add(1);
                    if ch.consecutive_clip_samples >= trip_burst_samples {
                        trigger_trip = true;
                    }
                } else {
                    ch.consecutive_clip_samples = 0;
                }

                if trigger_trip && ch.state != CircuitState::LatchedMute {
                    ch.trip_count = ch.trip_count.saturating_add(1);
                    tripped_this_block = true;
                    ch.current_gain = 0.0;
                    ch.consecutive_clip_samples = 0;
                    if ch.trip_count >= latch_after_trips {
                        ch.state = CircuitState::LatchedMute;
                        ch.hold_remaining_samples = 0;
                        ch.recovery_elapsed_samples = 0;
                        latched_this_block = true;
                    } else {
                        ch.state = CircuitState::MutedHold;
                        ch.hold_remaining_samples = hold_samples;
                        ch.recovery_elapsed_samples = 0;
                    }
                }

                match ch.state {
                    CircuitState::Armed => {
                        ch.current_gain = 1.0;
                    }
                    CircuitState::LatchedMute => {
                        ch.current_gain = 0.0;
                    }
                    CircuitState::MutedHold => {
                        ch.current_gain = 0.0;
                        if ch.hold_remaining_samples > 0 {
                            ch.hold_remaining_samples -= 1;
                        } else {
                            ch.state = CircuitState::Recovering;
                            ch.recovery_elapsed_samples = 0;
                            recovery_started_this_block = true;
                        }
                    }
                    CircuitState::Recovering => {
                        ch.recovery_elapsed_samples = ch.recovery_elapsed_samples.saturating_add(1);
                        let progress = (ch.recovery_elapsed_samples as f64
                            / ch.recovery_total_samples as f64)
                            .clamp(0.0, 1.0);
                        ch.current_gain = progress;
                        if ch.recovery_elapsed_samples >= ch.recovery_total_samples {
                            ch.state = CircuitState::Armed;
                            ch.current_gain = 1.0;
                            recovery_completed_this_block = true;
                        }
                    }
                }

                let mut out = raw * ch.current_gain;
                if out > ceiling_linear {
                    out = ceiling_linear;
                } else if out < -ceiling_linear {
                    out = -ceiling_linear;
                }
                *sample = out;
                block_sum_sq += out * out;
            }

            let rms_linear = (block_sum_sq / samples.len() as f64).sqrt();
            let rms_dbfs = linear_to_dbfs(rms_linear);
            let computed_rms_spl = (reference_spl_db + rms_dbfs).max(0.0);
            let peak_dbfs = linear_to_dbfs(block_peak_linear);
            let duration_sec = samples.len() as f64 / sample_rate_hz;

            ch.peak_dbfs = peak_dbfs;
            ch.rms_spl_db = computed_rms_spl;
            ch.cumulative_exposure_sec += duration_sec;

            let delta_dose = compute_dose_pct(
                computed_rms_spl,
                duration_sec,
                dose_ref_db,
                dose_exchange_db,
                dose_ref_dur,
            );
            ch.dose_pct += delta_dose;

            if block_sanitized > 0 {
                pending_events.push((
                    SafetyEventKind::NonFiniteSanitized,
                    SafetySeverity::Trip,
                    computed_rms_spl,
                    ch.current_gain,
                    format!("检测到 {block_sanitized} 个 NaN/无穷大爆音采样并已清零"),
                ));
            }
            if block_clipped > 0 {
                pending_events.push((
                    SafetyEventKind::PeakClipDetected,
                    SafetySeverity::Warning,
                    computed_rms_spl,
                    ch.current_gain,
                    format!("检测到 {block_clipped} 个峰值削波采样，已执行限幅"),
                ));
            }
            if tripped_this_block {
                pending_events.push((
                    SafetyEventKind::CircuitTripped,
                    SafetySeverity::Trip,
                    computed_rms_spl,
                    ch.current_gain,
                    format!("触发爆音熔断静音（累计熔断 {} 次）", ch.trip_count),
                ));
            }
            if latched_this_block {
                pending_events.push((
                    SafetyEventKind::CircuitLatched,
                    SafetySeverity::Trip,
                    computed_rms_spl,
                    ch.current_gain,
                    "达到熔断上限，通道进入锁定静音等待人工复位".to_string(),
                ));
            }
            if recovery_started_this_block {
                pending_events.push((
                    SafetyEventKind::RecoveryStarted,
                    SafetySeverity::Info,
                    computed_rms_spl,
                    ch.current_gain,
                    "静音保持结束，渐进恢复斜坡已启动".to_string(),
                ));
            }
            if recovery_completed_this_block {
                pending_events.push((
                    SafetyEventKind::RecoveryCompleted,
                    SafetySeverity::Info,
                    computed_rms_spl,
                    ch.current_gain,
                    "渐进恢复斜坡完成，通道恢复就绪".to_string(),
                ));
            }
            if computed_rms_spl >= spl_critical_db {
                pending_events.push((
                    SafetyEventKind::SplCritical,
                    SafetySeverity::Critical,
                    computed_rms_spl,
                    ch.current_gain,
                    format!("瞬时声压级达到严重阈值: {computed_rms_spl:.1} dB SPL"),
                ));
            } else if computed_rms_spl >= spl_warning_db {
                pending_events.push((
                    SafetyEventKind::SplWarning,
                    SafetySeverity::Warning,
                    computed_rms_spl,
                    ch.current_gain,
                    format!("瞬时声压级达到警告阈值: {computed_rms_spl:.1} dB SPL"),
                ));
            }
            if !ch.dose_warning_emitted && ch.dose_pct >= dose_warning_pct {
                ch.dose_warning_emitted = true;
                pending_events.push((
                    SafetyEventKind::SplWarning,
                    SafetySeverity::Warning,
                    computed_rms_spl,
                    ch.current_gain,
                    format!("累计声压剂量达到警告阈值: {:.2}%", ch.dose_pct),
                ));
            }
            if !ch.dose_critical_emitted && ch.dose_pct >= dose_critical_pct {
                ch.dose_critical_emitted = true;
                pending_events.push((
                    SafetyEventKind::SplCritical,
                    SafetySeverity::Critical,
                    computed_rms_spl,
                    ch.current_gain,
                    format!("累计声压剂量达到严重阈值: {:.2}%", ch.dose_pct),
                ));
            }

            (ch.state, ch.current_gain, computed_rms_spl, ch.dose_pct)
        };

        let block_us =
            ((samples.len() as f64) * MICROSECONDS_PER_SECOND / sample_rate_hz).round() as u64;
        self.current_time_us = self.current_time_us.saturating_add(block_us);

        for (kind, severity, spl_db, gain_linear, message) in pending_events {
            self.record_event(channel_id, kind, severity, spl_db, gain_linear, message);
        }

        Ok(BlockProcessReport {
            channel_id,
            processed_samples: samples.len(),
            sanitized_non_finite_count: block_sanitized,
            clipped_sample_count: block_clipped,
            peak_input_dbfs: linear_to_dbfs(block_peak_linear),
            rms_spl_db,
            dose_pct,
            final_state,
            final_gain,
            tripped: tripped_this_block,
        })
    }

    pub fn process_multi_channel(
        &mut self,
        blocks: &mut BTreeMap<u32, Vec<f64>>,
    ) -> Result<BTreeMap<u32, BlockProcessReport>, IemSafetyError> {
        let ids: Vec<u32> = blocks.keys().copied().collect();
        let mut reports = BTreeMap::new();
        for id in ids {
            if let Some(buf) = blocks.get_mut(&id) {
                let report = self.process_block(id, buf)?;
                reports.insert(id, report);
            }
        }
        Ok(reports)
    }

    pub fn manual_reset_channel(&mut self, channel_id: u32) -> Result<(), IemSafetyError> {
        let ch = self
            .channels
            .get_mut(&channel_id)
            .ok_or(IemSafetyError::ChannelNotFound(channel_id))?;
        if ch.state == CircuitState::Armed && ch.trip_count == 0 {
            return Err(IemSafetyError::NotRecoverable(channel_id));
        }
        ch.state = CircuitState::Armed;
        ch.current_gain = 1.0;
        ch.trip_count = 0;
        ch.consecutive_clip_samples = 0;
        ch.hold_remaining_samples = 0;
        ch.recovery_elapsed_samples = 0;
        let spl_db = ch.rms_spl_db;
        self.record_event(
            channel_id,
            SafetyEventKind::ManualReset,
            SafetySeverity::Info,
            spl_db,
            1.0,
            format!("通道 {channel_id} 已人工复位至就绪状态"),
        );
        Ok(())
    }

    pub fn reset_channel_dose(&mut self, channel_id: u32) -> Result<(), IemSafetyError> {
        let ch = self
            .channels
            .get_mut(&channel_id)
            .ok_or(IemSafetyError::ChannelNotFound(channel_id))?;
        ch.dose_pct = 0.0;
        ch.cumulative_exposure_sec = 0.0;
        ch.dose_warning_emitted = false;
        ch.dose_critical_emitted = false;
        let gain = ch.current_gain;
        self.record_event(
            channel_id,
            SafetyEventKind::DoseReset,
            SafetySeverity::Info,
            0.0,
            gain,
            format!("通道 {channel_id} 累计听力剂量已清零"),
        );
        Ok(())
    }

    pub fn audit_events(&self) -> &[SafetyAuditEvent] {
        &self.audit_log
    }

    pub fn audit_events_for_channel(&self, channel_id: u32) -> Vec<&SafetyAuditEvent> {
        self.audit_log
            .iter()
            .filter(|ev| ev.channel_id == channel_id)
            .collect()
    }

    pub fn audit_events_min_severity(&self, min: SafetySeverity) -> Vec<&SafetyAuditEvent> {
        self.audit_log
            .iter()
            .filter(|ev| ev.severity >= min)
            .collect()
    }

    pub fn audit_summary(&self) -> SafetyAuditSummary {
        let mut by_severity = BTreeMap::new();
        let mut by_kind = BTreeMap::new();
        let mut affected_channels = BTreeSet::new();
        for ev in &self.audit_log {
            *by_severity.entry(ev.severity).or_insert(0) += 1;
            *by_kind.entry(ev.kind).or_insert(0) += 1;
            affected_channels.insert(ev.channel_id);
        }
        SafetyAuditSummary {
            total_events: self.audit_log.len(),
            by_severity,
            by_kind,
            affected_channels,
        }
    }

    pub fn max_dose_pct(&self) -> f64 {
        self.channels
            .values()
            .map(|c| c.dose_pct)
            .fold(0.0, f64::max)
    }

    pub fn any_tripped(&self) -> bool {
        self.channels
            .values()
            .any(|c| c.state != CircuitState::Armed)
    }

    pub fn channels_in_state(&self, state: CircuitState) -> BTreeSet<u32> {
        self.channels
            .iter()
            .filter(|(_, ch)| ch.state == state)
            .map(|(id, _)| *id)
            .collect()
    }

    fn record_event(
        &mut self,
        channel_id: u32,
        kind: SafetyEventKind,
        severity: SafetySeverity,
        spl_db: f64,
        gain_linear: f64,
        message: String,
    ) {
        let sequence_id = self.next_sequence_id;
        self.next_sequence_id = self.next_sequence_id.saturating_add(1);
        let event = SafetyAuditEvent {
            sequence_id,
            timestamp_us: self.current_time_us,
            channel_id,
            kind,
            severity,
            spl_db,
            gain_linear,
            message,
        };
        if self.audit_log.len() >= self.config.max_audit_events {
            self.audit_log.remove(0);
        }
        self.audit_log.push(event);
    }
}

fn dbfs_to_linear(dbfs: f64) -> f64 {
    10.0_f64.powf(dbfs / 20.0)
}

fn linear_to_dbfs(linear: f64) -> f64 {
    if !linear.is_finite() || linear <= MIN_LINEAR_FLOOR {
        MIN_DBFS_FLOOR
    } else {
        20.0 * linear.log10()
    }
}

fn compute_dose_pct(
    spl_db: f64,
    duration_sec: f64,
    ref_db: f64,
    exchange_rate_db: f64,
    ref_duration_sec: f64,
) -> f64 {
    if !spl_db.is_finite() || spl_db <= 0.0 || duration_sec <= 0.0 {
        return 0.0;
    }
    let exponent = (spl_db - ref_db) / exchange_rate_db;
    let allowed_sec = ref_duration_sec / 2.0_f64.powf(exponent);
    if !allowed_sec.is_finite() || allowed_sec <= 0.0 {
        return 100.0;
    }
    (duration_sec / allowed_sec) * 100.0
}

#[cfg(test)]
mod tests;
