use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::f64::consts::FRAC_PI_2;
use std::fmt;

const MAX_CHANNELS: usize = 512;
const MAX_PARAMS_PER_CHANNEL: usize = 256;
const MAX_TIMELINE_STEPS: u32 = 4096;
const VALID_MASK_BITS: u32 = 0x03FF;
const VALUE_EPSILON: f64 = 1e-12;

#[derive(Debug, Clone, PartialEq)]
pub enum SnapshotMorphMaskError {
    EmptySnapshotId,
    InvalidChannelId(u32),
    InvalidParameterId(u32),
    InvalidMorphFactor(f64),
    InvalidCurveTension(f64),
    InvalidNormalizedValue {
        channel_id: u32,
        param_id: u32,
        value: f64,
    },
    InvalidStepCount(u32),
    InvalidSampleRate(u32),
    InvalidDurationMs(u64),
    ChannelCapacityExceeded {
        count: usize,
        limit: usize,
    },
    ParameterCapacityExceeded {
        channel_id: u32,
        count: usize,
        limit: usize,
    },
}

impl fmt::Display for SnapshotMorphMaskError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptySnapshotId => write!(f, "快照标识不能为空"),
            Self::InvalidChannelId(id) => write!(f, "通道编号无效：{}，必须大于 0", id),
            Self::InvalidParameterId(id) => write!(f, "参数编号无效：{}，必须大于 0", id),
            Self::InvalidMorphFactor(val) => {
                write!(f, "变形系数无效：{}，必须为 0.0 到 1.0 之间的有限值", val)
            }
            Self::InvalidCurveTension(val) => {
                write!(f, "曲线张力无效：{}，必须为 -1.0 到 1.0 之间的有限值", val)
            }
            Self::InvalidNormalizedValue {
                channel_id,
                param_id,
                value,
            } => write!(
                f,
                "通道 {} 参数 {} 的归一化数值无效：{}，必须为 0.0 到 1.0 之间的有限值",
                channel_id, param_id, value
            ),
            Self::InvalidStepCount(steps) => {
                write!(
                    f,
                    "时间轴采样步数无效：{}，必须在 2 到 {} 之间",
                    steps, MAX_TIMELINE_STEPS
                )
            }
            Self::InvalidSampleRate(rate) => {
                write!(f, "采样率无效：{}，必须大于 0", rate)
            }
            Self::InvalidDurationMs(ms) => {
                write!(f, "变形时长无效：{} 毫秒，不能超过 600000 毫秒", ms)
            }
            Self::ChannelCapacityExceeded { count, limit } => {
                write!(f, "通道数量 {} 超出上限 {}", count, limit)
            }
            Self::ParameterCapacityExceeded {
                channel_id,
                count,
                limit,
            } => write!(
                f,
                "通道 {} 的参数数量 {} 超出上限 {}",
                channel_id, count, limit
            ),
        }
    }
}

impl Error for SnapshotMorphMaskError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RecallDomain {
    Volume,
    Pan,
    Mute,
    Solo,
    Sends,
    Eq,
    Dynamics,
    Inserts,
    Routing,
    AutomationMode,
}

impl RecallDomain {
    pub fn bit(self) -> u32 {
        match self {
            Self::Volume => 1 << 0,
            Self::Pan => 1 << 1,
            Self::Mute => 1 << 2,
            Self::Solo => 1 << 3,
            Self::Sends => 1 << 4,
            Self::Eq => 1 << 5,
            Self::Dynamics => 1 << 6,
            Self::Inserts => 1 << 7,
            Self::Routing => 1 << 8,
            Self::AutomationMode => 1 << 9,
        }
    }

    pub fn all() -> [RecallDomain; 10] {
        [
            Self::Volume,
            Self::Pan,
            Self::Mute,
            Self::Solo,
            Self::Sends,
            Self::Eq,
            Self::Dynamics,
            Self::Inserts,
            Self::Routing,
            Self::AutomationMode,
        ]
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Volume => "音量",
            Self::Pan => "声像",
            Self::Mute => "静音",
            Self::Solo => "独奏",
            Self::Sends => "发送",
            Self::Eq => "均衡器",
            Self::Dynamics => "动态处理",
            Self::Inserts => "插入效果器",
            Self::Routing => "路由",
            Self::AutomationMode => "自动化模式",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct RecallSafeMask {
    bits: u32,
}

impl RecallSafeMask {
    pub fn new(bits: u32) -> Self {
        Self {
            bits: bits & VALID_MASK_BITS,
        }
    }

    pub fn none() -> Self {
        Self { bits: 0 }
    }

    pub fn all() -> Self {
        Self {
            bits: VALID_MASK_BITS,
        }
    }

    pub fn from_domains(domains: &[RecallDomain]) -> Self {
        let mut bits = 0u32;
        for domain in domains {
            bits |= domain.bit();
        }
        Self {
            bits: bits & VALID_MASK_BITS,
        }
    }

    pub fn is_protected(self, domain: RecallDomain) -> bool {
        (self.bits & domain.bit()) != 0
    }

    pub fn set_protected(&mut self, domain: RecallDomain, protected: bool) {
        if protected {
            self.bits |= domain.bit();
        } else {
            self.bits &= !domain.bit();
        }
        self.bits &= VALID_MASK_BITS;
    }

    pub fn union(self, other: Self) -> Self {
        Self {
            bits: (self.bits | other.bits) & VALID_MASK_BITS,
        }
    }

    pub fn intersect(self, other: Self) -> Self {
        Self {
            bits: (self.bits & other.bits) & VALID_MASK_BITS,
        }
    }

    pub fn bits(self) -> u32 {
        self.bits
    }

    pub fn protected_count(self) -> u32 {
        self.bits.count_ones()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RecallSafePolicy {
    pub global_mask: RecallSafeMask,
    pub channel_masks: BTreeMap<u32, RecallSafeMask>,
    pub parameter_locks: BTreeSet<(u32, u32)>,
}

impl RecallSafePolicy {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_global_mask(&mut self, mask: RecallSafeMask) {
        self.global_mask = RecallSafeMask::new(mask.bits());
    }

    pub fn set_channel_mask(
        &mut self,
        channel_id: u32,
        mask: RecallSafeMask,
    ) -> Result<(), SnapshotMorphMaskError> {
        if channel_id == 0 {
            return Err(SnapshotMorphMaskError::InvalidChannelId(channel_id));
        }
        let cleaned = RecallSafeMask::new(mask.bits());
        if cleaned.bits() == 0 {
            self.channel_masks.remove(&channel_id);
        } else {
            if !self.channel_masks.contains_key(&channel_id)
                && self.channel_masks.len() >= MAX_CHANNELS
            {
                return Err(SnapshotMorphMaskError::ChannelCapacityExceeded {
                    count: self.channel_masks.len() + 1,
                    limit: MAX_CHANNELS,
                });
            }
            self.channel_masks.insert(channel_id, cleaned);
        }
        Ok(())
    }

    pub fn lock_parameter(
        &mut self,
        channel_id: u32,
        param_id: u32,
    ) -> Result<(), SnapshotMorphMaskError> {
        if channel_id == 0 {
            return Err(SnapshotMorphMaskError::InvalidChannelId(channel_id));
        }
        if param_id == 0 {
            return Err(SnapshotMorphMaskError::InvalidParameterId(param_id));
        }
        self.parameter_locks.insert((channel_id, param_id));
        Ok(())
    }

    pub fn unlock_parameter(&mut self, channel_id: u32, param_id: u32) {
        self.parameter_locks.remove(&(channel_id, param_id));
    }

    pub fn effective_mask_for_channel(&self, channel_id: u32) -> RecallSafeMask {
        let ch_mask = self
            .channel_masks
            .get(&channel_id)
            .copied()
            .unwrap_or_else(RecallSafeMask::none);
        self.global_mask.union(ch_mask)
    }

    pub fn protection_reason(
        &self,
        channel_id: u32,
        param_id: u32,
        domain: RecallDomain,
    ) -> Option<ParamMorphAction> {
        if self.parameter_locks.contains(&(channel_id, param_id)) {
            return Some(ParamMorphAction::ProtectedByParameterLock);
        }
        if self
            .channel_masks
            .get(&channel_id)
            .is_some_and(|mask| mask.is_protected(domain))
        {
            return Some(ParamMorphAction::ProtectedByChannelMask);
        }
        if self.global_mask.is_protected(domain) {
            return Some(ParamMorphAction::ProtectedByGlobalMask);
        }
        None
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MorphCurve {
    Linear,
    EqualPower,
    SCurve,
    Exponential,
    Logarithmic,
    Stepped,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParameterBlendMode {
    Continuous,
    DiscreteMidpoint,
    DiscreteEnd,
    HoldSource,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MorphConfig {
    pub curve: MorphCurve,
    pub tension: f64,
    pub duration_ms: u64,
    pub sample_rate_hz: u32,
    pub respect_recall_safe: bool,
    pub clamp_normalized: bool,
}

impl MorphConfig {
    pub fn default_linear() -> Self {
        Self {
            curve: MorphCurve::Linear,
            tension: 0.0,
            duration_ms: 500,
            sample_rate_hz: 48_000,
            respect_recall_safe: true,
            clamp_normalized: true,
        }
    }

    pub fn validate(&self) -> Result<(), SnapshotMorphMaskError> {
        if !self.tension.is_finite() || !(-1.0..=1.0).contains(&self.tension) {
            return Err(SnapshotMorphMaskError::InvalidCurveTension(self.tension));
        }
        if self.sample_rate_hz == 0 {
            return Err(SnapshotMorphMaskError::InvalidSampleRate(
                self.sample_rate_hz,
            ));
        }
        if self.duration_ms > 600_000 {
            return Err(SnapshotMorphMaskError::InvalidDurationMs(self.duration_ms));
        }
        Ok(())
    }

    pub fn total_frames(&self) -> Result<u64, SnapshotMorphMaskError> {
        self.validate()?;
        let numerator = self
            .duration_ms
            .saturating_mul(u64::from(self.sample_rate_hz));
        Ok(numerator / 1000)
    }
}

pub fn evaluate_curve(
    curve: MorphCurve,
    factor: f64,
    tension: f64,
) -> Result<f64, SnapshotMorphMaskError> {
    if !factor.is_finite() || !(0.0..=1.0).contains(&factor) {
        return Err(SnapshotMorphMaskError::InvalidMorphFactor(factor));
    }
    if !tension.is_finite() || !(-1.0..=1.0).contains(&tension) {
        return Err(SnapshotMorphMaskError::InvalidCurveTension(tension));
    }
    if factor == 0.0 {
        return Ok(0.0);
    }
    if factor == 1.0 {
        return Ok(1.0);
    }

    let base = match curve {
        MorphCurve::Linear => factor,
        MorphCurve::EqualPower => (factor * FRAC_PI_2).sin(),
        MorphCurve::SCurve => factor * factor * (3.0 - 2.0 * factor),
        MorphCurve::Exponential => factor * factor,
        MorphCurve::Logarithmic => {
            let inv = 1.0 - factor;
            1.0 - inv * inv
        }
        MorphCurve::Stepped => {
            return Ok(if factor >= 0.5 { 1.0 } else { 0.0 });
        }
    };

    let shaped = if tension > 0.0 {
        let exponent = 1.0 + tension * 2.0;
        base.powf(exponent)
    } else if tension < 0.0 {
        let exponent = 1.0 + (-tension) * 2.0;
        1.0 - (1.0 - base).powf(exponent)
    } else {
        base
    };

    Ok(shaped.clamp(0.0, 1.0))
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SnapshotParamValue {
    pub domain: RecallDomain,
    pub blend_mode: ParameterBlendMode,
    pub value: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChannelSnapshot {
    pub channel_id: u32,
    pub params: BTreeMap<u32, SnapshotParamValue>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MixSnapshot {
    pub snapshot_id: String,
    pub label: String,
    pub channels: BTreeMap<u32, ChannelSnapshot>,
}

impl MixSnapshot {
    pub fn new(snapshot_id: String, label: String) -> Result<Self, SnapshotMorphMaskError> {
        if snapshot_id.trim().is_empty() {
            return Err(SnapshotMorphMaskError::EmptySnapshotId);
        }
        Ok(Self {
            snapshot_id,
            label,
            channels: BTreeMap::new(),
        })
    }

    pub fn insert_param(
        &mut self,
        channel_id: u32,
        param_id: u32,
        entry: SnapshotParamValue,
    ) -> Result<(), SnapshotMorphMaskError> {
        if channel_id == 0 {
            return Err(SnapshotMorphMaskError::InvalidChannelId(channel_id));
        }
        if param_id == 0 {
            return Err(SnapshotMorphMaskError::InvalidParameterId(param_id));
        }
        if !entry.value.is_finite() || !(0.0..=1.0).contains(&entry.value) {
            return Err(SnapshotMorphMaskError::InvalidNormalizedValue {
                channel_id,
                param_id,
                value: entry.value,
            });
        }

        if !self.channels.contains_key(&channel_id) && self.channels.len() >= MAX_CHANNELS {
            return Err(SnapshotMorphMaskError::ChannelCapacityExceeded {
                count: self.channels.len() + 1,
                limit: MAX_CHANNELS,
            });
        }

        let channel = self
            .channels
            .entry(channel_id)
            .or_insert_with(|| ChannelSnapshot {
                channel_id,
                params: BTreeMap::new(),
            });

        if !channel.params.contains_key(&param_id) && channel.params.len() >= MAX_PARAMS_PER_CHANNEL
        {
            return Err(SnapshotMorphMaskError::ParameterCapacityExceeded {
                channel_id,
                count: channel.params.len() + 1,
                limit: MAX_PARAMS_PER_CHANNEL,
            });
        }

        channel.params.insert(param_id, entry);
        Ok(())
    }

    pub fn param(&self, channel_id: u32, param_id: u32) -> Option<SnapshotParamValue> {
        self.channels
            .get(&channel_id)
            .and_then(|ch| ch.params.get(&param_id))
            .copied()
    }

    pub fn total_params(&self) -> usize {
        self.channels.values().map(|ch| ch.params.len()).sum()
    }

    pub fn validate(&self) -> Result<(), SnapshotMorphMaskError> {
        if self.snapshot_id.trim().is_empty() {
            return Err(SnapshotMorphMaskError::EmptySnapshotId);
        }
        if self.channels.len() > MAX_CHANNELS {
            return Err(SnapshotMorphMaskError::ChannelCapacityExceeded {
                count: self.channels.len(),
                limit: MAX_CHANNELS,
            });
        }
        for (&channel_id, channel) in &self.channels {
            if channel_id == 0 || channel.channel_id != channel_id {
                return Err(SnapshotMorphMaskError::InvalidChannelId(channel_id));
            }
            if channel.params.len() > MAX_PARAMS_PER_CHANNEL {
                return Err(SnapshotMorphMaskError::ParameterCapacityExceeded {
                    channel_id,
                    count: channel.params.len(),
                    limit: MAX_PARAMS_PER_CHANNEL,
                });
            }
            for (&param_id, entry) in &channel.params {
                if param_id == 0 {
                    return Err(SnapshotMorphMaskError::InvalidParameterId(param_id));
                }
                if !entry.value.is_finite() || !(0.0..=1.0).contains(&entry.value) {
                    return Err(SnapshotMorphMaskError::InvalidNormalizedValue {
                        channel_id,
                        param_id,
                        value: entry.value,
                    });
                }
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParamMorphAction {
    Morphed,
    ProtectedByGlobalMask,
    ProtectedByChannelMask,
    ProtectedByParameterLock,
    HeldByBlendMode,
    MissingInTarget,
    MissingInSource,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParamMorphRecord {
    pub channel_id: u32,
    pub param_id: u32,
    pub domain: RecallDomain,
    pub source_value: Option<f64>,
    pub target_value: Option<f64>,
    pub output_value: f64,
    pub action: ParamMorphAction,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MorphEvaluationReport {
    pub source_id: String,
    pub target_id: String,
    pub raw_factor: f64,
    pub shaped_factor: f64,
    pub snapshot: MixSnapshot,
    pub records: Vec<ParamMorphRecord>,
    pub morphed_count: usize,
    pub protected_count: usize,
    pub held_count: usize,
}

pub fn morph_snapshots(
    source: &MixSnapshot,
    target: &MixSnapshot,
    policy: &RecallSafePolicy,
    config: &MorphConfig,
    factor: f64,
) -> Result<MorphEvaluationReport, SnapshotMorphMaskError> {
    source.validate()?;
    target.validate()?;
    config.validate()?;
    let shaped_factor = evaluate_curve(config.curve, factor, config.tension)?;

    let mut channel_ids = BTreeSet::new();
    for &id in source.channels.keys() {
        channel_ids.insert(id);
    }
    for &id in target.channels.keys() {
        channel_ids.insert(id);
    }

    let mut output_snapshot = MixSnapshot::new(
        format!("{}_to_{}", source.snapshot_id, target.snapshot_id),
        format!("变形快照：{:.3}", shaped_factor),
    )?;

    let mut records = Vec::new();
    let mut morphed_count = 0usize;
    let mut protected_count = 0usize;
    let mut held_count = 0usize;

    for channel_id in channel_ids {
        let mut param_ids = BTreeSet::new();
        if let Some(ch) = source.channels.get(&channel_id) {
            for &pid in ch.params.keys() {
                param_ids.insert(pid);
            }
        }
        if let Some(ch) = target.channels.get(&channel_id) {
            for &pid in ch.params.keys() {
                param_ids.insert(pid);
            }
        }

        for param_id in param_ids {
            let src_opt = source.param(channel_id, param_id);
            let dst_opt = target.param(channel_id, param_id);

            let (domain, blend_mode, output_value, action) = match (src_opt, dst_opt) {
                (Some(src), Some(dst)) => {
                    if config.respect_recall_safe
                        && let Some(reason) =
                            policy.protection_reason(channel_id, param_id, src.domain)
                    {
                        protected_count += 1;
                        (src.domain, src.blend_mode, src.value, reason)
                    } else {
                        match src.blend_mode {
                            ParameterBlendMode::Continuous => {
                                let raw = src.value + (dst.value - src.value) * shaped_factor;
                                let final_val = if config.clamp_normalized {
                                    raw.clamp(0.0, 1.0)
                                } else {
                                    raw
                                };
                                morphed_count += 1;
                                (
                                    src.domain,
                                    src.blend_mode,
                                    final_val,
                                    ParamMorphAction::Morphed,
                                )
                            }
                            ParameterBlendMode::DiscreteMidpoint => {
                                let final_val = if shaped_factor >= 0.5 {
                                    dst.value
                                } else {
                                    src.value
                                };
                                morphed_count += 1;
                                (
                                    src.domain,
                                    src.blend_mode,
                                    final_val,
                                    ParamMorphAction::Morphed,
                                )
                            }
                            ParameterBlendMode::DiscreteEnd => {
                                let final_val = if factor >= 1.0 { dst.value } else { src.value };
                                morphed_count += 1;
                                (
                                    src.domain,
                                    src.blend_mode,
                                    final_val,
                                    ParamMorphAction::Morphed,
                                )
                            }
                            ParameterBlendMode::HoldSource => {
                                held_count += 1;
                                (
                                    src.domain,
                                    src.blend_mode,
                                    src.value,
                                    ParamMorphAction::HeldByBlendMode,
                                )
                            }
                        }
                    }
                }
                (Some(src), None) => {
                    held_count += 1;
                    (
                        src.domain,
                        src.blend_mode,
                        src.value,
                        ParamMorphAction::MissingInTarget,
                    )
                }
                (None, Some(dst)) => {
                    if config.respect_recall_safe
                        && policy
                            .protection_reason(channel_id, param_id, dst.domain)
                            .is_some()
                    {
                        protected_count += 1;
                        (
                            dst.domain,
                            dst.blend_mode,
                            dst.value,
                            ParamMorphAction::MissingInSource,
                        )
                    } else {
                        held_count += 1;
                        (
                            dst.domain,
                            dst.blend_mode,
                            dst.value,
                            ParamMorphAction::MissingInSource,
                        )
                    }
                }
                (None, None) => continue,
            };

            let clamped = output_value.clamp(0.0, 1.0);
            output_snapshot.insert_param(
                channel_id,
                param_id,
                SnapshotParamValue {
                    domain,
                    blend_mode,
                    value: clamped,
                },
            )?;

            records.push(ParamMorphRecord {
                channel_id,
                param_id,
                domain,
                source_value: src_opt.map(|s| s.value),
                target_value: dst_opt.map(|d| d.value),
                output_value: clamped,
                action,
            });
        }
    }

    Ok(MorphEvaluationReport {
        source_id: source.snapshot_id.clone(),
        target_id: target.snapshot_id.clone(),
        raw_factor: factor,
        shaped_factor,
        snapshot: output_snapshot,
        records,
        morphed_count,
        protected_count,
        held_count,
    })
}

pub fn sample_morph_timeline(
    source: &MixSnapshot,
    target: &MixSnapshot,
    policy: &RecallSafePolicy,
    config: &MorphConfig,
    steps: u32,
) -> Result<Vec<MorphEvaluationReport>, SnapshotMorphMaskError> {
    if !(2..=MAX_TIMELINE_STEPS).contains(&steps) {
        return Err(SnapshotMorphMaskError::InvalidStepCount(steps));
    }
    let denom = f64::from(steps - 1);
    let mut timeline = Vec::with_capacity(steps as usize);
    for idx in 0..steps {
        let factor = if idx == steps - 1 {
            1.0
        } else {
            f64::from(idx) / denom
        };
        timeline.push(morph_snapshots(source, target, policy, config, factor)?);
    }
    Ok(timeline)
}

pub fn diff_recall_safe_impact(
    source: &MixSnapshot,
    target: &MixSnapshot,
    policy: &RecallSafePolicy,
) -> Result<BTreeMap<RecallDomain, usize>, SnapshotMorphMaskError> {
    source.validate()?;
    target.validate()?;

    let mut counts = BTreeMap::new();
    for (&channel_id, src_channel) in &source.channels {
        for (&param_id, src_val) in &src_channel.params {
            if let Some(dst_val) = target.param(channel_id, param_id)
                && (src_val.value - dst_val.value).abs() > VALUE_EPSILON
                && policy
                    .protection_reason(channel_id, param_id, src_val.domain)
                    .is_none()
            {
                *counts.entry(src_val.domain).or_insert(0) += 1;
            }
        }
    }
    Ok(counts)
}

#[cfg(test)]
mod tests;
