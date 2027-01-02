use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::f64::consts::FRAC_1_SQRT_2;
use std::fmt;

const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;
const MAX_CHAIN_ENDPOINTS: usize = 64;
const MAX_CHANNEL_COUNT: usize = 12;
const DEFAULT_MAX_GAIN_ABS: f64 = 1.5;
const DEFAULT_POWER_TOLERANCE: f64 = 0.05;
const DEFAULT_LFE_LEAKAGE_TOLERANCE: f64 = 0.0001;
const DEFAULT_SYMMETRY_TOLERANCE: f64 = 0.0001;
const DEFAULT_ENERGY_TARGET: f64 = 1.0;
const HALF_LINEAR: f64 = 0.5;
const SURROUND_FOLD_GAIN: f64 = 0.707_106_781_186_547_6;
const REAR_FOLD_GAIN: f64 = 0.5;
const HEIGHT_FOLD_GAIN: f64 = 0.5;
const MIN_NORM_EPS: f64 = 1.0e-12;
const MANIFEST_HEADER: &str = "BUS_WIDTH_NEGOTIATOR_MANIFEST_V1";

#[derive(Debug, Clone, PartialEq)]
pub enum BusNegotiatorError {
    EmptyEndpointId,
    InvalidEndpointId(String),
    DuplicateEndpointId(String),
    ChainTooLong {
        count: usize,
        max_allowed: usize,
    },
    EmptyChain,
    EmptyCapabilitySet {
        endpoint_id: String,
        side: String,
    },
    IncompatibleLayouts {
        source_id: String,
        sink_id: String,
        detail: String,
    },
    UnsupportedLayoutConversion {
        source: ChannelLayout,
        target: ChannelLayout,
    },
    MatrixDimensionMismatch {
        expected_rows: usize,
        expected_cols: usize,
        actual_rows: usize,
        actual_cols: usize,
    },
    IndexOutOfBounds {
        row: usize,
        col: usize,
        rows: usize,
        cols: usize,
    },
    NonFiniteCoefficient {
        row: usize,
        col: usize,
    },
    CoefficientOutOfRange {
        row: usize,
        col: usize,
        value: f64,
        max_abs: f64,
    },
    NonFiniteSample {
        channel_index: usize,
    },
    InputFrameLengthMismatch {
        expected: usize,
        actual: usize,
    },
    InvalidPolicyParameter {
        field: String,
        detail: String,
    },
    MatrixCompositionMismatch {
        first_target: ChannelLayout,
        second_source: ChannelLayout,
    },
    ManifestFormatError(String),
    ManifestChecksumMismatch {
        expected: u64,
        actual: u64,
    },
    AuditRejected {
        error_count: usize,
        summary: String,
    },
}

impl BusNegotiatorError {
    pub fn code_zh(&self) -> &'static str {
        match self {
            Self::EmptyEndpointId => "端点标识为空",
            Self::InvalidEndpointId(_) => "端点标识非法",
            Self::DuplicateEndpointId(_) => "端点标识重复",
            Self::ChainTooLong { .. } => "总线链路超长",
            Self::EmptyChain => "总线链路为空",
            Self::EmptyCapabilitySet { .. } => "声道能力集合为空",
            Self::IncompatibleLayouts { .. } => "声道布局不兼容",
            Self::UnsupportedLayoutConversion { .. } => "不支持的升降混转换",
            Self::MatrixDimensionMismatch { .. } => "矩阵维度不匹配",
            Self::IndexOutOfBounds { .. } => "矩阵索引越界",
            Self::NonFiniteCoefficient { .. } => "矩阵系数非有限值",
            Self::CoefficientOutOfRange { .. } => "矩阵系数超出范围",
            Self::NonFiniteSample { .. } => "音频采样非有限值",
            Self::InputFrameLengthMismatch { .. } => "输入帧声道数不匹配",
            Self::InvalidPolicyParameter { .. } => "审计策略参数非法",
            Self::MatrixCompositionMismatch { .. } => "级联矩阵布局不匹配",
            Self::ManifestFormatError(_) => "清单格式错误",
            Self::ManifestChecksumMismatch { .. } => "清单校验和不匹配",
            Self::AuditRejected { .. } => "矩阵审计未通过",
        }
    }
}

impl fmt::Display for BusNegotiatorError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyEndpointId => write!(f, "总线端点标识不能为空"),
            Self::InvalidEndpointId(id) => {
                write!(f, "总线端点标识包含非法字符或过长：{id}")
            }
            Self::DuplicateEndpointId(id) => {
                write!(f, "检测到重复的总线端点标识：{id}")
            }
            Self::ChainTooLong { count, max_allowed } => {
                write!(f, "总线链路端点数量为 {count}，超过上限 {max_allowed}")
            }
            Self::EmptyChain => write!(f, "总线协商链路至少需要两个端点"),
            Self::EmptyCapabilitySet { endpoint_id, side } => {
                write!(f, "端点 {endpoint_id} 的{side}声道能力集合为空")
            }
            Self::IncompatibleLayouts {
                source_id,
                sink_id,
                detail,
            } => {
                write!(
                    f,
                    "端点 {source_id} 与 {sink_id} 之间无法协商声道布局：{detail}"
                )
            }
            Self::UnsupportedLayoutConversion { source, target } => {
                write!(
                    f,
                    "暂不支持从 {} 到 {} 的升降混转换",
                    source.label_zh(),
                    target.label_zh()
                )
            }
            Self::MatrixDimensionMismatch {
                expected_rows,
                expected_cols,
                actual_rows,
                actual_cols,
            } => {
                write!(
                    f,
                    "系数矩阵维度不匹配：期望 {expected_rows}x{expected_cols}，实际 {actual_rows}x{actual_cols}"
                )
            }
            Self::IndexOutOfBounds {
                row,
                col,
                rows,
                cols,
            } => {
                write!(
                    f,
                    "矩阵访问索引越界：坐标 ({row}, {col}) 超出 {rows}x{cols}"
                )
            }
            Self::NonFiniteCoefficient { row, col } => {
                write!(f, "系数矩阵元素 ({row}, {col}) 为 NaN 或无穷大")
            }
            Self::CoefficientOutOfRange {
                row,
                col,
                value,
                max_abs,
            } => {
                write!(
                    f,
                    "系数矩阵元素 ({row}, {col}) 取值 {value:.6} 超出允许绝对值上限 {max_abs:.6}"
                )
            }
            Self::NonFiniteSample { channel_index } => {
                write!(f, "输入音频帧第 {channel_index} 声道采样为 NaN 或无穷大")
            }
            Self::InputFrameLengthMismatch { expected, actual } => {
                write!(f, "输入音频帧声道数不匹配：期望 {expected}，实际 {actual}")
            }
            Self::InvalidPolicyParameter { field, detail } => {
                write!(f, "审计策略字段 {field} 参数非法：{detail}")
            }
            Self::MatrixCompositionMismatch {
                first_target,
                second_source,
            } => {
                write!(
                    f,
                    "无法级联矩阵：前级输出布局 {} 与后级输入布局 {} 不一致",
                    first_target.label_zh(),
                    second_source.label_zh()
                )
            }
            Self::ManifestFormatError(detail) => {
                write!(f, "协商清单解析失败：{detail}")
            }
            Self::ManifestChecksumMismatch { expected, actual } => {
                write!(
                    f,
                    "协商清单校验和不一致：期望 {expected:016x}，实际 {actual:016x}"
                )
            }
            Self::AuditRejected {
                error_count,
                summary,
            } => {
                write!(
                    f,
                    "升降混矩阵审计未通过（{error_count} 项严重错误）：{summary}"
                )
            }
        }
    }
}

impl Error for BusNegotiatorError {}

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
    pub fn short_code(self) -> &'static str {
        match self {
            Self::Left => "L",
            Self::Right => "R",
            Self::Center => "C",
            Self::Lfe => "LFE",
            Self::LeftSurround => "Ls",
            Self::RightSurround => "Rs",
            Self::LeftRear => "Lrs",
            Self::RightRear => "Rrs",
            Self::TopFrontLeft => "Tfl",
            Self::TopFrontRight => "Tfr",
            Self::TopRearLeft => "Trl",
            Self::TopRearRight => "Trr",
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Left => "左前",
            Self::Right => "右前",
            Self::Center => "中置",
            Self::Lfe => "低频效果",
            Self::LeftSurround => "左环绕",
            Self::RightSurround => "右环绕",
            Self::LeftRear => "左后环绕",
            Self::RightRear => "右后环绕",
            Self::TopFrontLeft => "顶前左",
            Self::TopFrontRight => "顶前右",
            Self::TopRearLeft => "顶后左",
            Self::TopRearRight => "顶后右",
        }
    }

    pub fn is_lfe(self) -> bool {
        matches!(self, Self::Lfe)
    }

    pub fn is_height(self) -> bool {
        matches!(
            self,
            Self::TopFrontLeft | Self::TopFrontRight | Self::TopRearLeft | Self::TopRearRight
        )
    }

    pub fn is_center(self) -> bool {
        matches!(self, Self::Center)
    }

    pub fn is_left_side(self) -> bool {
        matches!(
            self,
            Self::Left
                | Self::LeftSurround
                | Self::LeftRear
                | Self::TopFrontLeft
                | Self::TopRearLeft
        )
    }

    pub fn is_right_side(self) -> bool {
        matches!(
            self,
            Self::Right
                | Self::RightSurround
                | Self::RightRear
                | Self::TopFrontRight
                | Self::TopRearRight
        )
    }

    pub fn pair_partner(self) -> Option<Self> {
        match self {
            Self::Left => Some(Self::Right),
            Self::Right => Some(Self::Left),
            Self::LeftSurround => Some(Self::RightSurround),
            Self::RightSurround => Some(Self::LeftSurround),
            Self::LeftRear => Some(Self::RightRear),
            Self::RightRear => Some(Self::LeftRear),
            Self::TopFrontLeft => Some(Self::TopFrontRight),
            Self::TopFrontRight => Some(Self::TopFrontLeft),
            Self::TopRearLeft => Some(Self::TopRearRight),
            Self::TopRearRight => Some(Self::TopRearLeft),
            Self::Center | Self::Lfe => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChannelLayout {
    Mono,
    Stereo,
    Lcr,
    Quad,
    Surround51,
    Atmos714,
}

static MONO_ROLES: [ChannelRole; 1] = [ChannelRole::Center];
static STEREO_ROLES: [ChannelRole; 2] = [ChannelRole::Left, ChannelRole::Right];
static LCR_ROLES: [ChannelRole; 3] = [ChannelRole::Left, ChannelRole::Right, ChannelRole::Center];
static QUAD_ROLES: [ChannelRole; 4] = [
    ChannelRole::Left,
    ChannelRole::Right,
    ChannelRole::LeftSurround,
    ChannelRole::RightSurround,
];
static SURROUND51_ROLES: [ChannelRole; 6] = [
    ChannelRole::Left,
    ChannelRole::Right,
    ChannelRole::Center,
    ChannelRole::Lfe,
    ChannelRole::LeftSurround,
    ChannelRole::RightSurround,
];
static ATMOS714_ROLES: [ChannelRole; 12] = [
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
];
static ALL_STANDARD_LAYOUTS: [ChannelLayout; 6] = [
    ChannelLayout::Mono,
    ChannelLayout::Stereo,
    ChannelLayout::Lcr,
    ChannelLayout::Quad,
    ChannelLayout::Surround51,
    ChannelLayout::Atmos714,
];

impl ChannelLayout {
    pub fn all_standard() -> &'static [ChannelLayout] {
        &ALL_STANDARD_LAYOUTS
    }

    pub fn channels(self) -> &'static [ChannelRole] {
        match self {
            Self::Mono => &MONO_ROLES,
            Self::Stereo => &STEREO_ROLES,
            Self::Lcr => &LCR_ROLES,
            Self::Quad => &QUAD_ROLES,
            Self::Surround51 => &SURROUND51_ROLES,
            Self::Atmos714 => &ATMOS714_ROLES,
        }
    }

    pub fn channel_count(self) -> usize {
        self.channels().len()
    }

    pub fn bed_channel_count(self) -> usize {
        self.channels().iter().filter(|role| !role.is_lfe()).count()
    }

    pub fn has_lfe(self) -> bool {
        self.channels().iter().any(|role| role.is_lfe())
    }

    pub fn has_height(self) -> bool {
        self.channels().iter().any(|role| role.is_height())
    }

    pub fn rank(self) -> u8 {
        match self {
            Self::Mono => 1,
            Self::Stereo => 2,
            Self::Lcr => 3,
            Self::Quad => 4,
            Self::Surround51 => 5,
            Self::Atmos714 => 6,
        }
    }

    pub fn short_name(self) -> &'static str {
        match self {
            Self::Mono => "Mono",
            Self::Stereo => "Stereo",
            Self::Lcr => "LCR",
            Self::Quad => "Quad",
            Self::Surround51 => "5.1",
            Self::Atmos714 => "7.1.4",
        }
    }

    pub fn parse_short_name(name: &str) -> Result<Self, BusNegotiatorError> {
        match name.trim() {
            "Mono" | "mono" | "1.0" => Ok(Self::Mono),
            "Stereo" | "stereo" | "2.0" => Ok(Self::Stereo),
            "LCR" | "Lcr" | "lcr" | "3.0" => Ok(Self::Lcr),
            "Quad" | "quad" | "4.0" => Ok(Self::Quad),
            "5.1" | "Surround51" => Ok(Self::Surround51),
            "7.1.4" | "Atmos714" => Ok(Self::Atmos714),
            other => Err(BusNegotiatorError::ManifestFormatError(format!(
                "无法识别的声道布局名称：{other}"
            ))),
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Mono => "单声道(Mono)",
            Self::Stereo => "立体声(Stereo)",
            Self::Lcr => "左中右(LCR)",
            Self::Quad => "四声道(Quad)",
            Self::Surround51 => "5.1 环绕声",
            Self::Atmos714 => "7.1.4 全景声",
        }
    }

    pub fn role_index(self, role: ChannelRole) -> Option<usize> {
        self.channels().iter().position(|item| *item == role)
    }

    pub fn layout_signature(self) -> u64 {
        let mut hash = FNV_OFFSET_BASIS;
        hash = fnv1a_update(hash, self.short_name().as_bytes());
        for role in self.channels() {
            hash = fnv1a_update(hash, b"|");
            hash = fnv1a_update(hash, role.short_code().as_bytes());
        }
        hash
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BusEndpointId(String);

impl BusEndpointId {
    pub fn new(raw: &str) -> Result<Self, BusNegotiatorError> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(BusNegotiatorError::EmptyEndpointId);
        }
        if trimmed.len() > 64 {
            return Err(BusNegotiatorError::InvalidEndpointId(trimmed.to_string()));
        }
        let valid = trimmed.chars().all(|ch| {
            ch.is_ascii_alphanumeric() || ch == '_' || ch == '-' || ch == '.' || ch == ':'
        });
        if !valid {
            return Err(BusNegotiatorError::InvalidEndpointId(trimmed.to_string()));
        }
        Ok(Self(trimmed.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for BusEndpointId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NegotiationPreference {
    MaximizeQuality,
    PreserveSourceWidth,
    MinimizeBandwidth,
    PreferTargetLayout,
}

impl NegotiationPreference {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::MaximizeQuality => "最高声道规格优先",
            Self::PreserveSourceWidth => "保留源声道宽度优先",
            Self::MinimizeBandwidth => "最小声道带宽优先",
            Self::PreferTargetLayout => "目标端首选布局优先",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MatrixDirection {
    Identity,
    Upmix,
    Downmix,
}

impl MatrixDirection {
    pub fn classify(source: ChannelLayout, target: ChannelLayout) -> Self {
        if source == target {
            Self::Identity
        } else if target.channel_count() > source.channel_count() {
            Self::Upmix
        } else {
            Self::Downmix
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Identity => "直通",
            Self::Upmix => "升混",
            Self::Downmix => "降混",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BusCapabilityProfile {
    pub endpoint_id: BusEndpointId,
    pub supported_inputs: BTreeSet<ChannelLayout>,
    pub supported_outputs: BTreeSet<ChannelLayout>,
    pub preferred_layout: Option<ChannelLayout>,
    pub allow_upmix: bool,
    pub allow_downmix: bool,
    pub allow_lfe_drop: bool,
    pub allow_height_fold: bool,
}

impl BusCapabilityProfile {
    pub fn new(
        endpoint_id: BusEndpointId,
        supported_inputs: BTreeSet<ChannelLayout>,
        supported_outputs: BTreeSet<ChannelLayout>,
    ) -> Result<Self, BusNegotiatorError> {
        if supported_inputs.is_empty() {
            return Err(BusNegotiatorError::EmptyCapabilitySet {
                endpoint_id: endpoint_id.as_str().to_string(),
                side: "输入".to_string(),
            });
        }
        if supported_outputs.is_empty() {
            return Err(BusNegotiatorError::EmptyCapabilitySet {
                endpoint_id: endpoint_id.as_str().to_string(),
                side: "输出".to_string(),
            });
        }
        Ok(Self {
            endpoint_id,
            supported_inputs,
            supported_outputs,
            preferred_layout: None,
            allow_upmix: true,
            allow_downmix: true,
            allow_lfe_drop: false,
            allow_height_fold: true,
        })
    }

    pub fn symmetric(
        endpoint_id: BusEndpointId,
        layouts: &[ChannelLayout],
    ) -> Result<Self, BusNegotiatorError> {
        let mut set = BTreeSet::new();
        for layout in layouts {
            set.insert(*layout);
        }
        Self::new(endpoint_id, set.clone(), set)
    }

    pub fn with_preferred_layout(mut self, layout: ChannelLayout) -> Self {
        self.preferred_layout = Some(layout);
        self
    }

    pub fn with_flags(
        mut self,
        allow_upmix: bool,
        allow_downmix: bool,
        allow_lfe_drop: bool,
        allow_height_fold: bool,
    ) -> Self {
        self.allow_upmix = allow_upmix;
        self.allow_downmix = allow_downmix;
        self.allow_lfe_drop = allow_lfe_drop;
        self.allow_height_fold = allow_height_fold;
        self
    }

    pub fn supports_input(&self, layout: ChannelLayout) -> bool {
        self.supported_inputs.contains(&layout)
    }

    pub fn supports_output(&self, layout: ChannelLayout) -> bool {
        self.supported_outputs.contains(&layout)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NegotiationDecision {
    pub source_id: BusEndpointId,
    pub sink_id: BusEndpointId,
    pub source_layout: ChannelLayout,
    pub sink_layout: ChannelLayout,
    pub direction: MatrixDirection,
    pub used_intersection: bool,
    pub warnings_zh: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChainNegotiationPlan {
    pub preference: NegotiationPreference,
    pub steps: Vec<NegotiationDecision>,
    pub identity_steps: usize,
    pub upmix_steps: usize,
    pub downmix_steps: usize,
    pub fingerprint: u64,
}

impl ChainNegotiationPlan {
    pub fn link_count(&self) -> usize {
        self.steps.len()
    }

    pub fn has_conversions(&self) -> bool {
        self.upmix_steps > 0 || self.downmix_steps > 0
    }
}

fn pick_from_set(
    candidates: &BTreeSet<ChannelLayout>,
    source_pref: Option<ChannelLayout>,
    sink_pref: Option<ChannelLayout>,
    preference: NegotiationPreference,
) -> Option<ChannelLayout> {
    if candidates.is_empty() {
        return None;
    }
    match preference {
        NegotiationPreference::MaximizeQuality => candidates
            .iter()
            .copied()
            .max_by_key(|layout| layout.rank()),
        NegotiationPreference::MinimizeBandwidth => candidates
            .iter()
            .copied()
            .min_by_key(|layout| layout.rank()),
        NegotiationPreference::PreserveSourceWidth => {
            if let Some(pref) = source_pref
                && candidates.contains(&pref)
            {
                return Some(pref);
            }
            candidates
                .iter()
                .copied()
                .max_by_key(|layout| layout.rank())
        }
        NegotiationPreference::PreferTargetLayout => {
            if let Some(pref) = sink_pref
                && candidates.contains(&pref)
            {
                return Some(pref);
            }
            candidates
                .iter()
                .copied()
                .max_by_key(|layout| layout.rank())
        }
    }
}

fn conversion_allowed(
    source: ChannelLayout,
    target: ChannelLayout,
    source_profile: &BusCapabilityProfile,
    sink_profile: &BusCapabilityProfile,
) -> (bool, Vec<String>) {
    let mut warnings = Vec::new();
    let dir = MatrixDirection::classify(source, target);
    match dir {
        MatrixDirection::Identity => return (true, warnings),
        MatrixDirection::Upmix => {
            if !source_profile.allow_upmix && !sink_profile.allow_upmix {
                return (false, warnings);
            }
            warnings.push(format!(
                "执行升混：{} -> {}",
                source.label_zh(),
                target.label_zh()
            ));
        }
        MatrixDirection::Downmix => {
            if !source_profile.allow_downmix && !sink_profile.allow_downmix {
                return (false, warnings);
            }
            if source.has_lfe() && !target.has_lfe() {
                if !source_profile.allow_lfe_drop && !sink_profile.allow_lfe_drop {
                    return (false, warnings);
                }
                warnings.push("降混将丢弃低频效果(LFE)声道".to_string());
            }
            if source.has_height() && !target.has_height() {
                if !source_profile.allow_height_fold && !sink_profile.allow_height_fold {
                    return (false, warnings);
                }
                warnings.push("降混将把顶置声道折叠至平面声道".to_string());
            }
        }
    }
    (true, warnings)
}

pub fn negotiate_pair(
    source: &BusCapabilityProfile,
    sink: &BusCapabilityProfile,
    preference: NegotiationPreference,
) -> Result<NegotiationDecision, BusNegotiatorError> {
    if source.supported_outputs.is_empty() {
        return Err(BusNegotiatorError::EmptyCapabilitySet {
            endpoint_id: source.endpoint_id.as_str().to_string(),
            side: "输出".to_string(),
        });
    }
    if sink.supported_inputs.is_empty() {
        return Err(BusNegotiatorError::EmptyCapabilitySet {
            endpoint_id: sink.endpoint_id.as_str().to_string(),
            side: "输入".to_string(),
        });
    }

    let intersection: BTreeSet<ChannelLayout> = source
        .supported_outputs
        .intersection(&sink.supported_inputs)
        .copied()
        .collect();

    if let Some(chosen) = pick_from_set(
        &intersection,
        source.preferred_layout,
        sink.preferred_layout,
        preference,
    ) {
        return Ok(NegotiationDecision {
            source_id: source.endpoint_id.clone(),
            sink_id: sink.endpoint_id.clone(),
            source_layout: chosen,
            sink_layout: chosen,
            direction: MatrixDirection::Identity,
            used_intersection: true,
            warnings_zh: Vec::new(),
        });
    }

    let mut best_candidate: Option<(i32, ChannelLayout, ChannelLayout, Vec<String>)> = None;
    for src_layout in &source.supported_outputs {
        for dst_layout in &sink.supported_inputs {
            let (allowed, warnings) = conversion_allowed(*src_layout, *dst_layout, source, sink);
            if !allowed {
                continue;
            }
            let diff =
                (src_layout.channel_count() as i32 - dst_layout.channel_count() as i32).abs();
            let dir_penalty = match MatrixDirection::classify(*src_layout, *dst_layout) {
                MatrixDirection::Identity => 0,
                MatrixDirection::Downmix => 2,
                MatrixDirection::Upmix => 4,
            };
            let pref_bonus = match preference {
                NegotiationPreference::MaximizeQuality => -(dst_layout.rank() as i32),
                NegotiationPreference::MinimizeBandwidth => dst_layout.rank() as i32,
                NegotiationPreference::PreserveSourceWidth => {
                    if source.preferred_layout == Some(*src_layout) {
                        -6
                    } else {
                        -(src_layout.rank() as i32)
                    }
                }
                NegotiationPreference::PreferTargetLayout => {
                    if sink.preferred_layout == Some(*dst_layout) {
                        -6
                    } else {
                        -(dst_layout.rank() as i32)
                    }
                }
            };
            let score = diff * 10 + dir_penalty + pref_bonus;
            let replace = match &best_candidate {
                None => true,
                Some((best_score, _, _, _)) => score < *best_score,
            };
            if replace {
                best_candidate = Some((score, *src_layout, *dst_layout, warnings));
            }
        }
    }

    match best_candidate {
        Some((_, src_layout, dst_layout, warnings)) => Ok(NegotiationDecision {
            source_id: source.endpoint_id.clone(),
            sink_id: sink.endpoint_id.clone(),
            source_layout: src_layout,
            sink_layout: dst_layout,
            direction: MatrixDirection::classify(src_layout, dst_layout),
            used_intersection: false,
            warnings_zh: warnings,
        }),
        None => Err(BusNegotiatorError::IncompatibleLayouts {
            source_id: source.endpoint_id.as_str().to_string(),
            sink_id: sink.endpoint_id.as_str().to_string(),
            detail: "无交集且升降混策略禁止桥接转换".to_string(),
        }),
    }
}

pub fn negotiate_chain(
    endpoints: &[BusCapabilityProfile],
    preference: NegotiationPreference,
) -> Result<ChainNegotiationPlan, BusNegotiatorError> {
    if endpoints.len() < 2 {
        return Err(BusNegotiatorError::EmptyChain);
    }
    if endpoints.len() > MAX_CHAIN_ENDPOINTS {
        return Err(BusNegotiatorError::ChainTooLong {
            count: endpoints.len(),
            max_allowed: MAX_CHAIN_ENDPOINTS,
        });
    }

    let mut seen = BTreeSet::new();
    for ep in endpoints {
        if !seen.insert(ep.endpoint_id.as_str()) {
            return Err(BusNegotiatorError::DuplicateEndpointId(
                ep.endpoint_id.as_str().to_string(),
            ));
        }
    }

    let mut steps = Vec::with_capacity(endpoints.len() - 1);
    let mut identity_steps = 0usize;
    let mut upmix_steps = 0usize;
    let mut downmix_steps = 0usize;
    let mut hash = FNV_OFFSET_BASIS;

    for pair in endpoints.windows(2) {
        let decision = negotiate_pair(&pair[0], &pair[1], preference)?;
        match decision.direction {
            MatrixDirection::Identity => identity_steps += 1,
            MatrixDirection::Upmix => upmix_steps += 1,
            MatrixDirection::Downmix => downmix_steps += 1,
        }
        hash = fnv1a_update(hash, decision.source_id.as_str().as_bytes());
        hash = fnv1a_update(hash, b"->");
        hash = fnv1a_update(hash, decision.sink_id.as_str().as_bytes());
        hash = fnv1a_update(hash, b":");
        hash = fnv1a_update(hash, decision.source_layout.short_name().as_bytes());
        hash = fnv1a_update(hash, b"=>");
        hash = fnv1a_update(hash, decision.sink_layout.short_name().as_bytes());
        hash = fnv1a_update(hash, b";");
        steps.push(decision);
    }

    Ok(ChainNegotiationPlan {
        preference,
        steps,
        identity_steps,
        upmix_steps,
        downmix_steps,
        fingerprint: hash,
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct ConversionMatrix {
    source_layout: ChannelLayout,
    target_layout: ChannelLayout,
    rows: usize,
    cols: usize,
    coeffs: Vec<f64>,
    label: String,
}

impl ConversionMatrix {
    pub fn zeros(source_layout: ChannelLayout, target_layout: ChannelLayout, label: &str) -> Self {
        let rows = target_layout.channel_count();
        let cols = source_layout.channel_count();
        Self {
            source_layout,
            target_layout,
            rows,
            cols,
            coeffs: vec![0.0; rows * cols],
            label: label.to_string(),
        }
    }

    pub fn from_coeffs(
        source_layout: ChannelLayout,
        target_layout: ChannelLayout,
        coeffs: Vec<f64>,
        label: &str,
    ) -> Result<Self, BusNegotiatorError> {
        let expected_rows = target_layout.channel_count();
        let expected_cols = source_layout.channel_count();
        if coeffs.len() != expected_rows * expected_cols {
            let inferred_rows = if expected_cols > 0 {
                coeffs.len() / expected_cols
            } else {
                0
            };
            return Err(BusNegotiatorError::MatrixDimensionMismatch {
                expected_rows,
                expected_cols,
                actual_rows: inferred_rows,
                actual_cols: expected_cols,
            });
        }
        for (idx, value) in coeffs.iter().enumerate() {
            if !value.is_finite() {
                return Err(BusNegotiatorError::NonFiniteCoefficient {
                    row: idx / expected_cols,
                    col: idx % expected_cols,
                });
            }
        }
        Ok(Self {
            source_layout,
            target_layout,
            rows: expected_rows,
            cols: expected_cols,
            coeffs,
            label: label.to_string(),
        })
    }

    pub fn source_layout(&self) -> ChannelLayout {
        self.source_layout
    }

    pub fn target_layout(&self) -> ChannelLayout {
        self.target_layout
    }

    pub fn rows(&self) -> usize {
        self.rows
    }

    pub fn cols(&self) -> usize {
        self.cols
    }

    pub fn label(&self) -> &str {
        &self.label
    }

    pub fn direction(&self) -> MatrixDirection {
        MatrixDirection::classify(self.source_layout, self.target_layout)
    }

    pub fn get(&self, row: usize, col: usize) -> Result<f64, BusNegotiatorError> {
        if row >= self.rows || col >= self.cols {
            return Err(BusNegotiatorError::IndexOutOfBounds {
                row,
                col,
                rows: self.rows,
                cols: self.cols,
            });
        }
        Ok(self.coeffs[row * self.cols + col])
    }

    pub fn set(&mut self, row: usize, col: usize, value: f64) -> Result<(), BusNegotiatorError> {
        if row >= self.rows || col >= self.cols {
            return Err(BusNegotiatorError::IndexOutOfBounds {
                row,
                col,
                rows: self.rows,
                cols: self.cols,
            });
        }
        if !value.is_finite() {
            return Err(BusNegotiatorError::NonFiniteCoefficient { row, col });
        }
        self.coeffs[row * self.cols + col] = value;
        Ok(())
    }

    pub fn set_by_roles(
        &mut self,
        in_role: ChannelRole,
        out_role: ChannelRole,
        value: f64,
    ) -> Result<(), BusNegotiatorError> {
        let col = self.source_layout.role_index(in_role).ok_or(
            BusNegotiatorError::UnsupportedLayoutConversion {
                source: self.source_layout,
                target: self.target_layout,
            },
        )?;
        let row = self.target_layout.role_index(out_role).ok_or(
            BusNegotiatorError::UnsupportedLayoutConversion {
                source: self.source_layout,
                target: self.target_layout,
            },
        )?;
        self.set(row, col, value)
    }

    pub fn raw_coeffs(&self) -> &[f64] {
        &self.coeffs
    }

    pub fn row_power_sum(&self, row: usize) -> Result<f64, BusNegotiatorError> {
        if row >= self.rows {
            return Err(BusNegotiatorError::IndexOutOfBounds {
                row,
                col: 0,
                rows: self.rows,
                cols: self.cols,
            });
        }
        let start = row * self.cols;
        let sum = self.coeffs[start..start + self.cols]
            .iter()
            .map(|c| c * c)
            .sum();
        Ok(sum)
    }

    pub fn column_power_sum(&self, col: usize) -> Result<f64, BusNegotiatorError> {
        if col >= self.cols {
            return Err(BusNegotiatorError::IndexOutOfBounds {
                row: 0,
                col,
                rows: self.rows,
                cols: self.cols,
            });
        }
        let mut sum = 0.0;
        for row in 0..self.rows {
            let c = self.coeffs[row * self.cols + col];
            sum += c * c;
        }
        Ok(sum)
    }

    pub fn frobenius_energy(&self) -> f64 {
        self.coeffs.iter().map(|c| c * c).sum()
    }

    pub fn apply_frame(&self, input: &[f64]) -> Result<Vec<f64>, BusNegotiatorError> {
        if input.len() != self.cols {
            return Err(BusNegotiatorError::InputFrameLengthMismatch {
                expected: self.cols,
                actual: input.len(),
            });
        }
        for (idx, sample) in input.iter().enumerate() {
            if !sample.is_finite() {
                return Err(BusNegotiatorError::NonFiniteSample { channel_index: idx });
            }
        }
        let mut output = vec![0.0; self.rows];
        for (row, out_slot) in output.iter_mut().enumerate() {
            let start = row * self.cols;
            let mut acc = 0.0;
            for (col, sample) in input.iter().enumerate() {
                acc += self.coeffs[start + col] * *sample;
            }
            *out_slot = acc;
        }
        Ok(output)
    }

    pub fn compose(&self, next: &ConversionMatrix) -> Result<ConversionMatrix, BusNegotiatorError> {
        if self.target_layout != next.source_layout {
            return Err(BusNegotiatorError::MatrixCompositionMismatch {
                first_target: self.target_layout,
                second_source: next.source_layout,
            });
        }
        let label = format!("{}+{}", self.label, next.label);
        let mut result = ConversionMatrix::zeros(self.source_layout, next.target_layout, &label);
        for out_row in 0..next.rows {
            for in_col in 0..self.cols {
                let mut acc = 0.0;
                for mid in 0..self.rows {
                    acc += next.coeffs[out_row * next.cols + mid]
                        * self.coeffs[mid * self.cols + in_col];
                }
                result.set(out_row, in_col, acc)?;
            }
        }
        Ok(result)
    }

    pub fn matrix_fingerprint(&self) -> u64 {
        let mut hash = FNV_OFFSET_BASIS;
        hash = fnv1a_update(hash, self.source_layout.short_name().as_bytes());
        hash = fnv1a_update(hash, b"->");
        hash = fnv1a_update(hash, self.target_layout.short_name().as_bytes());
        for coeff in &self.coeffs {
            hash = fnv1a_update(hash, &coeff.to_bits().to_le_bytes());
        }
        hash
    }
}

pub fn build_identity_matrix(layout: ChannelLayout) -> ConversionMatrix {
    let mut matrix = ConversionMatrix::zeros(layout, layout, "identity");
    for idx in 0..layout.channel_count() {
        let _ = matrix.set(idx, idx, 1.0);
    }
    matrix
}

pub fn build_canonical_matrix(
    source: ChannelLayout,
    target: ChannelLayout,
) -> Result<ConversionMatrix, BusNegotiatorError> {
    if source == target {
        return Ok(build_identity_matrix(source));
    }

    let label = format!(
        "canonical_{}_to_{}",
        source.short_name(),
        target.short_name()
    );
    let mut m = ConversionMatrix::zeros(source, target, &label);

    match (source, target) {
        (ChannelLayout::Mono, ChannelLayout::Stereo) => {
            m.set_by_roles(ChannelRole::Center, ChannelRole::Left, FRAC_1_SQRT_2)?;
            m.set_by_roles(ChannelRole::Center, ChannelRole::Right, FRAC_1_SQRT_2)?;
            return Ok(m);
        }
        (ChannelLayout::Stereo, ChannelLayout::Mono) => {
            m.set_by_roles(ChannelRole::Left, ChannelRole::Center, FRAC_1_SQRT_2)?;
            m.set_by_roles(ChannelRole::Right, ChannelRole::Center, FRAC_1_SQRT_2)?;
            return Ok(m);
        }
        (ChannelLayout::Mono, ChannelLayout::Lcr) => {
            m.set_by_roles(ChannelRole::Center, ChannelRole::Center, 1.0)?;
            return Ok(m);
        }
        (ChannelLayout::Lcr, ChannelLayout::Mono) => {
            m.set_by_roles(ChannelRole::Left, ChannelRole::Center, HALF_LINEAR)?;
            m.set_by_roles(ChannelRole::Right, ChannelRole::Center, HALF_LINEAR)?;
            m.set_by_roles(ChannelRole::Center, ChannelRole::Center, FRAC_1_SQRT_2)?;
            return Ok(m);
        }
        (ChannelLayout::Stereo, ChannelLayout::Lcr) => {
            m.set_by_roles(ChannelRole::Left, ChannelRole::Left, 1.0)?;
            m.set_by_roles(ChannelRole::Right, ChannelRole::Right, 1.0)?;
            return Ok(m);
        }
        (ChannelLayout::Lcr, ChannelLayout::Stereo) => {
            m.set_by_roles(ChannelRole::Left, ChannelRole::Left, 1.0)?;
            m.set_by_roles(ChannelRole::Right, ChannelRole::Right, 1.0)?;
            m.set_by_roles(ChannelRole::Center, ChannelRole::Left, FRAC_1_SQRT_2)?;
            m.set_by_roles(ChannelRole::Center, ChannelRole::Right, FRAC_1_SQRT_2)?;
            return Ok(m);
        }
        (ChannelLayout::Stereo, ChannelLayout::Quad) => {
            m.set_by_roles(ChannelRole::Left, ChannelRole::Left, 1.0)?;
            m.set_by_roles(ChannelRole::Right, ChannelRole::Right, 1.0)?;
            return Ok(m);
        }
        (ChannelLayout::Quad, ChannelLayout::Stereo) => {
            m.set_by_roles(ChannelRole::Left, ChannelRole::Left, 1.0)?;
            m.set_by_roles(ChannelRole::Right, ChannelRole::Right, 1.0)?;
            m.set_by_roles(
                ChannelRole::LeftSurround,
                ChannelRole::Left,
                SURROUND_FOLD_GAIN,
            )?;
            m.set_by_roles(
                ChannelRole::RightSurround,
                ChannelRole::Right,
                SURROUND_FOLD_GAIN,
            )?;
            return Ok(m);
        }
        (ChannelLayout::Surround51, ChannelLayout::Stereo) => {
            m.set_by_roles(ChannelRole::Left, ChannelRole::Left, 1.0)?;
            m.set_by_roles(ChannelRole::Right, ChannelRole::Right, 1.0)?;
            m.set_by_roles(ChannelRole::Center, ChannelRole::Left, FRAC_1_SQRT_2)?;
            m.set_by_roles(ChannelRole::Center, ChannelRole::Right, FRAC_1_SQRT_2)?;
            m.set_by_roles(
                ChannelRole::LeftSurround,
                ChannelRole::Left,
                SURROUND_FOLD_GAIN,
            )?;
            m.set_by_roles(
                ChannelRole::RightSurround,
                ChannelRole::Right,
                SURROUND_FOLD_GAIN,
            )?;
            return Ok(m);
        }
        (ChannelLayout::Surround51, ChannelLayout::Quad) => {
            m.set_by_roles(ChannelRole::Left, ChannelRole::Left, 1.0)?;
            m.set_by_roles(ChannelRole::Right, ChannelRole::Right, 1.0)?;
            m.set_by_roles(ChannelRole::Center, ChannelRole::Left, FRAC_1_SQRT_2)?;
            m.set_by_roles(ChannelRole::Center, ChannelRole::Right, FRAC_1_SQRT_2)?;
            m.set_by_roles(ChannelRole::LeftSurround, ChannelRole::LeftSurround, 1.0)?;
            m.set_by_roles(ChannelRole::RightSurround, ChannelRole::RightSurround, 1.0)?;
            return Ok(m);
        }
        (ChannelLayout::Surround51, ChannelLayout::Lcr) => {
            m.set_by_roles(ChannelRole::Left, ChannelRole::Left, 1.0)?;
            m.set_by_roles(ChannelRole::Right, ChannelRole::Right, 1.0)?;
            m.set_by_roles(ChannelRole::Center, ChannelRole::Center, 1.0)?;
            m.set_by_roles(
                ChannelRole::LeftSurround,
                ChannelRole::Left,
                SURROUND_FOLD_GAIN,
            )?;
            m.set_by_roles(
                ChannelRole::RightSurround,
                ChannelRole::Right,
                SURROUND_FOLD_GAIN,
            )?;
            return Ok(m);
        }
        (ChannelLayout::Atmos714, ChannelLayout::Surround51) => {
            m.set_by_roles(ChannelRole::Left, ChannelRole::Left, 1.0)?;
            m.set_by_roles(ChannelRole::Right, ChannelRole::Right, 1.0)?;
            m.set_by_roles(ChannelRole::Center, ChannelRole::Center, 1.0)?;
            m.set_by_roles(ChannelRole::Lfe, ChannelRole::Lfe, 1.0)?;
            m.set_by_roles(ChannelRole::LeftSurround, ChannelRole::LeftSurround, 1.0)?;
            m.set_by_roles(ChannelRole::RightSurround, ChannelRole::RightSurround, 1.0)?;
            m.set_by_roles(
                ChannelRole::LeftRear,
                ChannelRole::LeftSurround,
                SURROUND_FOLD_GAIN,
            )?;
            m.set_by_roles(
                ChannelRole::RightRear,
                ChannelRole::RightSurround,
                SURROUND_FOLD_GAIN,
            )?;
            m.set_by_roles(
                ChannelRole::TopFrontLeft,
                ChannelRole::Left,
                HEIGHT_FOLD_GAIN,
            )?;
            m.set_by_roles(
                ChannelRole::TopFrontRight,
                ChannelRole::Right,
                HEIGHT_FOLD_GAIN,
            )?;
            m.set_by_roles(
                ChannelRole::TopRearLeft,
                ChannelRole::LeftSurround,
                HEIGHT_FOLD_GAIN,
            )?;
            m.set_by_roles(
                ChannelRole::TopRearRight,
                ChannelRole::RightSurround,
                HEIGHT_FOLD_GAIN,
            )?;
            return Ok(m);
        }
        (ChannelLayout::Atmos714, ChannelLayout::Stereo) => {
            m.set_by_roles(ChannelRole::Left, ChannelRole::Left, 1.0)?;
            m.set_by_roles(ChannelRole::Right, ChannelRole::Right, 1.0)?;
            m.set_by_roles(ChannelRole::Center, ChannelRole::Left, FRAC_1_SQRT_2)?;
            m.set_by_roles(ChannelRole::Center, ChannelRole::Right, FRAC_1_SQRT_2)?;
            m.set_by_roles(
                ChannelRole::LeftSurround,
                ChannelRole::Left,
                SURROUND_FOLD_GAIN,
            )?;
            m.set_by_roles(
                ChannelRole::RightSurround,
                ChannelRole::Right,
                SURROUND_FOLD_GAIN,
            )?;
            m.set_by_roles(ChannelRole::LeftRear, ChannelRole::Left, REAR_FOLD_GAIN)?;
            m.set_by_roles(ChannelRole::RightRear, ChannelRole::Right, REAR_FOLD_GAIN)?;
            m.set_by_roles(
                ChannelRole::TopFrontLeft,
                ChannelRole::Left,
                HEIGHT_FOLD_GAIN,
            )?;
            m.set_by_roles(
                ChannelRole::TopFrontRight,
                ChannelRole::Right,
                HEIGHT_FOLD_GAIN,
            )?;
            m.set_by_roles(
                ChannelRole::TopRearLeft,
                ChannelRole::Left,
                HEIGHT_FOLD_GAIN,
            )?;
            m.set_by_roles(
                ChannelRole::TopRearRight,
                ChannelRole::Right,
                HEIGHT_FOLD_GAIN,
            )?;
            return Ok(m);
        }
        _ => {}
    }

    for &role in source.channels() {
        if let Some(dst_idx) = target.role_index(role) {
            if let Some(src_idx) = source.role_index(role) {
                m.set(dst_idx, src_idx, 1.0)?;
            }
            continue;
        }
        if role.is_lfe() {
            continue;
        }
        if role.is_center() {
            if let (Some(l_idx), Some(r_idx)) = (
                target.role_index(ChannelRole::Left),
                target.role_index(ChannelRole::Right),
            ) {
                let src_idx = source
                    .role_index(role)
                    .ok_or(BusNegotiatorError::UnsupportedLayoutConversion { source, target })?;
                m.set(l_idx, src_idx, FRAC_1_SQRT_2)?;
                m.set(r_idx, src_idx, FRAC_1_SQRT_2)?;
                continue;
            }
        }
        if role.is_left_side() {
            let fallback = target
                .role_index(ChannelRole::LeftSurround)
                .or_else(|| target.role_index(ChannelRole::Left))
                .or_else(|| target.role_index(ChannelRole::Center));
            if let (Some(dst_idx), Some(src_idx)) = (fallback, source.role_index(role)) {
                let gain = if role.is_height() {
                    HEIGHT_FOLD_GAIN
                } else {
                    SURROUND_FOLD_GAIN
                };
                m.set(dst_idx, src_idx, gain)?;
            }
        } else if role.is_right_side() {
            let fallback = target
                .role_index(ChannelRole::RightSurround)
                .or_else(|| target.role_index(ChannelRole::Right))
                .or_else(|| target.role_index(ChannelRole::Center));
            if let (Some(dst_idx), Some(src_idx)) = (fallback, source.role_index(role)) {
                let gain = if role.is_height() {
                    HEIGHT_FOLD_GAIN
                } else {
                    SURROUND_FOLD_GAIN
                };
                m.set(dst_idx, src_idx, gain)?;
            }
        }
    }

    Ok(m)
}

pub fn normalize_rows_equal_power(
    matrix: &ConversionMatrix,
) -> Result<ConversionMatrix, BusNegotiatorError> {
    let mut out = matrix.clone();
    for row in 0..out.rows {
        let power = out.row_power_sum(row)?;
        if power <= MIN_NORM_EPS {
            continue;
        }
        let scale = 1.0 / power.sqrt();
        for col in 0..out.cols {
            let val = out.get(row, col)?;
            out.set(row, col, val * scale)?;
        }
    }
    Ok(out)
}

pub fn normalize_columns_equal_power(
    matrix: &ConversionMatrix,
) -> Result<ConversionMatrix, BusNegotiatorError> {
    let mut out = matrix.clone();
    for col in 0..out.cols {
        let power = out.column_power_sum(col)?;
        if power <= MIN_NORM_EPS {
            continue;
        }
        let scale = 1.0 / power.sqrt();
        for row in 0..out.rows {
            let val = out.get(row, col)?;
            out.set(row, col, val * scale)?;
        }
    }
    Ok(out)
}

#[derive(Debug, Clone, PartialEq)]
pub struct MatrixAuditPolicy {
    pub max_gain_abs: f64,
    pub power_tolerance: f64,
    pub lfe_leakage_tolerance: f64,
    pub symmetry_tolerance: f64,
    pub strict_lfe_isolation: bool,
    pub enforce_row_unity: bool,
    pub enforce_column_unity: bool,
    pub require_non_negative: bool,
    pub energy_target: f64,
}

impl Default for MatrixAuditPolicy {
    fn default() -> Self {
        Self {
            max_gain_abs: DEFAULT_MAX_GAIN_ABS,
            power_tolerance: DEFAULT_POWER_TOLERANCE,
            lfe_leakage_tolerance: DEFAULT_LFE_LEAKAGE_TOLERANCE,
            symmetry_tolerance: DEFAULT_SYMMETRY_TOLERANCE,
            strict_lfe_isolation: true,
            enforce_row_unity: false,
            enforce_column_unity: false,
            require_non_negative: false,
            energy_target: DEFAULT_ENERGY_TARGET,
        }
    }
}

impl MatrixAuditPolicy {
    pub fn strict_equal_power() -> Self {
        Self {
            enforce_row_unity: true,
            enforce_column_unity: true,
            strict_lfe_isolation: true,
            require_non_negative: true,
            ..Self::default()
        }
    }

    pub fn downmix_audit() -> Self {
        Self {
            enforce_row_unity: false,
            enforce_column_unity: false,
            strict_lfe_isolation: true,
            require_non_negative: true,
            ..Self::default()
        }
    }

    pub fn validate(&self) -> Result<(), BusNegotiatorError> {
        if !self.max_gain_abs.is_finite() || self.max_gain_abs <= 0.0 {
            return Err(BusNegotiatorError::InvalidPolicyParameter {
                field: "max_gain_abs".to_string(),
                detail: "必须为有限正数".to_string(),
            });
        }
        if !self.power_tolerance.is_finite() || self.power_tolerance < 0.0 {
            return Err(BusNegotiatorError::InvalidPolicyParameter {
                field: "power_tolerance".to_string(),
                detail: "必须为有限非负数".to_string(),
            });
        }
        if !self.lfe_leakage_tolerance.is_finite() || self.lfe_leakage_tolerance < 0.0 {
            return Err(BusNegotiatorError::InvalidPolicyParameter {
                field: "lfe_leakage_tolerance".to_string(),
                detail: "必须为有限非负数".to_string(),
            });
        }
        if !self.symmetry_tolerance.is_finite() || self.symmetry_tolerance < 0.0 {
            return Err(BusNegotiatorError::InvalidPolicyParameter {
                field: "symmetry_tolerance".to_string(),
                detail: "必须为有限非负数".to_string(),
            });
        }
        if !self.energy_target.is_finite() || self.energy_target <= 0.0 {
            return Err(BusNegotiatorError::InvalidPolicyParameter {
                field: "energy_target".to_string(),
                detail: "必须为有限正数".to_string(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AuditSeverity {
    Info,
    Warning,
    Error,
}

impl AuditSeverity {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Info => "提示",
            Self::Warning => "警告",
            Self::Error => "严重错误",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AuditFinding {
    pub severity: AuditSeverity,
    pub category_zh: String,
    pub message_zh: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChannelEnergyMetric {
    pub role: ChannelRole,
    pub power_sum: f64,
    pub rms_gain: f64,
    pub deviation: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MatrixAuditReport {
    pub source_layout: ChannelLayout,
    pub target_layout: ChannelLayout,
    pub direction: MatrixDirection,
    pub row_metrics: Vec<ChannelEnergyMetric>,
    pub col_metrics: Vec<ChannelEnergyMetric>,
    pub frobenius_energy: f64,
    pub max_coeff_abs: f64,
    pub lfe_leakage_max: f64,
    pub asymmetry_max: f64,
    pub findings: Vec<AuditFinding>,
    pub passed: bool,
    pub fingerprint: u64,
}

impl MatrixAuditReport {
    pub fn error_count(&self) -> usize {
        self.findings
            .iter()
            .filter(|item| item.severity == AuditSeverity::Error)
            .count()
    }

    pub fn warning_count(&self) -> usize {
        self.findings
            .iter()
            .filter(|item| item.severity == AuditSeverity::Warning)
            .count()
    }

    pub fn summary_zh(&self) -> String {
        let status = if self.passed { "通过" } else { "未通过" };
        format!(
            "{} -> {}（{}）审计{}：严重错误 {} 项，警告 {} 项，Frobenius 能量 {:.4}，最大系数 {:.4}",
            self.source_layout.label_zh(),
            self.target_layout.label_zh(),
            self.direction.label_zh(),
            status,
            self.error_count(),
            self.warning_count(),
            self.frobenius_energy,
            self.max_coeff_abs
        )
    }
}

pub fn audit_matrix(
    matrix: &ConversionMatrix,
    policy: &MatrixAuditPolicy,
) -> Result<MatrixAuditReport, BusNegotiatorError> {
    policy.validate()?;
    let expected_rows = matrix.target_layout.channel_count();
    let expected_cols = matrix.source_layout.channel_count();
    if matrix.rows != expected_rows || matrix.cols != expected_cols {
        return Err(BusNegotiatorError::MatrixDimensionMismatch {
            expected_rows,
            expected_cols,
            actual_rows: matrix.rows,
            actual_cols: matrix.cols,
        });
    }

    let mut findings = Vec::new();
    let mut max_coeff_abs = 0.0_f64;
    let mut lfe_leakage_max = 0.0_f64;

    for row in 0..matrix.rows {
        let out_role = matrix.target_layout.channels()[row];
        for col in 0..matrix.cols {
            let in_role = matrix.source_layout.channels()[col];
            let coeff = matrix.get(row, col)?;
            if !coeff.is_finite() {
                return Err(BusNegotiatorError::NonFiniteCoefficient { row, col });
            }
            let abs_val = coeff.abs();
            if abs_val > max_coeff_abs {
                max_coeff_abs = abs_val;
            }
            if abs_val > policy.max_gain_abs {
                findings.push(AuditFinding {
                    severity: AuditSeverity::Error,
                    category_zh: "系数超限".to_string(),
                    message_zh: format!(
                        "{} -> {} 系数 {coeff:.4} 超出绝对值上限 {:.4}",
                        in_role.label_zh(),
                        out_role.label_zh(),
                        policy.max_gain_abs
                    ),
                });
            }
            if policy.require_non_negative && coeff < -MIN_NORM_EPS {
                findings.push(AuditFinding {
                    severity: AuditSeverity::Error,
                    category_zh: "负相位系数".to_string(),
                    message_zh: format!(
                        "{} -> {} 存在负系数 {coeff:.4}",
                        in_role.label_zh(),
                        out_role.label_zh()
                    ),
                });
            }
            let is_lfe_cross = (in_role.is_lfe() && !out_role.is_lfe())
                || (!in_role.is_lfe() && out_role.is_lfe());
            if is_lfe_cross && abs_val > lfe_leakage_max {
                lfe_leakage_max = abs_val;
            }
            if is_lfe_cross && abs_val > policy.lfe_leakage_tolerance {
                let severity = if policy.strict_lfe_isolation {
                    AuditSeverity::Error
                } else {
                    AuditSeverity::Warning
                };
                findings.push(AuditFinding {
                    severity,
                    category_zh: "LFE 隔离违规".to_string(),
                    message_zh: format!(
                        "检测到 {} -> {} 的低频效果交叉泄漏：{coeff:.6}",
                        in_role.label_zh(),
                        out_role.label_zh()
                    ),
                });
            }
        }
    }

    let mut row_metrics = Vec::with_capacity(matrix.rows);
    for row in 0..matrix.rows {
        let role = matrix.target_layout.channels()[row];
        let power = matrix.row_power_sum(row)?;
        let deviation = (power - policy.energy_target).abs();
        row_metrics.push(ChannelEnergyMetric {
            role,
            power_sum: power,
            rms_gain: power.sqrt(),
            deviation,
        });
        if power > MIN_NORM_EPS && deviation > policy.power_tolerance {
            let severity = if policy.enforce_row_unity {
                AuditSeverity::Error
            } else {
                AuditSeverity::Warning
            };
            findings.push(AuditFinding {
                severity,
                category_zh: "输出行能量偏差".to_string(),
                message_zh: format!(
                    "输出声道 {} 能量和为 {:.4}，与目标 {:.4} 偏差 {:.4}",
                    role.label_zh(),
                    power,
                    policy.energy_target,
                    deviation
                ),
            });
        }
    }

    let mut col_metrics = Vec::with_capacity(matrix.cols);
    for col in 0..matrix.cols {
        let role = matrix.source_layout.channels()[col];
        let power = matrix.column_power_sum(col)?;
        let deviation = (power - policy.energy_target).abs();
        col_metrics.push(ChannelEnergyMetric {
            role,
            power_sum: power,
            rms_gain: power.sqrt(),
            deviation,
        });
        if power > MIN_NORM_EPS && deviation > policy.power_tolerance {
            let severity = if policy.enforce_column_unity {
                AuditSeverity::Error
            } else {
                AuditSeverity::Warning
            };
            findings.push(AuditFinding {
                severity,
                category_zh: "输入列能量偏差".to_string(),
                message_zh: format!(
                    "输入声道 {} 能量和为 {:.4}，与目标 {:.4} 偏差 {:.4}",
                    role.label_zh(),
                    power,
                    policy.energy_target,
                    deviation
                ),
            });
        }
    }

    let mut asymmetry_max = 0.0_f64;
    for row in 0..matrix.rows {
        let out_role = matrix.target_layout.channels()[row];
        let Some(out_partner) = out_role.pair_partner() else {
            continue;
        };
        let Some(out_partner_row) = matrix.target_layout.role_index(out_partner) else {
            continue;
        };
        for col in 0..matrix.cols {
            let in_role = matrix.source_layout.channels()[col];
            let in_partner_col = match in_role.pair_partner() {
                Some(in_partner) => match matrix.source_layout.role_index(in_partner) {
                    Some(idx) => idx,
                    None => continue,
                },
                None => col,
            };
            let left_val = matrix.get(row, col)?;
            let right_val = matrix.get(out_partner_row, in_partner_col)?;
            let diff = (left_val - right_val).abs();
            if diff > asymmetry_max {
                asymmetry_max = diff;
            }
            if diff > policy.symmetry_tolerance && row < out_partner_row {
                findings.push(AuditFinding {
                    severity: AuditSeverity::Warning,
                    category_zh: "左右声道不对称".to_string(),
                    message_zh: format!(
                        "{}->{} ({left_val:.4}) 与 {}->{} ({right_val:.4}) 差异 {diff:.4}",
                        in_role.label_zh(),
                        out_role.label_zh(),
                        matrix.source_layout.channels()[in_partner_col].label_zh(),
                        out_partner.label_zh(),
                    ),
                });
            }
        }
    }

    let passed = !findings
        .iter()
        .any(|item| item.severity == AuditSeverity::Error);
    let mut hash = matrix.matrix_fingerprint();
    hash = fnv1a_update(hash, if passed { b"PASS" } else { b"FAIL" });

    Ok(MatrixAuditReport {
        source_layout: matrix.source_layout,
        target_layout: matrix.target_layout,
        direction: matrix.direction(),
        row_metrics,
        col_metrics,
        frobenius_energy: matrix.frobenius_energy(),
        max_coeff_abs,
        lfe_leakage_max,
        asymmetry_max,
        findings,
        passed,
        fingerprint: hash,
    })
}

pub fn audit_chain_matrices(
    plan: &ChainNegotiationPlan,
    policy: &MatrixAuditPolicy,
) -> Result<Vec<MatrixAuditReport>, BusNegotiatorError> {
    let mut reports = Vec::with_capacity(plan.steps.len());
    for step in &plan.steps {
        let matrix = build_canonical_matrix(step.source_layout, step.sink_layout)?;
        let report = audit_matrix(&matrix, policy)?;
        reports.push(report);
    }
    Ok(reports)
}

#[derive(Debug, Clone, Default)]
pub struct BusWidthNegotiator {
    endpoints: BTreeMap<BusEndpointId, BusCapabilityProfile>,
    override_matrices: BTreeMap<(ChannelLayout, ChannelLayout), ConversionMatrix>,
}

impl BusWidthNegotiator {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_endpoint(
        &mut self,
        profile: BusCapabilityProfile,
    ) -> Result<(), BusNegotiatorError> {
        if self.endpoints.contains_key(&profile.endpoint_id) {
            return Err(BusNegotiatorError::DuplicateEndpointId(
                profile.endpoint_id.as_str().to_string(),
            ));
        }
        self.endpoints.insert(profile.endpoint_id.clone(), profile);
        Ok(())
    }

    pub fn endpoint_count(&self) -> usize {
        self.endpoints.len()
    }

    pub fn register_override_matrix(
        &mut self,
        matrix: ConversionMatrix,
        policy: &MatrixAuditPolicy,
    ) -> Result<MatrixAuditReport, BusNegotiatorError> {
        let report = audit_matrix(&matrix, policy)?;
        if !report.passed {
            return Err(BusNegotiatorError::AuditRejected {
                error_count: report.error_count(),
                summary: report.summary_zh(),
            });
        }
        self.override_matrices
            .insert((matrix.source_layout, matrix.target_layout), matrix);
        Ok(report)
    }

    pub fn resolve_matrix(
        &self,
        source: ChannelLayout,
        target: ChannelLayout,
    ) -> Result<ConversionMatrix, BusNegotiatorError> {
        if let Some(custom) = self.override_matrices.get(&(source, target)) {
            return Ok(custom.clone());
        }
        build_canonical_matrix(source, target)
    }

    pub fn negotiate_by_ids(
        &self,
        ordered_ids: &[BusEndpointId],
        preference: NegotiationPreference,
    ) -> Result<ChainNegotiationPlan, BusNegotiatorError> {
        let mut profiles = Vec::with_capacity(ordered_ids.len());
        for id in ordered_ids {
            let profile = self.endpoints.get(id).ok_or_else(|| {
                BusNegotiatorError::InvalidEndpointId(format!("未注册端点 {}", id.as_str()))
            })?;
            profiles.push(profile.clone());
        }
        negotiate_chain(&profiles, preference)
    }

    pub fn encode_manifest(&self) -> String {
        let mut body = String::new();
        body.push_str(MANIFEST_HEADER);
        body.push('\n');
        body.push_str(&format!("endpoints={}\n", self.endpoints.len()));
        for profile in self.endpoints.values() {
            let inputs = join_layouts(&profile.supported_inputs);
            let outputs = join_layouts(&profile.supported_outputs);
            let pref = profile
                .preferred_layout
                .map(|l| l.short_name())
                .unwrap_or("none");
            body.push_str(&format!(
                "ep|{}|{}|{}|{}|{}|{}|{}|{}\n",
                profile.endpoint_id.as_str(),
                inputs,
                outputs,
                pref,
                u8::from(profile.allow_upmix),
                u8::from(profile.allow_downmix),
                u8::from(profile.allow_lfe_drop),
                u8::from(profile.allow_height_fold),
            ));
        }
        let checksum = fnv1a_bytes(body.as_bytes());
        body.push_str(&format!("checksum={checksum:016x}\n"));
        body
    }

    pub fn decode_manifest(raw: &str) -> Result<Self, BusNegotiatorError> {
        let mut lines = raw.lines().collect::<Vec<&str>>();
        if lines.len() < 3 {
            return Err(BusNegotiatorError::ManifestFormatError(
                "清单行数不足".to_string(),
            ));
        }
        let checksum_line = lines
            .pop()
            .ok_or_else(|| BusNegotiatorError::ManifestFormatError("缺少校验和行".to_string()))?;
        let expected_hex = checksum_line.strip_prefix("checksum=").ok_or_else(|| {
            BusNegotiatorError::ManifestFormatError("校验和行前缀无效".to_string())
        })?;
        let expected = u64::from_str_radix(expected_hex, 16).map_err(|_| {
            BusNegotiatorError::ManifestFormatError("校验和十六进制格式错误".to_string())
        })?;

        let mut payload = String::new();
        for line in &lines {
            payload.push_str(line);
            payload.push('\n');
        }
        let actual = fnv1a_bytes(payload.as_bytes());
        if expected != actual {
            return Err(BusNegotiatorError::ManifestChecksumMismatch { expected, actual });
        }
        if lines[0] != MANIFEST_HEADER {
            return Err(BusNegotiatorError::ManifestFormatError(
                "清单头部版本标识不匹配".to_string(),
            ));
        }
        let mut negotiator = Self::new();
        for line in lines.iter().skip(2) {
            let parts: Vec<&str> = line.split('|').collect();
            if parts.len() != 9 || parts[0] != "ep" {
                return Err(BusNegotiatorError::ManifestFormatError(format!(
                    "端点记录格式无效：{line}"
                )));
            }
            let id = BusEndpointId::new(parts[1])?;
            let inputs = parse_layout_list(parts[2])?;
            let outputs = parse_layout_list(parts[3])?;
            let mut profile = BusCapabilityProfile::new(id, inputs, outputs)?;
            if parts[4] != "none" {
                profile.preferred_layout = Some(ChannelLayout::parse_short_name(parts[4])?);
            }
            profile.allow_upmix = parse_bool_flag(parts[5])?;
            profile.allow_downmix = parse_bool_flag(parts[6])?;
            profile.allow_lfe_drop = parse_bool_flag(parts[7])?;
            profile.allow_height_fold = parse_bool_flag(parts[8])?;
            negotiator.register_endpoint(profile)?;
        }
        Ok(negotiator)
    }
}

pub fn max_supported_channel_count() -> usize {
    MAX_CHANNEL_COUNT
}

fn join_layouts(set: &BTreeSet<ChannelLayout>) -> String {
    let items: Vec<&str> = set.iter().map(|layout| layout.short_name()).collect();
    items.join(",")
}

fn parse_layout_list(raw: &str) -> Result<BTreeSet<ChannelLayout>, BusNegotiatorError> {
    let mut set = BTreeSet::new();
    for item in raw.split(',') {
        if item.trim().is_empty() {
            continue;
        }
        set.insert(ChannelLayout::parse_short_name(item)?);
    }
    if set.is_empty() {
        return Err(BusNegotiatorError::ManifestFormatError(
            "声道能力列表不能为空".to_string(),
        ));
    }
    Ok(set)
}

fn parse_bool_flag(raw: &str) -> Result<bool, BusNegotiatorError> {
    match raw {
        "0" => Ok(false),
        "1" => Ok(true),
        other => Err(BusNegotiatorError::ManifestFormatError(format!(
            "布尔标志取值非法：{other}"
        ))),
    }
}

fn fnv1a_update(mut hash: u64, bytes: &[u8]) -> u64 {
    for &byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

fn fnv1a_bytes(bytes: &[u8]) -> u64 {
    fnv1a_update(FNV_OFFSET_BASIS, bytes)
}

#[cfg(test)]
mod tests;
