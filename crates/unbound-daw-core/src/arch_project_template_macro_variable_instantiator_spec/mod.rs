use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::error::Error;
use std::fmt;

const FNV_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x100000001b3;
const MIN_GAIN_MILLIDB: i32 = -96_000;
const MAX_GAIN_MILLIDB: i32 = 12_000;
const MIN_PAN_PERMILLE: i16 = -1000;
const MAX_PAN_PERMILLE: i16 = 1000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TemplateInstantiatorError {
    InvalidTemplateId {
        id: String,
    },
    InvalidVariableName {
        name: String,
    },
    DuplicateVariableDefinition {
        name: String,
    },
    MissingRequiredVariable {
        name: String,
    },
    VariableTypeMismatch {
        name: String,
        want_type: MacroValueType,
        actual_type: MacroValueType,
    },
    VariableConstraintViolation {
        name: String,
        reason: String,
    },
    UndefinedMacroReference {
        context: String,
        reference: String,
    },
    CyclicMacroDependency {
        chain: Vec<String>,
    },
    MacroRecursionLimitExceeded {
        variable: String,
        limit: usize,
    },
    InvalidMacroExpression {
        context: String,
        expression: String,
        reason: String,
    },
    InvalidTimeSignature {
        numerator: u8,
        denominator: u8,
    },
    InvalidGainMillidb {
        context: String,
        value: i32,
    },
    InvalidPanPermille {
        context: String,
        value: i16,
    },
    DuplicateTrackScaffoldKey {
        key: String,
    },
    DuplicateBusScaffoldKey {
        key: String,
    },
    DuplicateVcaScaffoldKey {
        key: String,
    },
    InvalidRepeatCount {
        blueprint_key: String,
        count: u16,
    },
    InvalidRoutingEndpoint {
        source_key: String,
        target_key: String,
        relation: String,
    },
    SelfRoutingForbidden {
        node_key: String,
    },
    RoutingCycleDetected {
        nodes: Vec<String>,
    },
    ChannelWidthMismatch {
        source_key: String,
        target_key: String,
        source_layout: ChannelLayout,
        target_layout: ChannelLayout,
    },
    TrackQuotaExceeded {
        actual: usize,
        limit: usize,
    },
    BusQuotaExceeded {
        actual: usize,
        limit: usize,
    },
    SendQuotaExceeded {
        node_key: String,
        actual: usize,
        limit: usize,
    },
    InsertQuotaExceeded {
        node_key: String,
        actual: usize,
        limit: usize,
    },
    PluginPresetMissing {
        plugin_uid: String,
        preset_name: String,
    },
    TemplateNotFound {
        template_id: String,
    },
    DuplicateTemplateRegistration {
        template_id: String,
    },
    NamespaceCollision {
        key: String,
    },
    RollbackTokenNotFound {
        token_id: u64,
    },
    RollbackChecksumMismatch {
        token_id: u64,
        want_checksum: u64,
        actual_checksum: u64,
    },
    SnapshotChecksumMismatch {
        want_checksum: u64,
        actual_checksum: u64,
    },
    SnapshotParseFailed {
        line_number: usize,
        reason: String,
    },
}

impl fmt::Display for TemplateInstantiatorError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidTemplateId { id } => {
                write!(
                    f,
                    "工程模板标识非法：\"{id}\"，仅允许非空 ASCII 字母、数字、下划线或连字符"
                )
            }
            Self::InvalidVariableName { name } => {
                write!(
                    f,
                    "宏变量名称非法：\"{name}\"，必须以 ASCII 小写字母开头且仅含小写字母、数字或下划线"
                )
            }
            Self::DuplicateVariableDefinition { name } => {
                write!(f, "宏变量重复定义：\"{name}\"")
            }
            Self::MissingRequiredVariable { name } => {
                write!(f, "缺少必填宏变量：\"{name}\"")
            }
            Self::VariableTypeMismatch {
                name,
                want_type,
                actual_type,
            } => {
                write!(
                    f,
                    "宏变量 \"{name}\" 类型不匹配：期望{}，实际为{}",
                    want_type.label_zh(),
                    actual_type.label_zh()
                )
            }
            Self::VariableConstraintViolation { name, reason } => {
                write!(f, "宏变量 \"{name}\" 违反约束：{reason}")
            }
            Self::UndefinedMacroReference { context, reference } => {
                write!(f, "在 {context} 中引用了未定义的宏变量：\"{reference}\"")
            }
            Self::CyclicMacroDependency { chain } => {
                write!(f, "检测到宏变量循环依赖：{}", chain.join(" -> "))
            }
            Self::MacroRecursionLimitExceeded { variable, limit } => {
                write!(f, "宏变量 \"{variable}\" 展开深度超过上限 {limit}")
            }
            Self::InvalidMacroExpression {
                context,
                expression,
                reason,
            } => {
                write!(f, "在 {context} 中宏表达式 \"{expression}\" 无效：{reason}")
            }
            Self::InvalidTimeSignature {
                numerator,
                denominator,
            } => {
                write!(
                    f,
                    "拍号非法：{numerator}/{denominator}，分子须在 1..=32 且分母须为 2 的幂（1..=32）"
                )
            }
            Self::InvalidGainMillidb { context, value } => {
                write!(
                    f,
                    "{context} 的增益值 {value} 毫分贝越界，允许范围为 {MIN_GAIN_MILLIDB}..={MAX_GAIN_MILLIDB}"
                )
            }
            Self::InvalidPanPermille { context, value } => {
                write!(
                    f,
                    "{context} 的声像值 {value} 千分比越界，允许范围为 {MIN_PAN_PERMILLE}..={MAX_PAN_PERMILLE}"
                )
            }
            Self::DuplicateTrackScaffoldKey { key } => {
                write!(f, "实例化后出现重复的轨道脚手架键：\"{key}\"")
            }
            Self::DuplicateBusScaffoldKey { key } => {
                write!(f, "实例化后出现重复的母线脚手架键：\"{key}\"")
            }
            Self::DuplicateVcaScaffoldKey { key } => {
                write!(f, "实例化后出现重复的 VCA 编组键：\"{key}\"")
            }
            Self::InvalidRepeatCount {
                blueprint_key,
                count,
            } => {
                write!(
                    f,
                    "轨道蓝图 \"{blueprint_key}\" 的重复次数 {count} 超出安全范围"
                )
            }
            Self::InvalidRoutingEndpoint {
                source_key,
                target_key,
                relation,
            } => {
                write!(
                    f,
                    "路由端点无效：节点 \"{source_key}\" 的{relation}目标 \"{target_key}\" 不存在"
                )
            }
            Self::SelfRoutingForbidden { node_key } => {
                write!(f, "禁止节点自路由：\"{node_key}\" 不能将信号路由至自身")
            }
            Self::RoutingCycleDetected { nodes } => {
                write!(f, "检测到非法轨道路由环路，涉及节点：{}", nodes.join("、"))
            }
            Self::ChannelWidthMismatch {
                source_key,
                target_key,
                source_layout,
                target_layout,
            } => {
                write!(
                    f,
                    "路由声道布局不兼容：\"{source_key}\"（{}）无法接入 \"{target_key}\"（{}）",
                    source_layout.label_zh(),
                    target_layout.label_zh()
                )
            }
            Self::TrackQuotaExceeded { actual, limit } => {
                write!(f, "实例化轨道数量 {actual} 超过策略上限 {limit}")
            }
            Self::BusQuotaExceeded { actual, limit } => {
                write!(f, "实例化母线数量 {actual} 超过策略上限 {limit}")
            }
            Self::SendQuotaExceeded {
                node_key,
                actual,
                limit,
            } => {
                write!(
                    f,
                    "节点 \"{node_key}\" 的发送数量 {actual} 超过策略上限 {limit}"
                )
            }
            Self::InsertQuotaExceeded {
                node_key,
                actual,
                limit,
            } => {
                write!(
                    f,
                    "节点 \"{node_key}\" 的插入效果器数量 {actual} 超过策略上限 {limit}"
                )
            }
            Self::PluginPresetMissing {
                plugin_uid,
                preset_name,
            } => {
                write!(f, "插件 \"{plugin_uid}\" 缺少预设 \"{preset_name}\"")
            }
            Self::TemplateNotFound { template_id } => {
                write!(f, "未找到工程模板：\"{template_id}\"")
            }
            Self::DuplicateTemplateRegistration { template_id } => {
                write!(f, "工程模板已注册，禁止重复覆盖：\"{template_id}\"")
            }
            Self::NamespaceCollision { key } => {
                write!(f, "工作区已存在同键节点：\"{key}\"，请更换命名空间前缀")
            }
            Self::RollbackTokenNotFound { token_id } => {
                write!(f, "未找到编号为 {token_id} 的实例化回滚令牌")
            }
            Self::RollbackChecksumMismatch {
                token_id,
                want_checksum,
                actual_checksum,
            } => {
                write!(
                    f,
                    "回滚令牌 {token_id} 状态校验和不一致：期望 {want_checksum:016x}，实际 {actual_checksum:016x}"
                )
            }
            Self::SnapshotChecksumMismatch {
                want_checksum,
                actual_checksum,
            } => {
                write!(
                    f,
                    "实例化计划快照校验和不匹配：期望 {want_checksum:016x}，实际 {actual_checksum:016x}"
                )
            }
            Self::SnapshotParseFailed {
                line_number,
                reason,
            } => {
                write!(f, "解析快照第 {line_number} 行失败：{reason}")
            }
        }
    }
}

impl Error for TemplateInstantiatorError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChannelLayout {
    Mono,
    Stereo,
    Lcr,
    Quad,
    Surround51,
    Surround71,
    Atmos714,
    AmbisonicsFirstOrder,
}

impl ChannelLayout {
    pub fn channel_count(self) -> u16 {
        match self {
            Self::Mono => 1,
            Self::Stereo => 2,
            Self::Lcr => 3,
            Self::Quad => 4,
            Self::Surround51 => 6,
            Self::Surround71 => 8,
            Self::Atmos714 => 12,
            Self::AmbisonicsFirstOrder => 4,
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::Mono => "mono",
            Self::Stereo => "stereo",
            Self::Lcr => "lcr",
            Self::Quad => "quad",
            Self::Surround51 => "5.1",
            Self::Surround71 => "7.1",
            Self::Atmos714 => "7.1.4",
            Self::AmbisonicsFirstOrder => "foa",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "mono" => Some(Self::Mono),
            "stereo" => Some(Self::Stereo),
            "lcr" => Some(Self::Lcr),
            "quad" => Some(Self::Quad),
            "5.1" => Some(Self::Surround51),
            "7.1" => Some(Self::Surround71),
            "7.1.4" => Some(Self::Atmos714),
            "foa" => Some(Self::AmbisonicsFirstOrder),
            _ => None,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Mono => "单声道",
            Self::Stereo => "立体声",
            Self::Lcr => "三声道 LCR",
            Self::Quad => "四声道 Quad",
            Self::Surround51 => "5.1 环绕声",
            Self::Surround71 => "7.1 环绕声",
            Self::Atmos714 => "7.1.4 全景声",
            Self::AmbisonicsFirstOrder => "一阶球面声场 FOA",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SampleRateHz {
    Hz44100,
    Hz48000,
    Hz88200,
    Hz96000,
    Hz176400,
    Hz192000,
}

impl SampleRateHz {
    pub fn as_u32(self) -> u32 {
        match self {
            Self::Hz44100 => 44_100,
            Self::Hz48000 => 48_000,
            Self::Hz88200 => 88_200,
            Self::Hz96000 => 96_000,
            Self::Hz176400 => 176_400,
            Self::Hz192000 => 192_000,
        }
    }

    pub fn from_u32(hz: u32) -> Option<Self> {
        match hz {
            44_100 => Some(Self::Hz44100),
            48_000 => Some(Self::Hz48000),
            88_200 => Some(Self::Hz88200),
            96_000 => Some(Self::Hz96000),
            176_400 => Some(Self::Hz176400),
            192_000 => Some(Self::Hz192000),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MusicalKey {
    C,
    CSharp,
    D,
    DSharp,
    E,
    F,
    FSharp,
    G,
    GSharp,
    A,
    ASharp,
    B,
}

impl MusicalKey {
    pub fn code(self) -> &'static str {
        match self {
            Self::C => "C",
            Self::CSharp => "C#",
            Self::D => "D",
            Self::DSharp => "D#",
            Self::E => "E",
            Self::F => "F",
            Self::FSharp => "F#",
            Self::G => "G",
            Self::GSharp => "G#",
            Self::A => "A",
            Self::ASharp => "A#",
            Self::B => "B",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "C" => Some(Self::C),
            "C#" | "Db" => Some(Self::CSharp),
            "D" => Some(Self::D),
            "D#" | "Eb" => Some(Self::DSharp),
            "E" => Some(Self::E),
            "F" => Some(Self::F),
            "F#" | "Gb" => Some(Self::FSharp),
            "G" => Some(Self::G),
            "G#" | "Ab" => Some(Self::GSharp),
            "A" => Some(Self::A),
            "A#" | "Bb" => Some(Self::ASharp),
            "B" => Some(Self::B),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct TimeSignature {
    pub numerator: u8,
    pub denominator: u8,
}

impl TimeSignature {
    pub fn new(numerator: u8, denominator: u8) -> Result<Self, TemplateInstantiatorError> {
        let valid_den = matches!(denominator, 1 | 2 | 4 | 8 | 16 | 32);
        if numerator == 0 || numerator > 32 || !valid_den {
            return Err(TemplateInstantiatorError::InvalidTimeSignature {
                numerator,
                denominator,
            });
        }
        Ok(Self {
            numerator,
            denominator,
        })
    }

    pub fn render(self) -> String {
        format!("{}/{}", self.numerator, self.denominator)
    }

    pub fn parse(text: &str) -> Option<Self> {
        let mut parts = text.split('/');
        let num = parts.next()?.parse::<u8>().ok()?;
        let den = parts.next()?.parse::<u8>().ok()?;
        if parts.next().is_some() {
            return None;
        }
        Self::new(num, den).ok()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct ColorSwatch {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl ColorSwatch {
    pub fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 255 }
    }

    pub fn hex_rgba(self) -> String {
        format!("#{:02X}{:02X}{:02X}{:02X}", self.r, self.g, self.b, self.a)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PaletteRole {
    Vocals,
    Drums,
    Bass,
    Guitars,
    Keys,
    Orchestral,
    FxSend,
    SubmixBus,
    MasterBus,
    Utility,
}

impl PaletteRole {
    pub fn code(self) -> &'static str {
        match self {
            Self::Vocals => "vocals",
            Self::Drums => "drums",
            Self::Bass => "bass",
            Self::Guitars => "guitars",
            Self::Keys => "keys",
            Self::Orchestral => "orchestral",
            Self::FxSend => "fx_send",
            Self::SubmixBus => "submix_bus",
            Self::MasterBus => "master_bus",
            Self::Utility => "utility",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "vocals" => Some(Self::Vocals),
            "drums" => Some(Self::Drums),
            "bass" => Some(Self::Bass),
            "guitars" => Some(Self::Guitars),
            "keys" => Some(Self::Keys),
            "orchestral" => Some(Self::Orchestral),
            "fx_send" => Some(Self::FxSend),
            "submix_bus" => Some(Self::SubmixBus),
            "master_bus" => Some(Self::MasterBus),
            "utility" => Some(Self::Utility),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackColorPalette {
    pub palette_id: String,
    pub swatches: BTreeMap<PaletteRole, ColorSwatch>,
}

impl TrackColorPalette {
    pub fn studio_default() -> Self {
        let mut swatches = BTreeMap::new();
        swatches.insert(PaletteRole::Vocals, ColorSwatch::rgb(235, 112, 132));
        swatches.insert(PaletteRole::Drums, ColorSwatch::rgb(236, 154, 72));
        swatches.insert(PaletteRole::Bass, ColorSwatch::rgb(98, 126, 214));
        swatches.insert(PaletteRole::Guitars, ColorSwatch::rgb(88, 184, 128));
        swatches.insert(PaletteRole::Keys, ColorSwatch::rgb(174, 122, 224));
        swatches.insert(PaletteRole::Orchestral, ColorSwatch::rgb(214, 182, 92));
        swatches.insert(PaletteRole::FxSend, ColorSwatch::rgb(78, 192, 206));
        swatches.insert(PaletteRole::SubmixBus, ColorSwatch::rgb(112, 146, 178));
        swatches.insert(PaletteRole::MasterBus, ColorSwatch::rgb(216, 76, 76));
        swatches.insert(PaletteRole::Utility, ColorSwatch::rgb(142, 148, 158));
        Self {
            palette_id: String::from("studio_default"),
            swatches,
        }
    }

    pub fn resolve(&self, role: PaletteRole) -> ColorSwatch {
        match self.swatches.get(&role) {
            Some(swatch) => *swatch,
            None => ColorSwatch::rgb(142, 148, 158),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TrackRole {
    Audio,
    Instrument,
    Midi,
    Folder,
    AuxBus,
    FxReturn,
    VcaMaster,
    MasterOut,
    CueMonitor,
    StemPrint,
}

impl TrackRole {
    pub fn code(self) -> &'static str {
        match self {
            Self::Audio => "audio",
            Self::Instrument => "instrument",
            Self::Midi => "midi",
            Self::Folder => "folder",
            Self::AuxBus => "aux_bus",
            Self::FxReturn => "fx_return",
            Self::VcaMaster => "vca_master",
            Self::MasterOut => "master_out",
            Self::CueMonitor => "cue_monitor",
            Self::StemPrint => "stem_print",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "audio" => Some(Self::Audio),
            "instrument" => Some(Self::Instrument),
            "midi" => Some(Self::Midi),
            "folder" => Some(Self::Folder),
            "aux_bus" => Some(Self::AuxBus),
            "fx_return" => Some(Self::FxReturn),
            "vca_master" => Some(Self::VcaMaster),
            "master_out" => Some(Self::MasterOut),
            "cue_monitor" => Some(Self::CueMonitor),
            "stem_print" => Some(Self::StemPrint),
            _ => None,
        }
    }

    pub fn is_bus_role(self) -> bool {
        matches!(
            self,
            Self::AuxBus | Self::FxReturn | Self::MasterOut | Self::CueMonitor | Self::StemPrint
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MacroValueType {
    Text,
    Integer,
    DecimalMilli,
    Boolean,
    EnumOption,
    ChannelLayout,
    MusicalKey,
    TimeSignature,
}

impl MacroValueType {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Text => "文本",
            Self::Integer => "整数",
            Self::DecimalMilli => "定点小数",
            Self::Boolean => "布尔值",
            Self::EnumOption => "枚举选项",
            Self::ChannelLayout => "声道布局",
            Self::MusicalKey => "调性",
            Self::TimeSignature => "拍号",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum MacroValue {
    Text(String),
    Integer(i64),
    DecimalMilli(i64),
    Boolean(bool),
    EnumOption(String),
    ChannelLayout(ChannelLayout),
    MusicalKey(MusicalKey),
    TimeSignature(TimeSignature),
}

impl MacroValue {
    pub fn value_type(&self) -> MacroValueType {
        match self {
            Self::Text(_) => MacroValueType::Text,
            Self::Integer(_) => MacroValueType::Integer,
            Self::DecimalMilli(_) => MacroValueType::DecimalMilli,
            Self::Boolean(_) => MacroValueType::Boolean,
            Self::EnumOption(_) => MacroValueType::EnumOption,
            Self::ChannelLayout(_) => MacroValueType::ChannelLayout,
            Self::MusicalKey(_) => MacroValueType::MusicalKey,
            Self::TimeSignature(_) => MacroValueType::TimeSignature,
        }
    }

    pub fn render_string(&self) -> String {
        match self {
            Self::Text(text) => text.clone(),
            Self::Integer(num) => num.to_string(),
            Self::DecimalMilli(milli) => format_milli(*milli),
            Self::Boolean(flag) => {
                if *flag {
                    String::from("true")
                } else {
                    String::from("false")
                }
            }
            Self::EnumOption(opt) => opt.clone(),
            Self::ChannelLayout(layout) => String::from(layout.code()),
            Self::MusicalKey(key) => String::from(key.code()),
            Self::TimeSignature(sig) => sig.render(),
        }
    }

    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Self::Boolean(flag) => Some(*flag),
            _ => None,
        }
    }

    pub fn as_i64(&self) -> Option<i64> {
        match self {
            Self::Integer(num) => Some(*num),
            _ => None,
        }
    }
}

fn format_milli(value: i64) -> String {
    let neg = value < 0;
    let abs_val = value.unsigned_abs();
    let whole = abs_val / 1000;
    let frac = abs_val % 1000;
    if neg {
        format!("-{whole}.{frac:03}")
    } else {
        format!("{whole}.{frac:03}")
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MacroConstraint {
    TextLength {
        min_chars: usize,
        max_chars: usize,
    },
    IntRange {
        min: i64,
        max: i64,
        step: Option<i64>,
    },
    DecimalRangeMilli {
        min_milli: i64,
        max_milli: i64,
    },
    AllowedOptions(BTreeSet<String>),
    AsciiSlugOnly,
}

impl MacroConstraint {
    pub fn validate(
        &self,
        name: &str,
        value: &MacroValue,
    ) -> Result<(), TemplateInstantiatorError> {
        match (self, value) {
            (
                Self::TextLength {
                    min_chars,
                    max_chars,
                },
                MacroValue::Text(text),
            ) => {
                let len = text.chars().count();
                if len < *min_chars || len > *max_chars {
                    return Err(TemplateInstantiatorError::VariableConstraintViolation {
                        name: name.to_string(),
                        reason: format!("文本长度 {len} 超出允许范围 {min_chars}..={max_chars}"),
                    });
                }
                Ok(())
            }
            (Self::IntRange { min, max, step }, MacroValue::Integer(num)) => {
                if *num < *min || *num > *max {
                    return Err(TemplateInstantiatorError::VariableConstraintViolation {
                        name: name.to_string(),
                        reason: format!("整数值 {num} 超出允许范围 {min}..={max}"),
                    });
                }
                if let Some(step_val) = step
                    && *step_val > 0
                    && (*num - *min) % *step_val != 0
                {
                    return Err(TemplateInstantiatorError::VariableConstraintViolation {
                        name: name.to_string(),
                        reason: format!("整数值 {num} 不满足步进约束 {step_val}（起点 {min}）"),
                    });
                }
                Ok(())
            }
            (
                Self::DecimalRangeMilli {
                    min_milli,
                    max_milli,
                },
                MacroValue::DecimalMilli(num),
            ) => {
                if *num < *min_milli || *num > *max_milli {
                    return Err(TemplateInstantiatorError::VariableConstraintViolation {
                        name: name.to_string(),
                        reason: format!(
                            "定点小数值 {} 超出允许范围 {}..={}",
                            format_milli(*num),
                            format_milli(*min_milli),
                            format_milli(*max_milli)
                        ),
                    });
                }
                Ok(())
            }
            (Self::AllowedOptions(options), MacroValue::EnumOption(selected))
            | (Self::AllowedOptions(options), MacroValue::Text(selected)) => {
                if !options.contains(selected) {
                    let allowed: Vec<String> = options.iter().cloned().collect();
                    return Err(TemplateInstantiatorError::VariableConstraintViolation {
                        name: name.to_string(),
                        reason: format!(
                            "选项 \"{selected}\" 不在允许集合内（可选：{}）",
                            allowed.join("、")
                        ),
                    });
                }
                Ok(())
            }
            (Self::AsciiSlugOnly, MacroValue::Text(text)) => {
                if text.is_empty()
                    || !text
                        .chars()
                        .all(|ch| ch.is_ascii_alphanumeric() || ch == '_' || ch == '-')
                {
                    return Err(TemplateInstantiatorError::VariableConstraintViolation {
                        name: name.to_string(),
                        reason: format!(
                            "文本 \"{text}\" 必须为非空 ASCII 标识符（字母、数字、下划线或连字符）"
                        ),
                    });
                }
                Ok(())
            }
            _ => Ok(()),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MacroVariableSpec {
    pub name: String,
    pub display_label: String,
    pub value_type: MacroValueType,
    pub required: bool,
    pub default_value: Option<MacroValue>,
    pub derived_expression: Option<String>,
    pub constraints: Vec<MacroConstraint>,
}

impl MacroVariableSpec {
    pub fn validate_definition(&self) -> Result<(), TemplateInstantiatorError> {
        if !is_valid_var_name(&self.name) {
            return Err(TemplateInstantiatorError::InvalidVariableName {
                name: self.name.clone(),
            });
        }
        if let Some(default_val) = &self.default_value {
            if default_val.value_type() != self.value_type {
                return Err(TemplateInstantiatorError::VariableTypeMismatch {
                    name: self.name.clone(),
                    want_type: self.value_type,
                    actual_type: default_val.value_type(),
                });
            }
            for constraint in &self.constraints {
                constraint.validate(&self.name, default_val)?;
            }
        }
        if self.derived_expression.is_some() && self.value_type != MacroValueType::Text {
            return Err(TemplateInstantiatorError::VariableConstraintViolation {
                name: self.name.clone(),
                reason: String::from("仅文本类型宏变量支持派生模板表达式"),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConditionExpr {
    Always,
    VarEquals { var: String, value: MacroValue },
    VarNotEquals { var: String, value: MacroValue },
    VarIntAtLeast { var: String, threshold: i64 },
    VarIntAtMost { var: String, threshold: i64 },
    VarBoolTrue { var: String },
    All(Vec<ConditionExpr>),
    Any(Vec<ConditionExpr>),
    Not(Box<ConditionExpr>),
}

impl ConditionExpr {
    pub fn evaluate(
        &self,
        vars: &BTreeMap<String, MacroValue>,
        context: &str,
    ) -> Result<bool, TemplateInstantiatorError> {
        match self {
            Self::Always => Ok(true),
            Self::VarEquals { var, value } => {
                let actual = vars.get(var).ok_or_else(|| {
                    TemplateInstantiatorError::UndefinedMacroReference {
                        context: context.to_string(),
                        reference: var.clone(),
                    }
                })?;
                Ok(actual == value)
            }
            Self::VarNotEquals { var, value } => {
                let actual = vars.get(var).ok_or_else(|| {
                    TemplateInstantiatorError::UndefinedMacroReference {
                        context: context.to_string(),
                        reference: var.clone(),
                    }
                })?;
                Ok(actual != value)
            }
            Self::VarIntAtLeast { var, threshold } => {
                let actual = vars.get(var).ok_or_else(|| {
                    TemplateInstantiatorError::UndefinedMacroReference {
                        context: context.to_string(),
                        reference: var.clone(),
                    }
                })?;
                match actual.as_i64() {
                    Some(num) => Ok(num >= *threshold),
                    None => Err(TemplateInstantiatorError::VariableTypeMismatch {
                        name: var.clone(),
                        want_type: MacroValueType::Integer,
                        actual_type: actual.value_type(),
                    }),
                }
            }
            Self::VarIntAtMost { var, threshold } => {
                let actual = vars.get(var).ok_or_else(|| {
                    TemplateInstantiatorError::UndefinedMacroReference {
                        context: context.to_string(),
                        reference: var.clone(),
                    }
                })?;
                match actual.as_i64() {
                    Some(num) => Ok(num <= *threshold),
                    None => Err(TemplateInstantiatorError::VariableTypeMismatch {
                        name: var.clone(),
                        want_type: MacroValueType::Integer,
                        actual_type: actual.value_type(),
                    }),
                }
            }
            Self::VarBoolTrue { var } => {
                let actual = vars.get(var).ok_or_else(|| {
                    TemplateInstantiatorError::UndefinedMacroReference {
                        context: context.to_string(),
                        reference: var.clone(),
                    }
                })?;
                match actual.as_bool() {
                    Some(flag) => Ok(flag),
                    None => Err(TemplateInstantiatorError::VariableTypeMismatch {
                        name: var.clone(),
                        want_type: MacroValueType::Boolean,
                        actual_type: actual.value_type(),
                    }),
                }
            }
            Self::All(items) => {
                for item in items {
                    if !item.evaluate(vars, context)? {
                        return Ok(false);
                    }
                }
                Ok(true)
            }
            Self::Any(items) => {
                for item in items {
                    if item.evaluate(vars, context)? {
                        return Ok(true);
                    }
                }
                Ok(false)
            }
            Self::Not(inner) => Ok(!inner.evaluate(vars, context)?),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RepeatSpec {
    Fixed(u16),
    FromMacroVar {
        var_name: String,
        min_clamp: u16,
        max_clamp: u16,
    },
}

impl RepeatSpec {
    pub fn resolve(
        &self,
        blueprint_key: &str,
        vars: &BTreeMap<String, MacroValue>,
    ) -> Result<u16, TemplateInstantiatorError> {
        match self {
            Self::Fixed(count) => {
                if *count > 512 {
                    return Err(TemplateInstantiatorError::InvalidRepeatCount {
                        blueprint_key: blueprint_key.to_string(),
                        count: *count,
                    });
                }
                Ok(*count)
            }
            Self::FromMacroVar {
                var_name,
                min_clamp,
                max_clamp,
            } => {
                let actual = vars.get(var_name).ok_or_else(|| {
                    TemplateInstantiatorError::UndefinedMacroReference {
                        context: format!("轨道蓝图 \"{blueprint_key}\" 的重复次数"),
                        reference: var_name.clone(),
                    }
                })?;
                let raw = actual.as_i64().ok_or_else(|| {
                    TemplateInstantiatorError::VariableTypeMismatch {
                        name: var_name.clone(),
                        want_type: MacroValueType::Integer,
                        actual_type: actual.value_type(),
                    }
                })?;
                if raw < 0 || raw > 512 {
                    return Err(TemplateInstantiatorError::InvalidRepeatCount {
                        blueprint_key: blueprint_key.to_string(),
                        count: raw.clamp(0, u16::MAX as i64) as u16,
                    });
                }
                let count = (raw as u16).clamp(*min_clamp, *max_clamp);
                Ok(count)
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SendTapPoint {
    DirectPreInsert,
    PreFader,
    PostFader,
    PostPan,
}

impl SendTapPoint {
    pub fn code(self) -> &'static str {
        match self {
            Self::DirectPreInsert => "direct_pre_insert",
            Self::PreFader => "pre_fader",
            Self::PostFader => "post_fader",
            Self::PostPan => "post_pan",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "direct_pre_insert" => Some(Self::DirectPreInsert),
            "pre_fader" => Some(Self::PreFader),
            "post_fader" => Some(Self::PostFader),
            "post_pan" => Some(Self::PostPan),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InsertSlotBlueprint {
    pub slot_index: u8,
    pub plugin_uid: String,
    pub preset_template: String,
    pub bypassed_by_default: bool,
    pub estimated_latency_samples: u32,
    pub condition: ConditionExpr,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SendBlueprint {
    pub target_bus_key_template: String,
    pub level_millidb: i32,
    pub tap_point: SendTapPoint,
    pub muted_by_default: bool,
    pub is_sidechain: bool,
    pub condition: ConditionExpr,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackBlueprint {
    pub key_template: String,
    pub name_template: String,
    pub role: TrackRole,
    pub channel_layout: ChannelLayout,
    pub color_role: PaletteRole,
    pub parent_folder_key_template: Option<String>,
    pub output_bus_key_template: String,
    pub vca_group_key_template: Option<String>,
    pub initial_volume_millidb: i32,
    pub initial_pan_permille: i16,
    pub record_armed: bool,
    pub input_monitoring: bool,
    pub repeat: RepeatSpec,
    pub condition: ConditionExpr,
    pub inserts: Vec<InsertSlotBlueprint>,
    pub sends: Vec<SendBlueprint>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BusBlueprint {
    pub key_template: String,
    pub name_template: String,
    pub role: TrackRole,
    pub channel_layout: ChannelLayout,
    pub color_role: PaletteRole,
    pub output_bus_key_template: Option<String>,
    pub initial_volume_millidb: i32,
    pub condition: ConditionExpr,
    pub inserts: Vec<InsertSlotBlueprint>,
    pub sends: Vec<SendBlueprint>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VcaBlueprint {
    pub key_template: String,
    pub name_template: String,
    pub initial_gain_millidb: i32,
    pub condition: ConditionExpr,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MarkerBlueprint {
    pub name_template: String,
    pub bar_number: u32,
    pub beat_offset_ticks: u32,
    pub condition: ConditionExpr,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectTemplateSpec {
    pub template_id: String,
    pub display_name: String,
    pub version: String,
    pub default_sample_rate: SampleRateHz,
    pub default_bpm_milli: u32,
    pub default_time_signature: TimeSignature,
    pub default_key: MusicalKey,
    pub variables: Vec<MacroVariableSpec>,
    pub vcas: Vec<VcaBlueprint>,
    pub buses: Vec<BusBlueprint>,
    pub tracks: Vec<TrackBlueprint>,
    pub markers: Vec<MarkerBlueprint>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstantiationPolicy {
    pub max_tracks: usize,
    pub max_buses: usize,
    pub max_sends_per_node: usize,
    pub max_inserts_per_node: usize,
    pub max_macro_depth: usize,
    pub allow_channel_upmix: bool,
    pub allow_channel_downmix: bool,
    pub strict_preset_catalog: bool,
    pub auto_create_missing_master: bool,
}

impl Default for InstantiationPolicy {
    fn default() -> Self {
        Self {
            max_tracks: 256,
            max_buses: 64,
            max_sends_per_node: 16,
            max_inserts_per_node: 16,
            max_macro_depth: 16,
            allow_channel_upmix: true,
            allow_channel_downmix: false,
            strict_preset_catalog: false,
            auto_create_missing_master: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RoutingEdgeKind {
    MainOutput,
    AuxSend,
    SidechainSend,
}

impl RoutingEdgeKind {
    pub fn code(self) -> &'static str {
        match self {
            Self::MainOutput => "main_output",
            Self::AuxSend => "aux_send",
            Self::SidechainSend => "sidechain_send",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "main_output" => Some(Self::MainOutput),
            "aux_send" => Some(Self::AuxSend),
            "sidechain_send" => Some(Self::SidechainSend),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChannelAdaptation {
    ExactMatch,
    Upmix,
    Downmix,
}

impl ChannelAdaptation {
    pub fn code(self) -> &'static str {
        match self {
            Self::ExactMatch => "exact",
            Self::Upmix => "upmix",
            Self::Downmix => "downmix",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "exact" => Some(Self::ExactMatch),
            "upmix" => Some(Self::Upmix),
            "downmix" => Some(Self::Downmix),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MaterializedInsert {
    pub slot_index: u8,
    pub plugin_uid: String,
    pub preset_name: String,
    pub bypassed: bool,
    pub estimated_latency_samples: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MaterializedSend {
    pub target_bus_key: String,
    pub level_millidb: i32,
    pub tap_point: SendTapPoint,
    pub muted: bool,
    pub is_sidechain: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MaterializedTrack {
    pub key: String,
    pub name: String,
    pub role: TrackRole,
    pub channel_layout: ChannelLayout,
    pub color: ColorSwatch,
    pub parent_folder_key: Option<String>,
    pub output_bus_key: String,
    pub vca_group_key: Option<String>,
    pub volume_millidb: i32,
    pub pan_permille: i16,
    pub record_armed: bool,
    pub input_monitoring: bool,
    pub inserts: Vec<MaterializedInsert>,
    pub sends: Vec<MaterializedSend>,
    pub local_latency_samples: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MaterializedBus {
    pub key: String,
    pub name: String,
    pub role: TrackRole,
    pub channel_layout: ChannelLayout,
    pub color: ColorSwatch,
    pub output_bus_key: Option<String>,
    pub volume_millidb: i32,
    pub inserts: Vec<MaterializedInsert>,
    pub sends: Vec<MaterializedSend>,
    pub local_latency_samples: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MaterializedVca {
    pub key: String,
    pub name: String,
    pub gain_millidb: i32,
    pub member_track_keys: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MaterializedMarker {
    pub name: String,
    pub bar_number: u32,
    pub beat_offset_ticks: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct RoutingEdge {
    pub source_key: String,
    pub target_key: String,
    pub kind: RoutingEdgeKind,
    pub source_layout: ChannelLayout,
    pub target_layout: ChannelLayout,
    pub adaptation: ChannelAdaptation,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InstantiationWarning {
    OrphanBus {
        bus_key: String,
        message: String,
    },
    ChannelAdaptationApplied {
        source_key: String,
        target_key: String,
        adaptation: ChannelAdaptation,
        message: String,
    },
    AutoCreatedMasterBus {
        bus_key: String,
        message: String,
    },
    UnusedVcaGroup {
        vca_key: String,
        message: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstantiationPlan {
    pub template_id: String,
    pub template_version: String,
    pub namespace_prefix: String,
    pub sample_rate: SampleRateHz,
    pub bpm_milli: u32,
    pub time_signature: TimeSignature,
    pub musical_key: MusicalKey,
    pub resolved_variables: BTreeMap<String, MacroValue>,
    pub tracks: BTreeMap<String, MaterializedTrack>,
    pub buses: BTreeMap<String, MaterializedBus>,
    pub vcas: BTreeMap<String, MaterializedVca>,
    pub markers: Vec<MaterializedMarker>,
    pub routing_edges: Vec<RoutingEdge>,
    pub topological_order: Vec<String>,
    pub cumulative_pdc_samples: BTreeMap<String, u32>,
    pub max_routing_depth: usize,
    pub total_project_latency_samples: u32,
    pub warnings: Vec<InstantiationWarning>,
    pub plan_checksum: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanDiff {
    pub added_tracks: Vec<String>,
    pub removed_tracks: Vec<String>,
    pub modified_tracks: Vec<String>,
    pub added_buses: Vec<String>,
    pub removed_buses: Vec<String>,
    pub modified_buses: Vec<String>,
    pub added_edges: Vec<RoutingEdge>,
    pub removed_edges: Vec<RoutingEdge>,
    pub variable_changes: BTreeMap<String, (Option<String>, Option<String>)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkspaceProjectState {
    pub tracks: BTreeMap<String, MaterializedTrack>,
    pub buses: BTreeMap<String, MaterializedBus>,
    pub vcas: BTreeMap<String, MaterializedVca>,
    pub markers: Vec<MaterializedMarker>,
    pub routing_edges: Vec<RoutingEdge>,
}

impl WorkspaceProjectState {
    pub fn empty() -> Self {
        Self {
            tracks: BTreeMap::new(),
            buses: BTreeMap::new(),
            vcas: BTreeMap::new(),
            markers: Vec::new(),
            routing_edges: Vec::new(),
        }
    }

    pub fn checksum(&self) -> u64 {
        let mut hasher = Fnv1aHasher::new();
        hasher.write_usize(self.tracks.len());
        for (key, track) in &self.tracks {
            hasher.write_str(key);
            hasher.write_str(&track.name);
            hasher.write_str(track.role.code());
            hasher.write_str(track.channel_layout.code());
            hasher.write_str(&track.output_bus_key);
            hasher.write_i32(track.volume_millidb);
            hasher.write_i16(track.pan_permille);
            hasher.write_u32(track.local_latency_samples);
        }
        hasher.write_usize(self.buses.len());
        for (key, bus) in &self.buses {
            hasher.write_str(key);
            hasher.write_str(&bus.name);
            hasher.write_str(bus.role.code());
            hasher.write_str(bus.channel_layout.code());
            if let Some(out) = &bus.output_bus_key {
                hasher.write_str(out);
            }
            hasher.write_i32(bus.volume_millidb);
            hasher.write_u32(bus.local_latency_samples);
        }
        hasher.write_usize(self.vcas.len());
        for (key, vca) in &self.vcas {
            hasher.write_str(key);
            hasher.write_str(&vca.name);
            hasher.write_i32(vca.gain_millidb);
            hasher.write_usize(vca.member_track_keys.len());
        }
        hasher.write_usize(self.markers.len());
        for marker in &self.markers {
            hasher.write_str(&marker.name);
            hasher.write_u32(marker.bar_number);
            hasher.write_u32(marker.beat_offset_ticks);
        }
        hasher.write_usize(self.routing_edges.len());
        for edge in &self.routing_edges {
            hasher.write_str(&edge.source_key);
            hasher.write_str(&edge.target_key);
            hasher.write_str(edge.kind.code());
            hasher.write_str(edge.adaptation.code());
        }
        hasher.finish()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RollbackRecord {
    pub token_id: u64,
    pub template_id: String,
    pub namespace_prefix: String,
    pub before_state: WorkspaceProjectState,
    pub after_checksum: u64,
    pub inserted_track_keys: Vec<String>,
    pub inserted_bus_keys: Vec<String>,
    pub inserted_vca_keys: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstantiationReceipt {
    pub token_id: u64,
    pub template_id: String,
    pub plan_checksum: u64,
    pub workspace_checksum: u64,
    pub track_count_added: usize,
    pub bus_count_added: usize,
    pub vca_count_added: usize,
    pub warning_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RollbackSummary {
    pub token_id: u64,
    pub template_id: String,
    pub restored_checksum: u64,
    pub removed_tracks: usize,
    pub removed_buses: usize,
    pub removed_vcas: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AuditAction {
    TemplateRegistered,
    PreviewGenerated,
    InstantiationCommitted,
    InstantiationRolledBack,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditEvent {
    pub sequence: u64,
    pub action: AuditAction,
    pub template_id: String,
    pub summary_zh: String,
}

#[derive(Debug, Clone)]
pub struct TemplateWorkspaceEngine {
    policy: InstantiationPolicy,
    palette: TrackColorPalette,
    templates: BTreeMap<String, ProjectTemplateSpec>,
    preset_catalog: BTreeMap<String, BTreeSet<String>>,
    workspace: WorkspaceProjectState,
    rollback_records: BTreeMap<u64, RollbackRecord>,
    next_token_id: u64,
    audit_log: Vec<AuditEvent>,
    next_audit_seq: u64,
}

impl TemplateWorkspaceEngine {
    pub fn new(policy: InstantiationPolicy, palette: TrackColorPalette) -> Self {
        Self {
            policy,
            palette,
            templates: BTreeMap::new(),
            preset_catalog: BTreeMap::new(),
            workspace: WorkspaceProjectState::empty(),
            rollback_records: BTreeMap::new(),
            next_token_id: 1,
            audit_log: Vec::new(),
            next_audit_seq: 1,
        }
    }

    pub fn policy(&self) -> &InstantiationPolicy {
        &self.policy
    }

    pub fn workspace(&self) -> &WorkspaceProjectState {
        &self.workspace
    }

    pub fn audit_log(&self) -> &[AuditEvent] {
        &self.audit_log
    }

    pub fn register_plugin_preset(&mut self, plugin_uid: &str, preset_name: &str) {
        self.preset_catalog
            .entry(plugin_uid.to_string())
            .or_default()
            .insert(preset_name.to_string());
    }

    pub fn register_template(
        &mut self,
        spec: ProjectTemplateSpec,
    ) -> Result<(), TemplateInstantiatorError> {
        validate_template_spec(&spec)?;
        if self.templates.contains_key(&spec.template_id) {
            return Err(TemplateInstantiatorError::DuplicateTemplateRegistration {
                template_id: spec.template_id,
            });
        }
        let template_id = spec.template_id.clone();
        let display_name = spec.display_name.clone();
        self.templates.insert(template_id.clone(), spec);
        self.push_audit(
            AuditAction::TemplateRegistered,
            &template_id,
            format!("已注册工程模板 \"{display_name}\"（{template_id}）"),
        );
        Ok(())
    }

    pub fn preview_instantiation(
        &mut self,
        template_id: &str,
        user_inputs: &BTreeMap<String, MacroValue>,
        namespace_prefix: &str,
    ) -> Result<InstantiationPlan, TemplateInstantiatorError> {
        let spec = self.templates.get(template_id).ok_or_else(|| {
            TemplateInstantiatorError::TemplateNotFound {
                template_id: template_id.to_string(),
            }
        })?;
        let plan = instantiate_template_spec(
            spec,
            user_inputs,
            namespace_prefix,
            &self.policy,
            &self.palette,
            &self.preset_catalog,
        )?;
        self.push_audit(
            AuditAction::PreviewGenerated,
            template_id,
            format!(
                "已生成模板 \"{template_id}\" 的实例化预览：{} 条轨道、{} 条母线、{} 条路由边",
                plan.tracks.len(),
                plan.buses.len(),
                plan.routing_edges.len()
            ),
        );
        Ok(plan)
    }

    pub fn commit_instantiation(
        &mut self,
        template_id: &str,
        user_inputs: &BTreeMap<String, MacroValue>,
        namespace_prefix: &str,
    ) -> Result<InstantiationReceipt, TemplateInstantiatorError> {
        let spec = self.templates.get(template_id).ok_or_else(|| {
            TemplateInstantiatorError::TemplateNotFound {
                template_id: template_id.to_string(),
            }
        })?;
        let plan = instantiate_template_spec(
            spec,
            user_inputs,
            namespace_prefix,
            &self.policy,
            &self.palette,
            &self.preset_catalog,
        )?;

        for key in plan.tracks.keys() {
            if self.workspace.tracks.contains_key(key) {
                return Err(TemplateInstantiatorError::NamespaceCollision { key: key.clone() });
            }
        }
        for key in plan.buses.keys() {
            if self.workspace.buses.contains_key(key) {
                return Err(TemplateInstantiatorError::NamespaceCollision { key: key.clone() });
            }
        }
        for key in plan.vcas.keys() {
            if self.workspace.vcas.contains_key(key) {
                return Err(TemplateInstantiatorError::NamespaceCollision { key: key.clone() });
            }
        }

        let before_state = self.workspace.clone();
        let inserted_track_keys: Vec<String> = plan.tracks.keys().cloned().collect();
        let inserted_bus_keys: Vec<String> = plan.buses.keys().cloned().collect();
        let inserted_vca_keys: Vec<String> = plan.vcas.keys().cloned().collect();

        for (k, v) in plan.tracks {
            self.workspace.tracks.insert(k, v);
        }
        for (k, v) in plan.buses {
            self.workspace.buses.insert(k, v);
        }
        for (k, v) in plan.vcas {
            self.workspace.vcas.insert(k, v);
        }
        self.workspace.markers.extend(plan.markers);
        self.workspace.routing_edges.extend(plan.routing_edges);
        self.workspace.routing_edges.sort();
        self.workspace.routing_edges.dedup();

        let after_checksum = self.workspace.checksum();
        let token_id = self.next_token_id;
        self.next_token_id += 1;

        let track_count_added = inserted_track_keys.len();
        let bus_count_added = inserted_bus_keys.len();
        let vca_count_added = inserted_vca_keys.len();
        let warning_count = plan.warnings.len();

        self.rollback_records.insert(
            token_id,
            RollbackRecord {
                token_id,
                template_id: template_id.to_string(),
                namespace_prefix: namespace_prefix.to_string(),
                before_state,
                after_checksum,
                inserted_track_keys,
                inserted_bus_keys,
                inserted_vca_keys,
            },
        );

        self.push_audit(
            AuditAction::InstantiationCommitted,
            template_id,
            format!(
                "已提交模板 \"{template_id}\" 实例化（令牌 #{token_id}）：新增 {track_count_added} 条轨道、{bus_count_added} 条母线、{vca_count_added} 个 VCA"
            ),
        );

        Ok(InstantiationReceipt {
            token_id,
            template_id: template_id.to_string(),
            plan_checksum: plan.plan_checksum,
            workspace_checksum: after_checksum,
            track_count_added,
            bus_count_added,
            vca_count_added,
            warning_count,
        })
    }

    pub fn rollback_instantiation(
        &mut self,
        token_id: u64,
    ) -> Result<RollbackSummary, TemplateInstantiatorError> {
        let current_checksum = self.workspace.checksum();
        let record = self
            .rollback_records
            .get(&token_id)
            .ok_or(TemplateInstantiatorError::RollbackTokenNotFound { token_id })?;
        if record.after_checksum != current_checksum {
            return Err(TemplateInstantiatorError::RollbackChecksumMismatch {
                token_id,
                want_checksum: record.after_checksum,
                actual_checksum: current_checksum,
            });
        }

        let record = match self.rollback_records.remove(&token_id) {
            Some(rec) => rec,
            None => return Err(TemplateInstantiatorError::RollbackTokenNotFound { token_id }),
        };

        let removed_tracks = record.inserted_track_keys.len();
        let removed_buses = record.inserted_bus_keys.len();
        let removed_vcas = record.inserted_vca_keys.len();
        let template_id = record.template_id.clone();

        self.workspace = record.before_state;
        let restored_checksum = self.workspace.checksum();

        self.push_audit(
            AuditAction::InstantiationRolledBack,
            &template_id,
            format!(
                "已回滚实例化令牌 #{token_id}（模板 \"{template_id}\"）：移除 {removed_tracks} 条轨道、{removed_buses} 条母线、{removed_vcas} 个 VCA"
            ),
        );

        Ok(RollbackSummary {
            token_id,
            template_id,
            restored_checksum,
            removed_tracks,
            removed_buses,
            removed_vcas,
        })
    }

    fn push_audit(&mut self, action: AuditAction, template_id: &str, summary_zh: String) {
        let sequence = self.next_audit_seq;
        self.next_audit_seq += 1;
        self.audit_log.push(AuditEvent {
            sequence,
            action,
            template_id: template_id.to_string(),
            summary_zh,
        });
    }
}

pub fn validate_template_spec(spec: &ProjectTemplateSpec) -> Result<(), TemplateInstantiatorError> {
    if !is_valid_template_id(&spec.template_id) {
        return Err(TemplateInstantiatorError::InvalidTemplateId {
            id: spec.template_id.clone(),
        });
    }
    let mut seen_vars = BTreeSet::new();
    for var in &spec.variables {
        var.validate_definition()?;
        if !seen_vars.insert(var.name.clone()) {
            return Err(TemplateInstantiatorError::DuplicateVariableDefinition {
                name: var.name.clone(),
            });
        }
    }
    Ok(())
}

pub fn resolve_macro_variables(
    spec: &ProjectTemplateSpec,
    user_inputs: &BTreeMap<String, MacroValue>,
    max_depth: usize,
) -> Result<BTreeMap<String, MacroValue>, TemplateInstantiatorError> {
    validate_template_spec(spec)?;

    let mut spec_map: BTreeMap<String, &MacroVariableSpec> = BTreeMap::new();
    for var in &spec.variables {
        spec_map.insert(var.name.clone(), var);
    }

    let mut resolved: BTreeMap<String, MacroValue> = BTreeMap::new();
    resolved.insert(
        String::from("template_id"),
        MacroValue::Text(spec.template_id.clone()),
    );
    resolved.insert(
        String::from("template_version"),
        MacroValue::Text(spec.version.clone()),
    );

    let mut derived_vars: BTreeMap<String, &MacroVariableSpec> = BTreeMap::new();

    for var in &spec.variables {
        if let Some(provided) = user_inputs.get(&var.name) {
            if provided.value_type() != var.value_type {
                return Err(TemplateInstantiatorError::VariableTypeMismatch {
                    name: var.name.clone(),
                    want_type: var.value_type,
                    actual_type: provided.value_type(),
                });
            }
            for constraint in &var.constraints {
                constraint.validate(&var.name, provided)?;
            }
            resolved.insert(var.name.clone(), provided.clone());
        } else if var.derived_expression.is_some() {
            derived_vars.insert(var.name.clone(), var);
        } else if let Some(default_val) = &var.default_value {
            resolved.insert(var.name.clone(), default_val.clone());
        } else if var.required {
            return Err(TemplateInstantiatorError::MissingRequiredVariable {
                name: var.name.clone(),
            });
        }
    }

    let mut visiting = Vec::new();
    let mut visited = BTreeSet::new();
    let derived_keys: Vec<String> = derived_vars.keys().cloned().collect();
    for key in derived_keys {
        resolve_derived_var(
            &key,
            &derived_vars,
            &mut resolved,
            &mut visiting,
            &mut visited,
            max_depth,
        )?;
    }

    for (name, val) in &resolved {
        if let Some(var_spec) = spec_map.get(name) {
            for constraint in &var_spec.constraints {
                constraint.validate(name, val)?;
            }
        }
    }

    Ok(resolved)
}

fn resolve_derived_var(
    var_name: &str,
    derived_vars: &BTreeMap<String, &MacroVariableSpec>,
    resolved: &mut BTreeMap<String, MacroValue>,
    visiting: &mut Vec<String>,
    visited: &mut BTreeSet<String>,
    max_depth: usize,
) -> Result<(), TemplateInstantiatorError> {
    if visited.contains(var_name) || resolved.contains_key(var_name) {
        return Ok(());
    }
    if visiting.len() >= max_depth {
        return Err(TemplateInstantiatorError::MacroRecursionLimitExceeded {
            variable: var_name.to_string(),
            limit: max_depth,
        });
    }
    if let Some(pos) = visiting.iter().position(|item| item == var_name) {
        let mut chain = visiting[pos..].to_vec();
        chain.push(var_name.to_string());
        return Err(TemplateInstantiatorError::CyclicMacroDependency { chain });
    }

    let var_spec = match derived_vars.get(var_name) {
        Some(spec) => *spec,
        None => return Ok(()),
    };
    let expr = match &var_spec.derived_expression {
        Some(text) => text,
        None => return Ok(()),
    };

    visiting.push(var_name.to_string());
    let refs = extract_macro_references(expr, &format!("派生宏变量 \"{var_name}\""))?;
    for dep in &refs {
        if derived_vars.contains_key(dep) && !resolved.contains_key(dep) {
            resolve_derived_var(dep, derived_vars, resolved, visiting, visited, max_depth)?;
        }
    }

    let rendered = interpolate_macro_string(expr, resolved, &format!("派生宏变量 \"{var_name}\""))?;
    visiting.pop();
    visited.insert(var_name.to_string());
    resolved.insert(var_name.to_string(), MacroValue::Text(rendered));
    Ok(())
}

pub fn extract_macro_references(
    template: &str,
    context: &str,
) -> Result<Vec<String>, TemplateInstantiatorError> {
    let mut refs = Vec::new();
    let bytes = template.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'$' && i + 1 < bytes.len() && bytes[i + 1] == b'{' {
            let start = i + 2;
            let mut end = start;
            while end < bytes.len() && bytes[end] != b'}' {
                end += 1;
            }
            if end >= bytes.len() {
                return Err(TemplateInstantiatorError::InvalidMacroExpression {
                    context: context.to_string(),
                    expression: template.to_string(),
                    reason: String::from("缺少闭合花括号 '}'"),
                });
            }
            let inner = &template[start..end];
            let var_part = match inner.split('|').next() {
                Some(part) => part.trim(),
                None => "",
            };
            if var_part.is_empty() {
                return Err(TemplateInstantiatorError::InvalidMacroExpression {
                    context: context.to_string(),
                    expression: template.to_string(),
                    reason: String::from("占位符中宏变量名为空"),
                });
            }
            refs.push(var_part.to_string());
            i = end + 1;
        } else {
            i += 1;
        }
    }
    Ok(refs)
}

pub fn interpolate_macro_string(
    template: &str,
    vars: &BTreeMap<String, MacroValue>,
    context: &str,
) -> Result<String, TemplateInstantiatorError> {
    let mut output = String::with_capacity(template.len());
    let bytes = template.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'$' && i + 1 < bytes.len() && bytes[i + 1] == b'{' {
            let start = i + 2;
            let mut end = start;
            while end < bytes.len() && bytes[end] != b'}' {
                end += 1;
            }
            if end >= bytes.len() {
                return Err(TemplateInstantiatorError::InvalidMacroExpression {
                    context: context.to_string(),
                    expression: template.to_string(),
                    reason: String::from("缺少闭合花括号 '}'"),
                });
            }
            let inner = &template[start..end];
            let mut segments = inner.split('|');
            let var_name = match segments.next() {
                Some(name) => name.trim(),
                None => "",
            };
            if var_name.is_empty() {
                return Err(TemplateInstantiatorError::InvalidMacroExpression {
                    context: context.to_string(),
                    expression: template.to_string(),
                    reason: String::from("占位符中宏变量名为空"),
                });
            }

            let filters: Vec<&str> = segments.map(str::trim).collect();
            let mut fallback: Option<String> = None;
            for filter in &filters {
                if let Some(rest) = filter.strip_prefix("default:") {
                    fallback = Some(rest.to_string());
                }
            }

            let mut current = match vars.get(var_name) {
                Some(val) => val.render_string(),
                None => match fallback {
                    Some(fb) => fb,
                    None => {
                        return Err(TemplateInstantiatorError::UndefinedMacroReference {
                            context: context.to_string(),
                            reference: var_name.to_string(),
                        });
                    }
                },
            };

            for filter in filters {
                if filter.starts_with("default:") {
                    continue;
                }
                current = apply_macro_filter(&current, filter, context, template)?;
            }
            output.push_str(&current);
            i = end + 1;
        } else {
            let ch = match template[i..].chars().next() {
                Some(c) => c,
                None => break,
            };
            output.push(ch);
            i += ch.len_utf8();
        }
    }
    Ok(output)
}

fn apply_macro_filter(
    input: &str,
    filter: &str,
    context: &str,
    expression: &str,
) -> Result<String, TemplateInstantiatorError> {
    match filter {
        "upper" => Ok(input.to_uppercase()),
        "lower" => Ok(input.to_lowercase()),
        "trim" => Ok(input.trim().to_string()),
        "slug" => Ok(to_ascii_slug(input)),
        "pad2" => match input.parse::<i64>() {
            Ok(num) => Ok(format!("{num:02}")),
            Err(_) => Err(TemplateInstantiatorError::InvalidMacroExpression {
                context: context.to_string(),
                expression: expression.to_string(),
                reason: format!("过滤器 pad2 仅支持整数，实际值为 \"{input}\""),
            }),
        },
        "pad3" => match input.parse::<i64>() {
            Ok(num) => Ok(format!("{num:03}")),
            Err(_) => Err(TemplateInstantiatorError::InvalidMacroExpression {
                context: context.to_string(),
                expression: expression.to_string(),
                reason: format!("过滤器 pad3 仅支持整数，实际值为 \"{input}\""),
            }),
        },
        other => Err(TemplateInstantiatorError::InvalidMacroExpression {
            context: context.to_string(),
            expression: expression.to_string(),
            reason: format!("不支持的宏过滤器：\"{other}\""),
        }),
    }
}

pub fn instantiate_template_spec(
    spec: &ProjectTemplateSpec,
    user_inputs: &BTreeMap<String, MacroValue>,
    namespace_prefix: &str,
    policy: &InstantiationPolicy,
    palette: &TrackColorPalette,
    preset_catalog: &BTreeMap<String, BTreeSet<String>>,
) -> Result<InstantiationPlan, TemplateInstantiatorError> {
    let resolved_variables = resolve_macro_variables(spec, user_inputs, policy.max_macro_depth)?;

    let mut vcas: BTreeMap<String, MaterializedVca> = BTreeMap::new();
    for vca_bp in &spec.vcas {
        if !vca_bp
            .condition
            .evaluate(&resolved_variables, &vca_bp.key_template)?
        {
            continue;
        }
        validate_gain(vca_bp.initial_gain_millidb, &vca_bp.key_template)?;
        let raw_key =
            interpolate_macro_string(&vca_bp.key_template, &resolved_variables, "VCA 键")?;
        let key = apply_namespace(namespace_prefix, &raw_key);
        if vcas.contains_key(&key) {
            return Err(TemplateInstantiatorError::DuplicateVcaScaffoldKey { key });
        }
        let name =
            interpolate_macro_string(&vca_bp.name_template, &resolved_variables, "VCA 名称")?;
        vcas.insert(
            key.clone(),
            MaterializedVca {
                key,
                name,
                gain_millidb: vca_bp.initial_gain_millidb,
                member_track_keys: Vec::new(),
            },
        );
    }

    let mut buses: BTreeMap<String, MaterializedBus> = BTreeMap::new();
    for bus_bp in &spec.buses {
        if !bus_bp
            .condition
            .evaluate(&resolved_variables, &bus_bp.key_template)?
        {
            continue;
        }
        validate_gain(bus_bp.initial_volume_millidb, &bus_bp.key_template)?;
        let raw_key =
            interpolate_macro_string(&bus_bp.key_template, &resolved_variables, "母线键")?;
        let key = apply_namespace(namespace_prefix, &raw_key);
        if buses.contains_key(&key) {
            return Err(TemplateInstantiatorError::DuplicateBusScaffoldKey { key });
        }
        let name =
            interpolate_macro_string(&bus_bp.name_template, &resolved_variables, "母线名称")?;
        let output_bus_key = match &bus_bp.output_bus_key_template {
            Some(tpl) => {
                let raw_out = interpolate_macro_string(
                    tpl,
                    &resolved_variables,
                    &format!("母线 \"{key}\" 输出"),
                )?;
                Some(apply_namespace(namespace_prefix, &raw_out))
            }
            None => None,
        };
        let inserts = materialize_inserts(
            &key,
            &bus_bp.inserts,
            &resolved_variables,
            policy,
            preset_catalog,
        )?;
        let sends = materialize_sends(
            &key,
            &bus_bp.sends,
            &resolved_variables,
            namespace_prefix,
            policy,
        )?;
        let local_latency_samples = compute_local_latency(&inserts);
        buses.insert(
            key.clone(),
            MaterializedBus {
                key,
                name,
                role: bus_bp.role,
                channel_layout: bus_bp.channel_layout,
                color: palette.resolve(bus_bp.color_role),
                output_bus_key,
                volume_millidb: bus_bp.initial_volume_millidb,
                inserts,
                sends,
                local_latency_samples,
            },
        );
    }

    let mut warnings = Vec::new();
    let master_key = apply_namespace(namespace_prefix, "bus_master");
    if policy.auto_create_missing_master && !buses.values().any(|b| b.role == TrackRole::MasterOut)
    {
        buses.insert(
            master_key.clone(),
            MaterializedBus {
                key: master_key.clone(),
                name: String::from("主输出母线"),
                role: TrackRole::MasterOut,
                channel_layout: ChannelLayout::Stereo,
                color: palette.resolve(PaletteRole::MasterBus),
                output_bus_key: None,
                volume_millidb: 0,
                inserts: Vec::new(),
                sends: Vec::new(),
                local_latency_samples: 0,
            },
        );
        warnings.push(InstantiationWarning::AutoCreatedMasterBus {
            bus_key: master_key,
            message: String::from("模板未显式声明主输出母线，已按策略自动补齐立体声主母线"),
        });
    }

    if buses.len() > policy.max_buses {
        return Err(TemplateInstantiatorError::BusQuotaExceeded {
            actual: buses.len(),
            limit: policy.max_buses,
        });
    }

    let mut tracks: BTreeMap<String, MaterializedTrack> = BTreeMap::new();
    for track_bp in &spec.tracks {
        if !track_bp
            .condition
            .evaluate(&resolved_variables, &track_bp.key_template)?
        {
            continue;
        }
        validate_gain(track_bp.initial_volume_millidb, &track_bp.key_template)?;
        validate_pan(track_bp.initial_pan_permille, &track_bp.key_template)?;
        let repeat_count = track_bp
            .repeat
            .resolve(&track_bp.key_template, &resolved_variables)?;

        for idx in 0..repeat_count {
            let mut loop_vars = resolved_variables.clone();
            loop_vars.insert(String::from("index"), MacroValue::Integer(idx as i64));
            loop_vars.insert(
                String::from("index1"),
                MacroValue::Integer((idx + 1) as i64),
            );
            loop_vars.insert(
                String::from("index_pad2"),
                MacroValue::Text(format!("{:02}", idx + 1)),
            );
            loop_vars.insert(
                String::from("index_pad3"),
                MacroValue::Text(format!("{:03}", idx + 1)),
            );

            let raw_key = interpolate_macro_string(&track_bp.key_template, &loop_vars, "轨道键")?;
            let key = apply_namespace(namespace_prefix, &raw_key);
            if tracks.contains_key(&key) {
                return Err(TemplateInstantiatorError::DuplicateTrackScaffoldKey { key });
            }
            if buses.contains_key(&key) {
                return Err(TemplateInstantiatorError::DuplicateTrackScaffoldKey { key });
            }

            let name = interpolate_macro_string(&track_bp.name_template, &loop_vars, "轨道名称")?;
            let parent_folder_key = match &track_bp.parent_folder_key_template {
                Some(tpl) => {
                    let raw_parent = interpolate_macro_string(
                        tpl,
                        &loop_vars,
                        &format!("轨道 \"{key}\" 所属编组文件夹"),
                    )?;
                    Some(apply_namespace(namespace_prefix, &raw_parent))
                }
                None => None,
            };
            let raw_output = interpolate_macro_string(
                &track_bp.output_bus_key_template,
                &loop_vars,
                &format!("轨道 \"{key}\" 输出母线"),
            )?;
            let output_bus_key = apply_namespace(namespace_prefix, &raw_output);
            let vca_group_key = match &track_bp.vca_group_key_template {
                Some(tpl) => {
                    let raw_vca = interpolate_macro_string(
                        tpl,
                        &loop_vars,
                        &format!("轨道 \"{key}\" 所属 VCA"),
                    )?;
                    Some(apply_namespace(namespace_prefix, &raw_vca))
                }
                None => None,
            };

            let inserts =
                materialize_inserts(&key, &track_bp.inserts, &loop_vars, policy, preset_catalog)?;
            let sends =
                materialize_sends(&key, &track_bp.sends, &loop_vars, namespace_prefix, policy)?;
            let local_latency_samples = compute_local_latency(&inserts);

            tracks.insert(
                key.clone(),
                MaterializedTrack {
                    key,
                    name,
                    role: track_bp.role,
                    channel_layout: track_bp.channel_layout,
                    color: palette.resolve(track_bp.color_role),
                    parent_folder_key,
                    output_bus_key,
                    vca_group_key,
                    volume_millidb: track_bp.initial_volume_millidb,
                    pan_permille: track_bp.initial_pan_permille,
                    record_armed: track_bp.record_armed,
                    input_monitoring: track_bp.input_monitoring,
                    inserts,
                    sends,
                    local_latency_samples,
                },
            );
        }
    }

    if tracks.len() > policy.max_tracks {
        return Err(TemplateInstantiatorError::TrackQuotaExceeded {
            actual: tracks.len(),
            limit: policy.max_tracks,
        });
    }

    for (track_key, track) in &tracks {
        if let Some(folder_key) = &track.parent_folder_key {
            if folder_key == track_key {
                return Err(TemplateInstantiatorError::SelfRoutingForbidden {
                    node_key: track_key.clone(),
                });
            }
            match tracks.get(folder_key) {
                Some(parent) if parent.role == TrackRole::Folder => {}
                _ => {
                    return Err(TemplateInstantiatorError::InvalidRoutingEndpoint {
                        source_key: track_key.clone(),
                        target_key: folder_key.clone(),
                        relation: String::from("父级文件夹"),
                    });
                }
            }
        }
        if let Some(vca_key) = &track.vca_group_key {
            match vcas.get_mut(vca_key) {
                Some(vca) => vca.member_track_keys.push(track_key.clone()),
                None => {
                    return Err(TemplateInstantiatorError::InvalidRoutingEndpoint {
                        source_key: track_key.clone(),
                        target_key: vca_key.clone(),
                        relation: String::from("VCA 编组"),
                    });
                }
            }
        }
    }

    for vca in vcas.values_mut() {
        vca.member_track_keys.sort();
        if vca.member_track_keys.is_empty() {
            warnings.push(InstantiationWarning::UnusedVcaGroup {
                vca_key: vca.key.clone(),
                message: format!("VCA 编组 \"{}\" 未关联任何轨道", vca.name),
            });
        }
    }

    let mut markers = Vec::new();
    for marker_bp in &spec.markers {
        if !marker_bp
            .condition
            .evaluate(&resolved_variables, &marker_bp.name_template)?
        {
            continue;
        }
        let name =
            interpolate_macro_string(&marker_bp.name_template, &resolved_variables, "标记点名称")?;
        markers.push(MaterializedMarker {
            name,
            bar_number: marker_bp.bar_number,
            beat_offset_ticks: marker_bp.beat_offset_ticks,
        });
    }
    markers.sort_by_key(|m| (m.bar_number, m.beat_offset_ticks));

    let (routing_edges, mut routing_warnings) =
        build_and_validate_routing_edges(&tracks, &buses, policy)?;
    warnings.append(&mut routing_warnings);

    let (
        topological_order,
        cumulative_pdc_samples,
        max_routing_depth,
        total_project_latency_samples,
    ) = analyze_routing_dag(&tracks, &buses, &routing_edges)?;

    let mut incoming_bus_counts: BTreeMap<String, usize> = BTreeMap::new();
    for bus_key in buses.keys() {
        incoming_bus_counts.insert(bus_key.clone(), 0);
    }
    for edge in &routing_edges {
        if let Some(count) = incoming_bus_counts.get_mut(&edge.target_key) {
            *count += 1;
        }
    }
    for (bus_key, bus) in &buses {
        let incoming = match incoming_bus_counts.get(bus_key) {
            Some(v) => *v,
            None => 0,
        };
        if incoming == 0 && bus.role != TrackRole::MasterOut {
            warnings.push(InstantiationWarning::OrphanBus {
                bus_key: bus_key.clone(),
                message: format!("母线 \"{}\" 没有任何上游轨道或发送接入", bus.name),
            });
        }
    }

    let mut plan = InstantiationPlan {
        template_id: spec.template_id.clone(),
        template_version: spec.version.clone(),
        namespace_prefix: namespace_prefix.to_string(),
        sample_rate: spec.default_sample_rate,
        bpm_milli: spec.default_bpm_milli,
        time_signature: spec.default_time_signature,
        musical_key: spec.default_key,
        resolved_variables,
        tracks,
        buses,
        vcas,
        markers,
        routing_edges,
        topological_order,
        cumulative_pdc_samples,
        max_routing_depth,
        total_project_latency_samples,
        warnings,
        plan_checksum: 0,
    };
    plan.plan_checksum = compute_plan_checksum(&plan);
    Ok(plan)
}

fn materialize_inserts(
    node_key: &str,
    blueprints: &[InsertSlotBlueprint],
    vars: &BTreeMap<String, MacroValue>,
    policy: &InstantiationPolicy,
    preset_catalog: &BTreeMap<String, BTreeSet<String>>,
) -> Result<Vec<MaterializedInsert>, TemplateInstantiatorError> {
    let mut inserts = Vec::new();
    for bp in blueprints {
        if !bp.condition.evaluate(
            vars,
            &format!("节点 \"{node_key}\" 插入槽 #{}", bp.slot_index),
        )? {
            continue;
        }
        let preset_name = interpolate_macro_string(
            &bp.preset_template,
            vars,
            &format!("节点 \"{node_key}\" 插件预设"),
        )?;
        if policy.strict_preset_catalog {
            let exists = match preset_catalog.get(&bp.plugin_uid) {
                Some(set) => set.contains(&preset_name),
                None => false,
            };
            if !exists {
                return Err(TemplateInstantiatorError::PluginPresetMissing {
                    plugin_uid: bp.plugin_uid.clone(),
                    preset_name,
                });
            }
        }
        inserts.push(MaterializedInsert {
            slot_index: bp.slot_index,
            plugin_uid: bp.plugin_uid.clone(),
            preset_name,
            bypassed: bp.bypassed_by_default,
            estimated_latency_samples: bp.estimated_latency_samples,
        });
    }
    inserts.sort_by_key(|item| item.slot_index);
    if inserts.len() > policy.max_inserts_per_node {
        return Err(TemplateInstantiatorError::InsertQuotaExceeded {
            node_key: node_key.to_string(),
            actual: inserts.len(),
            limit: policy.max_inserts_per_node,
        });
    }
    Ok(inserts)
}

fn materialize_sends(
    node_key: &str,
    blueprints: &[SendBlueprint],
    vars: &BTreeMap<String, MacroValue>,
    namespace_prefix: &str,
    policy: &InstantiationPolicy,
) -> Result<Vec<MaterializedSend>, TemplateInstantiatorError> {
    let mut sends = Vec::new();
    for bp in blueprints {
        if !bp
            .condition
            .evaluate(vars, &format!("节点 \"{node_key}\" 发送"))?
        {
            continue;
        }
        validate_gain(bp.level_millidb, &format!("节点 \"{node_key}\" 发送电平"))?;
        let raw_target = interpolate_macro_string(
            &bp.target_bus_key_template,
            vars,
            &format!("节点 \"{node_key}\" 发送目标"),
        )?;
        let target_bus_key = apply_namespace(namespace_prefix, &raw_target);
        sends.push(MaterializedSend {
            target_bus_key,
            level_millidb: bp.level_millidb,
            tap_point: bp.tap_point,
            muted: bp.muted_by_default,
            is_sidechain: bp.is_sidechain,
        });
    }
    if sends.len() > policy.max_sends_per_node {
        return Err(TemplateInstantiatorError::SendQuotaExceeded {
            node_key: node_key.to_string(),
            actual: sends.len(),
            limit: policy.max_sends_per_node,
        });
    }
    Ok(sends)
}

fn compute_local_latency(inserts: &[MaterializedInsert]) -> u32 {
    let mut total: u32 = 0;
    for ins in inserts {
        if !ins.bypassed {
            total = total.saturating_add(ins.estimated_latency_samples);
        }
    }
    total
}

fn evaluate_channel_adaptation(
    source_key: &str,
    target_key: &str,
    source_layout: ChannelLayout,
    target_layout: ChannelLayout,
    policy: &InstantiationPolicy,
) -> Result<ChannelAdaptation, TemplateInstantiatorError> {
    if source_layout == target_layout {
        return Ok(ChannelAdaptation::ExactMatch);
    }
    let src_ch = source_layout.channel_count();
    let dst_ch = target_layout.channel_count();
    if src_ch < dst_ch && policy.allow_channel_upmix {
        return Ok(ChannelAdaptation::Upmix);
    }
    if src_ch > dst_ch && policy.allow_channel_downmix {
        return Ok(ChannelAdaptation::Downmix);
    }
    Err(TemplateInstantiatorError::ChannelWidthMismatch {
        source_key: source_key.to_string(),
        target_key: target_key.to_string(),
        source_layout,
        target_layout,
    })
}

fn build_and_validate_routing_edges(
    tracks: &BTreeMap<String, MaterializedTrack>,
    buses: &BTreeMap<String, MaterializedBus>,
    policy: &InstantiationPolicy,
) -> Result<(Vec<RoutingEdge>, Vec<InstantiationWarning>), TemplateInstantiatorError> {
    let mut edges = Vec::new();
    let mut warnings = Vec::new();

    for (track_key, track) in tracks {
        if track.output_bus_key == *track_key {
            return Err(TemplateInstantiatorError::SelfRoutingForbidden {
                node_key: track_key.clone(),
            });
        }
        let target_bus = buses.get(&track.output_bus_key).ok_or_else(|| {
            TemplateInstantiatorError::InvalidRoutingEndpoint {
                source_key: track_key.clone(),
                target_key: track.output_bus_key.clone(),
                relation: String::from("主输出"),
            }
        })?;
        let adaptation = evaluate_channel_adaptation(
            track_key,
            &target_bus.key,
            track.channel_layout,
            target_bus.channel_layout,
            policy,
        )?;
        if adaptation != ChannelAdaptation::ExactMatch {
            warnings.push(InstantiationWarning::ChannelAdaptationApplied {
                source_key: track_key.clone(),
                target_key: target_bus.key.clone(),
                adaptation,
                message: format!(
                    "轨道 \"{}\"（{}）接入母线 \"{}\"（{}）已应用声道适配",
                    track.name,
                    track.channel_layout.label_zh(),
                    target_bus.name,
                    target_bus.channel_layout.label_zh()
                ),
            });
        }
        edges.push(RoutingEdge {
            source_key: track_key.clone(),
            target_key: target_bus.key.clone(),
            kind: RoutingEdgeKind::MainOutput,
            source_layout: track.channel_layout,
            target_layout: target_bus.channel_layout,
            adaptation,
        });

        for send in &track.sends {
            if send.target_bus_key == *track_key {
                return Err(TemplateInstantiatorError::SelfRoutingForbidden {
                    node_key: track_key.clone(),
                });
            }
            let send_target = buses.get(&send.target_bus_key).ok_or_else(|| {
                TemplateInstantiatorError::InvalidRoutingEndpoint {
                    source_key: track_key.clone(),
                    target_key: send.target_bus_key.clone(),
                    relation: String::from("辅助发送"),
                }
            })?;
            let send_adapt = evaluate_channel_adaptation(
                track_key,
                &send_target.key,
                track.channel_layout,
                send_target.channel_layout,
                policy,
            )?;
            edges.push(RoutingEdge {
                source_key: track_key.clone(),
                target_key: send_target.key.clone(),
                kind: if send.is_sidechain {
                    RoutingEdgeKind::SidechainSend
                } else {
                    RoutingEdgeKind::AuxSend
                },
                source_layout: track.channel_layout,
                target_layout: send_target.channel_layout,
                adaptation: send_adapt,
            });
        }
    }

    for (bus_key, bus) in buses {
        if let Some(out_key) = &bus.output_bus_key {
            if out_key == bus_key {
                return Err(TemplateInstantiatorError::SelfRoutingForbidden {
                    node_key: bus_key.clone(),
                });
            }
            let target_bus = buses.get(out_key).ok_or_else(|| {
                TemplateInstantiatorError::InvalidRoutingEndpoint {
                    source_key: bus_key.clone(),
                    target_key: out_key.clone(),
                    relation: String::from("母线主输出"),
                }
            })?;
            let adaptation = evaluate_channel_adaptation(
                bus_key,
                &target_bus.key,
                bus.channel_layout,
                target_bus.channel_layout,
                policy,
            )?;
            edges.push(RoutingEdge {
                source_key: bus_key.clone(),
                target_key: target_bus.key.clone(),
                kind: RoutingEdgeKind::MainOutput,
                source_layout: bus.channel_layout,
                target_layout: target_bus.channel_layout,
                adaptation,
            });
        }

        for send in &bus.sends {
            if send.target_bus_key == *bus_key {
                return Err(TemplateInstantiatorError::SelfRoutingForbidden {
                    node_key: bus_key.clone(),
                });
            }
            let send_target = buses.get(&send.target_bus_key).ok_or_else(|| {
                TemplateInstantiatorError::InvalidRoutingEndpoint {
                    source_key: bus_key.clone(),
                    target_key: send.target_bus_key.clone(),
                    relation: String::from("母线辅助发送"),
                }
            })?;
            let send_adapt = evaluate_channel_adaptation(
                bus_key,
                &send_target.key,
                bus.channel_layout,
                send_target.channel_layout,
                policy,
            )?;
            edges.push(RoutingEdge {
                source_key: bus_key.clone(),
                target_key: send_target.key.clone(),
                kind: if send.is_sidechain {
                    RoutingEdgeKind::SidechainSend
                } else {
                    RoutingEdgeKind::AuxSend
                },
                source_layout: bus.channel_layout,
                target_layout: send_target.channel_layout,
                adaptation: send_adapt,
            });
        }
    }

    edges.sort();
    edges.dedup();
    Ok((edges, warnings))
}

fn analyze_routing_dag(
    tracks: &BTreeMap<String, MaterializedTrack>,
    buses: &BTreeMap<String, MaterializedBus>,
    edges: &[RoutingEdge],
) -> Result<(Vec<String>, BTreeMap<String, u32>, usize, u32), TemplateInstantiatorError> {
    let mut local_latency: BTreeMap<String, u32> = BTreeMap::new();
    let mut in_degree: BTreeMap<String, usize> = BTreeMap::new();
    let mut adjacency: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();

    for (key, track) in tracks {
        local_latency.insert(key.clone(), track.local_latency_samples);
        in_degree.insert(key.clone(), 0);
        adjacency.insert(key.clone(), BTreeSet::new());
    }
    for (key, bus) in buses {
        local_latency.insert(key.clone(), bus.local_latency_samples);
        in_degree.insert(key.clone(), 0);
        adjacency.insert(key.clone(), BTreeSet::new());
    }

    for edge in edges {
        let added = match adjacency.get_mut(&edge.source_key) {
            Some(targets) => targets.insert(edge.target_key.clone()),
            None => false,
        };
        if added && let Some(deg) = in_degree.get_mut(&edge.target_key) {
            *deg += 1;
        }
    }

    let mut queue = VecDeque::new();
    let mut depth_map: BTreeMap<String, usize> = BTreeMap::new();
    let mut cumulative_pdc: BTreeMap<String, u32> = BTreeMap::new();

    for (node, deg) in &in_degree {
        if *deg == 0 {
            queue.push_back(node.clone());
            depth_map.insert(node.clone(), 0);
            let own = match local_latency.get(node) {
                Some(v) => *v,
                None => 0,
            };
            cumulative_pdc.insert(node.clone(), own);
        }
    }

    let mut order = Vec::with_capacity(in_degree.len());
    let mut max_depth = 0usize;
    let mut max_latency = 0u32;

    while let Some(node) = queue.pop_front() {
        let cur_depth = match depth_map.get(&node) {
            Some(d) => *d,
            None => 0,
        };
        let cur_pdc = match cumulative_pdc.get(&node) {
            Some(l) => *l,
            None => 0,
        };
        if cur_depth > max_depth {
            max_depth = cur_depth;
        }
        if cur_pdc > max_latency {
            max_latency = cur_pdc;
        }
        order.push(node.clone());

        if let Some(neighbors) = adjacency.get(&node) {
            for next in neighbors {
                let next_own = match local_latency.get(next) {
                    Some(v) => *v,
                    None => 0,
                };
                let candidate_pdc = cur_pdc.saturating_add(next_own);
                let prev_pdc = match cumulative_pdc.get(next) {
                    Some(v) => *v,
                    None => 0,
                };
                if candidate_pdc > prev_pdc {
                    cumulative_pdc.insert(next.clone(), candidate_pdc);
                }

                let candidate_depth = cur_depth + 1;
                let prev_depth = match depth_map.get(next) {
                    Some(d) => *d,
                    None => 0,
                };
                if candidate_depth > prev_depth {
                    depth_map.insert(next.clone(), candidate_depth);
                }

                if let Some(deg) = in_degree.get_mut(next) {
                    *deg -= 1;
                    if *deg == 0 {
                        queue.push_back(next.clone());
                    }
                }
            }
        }
    }

    if order.len() != in_degree.len() {
        let mut cycle_nodes = Vec::new();
        for (node, deg) in &in_degree {
            if *deg > 0 {
                cycle_nodes.push(node.clone());
            }
        }
        return Err(TemplateInstantiatorError::RoutingCycleDetected { nodes: cycle_nodes });
    }

    Ok((order, cumulative_pdc, max_depth, max_latency))
}

pub fn diff_plans(before: &InstantiationPlan, after: &InstantiationPlan) -> PlanDiff {
    let mut added_tracks = Vec::new();
    let mut removed_tracks = Vec::new();
    let mut modified_tracks = Vec::new();

    for (key, after_track) in &after.tracks {
        match before.tracks.get(key) {
            None => added_tracks.push(key.clone()),
            Some(before_track) => {
                if before_track != after_track {
                    modified_tracks.push(key.clone());
                }
            }
        }
    }
    for key in before.tracks.keys() {
        if !after.tracks.contains_key(key) {
            removed_tracks.push(key.clone());
        }
    }

    let mut added_buses = Vec::new();
    let mut removed_buses = Vec::new();
    let mut modified_buses = Vec::new();

    for (key, after_bus) in &after.buses {
        match before.buses.get(key) {
            None => added_buses.push(key.clone()),
            Some(before_bus) => {
                if before_bus != after_bus {
                    modified_buses.push(key.clone());
                }
            }
        }
    }
    for key in before.buses.keys() {
        if !after.buses.contains_key(key) {
            removed_buses.push(key.clone());
        }
    }

    let before_edges: BTreeSet<RoutingEdge> = before.routing_edges.iter().cloned().collect();
    let after_edges: BTreeSet<RoutingEdge> = after.routing_edges.iter().cloned().collect();
    let added_edges = after_edges.difference(&before_edges).cloned().collect();
    let removed_edges = before_edges.difference(&after_edges).cloned().collect();

    let mut variable_changes = BTreeMap::new();
    let mut all_vars = BTreeSet::new();
    for k in before.resolved_variables.keys() {
        all_vars.insert(k.clone());
    }
    for k in after.resolved_variables.keys() {
        all_vars.insert(k.clone());
    }
    for key in all_vars {
        let old_v = before
            .resolved_variables
            .get(&key)
            .map(MacroValue::render_string);
        let new_v = after
            .resolved_variables
            .get(&key)
            .map(MacroValue::render_string);
        if old_v != new_v {
            variable_changes.insert(key, (old_v, new_v));
        }
    }

    PlanDiff {
        added_tracks,
        removed_tracks,
        modified_tracks,
        added_buses,
        removed_buses,
        modified_buses,
        added_edges,
        removed_edges,
        variable_changes,
    }
}

pub fn encode_plan_snapshot(plan: &InstantiationPlan) -> String {
    let mut lines = Vec::new();
    lines.push(String::from("FORMAT=UNBOUND_DAW_TEMPLATE_PLAN_V1"));
    lines.push(format!("TEMPLATE_ID={}", escape_field(&plan.template_id)));
    lines.push(format!(
        "TEMPLATE_VERSION={}",
        escape_field(&plan.template_version)
    ));
    lines.push(format!(
        "NAMESPACE={}",
        escape_field(&plan.namespace_prefix)
    ));
    lines.push(format!("SAMPLE_RATE={}", plan.sample_rate.as_u32()));
    lines.push(format!("BPM_MILLI={}", plan.bpm_milli));
    lines.push(format!("TIME_SIG={}", plan.time_signature.render()));
    lines.push(format!("MUSICAL_KEY={}", plan.musical_key.code()));
    lines.push(format!("MAX_ROUTING_DEPTH={}", plan.max_routing_depth));
    lines.push(format!(
        "TOTAL_LATENCY={}",
        plan.total_project_latency_samples
    ));

    for (k, v) in &plan.resolved_variables {
        lines.push(format!(
            "VAR|{}|{}",
            escape_field(k),
            escape_field(&v.render_string())
        ));
    }
    for bus in plan.buses.values() {
        let out = match &bus.output_bus_key {
            Some(v) => escape_field(v),
            None => String::from("-"),
        };
        lines.push(format!(
            "BUS|{}|{}|{}|{}|{}|{}|{}",
            escape_field(&bus.key),
            escape_field(&bus.name),
            bus.role.code(),
            bus.channel_layout.code(),
            out,
            bus.volume_millidb,
            bus.local_latency_samples
        ));
    }
    for track in plan.tracks.values() {
        let folder = match &track.parent_folder_key {
            Some(v) => escape_field(v),
            None => String::from("-"),
        };
        let vca = match &track.vca_group_key {
            Some(v) => escape_field(v),
            None => String::from("-"),
        };
        lines.push(format!(
            "TRACK|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}",
            escape_field(&track.key),
            escape_field(&track.name),
            track.role.code(),
            track.channel_layout.code(),
            folder,
            escape_field(&track.output_bus_key),
            vca,
            track.volume_millidb,
            track.pan_permille,
            track.local_latency_samples
        ));
    }
    for edge in &plan.routing_edges {
        lines.push(format!(
            "EDGE|{}|{}|{}|{}|{}|{}",
            escape_field(&edge.source_key),
            escape_field(&edge.target_key),
            edge.kind.code(),
            edge.source_layout.code(),
            edge.target_layout.code(),
            edge.adaptation.code()
        ));
    }

    let body = lines.join("\n");
    let checksum = fnv1a_bytes(body.as_bytes());
    format!("{body}\nCHECKSUM={checksum:016x}")
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodedPlanSnapshot {
    pub template_id: String,
    pub template_version: String,
    pub namespace_prefix: String,
    pub sample_rate: SampleRateHz,
    pub bpm_milli: u32,
    pub time_signature: TimeSignature,
    pub musical_key: MusicalKey,
    pub max_routing_depth: usize,
    pub total_project_latency_samples: u32,
    pub variables: BTreeMap<String, String>,
    pub bus_keys: Vec<String>,
    pub track_keys: Vec<String>,
    pub routing_edges: Vec<RoutingEdge>,
    pub checksum: u64,
}

pub fn decode_plan_snapshot(text: &str) -> Result<DecodedPlanSnapshot, TemplateInstantiatorError> {
    let all_lines: Vec<&str> = text.lines().collect();
    if all_lines.len() < 2 {
        return Err(TemplateInstantiatorError::SnapshotParseFailed {
            line_number: 1,
            reason: String::from("快照内容不完整，缺少头部或校验和尾行"),
        });
    }
    let last_line = all_lines[all_lines.len() - 1];
    let hex_str = last_line.strip_prefix("CHECKSUM=").ok_or_else(|| {
        TemplateInstantiatorError::SnapshotParseFailed {
            line_number: all_lines.len(),
            reason: String::from("尾行缺少 CHECKSUM= 校验字段"),
        }
    })?;
    let want_checksum = u64::from_str_radix(hex_str, 16).map_err(|_| {
        TemplateInstantiatorError::SnapshotParseFailed {
            line_number: all_lines.len(),
            reason: String::from("校验和不是合法的十六进制 64 位整数"),
        }
    })?;

    let body = all_lines[..all_lines.len() - 1].join("\n");
    let actual_checksum = fnv1a_bytes(body.as_bytes());
    if actual_checksum != want_checksum {
        return Err(TemplateInstantiatorError::SnapshotChecksumMismatch {
            want_checksum,
            actual_checksum,
        });
    }

    let mut template_id = String::new();
    let mut template_version = String::new();
    let mut namespace_prefix = String::new();
    let mut sample_rate = SampleRateHz::Hz48000;
    let mut bpm_milli = 120_000u32;
    let mut time_signature = TimeSignature {
        numerator: 4,
        denominator: 4,
    };
    let mut musical_key = MusicalKey::C;
    let mut max_routing_depth = 0usize;
    let mut total_project_latency_samples = 0u32;
    let mut variables = BTreeMap::new();
    let mut bus_keys = Vec::new();
    let mut track_keys = Vec::new();
    let mut routing_edges = Vec::new();

    for (idx, line) in all_lines[..all_lines.len() - 1].iter().enumerate() {
        let line_number = idx + 1;
        if idx == 0 {
            if *line != "FORMAT=UNBOUND_DAW_TEMPLATE_PLAN_V1" {
                return Err(TemplateInstantiatorError::SnapshotParseFailed {
                    line_number,
                    reason: String::from("快照格式版本标识不匹配"),
                });
            }
            continue;
        }
        if let Some(val) = line.strip_prefix("TEMPLATE_ID=") {
            template_id = unescape_field(val);
        } else if let Some(val) = line.strip_prefix("TEMPLATE_VERSION=") {
            template_version = unescape_field(val);
        } else if let Some(val) = line.strip_prefix("NAMESPACE=") {
            namespace_prefix = unescape_field(val);
        } else if let Some(val) = line.strip_prefix("SAMPLE_RATE=") {
            let hz =
                val.parse::<u32>()
                    .map_err(|_| TemplateInstantiatorError::SnapshotParseFailed {
                        line_number,
                        reason: String::from("采样率数值非法"),
                    })?;
            sample_rate = SampleRateHz::from_u32(hz).ok_or_else(|| {
                TemplateInstantiatorError::SnapshotParseFailed {
                    line_number,
                    reason: format!("不支持的采样率：{hz}"),
                }
            })?;
        } else if let Some(val) = line.strip_prefix("BPM_MILLI=") {
            bpm_milli =
                val.parse::<u32>()
                    .map_err(|_| TemplateInstantiatorError::SnapshotParseFailed {
                        line_number,
                        reason: String::from("速度毫拍数值非法"),
                    })?;
        } else if let Some(val) = line.strip_prefix("TIME_SIG=") {
            time_signature = TimeSignature::parse(val).ok_or_else(|| {
                TemplateInstantiatorError::SnapshotParseFailed {
                    line_number,
                    reason: format!("拍号格式非法：{val}"),
                }
            })?;
        } else if let Some(val) = line.strip_prefix("MUSICAL_KEY=") {
            musical_key = MusicalKey::from_code(val).ok_or_else(|| {
                TemplateInstantiatorError::SnapshotParseFailed {
                    line_number,
                    reason: format!("调性代码非法：{val}"),
                }
            })?;
        } else if let Some(val) = line.strip_prefix("MAX_ROUTING_DEPTH=") {
            max_routing_depth = val.parse::<usize>().map_err(|_| {
                TemplateInstantiatorError::SnapshotParseFailed {
                    line_number,
                    reason: String::from("最大路由深度数值非法"),
                }
            })?;
        } else if let Some(val) = line.strip_prefix("TOTAL_LATENCY=") {
            total_project_latency_samples =
                val.parse::<u32>()
                    .map_err(|_| TemplateInstantiatorError::SnapshotParseFailed {
                        line_number,
                        reason: String::from("总延迟采样数非法"),
                    })?;
        } else if let Some(rest) = line.strip_prefix("VAR|") {
            let parts: Vec<&str> = rest.split('|').collect();
            if parts.len() != 2 {
                return Err(TemplateInstantiatorError::SnapshotParseFailed {
                    line_number,
                    reason: String::from("VAR 记录字段数不正确"),
                });
            }
            variables.insert(unescape_field(parts[0]), unescape_field(parts[1]));
        } else if let Some(rest) = line.strip_prefix("BUS|") {
            let parts: Vec<&str> = rest.split('|').collect();
            if parts.len() != 7 {
                return Err(TemplateInstantiatorError::SnapshotParseFailed {
                    line_number,
                    reason: String::from("BUS 记录字段数不正确"),
                });
            }
            bus_keys.push(unescape_field(parts[0]));
        } else if let Some(rest) = line.strip_prefix("TRACK|") {
            let parts: Vec<&str> = rest.split('|').collect();
            if parts.len() != 10 {
                return Err(TemplateInstantiatorError::SnapshotParseFailed {
                    line_number,
                    reason: String::from("TRACK 记录字段数不正确"),
                });
            }
            track_keys.push(unescape_field(parts[0]));
        } else if let Some(rest) = line.strip_prefix("EDGE|") {
            let parts: Vec<&str> = rest.split('|').collect();
            if parts.len() != 6 {
                return Err(TemplateInstantiatorError::SnapshotParseFailed {
                    line_number,
                    reason: String::from("EDGE 记录字段数不正确"),
                });
            }
            let kind = RoutingEdgeKind::from_code(parts[2]).ok_or_else(|| {
                TemplateInstantiatorError::SnapshotParseFailed {
                    line_number,
                    reason: format!("未知路由边类型：{}", parts[2]),
                }
            })?;
            let source_layout = ChannelLayout::from_code(parts[3]).ok_or_else(|| {
                TemplateInstantiatorError::SnapshotParseFailed {
                    line_number,
                    reason: format!("未知源声道布局：{}", parts[3]),
                }
            })?;
            let target_layout = ChannelLayout::from_code(parts[4]).ok_or_else(|| {
                TemplateInstantiatorError::SnapshotParseFailed {
                    line_number,
                    reason: format!("未知目标声道布局：{}", parts[4]),
                }
            })?;
            let adaptation = ChannelAdaptation::from_code(parts[5]).ok_or_else(|| {
                TemplateInstantiatorError::SnapshotParseFailed {
                    line_number,
                    reason: format!("未知声道适配模式：{}", parts[5]),
                }
            })?;
            routing_edges.push(RoutingEdge {
                source_key: unescape_field(parts[0]),
                target_key: unescape_field(parts[1]),
                kind,
                source_layout,
                target_layout,
                adaptation,
            });
        } else {
            return Err(TemplateInstantiatorError::SnapshotParseFailed {
                line_number,
                reason: format!("无法识别的快照记录行：{line}"),
            });
        }
    }

    Ok(DecodedPlanSnapshot {
        template_id,
        template_version,
        namespace_prefix,
        sample_rate,
        bpm_milli,
        time_signature,
        musical_key,
        max_routing_depth,
        total_project_latency_samples,
        variables,
        bus_keys,
        track_keys,
        routing_edges,
        checksum: actual_checksum,
    })
}

pub fn render_plan_summary_zh(plan: &InstantiationPlan) -> String {
    format!(
        "工程模板 \"{}\" (v{})：{} 条轨道、{} 条母线、{} 个 VCA、{} 条路由边，最大路由深度 {}，总延迟补偿 {} 采样点，校验和 {:016x}",
        plan.template_id,
        plan.template_version,
        plan.tracks.len(),
        plan.buses.len(),
        plan.vcas.len(),
        plan.routing_edges.len(),
        plan.max_routing_depth,
        plan.total_project_latency_samples,
        plan.plan_checksum
    )
}

fn compute_plan_checksum(plan: &InstantiationPlan) -> u64 {
    let mut hasher = Fnv1aHasher::new();
    hasher.write_str(&plan.template_id);
    hasher.write_str(&plan.template_version);
    hasher.write_str(&plan.namespace_prefix);
    hasher.write_u32(plan.sample_rate.as_u32());
    hasher.write_u32(plan.bpm_milli);
    hasher.write_str(&plan.time_signature.render());
    hasher.write_str(plan.musical_key.code());
    for (k, v) in &plan.resolved_variables {
        hasher.write_str(k);
        hasher.write_str(&v.render_string());
    }
    for (k, t) in &plan.tracks {
        hasher.write_str(k);
        hasher.write_str(&t.name);
        hasher.write_str(t.role.code());
        hasher.write_str(t.channel_layout.code());
        hasher.write_str(&t.output_bus_key);
        hasher.write_i32(t.volume_millidb);
        hasher.write_i16(t.pan_permille);
        hasher.write_u32(t.local_latency_samples);
    }
    for (k, b) in &plan.buses {
        hasher.write_str(k);
        hasher.write_str(&b.name);
        hasher.write_str(b.role.code());
        hasher.write_str(b.channel_layout.code());
        if let Some(out) = &b.output_bus_key {
            hasher.write_str(out);
        }
        hasher.write_i32(b.volume_millidb);
        hasher.write_u32(b.local_latency_samples);
    }
    for edge in &plan.routing_edges {
        hasher.write_str(&edge.source_key);
        hasher.write_str(&edge.target_key);
        hasher.write_str(edge.kind.code());
        hasher.write_str(edge.adaptation.code());
    }
    hasher.finish()
}

fn apply_namespace(prefix: &str, key: &str) -> String {
    if prefix.is_empty() {
        key.to_string()
    } else {
        format!("{prefix}::{key}")
    }
}

fn is_valid_template_id(id: &str) -> bool {
    !id.is_empty()
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

fn is_valid_var_name(name: &str) -> bool {
    let mut chars = name.chars();
    let first_ok = match chars.next() {
        Some(c) => c.is_ascii_lowercase(),
        None => false,
    };
    first_ok && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

fn validate_gain(value: i32, context: &str) -> Result<(), TemplateInstantiatorError> {
    if !(MIN_GAIN_MILLIDB..=MAX_GAIN_MILLIDB).contains(&value) {
        return Err(TemplateInstantiatorError::InvalidGainMillidb {
            context: context.to_string(),
            value,
        });
    }
    Ok(())
}

fn validate_pan(value: i16, context: &str) -> Result<(), TemplateInstantiatorError> {
    if !(MIN_PAN_PERMILLE..=MAX_PAN_PERMILLE).contains(&value) {
        return Err(TemplateInstantiatorError::InvalidPanPermille {
            context: context.to_string(),
            value,
        });
    }
    Ok(())
}

fn to_ascii_slug(input: &str) -> String {
    let mut out = String::new();
    let mut prev_sep = false;
    for ch in input.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            prev_sep = false;
        } else if !prev_sep && !out.is_empty() {
            out.push('_');
            prev_sep = true;
        }
    }
    while out.ends_with('_') {
        out.pop();
    }
    out
}

fn escape_field(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '%' => out.push_str("%25"),
            '|' => out.push_str("%7C"),
            '\n' => out.push_str("%0A"),
            '\r' => out.push_str("%0D"),
            _ => out.push(ch),
        }
    }
    out
}

fn unescape_field(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let bytes = input.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let code = &input[i..i + 3];
            match code {
                "%25" => {
                    out.push('%');
                    i += 3;
                    continue;
                }
                "%7C" => {
                    out.push('|');
                    i += 3;
                    continue;
                }
                "%0A" => {
                    out.push('\n');
                    i += 3;
                    continue;
                }
                "%0D" => {
                    out.push('\r');
                    i += 3;
                    continue;
                }
                _ => {}
            }
        }
        let ch = match input[i..].chars().next() {
            Some(c) => c,
            None => break,
        };
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

fn fnv1a_bytes(bytes: &[u8]) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    for byte in bytes {
        hash ^= *byte as u64;
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

struct Fnv1aHasher {
    state: u64,
}

impl Fnv1aHasher {
    fn new() -> Self {
        Self {
            state: FNV_OFFSET_BASIS,
        }
    }

    fn write_bytes(&mut self, bytes: &[u8]) {
        for byte in bytes {
            self.state ^= *byte as u64;
            self.state = self.state.wrapping_mul(FNV_PRIME);
        }
    }

    fn write_str(&mut self, text: &str) {
        self.write_usize(text.len());
        self.write_bytes(text.as_bytes());
    }

    fn write_usize(&mut self, val: usize) {
        self.write_bytes(&(val as u64).to_le_bytes());
    }

    fn write_u32(&mut self, val: u32) {
        self.write_bytes(&val.to_le_bytes());
    }

    fn write_i32(&mut self, val: i32) {
        self.write_bytes(&val.to_le_bytes());
    }

    fn write_i16(&mut self, val: i16) {
        self.write_bytes(&val.to_le_bytes());
    }

    fn finish(self) -> u64 {
        self.state
    }
}

#[cfg(test)]
mod tests;
