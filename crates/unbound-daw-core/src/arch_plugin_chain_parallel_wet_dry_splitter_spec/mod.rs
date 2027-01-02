use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const MAX_BRANCHES_PER_CONTAINER: usize = 64;
const MAX_SLOTS_PER_BRANCH: usize = 32;
const MAX_CROSSOVER_BANDS: usize = 8;
const MAX_NESTING_DEPTH: usize = 8;
const MAX_EDGES_PER_CONTAINER: usize = 256;
const MAX_CONTAINERS_IN_REGISTRY: usize = 256;
const MAX_DELAY_SAMPLES: u64 = 192_000 * 10;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 768_000;
const MIN_CROSSOVER_HZ: f64 = 16.0;
const MIN_CROSSOVER_RATIO: f64 = 1.05;
const MIN_TRIM_DB: f64 = -96.0;
const MAX_TRIM_DB: f64 = 24.0;
const DIM_GAIN_DB: f64 = -18.0;
const HIGH_LATENCY_WARNING_MS: f64 = 20.0;
const EPSILON_F64: f64 = 1e-12;
const INV_SQRT_2: f64 = core::f64::consts::FRAC_1_SQRT_2;
const HALF_PI: f64 = core::f64::consts::FRAC_PI_2;
const FNV1A_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0000_0100_0000_01b3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ContainerId(pub u64);

impl fmt::Display for ContainerId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "容器#{}", self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BranchId(pub u64);

impl fmt::Display for BranchId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "支路#{}", self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PluginSlotId(pub u64);

impl fmt::Display for PluginSlotId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "槽位#{}", self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RoutingEdgeId(pub u64);

impl fmt::Display for RoutingEdgeId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "连线#{}", self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CrossoverBandId(pub u64);

impl fmt::Display for CrossoverBandId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "频段#{}", self.0)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum SplitterError {
    InvalidIdentifier {
        kind: &'static str,
        id: u64,
    },
    EmptyName {
        kind: &'static str,
    },
    DuplicateContainer {
        id: ContainerId,
    },
    MissingContainer {
        id: ContainerId,
    },
    DuplicateBranch {
        id: BranchId,
    },
    MissingBranch {
        id: BranchId,
    },
    DuplicateSlot {
        branch_id: BranchId,
        slot_id: PluginSlotId,
    },
    MissingSlot {
        branch_id: BranchId,
        slot_id: PluginSlotId,
    },
    DuplicateEdge {
        id: RoutingEdgeId,
    },
    MissingEdge {
        id: RoutingEdgeId,
    },
    EmptyContainer {
        id: ContainerId,
    },
    BranchLimitExceeded {
        limit: usize,
        actual: usize,
    },
    SlotLimitExceeded {
        branch_id: BranchId,
        limit: usize,
        actual: usize,
    },
    EdgeLimitExceeded {
        limit: usize,
        actual: usize,
    },
    RegistryLimitExceeded {
        limit: usize,
        actual: usize,
    },
    NestingDepthExceeded {
        limit: usize,
        actual: usize,
    },
    InvalidSampleRate {
        rate_hz: u32,
    },
    InvalidWetRatio {
        value: f64,
    },
    InvalidTrimDb {
        value: f64,
    },
    InvalidPan {
        value: f64,
    },
    InvalidWidth {
        value: f64,
    },
    InvalidOversampling {
        factor: u32,
    },
    InvalidQFactor {
        value: f64,
    },
    InvalidCrossoverCount {
        count: usize,
        limit: usize,
    },
    CrossoverOutOfRange {
        freq_hz: f64,
        min_hz: f64,
        max_hz: f64,
    },
    CrossoverNotAscending {
        prev_hz: f64,
        next_hz: f64,
    },
    CrossoverBandMissing {
        band_index: usize,
    },
    CrossoverNotConfigured {
        branch_id: BranchId,
    },
    MidSidePairingIncomplete {
        mid_count: usize,
        side_count: usize,
    },
    IncompatibleChannelLayout {
        required: ChannelLayout,
        actual: ChannelLayout,
    },
    SelfLoopEdge {
        edge_id: RoutingEdgeId,
        branch_id: BranchId,
    },
    BranchCycleDetected {
        path: Vec<BranchId>,
    },
    ContainerCycleDetected {
        path: Vec<ContainerId>,
    },
    LatencyOverflow {
        branch_id: BranchId,
    },
    DelayLimitExceeded {
        limit: u64,
        actual: u64,
    },
    BufferLengthMismatch {
        left_len: usize,
        right_len: usize,
    },
    InvalidTapDelay {
        samples: u64,
    },
    InvalidSnapshotVersion {
        required: u32,
        actual: u32,
    },
}

impl fmt::Display for SplitterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidIdentifier { kind, id } => {
                write!(f, "无效的{}标识：{}", kind, id)
            }
            Self::EmptyName { kind } => write!(f, "{}名称不能为空", kind),
            Self::DuplicateContainer { id } => write!(f, "并行分流容器已存在：{}", id),
            Self::MissingContainer { id } => write!(f, "未找到并行分流容器：{}", id),
            Self::DuplicateBranch { id } => write!(f, "并行支路已存在：{}", id),
            Self::MissingBranch { id } => write!(f, "未找到并行支路：{}", id),
            Self::DuplicateSlot { branch_id, slot_id } => {
                write!(f, "{}中插件槽位重复：{}", branch_id, slot_id)
            }
            Self::MissingSlot { branch_id, slot_id } => {
                write!(f, "{}中未找到插件槽位：{}", branch_id, slot_id)
            }
            Self::DuplicateEdge { id } => write!(f, "路由连线已存在：{}", id),
            Self::MissingEdge { id } => write!(f, "未找到路由连线：{}", id),
            Self::EmptyContainer { id } => write!(f, "{}不包含任何有效支路", id),
            Self::BranchLimitExceeded { limit, actual } => {
                write!(f, "支路数量超出上限：当前 {}，上限 {}", actual, limit)
            }
            Self::SlotLimitExceeded {
                branch_id,
                limit,
                actual,
            } => {
                write!(
                    f,
                    "{}内插件槽位超出上限：当前 {}，上限 {}",
                    branch_id, actual, limit
                )
            }
            Self::EdgeLimitExceeded { limit, actual } => {
                write!(f, "路由连线数量超出上限：当前 {}，上限 {}", actual, limit)
            }
            Self::RegistryLimitExceeded { limit, actual } => {
                write!(f, "容器注册表数量超出上限：当前 {}，上限 {}", actual, limit)
            }
            Self::NestingDepthExceeded { limit, actual } => {
                write!(f, "容器嵌套深度超出上限：当前 {}，上限 {}", actual, limit)
            }
            Self::InvalidSampleRate { rate_hz } => {
                write!(
                    f,
                    "采样率超出支持范围：{} Hz（支持 {} 到 {} Hz）",
                    rate_hz, MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ
                )
            }
            Self::InvalidWetRatio { value } => {
                write!(f, "干湿混合比例非法：{}（必须在 0.0 到 1.0 之间）", value)
            }
            Self::InvalidTrimDb { value } => {
                write!(
                    f,
                    "增益微调值非法：{} dB（必须在 {} 到 {} dB 之间）",
                    value, MIN_TRIM_DB, MAX_TRIM_DB
                )
            }
            Self::InvalidPan { value } => {
                write!(f, "声像位置非法：{}（必须在 -1.0 到 1.0 之间）", value)
            }
            Self::InvalidWidth { value } => {
                write!(f, "立体声宽度非法：{}（必须在 0.0 到 2.0 之间）", value)
            }
            Self::InvalidOversampling { factor } => {
                write!(f, "过采样倍率非法：{}（必须为 2 的幂且大于等于 1）", factor)
            }
            Self::InvalidQFactor { value } => {
                write!(f, "分频品质因数 Q 非法：{}（必须为有限正数）", value)
            }
            Self::InvalidCrossoverCount { count, limit } => {
                write!(f, "分频点数量非法：当前 {}，最多 {} 个", count, limit)
            }
            Self::CrossoverOutOfRange {
                freq_hz,
                min_hz,
                max_hz,
            } => {
                write!(
                    f,
                    "分频频率 {} Hz 超出允许范围（{} Hz 到 {} Hz）",
                    freq_hz, min_hz, max_hz
                )
            }
            Self::CrossoverNotAscending { prev_hz, next_hz } => {
                write!(
                    f,
                    "分频频率必须严格递增并保持最小间距：前值 {} Hz，后值 {} Hz",
                    prev_hz, next_hz
                )
            }
            Self::CrossoverBandMissing { band_index } => {
                write!(f, "分频频段索引越界或未定义：{}", band_index)
            }
            Self::CrossoverNotConfigured { branch_id } => {
                write!(f, "{}启用了分频路由，但容器未配置分频网络", branch_id)
            }
            Self::MidSidePairingIncomplete {
                mid_count,
                side_count,
            } => {
                write!(
                    f,
                    "中侧路由配对不完整：中置支路 {} 条，侧边支路 {} 条",
                    mid_count, side_count
                )
            }
            Self::IncompatibleChannelLayout { required, actual } => {
                write!(
                    f,
                    "声道布局不兼容：期望 {}，实际 {}",
                    required.label(),
                    actual.label()
                )
            }
            Self::SelfLoopEdge { edge_id, branch_id } => {
                write!(
                    f,
                    "检测到自环连线 {}：{} 不能连接到自身",
                    edge_id, branch_id
                )
            }
            Self::BranchCycleDetected { path } => {
                let mut text = String::new();
                for (index, branch_id) in path.iter().enumerate() {
                    if index > 0 {
                        text.push_str(" -> ");
                    }
                    text.push_str(&format!("{}", branch_id));
                }
                write!(f, "检测到支路路由环路：{}", text)
            }
            Self::ContainerCycleDetected { path } => {
                let mut text = String::new();
                for (index, container_id) in path.iter().enumerate() {
                    if index > 0 {
                        text.push_str(" -> ");
                    }
                    text.push_str(&format!("{}", container_id));
                }
                write!(f, "检测到容器嵌套环路：{}", text)
            }
            Self::LatencyOverflow { branch_id } => {
                write!(f, "{}的累计延时计算发生整数溢出", branch_id)
            }
            Self::DelayLimitExceeded { limit, actual } => {
                write!(
                    f,
                    "延时补偿采样点数超出上限：当前 {}，上限 {}",
                    actual, limit
                )
            }
            Self::BufferLengthMismatch {
                left_len,
                right_len,
            } => {
                write!(
                    f,
                    "左右声道缓冲长度不一致：左声道 {}，右声道 {}",
                    left_len, right_len
                )
            }
            Self::InvalidTapDelay { samples } => {
                write!(f, "延时线采样点参数非法：{}", samples)
            }
            Self::InvalidSnapshotVersion { required, actual } => {
                write!(f, "快照版本不匹配：期望 {}，实际 {}", required, actual)
            }
        }
    }
}

impl std::error::Error for SplitterError {}

pub type SplitterResult<T> = Result<T, SplitterError>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChannelLayout {
    Mono,
    Stereo,
    MidSide,
    Surround51,
    Custom(u16),
}

impl ChannelLayout {
    pub fn channel_count(self) -> u16 {
        match self {
            Self::Mono => 1,
            Self::Stereo => 2,
            Self::MidSide => 2,
            Self::Surround51 => 6,
            Self::Custom(count) => count,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Mono => "单声道",
            Self::Stereo => "立体声",
            Self::MidSide => "中侧声道",
            Self::Surround51 => "5.1环绕声",
            Self::Custom(_) => "自定义声道",
        }
    }

    pub fn is_compatible_with(self, other: Self) -> bool {
        if self == other {
            return true;
        }
        matches!(
            (self, other),
            (Self::Stereo, Self::MidSide)
                | (Self::MidSide, Self::Stereo)
                | (Self::Mono, Self::Stereo)
                | (Self::Stereo, Self::Mono)
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BranchRoutingMode {
    FullBand,
    CrossoverBand { band_index: usize },
    MidOnly,
    SideOnly,
    LeftOnly,
    RightOnly,
    DualMono,
}

impl BranchRoutingMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::FullBand => "全频带",
            Self::CrossoverBand { .. } => "分频带",
            Self::MidOnly => "仅中置(M)",
            Self::SideOnly => "仅侧边(S)",
            Self::LeftOnly => "仅左声道",
            Self::RightOnly => "仅右声道",
            Self::DualMono => "双单声道",
        }
    }

    pub fn is_mid_side(self) -> bool {
        matches!(self, Self::MidOnly | Self::SideOnly)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CrossoverSlope {
    Db6PerOct,
    Db12PerOct,
    Db18PerOct,
    Db24PerOct,
    Db48PerOct,
    LinearPhase,
}

impl CrossoverSlope {
    pub fn order(self) -> u8 {
        match self {
            Self::Db6PerOct => 1,
            Self::Db12PerOct => 2,
            Self::Db18PerOct => 3,
            Self::Db24PerOct => 4,
            Self::Db48PerOct => 8,
            Self::LinearPhase => 6,
        }
    }

    pub fn inherent_latency_samples(self, sample_rate_hz: u32) -> u64 {
        match self {
            Self::LinearPhase => u64::from(sample_rate_hz / 40),
            Self::Db48PerOct => 16,
            Self::Db24PerOct => 8,
            Self::Db18PerOct => 6,
            Self::Db12PerOct => 4,
            Self::Db6PerOct => 2,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Db6PerOct => "6 dB/倍频程",
            Self::Db12PerOct => "12 dB/倍频程",
            Self::Db18PerOct => "18 dB/倍频程",
            Self::Db24PerOct => "24 dB/倍频程",
            Self::Db48PerOct => "48 dB/倍频程",
            Self::LinearPhase => "线性相位",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MixLaw {
    Linear,
    EqualPower,
    EqualPowerCosSin,
    MidSideBalanced,
    ConstantGainCompensation,
}

impl MixLaw {
    pub fn label(self) -> &'static str {
        match self {
            Self::Linear => "线性混合",
            Self::EqualPower => "等功率平方根",
            Self::EqualPowerCosSin => "等功率余弦正弦",
            Self::MidSideBalanced => "中侧平衡混合",
            Self::ConstantGainCompensation => "恒定增益补偿",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AlignmentPolicy {
    AutoLongestBranch,
    ManualFixedSamples(u64),
    Disabled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PhasePolarity {
    Normal,
    Inverted,
}

impl PhasePolarity {
    pub fn multiplier(self) -> f64 {
        match self {
            Self::Normal => 1.0,
            Self::Inverted => -1.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SoloBehavior {
    Exclusive,
    Additive,
    DimOthers,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TapPoint {
    PreFader,
    PostFader,
    PostDelay,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PluginCategory {
    Equalizer,
    Dynamics,
    Saturation,
    Delay,
    Reverb,
    Modulation,
    Imaging,
    Utility,
    Analyzer,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WetDryGains {
    pub dry_gain: f64,
    pub wet_gain: f64,
    pub power_sum: f64,
    pub peak_sum: f64,
    pub law: MixLaw,
}

pub fn validate_wet_ratio(ratio: f64) -> SplitterResult<f64> {
    if !ratio.is_finite() || !(0.0..=1.0).contains(&ratio) {
        return Err(SplitterError::InvalidWetRatio { value: ratio });
    }
    Ok(ratio)
}

pub fn validate_trim_db(db: f64) -> SplitterResult<f64> {
    if !db.is_finite() || !(MIN_TRIM_DB..=MAX_TRIM_DB).contains(&db) {
        return Err(SplitterError::InvalidTrimDb { value: db });
    }
    Ok(db)
}

pub fn validate_pan(pan: f64) -> SplitterResult<f64> {
    if !pan.is_finite() || !(-1.0..=1.0).contains(&pan) {
        return Err(SplitterError::InvalidPan { value: pan });
    }
    Ok(pan)
}

pub fn validate_width(width: f64) -> SplitterResult<f64> {
    if !width.is_finite() || !(0.0..=2.0).contains(&width) {
        return Err(SplitterError::InvalidWidth { value: width });
    }
    Ok(width)
}

pub fn validate_sample_rate(rate_hz: u32) -> SplitterResult<u32> {
    if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&rate_hz) {
        return Err(SplitterError::InvalidSampleRate { rate_hz });
    }
    Ok(rate_hz)
}

pub fn validate_oversampling_factor(factor: u32) -> SplitterResult<u32> {
    if factor == 0 || !factor.is_power_of_two() || factor > 64 {
        return Err(SplitterError::InvalidOversampling { factor });
    }
    Ok(factor)
}

pub fn db_to_linear(db: f64) -> f64 {
    if !db.is_finite() || db <= MIN_TRIM_DB {
        return 0.0;
    }
    10.0_f64.powf(db / 20.0)
}

pub fn linear_to_db(linear: f64) -> f64 {
    if !linear.is_finite() || linear <= EPSILON_F64 {
        return MIN_TRIM_DB;
    }
    let raw = 20.0 * linear.log10();
    if raw < MIN_TRIM_DB {
        MIN_TRIM_DB
    } else if raw > MAX_TRIM_DB {
        MAX_TRIM_DB
    } else {
        raw
    }
}

pub fn samples_to_ms(samples: u64, sample_rate_hz: u32) -> f64 {
    if sample_rate_hz == 0 {
        return 0.0;
    }
    (samples as f64) * 1000.0 / (sample_rate_hz as f64)
}

pub fn ms_to_samples(ms: f64, sample_rate_hz: u32) -> u64 {
    if !ms.is_finite() || ms <= 0.0 || sample_rate_hz == 0 {
        return 0;
    }
    ((ms / 1000.0) * (sample_rate_hz as f64)).round() as u64
}

pub fn compute_wet_dry_gains(wet_ratio: f64, law: MixLaw) -> SplitterResult<WetDryGains> {
    let wet = validate_wet_ratio(wet_ratio)?;
    let dry = 1.0 - wet;
    let (dry_gain, wet_gain) = match law {
        MixLaw::Linear => (dry, wet),
        MixLaw::EqualPower => (dry.sqrt(), wet.sqrt()),
        MixLaw::EqualPowerCosSin => {
            let angle = wet * HALF_PI;
            (angle.cos(), angle.sin())
        }
        MixLaw::MidSideBalanced => {
            let angle = wet * HALF_PI;
            let scale = 1.0 / (angle.cos().powi(2) + angle.sin().powi(2)).sqrt();
            (angle.cos() * scale, angle.sin() * scale)
        }
        MixLaw::ConstantGainCompensation => {
            let angle = wet * HALF_PI;
            let raw_dry = angle.cos();
            let raw_wet = angle.sin();
            let sum = raw_dry + raw_wet;
            if sum <= EPSILON_F64 {
                (0.0, 0.0)
            } else {
                let comp = 1.0 / sum;
                (raw_dry * comp, raw_wet * comp)
            }
        }
    };
    let power_sum = dry_gain * dry_gain + wet_gain * wet_gain;
    let peak_sum = dry_gain + wet_gain;
    Ok(WetDryGains {
        dry_gain,
        wet_gain,
        power_sum,
        peak_sum,
        law,
    })
}

pub fn compute_pan_gains(pan: f64) -> SplitterResult<(f64, f64)> {
    let checked = validate_pan(pan)?;
    let normalized = (checked + 1.0) * 0.5;
    let angle = normalized * HALF_PI;
    Ok((angle.cos(), angle.sin()))
}

#[derive(Debug, Clone, PartialEq)]
pub struct PluginSlotSpec {
    pub id: PluginSlotId,
    pub name: String,
    pub category: PluginCategory,
    pub bypassed: bool,
    pub enabled: bool,
    pub algorithmic_latency_samples: u64,
    pub lookahead_samples: u64,
    pub oversampling_factor: u32,
    pub tail_samples: u64,
    pub internal_wet_ratio: f64,
    pub cpu_weight: f64,
    pub channel_layout: ChannelLayout,
}

impl PluginSlotSpec {
    pub fn new(
        id: PluginSlotId,
        name: String,
        category: PluginCategory,
        algorithmic_latency_samples: u64,
        channel_layout: ChannelLayout,
    ) -> SplitterResult<Self> {
        if id.0 == 0 {
            return Err(SplitterError::InvalidIdentifier {
                kind: "插件槽位",
                id: id.0,
            });
        }
        if name.trim().is_empty() {
            return Err(SplitterError::EmptyName {
                kind: "插件槽位"
            });
        }
        Ok(Self {
            id,
            name,
            category,
            bypassed: false,
            enabled: true,
            algorithmic_latency_samples,
            lookahead_samples: 0,
            oversampling_factor: 1,
            tail_samples: 0,
            internal_wet_ratio: 1.0,
            cpu_weight: 1.0,
            channel_layout,
        })
    }

    pub fn validate(&self) -> SplitterResult<()> {
        if self.id.0 == 0 {
            return Err(SplitterError::InvalidIdentifier {
                kind: "插件槽位",
                id: self.id.0,
            });
        }
        if self.name.trim().is_empty() {
            return Err(SplitterError::EmptyName {
                kind: "插件槽位"
            });
        }
        validate_oversampling_factor(self.oversampling_factor)?;
        validate_wet_ratio(self.internal_wet_ratio)?;
        if !self.cpu_weight.is_finite() || self.cpu_weight < 0.0 {
            return Err(SplitterError::InvalidTrimDb {
                value: self.cpu_weight,
            });
        }
        Ok(())
    }

    pub fn is_active(&self) -> bool {
        self.enabled && !self.bypassed
    }

    pub fn effective_latency_samples(&self, branch_id: BranchId) -> SplitterResult<u64> {
        if !self.is_active() {
            return Ok(0);
        }
        let oversampling_latency = if self.oversampling_factor > 1 {
            u64::from(self.oversampling_factor.trailing_zeros()) * 16
        } else {
            0
        };
        self.algorithmic_latency_samples
            .checked_add(self.lookahead_samples)
            .and_then(|val| val.checked_add(oversampling_latency))
            .ok_or(SplitterError::LatencyOverflow { branch_id })
    }

    pub fn effective_tail_samples(&self) -> u64 {
        if !self.is_active() {
            return 0;
        }
        self.tail_samples
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BranchMixState {
    pub gain_db: f64,
    pub pan: f64,
    pub mute: bool,
    pub solo: bool,
    pub polarity: PhasePolarity,
    pub wet_ratio: f64,
    pub send_level_db: f64,
    pub stereo_width: f64,
}

impl Default for BranchMixState {
    fn default() -> Self {
        Self {
            gain_db: 0.0,
            pan: 0.0,
            mute: false,
            solo: false,
            polarity: PhasePolarity::Normal,
            wet_ratio: 1.0,
            send_level_db: 0.0,
            stereo_width: 1.0,
        }
    }
}

impl BranchMixState {
    pub fn validate(&self) -> SplitterResult<()> {
        validate_trim_db(self.gain_db)?;
        validate_pan(self.pan)?;
        validate_wet_ratio(self.wet_ratio)?;
        validate_trim_db(self.send_level_db)?;
        validate_width(self.stereo_width)?;
        Ok(())
    }

    pub fn effective_stereo_gains(&self, dim_factor: f64) -> SplitterResult<(f64, f64)> {
        self.validate()?;
        if self.mute {
            return Ok((0.0, 0.0));
        }
        let base_gain = db_to_linear(self.gain_db) * self.polarity.multiplier() * dim_factor;
        let (left_pan, right_pan) = compute_pan_gains(self.pan)?;
        Ok((base_gain * left_pan, base_gain * right_pan))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParallelBranchSpec {
    pub id: BranchId,
    pub label: String,
    pub routing_mode: BranchRoutingMode,
    pub slots: Vec<PluginSlotSpec>,
    pub nested_container: Option<ContainerId>,
    pub mix_state: BranchMixState,
    pub manual_delay_offset_samples: u64,
    pub sidechain_enabled: bool,
    pub order_index: u32,
}

impl ParallelBranchSpec {
    pub fn new(
        id: BranchId,
        label: String,
        routing_mode: BranchRoutingMode,
        order_index: u32,
    ) -> SplitterResult<Self> {
        if id.0 == 0 {
            return Err(SplitterError::InvalidIdentifier {
                kind: "并行支路",
                id: id.0,
            });
        }
        if label.trim().is_empty() {
            return Err(SplitterError::EmptyName {
                kind: "并行支路"
            });
        }
        Ok(Self {
            id,
            label,
            routing_mode,
            slots: Vec::new(),
            nested_container: None,
            mix_state: BranchMixState::default(),
            manual_delay_offset_samples: 0,
            sidechain_enabled: false,
            order_index,
        })
    }

    pub fn add_slot(&mut self, slot: PluginSlotSpec) -> SplitterResult<()> {
        slot.validate()?;
        if self.slots.len() >= MAX_SLOTS_PER_BRANCH {
            return Err(SplitterError::SlotLimitExceeded {
                branch_id: self.id,
                limit: MAX_SLOTS_PER_BRANCH,
                actual: self.slots.len() + 1,
            });
        }
        if self.slots.iter().any(|existing| existing.id == slot.id) {
            return Err(SplitterError::DuplicateSlot {
                branch_id: self.id,
                slot_id: slot.id,
            });
        }
        self.slots.push(slot);
        Ok(())
    }

    pub fn remove_slot(&mut self, slot_id: PluginSlotId) -> SplitterResult<PluginSlotSpec> {
        let position = self
            .slots
            .iter()
            .position(|slot| slot.id == slot_id)
            .ok_or(SplitterError::MissingSlot {
                branch_id: self.id,
                slot_id,
            })?;
        Ok(self.slots.remove(position))
    }

    pub fn local_latency_samples(&self) -> SplitterResult<u64> {
        let mut total = self.manual_delay_offset_samples;
        for slot in &self.slots {
            let slot_latency = slot.effective_latency_samples(self.id)?;
            total = total
                .checked_add(slot_latency)
                .ok_or(SplitterError::LatencyOverflow { branch_id: self.id })?;
        }
        if total > MAX_DELAY_SAMPLES {
            return Err(SplitterError::DelayLimitExceeded {
                limit: MAX_DELAY_SAMPLES,
                actual: total,
            });
        }
        Ok(total)
    }

    pub fn max_tail_samples(&self) -> u64 {
        let mut max_tail = 0_u64;
        for slot in &self.slots {
            let tail = slot.effective_tail_samples();
            if tail > max_tail {
                max_tail = tail;
            }
        }
        max_tail
    }

    pub fn total_cpu_weight(&self) -> f64 {
        let mut total = 0.0;
        for slot in &self.slots {
            if slot.is_active() {
                total += slot.cpu_weight;
            }
        }
        total
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RoutingEdge {
    pub id: RoutingEdgeId,
    pub from_branch: BranchId,
    pub to_branch: BranchId,
    pub send_gain_db: f64,
    pub tap_point: TapPoint,
    pub enabled: bool,
}

impl RoutingEdge {
    pub fn new(
        id: RoutingEdgeId,
        from_branch: BranchId,
        to_branch: BranchId,
        send_gain_db: f64,
        tap_point: TapPoint,
    ) -> SplitterResult<Self> {
        if id.0 == 0 {
            return Err(SplitterError::InvalidIdentifier {
                kind: "路由连线",
                id: id.0,
            });
        }
        validate_trim_db(send_gain_db)?;
        if from_branch == to_branch {
            return Err(SplitterError::SelfLoopEdge {
                edge_id: id,
                branch_id: from_branch,
            });
        }
        Ok(Self {
            id,
            from_branch,
            to_branch,
            send_gain_db,
            tap_point,
            enabled: true,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CrossoverBandSpec {
    pub id: CrossoverBandId,
    pub band_index: usize,
    pub low_hz: f64,
    pub high_hz: f64,
    pub center_hz: f64,
    pub bandwidth_octaves: f64,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CrossoverConfig {
    pub sample_rate_hz: u32,
    pub split_frequencies_hz: Vec<f64>,
    pub slope: CrossoverSlope,
    pub phase_compensated: bool,
    pub q_factor: f64,
}

impl CrossoverConfig {
    pub fn new(
        sample_rate_hz: u32,
        split_frequencies_hz: Vec<f64>,
        slope: CrossoverSlope,
        phase_compensated: bool,
        q_factor: f64,
    ) -> SplitterResult<Self> {
        let config = Self {
            sample_rate_hz,
            split_frequencies_hz,
            slope,
            phase_compensated,
            q_factor,
        };
        config.validate()?;
        Ok(config)
    }

    pub fn validate(&self) -> SplitterResult<()> {
        validate_sample_rate(self.sample_rate_hz)?;
        if !self.q_factor.is_finite() || self.q_factor <= 0.0 || self.q_factor > 10.0 {
            return Err(SplitterError::InvalidQFactor {
                value: self.q_factor,
            });
        }
        let max_splits = MAX_CROSSOVER_BANDS - 1;
        if self.split_frequencies_hz.is_empty() || self.split_frequencies_hz.len() > max_splits {
            return Err(SplitterError::InvalidCrossoverCount {
                count: self.split_frequencies_hz.len(),
                limit: max_splits,
            });
        }
        let nyquist = (self.sample_rate_hz as f64) * 0.5;
        let max_hz = nyquist * 0.95;
        let mut prev = 0.0;
        for (index, freq) in self.split_frequencies_hz.iter().copied().enumerate() {
            if !freq.is_finite() || freq < MIN_CROSSOVER_HZ || freq > max_hz {
                return Err(SplitterError::CrossoverOutOfRange {
                    freq_hz: freq,
                    min_hz: MIN_CROSSOVER_HZ,
                    max_hz,
                });
            }
            if index > 0 && freq < prev * MIN_CROSSOVER_RATIO {
                return Err(SplitterError::CrossoverNotAscending {
                    prev_hz: prev,
                    next_hz: freq,
                });
            }
            prev = freq;
        }
        Ok(())
    }

    pub fn band_count(&self) -> usize {
        self.split_frequencies_hz.len() + 1
    }

    pub fn inherent_latency_samples(&self) -> u64 {
        if self.phase_compensated {
            self.slope.inherent_latency_samples(self.sample_rate_hz)
        } else {
            0
        }
    }

    pub fn build_bands(&self) -> SplitterResult<Vec<CrossoverBandSpec>> {
        self.validate()?;
        let nyquist = (self.sample_rate_hz as f64) * 0.5;
        let mut bands = Vec::with_capacity(self.band_count());
        let total_bands = self.band_count();
        for index in 0..total_bands {
            let low_hz = if index == 0 {
                MIN_CROSSOVER_HZ
            } else {
                self.split_frequencies_hz[index - 1]
            };
            let high_hz = if index + 1 == total_bands {
                nyquist
            } else {
                self.split_frequencies_hz[index]
            };
            let center_hz = (low_hz * high_hz).sqrt();
            let bandwidth_octaves = (high_hz / low_hz).log2();
            let label = if total_bands == 2 {
                if index == 0 {
                    String::from("低频")
                } else {
                    String::from("高频")
                }
            } else if total_bands == 3 {
                match index {
                    0 => String::from("低频"),
                    1 => String::from("中频"),
                    _ => String::from("高频"),
                }
            } else {
                format!("频段{}", index + 1)
            };
            bands.push(CrossoverBandSpec {
                id: CrossoverBandId((index + 1) as u64),
                band_index: index,
                low_hz,
                high_hz,
                center_hz,
                bandwidth_octaves,
                label,
            });
        }
        Ok(bands)
    }

    pub fn classify_frequency_band(&self, freq_hz: f64) -> SplitterResult<usize> {
        self.validate()?;
        for (index, split_hz) in self.split_frequencies_hz.iter().copied().enumerate() {
            if freq_hz < split_hz {
                return Ok(index);
            }
        }
        Ok(self.split_frequencies_hz.len())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MidSideFrame {
    pub mid: f64,
    pub side: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StereoFrame {
    pub left: f64,
    pub right: f64,
}

impl StereoFrame {
    pub fn zero() -> Self {
        Self {
            left: 0.0,
            right: 0.0,
        }
    }

    pub fn add_assign(&mut self, other: Self) {
        self.left += other.left;
        self.right += other.right;
    }

    pub fn scale(self, factor: f64) -> Self {
        Self {
            left: self.left * factor,
            right: self.right * factor,
        }
    }
}

pub fn encode_mid_side(frame: StereoFrame) -> MidSideFrame {
    MidSideFrame {
        mid: (frame.left + frame.right) * INV_SQRT_2,
        side: (frame.left - frame.right) * INV_SQRT_2,
    }
}

pub fn decode_mid_side(frame: MidSideFrame) -> StereoFrame {
    StereoFrame {
        left: (frame.mid + frame.side) * INV_SQRT_2,
        right: (frame.mid - frame.side) * INV_SQRT_2,
    }
}

pub fn apply_stereo_width(frame: StereoFrame, width: f64) -> SplitterResult<StereoFrame> {
    let checked = validate_width(width)?;
    let encoded = encode_mid_side(frame);
    Ok(decode_mid_side(MidSideFrame {
        mid: encoded.mid,
        side: encoded.side * checked,
    }))
}

pub fn compute_stereo_correlation(left: &[f64], right: &[f64]) -> SplitterResult<f64> {
    if left.len() != right.len() {
        return Err(SplitterError::BufferLengthMismatch {
            left_len: left.len(),
            right_len: right.len(),
        });
    }
    let mut sum_lr = 0.0;
    let mut sum_ll = 0.0;
    let mut sum_rr = 0.0;
    for (l, r) in left.iter().copied().zip(right.iter().copied()) {
        sum_lr += l * r;
        sum_ll += l * l;
        sum_rr += r * r;
    }
    let denom = (sum_ll * sum_rr).sqrt();
    if denom <= EPSILON_F64 {
        return Ok(0.0);
    }
    Ok((sum_lr / denom).clamp(-1.0, 1.0))
}

#[derive(Debug, Clone, PartialEq)]
pub struct DelayLine {
    buffer: Vec<StereoFrame>,
    write_index: usize,
    delay_samples: usize,
}

impl DelayLine {
    pub fn new(delay_samples: u64) -> SplitterResult<Self> {
        if delay_samples > MAX_DELAY_SAMPLES {
            return Err(SplitterError::DelayLimitExceeded {
                limit: MAX_DELAY_SAMPLES,
                actual: delay_samples,
            });
        }
        let len = delay_samples as usize;
        let buffer = vec![StereoFrame::zero(); len];
        Ok(Self {
            buffer,
            write_index: 0,
            delay_samples: len,
        })
    }

    pub fn delay_samples(&self) -> usize {
        self.delay_samples
    }

    pub fn reset(&mut self) {
        for frame in &mut self.buffer {
            *frame = StereoFrame::zero();
        }
        self.write_index = 0;
    }

    pub fn process_frame(&mut self, input: StereoFrame) -> StereoFrame {
        if self.delay_samples == 0 {
            return input;
        }
        let output = self.buffer[self.write_index];
        self.buffer[self.write_index] = input;
        self.write_index = (self.write_index + 1) % self.delay_samples;
        output
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BranchDelayCompensation {
    pub branch_id: BranchId,
    pub raw_latency_samples: u64,
    pub target_latency_samples: u64,
    pub padding_samples: u64,
    pub alignment_error_samples: i64,
    pub tail_extension_samples: u64,
    pub compensated_total_samples: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AlignmentReport {
    pub container_id: ContainerId,
    pub policy: AlignmentPolicy,
    pub sample_rate_hz: u32,
    pub longest_branch_id: Option<BranchId>,
    pub max_branch_latency_samples: u64,
    pub max_branch_latency_ms: f64,
    pub dry_path_padding_samples: u64,
    pub branch_reports: BTreeMap<BranchId, BranchDelayCompensation>,
    pub total_container_latency_samples: u64,
    pub total_container_latency_ms: f64,
    pub all_aligned: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParallelSplitterContainer {
    pub id: ContainerId,
    pub name: String,
    pub sample_rate_hz: u32,
    pub channel_layout: ChannelLayout,
    pub mix_law: MixLaw,
    pub alignment_policy: AlignmentPolicy,
    pub global_wet_ratio: f64,
    pub global_bypass: bool,
    pub dry_path_polarity: PhasePolarity,
    pub dry_path_trim_db: f64,
    pub solo_behavior: SoloBehavior,
    pub crossover: Option<CrossoverConfig>,
    pub branches: BTreeMap<BranchId, ParallelBranchSpec>,
    pub edges: BTreeMap<RoutingEdgeId, RoutingEdge>,
    pub metadata: BTreeMap<String, String>,
}

impl ParallelSplitterContainer {
    pub fn new(
        id: ContainerId,
        name: String,
        sample_rate_hz: u32,
        channel_layout: ChannelLayout,
    ) -> SplitterResult<Self> {
        if id.0 == 0 {
            return Err(SplitterError::InvalidIdentifier {
                kind: "并行分流容器",
                id: id.0,
            });
        }
        if name.trim().is_empty() {
            return Err(SplitterError::EmptyName {
                kind: "并行分流容器",
            });
        }
        validate_sample_rate(sample_rate_hz)?;
        Ok(Self {
            id,
            name,
            sample_rate_hz,
            channel_layout,
            mix_law: MixLaw::EqualPowerCosSin,
            alignment_policy: AlignmentPolicy::AutoLongestBranch,
            global_wet_ratio: 0.5,
            global_bypass: false,
            dry_path_polarity: PhasePolarity::Normal,
            dry_path_trim_db: 0.0,
            solo_behavior: SoloBehavior::Exclusive,
            crossover: None,
            branches: BTreeMap::new(),
            edges: BTreeMap::new(),
            metadata: BTreeMap::new(),
        })
    }

    pub fn add_branch(&mut self, branch: ParallelBranchSpec) -> SplitterResult<()> {
        if self.branches.len() >= MAX_BRANCHES_PER_CONTAINER {
            return Err(SplitterError::BranchLimitExceeded {
                limit: MAX_BRANCHES_PER_CONTAINER,
                actual: self.branches.len() + 1,
            });
        }
        if self.branches.contains_key(&branch.id) {
            return Err(SplitterError::DuplicateBranch { id: branch.id });
        }
        branch.mix_state.validate()?;
        for slot in &branch.slots {
            slot.validate()?;
            if !self.channel_layout.is_compatible_with(slot.channel_layout) {
                return Err(SplitterError::IncompatibleChannelLayout {
                    required: self.channel_layout,
                    actual: slot.channel_layout,
                });
            }
        }
        self.branches.insert(branch.id, branch);
        Ok(())
    }

    pub fn remove_branch(&mut self, branch_id: BranchId) -> SplitterResult<ParallelBranchSpec> {
        let removed = self
            .branches
            .remove(&branch_id)
            .ok_or(SplitterError::MissingBranch { id: branch_id })?;
        self.edges
            .retain(|_, edge| edge.from_branch != branch_id && edge.to_branch != branch_id);
        Ok(removed)
    }

    pub fn add_edge(&mut self, edge: RoutingEdge) -> SplitterResult<()> {
        if self.edges.len() >= MAX_EDGES_PER_CONTAINER {
            return Err(SplitterError::EdgeLimitExceeded {
                limit: MAX_EDGES_PER_CONTAINER,
                actual: self.edges.len() + 1,
            });
        }
        if self.edges.contains_key(&edge.id) {
            return Err(SplitterError::DuplicateEdge { id: edge.id });
        }
        if edge.from_branch == edge.to_branch {
            return Err(SplitterError::SelfLoopEdge {
                edge_id: edge.id,
                branch_id: edge.from_branch,
            });
        }
        if !self.branches.contains_key(&edge.from_branch) {
            return Err(SplitterError::MissingBranch {
                id: edge.from_branch,
            });
        }
        if !self.branches.contains_key(&edge.to_branch) {
            return Err(SplitterError::MissingBranch { id: edge.to_branch });
        }
        validate_trim_db(edge.send_gain_db)?;
        self.edges.insert(edge.id, edge);
        Ok(())
    }

    pub fn remove_edge(&mut self, edge_id: RoutingEdgeId) -> SplitterResult<RoutingEdge> {
        self.edges
            .remove(&edge_id)
            .ok_or(SplitterError::MissingEdge { id: edge_id })
    }

    pub fn set_crossover(&mut self, config: CrossoverConfig) -> SplitterResult<()> {
        config.validate()?;
        if config.sample_rate_hz != self.sample_rate_hz {
            return Err(SplitterError::InvalidSampleRate {
                rate_hz: config.sample_rate_hz,
            });
        }
        self.crossover = Some(config);
        Ok(())
    }

    pub fn validate_routing(&self) -> SplitterResult<()> {
        validate_sample_rate(self.sample_rate_hz)?;
        validate_wet_ratio(self.global_wet_ratio)?;
        validate_trim_db(self.dry_path_trim_db)?;
        if self.branches.is_empty() {
            return Err(SplitterError::EmptyContainer { id: self.id });
        }
        if let Some(crossover) = &self.crossover {
            crossover.validate()?;
        }
        let mut mid_count = 0_usize;
        let mut side_count = 0_usize;
        for branch in self.branches.values() {
            branch.mix_state.validate()?;
            for slot in &branch.slots {
                slot.validate()?;
                if !self.channel_layout.is_compatible_with(slot.channel_layout) {
                    return Err(SplitterError::IncompatibleChannelLayout {
                        required: self.channel_layout,
                        actual: slot.channel_layout,
                    });
                }
            }
            match branch.routing_mode {
                BranchRoutingMode::CrossoverBand { band_index } => {
                    let crossover =
                        self.crossover
                            .as_ref()
                            .ok_or(SplitterError::CrossoverNotConfigured {
                                branch_id: branch.id,
                            })?;
                    if band_index >= crossover.band_count() {
                        return Err(SplitterError::CrossoverBandMissing { band_index });
                    }
                }
                BranchRoutingMode::MidOnly => mid_count += 1,
                BranchRoutingMode::SideOnly => side_count += 1,
                _ => {}
            }
        }
        if (mid_count > 0 && side_count == 0) || (side_count > 0 && mid_count == 0) {
            return Err(SplitterError::MidSidePairingIncomplete {
                mid_count,
                side_count,
            });
        }
        for edge in self.edges.values() {
            if edge.from_branch == edge.to_branch {
                return Err(SplitterError::SelfLoopEdge {
                    edge_id: edge.id,
                    branch_id: edge.from_branch,
                });
            }
            if !self.branches.contains_key(&edge.from_branch) {
                return Err(SplitterError::MissingBranch {
                    id: edge.from_branch,
                });
            }
            if !self.branches.contains_key(&edge.to_branch) {
                return Err(SplitterError::MissingBranch { id: edge.to_branch });
            }
        }
        self.topological_sort_branches().map(|_| ())
    }

    pub fn topological_sort_branches(&self) -> SplitterResult<Vec<BranchId>> {
        let mut adjacency: BTreeMap<BranchId, BTreeSet<BranchId>> = BTreeMap::new();
        let mut indegree: BTreeMap<BranchId, usize> = BTreeMap::new();
        for branch_id in self.branches.keys().copied() {
            adjacency.insert(branch_id, BTreeSet::new());
            indegree.insert(branch_id, 0);
        }
        for edge in self.edges.values() {
            if !edge.enabled {
                continue;
            }
            if let Some(neighbors) = adjacency.get_mut(&edge.from_branch) {
                if neighbors.insert(edge.to_branch) {
                    if let Some(deg) = indegree.get_mut(&edge.to_branch) {
                        *deg += 1;
                    }
                }
            }
        }
        if let Some(cycle) = detect_branch_cycle(&adjacency) {
            return Err(SplitterError::BranchCycleDetected { path: cycle });
        }
        let mut ready = BTreeSet::new();
        for (branch_id, deg) in &indegree {
            if *deg == 0 {
                ready.insert(*branch_id);
            }
        }
        let mut order = Vec::with_capacity(self.branches.len());
        while let Some(current) = ready.iter().next().copied() {
            ready.remove(&current);
            order.push(current);
            if let Some(neighbors) = adjacency.get(&current) {
                for next in neighbors.iter().copied() {
                    if let Some(deg) = indegree.get_mut(&next) {
                        *deg = deg.saturating_sub(1);
                        if *deg == 0 {
                            ready.insert(next);
                        }
                    }
                }
            }
        }
        Ok(order)
    }

    pub fn compute_alignment_report(
        &self,
        nested_latencies: &BTreeMap<ContainerId, u64>,
    ) -> SplitterResult<AlignmentReport> {
        self.validate_routing()?;
        let crossover_latency = self
            .crossover
            .as_ref()
            .map_or(0, CrossoverConfig::inherent_latency_samples);
        let mut raw_latencies: BTreeMap<BranchId, u64> = BTreeMap::new();
        let mut longest_branch_id = None;
        let mut max_branch_latency = 0_u64;
        for (branch_id, branch) in &self.branches {
            let local = branch.local_latency_samples()?;
            let nested = match branch.nested_container {
                Some(child_id) => nested_latencies.get(&child_id).copied().map_or(0, |v| v),
                None => 0,
            };
            let raw_total = local
                .checked_add(nested)
                .and_then(|val| val.checked_add(crossover_latency))
                .ok_or(SplitterError::LatencyOverflow {
                    branch_id: *branch_id,
                })?;
            if raw_total > MAX_DELAY_SAMPLES {
                return Err(SplitterError::DelayLimitExceeded {
                    limit: MAX_DELAY_SAMPLES,
                    actual: raw_total,
                });
            }
            if longest_branch_id.is_none() || raw_total > max_branch_latency {
                longest_branch_id = Some(*branch_id);
                max_branch_latency = raw_total;
            }
            raw_latencies.insert(*branch_id, raw_total);
        }
        let target_latency = match self.alignment_policy {
            AlignmentPolicy::AutoLongestBranch => max_branch_latency,
            AlignmentPolicy::ManualFixedSamples(fixed) => {
                if fixed > MAX_DELAY_SAMPLES {
                    return Err(SplitterError::DelayLimitExceeded {
                        limit: MAX_DELAY_SAMPLES,
                        actual: fixed,
                    });
                }
                fixed
            }
            AlignmentPolicy::Disabled => 0,
        };
        let mut branch_reports = BTreeMap::new();
        let mut all_aligned = true;
        for (branch_id, raw_latency) in raw_latencies {
            let (padding_samples, alignment_error_samples, compensated_total_samples) =
                match self.alignment_policy {
                    AlignmentPolicy::AutoLongestBranch => {
                        let pad = target_latency.saturating_sub(raw_latency);
                        (pad, 0, raw_latency + pad)
                    }
                    AlignmentPolicy::ManualFixedSamples(fixed) => {
                        if fixed >= raw_latency {
                            let pad = fixed - raw_latency;
                            (pad, 0, fixed)
                        } else {
                            all_aligned = false;
                            let diff = raw_latency.saturating_sub(fixed) as i64;
                            (0, diff, raw_latency)
                        }
                    }
                    AlignmentPolicy::Disabled => {
                        let err = raw_latency.saturating_sub(max_branch_latency) as i64;
                        if raw_latency != max_branch_latency {
                            all_aligned = false;
                        }
                        (0, err, raw_latency)
                    }
                };
            let tail_extension_samples = self
                .branches
                .get(&branch_id)
                .map_or(0, ParallelBranchSpec::max_tail_samples);
            branch_reports.insert(
                branch_id,
                BranchDelayCompensation {
                    branch_id,
                    raw_latency_samples: raw_latency,
                    target_latency_samples: target_latency,
                    padding_samples,
                    alignment_error_samples,
                    tail_extension_samples,
                    compensated_total_samples,
                },
            );
        }
        let dry_path_padding_samples = match self.alignment_policy {
            AlignmentPolicy::AutoLongestBranch => max_branch_latency,
            AlignmentPolicy::ManualFixedSamples(fixed) => fixed,
            AlignmentPolicy::Disabled => 0,
        };
        let total_container_latency_samples = match self.alignment_policy {
            AlignmentPolicy::AutoLongestBranch => max_branch_latency,
            AlignmentPolicy::ManualFixedSamples(fixed) => max_branch_latency.max(fixed),
            AlignmentPolicy::Disabled => max_branch_latency,
        };
        Ok(AlignmentReport {
            container_id: self.id,
            policy: self.alignment_policy,
            sample_rate_hz: self.sample_rate_hz,
            longest_branch_id,
            max_branch_latency_samples: max_branch_latency,
            max_branch_latency_ms: samples_to_ms(max_branch_latency, self.sample_rate_hz),
            dry_path_padding_samples,
            branch_reports,
            total_container_latency_samples,
            total_container_latency_ms: samples_to_ms(
                total_container_latency_samples,
                self.sample_rate_hz,
            ),
            all_aligned,
        })
    }
}

fn detect_branch_cycle(
    adjacency: &BTreeMap<BranchId, BTreeSet<BranchId>>,
) -> Option<Vec<BranchId>> {
    let mut color: BTreeMap<BranchId, u8> = BTreeMap::new();
    let mut stack = Vec::new();
    for node in adjacency.keys().copied() {
        if color.get(&node).copied().map_or(0, |v| v) == 0 {
            if let Some(cycle) = dfs_branch_cycle(node, adjacency, &mut color, &mut stack) {
                return Some(cycle);
            }
        }
    }
    None
}

fn dfs_branch_cycle(
    node: BranchId,
    adjacency: &BTreeMap<BranchId, BTreeSet<BranchId>>,
    color: &mut BTreeMap<BranchId, u8>,
    stack: &mut Vec<BranchId>,
) -> Option<Vec<BranchId>> {
    color.insert(node, 1);
    stack.push(node);
    if let Some(neighbors) = adjacency.get(&node) {
        for next in neighbors.iter().copied() {
            let state = color.get(&next).copied().map_or(0, |v| v);
            if state == 1 {
                let start = match stack.iter().position(|item| *item == next) {
                    Some(i) => i,
                    None => 0,
                };
                let mut cycle = stack[start..].to_vec();
                cycle.push(next);
                return Some(cycle);
            }
            if state == 0 {
                if let Some(cycle) = dfs_branch_cycle(next, adjacency, color, stack) {
                    return Some(cycle);
                }
            }
        }
    }
    stack.pop();
    color.insert(node, 2);
    None
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ContainerRegistry {
    pub containers: BTreeMap<ContainerId, ParallelSplitterContainer>,
}

impl ContainerRegistry {
    pub fn new() -> Self {
        Self {
            containers: BTreeMap::new(),
        }
    }

    pub fn insert(&mut self, container: ParallelSplitterContainer) -> SplitterResult<()> {
        if self.containers.len() >= MAX_CONTAINERS_IN_REGISTRY {
            return Err(SplitterError::RegistryLimitExceeded {
                limit: MAX_CONTAINERS_IN_REGISTRY,
                actual: self.containers.len() + 1,
            });
        }
        if self.containers.contains_key(&container.id) {
            return Err(SplitterError::DuplicateContainer { id: container.id });
        }
        self.containers.insert(container.id, container);
        Ok(())
    }

    pub fn get(&self, id: ContainerId) -> SplitterResult<&ParallelSplitterContainer> {
        self.containers
            .get(&id)
            .ok_or(SplitterError::MissingContainer { id })
    }

    pub fn validate_hierarchy(&self) -> SplitterResult<()> {
        let mut color: BTreeMap<ContainerId, u8> = BTreeMap::new();
        let mut stack = Vec::new();
        for id in self.containers.keys().copied() {
            if color.get(&id).copied().map_or(0, |v| v) == 0 {
                self.dfs_container_cycle(id, &mut color, &mut stack)?;
            }
        }
        Ok(())
    }

    fn dfs_container_cycle(
        &self,
        id: ContainerId,
        color: &mut BTreeMap<ContainerId, u8>,
        stack: &mut Vec<ContainerId>,
    ) -> SplitterResult<()> {
        color.insert(id, 1);
        stack.push(id);
        if stack.len() > MAX_NESTING_DEPTH {
            return Err(SplitterError::NestingDepthExceeded {
                limit: MAX_NESTING_DEPTH,
                actual: stack.len(),
            });
        }
        let container = self.get(id)?;
        for branch in container.branches.values() {
            if let Some(child_id) = branch.nested_container {
                if !self.containers.contains_key(&child_id) {
                    return Err(SplitterError::MissingContainer { id: child_id });
                }
                let state = color.get(&child_id).copied().map_or(0, |v| v);
                if state == 1 {
                    let start = match stack.iter().position(|item| *item == child_id) {
                        Some(i) => i,
                        None => 0,
                    };
                    let mut path = stack[start..].to_vec();
                    path.push(child_id);
                    return Err(SplitterError::ContainerCycleDetected { path });
                }
                if state == 0 {
                    self.dfs_container_cycle(child_id, color, stack)?;
                }
            }
        }
        stack.pop();
        color.insert(id, 2);
        Ok(())
    }

    pub fn resolve_all_latencies(&self) -> SplitterResult<BTreeMap<ContainerId, u64>> {
        self.validate_hierarchy()?;
        let mut memo = BTreeMap::new();
        let ids: Vec<ContainerId> = self.containers.keys().copied().collect();
        for id in ids {
            let _ = self.resolve_container_latency(id, &mut memo)?;
        }
        Ok(memo)
    }

    fn resolve_container_latency(
        &self,
        id: ContainerId,
        memo: &mut BTreeMap<ContainerId, u64>,
    ) -> SplitterResult<u64> {
        if let Some(cached) = memo.get(&id).copied() {
            return Ok(cached);
        }
        let container = self.get(id)?;
        let mut child_latencies = BTreeMap::new();
        for branch in container.branches.values() {
            if let Some(child_id) = branch.nested_container {
                let lat = self.resolve_container_latency(child_id, memo)?;
                child_latencies.insert(child_id, lat);
            }
        }
        let report = container.compute_alignment_report(&child_latencies)?;
        memo.insert(id, report.total_container_latency_samples);
        Ok(report.total_container_latency_samples)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ContainerExecutionPlan {
    pub container_id: ContainerId,
    pub topo_order: Vec<BranchId>,
    pub alignment_report: AlignmentReport,
    pub wet_dry_gains: WetDryGains,
    pub active_branch_ids: Vec<BranchId>,
    pub muted_branch_ids: Vec<BranchId>,
    pub solo_active: bool,
    pub total_cpu_weight: f64,
    pub estimated_delay_memory_bytes: usize,
}

pub fn build_execution_plan(
    container: &ParallelSplitterContainer,
    nested_latencies: &BTreeMap<ContainerId, u64>,
) -> SplitterResult<ContainerExecutionPlan> {
    let topo_order = container.topological_sort_branches()?;
    let alignment_report = container.compute_alignment_report(nested_latencies)?;
    let wet_dry_gains = compute_wet_dry_gains(container.global_wet_ratio, container.mix_law)?;
    let solo_active = container
        .branches
        .values()
        .any(|branch| branch.mix_state.solo);
    let mut active_branch_ids = Vec::new();
    let mut muted_branch_ids = Vec::new();
    let mut total_cpu_weight = 0.0;
    for branch_id in &topo_order {
        if let Some(branch) = container.branches.get(branch_id) {
            let is_muted = if solo_active {
                match container.solo_behavior {
                    SoloBehavior::Exclusive | SoloBehavior::Additive => {
                        !branch.mix_state.solo || branch.mix_state.mute
                    }
                    SoloBehavior::DimOthers => branch.mix_state.mute,
                }
            } else {
                branch.mix_state.mute
            };
            if is_muted || container.global_bypass {
                muted_branch_ids.push(*branch_id);
            } else {
                active_branch_ids.push(*branch_id);
                total_cpu_weight += branch.total_cpu_weight();
            }
        }
    }
    let mut total_delay_frames = alignment_report.dry_path_padding_samples as usize;
    for report in alignment_report.branch_reports.values() {
        total_delay_frames = total_delay_frames.saturating_add(report.padding_samples as usize);
    }
    let estimated_delay_memory_bytes =
        total_delay_frames.saturating_mul(core::mem::size_of::<StereoFrame>());
    Ok(ContainerExecutionPlan {
        container_id: container.id,
        topo_order,
        alignment_report,
        wet_dry_gains,
        active_branch_ids,
        muted_branch_ids,
        solo_active,
        total_cpu_weight,
        estimated_delay_memory_bytes,
    })
}

pub fn process_stereo_block(
    container: &ParallelSplitterContainer,
    nested_latencies: &BTreeMap<ContainerId, u64>,
    input_left: &[f64],
    input_right: &[f64],
) -> SplitterResult<(Vec<f64>, Vec<f64>)> {
    if input_left.len() != input_right.len() {
        return Err(SplitterError::BufferLengthMismatch {
            left_len: input_left.len(),
            right_len: input_right.len(),
        });
    }
    let plan = build_execution_plan(container, nested_latencies)?;
    let frame_count = input_left.len();
    if container.global_bypass {
        return Ok((input_left.to_vec(), input_right.to_vec()));
    }
    let mut dry_delay = DelayLine::new(plan.alignment_report.dry_path_padding_samples)?;
    let dry_trim =
        db_to_linear(container.dry_path_trim_db) * container.dry_path_polarity.multiplier();
    let mut branch_delays: BTreeMap<BranchId, DelayLine> = BTreeMap::new();
    for (branch_id, report) in &plan.alignment_report.branch_reports {
        branch_delays.insert(*branch_id, DelayLine::new(report.padding_samples)?);
    }
    let mut out_left = Vec::with_capacity(frame_count);
    let mut out_right = Vec::with_capacity(frame_count);
    let dim_factor = db_to_linear(DIM_GAIN_DB);
    for index in 0..frame_count {
        let input_frame = StereoFrame {
            left: input_left[index],
            right: input_right[index],
        };
        let aligned_dry = dry_delay.process_frame(input_frame).scale(dry_trim);
        let mut wet_sum = StereoFrame::zero();
        for branch_id in &plan.active_branch_ids {
            if let Some(branch) = container.branches.get(branch_id) {
                let raw_branch = match branch.routing_mode {
                    BranchRoutingMode::FullBand | BranchRoutingMode::CrossoverBand { .. } => {
                        input_frame
                    }
                    BranchRoutingMode::MidOnly => {
                        let ms = encode_mid_side(input_frame);
                        decode_mid_side(MidSideFrame {
                            mid: ms.mid,
                            side: 0.0,
                        })
                    }
                    BranchRoutingMode::SideOnly => {
                        let ms = encode_mid_side(input_frame);
                        decode_mid_side(MidSideFrame {
                            mid: 0.0,
                            side: ms.side,
                        })
                    }
                    BranchRoutingMode::LeftOnly => StereoFrame {
                        left: input_frame.left,
                        right: 0.0,
                    },
                    BranchRoutingMode::RightOnly => StereoFrame {
                        left: 0.0,
                        right: input_frame.right,
                    },
                    BranchRoutingMode::DualMono => {
                        let mono = (input_frame.left + input_frame.right) * 0.5;
                        StereoFrame {
                            left: mono,
                            right: mono,
                        }
                    }
                };
                let widened = apply_stereo_width(raw_branch, branch.mix_state.stereo_width)?;
                let effective_dim = if plan.solo_active
                    && container.solo_behavior == SoloBehavior::DimOthers
                    && !branch.mix_state.solo
                {
                    dim_factor
                } else {
                    1.0
                };
                let (gain_l, gain_r) = branch.mix_state.effective_stereo_gains(effective_dim)?;
                let branch_out = StereoFrame {
                    left: widened.left * gain_l,
                    right: widened.right * gain_r,
                };
                let delayed = if let Some(delay) = branch_delays.get_mut(branch_id) {
                    delay.process_frame(branch_out)
                } else {
                    branch_out
                };
                wet_sum.add_assign(delayed);
            }
        }
        let mixed_left = aligned_dry.left * plan.wet_dry_gains.dry_gain
            + wet_sum.left * plan.wet_dry_gains.wet_gain;
        let mixed_right = aligned_dry.right * plan.wet_dry_gains.dry_gain
            + wet_sum.right * plan.wet_dry_gains.wet_gain;
        out_left.push(mixed_left);
        out_right.push(mixed_right);
    }
    Ok((out_left, out_right))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DiagnosticSeverity {
    Info,
    Warning,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiagnosticEntry {
    pub code: &'static str,
    pub severity: DiagnosticSeverity,
    pub message: String,
    pub target_branch: Option<BranchId>,
}

pub fn audit_container(
    container: &ParallelSplitterContainer,
    nested_latencies: &BTreeMap<ContainerId, u64>,
) -> Vec<DiagnosticEntry> {
    let mut entries = Vec::new();
    match container.compute_alignment_report(nested_latencies) {
        Ok(report) => {
            if !report.all_aligned {
                entries.push(DiagnosticEntry {
                    code: "W129_ALIGN_MISMATCH",
                    severity: DiagnosticSeverity::Warning,
                    message: String::from("存在未完全延时对齐的并行支路，可能引发梳状滤波"),
                    target_branch: report.longest_branch_id,
                });
            }
            if report.total_container_latency_ms > HIGH_LATENCY_WARNING_MS {
                entries.push(DiagnosticEntry {
                    code: "W129_HIGH_LATENCY",
                    severity: DiagnosticSeverity::Warning,
                    message: format!(
                        "容器总延时偏高：{:.2} ms，建议在实时监听时启用低延时模式",
                        report.total_container_latency_ms
                    ),
                    target_branch: report.longest_branch_id,
                });
            }
        }
        Err(err) => {
            entries.push(DiagnosticEntry {
                code: "W129_VALIDATION_FAILED",
                severity: DiagnosticSeverity::Error,
                message: format!("{}", err),
                target_branch: None,
            });
            return entries;
        }
    }
    if container.dry_path_polarity == PhasePolarity::Inverted {
        entries.push(DiagnosticEntry {
            code: "W129_DRY_PHASE_INVERTED",
            severity: DiagnosticSeverity::Info,
            message: String::from("干声路径处于反相状态"),
            target_branch: None,
        });
    }
    if container.global_bypass {
        entries.push(DiagnosticEntry {
            code: "W129_GLOBAL_BYPASS",
            severity: DiagnosticSeverity::Info,
            message: String::from("容器处于全局旁通状态"),
            target_branch: None,
        });
    }
    for branch in container.branches.values() {
        if branch.mix_state.polarity == PhasePolarity::Inverted {
            entries.push(DiagnosticEntry {
                code: "W129_BRANCH_PHASE_INVERTED",
                severity: DiagnosticSeverity::Info,
                message: format!("{}处于反相状态，请确认相位叠加结果", branch.id),
                target_branch: Some(branch.id),
            });
        }
        if branch.slots.is_empty() && branch.nested_container.is_none() {
            entries.push(DiagnosticEntry {
                code: "W129_EMPTY_BRANCH",
                severity: DiagnosticSeverity::Info,
                message: format!("{}未加载插件或子容器", branch.id),
                target_branch: Some(branch.id),
            });
        }
    }
    entries
}

#[derive(Debug, Clone, PartialEq)]
pub struct ContainerSnapshot {
    pub version: u32,
    pub container_id: ContainerId,
    pub fingerprint: u64,
    pub branch_count: usize,
    pub edge_count: usize,
    pub global_wet_ratio: f64,
    pub total_latency_samples: u64,
    pub branch_ids: BTreeSet<BranchId>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SnapshotDiff {
    pub added_branches: Vec<BranchId>,
    pub removed_branches: Vec<BranchId>,
    pub latency_delta_samples: i64,
    pub wet_ratio_delta: f64,
    pub edge_count_delta: i64,
    pub fingerprint_changed: bool,
}

fn fnv1a_push_bytes(mut hash: u64, bytes: &[u8]) -> u64 {
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV1A_PRIME);
    }
    hash
}

pub fn take_snapshot(
    container: &ParallelSplitterContainer,
    nested_latencies: &BTreeMap<ContainerId, u64>,
) -> SplitterResult<ContainerSnapshot> {
    let report = container.compute_alignment_report(nested_latencies)?;
    let mut hash = FNV1A_OFFSET;
    hash = fnv1a_push_bytes(hash, &container.id.0.to_le_bytes());
    hash = fnv1a_push_bytes(hash, container.name.as_bytes());
    hash = fnv1a_push_bytes(hash, &container.sample_rate_hz.to_le_bytes());
    hash = fnv1a_push_bytes(hash, &container.global_wet_ratio.to_bits().to_le_bytes());
    hash = fnv1a_push_bytes(hash, &report.total_container_latency_samples.to_le_bytes());
    let mut branch_ids = BTreeSet::new();
    for (branch_id, branch) in &container.branches {
        branch_ids.insert(*branch_id);
        hash = fnv1a_push_bytes(hash, &branch_id.0.to_le_bytes());
        hash = fnv1a_push_bytes(hash, branch.label.as_bytes());
        hash = fnv1a_push_bytes(hash, &branch.mix_state.gain_db.to_bits().to_le_bytes());
    }
    for edge_id in container.edges.keys() {
        hash = fnv1a_push_bytes(hash, &edge_id.0.to_le_bytes());
    }
    Ok(ContainerSnapshot {
        version: 1,
        container_id: container.id,
        fingerprint: hash,
        branch_count: container.branches.len(),
        edge_count: container.edges.len(),
        global_wet_ratio: container.global_wet_ratio,
        total_latency_samples: report.total_container_latency_samples,
        branch_ids,
    })
}

pub fn diff_snapshots(
    before: &ContainerSnapshot,
    after: &ContainerSnapshot,
) -> SplitterResult<SnapshotDiff> {
    if before.version != 1 {
        return Err(SplitterError::InvalidSnapshotVersion {
            required: 1,
            actual: before.version,
        });
    }
    if after.version != 1 {
        return Err(SplitterError::InvalidSnapshotVersion {
            required: 1,
            actual: after.version,
        });
    }
    let added_branches = after
        .branch_ids
        .difference(&before.branch_ids)
        .copied()
        .collect();
    let removed_branches = before
        .branch_ids
        .difference(&after.branch_ids)
        .copied()
        .collect();
    let latency_delta_samples =
        (after.total_latency_samples as i64) - (before.total_latency_samples as i64);
    let wet_ratio_delta = after.global_wet_ratio - before.global_wet_ratio;
    let edge_count_delta = (after.edge_count as i64) - (before.edge_count as i64);
    Ok(SnapshotDiff {
        added_branches,
        removed_branches,
        latency_delta_samples,
        wet_ratio_delta,
        edge_count_delta,
        fingerprint_changed: before.fingerprint != after.fingerprint,
    })
}

#[cfg(test)]
mod tests;
