use core::f64::consts::{FRAC_1_SQRT_2, PI};
use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const EPSILON: f64 = 1.0e-12;
const SILENCE_ENERGY_FLOOR: f64 = 1.0e-18;
const MAX_REGISTRY_PROFILES: usize = 256;
const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_WIDTH: f64 = 0.0;
const MAX_WIDTH: f64 = 3.0;
const MIN_SIDE_GAIN: f64 = 1.0;
const MAX_SIDE_GAIN: f64 = 4.0;
const MIN_LOW_MONO_HZ: f64 = 20.0;
const MAX_LOW_MONO_HZ: f64 = 500.0;
const MAX_KNEE_WIDTH: f64 = 0.5;
const BISECTION_STEPS: usize = 48;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MsWidthSpecError {
    NonFiniteValue {
        field: String,
    },
    OutOfRange {
        field: String,
        value_text: String,
        min_text: String,
        max_text: String,
    },
    InvalidCrossoverFrequency {
        crossover_hz_text: String,
        nyquist_hz_text: String,
    },
    EmptyBuffer,
    EmptyIdentifier {
        field: String,
    },
    DuplicateProfileId {
        profile_id: String,
    },
    ProfileNotFound {
        profile_id: String,
    },
    ProfileLocked {
        profile_id: String,
    },
    RegistryCapacityExceeded {
        max_capacity: usize,
    },
    InvalidCorrelationFloor {
        floor_text: String,
    },
}

impl fmt::Display for MsWidthSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NonFiniteValue { field } => {
                write!(f, "字段「{field}」包含非有限浮点数（NaN 或无穷大）")
            }
            Self::OutOfRange {
                field,
                value_text,
                min_text,
                max_text,
            } => write!(
                f,
                "字段「{field}」取值 {value_text} 超出允许范围 [{min_text}, {max_text}]"
            ),
            Self::InvalidCrossoverFrequency {
                crossover_hz_text,
                nyquist_hz_text,
            } => write!(
                f,
                "低频单声道收束分频点 {crossover_hz_text} Hz 必须严格低于奈奎斯特频率 {nyquist_hz_text} Hz"
            ),
            Self::EmptyBuffer => write!(f, "输入立体声采样缓冲不能为空"),
            Self::EmptyIdentifier { field } => write!(f, "字段「{field}」标识不能为空白字符串"),
            Self::DuplicateProfileId { profile_id } => {
                write!(f, "声场配置档案「{profile_id}」已存在，禁止重复注册")
            }
            Self::ProfileNotFound { profile_id } => {
                write!(f, "未找到声场配置档案「{profile_id}」")
            }
            Self::ProfileLocked { profile_id } => {
                write!(f, "声场配置档案「{profile_id}」已锁定，禁止修改或删除")
            }
            Self::RegistryCapacityExceeded { max_capacity } => {
                write!(f, "声场配置档案注册表已达容量上限 {max_capacity}")
            }
            Self::InvalidCorrelationFloor { floor_text } => {
                write!(f, "相关度下限阈值 {floor_text} 必须位于 [-1.0, 1.0] 区间内")
            }
        }
    }
}

impl std::error::Error for MsWidthSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MsNormalization {
    HalfSum,
    EqualPower,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum EnergyCompensationMode {
    None,
    PreserveTotalRms,
    PreserveMidLevel,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ClampAction {
    Unchanged,
    SoftKneeReduced,
    HardClampedToFloor,
    MonoCollapsed,
    SilenceBypass,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StereoSample {
    pub left: f64,
    pub right: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MsSample {
    pub mid: f64,
    pub side: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WidthEllipse {
    pub major_axis: f64,
    pub minor_axis: f64,
    pub eccentricity: f64,
    pub aspect_ratio: f64,
    pub tilt_degrees: f64,
    pub phase_inverted_dominant: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StereoMetrics {
    pub mid_energy: f64,
    pub side_energy: f64,
    pub left_energy: f64,
    pub right_energy: f64,
    pub total_energy: f64,
    pub cross_lr: f64,
    pub cross_ms: f64,
    pub correlation: f64,
    pub side_to_mid_ratio: f64,
    pub balance_db: f64,
    pub ellipse: WidthEllipse,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MsWidthConfig {
    pub normalization: MsNormalization,
    pub target_width: f64,
    pub min_correlation: f64,
    pub max_side_gain: f64,
    pub correlation_knee_width: f64,
    pub low_band_mono_hz: f64,
    pub low_band_side_retain: f64,
    pub coupling_strength: f64,
    pub sample_rate_hz: f64,
    pub compensation_mode: EnergyCompensationMode,
}

impl Default for MsWidthConfig {
    fn default() -> Self {
        Self {
            normalization: MsNormalization::EqualPower,
            target_width: 1.0,
            min_correlation: 0.0,
            max_side_gain: 2.0,
            correlation_knee_width: 0.15,
            low_band_mono_hz: 120.0,
            low_band_side_retain: 0.0,
            coupling_strength: 0.5,
            sample_rate_hz: 48_000.0,
            compensation_mode: EnergyCompensationMode::PreserveTotalRms,
        }
    }
}

impl MsWidthConfig {
    pub fn validate(&self) -> Result<(), MsWidthSpecError> {
        ensure_in_range("目标声场宽度", self.target_width, MIN_WIDTH, MAX_WIDTH)?;
        if !self.min_correlation.is_finite() {
            return Err(MsWidthSpecError::NonFiniteValue {
                field: String::from("相关度下限"),
            });
        }
        if !(-1.0..=1.0).contains(&self.min_correlation) {
            return Err(MsWidthSpecError::InvalidCorrelationFloor {
                floor_text: format!("{:.4}", self.min_correlation),
            });
        }
        ensure_in_range(
            "侧声道最大增益",
            self.max_side_gain,
            MIN_SIDE_GAIN,
            MAX_SIDE_GAIN,
        )?;
        ensure_in_range(
            "相关度软拐点宽度",
            self.correlation_knee_width,
            0.0,
            MAX_KNEE_WIDTH,
        )?;
        ensure_in_range(
            "低频单声道收束频率",
            self.low_band_mono_hz,
            MIN_LOW_MONO_HZ,
            MAX_LOW_MONO_HZ,
        )?;
        ensure_in_range("低频侧声道保留率", self.low_band_side_retain, 0.0, 1.0)?;
        ensure_in_range("低频收束耦合强度", self.coupling_strength, 0.0, 1.0)?;
        ensure_in_range(
            "采样率",
            self.sample_rate_hz,
            MIN_SAMPLE_RATE_HZ,
            MAX_SAMPLE_RATE_HZ,
        )?;
        let nyquist = self.sample_rate_hz * 0.5;
        if self.low_band_mono_hz >= nyquist {
            return Err(MsWidthSpecError::InvalidCrossoverFrequency {
                crossover_hz_text: format!("{:.2}", self.low_band_mono_hz),
                nyquist_hz_text: format!("{:.2}", nyquist),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CorrelationClampReport {
    pub requested_width: f64,
    pub max_allowed_width: f64,
    pub effective_low_side_gain: f64,
    pub effective_high_width: f64,
    pub folded_low_energy: f64,
    pub compensation_gain: f64,
    pub clamp_action: ClampAction,
    pub pre_metrics: StereoMetrics,
    pub post_metrics: StereoMetrics,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CoupledProcessOutput {
    pub samples: Vec<StereoSample>,
    pub report: CorrelationClampReport,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RegistryAuditSummary {
    pub total_profiles: usize,
    pub locked_profiles: usize,
    pub mono_safe_profiles: usize,
    pub strict_bass_mono_profiles: usize,
    pub normalization_counts: BTreeMap<MsNormalization, usize>,
    pub action_hint_tags: BTreeSet<String>,
}

#[derive(Debug, Clone, Default)]
pub struct MsWidthProfileRegistry {
    profiles: BTreeMap<String, MsWidthConfig>,
    locked_ids: BTreeSet<String>,
    tags_by_profile: BTreeMap<String, BTreeSet<String>>,
}

impl MsWidthProfileRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register(
        &mut self,
        profile_id: &str,
        config: MsWidthConfig,
        tags: &[&str],
    ) -> Result<(), MsWidthSpecError> {
        let id = normalize_id(profile_id, "配置档案标识")?;
        config.validate()?;
        if self.profiles.contains_key(&id) {
            return Err(MsWidthSpecError::DuplicateProfileId { profile_id: id });
        }
        if self.profiles.len() >= MAX_REGISTRY_PROFILES {
            return Err(MsWidthSpecError::RegistryCapacityExceeded {
                max_capacity: MAX_REGISTRY_PROFILES,
            });
        }
        let mut tag_set = BTreeSet::new();
        for tag in tags {
            let trimmed = tag.trim();
            if !trimmed.is_empty() {
                tag_set.insert(trimmed.to_string());
            }
        }
        self.profiles.insert(id.clone(), config);
        self.tags_by_profile.insert(id, tag_set);
        Ok(())
    }

    pub fn lock(&mut self, profile_id: &str) -> Result<(), MsWidthSpecError> {
        let id = normalize_id(profile_id, "配置档案标识")?;
        if !self.profiles.contains_key(&id) {
            return Err(MsWidthSpecError::ProfileNotFound { profile_id: id });
        }
        self.locked_ids.insert(id);
        Ok(())
    }

    pub fn update(
        &mut self,
        profile_id: &str,
        config: MsWidthConfig,
    ) -> Result<(), MsWidthSpecError> {
        let id = normalize_id(profile_id, "配置档案标识")?;
        if !self.profiles.contains_key(&id) {
            return Err(MsWidthSpecError::ProfileNotFound { profile_id: id });
        }
        if self.locked_ids.contains(&id) {
            return Err(MsWidthSpecError::ProfileLocked { profile_id: id });
        }
        config.validate()?;
        self.profiles.insert(id, config);
        Ok(())
    }

    pub fn remove(&mut self, profile_id: &str) -> Result<MsWidthConfig, MsWidthSpecError> {
        let id = normalize_id(profile_id, "配置档案标识")?;
        if !self.profiles.contains_key(&id) {
            return Err(MsWidthSpecError::ProfileNotFound { profile_id: id });
        }
        if self.locked_ids.contains(&id) {
            return Err(MsWidthSpecError::ProfileLocked { profile_id: id });
        }
        self.tags_by_profile.remove(&id);
        match self.profiles.remove(&id) {
            Some(cfg) => Ok(cfg),
            None => Err(MsWidthSpecError::ProfileNotFound { profile_id: id }),
        }
    }

    pub fn get(&self, profile_id: &str) -> Option<&MsWidthConfig> {
        self.profiles.get(profile_id.trim())
    }

    pub fn audit_summary(&self) -> RegistryAuditSummary {
        let mut mono_safe_profiles = 0usize;
        let mut strict_bass_mono_profiles = 0usize;
        let mut normalization_counts = BTreeMap::new();
        let mut action_hint_tags = BTreeSet::new();
        for (id, cfg) in &self.profiles {
            if cfg.min_correlation >= 0.0 {
                mono_safe_profiles += 1;
            }
            if cfg.low_band_side_retain <= EPSILON {
                strict_bass_mono_profiles += 1;
            }
            let entry = normalization_counts
                .entry(cfg.normalization)
                .or_insert(0usize);
            *entry += 1;
            if let Some(tags) = self.tags_by_profile.get(id) {
                for tag in tags {
                    action_hint_tags.insert(tag.clone());
                }
            }
        }
        RegistryAuditSummary {
            total_profiles: self.profiles.len(),
            locked_profiles: self.locked_ids.len(),
            mono_safe_profiles,
            strict_bass_mono_profiles,
            normalization_counts,
            action_hint_tags,
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct OnePoleLowPass {
    alpha: f64,
    state: f64,
}

impl OnePoleLowPass {
    fn new(cutoff_hz: f64, sample_rate_hz: f64) -> Self {
        let dt = 1.0 / sample_rate_hz;
        let rc = 1.0 / (2.0 * PI * cutoff_hz);
        let alpha = dt / (rc + dt);
        Self { alpha, state: 0.0 }
    }

    fn process(&mut self, input: f64) -> f64 {
        self.state += self.alpha * (input - self.state);
        self.state
    }
}

fn ensure_in_range(field: &str, value: f64, min: f64, max: f64) -> Result<(), MsWidthSpecError> {
    if !value.is_finite() {
        return Err(MsWidthSpecError::NonFiniteValue {
            field: field.to_string(),
        });
    }
    if value < min || value > max {
        return Err(MsWidthSpecError::OutOfRange {
            field: field.to_string(),
            value_text: format!("{value:.4}"),
            min_text: format!("{min:.4}"),
            max_text: format!("{max:.4}"),
        });
    }
    Ok(())
}

fn normalize_id(raw: &str, field: &str) -> Result<String, MsWidthSpecError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(MsWidthSpecError::EmptyIdentifier {
            field: field.to_string(),
        });
    }
    Ok(trimmed.to_string())
}

pub fn encode_ms(sample: StereoSample, normalization: MsNormalization) -> MsSample {
    match normalization {
        MsNormalization::HalfSum => MsSample {
            mid: 0.5 * (sample.left + sample.right),
            side: 0.5 * (sample.left - sample.right),
        },
        MsNormalization::EqualPower => MsSample {
            mid: (sample.left + sample.right) * FRAC_1_SQRT_2,
            side: (sample.left - sample.right) * FRAC_1_SQRT_2,
        },
    }
}

pub fn decode_ms(sample: MsSample, normalization: MsNormalization) -> StereoSample {
    match normalization {
        MsNormalization::HalfSum => StereoSample {
            left: sample.mid + sample.side,
            right: sample.mid - sample.side,
        },
        MsNormalization::EqualPower => StereoSample {
            left: (sample.mid + sample.side) * FRAC_1_SQRT_2,
            right: (sample.mid - sample.side) * FRAC_1_SQRT_2,
        },
    }
}

pub fn compute_width_ellipse(
    left_energy: f64,
    right_energy: f64,
    cross_lr: f64,
    sample_count: usize,
) -> WidthEllipse {
    if sample_count == 0 {
        return WidthEllipse {
            major_axis: 0.0,
            minor_axis: 0.0,
            eccentricity: 0.0,
            aspect_ratio: 0.0,
            tilt_degrees: 0.0,
            phase_inverted_dominant: false,
        };
    }
    let inv_n = 1.0 / (sample_count as f64);
    let xx = (left_energy * inv_n).max(0.0);
    let yy = (right_energy * inv_n).max(0.0);
    let xy = cross_lr * inv_n;
    let trace = xx + yy;
    let diff = xx - yy;
    let disc = (diff * diff + 4.0 * xy * xy).sqrt();
    let lambda_max = (0.5 * (trace + disc)).max(0.0);
    let lambda_min = (0.5 * (trace - disc)).max(0.0);
    let major_axis = lambda_max.sqrt();
    let minor_axis = lambda_min.sqrt();
    let eccentricity = if lambda_max > SILENCE_ENERGY_FLOOR {
        (1.0 - (lambda_min / lambda_max).clamp(0.0, 1.0)).sqrt()
    } else {
        0.0
    };
    let aspect_ratio = if major_axis > EPSILON {
        (minor_axis / major_axis).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let tilt_radians = 0.5 * (2.0 * xy).atan2(diff);
    WidthEllipse {
        major_axis,
        minor_axis,
        eccentricity,
        aspect_ratio,
        tilt_degrees: tilt_radians.to_degrees(),
        phase_inverted_dominant: xy < -EPSILON,
    }
}

pub fn analyze_stereo(
    samples: &[StereoSample],
    normalization: MsNormalization,
) -> Result<StereoMetrics, MsWidthSpecError> {
    if samples.is_empty() {
        return Err(MsWidthSpecError::EmptyBuffer);
    }
    let mut mid_energy = 0.0;
    let mut side_energy = 0.0;
    let mut left_energy = 0.0;
    let mut right_energy = 0.0;
    let mut cross_lr = 0.0;
    let mut cross_ms = 0.0;
    for sample in samples {
        if !sample.left.is_finite() || !sample.right.is_finite() {
            return Err(MsWidthSpecError::NonFiniteValue {
                field: String::from("立体声采样"),
            });
        }
        let ms = encode_ms(*sample, normalization);
        mid_energy += ms.mid * ms.mid;
        side_energy += ms.side * ms.side;
        left_energy += sample.left * sample.left;
        right_energy += sample.right * sample.right;
        cross_lr += sample.left * sample.right;
        cross_ms += ms.mid * ms.side;
    }
    let total_energy = left_energy + right_energy;
    let denom = (left_energy * right_energy).sqrt();
    let correlation = if denom > SILENCE_ENERGY_FLOOR {
        (cross_lr / denom).clamp(-1.0, 1.0)
    } else {
        1.0
    };
    let side_to_mid_ratio = if mid_energy > SILENCE_ENERGY_FLOOR {
        (side_energy / mid_energy).sqrt()
    } else if side_energy > SILENCE_ENERGY_FLOOR {
        f64::INFINITY
    } else {
        0.0
    };
    let balance_db = if left_energy > SILENCE_ENERGY_FLOOR && right_energy > SILENCE_ENERGY_FLOOR {
        10.0 * (right_energy / left_energy).log10()
    } else {
        0.0
    };
    let ellipse = compute_width_ellipse(left_energy, right_energy, cross_lr, samples.len());
    Ok(StereoMetrics {
        mid_energy,
        side_energy,
        left_energy,
        right_energy,
        total_energy,
        cross_lr,
        cross_ms,
        correlation,
        side_to_mid_ratio,
        balance_db,
        ellipse,
    })
}

fn correlation_for_width(mid_energy: f64, side_energy: f64, cross_ms: f64, width: f64) -> f64 {
    let w2 = width * width;
    let scaled_side = w2 * side_energy;
    let num = mid_energy - scaled_side;
    let sum = mid_energy + scaled_side;
    let term = (sum * sum - 4.0 * w2 * cross_ms * cross_ms).max(0.0);
    let denom = term.sqrt();
    if denom <= SILENCE_ENERGY_FLOOR {
        if mid_energy <= SILENCE_ENERGY_FLOOR && scaled_side <= SILENCE_ENERGY_FLOOR {
            1.0
        } else {
            -1.0
        }
    } else {
        (num / denom).clamp(-1.0, 1.0)
    }
}

pub fn solve_max_width_for_correlation(
    mid_energy: f64,
    side_energy: f64,
    cross_ms: f64,
    min_correlation: f64,
    width_cap: f64,
) -> f64 {
    if side_energy <= SILENCE_ENERGY_FLOOR {
        return width_cap;
    }
    if mid_energy <= SILENCE_ENERGY_FLOOR {
        return if min_correlation <= -1.0 + EPSILON {
            width_cap
        } else {
            0.0
        };
    }
    if correlation_for_width(mid_energy, side_energy, cross_ms, width_cap) >= min_correlation {
        return width_cap;
    }
    if correlation_for_width(mid_energy, side_energy, cross_ms, 0.0) < min_correlation {
        return 0.0;
    }
    let mut lo = 0.0;
    let mut hi = width_cap;
    for _ in 0..BISECTION_STEPS {
        let mid = 0.5 * (lo + hi);
        if correlation_for_width(mid_energy, side_energy, cross_ms, mid) >= min_correlation {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    lo
}

fn apply_soft_knee_width(
    requested_width: f64,
    max_allowed_width: f64,
    predicted_correlation: f64,
    min_correlation: f64,
    knee_width: f64,
) -> (f64, ClampAction) {
    if requested_width > max_allowed_width + EPSILON {
        let action = if max_allowed_width <= EPSILON {
            ClampAction::MonoCollapsed
        } else {
            ClampAction::HardClampedToFloor
        };
        return (max_allowed_width, action);
    }
    if knee_width > EPSILON
        && predicted_correlation < min_correlation + knee_width
        && max_allowed_width < requested_width * 2.0
    {
        let t = ((predicted_correlation - min_correlation) / knee_width).clamp(0.0, 1.0);
        let smooth = t * t * (3.0 - 2.0 * t);
        let reduced = max_allowed_width.min(requested_width) * (0.85 + 0.15 * smooth);
        let bounded = reduced.min(max_allowed_width).min(requested_width);
        if bounded + EPSILON < requested_width {
            return (bounded, ClampAction::SoftKneeReduced);
        }
    }
    (requested_width, ClampAction::Unchanged)
}

pub fn process_coupled_ms_width(
    samples: &[StereoSample],
    config: &MsWidthConfig,
) -> Result<CoupledProcessOutput, MsWidthSpecError> {
    config.validate()?;
    let pre_metrics = analyze_stereo(samples, config.normalization)?;
    if pre_metrics.total_energy <= SILENCE_ENERGY_FLOOR {
        return Ok(CoupledProcessOutput {
            samples: samples.to_vec(),
            report: CorrelationClampReport {
                requested_width: config.target_width,
                max_allowed_width: config.target_width,
                effective_low_side_gain: config.low_band_side_retain,
                effective_high_width: config.target_width,
                folded_low_energy: 0.0,
                compensation_gain: 1.0,
                clamp_action: ClampAction::SilenceBypass,
                pre_metrics,
                post_metrics: pre_metrics,
            },
        });
    }

    let mut ms_buffer = Vec::with_capacity(samples.len());
    let mut low_side_buffer = Vec::with_capacity(samples.len());
    let mut high_side_buffer = Vec::with_capacity(samples.len());
    let mut lp = OnePoleLowPass::new(config.low_band_mono_hz, config.sample_rate_hz);
    let mut raw_low_side_energy = 0.0;
    let mut high_side_energy = 0.0;
    let mut high_mid_side_cross = 0.0;

    for sample in samples {
        let ms = encode_ms(*sample, config.normalization);
        let side_low = lp.process(ms.side);
        let side_high = ms.side - side_low;
        raw_low_side_energy += side_low * side_low;
        high_side_energy += side_high * side_high;
        high_mid_side_cross += ms.mid * side_high;
        ms_buffer.push(ms);
        low_side_buffer.push(side_low);
        high_side_buffer.push(side_high);
    }

    let low_gain = config.low_band_side_retain;
    let folded_low_energy = raw_low_side_energy * (1.0 - low_gain * low_gain).max(0.0);

    let coupled_target_width = if config.coupling_strength > EPSILON
        && high_side_energy > SILENCE_ENERGY_FLOOR
        && folded_low_energy > SILENCE_ENERGY_FLOOR
    {
        let base_high_energy = high_side_energy * config.target_width * config.target_width;
        let boost_ratio = ((base_high_energy + folded_low_energy * config.coupling_strength)
            / base_high_energy)
            .sqrt();
        (config.target_width * boost_ratio).min(config.max_side_gain)
    } else {
        config.target_width.min(config.max_side_gain)
    };

    let mut combined_side_energy = 0.0;
    let mut combined_cross_ms = 0.0;
    for i in 0..ms_buffer.len() {
        let s_low = low_side_buffer[i] * low_gain;
        let s_high = high_side_buffer[i];
        let s_mix = s_low + s_high;
        combined_side_energy += s_mix * s_mix;
        combined_cross_ms += ms_buffer[i].mid * s_mix;
    }

    let max_allowed_width = solve_max_width_for_correlation(
        pre_metrics.mid_energy,
        combined_side_energy,
        combined_cross_ms,
        config.min_correlation,
        config.max_side_gain,
    );
    let max_high_allowed_width = solve_max_width_for_correlation(
        pre_metrics.mid_energy,
        high_side_energy,
        high_mid_side_cross,
        config.min_correlation,
        config.max_side_gain,
    );
    let effective_cap = max_allowed_width.min(max_high_allowed_width);
    let predicted_corr = correlation_for_width(
        pre_metrics.mid_energy,
        combined_side_energy,
        combined_cross_ms,
        coupled_target_width,
    );

    let (effective_high_width, mut clamp_action) = apply_soft_knee_width(
        coupled_target_width,
        effective_cap,
        predicted_corr,
        config.min_correlation,
        config.correlation_knee_width,
    );

    let effective_low_side_gain = low_gain.min(effective_high_width);
    let mut uncompensated = Vec::with_capacity(ms_buffer.len());
    let mut post_total_energy = 0.0;
    let mut post_mid_energy = 0.0;

    for i in 0..ms_buffer.len() {
        let mid = ms_buffer[i].mid;
        let side = low_side_buffer[i] * effective_low_side_gain
            + high_side_buffer[i] * effective_high_width;
        let stereo = decode_ms(MsSample { mid, side }, config.normalization);
        post_total_energy += stereo.left * stereo.left + stereo.right * stereo.right;
        post_mid_energy += mid * mid;
        uncompensated.push(stereo);
    }

    let mut verify_corr = analyze_stereo(&uncompensated, config.normalization)?.correlation;
    let mut final_high_width = effective_high_width;
    let mut final_low_gain = effective_low_side_gain;
    if verify_corr < config.min_correlation - EPSILON {
        let mut lo = 0.0;
        let mut hi = final_high_width;
        for _ in 0..BISECTION_STEPS {
            let candidate = 0.5 * (lo + hi);
            let candidate_low = low_gain.min(candidate);
            let mut trial_l2 = 0.0;
            let mut trial_r2 = 0.0;
            let mut trial_lr = 0.0;
            for i in 0..ms_buffer.len() {
                let s = low_side_buffer[i] * candidate_low + high_side_buffer[i] * candidate;
                let st = decode_ms(
                    MsSample {
                        mid: ms_buffer[i].mid,
                        side: s,
                    },
                    config.normalization,
                );
                trial_l2 += st.left * st.left;
                trial_r2 += st.right * st.right;
                trial_lr += st.left * st.right;
            }
            let d = (trial_l2 * trial_r2).sqrt();
            let c = if d > SILENCE_ENERGY_FLOOR {
                (trial_lr / d).clamp(-1.0, 1.0)
            } else {
                1.0
            };
            if c >= config.min_correlation {
                lo = candidate;
            } else {
                hi = candidate;
            }
        }
        final_high_width = lo;
        final_low_gain = low_gain.min(lo);
        clamp_action = if lo <= EPSILON {
            ClampAction::MonoCollapsed
        } else {
            ClampAction::HardClampedToFloor
        };
        uncompensated.clear();
        post_total_energy = 0.0;
        post_mid_energy = 0.0;
        for i in 0..ms_buffer.len() {
            let mid = ms_buffer[i].mid;
            let side = low_side_buffer[i] * final_low_gain + high_side_buffer[i] * final_high_width;
            let stereo = decode_ms(MsSample { mid, side }, config.normalization);
            post_total_energy += stereo.left * stereo.left + stereo.right * stereo.right;
            post_mid_energy += mid * mid;
            uncompensated.push(stereo);
        }
        verify_corr = analyze_stereo(&uncompensated, config.normalization)?.correlation;
    }

    let compensation_gain = match config.compensation_mode {
        EnergyCompensationMode::None => 1.0,
        EnergyCompensationMode::PreserveTotalRms => {
            if post_total_energy > SILENCE_ENERGY_FLOOR {
                (pre_metrics.total_energy / post_total_energy).sqrt()
            } else {
                1.0
            }
        }
        EnergyCompensationMode::PreserveMidLevel => {
            if post_mid_energy > SILENCE_ENERGY_FLOOR {
                (pre_metrics.mid_energy / post_mid_energy).sqrt()
            } else {
                1.0
            }
        }
    };

    let mut out_samples = Vec::with_capacity(uncompensated.len());
    for stereo in uncompensated {
        out_samples.push(StereoSample {
            left: stereo.left * compensation_gain,
            right: stereo.right * compensation_gain,
        });
    }
    let post_metrics = analyze_stereo(&out_samples, config.normalization)?;
    let _ = verify_corr;

    Ok(CoupledProcessOutput {
        samples: out_samples,
        report: CorrelationClampReport {
            requested_width: config.target_width,
            max_allowed_width: effective_cap,
            effective_low_side_gain: final_low_gain,
            effective_high_width: final_high_width,
            folded_low_energy,
            compensation_gain,
            clamp_action,
            pre_metrics,
            post_metrics,
        },
    })
}

#[cfg(test)]
mod tests;
