use core::f64::consts::FRAC_PI_2;
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MAX_TRIM_GAIN: f64 = 4.0;
const MIN_CUT_THRESHOLD: f64 = 0.0;
const MAX_CUT_THRESHOLD: f64 = 0.5;
const DEFAULT_CUT_THRESHOLD: f64 = 0.05;
const DEFAULT_MAX_CHANNELS: usize = 64;
const DEFAULT_POWER_TOLERANCE: f64 = 1e-6;
const DEFAULT_SWEEP_SAMPLES: usize = 101;
const MIN_SWEEP_SAMPLES: usize = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DeckAssignment {
    DeckA,
    DeckB,
    Bypass,
}

impl DeckAssignment {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::DeckA => "A槽",
            Self::DeckB => "B槽",
            Self::Bypass => "直通旁路",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CrossfadeCurveKind {
    EqualPower,
    SqrtPower,
    Linear,
    SmoothS,
    SharpCut,
}

impl CrossfadeCurveKind {
    pub fn is_equal_power(self) -> bool {
        matches!(self, Self::EqualPower | Self::SqrtPower)
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::EqualPower => "等功率正余弦",
            Self::SqrtPower => "等功率平方根",
            Self::Linear => "线性",
            Self::SmoothS => "平滑S曲线",
            Self::SharpCut => "快切搓碟",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BypassMode {
    DirectPassthrough,
    MuteWhenBypassed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CrossfaderSpecError {
    InvalidPosition,
    InvalidTrimGain { channel_id: String },
    EmptyChannelId,
    DuplicateChannelId { channel_id: String },
    InvalidChannelCount { actual: usize, max: usize },
    ZeroMaxChannels,
    MissingDeckChannel { deck: DeckAssignment },
    BypassChannelForbidden { channel_id: String },
    InvalidCutThreshold,
    InvalidPowerTolerance,
    InvalidSweepSamples { actual: usize, min: usize },
    ChannelNotFound { channel_id: String },
    ChannelLocked { channel_id: String },
    NonFiniteGain { side: String },
    EqualPowerToleranceExceeded { curve: CrossfadeCurveKind },
}

impl fmt::Display for CrossfaderSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPosition => {
                write!(f, "交叉推子位置无效，必须为 0.0 到 1.0 之间的有限数值")
            }
            Self::InvalidTrimGain { channel_id } => {
                write!(
                    f,
                    "通道 {channel_id} 的微调增益无效，必须为 0.0 到 4.0 之间的有限数值"
                )
            }
            Self::EmptyChannelId => write!(f, "通道标识不能为空或纯空白"),
            Self::DuplicateChannelId { channel_id } => {
                write!(f, "存在重复的通道标识：{channel_id}")
            }
            Self::InvalidChannelCount { actual, max } => {
                write!(f, "通道数量 {actual} 超过上限 {max}")
            }
            Self::ZeroMaxChannels => write!(f, "最大通道数配置必须大于 0"),
            Self::MissingDeckChannel { deck } => {
                write!(f, "缺少分配至 {} 的通道", deck.label_zh())
            }
            Self::BypassChannelForbidden { channel_id } => {
                write!(f, "当前策略禁止直通旁路通道：{channel_id}")
            }
            Self::InvalidCutThreshold => {
                write!(f, "快切阈值无效，必须为严格位于 0.0 与 0.5 之间的有限数值")
            }
            Self::InvalidPowerTolerance => {
                write!(
                    f,
                    "等功率容差无效，必须为严格大于 0.0 且不超过 0.5 的有限数值"
                )
            }
            Self::InvalidSweepSamples { actual, min } => {
                write!(f, "扫描采样点数 {actual} 过小，至少需要 {min} 个点")
            }
            Self::ChannelNotFound { channel_id } => write!(f, "未找到指定通道：{channel_id}"),
            Self::ChannelLocked { channel_id } => {
                write!(f, "通道 {channel_id} 已锁定，禁止变更分配")
            }
            Self::NonFiniteGain { side } => write!(f, "检测到非有限增益值：{side}"),
            Self::EqualPowerToleranceExceeded { curve } => {
                write!(f, "曲线 {} 的功率误差超出允许容差", curve.label_zh())
            }
        }
    }
}

impl Error for CrossfaderSpecError {}

#[derive(Debug, Clone, PartialEq)]
pub struct CrossfaderChannelRule {
    pub channel_id: String,
    pub assignment: DeckAssignment,
    pub trim_gain: f64,
    pub bypass_mode: BypassMode,
    pub locked: bool,
}

impl CrossfaderChannelRule {
    pub fn new(channel_id: impl Into<String>, assignment: DeckAssignment) -> Self {
        Self {
            channel_id: channel_id.into(),
            assignment,
            trim_gain: 1.0,
            bypass_mode: BypassMode::DirectPassthrough,
            locked: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CrossfaderSpecConfig {
    pub curve: CrossfadeCurveKind,
    pub cut_threshold: f64,
    pub allow_bypass: bool,
    pub require_both_decks: bool,
    pub max_channels: usize,
    pub power_tolerance: f64,
}

impl CrossfaderSpecConfig {
    pub fn default_live() -> Self {
        Self {
            curve: CrossfadeCurveKind::EqualPower,
            cut_threshold: DEFAULT_CUT_THRESHOLD,
            allow_bypass: true,
            require_both_decks: true,
            max_channels: DEFAULT_MAX_CHANNELS,
            power_tolerance: DEFAULT_POWER_TOLERANCE,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CrossfaderGains {
    pub deck_a: f64,
    pub deck_b: f64,
    pub bypass: f64,
    pub combined_power: f64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeckAssignmentSummary {
    pub deck_a_count: usize,
    pub deck_b_count: usize,
    pub bypass_count: usize,
    pub locked_count: usize,
    pub channels_by_id: BTreeMap<String, DeckAssignment>,
    pub bypass_channels: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChannelOutputGain {
    pub channel_id: String,
    pub assignment: DeckAssignment,
    pub effective_gain: f64,
    pub is_bypassed: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CrossfaderSpecReport {
    pub summary: DeckAssignmentSummary,
    pub gains: CrossfaderGains,
    pub channel_gains: BTreeMap<String, ChannelOutputGain>,
    pub equal_power_verified: bool,
    pub max_power_error: f64,
}

pub fn validate_position(position: f64) -> Result<f64, CrossfaderSpecError> {
    if !position.is_finite() || !(0.0..=1.0).contains(&position) {
        return Err(CrossfaderSpecError::InvalidPosition);
    }
    Ok(position)
}

pub fn validate_config(config: &CrossfaderSpecConfig) -> Result<(), CrossfaderSpecError> {
    if config.max_channels == 0 {
        return Err(CrossfaderSpecError::ZeroMaxChannels);
    }
    if !config.cut_threshold.is_finite()
        || config.cut_threshold <= MIN_CUT_THRESHOLD
        || config.cut_threshold >= MAX_CUT_THRESHOLD
    {
        return Err(CrossfaderSpecError::InvalidCutThreshold);
    }
    if !config.power_tolerance.is_finite()
        || config.power_tolerance <= 0.0
        || config.power_tolerance > MAX_CUT_THRESHOLD
    {
        return Err(CrossfaderSpecError::InvalidPowerTolerance);
    }
    Ok(())
}

pub fn evaluate_curve_gains(
    position: f64,
    curve: CrossfadeCurveKind,
    cut_threshold: f64,
) -> Result<CrossfaderGains, CrossfaderSpecError> {
    let p = validate_position(position)?;
    if !cut_threshold.is_finite()
        || cut_threshold <= MIN_CUT_THRESHOLD
        || cut_threshold >= MAX_CUT_THRESHOLD
    {
        return Err(CrossfaderSpecError::InvalidCutThreshold);
    }

    let (raw_a, raw_b) = match curve {
        CrossfadeCurveKind::EqualPower => {
            let theta = p * FRAC_PI_2;
            (theta.cos(), theta.sin())
        }
        CrossfadeCurveKind::SqrtPower => ((1.0 - p).sqrt(), p.sqrt()),
        CrossfadeCurveKind::Linear => (1.0 - p, p),
        CrossfadeCurveKind::SmoothS => {
            let s = p * p * (3.0 - 2.0 * p);
            (1.0 - s, s)
        }
        CrossfadeCurveKind::SharpCut => {
            let gain_a = if p >= 1.0 - cut_threshold {
                (1.0 - p) / cut_threshold
            } else {
                1.0
            };
            let gain_b = if p <= cut_threshold {
                p / cut_threshold
            } else {
                1.0
            };
            (gain_a, gain_b)
        }
    };

    if !raw_a.is_finite() {
        return Err(CrossfaderSpecError::NonFiniteGain {
            side: String::from("A槽"),
        });
    }
    if !raw_b.is_finite() {
        return Err(CrossfaderSpecError::NonFiniteGain {
            side: String::from("B槽"),
        });
    }

    let deck_a = raw_a.clamp(0.0, 1.0);
    let deck_b = raw_b.clamp(0.0, 1.0);
    let combined_power = deck_a * deck_a + deck_b * deck_b;

    Ok(CrossfaderGains {
        deck_a,
        deck_b,
        bypass: 1.0,
        combined_power,
    })
}

pub fn verify_equal_power_sweep(
    curve: CrossfadeCurveKind,
    cut_threshold: f64,
    samples: usize,
    tolerance: f64,
) -> Result<(bool, f64), CrossfaderSpecError> {
    if samples < MIN_SWEEP_SAMPLES {
        return Err(CrossfaderSpecError::InvalidSweepSamples {
            actual: samples,
            min: MIN_SWEEP_SAMPLES,
        });
    }
    if !tolerance.is_finite() || tolerance <= 0.0 || tolerance > MAX_CUT_THRESHOLD {
        return Err(CrossfaderSpecError::InvalidPowerTolerance);
    }

    let denom = (samples - 1) as f64;
    let mut max_err = 0.0_f64;
    for idx in 0..samples {
        let p = (idx as f64) / denom;
        let gains = evaluate_curve_gains(p, curve, cut_threshold)?;
        let err = (gains.combined_power - 1.0).abs();
        if err > max_err {
            max_err = err;
        }
    }

    Ok((max_err <= tolerance, max_err))
}

pub fn summarize_assignments(
    rules: &[CrossfaderChannelRule],
    config: &CrossfaderSpecConfig,
) -> Result<DeckAssignmentSummary, CrossfaderSpecError> {
    validate_config(config)?;
    if rules.len() > config.max_channels {
        return Err(CrossfaderSpecError::InvalidChannelCount {
            actual: rules.len(),
            max: config.max_channels,
        });
    }

    let mut deck_a_count = 0_usize;
    let mut deck_b_count = 0_usize;
    let mut bypass_count = 0_usize;
    let mut locked_count = 0_usize;
    let mut channels_by_id = BTreeMap::new();
    let mut bypass_channels = BTreeSet::new();

    for rule in rules {
        let trimmed = rule.channel_id.trim();
        if trimmed.is_empty() {
            return Err(CrossfaderSpecError::EmptyChannelId);
        }
        if !rule.trim_gain.is_finite() || !(0.0..=MAX_TRIM_GAIN).contains(&rule.trim_gain) {
            return Err(CrossfaderSpecError::InvalidTrimGain {
                channel_id: trimmed.to_string(),
            });
        }
        if channels_by_id.contains_key(trimmed) {
            return Err(CrossfaderSpecError::DuplicateChannelId {
                channel_id: trimmed.to_string(),
            });
        }

        match rule.assignment {
            DeckAssignment::DeckA => deck_a_count += 1,
            DeckAssignment::DeckB => deck_b_count += 1,
            DeckAssignment::Bypass => {
                if !config.allow_bypass {
                    return Err(CrossfaderSpecError::BypassChannelForbidden {
                        channel_id: trimmed.to_string(),
                    });
                }
                bypass_count += 1;
                bypass_channels.insert(trimmed.to_string());
            }
        }

        if rule.locked {
            locked_count += 1;
        }
        channels_by_id.insert(trimmed.to_string(), rule.assignment);
    }

    if config.require_both_decks {
        if deck_a_count == 0 {
            return Err(CrossfaderSpecError::MissingDeckChannel {
                deck: DeckAssignment::DeckA,
            });
        }
        if deck_b_count == 0 {
            return Err(CrossfaderSpecError::MissingDeckChannel {
                deck: DeckAssignment::DeckB,
            });
        }
    }

    Ok(DeckAssignmentSummary {
        deck_a_count,
        deck_b_count,
        bypass_count,
        locked_count,
        channels_by_id,
        bypass_channels,
    })
}

pub fn evaluate_crossfader_spec(
    rules: &[CrossfaderChannelRule],
    config: &CrossfaderSpecConfig,
    position: f64,
) -> Result<CrossfaderSpecReport, CrossfaderSpecError> {
    let summary = summarize_assignments(rules, config)?;
    let gains = evaluate_curve_gains(position, config.curve, config.cut_threshold)?;
    let (equal_power_verified, max_power_error) = verify_equal_power_sweep(
        config.curve,
        config.cut_threshold,
        DEFAULT_SWEEP_SAMPLES,
        config.power_tolerance,
    )?;

    if config.curve.is_equal_power() && !equal_power_verified {
        return Err(CrossfaderSpecError::EqualPowerToleranceExceeded {
            curve: config.curve,
        });
    }

    let mut channel_gains = BTreeMap::new();
    for rule in rules {
        let key = rule.channel_id.trim().to_string();
        let (base_gain, is_bypassed) = match rule.assignment {
            DeckAssignment::DeckA => (gains.deck_a, false),
            DeckAssignment::DeckB => (gains.deck_b, false),
            DeckAssignment::Bypass => match rule.bypass_mode {
                BypassMode::DirectPassthrough => (gains.bypass, true),
                BypassMode::MuteWhenBypassed => (0.0, true),
            },
        };
        let effective_gain = rule.trim_gain * base_gain;
        if !effective_gain.is_finite() {
            return Err(CrossfaderSpecError::NonFiniteGain { side: key });
        }
        channel_gains.insert(
            key.clone(),
            ChannelOutputGain {
                channel_id: key,
                assignment: rule.assignment,
                effective_gain,
                is_bypassed,
            },
        );
    }

    Ok(CrossfaderSpecReport {
        summary,
        gains,
        channel_gains,
        equal_power_verified,
        max_power_error,
    })
}

pub fn reassign_channel(
    rules: &mut [CrossfaderChannelRule],
    channel_id: &str,
    new_assignment: DeckAssignment,
) -> Result<DeckAssignment, CrossfaderSpecError> {
    let target = channel_id.trim();
    if target.is_empty() {
        return Err(CrossfaderSpecError::EmptyChannelId);
    }
    for rule in rules.iter_mut() {
        if rule.channel_id.trim() == target {
            if rule.locked {
                return Err(CrossfaderSpecError::ChannelLocked {
                    channel_id: target.to_string(),
                });
            }
            let previous = rule.assignment;
            rule.assignment = new_assignment;
            return Ok(previous);
        }
    }
    Err(CrossfaderSpecError::ChannelNotFound {
        channel_id: target.to_string(),
    })
}

#[cfg(test)]
mod tests;
