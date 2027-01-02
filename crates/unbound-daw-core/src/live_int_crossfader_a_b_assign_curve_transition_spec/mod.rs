use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::f64::consts::FRAC_PI_2;
use std::fmt;

const FNV_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x100000001b3;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const MAX_DECLICK_SAMPLES: usize = 4_096;
const MIN_TRIM_DB: f64 = -24.0;
const MAX_TRIM_DB: f64 = 12.0;
const MIN_CUT_ZONE_RATIO: f64 = 0.001;
const MAX_CUT_ZONE_RATIO: f64 = 0.45;
const MIN_POWER_EXPONENT: f64 = 0.25;
const MAX_POWER_EXPONENT: f64 = 4.0;
const MAX_CENTER_DETENT_RATIO: f64 = 0.1;
const MAX_SILENCE_THRESHOLD: f64 = 0.1;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CrossfaderSpecError {
    EmptyIdentifier(&'static str),
    DuplicateChannel(String),
    ChannelNotFound(String),
    ChannelLocked(String),
    InvalidPosition(String),
    InvalidParameter { field: &'static str, detail: String },
    InvalidCurveConfig(String),
    InvalidSampleRate(u32),
    InvalidZeroCrossWindow(usize),
    NonFiniteAudioSample(usize),
    CapacityExceeded { limit: usize },
}

impl fmt::Display for CrossfaderSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyIdentifier(field) => write!(f, "字段「{field}」不能为空"),
            Self::DuplicateChannel(id) => write!(f, "通道「{id}」已存在，禁止重复注册"),
            Self::ChannelNotFound(id) => write!(f, "未找到通道「{id}」"),
            Self::ChannelLocked(id) => write!(f, "通道「{id}」已锁定，禁止修改或移除"),
            Self::InvalidPosition(detail) => write!(f, "交叉推子位置非法：{detail}"),
            Self::InvalidParameter { field, detail } => {
                write!(f, "参数「{field}」非法：{detail}")
            }
            Self::InvalidCurveConfig(detail) => write!(f, "交叉推子曲线配置非法：{detail}"),
            Self::InvalidSampleRate(rate) => {
                write!(
                    f,
                    "采样率 {rate} Hz 超出有效范围 {MIN_SAMPLE_RATE_HZ}..={MAX_SAMPLE_RATE_HZ} Hz"
                )
            }
            Self::InvalidZeroCrossWindow(size) => {
                write!(f, "过零检测窗口长度 {size} 非法，必须大于 0")
            }
            Self::NonFiniteAudioSample(index) => {
                write!(f, "采样点索引 {index} 出现非有限值")
            }
            Self::CapacityExceeded { limit } => {
                write!(f, "通道数量已达上限 {limit}，无法继续注册")
            }
        }
    }
}

impl Error for CrossfaderSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CrossfaderAssign {
    Bypass,
    GroupA,
    GroupB,
}

impl CrossfaderAssign {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Bypass => "直通旁路",
            Self::GroupA => "A组",
            Self::GroupB => "B组",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CrossfaderCurveMode {
    Linear,
    ConstantPower,
    EqualGainCenterDip,
    FastCutDj,
    SmoothSCurve,
    PowerLaw,
}

impl CrossfaderCurveMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Linear => "线性曲线",
            Self::ConstantPower => "恒定功率曲线",
            Self::EqualGainCenterDip => "中点补偿曲线",
            Self::FastCutDj => "快切DJ曲线",
            Self::SmoothSCurve => "平滑S曲线",
            Self::PowerLaw => "幂律曲率曲线",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CrossfaderCurveConfig {
    pub mode: CrossfaderCurveMode,
    pub cut_zone_ratio: f64,
    pub power_exponent: f64,
    pub hamster_reverse: bool,
    pub center_detent_ratio: f64,
}

impl Default for CrossfaderCurveConfig {
    fn default() -> Self {
        Self {
            mode: CrossfaderCurveMode::ConstantPower,
            cut_zone_ratio: 0.06,
            power_exponent: 1.5,
            hamster_reverse: false,
            center_detent_ratio: 0.015,
        }
    }
}

impl CrossfaderCurveConfig {
    pub fn validate(&self) -> Result<(), CrossfaderSpecError> {
        if !self.cut_zone_ratio.is_finite()
            || self.cut_zone_ratio < MIN_CUT_ZONE_RATIO
            || self.cut_zone_ratio > MAX_CUT_ZONE_RATIO
        {
            return Err(CrossfaderSpecError::InvalidCurveConfig(format!(
                "快切区间比例必须在 {MIN_CUT_ZONE_RATIO}..={MAX_CUT_ZONE_RATIO} 之间，当前为 {}",
                self.cut_zone_ratio
            )));
        }
        if !self.power_exponent.is_finite()
            || self.power_exponent < MIN_POWER_EXPONENT
            || self.power_exponent > MAX_POWER_EXPONENT
        {
            return Err(CrossfaderSpecError::InvalidCurveConfig(format!(
                "幂律指数必须在 {MIN_POWER_EXPONENT}..={MAX_POWER_EXPONENT} 之间，当前为 {}",
                self.power_exponent
            )));
        }
        if !self.center_detent_ratio.is_finite()
            || self.center_detent_ratio < 0.0
            || self.center_detent_ratio > MAX_CENTER_DETENT_RATIO
        {
            return Err(CrossfaderSpecError::InvalidCurveConfig(format!(
                "中点吸附死区比例必须在 0.0..={MAX_CENTER_DETENT_RATIO} 之间，当前为 {}",
                self.center_detent_ratio
            )));
        }
        Ok(())
    }

    pub fn evaluate_gains(&self, position: f64) -> Result<CrossfaderGains, CrossfaderSpecError> {
        self.validate()?;
        if !position.is_finite() || !(0.0..=1.0).contains(&position) {
            return Err(CrossfaderSpecError::InvalidPosition(format!(
                "位置必须在 0.0..=1.0 范围内，当前为 {position}"
            )));
        }
        let in_center_detent = (position - 0.5).abs() <= self.center_detent_ratio;
        let snapped = if in_center_detent { 0.5 } else { position };
        let (raw_a, raw_b, hard_cut_active) = match self.mode {
            CrossfaderCurveMode::Linear => (1.0 - snapped, snapped, false),
            CrossfaderCurveMode::ConstantPower => {
                let theta = snapped * FRAC_PI_2;
                (theta.cos(), theta.sin(), false)
            }
            CrossfaderCurveMode::EqualGainCenterDip => {
                let gain_a = (1.0 - snapped).sqrt();
                let gain_b = snapped.sqrt();
                let dip = 1.0 - 0.14 * (4.0 * snapped * (1.0 - snapped));
                (gain_a * dip, gain_b * dip, false)
            }
            CrossfaderCurveMode::FastCutDj => {
                let cut = self.cut_zone_ratio;
                let gain_b = if snapped <= cut {
                    let t = snapped / cut;
                    t * t * (3.0 - 2.0 * t)
                } else {
                    1.0
                };
                let gain_a = if snapped >= 1.0 - cut {
                    let t = (1.0 - snapped) / cut;
                    t * t * (3.0 - 2.0 * t)
                } else {
                    1.0
                };
                let active = snapped <= cut || snapped >= 1.0 - cut;
                (gain_a, gain_b, active)
            }
            CrossfaderCurveMode::SmoothSCurve => {
                let s = snapped * snapped * (3.0 - 2.0 * snapped);
                (1.0 - s, s, false)
            }
            CrossfaderCurveMode::PowerLaw => {
                let gain_a = (1.0 - snapped).powf(self.power_exponent);
                let gain_b = snapped.powf(self.power_exponent);
                (gain_a, gain_b, false)
            }
        };
        let (gain_a, gain_b) = if self.hamster_reverse {
            (raw_b, raw_a)
        } else {
            (raw_a, raw_b)
        };
        let gain_a = gain_a.clamp(0.0, 1.0);
        let gain_b = gain_b.clamp(0.0, 1.0);
        Ok(CrossfaderGains {
            effective_position: snapped,
            gain_a,
            gain_b,
            power_sum: gain_a * gain_a + gain_b * gain_b,
            gain_sum: gain_a + gain_b,
            in_center_detent,
            hard_cut_active,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CrossfaderGains {
    pub effective_position: f64,
    pub gain_a: f64,
    pub gain_b: f64,
    pub power_sum: f64,
    pub gain_sum: f64,
    pub in_center_detent: bool,
    pub hard_cut_active: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChannelAssignment {
    pub channel_id: String,
    pub assign: CrossfaderAssign,
    pub locked: bool,
    pub invert_polarity: bool,
    pub trim_db: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ZeroCrossGuardConfig {
    pub sample_rate_hz: u32,
    pub max_wait_samples: usize,
    pub silence_threshold_linear: f64,
    pub declick_fade_samples: usize,
    pub require_zero_cross_on_mute: bool,
    pub require_zero_cross_on_reassign: bool,
}

impl Default for ZeroCrossGuardConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000,
            max_wait_samples: 512,
            silence_threshold_linear: 0.0005,
            declick_fade_samples: 64,
            require_zero_cross_on_mute: true,
            require_zero_cross_on_reassign: true,
        }
    }
}

impl ZeroCrossGuardConfig {
    pub fn validate(&self) -> Result<(), CrossfaderSpecError> {
        if self.sample_rate_hz < MIN_SAMPLE_RATE_HZ || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ {
            return Err(CrossfaderSpecError::InvalidSampleRate(self.sample_rate_hz));
        }
        if self.max_wait_samples == 0 || self.max_wait_samples > self.sample_rate_hz as usize {
            return Err(CrossfaderSpecError::InvalidZeroCrossWindow(
                self.max_wait_samples,
            ));
        }
        if !self.silence_threshold_linear.is_finite()
            || self.silence_threshold_linear < 0.0
            || self.silence_threshold_linear > MAX_SILENCE_THRESHOLD
        {
            return Err(CrossfaderSpecError::InvalidParameter {
                field: "silence_threshold_linear",
                detail: format!(
                    "静音阈值必须在 0.0..={MAX_SILENCE_THRESHOLD} 之间，当前为 {}",
                    self.silence_threshold_linear
                ),
            });
        }
        if self.declick_fade_samples > MAX_DECLICK_SAMPLES {
            return Err(CrossfaderSpecError::InvalidParameter {
                field: "declick_fade_samples",
                detail: format!(
                    "消爆音淡变长度不能超过 {MAX_DECLICK_SAMPLES}，当前为 {}",
                    self.declick_fade_samples
                ),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransitionPhase {
    Idle,
    PendingZeroCross {
        waited_samples: usize,
        target_assign: CrossfaderAssign,
    },
    Declicking {
        fade_samples: usize,
        target_assign: CrossfaderAssign,
    },
    Completed {
        active_assign: CrossfaderAssign,
        switched_at_zero_cross: bool,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct ZeroCrossDecision {
    pub trigger_offset_sample: usize,
    pub switched_at_zero_cross: bool,
    pub forced_timeout_fallback: bool,
    pub fade_samples: usize,
    pub estimated_peak_step: f64,
    pub next_phase: TransitionPhase,
}

pub fn detect_zero_crossing_index(
    samples: &[f64],
    silence_threshold: f64,
) -> Result<Option<usize>, CrossfaderSpecError> {
    if samples.is_empty() {
        return Err(CrossfaderSpecError::InvalidZeroCrossWindow(0));
    }
    if !silence_threshold.is_finite()
        || silence_threshold < 0.0
        || silence_threshold > MAX_SILENCE_THRESHOLD
    {
        return Err(CrossfaderSpecError::InvalidParameter {
            field: "silence_threshold",
            detail: format!("静音阈值非法：{silence_threshold}"),
        });
    }
    for (idx, value) in samples.iter().enumerate() {
        if !value.is_finite() {
            return Err(CrossfaderSpecError::NonFiniteAudioSample(idx));
        }
    }
    if samples[0].abs() <= silence_threshold {
        return Ok(Some(0));
    }
    for idx in 1..samples.len() {
        let prev = samples[idx - 1];
        let curr = samples[idx];
        if curr.abs() <= silence_threshold {
            return Ok(Some(idx));
        }
        if (prev < 0.0 && curr > 0.0) || (prev > 0.0 && curr < 0.0) {
            let pick = if prev.abs() <= curr.abs() {
                idx - 1
            } else {
                idx
            };
            return Ok(Some(pick));
        }
    }
    Ok(None)
}

pub fn evaluate_transition_window(
    config: &ZeroCrossGuardConfig,
    current_assign: CrossfaderAssign,
    target_assign: CrossfaderAssign,
    current_gain: f64,
    target_gain: f64,
    samples: &[f64],
) -> Result<ZeroCrossDecision, CrossfaderSpecError> {
    config.validate()?;
    if !current_gain.is_finite() || !target_gain.is_finite() {
        return Err(CrossfaderSpecError::InvalidParameter {
            field: "gain",
            detail: "增益值必须为有限实数".to_string(),
        });
    }
    if samples.is_empty() {
        return Err(CrossfaderSpecError::InvalidZeroCrossWindow(0));
    }
    let window_len = samples.len().min(config.max_wait_samples);
    let window = &samples[..window_len];
    let needs_guard = (target_gain <= config.silence_threshold_linear
        && config.require_zero_cross_on_mute)
        || (current_assign != target_assign && config.require_zero_cross_on_reassign);
    let estimated_peak_step = (target_gain - current_gain).abs();
    if !needs_guard {
        for (idx, value) in window.iter().enumerate() {
            if !value.is_finite() {
                return Err(CrossfaderSpecError::NonFiniteAudioSample(idx));
            }
        }
        return Ok(ZeroCrossDecision {
            trigger_offset_sample: 0,
            switched_at_zero_cross: false,
            forced_timeout_fallback: false,
            fade_samples: 0,
            estimated_peak_step,
            next_phase: TransitionPhase::Completed {
                active_assign: target_assign,
                switched_at_zero_cross: false,
            },
        });
    }
    match detect_zero_crossing_index(window, config.silence_threshold_linear)? {
        Some(idx) => Ok(ZeroCrossDecision {
            trigger_offset_sample: idx,
            switched_at_zero_cross: true,
            forced_timeout_fallback: false,
            fade_samples: 0,
            estimated_peak_step: 0.0,
            next_phase: TransitionPhase::Completed {
                active_assign: target_assign,
                switched_at_zero_cross: true,
            },
        }),
        None => {
            if window_len >= config.max_wait_samples {
                Ok(ZeroCrossDecision {
                    trigger_offset_sample: window_len - 1,
                    switched_at_zero_cross: false,
                    forced_timeout_fallback: true,
                    fade_samples: config.declick_fade_samples,
                    estimated_peak_step,
                    next_phase: TransitionPhase::Declicking {
                        fade_samples: config.declick_fade_samples,
                        target_assign,
                    },
                })
            } else {
                Ok(ZeroCrossDecision {
                    trigger_offset_sample: window_len,
                    switched_at_zero_cross: false,
                    forced_timeout_fallback: false,
                    fade_samples: config.declick_fade_samples,
                    estimated_peak_step,
                    next_phase: TransitionPhase::PendingZeroCross {
                        waited_samples: window_len,
                        target_assign,
                    },
                })
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CrossfaderAuditEntry {
    pub sequence: u64,
    pub channel_id: String,
    pub previous_assign: CrossfaderAssign,
    pub next_assign: CrossfaderAssign,
    pub switched_at_zero_cross: bool,
    pub forced_timeout_fallback: bool,
    pub trigger_offset_sample: usize,
    pub fade_samples: usize,
    pub summary_zh: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CrossfaderSnapshot {
    pub position: f64,
    pub gains: CrossfaderGains,
    pub total_channels: usize,
    pub group_a_count: usize,
    pub group_b_count: usize,
    pub bypass_count: usize,
    pub locked_count: usize,
    pub audit_count: usize,
    pub fingerprint: u64,
}

#[derive(Debug, Clone)]
pub struct CrossfaderMixerSpec {
    curve_config: CrossfaderCurveConfig,
    guard_config: ZeroCrossGuardConfig,
    position: f64,
    max_channels: usize,
    max_audit_entries: usize,
    channels: BTreeMap<String, ChannelAssignment>,
    locked_channels: BTreeSet<String>,
    audit_log: Vec<CrossfaderAuditEntry>,
    sequence: u64,
}

impl CrossfaderMixerSpec {
    pub fn new(
        curve_config: CrossfaderCurveConfig,
        guard_config: ZeroCrossGuardConfig,
        max_channels: usize,
        max_audit_entries: usize,
    ) -> Result<Self, CrossfaderSpecError> {
        curve_config.validate()?;
        guard_config.validate()?;
        if max_channels == 0 {
            return Err(CrossfaderSpecError::InvalidParameter {
                field: "max_channels",
                detail: "最大通道数必须大于 0".to_string(),
            });
        }
        if max_audit_entries == 0 {
            return Err(CrossfaderSpecError::InvalidParameter {
                field: "max_audit_entries",
                detail: "审计日志上限必须大于 0".to_string(),
            });
        }
        Ok(Self {
            curve_config,
            guard_config,
            position: 0.5,
            max_channels,
            max_audit_entries,
            channels: BTreeMap::new(),
            locked_channels: BTreeSet::new(),
            audit_log: Vec::new(),
            sequence: 0,
        })
    }

    pub fn register_channel(
        &mut self,
        channel_id: impl Into<String>,
        assign: CrossfaderAssign,
        trim_db: f64,
        invert_polarity: bool,
        locked: bool,
    ) -> Result<(), CrossfaderSpecError> {
        let id = channel_id.into();
        if id.trim().is_empty() {
            return Err(CrossfaderSpecError::EmptyIdentifier("channel_id"));
        }
        if self.channels.contains_key(&id) {
            return Err(CrossfaderSpecError::DuplicateChannel(id));
        }
        if self.channels.len() >= self.max_channels {
            return Err(CrossfaderSpecError::CapacityExceeded {
                limit: self.max_channels,
            });
        }
        if !trim_db.is_finite() || !(MIN_TRIM_DB..=MAX_TRIM_DB).contains(&trim_db) {
            return Err(CrossfaderSpecError::InvalidParameter {
                field: "trim_db",
                detail: format!(
                    "修剪增益必须在 {MIN_TRIM_DB}..={MAX_TRIM_DB} dB 之间，当前为 {trim_db}"
                ),
            });
        }
        if locked {
            self.locked_channels.insert(id.clone());
        }
        self.channels.insert(
            id.clone(),
            ChannelAssignment {
                channel_id: id,
                assign,
                locked,
                invert_polarity,
                trim_db,
            },
        );
        Ok(())
    }

    pub fn remove_channel(
        &mut self,
        channel_id: &str,
    ) -> Result<ChannelAssignment, CrossfaderSpecError> {
        if self.locked_channels.contains(channel_id) {
            return Err(CrossfaderSpecError::ChannelLocked(channel_id.to_string()));
        }
        self.channels
            .remove(channel_id)
            .ok_or_else(|| CrossfaderSpecError::ChannelNotFound(channel_id.to_string()))
    }

    pub fn set_channel_locked(
        &mut self,
        channel_id: &str,
        locked: bool,
    ) -> Result<(), CrossfaderSpecError> {
        let entry = self
            .channels
            .get_mut(channel_id)
            .ok_or_else(|| CrossfaderSpecError::ChannelNotFound(channel_id.to_string()))?;
        entry.locked = locked;
        if locked {
            self.locked_channels.insert(channel_id.to_string());
        } else {
            self.locked_channels.remove(channel_id);
        }
        Ok(())
    }

    pub fn set_position(&mut self, position: f64) -> Result<CrossfaderGains, CrossfaderSpecError> {
        let gains = self.curve_config.evaluate_gains(position)?;
        self.position = position;
        Ok(gains)
    }

    pub fn set_curve_config(
        &mut self,
        curve_config: CrossfaderCurveConfig,
    ) -> Result<CrossfaderGains, CrossfaderSpecError> {
        let gains = curve_config.evaluate_gains(self.position)?;
        self.curve_config = curve_config;
        Ok(gains)
    }

    pub fn channel(&self, channel_id: &str) -> Option<&ChannelAssignment> {
        self.channels.get(channel_id)
    }

    pub fn audit_log(&self) -> &[CrossfaderAuditEntry] {
        &self.audit_log
    }

    pub fn effective_channel_gain(&self, channel_id: &str) -> Result<f64, CrossfaderSpecError> {
        let entry = self
            .channels
            .get(channel_id)
            .ok_or_else(|| CrossfaderSpecError::ChannelNotFound(channel_id.to_string()))?;
        let gains = self.curve_config.evaluate_gains(self.position)?;
        let group_gain = match entry.assign {
            CrossfaderAssign::Bypass => 1.0,
            CrossfaderAssign::GroupA => gains.gain_a,
            CrossfaderAssign::GroupB => gains.gain_b,
        };
        let trim_linear = 10.0_f64.powf(entry.trim_db / 20.0);
        let polarity = if entry.invert_polarity { -1.0 } else { 1.0 };
        Ok(group_gain * trim_linear * polarity)
    }

    pub fn request_assign_transition(
        &mut self,
        channel_id: &str,
        target_assign: CrossfaderAssign,
        samples: &[f64],
    ) -> Result<ZeroCrossDecision, CrossfaderSpecError> {
        if self.locked_channels.contains(channel_id) {
            return Err(CrossfaderSpecError::ChannelLocked(channel_id.to_string()));
        }
        let current_assign = self
            .channels
            .get(channel_id)
            .ok_or_else(|| CrossfaderSpecError::ChannelNotFound(channel_id.to_string()))?
            .assign;
        let gains = self.curve_config.evaluate_gains(self.position)?;
        let current_gain = match current_assign {
            CrossfaderAssign::Bypass => 1.0,
            CrossfaderAssign::GroupA => gains.gain_a,
            CrossfaderAssign::GroupB => gains.gain_b,
        };
        let target_gain = match target_assign {
            CrossfaderAssign::Bypass => 1.0,
            CrossfaderAssign::GroupA => gains.gain_a,
            CrossfaderAssign::GroupB => gains.gain_b,
        };
        let decision = evaluate_transition_window(
            &self.guard_config,
            current_assign,
            target_assign,
            current_gain,
            target_gain,
            samples,
        )?;
        match decision.next_phase {
            TransitionPhase::Completed { .. } | TransitionPhase::Declicking { .. } => {
                if let Some(entry) = self.channels.get_mut(channel_id) {
                    entry.assign = target_assign;
                }
                self.sequence = self.sequence.saturating_add(1);
                let summary_zh = if decision.switched_at_zero_cross {
                    format!(
                        "通道「{channel_id}」已在过零点偏移 {} 处从{}切换至{}",
                        decision.trigger_offset_sample,
                        current_assign.label_zh(),
                        target_assign.label_zh()
                    )
                } else if decision.forced_timeout_fallback {
                    format!(
                        "通道「{channel_id}」过零等待超时，采用 {} 采样消爆音淡变从{}切换至{}",
                        decision.fade_samples,
                        current_assign.label_zh(),
                        target_assign.label_zh()
                    )
                } else {
                    format!(
                        "通道「{channel_id}」直接从{}切换至{}",
                        current_assign.label_zh(),
                        target_assign.label_zh()
                    )
                };
                if self.audit_log.len() >= self.max_audit_entries {
                    self.audit_log.remove(0);
                }
                self.audit_log.push(CrossfaderAuditEntry {
                    sequence: self.sequence,
                    channel_id: channel_id.to_string(),
                    previous_assign: current_assign,
                    next_assign: target_assign,
                    switched_at_zero_cross: decision.switched_at_zero_cross,
                    forced_timeout_fallback: decision.forced_timeout_fallback,
                    trigger_offset_sample: decision.trigger_offset_sample,
                    fade_samples: decision.fade_samples,
                    summary_zh,
                });
            }
            TransitionPhase::Idle | TransitionPhase::PendingZeroCross { .. } => {}
        }
        Ok(decision)
    }

    pub fn snapshot(&self) -> Result<CrossfaderSnapshot, CrossfaderSpecError> {
        let gains = self.curve_config.evaluate_gains(self.position)?;
        let mut group_a_count = 0usize;
        let mut group_b_count = 0usize;
        let mut bypass_count = 0usize;
        let mut hash = FNV_OFFSET_BASIS;
        fnv_mix_u64(&mut hash, self.position.to_bits());
        fnv_mix_u64(&mut hash, self.curve_config.mode as u64);
        fnv_mix_u64(&mut hash, u64::from(self.curve_config.hamster_reverse));
        for (id, entry) in &self.channels {
            match entry.assign {
                CrossfaderAssign::GroupA => group_a_count += 1,
                CrossfaderAssign::GroupB => group_b_count += 1,
                CrossfaderAssign::Bypass => bypass_count += 1,
            }
            fnv_mix_bytes(&mut hash, id.as_bytes());
            fnv_mix_u64(&mut hash, entry.assign as u64);
            fnv_mix_u64(&mut hash, u64::from(entry.locked));
            fnv_mix_u64(&mut hash, u64::from(entry.invert_polarity));
            fnv_mix_u64(&mut hash, entry.trim_db.to_bits());
        }
        Ok(CrossfaderSnapshot {
            position: self.position,
            gains,
            total_channels: self.channels.len(),
            group_a_count,
            group_b_count,
            bypass_count,
            locked_count: self.locked_channels.len(),
            audit_count: self.audit_log.len(),
            fingerprint: hash,
        })
    }
}

fn fnv_mix_bytes(hash: &mut u64, bytes: &[u8]) {
    for byte in bytes {
        *hash ^= u64::from(*byte);
        *hash = hash.wrapping_mul(FNV_PRIME);
    }
}

fn fnv_mix_u64(hash: &mut u64, value: u64) {
    fnv_mix_bytes(hash, &value.to_le_bytes());
}

#[cfg(test)]
mod tests;
