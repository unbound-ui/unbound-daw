use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::f64::consts::FRAC_PI_2;
use std::fmt;

const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 768_000;
const MIN_TRIM_DB: f64 = -96.0;
const MAX_TRIM_DB: f64 = 24.0;
const DEFAULT_MAX_COMPENSATION_SAMPLES: u32 = 131_072;
const DECLICK_RAMP_MAX_SAMPLES: usize = 128;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ChannelId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct InsertSlotId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SampleRateHz(pub u32);

impl SampleRateHz {
    pub fn validate(self) -> Result<u32, ParallelInsertError> {
        if self.0 < MIN_SAMPLE_RATE_HZ || self.0 > MAX_SAMPLE_RATE_HZ {
            return Err(ParallelInsertError::InvalidSampleRate {
                sample_rate_hz: self.0,
            });
        }
        Ok(self.0)
    }

    pub fn samples_to_ms(self, samples: u64) -> f64 {
        if self.0 == 0 {
            return 0.0;
        }
        (samples as f64) * 1000.0 / (self.0 as f64)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MixLaw {
    Linear,
    EqualPower,
    ConstantGainDb,
    DryThroughWetAdd,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PhasePolarity {
    Normal,
    Inverted,
}

impl PhasePolarity {
    pub fn sign(self) -> f64 {
        match self {
            Self::Normal => 1.0,
            Self::Inverted => -1.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AlignmentMode {
    ZeroPhaseSampleAccurate,
    BypassAligned,
    UncompensatedLegacy,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LatencyChangePolicy {
    CrossfadeBlock,
    MuteRamp,
    Immediate,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParallelInsertConfig {
    pub wet_mix: f64,
    pub mix_law: MixLaw,
    pub wet_polarity: PhasePolarity,
    pub wet_trim_db: f64,
    pub alignment_mode: AlignmentMode,
    pub reported_wet_latency_samples: u32,
    pub manual_wet_offset_samples: i64,
    pub bypassed: bool,
    pub is_realtime: bool,
    pub latency_change_policy: LatencyChangePolicy,
    pub max_compensation_samples: u32,
}

impl Default for ParallelInsertConfig {
    fn default() -> Self {
        Self {
            wet_mix: 1.0,
            mix_law: MixLaw::Linear,
            wet_polarity: PhasePolarity::Normal,
            wet_trim_db: 0.0,
            alignment_mode: AlignmentMode::ZeroPhaseSampleAccurate,
            reported_wet_latency_samples: 0,
            manual_wet_offset_samples: 0,
            bypassed: false,
            is_realtime: true,
            latency_change_policy: LatencyChangePolicy::CrossfadeBlock,
            max_compensation_samples: DEFAULT_MAX_COMPENSATION_SAMPLES,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MixGainPair {
    pub dry_gain: f64,
    pub wet_gain: f64,
    pub coherent_sum_gain: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CombFilterRisk {
    pub misalignment_samples: u64,
    pub first_null_hz: Option<f64>,
    pub phase_error_deg_at_1khz: f64,
    pub is_severe: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SlotAlignmentPlan {
    pub dry_delay_samples: u32,
    pub wet_delay_samples: u32,
    pub external_reported_latency_samples: u32,
    pub dry_delay_ms: f64,
    pub external_reported_latency_ms: f64,
    pub zero_phase_aligned: bool,
    pub bypass_latency_preserved: bool,
    pub gains: MixGainPair,
    pub comb_risk: CombFilterRisk,
    pub warnings: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChannelInsertChainPlan {
    pub channel_id: ChannelId,
    pub sample_rate: SampleRateHz,
    pub slot_plans: BTreeMap<InsertSlotId, SlotAlignmentPlan>,
    pub total_external_latency_samples: u64,
    pub total_external_latency_ms: f64,
    pub max_slot_latency_samples: u32,
    pub all_slots_zero_phase: bool,
    pub warning_codes: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpecAuditSnapshot {
    pub channel_count: usize,
    pub total_slot_count: usize,
    pub max_channel_latency_samples: u64,
    pub min_channel_latency_samples: u64,
    pub inter_channel_skew_samples: u64,
    pub compliant_channels: BTreeSet<ChannelId>,
    pub non_compliant_channels: BTreeSet<ChannelId>,
    pub global_warning_codes: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ImpulseAlignmentReport {
    pub wet_latency_samples: u32,
    pub expected_peak_index: usize,
    pub measured_peak_index: usize,
    pub peak_error_samples: i64,
    pub expected_peak_amplitude: f64,
    pub measured_peak_amplitude: f64,
    pub amplitude_error: f64,
    pub secondary_peak_magnitude: f64,
    pub is_zero_phase_exact: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ParallelInsertError {
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidWetMix {
        wet_mix: f64,
    },
    InvalidWetTrimDb {
        wet_trim_db: f64,
    },
    InvalidMaxCompensation {
        max_compensation_samples: u32,
    },
    CompensationLimitExceeded {
        required_samples: u64,
        max_compensation_samples: u32,
    },
    ManualOffsetOutOfRange {
        offset_samples: i64,
        max_compensation_samples: u32,
    },
    RealtimeImmediateSwitchForbidden,
    InvalidChannelCount {
        channel_count: usize,
    },
    InvalidBlockSize {
        max_block_size: usize,
    },
    ChannelMismatch {
        expected: usize,
        actual: usize,
        label: &'static str,
    },
    BlockLengthMismatch {
        expected: usize,
        actual: usize,
        label: &'static str,
    },
    BlockExceedsCapacity {
        block_len: usize,
        max_block_size: usize,
    },
    ChainLatencyBudgetExceeded {
        channel_id: ChannelId,
        total_latency_samples: u64,
        budget_samples: u64,
    },
    DelayLineCapacityExceeded {
        requested_delay: u32,
        capacity: u32,
    },
    NonFiniteSampleDetected {
        channel_index: usize,
        sample_index: usize,
        label: &'static str,
    },
}

impl fmt::Display for ParallelInsertError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(
                    f,
                    "采样率无效：{} Hz（允许范围为 {} Hz 至 {} Hz）",
                    sample_rate_hz, MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ
                )
            }
            Self::InvalidWetMix { wet_mix } => {
                write!(
                    f,
                    "干湿混合比无效：{}（必须为 0.0 到 1.0 之间的有限数值）",
                    wet_mix
                )
            }
            Self::InvalidWetTrimDb { wet_trim_db } => {
                write!(
                    f,
                    "湿声微调增益无效：{} dB（必须为 {} dB 到 {} dB 之间的有限数值）",
                    wet_trim_db, MIN_TRIM_DB, MAX_TRIM_DB
                )
            }
            Self::InvalidMaxCompensation {
                max_compensation_samples,
            } => {
                write!(
                    f,
                    "最大内部补偿上限无效：{} 采样点（不能大于 {}）",
                    max_compensation_samples, DEFAULT_MAX_COMPENSATION_SAMPLES
                )
            }
            Self::CompensationLimitExceeded {
                required_samples,
                max_compensation_samples,
            } => {
                write!(
                    f,
                    "所需内部补偿延迟超出上限：需要 {} 采样点，上限为 {} 采样点",
                    required_samples, max_compensation_samples
                )
            }
            Self::ManualOffsetOutOfRange {
                offset_samples,
                max_compensation_samples,
            } => {
                write!(
                    f,
                    "湿声手动微调偏移越界：{} 采样点（允许范围为 -{} 到 +{}）",
                    offset_samples, max_compensation_samples, max_compensation_samples
                )
            }
            Self::RealtimeImmediateSwitchForbidden => {
                write!(
                    f,
                    "实时音频线程禁止使用立即切换潜伏期策略，请改用块级交叉淡变或静音斜坡"
                )
            }
            Self::InvalidChannelCount { channel_count } => {
                write!(f, "声道数无效：{}（至少需要 1 个声道）", channel_count)
            }
            Self::InvalidBlockSize { max_block_size } => {
                write!(
                    f,
                    "最大音频块长度无效：{}（至少需要 1 个采样点）",
                    max_block_size
                )
            }
            Self::ChannelMismatch {
                expected,
                actual,
                label,
            } => {
                write!(
                    f,
                    "{} 声道数不匹配：期望 {} 个声道，实际 {} 个声道",
                    label, expected, actual
                )
            }
            Self::BlockLengthMismatch {
                expected,
                actual,
                label,
            } => {
                write!(
                    f,
                    "{} 音频块长度不匹配：期望 {} 个采样点，实际 {} 个采样点",
                    label, expected, actual
                )
            }
            Self::BlockExceedsCapacity {
                block_len,
                max_block_size,
            } => {
                write!(
                    f,
                    "音频块长度超出处理器容量：当前 {} 个采样点，最大容量 {} 个采样点",
                    block_len, max_block_size
                )
            }
            Self::ChainLatencyBudgetExceeded {
                channel_id,
                total_latency_samples,
                budget_samples,
            } => {
                write!(
                    f,
                    "通道 {} 插件链总潜伏期超出预算：{} 采样点 > 预算 {} 采样点",
                    channel_id.0, total_latency_samples, budget_samples
                )
            }
            Self::DelayLineCapacityExceeded {
                requested_delay,
                capacity,
            } => {
                write!(
                    f,
                    "干声延迟线容量不足：请求 {} 采样点，最大容量 {} 采样点",
                    requested_delay, capacity
                )
            }
            Self::NonFiniteSampleDetected {
                channel_index,
                sample_index,
                label,
            } => {
                write!(
                    f,
                    "{} 检测到非有限采样值：声道 {} 索引 {}",
                    label, channel_index, sample_index
                )
            }
        }
    }
}

impl Error for ParallelInsertError {}

fn db_to_linear(db: f64) -> f64 {
    10.0_f64.powf(db / 20.0)
}

pub fn validate_config(
    config: &ParallelInsertConfig,
    sample_rate: SampleRateHz,
) -> Result<(), ParallelInsertError> {
    sample_rate.validate()?;
    if !config.wet_mix.is_finite() || !(0.0..=1.0).contains(&config.wet_mix) {
        return Err(ParallelInsertError::InvalidWetMix {
            wet_mix: config.wet_mix,
        });
    }
    if !config.wet_trim_db.is_finite() || !(MIN_TRIM_DB..=MAX_TRIM_DB).contains(&config.wet_trim_db)
    {
        return Err(ParallelInsertError::InvalidWetTrimDb {
            wet_trim_db: config.wet_trim_db,
        });
    }
    if config.max_compensation_samples > DEFAULT_MAX_COMPENSATION_SAMPLES {
        return Err(ParallelInsertError::InvalidMaxCompensation {
            max_compensation_samples: config.max_compensation_samples,
        });
    }
    let max_offset = config.max_compensation_samples as i64;
    if config.manual_wet_offset_samples < -max_offset
        || config.manual_wet_offset_samples > max_offset
    {
        return Err(ParallelInsertError::ManualOffsetOutOfRange {
            offset_samples: config.manual_wet_offset_samples,
            max_compensation_samples: config.max_compensation_samples,
        });
    }
    if config.is_realtime && config.latency_change_policy == LatencyChangePolicy::Immediate {
        return Err(ParallelInsertError::RealtimeImmediateSwitchForbidden);
    }
    Ok(())
}

pub fn compute_mix_gains(
    wet_mix: f64,
    mix_law: MixLaw,
    wet_trim_db: f64,
    wet_polarity: PhasePolarity,
    bypassed: bool,
) -> Result<MixGainPair, ParallelInsertError> {
    if !wet_mix.is_finite() || !(0.0..=1.0).contains(&wet_mix) {
        return Err(ParallelInsertError::InvalidWetMix { wet_mix });
    }
    if !wet_trim_db.is_finite() || !(MIN_TRIM_DB..=MAX_TRIM_DB).contains(&wet_trim_db) {
        return Err(ParallelInsertError::InvalidWetTrimDb { wet_trim_db });
    }
    if bypassed {
        return Ok(MixGainPair {
            dry_gain: 1.0,
            wet_gain: 0.0,
            coherent_sum_gain: 1.0,
        });
    }
    let trim_linear = db_to_linear(wet_trim_db) * wet_polarity.sign();
    let (raw_dry, raw_wet) = match mix_law {
        MixLaw::Linear => (1.0 - wet_mix, wet_mix),
        MixLaw::EqualPower => {
            let angle = wet_mix * FRAC_PI_2;
            (angle.cos(), angle.sin())
        }
        MixLaw::ConstantGainDb => {
            let angle = wet_mix * FRAC_PI_2;
            let norm = (angle.cos() + angle.sin()).max(1.0);
            (angle.cos() / norm, angle.sin() / norm)
        }
        MixLaw::DryThroughWetAdd => (1.0, wet_mix),
    };
    let wet_gain = raw_wet * trim_linear;
    Ok(MixGainPair {
        dry_gain: raw_dry,
        wet_gain,
        coherent_sum_gain: raw_dry + wet_gain,
    })
}

fn evaluate_comb_risk(
    sample_rate_hz: u32,
    misalignment_samples: u64,
    gains: &MixGainPair,
) -> CombFilterRisk {
    if misalignment_samples == 0 || gains.dry_gain.abs() < 1e-12 || gains.wet_gain.abs() < 1e-12 {
        return CombFilterRisk {
            misalignment_samples,
            first_null_hz: None,
            phase_error_deg_at_1khz: 0.0,
            is_severe: false,
        };
    }
    let fs = sample_rate_hz as f64;
    let delta = misalignment_samples as f64;
    let first_null_hz = fs / (2.0 * delta);
    let raw_phase = (360.0 * 1000.0 * delta / fs) % 360.0;
    let phase_error_deg_at_1khz = if raw_phase > 180.0 {
        360.0 - raw_phase
    } else {
        raw_phase
    };
    let audible_null = first_null_hz <= 16_000.0;
    let significant_wet = gains.wet_gain.abs() >= 0.1;
    CombFilterRisk {
        misalignment_samples,
        first_null_hz: Some(first_null_hz),
        phase_error_deg_at_1khz,
        is_severe: audible_null && significant_wet,
    }
}

pub fn plan_slot_alignment(
    config: &ParallelInsertConfig,
    sample_rate: SampleRateHz,
) -> Result<SlotAlignmentPlan, ParallelInsertError> {
    validate_config(config, sample_rate)?;
    let fs = sample_rate.0;
    let gains = compute_mix_gains(
        config.wet_mix,
        config.mix_law,
        config.wet_trim_db,
        config.wet_polarity,
        config.bypassed,
    )?;

    let mut warnings = BTreeSet::new();
    let base_wet = config.reported_wet_latency_samples as i64;
    let net_wet_latency = base_wet + config.manual_wet_offset_samples;

    let (dry_delay_i64, wet_delay_i64, external_i64) = match config.alignment_mode {
        AlignmentMode::ZeroPhaseSampleAccurate => {
            if net_wet_latency >= 0 {
                (net_wet_latency, 0, net_wet_latency)
            } else {
                warnings.insert("W_NEGATIVE_NET_WET_OFFSET_ABSORBED".to_string());
                (0, -net_wet_latency, 0)
            }
        }
        AlignmentMode::BypassAligned => {
            let target = base_wet.max(0);
            if config.bypassed {
                (target, 0, target)
            } else if net_wet_latency >= 0 {
                (net_wet_latency, 0, net_wet_latency)
            } else {
                warnings.insert("W_NEGATIVE_NET_WET_OFFSET_ABSORBED".to_string());
                (0, -net_wet_latency, 0)
            }
        }
        AlignmentMode::UncompensatedLegacy => {
            warnings.insert("W_UNCOMPENSATED_PARALLEL_PATH".to_string());
            (0, 0, base_wet.max(0))
        }
    };

    let dry_required = dry_delay_i64 as u64;
    let wet_required = wet_delay_i64 as u64;
    let max_comp = config.max_compensation_samples as u64;
    if dry_required > max_comp {
        return Err(ParallelInsertError::CompensationLimitExceeded {
            required_samples: dry_required,
            max_compensation_samples: config.max_compensation_samples,
        });
    }
    if wet_required > max_comp {
        return Err(ParallelInsertError::CompensationLimitExceeded {
            required_samples: wet_required,
            max_compensation_samples: config.max_compensation_samples,
        });
    }

    let dry_delay_samples = dry_required as u32;
    let wet_delay_samples = wet_required as u32;
    let external_reported_latency_samples = external_i64.max(0) as u32;

    let actual_wet_arrival = base_wet + config.manual_wet_offset_samples + wet_delay_i64;
    let misalignment_samples = actual_wet_arrival.abs_diff(dry_delay_i64);
    let zero_phase_aligned = misalignment_samples == 0;
    let bypass_latency_preserved = matches!(
        config.alignment_mode,
        AlignmentMode::ZeroPhaseSampleAccurate | AlignmentMode::BypassAligned
    );

    if config.wet_polarity == PhasePolarity::Inverted
        && !config.bypassed
        && (gains.dry_gain + gains.wet_gain).abs() < 1e-6
    {
        warnings.insert("W_POLARITY_FULL_CANCELLATION".to_string());
    }

    let comb_risk = evaluate_comb_risk(fs, misalignment_samples, &gains);
    if comb_risk.is_severe {
        warnings.insert("W_SEVERE_COMB_FILTER_RISK".to_string());
    }

    Ok(SlotAlignmentPlan {
        dry_delay_samples,
        wet_delay_samples,
        external_reported_latency_samples,
        dry_delay_ms: sample_rate.samples_to_ms(dry_delay_samples as u64),
        external_reported_latency_ms: sample_rate
            .samples_to_ms(external_reported_latency_samples as u64),
        zero_phase_aligned,
        bypass_latency_preserved,
        gains,
        comb_risk,
        warnings,
    })
}

pub fn plan_channel_parallel_chain(
    channel_id: ChannelId,
    sample_rate: SampleRateHz,
    slots: &BTreeMap<InsertSlotId, ParallelInsertConfig>,
    latency_budget_samples: u64,
) -> Result<ChannelInsertChainPlan, ParallelInsertError> {
    sample_rate.validate()?;
    let mut slot_plans = BTreeMap::new();
    let mut total_external_latency_samples: u64 = 0;
    let mut max_slot_latency_samples: u32 = 0;
    let mut all_slots_zero_phase = true;
    let mut warning_codes = BTreeSet::new();

    for (slot_id, cfg) in slots {
        let plan = plan_slot_alignment(cfg, sample_rate)?;
        total_external_latency_samples = total_external_latency_samples
            .saturating_add(plan.external_reported_latency_samples as u64);
        if total_external_latency_samples > latency_budget_samples {
            return Err(ParallelInsertError::ChainLatencyBudgetExceeded {
                channel_id,
                total_latency_samples: total_external_latency_samples,
                budget_samples: latency_budget_samples,
            });
        }
        if plan.external_reported_latency_samples > max_slot_latency_samples {
            max_slot_latency_samples = plan.external_reported_latency_samples;
        }
        if !plan.zero_phase_aligned {
            all_slots_zero_phase = false;
        }
        for code in &plan.warnings {
            warning_codes.insert(code.clone());
        }
        slot_plans.insert(*slot_id, plan);
    }

    Ok(ChannelInsertChainPlan {
        channel_id,
        sample_rate,
        slot_plans,
        total_external_latency_samples,
        total_external_latency_ms: sample_rate.samples_to_ms(total_external_latency_samples),
        max_slot_latency_samples,
        all_slots_zero_phase,
        warning_codes,
    })
}

pub fn build_spec_audit_snapshot(channels: &[ChannelInsertChainPlan]) -> SpecAuditSnapshot {
    let mut compliant_channels = BTreeSet::new();
    let mut non_compliant_channels = BTreeSet::new();
    let mut global_warning_codes = BTreeSet::new();
    let mut total_slot_count = 0usize;
    let mut max_latency = 0u64;
    let mut min_latency = u64::MAX;

    for ch in channels {
        total_slot_count = total_slot_count.saturating_add(ch.slot_plans.len());
        if ch.total_external_latency_samples > max_latency {
            max_latency = ch.total_external_latency_samples;
        }
        if ch.total_external_latency_samples < min_latency {
            min_latency = ch.total_external_latency_samples;
        }
        if ch.all_slots_zero_phase {
            compliant_channels.insert(ch.channel_id);
        } else {
            non_compliant_channels.insert(ch.channel_id);
        }
        for code in &ch.warning_codes {
            global_warning_codes.insert(code.clone());
        }
    }

    if channels.is_empty() {
        min_latency = 0;
    }
    let inter_channel_skew_samples = max_latency.saturating_sub(min_latency);
    if inter_channel_skew_samples > 0 {
        global_warning_codes.insert("W_INTER_CHANNEL_LATENCY_SKEW".to_string());
    }

    SpecAuditSnapshot {
        channel_count: channels.len(),
        total_slot_count,
        max_channel_latency_samples: max_latency,
        min_channel_latency_samples: min_latency,
        inter_channel_skew_samples,
        compliant_channels,
        non_compliant_channels,
        global_warning_codes,
    }
}

#[derive(Debug, Clone)]
pub struct DryDelayLine {
    channel_count: usize,
    capacity: usize,
    buffers: Vec<Vec<f64>>,
    write_pos: usize,
    active_delay: usize,
    previous_delay: usize,
    ramp_remaining: usize,
    ramp_total: usize,
    mute_ramp_active: bool,
}

impl DryDelayLine {
    pub fn new(channel_count: usize, max_delay_samples: u32) -> Result<Self, ParallelInsertError> {
        if channel_count == 0 {
            return Err(ParallelInsertError::InvalidChannelCount { channel_count });
        }
        if max_delay_samples > DEFAULT_MAX_COMPENSATION_SAMPLES {
            return Err(ParallelInsertError::InvalidMaxCompensation {
                max_compensation_samples: max_delay_samples,
            });
        }
        let capacity = (max_delay_samples as usize).saturating_add(1);
        let buffers = (0..channel_count)
            .map(|_| vec![0.0_f64; capacity])
            .collect();
        Ok(Self {
            channel_count,
            capacity,
            buffers,
            write_pos: 0,
            active_delay: 0,
            previous_delay: 0,
            ramp_remaining: 0,
            ramp_total: 0,
            mute_ramp_active: false,
        })
    }

    pub fn max_delay_samples(&self) -> u32 {
        self.capacity.saturating_sub(1) as u32
    }

    pub fn active_delay_samples(&self) -> u32 {
        self.active_delay as u32
    }

    pub fn reset(&mut self) {
        for ch in &mut self.buffers {
            ch.fill(0.0);
        }
        self.write_pos = 0;
        self.ramp_remaining = 0;
        self.ramp_total = 0;
        self.previous_delay = self.active_delay;
        self.mute_ramp_active = false;
    }

    pub fn set_delay(
        &mut self,
        new_delay_samples: u32,
        policy: LatencyChangePolicy,
    ) -> Result<(), ParallelInsertError> {
        let max_delay = self.max_delay_samples();
        if new_delay_samples > max_delay {
            return Err(ParallelInsertError::DelayLineCapacityExceeded {
                requested_delay: new_delay_samples,
                capacity: max_delay,
            });
        }
        let next = new_delay_samples as usize;
        if next == self.active_delay {
            return Ok(());
        }
        self.previous_delay = self.active_delay;
        self.active_delay = next;
        match policy {
            LatencyChangePolicy::Immediate => {
                self.ramp_remaining = 0;
                self.ramp_total = 0;
                self.mute_ramp_active = false;
            }
            LatencyChangePolicy::CrossfadeBlock => {
                self.ramp_total = DECLICK_RAMP_MAX_SAMPLES;
                self.ramp_remaining = DECLICK_RAMP_MAX_SAMPLES;
                self.mute_ramp_active = false;
            }
            LatencyChangePolicy::MuteRamp => {
                self.ramp_total = DECLICK_RAMP_MAX_SAMPLES;
                self.ramp_remaining = DECLICK_RAMP_MAX_SAMPLES;
                self.mute_ramp_active = true;
            }
        }
        Ok(())
    }

    pub fn process_sample(&mut self, channel_index: usize, input: f64) -> f64 {
        let buf = match self.buffers.get_mut(channel_index) {
            Some(b) => b,
            None => return 0.0,
        };
        let wp = self.write_pos;
        buf[wp] = input;
        let read_new_idx = (wp + self.capacity - self.active_delay) % self.capacity;
        let new_sample = buf[read_new_idx];

        if self.ramp_remaining == 0 || self.ramp_total == 0 {
            return new_sample;
        }
        let progress = 1.0 - (self.ramp_remaining as f64 / self.ramp_total as f64);
        if self.mute_ramp_active {
            new_sample * progress
        } else {
            let read_old_idx = (wp + self.capacity - self.previous_delay) % self.capacity;
            let old_sample = buf[read_old_idx];
            old_sample * (1.0 - progress) + new_sample * progress
        }
    }

    pub fn advance_frame(&mut self) {
        self.write_pos = (self.write_pos + 1) % self.capacity;
        if self.ramp_remaining > 0 {
            self.ramp_remaining -= 1;
            if self.ramp_remaining == 0 {
                self.previous_delay = self.active_delay;
                self.mute_ramp_active = false;
            }
        }
    }

    pub fn channel_count(&self) -> usize {
        self.channel_count
    }
}

#[derive(Debug, Clone)]
pub struct ParallelInsertProcessor {
    sample_rate: SampleRateHz,
    channel_count: usize,
    max_block_size: usize,
    config: ParallelInsertConfig,
    plan: SlotAlignmentPlan,
    dry_delay_line: DryDelayLine,
    wet_delay_line: DryDelayLine,
}

impl ParallelInsertProcessor {
    pub fn new(
        sample_rate: SampleRateHz,
        channel_count: usize,
        max_block_size: usize,
        config: ParallelInsertConfig,
    ) -> Result<Self, ParallelInsertError> {
        if channel_count == 0 {
            return Err(ParallelInsertError::InvalidChannelCount { channel_count });
        }
        if max_block_size == 0 {
            return Err(ParallelInsertError::InvalidBlockSize { max_block_size });
        }
        let plan = plan_slot_alignment(&config, sample_rate)?;
        let mut dry_delay_line = DryDelayLine::new(channel_count, config.max_compensation_samples)?;
        let mut wet_delay_line = DryDelayLine::new(channel_count, config.max_compensation_samples)?;
        dry_delay_line.set_delay(plan.dry_delay_samples, LatencyChangePolicy::Immediate)?;
        wet_delay_line.set_delay(plan.wet_delay_samples, LatencyChangePolicy::Immediate)?;
        Ok(Self {
            sample_rate,
            channel_count,
            max_block_size,
            config,
            plan,
            dry_delay_line,
            wet_delay_line,
        })
    }

    pub fn current_plan(&self) -> &SlotAlignmentPlan {
        &self.plan
    }

    pub fn sample_rate(&self) -> SampleRateHz {
        self.sample_rate
    }

    pub fn reset(&mut self) {
        self.dry_delay_line.reset();
        self.wet_delay_line.reset();
    }

    pub fn reconfigure_latency(
        &mut self,
        new_wet_latency_samples: u32,
        manual_wet_offset_samples: i64,
        is_realtime: bool,
        policy: LatencyChangePolicy,
    ) -> Result<&SlotAlignmentPlan, ParallelInsertError> {
        let mut candidate = self.config.clone();
        candidate.reported_wet_latency_samples = new_wet_latency_samples;
        candidate.manual_wet_offset_samples = manual_wet_offset_samples;
        candidate.is_realtime = is_realtime;
        candidate.latency_change_policy = policy;
        let next_plan = plan_slot_alignment(&candidate, self.sample_rate)?;
        self.dry_delay_line
            .set_delay(next_plan.dry_delay_samples, policy)?;
        self.wet_delay_line
            .set_delay(next_plan.wet_delay_samples, policy)?;
        self.config = candidate;
        self.plan = next_plan;
        Ok(&self.plan)
    }

    pub fn process_block(
        &mut self,
        dry_input: &[&[f64]],
        wet_processed: &[&[f64]],
        output: &mut [&mut [f64]],
    ) -> Result<(), ParallelInsertError> {
        if dry_input.len() != self.channel_count {
            return Err(ParallelInsertError::ChannelMismatch {
                expected: self.channel_count,
                actual: dry_input.len(),
                label: "干声输入",
            });
        }
        if wet_processed.len() != self.channel_count {
            return Err(ParallelInsertError::ChannelMismatch {
                expected: self.channel_count,
                actual: wet_processed.len(),
                label: "湿声输入",
            });
        }
        if output.len() != self.channel_count {
            return Err(ParallelInsertError::ChannelMismatch {
                expected: self.channel_count,
                actual: output.len(),
                label: "混合输出",
            });
        }

        let block_len = dry_input[0].len();
        if block_len > self.max_block_size {
            return Err(ParallelInsertError::BlockExceedsCapacity {
                block_len,
                max_block_size: self.max_block_size,
            });
        }
        for ch in 0..self.channel_count {
            if dry_input[ch].len() != block_len {
                return Err(ParallelInsertError::BlockLengthMismatch {
                    expected: block_len,
                    actual: dry_input[ch].len(),
                    label: "干声输入",
                });
            }
            if wet_processed[ch].len() != block_len {
                return Err(ParallelInsertError::BlockLengthMismatch {
                    expected: block_len,
                    actual: wet_processed[ch].len(),
                    label: "湿声输入",
                });
            }
            if output[ch].len() != block_len {
                return Err(ParallelInsertError::BlockLengthMismatch {
                    expected: block_len,
                    actual: output[ch].len(),
                    label: "混合输出",
                });
            }
        }

        let dry_gain = self.plan.gains.dry_gain;
        let wet_gain = self.plan.gains.wet_gain;

        for idx in 0..block_len {
            for ch in 0..self.channel_count {
                let d_in = dry_input[ch][idx];
                if !d_in.is_finite() {
                    return Err(ParallelInsertError::NonFiniteSampleDetected {
                        channel_index: ch,
                        sample_index: idx,
                        label: "干声输入",
                    });
                }
                let w_in = wet_processed[ch][idx];
                if !w_in.is_finite() {
                    return Err(ParallelInsertError::NonFiniteSampleDetected {
                        channel_index: ch,
                        sample_index: idx,
                        label: "湿声输入",
                    });
                }
                let aligned_dry = self.dry_delay_line.process_sample(ch, d_in);
                let aligned_wet = self.wet_delay_line.process_sample(ch, w_in);
                output[ch][idx] = aligned_dry * dry_gain + aligned_wet * wet_gain;
            }
            self.dry_delay_line.advance_frame();
            self.wet_delay_line.advance_frame();
        }
        Ok(())
    }
}

pub fn verify_zero_phase_impulse(
    sample_rate: SampleRateHz,
    wet_latency_samples: u32,
    wet_mix: f64,
    mix_law: MixLaw,
) -> Result<ImpulseAlignmentReport, ParallelInsertError> {
    let config = ParallelInsertConfig {
        wet_mix,
        mix_law,
        wet_polarity: PhasePolarity::Normal,
        wet_trim_db: 0.0,
        alignment_mode: AlignmentMode::ZeroPhaseSampleAccurate,
        reported_wet_latency_samples: wet_latency_samples,
        manual_wet_offset_samples: 0,
        bypassed: false,
        is_realtime: true,
        latency_change_policy: LatencyChangePolicy::CrossfadeBlock,
        max_compensation_samples: wet_latency_samples.max(DEFAULT_MAX_COMPENSATION_SAMPLES),
    };
    let total_len = (wet_latency_samples as usize).saturating_add(64);
    let mut processor = ParallelInsertProcessor::new(sample_rate, 1, total_len, config)?;
    let expected_peak_amplitude = processor.current_plan().gains.coherent_sum_gain;

    let mut dry_sig = vec![0.0_f64; total_len];
    let mut wet_sig = vec![0.0_f64; total_len];
    let mut out_sig = vec![0.0_f64; total_len];
    dry_sig[0] = 1.0;
    wet_sig[wet_latency_samples as usize] = 1.0;

    let dry_refs: [&[f64]; 1] = [&dry_sig];
    let wet_refs: [&[f64]; 1] = [&wet_sig];
    let mut out_refs: [&mut [f64]; 1] = [&mut out_sig];
    processor.process_block(&dry_refs, &wet_refs, &mut out_refs)?;

    let mut measured_peak_index = 0usize;
    let mut measured_peak_amplitude = 0.0_f64;
    for (i, v) in out_sig.iter().enumerate() {
        if v.abs() > measured_peak_amplitude.abs() {
            measured_peak_amplitude = *v;
            measured_peak_index = i;
        }
    }

    let mut secondary_peak_magnitude = 0.0_f64;
    for (i, v) in out_sig.iter().enumerate() {
        if i != measured_peak_index && v.abs() > secondary_peak_magnitude {
            secondary_peak_magnitude = v.abs();
        }
    }

    let expected_peak_index = wet_latency_samples as usize;
    let peak_error_samples = measured_peak_index as i64 - expected_peak_index as i64;
    let amplitude_error = (measured_peak_amplitude - expected_peak_amplitude).abs();
    let is_zero_phase_exact =
        peak_error_samples == 0 && amplitude_error < 1e-12 && secondary_peak_magnitude < 1e-12;

    Ok(ImpulseAlignmentReport {
        wet_latency_samples,
        expected_peak_index,
        measured_peak_index,
        peak_error_samples,
        expected_peak_amplitude,
        measured_peak_amplitude,
        amplitude_error,
        secondary_peak_magnitude,
        is_zero_phase_exact,
    })
}

#[cfg(test)]
mod tests;
