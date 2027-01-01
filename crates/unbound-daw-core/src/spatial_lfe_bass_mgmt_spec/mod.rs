use std::collections::BTreeMap;
use std::f64::consts::PI;
use std::fmt;

#[cfg(test)]
mod tests;

const MIN_SAMPLE_RATE_HZ: f64 = 44_100.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_CROSSOVER_HZ: f64 = 40.0;
const MAX_CROSSOVER_HZ: f64 = 200.0;
const MIN_LFE_LPF_HZ: f64 = 80.0;
const MAX_LFE_LPF_HZ: f64 = 160.0;
const LFE_REF_BOOST_DB: f64 = 10.0;
const MAX_SUM_GAIN_DB: f64 = 12.0;
const MIN_SUM_GAIN_DB: f64 = -24.0;
const MIN_TRIM_DB: f64 = -18.0;
const MAX_TRIM_DB: f64 = 18.0;
const MIN_COMP_TOLERANCE_DB: f64 = 0.25;
const MAX_ALLOWED_DELAY_MS: f64 = 50.0;
const MIN_LINEAR_LEVEL: f64 = 1.0e-12;

#[derive(Debug, Clone, PartialEq)]
pub enum BassMgmtError {
    InvalidSampleRate(f64),
    InvalidCrossoverFrequency(f64),
    InvalidLfeLowpassFrequency(f64),
    CrossoverExceedsNyquist {
        cutoff_hz: f64,
        nyquist_hz: f64,
    },
    LfeLowpassBelowCrossover {
        lfe_lowpass_hz: f64,
        crossover_hz: f64,
    },
    ChannelCountMismatch {
        expected: usize,
        actual: usize,
    },
    DuplicateChannelRole(&'static str),
    MissingLfeChannel,
    InvalidChannelCutoff {
        role: &'static str,
        cutoff_hz: f64,
    },
    InvalidSumGainDb {
        role: &'static str,
        gain_db: f64,
    },
    InvalidTrimDb(f64),
    InvalidInBandGainDb(f64),
    InvalidDelayMs {
        delay_ms: f64,
        max_delay_ms: f64,
    },
    NonFiniteValue(&'static str),
    InvalidLinearAmplitude(f64),
    LfeChannelCannotRedirect,
    LfeGainCompensationOutOfRange {
        actual_db: f64,
        expected_db: f64,
    },
}

impl BassMgmtError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::InvalidSampleRate(rate) => {
                format!(
                    "采样率超出允许范围（{MIN_SAMPLE_RATE_HZ}..={MAX_SAMPLE_RATE_HZ} Hz）：当前为 {rate}"
                )
            }
            Self::InvalidCrossoverFrequency(hz) => {
                format!(
                    "分频截止频率超出允许范围（{MIN_CROSSOVER_HZ}..={MAX_CROSSOVER_HZ} Hz）：当前为 {hz}"
                )
            }
            Self::InvalidLfeLowpassFrequency(hz) => {
                format!(
                    "LFE 低通截止频率超出允许范围（{MIN_LFE_LPF_HZ}..={MAX_LFE_LPF_HZ} Hz）：当前为 {hz}"
                )
            }
            Self::CrossoverExceedsNyquist {
                cutoff_hz,
                nyquist_hz,
            } => {
                format!("截止频率 {cutoff_hz} Hz 超过或接近奈奎斯特频率 {nyquist_hz} Hz")
            }
            Self::LfeLowpassBelowCrossover {
                lfe_lowpass_hz,
                crossover_hz,
            } => {
                format!("LFE 低通频率 {lfe_lowpass_hz} Hz 不得低于主声道分频频率 {crossover_hz} Hz")
            }
            Self::ChannelCountMismatch { expected, actual } => {
                format!("声道路由数量与布局不匹配：期望 {expected} 个，实际 {actual} 个")
            }
            Self::DuplicateChannelRole(role) => {
                format!("声道路由中存在重复声道角色：{role}")
            }
            Self::MissingLfeChannel => {
                "当前声道布局缺少 LFE 超低音声道，无法执行低音管理".to_string()
            }
            Self::InvalidChannelCutoff { role, cutoff_hz } => {
                format!("声道 {role} 的分频频率 {cutoff_hz} Hz 超出有效范围")
            }
            Self::InvalidSumGainDb { role, gain_db } => {
                format!(
                    "声道 {role} 的汇聚增益 {gain_db} dB 超出允许范围（{MIN_SUM_GAIN_DB}..={MAX_SUM_GAIN_DB} dB）"
                )
            }
            Self::InvalidTrimDb(db) => {
                format!("LFE 微调增益 {db} dB 超出允许范围（{MIN_TRIM_DB}..={MAX_TRIM_DB} dB）")
            }
            Self::InvalidInBandGainDb(db) => {
                format!("LFE 带内监测增益 {db} dB 非法或超出安全范围")
            }
            Self::InvalidDelayMs {
                delay_ms,
                max_delay_ms,
            } => {
                format!("相位对齐延迟 {delay_ms} ms 超出上限 {max_delay_ms} ms")
            }
            Self::NonFiniteValue(field) => {
                format!("字段 {field} 包含非有限数值（NaN 或 Inf）")
            }
            Self::InvalidLinearAmplitude(val) => {
                format!("线性幅值 {val} 非法，必须为大于 0 的有限数值")
            }
            Self::LfeChannelCannotRedirect => "LFE 声道自身不得再次开启低音重定向".to_string(),
            Self::LfeGainCompensationOutOfRange {
                actual_db,
                expected_db,
            } => {
                format!(
                    "LFE +10dB 增益补偿校核未通过：实际补偿 {actual_db:.2} dB，期望 {expected_db:.2} dB"
                )
            }
        }
    }
}

impl fmt::Display for BassMgmtError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl std::error::Error for BassMgmtError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChannelRole {
    Left,
    Right,
    Center,
    Lfe,
    LeftSurround,
    RightSurround,
    LeftRear,
    RightRear,
    TopFrontLeft,
    TopFrontRight,
    TopRearLeft,
    TopRearRight,
}

impl ChannelRole {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Left => "左前置",
            Self::Right => "右前置",
            Self::Center => "中置",
            Self::Lfe => "超低音",
            Self::LeftSurround => "左环绕",
            Self::RightSurround => "右环绕",
            Self::LeftRear => "左后置",
            Self::RightRear => "右后置",
            Self::TopFrontLeft => "顶前左",
            Self::TopFrontRight => "顶前右",
            Self::TopRearLeft => "顶后左",
            Self::TopRearRight => "顶后右",
        }
    }

    pub fn is_lfe(self) -> bool {
        matches!(self, Self::Lfe)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpeakerLayout {
    Stereo20,
    Stereo21,
    Surround51,
    Surround71,
    Atmos514,
    Atmos714,
}

impl SpeakerLayout {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Stereo20 => "2.0 立体声",
            Self::Stereo21 => "2.1 立体声",
            Self::Surround51 => "5.1 环绕声",
            Self::Surround71 => "7.1 环绕声",
            Self::Atmos514 => "5.1.4 全景声",
            Self::Atmos714 => "7.1.4 全景声",
        }
    }

    pub fn channels(self) -> &'static [ChannelRole] {
        match self {
            Self::Stereo20 => &[ChannelRole::Left, ChannelRole::Right],
            Self::Stereo21 => &[ChannelRole::Left, ChannelRole::Right, ChannelRole::Lfe],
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
            Self::Atmos514 => &[
                ChannelRole::Left,
                ChannelRole::Right,
                ChannelRole::Center,
                ChannelRole::Lfe,
                ChannelRole::LeftSurround,
                ChannelRole::RightSurround,
                ChannelRole::TopFrontLeft,
                ChannelRole::TopFrontRight,
                ChannelRole::TopRearLeft,
                ChannelRole::TopRearRight,
            ],
            Self::Atmos714 => &[
                ChannelRole::Left,
                ChannelRole::Right,
                ChannelRole::Center,
                ChannelRole::Lfe,
                ChannelRole::LeftSurround,
                ChannelRole::RightSurround,
                ChannelRole::LeftRear,
                ChannelRole::RightRear,
                ChannelRole::TopFrontLeft,
                ChannelRole::TopFrontRight,
                ChannelRole::TopRearLeft,
                ChannelRole::TopRearRight,
            ],
        }
    }

    pub fn has_lfe(self) -> bool {
        self.channels().iter().any(|role| role.is_lfe())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CrossoverSlope {
    Lr12,
    Lr24,
    Lr48,
}

impl CrossoverSlope {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Lr12 => "Linkwitz-Riley 12 dB/oct",
            Self::Lr24 => "Linkwitz-Riley 24 dB/oct",
            Self::Lr48 => "Linkwitz-Riley 48 dB/oct",
        }
    }

    pub fn order(self) -> u8 {
        match self {
            Self::Lr12 => 2,
            Self::Lr24 => 4,
            Self::Lr48 => 8,
        }
    }

    pub fn allpass_sections(self) -> u8 {
        match self {
            Self::Lr12 => 1,
            Self::Lr24 => 2,
            Self::Lr48 => 4,
        }
    }

    pub fn phase_shift_at_fc_deg(self) -> f64 {
        match self {
            Self::Lr12 => 180.0,
            Self::Lr24 => 360.0,
            Self::Lr48 => 720.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LfeGainStandard {
    Bypass0Db,
    DolbyPlus10Db,
    CinemaPlus10DbScaled,
}

impl LfeGainStandard {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Bypass0Db => "直通 0 dB",
            Self::DolbyPlus10Db => "杜比标准 +10 dB 补偿",
            Self::CinemaPlus10DbScaled => "影院折算 +10 dB 补偿",
        }
    }

    pub fn target_compensation_db(self) -> f64 {
        match self {
            Self::Bypass0Db => 0.0,
            Self::DolbyPlus10Db | Self::CinemaPlus10DbScaled => LFE_REF_BOOST_DB,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChannelBassRoute {
    pub role: ChannelRole,
    pub crossover_enabled: bool,
    pub cutoff_hz: f64,
    pub redirect_to_lfe: bool,
    pub sum_gain_db: f64,
    pub highpass_active: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BassMgmtConfig {
    pub sample_rate_hz: f64,
    pub layout: SpeakerLayout,
    pub crossover_hz: f64,
    pub slope: CrossoverSlope,
    pub lfe_lowpass_hz: f64,
    pub lfe_gain_standard: LfeGainStandard,
    pub lfe_trim_db: f64,
    pub lfe_in_band_gain_db: f64,
    pub phase_align_enabled: bool,
    pub manual_delay_ms: f64,
    pub max_delay_ms: f64,
    pub invert_lfe_polarity: bool,
    pub routes: Vec<ChannelBassRoute>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LfeGainCheckResult {
    pub expected_boost_db: f64,
    pub actual_total_db: f64,
    pub deviation_db: f64,
    pub linear_multiplier: f64,
    pub compliant: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PhaseAlignmentPlan {
    pub enabled: bool,
    pub allpass_sections: u8,
    pub phase_shift_deg: f64,
    pub group_delay_ms: f64,
    pub manual_delay_ms: f64,
    pub total_delay_ms: f64,
    pub delay_samples: u64,
    pub invert_lfe_polarity: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RoutingEntry {
    pub role: ChannelRole,
    pub highpass_hz: Option<f64>,
    pub lowpass_to_lfe_hz: Option<f64>,
    pub sum_linear_gain: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RoutingPlan {
    pub layout: SpeakerLayout,
    pub entries: Vec<RoutingEntry>,
    pub redirected_count: usize,
    pub lfe_lowpass_hz: f64,
}

fn ensure_finite(value: f64, field: &'static str) -> Result<(), BassMgmtError> {
    if !value.is_finite() {
        return Err(BassMgmtError::NonFiniteValue(field));
    }
    Ok(())
}

pub fn db_to_linear(db: f64) -> Result<f64, BassMgmtError> {
    ensure_finite(db, "分贝增益")?;
    Ok(10.0_f64.powf(db / 20.0))
}

pub fn linear_to_db(linear: f64) -> Result<f64, BassMgmtError> {
    ensure_finite(linear, "线性幅值")?;
    if linear <= MIN_LINEAR_LEVEL {
        return Err(BassMgmtError::InvalidLinearAmplitude(linear));
    }
    Ok(20.0 * linear.log10())
}

pub fn default_config(
    layout: SpeakerLayout,
    sample_rate_hz: f64,
) -> Result<BassMgmtConfig, BassMgmtError> {
    ensure_finite(sample_rate_hz, "采样率")?;
    if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
        return Err(BassMgmtError::InvalidSampleRate(sample_rate_hz));
    }
    if !layout.has_lfe() {
        return Err(BassMgmtError::MissingLfeChannel);
    }
    let crossover_hz = 80.0;
    let lfe_lowpass_hz = 120.0;
    let mut routes = Vec::with_capacity(layout.channels().len());
    for &role in layout.channels() {
        let is_lfe = role.is_lfe();
        routes.push(ChannelBassRoute {
            role,
            crossover_enabled: !is_lfe,
            cutoff_hz: if is_lfe { lfe_lowpass_hz } else { crossover_hz },
            redirect_to_lfe: !is_lfe,
            sum_gain_db: 0.0,
            highpass_active: !is_lfe,
        });
    }
    Ok(BassMgmtConfig {
        sample_rate_hz,
        layout,
        crossover_hz,
        slope: CrossoverSlope::Lr24,
        lfe_lowpass_hz,
        lfe_gain_standard: LfeGainStandard::DolbyPlus10Db,
        lfe_trim_db: 0.0,
        lfe_in_band_gain_db: LFE_REF_BOOST_DB,
        phase_align_enabled: true,
        manual_delay_ms: 0.0,
        max_delay_ms: 25.0,
        invert_lfe_polarity: false,
        routes,
    })
}

pub fn validate_config(config: &BassMgmtConfig) -> Result<(), BassMgmtError> {
    ensure_finite(config.sample_rate_hz, "采样率")?;
    ensure_finite(config.crossover_hz, "分频截止频率")?;
    ensure_finite(config.lfe_lowpass_hz, "LFE 低通频率")?;
    ensure_finite(config.lfe_trim_db, "LFE 微调增益")?;
    ensure_finite(config.lfe_in_band_gain_db, "LFE 带内监测增益")?;
    ensure_finite(config.manual_delay_ms, "手动延迟")?;
    ensure_finite(config.max_delay_ms, "最大延迟")?;

    if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&config.sample_rate_hz) {
        return Err(BassMgmtError::InvalidSampleRate(config.sample_rate_hz));
    }
    if !config.layout.has_lfe() {
        return Err(BassMgmtError::MissingLfeChannel);
    }
    if !(MIN_CROSSOVER_HZ..=MAX_CROSSOVER_HZ).contains(&config.crossover_hz) {
        return Err(BassMgmtError::InvalidCrossoverFrequency(
            config.crossover_hz,
        ));
    }
    if !(MIN_LFE_LPF_HZ..=MAX_LFE_LPF_HZ).contains(&config.lfe_lowpass_hz) {
        return Err(BassMgmtError::InvalidLfeLowpassFrequency(
            config.lfe_lowpass_hz,
        ));
    }
    let nyquist_hz = config.sample_rate_hz * 0.5;
    if config.crossover_hz >= nyquist_hz * 0.45 {
        return Err(BassMgmtError::CrossoverExceedsNyquist {
            cutoff_hz: config.crossover_hz,
            nyquist_hz,
        });
    }
    if config.lfe_lowpass_hz < config.crossover_hz {
        return Err(BassMgmtError::LfeLowpassBelowCrossover {
            lfe_lowpass_hz: config.lfe_lowpass_hz,
            crossover_hz: config.crossover_hz,
        });
    }
    if !(MIN_TRIM_DB..=MAX_TRIM_DB).contains(&config.lfe_trim_db) {
        return Err(BassMgmtError::InvalidTrimDb(config.lfe_trim_db));
    }
    if !(-24.0..=24.0).contains(&config.lfe_in_band_gain_db) {
        return Err(BassMgmtError::InvalidInBandGainDb(
            config.lfe_in_band_gain_db,
        ));
    }
    if config.max_delay_ms <= 0.0 || config.max_delay_ms > MAX_ALLOWED_DELAY_MS {
        return Err(BassMgmtError::InvalidDelayMs {
            delay_ms: config.max_delay_ms,
            max_delay_ms: MAX_ALLOWED_DELAY_MS,
        });
    }
    if config.manual_delay_ms < 0.0 || config.manual_delay_ms > config.max_delay_ms {
        return Err(BassMgmtError::InvalidDelayMs {
            delay_ms: config.manual_delay_ms,
            max_delay_ms: config.max_delay_ms,
        });
    }
    let expected = config.layout.channels().len();
    if config.routes.len() != expected {
        return Err(BassMgmtError::ChannelCountMismatch {
            expected,
            actual: config.routes.len(),
        });
    }
    let mut seen: BTreeMap<ChannelRole, ()> = BTreeMap::new();
    for route in &config.routes {
        if seen.insert(route.role, ()).is_some() {
            return Err(BassMgmtError::DuplicateChannelRole(route.role.label_zh()));
        }
        ensure_finite(route.cutoff_hz, "声道分频频率")?;
        ensure_finite(route.sum_gain_db, "声道汇聚增益")?;
        if route.role.is_lfe() && route.redirect_to_lfe {
            return Err(BassMgmtError::LfeChannelCannotRedirect);
        }
        let max_cutoff = if route.role.is_lfe() {
            MAX_LFE_LPF_HZ
        } else {
            MAX_CROSSOVER_HZ
        };
        let min_cutoff = if route.role.is_lfe() {
            MIN_LFE_LPF_HZ
        } else {
            MIN_CROSSOVER_HZ
        };
        if !(min_cutoff..=max_cutoff).contains(&route.cutoff_hz) {
            return Err(BassMgmtError::InvalidChannelCutoff {
                role: route.role.label_zh(),
                cutoff_hz: route.cutoff_hz,
            });
        }
        if !(MIN_SUM_GAIN_DB..=MAX_SUM_GAIN_DB).contains(&route.sum_gain_db) {
            return Err(BassMgmtError::InvalidSumGainDb {
                role: route.role.label_zh(),
                gain_db: route.sum_gain_db,
            });
        }
    }
    Ok(())
}

pub fn check_lfe_gain_compensation(
    config: &BassMgmtConfig,
) -> Result<LfeGainCheckResult, BassMgmtError> {
    validate_config(config)?;
    let expected_boost_db = config.lfe_gain_standard.target_compensation_db();
    let actual_total_db = config.lfe_in_band_gain_db + config.lfe_trim_db;
    let deviation_db = actual_total_db - expected_boost_db;
    let compliant = deviation_db.abs() <= MIN_COMP_TOLERANCE_DB;
    let linear_multiplier = db_to_linear(actual_total_db)?;
    Ok(LfeGainCheckResult {
        expected_boost_db,
        actual_total_db,
        deviation_db,
        linear_multiplier,
        compliant,
    })
}

pub fn compute_allpass_group_delay_ms(
    cutoff_hz: f64,
    slope: CrossoverSlope,
) -> Result<f64, BassMgmtError> {
    ensure_finite(cutoff_hz, "全通分频频率")?;
    if !(MIN_CROSSOVER_HZ..=MAX_CROSSOVER_HZ).contains(&cutoff_hz) {
        return Err(BassMgmtError::InvalidCrossoverFrequency(cutoff_hz));
    }
    let omega = 2.0 * PI * cutoff_hz;
    let q_factor = std::f64::consts::FRAC_1_SQRT_2;
    let single_section_sec = 2.0 * q_factor / omega;
    let delay_ms = single_section_sec * f64::from(slope.allpass_sections()) * 1000.0;
    Ok(delay_ms)
}

pub fn compute_phase_alignment_plan(
    config: &BassMgmtConfig,
) -> Result<PhaseAlignmentPlan, BassMgmtError> {
    validate_config(config)?;
    let group_delay_ms = if config.phase_align_enabled {
        compute_allpass_group_delay_ms(config.crossover_hz, config.slope)?
    } else {
        0.0
    };
    let total_delay_ms = group_delay_ms + config.manual_delay_ms;
    if total_delay_ms > config.max_delay_ms {
        return Err(BassMgmtError::InvalidDelayMs {
            delay_ms: total_delay_ms,
            max_delay_ms: config.max_delay_ms,
        });
    }
    let delay_samples = (total_delay_ms * config.sample_rate_hz / 1000.0).round() as u64;
    Ok(PhaseAlignmentPlan {
        enabled: config.phase_align_enabled,
        allpass_sections: if config.phase_align_enabled {
            config.slope.allpass_sections()
        } else {
            0
        },
        phase_shift_deg: if config.phase_align_enabled {
            config.slope.phase_shift_at_fc_deg()
        } else {
            0.0
        },
        group_delay_ms,
        manual_delay_ms: config.manual_delay_ms,
        total_delay_ms,
        delay_samples,
        invert_lfe_polarity: config.invert_lfe_polarity,
    })
}

pub fn build_routing_matrix(config: &BassMgmtConfig) -> Result<RoutingPlan, BassMgmtError> {
    validate_config(config)?;
    let mut entries = Vec::with_capacity(config.routes.len());
    let mut redirected_count = 0usize;
    for route in &config.routes {
        let sum_linear_gain = db_to_linear(route.sum_gain_db)?;
        let (highpass_hz, lowpass_to_lfe_hz) = if route.role.is_lfe() {
            (None, Some(config.lfe_lowpass_hz))
        } else if route.crossover_enabled && route.redirect_to_lfe {
            redirected_count += 1;
            let hp = if route.highpass_active {
                Some(route.cutoff_hz)
            } else {
                None
            };
            (hp, Some(route.cutoff_hz))
        } else if route.highpass_active {
            (Some(route.cutoff_hz), None)
        } else {
            (None, None)
        };
        entries.push(RoutingEntry {
            role: route.role,
            highpass_hz,
            lowpass_to_lfe_hz,
            sum_linear_gain,
        });
    }
    Ok(RoutingPlan {
        layout: config.layout,
        entries,
        redirected_count,
        lfe_lowpass_hz: config.lfe_lowpass_hz,
    })
}

pub fn format_plan_summary_zh(
    routing: &RoutingPlan,
    gain: &LfeGainCheckResult,
    phase: &PhaseAlignmentPlan,
) -> String {
    let compliance = if gain.compliant { "合规" } else { "偏离" };
    let polarity = if phase.invert_lfe_polarity {
        "反相"
    } else {
        "正相"
    };
    format!(
        "布局={} 重定向声道={} LFE低通={:.1}Hz LFE补偿={:.2}dB({}) 全通节数={} 总延迟={:.3}ms({}采样) 极性={}",
        routing.layout.label_zh(),
        routing.redirected_count,
        routing.lfe_lowpass_hz,
        gain.actual_total_db,
        compliance,
        phase.allpass_sections,
        phase.total_delay_ms,
        phase.delay_samples,
        polarity,
    )
}
