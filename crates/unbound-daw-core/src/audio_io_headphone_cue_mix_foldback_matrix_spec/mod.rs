use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[cfg(test)]
mod tests;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CueBusId(pub u16);

impl CueBusId {
    pub fn new(raw: u16) -> Result<Self, FoldbackSpecError> {
        if raw == 0 || raw > 64 {
            return Err(FoldbackSpecError::InvalidBusId { raw });
        }
        Ok(Self(raw))
    }

    pub fn value(self) -> u16 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SourceChannelId(pub u16);

impl SourceChannelId {
    pub fn new(raw: u16) -> Result<Self, FoldbackSpecError> {
        if raw == 0 || raw > 512 {
            return Err(FoldbackSpecError::InvalidSourceId { raw });
        }
        Ok(Self(raw))
    }

    pub fn value(self) -> u16 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MusicianProfileId(pub u32);

impl MusicianProfileId {
    pub fn new(raw: u32) -> Result<Self, FoldbackSpecError> {
        if raw == 0 {
            return Err(FoldbackSpecError::InvalidProfileId { raw });
        }
        Ok(Self(raw))
    }

    pub fn value(self) -> u32 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PresetId(pub u32);

impl PresetId {
    pub fn new(raw: u32) -> Result<Self, FoldbackSpecError> {
        if raw == 0 {
            return Err(FoldbackSpecError::InvalidPresetId { raw });
        }
        Ok(Self(raw))
    }

    pub fn value(self) -> u32 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum HeadphoneImpedanceClass {
    InEarMonitor16Ohm,
    Low32Ohm,
    Studio80Ohm,
    Studio250Ohm,
    High600Ohm,
}

impl HeadphoneImpedanceClass {
    pub fn nominal_impedance_ohm(self) -> f64 {
        match self {
            Self::InEarMonitor16Ohm => 16.0,
            Self::Low32Ohm => 32.0,
            Self::Studio80Ohm => 80.0,
            Self::Studio250Ohm => 250.0,
            Self::High600Ohm => 600.0,
        }
    }

    pub fn sensitivity_db_spl_per_mw(self) -> f64 {
        match self {
            Self::InEarMonitor16Ohm => 112.0,
            Self::Low32Ohm => 104.0,
            Self::Studio80Ohm => 96.0,
            Self::Studio250Ohm => 96.0,
            Self::High600Ohm => 94.0,
        }
    }

    pub fn recommended_ceiling_dbfs(self) -> f64 {
        match self {
            Self::InEarMonitor16Ohm => -6.0,
            Self::Low32Ohm => -4.0,
            Self::Studio80Ohm => -2.0,
            Self::Studio250Ohm => -1.0,
            Self::High600Ohm => -0.5,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::InEarMonitor16Ohm => "16欧姆入耳监听",
            Self::Low32Ohm => "32欧姆低阻耳机",
            Self::Studio80Ohm => "80欧姆棚用耳机",
            Self::Studio250Ohm => "250欧姆参考耳机",
            Self::High600Ohm => "600欧姆高阻耳机",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CueBusChannelMode {
    Mono,
    Stereo,
    DualMono,
}

impl CueBusChannelMode {
    pub fn channel_count(self) -> usize {
        match self {
            Self::Mono => 1,
            Self::Stereo | Self::DualMono => 2,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Mono => "单声道",
            Self::Stereo => "立体声",
            Self::DualMono => "双单声道",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TapPoint {
    PreFaderPreEq,
    PreFaderPostEq,
    PreFaderPostDynamics,
    PostFader,
    DirectInputLowLatency,
}

impl TapPoint {
    pub fn base_latency_samples(self) -> u32 {
        match self {
            Self::DirectInputLowLatency => 8,
            Self::PreFaderPreEq => 32,
            Self::PreFaderPostEq => 64,
            Self::PreFaderPostDynamics => 128,
            Self::PostFader => 160,
        }
    }

    pub fn is_post_fader(self) -> bool {
        matches!(self, Self::PostFader)
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::PreFaderPreEq => "推子前均衡前",
            Self::PreFaderPostEq => "推子前均衡后",
            Self::PreFaderPostDynamics => "推子前动态后",
            Self::PostFader => "推子后",
            Self::DirectInputLowLatency => "直通低延迟输入",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PanLaw {
    EqualPowerMinus3dB,
    LinearMinus6dB,
    CenterMinus4Point5dB,
    HardLeftRight,
}

impl PanLaw {
    pub fn center_attenuation_db(self) -> f64 {
        match self {
            Self::EqualPowerMinus3dB => -3.0103,
            Self::LinearMinus6dB => -6.0206,
            Self::CenterMinus4Point5dB => -4.5,
            Self::HardLeftRight => 0.0,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::EqualPowerMinus3dB => "等功率(-3dB)",
            Self::LinearMinus6dB => "线性(-6dB)",
            Self::CenterMinus4Point5dB => "折中(-4.5dB)",
            Self::HardLeftRight => "硬左右",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LimiterMode {
    Off,
    PeakBrickwall,
    TruePeak4xOversampled,
    AcousticShockGuard,
}

impl LimiterMode {
    pub fn is_protective(self) -> bool {
        matches!(
            self,
            Self::PeakBrickwall | Self::TruePeak4xOversampled | Self::AcousticShockGuard
        )
    }

    pub fn lookahead_floor_ms(self) -> f64 {
        match self {
            Self::Off => 0.0,
            Self::PeakBrickwall => 0.5,
            Self::TruePeak4xOversampled => 1.5,
            Self::AcousticShockGuard => 2.0,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Off => "关闭",
            Self::PeakBrickwall => "峰值砖墙限幅",
            Self::TruePeak4xOversampled => "4倍过采样真峰值限幅",
            Self::AcousticShockGuard => "声学冲击防护限幅",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TalkbackDuckMode {
    None,
    SoftDuckMinus12dB,
    HardDuckMinus24dB,
    MuteProgram,
}

impl TalkbackDuckMode {
    pub fn attenuation_db(self) -> f64 {
        match self {
            Self::None => 0.0,
            Self::SoftDuckMinus12dB => -12.0,
            Self::HardDuckMinus24dB => -24.0,
            Self::MuteProgram => -120.0,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::None => "不闪避",
            Self::SoftDuckMinus12dB => "轻度闪避(-12dB)",
            Self::HardDuckMinus24dB => "重度闪避(-24dB)",
            Self::MuteProgram => "静音主节目",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SourceGroup {
    Vocal,
    Drum,
    Bass,
    Guitar,
    Keys,
    ClickTrack,
    GuideTrack,
    Talkback,
    Ambience,
    Stem,
}

impl SourceGroup {
    pub fn is_utility(self) -> bool {
        matches!(self, Self::ClickTrack | Self::GuideTrack | Self::Talkback)
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Vocal => "人声",
            Self::Drum => "鼓组",
            Self::Bass => "贝斯",
            Self::Guitar => "吉他",
            Self::Keys => "键盘",
            Self::ClickTrack => "节拍器",
            Self::GuideTrack => "引导轨",
            Self::Talkback => "对讲",
            Self::Ambience => "环境声",
            Self::Stem => "分轨编组",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum OutputHardwareRoute {
    MainHeadphoneOut(u8),
    LinePairOut { left: u16, right: u16 },
    NetworkPersonalMixer { node_id: u16, stream_slot: u8 },
    WirelessIemTransmitter { rack_id: u8, channel: u8 },
}

impl OutputHardwareRoute {
    pub fn validate(self) -> Result<(), FoldbackSpecError> {
        match self {
            Self::MainHeadphoneOut(index) => {
                if index == 0 || index > 16 {
                    return Err(FoldbackSpecError::InvalidHardwareRoute {
                        reason: format!("主耳机输出索引越界: {}", index),
                    });
                }
            }
            Self::LinePairOut { left, right } => {
                if left == 0 || right == 0 || left == right {
                    return Err(FoldbackSpecError::InvalidHardwareRoute {
                        reason: format!("线性输出对无效: 左={}, 右={}", left, right),
                    });
                }
            }
            Self::NetworkPersonalMixer {
                node_id,
                stream_slot,
            } => {
                if node_id == 0 || stream_slot == 0 || stream_slot > 32 {
                    return Err(FoldbackSpecError::InvalidHardwareRoute {
                        reason: format!(
                            "网络个人混音器路由无效: 节点={}, 槽位={}",
                            node_id, stream_slot
                        ),
                    });
                }
            }
            Self::WirelessIemTransmitter { rack_id, channel } => {
                if rack_id == 0 || channel == 0 || channel > 16 {
                    return Err(FoldbackSpecError::InvalidHardwareRoute {
                        reason: format!(
                            "无线耳返发射机路由无效: 机架={}, 通道={}",
                            rack_id, channel
                        ),
                    });
                }
            }
        }
        Ok(())
    }

    pub fn description_zh(self) -> String {
        match self {
            Self::MainHeadphoneOut(idx) => format!("主耳机输出 #{}", idx),
            Self::LinePairOut { left, right } => format!("线性输出对 {}-{}", left, right),
            Self::NetworkPersonalMixer {
                node_id,
                stream_slot,
            } => format!("网络个人混音器 节点{}-槽位{}", node_id, stream_slot),
            Self::WirelessIemTransmitter { rack_id, channel } => {
                format!("无线耳返 机架{}-通道{}", rack_id, channel)
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ExposureSeverity {
    Safe,
    Caution,
    Warning,
    Critical,
}

impl ExposureSeverity {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Safe => "安全",
            Self::Caution => "留意",
            Self::Warning => "警告",
            Self::Critical => "危急",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TalkbackState {
    Idle,
    EngagedToSelected,
    EngagedToAll,
    Latched,
    EmergencyCut,
}

impl TalkbackState {
    pub fn is_active(self) -> bool {
        matches!(
            self,
            Self::EngagedToSelected | Self::EngagedToAll | Self::Latched
        )
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Idle => "待机",
            Self::EngagedToSelected => "定向对讲中",
            Self::EngagedToAll => "全员对讲中",
            Self::Latched => "锁定对讲中",
            Self::EmergencyCut => "紧急切断",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FoldbackSpecError {
    InvalidBusId {
        raw: u16,
    },
    InvalidSourceId {
        raw: u16,
    },
    InvalidProfileId {
        raw: u32,
    },
    InvalidPresetId {
        raw: u32,
    },
    EmptyLabel {
        context: String,
    },
    BusNotFound {
        bus_id: CueBusId,
    },
    SourceNotFound {
        source_id: SourceChannelId,
    },
    SendNotFound {
        bus_id: CueBusId,
        source_id: SourceChannelId,
    },
    PresetNotFound {
        preset_id: PresetId,
    },
    DuplicateBus {
        bus_id: CueBusId,
    },
    DuplicateSource {
        source_id: SourceChannelId,
    },
    DuplicateHardwareRoute {
        route: String,
        first_bus: CueBusId,
        second_bus: CueBusId,
    },
    InvalidHardwareRoute {
        reason: String,
    },
    OutOfRangeParameter {
        name: String,
        value: String,
        range: String,
    },
    NonFiniteValue {
        name: String,
    },
    PersonalMixerLocked {
        bus_id: CueBusId,
    },
    SafetyViolation {
        bus_id: CueBusId,
        detail: String,
    },
    MaxSendsExceeded {
        bus_id: CueBusId,
        limit: usize,
    },
    InvalidStereoLink {
        source_id: SourceChannelId,
        detail: String,
    },
    SampleRateInvalid {
        sample_rate_hz: u32,
    },
}

impl fmt::Display for FoldbackSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidBusId { raw } => {
                write!(f, "返听总线编号无效: {}，有效范围为 1..=64", raw)
            }
            Self::InvalidSourceId { raw } => {
                write!(f, "输入源通道编号无效: {}，有效范围为 1..=512", raw)
            }
            Self::InvalidProfileId { raw } => {
                write!(f, "乐手档案编号无效: {}，必须大于 0", raw)
            }
            Self::InvalidPresetId { raw } => {
                write!(f, "快照预设编号无效: {}，必须大于 0", raw)
            }
            Self::EmptyLabel { context } => {
                write!(f, "{}标签不能为空", context)
            }
            Self::BusNotFound { bus_id } => {
                write!(f, "未找到返听总线 {}", bus_id.value())
            }
            Self::SourceNotFound { source_id } => {
                write!(f, "未找到输入源通道 {}", source_id.value())
            }
            Self::SendNotFound { bus_id, source_id } => {
                write!(
                    f,
                    "未找到总线 {} 到输入源 {} 的返听发送节点",
                    bus_id.value(),
                    source_id.value()
                )
            }
            Self::PresetNotFound { preset_id } => {
                write!(f, "未找到返听快照预设 {}", preset_id.value())
            }
            Self::DuplicateBus { bus_id } => {
                write!(f, "返听总线编号重复: {}", bus_id.value())
            }
            Self::DuplicateSource { source_id } => {
                write!(f, "输入源通道编号重复: {}", source_id.value())
            }
            Self::DuplicateHardwareRoute {
                route,
                first_bus,
                second_bus,
            } => {
                write!(
                    f,
                    "硬件输出路由冲突 ({}): 总线 {} 与总线 {}",
                    route,
                    first_bus.value(),
                    second_bus.value()
                )
            }
            Self::InvalidHardwareRoute { reason } => {
                write!(f, "硬件输出路由配置非法: {}", reason)
            }
            Self::OutOfRangeParameter { name, value, range } => {
                write!(f, "参数 {} 数值 {} 超出允许范围 {}", name, value, range)
            }
            Self::NonFiniteValue { name } => {
                write!(f, "参数 {} 包含非有限浮点数", name)
            }
            Self::PersonalMixerLocked { bus_id } => {
                write!(
                    f,
                    "总线 {} 的个人混音器已被录音师锁定，禁止修改",
                    bus_id.value()
                )
            }
            Self::SafetyViolation { bus_id, detail } => {
                write!(f, "总线 {} 触发听力安全违规: {}", bus_id.value(), detail)
            }
            Self::MaxSendsExceeded { bus_id, limit } => {
                write!(
                    f,
                    "总线 {} 的激活发送数量超过上限 {}",
                    bus_id.value(),
                    limit
                )
            }
            Self::InvalidStereoLink { source_id, detail } => {
                write!(
                    f,
                    "输入源 {} 的立体声联动配置无效: {}",
                    source_id.value(),
                    detail
                )
            }
            Self::SampleRateInvalid { sample_rate_hz } => {
                write!(
                    f,
                    "采样率 {} Hz 无效，仅支持 44100..=384000 Hz",
                    sample_rate_hz
                )
            }
        }
    }
}

pub fn safe_clamp_finite(value: f64, min: f64, max: f64, fallback: f64) -> f64 {
    if !value.is_finite() {
        return fallback;
    }
    if value < min {
        min
    } else if value > max {
        max
    } else {
        value
    }
}

pub fn check_finite_range(
    name: &str,
    value: f64,
    min: f64,
    max: f64,
) -> Result<(), FoldbackSpecError> {
    if !value.is_finite() {
        return Err(FoldbackSpecError::NonFiniteValue {
            name: name.to_string(),
        });
    }
    if value < min || value > max {
        return Err(FoldbackSpecError::OutOfRangeParameter {
            name: name.to_string(),
            value: format!("{:.3}", value),
            range: format!("[{:.3}, {:.3}]", min, max),
        });
    }
    Ok(())
}

pub fn db_to_linear(db: f64) -> f64 {
    if !db.is_finite() || db <= -120.0 {
        return 0.0;
    }
    10.0_f64.powf(db / 20.0)
}

pub fn linear_to_db(linear: f64) -> f64 {
    if !linear.is_finite() || linear <= 1.0e-6 {
        return -120.0;
    }
    20.0 * linear.log10()
}

pub fn compute_pan_gains(pan: f64, law: PanLaw) -> (f64, f64) {
    let p = safe_clamp_finite(pan, -1.0, 1.0, 0.0);
    let norm = (p + 1.0) * 0.5;
    match law {
        PanLaw::EqualPowerMinus3dB => {
            let angle = norm * std::f64::consts::FRAC_PI_2;
            (angle.cos(), angle.sin())
        }
        PanLaw::LinearMinus6dB => (1.0 - norm, norm),
        PanLaw::CenterMinus4Point5dB => {
            let angle = norm * std::f64::consts::FRAC_PI_2;
            let ep_l = angle.cos();
            let ep_r = angle.sin();
            let lin_l = 1.0 - norm;
            let lin_r = norm;
            (0.5 * (ep_l + lin_l), 0.5 * (ep_r + lin_r))
        }
        PanLaw::HardLeftRight => {
            if p < 0.0 {
                (1.0, 1.0 + p)
            } else {
                (1.0 - p, 1.0)
            }
        }
    }
}

pub fn calculate_peak_power_mw(vrms: f64, impedance_ohm: f64) -> f64 {
    if !vrms.is_finite() || !impedance_ohm.is_finite() || vrms <= 0.0 || impedance_ohm <= 0.0 {
        return 0.0;
    }
    ((vrms * vrms) / impedance_ohm) * 1000.0
}

pub fn estimate_spl_db(
    output_dbfs: f64,
    max_dac_vrms: f64,
    impedance: HeadphoneImpedanceClass,
    pad_db: f64,
) -> f64 {
    let effective_db = safe_clamp_finite(output_dbfs + pad_db, -120.0, 24.0, -120.0);
    let linear = db_to_linear(effective_db);
    let vrms = safe_clamp_finite(max_dac_vrms, 0.01, 20.0, 1.0) * linear;
    let power_mw = calculate_peak_power_mw(vrms, impedance.nominal_impedance_ohm());
    if power_mw <= 1.0e-9 {
        return 0.0;
    }
    let spl = impedance.sensitivity_db_spl_per_mw() + 10.0 * power_mw.log10();
    safe_clamp_finite(spl, 0.0, 150.0, 0.0)
}

pub fn compute_thermal_dose_percent(avg_spl_db: f64, duration_minutes: f64) -> f64 {
    if !avg_spl_db.is_finite() || !duration_minutes.is_finite() || duration_minutes <= 0.0 {
        return 0.0;
    }
    if avg_spl_db < 70.0 {
        return 0.0;
    }
    let exponent = (avg_spl_db - 85.0) / 3.0;
    let allowable_minutes = 480.0 / 2.0_f64.powf(exponent);
    if allowable_minutes <= 1.0e-6 {
        return 10000.0;
    }
    safe_clamp_finite(
        (duration_minutes / allowable_minutes) * 100.0,
        0.0,
        10000.0,
        0.0,
    )
}

pub fn compute_remaining_safe_minutes(avg_spl_db: f64, current_dose_percent: f64) -> f64 {
    if !avg_spl_db.is_finite() || !current_dose_percent.is_finite() {
        return 0.0;
    }
    if current_dose_percent >= 100.0 {
        return 0.0;
    }
    if avg_spl_db < 70.0 {
        return 480.0;
    }
    let exponent = (avg_spl_db - 85.0) / 3.0;
    let allowable_minutes = 480.0 / 2.0_f64.powf(exponent);
    let remaining_fraction = (100.0 - current_dose_percent.max(0.0)) / 100.0;
    safe_clamp_finite(allowable_minutes * remaining_fraction, 0.0, 4800.0, 0.0)
}

pub fn compute_limiter_gain_reduction_db(
    input_peak_dbfs: f64,
    ceiling_dbfs: f64,
    knee_db: f64,
    ratio: f64,
) -> f64 {
    if !input_peak_dbfs.is_finite() || !ceiling_dbfs.is_finite() {
        return 0.0;
    }
    let k = safe_clamp_finite(knee_db, 0.0, 12.0, 0.0);
    let r = safe_clamp_finite(ratio, 1.0, 1000.0, 20.0);
    let over = input_peak_dbfs - ceiling_dbfs;
    if k > 0.0 && over > -0.5 * k && over < 0.5 * k {
        let delta = over + 0.5 * k;
        let soft_over = (delta * delta) / (2.0 * k);
        let output_over = soft_over / r;
        (soft_over - output_over).max(0.0)
    } else if over >= 0.5 * k {
        let output_over = over / r;
        (over - output_over).max(0.0)
    } else {
        0.0
    }
}

pub fn compute_latency_ms(samples: u32, sample_rate_hz: u32) -> f64 {
    if sample_rate_hz == 0 {
        return 0.0;
    }
    (samples as f64 / sample_rate_hz as f64) * 1000.0
}

pub fn combine_rms_dbfs(levels_dbfs: &[f64]) -> f64 {
    let mut sum_sq = 0.0;
    for level in levels_dbfs {
        let lin = db_to_linear(*level);
        sum_sq += lin * lin;
    }
    if sum_sq <= 1.0e-12 {
        -120.0
    } else {
        linear_to_db(sum_sq.sqrt())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CueSourceChannel {
    pub id: SourceChannelId,
    pub label: String,
    pub group: SourceGroup,
    pub nominal_level_dbfs: f64,
    pub stereo_linked: bool,
    pub partner_channel_id: Option<SourceChannelId>,
    pub muted: bool,
    pub latency_compensation_samples: u32,
    pub is_safe_reference: bool,
}

impl CueSourceChannel {
    pub fn new(
        id: SourceChannelId,
        label: &str,
        group: SourceGroup,
    ) -> Result<Self, FoldbackSpecError> {
        let trimmed = label.trim();
        if trimmed.is_empty() {
            return Err(FoldbackSpecError::EmptyLabel {
                context: "输入源通道".to_string(),
            });
        }
        Ok(Self {
            id,
            label: trimmed.to_string(),
            group,
            nominal_level_dbfs: -18.0,
            stereo_linked: false,
            partner_channel_id: None,
            muted: false,
            latency_compensation_samples: 0,
            is_safe_reference: group.is_utility(),
        })
    }

    pub fn validate(&self) -> Result<(), FoldbackSpecError> {
        if self.label.trim().is_empty() {
            return Err(FoldbackSpecError::EmptyLabel {
                context: "输入源通道".to_string(),
            });
        }
        check_finite_range("标称电平", self.nominal_level_dbfs, -60.0, 0.0)?;
        if self.stereo_linked {
            match self.partner_channel_id {
                None => {
                    return Err(FoldbackSpecError::InvalidStereoLink {
                        source_id: self.id,
                        detail: "已开启立体声联动但未指定配对通道".to_string(),
                    });
                }
                Some(partner) if partner == self.id => {
                    return Err(FoldbackSpecError::InvalidStereoLink {
                        source_id: self.id,
                        detail: "立体声联动配对通道不能指向自身".to_string(),
                    });
                }
                Some(_) => {}
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SafetyLimiterConfig {
    pub mode: LimiterMode,
    pub ceiling_dbfs: f64,
    pub lookahead_ms: f64,
    pub attack_ms: f64,
    pub release_ms: f64,
    pub soft_knee_db: f64,
    pub ratio: f64,
    pub acoustic_shock_threshold_dbfs: f64,
    pub acoustic_shock_hold_ms: f64,
    pub dc_block_enabled: bool,
    pub subsonic_hp_hz: f64,
    pub auto_makeup_gain_db: f64,
}

impl SafetyLimiterConfig {
    pub fn default_for_impedance(impedance: HeadphoneImpedanceClass) -> Self {
        Self {
            mode: LimiterMode::AcousticShockGuard,
            ceiling_dbfs: impedance.recommended_ceiling_dbfs(),
            lookahead_ms: 2.0,
            attack_ms: 0.2,
            release_ms: 120.0,
            soft_knee_db: 1.5,
            ratio: 100.0,
            acoustic_shock_threshold_dbfs: -0.5,
            acoustic_shock_hold_ms: 500.0,
            dc_block_enabled: true,
            subsonic_hp_hz: 20.0,
            auto_makeup_gain_db: 0.0,
        }
    }

    pub fn validate(&self, bus_id: CueBusId) -> Result<(), FoldbackSpecError> {
        check_finite_range("限幅上限", self.ceiling_dbfs, -36.0, 0.0)?;
        check_finite_range("前瞻时间", self.lookahead_ms, 0.0, 10.0)?;
        check_finite_range("启动时间", self.attack_ms, 0.05, 50.0)?;
        check_finite_range("释放时间", self.release_ms, 10.0, 2000.0)?;
        check_finite_range("软拐点", self.soft_knee_db, 0.0, 12.0)?;
        check_finite_range("压缩比", self.ratio, 1.0, 1000.0)?;
        check_finite_range(
            "声学冲击阈值",
            self.acoustic_shock_threshold_dbfs,
            -24.0,
            0.0,
        )?;
        check_finite_range(
            "声学冲击保持时间",
            self.acoustic_shock_hold_ms,
            50.0,
            5000.0,
        )?;
        check_finite_range("次低频高通频率", self.subsonic_hp_hz, 5.0, 120.0)?;
        if !self.auto_makeup_gain_db.is_finite() || self.auto_makeup_gain_db > 0.0 {
            return Err(FoldbackSpecError::SafetyViolation {
                bus_id,
                detail: "返听安全限幅禁止启用正向自动补偿增益".to_string(),
            });
        }
        if self.mode.is_protective() && self.lookahead_ms < self.mode.lookahead_floor_ms() {
            return Err(FoldbackSpecError::SafetyViolation {
                bus_id,
                detail: format!(
                    "{}要求前瞻时间不低于 {:.1} ms",
                    self.mode.label_zh(),
                    self.mode.lookahead_floor_ms()
                ),
            });
        }
        Ok(())
    }

    pub fn evaluate_peak(
        &self,
        input_peak_dbfs: f64,
        max_dac_vrms: f64,
        impedance: HeadphoneImpedanceClass,
        pad_db: f64,
        exposure_minutes: f64,
    ) -> SafetyEvaluationReport {
        let mut warnings = Vec::new();
        let safe_input = safe_clamp_finite(input_peak_dbfs, -120.0, 24.0, -120.0);
        let acoustic_shock_triggered = self.mode == LimiterMode::AcousticShockGuard
            && safe_input >= self.acoustic_shock_threshold_dbfs;

        let effective_gr = if self.mode == LimiterMode::Off {
            0.0
        } else {
            let base_gr = compute_limiter_gain_reduction_db(
                safe_input,
                self.ceiling_dbfs,
                self.soft_knee_db,
                self.ratio,
            );
            if acoustic_shock_triggered {
                (base_gr + 12.0).max(safe_input - self.ceiling_dbfs + 6.0)
            } else {
                base_gr
            }
        };

        let peak_after_dbfs = (safe_input - effective_gr).min(if self.mode == LimiterMode::Off {
            24.0
        } else {
            self.ceiling_dbfs
        });
        let estimated_spl_db = estimate_spl_db(peak_after_dbfs, max_dac_vrms, impedance, pad_db);
        let thermal_dose_8h_percent =
            compute_thermal_dose_percent(estimated_spl_db, exposure_minutes);

        if self.mode == LimiterMode::Off {
            warnings.push("安全限幅器已关闭，存在突发声压伤耳风险".to_string());
        }
        if acoustic_shock_triggered {
            warnings.push("已触发声学冲击保护并执行瞬态深度衰减".to_string());
        }
        if estimated_spl_db >= 100.0 {
            warnings.push(format!(
                "估算声压级高达 {:.1} dB SPL，建议立即调低总电平或启用衰减垫",
                estimated_spl_db
            ));
        }
        if thermal_dose_8h_percent >= 80.0 {
            warnings.push(format!(
                "当前暴露剂量已达 {:.1}%，接近或超过每日安全阈值",
                thermal_dose_8h_percent
            ));
        }

        SafetyEvaluationReport {
            peak_before_dbfs: safe_input,
            peak_after_dbfs,
            gain_reduction_db: effective_gr,
            estimated_spl_db,
            acoustic_shock_triggered,
            thermal_dose_8h_percent,
            limiter_engaged: effective_gr > 0.01 || acoustic_shock_triggered,
            warnings,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SafetyEvaluationReport {
    pub peak_before_dbfs: f64,
    pub peak_after_dbfs: f64,
    pub gain_reduction_db: f64,
    pub estimated_spl_db: f64,
    pub acoustic_shock_triggered: bool,
    pub thermal_dose_8h_percent: f64,
    pub limiter_engaged: bool,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CueBusConfig {
    pub id: CueBusId,
    pub label: String,
    pub mode: CueBusChannelMode,
    pub master_gain_db: f64,
    pub pan_law: PanLaw,
    pub muted: bool,
    pub dimmed: bool,
    pub dim_attenuation_db: f64,
    pub output_route: OutputHardwareRoute,
    pub impedance_class: HeadphoneImpedanceClass,
    pub pad_db: f64,
    pub dac_max_vrms: f64,
    pub safety_limiter: SafetyLimiterConfig,
    pub talkback_duck_mode: TalkbackDuckMode,
    pub talkback_duck_release_ms: f64,
    pub max_permitted_spl_db: f64,
    pub max_active_sends: usize,
    pub stereo_width: f64,
    pub engineer_locked: bool,
    pub owner_profile_id: Option<MusicianProfileId>,
}

impl CueBusConfig {
    pub fn new(
        id: CueBusId,
        label: &str,
        output_route: OutputHardwareRoute,
        impedance_class: HeadphoneImpedanceClass,
    ) -> Result<Self, FoldbackSpecError> {
        let trimmed = label.trim();
        if trimmed.is_empty() {
            return Err(FoldbackSpecError::EmptyLabel {
                context: "返听总线".to_string(),
            });
        }
        output_route.validate()?;
        Ok(Self {
            id,
            label: trimmed.to_string(),
            mode: CueBusChannelMode::Stereo,
            master_gain_db: 0.0,
            pan_law: PanLaw::EqualPowerMinus3dB,
            muted: false,
            dimmed: false,
            dim_attenuation_db: -18.0,
            output_route,
            impedance_class,
            pad_db: 0.0,
            dac_max_vrms: 2.0,
            safety_limiter: SafetyLimiterConfig::default_for_impedance(impedance_class),
            talkback_duck_mode: TalkbackDuckMode::SoftDuckMinus12dB,
            talkback_duck_release_ms: 350.0,
            max_permitted_spl_db: 102.0,
            max_active_sends: 64,
            stereo_width: 1.0,
            engineer_locked: false,
            owner_profile_id: None,
        })
    }

    pub fn validate(&self) -> Result<(), FoldbackSpecError> {
        if self.label.trim().is_empty() {
            return Err(FoldbackSpecError::EmptyLabel {
                context: "返听总线".to_string(),
            });
        }
        self.output_route.validate()?;
        check_finite_range("主输出增益", self.master_gain_db, -120.0, 12.0)?;
        check_finite_range("减弱衰减量", self.dim_attenuation_db, -60.0, 0.0)?;
        check_finite_range("硬件衰减垫", self.pad_db, -30.0, 0.0)?;
        check_finite_range("数模最大电压", self.dac_max_vrms, 0.1, 16.0)?;
        check_finite_range(
            "对讲闪避释放时间",
            self.talkback_duck_release_ms,
            50.0,
            3000.0,
        )?;
        check_finite_range("允许最大声压级", self.max_permitted_spl_db, 75.0, 115.0)?;
        check_finite_range("立体声宽度", self.stereo_width, 0.0, 2.0)?;
        if self.max_active_sends == 0 || self.max_active_sends > 512 {
            return Err(FoldbackSpecError::OutOfRangeParameter {
                name: "最大激活发送数".to_string(),
                value: self.max_active_sends.to_string(),
                range: "[1, 512]".to_string(),
            });
        }
        self.safety_limiter.validate(self.id)?;
        Ok(())
    }

    pub fn effective_master_gain_db(&self, talkback_active: bool) -> f64 {
        if self.muted {
            return -120.0;
        }
        let mut gain = self.master_gain_db + self.pad_db;
        if self.dimmed {
            gain += self.dim_attenuation_db;
        }
        if talkback_active {
            gain += self.talkback_duck_mode.attenuation_db();
        }
        safe_clamp_finite(gain, -120.0, 12.0, -120.0)
    }

    pub fn max_output_spl_db(&self) -> f64 {
        let ceiling = if self.safety_limiter.mode == LimiterMode::Off {
            0.0
        } else {
            self.safety_limiter.ceiling_dbfs
        };
        estimate_spl_db(
            ceiling,
            self.dac_max_vrms,
            self.impedance_class,
            self.pad_db,
        )
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MatrixSendNode {
    pub bus_id: CueBusId,
    pub source_id: SourceChannelId,
    pub gain_db: f64,
    pub pan: f64,
    pub enabled: bool,
    pub muted: bool,
    pub solo_in_cue: bool,
    pub phase_invert: bool,
    pub tap_point: TapPoint,
    pub high_pass_hz: f64,
    pub send_delay_samples: u32,
    pub talkback_priority_bypass: bool,
}

impl MatrixSendNode {
    pub fn new(bus_id: CueBusId, source_id: SourceChannelId) -> Self {
        Self {
            bus_id,
            source_id,
            gain_db: -6.0,
            pan: 0.0,
            enabled: true,
            muted: false,
            solo_in_cue: false,
            phase_invert: false,
            tap_point: TapPoint::PreFaderPostEq,
            high_pass_hz: 20.0,
            send_delay_samples: 0,
            talkback_priority_bypass: false,
        }
    }

    pub fn validate(&self) -> Result<(), FoldbackSpecError> {
        check_finite_range("发送增益", self.gain_db, -120.0, 12.0)?;
        check_finite_range("发送声像", self.pan, -1.0, 1.0)?;
        check_finite_range("高通滤波频率", self.high_pass_hz, 20.0, 1000.0)?;
        if self.send_delay_samples > 48000 {
            return Err(FoldbackSpecError::OutOfRangeParameter {
                name: "发送延迟采样数".to_string(),
                value: self.send_delay_samples.to_string(),
                range: "[0, 48000]".to_string(),
            });
        }
        Ok(())
    }

    pub fn effective_stereo_gains(
        &self,
        bus: &CueBusConfig,
        source_muted: bool,
        bus_has_solo: bool,
        talkback_active: bool,
    ) -> (f64, f64) {
        if !self.enabled || self.muted || source_muted || bus.muted {
            return (0.0, 0.0);
        }
        if bus_has_solo && !self.solo_in_cue && !self.talkback_priority_bypass {
            return (0.0, 0.0);
        }
        let apply_duck = talkback_active && !self.talkback_priority_bypass;
        let master_db = bus.effective_master_gain_db(apply_duck);
        let total_db = safe_clamp_finite(self.gain_db + master_db, -120.0, 24.0, -120.0);
        let base_lin = db_to_linear(total_db);
        let polarity = if self.phase_invert { -1.0 } else { 1.0 };

        let (pan_l, pan_r) = match bus.mode {
            CueBusChannelMode::Mono | CueBusChannelMode::DualMono => {
                let center = db_to_linear(bus.pan_law.center_attenuation_db());
                (center, center)
            }
            CueBusChannelMode::Stereo => {
                let scaled_pan = safe_clamp_finite(self.pan * bus.stereo_width, -1.0, 1.0, 0.0);
                compute_pan_gains(scaled_pan, bus.pan_law)
            }
        };

        (base_lin * pan_l * polarity, base_lin * pan_r * polarity)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PersonalMixerView {
    pub bus_id: CueBusId,
    pub profile_id: MusicianProfileId,
    pub display_name: String,
    pub assigned_self_sources: BTreeSet<SourceChannelId>,
    pub group_trims_db: BTreeMap<SourceGroup, f64>,
    pub more_me_bias_db: f64,
    pub ambience_comfort_db: f64,
    pub click_boost_db: f64,
    pub tone_low_tilt_db: f64,
    pub tone_high_tilt_db: f64,
    pub master_trim_db: f64,
    pub locked_by_engineer: bool,
    pub revision: u64,
}

impl PersonalMixerView {
    pub fn new(
        bus_id: CueBusId,
        profile_id: MusicianProfileId,
        display_name: &str,
    ) -> Result<Self, FoldbackSpecError> {
        let trimmed = display_name.trim();
        if trimmed.is_empty() {
            return Err(FoldbackSpecError::EmptyLabel {
                context: "个人混音器".to_string(),
            });
        }
        Ok(Self {
            bus_id,
            profile_id,
            display_name: trimmed.to_string(),
            assigned_self_sources: BTreeSet::new(),
            group_trims_db: BTreeMap::new(),
            more_me_bias_db: 0.0,
            ambience_comfort_db: -18.0,
            click_boost_db: 0.0,
            tone_low_tilt_db: 0.0,
            tone_high_tilt_db: 0.0,
            master_trim_db: 0.0,
            locked_by_engineer: false,
            revision: 1,
        })
    }

    pub fn validate(&self) -> Result<(), FoldbackSpecError> {
        check_finite_range("自我增益偏置", self.more_me_bias_db, -12.0, 12.0)?;
        check_finite_range("舒适环境声电平", self.ambience_comfort_db, -60.0, 6.0)?;
        check_finite_range("节拍器增强", self.click_boost_db, -24.0, 12.0)?;
        check_finite_range("低频倾斜均衡", self.tone_low_tilt_db, -9.0, 9.0)?;
        check_finite_range("高频倾斜均衡", self.tone_high_tilt_db, -9.0, 9.0)?;
        check_finite_range("个人主微调", self.master_trim_db, -24.0, 6.0)?;
        for (group, trim) in &self.group_trims_db {
            check_finite_range(group.label_zh(), *trim, -24.0, 12.0)?;
        }
        Ok(())
    }

    pub fn set_more_me(&mut self, bias_db: f64) -> Result<(), FoldbackSpecError> {
        if self.locked_by_engineer {
            return Err(FoldbackSpecError::PersonalMixerLocked {
                bus_id: self.bus_id,
            });
        }
        check_finite_range("自我增益偏置", bias_db, -12.0, 12.0)?;
        self.more_me_bias_db = bias_db;
        self.revision += 1;
        Ok(())
    }

    pub fn set_group_trim(
        &mut self,
        group: SourceGroup,
        trim_db: f64,
    ) -> Result<(), FoldbackSpecError> {
        if self.locked_by_engineer {
            return Err(FoldbackSpecError::PersonalMixerLocked {
                bus_id: self.bus_id,
            });
        }
        check_finite_range(group.label_zh(), trim_db, -24.0, 12.0)?;
        self.group_trims_db.insert(group, trim_db);
        self.revision += 1;
        Ok(())
    }

    pub fn compute_relative_offset_db(&self, source: &CueSourceChannel) -> f64 {
        let mut offset = self
            .group_trims_db
            .get(&source.group)
            .copied()
            .unwrap_or(0.0);
        if self.assigned_self_sources.contains(&source.id) {
            offset += self.more_me_bias_db;
        } else if !source.group.is_utility() && self.more_me_bias_db > 0.0 {
            offset -= self.more_me_bias_db * 0.35;
        }
        if source.group == SourceGroup::ClickTrack {
            offset += self.click_boost_db;
        }
        if source.group == SourceGroup::Ambience {
            offset += self.ambience_comfort_db + 18.0;
        }
        safe_clamp_finite(offset + self.master_trim_db, -60.0, 18.0, 0.0)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TalkbackController {
    pub state: TalkbackState,
    pub mic_source_id: Option<SourceChannelId>,
    pub target_buses: BTreeSet<CueBusId>,
    pub slate_enabled: bool,
    pub latch_enabled: bool,
    pub last_transition_ms: u64,
}

impl TalkbackController {
    pub fn new(mic_source_id: Option<SourceChannelId>) -> Self {
        Self {
            state: TalkbackState::Idle,
            mic_source_id,
            target_buses: BTreeSet::new(),
            slate_enabled: false,
            latch_enabled: false,
            last_transition_ms: 0,
        }
    }

    pub fn engage_selected(&mut self, buses: BTreeSet<CueBusId>, now_ms: u64) {
        self.target_buses = buses;
        self.state = if self.target_buses.is_empty() {
            TalkbackState::Idle
        } else if self.latch_enabled {
            TalkbackState::Latched
        } else {
            TalkbackState::EngagedToSelected
        };
        self.last_transition_ms = now_ms;
    }

    pub fn engage_all(&mut self, all_buses: BTreeSet<CueBusId>, now_ms: u64) {
        self.target_buses = all_buses;
        self.state = if self.target_buses.is_empty() {
            TalkbackState::Idle
        } else if self.latch_enabled {
            TalkbackState::Latched
        } else {
            TalkbackState::EngagedToAll
        };
        self.last_transition_ms = now_ms;
    }

    pub fn release(&mut self, now_ms: u64) {
        self.state = TalkbackState::Idle;
        self.target_buses.clear();
        self.last_transition_ms = now_ms;
    }

    pub fn trigger_emergency_cut(&mut self, now_ms: u64) {
        self.state = TalkbackState::EmergencyCut;
        self.last_transition_ms = now_ms;
    }

    pub fn is_bus_receiving_talkback(&self, bus_id: CueBusId) -> bool {
        self.state.is_active() && self.target_buses.contains(&bus_id)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ExposureSegment {
    pub avg_spl_db: f64,
    pub duration_minutes: f64,
    pub timestamp_ms: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HearingExposureTracker {
    pub bus_id: CueBusId,
    pub segments: Vec<ExposureSegment>,
    pub cumulative_dose_percent: f64,
    pub peak_spl_recorded_db: f64,
}

impl HearingExposureTracker {
    pub fn new(bus_id: CueBusId) -> Self {
        Self {
            bus_id,
            segments: Vec::new(),
            cumulative_dose_percent: 0.0,
            peak_spl_recorded_db: 0.0,
        }
    }

    pub fn record_segment(
        &mut self,
        avg_spl_db: f64,
        duration_minutes: f64,
        timestamp_ms: u64,
    ) -> Result<ExposureSeverity, FoldbackSpecError> {
        check_finite_range("平均声压级", avg_spl_db, 0.0, 150.0)?;
        check_finite_range("暴露时长", duration_minutes, 0.0, 1440.0)?;
        let seg_dose = compute_thermal_dose_percent(avg_spl_db, duration_minutes);
        self.segments.push(ExposureSegment {
            avg_spl_db,
            duration_minutes,
            timestamp_ms,
        });
        self.cumulative_dose_percent = safe_clamp_finite(
            self.cumulative_dose_percent + seg_dose,
            0.0,
            10000.0,
            self.cumulative_dose_percent,
        );
        if avg_spl_db > self.peak_spl_recorded_db {
            self.peak_spl_recorded_db = avg_spl_db;
        }
        Ok(self.severity())
    }

    pub fn severity(&self) -> ExposureSeverity {
        if self.cumulative_dose_percent >= 100.0 {
            ExposureSeverity::Critical
        } else if self.cumulative_dose_percent >= 80.0 {
            ExposureSeverity::Warning
        } else if self.cumulative_dose_percent >= 50.0 {
            ExposureSeverity::Caution
        } else {
            ExposureSeverity::Safe
        }
    }

    pub fn total_minutes(&self) -> f64 {
        self.segments.iter().map(|s| s.duration_minutes).sum()
    }

    pub fn remaining_safe_minutes_at(&self, projected_spl_db: f64) -> f64 {
        compute_remaining_safe_minutes(projected_spl_db, self.cumulative_dose_percent)
    }

    pub fn reset(&mut self) {
        self.segments.clear();
        self.cumulative_dose_percent = 0.0;
        self.peak_spl_recorded_db = 0.0;
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CueBusMeterSnapshot {
    pub bus_id: CueBusId,
    pub rms_l_dbfs: f64,
    pub rms_r_dbfs: f64,
    pub peak_l_dbfs: f64,
    pub peak_r_dbfs: f64,
    pub true_peak_dbfs: f64,
    pub gr_db: f64,
    pub correlation: f64,
    pub latency_samples: u32,
    pub active_send_count: usize,
    pub timestamp_ms: u64,
}

impl CueBusMeterSnapshot {
    pub fn validate(&self) -> Result<(), FoldbackSpecError> {
        check_finite_range("左声道均方根电平", self.rms_l_dbfs, -120.0, 24.0)?;
        check_finite_range("右声道均方根电平", self.rms_r_dbfs, -120.0, 24.0)?;
        check_finite_range("左声道峰值电平", self.peak_l_dbfs, -120.0, 24.0)?;
        check_finite_range("右声道峰值电平", self.peak_r_dbfs, -120.0, 24.0)?;
        check_finite_range("真峰值电平", self.true_peak_dbfs, -120.0, 24.0)?;
        check_finite_range("增益衰减量", self.gr_db, 0.0, 60.0)?;
        check_finite_range("相位相关性", self.correlation, -1.0, 1.0)?;
        Ok(())
    }

    pub fn max_peak_dbfs(&self) -> f64 {
        self.peak_l_dbfs
            .max(self.peak_r_dbfs)
            .max(self.true_peak_dbfs)
    }

    pub fn is_phase_risky(&self) -> bool {
        self.correlation < 0.0
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LatencyAlignmentReport {
    pub bus_id: CueBusId,
    pub sample_rate_hz: u32,
    pub max_path_samples: u32,
    pub max_path_ms: f64,
    pub padding_by_source: BTreeMap<SourceChannelId, u32>,
    pub exceeds_iem_threshold: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CueSnapshot {
    pub id: PresetId,
    pub label: String,
    pub revision: u64,
    pub buses: BTreeMap<CueBusId, CueBusConfig>,
    pub sends: BTreeMap<(CueBusId, SourceChannelId), MatrixSendNode>,
    pub personal_mixers: BTreeMap<CueBusId, PersonalMixerView>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SendDelta {
    pub bus_id: CueBusId,
    pub source_id: SourceChannelId,
    pub gain_delta_db: f64,
    pub pan_delta: f64,
    pub mute_changed: bool,
    pub tap_changed: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SnapshotDiff {
    pub from_id: PresetId,
    pub to_id: PresetId,
    pub added_buses: BTreeSet<CueBusId>,
    pub removed_buses: BTreeSet<CueBusId>,
    pub master_gain_deltas_db: BTreeMap<CueBusId, f64>,
    pub limiter_changed_buses: BTreeSet<CueBusId>,
    pub send_deltas: Vec<SendDelta>,
}

impl SnapshotDiff {
    pub fn is_empty(&self) -> bool {
        self.added_buses.is_empty()
            && self.removed_buses.is_empty()
            && self.master_gain_deltas_db.is_empty()
            && self.limiter_changed_buses.is_empty()
            && self.send_deltas.is_empty()
    }

    pub fn summary_zh(&self) -> String {
        format!(
            "快照差异 {}->{}: 新增总线{}, 移除总线{}, 主电平变动{}, 限幅变动{}, 发送节点变动{}",
            self.from_id.value(),
            self.to_id.value(),
            self.added_buses.len(),
            self.removed_buses.len(),
            self.master_gain_deltas_db.len(),
            self.limiter_changed_buses.len(),
            self.send_deltas.len()
        )
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct FoldbackAuditReport {
    pub bus_count: usize,
    pub source_count: usize,
    pub send_count: usize,
    pub unprotected_buses: BTreeSet<CueBusId>,
    pub high_spl_buses: BTreeSet<CueBusId>,
    pub locked_mixers: BTreeSet<CueBusId>,
    pub critical_exposure_buses: BTreeSet<CueBusId>,
    pub issues_zh: Vec<String>,
}

impl FoldbackAuditReport {
    pub fn is_clean(&self) -> bool {
        self.unprotected_buses.is_empty()
            && self.high_spl_buses.is_empty()
            && self.critical_exposure_buses.is_empty()
            && self.issues_zh.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct FoldbackMatrixSpec {
    pub sample_rate_hz: u32,
    pub sources: BTreeMap<SourceChannelId, CueSourceChannel>,
    pub buses: BTreeMap<CueBusId, CueBusConfig>,
    pub sends: BTreeMap<(CueBusId, SourceChannelId), MatrixSendNode>,
    pub personal_mixers: BTreeMap<CueBusId, PersonalMixerView>,
    pub talkback: TalkbackController,
    pub exposure_trackers: BTreeMap<CueBusId, HearingExposureTracker>,
    pub snapshots: BTreeMap<PresetId, CueSnapshot>,
    pub revision: u64,
}

impl FoldbackMatrixSpec {
    pub fn new(sample_rate_hz: u32) -> Result<Self, FoldbackSpecError> {
        if !(44100..=384000).contains(&sample_rate_hz) {
            return Err(FoldbackSpecError::SampleRateInvalid { sample_rate_hz });
        }
        Ok(Self {
            sample_rate_hz,
            sources: BTreeMap::new(),
            buses: BTreeMap::new(),
            sends: BTreeMap::new(),
            personal_mixers: BTreeMap::new(),
            talkback: TalkbackController::new(None),
            exposure_trackers: BTreeMap::new(),
            snapshots: BTreeMap::new(),
            revision: 1,
        })
    }

    pub fn add_source(&mut self, source: CueSourceChannel) -> Result<(), FoldbackSpecError> {
        source.validate()?;
        if self.sources.contains_key(&source.id) {
            return Err(FoldbackSpecError::DuplicateSource {
                source_id: source.id,
            });
        }
        self.sources.insert(source.id, source);
        self.revision += 1;
        Ok(())
    }

    pub fn add_bus(&mut self, bus: CueBusConfig) -> Result<(), FoldbackSpecError> {
        bus.validate()?;
        if self.buses.contains_key(&bus.id) {
            return Err(FoldbackSpecError::DuplicateBus { bus_id: bus.id });
        }
        for existing in self.buses.values() {
            if existing.output_route == bus.output_route {
                return Err(FoldbackSpecError::DuplicateHardwareRoute {
                    route: bus.output_route.description_zh(),
                    first_bus: existing.id,
                    second_bus: bus.id,
                });
            }
        }
        let id = bus.id;
        self.buses.insert(id, bus);
        self.exposure_trackers
            .entry(id)
            .or_insert_with(|| HearingExposureTracker::new(id));
        self.revision += 1;
        Ok(())
    }

    pub fn upsert_send(&mut self, send: MatrixSendNode) -> Result<(), FoldbackSpecError> {
        send.validate()?;
        let bus = self
            .buses
            .get(&send.bus_id)
            .ok_or(FoldbackSpecError::BusNotFound {
                bus_id: send.bus_id,
            })?;
        if !self.sources.contains_key(&send.source_id) {
            return Err(FoldbackSpecError::SourceNotFound {
                source_id: send.source_id,
            });
        }
        let key = (send.bus_id, send.source_id);
        let is_new = !self.sends.contains_key(&key);
        if is_new && send.enabled {
            let active_count = self.active_send_count(send.bus_id);
            if active_count >= bus.max_active_sends {
                return Err(FoldbackSpecError::MaxSendsExceeded {
                    bus_id: send.bus_id,
                    limit: bus.max_active_sends,
                });
            }
        }
        self.sends.insert(key, send);
        self.revision += 1;
        Ok(())
    }

    pub fn remove_send(
        &mut self,
        bus_id: CueBusId,
        source_id: SourceChannelId,
    ) -> Result<MatrixSendNode, FoldbackSpecError> {
        let removed = self
            .sends
            .remove(&(bus_id, source_id))
            .ok_or(FoldbackSpecError::SendNotFound { bus_id, source_id })?;
        self.revision += 1;
        Ok(removed)
    }

    pub fn attach_personal_mixer(
        &mut self,
        mixer: PersonalMixerView,
    ) -> Result<(), FoldbackSpecError> {
        mixer.validate()?;
        let bus = self
            .buses
            .get_mut(&mixer.bus_id)
            .ok_or(FoldbackSpecError::BusNotFound {
                bus_id: mixer.bus_id,
            })?;
        for src_id in &mixer.assigned_self_sources {
            if !self.sources.contains_key(src_id) {
                return Err(FoldbackSpecError::SourceNotFound { source_id: *src_id });
            }
        }
        bus.owner_profile_id = Some(mixer.profile_id);
        self.personal_mixers.insert(mixer.bus_id, mixer);
        self.revision += 1;
        Ok(())
    }

    pub fn set_engineer_lock(
        &mut self,
        bus_id: CueBusId,
        locked: bool,
    ) -> Result<(), FoldbackSpecError> {
        let bus = self
            .buses
            .get_mut(&bus_id)
            .ok_or(FoldbackSpecError::BusNotFound { bus_id })?;
        bus.engineer_locked = locked;
        if let Some(mixer) = self.personal_mixers.get_mut(&bus_id) {
            mixer.locked_by_engineer = locked;
            mixer.revision += 1;
        }
        self.revision += 1;
        Ok(())
    }

    pub fn apply_personal_more_me(
        &mut self,
        bus_id: CueBusId,
        bias_db: f64,
    ) -> Result<usize, FoldbackSpecError> {
        let bus = self
            .buses
            .get(&bus_id)
            .ok_or(FoldbackSpecError::BusNotFound { bus_id })?;
        if bus.engineer_locked {
            return Err(FoldbackSpecError::PersonalMixerLocked { bus_id });
        }
        let mixer = self
            .personal_mixers
            .get_mut(&bus_id)
            .ok_or(FoldbackSpecError::BusNotFound { bus_id })?;
        let previous = mixer.more_me_bias_db;
        mixer.set_more_me(bias_db)?;
        let delta = bias_db - previous;
        let self_sources = mixer.assigned_self_sources.clone();

        let mut updated = 0usize;
        for ((b_id, s_id), send) in &mut self.sends {
            if *b_id != bus_id {
                continue;
            }
            if let Some(src) = self.sources.get(s_id) {
                if self_sources.contains(s_id) {
                    send.gain_db =
                        safe_clamp_finite(send.gain_db + delta, -120.0, 12.0, send.gain_db);
                    updated += 1;
                } else if !src.group.is_utility() {
                    send.gain_db =
                        safe_clamp_finite(send.gain_db - delta * 0.35, -120.0, 12.0, send.gain_db);
                    updated += 1;
                }
            }
        }
        self.revision += 1;
        Ok(updated)
    }

    pub fn emergency_mute_all(&mut self, now_ms: u64) {
        for bus in self.buses.values_mut() {
            bus.muted = true;
        }
        self.talkback.trigger_emergency_cut(now_ms);
        self.revision += 1;
    }

    pub fn unmute_all_buses(&mut self) {
        for bus in self.buses.values_mut() {
            bus.muted = false;
        }
        self.revision += 1;
    }

    pub fn active_send_count(&self, bus_id: CueBusId) -> usize {
        self.sends
            .iter()
            .filter(|((b_id, _), send)| *b_id == bus_id && send.enabled && !send.muted)
            .count()
    }

    pub fn bus_has_solo(&self, bus_id: CueBusId) -> bool {
        self.sends
            .iter()
            .any(|((b_id, _), send)| *b_id == bus_id && send.enabled && send.solo_in_cue)
    }

    pub fn clear_bus_solos(&mut self, bus_id: CueBusId) -> usize {
        let mut cleared = 0usize;
        for ((b_id, _), send) in &mut self.sends {
            if *b_id == bus_id && send.solo_in_cue {
                send.solo_in_cue = false;
                cleared += 1;
            }
        }
        if cleared > 0 {
            self.revision += 1;
        }
        cleared
    }

    pub fn compute_bus_output_matrix(
        &self,
        bus_id: CueBusId,
    ) -> Result<BTreeMap<SourceChannelId, (f64, f64)>, FoldbackSpecError> {
        let bus = self
            .buses
            .get(&bus_id)
            .ok_or(FoldbackSpecError::BusNotFound { bus_id })?;
        let has_solo = self.bus_has_solo(bus_id);
        let tb_active = self.talkback.is_bus_receiving_talkback(bus_id);
        let mut output = BTreeMap::new();
        for ((b_id, s_id), send) in &self.sends {
            if *b_id != bus_id {
                continue;
            }
            if let Some(source) = self.sources.get(s_id) {
                let gains = send.effective_stereo_gains(bus, source.muted, has_solo, tb_active);
                output.insert(*s_id, gains);
            }
        }
        Ok(output)
    }

    pub fn compute_latency_alignment(
        &self,
        bus_id: CueBusId,
    ) -> Result<LatencyAlignmentReport, FoldbackSpecError> {
        if !self.buses.contains_key(&bus_id) {
            return Err(FoldbackSpecError::BusNotFound { bus_id });
        }
        let mut path_latencies = BTreeMap::new();
        let mut max_path = 0u32;
        for ((b_id, s_id), send) in &self.sends {
            if *b_id != bus_id || !send.enabled {
                continue;
            }
            if let Some(src) = self.sources.get(s_id) {
                let total = src.latency_compensation_samples
                    + send.tap_point.base_latency_samples()
                    + send.send_delay_samples;
                path_latencies.insert(*s_id, total);
                if total > max_path {
                    max_path = total;
                }
            }
        }
        let mut padding_by_source = BTreeMap::new();
        for (s_id, latency) in path_latencies {
            padding_by_source.insert(s_id, max_path.saturating_sub(latency));
        }
        let max_path_ms = compute_latency_ms(max_path, self.sample_rate_hz);
        Ok(LatencyAlignmentReport {
            bus_id,
            sample_rate_hz: self.sample_rate_hz,
            max_path_samples: max_path,
            max_path_ms,
            padding_by_source,
            exceeds_iem_threshold: max_path_ms > 5.0,
        })
    }

    pub fn capture_snapshot(
        &mut self,
        id: PresetId,
        label: &str,
    ) -> Result<CueSnapshot, FoldbackSpecError> {
        let trimmed = label.trim();
        if trimmed.is_empty() {
            return Err(FoldbackSpecError::EmptyLabel {
                context: "返听快照".to_string(),
            });
        }
        let snap = CueSnapshot {
            id,
            label: trimmed.to_string(),
            revision: self.revision,
            buses: self.buses.clone(),
            sends: self.sends.clone(),
            personal_mixers: self.personal_mixers.clone(),
        };
        self.snapshots.insert(id, snap.clone());
        Ok(snap)
    }

    pub fn recall_snapshot(
        &mut self,
        id: PresetId,
        respect_engineer_lock: bool,
    ) -> Result<(), FoldbackSpecError> {
        let snap = self
            .snapshots
            .get(&id)
            .cloned()
            .ok_or(FoldbackSpecError::PresetNotFound { preset_id: id })?;
        if respect_engineer_lock {
            for (bus_id, current_bus) in &self.buses {
                if current_bus.engineer_locked {
                    if let Some(target_bus) = snap.buses.get(bus_id) {
                        if target_bus.master_gain_db != current_bus.master_gain_db {
                            return Err(FoldbackSpecError::PersonalMixerLocked { bus_id: *bus_id });
                        }
                    }
                }
            }
        }
        self.buses = snap.buses;
        self.sends = snap.sends;
        self.personal_mixers = snap.personal_mixers;
        self.revision += 1;
        Ok(())
    }

    pub fn diff_snapshots(
        &self,
        from_id: PresetId,
        to_id: PresetId,
    ) -> Result<SnapshotDiff, FoldbackSpecError> {
        let from_snap = self
            .snapshots
            .get(&from_id)
            .ok_or(FoldbackSpecError::PresetNotFound { preset_id: from_id })?;
        let to_snap = self
            .snapshots
            .get(&to_id)
            .ok_or(FoldbackSpecError::PresetNotFound { preset_id: to_id })?;

        let mut added_buses = BTreeSet::new();
        let mut removed_buses = BTreeSet::new();
        let mut master_gain_deltas_db = BTreeMap::new();
        let mut limiter_changed_buses = BTreeSet::new();

        for b_id in to_snap.buses.keys() {
            if !from_snap.buses.contains_key(b_id) {
                added_buses.insert(*b_id);
            }
        }
        for (b_id, from_bus) in &from_snap.buses {
            match to_snap.buses.get(b_id) {
                None => {
                    removed_buses.insert(*b_id);
                }
                Some(to_bus) => {
                    let delta = to_bus.master_gain_db - from_bus.master_gain_db;
                    if delta.abs() > 1.0e-4 {
                        master_gain_deltas_db.insert(*b_id, delta);
                    }
                    if to_bus.safety_limiter != from_bus.safety_limiter {
                        limiter_changed_buses.insert(*b_id);
                    }
                }
            }
        }

        let mut all_send_keys = BTreeSet::new();
        for key in from_snap.sends.keys() {
            all_send_keys.insert(*key);
        }
        for key in to_snap.sends.keys() {
            all_send_keys.insert(*key);
        }

        let mut send_deltas = Vec::new();
        for key in all_send_keys {
            let from_send = from_snap.sends.get(&key);
            let to_send = to_snap.sends.get(&key);
            match (from_send, to_send) {
                (Some(a), Some(b)) => {
                    let gain_delta = b.gain_db - a.gain_db;
                    let pan_delta = b.pan - a.pan;
                    let mute_changed = a.muted != b.muted;
                    let tap_changed = a.tap_point != b.tap_point;
                    if gain_delta.abs() > 1.0e-4
                        || pan_delta.abs() > 1.0e-4
                        || mute_changed
                        || tap_changed
                    {
                        send_deltas.push(SendDelta {
                            bus_id: key.0,
                            source_id: key.1,
                            gain_delta_db: gain_delta,
                            pan_delta,
                            mute_changed,
                            tap_changed,
                        });
                    }
                }
                (None, Some(b)) => {
                    send_deltas.push(SendDelta {
                        bus_id: key.0,
                        source_id: key.1,
                        gain_delta_db: b.gain_db,
                        pan_delta: b.pan,
                        mute_changed: b.muted,
                        tap_changed: true,
                    });
                }
                (Some(a), None) => {
                    send_deltas.push(SendDelta {
                        bus_id: key.0,
                        source_id: key.1,
                        gain_delta_db: -a.gain_db,
                        pan_delta: -a.pan,
                        mute_changed: a.muted,
                        tap_changed: true,
                    });
                }
                (None, None) => {}
            }
        }

        Ok(SnapshotDiff {
            from_id,
            to_id,
            added_buses,
            removed_buses,
            master_gain_deltas_db,
            limiter_changed_buses,
            send_deltas,
        })
    }

    pub fn validate_all(&self) -> Result<(), FoldbackSpecError> {
        if !(44100..=384000).contains(&self.sample_rate_hz) {
            return Err(FoldbackSpecError::SampleRateInvalid {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        for source in self.sources.values() {
            source.validate()?;
            if source.stereo_linked {
                if let Some(partner_id) = source.partner_channel_id {
                    let partner = self.sources.get(&partner_id).ok_or(
                        FoldbackSpecError::InvalidStereoLink {
                            source_id: source.id,
                            detail: format!("配对通道 {} 不存在", partner_id.value()),
                        },
                    )?;
                    if !partner.stereo_linked || partner.partner_channel_id != Some(source.id) {
                        return Err(FoldbackSpecError::InvalidStereoLink {
                            source_id: source.id,
                            detail: format!("配对通道 {} 未建立双向立体声联动", partner_id.value()),
                        });
                    }
                }
            }
        }
        let mut used_routes: BTreeMap<OutputHardwareRoute, CueBusId> = BTreeMap::new();
        for bus in self.buses.values() {
            bus.validate()?;
            if let Some(existing_id) = used_routes.insert(bus.output_route, bus.id) {
                return Err(FoldbackSpecError::DuplicateHardwareRoute {
                    route: bus.output_route.description_zh(),
                    first_bus: existing_id,
                    second_bus: bus.id,
                });
            }
        }
        for ((bus_id, source_id), send) in &self.sends {
            send.validate()?;
            if !self.buses.contains_key(bus_id) {
                return Err(FoldbackSpecError::BusNotFound { bus_id: *bus_id });
            }
            if !self.sources.contains_key(source_id) {
                return Err(FoldbackSpecError::SourceNotFound {
                    source_id: *source_id,
                });
            }
        }
        for mixer in self.personal_mixers.values() {
            mixer.validate()?;
        }
        Ok(())
    }

    pub fn audit_safety(&self) -> FoldbackAuditReport {
        let mut unprotected_buses = BTreeSet::new();
        let mut high_spl_buses = BTreeSet::new();
        let mut locked_mixers = BTreeSet::new();
        let mut critical_exposure_buses = BTreeSet::new();
        let mut issues_zh = Vec::new();

        for bus in self.buses.values() {
            if !bus.safety_limiter.mode.is_protective() {
                unprotected_buses.insert(bus.id);
                issues_zh.push(format!(
                    "总线 {}({}) 未启用保护性安全限幅",
                    bus.id.value(),
                    bus.label
                ));
            }
            let max_spl = bus.max_output_spl_db();
            if max_spl > bus.max_permitted_spl_db {
                high_spl_buses.insert(bus.id);
                issues_zh.push(format!(
                    "总线 {}({}) 理论最大声压 {:.1} dB SPL 超过允许上限 {:.1} dB SPL",
                    bus.id.value(),
                    bus.label,
                    max_spl,
                    bus.max_permitted_spl_db
                ));
            }
            if bus.engineer_locked {
                locked_mixers.insert(bus.id);
            }
        }

        for (bus_id, tracker) in &self.exposure_trackers {
            if tracker.severity() == ExposureSeverity::Critical {
                critical_exposure_buses.insert(*bus_id);
                issues_zh.push(format!(
                    "总线 {} 累计听力暴露剂量已达 {:.1}%",
                    bus_id.value(),
                    tracker.cumulative_dose_percent
                ));
            }
        }

        FoldbackAuditReport {
            bus_count: self.buses.len(),
            source_count: self.sources.len(),
            send_count: self.sends.len(),
            unprotected_buses,
            high_spl_buses,
            locked_mixers,
            critical_exposure_buses,
            issues_zh,
        }
    }

    pub fn render_matrix_summary_zh(&self) -> String {
        let mut lines = Vec::new();
        lines.push(format!(
            "返听矩阵摘要 | 采样率={}Hz | 版本={} | 输入源={} | 总线={} | 发送={}",
            self.sample_rate_hz,
            self.revision,
            self.sources.len(),
            self.buses.len(),
            self.sends.len()
        ));
        for bus in self.buses.values() {
            let max_spl = bus.max_output_spl_db();
            let dose = self
                .exposure_trackers
                .get(&bus.id)
                .map(|t| t.cumulative_dose_percent)
                .unwrap_or(0.0);
            lines.push(format!(
                "  总线#{} {} [{} | {}] 路由={} 限幅={} 上限={:.1}dBFS 最大声压={:.1}dB 暴露剂量={:.1}% 锁定={}",
                bus.id.value(),
                bus.label,
                bus.mode.label_zh(),
                bus.impedance_class.label_zh(),
                bus.output_route.description_zh(),
                bus.safety_limiter.mode.label_zh(),
                bus.safety_limiter.ceiling_dbfs,
                max_spl,
                dose,
                if bus.engineer_locked { "是" } else { "否" }
            ));
        }
        lines.join("\n")
    }
}

pub fn build_default_band_foldback_matrix(
    sample_rate_hz: u32,
) -> Result<FoldbackMatrixSpec, FoldbackSpecError> {
    let mut spec = FoldbackMatrixSpec::new(sample_rate_hz)?;

    let src_vocal =
        CueSourceChannel::new(SourceChannelId::new(1)?, "主唱人声", SourceGroup::Vocal)?;
    let src_kick = CueSourceChannel::new(SourceChannelId::new(2)?, "底鼓", SourceGroup::Drum)?;
    let src_snare = CueSourceChannel::new(SourceChannelId::new(3)?, "军鼓", SourceGroup::Drum)?;
    let src_bass = CueSourceChannel::new(SourceChannelId::new(4)?, "贝斯", SourceGroup::Bass)?;
    let src_gtr = CueSourceChannel::new(SourceChannelId::new(5)?, "电吉他", SourceGroup::Guitar)?;
    let src_click =
        CueSourceChannel::new(SourceChannelId::new(6)?, "节拍器", SourceGroup::ClickTrack)?;
    let mut src_tb = CueSourceChannel::new(
        SourceChannelId::new(7)?,
        "控制室对讲",
        SourceGroup::Talkback,
    )?;
    src_tb.latency_compensation_samples = 0;

    for s in [
        src_vocal, src_kick, src_snare, src_bass, src_gtr, src_click, src_tb,
    ] {
        spec.add_source(s)?;
    }

    let mut bus_vocal = CueBusConfig::new(
        CueBusId::new(1)?,
        "主唱耳返",
        OutputHardwareRoute::WirelessIemTransmitter {
            rack_id: 1,
            channel: 1,
        },
        HeadphoneImpedanceClass::InEarMonitor16Ohm,
    )?;
    bus_vocal.pad_db = -12.0;

    let mut bus_drum = CueBusConfig::new(
        CueBusId::new(2)?,
        "鼓手耳机",
        OutputHardwareRoute::MainHeadphoneOut(1),
        HeadphoneImpedanceClass::Studio80Ohm,
    )?;
    bus_drum.pad_db = -6.0;

    let mut bus_bass = CueBusConfig::new(
        CueBusId::new(3)?,
        "贝斯耳返",
        OutputHardwareRoute::NetworkPersonalMixer {
            node_id: 1,
            stream_slot: 1,
        },
        HeadphoneImpedanceClass::Low32Ohm,
    )?;
    bus_bass.pad_db = -9.0;

    for b in [bus_vocal, bus_drum, bus_bass] {
        spec.add_bus(b)?;
    }

    spec.talkback = TalkbackController::new(Some(SourceChannelId::new(7)?));

    for bus_id_raw in 1..=3u16 {
        let bus_id = CueBusId::new(bus_id_raw)?;
        for src_id_raw in 1..=7u16 {
            let source_id = SourceChannelId::new(src_id_raw)?;
            let mut send = MatrixSendNode::new(bus_id, source_id);
            send.gain_db = match (bus_id_raw, src_id_raw) {
                (1, 1) => 0.0,
                (2, 2) | (2, 3) => 0.0,
                (2, 6) => -1.5,
                (3, 4) => 0.0,
                (_, 7) => 0.0,
                _ => -9.0,
            };
            if src_id_raw == 7 {
                send.talkback_priority_bypass = true;
                send.tap_point = TapPoint::DirectInputLowLatency;
            }
            spec.upsert_send(send)?;
        }
    }

    let mut vocal_mixer = PersonalMixerView::new(
        CueBusId::new(1)?,
        MusicianProfileId::new(101)?,
        "主唱个人混音器",
    )?;
    vocal_mixer
        .assigned_self_sources
        .insert(SourceChannelId::new(1)?);
    spec.attach_personal_mixer(vocal_mixer)?;

    let mut drum_mixer = PersonalMixerView::new(
        CueBusId::new(2)?,
        MusicianProfileId::new(102)?,
        "鼓手个人混音器",
    )?;
    drum_mixer
        .assigned_self_sources
        .insert(SourceChannelId::new(2)?);
    drum_mixer
        .assigned_self_sources
        .insert(SourceChannelId::new(3)?);
    spec.attach_personal_mixer(drum_mixer)?;

    Ok(spec)
}
