use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AuV3ParameterUnit {
    Generic,
    Indexed,
    Boolean,
    Percent,
    Seconds,
    SampleFrames,
    Phase,
    Rate,
    Hertz,
    Cents,
    RelativeSemiTones,
    MidiNoteNumber,
    MidiController,
    Decibels,
    LinearGain,
    Degrees,
    EqualPowerCrossfade,
    MixerFaderCurve1,
    Pan,
    Meters,
    AbsoluteCents,
    Octaves,
    Bpm,
    Beats,
    Milliseconds,
    Ratio,
    CustomUnit,
}

impl AuV3ParameterUnit {
    pub fn code(&self) -> u32 {
        match self {
            Self::Generic => 0,
            Self::Indexed => 1,
            Self::Boolean => 2,
            Self::Percent => 3,
            Self::Seconds => 4,
            Self::SampleFrames => 5,
            Self::Phase => 6,
            Self::Rate => 7,
            Self::Hertz => 8,
            Self::Cents => 9,
            Self::RelativeSemiTones => 10,
            Self::MidiNoteNumber => 11,
            Self::MidiController => 12,
            Self::Decibels => 13,
            Self::LinearGain => 14,
            Self::Degrees => 15,
            Self::EqualPowerCrossfade => 16,
            Self::MixerFaderCurve1 => 17,
            Self::Pan => 18,
            Self::Meters => 19,
            Self::AbsoluteCents => 20,
            Self::Octaves => 21,
            Self::Bpm => 22,
            Self::Beats => 23,
            Self::Milliseconds => 24,
            Self::Ratio => 25,
            Self::CustomUnit => 26,
        }
    }

    pub fn from_code(code: u32) -> Option<Self> {
        match code {
            0 => Some(Self::Generic),
            1 => Some(Self::Indexed),
            2 => Some(Self::Boolean),
            3 => Some(Self::Percent),
            4 => Some(Self::Seconds),
            5 => Some(Self::SampleFrames),
            6 => Some(Self::Phase),
            7 => Some(Self::Rate),
            8 => Some(Self::Hertz),
            9 => Some(Self::Cents),
            10 => Some(Self::RelativeSemiTones),
            11 => Some(Self::MidiNoteNumber),
            12 => Some(Self::MidiController),
            13 => Some(Self::Decibels),
            14 => Some(Self::LinearGain),
            15 => Some(Self::Degrees),
            16 => Some(Self::EqualPowerCrossfade),
            17 => Some(Self::MixerFaderCurve1),
            18 => Some(Self::Pan),
            19 => Some(Self::Meters),
            20 => Some(Self::AbsoluteCents),
            21 => Some(Self::Octaves),
            22 => Some(Self::Bpm),
            23 => Some(Self::Beats),
            24 => Some(Self::Milliseconds),
            25 => Some(Self::Ratio),
            26 => Some(Self::CustomUnit),
            _ => None,
        }
    }

    pub fn display_symbol(&self) -> &'static str {
        match self {
            Self::Generic => "",
            Self::Indexed => "idx",
            Self::Boolean => "bool",
            Self::Percent => "%",
            Self::Seconds => "s",
            Self::SampleFrames => "frames",
            Self::Phase => "phase",
            Self::Rate => "x",
            Self::Hertz => "Hz",
            Self::Cents => "ct",
            Self::RelativeSemiTones => "st",
            Self::MidiNoteNumber => "note",
            Self::MidiController => "CC",
            Self::Decibels => "dB",
            Self::LinearGain => "gain",
            Self::Degrees => "deg",
            Self::EqualPowerCrossfade => "xfade",
            Self::MixerFaderCurve1 => "fader",
            Self::Pan => "pan",
            Self::Meters => "m",
            Self::AbsoluteCents => "absCt",
            Self::Octaves => "oct",
            Self::Bpm => "BPM",
            Self::Beats => "beats",
            Self::Milliseconds => "ms",
            Self::Ratio => "ratio",
            Self::CustomUnit => "custom",
        }
    }

    pub fn is_discrete(&self) -> bool {
        matches!(
            self,
            Self::Indexed | Self::Boolean | Self::MidiNoteNumber | Self::MidiController
        )
    }

    pub fn requires_unit_name(&self) -> bool {
        matches!(self, Self::CustomUnit)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AuV3ParameterFlags {
    pub readable: bool,
    pub writable: bool,
    pub automatable: bool,
    pub rampable: bool,
    pub expert_only: bool,
    pub high_resolution: bool,
    pub global_scope: bool,
    pub meta_parameter: bool,
    pub values_have_strings: bool,
    pub is_log_scale: bool,
    pub display_name_is_canonical: bool,
    pub has_clump_id: bool,
}

impl AuV3ParameterFlags {
    pub fn default_automatable() -> Self {
        Self {
            readable: true,
            writable: true,
            automatable: true,
            rampable: true,
            expert_only: false,
            high_resolution: false,
            global_scope: true,
            meta_parameter: false,
            values_have_strings: false,
            is_log_scale: false,
            display_name_is_canonical: true,
            has_clump_id: false,
        }
    }

    pub fn read_only_meter() -> Self {
        Self {
            readable: true,
            writable: false,
            automatable: false,
            rampable: false,
            expert_only: false,
            high_resolution: false,
            global_scope: true,
            meta_parameter: false,
            values_have_strings: false,
            is_log_scale: false,
            display_name_is_canonical: true,
            has_clump_id: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AuV3ParameterDef {
    pub identifier: String,
    pub display_name: String,
    pub address: u64,
    pub min_value: f64,
    pub max_value: f64,
    pub default_value: f64,
    pub unit: AuV3ParameterUnit,
    pub unit_name: Option<String>,
    pub value_strings: Vec<String>,
    pub flags: AuV3ParameterFlags,
    pub clump_id: Option<u32>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AuV3ParameterGroup {
    pub identifier: String,
    pub display_name: String,
    pub parameters: Vec<AuV3ParameterDef>,
    pub subgroups: Vec<AuV3ParameterGroup>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AuV3ParameterTreeSpec {
    pub tree_name: String,
    pub root_groups: Vec<AuV3ParameterGroup>,
    pub root_parameters: Vec<AuV3ParameterDef>,
    pub max_depth: usize,
    pub max_total_parameters: usize,
}

impl AuV3ParameterTreeSpec {
    pub fn new(tree_name: impl Into<String>) -> Self {
        Self {
            tree_name: tree_name.into(),
            root_groups: Vec::new(),
            root_parameters: Vec::new(),
            max_depth: 8,
            max_total_parameters: 4096,
        }
    }

    pub fn validate(&self) -> Result<AuV3ValidatedParameterTree, Vec<AuV3TreeValidationError>> {
        let mut errors = Vec::new();
        let mut address_to_keypath: BTreeMap<u64, String> = BTreeMap::new();
        let mut keypath_to_address: BTreeMap<String, u64> = BTreeMap::new();
        let mut entries_by_address: BTreeMap<u64, AuV3KeypathEntry> = BTreeMap::new();
        let mut unit_histogram: BTreeMap<AuV3ParameterUnit, usize> = BTreeMap::new();
        let mut clump_members: BTreeMap<u32, BTreeSet<u64>> = BTreeMap::new();
        let mut max_observed_depth = 0usize;
        let mut total_groups = 0usize;
        let mut root_siblings: BTreeSet<String> = BTreeSet::new();

        if self.tree_name.trim().is_empty() {
            errors.push(AuV3TreeValidationError::EmptyTreeName);
        }

        if self.max_depth == 0 {
            errors.push(AuV3TreeValidationError::InvalidTreeLimit {
                field: "max_depth".to_string(),
                value: 0,
            });
        }

        if self.max_total_parameters == 0 {
            errors.push(AuV3TreeValidationError::InvalidTreeLimit {
                field: "max_total_parameters".to_string(),
                value: 0,
            });
        }

        let mut ctx = ValidationContext {
            max_depth: self.max_depth,
            address_to_keypath: &mut address_to_keypath,
            keypath_to_address: &mut keypath_to_address,
            entries_by_address: &mut entries_by_address,
            unit_histogram: &mut unit_histogram,
            clump_members: &mut clump_members,
            max_observed_depth: &mut max_observed_depth,
            total_groups: &mut total_groups,
            errors: &mut errors,
        };

        for param in &self.root_parameters {
            if !root_siblings.insert(param.identifier.clone()) {
                ctx.errors
                    .push(AuV3TreeValidationError::DuplicateSiblingIdentifier {
                        keypath: param.identifier.clone(),
                    });
            }
            validate_parameter(param, None, 1, &mut ctx);
        }

        for group in &self.root_groups {
            if !root_siblings.insert(group.identifier.clone()) {
                ctx.errors
                    .push(AuV3TreeValidationError::DuplicateSiblingIdentifier {
                        keypath: group.identifier.clone(),
                    });
            }
            validate_group(group, None, 1, &mut ctx);
        }

        let total_parameters = entries_by_address.len();
        if self.max_total_parameters > 0 && total_parameters > self.max_total_parameters {
            errors.push(AuV3TreeValidationError::MaxParameterCountExceeded {
                count: total_parameters,
                limit: self.max_total_parameters,
            });
        }

        if !errors.is_empty() {
            return Err(errors);
        }

        Ok(AuV3ValidatedParameterTree {
            tree_name: self.tree_name.clone(),
            address_to_keypath,
            keypath_to_address,
            entries_by_address,
            unit_histogram,
            clump_members,
            max_observed_depth,
            total_groups,
            total_parameters,
        })
    }
}

struct ValidationContext<'a> {
    max_depth: usize,
    address_to_keypath: &'a mut BTreeMap<u64, String>,
    keypath_to_address: &'a mut BTreeMap<String, u64>,
    entries_by_address: &'a mut BTreeMap<u64, AuV3KeypathEntry>,
    unit_histogram: &'a mut BTreeMap<AuV3ParameterUnit, usize>,
    clump_members: &'a mut BTreeMap<u32, BTreeSet<u64>>,
    max_observed_depth: &'a mut usize,
    total_groups: &'a mut usize,
    errors: &'a mut Vec<AuV3TreeValidationError>,
}

fn is_valid_identifier(identifier: &str) -> bool {
    let mut chars = identifier.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if !(first.is_ascii_alphabetic() || first == '_') {
        return false;
    }
    chars.all(|ch| ch.is_ascii_alphanumeric() || ch == '_' || ch == '-')
}

fn join_keypath(prefix: Option<&str>, identifier: &str) -> String {
    match prefix {
        Some(parent) => format!("{parent}.{identifier}"),
        None => identifier.to_string(),
    }
}

fn validate_group(
    group: &AuV3ParameterGroup,
    parent_keypath: Option<&str>,
    depth: usize,
    ctx: &mut ValidationContext<'_>,
) {
    let keypath = join_keypath(parent_keypath, &group.identifier);
    *ctx.total_groups += 1;

    if depth > *ctx.max_observed_depth {
        *ctx.max_observed_depth = depth;
    }

    if ctx.max_depth > 0 && depth > ctx.max_depth {
        ctx.errors.push(AuV3TreeValidationError::MaxDepthExceeded {
            keypath: keypath.clone(),
            depth,
            limit: ctx.max_depth,
        });
    }

    if !is_valid_identifier(&group.identifier) {
        ctx.errors.push(AuV3TreeValidationError::InvalidIdentifier {
            keypath: keypath.clone(),
            identifier: group.identifier.clone(),
        });
    }

    if group.display_name.trim().is_empty() {
        ctx.errors.push(AuV3TreeValidationError::EmptyDisplayName {
            keypath: keypath.clone(),
        });
    }

    if group.parameters.is_empty() && group.subgroups.is_empty() {
        ctx.errors.push(AuV3TreeValidationError::EmptyGroup {
            keypath: keypath.clone(),
        });
    }

    let mut siblings: BTreeSet<String> = BTreeSet::new();

    for param in &group.parameters {
        let child_keypath = join_keypath(Some(&keypath), &param.identifier);
        if !siblings.insert(param.identifier.clone()) {
            ctx.errors
                .push(AuV3TreeValidationError::DuplicateSiblingIdentifier {
                    keypath: child_keypath,
                });
        }
        validate_parameter(param, Some(&keypath), depth + 1, ctx);
    }

    for subgroup in &group.subgroups {
        let child_keypath = join_keypath(Some(&keypath), &subgroup.identifier);
        if !siblings.insert(subgroup.identifier.clone()) {
            ctx.errors
                .push(AuV3TreeValidationError::DuplicateSiblingIdentifier {
                    keypath: child_keypath,
                });
        }
        validate_group(subgroup, Some(&keypath), depth + 1, ctx);
    }
}

fn validate_parameter(
    param: &AuV3ParameterDef,
    parent_keypath: Option<&str>,
    depth: usize,
    ctx: &mut ValidationContext<'_>,
) {
    let keypath = join_keypath(parent_keypath, &param.identifier);

    if depth > *ctx.max_observed_depth {
        *ctx.max_observed_depth = depth;
    }

    if ctx.max_depth > 0 && depth > ctx.max_depth {
        ctx.errors.push(AuV3TreeValidationError::MaxDepthExceeded {
            keypath: keypath.clone(),
            depth,
            limit: ctx.max_depth,
        });
    }

    if !is_valid_identifier(&param.identifier) {
        ctx.errors.push(AuV3TreeValidationError::InvalidIdentifier {
            keypath: keypath.clone(),
            identifier: param.identifier.clone(),
        });
    }

    if param.display_name.trim().is_empty() {
        ctx.errors.push(AuV3TreeValidationError::EmptyDisplayName {
            keypath: keypath.clone(),
        });
    }

    if !param.min_value.is_finite()
        || !param.max_value.is_finite()
        || !param.default_value.is_finite()
    {
        ctx.errors.push(AuV3TreeValidationError::NonFiniteValue {
            keypath: keypath.clone(),
        });
    } else if param.min_value >= param.max_value {
        ctx.errors.push(AuV3TreeValidationError::InvalidValueRange {
            keypath: keypath.clone(),
            min_value: param.min_value,
            max_value: param.max_value,
        });
    } else if param.default_value < param.min_value || param.default_value > param.max_value {
        ctx.errors.push(AuV3TreeValidationError::DefaultOutOfRange {
            keypath: keypath.clone(),
            default_value: param.default_value,
            min_value: param.min_value,
            max_value: param.max_value,
        });
    }

    if let Some(unit_name) = &param.unit_name {
        if unit_name.trim().is_empty() {
            ctx.errors.push(AuV3TreeValidationError::InvalidUnitName {
                keypath: keypath.clone(),
            });
        }
    } else if param.unit.requires_unit_name() {
        ctx.errors
            .push(AuV3TreeValidationError::MissingCustomUnitName {
                keypath: keypath.clone(),
            });
    }

    match param.unit {
        AuV3ParameterUnit::Boolean => {
            let range_ok = (param.min_value - 0.0).abs() <= f64::EPSILON
                && (param.max_value - 1.0).abs() <= f64::EPSILON;
            let default_ok = (param.default_value - 0.0).abs() <= f64::EPSILON
                || (param.default_value - 1.0).abs() <= f64::EPSILON;
            if !range_ok || !default_ok {
                ctx.errors
                    .push(AuV3TreeValidationError::InvalidBooleanParameter {
                        keypath: keypath.clone(),
                    });
            }
        }
        AuV3ParameterUnit::Indexed => {
            if param.value_strings.is_empty() {
                ctx.errors
                    .push(AuV3TreeValidationError::MissingIndexedValueStrings {
                        keypath: keypath.clone(),
                    });
            } else if param.min_value.is_finite() && param.max_value.is_finite() {
                let min_is_int = (param.min_value.round() - param.min_value).abs() <= f64::EPSILON;
                let max_is_int = (param.max_value.round() - param.max_value).abs() <= f64::EPSILON;
                if !min_is_int || !max_is_int || param.max_value < param.min_value {
                    ctx.errors
                        .push(AuV3TreeValidationError::IndexedSpanMismatch {
                            keypath: keypath.clone(),
                            expected_count: 0,
                            actual_count: param.value_strings.len(),
                        });
                } else {
                    let expected = (param.max_value.round() - param.min_value.round()) as usize + 1;
                    if expected != param.value_strings.len() {
                        ctx.errors
                            .push(AuV3TreeValidationError::IndexedSpanMismatch {
                                keypath: keypath.clone(),
                                expected_count: expected,
                                actual_count: param.value_strings.len(),
                            });
                    }
                }
            }
        }
        _ => {}
    }

    if param.flags.values_have_strings && param.value_strings.is_empty() {
        ctx.errors
            .push(AuV3TreeValidationError::MissingIndexedValueStrings {
                keypath: keypath.clone(),
            });
    }

    if param.flags.is_log_scale && param.min_value <= 0.0 {
        ctx.errors
            .push(AuV3TreeValidationError::InvalidLogScaleMin {
                keypath: keypath.clone(),
                min_value: param.min_value,
            });
    }

    if param.flags.rampable && !param.flags.writable {
        ctx.errors
            .push(AuV3TreeValidationError::RampableRequiresWritable {
                keypath: keypath.clone(),
            });
    }

    if param.flags.meta_parameter && !param.flags.readable {
        ctx.errors
            .push(AuV3TreeValidationError::MetaParameterRequiresReadable {
                keypath: keypath.clone(),
            });
    }

    if param.flags.has_clump_id != param.clump_id.is_some() {
        ctx.errors
            .push(AuV3TreeValidationError::ClumpIdFlagMismatch {
                keypath: keypath.clone(),
            });
    }

    if let Some(existing_keypath) = ctx.address_to_keypath.get(&param.address) {
        ctx.errors.push(AuV3TreeValidationError::DuplicateAddress {
            address: param.address,
            first_keypath: existing_keypath.clone(),
            second_keypath: keypath.clone(),
        });
    } else {
        ctx.address_to_keypath
            .insert(param.address, keypath.clone());
        ctx.keypath_to_address
            .insert(keypath.clone(), param.address);
        let count = ctx.unit_histogram.entry(param.unit).or_insert(0);
        *count += 1;
        if let Some(clump_id) = param.clump_id {
            ctx.clump_members
                .entry(clump_id)
                .or_default()
                .insert(param.address);
        }
        ctx.entries_by_address.insert(
            param.address,
            AuV3KeypathEntry {
                address: param.address,
                keypath,
                display_name: param.display_name.clone(),
                depth,
                unit: param.unit,
                default_value: param.default_value,
                min_value: param.min_value,
                max_value: param.max_value,
                clump_id: param.clump_id,
            },
        );
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum AuV3TreeValidationError {
    EmptyTreeName,
    InvalidTreeLimit {
        field: String,
        value: usize,
    },
    InvalidIdentifier {
        keypath: String,
        identifier: String,
    },
    EmptyDisplayName {
        keypath: String,
    },
    EmptyGroup {
        keypath: String,
    },
    DuplicateSiblingIdentifier {
        keypath: String,
    },
    DuplicateAddress {
        address: u64,
        first_keypath: String,
        second_keypath: String,
    },
    NonFiniteValue {
        keypath: String,
    },
    InvalidValueRange {
        keypath: String,
        min_value: f64,
        max_value: f64,
    },
    DefaultOutOfRange {
        keypath: String,
        default_value: f64,
        min_value: f64,
        max_value: f64,
    },
    MissingCustomUnitName {
        keypath: String,
    },
    InvalidUnitName {
        keypath: String,
    },
    InvalidBooleanParameter {
        keypath: String,
    },
    MissingIndexedValueStrings {
        keypath: String,
    },
    IndexedSpanMismatch {
        keypath: String,
        expected_count: usize,
        actual_count: usize,
    },
    InvalidLogScaleMin {
        keypath: String,
        min_value: f64,
    },
    RampableRequiresWritable {
        keypath: String,
    },
    MetaParameterRequiresReadable {
        keypath: String,
    },
    ClumpIdFlagMismatch {
        keypath: String,
    },
    MaxDepthExceeded {
        keypath: String,
        depth: usize,
        limit: usize,
    },
    MaxParameterCountExceeded {
        count: usize,
        limit: usize,
    },
}

impl fmt::Display for AuV3TreeValidationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyTreeName => write!(f, "参数树名称不能为空"),
            Self::InvalidTreeLimit { field, value } => {
                write!(f, "参数树限制项 {field} 非法，当前值为 {value}")
            }
            Self::InvalidIdentifier {
                keypath,
                identifier,
            } => {
                write!(f, "路径 {keypath} 的标识符 {identifier} 非法")
            }
            Self::EmptyDisplayName { keypath } => {
                write!(f, "路径 {keypath} 的显示名称不能为空")
            }
            Self::EmptyGroup { keypath } => {
                write!(f, "参数组 {keypath} 不能为空，至少需包含一个参数或子组")
            }
            Self::DuplicateSiblingIdentifier { keypath } => {
                write!(f, "同级节点存在重复标识符，冲突路径为 {keypath}")
            }
            Self::DuplicateAddress {
                address,
                first_keypath,
                second_keypath,
            } => write!(
                f,
                "参数地址 {address} 重复映射：{first_keypath} 与 {second_keypath}"
            ),
            Self::NonFiniteValue { keypath } => {
                write!(f, "参数 {keypath} 包含非有限数值（NaN 或无穷大）")
            }
            Self::InvalidValueRange {
                keypath,
                min_value,
                max_value,
            } => write!(
                f,
                "参数 {keypath} 的取值范围非法：最小值 {min_value} 必须小于最大值 {max_value}"
            ),
            Self::DefaultOutOfRange {
                keypath,
                default_value,
                min_value,
                max_value,
            } => write!(
                f,
                "参数 {keypath} 的默认值 {default_value} 超出范围 [{min_value}, {max_value}]"
            ),
            Self::MissingCustomUnitName { keypath } => {
                write!(f, "自定义单位参数 {keypath} 必须提供单位名称")
            }
            Self::InvalidUnitName { keypath } => {
                write!(f, "参数 {keypath} 的单位名称不能为空白字符串")
            }
            Self::InvalidBooleanParameter { keypath } => {
                write!(
                    f,
                    "布尔单位参数 {keypath} 的范围必须为 [0, 1] 且默认值为 0 或 1"
                )
            }
            Self::MissingIndexedValueStrings { keypath } => {
                write!(f, "索引或带文案参数 {keypath} 必须提供枚举显示文案列表")
            }
            Self::IndexedSpanMismatch {
                keypath,
                expected_count,
                actual_count,
            } => write!(
                f,
                "索引参数 {keypath} 的枚举文案数量不匹配：期望 {expected_count}，实际 {actual_count}"
            ),
            Self::InvalidLogScaleMin { keypath, min_value } => {
                write!(
                    f,
                    "对数刻度参数 {keypath} 的最小值必须大于 0，当前为 {min_value}"
                )
            }
            Self::RampableRequiresWritable { keypath } => {
                write!(f, "参数 {keypath} 标记为可平滑过渡时必须同时可写")
            }
            Self::MetaParameterRequiresReadable { keypath } => {
                write!(f, "元参数 {keypath} 必须保持可读")
            }
            Self::ClumpIdFlagMismatch { keypath } => {
                write!(f, "参数 {keypath} 的聚合分组标志与聚合分组编号状态不一致")
            }
            Self::MaxDepthExceeded {
                keypath,
                depth,
                limit,
            } => write!(f, "节点 {keypath} 的层级深度 {depth} 超过上限 {limit}"),
            Self::MaxParameterCountExceeded { count, limit } => {
                write!(f, "参数总数 {count} 超过上限 {limit}")
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AuV3KeypathEntry {
    pub address: u64,
    pub keypath: String,
    pub display_name: String,
    pub depth: usize,
    pub unit: AuV3ParameterUnit,
    pub default_value: f64,
    pub min_value: f64,
    pub max_value: f64,
    pub clump_id: Option<u32>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AuV3AddressDiff {
    pub added: BTreeSet<u64>,
    pub removed: BTreeSet<u64>,
    pub remapped_keypaths: BTreeMap<u64, (String, String)>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AuV3ParameterTreeReport {
    pub tree_name: String,
    pub total_groups: usize,
    pub total_parameters: usize,
    pub max_observed_depth: usize,
    pub clump_count: usize,
    pub distinct_unit_count: usize,
    pub address_bijection_ok: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AuV3ValidatedParameterTree {
    pub tree_name: String,
    pub address_to_keypath: BTreeMap<u64, String>,
    pub keypath_to_address: BTreeMap<String, u64>,
    pub entries_by_address: BTreeMap<u64, AuV3KeypathEntry>,
    pub unit_histogram: BTreeMap<AuV3ParameterUnit, usize>,
    pub clump_members: BTreeMap<u32, BTreeSet<u64>>,
    pub max_observed_depth: usize,
    pub total_groups: usize,
    pub total_parameters: usize,
}

impl AuV3ValidatedParameterTree {
    pub fn lookup_keypath_by_address(&self, address: u64) -> Option<&str> {
        self.address_to_keypath.get(&address).map(String::as_str)
    }

    pub fn lookup_address_by_keypath(&self, keypath: &str) -> Option<u64> {
        self.keypath_to_address.get(keypath).copied()
    }

    pub fn entry_by_address(&self, address: u64) -> Option<&AuV3KeypathEntry> {
        self.entries_by_address.get(&address)
    }

    pub fn addresses_in_clump(&self, clump_id: u32) -> Option<&BTreeSet<u64>> {
        self.clump_members.get(&clump_id)
    }

    pub fn parameter_count_by_unit(&self, unit: AuV3ParameterUnit) -> usize {
        self.unit_histogram.get(&unit).copied().unwrap_or(0)
    }

    pub fn sorted_keypaths(&self) -> Vec<String> {
        self.keypath_to_address.keys().cloned().collect()
    }

    pub fn validate_address_bijection(&self) -> bool {
        if self.address_to_keypath.len() != self.keypath_to_address.len()
            || self.address_to_keypath.len() != self.entries_by_address.len()
        {
            return false;
        }
        for (address, keypath) in &self.address_to_keypath {
            if self.keypath_to_address.get(keypath) != Some(address) {
                return false;
            }
            if self
                .entries_by_address
                .get(address)
                .map(|e| e.keypath.as_str())
                != Some(keypath.as_str())
            {
                return false;
            }
        }
        true
    }

    pub fn diff_addresses_against(&self, other: &Self) -> AuV3AddressDiff {
        let mut added = BTreeSet::new();
        let mut removed = BTreeSet::new();
        let mut remapped_keypaths = BTreeMap::new();

        for (address, keypath) in &other.address_to_keypath {
            match self.address_to_keypath.get(address) {
                None => {
                    added.insert(*address);
                }
                Some(old_keypath) if old_keypath != keypath => {
                    remapped_keypaths.insert(*address, (old_keypath.clone(), keypath.clone()));
                }
                Some(_) => {}
            }
        }

        for address in self.address_to_keypath.keys() {
            if !other.address_to_keypath.contains_key(address) {
                removed.insert(*address);
            }
        }

        AuV3AddressDiff {
            added,
            removed,
            remapped_keypaths,
        }
    }

    pub fn summary_report(&self) -> AuV3ParameterTreeReport {
        AuV3ParameterTreeReport {
            tree_name: self.tree_name.clone(),
            total_groups: self.total_groups,
            total_parameters: self.total_parameters,
            max_observed_depth: self.max_observed_depth,
            clump_count: self.clump_members.len(),
            distinct_unit_count: self.unit_histogram.len(),
            address_bijection_ok: self.validate_address_bijection(),
        }
    }
}

#[cfg(test)]
mod tests;
