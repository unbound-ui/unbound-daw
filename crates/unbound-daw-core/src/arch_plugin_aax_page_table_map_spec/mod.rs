use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SurfaceKind {
    Eucon,
    ProControl,
    Icon,
    C24,
    Command8,
    Control24,
    S3,
    S6,
    Custom,
}

impl SurfaceKind {
    pub fn default_page_size(self) -> usize {
        match self {
            Self::Eucon | Self::S6 => 16,
            Self::ProControl | Self::Icon | Self::S3 | Self::Command8 | Self::Custom => 8,
            Self::C24 | Self::Control24 => 24,
        }
    }

    pub fn max_display_name_chars(self) -> usize {
        match self {
            Self::Eucon | Self::S6 | Self::S3 => 31,
            Self::ProControl | Self::Icon | Self::C24 | Self::Control24 => 16,
            Self::Command8 => 8,
            Self::Custom => 64,
        }
    }

    pub fn canonical_type_attr(self) -> &'static str {
        match self {
            Self::Eucon => "Eucon",
            Self::ProControl => "ProControl",
            Self::Icon => "ICON",
            Self::C24 => "C24",
            Self::Command8 => "Command8",
            Self::Control24 => "Control24",
            Self::S3 => "S3",
            Self::S6 => "S6",
            Self::Custom => "Custom",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ControlKind {
    Encoder,
    Fader,
    Switch,
    Button,
    Display,
    Meter,
    Empty,
}

impl ControlKind {
    pub fn as_xml_label(self) -> &'static str {
        match self {
            Self::Encoder => "Encoder",
            Self::Fader => "Fader",
            Self::Switch => "Switch",
            Self::Button => "Button",
            Self::Display => "Display",
            Self::Meter => "Meter",
            Self::Empty => "Empty",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DuplicateParamPolicy {
    AllowAcrossPages,
    UniquePerPage,
    UniquePerTable,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PageIndexPolicy {
    AllowGaps,
    RequireContiguousFromZero,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DisplayNameEntry {
    pub max_chars: usize,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParameterSlotMapping {
    pub slot_index: usize,
    pub control_kind: ControlKind,
    pub param_id: Option<String>,
    pub display_names: Vec<DisplayNameEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageDefinition {
    pub page_index: u32,
    pub page_name: Option<String>,
    pub slots: Vec<ParameterSlotMapping>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageTableDefinition {
    pub table_id: String,
    pub surface_kind: SurfaceKind,
    pub page_size: usize,
    pub section_name: String,
    pub pages: Vec<PageDefinition>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidationPolicy {
    pub duplicate_policy: DuplicateParamPolicy,
    pub page_index_policy: PageIndexPolicy,
    pub max_param_id_chars: usize,
    pub max_page_name_chars: usize,
    pub max_table_id_chars: usize,
    pub max_section_name_chars: usize,
    pub max_pages_per_table: usize,
    pub max_page_size: usize,
    pub strict_param_registry: bool,
    pub require_display_name_for_mapped_slot: bool,
    pub registered_params: BTreeSet<String>,
}

impl Default for ValidationPolicy {
    fn default() -> Self {
        Self {
            duplicate_policy: DuplicateParamPolicy::UniquePerPage,
            page_index_policy: PageIndexPolicy::RequireContiguousFromZero,
            max_param_id_chars: 128,
            max_page_name_chars: 32,
            max_table_id_chars: 64,
            max_section_name_chars: 64,
            max_pages_per_table: 256,
            max_page_size: 64,
            strict_param_registry: false,
            require_display_name_for_mapped_slot: true,
            registered_params: BTreeSet::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidationReport {
    pub table_count: usize,
    pub page_count: usize,
    pub total_slot_capacity: usize,
    pub mapped_slot_count: usize,
    pub empty_slot_count: usize,
    pub unique_mapped_params: BTreeSet<String>,
    pub unmapped_registered_params: BTreeSet<String>,
    pub per_surface_counts: BTreeMap<String, usize>,
    pub per_param_occurrences: BTreeMap<String, usize>,
    pub occupancy_basis_points: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AaxPageTableError {
    EmptyTableList,
    EmptyIdentifier {
        field: &'static str,
    },
    IdentifierTooLong {
        field: &'static str,
        len: usize,
        limit: usize,
    },
    InvalidIdentifierChar {
        field: &'static str,
        value: String,
        ch: char,
    },
    InvalidPageSize {
        table_id: String,
        page_size: usize,
        max_page_size: usize,
    },
    TooManyPages {
        table_id: String,
        count: usize,
        limit: usize,
    },
    DuplicateTableId {
        table_id: String,
    },
    DuplicatePageIndex {
        table_id: String,
        page_index: u32,
    },
    NonContiguousPageIndex {
        table_id: String,
        expected: u32,
        actual: u32,
    },
    SlotIndexOutOfBounds {
        table_id: String,
        page_index: u32,
        slot_index: usize,
        page_size: usize,
    },
    DuplicateSlotIndex {
        table_id: String,
        page_index: u32,
        slot_index: usize,
    },
    EmptySlotHasParam {
        table_id: String,
        page_index: u32,
        slot_index: usize,
    },
    MappedSlotMissingParam {
        table_id: String,
        page_index: u32,
        slot_index: usize,
    },
    UnregisteredParameter {
        table_id: String,
        page_index: u32,
        slot_index: usize,
        param_id: String,
    },
    DuplicateParamInPage {
        table_id: String,
        page_index: u32,
        param_id: String,
    },
    DuplicateParamInTable {
        table_id: String,
        param_id: String,
    },
    MissingDisplayName {
        table_id: String,
        page_index: u32,
        slot_index: usize,
        param_id: String,
    },
    InvalidDisplayNameMaxChars {
        table_id: String,
        page_index: u32,
        slot_index: usize,
        max_chars: usize,
        surface_limit: usize,
    },
    DuplicateDisplayNameTier {
        table_id: String,
        page_index: u32,
        slot_index: usize,
        max_chars: usize,
    },
    DisplayNameEmpty {
        table_id: String,
        page_index: u32,
        slot_index: usize,
        max_chars: usize,
    },
    DisplayNameTooLong {
        table_id: String,
        page_index: u32,
        slot_index: usize,
        actual_chars: usize,
        max_chars: usize,
    },
    DisplayNameControlChar {
        table_id: String,
        page_index: u32,
        slot_index: usize,
        ch: char,
    },
    UnsafeXmlCharacter {
        context: &'static str,
        ch: char,
    },
    MissingXmlAttribute {
        element: &'static str,
        attribute: &'static str,
    },
}

impl fmt::Display for AaxPageTableError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyTableList => write!(f, "页表集合不能为空"),
            Self::EmptyIdentifier { field } => write!(f, "字段 {field} 不能为空"),
            Self::IdentifierTooLong { field, len, limit } => {
                write!(f, "字段 {field} 长度 {len} 超出上限 {limit}")
            }
            Self::InvalidIdentifierChar { field, value, ch } => {
                write!(f, "字段 {field} 的取值 {value} 含有非法字符 {ch:?}")
            }
            Self::InvalidPageSize {
                table_id,
                page_size,
                max_page_size,
            } => {
                write!(
                    f,
                    "页表 {table_id} 的页槽位容量 {page_size} 无效，允许范围为 1..={max_page_size}"
                )
            }
            Self::TooManyPages {
                table_id,
                count,
                limit,
            } => {
                write!(f, "页表 {table_id} 的页数量 {count} 超出上限 {limit}")
            }
            Self::DuplicateTableId { table_id } => {
                write!(f, "存在重复的页表标识 {table_id}")
            }
            Self::DuplicatePageIndex {
                table_id,
                page_index,
            } => {
                write!(f, "页表 {table_id} 存在重复页索引 {page_index}")
            }
            Self::NonContiguousPageIndex {
                table_id,
                expected,
                actual,
            } => {
                write!(
                    f,
                    "页表 {table_id} 的页索引不连续，期望 {expected}，实际为 {actual}"
                )
            }
            Self::SlotIndexOutOfBounds {
                table_id,
                page_index,
                slot_index,
                page_size,
            } => {
                write!(
                    f,
                    "页表 {table_id} 第 {page_index} 页的槽位索引 {slot_index} 越界，页容量为 {page_size}"
                )
            }
            Self::DuplicateSlotIndex {
                table_id,
                page_index,
                slot_index,
            } => {
                write!(
                    f,
                    "页表 {table_id} 第 {page_index} 页存在重复槽位索引 {slot_index}"
                )
            }
            Self::EmptySlotHasParam {
                table_id,
                page_index,
                slot_index,
            } => {
                write!(
                    f,
                    "页表 {table_id} 第 {page_index} 页空槽位 {slot_index} 不应绑定参数"
                )
            }
            Self::MappedSlotMissingParam {
                table_id,
                page_index,
                slot_index,
            } => {
                write!(
                    f,
                    "页表 {table_id} 第 {page_index} 页控件槽位 {slot_index} 缺少参数标识"
                )
            }
            Self::UnregisteredParameter {
                table_id,
                page_index,
                slot_index,
                param_id,
            } => {
                write!(
                    f,
                    "页表 {table_id} 第 {page_index} 页槽位 {slot_index} 引用了未注册参数 {param_id}"
                )
            }
            Self::DuplicateParamInPage {
                table_id,
                page_index,
                param_id,
            } => {
                write!(
                    f,
                    "页表 {table_id} 第 {page_index} 页重复映射参数 {param_id}"
                )
            }
            Self::DuplicateParamInTable { table_id, param_id } => {
                write!(f, "页表 {table_id} 内重复映射参数 {param_id}")
            }
            Self::MissingDisplayName {
                table_id,
                page_index,
                slot_index,
                param_id,
            } => {
                write!(
                    f,
                    "页表 {table_id} 第 {page_index} 页槽位 {slot_index} 参数 {param_id} 缺少显示名称"
                )
            }
            Self::InvalidDisplayNameMaxChars {
                table_id,
                page_index,
                slot_index,
                max_chars,
                surface_limit,
            } => {
                write!(
                    f,
                    "页表 {table_id} 第 {page_index} 页槽位 {slot_index} 名称档位长度 {max_chars} 无效，允许范围为 1..={surface_limit}"
                )
            }
            Self::DuplicateDisplayNameTier {
                table_id,
                page_index,
                slot_index,
                max_chars,
            } => {
                write!(
                    f,
                    "页表 {table_id} 第 {page_index} 页槽位 {slot_index} 存在重复名称档位 {max_chars}"
                )
            }
            Self::DisplayNameEmpty {
                table_id,
                page_index,
                slot_index,
                max_chars,
            } => {
                write!(
                    f,
                    "页表 {table_id} 第 {page_index} 页槽位 {slot_index} 在档位 {max_chars} 下的显示名称为空"
                )
            }
            Self::DisplayNameTooLong {
                table_id,
                page_index,
                slot_index,
                actual_chars,
                max_chars,
            } => {
                write!(
                    f,
                    "页表 {table_id} 第 {page_index} 页槽位 {slot_index} 显示名称长度 {actual_chars} 超出档位上限 {max_chars}"
                )
            }
            Self::DisplayNameControlChar {
                table_id,
                page_index,
                slot_index,
                ch,
            } => {
                write!(
                    f,
                    "页表 {table_id} 第 {page_index} 页槽位 {slot_index} 显示名称包含控制字符 {ch:?}"
                )
            }
            Self::UnsafeXmlCharacter { context, ch } => {
                write!(f, "上下文 {context} 包含未转义的危险 XML 字符 {ch:?}")
            }
            Self::MissingXmlAttribute { element, attribute } => {
                write!(f, "XML 元素 {element} 缺少必要属性 {attribute}")
            }
        }
    }
}

impl Error for AaxPageTableError {}

fn validate_identifier(
    field: &'static str,
    value: &str,
    limit: usize,
    allow_space: bool,
) -> Result<(), AaxPageTableError> {
    if value.trim().is_empty() {
        return Err(AaxPageTableError::EmptyIdentifier { field });
    }
    let char_count = value.chars().count();
    if char_count > limit {
        return Err(AaxPageTableError::IdentifierTooLong {
            field,
            len: char_count,
            limit,
        });
    }
    for ch in value.chars() {
        let allowed = ch.is_ascii_alphanumeric()
            || ch == '_'
            || ch == '-'
            || ch == '.'
            || ch == ':'
            || (allow_space && ch == ' ');
        if !allowed {
            return Err(AaxPageTableError::InvalidIdentifierChar {
                field,
                value: value.to_string(),
                ch,
            });
        }
    }
    Ok(())
}

pub fn validate_xml_safe_text(context: &'static str, input: &str) -> Result<(), AaxPageTableError> {
    for ch in input.chars() {
        if matches!(ch, '<' | '>' | '&' | '"' | '\'') || ch.is_control() {
            return Err(AaxPageTableError::UnsafeXmlCharacter { context, ch });
        }
    }
    Ok(())
}

pub fn escape_xml_text(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            other => out.push(other),
        }
    }
    out
}

pub fn parse_xml_attribute_value(
    tag_source: &str,
    attribute: &'static str,
) -> Result<String, AaxPageTableError> {
    let pattern = format!("{attribute}=\"");
    let start = tag_source
        .find(&pattern)
        .ok_or(AaxPageTableError::MissingXmlAttribute {
            element: "PageTable",
            attribute,
        })?;
    let value_start = start + pattern.len();
    let rest = &tag_source[value_start..];
    let end = rest
        .find('"')
        .ok_or(AaxPageTableError::MissingXmlAttribute {
            element: "PageTable",
            attribute,
        })?;
    Ok(rest[..end].to_string())
}

pub fn compute_occupancy_basis_points(mapped: usize, capacity: usize) -> u16 {
    if capacity == 0 {
        return 0;
    }
    let ratio = (mapped as u128).saturating_mul(10_000) / (capacity as u128);
    if ratio > 10_000 { 10_000 } else { ratio as u16 }
}

pub fn validate_display_name_entries(
    table_id: &str,
    page_index: u32,
    slot_index: usize,
    surface_kind: SurfaceKind,
    entries: &[DisplayNameEntry],
) -> Result<(), AaxPageTableError> {
    let surface_limit = surface_kind.max_display_name_chars();
    let mut seen_tiers = BTreeSet::new();
    for entry in entries {
        if entry.max_chars == 0 || entry.max_chars > surface_limit {
            return Err(AaxPageTableError::InvalidDisplayNameMaxChars {
                table_id: table_id.to_string(),
                page_index,
                slot_index,
                max_chars: entry.max_chars,
                surface_limit,
            });
        }
        if !seen_tiers.insert(entry.max_chars) {
            return Err(AaxPageTableError::DuplicateDisplayNameTier {
                table_id: table_id.to_string(),
                page_index,
                slot_index,
                max_chars: entry.max_chars,
            });
        }
        if entry.text.trim().is_empty() {
            return Err(AaxPageTableError::DisplayNameEmpty {
                table_id: table_id.to_string(),
                page_index,
                slot_index,
                max_chars: entry.max_chars,
            });
        }
        for ch in entry.text.chars() {
            if ch.is_control() {
                return Err(AaxPageTableError::DisplayNameControlChar {
                    table_id: table_id.to_string(),
                    page_index,
                    slot_index,
                    ch,
                });
            }
        }
        let actual_chars = entry.text.chars().count();
        if actual_chars > entry.max_chars {
            return Err(AaxPageTableError::DisplayNameTooLong {
                table_id: table_id.to_string(),
                page_index,
                slot_index,
                actual_chars,
                max_chars: entry.max_chars,
            });
        }
    }
    Ok(())
}

fn validate_single_table(
    table: &PageTableDefinition,
    policy: &ValidationPolicy,
    report: &mut ValidationReport,
) -> Result<(), AaxPageTableError> {
    validate_identifier(
        "table_id",
        &table.table_id,
        policy.max_table_id_chars,
        false,
    )?;
    validate_identifier(
        "section_name",
        &table.section_name,
        policy.max_section_name_chars,
        true,
    )?;
    if table.page_size == 0 || table.page_size > policy.max_page_size {
        return Err(AaxPageTableError::InvalidPageSize {
            table_id: table.table_id.clone(),
            page_size: table.page_size,
            max_page_size: policy.max_page_size,
        });
    }
    if table.pages.len() > policy.max_pages_per_table {
        return Err(AaxPageTableError::TooManyPages {
            table_id: table.table_id.clone(),
            count: table.pages.len(),
            limit: policy.max_pages_per_table,
        });
    }

    let mut seen_pages = BTreeSet::new();
    let mut table_params = BTreeSet::new();
    let mut page_indices = Vec::with_capacity(table.pages.len());

    for page in &table.pages {
        if !seen_pages.insert(page.page_index) {
            return Err(AaxPageTableError::DuplicatePageIndex {
                table_id: table.table_id.clone(),
                page_index: page.page_index,
            });
        }
        page_indices.push(page.page_index);
        if let Some(name) = &page.page_name {
            validate_identifier("page_name", name, policy.max_page_name_chars, true)?;
        }

        let mut seen_slots = BTreeSet::new();
        let mut page_params = BTreeSet::new();
        let mut mapped_in_page = 0usize;

        for slot in &page.slots {
            if slot.slot_index >= table.page_size {
                return Err(AaxPageTableError::SlotIndexOutOfBounds {
                    table_id: table.table_id.clone(),
                    page_index: page.page_index,
                    slot_index: slot.slot_index,
                    page_size: table.page_size,
                });
            }
            if !seen_slots.insert(slot.slot_index) {
                return Err(AaxPageTableError::DuplicateSlotIndex {
                    table_id: table.table_id.clone(),
                    page_index: page.page_index,
                    slot_index: slot.slot_index,
                });
            }

            if slot.control_kind == ControlKind::Empty {
                if slot.param_id.is_some() {
                    return Err(AaxPageTableError::EmptySlotHasParam {
                        table_id: table.table_id.clone(),
                        page_index: page.page_index,
                        slot_index: slot.slot_index,
                    });
                }
                continue;
            }

            let param_id = slot.param_id.as_deref().ok_or_else(|| {
                AaxPageTableError::MappedSlotMissingParam {
                    table_id: table.table_id.clone(),
                    page_index: page.page_index,
                    slot_index: slot.slot_index,
                }
            })?;
            validate_identifier("param_id", param_id, policy.max_param_id_chars, false)?;

            if policy.strict_param_registry && !policy.registered_params.contains(param_id) {
                return Err(AaxPageTableError::UnregisteredParameter {
                    table_id: table.table_id.clone(),
                    page_index: page.page_index,
                    slot_index: slot.slot_index,
                    param_id: param_id.to_string(),
                });
            }

            if matches!(
                policy.duplicate_policy,
                DuplicateParamPolicy::UniquePerPage | DuplicateParamPolicy::UniquePerTable
            ) && !page_params.insert(param_id.to_string())
            {
                return Err(AaxPageTableError::DuplicateParamInPage {
                    table_id: table.table_id.clone(),
                    page_index: page.page_index,
                    param_id: param_id.to_string(),
                });
            }

            if policy.duplicate_policy == DuplicateParamPolicy::UniquePerTable
                && !table_params.insert(param_id.to_string())
            {
                return Err(AaxPageTableError::DuplicateParamInTable {
                    table_id: table.table_id.clone(),
                    param_id: param_id.to_string(),
                });
            }

            if policy.require_display_name_for_mapped_slot && slot.display_names.is_empty() {
                return Err(AaxPageTableError::MissingDisplayName {
                    table_id: table.table_id.clone(),
                    page_index: page.page_index,
                    slot_index: slot.slot_index,
                    param_id: param_id.to_string(),
                });
            }

            validate_display_name_entries(
                &table.table_id,
                page.page_index,
                slot.slot_index,
                table.surface_kind,
                &slot.display_names,
            )?;

            mapped_in_page += 1;
            report.unique_mapped_params.insert(param_id.to_string());
            let counter = report
                .per_param_occurrences
                .entry(param_id.to_string())
                .or_insert(0);
            *counter += 1;
        }

        report.page_count += 1;
        report.total_slot_capacity += table.page_size;
        report.mapped_slot_count += mapped_in_page;
        report.empty_slot_count += table.page_size.saturating_sub(mapped_in_page);
    }

    if policy.page_index_policy == PageIndexPolicy::RequireContiguousFromZero {
        page_indices.sort_unstable();
        for (expected, actual) in page_indices.into_iter().enumerate() {
            let expected_u32 = expected as u32;
            if actual != expected_u32 {
                return Err(AaxPageTableError::NonContiguousPageIndex {
                    table_id: table.table_id.clone(),
                    expected: expected_u32,
                    actual,
                });
            }
        }
    }

    let surface_key = table.surface_kind.canonical_type_attr().to_string();
    let surface_entry = report.per_surface_counts.entry(surface_key).or_insert(0);
    *surface_entry += 1;
    report.table_count += 1;
    Ok(())
}

pub fn validate_page_table(
    table: &PageTableDefinition,
    policy: &ValidationPolicy,
) -> Result<ValidationReport, AaxPageTableError> {
    let mut report = ValidationReport {
        table_count: 0,
        page_count: 0,
        total_slot_capacity: 0,
        mapped_slot_count: 0,
        empty_slot_count: 0,
        unique_mapped_params: BTreeSet::new(),
        unmapped_registered_params: BTreeSet::new(),
        per_surface_counts: BTreeMap::new(),
        per_param_occurrences: BTreeMap::new(),
        occupancy_basis_points: 0,
    };
    validate_single_table(table, policy, &mut report)?;
    finalize_report(&mut report, policy);
    Ok(report)
}

pub fn validate_page_table_collection(
    tables: &[PageTableDefinition],
    policy: &ValidationPolicy,
) -> Result<ValidationReport, AaxPageTableError> {
    if tables.is_empty() {
        return Err(AaxPageTableError::EmptyTableList);
    }
    let mut report = ValidationReport {
        table_count: 0,
        page_count: 0,
        total_slot_capacity: 0,
        mapped_slot_count: 0,
        empty_slot_count: 0,
        unique_mapped_params: BTreeSet::new(),
        unmapped_registered_params: BTreeSet::new(),
        per_surface_counts: BTreeMap::new(),
        per_param_occurrences: BTreeMap::new(),
        occupancy_basis_points: 0,
    };
    let mut seen_tables = BTreeSet::new();
    for table in tables {
        if !seen_tables.insert(table.table_id.as_str()) {
            return Err(AaxPageTableError::DuplicateTableId {
                table_id: table.table_id.clone(),
            });
        }
        validate_single_table(table, policy, &mut report)?;
    }
    finalize_report(&mut report, policy);
    Ok(report)
}

fn finalize_report(report: &mut ValidationReport, policy: &ValidationPolicy) {
    report.occupancy_basis_points =
        compute_occupancy_basis_points(report.mapped_slot_count, report.total_slot_capacity);
    for param in &policy.registered_params {
        if !report.unique_mapped_params.contains(param) {
            report.unmapped_registered_params.insert(param.clone());
        }
    }
}

pub fn render_page_table_xml(
    tables: &[PageTableDefinition],
    policy: &ValidationPolicy,
) -> Result<String, AaxPageTableError> {
    let _report = validate_page_table_collection(tables, policy)?;
    let mut xml = String::new();
    xml.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    xml.push_str("<PTTextEditPageTables>\n");
    for table in tables {
        xml.push_str(&format!(
            "  <PageTable id=\"{}\" type=\"{}\" pgsz=\"{}\" section=\"{}\">\n",
            escape_xml_text(&table.table_id),
            escape_xml_text(table.surface_kind.canonical_type_attr()),
            table.page_size,
            escape_xml_text(&table.section_name)
        ));
        let mut sorted_pages: Vec<&PageDefinition> = table.pages.iter().collect();
        sorted_pages.sort_by_key(|p| p.page_index);
        for page in sorted_pages {
            if let Some(name) = &page.page_name {
                xml.push_str(&format!(
                    "    <Page index=\"{}\" name=\"{}\">\n",
                    page.page_index,
                    escape_xml_text(name)
                ));
            } else {
                xml.push_str(&format!("    <Page index=\"{}\">\n", page.page_index));
            }
            let mut sorted_slots: Vec<&ParameterSlotMapping> = page.slots.iter().collect();
            sorted_slots.sort_by_key(|s| s.slot_index);
            for slot in sorted_slots {
                if let Some(param_id) = &slot.param_id {
                    xml.push_str(&format!(
                        "      <Control slot=\"{}\" kind=\"{}\" paramId=\"{}\">\n",
                        slot.slot_index,
                        slot.control_kind.as_xml_label(),
                        escape_xml_text(param_id)
                    ));
                    let mut sorted_names: Vec<&DisplayNameEntry> =
                        slot.display_names.iter().collect();
                    sorted_names.sort_by_key(|n| n.max_chars);
                    for name in sorted_names {
                        xml.push_str(&format!(
                            "        <Name maxChars=\"{}\">{}</Name>\n",
                            name.max_chars,
                            escape_xml_text(&name.text)
                        ));
                    }
                    xml.push_str("      </Control>\n");
                } else {
                    xml.push_str(&format!(
                        "      <Control slot=\"{}\" kind=\"{}\"/>\n",
                        slot.slot_index,
                        slot.control_kind.as_xml_label()
                    ));
                }
            }
            xml.push_str("    </Page>\n");
        }
        xml.push_str("  </PageTable>\n");
    }
    xml.push_str("</PTTextEditPageTables>\n");
    Ok(xml)
}

#[cfg(test)]
mod tests;
