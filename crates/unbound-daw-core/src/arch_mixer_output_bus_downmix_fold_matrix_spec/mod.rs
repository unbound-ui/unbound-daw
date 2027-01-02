use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const NEG_3DB_LINEAR: f64 = core::f64::consts::FRAC_1_SQRT_2;
const NEG_4_5DB_LINEAR: f64 = 0.5946035575013605;
const NEG_6DB_LINEAR: f64 = 0.5;
const MIN_CEILING_DB: f64 = -24.0;
const MAX_CEILING_DB: f64 = 0.0;
const SOFT_KNEE_RATIO: f64 = 0.8;
const COEFF_EPSILON: f64 = 1e-12;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChannelRole {
    Left,
    Right,
    Center,
    Lfe,
    LeftSurround,
    RightSurround,
    LeftRear,
    RightRear,
}

impl ChannelRole {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Left => "左前置",
            Self::Right => "右前置",
            Self::Center => "中置",
            Self::Lfe => "低频效果",
            Self::LeftSurround => "左环绕",
            Self::RightSurround => "右环绕",
            Self::LeftRear => "左后环绕",
            Self::RightRear => "右后环绕",
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::Left => "L",
            Self::Right => "R",
            Self::Center => "C",
            Self::Lfe => "LFE",
            Self::LeftSurround => "Ls",
            Self::RightSurround => "Rs",
            Self::LeftRear => "Lrs",
            Self::RightRear => "Rrs",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SpeakerLayout {
    Mono,
    Stereo,
    Surround51,
    Surround71,
}

impl SpeakerLayout {
    pub fn channels(self) -> &'static [ChannelRole] {
        match self {
            Self::Mono => &[ChannelRole::Center],
            Self::Stereo => &[ChannelRole::Left, ChannelRole::Right],
            Self::Surround51 => &[
                ChannelRole::Left,
                ChannelRole::Right,
                ChannelRole::Center,
                ChannelRole::Lfe,
                ChannelRole::LeftSurround,
                ChannelRole::RightSurround,
            ],
            Self::Surround71 => &[
                ChannelRole::Left,
                ChannelRole::Right,
                ChannelRole::Center,
                ChannelRole::Lfe,
                ChannelRole::LeftSurround,
                ChannelRole::RightSurround,
                ChannelRole::LeftRear,
                ChannelRole::RightRear,
            ],
        }
    }

    pub fn channel_count(self) -> usize {
        self.channels().len()
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Mono => "单声道",
            Self::Stereo => "立体声",
            Self::Surround51 => "5.1 环绕声",
            Self::Surround71 => "7.1 环绕声",
        }
    }

    pub fn is_surround(self) -> bool {
        matches!(self, Self::Surround51 | Self::Surround71)
    }

    pub fn can_downmix_to(self, target: Self) -> bool {
        matches!(
            (self, target),
            (Self::Mono, Self::Mono)
                | (Self::Stereo, Self::Stereo)
                | (Self::Stereo, Self::Mono)
                | (Self::Surround51, Self::Surround51)
                | (Self::Surround51, Self::Stereo)
                | (Self::Surround51, Self::Mono)
                | (Self::Surround71, Self::Surround71)
                | (Self::Surround71, Self::Stereo)
                | (Self::Surround71, Self::Mono)
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SurroundFoldLevel {
    Minus3Db,
    Minus4Point5Db,
    Minus6Db,
    Muted,
}

impl SurroundFoldLevel {
    pub fn linear_gain(self) -> f64 {
        match self {
            Self::Minus3Db => NEG_3DB_LINEAR,
            Self::Minus4Point5Db => NEG_4_5DB_LINEAR,
            Self::Minus6Db => NEG_6DB_LINEAR,
            Self::Muted => 0.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LfePolicy {
    Exclude,
    IncludeAtMinus6Db,
    IncludeAtMinus3Db,
    CustomGain(f64),
}

impl LfePolicy {
    pub fn resolved_gain(self) -> Result<f64, DownmixSpecError> {
        match self {
            Self::Exclude => Ok(0.0),
            Self::IncludeAtMinus6Db => Ok(NEG_6DB_LINEAR),
            Self::IncludeAtMinus3Db => Ok(NEG_3DB_LINEAR),
            Self::CustomGain(value) => {
                if !value.is_finite() || value < 0.0 || value > 1.0 {
                    Err(DownmixSpecError::InvalidCustomLfeGain { value })
                } else {
                    Ok(value)
                }
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MonoFoldLaw {
    PowerPreserving,
    AmplitudeSum,
}

impl MonoFoldLaw {
    pub fn pair_gain(self) -> f64 {
        match self {
            Self::PowerPreserving => NEG_3DB_LINEAR,
            Self::AmplitudeSum => NEG_6DB_LINEAR,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ClippingProtection {
    None,
    HeadroomNormalize,
    PeakLimit,
    SoftKneeLimit,
}

impl ClippingProtection {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::None => "无保护",
            Self::HeadroomNormalize => "余量归一化",
            Self::PeakLimit => "硬峰值限幅",
            Self::SoftKneeLimit => "软拐点限幅",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum DownmixSpecError {
    UnsupportedDirection {
        source: SpeakerLayout,
        target: SpeakerLayout,
    },
    InvalidChannelCount {
        expected: usize,
        actual: usize,
    },
    NonFiniteCoefficient {
        source: ChannelRole,
        target: ChannelRole,
    },
    NegativeCoefficient {
        source: ChannelRole,
        target: ChannelRole,
        value: f64,
    },
    CoefficientExceedsUnit {
        source: ChannelRole,
        target: ChannelRole,
        value: f64,
    },
    NonFiniteSample {
        channel: ChannelRole,
        frame_index: usize,
    },
    InvalidCustomLfeGain {
        value: f64,
    },
    InvalidCeilingDb {
        value: f64,
    },
    MissingChannelMapping {
        source: ChannelRole,
        target: ChannelRole,
    },
    EmptyFrameBuffer,
}

impl fmt::Display for DownmixSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnsupportedDirection { source, target } => {
                write!(
                    f,
                    "不支持从{}下混至{}的折叠方向",
                    source.label_zh(),
                    target.label_zh()
                )
            }
            Self::InvalidChannelCount { expected, actual } => {
                write!(f, "采样帧声道数不匹配：期望 {expected}，实际 {actual}")
            }
            Self::NonFiniteCoefficient { source, target } => {
                write!(
                    f,
                    "折叠系数非有限值：{} -> {}",
                    source.label_zh(),
                    target.label_zh()
                )
            }
            Self::NegativeCoefficient {
                source,
                target,
                value,
            } => {
                write!(
                    f,
                    "折叠系数不能为负数：{} -> {} = {value}",
                    source.label_zh(),
                    target.label_zh()
                )
            }
            Self::CoefficientExceedsUnit {
                source,
                target,
                value,
            } => {
                write!(
                    f,
                    "折叠系数超出单位上限 1.0：{} -> {} = {value}",
                    source.label_zh(),
                    target.label_zh()
                )
            }
            Self::NonFiniteSample {
                channel,
                frame_index,
            } => {
                write!(
                    f,
                    "第 {frame_index} 帧{}声道包含非有限采样值",
                    channel.label_zh()
                )
            }
            Self::InvalidCustomLfeGain { value } => {
                write!(f, "自定义低频效果增益无效：{value}，需位于 [0.0, 1.0]")
            }
            Self::InvalidCeilingDb { value } => {
                write!(
                    f,
                    "削波保护上限电平无效：{value} dBFS，需位于 [{MIN_CEILING_DB}, {MAX_CEILING_DB}]"
                )
            }
            Self::MissingChannelMapping { source, target } => {
                write!(
                    f,
                    "自定义矩阵存在未声明声道映射：{} -> {}",
                    source.label_zh(),
                    target.label_zh()
                )
            }
            Self::EmptyFrameBuffer => write!(f, "待下混的音频帧缓冲区为空"),
        }
    }
}

impl std::error::Error for DownmixSpecError {}

#[derive(Clone, Debug, PartialEq)]
pub struct DownmixConfig {
    pub source: SpeakerLayout,
    pub target: SpeakerLayout,
    pub center_level: SurroundFoldLevel,
    pub surround_level: SurroundFoldLevel,
    pub rear_level: SurroundFoldLevel,
    pub lfe_policy: LfePolicy,
    pub mono_law: MonoFoldLaw,
    pub clipping_protection: ClippingProtection,
    pub ceiling_db: f64,
}

impl DownmixConfig {
    pub fn itu_bs775_default(source: SpeakerLayout, target: SpeakerLayout) -> Self {
        Self {
            source,
            target,
            center_level: SurroundFoldLevel::Minus3Db,
            surround_level: SurroundFoldLevel::Minus3Db,
            rear_level: SurroundFoldLevel::Minus3Db,
            lfe_policy: LfePolicy::Exclude,
            mono_law: MonoFoldLaw::PowerPreserving,
            clipping_protection: ClippingProtection::HeadroomNormalize,
            ceiling_db: -1.0,
        }
    }

    pub fn validate(&self) -> Result<(), DownmixSpecError> {
        if !self.source.can_downmix_to(self.target) {
            return Err(DownmixSpecError::UnsupportedDirection {
                source: self.source,
                target: self.target,
            });
        }
        let _ = self.lfe_policy.resolved_gain()?;
        if !self.ceiling_db.is_finite()
            || self.ceiling_db < MIN_CEILING_DB
            || self.ceiling_db > MAX_CEILING_DB
        {
            return Err(DownmixSpecError::InvalidCeilingDb {
                value: self.ceiling_db,
            });
        }
        Ok(())
    }

    pub fn ceiling_linear(&self) -> f64 {
        db_to_linear(self.ceiling_db)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct DownmixMatrix {
    source: SpeakerLayout,
    target: SpeakerLayout,
    weights: BTreeMap<(ChannelRole, ChannelRole), f64>,
}

impl DownmixMatrix {
    pub fn from_itu_bs775(config: &DownmixConfig) -> Result<Self, DownmixSpecError> {
        config.validate()?;
        let lfe_gain = config.lfe_policy.resolved_gain()?;
        let center_gain = config.center_level.linear_gain();
        let surround_gain = config.surround_level.linear_gain();
        let rear_gain = config.rear_level.linear_gain();
        let mono_pair = config.mono_law.pair_gain();
        let mut weights = BTreeMap::new();

        match (config.source, config.target) {
            (src, dst) if src == dst => {
                for &ch in src.channels() {
                    weights.insert((ch, ch), 1.0);
                }
            }
            (SpeakerLayout::Stereo, SpeakerLayout::Mono) => {
                weights.insert((ChannelRole::Left, ChannelRole::Center), mono_pair);
                weights.insert((ChannelRole::Right, ChannelRole::Center), mono_pair);
            }
            (SpeakerLayout::Surround51, SpeakerLayout::Stereo) => {
                weights.insert((ChannelRole::Left, ChannelRole::Left), 1.0);
                weights.insert((ChannelRole::Right, ChannelRole::Right), 1.0);
                weights.insert((ChannelRole::Center, ChannelRole::Left), center_gain);
                weights.insert((ChannelRole::Center, ChannelRole::Right), center_gain);
                weights.insert(
                    (ChannelRole::LeftSurround, ChannelRole::Left),
                    surround_gain,
                );
                weights.insert(
                    (ChannelRole::RightSurround, ChannelRole::Right),
                    surround_gain,
                );
                if lfe_gain > 0.0 {
                    let lfe_per_side = lfe_gain * NEG_3DB_LINEAR;
                    weights.insert((ChannelRole::Lfe, ChannelRole::Left), lfe_per_side);
                    weights.insert((ChannelRole::Lfe, ChannelRole::Right), lfe_per_side);
                }
            }
            (SpeakerLayout::Surround71, SpeakerLayout::Stereo) => {
                weights.insert((ChannelRole::Left, ChannelRole::Left), 1.0);
                weights.insert((ChannelRole::Right, ChannelRole::Right), 1.0);
                weights.insert((ChannelRole::Center, ChannelRole::Left), center_gain);
                weights.insert((ChannelRole::Center, ChannelRole::Right), center_gain);
                weights.insert(
                    (ChannelRole::LeftSurround, ChannelRole::Left),
                    surround_gain,
                );
                weights.insert(
                    (ChannelRole::RightSurround, ChannelRole::Right),
                    surround_gain,
                );
                weights.insert((ChannelRole::LeftRear, ChannelRole::Left), rear_gain);
                weights.insert((ChannelRole::RightRear, ChannelRole::Right), rear_gain);
                if lfe_gain > 0.0 {
                    let lfe_per_side = lfe_gain * NEG_3DB_LINEAR;
                    weights.insert((ChannelRole::Lfe, ChannelRole::Left), lfe_per_side);
                    weights.insert((ChannelRole::Lfe, ChannelRole::Right), lfe_per_side);
                }
            }
            (SpeakerLayout::Surround51, SpeakerLayout::Mono) => {
                weights.insert((ChannelRole::Left, ChannelRole::Center), mono_pair);
                weights.insert((ChannelRole::Right, ChannelRole::Center), mono_pair);
                weights.insert((ChannelRole::Center, ChannelRole::Center), center_gain);
                weights.insert(
                    (ChannelRole::LeftSurround, ChannelRole::Center),
                    surround_gain * mono_pair,
                );
                weights.insert(
                    (ChannelRole::RightSurround, ChannelRole::Center),
                    surround_gain * mono_pair,
                );
                if lfe_gain > 0.0 {
                    weights.insert((ChannelRole::Lfe, ChannelRole::Center), lfe_gain);
                }
            }
            (SpeakerLayout::Surround71, SpeakerLayout::Mono) => {
                weights.insert((ChannelRole::Left, ChannelRole::Center), mono_pair);
                weights.insert((ChannelRole::Right, ChannelRole::Center), mono_pair);
                weights.insert((ChannelRole::Center, ChannelRole::Center), center_gain);
                weights.insert(
                    (ChannelRole::LeftSurround, ChannelRole::Center),
                    surround_gain * mono_pair,
                );
                weights.insert(
                    (ChannelRole::RightSurround, ChannelRole::Center),
                    surround_gain * mono_pair,
                );
                weights.insert(
                    (ChannelRole::LeftRear, ChannelRole::Center),
                    rear_gain * mono_pair,
                );
                weights.insert(
                    (ChannelRole::RightRear, ChannelRole::Center),
                    rear_gain * mono_pair,
                );
                if lfe_gain > 0.0 {
                    weights.insert((ChannelRole::Lfe, ChannelRole::Center), lfe_gain);
                }
            }
            (source, target) => {
                return Err(DownmixSpecError::UnsupportedDirection { source, target });
            }
        }

        let matrix = Self {
            source: config.source,
            target: config.target,
            weights,
        };
        matrix.validate()?;
        Ok(matrix)
    }

    pub fn from_custom(
        source: SpeakerLayout,
        target: SpeakerLayout,
        weights: BTreeMap<(ChannelRole, ChannelRole), f64>,
    ) -> Result<Self, DownmixSpecError> {
        if !source.can_downmix_to(target) {
            return Err(DownmixSpecError::UnsupportedDirection { source, target });
        }
        let matrix = Self {
            source,
            target,
            weights,
        };
        matrix.validate()?;
        Ok(matrix)
    }

    pub fn source(&self) -> SpeakerLayout {
        self.source
    }

    pub fn target(&self) -> SpeakerLayout {
        self.target
    }

    pub fn weight(&self, source: ChannelRole, target: ChannelRole) -> f64 {
        self.weights.get(&(source, target)).copied().unwrap_or(0.0)
    }

    pub fn row_sum(&self, target: ChannelRole) -> f64 {
        self.source
            .channels()
            .iter()
            .map(|&src| self.weight(src, target))
            .sum()
    }

    pub fn row_power_sum(&self, target: ChannelRole) -> f64 {
        self.source
            .channels()
            .iter()
            .map(|&src| {
                let w = self.weight(src, target);
                w * w
            })
            .sum()
    }

    pub fn worst_case_peak_gain(&self) -> f64 {
        self.target
            .channels()
            .iter()
            .map(|&dst| self.row_sum(dst))
            .fold(0.0_f64, f64::max)
    }

    pub fn worst_case_headroom_db(&self) -> f64 {
        let peak_gain = self.worst_case_peak_gain();
        if peak_gain > 1.0 {
            -linear_to_db(peak_gain)
        } else {
            0.0
        }
    }

    pub fn normalization_factor(&self) -> f64 {
        let peak_gain = self.worst_case_peak_gain();
        if peak_gain > 1.0 {
            1.0 / peak_gain
        } else {
            1.0
        }
    }

    pub fn normalized(&self) -> Self {
        let factor = self.normalization_factor();
        let weights = self
            .weights
            .iter()
            .map(|(&key, &val)| (key, val * factor))
            .collect();
        Self {
            source: self.source,
            target: self.target,
            weights,
        }
    }

    pub fn active_source_roles(&self) -> BTreeSet<ChannelRole> {
        self.weights
            .iter()
            .filter_map(|(&(src, _), &val)| if val > COEFF_EPSILON { Some(src) } else { None })
            .collect()
    }

    pub fn active_target_roles(&self) -> BTreeSet<ChannelRole> {
        self.weights
            .iter()
            .filter_map(|(&(_, dst), &val)| if val > COEFF_EPSILON { Some(dst) } else { None })
            .collect()
    }

    pub fn validate(&self) -> Result<(), DownmixSpecError> {
        let valid_sources: BTreeSet<ChannelRole> = self.source.channels().iter().copied().collect();
        let valid_targets: BTreeSet<ChannelRole> = self.target.channels().iter().copied().collect();
        for (&(src, dst), &value) in &self.weights {
            if !valid_sources.contains(&src) || !valid_targets.contains(&dst) {
                return Err(DownmixSpecError::MissingChannelMapping {
                    source: src,
                    target: dst,
                });
            }
            if !value.is_finite() {
                return Err(DownmixSpecError::NonFiniteCoefficient {
                    source: src,
                    target: dst,
                });
            }
            if value < 0.0 {
                return Err(DownmixSpecError::NegativeCoefficient {
                    source: src,
                    target: dst,
                    value,
                });
            }
            if value > 1.0 + COEFF_EPSILON {
                return Err(DownmixSpecError::CoefficientExceedsUnit {
                    source: src,
                    target: dst,
                    value,
                });
            }
        }
        Ok(())
    }

    pub fn apply_frame(
        &self,
        input: &[f64],
        config: &DownmixConfig,
    ) -> Result<Vec<f64>, DownmixSpecError> {
        let report = self.apply_frames(&[input.to_vec()], config)?;
        report
            .frames
            .into_iter()
            .next()
            .ok_or(DownmixSpecError::EmptyFrameBuffer)
    }

    pub fn apply_frames(
        &self,
        frames: &[Vec<f64>],
        config: &DownmixConfig,
    ) -> Result<DownmixReport, DownmixSpecError> {
        config.validate()?;
        if frames.is_empty() {
            return Err(DownmixSpecError::EmptyFrameBuffer);
        }
        let expected_in = self.source.channel_count();
        let ceiling = config.ceiling_linear();
        let norm_factor = if config.clipping_protection == ClippingProtection::HeadroomNormalize {
            let peak_gain = self.worst_case_peak_gain();
            if peak_gain > ceiling {
                ceiling / peak_gain
            } else {
                1.0
            }
        } else {
            1.0
        };

        let mut output_frames = Vec::with_capacity(frames.len());
        let mut peak_before = 0.0_f64;
        let mut peak_after = 0.0_f64;
        let mut clipped_count = 0usize;
        let mut protected_count = 0usize;
        let mut per_target_peak: BTreeMap<ChannelRole, f64> = BTreeMap::new();

        for (frame_index, frame) in frames.iter().enumerate() {
            if frame.len() != expected_in {
                return Err(DownmixSpecError::InvalidChannelCount {
                    expected: expected_in,
                    actual: frame.len(),
                });
            }
            for (ch_idx, &sample) in frame.iter().enumerate() {
                if !sample.is_finite() {
                    return Err(DownmixSpecError::NonFiniteSample {
                        channel: self.source.channels()[ch_idx],
                        frame_index,
                    });
                }
            }

            let mut out_frame = Vec::with_capacity(self.target.channel_count());
            for &dst in self.target.channels() {
                let mut sum = 0.0_f64;
                for (src_idx, &src) in self.source.channels().iter().enumerate() {
                    sum += frame[src_idx] * self.weight(src, dst);
                }
                let abs_raw = sum.abs();
                if abs_raw > peak_before {
                    peak_before = abs_raw;
                }

                let processed = match config.clipping_protection {
                    ClippingProtection::None => {
                        if abs_raw > 1.0 {
                            clipped_count += 1;
                        }
                        sum
                    }
                    ClippingProtection::HeadroomNormalize => {
                        let scaled = sum * norm_factor;
                        if norm_factor < 1.0 && abs_raw > 0.0 {
                            protected_count += 1;
                        }
                        scaled
                    }
                    ClippingProtection::PeakLimit => {
                        if abs_raw > ceiling {
                            protected_count += 1;
                            sum.signum() * ceiling
                        } else {
                            sum
                        }
                    }
                    ClippingProtection::SoftKneeLimit => {
                        let knee = ceiling * SOFT_KNEE_RATIO;
                        if abs_raw > knee {
                            protected_count += 1;
                            soft_knee_limit(sum, ceiling)
                        } else {
                            sum
                        }
                    }
                };

                let abs_out = processed.abs();
                if abs_out > peak_after {
                    peak_after = abs_out;
                }
                let entry = per_target_peak.entry(dst).or_insert(0.0);
                if abs_out > *entry {
                    *entry = abs_out;
                }
                out_frame.push(processed);
            }
            output_frames.push(out_frame);
        }

        let applied_attenuation_linear =
            if config.clipping_protection == ClippingProtection::HeadroomNormalize {
                norm_factor
            } else if peak_before > ceiling && peak_before > 0.0 {
                peak_after / peak_before
            } else {
                1.0
            };

        Ok(DownmixReport {
            frames: output_frames,
            peak_before_protection: peak_before,
            peak_after_protection: peak_after,
            applied_attenuation_linear,
            clipped_sample_count: clipped_count,
            protected_sample_count: protected_count,
            per_target_peak,
        })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct DownmixReport {
    pub frames: Vec<Vec<f64>>,
    pub peak_before_protection: f64,
    pub peak_after_protection: f64,
    pub applied_attenuation_linear: f64,
    pub clipped_sample_count: usize,
    pub protected_sample_count: usize,
    pub per_target_peak: BTreeMap<ChannelRole, f64>,
}

fn db_to_linear(db: f64) -> f64 {
    10.0_f64.powf(db / 20.0)
}

fn linear_to_db(linear: f64) -> f64 {
    20.0 * linear.log10()
}

fn soft_knee_limit(sample: f64, ceiling: f64) -> f64 {
    let knee = ceiling * SOFT_KNEE_RATIO;
    let abs_val = sample.abs();
    if abs_val <= knee {
        return sample;
    }
    let headroom = ceiling - knee;
    if headroom <= COEFF_EPSILON {
        return sample.signum() * ceiling;
    }
    let excess = (abs_val - knee) / headroom;
    sample.signum() * (knee + headroom * excess.tanh())
}

#[cfg(test)]
mod tests;
