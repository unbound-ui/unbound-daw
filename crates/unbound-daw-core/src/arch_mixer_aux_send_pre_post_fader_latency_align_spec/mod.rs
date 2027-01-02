use core::f64::consts::PI;
use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const SILENCE_FLOOR_DB: f64 = -120.0;
const MIN_GAIN_DB: f64 = -144.0;
const MAX_GAIN_DB: f64 = 24.0;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 768_000;
const MIN_RAMP_MS: f64 = 0.5;
const MAX_RAMP_MS: f64 = 200.0;
const COMB_FILTER_LOW_MAX_MS: f64 = 30.0;
const COMB_FILTER_MODERATE_MAX_MS: f64 = 15.0;
const COMB_FILTER_SEVERE_MAX_MS: f64 = 5.0;
const COMB_FILTER_MIN_AUDIBLE_GAIN: f64 = 0.01;
const MIN_NORMALIZED_PAN: f64 = -1.0;
const MAX_NORMALIZED_PAN: f64 = 1.0;

#[derive(Debug, Clone, PartialEq)]
pub enum AuxSendSpecError {
    InvalidGainDb {
        field: &'static str,
        value: f64,
    },
    InvalidLinearGain {
        value: f64,
    },
    InvalidPan {
        field: &'static str,
        value: f64,
    },
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidRampDurationMs {
        duration_ms: f64,
    },
    BufferLengthMismatch {
        old_len: usize,
        new_len: usize,
        out_len: usize,
    },
    DuplicateReturnBusId {
        bus_id: String,
    },
    DuplicateSendEdgeId {
        send_id: String,
    },
    EmptyIdentifier {
        field: &'static str,
    },
    FeedbackLoopDetected {
        cycle: Vec<MixerNodeId>,
    },
}

impl fmt::Display for AuxSendSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidGainDb { field, value } => write!(
                f,
                "增益参数「{}」数值无效（{} dB），有效范围为 {} 至 {} dB 且必须为有限数值",
                field, value, MIN_GAIN_DB, MAX_GAIN_DB
            ),
            Self::InvalidLinearGain { value } => {
                write!(f, "线性增益数值无效（{}），必须为非负有限数值", value)
            }
            Self::InvalidPan { field, value } => write!(
                f,
                "声像参数「{}」数值无效（{}），有效范围为 -1.0 至 1.0 且必须为有限数值",
                field, value
            ),
            Self::InvalidSampleRate { sample_rate_hz } => write!(
                f,
                "采样率无效（{} Hz），有效范围为 {} 至 {} Hz",
                sample_rate_hz, MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ
            ),
            Self::InvalidRampDurationMs { duration_ms } => write!(
                f,
                "无爆音切换斜坡时长无效（{} ms），有效范围为 {} 至 {} ms",
                duration_ms, MIN_RAMP_MS, MAX_RAMP_MS
            ),
            Self::BufferLengthMismatch {
                old_len,
                new_len,
                out_len,
            } => write!(
                f,
                "跨采样交叉淡变缓冲区长度不一致：旧路径={}，新路径={}，输出={}",
                old_len, new_len, out_len
            ),
            Self::DuplicateReturnBusId { bus_id } => {
                write!(f, "并行返回总线标识重复：「{}」", bus_id)
            }
            Self::DuplicateSendEdgeId { send_id } => {
                write!(f, "辅助发送路由边标识重复：「{}」", send_id)
            }
            Self::EmptyIdentifier { field } => {
                write!(f, "标识字段「{}」不能为空或全空白字符", field)
            }
            Self::FeedbackLoopDetected { cycle } => {
                let mut labels = Vec::with_capacity(cycle.len());
                for node in cycle {
                    labels.push(node.display_label());
                }
                write!(
                    f,
                    "检测到调音台辅助发送循环反馈环路：{}",
                    labels.join(" -> ")
                )
            }
        }
    }
}

impl std::error::Error for AuxSendSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AuxSendTapPoint {
    PreInsert,
    PreFader,
    PostFader,
}

impl AuxSendTapPoint {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::PreInsert => "插入前抽头",
            Self::PreFader => "推前抽头",
            Self::PostFader => "推后抽头",
        }
    }

    pub fn includes_insert_chain(self) -> bool {
        match self {
            Self::PreInsert => false,
            Self::PreFader | Self::PostFader => true,
        }
    }

    pub fn includes_channel_fader(self) -> bool {
        match self {
            Self::PreInsert | Self::PreFader => false,
            Self::PostFader => true,
        }
    }

    pub fn default_mute_policy(self) -> AuxSendMutePolicy {
        match self {
            Self::PreInsert | Self::PreFader => AuxSendMutePolicy::IndependentMute,
            Self::PostFader => AuxSendMutePolicy::FollowChannelMute,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StereoGain {
    pub left: f64,
    pub right: f64,
}

impl StereoGain {
    pub fn silent() -> Self {
        Self {
            left: 0.0,
            right: 0.0,
        }
    }

    pub fn peak_linear(self) -> f64 {
        let l = self.left.abs();
        let r = self.right.abs();
        if l >= r { l } else { r }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChannelGainStage {
    pub input_trim_db: f64,
    pub insert_chain_gain_db: f64,
    pub channel_fader_db: f64,
    pub channel_pan: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AuxSendGainConfig {
    pub tap_point: AuxSendTapPoint,
    pub send_level_db: f64,
    pub send_pan: f64,
    pub follow_channel_pan: bool,
    pub polarity_inverted: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EffectiveSendGain {
    pub tap_point: AuxSendTapPoint,
    pub combined_db: f64,
    pub mono_linear: f64,
    pub applied_pan: f64,
    pub stereo: StereoGain,
}

fn validate_gain_db(field: &'static str, value: f64) -> Result<(), AuxSendSpecError> {
    if !value.is_finite() || !(MIN_GAIN_DB..=MAX_GAIN_DB).contains(&value) {
        return Err(AuxSendSpecError::InvalidGainDb { field, value });
    }
    Ok(())
}

fn validate_pan(field: &'static str, value: f64) -> Result<(), AuxSendSpecError> {
    if !value.is_finite() || !(MIN_NORMALIZED_PAN..=MAX_NORMALIZED_PAN).contains(&value) {
        return Err(AuxSendSpecError::InvalidPan { field, value });
    }
    Ok(())
}

fn validate_non_empty(field: &'static str, value: &str) -> Result<(), AuxSendSpecError> {
    if value.trim().is_empty() {
        return Err(AuxSendSpecError::EmptyIdentifier { field });
    }
    Ok(())
}

pub fn db_to_linear_gain(db: f64) -> Result<f64, AuxSendSpecError> {
    validate_gain_db("分贝增益", db)?;
    if db <= SILENCE_FLOOR_DB {
        return Ok(0.0);
    }
    Ok(10.0_f64.powf(db / 20.0))
}

pub fn linear_gain_to_db(linear: f64) -> Result<f64, AuxSendSpecError> {
    if !linear.is_finite() || linear < 0.0 {
        return Err(AuxSendSpecError::InvalidLinearGain { value: linear });
    }
    if linear == 0.0 {
        return Ok(SILENCE_FLOOR_DB);
    }
    let db = 20.0 * linear.log10();
    if db <= SILENCE_FLOOR_DB {
        Ok(SILENCE_FLOOR_DB)
    } else if db > MAX_GAIN_DB {
        Ok(MAX_GAIN_DB)
    } else {
        Ok(db)
    }
}

pub fn constant_power_pan_gains(pan: f64) -> Result<StereoGain, AuxSendSpecError> {
    validate_pan("声像位置", pan)?;
    let angle = (pan + 1.0) * 0.25 * PI;
    Ok(StereoGain {
        left: angle.cos(),
        right: angle.sin(),
    })
}

pub fn compute_effective_send_gain(
    stage: &ChannelGainStage,
    send: &AuxSendGainConfig,
) -> Result<EffectiveSendGain, AuxSendSpecError> {
    validate_gain_db("输入微调增益", stage.input_trim_db)?;
    validate_gain_db("插入链净增益", stage.insert_chain_gain_db)?;
    validate_gain_db("通道推子增益", stage.channel_fader_db)?;
    validate_pan("通道声像", stage.channel_pan)?;
    validate_gain_db("发送电平增益", send.send_level_db)?;
    validate_pan("发送独立声像", send.send_pan)?;

    let mut total_db = stage.input_trim_db + send.send_level_db;
    let mut hard_silent =
        stage.input_trim_db <= SILENCE_FLOOR_DB || send.send_level_db <= SILENCE_FLOOR_DB;

    if send.tap_point.includes_insert_chain() {
        total_db += stage.insert_chain_gain_db;
        if stage.insert_chain_gain_db <= SILENCE_FLOOR_DB {
            hard_silent = true;
        }
    }
    if send.tap_point.includes_channel_fader() {
        total_db += stage.channel_fader_db;
        if stage.channel_fader_db <= SILENCE_FLOOR_DB {
            hard_silent = true;
        }
    }

    let clamped_db = if hard_silent || total_db <= SILENCE_FLOOR_DB {
        SILENCE_FLOOR_DB
    } else if total_db > MAX_GAIN_DB {
        MAX_GAIN_DB
    } else {
        total_db
    };

    let raw_linear = if hard_silent || clamped_db <= SILENCE_FLOOR_DB {
        0.0
    } else {
        10.0_f64.powf(clamped_db / 20.0)
    };
    let signed_linear = if send.polarity_inverted && raw_linear > 0.0 {
        -raw_linear
    } else {
        raw_linear
    };

    let applied_pan = if send.tap_point.includes_channel_fader() && send.follow_channel_pan {
        stage.channel_pan
    } else {
        send.send_pan
    };
    let pan_gains = constant_power_pan_gains(applied_pan)?;

    Ok(EffectiveSendGain {
        tap_point: send.tap_point,
        combined_db: clamped_db,
        mono_linear: signed_linear,
        applied_pan,
        stereo: StereoGain {
            left: signed_linear * pan_gains.left,
            right: signed_linear * pan_gains.right,
        },
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuxSendMutePolicy {
    FollowChannelMute,
    IndependentMute,
    ForceMuted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuxSendSoloLinkPolicy {
    MuteWhenOtherSoloed,
    SoloSafePassThrough,
    FollowSourceSolo,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChannelControlState {
    pub muted: bool,
    pub soloed: bool,
    pub solo_safe: bool,
    pub global_sip_active: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReturnBusControlState {
    pub muted: bool,
    pub soloed: bool,
    pub solo_safe: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AuxSendGateConfig {
    pub send_enabled: bool,
    pub send_muted: bool,
    pub mute_policy: AuxSendMutePolicy,
    pub solo_link_policy: AuxSendSoloLinkPolicy,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SendGateBlockReason {
    SendDisabled,
    SendMuted,
    ForcedMutePolicy,
    FollowedChannelMute,
    MutedByGlobalSolo,
    ReturnBusMuted,
    ReturnBusBlockedBySolo,
}

impl SendGateBlockReason {
    pub fn description_zh(self) -> &'static str {
        match self {
            Self::SendDisabled => "辅助发送槽已关闭",
            Self::SendMuted => "辅助发送已手动静音",
            Self::ForcedMutePolicy => "辅助发送处于强制静音策略",
            Self::FollowedChannelMute => "辅助发送随源通道静音而静音",
            Self::MutedByGlobalSolo => "全局独奏激活且源通道与发送均未处于独奏安全状态",
            Self::ReturnBusMuted => "目标返回总线已静音",
            Self::ReturnBusBlockedBySolo => "全局独奏激活且目标返回总线未开启独奏安全",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SendGateDecision {
    pub audible: bool,
    pub effective_muted: bool,
    pub solo_safe_bypassed: bool,
    pub block_reason: Option<SendGateBlockReason>,
}

pub fn evaluate_send_gate(
    source: &ChannelControlState,
    send: &AuxSendGateConfig,
    return_bus: &ReturnBusControlState,
) -> SendGateDecision {
    if !send.send_enabled {
        return SendGateDecision {
            audible: false,
            effective_muted: true,
            solo_safe_bypassed: false,
            block_reason: Some(SendGateBlockReason::SendDisabled),
        };
    }

    if send.send_muted {
        return SendGateDecision {
            audible: false,
            effective_muted: true,
            solo_safe_bypassed: false,
            block_reason: Some(SendGateBlockReason::SendMuted),
        };
    }

    match send.mute_policy {
        AuxSendMutePolicy::ForceMuted => {
            return SendGateDecision {
                audible: false,
                effective_muted: true,
                solo_safe_bypassed: false,
                block_reason: Some(SendGateBlockReason::ForcedMutePolicy),
            };
        }
        AuxSendMutePolicy::FollowChannelMute => {
            if source.muted {
                return SendGateDecision {
                    audible: false,
                    effective_muted: true,
                    solo_safe_bypassed: false,
                    block_reason: Some(SendGateBlockReason::FollowedChannelMute),
                };
            }
        }
        AuxSendMutePolicy::IndependentMute => {}
    }

    if return_bus.muted {
        return SendGateDecision {
            audible: false,
            effective_muted: true,
            solo_safe_bypassed: false,
            block_reason: Some(SendGateBlockReason::ReturnBusMuted),
        };
    }

    let mut solo_safe_bypassed = false;
    if source.global_sip_active {
        let return_passes = return_bus.soloed || return_bus.solo_safe;
        if !return_passes {
            return SendGateDecision {
                audible: false,
                effective_muted: true,
                solo_safe_bypassed: false,
                block_reason: Some(SendGateBlockReason::ReturnBusBlockedBySolo),
            };
        }
        if return_bus.solo_safe && !return_bus.soloed {
            solo_safe_bypassed = true;
        }

        let source_passes = match send.solo_link_policy {
            AuxSendSoloLinkPolicy::SoloSafePassThrough => {
                if !source.soloed {
                    solo_safe_bypassed = true;
                }
                true
            }
            AuxSendSoloLinkPolicy::FollowSourceSolo => {
                if source.soloed {
                    true
                } else if source.solo_safe {
                    solo_safe_bypassed = true;
                    true
                } else {
                    false
                }
            }
            AuxSendSoloLinkPolicy::MuteWhenOtherSoloed => source.soloed,
        };

        if !source_passes {
            return SendGateDecision {
                audible: false,
                effective_muted: true,
                solo_safe_bypassed: false,
                block_reason: Some(SendGateBlockReason::MutedByGlobalSolo),
            };
        }
    }

    SendGateDecision {
        audible: true,
        effective_muted: false,
        solo_safe_bypassed,
        block_reason: None,
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParallelAuxReturnPath {
    pub bus_id: String,
    pub tap_point: AuxSendTapPoint,
    pub aux_bus_processing_latency_samples: u32,
    pub return_mix_gain_linear: f64,
    pub dry_correlated: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LatencyAlignmentInput {
    pub sample_rate_hz: u32,
    pub source_pre_insert_latency_samples: u32,
    pub source_insert_chain_latency_samples: u32,
    pub main_bus_latency_samples: u32,
    pub pdc_enabled: bool,
    pub max_compensation_samples: u32,
    pub parallel_returns: Vec<ParallelAuxReturnPath>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CombFilterSeverity {
    None,
    Low,
    Moderate,
    Severe,
}

impl CombFilterSeverity {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::None => "无梳状滤波风险",
            Self::Low => "轻度梳状滤波告警",
            Self::Moderate => "中度梳状滤波告警",
            Self::Severe => "严重梳状滤波告警",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CombFilterWarning {
    pub bus_id: String,
    pub severity: CombFilterSeverity,
    pub residual_offset_samples: u32,
    pub residual_offset_ms: f64,
    pub first_notch_hz: f64,
    pub comb_spacing_hz: f64,
    pub message_zh: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ReturnBusLatencyPlan {
    pub bus_id: String,
    pub tap_point: AuxSendTapPoint,
    pub raw_path_latency_samples: u32,
    pub required_compensation_samples: u32,
    pub applied_compensation_samples: u32,
    pub effective_arrival_latency_samples: u32,
    pub residual_offset_vs_main_samples: u32,
    pub compensation_clamped: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParallelLatencyAlignmentReport {
    pub target_alignment_latency_samples: u32,
    pub main_raw_latency_samples: u32,
    pub main_applied_compensation_samples: u32,
    pub main_effective_latency_samples: u32,
    pub main_compensation_clamped: bool,
    pub return_plans: BTreeMap<String, ReturnBusLatencyPlan>,
    pub comb_filter_warnings: Vec<CombFilterWarning>,
}

fn validate_sample_rate(sample_rate_hz: u32) -> Result<(), AuxSendSpecError> {
    if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
        return Err(AuxSendSpecError::InvalidSampleRate { sample_rate_hz });
    }
    Ok(())
}

pub fn compute_parallel_latency_alignment(
    input: &LatencyAlignmentInput,
) -> Result<ParallelLatencyAlignmentReport, AuxSendSpecError> {
    validate_sample_rate(input.sample_rate_hz)?;

    let mut seen_ids = BTreeSet::new();
    for path in &input.parallel_returns {
        validate_non_empty("返回总线标识", &path.bus_id)?;
        if !path.return_mix_gain_linear.is_finite() || path.return_mix_gain_linear < 0.0 {
            return Err(AuxSendSpecError::InvalidLinearGain {
                value: path.return_mix_gain_linear,
            });
        }
        if !seen_ids.insert(path.bus_id.clone()) {
            return Err(AuxSendSpecError::DuplicateReturnBusId {
                bus_id: path.bus_id.clone(),
            });
        }
    }

    let main_raw_latency = input
        .source_pre_insert_latency_samples
        .saturating_add(input.source_insert_chain_latency_samples)
        .saturating_add(input.main_bus_latency_samples);

    let mut raw_return_latencies = BTreeMap::new();
    let mut target_latency = main_raw_latency;

    for path in &input.parallel_returns {
        let tap_latency = if path.tap_point.includes_insert_chain() {
            input
                .source_pre_insert_latency_samples
                .saturating_add(input.source_insert_chain_latency_samples)
        } else {
            input.source_pre_insert_latency_samples
        };
        let raw_latency = tap_latency.saturating_add(path.aux_bus_processing_latency_samples);
        if raw_latency > target_latency {
            target_latency = raw_latency;
        }
        raw_return_latencies.insert(path.bus_id.clone(), raw_latency);
    }

    let main_required_comp = target_latency.saturating_sub(main_raw_latency);
    let main_applied_comp = if input.pdc_enabled {
        main_required_comp.min(input.max_compensation_samples)
    } else {
        0
    };
    let main_comp_clamped = input.pdc_enabled && main_applied_comp < main_required_comp;
    let main_effective_latency = main_raw_latency.saturating_add(main_applied_comp);

    let mut return_plans = BTreeMap::new();
    let mut comb_filter_warnings = Vec::new();
    let sample_rate_f64 = f64::from(input.sample_rate_hz);

    for path in &input.parallel_returns {
        let raw_latency = match raw_return_latencies.get(&path.bus_id) {
            Some(v) => *v,
            None => 0,
        };
        let required_comp = target_latency.saturating_sub(raw_latency);
        let applied_comp = if input.pdc_enabled {
            required_comp.min(input.max_compensation_samples)
        } else {
            0
        };
        let comp_clamped = input.pdc_enabled && applied_comp < required_comp;
        let effective_arrival = raw_latency.saturating_add(applied_comp);
        let residual_offset = effective_arrival.abs_diff(main_effective_latency);

        if residual_offset > 0
            && path.dry_correlated
            && path.return_mix_gain_linear >= COMB_FILTER_MIN_AUDIBLE_GAIN
        {
            let offset_samples_f64 = f64::from(residual_offset);
            let offset_ms = (offset_samples_f64 * 1000.0) / sample_rate_f64;
            if offset_ms <= COMB_FILTER_LOW_MAX_MS {
                let severity = if offset_ms <= COMB_FILTER_SEVERE_MAX_MS {
                    CombFilterSeverity::Severe
                } else if offset_ms <= COMB_FILTER_MODERATE_MAX_MS {
                    CombFilterSeverity::Moderate
                } else {
                    CombFilterSeverity::Low
                };
                let first_notch_hz = sample_rate_f64 / (2.0 * offset_samples_f64);
                let comb_spacing_hz = sample_rate_f64 / offset_samples_f64;
                let message_zh = format!(
                    "返回总线「{}」与主干路径存在 {} 采样（{:.3} ms）未对齐偏移，处于{}区间，首个陷波频率约 {:.1} Hz（周期 {:.1} Hz），建议开启路径延迟补偿或调高补偿上限",
                    path.bus_id,
                    residual_offset,
                    offset_ms,
                    severity.label_zh(),
                    first_notch_hz,
                    comb_spacing_hz
                );
                comb_filter_warnings.push(CombFilterWarning {
                    bus_id: path.bus_id.clone(),
                    severity,
                    residual_offset_samples: residual_offset,
                    residual_offset_ms: offset_ms,
                    first_notch_hz,
                    comb_spacing_hz,
                    message_zh,
                });
            }
        }

        return_plans.insert(
            path.bus_id.clone(),
            ReturnBusLatencyPlan {
                bus_id: path.bus_id.clone(),
                tap_point: path.tap_point,
                raw_path_latency_samples: raw_latency,
                required_compensation_samples: required_comp,
                applied_compensation_samples: applied_comp,
                effective_arrival_latency_samples: effective_arrival,
                residual_offset_vs_main_samples: residual_offset,
                compensation_clamped: comp_clamped,
            },
        );
    }

    comb_filter_warnings.sort_by(|a, b| a.bus_id.cmp(&b.bus_id));

    Ok(ParallelLatencyAlignmentReport {
        target_alignment_latency_samples: target_latency,
        main_raw_latency_samples: main_raw_latency,
        main_applied_compensation_samples: main_applied_comp,
        main_effective_latency_samples: main_effective_latency,
        main_compensation_clamped: main_comp_clamped,
        return_plans,
        comb_filter_warnings,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CrossfadeRampCurve {
    Linear,
    RaisedCosine,
    EqualPower,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RampSampleWeights {
    pub old_weight: f64,
    pub new_weight: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TapSwitchRampPlan {
    pub from_tap: AuxSendTapPoint,
    pub to_tap: AuxSendTapPoint,
    pub curve: CrossfadeRampCurve,
    pub sample_rate_hz: u32,
    pub ramp_samples: usize,
    pub latency_delta_samples: i64,
    pub requires_dual_read_pointer: bool,
}

pub fn build_tap_switch_ramp_plan(
    from_tap: AuxSendTapPoint,
    to_tap: AuxSendTapPoint,
    from_latency_samples: u32,
    to_latency_samples: u32,
    sample_rate_hz: u32,
    ramp_duration_ms: f64,
    curve: CrossfadeRampCurve,
) -> Result<TapSwitchRampPlan, AuxSendSpecError> {
    validate_sample_rate(sample_rate_hz)?;
    if !ramp_duration_ms.is_finite() || !(MIN_RAMP_MS..=MAX_RAMP_MS).contains(&ramp_duration_ms) {
        return Err(AuxSendSpecError::InvalidRampDurationMs {
            duration_ms: ramp_duration_ms,
        });
    }

    let raw_samples = ((f64::from(sample_rate_hz) * ramp_duration_ms) / 1000.0).round();
    let ramp_samples = if raw_samples < 2.0 {
        2usize
    } else {
        raw_samples as usize
    };
    let latency_delta_samples = i64::from(to_latency_samples) - i64::from(from_latency_samples);

    Ok(TapSwitchRampPlan {
        from_tap,
        to_tap,
        curve,
        sample_rate_hz,
        ramp_samples,
        latency_delta_samples,
        requires_dual_read_pointer: latency_delta_samples != 0,
    })
}

impl TapSwitchRampPlan {
    pub fn weights_at(&self, sample_index: usize) -> RampSampleWeights {
        if self.ramp_samples <= 1 || sample_index >= self.ramp_samples.saturating_sub(1) {
            return RampSampleWeights {
                old_weight: 0.0,
                new_weight: 1.0,
            };
        }
        if sample_index == 0 {
            return RampSampleWeights {
                old_weight: 1.0,
                new_weight: 0.0,
            };
        }
        let denom = (self.ramp_samples - 1) as f64;
        let t = (sample_index as f64) / denom;
        match self.curve {
            CrossfadeRampCurve::Linear => RampSampleWeights {
                old_weight: 1.0 - t,
                new_weight: t,
            },
            CrossfadeRampCurve::RaisedCosine => {
                let new_w = 0.5 * (1.0 - (PI * t).cos());
                RampSampleWeights {
                    old_weight: 1.0 - new_w,
                    new_weight: new_w,
                }
            }
            CrossfadeRampCurve::EqualPower => {
                let theta = 0.5 * PI * t;
                RampSampleWeights {
                    old_weight: theta.cos(),
                    new_weight: theta.sin(),
                }
            }
        }
    }

    pub fn apply_crossfade_block(
        &self,
        start_sample_index: usize,
        old_tap_samples: &[f64],
        new_tap_samples: &[f64],
        output: &mut [f64],
    ) -> Result<usize, AuxSendSpecError> {
        if old_tap_samples.len() != new_tap_samples.len() || old_tap_samples.len() != output.len() {
            return Err(AuxSendSpecError::BufferLengthMismatch {
                old_len: old_tap_samples.len(),
                new_len: new_tap_samples.len(),
                out_len: output.len(),
            });
        }
        for i in 0..output.len() {
            let w = self.weights_at(start_sample_index.saturating_add(i));
            output[i] = old_tap_samples[i] * w.old_weight + new_tap_samples[i] * w.new_weight;
        }
        Ok(start_sample_index.saturating_add(output.len()))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MixerNodeKind {
    AudioTrack,
    AuxBus,
    GroupBus,
    MasterBus,
}

impl MixerNodeKind {
    pub fn prefix_zh(&self) -> &'static str {
        match self {
            Self::AudioTrack => "音轨",
            Self::AuxBus => "辅助总线",
            Self::GroupBus => "编组总线",
            Self::MasterBus => "主总线",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MixerNodeId {
    pub kind: MixerNodeKind,
    pub id: String,
}

impl MixerNodeId {
    pub fn new(kind: MixerNodeKind, id: impl Into<String>) -> Result<Self, AuxSendSpecError> {
        let id = id.into();
        validate_non_empty("混音节点标识", &id)?;
        Ok(Self { kind, id })
    }

    pub fn display_label(&self) -> String {
        format!("{}:{}", self.kind.prefix_zh(), self.id)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuxRoutingEdge {
    pub send_id: String,
    pub source: MixerNodeId,
    pub target: MixerNodeId,
    pub tap_point: AuxSendTapPoint,
    pub enabled: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AuxRoutingGraph {
    edges: BTreeMap<String, AuxRoutingEdge>,
}

impl AuxRoutingGraph {
    pub fn new() -> Self {
        Self {
            edges: BTreeMap::new(),
        }
    }

    pub fn add_edge(&mut self, edge: AuxRoutingEdge) -> Result<(), AuxSendSpecError> {
        validate_non_empty("发送路由边标识", &edge.send_id)?;
        if self.edges.contains_key(&edge.send_id) {
            return Err(AuxSendSpecError::DuplicateSendEdgeId {
                send_id: edge.send_id,
            });
        }
        self.edges.insert(edge.send_id.clone(), edge);
        Ok(())
    }

    pub fn edge_count(&self) -> usize {
        self.edges.len()
    }

    fn build_adjacency(&self, active_only: bool) -> BTreeMap<MixerNodeId, BTreeSet<MixerNodeId>> {
        let mut adj: BTreeMap<MixerNodeId, BTreeSet<MixerNodeId>> = BTreeMap::new();
        for edge in self.edges.values() {
            if active_only && !edge.enabled {
                continue;
            }
            adj.entry(edge.source.clone())
                .or_default()
                .insert(edge.target.clone());
            adj.entry(edge.target.clone()).or_default();
        }
        adj
    }

    pub fn detect_feedback_loops(&self, active_only: bool) -> Vec<Vec<MixerNodeId>> {
        let adj = self.build_adjacency(active_only);
        let mut raw_cycles: BTreeSet<Vec<MixerNodeId>> = BTreeSet::new();
        let nodes: Vec<MixerNodeId> = adj.keys().cloned().collect();

        for start in &nodes {
            let mut path = Vec::new();
            let mut on_path = BTreeSet::new();
            path.push(start.clone());
            on_path.insert(start.clone());
            dfs_collect_cycles(start, start, &adj, &mut path, &mut on_path, &mut raw_cycles);
        }

        raw_cycles.into_iter().collect()
    }

    pub fn validate_proposed_send_edge(
        &self,
        proposed: &AuxRoutingEdge,
        active_only: bool,
    ) -> Result<(), AuxSendSpecError> {
        validate_non_empty("发送路由边标识", &proposed.send_id)?;
        if self.edges.contains_key(&proposed.send_id) {
            return Err(AuxSendSpecError::DuplicateSendEdgeId {
                send_id: proposed.send_id.clone(),
            });
        }
        if active_only && !proposed.enabled {
            return Ok(());
        }

        let mut candidate = self.clone();
        candidate
            .edges
            .insert(proposed.send_id.clone(), proposed.clone());
        let loops = candidate.detect_feedback_loops(active_only);
        if let Some(first_cycle) = loops.into_iter().next() {
            return Err(AuxSendSpecError::FeedbackLoopDetected { cycle: first_cycle });
        }
        Ok(())
    }
}

fn dfs_collect_cycles(
    start: &MixerNodeId,
    current: &MixerNodeId,
    adj: &BTreeMap<MixerNodeId, BTreeSet<MixerNodeId>>,
    path: &mut Vec<MixerNodeId>,
    on_path: &mut BTreeSet<MixerNodeId>,
    cycles: &mut BTreeSet<Vec<MixerNodeId>>,
) {
    let Some(neighbors) = adj.get(current) else {
        return;
    };
    for next in neighbors {
        if next == start {
            let mut closed_cycle = path.clone();
            closed_cycle.push(start.clone());
            cycles.insert(closed_cycle);
        } else if next > start && !on_path.contains(next) {
            on_path.insert(next.clone());
            path.push(next.clone());
            dfs_collect_cycles(start, next, adj, path, on_path, cycles);
            path.pop();
            on_path.remove(next);
        }
    }
}

#[cfg(test)]
mod tests;
