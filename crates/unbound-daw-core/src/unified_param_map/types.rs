use core::fmt;
use std::error::Error;

pub const UNIFIED_PARAM_MAP_SCHEMA_VERSION: u32 = 1;
pub const TRACK_MACRO_SLOT_COUNT: usize = 8;
pub const MAX_BINDINGS_PER_MACRO: usize = 16;
pub const MAX_UNIFIED_BINDINGS: usize = 1024;
pub const SUBNORMAL_FLUSH_THRESHOLD: f64 = 1e-24;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum UnifiedCurveKind {
    Linear,
    Logarithmic { skew: f64 },
    Exponential { tension: f64 },
    SCurve { steepness: f64 },
    Bipolar { center: f64 },
    Stepped { levels: u16 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PhysicalDomainMode {
    Linear,
    LogarithmicFrequency,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PhysicalValueRange {
    pub min: f64,
    pub max: f64,
    pub mode: PhysicalDomainMode,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct UnifiedParamRange {
    pub norm_start: f64,
    pub norm_end: f64,
    pub clamp_min: f64,
    pub clamp_max: f64,
    pub physical: Option<PhysicalValueRange>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct ParamTargetId {
    pub track_id: u32,
    pub slot_index: u16,
    pub param_id: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ParamSourceKind {
    StaticValue,
    MacroKnob { track_id: u32, slot_index: u8 },
    AutomationLane { lane_id: u32 },
    HardwareTouch { surface_id: u16, channel: u8 },
    UiDrag { control_id: u32 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SourcePriority {
    StaticBase = 0,
    MacroMapped = 1,
    AutomationEnvelope = 2,
    RealtimeOverride = 3,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ModulationOffset {
    pub source_id: u32,
    pub depth: f64,
    pub value: f64,
    pub span: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ArbitrationInput {
    pub static_value: f64,
    pub macro_value: Option<f64>,
    pub automation_value: Option<f64>,
    pub trim_offset: f64,
    pub override_active: bool,
    pub manual_smoothed: f64,
    pub min_val: f64,
    pub max_val: f64,
    pub modulations: Vec<ModulationOffset>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ArbitrationOutcome {
    pub winning_priority: SourcePriority,
    pub base_value: f64,
    pub modulation_sum: f64,
    pub final_value: f64,
    pub clamped: bool,
    pub sanitized_non_finite: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct UnifiedParamBinding {
    pub binding_id: u32,
    pub source: ParamSourceKind,
    pub target: ParamTargetId,
    pub curve: UnifiedCurveKind,
    pub range: UnifiedParamRange,
    pub enabled: bool,
    pub locked: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConflictResolutionOption {
    KeepLatest,
    RemoveOlder,
    ConvertToRelativeOffset,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParamConflictKind {
    DuplicateTarget { binding_a: u32, binding_b: u32 },
    DuplicateSource { binding_a: u32, binding_b: u32 },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParamConflictReport {
    pub kind: ParamConflictKind,
    pub target: Option<ParamTargetId>,
    pub source: Option<ParamSourceKind>,
    pub suggested_options: [ConflictResolutionOption; 3],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct MacroNodeId {
    pub track_id: u32,
    pub slot_index: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct MacroDependencyEdge {
    pub from: MacroNodeId,
    pub to: MacroNodeId,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CycleDetectionResult {
    pub has_cycle: bool,
    pub cycle_nodes: Vec<MacroNodeId>,
    pub topo_order: Vec<MacroNodeId>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UnifiedParamMapError {
    InvalidRange {
        message: String,
    },
    InvalidCurveParam {
        message: String,
    },
    InvalidPhysicalRange {
        message: String,
    },
    TooManyBindings {
        count: usize,
        limit: usize,
    },
    MacroSlotOutOfBounds {
        slot_index: u8,
    },
    TooManyMacroBindings {
        track_id: u32,
        slot_index: u8,
        count: usize,
        limit: usize,
    },
    CycleDetected {
        nodes: Vec<MacroNodeId>,
    },
    BindingNotFound {
        binding_id: u32,
    },
}

impl fmt::Display for UnifiedParamMapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidRange { message } => write!(f, "参数映射区间无效：{message}"),
            Self::InvalidCurveParam { message } => write!(f, "映射曲线参数无效：{message}"),
            Self::InvalidPhysicalRange { message } => write!(f, "物理值域定义无效：{message}"),
            Self::TooManyBindings { count, limit } => {
                write!(f, "统一参数绑定数量超限：{count} > {limit}")
            }
            Self::MacroSlotOutOfBounds { slot_index } => {
                write!(
                    f,
                    "宏槽位索引越界：{slot_index}，允许范围为 0..{}",
                    TRACK_MACRO_SLOT_COUNT
                )
            }
            Self::TooManyMacroBindings {
                track_id,
                slot_index,
                count,
                limit,
            } => {
                write!(
                    f,
                    "轨道 {track_id} 宏槽 {slot_index} 绑定数量超限：{count} > {limit}"
                )
            }
            Self::CycleDetected { nodes } => {
                write!(f, "检测到宏参数循环依赖，涉及节点数：{}", nodes.len())
            }
            Self::BindingNotFound { binding_id } => {
                write!(f, "未找到指定参数绑定：{binding_id}")
            }
        }
    }
}

impl Error for UnifiedParamMapError {}
