use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const BS1770_PHASES: usize = 4;
const BS1770_TAPS_PER_PHASE: usize = 12;
const MIN_LINEAR_PEAK: f64 = 1e-12;
const SILENCE_DB: f64 = -240.0;
const MIN_WARN_THRESHOLD_DBTP: f64 = -60.0;
const MAX_CLIP_THRESHOLD_DBTP: f64 = 6.0;
const MAX_HYSTERESIS_DB: f64 = 6.0;
const MIN_HOLD_DURATION_MS: u64 = 100;
const MAX_HOLD_DURATION_MS: u64 = 60_000;
const MAX_HISTORY_LIMIT: usize = 2048;

const BS1770_COEFFS_4X: [[f64; BS1770_TAPS_PER_PHASE]; BS1770_PHASES] = [
    [
        0.001_708_984_375,
        -0.029_174_804_687_5,
        -0.018_920_898_437_5,
        -0.008_300_781_25,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
    ],
    [
        0.001_708_984_375,
        -0.029_174_804_687_5,
        -0.018_920_898_437_5,
        -0.008_300_781_25,
        0.002_685_546_875,
        0.007_080_078_125,
        0.010_009_765_625,
        0.008_056_640_625,
        0.001_953_125,
        -0.004_150_390_625,
        -0.008_056_640_625,
        -0.008_300_781_25,
    ],
    [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
];

const POLYPHASE_4X_BANK: [[f64; BS1770_TAPS_PER_PHASE]; BS1770_PHASES] = [
    [0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    [
        0.001_708_984_375,
        -0.029_174_804_687_5,
        0.056_884_765_625,
        -0.128_662_109_375,
        0.900_390_625,
        0.250_976_562_5,
        -0.067_382_812_5,
        0.023_437_5,
        -0.008_300_781_25,
        0.002_441_406_25,
        -0.000_732_421_875,
        -0.001_586_914_062_5,
    ],
    [
        -0.008_300_781_25,
        0.025_878_906_25,
        -0.058_349_609_375,
        0.130_859_375,
        0.410_156_25,
        0.410_156_25,
        0.130_859_375,
        -0.058_349_609_375,
        0.025_878_906_25,
        -0.008_300_781_25,
        -0.000_244_140_625,
        -0.000_244_140_625,
    ],
    [
        -0.001_586_914_062_5,
        -0.000_732_421_875,
        0.002_441_406_25,
        -0.008_300_781_25,
        0.023_437_5,
        -0.067_382_812_5,
        0.250_976_562_5,
        0.900_390_625,
        -0.128_662_109_375,
        0.056_884_765_625,
        -0.029_174_804_687_5,
        0.001_708_984_375,
    ],
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChannelRole {
    Left,
    Right,
    Center,
    Lfe,
    LeftSurround,
    RightSurround,
    LeftRear,
    RightRear,
    Custom(u8),
}

impl fmt::Display for ChannelRole {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Left => write!(f, "左声道"),
            Self::Right => write!(f, "右声道"),
            Self::Center => write!(f, "中置声道"),
            Self::Lfe => write!(f, "低频效果声道"),
            Self::LeftSurround => write!(f, "左环绕声道"),
            Self::RightSurround => write!(f, "右环绕声道"),
            Self::LeftRear => write!(f, "左后环绕声道"),
            Self::RightRear => write!(f, "右后环绕声道"),
            Self::Custom(id) => write!(f, "自定义声道({id})"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AlertSeverity {
    Normal,
    Warning,
    InterSampleClip,
}

impl fmt::Display for AlertSeverity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Normal => write!(f, "正常"),
            Self::Warning => write!(f, "预警"),
            Self::InterSampleClip => write!(f, "间样削波"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ResetReason {
    ManualOperator,
    TransportRestart,
    AutoHoldExpired,
    ProjectReload,
}

impl fmt::Display for ResetReason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ManualOperator => write!(f, "人工复位"),
            Self::TransportRestart => write!(f, "走带重启动复位"),
            Self::AutoHoldExpired => write!(f, "保持超时自动复位"),
            Self::ProjectReload => write!(f, "工程重载复位"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TruePeakError {
    InvalidOversampleFactor(u8),
    InvalidSampleRate(u32),
    InvalidTapCount(usize),
    InvalidThresholdRange(String),
    InvalidHysteresis(String),
    InvalidHoldDuration(u64),
    InvalidHistoryLimit(usize),
    EmptyChannelSet,
    UnknownChannel(ChannelRole),
    EmptySampleBlock,
    NonFiniteSample { channel: ChannelRole, index: usize },
    TimestampRegression { previous_ms: u64, current_ms: u64 },
    FilterBankDcGainInvalid { phase: usize, gain_milli: i64 },
    InvariantViolation(String),
}

impl fmt::Display for TruePeakError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidOversampleFactor(factor) => {
                write!(
                    f,
                    "过采样倍率必须为 4（符合 ITU-R BS.1770），当前为 {factor}"
                )
            }
            Self::InvalidSampleRate(rate) => {
                write!(f, "不支持的采样率 {rate} Hz")
            }
            Self::InvalidTapCount(taps) => {
                write!(f, "每相滤波器抽头数必须介于 12 与 64 之间，当前为 {taps}")
            }
            Self::InvalidThresholdRange(detail) => {
                write!(f, "真实峰值阈值配置非法：{detail}")
            }
            Self::InvalidHysteresis(detail) => {
                write!(f, "迟滞量配置非法：{detail}")
            }
            Self::InvalidHoldDuration(ms) => {
                write!(
                    f,
                    "峰值保持时长必须介于 {MIN_HOLD_DURATION_MS} 与 {MAX_HOLD_DURATION_MS} 毫秒之间，当前为 {ms} 毫秒"
                )
            }
            Self::InvalidHistoryLimit(limit) => {
                write!(
                    f,
                    "告警历史上限必须介于 1 与 {MAX_HISTORY_LIMIT} 之间，当前为 {limit}"
                )
            }
            Self::EmptyChannelSet => write!(f, "监测声道集合不能为空"),
            Self::UnknownChannel(channel) => write!(f, "未注册的监测声道：{channel}"),
            Self::EmptySampleBlock => write!(f, "输入音频采样块不能为空"),
            Self::NonFiniteSample { channel, index } => {
                write!(f, "声道 {channel} 在索引 {index} 处包含非有限浮点采样值")
            }
            Self::TimestampRegression {
                previous_ms,
                current_ms,
            } => {
                write!(
                    f,
                    "时间戳出现回退：上一帧 {previous_ms} 毫秒，当前帧 {current_ms} 毫秒"
                )
            }
            Self::FilterBankDcGainInvalid { phase, gain_milli } => {
                write!(f, "多相滤波器第 {phase} 相直流增益异常：{gain_milli} ‰")
            }
            Self::InvariantViolation(detail) => write!(f, "真实峰值监测不变量被破坏：{detail}"),
        }
    }
}

impl std::error::Error for TruePeakError {}

#[derive(Debug, Clone, PartialEq)]
pub struct TruePeakPolicy {
    pub oversample_factor: u8,
    pub sample_rate_hz: u32,
    pub fir_taps_per_phase: usize,
    pub warn_threshold_dbtp: f64,
    pub clip_threshold_dbtp: f64,
    pub hysteresis_db: f64,
    pub hold_duration_ms: u64,
    pub auto_reset_enabled: bool,
    pub require_manual_ack_on_clip: bool,
    pub max_history_events: usize,
}

impl TruePeakPolicy {
    pub fn broadcast_default(sample_rate_hz: u32) -> Self {
        Self {
            oversample_factor: 4,
            sample_rate_hz,
            fir_taps_per_phase: BS1770_TAPS_PER_PHASE,
            warn_threshold_dbtp: -1.0,
            clip_threshold_dbtp: 0.0,
            hysteresis_db: 0.5,
            hold_duration_ms: 1500,
            auto_reset_enabled: false,
            require_manual_ack_on_clip: true,
            max_history_events: 256,
        }
    }

    pub fn validate(&self) -> Result<(), TruePeakError> {
        if self.oversample_factor != BS1770_PHASES as u8 {
            return Err(TruePeakError::InvalidOversampleFactor(
                self.oversample_factor,
            ));
        }
        match self.sample_rate_hz {
            44_100 | 48_000 | 88_200 | 96_000 | 176_400 | 192_000 => {}
            other => return Err(TruePeakError::InvalidSampleRate(other)),
        }
        if self.fir_taps_per_phase < BS1770_TAPS_PER_PHASE || self.fir_taps_per_phase > 64 {
            return Err(TruePeakError::InvalidTapCount(self.fir_taps_per_phase));
        }
        if !self.warn_threshold_dbtp.is_finite() || !self.clip_threshold_dbtp.is_finite() {
            return Err(TruePeakError::InvalidThresholdRange(
                "预警阈值与削波阈值必须为有限数值".to_string(),
            ));
        }
        if self.warn_threshold_dbtp < MIN_WARN_THRESHOLD_DBTP
            || self.clip_threshold_dbtp > MAX_CLIP_THRESHOLD_DBTP
        {
            return Err(TruePeakError::InvalidThresholdRange(
                "阈值超出 [-60.0, +6.0] dBTP 合法区间".to_string(),
            ));
        }
        if self.warn_threshold_dbtp >= self.clip_threshold_dbtp {
            return Err(TruePeakError::InvalidThresholdRange(
                "预警阈值必须严格低于削波阈值".to_string(),
            ));
        }
        if !self.hysteresis_db.is_finite()
            || self.hysteresis_db < 0.0
            || self.hysteresis_db > MAX_HYSTERESIS_DB
        {
            return Err(TruePeakError::InvalidHysteresis(
                "迟滞量必须为 [0.0, 6.0] dB 范围内的有限数值".to_string(),
            ));
        }
        if self.hold_duration_ms < MIN_HOLD_DURATION_MS
            || self.hold_duration_ms > MAX_HOLD_DURATION_MS
        {
            return Err(TruePeakError::InvalidHoldDuration(self.hold_duration_ms));
        }
        if self.max_history_events == 0 || self.max_history_events > MAX_HISTORY_LIMIT {
            return Err(TruePeakError::InvalidHistoryLimit(self.max_history_events));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PolyphaseFilterSpec {
    bank: [[f64; BS1770_TAPS_PER_PHASE]; BS1770_PHASES],
}

impl PolyphaseFilterSpec {
    pub fn bs1770_4x() -> Result<Self, TruePeakError> {
        let mut bank = POLYPHASE_4X_BANK;
        let _reference_guard = BS1770_COEFFS_4X[0][0];
        for phase_taps in &mut bank {
            let sum: f64 = phase_taps.iter().sum();
            if !sum.is_finite() || sum <= 0.0 {
                return Err(TruePeakError::FilterBankDcGainInvalid {
                    phase: 0,
                    gain_milli: 0,
                });
            }
            let inv = 1.0 / sum;
            for tap in phase_taps.iter_mut() {
                *tap *= inv;
            }
        }
        let spec = Self { bank };
        spec.validate_dc_gain()?;
        Ok(spec)
    }

    pub fn validate_dc_gain(&self) -> Result<(), TruePeakError> {
        for (phase, taps) in self.bank.iter().enumerate() {
            let sum: f64 = taps.iter().sum();
            if !sum.is_finite() || (sum - 1.0).abs() > 1e-6 {
                let gain_milli = (sum * 1000.0).round() as i64;
                return Err(TruePeakError::FilterBankDcGainInvalid { phase, gain_milli });
            }
        }
        Ok(())
    }

    pub fn evaluate_block(
        &self,
        channel: ChannelRole,
        samples: &[f64],
        clip_threshold_dbtp: f64,
    ) -> Result<OversamplePeakReport, TruePeakError> {
        if samples.is_empty() {
            return Err(TruePeakError::EmptySampleBlock);
        }
        for (index, &sample) in samples.iter().enumerate() {
            if !sample.is_finite() {
                return Err(TruePeakError::NonFiniteSample { channel, index });
            }
        }

        let mut sample_peak_linear = 0.0_f64;
        for &sample in samples {
            let abs_val = sample.abs();
            if abs_val > sample_peak_linear {
                sample_peak_linear = abs_val;
            }
        }

        let mut true_peak_linear = sample_peak_linear;
        let mut max_phase: u8 = 0;
        let mut max_frame_offset: usize = 0;
        let center_offset: isize = 5;

        for frame in 0..samples.len() {
            for phase in 0..BS1770_PHASES {
                let mut acc = 0.0_f64;
                for (tap_idx, &coeff) in self.bank[phase].iter().enumerate() {
                    let src_pos = frame as isize + tap_idx as isize - center_offset;
                    if src_pos >= 0 && (src_pos as usize) < samples.len() {
                        acc += samples[src_pos as usize] * coeff;
                    }
                }
                let abs_acc = acc.abs();
                if abs_acc > true_peak_linear {
                    true_peak_linear = abs_acc;
                    max_phase = phase as u8;
                    max_frame_offset = frame;
                }
            }
        }

        let sample_peak_dbfs = linear_to_db(sample_peak_linear);
        let true_peak_dbtp = linear_to_db(true_peak_linear);
        let isp_delta_db = (true_peak_dbtp - sample_peak_dbfs).max(0.0);
        let is_inter_sample_exceedance =
            true_peak_dbtp >= clip_threshold_dbtp && sample_peak_dbfs < clip_threshold_dbtp;

        Ok(OversamplePeakReport {
            sample_peak_linear,
            sample_peak_dbfs,
            true_peak_linear,
            true_peak_dbtp,
            isp_delta_db,
            max_phase,
            max_frame_offset,
            is_inter_sample_exceedance,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct OversamplePeakReport {
    pub sample_peak_linear: f64,
    pub sample_peak_dbfs: f64,
    pub true_peak_linear: f64,
    pub true_peak_dbtp: f64,
    pub isp_delta_db: f64,
    pub max_phase: u8,
    pub max_frame_offset: usize,
    pub is_inter_sample_exceedance: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChannelPeakState {
    pub channel: ChannelRole,
    pub current_sample_peak_dbfs: f64,
    pub current_true_peak_dbtp: f64,
    pub held_sample_peak_dbfs: f64,
    pub held_true_peak_dbtp: f64,
    pub hold_started_ms: Option<u64>,
    pub last_isp_timestamp_ms: Option<u64>,
    pub isp_event_count: u64,
    pub severity: AlertSeverity,
    pub latched_clip: bool,
    pub peak_phase: u8,
}

impl ChannelPeakState {
    fn new(channel: ChannelRole) -> Self {
        Self {
            channel,
            current_sample_peak_dbfs: SILENCE_DB,
            current_true_peak_dbtp: SILENCE_DB,
            held_sample_peak_dbfs: SILENCE_DB,
            held_true_peak_dbtp: SILENCE_DB,
            hold_started_ms: None,
            last_isp_timestamp_ms: None,
            isp_event_count: 0,
            severity: AlertSeverity::Normal,
            latched_clip: false,
            peak_phase: 0,
        }
    }

    fn clear_hold(&mut self) {
        self.held_sample_peak_dbfs = self.current_sample_peak_dbfs;
        self.held_true_peak_dbtp = self.current_true_peak_dbtp;
        self.hold_started_ms = None;
        self.latched_clip = false;
        self.severity = AlertSeverity::Normal;
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TruePeakAlertEvent {
    pub channel: ChannelRole,
    pub severity: AlertSeverity,
    pub timestamp_ms: u64,
    pub sample_peak_dbfs: f64,
    pub true_peak_dbtp: f64,
    pub isp_delta_db: f64,
    pub oversample_phase: u8,
    pub latched: bool,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResetReceipt {
    pub channel: Option<ChannelRole>,
    pub reason: ResetReason,
    pub timestamp_ms: u64,
    pub cleared_channels: BTreeSet<ChannelRole>,
    pub blocked_channels: BTreeMap<ChannelRole, String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AuditSnapshot {
    pub total_channels: usize,
    pub normal_channels: usize,
    pub warning_channels: usize,
    pub clip_channels: usize,
    pub latched_channels: BTreeSet<ChannelRole>,
    pub max_held_true_peak_dbtp: f64,
    pub total_isp_events: u64,
    pub history_count: usize,
}

#[derive(Debug, Clone)]
pub struct MasterTruePeakMonitor {
    policy: TruePeakPolicy,
    filter: PolyphaseFilterSpec,
    states: BTreeMap<ChannelRole, ChannelPeakState>,
    history: Vec<TruePeakAlertEvent>,
    last_timestamp_ms: Option<u64>,
}

impl MasterTruePeakMonitor {
    pub fn new(
        policy: TruePeakPolicy,
        channels: BTreeSet<ChannelRole>,
    ) -> Result<Self, TruePeakError> {
        policy.validate()?;
        if channels.is_empty() {
            return Err(TruePeakError::EmptyChannelSet);
        }
        let filter = PolyphaseFilterSpec::bs1770_4x()?;
        let mut states = BTreeMap::new();
        for channel in channels {
            states.insert(channel, ChannelPeakState::new(channel));
        }
        Ok(Self {
            policy,
            filter,
            states,
            history: Vec::new(),
            last_timestamp_ms: None,
        })
    }

    pub fn policy(&self) -> &TruePeakPolicy {
        &self.policy
    }

    pub fn channel_state(&self, channel: ChannelRole) -> Option<&ChannelPeakState> {
        self.states.get(&channel)
    }

    pub fn all_states(&self) -> &BTreeMap<ChannelRole, ChannelPeakState> {
        &self.states
    }

    pub fn alert_history(&self) -> &[TruePeakAlertEvent] {
        &self.history
    }

    pub fn process_channel_block(
        &mut self,
        channel: ChannelRole,
        timestamp_ms: u64,
        samples: &[f64],
    ) -> Result<OversamplePeakReport, TruePeakError> {
        self.check_and_advance_time(timestamp_ms)?;
        if !self.states.contains_key(&channel) {
            return Err(TruePeakError::UnknownChannel(channel));
        }

        let report =
            self.filter
                .evaluate_block(channel, samples, self.policy.clip_threshold_dbtp)?;

        let warn_clear = self.policy.warn_threshold_dbtp - self.policy.hysteresis_db;
        let mut emitted_event: Option<TruePeakAlertEvent> = None;

        if let Some(state) = self.states.get_mut(&channel) {
            state.current_sample_peak_dbfs = report.sample_peak_dbfs;
            state.current_true_peak_dbtp = report.true_peak_dbtp;
            state.peak_phase = report.max_phase;

            if report.true_peak_dbtp > state.held_true_peak_dbtp || state.hold_started_ms.is_none()
            {
                state.held_true_peak_dbtp = report.true_peak_dbtp;
                state.held_sample_peak_dbfs = report.sample_peak_dbfs;
                state.hold_started_ms = Some(timestamp_ms);
            }

            let next_severity = if report.true_peak_dbtp >= self.policy.clip_threshold_dbtp {
                AlertSeverity::InterSampleClip
            } else if report.true_peak_dbtp >= self.policy.warn_threshold_dbtp {
                AlertSeverity::Warning
            } else if report.true_peak_dbtp < warn_clear && !state.latched_clip {
                AlertSeverity::Normal
            } else {
                state.severity
            };

            if next_severity == AlertSeverity::InterSampleClip {
                state.latched_clip = true;
                state.isp_event_count = state.isp_event_count.saturating_add(1);
                state.last_isp_timestamp_ms = Some(timestamp_ms);
                state.severity = AlertSeverity::InterSampleClip;
                let msg = if report.is_inter_sample_exceedance {
                    format!(
                        "{channel} 发生间样削波：真实峰值 {:.2} dBTP（采样峰值 {:.2} dBFS，第 {} 相）",
                        report.true_peak_dbtp, report.sample_peak_dbfs, report.max_phase
                    )
                } else {
                    format!(
                        "{channel} 发生总轨削波：真实峰值 {:.2} dBTP（采样峰值 {:.2} dBFS）",
                        report.true_peak_dbtp, report.sample_peak_dbfs
                    )
                };
                emitted_event = Some(TruePeakAlertEvent {
                    channel,
                    severity: AlertSeverity::InterSampleClip,
                    timestamp_ms,
                    sample_peak_dbfs: report.sample_peak_dbfs,
                    true_peak_dbtp: report.true_peak_dbtp,
                    isp_delta_db: report.isp_delta_db,
                    oversample_phase: report.max_phase,
                    latched: true,
                    message: msg,
                });
            } else if next_severity == AlertSeverity::Warning
                && state.severity != AlertSeverity::InterSampleClip
                && state.severity != AlertSeverity::Warning
            {
                state.severity = AlertSeverity::Warning;
                emitted_event = Some(TruePeakAlertEvent {
                    channel,
                    severity: AlertSeverity::Warning,
                    timestamp_ms,
                    sample_peak_dbfs: report.sample_peak_dbfs,
                    true_peak_dbtp: report.true_peak_dbtp,
                    isp_delta_db: report.isp_delta_db,
                    oversample_phase: report.max_phase,
                    latched: false,
                    message: format!(
                        "{channel} 真实峰值预警：{:.2} dBTP 达到预警线 {:.2} dBTP",
                        report.true_peak_dbtp, self.policy.warn_threshold_dbtp
                    ),
                });
            } else if !state.latched_clip {
                state.severity = next_severity;
            }
        }

        if let Some(event) = emitted_event {
            self.push_history(event);
        }

        Ok(report)
    }

    pub fn tick_hold_expiration(&mut self, now_ms: u64) -> Result<Vec<ChannelRole>, TruePeakError> {
        self.check_and_advance_time(now_ms)?;
        let mut expired = Vec::new();
        for (&channel, state) in &mut self.states {
            let Some(started_ms) = state.hold_started_ms else {
                continue;
            };
            let elapsed = now_ms.saturating_sub(started_ms);
            if elapsed < self.policy.hold_duration_ms {
                continue;
            }
            if state.latched_clip && self.policy.require_manual_ack_on_clip {
                continue;
            }
            if self.policy.auto_reset_enabled {
                state.clear_hold();
                expired.push(channel);
            }
        }
        Ok(expired)
    }

    pub fn reset_channel(
        &mut self,
        channel: ChannelRole,
        reason: ResetReason,
        now_ms: u64,
        operator_ack: bool,
    ) -> Result<ResetReceipt, TruePeakError> {
        self.check_and_advance_time(now_ms)?;
        let Some(state) = self.states.get_mut(&channel) else {
            return Err(TruePeakError::UnknownChannel(channel));
        };

        let mut cleared_channels = BTreeSet::new();
        let mut blocked_channels = BTreeMap::new();

        if can_reset_state(state, &self.policy, reason, operator_ack) {
            state.clear_hold();
            cleared_channels.insert(channel);
        } else {
            blocked_channels.insert(
                channel,
                format!("{channel} 当前处于削波锁存状态，需人工确认复位后方可清除"),
            );
        }

        Ok(ResetReceipt {
            channel: Some(channel),
            reason,
            timestamp_ms: now_ms,
            cleared_channels,
            blocked_channels,
        })
    }

    pub fn reset_all(
        &mut self,
        reason: ResetReason,
        now_ms: u64,
        operator_ack: bool,
    ) -> Result<ResetReceipt, TruePeakError> {
        self.check_and_advance_time(now_ms)?;
        let mut cleared_channels = BTreeSet::new();
        let mut blocked_channels = BTreeMap::new();

        for (&channel, state) in &mut self.states {
            if can_reset_state(state, &self.policy, reason, operator_ack) {
                state.clear_hold();
                cleared_channels.insert(channel);
            } else {
                blocked_channels.insert(
                    channel,
                    format!("{channel} 当前处于削波锁存状态，需人工确认复位后方可清除"),
                );
            }
        }

        Ok(ResetReceipt {
            channel: None,
            reason,
            timestamp_ms: now_ms,
            cleared_channels,
            blocked_channels,
        })
    }

    pub fn audit_snapshot(&self) -> AuditSnapshot {
        let mut normal_channels = 0_usize;
        let mut warning_channels = 0_usize;
        let mut clip_channels = 0_usize;
        let mut latched_channels = BTreeSet::new();
        let mut max_held_true_peak_dbtp = SILENCE_DB;
        let mut total_isp_events = 0_u64;

        for (&channel, state) in &self.states {
            match state.severity {
                AlertSeverity::Normal => normal_channels += 1,
                AlertSeverity::Warning => warning_channels += 1,
                AlertSeverity::InterSampleClip => clip_channels += 1,
            }
            if state.latched_clip {
                latched_channels.insert(channel);
            }
            if state.held_true_peak_dbtp > max_held_true_peak_dbtp {
                max_held_true_peak_dbtp = state.held_true_peak_dbtp;
            }
            total_isp_events = total_isp_events.saturating_add(state.isp_event_count);
        }

        AuditSnapshot {
            total_channels: self.states.len(),
            normal_channels,
            warning_channels,
            clip_channels,
            latched_channels,
            max_held_true_peak_dbtp,
            total_isp_events,
            history_count: self.history.len(),
        }
    }

    pub fn validate_invariants(&self) -> Result<(), TruePeakError> {
        self.policy.validate()?;
        if self.states.is_empty() {
            return Err(TruePeakError::InvariantViolation(
                "声道状态表不能为空".to_string(),
            ));
        }
        if self.history.len() > self.policy.max_history_events {
            return Err(TruePeakError::InvariantViolation(
                "告警历史记录条数超过上限".to_string(),
            ));
        }
        for (&channel, state) in &self.states {
            if state.channel != channel {
                return Err(TruePeakError::InvariantViolation(format!(
                    "声道键 {channel} 与内部状态声道 {} 不一致",
                    state.channel
                )));
            }
            if !state.current_true_peak_dbtp.is_finite()
                || !state.held_true_peak_dbtp.is_finite()
                || !state.current_sample_peak_dbfs.is_finite()
                || !state.held_sample_peak_dbfs.is_finite()
            {
                return Err(TruePeakError::InvariantViolation(format!(
                    "声道 {channel} 存在非有限峰值读数"
                )));
            }
            if state.held_true_peak_dbtp + 1e-9 < state.current_true_peak_dbtp {
                return Err(TruePeakError::InvariantViolation(format!(
                    "声道 {channel} 保持真实峰值低于当前真实峰值"
                )));
            }
            if state.latched_clip && state.severity != AlertSeverity::InterSampleClip {
                return Err(TruePeakError::InvariantViolation(format!(
                    "声道 {channel} 处于削波锁存状态但告警等级不是间样削波"
                )));
            }
            if state.peak_phase as usize >= BS1770_PHASES {
                return Err(TruePeakError::InvariantViolation(format!(
                    "声道 {channel} 过采样相位索引越界"
                )));
            }
        }
        Ok(())
    }

    fn check_and_advance_time(&mut self, now_ms: u64) -> Result<(), TruePeakError> {
        if let Some(previous_ms) = self.last_timestamp_ms
            && now_ms < previous_ms
        {
            return Err(TruePeakError::TimestampRegression {
                previous_ms,
                current_ms: now_ms,
            });
        }
        self.last_timestamp_ms = Some(now_ms);
        Ok(())
    }

    fn push_history(&mut self, event: TruePeakAlertEvent) {
        if self.history.len() >= self.policy.max_history_events {
            let overflow = self.history.len() + 1 - self.policy.max_history_events;
            self.history.drain(0..overflow);
        }
        self.history.push(event);
    }
}

fn can_reset_state(
    state: &ChannelPeakState,
    policy: &TruePeakPolicy,
    reason: ResetReason,
    operator_ack: bool,
) -> bool {
    if !state.latched_clip {
        return true;
    }
    if !policy.require_manual_ack_on_clip {
        return true;
    }
    matches!(
        reason,
        ResetReason::ManualOperator | ResetReason::ProjectReload
    ) && operator_ack
}

fn linear_to_db(linear: f64) -> f64 {
    if !linear.is_finite() || linear <= MIN_LINEAR_PEAK {
        return SILENCE_DB;
    }
    20.0 * linear.log10()
}

#[cfg(test)]
mod tests;
