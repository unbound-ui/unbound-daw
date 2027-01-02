use core::f64::consts::FRAC_PI_2;
use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const MAX_SUPPORTED_DURATION_MS: u32 = 60_000;
const DEFAULT_MIN_DURATION_MS: u32 = 0;
const DEFAULT_MAX_DURATION_MS: u32 = 10_000;
const DEFAULT_DURATION_MS: u32 = 250;
const DEFAULT_SWITCH_POINT: f64 = 0.5;
const MAX_CHANNEL_ID: u32 = 4_096;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ScopeDomain {
    Fader,
    Mute,
    Pan,
    Eq,
    Dynamics,
    AuxSend,
    Routing,
    InsertBypass,
    Preamp,
    Solo,
}

impl ScopeDomain {
    pub fn is_discrete(self) -> bool {
        matches!(
            self,
            Self::Mute | Self::Routing | Self::InsertBypass | Self::Solo
        )
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::Fader => "推子电平",
            Self::Mute => "静音开关",
            Self::Pan => "声像位置",
            Self::Eq => "均衡参数",
            Self::Dynamics => "动态处理",
            Self::AuxSend => "辅助发送",
            Self::Routing => "信号路由",
            Self::InsertBypass => "插入旁通",
            Self::Preamp => "话放增益",
            Self::Solo => "独奏开关",
        }
    }

    pub fn all_domains() -> [Self; 10] {
        [
            Self::Fader,
            Self::Mute,
            Self::Pan,
            Self::Eq,
            Self::Dynamics,
            Self::AuxSend,
            Self::Routing,
            Self::InsertBypass,
            Self::Preamp,
            Self::Solo,
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FilterMode {
    Safe,
    Isolate,
}

impl FilterMode {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::Safe => "保护模式",
            Self::Isolate => "隔离模式",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CrossfadeCurve {
    Linear,
    EqualPower,
    SCurve,
    Step,
    FastIn,
    FastOut,
}

impl CrossfadeCurve {
    pub fn evaluate(self, progress: f64) -> Result<f64, SnapshotRecallSpecError> {
        if !progress.is_finite() || !(0.0..=1.0).contains(&progress) {
            return Err(SnapshotRecallSpecError::InvalidProgress { value: progress });
        }
        let weight = match self {
            Self::Linear => progress,
            Self::EqualPower => (progress * FRAC_PI_2).sin(),
            Self::SCurve => progress * progress * (3.0 - 2.0 * progress),
            Self::Step => {
                if progress >= 1.0 {
                    1.0
                } else {
                    0.0
                }
            }
            Self::FastIn => {
                let remain = 1.0 - progress;
                1.0 - remain * remain
            }
            Self::FastOut => progress * progress,
        };
        Ok(weight.clamp(0.0, 1.0))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ParameterValue {
    Scalar { current: f64, target: f64 },
    Toggle { current: bool, target: bool },
}

impl ParameterValue {
    pub fn validate(self) -> Result<(), SnapshotRecallSpecError> {
        match self {
            Self::Scalar { current, target } => {
                if !current.is_finite() || !target.is_finite() {
                    return Err(SnapshotRecallSpecError::NonFiniteScalarValue { current, target });
                }
                Ok(())
            }
            Self::Toggle { .. } => Ok(()),
        }
    }

    pub fn is_scalar(self) -> bool {
        matches!(self, Self::Scalar { .. })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SampledRecallValue {
    Scalar(f64),
    Toggle(bool),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RecallDecision {
    Applied,
    SkippedGlobalSafe,
    SkippedChannelFullSafe,
    SkippedChannelIsolate,
}

impl RecallDecision {
    pub fn is_applied(self) -> bool {
        matches!(self, Self::Applied)
    }

    pub fn filter_mode(self) -> Option<FilterMode> {
        match self {
            Self::Applied => None,
            Self::SkippedGlobalSafe | Self::SkippedChannelFullSafe => Some(FilterMode::Safe),
            Self::SkippedChannelIsolate => Some(FilterMode::Isolate),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScopeFilterConfig {
    pub global_safe_domains: BTreeSet<ScopeDomain>,
    pub channel_full_safe: BTreeSet<u32>,
    pub channel_isolates: BTreeMap<u32, BTreeSet<ScopeDomain>>,
}

impl Default for ScopeFilterConfig {
    fn default() -> Self {
        Self::new()
    }
}

impl ScopeFilterConfig {
    pub fn new() -> Self {
        Self {
            global_safe_domains: BTreeSet::new(),
            channel_full_safe: BTreeSet::new(),
            channel_isolates: BTreeMap::new(),
        }
    }

    pub fn add_global_safe(&mut self, domain: ScopeDomain) -> bool {
        self.global_safe_domains.insert(domain)
    }

    pub fn remove_global_safe(&mut self, domain: ScopeDomain) -> bool {
        self.global_safe_domains.remove(&domain)
    }

    pub fn add_channel_full_safe(
        &mut self,
        channel_id: u32,
    ) -> Result<bool, SnapshotRecallSpecError> {
        validate_channel_id(channel_id)?;
        Ok(self.channel_full_safe.insert(channel_id))
    }

    pub fn remove_channel_full_safe(&mut self, channel_id: u32) -> bool {
        self.channel_full_safe.remove(&channel_id)
    }

    pub fn add_channel_isolate(
        &mut self,
        channel_id: u32,
        domain: ScopeDomain,
    ) -> Result<bool, SnapshotRecallSpecError> {
        validate_channel_id(channel_id)?;
        Ok(self
            .channel_isolates
            .entry(channel_id)
            .or_default()
            .insert(domain))
    }

    pub fn remove_channel_isolate(&mut self, channel_id: u32, domain: ScopeDomain) -> bool {
        let mut should_clean = false;
        let removed = if let Some(domains) = self.channel_isolates.get_mut(&channel_id) {
            let ok = domains.remove(&domain);
            should_clean = domains.is_empty();
            ok
        } else {
            false
        };
        if should_clean {
            self.channel_isolates.remove(&channel_id);
        }
        removed
    }

    pub fn validate(&self) -> Result<(), SnapshotRecallSpecError> {
        for &channel_id in &self.channel_full_safe {
            validate_channel_id(channel_id)?;
        }
        for (&channel_id, domains) in &self.channel_isolates {
            validate_channel_id(channel_id)?;
            if domains.is_empty() {
                return Err(SnapshotRecallSpecError::EmptyIsolateScopeSet { channel_id });
            }
        }
        Ok(())
    }

    pub fn evaluate_decision(&self, channel_id: u32, domain: ScopeDomain) -> RecallDecision {
        if self.global_safe_domains.contains(&domain) {
            return RecallDecision::SkippedGlobalSafe;
        }
        if self.channel_full_safe.contains(&channel_id) {
            return RecallDecision::SkippedChannelFullSafe;
        }
        if self
            .channel_isolates
            .get(&channel_id)
            .is_some_and(|domains| domains.contains(&domain))
        {
            return RecallDecision::SkippedChannelIsolate;
        }
        RecallDecision::Applied
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CrossfadePolicy {
    pub min_duration_ms: u32,
    pub max_duration_ms: u32,
    pub default_duration_ms: u32,
    pub domain_durations_ms: BTreeMap<ScopeDomain, u32>,
    pub domain_curves: BTreeMap<ScopeDomain, CrossfadeCurve>,
    pub default_curve: CrossfadeCurve,
    pub allow_discrete_crossfade: bool,
    pub discrete_switch_point: f64,
}

impl Default for CrossfadePolicy {
    fn default() -> Self {
        Self::standard()
    }
}

impl CrossfadePolicy {
    pub fn standard() -> Self {
        let mut domain_durations_ms = BTreeMap::new();
        domain_durations_ms.insert(ScopeDomain::Fader, 300);
        domain_durations_ms.insert(ScopeDomain::Pan, 200);
        domain_durations_ms.insert(ScopeDomain::Eq, 250);
        domain_durations_ms.insert(ScopeDomain::Dynamics, 250);
        domain_durations_ms.insert(ScopeDomain::AuxSend, 200);
        domain_durations_ms.insert(ScopeDomain::Preamp, 150);
        domain_durations_ms.insert(ScopeDomain::Mute, 0);
        domain_durations_ms.insert(ScopeDomain::Solo, 0);
        domain_durations_ms.insert(ScopeDomain::Routing, 0);
        domain_durations_ms.insert(ScopeDomain::InsertBypass, 0);

        let mut domain_curves = BTreeMap::new();
        domain_curves.insert(ScopeDomain::Fader, CrossfadeCurve::SCurve);
        domain_curves.insert(ScopeDomain::Pan, CrossfadeCurve::EqualPower);
        domain_curves.insert(ScopeDomain::Mute, CrossfadeCurve::Step);
        domain_curves.insert(ScopeDomain::Solo, CrossfadeCurve::Step);
        domain_curves.insert(ScopeDomain::Routing, CrossfadeCurve::Step);
        domain_curves.insert(ScopeDomain::InsertBypass, CrossfadeCurve::Step);

        Self {
            min_duration_ms: DEFAULT_MIN_DURATION_MS,
            max_duration_ms: DEFAULT_MAX_DURATION_MS,
            default_duration_ms: DEFAULT_DURATION_MS,
            domain_durations_ms,
            domain_curves,
            default_curve: CrossfadeCurve::Linear,
            allow_discrete_crossfade: false,
            discrete_switch_point: DEFAULT_SWITCH_POINT,
        }
    }

    pub fn validate(&self) -> Result<(), SnapshotRecallSpecError> {
        if self.min_duration_ms > self.max_duration_ms {
            return Err(SnapshotRecallSpecError::InvalidDurationBounds {
                min_ms: self.min_duration_ms,
                max_ms: self.max_duration_ms,
            });
        }
        if self.max_duration_ms > MAX_SUPPORTED_DURATION_MS {
            return Err(SnapshotRecallSpecError::DurationExceedsHardLimit {
                duration_ms: self.max_duration_ms,
                limit_ms: MAX_SUPPORTED_DURATION_MS,
            });
        }
        if self.default_duration_ms < self.min_duration_ms
            || self.default_duration_ms > self.max_duration_ms
        {
            return Err(SnapshotRecallSpecError::DurationOutOfBounds {
                duration_ms: self.default_duration_ms,
                min_ms: self.min_duration_ms,
                max_ms: self.max_duration_ms,
            });
        }
        if !self.discrete_switch_point.is_finite()
            || !(0.0..=1.0).contains(&self.discrete_switch_point)
        {
            return Err(SnapshotRecallSpecError::InvalidSwitchPoint {
                value: self.discrete_switch_point,
            });
        }
        for (&domain, &duration_ms) in &self.domain_durations_ms {
            self.validate_domain_duration(domain, duration_ms)?;
        }
        Ok(())
    }

    fn validate_domain_duration(
        &self,
        domain: ScopeDomain,
        duration_ms: u32,
    ) -> Result<(), SnapshotRecallSpecError> {
        if duration_ms < self.min_duration_ms || duration_ms > self.max_duration_ms {
            return Err(SnapshotRecallSpecError::DurationOutOfBounds {
                duration_ms,
                min_ms: self.min_duration_ms,
                max_ms: self.max_duration_ms,
            });
        }
        if domain.is_discrete() && !self.allow_discrete_crossfade && duration_ms > 0 {
            return Err(SnapshotRecallSpecError::DiscreteCrossfadeDisallowed {
                domain,
                duration_ms,
            });
        }
        Ok(())
    }

    pub fn resolve_duration_ms(
        &self,
        domain: ScopeDomain,
        override_ms: Option<u32>,
    ) -> Result<u32, SnapshotRecallSpecError> {
        let chosen = match override_ms {
            Some(ms) => ms,
            None => match self.domain_durations_ms.get(&domain).copied() {
                Some(ms) => ms,
                None => {
                    if domain.is_discrete() && !self.allow_discrete_crossfade {
                        0
                    } else {
                        self.default_duration_ms
                    }
                }
            },
        };
        self.validate_domain_duration(domain, chosen)?;
        Ok(chosen)
    }

    pub fn resolve_curve(
        &self,
        domain: ScopeDomain,
        override_curve: Option<CrossfadeCurve>,
    ) -> CrossfadeCurve {
        if let Some(curve) = override_curve {
            return curve;
        }
        if let Some(&curve) = self.domain_curves.get(&domain) {
            return curve;
        }
        if domain.is_discrete() {
            CrossfadeCurve::Step
        } else {
            self.default_curve
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RecallParameterSpec {
    pub channel_id: u32,
    pub domain: ScopeDomain,
    pub value: ParameterValue,
    pub duration_override_ms: Option<u32>,
    pub curve_override: Option<CrossfadeCurve>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RecallPlanItem {
    pub channel_id: u32,
    pub domain: ScopeDomain,
    pub decision: RecallDecision,
    pub effective_duration_ms: u32,
    pub effective_curve: CrossfadeCurve,
    pub value: ParameterValue,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RecallPlanSummary {
    pub total_items: usize,
    pub applied_count: usize,
    pub skipped_global_safe_count: usize,
    pub skipped_channel_full_safe_count: usize,
    pub skipped_channel_isolate_count: usize,
    pub max_effective_duration_ms: u32,
    pub items: Vec<RecallPlanItem>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum SnapshotRecallSpecError {
    InvalidChannelId {
        channel_id: u32,
        max_channel_id: u32,
    },
    EmptyIsolateScopeSet {
        channel_id: u32,
    },
    InvalidDurationBounds {
        min_ms: u32,
        max_ms: u32,
    },
    DurationExceedsHardLimit {
        duration_ms: u32,
        limit_ms: u32,
    },
    DurationOutOfBounds {
        duration_ms: u32,
        min_ms: u32,
        max_ms: u32,
    },
    DiscreteCrossfadeDisallowed {
        domain: ScopeDomain,
        duration_ms: u32,
    },
    InvalidSwitchPoint {
        value: f64,
    },
    InvalidProgress {
        value: f64,
    },
    NonFiniteScalarValue {
        current: f64,
        target: f64,
    },
    DuplicateRecallTarget {
        channel_id: u32,
        domain: ScopeDomain,
    },
    ValueDomainMismatch {
        channel_id: u32,
        domain: ScopeDomain,
    },
}

impl fmt::Display for SnapshotRecallSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidChannelId {
                channel_id,
                max_channel_id,
            } => write!(
                f,
                "通道编号 {channel_id} 无效，允许范围为 1 至 {max_channel_id}"
            ),
            Self::EmptyIsolateScopeSet { channel_id } => {
                write!(f, "通道 {channel_id} 的隔离作用域集合不能为空")
            }
            Self::InvalidDurationBounds { min_ms, max_ms } => {
                write!(
                    f,
                    "淡变时长范围无效：最小 {min_ms} 毫秒大于最大 {max_ms} 毫秒"
                )
            }
            Self::DurationExceedsHardLimit {
                duration_ms,
                limit_ms,
            } => write!(
                f,
                "淡变时长 {duration_ms} 毫秒超出系统硬上限 {limit_ms} 毫秒"
            ),
            Self::DurationOutOfBounds {
                duration_ms,
                min_ms,
                max_ms,
            } => write!(
                f,
                "淡变时长 {duration_ms} 毫秒超出策略允许范围 {min_ms} 至 {max_ms} 毫秒"
            ),
            Self::DiscreteCrossfadeDisallowed {
                domain,
                duration_ms,
            } => write!(
                f,
                "离散作用域「{}」当前禁止平滑淡变，不能设置 {duration_ms} 毫秒时长",
                domain.display_name()
            ),
            Self::InvalidSwitchPoint { value } => {
                write!(
                    f,
                    "离散切换点 {value} 无效，必须为 0.0 至 1.0 之间的有限数值"
                )
            }
            Self::InvalidProgress { value } => {
                write!(f, "淡变进度 {value} 无效，必须为 0.0 至 1.0 之间的有限数值")
            }
            Self::NonFiniteScalarValue { current, target } => {
                write!(
                    f,
                    "连续参数值必须为有限数值，当前值={current}，目标值={target}"
                )
            }
            Self::DuplicateRecallTarget { channel_id, domain } => write!(
                f,
                "场景回忆清单存在重复目标：通道 {channel_id} 的「{}」",
                domain.display_name()
            ),
            Self::ValueDomainMismatch { channel_id, domain } => write!(
                f,
                "通道 {channel_id} 的「{}」参数值类型与作用域不匹配",
                domain.display_name()
            ),
        }
    }
}

impl std::error::Error for SnapshotRecallSpecError {}

fn validate_channel_id(channel_id: u32) -> Result<(), SnapshotRecallSpecError> {
    if channel_id == 0 || channel_id > MAX_CHANNEL_ID {
        return Err(SnapshotRecallSpecError::InvalidChannelId {
            channel_id,
            max_channel_id: MAX_CHANNEL_ID,
        });
    }
    Ok(())
}

pub fn build_recall_plan(
    specs: &[RecallParameterSpec],
    filter: &ScopeFilterConfig,
    policy: &CrossfadePolicy,
) -> Result<RecallPlanSummary, SnapshotRecallSpecError> {
    filter.validate()?;
    policy.validate()?;

    let mut seen: BTreeSet<(u32, ScopeDomain)> = BTreeSet::new();
    let mut items = Vec::with_capacity(specs.len());
    let mut applied_count = 0usize;
    let mut skipped_global_safe_count = 0usize;
    let mut skipped_channel_full_safe_count = 0usize;
    let mut skipped_channel_isolate_count = 0usize;
    let mut max_effective_duration_ms = 0u32;

    for spec in specs {
        validate_channel_id(spec.channel_id)?;
        spec.value.validate()?;

        let expected_scalar = !spec.domain.is_discrete();
        if spec.value.is_scalar() != expected_scalar {
            return Err(SnapshotRecallSpecError::ValueDomainMismatch {
                channel_id: spec.channel_id,
                domain: spec.domain,
            });
        }

        if !seen.insert((spec.channel_id, spec.domain)) {
            return Err(SnapshotRecallSpecError::DuplicateRecallTarget {
                channel_id: spec.channel_id,
                domain: spec.domain,
            });
        }

        let decision = filter.evaluate_decision(spec.channel_id, spec.domain);
        let effective_curve = policy.resolve_curve(spec.domain, spec.curve_override);
        let effective_duration_ms = match decision {
            RecallDecision::Applied => {
                let dur = policy.resolve_duration_ms(spec.domain, spec.duration_override_ms)?;
                applied_count += 1;
                if dur > max_effective_duration_ms {
                    max_effective_duration_ms = dur;
                }
                dur
            }
            RecallDecision::SkippedGlobalSafe => {
                skipped_global_safe_count += 1;
                0
            }
            RecallDecision::SkippedChannelFullSafe => {
                skipped_channel_full_safe_count += 1;
                0
            }
            RecallDecision::SkippedChannelIsolate => {
                skipped_channel_isolate_count += 1;
                0
            }
        };

        items.push(RecallPlanItem {
            channel_id: spec.channel_id,
            domain: spec.domain,
            decision,
            effective_duration_ms,
            effective_curve,
            value: spec.value,
        });
    }

    Ok(RecallPlanSummary {
        total_items: items.len(),
        applied_count,
        skipped_global_safe_count,
        skipped_channel_full_safe_count,
        skipped_channel_isolate_count,
        max_effective_duration_ms,
        items,
    })
}

pub fn sample_recall_item(
    item: &RecallPlanItem,
    elapsed_ms: u32,
    policy: &CrossfadePolicy,
) -> Result<SampledRecallValue, SnapshotRecallSpecError> {
    policy.validate()?;
    item.value.validate()?;

    if !item.decision.is_applied() {
        return Ok(match item.value {
            ParameterValue::Scalar { current, .. } => SampledRecallValue::Scalar(current),
            ParameterValue::Toggle { current, .. } => SampledRecallValue::Toggle(current),
        });
    }

    let progress = if item.effective_duration_ms == 0 {
        1.0
    } else if elapsed_ms >= item.effective_duration_ms {
        1.0
    } else {
        f64::from(elapsed_ms) / f64::from(item.effective_duration_ms)
    };

    match item.value {
        ParameterValue::Scalar { current, target } => {
            let weight = item.effective_curve.evaluate(progress)?;
            let interpolated = current + (target - current) * weight;
            Ok(SampledRecallValue::Scalar(interpolated))
        }
        ParameterValue::Toggle { current, target } => {
            let value =
                if item.effective_duration_ms == 0 || progress >= policy.discrete_switch_point {
                    target
                } else {
                    current
                };
            Ok(SampledRecallValue::Toggle(value))
        }
    }
}

#[cfg(test)]
mod tests;
