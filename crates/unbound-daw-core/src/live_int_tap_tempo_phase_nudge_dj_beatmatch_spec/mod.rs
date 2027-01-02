use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const MICROS_PER_MINUTE: f64 = 60_000_000.0;
const MICROS_PER_SECOND: f64 = 1_000_000.0;
const MICROS_PER_MILLI: f64 = 1_000.0;
const MIN_ALLOWED_BPM: f64 = 20.0;
const MAX_ALLOWED_BPM: f64 = 400.0;
const MAX_HISTORY_TAPS_LIMIT: usize = 64;
const MAX_AUDIT_EVENTS_LIMIT: usize = 256;
const DEFAULT_EPSILON_PCT: f64 = 0.001;
const MIN_VALID_DENOM: f64 = 1.0e-9;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TapWeightMode {
    UniformMean,
    ExponentialRecency,
    MedianFiltered,
}

impl TapWeightMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::UniformMean => "uniform_mean",
            Self::ExponentialRecency => "exponential_recency",
            Self::MedianFiltered => "median_filtered",
        }
    }

    pub fn from_code(code: &str) -> Result<Self, TapNudgeError> {
        match code {
            "uniform_mean" => Ok(Self::UniformMean),
            "exponential_recency" => Ok(Self::ExponentialRecency),
            "median_filtered" => Ok(Self::MedianFiltered),
            _ => Err(TapNudgeError::InvalidConfig(format!(
                "不支持的打拍测速加权模式：{code}"
            ))),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TempoMultiplier {
    Half,
    Normal,
    Double,
}

impl TempoMultiplier {
    pub fn factor(self) -> f64 {
        match self {
            Self::Half => 0.5,
            Self::Normal => 1.0,
            Self::Double => 2.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum NudgeDirection {
    Neutral,
    PushForward,
    PullBack,
}

impl NudgeDirection {
    pub fn sign(self) -> f64 {
        match self {
            Self::Neutral => 0.0,
            Self::PushForward => 1.0,
            Self::PullBack => -1.0,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Neutral => "neutral",
            Self::PushForward => "push_forward",
            Self::PullBack => "pull_back",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ReturnCurve {
    Linear,
    ExponentialDecay,
    SmoothStep,
}

impl ReturnCurve {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Linear => "linear",
            Self::ExponentialDecay => "exponential_decay",
            Self::SmoothStep => "smooth_step",
        }
    }

    pub fn from_code(code: &str) -> Result<Self, TapNudgeError> {
        match code {
            "linear" => Ok(Self::Linear),
            "exponential_decay" => Ok(Self::ExponentialDecay),
            "smooth_step" => Ok(Self::SmoothStep),
            _ => Err(TapNudgeError::InvalidConfig(format!(
                "不支持的平滑回弹曲线类型：{code}"
            ))),
        }
    }

    pub fn remaining_weight(self, progress: f64) -> f64 {
        let t = progress.clamp(0.0, 1.0);
        match self {
            Self::Linear => 1.0 - t,
            Self::ExponentialDecay => {
                let raw = (-5.0 * t).exp();
                let tail = (-5.0_f64).exp();
                ((raw - tail) / (1.0 - tail)).clamp(0.0, 1.0)
            }
            Self::SmoothStep => {
                let s = t * t * (3.0 - 2.0 * t);
                (1.0 - s).clamp(0.0, 1.0)
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum NudgeLifecycleState {
    Idle,
    Holding,
    Returning,
    LockedDriftCorrection,
}

impl NudgeLifecycleState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::Holding => "holding",
            Self::Returning => "returning",
            Self::LockedDriftCorrection => "locked_drift_correction",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AuditEventKind {
    TapAccepted,
    TapRejectedDebounce,
    TapWindowReset,
    NudgeStarted,
    NudgeReleased,
    NudgeReturnedIdle,
    TempoMultiplied,
    TempoReset,
    DriftAnchorRebased,
    DriftCorrectionApplied,
    DriftCorrectionClamped,
    NonFiniteSanitized,
}

impl AuditEventKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::TapAccepted => "tap_accepted",
            Self::TapRejectedDebounce => "tap_rejected_debounce",
            Self::TapWindowReset => "tap_window_reset",
            Self::NudgeStarted => "nudge_started",
            Self::NudgeReleased => "nudge_released",
            Self::NudgeReturnedIdle => "nudge_returned_idle",
            Self::TempoMultiplied => "tempo_multiplied",
            Self::TempoReset => "tempo_reset",
            Self::DriftAnchorRebased => "drift_anchor_rebased",
            Self::DriftCorrectionApplied => "drift_correction_applied",
            Self::DriftCorrectionClamped => "drift_correction_clamped",
            Self::NonFiniteSanitized => "non_finite_sanitized",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum TapNudgeError {
    InvalidConfig(String),
    InvalidTimestamp(String),
    InvalidIntensity(String),
    InvalidTempo(String),
    NonFiniteInput(String),
    InsufficientTaps(String),
}

impl fmt::Display for TapNudgeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfig(msg) => write!(f, "配置参数无效：{msg}"),
            Self::InvalidTimestamp(msg) => write!(f, "时间戳无效：{msg}"),
            Self::InvalidIntensity(msg) => write!(f, "微调强度无效：{msg}"),
            Self::InvalidTempo(msg) => write!(f, "速度参数无效：{msg}"),
            Self::NonFiniteInput(msg) => write!(f, "输入包含非有限数值：{msg}"),
            Self::InsufficientTaps(msg) => write!(f, "打拍样本不足：{msg}"),
        }
    }
}

impl std::error::Error for TapNudgeError {}

#[derive(Debug, Clone, PartialEq)]
pub struct TapTempoNudgeConfig {
    pub min_bpm: f64,
    pub max_bpm: f64,
    pub min_taps: usize,
    pub max_taps: usize,
    pub tap_timeout_ms: u64,
    pub debounce_ms: u64,
    pub outlier_ratio: f64,
    pub weight_mode: TapWeightMode,
    pub recency_alpha: f64,
    pub max_nudge_pct: f64,
    pub return_duration_ms: u64,
    pub return_curve: ReturnCurve,
    pub return_epsilon_pct: f64,
    pub drift_deadband_beats: f64,
    pub drift_proportional_gain: f64,
    pub max_drift_correction_ppm: f64,
    pub latch_tempo_bend_ratio: f64,
    pub max_audit_events: usize,
}

impl Default for TapTempoNudgeConfig {
    fn default() -> Self {
        Self {
            min_bpm: 40.0,
            max_bpm: 240.0,
            min_taps: 3,
            max_taps: 8,
            tap_timeout_ms: 2_500,
            debounce_ms: 120,
            outlier_ratio: 0.35,
            weight_mode: TapWeightMode::ExponentialRecency,
            recency_alpha: 0.45,
            max_nudge_pct: 8.0,
            return_duration_ms: 180,
            return_curve: ReturnCurve::SmoothStep,
            return_epsilon_pct: DEFAULT_EPSILON_PCT,
            drift_deadband_beats: 0.002,
            drift_proportional_gain: 0.65,
            max_drift_correction_ppm: 1_500.0,
            latch_tempo_bend_ratio: 0.0,
            max_audit_events: 128,
        }
    }
}

impl TapTempoNudgeConfig {
    pub fn validate(&self) -> Result<(), TapNudgeError> {
        if !self.min_bpm.is_finite() || !self.max_bpm.is_finite() {
            return Err(TapNudgeError::InvalidConfig(
                "速度上下限必须为有限数值".to_string(),
            ));
        }
        if self.min_bpm < MIN_ALLOWED_BPM || self.max_bpm > MAX_ALLOWED_BPM {
            return Err(TapNudgeError::InvalidConfig(
                "速度上下限超出允许范围（20.0 至 400.0 BPM）".to_string(),
            ));
        }
        if self.min_bpm >= self.max_bpm {
            return Err(TapNudgeError::InvalidConfig(
                "最小速度必须严格小于最大速度".to_string(),
            ));
        }
        if self.min_taps < 2 {
            return Err(TapNudgeError::InvalidConfig(
                "最小打拍次数不能少于 2 次".to_string(),
            ));
        }
        if self.max_taps < self.min_taps || self.max_taps > MAX_HISTORY_TAPS_LIMIT {
            return Err(TapNudgeError::InvalidConfig(
                "最大打拍历史窗口必须在最小打拍次数与 64 之间".to_string(),
            ));
        }
        if self.tap_timeout_ms <= self.debounce_ms {
            return Err(TapNudgeError::InvalidConfig(
                "打拍超时阈值必须大于防抖最小间隔".to_string(),
            ));
        }
        if !self.outlier_ratio.is_finite() || self.outlier_ratio <= 0.0 || self.outlier_ratio >= 1.0
        {
            return Err(TapNudgeError::InvalidConfig(
                "异常间隔剔除比例必须在 (0.0, 1.0) 开区间内".to_string(),
            ));
        }
        if !self.recency_alpha.is_finite() || self.recency_alpha <= 0.0 || self.recency_alpha > 1.0
        {
            return Err(TapNudgeError::InvalidConfig(
                "指数近期加权系数必须在 (0.0, 1.0] 范围内".to_string(),
            ));
        }
        if !self.max_nudge_pct.is_finite() || self.max_nudge_pct <= 0.0 || self.max_nudge_pct > 25.0
        {
            return Err(TapNudgeError::InvalidConfig(
                "瞬时相位微调最大百分比必须在 (0.0, 25.0] 范围内".to_string(),
            ));
        }
        if self.return_duration_ms == 0 || self.return_duration_ms > 5_000 {
            return Err(TapNudgeError::InvalidConfig(
                "平滑回弹时长必须在 1 至 5000 毫秒之间".to_string(),
            ));
        }
        if !self.return_epsilon_pct.is_finite()
            || self.return_epsilon_pct <= 0.0
            || self.return_epsilon_pct >= self.max_nudge_pct
        {
            return Err(TapNudgeError::InvalidConfig(
                "回弹归零死区阈值必须为正数且小于最大微调百分比".to_string(),
            ));
        }
        if !self.drift_deadband_beats.is_finite()
            || self.drift_deadband_beats < 0.0
            || self.drift_deadband_beats > 0.25
        {
            return Err(TapNudgeError::InvalidConfig(
                "防漂移死区拍差必须在 [0.0, 0.25] 范围内".to_string(),
            ));
        }
        if !self.drift_proportional_gain.is_finite()
            || self.drift_proportional_gain < 0.0
            || self.drift_proportional_gain > 10.0
        {
            return Err(TapNudgeError::InvalidConfig(
                "防漂移比例阻尼增益必须在 [0.0, 10.0] 范围内".to_string(),
            ));
        }
        if !self.max_drift_correction_ppm.is_finite()
            || self.max_drift_correction_ppm < 0.0
            || self.max_drift_correction_ppm > 20_000.0
        {
            return Err(TapNudgeError::InvalidConfig(
                "最大防漂移校正速率必须在 [0.0, 20000.0] ppm 范围内".to_string(),
            ));
        }
        if !self.latch_tempo_bend_ratio.is_finite()
            || self.latch_tempo_bend_ratio < 0.0
            || self.latch_tempo_bend_ratio > 0.5
        {
            return Err(TapNudgeError::InvalidConfig(
                "速度顺带微调锁定比例必须在 [0.0, 0.5] 范围内".to_string(),
            ));
        }
        if self.max_audit_events == 0 || self.max_audit_events > MAX_AUDIT_EVENTS_LIMIT {
            return Err(TapNudgeError::InvalidConfig(
                "审计日志上限必须在 1 至 256 之间".to_string(),
            ));
        }
        Ok(())
    }

    pub fn to_kv_map(&self) -> BTreeMap<String, String> {
        let mut map = BTreeMap::new();
        map.insert("min_bpm".to_string(), format!("{:.4}", self.min_bpm));
        map.insert("max_bpm".to_string(), format!("{:.4}", self.max_bpm));
        map.insert("min_taps".to_string(), self.min_taps.to_string());
        map.insert("max_taps".to_string(), self.max_taps.to_string());
        map.insert(
            "tap_timeout_ms".to_string(),
            self.tap_timeout_ms.to_string(),
        );
        map.insert("debounce_ms".to_string(), self.debounce_ms.to_string());
        map.insert(
            "outlier_ratio".to_string(),
            format!("{:.4}", self.outlier_ratio),
        );
        map.insert(
            "weight_mode".to_string(),
            self.weight_mode.as_str().to_string(),
        );
        map.insert(
            "recency_alpha".to_string(),
            format!("{:.4}", self.recency_alpha),
        );
        map.insert(
            "max_nudge_pct".to_string(),
            format!("{:.4}", self.max_nudge_pct),
        );
        map.insert(
            "return_duration_ms".to_string(),
            self.return_duration_ms.to_string(),
        );
        map.insert(
            "return_curve".to_string(),
            self.return_curve.as_str().to_string(),
        );
        map.insert(
            "return_epsilon_pct".to_string(),
            format!("{:.6}", self.return_epsilon_pct),
        );
        map.insert(
            "drift_deadband_beats".to_string(),
            format!("{:.6}", self.drift_deadband_beats),
        );
        map.insert(
            "drift_proportional_gain".to_string(),
            format!("{:.4}", self.drift_proportional_gain),
        );
        map.insert(
            "max_drift_correction_ppm".to_string(),
            format!("{:.4}", self.max_drift_correction_ppm),
        );
        map.insert(
            "latch_tempo_bend_ratio".to_string(),
            format!("{:.4}", self.latch_tempo_bend_ratio),
        );
        map.insert(
            "max_audit_events".to_string(),
            self.max_audit_events.to_string(),
        );
        map
    }

    pub fn from_kv_map(map: &BTreeMap<String, String>) -> Result<Self, TapNudgeError> {
        let mut cfg = Self::default();
        if let Some(v) = map.get("min_bpm") {
            cfg.min_bpm = parse_f64_field("min_bpm", v)?;
        }
        if let Some(v) = map.get("max_bpm") {
            cfg.max_bpm = parse_f64_field("max_bpm", v)?;
        }
        if let Some(v) = map.get("min_taps") {
            cfg.min_taps = parse_usize_field("min_taps", v)?;
        }
        if let Some(v) = map.get("max_taps") {
            cfg.max_taps = parse_usize_field("max_taps", v)?;
        }
        if let Some(v) = map.get("tap_timeout_ms") {
            cfg.tap_timeout_ms = parse_u64_field("tap_timeout_ms", v)?;
        }
        if let Some(v) = map.get("debounce_ms") {
            cfg.debounce_ms = parse_u64_field("debounce_ms", v)?;
        }
        if let Some(v) = map.get("outlier_ratio") {
            cfg.outlier_ratio = parse_f64_field("outlier_ratio", v)?;
        }
        if let Some(v) = map.get("weight_mode") {
            cfg.weight_mode = TapWeightMode::from_code(v)?;
        }
        if let Some(v) = map.get("recency_alpha") {
            cfg.recency_alpha = parse_f64_field("recency_alpha", v)?;
        }
        if let Some(v) = map.get("max_nudge_pct") {
            cfg.max_nudge_pct = parse_f64_field("max_nudge_pct", v)?;
        }
        if let Some(v) = map.get("return_duration_ms") {
            cfg.return_duration_ms = parse_u64_field("return_duration_ms", v)?;
        }
        if let Some(v) = map.get("return_curve") {
            cfg.return_curve = ReturnCurve::from_code(v)?;
        }
        if let Some(v) = map.get("return_epsilon_pct") {
            cfg.return_epsilon_pct = parse_f64_field("return_epsilon_pct", v)?;
        }
        if let Some(v) = map.get("drift_deadband_beats") {
            cfg.drift_deadband_beats = parse_f64_field("drift_deadband_beats", v)?;
        }
        if let Some(v) = map.get("drift_proportional_gain") {
            cfg.drift_proportional_gain = parse_f64_field("drift_proportional_gain", v)?;
        }
        if let Some(v) = map.get("max_drift_correction_ppm") {
            cfg.max_drift_correction_ppm = parse_f64_field("max_drift_correction_ppm", v)?;
        }
        if let Some(v) = map.get("latch_tempo_bend_ratio") {
            cfg.latch_tempo_bend_ratio = parse_f64_field("latch_tempo_bend_ratio", v)?;
        }
        if let Some(v) = map.get("max_audit_events") {
            cfg.max_audit_events = parse_usize_field("max_audit_events", v)?;
        }
        cfg.validate()?;
        Ok(cfg)
    }
}

fn parse_f64_field(name: &str, raw: &str) -> Result<f64, TapNudgeError> {
    raw.trim()
        .parse::<f64>()
        .map_err(|_| TapNudgeError::InvalidConfig(format!("字段 {name} 无法解析为浮点数：{raw}")))
}

fn parse_u64_field(name: &str, raw: &str) -> Result<u64, TapNudgeError> {
    raw.trim().parse::<u64>().map_err(|_| {
        TapNudgeError::InvalidConfig(format!("字段 {name} 无法解析为无符号整数：{raw}"))
    })
}

fn parse_usize_field(name: &str, raw: &str) -> Result<usize, TapNudgeError> {
    raw.trim()
        .parse::<usize>()
        .map_err(|_| TapNudgeError::InvalidConfig(format!("字段 {name} 无法解析为索引整数：{raw}")))
}

#[derive(Debug, Clone, PartialEq)]
pub struct TapEstimate {
    pub bpm: f64,
    pub sample_count: usize,
    pub valid_interval_count: usize,
    pub rejected_outlier_count: usize,
    pub jitter_ms: f64,
    pub confidence_permille: u16,
    pub window_reset: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DriftAnchor {
    pub anchor_time_us: u64,
    pub anchor_beat_pos: f64,
    pub nominal_bpm: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BeatmatchAuditEvent {
    pub sequence: u64,
    pub timestamp_us: u64,
    pub kind: AuditEventKind,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BeatmatchTelemetrySnapshot {
    pub nominal_bpm: f64,
    pub effective_bpm: f64,
    pub nudge_pct: f64,
    pub drift_correction_ppm: f64,
    pub integrated_beat_pos: f64,
    pub expected_anchor_beat_pos: f64,
    pub phase_error_beats: f64,
    pub accumulated_nudge_beats: f64,
    pub lifecycle_state: NudgeLifecycleState,
    pub tap_sample_count: usize,
    pub confidence_permille: u16,
    pub last_jitter_ms: f64,
    pub sanitized_non_finite_count: u64,
    pub audit_event_count: usize,
    pub active_alerts: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TapTempoPhaseNudgeEngine {
    config: TapTempoNudgeConfig,
    nominal_bpm: f64,
    tap_timestamps_us: Vec<u64>,
    last_jitter_ms: f64,
    last_confidence_permille: u16,
    nudge_state: NudgeLifecycleState,
    active_nudge_direction: NudgeDirection,
    current_nudge_pct: f64,
    release_start_nudge_pct: f64,
    release_start_us: u64,
    hold_started_us: u64,
    current_drift_correction_ppm: f64,
    integrated_beat_pos: f64,
    accumulated_nudge_beats: f64,
    last_step_us: u64,
    anchor: DriftAnchor,
    sanitized_non_finite_count: u64,
    next_event_seq: u64,
    audit_log: Vec<BeatmatchAuditEvent>,
}

impl TapTempoPhaseNudgeEngine {
    pub fn new(config: TapTempoNudgeConfig, initial_bpm: f64) -> Result<Self, TapNudgeError> {
        config.validate()?;
        if !initial_bpm.is_finite() {
            return Err(TapNudgeError::InvalidTempo(
                "初始速度必须为有限数值".to_string(),
            ));
        }
        let bpm = initial_bpm.clamp(config.min_bpm, config.max_bpm);
        Ok(Self {
            config,
            nominal_bpm: bpm,
            tap_timestamps_us: Vec::new(),
            last_jitter_ms: 0.0,
            last_confidence_permille: 0,
            nudge_state: NudgeLifecycleState::Idle,
            active_nudge_direction: NudgeDirection::Neutral,
            current_nudge_pct: 0.0,
            release_start_nudge_pct: 0.0,
            release_start_us: 0,
            hold_started_us: 0,
            current_drift_correction_ppm: 0.0,
            integrated_beat_pos: 0.0,
            accumulated_nudge_beats: 0.0,
            last_step_us: 0,
            anchor: DriftAnchor {
                anchor_time_us: 0,
                anchor_beat_pos: 0.0,
                nominal_bpm: bpm,
            },
            sanitized_non_finite_count: 0,
            next_event_seq: 1,
            audit_log: Vec::new(),
        })
    }

    pub fn config(&self) -> &TapTempoNudgeConfig {
        &self.config
    }

    pub fn nominal_bpm(&self) -> f64 {
        self.nominal_bpm
    }

    pub fn current_nudge_pct(&self) -> f64 {
        self.current_nudge_pct
    }

    pub fn lifecycle_state(&self) -> NudgeLifecycleState {
        self.nudge_state
    }

    pub fn effective_bpm(&self) -> f64 {
        let nudge_factor = 1.0 + (self.current_nudge_pct / 100.0);
        let drift_factor = 1.0 + (self.current_drift_correction_ppm / 1_000_000.0);
        (self.nominal_bpm * nudge_factor * drift_factor)
            .clamp(MIN_ALLOWED_BPM, MAX_ALLOWED_BPM * 1.25)
    }

    pub fn audit_log(&self) -> &[BeatmatchAuditEvent] {
        &self.audit_log
    }

    pub fn anchor(&self) -> &DriftAnchor {
        &self.anchor
    }

    pub fn set_nominal_bpm(&mut self, bpm: f64, timestamp_us: u64) -> Result<f64, TapNudgeError> {
        if !bpm.is_finite() {
            self.record_non_finite(timestamp_us, "设置基准速度");
            return Err(TapNudgeError::InvalidTempo(
                "基准速度必须为有限数值".to_string(),
            ));
        }
        let clamped = bpm.clamp(self.config.min_bpm, self.config.max_bpm);
        self.nominal_bpm = clamped;
        self.rebase_drift_anchor(timestamp_us, self.integrated_beat_pos);
        self.push_event(
            timestamp_us,
            AuditEventKind::TempoReset,
            format!("基准速度已更新为 {clamped:.3} BPM"),
        );
        Ok(clamped)
    }

    pub fn apply_tempo_multiplier(
        &mut self,
        multiplier: TempoMultiplier,
        timestamp_us: u64,
    ) -> Result<f64, TapNudgeError> {
        let candidate = self.nominal_bpm * multiplier.factor();
        let clamped = candidate.clamp(self.config.min_bpm, self.config.max_bpm);
        self.nominal_bpm = clamped;
        self.rebase_drift_anchor(timestamp_us, self.integrated_beat_pos);
        self.push_event(
            timestamp_us,
            AuditEventKind::TempoMultiplied,
            format!(
                "已应用速度倍率 x{:.1}，新基准速度 {clamped:.3} BPM",
                multiplier.factor()
            ),
        );
        Ok(clamped)
    }

    pub fn record_tap(&mut self, timestamp_us: u64) -> Result<Option<TapEstimate>, TapNudgeError> {
        let mut window_reset = false;
        if let Some(&last_ts) = self.tap_timestamps_us.last() {
            if timestamp_us < last_ts {
                return Err(TapNudgeError::InvalidTimestamp(
                    "打拍时间戳必须单调递增，不能早于上一次打拍".to_string(),
                ));
            }
            let delta_ms = (timestamp_us - last_ts) as f64 / MICROS_PER_MILLI;
            if delta_ms < self.config.debounce_ms as f64 {
                self.push_event(
                    timestamp_us,
                    AuditEventKind::TapRejectedDebounce,
                    format!("防抖忽略打拍，间隔 {delta_ms:.1} ms"),
                );
                return Ok(None);
            }
            if delta_ms > self.config.tap_timeout_ms as f64 {
                self.tap_timestamps_us.clear();
                window_reset = true;
                self.push_event(
                    timestamp_us,
                    AuditEventKind::TapWindowReset,
                    format!("打拍超时（{delta_ms:.1} ms），已重置打拍窗口"),
                );
            }
        }

        self.tap_timestamps_us.push(timestamp_us);
        if self.tap_timestamps_us.len() > self.config.max_taps {
            let overflow = self.tap_timestamps_us.len() - self.config.max_taps;
            self.tap_timestamps_us.drain(0..overflow);
        }

        self.push_event(
            timestamp_us,
            AuditEventKind::TapAccepted,
            format!(
                "接收打拍样本，当前窗口数量 {}",
                self.tap_timestamps_us.len()
            ),
        );

        if self.tap_timestamps_us.len() < self.config.min_taps {
            return Ok(None);
        }

        let estimate = self.compute_tap_estimate(window_reset)?;
        self.nominal_bpm = estimate.bpm;
        self.last_jitter_ms = estimate.jitter_ms;
        self.last_confidence_permille = estimate.confidence_permille;
        self.rebase_drift_anchor(timestamp_us, self.integrated_beat_pos);
        Ok(Some(estimate))
    }

    pub fn force_estimate_tap_bpm(&self) -> Result<TapEstimate, TapNudgeError> {
        if self.tap_timestamps_us.len() < self.config.min_taps {
            return Err(TapNudgeError::InsufficientTaps(format!(
                "需要至少 {} 次打拍，当前仅 {} 次",
                self.config.min_taps,
                self.tap_timestamps_us.len()
            )));
        }
        self.compute_tap_estimate(false)
    }

    fn compute_tap_estimate(&self, window_reset: bool) -> Result<TapEstimate, TapNudgeError> {
        let mut raw_intervals_us = Vec::with_capacity(self.tap_timestamps_us.len());
        for pair in self.tap_timestamps_us.windows(2) {
            let diff = pair[1].saturating_sub(pair[0]);
            if diff > 0 {
                raw_intervals_us.push(diff as f64);
            }
        }
        if raw_intervals_us.is_empty() {
            return Err(TapNudgeError::InsufficientTaps(
                "有效打拍时间间隔为空".to_string(),
            ));
        }

        let median_us = compute_median(&raw_intervals_us);
        let mut filtered_us = Vec::with_capacity(raw_intervals_us.len());
        let mut rejected_outlier_count = 0usize;
        for &interval in &raw_intervals_us {
            let rel_dev = (interval - median_us).abs() / median_us.max(MIN_VALID_DENOM);
            if raw_intervals_us.len() >= 3 && rel_dev > self.config.outlier_ratio {
                rejected_outlier_count += 1;
            } else {
                filtered_us.push(interval);
            }
        }
        if filtered_us.is_empty() {
            filtered_us.push(median_us);
            rejected_outlier_count = raw_intervals_us.len().saturating_sub(1);
        }

        let selected_interval_us = match self.config.weight_mode {
            TapWeightMode::UniformMean => {
                filtered_us.iter().sum::<f64>() / filtered_us.len() as f64
            }
            TapWeightMode::ExponentialRecency => {
                let alpha = self.config.recency_alpha;
                let mut ema = filtered_us[0];
                for &val in filtered_us.iter().skip(1) {
                    ema = alpha * val + (1.0 - alpha) * ema;
                }
                ema
            }
            TapWeightMode::MedianFiltered => compute_median(&filtered_us),
        };

        let mean_us = filtered_us.iter().sum::<f64>() / filtered_us.len() as f64;
        let variance_us2 = filtered_us
            .iter()
            .map(|&v| {
                let d = v - mean_us;
                d * d
            })
            .sum::<f64>()
            / filtered_us.len() as f64;
        let jitter_ms = variance_us2.sqrt() / MICROS_PER_MILLI;
        let cv = if mean_us > MIN_VALID_DENOM {
            variance_us2.sqrt() / mean_us
        } else {
            1.0
        };
        let stability_score = (1.0 - (cv * 3.0)).clamp(0.0, 1.0);
        let target_intervals = self.config.min_taps.saturating_sub(1).max(1) as f64;
        let sample_factor = (filtered_us.len() as f64 / target_intervals).clamp(0.5, 1.0);
        let confidence_permille = ((stability_score * sample_factor) * 1000.0).round() as u16;

        let raw_bpm = MICROS_PER_MINUTE / selected_interval_us.max(MIN_VALID_DENOM);
        let bpm = raw_bpm.clamp(self.config.min_bpm, self.config.max_bpm);

        Ok(TapEstimate {
            bpm,
            sample_count: self.tap_timestamps_us.len(),
            valid_interval_count: filtered_us.len(),
            rejected_outlier_count,
            jitter_ms,
            confidence_permille: confidence_permille.min(1000),
            window_reset,
        })
    }

    pub fn begin_nudge(
        &mut self,
        direction: NudgeDirection,
        intensity: f64,
        timestamp_us: u64,
    ) -> Result<f64, TapNudgeError> {
        if !intensity.is_finite() {
            self.record_non_finite(timestamp_us, "微调强度");
            return Err(TapNudgeError::NonFiniteInput(
                "微调强度必须为有限数值".to_string(),
            ));
        }
        if intensity < 0.0 || intensity > 1.0 {
            return Err(TapNudgeError::InvalidIntensity(
                "微调强度必须在 [0.0, 1.0] 范围内".to_string(),
            ));
        }
        if direction == NudgeDirection::Neutral || intensity <= MIN_VALID_DENOM {
            self.release_nudge(timestamp_us);
            return Ok(self.current_nudge_pct);
        }

        self.advance_return_if_needed(timestamp_us);

        let target_pct = direction.sign() * intensity * self.config.max_nudge_pct;
        let clamped = target_pct.clamp(-self.config.max_nudge_pct, self.config.max_nudge_pct);
        self.active_nudge_direction = direction;
        self.current_nudge_pct = clamped;
        self.nudge_state = NudgeLifecycleState::Holding;
        self.hold_started_us = timestamp_us;
        self.current_drift_correction_ppm = 0.0;

        self.push_event(
            timestamp_us,
            AuditEventKind::NudgeStarted,
            format!("启动瞬时微调 {}，偏移 {clamped:+.3}%", direction.as_str()),
        );
        Ok(self.current_nudge_pct)
    }

    pub fn release_nudge(&mut self, timestamp_us: u64) {
        if self.nudge_state == NudgeLifecycleState::Idle {
            return;
        }
        if self.nudge_state == NudgeLifecycleState::Holding {
            let latch_ratio = self.config.latch_tempo_bend_ratio;
            if latch_ratio > 0.0 && self.current_nudge_pct.abs() > self.config.return_epsilon_pct {
                let delta_bpm = self.nominal_bpm * (self.current_nudge_pct / 100.0) * latch_ratio;
                self.nominal_bpm =
                    (self.nominal_bpm + delta_bpm).clamp(self.config.min_bpm, self.config.max_bpm);
            }
            self.release_start_nudge_pct = self.current_nudge_pct;
            self.release_start_us = timestamp_us;
            self.active_nudge_direction = NudgeDirection::Neutral;
            self.nudge_state = NudgeLifecycleState::Returning;
            self.push_event(
                timestamp_us,
                AuditEventKind::NudgeReleased,
                format!(
                    "释放微调按键，自 {:+.3}% 进入平滑回弹（曲线 {}）",
                    self.release_start_nudge_pct,
                    self.config.return_curve.as_str()
                ),
            );
        }
    }

    pub fn advance(&mut self, timestamp_us: u64) -> BeatmatchTelemetrySnapshot {
        if timestamp_us < self.last_step_us {
            return self.telemetry(timestamp_us);
        }
        let dt_us = timestamp_us.saturating_sub(self.last_step_us);
        self.last_step_us = timestamp_us;

        let was_returning = self.nudge_state == NudgeLifecycleState::Returning;
        let finished_return = self.advance_return_if_needed(timestamp_us);

        let dt_minutes = dt_us as f64 / MICROS_PER_MINUTE;
        let nominal_delta_beats = self.nominal_bpm * dt_minutes;
        let eff_bpm_before_drift = self.nominal_bpm * (1.0 + self.current_nudge_pct / 100.0);
        let nudge_only_delta_beats = (eff_bpm_before_drift - self.nominal_bpm) * dt_minutes;

        if self.nudge_state == NudgeLifecycleState::Holding
            || self.nudge_state == NudgeLifecycleState::Returning
            || (was_returning && finished_return)
        {
            self.accumulated_nudge_beats += nudge_only_delta_beats;
            self.integrated_beat_pos += nominal_delta_beats + nudge_only_delta_beats;
            self.anchor.anchor_beat_pos += nudge_only_delta_beats;
            self.current_drift_correction_ppm = 0.0;
            if finished_return {
                self.anchor.anchor_time_us = timestamp_us;
                self.anchor.anchor_beat_pos = self.integrated_beat_pos;
                self.anchor.nominal_bpm = self.nominal_bpm;
                self.nudge_state = NudgeLifecycleState::Idle;
            }
        } else {
            let expected_beats = self.expected_anchor_beat_at(timestamp_us);
            let phase_err_beats = expected_beats - self.integrated_beat_pos;
            if phase_err_beats.abs() > self.config.drift_deadband_beats
                && self.config.drift_proportional_gain > 0.0
                && self.config.max_drift_correction_ppm > 0.0
            {
                let raw_ppm = phase_err_beats * self.config.drift_proportional_gain * 100_000.0;
                let max_ppm = self.config.max_drift_correction_ppm;
                let clamped_ppm = raw_ppm.clamp(-max_ppm, max_ppm);
                if (raw_ppm.abs() - max_ppm) > MIN_VALID_DENOM {
                    self.push_event(
                        timestamp_us,
                        AuditEventKind::DriftCorrectionClamped,
                        format!("防漂移校正速率触及上限 {clamped_ppm:+.1} ppm"),
                    );
                } else {
                    self.push_event(
                        timestamp_us,
                        AuditEventKind::DriftCorrectionApplied,
                        format!(
                            "应用防漂移微校正 {clamped_ppm:+.1} ppm（误差 {phase_err_beats:+.5} 拍）"
                        ),
                    );
                }
                self.current_drift_correction_ppm = clamped_ppm;
                self.nudge_state = NudgeLifecycleState::LockedDriftCorrection;
            } else {
                self.current_drift_correction_ppm = 0.0;
                self.nudge_state = NudgeLifecycleState::Idle;
            }

            let drift_factor = 1.0 + (self.current_drift_correction_ppm / 1_000_000.0);
            self.integrated_beat_pos += nominal_delta_beats * drift_factor;
        }

        if !self.integrated_beat_pos.is_finite() {
            self.integrated_beat_pos = 0.0;
            self.record_non_finite(timestamp_us, "积分拍位置");
        }

        self.telemetry(timestamp_us)
    }

    pub fn inject_external_phase_drift(
        &mut self,
        drift_beats: f64,
        timestamp_us: u64,
    ) -> Result<(), TapNudgeError> {
        if !drift_beats.is_finite() {
            self.record_non_finite(timestamp_us, "外部相位漂移注入");
            return Err(TapNudgeError::NonFiniteInput(
                "注入的相位漂移必须为有限数值".to_string(),
            ));
        }
        self.integrated_beat_pos += drift_beats;
        Ok(())
    }

    pub fn rebase_drift_anchor(&mut self, timestamp_us: u64, beat_pos: f64) {
        let safe_beat = if beat_pos.is_finite() {
            beat_pos
        } else {
            self.record_non_finite(timestamp_us, "锚点拍位置");
            0.0
        };
        self.anchor = DriftAnchor {
            anchor_time_us: timestamp_us,
            anchor_beat_pos: safe_beat,
            nominal_bpm: self.nominal_bpm,
        };
        self.integrated_beat_pos = safe_beat;
        self.last_step_us = timestamp_us;
        self.push_event(
            timestamp_us,
            AuditEventKind::DriftAnchorRebased,
            format!("已重置防漂移锚点至 {safe_beat:.4} 拍"),
        );
    }

    pub fn expected_anchor_beat_at(&self, timestamp_us: u64) -> f64 {
        let elapsed_us = timestamp_us.saturating_sub(self.anchor.anchor_time_us);
        let elapsed_min = elapsed_us as f64 / MICROS_PER_MINUTE;
        self.anchor.anchor_beat_pos + self.anchor.nominal_bpm * elapsed_min
    }

    pub fn wrap_phase_error_half_beat(phase_beats: f64) -> f64 {
        if !phase_beats.is_finite() {
            return 0.0;
        }
        let frac = phase_beats.rem_euclid(1.0);
        if frac >= 0.5 { frac - 1.0 } else { frac }
    }

    pub fn suggest_nudge_direction(phase_error_beats: f64, deadband_beats: f64) -> NudgeDirection {
        if !phase_error_beats.is_finite() {
            return NudgeDirection::Neutral;
        }
        let wrapped = Self::wrap_phase_error_half_beat(phase_error_beats);
        if wrapped > deadband_beats {
            NudgeDirection::PushForward
        } else if wrapped < -deadband_beats {
            NudgeDirection::PullBack
        } else {
            NudgeDirection::Neutral
        }
    }

    pub fn convert_bpm_to_interval_ms(bpm: f64) -> Result<f64, TapNudgeError> {
        if !bpm.is_finite() || bpm <= 0.0 {
            return Err(TapNudgeError::InvalidTempo(
                "速度必须为正有限数值才能换算为间隔毫秒".to_string(),
            ));
        }
        Ok((MICROS_PER_MINUTE / bpm) / MICROS_PER_MILLI)
    }

    pub fn convert_interval_ms_to_bpm(interval_ms: f64) -> Result<f64, TapNudgeError> {
        if !interval_ms.is_finite() || interval_ms <= 0.0 {
            return Err(TapNudgeError::InvalidTimestamp(
                "间隔毫秒必须为正有限数值才能换算为速度".to_string(),
            ));
        }
        Ok((MICROS_PER_SECOND * 60.0) / (interval_ms * MICROS_PER_MILLI))
    }

    pub fn telemetry(&self, timestamp_us: u64) -> BeatmatchTelemetrySnapshot {
        let expected = self.expected_anchor_beat_at(timestamp_us);
        let phase_error = expected - self.integrated_beat_pos;
        let mut active_alerts = BTreeSet::new();
        if self.last_jitter_ms > 25.0 {
            active_alerts.insert("high_tap_jitter".to_string());
        }
        if phase_error.abs() > self.config.drift_deadband_beats * 5.0 {
            active_alerts.insert("significant_phase_drift".to_string());
        }
        if self.sanitized_non_finite_count > 0 {
            active_alerts.insert("non_finite_sanitized".to_string());
        }
        if self.nudge_state == NudgeLifecycleState::Holding
            && timestamp_us.saturating_sub(self.hold_started_us) > 3_000_000
        {
            active_alerts.insert("prolonged_nudge_hold".to_string());
        }

        BeatmatchTelemetrySnapshot {
            nominal_bpm: self.nominal_bpm,
            effective_bpm: self.effective_bpm(),
            nudge_pct: self.current_nudge_pct,
            drift_correction_ppm: self.current_drift_correction_ppm,
            integrated_beat_pos: self.integrated_beat_pos,
            expected_anchor_beat_pos: expected,
            phase_error_beats: phase_error,
            accumulated_nudge_beats: self.accumulated_nudge_beats,
            lifecycle_state: self.nudge_state,
            tap_sample_count: self.tap_timestamps_us.len(),
            confidence_permille: self.last_confidence_permille,
            last_jitter_ms: self.last_jitter_ms,
            sanitized_non_finite_count: self.sanitized_non_finite_count,
            audit_event_count: self.audit_log.len(),
            active_alerts,
        }
    }

    fn advance_return_if_needed(&mut self, timestamp_us: u64) -> bool {
        if self.nudge_state != NudgeLifecycleState::Returning {
            return false;
        }
        let elapsed_us = timestamp_us.saturating_sub(self.release_start_us);
        let duration_us = (self.config.return_duration_ms as f64) * MICROS_PER_MILLI;
        let progress = (elapsed_us as f64 / duration_us.max(MIN_VALID_DENOM)).clamp(0.0, 1.0);
        let weight = self.config.return_curve.remaining_weight(progress);
        let next_pct = self.release_start_nudge_pct * weight;
        if progress >= 1.0 || next_pct.abs() <= self.config.return_epsilon_pct {
            self.current_nudge_pct = 0.0;
            self.release_start_nudge_pct = 0.0;
            self.nudge_state = NudgeLifecycleState::Idle;
            self.push_event(
                timestamp_us,
                AuditEventKind::NudgeReturnedIdle,
                "平滑回弹已完成，偏移量已归零".to_string(),
            );
            true
        } else {
            self.current_nudge_pct = next_pct;
            false
        }
    }

    fn record_non_finite(&mut self, timestamp_us: u64, context: &str) {
        self.sanitized_non_finite_count = self.sanitized_non_finite_count.saturating_add(1);
        self.push_event(
            timestamp_us,
            AuditEventKind::NonFiniteSanitized,
            format!("已拦截并清洗非有限数值（来源：{context}）"),
        );
    }

    fn push_event(&mut self, timestamp_us: u64, kind: AuditEventKind, detail: String) {
        let seq = self.next_event_seq;
        self.next_event_seq = self.next_event_seq.saturating_add(1);
        self.audit_log.push(BeatmatchAuditEvent {
            sequence: seq,
            timestamp_us,
            kind,
            detail,
        });
        if self.audit_log.len() > self.config.max_audit_events {
            let overflow = self.audit_log.len() - self.config.max_audit_events;
            self.audit_log.drain(0..overflow);
        }
    }
}

fn compute_median(values: &[f64]) -> f64 {
    let mut sorted = values.to_vec();
    sorted.sort_by(|a, b| a.total_cmp(b));
    let n = sorted.len();
    if n == 0 {
        return 0.0;
    }
    if n % 2 == 1 {
        sorted[n / 2]
    } else {
        (sorted[n / 2 - 1] + sorted[n / 2]) * 0.5
    }
}

#[cfg(test)]
mod tests;
