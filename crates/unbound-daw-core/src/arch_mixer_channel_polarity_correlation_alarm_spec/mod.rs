use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const FNV_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x100000001b3;
const EPSILON_ENERGY: f64 = 1e-24;
const MIN_DB_FLOOR: f64 = -120.0;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CorrelationAlarmError {
    EmptyChannelId,
    DuplicateChannelId(String),
    UnknownChannelId(String),
    InvalidThresholdRange(String),
    InvalidHysteresisWindow(String),
    InvalidLevelFloor(String),
    InvalidMonoLossLimit(String),
    InvalidWeightFactor(String),
    NonFiniteMeasurement(String),
    CorrelationOutOfRange(String),
    NonMonotonicTimestamp {
        channel_id: String,
        previous_ms: u64,
        incoming_ms: u64,
    },
    EmptySampleBuffer,
    MismatchedSampleLength {
        left_len: usize,
        right_len: usize,
    },
}

impl fmt::Display for CorrelationAlarmError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyChannelId => write!(f, "通道标识不能为空"),
            Self::DuplicateChannelId(id) => write!(f, "通道标识重复注册：{}", id),
            Self::UnknownChannelId(id) => write!(f, "未注册的混音通道：{}", id),
            Self::InvalidThresholdRange(msg) => write!(f, "相关度阈值配置非法：{}", msg),
            Self::InvalidHysteresisWindow(msg) => write!(f, "滞回时间窗口配置非法：{}", msg),
            Self::InvalidLevelFloor(msg) => write!(f, "静音门限电平配置非法：{}", msg),
            Self::InvalidMonoLossLimit(msg) => write!(f, "单声道损耗上限配置非法：{}", msg),
            Self::InvalidWeightFactor(msg) => write!(f, "频段权重系数配置非法：{}", msg),
            Self::NonFiniteMeasurement(msg) => write!(f, "测量数值包含非有限浮点值：{}", msg),
            Self::CorrelationOutOfRange(msg) => write!(f, "立体声相关度超出合法范围：{}", msg),
            Self::NonMonotonicTimestamp {
                channel_id,
                previous_ms,
                incoming_ms,
            } => write!(
                f,
                "通道 {} 时间戳非单调递增：上一帧 {} 毫秒，当前帧 {} 毫秒",
                channel_id, previous_ms, incoming_ms
            ),
            Self::EmptySampleBuffer => write!(f, "立体声采样缓冲区不能为空"),
            Self::MismatchedSampleLength {
                left_len,
                right_len,
            } => write!(
                f,
                "左右声道采样长度不一致：左声道 {}，右声道 {}",
                left_len, right_len
            ),
        }
    }
}

impl Error for CorrelationAlarmError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AlarmSeverity {
    Healthy,
    Caution,
    AntiPhaseWarning,
    CriticalCancellation,
}

impl AlarmSeverity {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Healthy => "正常",
            Self::Caution => "注意",
            Self::AntiPhaseWarning => "反相告警",
            Self::CriticalCancellation => "严重抵消",
        }
    }

    pub fn is_alarm(self) -> bool {
        matches!(self, Self::AntiPhaseWarning | Self::CriticalCancellation)
    }

    pub fn rank(self) -> u8 {
        match self {
            Self::Healthy => 0,
            Self::Caution => 1,
            Self::AntiPhaseWarning => 2,
            Self::CriticalCancellation => 3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CorrelationBand {
    FullBand,
    LowBand,
    MidBand,
    HighBand,
}

impl CorrelationBand {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::FullBand => "全频段",
            Self::LowBand => "低频段",
            Self::MidBand => "中频段",
            Self::HighBand => "高频段",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChannelRole {
    Master,
    Bus,
    StereoTrack,
    ReturnFx,
    SubBass,
}

impl ChannelRole {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Master => "主总线",
            Self::Bus => "编组总线",
            Self::StereoTrack => "立体声轨",
            Self::ReturnFx => "返回效果轨",
            Self::SubBass => "超低频轨",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CorrelationThresholdConfig {
    pub caution_enter: f64,
    pub caution_exit: f64,
    pub warning_enter: f64,
    pub warning_exit: f64,
    pub critical_enter: f64,
    pub critical_exit: f64,
    pub attack_window_ms: u64,
    pub hold_window_ms: u64,
    pub release_window_ms: u64,
    pub min_rms_floor_dbfs: f64,
    pub max_mono_loss_db: f64,
    pub low_band_strict_bias: f64,
}

impl CorrelationThresholdConfig {
    pub fn standard_mix() -> Self {
        Self {
            caution_enter: 0.20,
            caution_exit: 0.35,
            warning_enter: -0.10,
            warning_exit: 0.05,
            critical_enter: -0.50,
            critical_exit: -0.30,
            attack_window_ms: 60,
            hold_window_ms: 250,
            release_window_ms: 150,
            min_rms_floor_dbfs: -60.0,
            max_mono_loss_db: 3.0,
            low_band_strict_bias: 0.15,
        }
    }

    pub fn mastering_strict() -> Self {
        Self {
            caution_enter: 0.30,
            caution_exit: 0.45,
            warning_enter: 0.0,
            warning_exit: 0.15,
            critical_enter: -0.35,
            critical_exit: -0.15,
            attack_window_ms: 40,
            hold_window_ms: 300,
            release_window_ms: 200,
            min_rms_floor_dbfs: -66.0,
            max_mono_loss_db: 2.0,
            low_band_strict_bias: 0.20,
        }
    }

    pub fn validate(&self) -> Result<(), CorrelationAlarmError> {
        let thresholds = [
            ("严重进入阈值", self.critical_enter),
            ("严重恢复阈值", self.critical_exit),
            ("告警进入阈值", self.warning_enter),
            ("告警恢复阈值", self.warning_exit),
            ("注意进入阈值", self.caution_enter),
            ("注意恢复阈值", self.caution_exit),
        ];
        for (name, val) in thresholds {
            if !val.is_finite() {
                return Err(CorrelationAlarmError::NonFiniteMeasurement(format!(
                    "{} 不是有限值",
                    name
                )));
            }
            if !(-1.0..=1.0).contains(&val) {
                return Err(CorrelationAlarmError::CorrelationOutOfRange(format!(
                    "{} = {} 必须位于 [-1.0, 1.0]",
                    name, val
                )));
            }
        }
        if self.critical_enter >= self.critical_exit {
            return Err(CorrelationAlarmError::InvalidThresholdRange(
                "严重抵消进入阈值必须小于恢复阈值".to_string(),
            ));
        }
        if self.warning_enter >= self.warning_exit {
            return Err(CorrelationAlarmError::InvalidThresholdRange(
                "反相告警进入阈值必须小于恢复阈值".to_string(),
            ));
        }
        if self.caution_enter >= self.caution_exit {
            return Err(CorrelationAlarmError::InvalidThresholdRange(
                "注意级别进入阈值必须小于恢复阈值".to_string(),
            ));
        }
        if self.critical_enter >= self.warning_enter || self.warning_enter >= self.caution_enter {
            return Err(CorrelationAlarmError::InvalidThresholdRange(
                "进入阈值必须满足 严重 < 告警 < 注意".to_string(),
            ));
        }
        if self.critical_exit >= self.warning_exit || self.warning_exit >= self.caution_exit {
            return Err(CorrelationAlarmError::InvalidThresholdRange(
                "恢复阈值必须满足 严重 < 告警 < 注意".to_string(),
            ));
        }
        if self.attack_window_ms == 0 || self.release_window_ms == 0 {
            return Err(CorrelationAlarmError::InvalidHysteresisWindow(
                "触发窗口与释放窗口必须大于 0 毫秒".to_string(),
            ));
        }
        if !self.min_rms_floor_dbfs.is_finite() || self.min_rms_floor_dbfs > 0.0 {
            return Err(CorrelationAlarmError::InvalidLevelFloor(
                "静音门限电平必须为不高于 0.0 dBFS 的有限值".to_string(),
            ));
        }
        if !self.max_mono_loss_db.is_finite() || self.max_mono_loss_db <= 0.0 {
            return Err(CorrelationAlarmError::InvalidMonoLossLimit(
                "单声道损耗上限必须为大于 0.0 dB 的有限值".to_string(),
            ));
        }
        if !self.low_band_strict_bias.is_finite()
            || !(0.0..=0.5).contains(&self.low_band_strict_bias)
        {
            return Err(CorrelationAlarmError::InvalidWeightFactor(
                "低频严格偏移量必须位于 [0.0, 0.5]".to_string(),
            ));
        }
        Ok(())
    }

    fn effective_enter(&self, base: f64, band: CorrelationBand, role: ChannelRole) -> f64 {
        let bias = if band == CorrelationBand::LowBand || role == ChannelRole::SubBass {
            self.low_band_strict_bias
        } else {
            0.0
        };
        (base + bias).clamp(-1.0, 1.0)
    }

    fn effective_exit(&self, base: f64, band: CorrelationBand, role: ChannelRole) -> f64 {
        let bias = if band == CorrelationBand::LowBand || role == ChannelRole::SubBass {
            self.low_band_strict_bias
        } else {
            0.0
        };
        (base + bias).clamp(-1.0, 1.0)
    }

    pub fn classify_enter(
        &self,
        correlation: f64,
        band: CorrelationBand,
        role: ChannelRole,
    ) -> AlarmSeverity {
        if correlation <= self.effective_enter(self.critical_enter, band, role) {
            AlarmSeverity::CriticalCancellation
        } else if correlation <= self.effective_enter(self.warning_enter, band, role) {
            AlarmSeverity::AntiPhaseWarning
        } else if correlation <= self.effective_enter(self.caution_enter, band, role) {
            AlarmSeverity::Caution
        } else {
            AlarmSeverity::Healthy
        }
    }

    pub fn classify_exit(
        &self,
        current: AlarmSeverity,
        correlation: f64,
        band: CorrelationBand,
        role: ChannelRole,
    ) -> AlarmSeverity {
        let mut level = current;
        if level == AlarmSeverity::CriticalCancellation
            && correlation >= self.effective_exit(self.critical_exit, band, role)
        {
            level = AlarmSeverity::AntiPhaseWarning;
        }
        if level == AlarmSeverity::AntiPhaseWarning
            && correlation >= self.effective_exit(self.warning_exit, band, role)
        {
            level = AlarmSeverity::Caution;
        }
        if level == AlarmSeverity::Caution
            && correlation >= self.effective_exit(self.caution_exit, band, role)
        {
            level = AlarmSeverity::Healthy;
        }
        level
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct StereoPairMeasurement {
    pub left_rms: f64,
    pub right_rms: f64,
    pub cross_dot: f64,
    pub correlation: f64,
    pub level_dbfs: f64,
    pub mono_sum_rms: f64,
    pub avg_channel_rms: f64,
    pub mono_loss_db: f64,
    pub side_to_mid_db: f64,
}

fn linear_to_dbfs(val: f64) -> f64 {
    if val <= 1e-6 {
        MIN_DB_FLOOR
    } else {
        (20.0 * val.log10()).max(MIN_DB_FLOOR)
    }
}

pub fn compute_stereo_pair_measurement(
    left: &[f64],
    right: &[f64],
) -> Result<StereoPairMeasurement, CorrelationAlarmError> {
    if left.is_empty() && right.is_empty() {
        return Err(CorrelationAlarmError::EmptySampleBuffer);
    }
    if left.len() != right.len() {
        return Err(CorrelationAlarmError::MismatchedSampleLength {
            left_len: left.len(),
            right_len: right.len(),
        });
    }

    let n = left.len() as f64;
    let mut sum_l2 = 0.0;
    let mut sum_r2 = 0.0;
    let mut sum_lr = 0.0;
    let mut sum_m2 = 0.0;
    let mut sum_s2 = 0.0;

    for (&l, &r) in left.iter().zip(right.iter()) {
        if !l.is_finite() || !r.is_finite() {
            return Err(CorrelationAlarmError::NonFiniteMeasurement(
                "立体声采样缓冲区包含 NaN 或无穷大".to_string(),
            ));
        }
        sum_l2 += l * l;
        sum_r2 += r * r;
        sum_lr += l * r;
        let mid = 0.5 * (l + r);
        let side = 0.5 * (l - r);
        sum_m2 += mid * mid;
        sum_s2 += side * side;
    }

    let left_rms = (sum_l2 / n).sqrt();
    let right_rms = (sum_r2 / n).sqrt();
    let mono_sum_rms = (sum_m2 / n).sqrt();
    let side_rms = (sum_s2 / n).sqrt();
    let avg_channel_rms = 0.5 * (left_rms + right_rms);
    let combined_rms = (0.5 * (sum_l2 + sum_r2) / n).sqrt();
    let level_dbfs = linear_to_dbfs(combined_rms);

    let denom = (sum_l2 * sum_r2).sqrt();
    let correlation = if denom <= EPSILON_ENERGY {
        0.0
    } else {
        (sum_lr / denom).clamp(-1.0, 1.0)
    };

    let mono_loss_db = if avg_channel_rms <= 1e-9 {
        0.0
    } else {
        (linear_to_dbfs(avg_channel_rms) - linear_to_dbfs(mono_sum_rms)).max(0.0)
    };

    let side_to_mid_db = if mono_sum_rms <= 1e-9 && side_rms <= 1e-9 {
        0.0
    } else if mono_sum_rms <= 1e-9 {
        120.0
    } else if side_rms <= 1e-9 {
        MIN_DB_FLOOR
    } else {
        (20.0 * (side_rms / mono_sum_rms).log10()).clamp(MIN_DB_FLOOR, 120.0)
    };

    Ok(StereoPairMeasurement {
        left_rms,
        right_rms,
        cross_dot: sum_lr / n,
        correlation,
        level_dbfs,
        mono_sum_rms,
        avg_channel_rms,
        mono_loss_db,
        side_to_mid_db,
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct CorrelationSampleFrame {
    pub timestamp_ms: u64,
    pub correlation: f64,
    pub level_dbfs: f64,
    pub mono_loss_db: f64,
    pub band: CorrelationBand,
}

impl CorrelationSampleFrame {
    pub fn validate(&self) -> Result<(), CorrelationAlarmError> {
        if !self.correlation.is_finite() {
            return Err(CorrelationAlarmError::NonFiniteMeasurement(
                "相关度数值不是有限值".to_string(),
            ));
        }
        if !(-1.0..=1.0).contains(&self.correlation) {
            return Err(CorrelationAlarmError::CorrelationOutOfRange(format!(
                "相关度 {} 必须位于 [-1.0, 1.0]",
                self.correlation
            )));
        }
        if !self.level_dbfs.is_finite() || !self.mono_loss_db.is_finite() {
            return Err(CorrelationAlarmError::NonFiniteMeasurement(
                "电平或单声道损耗数值不是有限值".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct HysteresisChannelState {
    pub current_severity: AlarmSeverity,
    pub worst_severity: AlarmSeverity,
    pub pending_severity: Option<AlarmSeverity>,
    pub pending_elapsed_ms: u64,
    pub hold_remaining_ms: u64,
    pub last_timestamp_ms: Option<u64>,
    pub last_correlation: f64,
    pub min_correlation: f64,
    pub sum_correlation: f64,
    pub max_mono_loss_db: f64,
    pub total_frames: u64,
    pub active_frames: u64,
    pub gated_silence_frames: u64,
    pub transition_count: u64,
    pub critical_episode_count: u64,
    pub cumulative_alarm_duration_ms: u64,
}

impl HysteresisChannelState {
    fn initial() -> Self {
        Self {
            current_severity: AlarmSeverity::Healthy,
            worst_severity: AlarmSeverity::Healthy,
            pending_severity: None,
            pending_elapsed_ms: 0,
            hold_remaining_ms: 0,
            last_timestamp_ms: None,
            last_correlation: 1.0,
            min_correlation: 1.0,
            sum_correlation: 0.0,
            max_mono_loss_db: 0.0,
            total_frames: 0,
            active_frames: 0,
            gated_silence_frames: 0,
            transition_count: 0,
            critical_episode_count: 0,
            cumulative_alarm_duration_ms: 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AlarmTransitionEvent {
    pub channel_id: String,
    pub timestamp_ms: u64,
    pub from_severity: AlarmSeverity,
    pub to_severity: AlarmSeverity,
    pub correlation: f64,
    pub mono_loss_db: f64,
    pub band: CorrelationBand,
    pub reason_zh: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChannelAuditSummary {
    pub channel_id: String,
    pub role: ChannelRole,
    pub current_severity: AlarmSeverity,
    pub worst_severity: AlarmSeverity,
    pub min_correlation: f64,
    pub avg_correlation: f64,
    pub max_mono_loss_db: f64,
    pub total_frames: u64,
    pub gated_silence_frames: u64,
    pub alarm_duration_ms: u64,
    pub transition_count: u64,
    pub critical_episode_count: u64,
    pub mono_compatible: bool,
    pub finding_zh: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MonoCompatibilityAuditReport {
    pub channels: BTreeMap<String, ChannelAuditSummary>,
    pub active_alarms: BTreeSet<String>,
    pub incompatible_channels: BTreeSet<String>,
    pub highest_severity: AlarmSeverity,
    pub total_transitions: u64,
    pub total_critical_episodes: u64,
    pub fingerprint_fnv1a64: u64,
}

#[derive(Debug, Clone)]
struct ChannelEntry {
    role: ChannelRole,
    config: CorrelationThresholdConfig,
    state: HysteresisChannelState,
}

#[derive(Debug, Clone)]
pub struct ChannelCorrelationAlarmGuard {
    default_config: CorrelationThresholdConfig,
    channels: BTreeMap<String, ChannelEntry>,
    transitions: Vec<AlarmTransitionEvent>,
}

fn fnv1a_update(hash: &mut u64, bytes: &[u8]) {
    for &b in bytes {
        *hash ^= u64::from(b);
        *hash = hash.wrapping_mul(FNV_PRIME);
    }
}

impl ChannelCorrelationAlarmGuard {
    pub fn new(default_config: CorrelationThresholdConfig) -> Result<Self, CorrelationAlarmError> {
        default_config.validate()?;
        Ok(Self {
            default_config,
            channels: BTreeMap::new(),
            transitions: Vec::new(),
        })
    }

    pub fn register_channel(
        &mut self,
        channel_id: &str,
        role: ChannelRole,
        custom_config: Option<CorrelationThresholdConfig>,
    ) -> Result<(), CorrelationAlarmError> {
        let trimmed = channel_id.trim();
        if trimmed.is_empty() {
            return Err(CorrelationAlarmError::EmptyChannelId);
        }
        if self.channels.contains_key(trimmed) {
            return Err(CorrelationAlarmError::DuplicateChannelId(
                trimmed.to_string(),
            ));
        }
        let config = match custom_config {
            Some(cfg) => {
                cfg.validate()?;
                cfg
            }
            None => self.default_config.clone(),
        };
        self.channels.insert(
            trimmed.to_string(),
            ChannelEntry {
                role,
                config,
                state: HysteresisChannelState::initial(),
            },
        );
        Ok(())
    }

    pub fn channel_state(&self, channel_id: &str) -> Option<&HysteresisChannelState> {
        self.channels.get(channel_id).map(|entry| &entry.state)
    }

    pub fn transitions(&self) -> &[AlarmTransitionEvent] {
        &self.transitions
    }

    pub fn reset_channel(&mut self, channel_id: &str) -> Result<(), CorrelationAlarmError> {
        let entry = self
            .channels
            .get_mut(channel_id)
            .ok_or_else(|| CorrelationAlarmError::UnknownChannelId(channel_id.to_string()))?;
        entry.state = HysteresisChannelState::initial();
        Ok(())
    }

    pub fn ingest_stereo_samples(
        &mut self,
        channel_id: &str,
        timestamp_ms: u64,
        band: CorrelationBand,
        left: &[f64],
        right: &[f64],
    ) -> Result<Option<AlarmTransitionEvent>, CorrelationAlarmError> {
        let measurement = compute_stereo_pair_measurement(left, right)?;
        let frame = CorrelationSampleFrame {
            timestamp_ms,
            correlation: measurement.correlation,
            level_dbfs: measurement.level_dbfs,
            mono_loss_db: measurement.mono_loss_db,
            band,
        };
        self.ingest_frame(channel_id, frame)
    }

    pub fn ingest_frame(
        &mut self,
        channel_id: &str,
        frame: CorrelationSampleFrame,
    ) -> Result<Option<AlarmTransitionEvent>, CorrelationAlarmError> {
        frame.validate()?;
        let entry = self
            .channels
            .get_mut(channel_id)
            .ok_or_else(|| CorrelationAlarmError::UnknownChannelId(channel_id.to_string()))?;

        let dt_ms = match entry.state.last_timestamp_ms {
            Some(prev) => {
                if frame.timestamp_ms < prev {
                    return Err(CorrelationAlarmError::NonMonotonicTimestamp {
                        channel_id: channel_id.to_string(),
                        previous_ms: prev,
                        incoming_ms: frame.timestamp_ms,
                    });
                }
                frame.timestamp_ms - prev
            }
            None => 0,
        };

        entry.state.last_timestamp_ms = Some(frame.timestamp_ms);
        entry.state.total_frames += 1;
        if entry.state.current_severity.is_alarm() {
            entry.state.cumulative_alarm_duration_ms = entry
                .state
                .cumulative_alarm_duration_ms
                .saturating_add(dt_ms);
        }

        if frame.level_dbfs < entry.config.min_rms_floor_dbfs {
            entry.state.gated_silence_frames += 1;
            entry.state.pending_severity = None;
            entry.state.pending_elapsed_ms = 0;
            return Ok(None);
        }

        entry.state.active_frames += 1;
        entry.state.last_correlation = frame.correlation;
        if frame.correlation < entry.state.min_correlation {
            entry.state.min_correlation = frame.correlation;
        }
        entry.state.sum_correlation += frame.correlation;
        if frame.mono_loss_db > entry.state.max_mono_loss_db {
            entry.state.max_mono_loss_db = frame.mono_loss_db;
        }

        let current = entry.state.current_severity;
        let enter_target = entry
            .config
            .classify_enter(frame.correlation, frame.band, entry.role);

        if enter_target.rank() > current.rank() {
            entry.state.hold_remaining_ms = entry.config.hold_window_ms;
            if entry.state.pending_severity == Some(enter_target) {
                entry.state.pending_elapsed_ms =
                    entry.state.pending_elapsed_ms.saturating_add(dt_ms);
            } else {
                entry.state.pending_severity = Some(enter_target);
                entry.state.pending_elapsed_ms = dt_ms;
            }
            if entry.state.pending_elapsed_ms >= entry.config.attack_window_ms {
                entry.state.current_severity = enter_target;
                if enter_target.rank() > entry.state.worst_severity.rank() {
                    entry.state.worst_severity = enter_target;
                }
                entry.state.pending_severity = None;
                entry.state.pending_elapsed_ms = 0;
                entry.state.hold_remaining_ms = entry.config.hold_window_ms;
                entry.state.transition_count += 1;
                if enter_target == AlarmSeverity::CriticalCancellation {
                    entry.state.critical_episode_count += 1;
                }
                let event = AlarmTransitionEvent {
                    channel_id: channel_id.to_string(),
                    timestamp_ms: frame.timestamp_ms,
                    from_severity: current,
                    to_severity: enter_target,
                    correlation: frame.correlation,
                    mono_loss_db: frame.mono_loss_db,
                    band: frame.band,
                    reason_zh: format!(
                        "{}相关度降至 {:.3}，持续满足触发窗口后升级为{}",
                        frame.band.label_zh(),
                        frame.correlation,
                        enter_target.label_zh()
                    ),
                };
                self.transitions.push(event.clone());
                return Ok(Some(event));
            }
            return Ok(None);
        }

        let exit_target =
            entry
                .config
                .classify_exit(current, frame.correlation, frame.band, entry.role);

        if exit_target.rank() < current.rank() {
            if entry.state.hold_remaining_ms > 0 {
                entry.state.hold_remaining_ms = entry.state.hold_remaining_ms.saturating_sub(dt_ms);
                entry.state.pending_severity = None;
                entry.state.pending_elapsed_ms = 0;
                return Ok(None);
            }
            if entry.state.pending_severity == Some(exit_target) {
                entry.state.pending_elapsed_ms =
                    entry.state.pending_elapsed_ms.saturating_add(dt_ms);
            } else {
                entry.state.pending_severity = Some(exit_target);
                entry.state.pending_elapsed_ms = dt_ms;
            }
            if entry.state.pending_elapsed_ms >= entry.config.release_window_ms {
                entry.state.current_severity = exit_target;
                entry.state.pending_severity = None;
                entry.state.pending_elapsed_ms = 0;
                entry.state.transition_count += 1;
                let event = AlarmTransitionEvent {
                    channel_id: channel_id.to_string(),
                    timestamp_ms: frame.timestamp_ms,
                    from_severity: current,
                    to_severity: exit_target,
                    correlation: frame.correlation,
                    mono_loss_db: frame.mono_loss_db,
                    band: frame.band,
                    reason_zh: format!(
                        "{}相关度回升至 {:.3}，完成保持与释放窗口后恢复为{}",
                        frame.band.label_zh(),
                        frame.correlation,
                        exit_target.label_zh()
                    ),
                };
                self.transitions.push(event.clone());
                return Ok(Some(event));
            }
            return Ok(None);
        }

        entry.state.pending_severity = None;
        entry.state.pending_elapsed_ms = 0;
        Ok(None)
    }

    pub fn build_audit_report(&self) -> MonoCompatibilityAuditReport {
        let mut channels = BTreeMap::new();
        let mut active_alarms = BTreeSet::new();
        let mut incompatible_channels = BTreeSet::new();
        let mut highest_severity = AlarmSeverity::Healthy;
        let mut total_transitions = 0u64;
        let mut total_critical_episodes = 0u64;
        let mut hash = FNV_OFFSET_BASIS;

        for (id, entry) in &self.channels {
            let st = &entry.state;
            let avg_correlation = if st.active_frames == 0 {
                1.0
            } else {
                (st.sum_correlation / st.active_frames as f64).clamp(-1.0, 1.0)
            };
            let min_correlation = if st.active_frames == 0 {
                1.0
            } else {
                st.min_correlation
            };
            let mono_compatible = !st.worst_severity.is_alarm()
                && st.max_mono_loss_db <= entry.config.max_mono_loss_db;

            let finding_zh = if st.active_frames == 0 {
                "无有效电平帧，暂视为单声道兼容".to_string()
            } else if mono_compatible {
                format!(
                    "单声道兼容通过，最低相关度 {:.3}，最大损耗 {:.2} dB",
                    min_correlation, st.max_mono_loss_db
                )
            } else if st.worst_severity.is_alarm() {
                format!(
                    "存在{}风险，最低相关度 {:.3}，最大损耗 {:.2} dB",
                    st.worst_severity.label_zh(),
                    min_correlation,
                    st.max_mono_loss_db
                )
            } else {
                format!(
                    "单声道叠加损耗超出上限（{:.2} dB > {:.2} dB）",
                    st.max_mono_loss_db, entry.config.max_mono_loss_db
                )
            };

            if st.current_severity.is_alarm() {
                active_alarms.insert(id.clone());
            }
            if !mono_compatible {
                incompatible_channels.insert(id.clone());
            }
            if st.worst_severity.rank() > highest_severity.rank() {
                highest_severity = st.worst_severity;
            }
            total_transitions = total_transitions.saturating_add(st.transition_count);
            total_critical_episodes =
                total_critical_episodes.saturating_add(st.critical_episode_count);

            fnv1a_update(&mut hash, id.as_bytes());
            fnv1a_update(&mut hash, &[entry.role as u8, st.worst_severity.rank()]);
            fnv1a_update(&mut hash, &st.total_frames.to_le_bytes());
            fnv1a_update(&mut hash, &st.transition_count.to_le_bytes());
            fnv1a_update(&mut hash, &st.critical_episode_count.to_le_bytes());
            fnv1a_update(&mut hash, &((mono_compatible as u8).to_le_bytes()));

            channels.insert(
                id.clone(),
                ChannelAuditSummary {
                    channel_id: id.clone(),
                    role: entry.role,
                    current_severity: st.current_severity,
                    worst_severity: st.worst_severity,
                    min_correlation,
                    avg_correlation,
                    max_mono_loss_db: st.max_mono_loss_db,
                    total_frames: st.total_frames,
                    gated_silence_frames: st.gated_silence_frames,
                    alarm_duration_ms: st.cumulative_alarm_duration_ms,
                    transition_count: st.transition_count,
                    critical_episode_count: st.critical_episode_count,
                    mono_compatible,
                    finding_zh,
                },
            );
        }

        MonoCompatibilityAuditReport {
            channels,
            active_alarms,
            incompatible_channels,
            highest_severity,
            total_transitions,
            total_critical_episodes,
            fingerprint_fnv1a64: hash,
        }
    }
}

#[cfg(test)]
mod tests;
