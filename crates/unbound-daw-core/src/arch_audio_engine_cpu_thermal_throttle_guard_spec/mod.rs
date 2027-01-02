use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NodeId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CoreId(pub u16);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EpochId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CoreClass {
    Performance,
    Efficiency,
    LowPowerEfficiency,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CpuCoreInfo {
    pub core_id: CoreId,
    pub class: CoreClass,
    pub base_freq_mhz: u32,
    pub max_turbo_freq_mhz: u32,
    pub is_isolated: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ThermalSensorKind {
    CpuPackage,
    CoreDie,
    Vrm,
    Chassis,
    Battery,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThermalSample {
    pub timestamp_us: u64,
    pub sensor: ThermalSensorKind,
    pub temp_deci_c: i32,
    pub current_freq_mhz: u32,
    pub nominal_freq_mhz: u32,
    pub callback_load_permille: u16,
    pub callback_duration_us: u32,
    pub buffer_budget_us: u32,
    pub xrun_count: u32,
    pub hardware_throttle_flag: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ThermalLevel {
    Nominal,
    Elevated,
    Throttling,
    Critical,
    Emergency,
}

impl ThermalLevel {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Nominal => "正常",
            Self::Elevated => "升温预警",
            Self::Throttling => "过热降频",
            Self::Critical => "临界高温",
            Self::Emergency => "紧急保护",
        }
    }

    pub fn severity_rank(self) -> u8 {
        match self {
            Self::Nominal => 0,
            Self::Elevated => 1,
            Self::Throttling => 2,
            Self::Critical => 3,
            Self::Emergency => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DegradationTier {
    FullQuality,
    ThrottleBackgroundUi,
    ReduceOversampling,
    BypassNonEssential,
    StepUpBuffer,
    ShedLowPriorityVoices,
    SafeLimiterHold,
}

impl DegradationTier {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::FullQuality => "全质量运行",
            Self::ThrottleBackgroundUi => "降低后台界面刷新",
            Self::ReduceOversampling => "降低过采样倍率",
            Self::BypassNonEssential => "旁路非核心效果器",
            Self::StepUpBuffer => "提升音频缓冲帧数",
            Self::ShedLowPriorityVoices => "限制低优先级复音",
            Self::SafeLimiterHold => "安全限幅静音保护",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ThrottleCause {
    None,
    PackageTemp,
    CoreDieTemp,
    VrmTemp,
    ChassisTemp,
    BatteryTemp,
    FreqDrop,
    HardwareFlag,
    CallbackOverrun,
    Combined,
}

impl ThrottleCause {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::None => "无触发因素",
            Self::PackageTemp => "处理器封装温度过高",
            Self::CoreDieTemp => "处理器核心裸片温度过高",
            Self::VrmTemp => "供电模块温度过高",
            Self::ChassisTemp => "机身表面温度过高",
            Self::BatteryTemp => "电池温度过高",
            Self::FreqDrop => "处理器频率明显跌落",
            Self::HardwareFlag => "硬件报告过热降频标志",
            Self::CallbackOverrun => "音频回调耗时超限或丢帧",
            Self::Combined => "多重热负载因素叠加",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ThermalTrend {
    CoolingFast,
    Cooling,
    Stable,
    Warming,
    WarmingFast,
    ThermalRunaway,
}

impl ThermalTrend {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::CoolingFast => "快速降温",
            Self::Cooling => "持续降温",
            Self::Stable => "温度平稳",
            Self::Warming => "缓慢升温",
            Self::WarmingFast => "快速升温",
            Self::ThermalRunaway => "热失控风险",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AudioNodeCategory {
    MasterOutput,
    LiveInputMonitor,
    InstrumentVoice,
    InsertEffect,
    SendReturnReverb,
    VisualAnalyzer,
    OfflineBackground,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioNodeProfile {
    pub node_id: NodeId,
    pub label: String,
    pub category: AudioNodeCategory,
    pub priority: u8,
    pub cpu_cost_permille: u16,
    pub oversampling_factor: u8,
    pub can_bypass: bool,
    pub is_live_armed: bool,
    pub tail_sensitive: bool,
    pub active: bool,
}

impl AudioNodeProfile {
    pub fn is_protected(&self) -> bool {
        matches!(
            self.category,
            AudioNodeCategory::MasterOutput | AudioNodeCategory::LiveInputMonitor
        ) || self.is_live_armed
            || !self.can_bypass
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ThermalGuardError {
    InvalidThresholdOrder {
        field: &'static str,
        value: i32,
        expected_greater_than: i32,
    },
    InvalidHysteresis {
        hysteresis_deci_c: i32,
    },
    InvalidPermille {
        field: &'static str,
        value: u16,
    },
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidBufferLadder {
        detail: &'static str,
    },
    InvalidWindowConfig {
        field: &'static str,
    },
    NonMonotonicTimestamp {
        previous_us: u64,
        current_us: u64,
    },
    InvalidTemperature {
        temp_deci_c: i32,
    },
    InvalidFrequency {
        current_freq_mhz: u32,
        nominal_freq_mhz: u32,
    },
    InvalidBufferBudget,
    DuplicateCoreId {
        core_id: CoreId,
    },
    InvalidCoreFrequency {
        core_id: CoreId,
    },
    DuplicateNodeId {
        node_id: NodeId,
    },
    EmptyNodeLabel {
        node_id: NodeId,
    },
    InvalidNodePriority {
        node_id: NodeId,
        priority: u8,
    },
    InvalidNodeOversampling {
        node_id: NodeId,
        factor: u8,
    },
    NodeNotFound {
        node_id: NodeId,
    },
    InsufficientSamples {
        found: usize,
        required: usize,
    },
    CapacityExceeded {
        scope: &'static str,
        limit: usize,
    },
}

impl ThermalGuardError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::InvalidThresholdOrder {
                field,
                value,
                expected_greater_than,
            } => format!(
                "温度阈值顺序非法：{field} 当前为 {value}，必须大于 {expected_greater_than}"
            ),
            Self::InvalidHysteresis { hysteresis_deci_c } => {
                format!("温度迟滞参数非法：{hysteresis_deci_c} 必须大于 0 且不超过 200")
            }
            Self::InvalidPermille { field, value } => {
                format!("千分比配置非法：{field} 当前为 {value}，允许范围为 1..=1000")
            }
            Self::InvalidSampleRate { sample_rate_hz } => {
                format!("采样率配置非法：{sample_rate_hz} Hz 不在受支持的 22050..=384000 Hz 范围内")
            }
            Self::InvalidBufferLadder { detail } => {
                format!("音频缓冲阶梯配置非法：{detail}")
            }
            Self::InvalidWindowConfig { field } => {
                format!("窗口或上限配置非法：{field} 必须大于 0")
            }
            Self::NonMonotonicTimestamp {
                previous_us,
                current_us,
            } => {
                format!("采样时间戳未单调递增：上一时刻 {previous_us} 微秒，当前 {current_us} 微秒")
            }
            Self::InvalidTemperature { temp_deci_c } => {
                format!("温度采样值超出有效物理范围：{temp_deci_c} 十分之一摄氏度")
            }
            Self::InvalidFrequency {
                current_freq_mhz,
                nominal_freq_mhz,
            } => format!(
                "频率采样值非法：当前频率 {current_freq_mhz} MHz，标称频率 {nominal_freq_mhz} MHz"
            ),
            Self::InvalidBufferBudget => "音频缓冲预算时间必须大于 0 微秒".to_string(),
            Self::DuplicateCoreId { core_id } => {
                format!("处理器核心编号重复：核心 {}", core_id.0)
            }
            Self::InvalidCoreFrequency { core_id } => format!(
                "处理器核心 {} 频率参数非法：睿频不得低于基础频率且基础频率需大于 0",
                core_id.0
            ),
            Self::DuplicateNodeId { node_id } => {
                format!("音频处理节点编号重复：节点 {}", node_id.0)
            }
            Self::EmptyNodeLabel { node_id } => {
                format!("音频处理节点 {} 名称不能为空", node_id.0)
            }
            Self::InvalidNodePriority { node_id, priority } => format!(
                "音频处理节点 {} 优先级 {priority} 非法，允许范围为 0..=100",
                node_id.0
            ),
            Self::InvalidNodeOversampling { node_id, factor } => format!(
                "音频处理节点 {} 过采样倍率 {factor} 非法，允许范围为 1..=64 且需为 2 的幂",
                node_id.0
            ),
            Self::NodeNotFound { node_id } => {
                format!("未找到音频处理节点 {}", node_id.0)
            }
            Self::InsufficientSamples { found, required } => {
                format!("采样点数量不足：当前 {found} 个，至少需要 {required} 个")
            }
            Self::CapacityExceeded { scope, limit } => {
                format!("{scope} 已达上限 {limit}")
            }
        }
    }
}

impl fmt::Display for ThermalGuardError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl Error for ThermalGuardError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThermalGuardPolicy {
    pub elevated_temp_deci_c: i32,
    pub warm_temp_deci_c: i32,
    pub hot_temp_deci_c: i32,
    pub critical_temp_deci_c: i32,
    pub emergency_temp_deci_c: i32,
    pub hysteresis_deci_c: i32,
    pub freq_drop_warn_permille: u16,
    pub freq_drop_throttle_permille: u16,
    pub freq_drop_critical_permille: u16,
    pub load_warn_permille: u16,
    pub load_throttle_permille: u16,
    pub load_critical_permille: u16,
    pub sustain_window_us: u64,
    pub escalation_dwell_us: u64,
    pub recovery_cooldown_us: u64,
    pub emergency_xrun_burst: u32,
    pub sample_rate_hz: u32,
    pub base_buffer_frames: u32,
    pub allowed_buffer_frames: Vec<u32>,
    pub max_samples_retained: usize,
    pub max_audit_entries: usize,
    pub max_registered_nodes: usize,
    pub prefer_isolated_p_cores: bool,
}

impl ThermalGuardPolicy {
    pub fn studio_default(sample_rate_hz: u32) -> Result<Self, ThermalGuardError> {
        let policy = Self {
            elevated_temp_deci_c: 720,
            warm_temp_deci_c: 800,
            hot_temp_deci_c: 870,
            critical_temp_deci_c: 940,
            emergency_temp_deci_c: 1000,
            hysteresis_deci_c: 35,
            freq_drop_warn_permille: 880,
            freq_drop_throttle_permille: 760,
            freq_drop_critical_permille: 600,
            load_warn_permille: 720,
            load_throttle_permille: 850,
            load_critical_permille: 950,
            sustain_window_us: 1_500_000,
            escalation_dwell_us: 500_000,
            recovery_cooldown_us: 4_000_000,
            emergency_xrun_burst: 5,
            sample_rate_hz,
            base_buffer_frames: 256,
            allowed_buffer_frames: vec![128, 256, 512, 1024, 2048],
            max_samples_retained: 256,
            max_audit_entries: 512,
            max_registered_nodes: 2048,
            prefer_isolated_p_cores: true,
        };
        policy.validate()?;
        Ok(policy)
    }

    pub fn live_stage_low_latency(sample_rate_hz: u32) -> Result<Self, ThermalGuardError> {
        let policy = Self {
            elevated_temp_deci_c: 700,
            warm_temp_deci_c: 780,
            hot_temp_deci_c: 850,
            critical_temp_deci_c: 920,
            emergency_temp_deci_c: 980,
            hysteresis_deci_c: 40,
            freq_drop_warn_permille: 900,
            freq_drop_throttle_permille: 780,
            freq_drop_critical_permille: 650,
            load_warn_permille: 650,
            load_throttle_permille: 780,
            load_critical_permille: 900,
            sustain_window_us: 1_000_000,
            escalation_dwell_us: 300_000,
            recovery_cooldown_us: 6_000_000,
            emergency_xrun_burst: 3,
            sample_rate_hz,
            base_buffer_frames: 128,
            allowed_buffer_frames: vec![64, 128, 256, 512],
            max_samples_retained: 256,
            max_audit_entries: 512,
            max_registered_nodes: 1024,
            prefer_isolated_p_cores: true,
        };
        policy.validate()?;
        Ok(policy)
    }

    pub fn laptop_battery_saver(sample_rate_hz: u32) -> Result<Self, ThermalGuardError> {
        let policy = Self {
            elevated_temp_deci_c: 650,
            warm_temp_deci_c: 730,
            hot_temp_deci_c: 810,
            critical_temp_deci_c: 880,
            emergency_temp_deci_c: 950,
            hysteresis_deci_c: 50,
            freq_drop_warn_permille: 850,
            freq_drop_throttle_permille: 720,
            freq_drop_critical_permille: 550,
            load_warn_permille: 680,
            load_throttle_permille: 800,
            load_critical_permille: 920,
            sustain_window_us: 2_000_000,
            escalation_dwell_us: 800_000,
            recovery_cooldown_us: 8_000_000,
            emergency_xrun_burst: 4,
            sample_rate_hz,
            base_buffer_frames: 512,
            allowed_buffer_frames: vec![256, 512, 1024, 2048],
            max_samples_retained: 128,
            max_audit_entries: 256,
            max_registered_nodes: 512,
            prefer_isolated_p_cores: false,
        };
        policy.validate()?;
        Ok(policy)
    }

    pub fn validate(&self) -> Result<(), ThermalGuardError> {
        if self.elevated_temp_deci_c < 300 {
            return Err(ThermalGuardError::InvalidThresholdOrder {
                field: "elevated_temp_deci_c",
                value: self.elevated_temp_deci_c,
                expected_greater_than: 299,
            });
        }
        if self.warm_temp_deci_c <= self.elevated_temp_deci_c {
            return Err(ThermalGuardError::InvalidThresholdOrder {
                field: "warm_temp_deci_c",
                value: self.warm_temp_deci_c,
                expected_greater_than: self.elevated_temp_deci_c,
            });
        }
        if self.hot_temp_deci_c <= self.warm_temp_deci_c {
            return Err(ThermalGuardError::InvalidThresholdOrder {
                field: "hot_temp_deci_c",
                value: self.hot_temp_deci_c,
                expected_greater_than: self.warm_temp_deci_c,
            });
        }
        if self.critical_temp_deci_c <= self.hot_temp_deci_c {
            return Err(ThermalGuardError::InvalidThresholdOrder {
                field: "critical_temp_deci_c",
                value: self.critical_temp_deci_c,
                expected_greater_than: self.hot_temp_deci_c,
            });
        }
        if self.emergency_temp_deci_c <= self.critical_temp_deci_c {
            return Err(ThermalGuardError::InvalidThresholdOrder {
                field: "emergency_temp_deci_c",
                value: self.emergency_temp_deci_c,
                expected_greater_than: self.critical_temp_deci_c,
            });
        }
        if self.hysteresis_deci_c <= 0 || self.hysteresis_deci_c > 200 {
            return Err(ThermalGuardError::InvalidHysteresis {
                hysteresis_deci_c: self.hysteresis_deci_c,
            });
        }
        validate_permille("freq_drop_warn_permille", self.freq_drop_warn_permille)?;
        validate_permille(
            "freq_drop_throttle_permille",
            self.freq_drop_throttle_permille,
        )?;
        validate_permille(
            "freq_drop_critical_permille",
            self.freq_drop_critical_permille,
        )?;
        if !(self.freq_drop_critical_permille < self.freq_drop_throttle_permille
            && self.freq_drop_throttle_permille < self.freq_drop_warn_permille)
        {
            return Err(ThermalGuardError::InvalidThresholdOrder {
                field: "freq_drop_permille",
                value: i32::from(self.freq_drop_throttle_permille),
                expected_greater_than: i32::from(self.freq_drop_critical_permille),
            });
        }
        validate_permille("load_warn_permille", self.load_warn_permille)?;
        validate_permille("load_throttle_permille", self.load_throttle_permille)?;
        validate_permille("load_critical_permille", self.load_critical_permille)?;
        if !(self.load_warn_permille < self.load_throttle_permille
            && self.load_throttle_permille < self.load_critical_permille)
        {
            return Err(ThermalGuardError::InvalidThresholdOrder {
                field: "load_permille",
                value: i32::from(self.load_throttle_permille),
                expected_greater_than: i32::from(self.load_warn_permille),
            });
        }
        if self.sample_rate_hz < 22_050 || self.sample_rate_hz > 384_000 {
            return Err(ThermalGuardError::InvalidSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        if self.allowed_buffer_frames.is_empty() {
            return Err(ThermalGuardError::InvalidBufferLadder {
                detail: "缓冲阶梯不能为空",
            });
        }
        let mut prev = 0_u32;
        for &frames in &self.allowed_buffer_frames {
            if frames == 0 || !frames.is_power_of_two() {
                return Err(ThermalGuardError::InvalidBufferLadder {
                    detail: "缓冲帧数必须为大于 0 的 2 的幂",
                });
            }
            if frames <= prev {
                return Err(ThermalGuardError::InvalidBufferLadder {
                    detail: "缓冲阶梯必须严格递增",
                });
            }
            prev = frames;
        }
        if !self
            .allowed_buffer_frames
            .contains(&self.base_buffer_frames)
        {
            return Err(ThermalGuardError::InvalidBufferLadder {
                detail: "初始缓冲帧数必须存在于缓冲阶梯中",
            });
        }
        if self.sustain_window_us == 0 {
            return Err(ThermalGuardError::InvalidWindowConfig {
                field: "sustain_window_us",
            });
        }
        if self.escalation_dwell_us == 0 {
            return Err(ThermalGuardError::InvalidWindowConfig {
                field: "escalation_dwell_us",
            });
        }
        if self.recovery_cooldown_us == 0 {
            return Err(ThermalGuardError::InvalidWindowConfig {
                field: "recovery_cooldown_us",
            });
        }
        if self.emergency_xrun_burst == 0 {
            return Err(ThermalGuardError::InvalidWindowConfig {
                field: "emergency_xrun_burst",
            });
        }
        if self.max_samples_retained < 4 {
            return Err(ThermalGuardError::InvalidWindowConfig {
                field: "max_samples_retained",
            });
        }
        if self.max_audit_entries == 0 {
            return Err(ThermalGuardError::InvalidWindowConfig {
                field: "max_audit_entries",
            });
        }
        if self.max_registered_nodes == 0 {
            return Err(ThermalGuardError::InvalidWindowConfig {
                field: "max_registered_nodes",
            });
        }
        Ok(())
    }

    pub fn next_buffer_up(&self, current_frames: u32) -> u32 {
        for &frames in &self.allowed_buffer_frames {
            if frames > current_frames {
                return frames;
            }
        }
        current_frames
    }

    pub fn next_buffer_down(&self, current_frames: u32) -> u32 {
        let mut candidate = self.base_buffer_frames;
        for &frames in &self.allowed_buffer_frames {
            if frames < current_frames && frames >= self.base_buffer_frames {
                candidate = frames;
            }
        }
        candidate
    }
}

fn validate_permille(field: &'static str, value: u16) -> Result<(), ThermalGuardError> {
    if value == 0 || value > 1000 {
        return Err(ThermalGuardError::InvalidPermille { field, value });
    }
    Ok(())
}

pub fn compute_freq_ratio_permille(
    current_mhz: u32,
    nominal_mhz: u32,
) -> Result<u16, ThermalGuardError> {
    if nominal_mhz == 0 || current_mhz == 0 {
        return Err(ThermalGuardError::InvalidFrequency {
            current_freq_mhz: current_mhz,
            nominal_freq_mhz: nominal_mhz,
        });
    }
    let ratio = u128::from(current_mhz)
        .saturating_mul(1000)
        .checked_div(u128::from(nominal_mhz))
        .unwrap_or(1000);
    let clamped = ratio.min(1000);
    Ok(clamped as u16)
}

pub fn compute_buffer_budget_us(
    buffer_frames: u32,
    sample_rate_hz: u32,
) -> Result<u32, ThermalGuardError> {
    if sample_rate_hz < 22_050 || sample_rate_hz > 384_000 {
        return Err(ThermalGuardError::InvalidSampleRate { sample_rate_hz });
    }
    if buffer_frames == 0 {
        return Err(ThermalGuardError::InvalidBufferLadder {
            detail: "缓冲帧数必须大于 0",
        });
    }
    let us = u128::from(buffer_frames)
        .saturating_mul(1_000_000)
        .checked_div(u128::from(sample_rate_hz))
        .unwrap_or(0);
    Ok(us.min(u128::from(u32::MAX)) as u32)
}

pub fn estimate_temp_slope_deci_c_per_sec(
    samples: &[ThermalSample],
) -> Result<i32, ThermalGuardError> {
    if samples.len() < 2 {
        return Err(ThermalGuardError::InsufficientSamples {
            found: samples.len(),
            required: 2,
        });
    }
    let first = &samples[0];
    let last = &samples[samples.len() - 1];
    if last.timestamp_us <= first.timestamp_us {
        return Err(ThermalGuardError::NonMonotonicTimestamp {
            previous_us: first.timestamp_us,
            current_us: last.timestamp_us,
        });
    }
    let dt_us = i128::from(last.timestamp_us - first.timestamp_us);
    let dtemp = i128::from(last.temp_deci_c) - i128::from(first.temp_deci_c);
    let slope = dtemp
        .saturating_mul(1_000_000)
        .checked_div(dt_us)
        .unwrap_or(0);
    Ok(slope.clamp(i128::from(i32::MIN), i128::from(i32::MAX)) as i32)
}

pub fn predict_temp_after_ms(
    current_deci_c: i32,
    slope_deci_c_per_sec: i32,
    horizon_ms: u32,
) -> i32 {
    let delta = i128::from(slope_deci_c_per_sec)
        .saturating_mul(i128::from(horizon_ms))
        .checked_div(1000)
        .unwrap_or(0);
    let projected = i128::from(current_deci_c).saturating_add(delta);
    projected.clamp(-500, 1500) as i32
}

pub fn classify_trend(slope_deci_c_per_sec: i32) -> ThermalTrend {
    if slope_deci_c_per_sec >= 80 {
        ThermalTrend::ThermalRunaway
    } else if slope_deci_c_per_sec >= 30 {
        ThermalTrend::WarmingFast
    } else if slope_deci_c_per_sec >= 8 {
        ThermalTrend::Warming
    } else if slope_deci_c_per_sec <= -30 {
        ThermalTrend::CoolingFast
    } else if slope_deci_c_per_sec <= -8 {
        ThermalTrend::Cooling
    } else {
        ThermalTrend::Stable
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeadroomReport {
    pub current_temp_deci_c: i32,
    pub margin_to_throttle_deci_c: i32,
    pub margin_to_critical_deci_c: i32,
    pub margin_to_emergency_deci_c: i32,
    pub freq_ratio_permille: u16,
    pub callback_budget_utilization_permille: u16,
    pub slope_deci_c_per_sec: i32,
    pub trend: ThermalTrend,
    pub projected_5s_deci_c: i32,
    pub estimated_seconds_to_critical: Option<u32>,
}

pub fn compute_headroom_report(
    sample: &ThermalSample,
    slope_deci_c_per_sec: i32,
    policy: &ThermalGuardPolicy,
) -> Result<HeadroomReport, ThermalGuardError> {
    if sample.buffer_budget_us == 0 {
        return Err(ThermalGuardError::InvalidBufferBudget);
    }
    let freq_ratio_permille =
        compute_freq_ratio_permille(sample.current_freq_mhz, sample.nominal_freq_mhz)?;
    let util = u128::from(sample.callback_duration_us)
        .saturating_mul(1000)
        .checked_div(u128::from(sample.buffer_budget_us))
        .unwrap_or(0)
        .min(10_000) as u16;
    let margin_to_critical = policy.critical_temp_deci_c - sample.temp_deci_c;
    let estimated_seconds_to_critical = if slope_deci_c_per_sec > 0 && margin_to_critical > 0 {
        let secs = margin_to_critical / slope_deci_c_per_sec;
        if secs <= 0 {
            Some(1)
        } else {
            Some(secs as u32)
        }
    } else if margin_to_critical <= 0 {
        Some(0)
    } else {
        None
    };
    Ok(HeadroomReport {
        current_temp_deci_c: sample.temp_deci_c,
        margin_to_throttle_deci_c: policy.hot_temp_deci_c - sample.temp_deci_c,
        margin_to_critical_deci_c: margin_to_critical,
        margin_to_emergency_deci_c: policy.emergency_temp_deci_c - sample.temp_deci_c,
        freq_ratio_permille,
        callback_budget_utilization_permille: util,
        slope_deci_c_per_sec,
        trend: classify_trend(slope_deci_c_per_sec),
        projected_5s_deci_c: predict_temp_after_ms(sample.temp_deci_c, slope_deci_c_per_sec, 5000),
        estimated_seconds_to_critical,
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MitigationAction {
    ThrottleVisualRefresh {
        target_hz: u16,
    },
    CapOversampling {
        node_id: NodeId,
        from_factor: u8,
        to_factor: u8,
    },
    BypassNode {
        node_id: NodeId,
        reason_zh: String,
    },
    RestoreNode {
        node_id: NodeId,
    },
    SetBufferFrames {
        from_frames: u32,
        to_frames: u32,
    },
    PinRealtimeThread {
        target_cores: Vec<CoreId>,
    },
    LimitVoicePolyphony {
        max_permille: u16,
    },
    FreezeRecommendation {
        node_id: NodeId,
        estimated_savings_permille: u16,
    },
    EnableSafeMuteHold,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MitigationPlan {
    pub epoch: EpochId,
    pub level: ThermalLevel,
    pub tier: DegradationTier,
    pub cause: ThrottleCause,
    pub actions: Vec<MitigationAction>,
    pub estimated_cpu_savings_permille: u16,
    pub projected_load_permille: u16,
    pub target_buffer_frames: u32,
    pub ui_refresh_hz: u16,
    pub voice_limit_permille: u16,
    pub summary_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThermalAuditEntry {
    pub epoch: EpochId,
    pub timestamp_us: u64,
    pub from_level: ThermalLevel,
    pub to_level: ThermalLevel,
    pub cause: ThrottleCause,
    pub action_count: usize,
    pub temp_deci_c: i32,
    pub freq_ratio_permille: u16,
    pub load_permille: u16,
    pub note_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThermalAuditReport {
    pub total_samples: u64,
    pub peak_temp_deci_c: i32,
    pub min_freq_ratio_permille: u16,
    pub peak_load_permille: u16,
    pub total_xruns: u64,
    pub escalation_count: u64,
    pub recovery_count: u64,
    pub current_level: ThermalLevel,
    pub current_tier: DegradationTier,
    pub current_buffer_frames: u32,
    pub bypassed_count: usize,
    pub capped_oversampling_count: usize,
    pub fingerprint: u64,
    pub compliant: bool,
    pub findings_zh: Vec<String>,
}

pub struct ThermalThrottleGuard {
    policy: ThermalGuardPolicy,
    cores: BTreeMap<CoreId, CpuCoreInfo>,
    nodes: BTreeMap<NodeId, AudioNodeProfile>,
    bypassed_nodes: BTreeSet<NodeId>,
    capped_oversampling: BTreeMap<NodeId, u8>,
    samples: Vec<ThermalSample>,
    audit_log: Vec<ThermalAuditEntry>,
    current_level: ThermalLevel,
    current_tier: DegradationTier,
    current_buffer_frames: u32,
    current_ui_refresh_hz: u16,
    current_voice_limit_permille: u16,
    last_timestamp_us: Option<u64>,
    last_escalation_us: Option<u64>,
    last_recovery_us: Option<u64>,
    epoch: u64,
    total_samples: u64,
    peak_temp_deci_c: i32,
    min_freq_ratio_permille: u16,
    peak_load_permille: u16,
    total_xruns: u64,
    consecutive_overruns: u32,
    escalation_count: u64,
    recovery_count: u64,
}

impl ThermalThrottleGuard {
    pub fn new(policy: ThermalGuardPolicy) -> Result<Self, ThermalGuardError> {
        policy.validate()?;
        let base_buffer_frames = policy.base_buffer_frames;
        Ok(Self {
            policy,
            cores: BTreeMap::new(),
            nodes: BTreeMap::new(),
            bypassed_nodes: BTreeSet::new(),
            capped_oversampling: BTreeMap::new(),
            samples: Vec::new(),
            audit_log: Vec::new(),
            current_level: ThermalLevel::Nominal,
            current_tier: DegradationTier::FullQuality,
            current_buffer_frames: base_buffer_frames,
            current_ui_refresh_hz: 60,
            current_voice_limit_permille: 1000,
            last_timestamp_us: None,
            last_escalation_us: None,
            last_recovery_us: None,
            epoch: 0,
            total_samples: 0,
            peak_temp_deci_c: -500,
            min_freq_ratio_permille: 1000,
            peak_load_permille: 0,
            total_xruns: 0,
            consecutive_overruns: 0,
            escalation_count: 0,
            recovery_count: 0,
        })
    }

    pub fn policy(&self) -> &ThermalGuardPolicy {
        &self.policy
    }

    pub fn register_core(&mut self, core: CpuCoreInfo) -> Result<(), ThermalGuardError> {
        if self.cores.contains_key(&core.core_id) {
            return Err(ThermalGuardError::DuplicateCoreId {
                core_id: core.core_id,
            });
        }
        if core.base_freq_mhz == 0 || core.max_turbo_freq_mhz < core.base_freq_mhz {
            return Err(ThermalGuardError::InvalidCoreFrequency {
                core_id: core.core_id,
            });
        }
        self.cores.insert(core.core_id, core);
        Ok(())
    }

    pub fn register_node(&mut self, node: AudioNodeProfile) -> Result<(), ThermalGuardError> {
        if self.nodes.len() >= self.policy.max_registered_nodes {
            return Err(ThermalGuardError::CapacityExceeded {
                scope: "已注册音频节点数",
                limit: self.policy.max_registered_nodes,
            });
        }
        if self.nodes.contains_key(&node.node_id) {
            return Err(ThermalGuardError::DuplicateNodeId {
                node_id: node.node_id,
            });
        }
        if node.label.trim().is_empty() {
            return Err(ThermalGuardError::EmptyNodeLabel {
                node_id: node.node_id,
            });
        }
        if node.priority > 100 {
            return Err(ThermalGuardError::InvalidNodePriority {
                node_id: node.node_id,
                priority: node.priority,
            });
        }
        if node.oversampling_factor == 0
            || node.oversampling_factor > 64
            || !node.oversampling_factor.is_power_of_two()
        {
            return Err(ThermalGuardError::InvalidNodeOversampling {
                node_id: node.node_id,
                factor: node.oversampling_factor,
            });
        }
        self.nodes.insert(node.node_id, node);
        Ok(())
    }

    pub fn set_node_active(
        &mut self,
        node_id: NodeId,
        active: bool,
    ) -> Result<(), ThermalGuardError> {
        let Some(node) = self.nodes.get_mut(&node_id) else {
            return Err(ThermalGuardError::NodeNotFound { node_id });
        };
        node.active = active;
        if !active {
            self.bypassed_nodes.remove(&node_id);
            self.capped_oversampling.remove(&node_id);
        }
        Ok(())
    }

    pub fn current_level(&self) -> ThermalLevel {
        self.current_level
    }

    pub fn current_tier(&self) -> DegradationTier {
        self.current_tier
    }

    pub fn current_buffer_frames(&self) -> u32 {
        self.current_buffer_frames
    }

    pub fn bypassed_nodes(&self) -> &BTreeSet<NodeId> {
        &self.bypassed_nodes
    }

    pub fn capped_oversampling(&self) -> &BTreeMap<NodeId, u8> {
        &self.capped_oversampling
    }

    pub fn audit_log(&self) -> &[ThermalAuditEntry] {
        &self.audit_log
    }

    pub fn reset_to_nominal(&mut self, timestamp_us: u64) -> Result<(), ThermalGuardError> {
        if let Some(prev) = self.last_timestamp_us
            && timestamp_us < prev
        {
            return Err(ThermalGuardError::NonMonotonicTimestamp {
                previous_us: prev,
                current_us: timestamp_us,
            });
        }
        let from_level = self.current_level;
        self.epoch = self.epoch.saturating_add(1);
        self.current_level = ThermalLevel::Nominal;
        self.current_tier = DegradationTier::FullQuality;
        self.current_buffer_frames = self.policy.base_buffer_frames;
        self.current_ui_refresh_hz = 60;
        self.current_voice_limit_permille = 1000;
        self.bypassed_nodes.clear();
        self.capped_oversampling.clear();
        self.consecutive_overruns = 0;
        self.last_timestamp_us = Some(timestamp_us);
        self.push_audit(ThermalAuditEntry {
            epoch: EpochId(self.epoch),
            timestamp_us,
            from_level,
            to_level: ThermalLevel::Nominal,
            cause: ThrottleCause::None,
            action_count: 0,
            temp_deci_c: self.samples.last().map_or(0, |s| s.temp_deci_c),
            freq_ratio_permille: 1000,
            load_permille: 0,
            note_zh: "手动复位至正常运行级别".to_string(),
        });
        Ok(())
    }

    pub fn ingest_sample(
        &mut self,
        sample: ThermalSample,
    ) -> Result<MitigationPlan, ThermalGuardError> {
        self.validate_sample(&sample)?;
        let freq_ratio =
            compute_freq_ratio_permille(sample.current_freq_mhz, sample.nominal_freq_mhz)?;
        if sample.callback_duration_us > sample.buffer_budget_us || sample.xrun_count > 0 {
            self.consecutive_overruns = self.consecutive_overruns.saturating_add(1);
        } else {
            self.consecutive_overruns = 0;
        }
        self.total_samples = self.total_samples.saturating_add(1);
        self.total_xruns = self
            .total_xruns
            .saturating_add(u64::from(sample.xrun_count));
        if sample.temp_deci_c > self.peak_temp_deci_c {
            self.peak_temp_deci_c = sample.temp_deci_c;
        }
        if freq_ratio < self.min_freq_ratio_permille {
            self.min_freq_ratio_permille = freq_ratio;
        }
        if sample.callback_load_permille > self.peak_load_permille {
            self.peak_load_permille = sample.callback_load_permille;
        }
        self.last_timestamp_us = Some(sample.timestamp_us);
        self.samples.push(sample.clone());
        if self.samples.len() > self.policy.max_samples_retained {
            let overflow = self.samples.len() - self.policy.max_samples_retained;
            self.samples.drain(0..overflow);
        }

        let (raw_level, cause) = self.evaluate_raw_level(&sample, freq_ratio);
        let next_level = self.apply_hysteresis_and_timing(raw_level, &sample, freq_ratio);
        let from_level = self.current_level;
        self.epoch = self.epoch.saturating_add(1);

        let mut actions = Vec::new();
        let mut savings: u16 = 0;

        if next_level > from_level {
            self.escalation_count = self.escalation_count.saturating_add(1);
            self.last_escalation_us = Some(sample.timestamp_us);
            self.current_level = next_level;
            self.apply_escalation_actions(next_level, &mut actions, &mut savings);
        } else if next_level < from_level {
            self.recovery_count = self.recovery_count.saturating_add(1);
            self.last_recovery_us = Some(sample.timestamp_us);
            self.current_level = next_level;
            self.apply_recovery_actions(next_level, &mut actions);
        }

        self.current_tier = tier_for_level(self.current_level);
        let projected_load = sample.callback_load_permille.saturating_sub(savings);
        let summary_zh = format!(
            "级别 {} -> {}（原因：{}），动作 {} 项，预计节省负载 {}‰",
            from_level.label_zh(),
            self.current_level.label_zh(),
            cause.label_zh(),
            actions.len(),
            savings
        );

        if from_level != self.current_level || !actions.is_empty() {
            self.push_audit(ThermalAuditEntry {
                epoch: EpochId(self.epoch),
                timestamp_us: sample.timestamp_us,
                from_level,
                to_level: self.current_level,
                cause,
                action_count: actions.len(),
                temp_deci_c: sample.temp_deci_c,
                freq_ratio_permille: freq_ratio,
                load_permille: sample.callback_load_permille,
                note_zh: summary_zh.clone(),
            });
        }

        Ok(MitigationPlan {
            epoch: EpochId(self.epoch),
            level: self.current_level,
            tier: self.current_tier,
            cause,
            actions,
            estimated_cpu_savings_permille: savings,
            projected_load_permille: projected_load,
            target_buffer_frames: self.current_buffer_frames,
            ui_refresh_hz: self.current_ui_refresh_hz,
            voice_limit_permille: self.current_voice_limit_permille,
            summary_zh,
        })
    }

    pub fn select_realtime_p_cores(&self) -> Vec<CoreId> {
        let mut isolated_p = Vec::new();
        let mut general_p = Vec::new();
        for (core_id, info) in &self.cores {
            if info.class == CoreClass::Performance {
                if info.is_isolated {
                    isolated_p.push(*core_id);
                } else {
                    general_p.push(*core_id);
                }
            }
        }
        if self.policy.prefer_isolated_p_cores && !isolated_p.is_empty() {
            isolated_p
        } else if !general_p.is_empty() {
            general_p
        } else {
            isolated_p
        }
    }

    pub fn audit_report(&self) -> ThermalAuditReport {
        let mut findings_zh = Vec::new();
        let mut compliant = true;
        for node_id in &self.bypassed_nodes {
            if let Some(node) = self.nodes.get(node_id)
                && node.is_protected()
            {
                compliant = false;
                findings_zh.push(format!(
                    "受保护节点 {}（{}）处于旁路状态，违反实时防护红线",
                    node.node_id.0, node.label
                ));
            }
        }
        if self.current_level == ThermalLevel::Emergency
            && self.current_tier != DegradationTier::SafeLimiterHold
        {
            compliant = false;
            findings_zh.push("处于紧急保护级别但未进入安全限幅静音状态".to_string());
        }
        if self.peak_temp_deci_c >= self.policy.emergency_temp_deci_c {
            findings_zh.push(format!(
                "历史峰值温度 {} 十分之一摄氏度曾触及紧急阈值",
                self.peak_temp_deci_c
            ));
        }
        if findings_zh.is_empty() {
            findings_zh.push("所有过热降频实时防护不变量均满足".to_string());
        }
        ThermalAuditReport {
            total_samples: self.total_samples,
            peak_temp_deci_c: self.peak_temp_deci_c,
            min_freq_ratio_permille: self.min_freq_ratio_permille,
            peak_load_permille: self.peak_load_permille,
            total_xruns: self.total_xruns,
            escalation_count: self.escalation_count,
            recovery_count: self.recovery_count,
            current_level: self.current_level,
            current_tier: self.current_tier,
            current_buffer_frames: self.current_buffer_frames,
            bypassed_count: self.bypassed_nodes.len(),
            capped_oversampling_count: self.capped_oversampling.len(),
            fingerprint: self.compute_fingerprint(),
            compliant,
            findings_zh,
        }
    }

    pub fn compute_fingerprint(&self) -> u64 {
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        let feed_u64 = |h: &mut u64, v: u64| {
            for b in v.to_le_bytes() {
                *h ^= u64::from(b);
                *h = h.wrapping_mul(0x0000_0100_0000_01b3);
            }
        };
        feed_u64(&mut hash, self.epoch);
        feed_u64(&mut hash, u64::from(self.current_level.severity_rank()));
        feed_u64(&mut hash, u64::from(self.current_buffer_frames));
        feed_u64(&mut hash, self.total_samples);
        feed_u64(&mut hash, self.total_xruns);
        feed_u64(&mut hash, self.escalation_count);
        feed_u64(&mut hash, self.recovery_count);
        feed_u64(&mut hash, self.peak_temp_deci_c as u64);
        feed_u64(&mut hash, u64::from(self.min_freq_ratio_permille));
        for node_id in &self.bypassed_nodes {
            feed_u64(&mut hash, node_id.0);
        }
        for (node_id, factor) in &self.capped_oversampling {
            feed_u64(&mut hash, node_id.0);
            feed_u64(&mut hash, u64::from(*factor));
        }
        hash
    }

    fn validate_sample(&self, sample: &ThermalSample) -> Result<(), ThermalGuardError> {
        if let Some(prev) = self.last_timestamp_us
            && sample.timestamp_us <= prev
        {
            return Err(ThermalGuardError::NonMonotonicTimestamp {
                previous_us: prev,
                current_us: sample.timestamp_us,
            });
        }
        if sample.temp_deci_c < -500 || sample.temp_deci_c > 1500 {
            return Err(ThermalGuardError::InvalidTemperature {
                temp_deci_c: sample.temp_deci_c,
            });
        }
        if sample.buffer_budget_us == 0 {
            return Err(ThermalGuardError::InvalidBufferBudget);
        }
        let _ = compute_freq_ratio_permille(sample.current_freq_mhz, sample.nominal_freq_mhz)?;
        Ok(())
    }

    fn evaluate_raw_level(
        &self,
        sample: &ThermalSample,
        freq_ratio: u16,
    ) -> (ThermalLevel, ThrottleCause) {
        let mut temp_level = ThermalLevel::Nominal;
        let mut causes = 0_u8;
        let mut primary = ThrottleCause::None;

        if sample.temp_deci_c >= self.policy.emergency_temp_deci_c {
            temp_level = ThermalLevel::Emergency;
        } else if sample.temp_deci_c >= self.policy.critical_temp_deci_c {
            temp_level = ThermalLevel::Critical;
        } else if sample.temp_deci_c >= self.policy.hot_temp_deci_c {
            temp_level = ThermalLevel::Throttling;
        } else if sample.temp_deci_c >= self.policy.warm_temp_deci_c {
            temp_level = ThermalLevel::Elevated;
        }
        if temp_level > ThermalLevel::Nominal {
            causes = causes.saturating_add(1);
            primary = match sample.sensor {
                ThermalSensorKind::CpuPackage => ThrottleCause::PackageTemp,
                ThermalSensorKind::CoreDie => ThrottleCause::CoreDieTemp,
                ThermalSensorKind::Vrm => ThrottleCause::VrmTemp,
                ThermalSensorKind::Chassis => ThrottleCause::ChassisTemp,
                ThermalSensorKind::Battery => ThrottleCause::BatteryTemp,
            };
        }

        let freq_level = if freq_ratio <= self.policy.freq_drop_critical_permille {
            ThermalLevel::Critical
        } else if freq_ratio <= self.policy.freq_drop_throttle_permille {
            ThermalLevel::Throttling
        } else if freq_ratio <= self.policy.freq_drop_warn_permille {
            ThermalLevel::Elevated
        } else {
            ThermalLevel::Nominal
        };
        if freq_level > ThermalLevel::Nominal {
            causes = causes.saturating_add(1);
            if primary == ThrottleCause::None {
                primary = ThrottleCause::FreqDrop;
            }
        }

        let load_level = if sample.xrun_count >= self.policy.emergency_xrun_burst
            || self.consecutive_overruns >= self.policy.emergency_xrun_burst
        {
            ThermalLevel::Emergency
        } else if sample.callback_load_permille >= self.policy.load_critical_permille
            || sample.callback_duration_us > sample.buffer_budget_us
        {
            ThermalLevel::Critical
        } else if sample.callback_load_permille >= self.policy.load_throttle_permille {
            ThermalLevel::Throttling
        } else if sample.callback_load_permille >= self.policy.load_warn_permille {
            ThermalLevel::Elevated
        } else {
            ThermalLevel::Nominal
        };
        if load_level > ThermalLevel::Nominal {
            causes = causes.saturating_add(1);
            if primary == ThrottleCause::None {
                primary = ThrottleCause::CallbackOverrun;
            }
        }

        let hw_level = if sample.hardware_throttle_flag {
            causes = causes.saturating_add(1);
            if primary == ThrottleCause::None {
                primary = ThrottleCause::HardwareFlag;
            }
            ThermalLevel::Throttling
        } else {
            ThermalLevel::Nominal
        };

        let level = temp_level.max(freq_level).max(load_level).max(hw_level);
        let cause = if causes >= 2 {
            ThrottleCause::Combined
        } else {
            primary
        };
        (level, cause)
    }

    fn apply_hysteresis_and_timing(
        &self,
        raw_level: ThermalLevel,
        sample: &ThermalSample,
        freq_ratio: u16,
    ) -> ThermalLevel {
        if raw_level == ThermalLevel::Emergency {
            return ThermalLevel::Emergency;
        }
        if raw_level > self.current_level {
            if let Some(last_esc) = self.last_escalation_us {
                let elapsed = sample.timestamp_us.saturating_sub(last_esc);
                if elapsed < self.policy.escalation_dwell_us {
                    return self.current_level;
                }
            }
            return raw_level;
        }
        if raw_level < self.current_level {
            if let Some(last_esc) = self.last_escalation_us {
                let elapsed = sample.timestamp_us.saturating_sub(last_esc);
                if elapsed < self.policy.recovery_cooldown_us {
                    return self.current_level;
                }
            }
            if let Some(last_rec) = self.last_recovery_us {
                let elapsed = sample.timestamp_us.saturating_sub(last_rec);
                if elapsed < self.policy.recovery_cooldown_us {
                    return self.current_level;
                }
            }
            let h = self.policy.hysteresis_deci_c;
            let clear_temp = match self.current_level {
                ThermalLevel::Emergency => self.policy.critical_temp_deci_c - h,
                ThermalLevel::Critical => self.policy.hot_temp_deci_c - h,
                ThermalLevel::Throttling => self.policy.warm_temp_deci_c - h,
                ThermalLevel::Elevated => self.policy.elevated_temp_deci_c - h,
                ThermalLevel::Nominal => self.policy.elevated_temp_deci_c,
            };
            let freq_ok = freq_ratio > self.policy.freq_drop_warn_permille;
            if sample.temp_deci_c > clear_temp || !freq_ok || sample.hardware_throttle_flag {
                return self.current_level;
            }
            return step_level_down(self.current_level);
        }
        self.current_level
    }

    fn apply_escalation_actions(
        &mut self,
        target: ThermalLevel,
        actions: &mut Vec<MitigationAction>,
        savings: &mut u16,
    ) {
        if target >= ThermalLevel::Elevated {
            let target_hz = if target == ThermalLevel::Elevated {
                30
            } else {
                15
            };
            if self.current_ui_refresh_hz > target_hz {
                self.current_ui_refresh_hz = target_hz;
                actions.push(MitigationAction::ThrottleVisualRefresh { target_hz });
                *savings = savings.saturating_add(25);
            }
            let p_cores = self.select_realtime_p_cores();
            if !p_cores.is_empty() {
                actions.push(MitigationAction::PinRealtimeThread {
                    target_cores: p_cores,
                });
            }
            self.apply_oversampling_cap(
                if target >= ThermalLevel::Critical {
                    1
                } else {
                    2
                },
                actions,
                savings,
            );
        }

        if target >= ThermalLevel::Throttling {
            self.bypass_candidates(
                |n| {
                    matches!(
                        n.category,
                        AudioNodeCategory::VisualAnalyzer | AudioNodeCategory::OfflineBackground
                    )
                },
                "过热降频自动旁路非实时分析或后台节点",
                actions,
                savings,
            );
            let next_frames = self.policy.next_buffer_up(self.current_buffer_frames);
            if next_frames > self.current_buffer_frames {
                let from_frames = self.current_buffer_frames;
                self.current_buffer_frames = next_frames;
                actions.push(MitigationAction::SetBufferFrames {
                    from_frames,
                    to_frames: next_frames,
                });
                *savings = savings.saturating_add(60);
            }
        }

        if target >= ThermalLevel::Critical {
            self.bypass_candidates(
                |n| {
                    matches!(
                        n.category,
                        AudioNodeCategory::InsertEffect | AudioNodeCategory::SendReturnReverb
                    ) && !n.tail_sensitive
                },
                "临界高温旁路低优先级非关键效果器",
                actions,
                savings,
            );
            let voice_cap = 650;
            if self.current_voice_limit_permille > voice_cap {
                self.current_voice_limit_permille = voice_cap;
                actions.push(MitigationAction::LimitVoicePolyphony {
                    max_permille: voice_cap,
                });
                *savings = savings.saturating_add(80);
            }
            for (node_id, node) in &self.nodes {
                if node.active && !node.is_protected() && node.cpu_cost_permille >= 120 {
                    actions.push(MitigationAction::FreezeRecommendation {
                        node_id: *node_id,
                        estimated_savings_permille: node.cpu_cost_permille,
                    });
                }
            }
        }

        if target == ThermalLevel::Emergency {
            self.current_voice_limit_permille = 300;
            actions.push(MitigationAction::LimitVoicePolyphony { max_permille: 300 });
            actions.push(MitigationAction::EnableSafeMuteHold);
            *savings = savings.saturating_add(150);
        }
    }

    fn apply_recovery_actions(
        &mut self,
        target: ThermalLevel,
        actions: &mut Vec<MitigationAction>,
    ) {
        if target <= ThermalLevel::Throttling {
            let voice_target = if target == ThermalLevel::Nominal {
                1000
            } else {
                850
            };
            if self.current_voice_limit_permille < voice_target {
                self.current_voice_limit_permille = voice_target;
                actions.push(MitigationAction::LimitVoicePolyphony {
                    max_permille: voice_target,
                });
            }
        }
        if target <= ThermalLevel::Elevated {
            let to_restore: Vec<NodeId> = self.bypassed_nodes.iter().copied().collect();
            for node_id in to_restore {
                self.bypassed_nodes.remove(&node_id);
                actions.push(MitigationAction::RestoreNode { node_id });
            }
            let down_frames = self.policy.next_buffer_down(self.current_buffer_frames);
            if down_frames < self.current_buffer_frames {
                let from_frames = self.current_buffer_frames;
                self.current_buffer_frames = down_frames;
                actions.push(MitigationAction::SetBufferFrames {
                    from_frames,
                    to_frames: down_frames,
                });
            }
        }
        if target == ThermalLevel::Nominal {
            self.current_ui_refresh_hz = 60;
            actions.push(MitigationAction::ThrottleVisualRefresh { target_hz: 60 });
            self.capped_oversampling.clear();
        }
    }

    fn apply_oversampling_cap(
        &mut self,
        max_factor: u8,
        actions: &mut Vec<MitigationAction>,
        savings: &mut u16,
    ) {
        let mut updates = Vec::new();
        for (node_id, node) in &self.nodes {
            if !node.active || node.is_protected() {
                continue;
            }
            let effective = self
                .capped_oversampling
                .get(node_id)
                .copied()
                .unwrap_or(node.oversampling_factor);
            if effective > max_factor {
                updates.push((*node_id, effective, max_factor, node.cpu_cost_permille / 2));
            }
        }
        for (node_id, from_factor, to_factor, saving) in updates {
            self.capped_oversampling.insert(node_id, to_factor);
            actions.push(MitigationAction::CapOversampling {
                node_id,
                from_factor,
                to_factor,
            });
            *savings = savings.saturating_add(saving);
        }
    }

    fn bypass_candidates<F>(
        &mut self,
        predicate: F,
        reason: &str,
        actions: &mut Vec<MitigationAction>,
        savings: &mut u16,
    ) where
        F: Fn(&AudioNodeProfile) -> bool,
    {
        let mut candidates: Vec<(u8, NodeId, u16)> = Vec::new();
        for (node_id, node) in &self.nodes {
            if node.active
                && !node.is_protected()
                && !self.bypassed_nodes.contains(node_id)
                && predicate(node)
            {
                candidates.push((node.priority, *node_id, node.cpu_cost_permille));
            }
        }
        candidates.sort_by_key(|(priority, node_id, _)| (*priority, *node_id));
        for (_, node_id, cost) in candidates {
            self.bypassed_nodes.insert(node_id);
            actions.push(MitigationAction::BypassNode {
                node_id,
                reason_zh: reason.to_string(),
            });
            *savings = savings.saturating_add(cost);
        }
    }

    fn push_audit(&mut self, entry: ThermalAuditEntry) {
        self.audit_log.push(entry);
        if self.audit_log.len() > self.policy.max_audit_entries {
            let overflow = self.audit_log.len() - self.policy.max_audit_entries;
            self.audit_log.drain(0..overflow);
        }
    }
}

fn tier_for_level(level: ThermalLevel) -> DegradationTier {
    match level {
        ThermalLevel::Nominal => DegradationTier::FullQuality,
        ThermalLevel::Elevated => DegradationTier::ReduceOversampling,
        ThermalLevel::Throttling => DegradationTier::StepUpBuffer,
        ThermalLevel::Critical => DegradationTier::ShedLowPriorityVoices,
        ThermalLevel::Emergency => DegradationTier::SafeLimiterHold,
    }
}

fn step_level_down(level: ThermalLevel) -> ThermalLevel {
    match level {
        ThermalLevel::Emergency => ThermalLevel::Critical,
        ThermalLevel::Critical => ThermalLevel::Throttling,
        ThermalLevel::Throttling => ThermalLevel::Elevated,
        ThermalLevel::Elevated => ThermalLevel::Nominal,
        ThermalLevel::Nominal => ThermalLevel::Nominal,
    }
}

pub fn verify_master_never_bypassed(
    plan: &MitigationPlan,
    nodes: &BTreeMap<NodeId, AudioNodeProfile>,
) -> bool {
    for action in &plan.actions {
        if let MitigationAction::BypassNode { node_id, .. } = action
            && let Some(node) = nodes.get(node_id)
            && node.is_protected()
        {
            return false;
        }
    }
    true
}

#[cfg(test)]
mod tests;
