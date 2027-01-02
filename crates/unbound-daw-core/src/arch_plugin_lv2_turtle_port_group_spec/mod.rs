use std::collections::{BTreeMap, BTreeSet};
use std::fmt::{self, Display, Formatter, Write};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Lv2PortDirection {
    Input,
    Output,
}

impl Lv2PortDirection {
    fn turtle_class(self) -> &'static str {
        match self {
            Self::Input => "lv2:InputPort",
            Self::Output => "lv2:OutputPort",
        }
    }

    fn label_zh(self) -> &'static str {
        match self {
            Self::Input => "输入",
            Self::Output => "输出",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Lv2PortKind {
    Audio,
    Control,
    Cv,
    Atom,
}

impl Lv2PortKind {
    fn turtle_class(self) -> &'static str {
        match self {
            Self::Audio => "lv2:AudioPort",
            Self::Control => "lv2:ControlPort",
            Self::Cv => "lv2:CVPort",
            Self::Atom => "atom:AtomPort",
        }
    }

    fn label_zh(self) -> &'static str {
        match self {
            Self::Audio => "音频",
            Self::Control => "控制",
            Self::Cv => "CV",
            Self::Atom => "Atom",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Lv2PortGroupRole {
    InputGroup,
    OutputGroup,
    ControlGroup,
}

impl Lv2PortGroupRole {
    fn turtle_class(self) -> &'static str {
        match self {
            Self::InputGroup => "pg:InputGroup",
            Self::OutputGroup => "pg:OutputGroup",
            Self::ControlGroup => "pg:Group",
        }
    }

    fn label_zh(self) -> &'static str {
        match self {
            Self::InputGroup => "输入端口组",
            Self::OutputGroup => "输出端口组",
            Self::ControlGroup => "控制端口组",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Lv2PortGroupLayout {
    Mono,
    Stereo,
    MidSide,
    Surround51,
    Surround71,
    Custom,
}

impl Lv2PortGroupLayout {
    fn turtle_class(self) -> Option<&'static str> {
        match self {
            Self::Mono => Some("pg:MonoGroup"),
            Self::Stereo => Some("pg:StereoGroup"),
            Self::MidSide => Some("pg:MidSideGroup"),
            Self::Surround51 => Some("pg:FivePointOneGroup"),
            Self::Surround71 => Some("pg:SevenPointOneGroup"),
            Self::Custom => None,
        }
    }

    fn expected_channels(self) -> Option<usize> {
        match self {
            Self::Mono => Some(1),
            Self::Stereo => Some(2),
            Self::MidSide => Some(2),
            Self::Surround51 => Some(6),
            Self::Surround71 => Some(8),
            Self::Custom => None,
        }
    }

    fn required_designations(self) -> &'static [Lv2PortDesignation] {
        match self {
            Self::Mono => &[Lv2PortDesignation::Center],
            Self::Stereo => &[Lv2PortDesignation::Left, Lv2PortDesignation::Right],
            Self::MidSide => &[Lv2PortDesignation::Mid, Lv2PortDesignation::Side],
            Self::Surround51 => &[
                Lv2PortDesignation::Left,
                Lv2PortDesignation::Right,
                Lv2PortDesignation::Center,
                Lv2PortDesignation::LowFrequencyEffects,
                Lv2PortDesignation::RearLeft,
                Lv2PortDesignation::RearRight,
            ],
            Self::Surround71 => &[
                Lv2PortDesignation::Left,
                Lv2PortDesignation::Right,
                Lv2PortDesignation::Center,
                Lv2PortDesignation::LowFrequencyEffects,
                Lv2PortDesignation::RearLeft,
                Lv2PortDesignation::RearRight,
                Lv2PortDesignation::SideLeft,
                Lv2PortDesignation::SideRight,
            ],
            Self::Custom => &[],
        }
    }

    fn label_zh(self) -> &'static str {
        match self {
            Self::Mono => "单声道",
            Self::Stereo => "立体声",
            Self::MidSide => "中侧声道",
            Self::Surround51 => "5.1 环绕声",
            Self::Surround71 => "7.1 环绕声",
            Self::Custom => "自定义",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Lv2PortDesignation {
    Center,
    Left,
    Right,
    RearLeft,
    RearRight,
    SideLeft,
    SideRight,
    CenterLeft,
    CenterRight,
    LowFrequencyEffects,
    Mid,
    Side,
    ControlValue,
}

impl Lv2PortDesignation {
    fn turtle_term(self) -> &'static str {
        match self {
            Self::Center => "pg:center",
            Self::Left => "pg:left",
            Self::Right => "pg:right",
            Self::RearLeft => "pg:rearLeft",
            Self::RearRight => "pg:rearRight",
            Self::SideLeft => "pg:sideLeft",
            Self::SideRight => "pg:sideRight",
            Self::CenterLeft => "pg:centerLeft",
            Self::CenterRight => "pg:centerRight",
            Self::LowFrequencyEffects => "pg:lowFrequencyEffects",
            Self::Mid => "pg:mid",
            Self::Side => "pg:side",
            Self::ControlValue => "lv2:enabled",
        }
    }

    fn label_zh(self) -> &'static str {
        match self {
            Self::Center => "中置",
            Self::Left => "左声道",
            Self::Right => "右声道",
            Self::RearLeft => "后左",
            Self::RearRight => "后右",
            Self::SideLeft => "侧左",
            Self::SideRight => "侧右",
            Self::CenterLeft => "中左",
            Self::CenterRight => "中右",
            Self::LowFrequencyEffects => "低频效果",
            Self::Mid => "中声道",
            Self::Side => "侧声道",
            Self::ControlValue => "控制值",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Lv2PortGroupSpec {
    pub uri: String,
    pub symbol: String,
    pub name: String,
    pub role: Lv2PortGroupRole,
    pub layout: Lv2PortGroupLayout,
    pub sub_group_of: Option<String>,
    pub main_group: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Lv2PortSpec {
    pub index: usize,
    pub symbol: String,
    pub name: String,
    pub direction: Lv2PortDirection,
    pub kind: Lv2PortKind,
    pub group_uri: Option<String>,
    pub designation: Option<Lv2PortDesignation>,
    pub is_optional: bool,
    pub default_value: Option<f64>,
    pub min_value: Option<f64>,
    pub max_value: Option<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Lv2PluginPortManifest {
    pub plugin_uri: String,
    pub groups: Vec<Lv2PortGroupSpec>,
    pub ports: Vec<Lv2PortSpec>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Lv2PortGroupAuditReport {
    pub plugin_uri: String,
    pub port_count: usize,
    pub group_count: usize,
    pub input_audio_count: usize,
    pub output_audio_count: usize,
    pub input_control_count: usize,
    pub output_control_count: usize,
    pub input_cv_count: usize,
    pub output_cv_count: usize,
    pub input_atom_count: usize,
    pub output_atom_count: usize,
    pub group_members: BTreeMap<String, Vec<String>>,
    pub port_index_by_symbol: BTreeMap<String, usize>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Lv2PortGroupSpecError {
    EmptyPluginUri,
    InvalidPluginUri {
        uri: String,
    },
    EmptyGroupUri {
        symbol: String,
    },
    DuplicateGroupUri {
        uri: String,
    },
    InvalidGroupSymbol {
        uri: String,
        symbol: String,
    },
    DuplicateGroupSymbol {
        symbol: String,
    },
    EmptyGroupName {
        uri: String,
    },
    UnknownParentGroup {
        group_uri: String,
        parent_uri: String,
    },
    GroupHierarchyCycle {
        group_uri: String,
    },
    MultipleMainGroups {
        role: Lv2PortGroupRole,
        count: usize,
    },
    EmptyPortSymbol {
        index: usize,
    },
    InvalidPortSymbol {
        index: usize,
        symbol: String,
    },
    DuplicatePortSymbol {
        symbol: String,
        first_index: usize,
        second_index: usize,
    },
    DuplicatePortIndex {
        index: usize,
    },
    NonContiguousPortIndex {
        expected: usize,
        actual: usize,
    },
    EmptyPortName {
        symbol: String,
    },
    UnknownPortGroup {
        port_symbol: String,
        group_uri: String,
    },
    PortDirectionMismatchGroupRole {
        port_symbol: String,
        direction: Lv2PortDirection,
        group_uri: String,
        role: Lv2PortGroupRole,
    },
    ControlRangeOnNonControlPort {
        port_symbol: String,
        kind: Lv2PortKind,
    },
    InvalidControlRange {
        port_symbol: String,
        min: f64,
        max: f64,
    },
    NonFiniteControlValue {
        port_symbol: String,
        field: String,
    },
    ControlDefaultOutOfRange {
        port_symbol: String,
        default: f64,
        min: f64,
        max: f64,
    },
    CvPortInMainAudioGroup {
        port_symbol: String,
        group_uri: String,
    },
    DuplicateGroupDesignation {
        group_uri: String,
        designation: Lv2PortDesignation,
    },
    GroupLayoutChannelCountMismatch {
        group_uri: String,
        layout: Lv2PortGroupLayout,
        expected: usize,
        actual: usize,
    },
    GroupLayoutInvalidPortKind {
        group_uri: String,
        port_symbol: String,
        kind: Lv2PortKind,
    },
    MixedPortDirectionsInGroup {
        group_uri: String,
    },
    MissingRequiredDesignation {
        group_uri: String,
        designation: Lv2PortDesignation,
    },
}

impl Display for Lv2PortGroupSpecError {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyPluginUri => write!(f, "插件标识地址不能为空"),
            Self::InvalidPluginUri { uri } => write!(f, "插件标识地址格式无效：{uri}"),
            Self::EmptyGroupUri { symbol } => write!(f, "端口组标识地址不能为空，符号：{symbol}"),
            Self::DuplicateGroupUri { uri } => write!(f, "端口组标识地址重复：{uri}"),
            Self::InvalidGroupSymbol { uri, symbol } => write!(
                f,
                "端口组符号无效（仅允许字母、数字与下划线且不能以数字开头）：{uri} -> {symbol}"
            ),
            Self::DuplicateGroupSymbol { symbol } => write!(f, "端口组符号重复：{symbol}"),
            Self::EmptyGroupName { uri } => write!(f, "端口组显示名称不能为空：{uri}"),
            Self::UnknownParentGroup {
                group_uri,
                parent_uri,
            } => write!(
                f,
                "端口组 {group_uri} 引用了不存在的父级端口组：{parent_uri}"
            ),
            Self::GroupHierarchyCycle { group_uri } => {
                write!(f, "端口组层级存在循环引用：{group_uri}")
            }
            Self::MultipleMainGroups { role, count } => write!(
                f,
                "{}只允许声明一个主端口组，当前数量：{count}",
                role.label_zh()
            ),
            Self::EmptyPortSymbol { index } => write!(f, "索引为 {index} 的端口符号不能为空"),
            Self::InvalidPortSymbol { index, symbol } => write!(
                f,
                "索引为 {index} 的端口符号无效（仅允许字母、数字与下划线且不能以数字开头）：{symbol}"
            ),
            Self::DuplicatePortSymbol {
                symbol,
                first_index,
                second_index,
            } => write!(
                f,
                "端口符号重复：{symbol}（同时出现在索引 {first_index} 与 {second_index}）"
            ),
            Self::DuplicatePortIndex { index } => write!(f, "端口索引重复：{index}"),
            Self::NonContiguousPortIndex { expected, actual } => {
                write!(f, "端口索引不连续，期望 {expected}，实际为 {actual}")
            }
            Self::EmptyPortName { symbol } => write!(f, "端口显示名称不能为空：{symbol}"),
            Self::UnknownPortGroup {
                port_symbol,
                group_uri,
            } => write!(f, "端口 {port_symbol} 引用了未声明的端口组：{group_uri}"),
            Self::PortDirectionMismatchGroupRole {
                port_symbol,
                direction,
                group_uri,
                role,
            } => write!(
                f,
                "端口 {port_symbol} 方向（{}）与所属{}（{group_uri}）不匹配",
                direction.label_zh(),
                role.label_zh()
            ),
            Self::ControlRangeOnNonControlPort { port_symbol, kind } => write!(
                f,
                "端口 {port_symbol} 类型为{}，不允许设置控制值范围属性",
                kind.label_zh()
            ),
            Self::InvalidControlRange {
                port_symbol,
                min,
                max,
            } => write!(
                f,
                "端口 {port_symbol} 控制值范围无效：最小值 {min} 大于最大值 {max}"
            ),
            Self::NonFiniteControlValue { port_symbol, field } => {
                write!(f, "端口 {port_symbol} 的{field}不是有限数值")
            }
            Self::ControlDefaultOutOfRange {
                port_symbol,
                default,
                min,
                max,
            } => write!(
                f,
                "端口 {port_symbol} 默认值 {default} 超出允许范围 [{min}, {max}]"
            ),
            Self::CvPortInMainAudioGroup {
                port_symbol,
                group_uri,
            } => write!(
                f,
                "CV 端口 {port_symbol} 不能放入主音频声道布局端口组：{group_uri}"
            ),
            Self::DuplicateGroupDesignation {
                group_uri,
                designation,
            } => write!(
                f,
                "端口组 {group_uri} 内声道角色重复：{}",
                designation.label_zh()
            ),
            Self::GroupLayoutChannelCountMismatch {
                group_uri,
                layout,
                expected,
                actual,
            } => write!(
                f,
                "端口组 {group_uri} 声明为{}布局，期望 {expected} 个通道，实际为 {actual} 个",
                layout.label_zh()
            ),
            Self::GroupLayoutInvalidPortKind {
                group_uri,
                port_symbol,
                kind,
            } => write!(
                f,
                "端口组 {group_uri} 的标准音频布局不接受{}端口：{port_symbol}",
                kind.label_zh()
            ),
            Self::MixedPortDirectionsInGroup { group_uri } => {
                write!(f, "端口组 {group_uri} 内混用了输入与输出方向的端口")
            }
            Self::MissingRequiredDesignation {
                group_uri,
                designation,
            } => write!(
                f,
                "端口组 {group_uri} 缺少标准布局必需的声道角色：{}",
                designation.label_zh()
            ),
        }
    }
}

impl std::error::Error for Lv2PortGroupSpecError {}

pub fn is_valid_lv2_symbol(symbol: &str) -> bool {
    let mut chars = symbol.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if !(first.is_ascii_alphabetic() || first == '_') {
        return false;
    }
    chars.all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
}

fn is_valid_uri(uri: &str) -> bool {
    if uri.is_empty() || uri.chars().any(char::is_whitespace) {
        return false;
    }
    uri.contains(':')
}

fn check_group_cycle(start_uri: &str, parent_map: &BTreeMap<&str, &str>) -> bool {
    let mut visited = BTreeSet::new();
    let mut cursor = start_uri;
    while let Some(&parent) = parent_map.get(cursor) {
        if !visited.insert(cursor) {
            return true;
        }
        if parent == start_uri {
            return true;
        }
        cursor = parent;
    }
    false
}

fn validate_numeric_fields(port: &Lv2PortSpec, errors: &mut Vec<Lv2PortGroupSpecError>) {
    let has_numeric =
        port.default_value.is_some() || port.min_value.is_some() || port.max_value.is_some();
    if has_numeric && !matches!(port.kind, Lv2PortKind::Control | Lv2PortKind::Cv) {
        errors.push(Lv2PortGroupSpecError::ControlRangeOnNonControlPort {
            port_symbol: port.symbol.clone(),
            kind: port.kind,
        });
        return;
    }

    if let Some(default) = port.default_value
        && !default.is_finite()
    {
        errors.push(Lv2PortGroupSpecError::NonFiniteControlValue {
            port_symbol: port.symbol.clone(),
            field: "默认值".to_string(),
        });
    }
    if let Some(min) = port.min_value
        && !min.is_finite()
    {
        errors.push(Lv2PortGroupSpecError::NonFiniteControlValue {
            port_symbol: port.symbol.clone(),
            field: "最小值".to_string(),
        });
    }
    if let Some(max) = port.max_value
        && !max.is_finite()
    {
        errors.push(Lv2PortGroupSpecError::NonFiniteControlValue {
            port_symbol: port.symbol.clone(),
            field: "最大值".to_string(),
        });
    }

    if let (Some(min), Some(max)) = (port.min_value, port.max_value)
        && min.is_finite()
        && max.is_finite()
    {
        if min > max {
            errors.push(Lv2PortGroupSpecError::InvalidControlRange {
                port_symbol: port.symbol.clone(),
                min,
                max,
            });
        } else if let Some(default) = port.default_value
            && default.is_finite()
            && (default < min || default > max)
        {
            errors.push(Lv2PortGroupSpecError::ControlDefaultOutOfRange {
                port_symbol: port.symbol.clone(),
                default,
                min,
                max,
            });
        }
    }
}

pub fn validate_lv2_port_manifest(
    manifest: &Lv2PluginPortManifest,
) -> Result<Lv2PortGroupAuditReport, Vec<Lv2PortGroupSpecError>> {
    let mut errors = Vec::new();

    if manifest.plugin_uri.trim().is_empty() {
        errors.push(Lv2PortGroupSpecError::EmptyPluginUri);
    } else if !is_valid_uri(&manifest.plugin_uri) {
        errors.push(Lv2PortGroupSpecError::InvalidPluginUri {
            uri: manifest.plugin_uri.clone(),
        });
    }

    let mut group_by_uri: BTreeMap<&str, &Lv2PortGroupSpec> = BTreeMap::new();
    let mut group_symbols: BTreeSet<&str> = BTreeSet::new();
    let mut parent_map: BTreeMap<&str, &str> = BTreeMap::new();
    let mut main_group_counts: BTreeMap<Lv2PortGroupRole, usize> = BTreeMap::new();

    for group in &manifest.groups {
        if group.uri.trim().is_empty() {
            errors.push(Lv2PortGroupSpecError::EmptyGroupUri {
                symbol: group.symbol.clone(),
            });
            continue;
        }
        if !is_valid_lv2_symbol(&group.symbol) {
            errors.push(Lv2PortGroupSpecError::InvalidGroupSymbol {
                uri: group.uri.clone(),
                symbol: group.symbol.clone(),
            });
        } else if !group_symbols.insert(group.symbol.as_str()) {
            errors.push(Lv2PortGroupSpecError::DuplicateGroupSymbol {
                symbol: group.symbol.clone(),
            });
        }
        if group.name.trim().is_empty() {
            errors.push(Lv2PortGroupSpecError::EmptyGroupName {
                uri: group.uri.clone(),
            });
        }
        if group_by_uri.insert(group.uri.as_str(), group).is_some() {
            errors.push(Lv2PortGroupSpecError::DuplicateGroupUri {
                uri: group.uri.clone(),
            });
        }
        if let Some(parent) = &group.sub_group_of {
            parent_map.insert(group.uri.as_str(), parent.as_str());
        }
        if group.main_group {
            *main_group_counts.entry(group.role).or_insert(0) += 1;
        }
    }

    for (role, count) in main_group_counts {
        if count > 1 {
            errors.push(Lv2PortGroupSpecError::MultipleMainGroups { role, count });
        }
    }

    for (&uri, &parent_uri) in &parent_map {
        if !group_by_uri.contains_key(parent_uri) {
            errors.push(Lv2PortGroupSpecError::UnknownParentGroup {
                group_uri: uri.to_string(),
                parent_uri: parent_uri.to_string(),
            });
        }
    }

    for &uri in group_by_uri.keys() {
        if check_group_cycle(uri, &parent_map) {
            errors.push(Lv2PortGroupSpecError::GroupHierarchyCycle {
                group_uri: uri.to_string(),
            });
        }
    }

    let mut seen_indices: BTreeSet<usize> = BTreeSet::new();
    let mut port_index_by_symbol: BTreeMap<String, usize> = BTreeMap::new();
    let mut group_members: BTreeMap<String, Vec<&Lv2PortSpec>> = BTreeMap::new();
    let mut sorted_indices: Vec<usize> = Vec::with_capacity(manifest.ports.len());

    let mut input_audio_count = 0usize;
    let mut output_audio_count = 0usize;
    let mut input_control_count = 0usize;
    let mut output_control_count = 0usize;
    let mut input_cv_count = 0usize;
    let mut output_cv_count = 0usize;
    let mut input_atom_count = 0usize;
    let mut output_atom_count = 0usize;

    for port in &manifest.ports {
        sorted_indices.push(port.index);
        if !seen_indices.insert(port.index) {
            errors.push(Lv2PortGroupSpecError::DuplicatePortIndex { index: port.index });
        }

        if port.symbol.trim().is_empty() {
            errors.push(Lv2PortGroupSpecError::EmptyPortSymbol { index: port.index });
        } else if !is_valid_lv2_symbol(&port.symbol) {
            errors.push(Lv2PortGroupSpecError::InvalidPortSymbol {
                index: port.index,
                symbol: port.symbol.clone(),
            });
        } else if let Some(&first_index) = port_index_by_symbol.get(&port.symbol) {
            errors.push(Lv2PortGroupSpecError::DuplicatePortSymbol {
                symbol: port.symbol.clone(),
                first_index,
                second_index: port.index,
            });
        } else {
            port_index_by_symbol.insert(port.symbol.clone(), port.index);
        }

        if port.name.trim().is_empty() {
            errors.push(Lv2PortGroupSpecError::EmptyPortName {
                symbol: port.symbol.clone(),
            });
        }

        validate_numeric_fields(port, &mut errors);

        match (port.direction, port.kind) {
            (Lv2PortDirection::Input, Lv2PortKind::Audio) => input_audio_count += 1,
            (Lv2PortDirection::Output, Lv2PortKind::Audio) => output_audio_count += 1,
            (Lv2PortDirection::Input, Lv2PortKind::Control) => input_control_count += 1,
            (Lv2PortDirection::Output, Lv2PortKind::Control) => output_control_count += 1,
            (Lv2PortDirection::Input, Lv2PortKind::Cv) => input_cv_count += 1,
            (Lv2PortDirection::Output, Lv2PortKind::Cv) => output_cv_count += 1,
            (Lv2PortDirection::Input, Lv2PortKind::Atom) => input_atom_count += 1,
            (Lv2PortDirection::Output, Lv2PortKind::Atom) => output_atom_count += 1,
        }

        if let Some(group_uri) = &port.group_uri {
            if let Some(group) = group_by_uri.get(group_uri.as_str()) {
                match (group.role, port.direction) {
                    (Lv2PortGroupRole::InputGroup, Lv2PortDirection::Output)
                    | (Lv2PortGroupRole::OutputGroup, Lv2PortDirection::Input) => {
                        errors.push(Lv2PortGroupSpecError::PortDirectionMismatchGroupRole {
                            port_symbol: port.symbol.clone(),
                            direction: port.direction,
                            group_uri: group_uri.clone(),
                            role: group.role,
                        });
                    }
                    _ => {}
                }
                if port.kind == Lv2PortKind::Cv
                    && group.main_group
                    && group.layout != Lv2PortGroupLayout::Custom
                {
                    errors.push(Lv2PortGroupSpecError::CvPortInMainAudioGroup {
                        port_symbol: port.symbol.clone(),
                        group_uri: group_uri.clone(),
                    });
                }
                group_members
                    .entry(group_uri.clone())
                    .or_default()
                    .push(port);
            } else {
                errors.push(Lv2PortGroupSpecError::UnknownPortGroup {
                    port_symbol: port.symbol.clone(),
                    group_uri: group_uri.clone(),
                });
            }
        }
    }

    sorted_indices.sort_unstable();
    let mut expected_index = 0usize;
    let mut previous: Option<usize> = None;
    for actual in sorted_indices {
        if previous == Some(actual) {
            continue;
        }
        if actual != expected_index {
            errors.push(Lv2PortGroupSpecError::NonContiguousPortIndex {
                expected: expected_index,
                actual,
            });
            break;
        }
        expected_index += 1;
        previous = Some(actual);
    }

    let mut report_group_members: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (&group_uri, &group) in &group_by_uri {
        let members = group_members
            .get(group_uri)
            .map(Vec::as_slice)
            .unwrap_or(&[]);

        let mut directions: BTreeSet<Lv2PortDirection> = BTreeSet::new();
        let mut designations: BTreeSet<Lv2PortDesignation> = BTreeSet::new();
        let mut member_symbols: Vec<String> = Vec::with_capacity(members.len());

        for port in members {
            member_symbols.push(port.symbol.clone());
            directions.insert(port.direction);
            if let Some(designation) = port.designation
                && !designations.insert(designation)
            {
                errors.push(Lv2PortGroupSpecError::DuplicateGroupDesignation {
                    group_uri: group_uri.to_string(),
                    designation,
                });
            }
            if group.layout != Lv2PortGroupLayout::Custom && port.kind != Lv2PortKind::Audio {
                errors.push(Lv2PortGroupSpecError::GroupLayoutInvalidPortKind {
                    group_uri: group_uri.to_string(),
                    port_symbol: port.symbol.clone(),
                    kind: port.kind,
                });
            }
        }

        if group.role != Lv2PortGroupRole::ControlGroup && directions.len() > 1 {
            errors.push(Lv2PortGroupSpecError::MixedPortDirectionsInGroup {
                group_uri: group_uri.to_string(),
            });
        }

        if let Some(expected) = group.layout.expected_channels()
            && members.len() != expected
        {
            errors.push(Lv2PortGroupSpecError::GroupLayoutChannelCountMismatch {
                group_uri: group_uri.to_string(),
                layout: group.layout,
                expected,
                actual: members.len(),
            });
        }

        for &required in group.layout.required_designations() {
            if !designations.contains(&required) {
                errors.push(Lv2PortGroupSpecError::MissingRequiredDesignation {
                    group_uri: group_uri.to_string(),
                    designation: required,
                });
            }
        }

        report_group_members.insert(group_uri.to_string(), member_symbols);
    }

    if !errors.is_empty() {
        return Err(errors);
    }

    Ok(Lv2PortGroupAuditReport {
        plugin_uri: manifest.plugin_uri.clone(),
        port_count: manifest.ports.len(),
        group_count: manifest.groups.len(),
        input_audio_count,
        output_audio_count,
        input_control_count,
        output_control_count,
        input_cv_count,
        output_cv_count,
        input_atom_count,
        output_atom_count,
        group_members: report_group_members,
        port_index_by_symbol,
    })
}

pub fn collect_symbol_conflicts(manifest: &Lv2PluginPortManifest) -> BTreeMap<String, Vec<usize>> {
    let mut by_symbol: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for port in &manifest.ports {
        if !port.symbol.trim().is_empty() {
            by_symbol
                .entry(port.symbol.clone())
                .or_default()
                .push(port.index);
        }
    }
    by_symbol.retain(|_, indices| indices.len() > 1);
    by_symbol
}

pub fn collect_ports_by_direction(
    manifest: &Lv2PluginPortManifest,
    direction: Lv2PortDirection,
) -> Vec<String> {
    let mut items: Vec<(usize, &str)> = manifest
        .ports
        .iter()
        .filter(|port| port.direction == direction)
        .map(|port| (port.index, port.symbol.as_str()))
        .collect();
    items.sort_by_key(|(index, _)| *index);
    items.into_iter().map(|(_, sym)| sym.to_string()).collect()
}

pub fn collect_ports_by_kind(manifest: &Lv2PluginPortManifest, kind: Lv2PortKind) -> Vec<String> {
    let mut items: Vec<(usize, &str)> = manifest
        .ports
        .iter()
        .filter(|port| port.kind == kind)
        .map(|port| (port.index, port.symbol.as_str()))
        .collect();
    items.sort_by_key(|(index, _)| *index);
    items.into_iter().map(|(_, sym)| sym.to_string()).collect()
}

pub fn collect_cv_control_audio_summary(
    manifest: &Lv2PluginPortManifest,
) -> BTreeMap<String, usize> {
    let mut summary = BTreeMap::new();
    for port in &manifest.ports {
        let key = format!("{}:{}", port.direction.label_zh(), port.kind.label_zh());
        *summary.entry(key).or_insert(0) += 1;
    }
    summary
}

pub fn render_lv2_port_turtle(
    manifest: &Lv2PluginPortManifest,
) -> Result<String, Vec<Lv2PortGroupSpecError>> {
    validate_lv2_port_manifest(manifest)?;

    let mut out = String::new();
    let _ = writeln!(out, "@prefix lv2:  <http://lv2plug.in/ns/lv2core#> .");
    let _ = writeln!(
        out,
        "@prefix pg:   <http://lv2plug.in/ns/ext/port-groups#> ."
    );
    let _ = writeln!(out, "@prefix atom: <http://lv2plug.in/ns/ext/atom#> .");
    let _ = writeln!(out);

    let mut sorted_groups: Vec<&Lv2PortGroupSpec> = manifest.groups.iter().collect();
    sorted_groups.sort_by(|a, b| a.uri.cmp(&b.uri));

    for group in &sorted_groups {
        let _ = write!(out, "<{}> a {}", group.uri, group.role.turtle_class());
        if let Some(layout_class) = group.layout.turtle_class() {
            let _ = write!(out, ", {layout_class}");
        }
        let _ = writeln!(out, " ;");
        let _ = writeln!(out, "    lv2:symbol \"{}\" ;", group.symbol);
        if let Some(parent) = &group.sub_group_of {
            let _ = writeln!(out, "    pg:subGroupOf <{parent}> ;");
        }
        let _ = writeln!(out, "    lv2:name \"{}\" .", group.name);
        let _ = writeln!(out);
    }

    let _ = writeln!(out, "<{}>", manifest.plugin_uri);
    for group in &sorted_groups {
        if group.main_group {
            match group.role {
                Lv2PortGroupRole::InputGroup => {
                    let _ = writeln!(out, "    pg:mainInput <{}> ;", group.uri);
                }
                Lv2PortGroupRole::OutputGroup => {
                    let _ = writeln!(out, "    pg:mainOutput <{}> ;", group.uri);
                }
                Lv2PortGroupRole::ControlGroup => {}
            }
        }
    }

    let mut sorted_ports: Vec<&Lv2PortSpec> = manifest.ports.iter().collect();
    sorted_ports.sort_by_key(|port| port.index);

    let _ = writeln!(out, "    lv2:port [");
    for (pos, port) in sorted_ports.iter().enumerate() {
        let _ = writeln!(
            out,
            "        a {}, {} ;",
            port.direction.turtle_class(),
            port.kind.turtle_class()
        );
        let _ = writeln!(out, "        lv2:index {} ;", port.index);
        let _ = writeln!(out, "        lv2:symbol \"{}\" ;", port.symbol);
        let _ = writeln!(out, "        lv2:name \"{}\" ;", port.name);
        if port.is_optional {
            let _ = writeln!(out, "        lv2:portProperty lv2:connectionOptional ;");
        }
        if let Some(group_uri) = &port.group_uri {
            let _ = writeln!(out, "        pg:group <{group_uri}> ;");
        }
        if let Some(designation) = port.designation {
            let _ = writeln!(
                out,
                "        lv2:designation {} ;",
                designation.turtle_term()
            );
        }
        if let Some(default) = port.default_value {
            let _ = writeln!(out, "        lv2:default {default} ;");
        }
        if let Some(min) = port.min_value {
            let _ = writeln!(out, "        lv2:minimum {min} ;");
        }
        if let Some(max) = port.max_value {
            let _ = writeln!(out, "        lv2:maximum {max} ;");
        }
        if pos + 1 < sorted_ports.len() {
            let _ = writeln!(out, "    ] , [");
        } else {
            let _ = writeln!(out, "    ] .");
        }
    }

    Ok(out)
}

#[cfg(test)]
mod tests;
