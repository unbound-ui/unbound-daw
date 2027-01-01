use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;

const MIN_SEND_GAIN_DB: f64 = -96.0;
const MAX_SEND_GAIN_DB: f64 = 12.0;
const MIN_MASTER_TRIM_DB: f64 = -48.0;
const MAX_MASTER_TRIM_DB: f64 = 6.0;
const MIN_LIMITER_CEILING_DB: f64 = -36.0;
const MAX_LIMITER_CEILING_DB: f64 = 0.0;
const MIN_TRUE_PEAK_DB: f64 = -24.0;
const MAX_TRUE_PEAK_DB: f64 = 0.0;
const SILENCE_FLOOR_DB: f64 = -120.0;
const SILENCE_LINEAR: f64 = 1e-6;
const MIN_ATTACK_MS: f64 = 0.05;
const MAX_ATTACK_MS: f64 = 50.0;
const MIN_RELEASE_MS: f64 = 5.0;
const MAX_RELEASE_MS: f64 = 2000.0;
const MIN_LOOKAHEAD_MS: f64 = 0.0;
const MAX_LOOKAHEAD_MS: f64 = 15.0;
const MIN_DUCK_DEPTH_DB: f64 = 0.0;
const MAX_DUCK_DEPTH_DB: f64 = 36.0;
const MIN_DUCK_HOLD_MS: f64 = 0.0;
const MAX_DUCK_HOLD_MS: f64 = 5000.0;
const MIN_DUCK_RELEASE_MS: f64 = 10.0;
const MAX_DUCK_RELEASE_MS: f64 = 5000.0;
const MIN_EXPOSURE_DB: f64 = 40.0;
const MAX_EXPOSURE_DB: f64 = 120.0;
const FNV_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x100000001b3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MonitorChannelMode {
    Mono,
    Stereo,
    DualMono,
}

impl MonitorChannelMode {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Mono => "单声道耳返",
            Self::Stereo => "立体声耳返",
            Self::DualMono => "双单声道耳返",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SendTapPoint {
    PreFader,
    PostFader,
    PostEq,
}

impl SendTapPoint {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::PreFader => "推子前",
            Self::PostFader => "推子后",
            Self::PostEq => "均衡后",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum HearingAlertLevel {
    Safe,
    Warning,
    Critical,
    Muted,
}

impl HearingAlertLevel {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Safe => "安全",
            Self::Warning => "预警",
            Self::Critical => "高危限幅",
            Self::Muted => "保护静音",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum LiveMonitorIemError {
    EmptyIdentifier {
        field: &'static str,
    },
    DuplicateBusId {
        bus_id: String,
    },
    DuplicateSourceId {
        bus_id: String,
        source_id: String,
    },
    InvalidNumeric {
        field: &'static str,
        value: f64,
    },
    InvalidGainRange {
        field: &'static str,
        value_db: f64,
        min_db: f64,
        max_db: f64,
    },
    InvalidPan {
        source_id: String,
        pan: f64,
    },
    InvalidLimiterSpec {
        bus_id: String,
        reason: &'static str,
    },
    InvalidExposureBudget {
        bus_id: String,
        reason: &'static str,
    },
    InvalidDuckingSpec {
        bus_id: String,
        reason: &'static str,
    },
    EmptySendList {
        bus_id: String,
    },
    InvalidSampleFrame {
        bus_id: String,
        left: f64,
        right: f64,
    },
}

impl fmt::Display for LiveMonitorIemError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyIdentifier { field } => {
                write!(f, "字段 {field} 不能为空或仅包含空白字符")
            }
            Self::DuplicateBusId { bus_id } => {
                write!(f, "耳返总线标识重复：{bus_id}")
            }
            Self::DuplicateSourceId { bus_id, source_id } => {
                write!(f, "耳返总线 {bus_id} 存在重复发送源标识：{source_id}")
            }
            Self::InvalidNumeric { field, value } => {
                write!(f, "字段 {field} 包含非有限数值：{value}")
            }
            Self::InvalidGainRange {
                field,
                value_db,
                min_db,
                max_db,
            } => {
                write!(
                    f,
                    "字段 {field} 的增益 {value_db:.2} dB 超出允许范围 [{min_db:.2}, {max_db:.2}] dB"
                )
            }
            Self::InvalidPan { source_id, pan } => {
                write!(
                    f,
                    "发送源 {source_id} 的声像值 {pan:.3} 超出范围 [-1.0, 1.0]"
                )
            }
            Self::InvalidLimiterSpec { bus_id, reason } => {
                write!(f, "耳返总线 {bus_id} 的限幅器配置无效：{reason}")
            }
            Self::InvalidExposureBudget { bus_id, reason } => {
                write!(f, "耳返总线 {bus_id} 的听力暴露预算配置无效：{reason}")
            }
            Self::InvalidDuckingSpec { bus_id, reason } => {
                write!(f, "耳返总线 {bus_id} 的对讲闪避配置无效：{reason}")
            }
            Self::EmptySendList { bus_id } => {
                write!(f, "耳返总线 {bus_id} 至少需要配置一个输入发送源")
            }
            Self::InvalidSampleFrame {
                bus_id,
                left,
                right,
            } => {
                write!(
                    f,
                    "耳返总线 {bus_id} 的立体声采样帧包含非有限数值：L={left}, R={right}"
                )
            }
        }
    }
}

impl Error for LiveMonitorIemError {}

#[derive(Debug, Clone, PartialEq)]
pub struct InputSendSpec {
    pub source_id: String,
    pub label: String,
    pub tap_point: SendTapPoint,
    pub gain_db: f64,
    pub pan: f64,
    pub muted: bool,
    pub solo: bool,
    pub stereo_linked: bool,
    pub is_talkback: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HearingLimiterSpec {
    pub ceiling_db: f64,
    pub true_peak_limit_db: f64,
    pub attack_ms: f64,
    pub release_ms: f64,
    pub lookahead_ms: f64,
    pub stereo_linked: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ExposureBudgetSpec {
    pub warning_db: f64,
    pub trip_db: f64,
    pub max_duration_min: f64,
    pub current_sustained_db: f64,
    pub accumulated_min: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TalkbackDuckingSpec {
    pub enabled: bool,
    pub duck_depth_db: f64,
    pub hold_ms: f64,
    pub release_ms: f64,
    pub active: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct IemBusSpec {
    pub bus_id: String,
    pub performer_label: String,
    pub channel_mode: MonitorChannelMode,
    pub master_trim_db: f64,
    pub limiter: HearingLimiterSpec,
    pub exposure: ExposureBudgetSpec,
    pub ducking: TalkbackDuckingSpec,
    pub sends: Vec<InputSendSpec>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PerformerMixSummary {
    pub bus_id: String,
    pub performer_label: String,
    pub channel_mode: MonitorChannelMode,
    pub active_send_count: usize,
    pub solo_active: bool,
    pub talkback_ducking_applied: bool,
    pub summed_left_db: f64,
    pub summed_right_db: f64,
    pub post_limiter_left_db: f64,
    pub post_limiter_right_db: f64,
    pub gain_reduction_db: f64,
    pub alert_level: HearingAlertLevel,
    pub exposure_ratio: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StereoFrameResult {
    pub left: f64,
    pub right: f64,
    pub gain_reduction_db: f64,
    pub clamped: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MonitorRigPlan {
    pub bus_summaries: BTreeMap<String, PerformerMixSummary>,
    pub max_gain_reduction_db: f64,
    pub highest_alert: HearingAlertLevel,
    pub digest_fnv1a64: u64,
}

pub fn db_to_linear(db: f64) -> f64 {
    if !db.is_finite() || db <= SILENCE_FLOOR_DB {
        0.0
    } else {
        10.0_f64.powf(db / 20.0)
    }
}

pub fn linear_to_db(linear: f64) -> f64 {
    let mag = linear.abs();
    if !mag.is_finite() || mag <= SILENCE_LINEAR {
        SILENCE_FLOOR_DB
    } else {
        20.0 * mag.log10()
    }
}

fn require_non_empty(field: &'static str, value: &str) -> Result<(), LiveMonitorIemError> {
    if value.trim().is_empty() {
        return Err(LiveMonitorIemError::EmptyIdentifier { field });
    }
    Ok(())
}

fn require_finite(field: &'static str, value: f64) -> Result<(), LiveMonitorIemError> {
    if !value.is_finite() {
        return Err(LiveMonitorIemError::InvalidNumeric { field, value });
    }
    Ok(())
}

fn require_gain_range(
    field: &'static str,
    value_db: f64,
    min_db: f64,
    max_db: f64,
) -> Result<(), LiveMonitorIemError> {
    require_finite(field, value_db)?;
    if value_db < min_db || value_db > max_db {
        return Err(LiveMonitorIemError::InvalidGainRange {
            field,
            value_db,
            min_db,
            max_db,
        });
    }
    Ok(())
}

fn validate_limiter_spec(
    bus_id: &str,
    limiter: &HearingLimiterSpec,
) -> Result<(), LiveMonitorIemError> {
    require_finite("limiter.ceiling_db", limiter.ceiling_db)?;
    require_finite("limiter.true_peak_limit_db", limiter.true_peak_limit_db)?;
    require_finite("limiter.attack_ms", limiter.attack_ms)?;
    require_finite("limiter.release_ms", limiter.release_ms)?;
    require_finite("limiter.lookahead_ms", limiter.lookahead_ms)?;

    if limiter.ceiling_db < MIN_LIMITER_CEILING_DB || limiter.ceiling_db > MAX_LIMITER_CEILING_DB {
        return Err(LiveMonitorIemError::InvalidLimiterSpec {
            bus_id: bus_id.to_owned(),
            reason: "上限阈值超出 [-36.0, 0.0] dB 安全范围",
        });
    }
    if limiter.true_peak_limit_db < MIN_TRUE_PEAK_DB
        || limiter.true_peak_limit_db > MAX_TRUE_PEAK_DB
    {
        return Err(LiveMonitorIemError::InvalidLimiterSpec {
            bus_id: bus_id.to_owned(),
            reason: "真峰值保护阈值超出 [-24.0, 0.0] dBTP 范围",
        });
    }
    if limiter.ceiling_db > limiter.true_peak_limit_db {
        return Err(LiveMonitorIemError::InvalidLimiterSpec {
            bus_id: bus_id.to_owned(),
            reason: "限幅上限阈值不得高于真峰值保护阈值",
        });
    }
    if limiter.attack_ms < MIN_ATTACK_MS || limiter.attack_ms > MAX_ATTACK_MS {
        return Err(LiveMonitorIemError::InvalidLimiterSpec {
            bus_id: bus_id.to_owned(),
            reason: "起控时间超出 [0.05, 50.0] ms 范围",
        });
    }
    if limiter.release_ms < MIN_RELEASE_MS || limiter.release_ms > MAX_RELEASE_MS {
        return Err(LiveMonitorIemError::InvalidLimiterSpec {
            bus_id: bus_id.to_owned(),
            reason: "释放时间超出 [5.0, 2000.0] ms 范围",
        });
    }
    if limiter.lookahead_ms < MIN_LOOKAHEAD_MS || limiter.lookahead_ms > MAX_LOOKAHEAD_MS {
        return Err(LiveMonitorIemError::InvalidLimiterSpec {
            bus_id: bus_id.to_owned(),
            reason: "前瞻时间超出 [0.0, 15.0] ms 范围",
        });
    }
    Ok(())
}

fn validate_exposure_spec(
    bus_id: &str,
    exposure: &ExposureBudgetSpec,
) -> Result<(), LiveMonitorIemError> {
    require_finite("exposure.warning_db", exposure.warning_db)?;
    require_finite("exposure.trip_db", exposure.trip_db)?;
    require_finite("exposure.max_duration_min", exposure.max_duration_min)?;
    require_finite(
        "exposure.current_sustained_db",
        exposure.current_sustained_db,
    )?;
    require_finite("exposure.accumulated_min", exposure.accumulated_min)?;

    if exposure.warning_db < MIN_EXPOSURE_DB || exposure.warning_db > MAX_EXPOSURE_DB {
        return Err(LiveMonitorIemError::InvalidExposureBudget {
            bus_id: bus_id.to_owned(),
            reason: "预警声压级超出 [40.0, 120.0] dB 范围",
        });
    }
    if exposure.trip_db < exposure.warning_db || exposure.trip_db > MAX_EXPOSURE_DB {
        return Err(LiveMonitorIemError::InvalidExposureBudget {
            bus_id: bus_id.to_owned(),
            reason: "保护跳闸声压级不得低于预警值且不超过 120.0 dB",
        });
    }
    if exposure.max_duration_min <= 0.0 {
        return Err(LiveMonitorIemError::InvalidExposureBudget {
            bus_id: bus_id.to_owned(),
            reason: "最大持续暴露时长必须大于 0 分钟",
        });
    }
    if exposure.accumulated_min < 0.0 {
        return Err(LiveMonitorIemError::InvalidExposureBudget {
            bus_id: bus_id.to_owned(),
            reason: "累计暴露时长不得为负数",
        });
    }
    if exposure.current_sustained_db < 0.0 || exposure.current_sustained_db > 140.0 {
        return Err(LiveMonitorIemError::InvalidExposureBudget {
            bus_id: bus_id.to_owned(),
            reason: "当前持续声压级超出 [0.0, 140.0] dB 范围",
        });
    }
    Ok(())
}

fn validate_ducking_spec(
    bus_id: &str,
    ducking: &TalkbackDuckingSpec,
) -> Result<(), LiveMonitorIemError> {
    require_finite("ducking.duck_depth_db", ducking.duck_depth_db)?;
    require_finite("ducking.hold_ms", ducking.hold_ms)?;
    require_finite("ducking.release_ms", ducking.release_ms)?;

    if ducking.duck_depth_db < MIN_DUCK_DEPTH_DB || ducking.duck_depth_db > MAX_DUCK_DEPTH_DB {
        return Err(LiveMonitorIemError::InvalidDuckingSpec {
            bus_id: bus_id.to_owned(),
            reason: "对讲闪避衰减深度超出 [0.0, 36.0] dB 范围",
        });
    }
    if ducking.hold_ms < MIN_DUCK_HOLD_MS || ducking.hold_ms > MAX_DUCK_HOLD_MS {
        return Err(LiveMonitorIemError::InvalidDuckingSpec {
            bus_id: bus_id.to_owned(),
            reason: "对讲闪避保持时间超出 [0.0, 5000.0] ms 范围",
        });
    }
    if ducking.release_ms < MIN_DUCK_RELEASE_MS || ducking.release_ms > MAX_DUCK_RELEASE_MS {
        return Err(LiveMonitorIemError::InvalidDuckingSpec {
            bus_id: bus_id.to_owned(),
            reason: "对讲闪避恢复时间超出 [10.0, 5000.0] ms 范围",
        });
    }
    Ok(())
}

pub fn validate_bus_spec(spec: &IemBusSpec) -> Result<(), LiveMonitorIemError> {
    require_non_empty("bus_id", &spec.bus_id)?;
    require_non_empty("performer_label", &spec.performer_label)?;
    require_gain_range(
        "master_trim_db",
        spec.master_trim_db,
        MIN_MASTER_TRIM_DB,
        MAX_MASTER_TRIM_DB,
    )?;
    validate_limiter_spec(&spec.bus_id, &spec.limiter)?;
    validate_exposure_spec(&spec.bus_id, &spec.exposure)?;
    validate_ducking_spec(&spec.bus_id, &spec.ducking)?;

    if spec.sends.is_empty() {
        return Err(LiveMonitorIemError::EmptySendList {
            bus_id: spec.bus_id.clone(),
        });
    }

    let mut seen_sources = BTreeMap::new();
    for send in &spec.sends {
        require_non_empty("send.source_id", &send.source_id)?;
        require_non_empty("send.label", &send.label)?;
        require_gain_range(
            "send.gain_db",
            send.gain_db,
            MIN_SEND_GAIN_DB,
            MAX_SEND_GAIN_DB,
        )?;
        require_finite("send.pan", send.pan)?;
        if send.pan < -1.0 || send.pan > 1.0 {
            return Err(LiveMonitorIemError::InvalidPan {
                source_id: send.source_id.clone(),
                pan: send.pan,
            });
        }
        if seen_sources.insert(send.source_id.clone(), ()).is_some() {
            return Err(LiveMonitorIemError::DuplicateSourceId {
                bus_id: spec.bus_id.clone(),
                source_id: send.source_id.clone(),
            });
        }
    }
    Ok(())
}

pub fn compute_limiter_gain_reduction_db(
    peak_db: f64,
    limiter: &HearingLimiterSpec,
) -> Result<f64, LiveMonitorIemError> {
    require_finite("peak_db", peak_db)?;
    validate_limiter_spec("limiter", limiter)?;
    let effective_limit = limiter.ceiling_db.min(limiter.true_peak_limit_db);
    if peak_db > effective_limit {
        Ok(peak_db - effective_limit)
    } else {
        Ok(0.0)
    }
}

pub fn evaluate_exposure_alert(
    exposure: &ExposureBudgetSpec,
    bus_id: &str,
) -> Result<(HearingAlertLevel, f64), LiveMonitorIemError> {
    validate_exposure_spec(bus_id, exposure)?;
    let ratio = exposure.accumulated_min / exposure.max_duration_min;
    if exposure.current_sustained_db >= exposure.trip_db || ratio >= 1.0 {
        return Ok((HearingAlertLevel::Muted, ratio));
    }
    if exposure.current_sustained_db >= exposure.warning_db || ratio >= 0.8 {
        return Ok((HearingAlertLevel::Warning, ratio));
    }
    Ok((HearingAlertLevel::Safe, ratio))
}

pub fn apply_talkback_ducking(
    gain_db: f64,
    is_talkback: bool,
    ducking: &TalkbackDuckingSpec,
    bus_id: &str,
) -> Result<f64, LiveMonitorIemError> {
    require_finite("gain_db", gain_db)?;
    validate_ducking_spec(bus_id, ducking)?;
    if ducking.enabled && ducking.active && !is_talkback {
        Ok(gain_db - ducking.duck_depth_db)
    } else {
        Ok(gain_db)
    }
}

pub fn process_stereo_frame(
    bus_id: &str,
    left: f64,
    right: f64,
    limiter: &HearingLimiterSpec,
) -> Result<StereoFrameResult, LiveMonitorIemError> {
    require_non_empty("bus_id", bus_id)?;
    validate_limiter_spec(bus_id, limiter)?;
    if !left.is_finite() || !right.is_finite() {
        return Err(LiveMonitorIemError::InvalidSampleFrame {
            bus_id: bus_id.to_owned(),
            left,
            right,
        });
    }
    let ceiling_linear = db_to_linear(limiter.ceiling_db.min(limiter.true_peak_limit_db));
    let left_abs = left.abs();
    let right_abs = right.abs();
    let peak = left_abs.max(right_abs);

    if limiter.stereo_linked {
        if peak > ceiling_linear && peak > 0.0 {
            let scale = ceiling_linear / peak;
            let reduction_db = linear_to_db(peak) - linear_to_db(ceiling_linear);
            return Ok(StereoFrameResult {
                left: left * scale,
                right: right * scale,
                gain_reduction_db: reduction_db.max(0.0),
                clamped: true,
            });
        }
        return Ok(StereoFrameResult {
            left,
            right,
            gain_reduction_db: 0.0,
            clamped: false,
        });
    }

    let left_scale = if left_abs > ceiling_linear && left_abs > 0.0 {
        ceiling_linear / left_abs
    } else {
        1.0
    };
    let right_scale = if right_abs > ceiling_linear && right_abs > 0.0 {
        ceiling_linear / right_abs
    } else {
        1.0
    };
    let clamped = left_scale < 1.0 || right_scale < 1.0;
    let reduction_db = if clamped {
        (linear_to_db(peak) - linear_to_db(ceiling_linear)).max(0.0)
    } else {
        0.0
    };

    Ok(StereoFrameResult {
        left: left * left_scale,
        right: right * right_scale,
        gain_reduction_db: reduction_db,
        clamped,
    })
}

fn pan_gains(pan: f64, mode: MonitorChannelMode) -> (f64, f64) {
    match mode {
        MonitorChannelMode::Mono | MonitorChannelMode::DualMono => {
            let unit = std::f64::consts::FRAC_1_SQRT_2;
            (unit, unit)
        }
        MonitorChannelMode::Stereo => {
            let norm = (pan + 1.0) * 0.5;
            let angle = norm * std::f64::consts::FRAC_PI_2;
            (angle.cos(), angle.sin())
        }
    }
}

pub fn compute_bus_mix_summary(
    spec: &IemBusSpec,
) -> Result<PerformerMixSummary, LiveMonitorIemError> {
    validate_bus_spec(spec)?;

    let solo_active = spec.sends.iter().any(|s| s.solo && !s.muted);
    let talkback_ducking_applied = spec.ducking.enabled && spec.ducking.active;
    let mut left_energy = 0.0;
    let mut right_energy = 0.0;
    let mut active_send_count = 0usize;

    for send in &spec.sends {
        if send.muted {
            continue;
        }
        if solo_active && !send.solo {
            continue;
        }
        active_send_count += 1;
        let effective_gain_db = apply_talkback_ducking(
            send.gain_db + spec.master_trim_db,
            send.is_talkback,
            &spec.ducking,
            &spec.bus_id,
        )?;
        let linear = db_to_linear(effective_gain_db);
        let (left_pan, right_pan) = pan_gains(send.pan, spec.channel_mode);
        let left_amp = linear * left_pan;
        let right_amp = linear * right_pan;
        left_energy += left_amp * left_amp;
        right_energy += right_amp * right_amp;
    }

    let (exposure_alert, exposure_ratio) = evaluate_exposure_alert(&spec.exposure, &spec.bus_id)?;
    let summed_left_db = linear_to_db(left_energy.sqrt());
    let summed_right_db = linear_to_db(right_energy.sqrt());
    let peak_db = summed_left_db.max(summed_right_db);
    let gain_reduction_db = compute_limiter_gain_reduction_db(peak_db, &spec.limiter)?;

    let (post_limiter_left_db, post_limiter_right_db, alert_level) =
        if exposure_alert == HearingAlertLevel::Muted {
            (SILENCE_FLOOR_DB, SILENCE_FLOOR_DB, HearingAlertLevel::Muted)
        } else {
            let post_l = if summed_left_db <= SILENCE_FLOOR_DB {
                SILENCE_FLOOR_DB
            } else {
                summed_left_db - gain_reduction_db
            };
            let post_r = if summed_right_db <= SILENCE_FLOOR_DB {
                SILENCE_FLOOR_DB
            } else {
                summed_right_db - gain_reduction_db
            };
            let level = if gain_reduction_db >= 6.0 {
                HearingAlertLevel::Critical
            } else if gain_reduction_db > 0.0 || exposure_alert == HearingAlertLevel::Warning {
                HearingAlertLevel::Warning
            } else {
                HearingAlertLevel::Safe
            };
            (post_l, post_r, level)
        };

    Ok(PerformerMixSummary {
        bus_id: spec.bus_id.clone(),
        performer_label: spec.performer_label.clone(),
        channel_mode: spec.channel_mode,
        active_send_count,
        solo_active,
        talkback_ducking_applied,
        summed_left_db,
        summed_right_db,
        post_limiter_left_db,
        post_limiter_right_db,
        gain_reduction_db,
        alert_level,
        exposure_ratio,
    })
}

fn fnv1a_update(mut hash: u64, bytes: &[u8]) -> u64 {
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

fn compute_rig_digest(summaries: &BTreeMap<String, PerformerMixSummary>) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    for (bus_id, s) in summaries {
        hash = fnv1a_update(hash, bus_id.as_bytes());
        hash = fnv1a_update(hash, &[s.channel_mode as u8, s.alert_level as u8]);
        hash = fnv1a_update(hash, &(s.active_send_count as u64).to_le_bytes());
        hash = fnv1a_update(hash, &s.post_limiter_left_db.to_bits().to_le_bytes());
        hash = fnv1a_update(hash, &s.post_limiter_right_db.to_bits().to_le_bytes());
        hash = fnv1a_update(hash, &s.gain_reduction_db.to_bits().to_le_bytes());
        hash = fnv1a_update(hash, &s.exposure_ratio.to_bits().to_le_bytes());
    }
    hash
}

pub fn build_monitor_rig_plan(specs: &[IemBusSpec]) -> Result<MonitorRigPlan, LiveMonitorIemError> {
    let mut bus_summaries = BTreeMap::new();
    let mut max_gain_reduction_db = 0.0_f64;
    let mut highest_alert = HearingAlertLevel::Safe;

    for spec in specs {
        let summary = compute_bus_mix_summary(spec)?;
        if summary.gain_reduction_db > max_gain_reduction_db {
            max_gain_reduction_db = summary.gain_reduction_db;
        }
        if summary.alert_level > highest_alert {
            highest_alert = summary.alert_level;
        }
        if bus_summaries.insert(spec.bus_id.clone(), summary).is_some() {
            return Err(LiveMonitorIemError::DuplicateBusId {
                bus_id: spec.bus_id.clone(),
            });
        }
    }

    let digest_fnv1a64 = compute_rig_digest(&bus_summaries);

    Ok(MonitorRigPlan {
        bus_summaries,
        max_gain_reduction_db,
        highest_alert,
        digest_fnv1a64,
    })
}

#[cfg(test)]
mod tests;
