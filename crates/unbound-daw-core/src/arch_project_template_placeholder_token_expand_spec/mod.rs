use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const FNV1A64_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV1A64_PRIME: u64 = 0x100000001b3;
const MAX_ALLOWED_RECURSION_DEPTH: usize = 16;
const MAX_ALLOWED_INPUT_BYTES: usize = 65_536;
const MAX_ALLOWED_OUTPUT_BYTES: usize = 262_144;
const MAX_ALLOWED_TOKENS_PER_TEMPLATE: usize = 512;
const MAX_ALLOWED_FILTERS_PER_TOKEN: usize = 16;
const MAX_ALLOWED_PAD_WIDTH: usize = 32;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum TokenSyntaxDialect {
    DoubleBrace,
    DollarBrace,
    AnglePercent,
}

impl TokenSyntaxDialect {
    pub fn delimiters(self) -> (&'static str, &'static str) {
        match self {
            Self::DoubleBrace => ("{{", "}}"),
            Self::DollarBrace => ("${", "}"),
            Self::AnglePercent => ("<%", "%>"),
        }
    }

    pub fn code_name(self) -> &'static str {
        match self {
            Self::DoubleBrace => "double_brace",
            Self::DollarBrace => "dollar_brace",
            Self::AnglePercent => "angle_percent",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum TokenNamespace {
    Project,
    DateTime,
    Track,
    Stem,
    Take,
    Environment,
    Custom,
}

impl TokenNamespace {
    pub fn prefix(self) -> &'static str {
        match self {
            Self::Project => "project",
            Self::DateTime => "datetime",
            Self::Track => "track",
            Self::Stem => "stem",
            Self::Take => "take",
            Self::Environment => "env",
            Self::Custom => "custom",
        }
    }

    pub fn from_key(key: &str) -> Self {
        let head = match key.split('.').next() {
            Some(seg) => seg,
            None => "",
        };
        match head {
            "project" => Self::Project,
            "date" | "time" | "datetime" => Self::DateTime,
            "track" => Self::Track,
            "stem" => Self::Stem,
            "take" => Self::Take,
            "env" => Self::Environment,
            _ => Self::Custom,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum TokenValueType {
    Text,
    Integer,
    Decimal,
    Identifier,
    PathSegment,
    DateStamp,
}

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum TokenFilter {
    Trim,
    Lower,
    Upper,
    TitleCase,
    Slug,
    SnakeCase,
    FilenameSafe,
    PadZero(usize),
    MaxLen(usize),
    Prefix(String),
    Suffix(String),
    DefaultIfEmpty(String),
}

impl TokenFilter {
    pub fn canonical_name(&self) -> String {
        match self {
            Self::Trim => String::from("trim"),
            Self::Lower => String::from("lower"),
            Self::Upper => String::from("upper"),
            Self::TitleCase => String::from("title"),
            Self::Slug => String::from("slug"),
            Self::SnakeCase => String::from("snake"),
            Self::FilenameSafe => String::from("filename_safe"),
            Self::PadZero(width) => format!("pad_zero:{width}"),
            Self::MaxLen(limit) => format!("max_len:{limit}"),
            Self::Prefix(val) => format!("prefix:{val}"),
            Self::Suffix(val) => format!("suffix:{val}"),
            Self::DefaultIfEmpty(val) => format!("default_if_empty:{val}"),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum EscapeMode {
    None,
    FilenameComponent,
    RelativePath,
    JsonString,
}

impl EscapeMode {
    pub fn code_name(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::FilenameComponent => "filename_component",
            Self::RelativePath => "relative_path",
            Self::JsonString => "json_string",
        }
    }
}

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum MissingTokenPolicy {
    Error,
    UseDefaultOrError,
    KeepLiteral,
    ReplaceWithEmpty,
    ReplaceWithMarker(String),
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum ContextLayer {
    SystemDefault,
    TemplateDefault,
    ProjectMeta,
    TrackScope,
    UserOverride,
}

impl ContextLayer {
    pub fn all_in_precedence_order() -> [Self; 5] {
        [
            Self::SystemDefault,
            Self::TemplateDefault,
            Self::ProjectMeta,
            Self::TrackScope,
            Self::UserOverride,
        ]
    }

    pub fn code_name(self) -> &'static str {
        match self {
            Self::SystemDefault => "system_default",
            Self::TemplateDefault => "template_default",
            Self::ProjectMeta => "project_meta",
            Self::TrackScope => "track_scope",
            Self::UserOverride => "user_override",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct ByteSpan {
    pub start: usize,
    pub end: usize,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct TokenExpression {
    pub key: String,
    pub fallback: Option<String>,
    pub filters: Vec<TokenFilter>,
    pub raw_text: String,
    pub span: ByteSpan,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum TemplateNode {
    Literal { text: String, span: ByteSpan },
    Token(TokenExpression),
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ParsedTemplate {
    pub dialect: TokenSyntaxDialect,
    pub source_len: usize,
    pub nodes: Vec<TemplateNode>,
    pub token_count: usize,
    pub referenced_keys: BTreeSet<String>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ExpansionPolicy {
    pub dialect: TokenSyntaxDialect,
    pub missing_policy: MissingTokenPolicy,
    pub escape_mode: EscapeMode,
    pub allow_recursive_expansion: bool,
    pub max_recursion_depth: usize,
    pub max_input_bytes: usize,
    pub max_output_bytes: usize,
    pub max_tokens_per_template: usize,
    pub max_filters_per_token: usize,
    pub enforce_schema_whitelist: bool,
    pub block_path_traversal: bool,
    pub preserve_escaped_delimiters: bool,
}

impl ExpansionPolicy {
    pub fn project_title_default() -> Self {
        Self {
            dialect: TokenSyntaxDialect::DoubleBrace,
            missing_policy: MissingTokenPolicy::UseDefaultOrError,
            escape_mode: EscapeMode::None,
            allow_recursive_expansion: true,
            max_recursion_depth: 4,
            max_input_bytes: 8_192,
            max_output_bytes: 16_384,
            max_tokens_per_template: 128,
            max_filters_per_token: 8,
            enforce_schema_whitelist: false,
            block_path_traversal: false,
            preserve_escaped_delimiters: true,
        }
    }

    pub fn export_filename_strict() -> Self {
        Self {
            dialect: TokenSyntaxDialect::DoubleBrace,
            missing_policy: MissingTokenPolicy::UseDefaultOrError,
            escape_mode: EscapeMode::FilenameComponent,
            allow_recursive_expansion: true,
            max_recursion_depth: 4,
            max_input_bytes: 4_096,
            max_output_bytes: 255,
            max_tokens_per_template: 64,
            max_filters_per_token: 8,
            enforce_schema_whitelist: true,
            block_path_traversal: true,
            preserve_escaped_delimiters: true,
        }
    }

    pub fn relative_path_strict() -> Self {
        Self {
            dialect: TokenSyntaxDialect::DoubleBrace,
            missing_policy: MissingTokenPolicy::Error,
            escape_mode: EscapeMode::RelativePath,
            allow_recursive_expansion: true,
            max_recursion_depth: 4,
            max_input_bytes: 4_096,
            max_output_bytes: 1_024,
            max_tokens_per_template: 64,
            max_filters_per_token: 8,
            enforce_schema_whitelist: true,
            block_path_traversal: true,
            preserve_escaped_delimiters: true,
        }
    }

    pub fn validate(&self) -> Result<(), TokenExpandError> {
        if self.max_recursion_depth == 0 || self.max_recursion_depth > MAX_ALLOWED_RECURSION_DEPTH {
            return Err(TokenExpandError::InvalidPolicy {
                field: String::from("max_recursion_depth"),
                detail: format!(
                    "最大递归深度必须位于 1..={MAX_ALLOWED_RECURSION_DEPTH}，当前为 {}",
                    self.max_recursion_depth
                ),
            });
        }
        if self.max_input_bytes == 0 || self.max_input_bytes > MAX_ALLOWED_INPUT_BYTES {
            return Err(TokenExpandError::InvalidPolicy {
                field: String::from("max_input_bytes"),
                detail: format!(
                    "最大输入字节数必须位于 1..={MAX_ALLOWED_INPUT_BYTES}，当前为 {}",
                    self.max_input_bytes
                ),
            });
        }
        if self.max_output_bytes == 0 || self.max_output_bytes > MAX_ALLOWED_OUTPUT_BYTES {
            return Err(TokenExpandError::InvalidPolicy {
                field: String::from("max_output_bytes"),
                detail: format!(
                    "最大输出字节数必须位于 1..={MAX_ALLOWED_OUTPUT_BYTES}，当前为 {}",
                    self.max_output_bytes
                ),
            });
        }
        if self.max_tokens_per_template == 0
            || self.max_tokens_per_template > MAX_ALLOWED_TOKENS_PER_TEMPLATE
        {
            return Err(TokenExpandError::InvalidPolicy {
                field: String::from("max_tokens_per_template"),
                detail: format!(
                    "单模板最大令牌数必须位于 1..={MAX_ALLOWED_TOKENS_PER_TEMPLATE}，当前为 {}",
                    self.max_tokens_per_template
                ),
            });
        }
        if self.max_filters_per_token == 0
            || self.max_filters_per_token > MAX_ALLOWED_FILTERS_PER_TOKEN
        {
            return Err(TokenExpandError::InvalidPolicy {
                field: String::from("max_filters_per_token"),
                detail: format!(
                    "单令牌最大过滤器数必须位于 1..={MAX_ALLOWED_FILTERS_PER_TOKEN}，当前为 {}",
                    self.max_filters_per_token
                ),
            });
        }
        Ok(())
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct TokenDefinition {
    pub key: String,
    pub namespace: TokenNamespace,
    pub value_type: TokenValueType,
    pub required: bool,
    pub default_value: Option<String>,
    pub allowed_values: BTreeSet<String>,
    pub max_len: Option<usize>,
    pub description_zh: String,
}

impl TokenDefinition {
    pub fn new(
        key: impl Into<String>,
        value_type: TokenValueType,
        required: bool,
        description_zh: impl Into<String>,
    ) -> Self {
        let key_str = key.into();
        let namespace = TokenNamespace::from_key(&key_str);
        Self {
            key: key_str,
            namespace,
            value_type,
            required,
            default_value: None,
            allowed_values: BTreeSet::new(),
            max_len: None,
            description_zh: description_zh.into(),
        }
    }

    pub fn with_default(mut self, value: impl Into<String>) -> Self {
        self.default_value = Some(value.into());
        self
    }

    pub fn with_max_len(mut self, max_len: usize) -> Self {
        self.max_len = Some(max_len);
        self
    }

    pub fn with_allowed_values(mut self, values: &[&str]) -> Self {
        for item in values {
            self.allowed_values.insert(String::from(*item));
        }
        self
    }
}

#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct TokenSchema {
    definitions: BTreeMap<String, TokenDefinition>,
}

impl TokenSchema {
    pub fn new() -> Self {
        Self {
            definitions: BTreeMap::new(),
        }
    }

    pub fn daw_standard_schema() -> Self {
        let mut schema = Self::new();
        let items = vec![
            TokenDefinition::new("project.name", TokenValueType::Text, true, "工程名称")
                .with_max_len(128),
            TokenDefinition::new(
                "project.slug",
                TokenValueType::Identifier,
                false,
                "工程标识符",
            )
            .with_default("untitled_project")
            .with_max_len(64),
            TokenDefinition::new(
                "project.client",
                TokenValueType::Text,
                false,
                "客户或项目方名称",
            )
            .with_default("Internal")
            .with_max_len(64),
            TokenDefinition::new(
                "project.author",
                TokenValueType::Text,
                false,
                "制作人或作者",
            )
            .with_default("Unbound")
            .with_max_len(64),
            TokenDefinition::new(
                "project.bpm",
                TokenValueType::Decimal,
                false,
                "工程速度 BPM",
            )
            .with_default("120.00"),
            TokenDefinition::new(
                "project.sample_rate",
                TokenValueType::Integer,
                false,
                "采样率 Hz",
            )
            .with_default("48000")
            .with_allowed_values(&["44100", "48000", "88200", "96000", "176400", "192000"]),
            TokenDefinition::new(
                "project.bit_depth",
                TokenValueType::Integer,
                false,
                "位深 Bit",
            )
            .with_default("24")
            .with_allowed_values(&["16", "24", "32"]),
            TokenDefinition::new(
                "project.time_signature",
                TokenValueType::Text,
                false,
                "拍号",
            )
            .with_default("4-4"),
            TokenDefinition::new("project.key", TokenValueType::Text, false, "调性")
                .with_default("C_Major"),
            TokenDefinition::new("date.yyyy", TokenValueType::Integer, false, "四位年份")
                .with_default("2027"),
            TokenDefinition::new("date.mm", TokenValueType::Integer, false, "两位月份")
                .with_default("01"),
            TokenDefinition::new("date.dd", TokenValueType::Integer, false, "两位日期")
                .with_default("01"),
            TokenDefinition::new(
                "date.ymd",
                TokenValueType::DateStamp,
                false,
                "标准日期 YYYY-MM-DD",
            )
            .with_default("2027-01-01"),
            TokenDefinition::new(
                "date.compact",
                TokenValueType::Integer,
                false,
                "紧凑日期 YYYYMMDD",
            )
            .with_default("20270101"),
            TokenDefinition::new("time.hh", TokenValueType::Integer, false, "两位小时")
                .with_default("00"),
            TokenDefinition::new("time.mi", TokenValueType::Integer, false, "两位分钟")
                .with_default("00"),
            TokenDefinition::new("time.ss", TokenValueType::Integer, false, "两位秒数")
                .with_default("00"),
            TokenDefinition::new("time.hms", TokenValueType::Text, false, "紧凑时间 HHMMSS")
                .with_default("000000"),
            TokenDefinition::new("track.name", TokenValueType::Text, false, "轨道名称")
                .with_default("Track"),
            TokenDefinition::new("track.index", TokenValueType::Integer, false, "轨道序号")
                .with_default("1"),
            TokenDefinition::new(
                "track.role",
                TokenValueType::Identifier,
                false,
                "轨道角色分类",
            )
            .with_default("audio")
            .with_allowed_values(&[
                "audio",
                "midi",
                "instrument",
                "bus",
                "aux",
                "vca",
                "master",
            ]),
            TokenDefinition::new(
                "track.group",
                TokenValueType::PathSegment,
                false,
                "轨道编组名称",
            )
            .with_default("Main"),
            TokenDefinition::new(
                "stem.name",
                TokenValueType::PathSegment,
                false,
                "分轨导出名称",
            )
            .with_default("FullMix"),
            TokenDefinition::new(
                "stem.version",
                TokenValueType::Identifier,
                false,
                "导出版本号",
            )
            .with_default("v01"),
            TokenDefinition::new(
                "stem.format",
                TokenValueType::Identifier,
                false,
                "导出封装格式",
            )
            .with_default("wav")
            .with_allowed_values(&["wav", "flac", "aiff", "mp3", "ogg", "ogg_opus"]),
            TokenDefinition::new(
                "take.number",
                TokenValueType::Integer,
                false,
                "录制轨次编号",
            )
            .with_default("1"),
            TokenDefinition::new("take.label", TokenValueType::Text, false, "轨次标签")
                .with_default("Main"),
            TokenDefinition::new("env.studio", TokenValueType::Text, false, "录音棚名称")
                .with_default("StudioA"),
            TokenDefinition::new("env.operator", TokenValueType::Text, false, "操作工程师")
                .with_default("Engineer"),
        ];
        for def in items {
            let _ = schema.register(def);
        }
        schema
    }

    pub fn register(&mut self, def: TokenDefinition) -> Result<(), TokenExpandError> {
        validate_token_key(&def.key)?;
        if def.description_zh.trim().is_empty() {
            return Err(TokenExpandError::InvalidSchemaDefinition {
                key: def.key,
                detail: String::from("令牌中文说明不能为空"),
            });
        }
        if let Some(limit) = def.max_len
            && limit == 0
        {
            return Err(TokenExpandError::InvalidSchemaDefinition {
                key: def.key,
                detail: String::from("令牌最大长度不能为 0"),
            });
        }
        if let Some(ref default_val) = def.default_value {
            validate_value_against_definition(&def, default_val)?;
        }
        self.definitions.insert(def.key.clone(), def);
        Ok(())
    }

    pub fn get(&self, key: &str) -> Option<&TokenDefinition> {
        self.definitions.get(key)
    }

    pub fn definitions(&self) -> &BTreeMap<String, TokenDefinition> {
        &self.definitions
    }

    pub fn validate_context(&self, ctx: &TokenContext) -> Result<(), TokenExpandError> {
        for (key, def) in &self.definitions {
            match ctx.resolve_with_layer(key) {
                Some((_, val)) => {
                    validate_value_against_definition(def, val)?;
                }
                None => {
                    if def.required && def.default_value.is_none() {
                        return Err(TokenExpandError::MissingRequiredToken { key: key.clone() });
                    }
                }
            }
        }
        Ok(())
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct CalendarTimestamp {
    pub year: u16,
    pub month: u8,
    pub day: u8,
    pub hour: u8,
    pub minute: u8,
    pub second: u8,
}

impl CalendarTimestamp {
    pub fn new(
        year: u16,
        month: u8,
        day: u8,
        hour: u8,
        minute: u8,
        second: u8,
    ) -> Result<Self, TokenExpandError> {
        if !(1970..=9999).contains(&year) {
            return Err(TokenExpandError::InvalidTimestamp {
                detail: format!("年份超出有效范围 1970..=9999：{year}"),
            });
        }
        if !(1..=12).contains(&month) {
            return Err(TokenExpandError::InvalidTimestamp {
                detail: format!("月份超出有效范围 1..=12：{month}"),
            });
        }
        let max_day = days_in_month(year, month);
        if day == 0 || day > max_day {
            return Err(TokenExpandError::InvalidTimestamp {
                detail: format!("{year} 年 {month} 月日期超出有效范围 1..={max_day}：{day}"),
            });
        }
        if hour > 23 {
            return Err(TokenExpandError::InvalidTimestamp {
                detail: format!("小时超出有效范围 0..=23：{hour}"),
            });
        }
        if minute > 59 {
            return Err(TokenExpandError::InvalidTimestamp {
                detail: format!("分钟超出有效范围 0..=59：{minute}"),
            });
        }
        if second > 59 {
            return Err(TokenExpandError::InvalidTimestamp {
                detail: format!("秒数超出有效范围 0..=59：{second}"),
            });
        }
        Ok(Self {
            year,
            month,
            day,
            hour,
            minute,
            second,
        })
    }

    pub fn format_ymd(self) -> String {
        format!("{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }

    pub fn format_compact_date(self) -> String {
        format!("{:04}{:02}{:02}", self.year, self.month, self.day)
    }

    pub fn format_compact_hms(self) -> String {
        format!("{:02}{:02}{:02}", self.hour, self.minute, self.second)
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ProjectSeedMeta {
    pub project_name: String,
    pub client: String,
    pub author: String,
    pub bpm_hundredths: u32,
    pub sample_rate_hz: u32,
    pub bit_depth: u8,
    pub time_sig_num: u8,
    pub time_sig_den: u8,
    pub musical_key: String,
    pub studio_name: String,
}

impl ProjectSeedMeta {
    pub fn validate(&self) -> Result<(), TokenExpandError> {
        if self.project_name.trim().is_empty() {
            return Err(TokenExpandError::InvalidProjectSeed {
                detail: String::from("工程名称不能为空"),
            });
        }
        if !(2000..=99900).contains(&self.bpm_hundredths) {
            return Err(TokenExpandError::InvalidProjectSeed {
                detail: format!(
                    "速度百分之一拍数值超出 2000..=99900 范围：{}",
                    self.bpm_hundredths
                ),
            });
        }
        if !matches!(
            self.sample_rate_hz,
            44_100 | 48_000 | 88_200 | 96_000 | 176_400 | 192_000
        ) {
            return Err(TokenExpandError::InvalidProjectSeed {
                detail: format!("不支持的标准采样率：{} Hz", self.sample_rate_hz),
            });
        }
        if !matches!(self.bit_depth, 16 | 24 | 32) {
            return Err(TokenExpandError::InvalidProjectSeed {
                detail: format!("不支持的标准位深：{} bit", self.bit_depth),
            });
        }
        if self.time_sig_num == 0 || !matches!(self.time_sig_den, 1 | 2 | 4 | 8 | 16 | 32) {
            return Err(TokenExpandError::InvalidProjectSeed {
                detail: format!("非法拍号：{}/{}", self.time_sig_num, self.time_sig_den),
            });
        }
        Ok(())
    }
}

#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct TokenContext {
    layers: BTreeMap<ContextLayer, BTreeMap<String, String>>,
}

impl TokenContext {
    pub fn new() -> Self {
        Self {
            layers: BTreeMap::new(),
        }
    }

    pub fn set(
        &mut self,
        layer: ContextLayer,
        key: impl Into<String>,
        value: impl Into<String>,
    ) -> Result<(), TokenExpandError> {
        let key_str = key.into();
        validate_token_key(&key_str)?;
        self.layers
            .entry(layer)
            .or_default()
            .insert(key_str, value.into());
        Ok(())
    }

    pub fn apply_timestamp(
        &mut self,
        layer: ContextLayer,
        ts: CalendarTimestamp,
    ) -> Result<(), TokenExpandError> {
        self.set(layer, "date.yyyy", format!("{:04}", ts.year))?;
        self.set(layer, "date.mm", format!("{:02}", ts.month))?;
        self.set(layer, "date.dd", format!("{:02}", ts.day))?;
        self.set(layer, "date.ymd", ts.format_ymd())?;
        self.set(layer, "date.compact", ts.format_compact_date())?;
        self.set(layer, "time.hh", format!("{:02}", ts.hour))?;
        self.set(layer, "time.mi", format!("{:02}", ts.minute))?;
        self.set(layer, "time.ss", format!("{:02}", ts.second))?;
        self.set(layer, "time.hms", ts.format_compact_hms())?;
        Ok(())
    }

    pub fn apply_project_seed(
        &mut self,
        layer: ContextLayer,
        seed: &ProjectSeedMeta,
    ) -> Result<(), TokenExpandError> {
        seed.validate()?;
        let bpm_whole = seed.bpm_hundredths / 100;
        let bpm_frac = seed.bpm_hundredths % 100;
        let slug = apply_slug(&seed.project_name);
        self.set(layer, "project.name", seed.project_name.clone())?;
        self.set(
            layer,
            "project.slug",
            if slug.is_empty() {
                String::from("project")
            } else {
                slug
            },
        )?;
        self.set(layer, "project.client", seed.client.clone())?;
        self.set(layer, "project.author", seed.author.clone())?;
        self.set(layer, "project.bpm", format!("{bpm_whole}.{bpm_frac:02}"))?;
        self.set(
            layer,
            "project.sample_rate",
            seed.sample_rate_hz.to_string(),
        )?;
        self.set(layer, "project.bit_depth", seed.bit_depth.to_string())?;
        self.set(
            layer,
            "project.time_signature",
            format!("{}-{}", seed.time_sig_num, seed.time_sig_den),
        )?;
        self.set(layer, "project.key", seed.musical_key.clone())?;
        self.set(layer, "env.studio", seed.studio_name.clone())?;
        Ok(())
    }

    pub fn resolve_with_layer(&self, key: &str) -> Option<(ContextLayer, &str)> {
        let order = ContextLayer::all_in_precedence_order();
        for layer in order.into_iter().rev() {
            if let Some(table) = self.layers.get(&layer)
                && let Some(val) = table.get(key)
            {
                return Some((layer, val.as_str()));
            }
        }
        None
    }

    pub fn effective_snapshot(&self) -> BTreeMap<String, String> {
        let mut merged = BTreeMap::new();
        for layer in ContextLayer::all_in_precedence_order() {
            if let Some(table) = self.layers.get(&layer) {
                for (k, v) in table {
                    merged.insert(k.clone(), v.clone());
                }
            }
        }
        merged
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum ResolutionSource {
    Context(ContextLayer),
    InlineFallback,
    SchemaDefault,
    MissingKeptLiteral,
    MissingReplacedEmpty,
    MissingReplacedMarker,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct TokenResolutionTrace {
    pub key: String,
    pub source: ResolutionSource,
    pub raw_value: String,
    pub filtered_value: String,
    pub final_value: String,
    pub recursion_depth: usize,
    pub span: ByteSpan,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ExpansionWarning {
    pub code: String,
    pub message_zh: String,
    pub key: Option<String>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ExpansionResult {
    pub expanded: String,
    pub trace: Vec<TokenResolutionTrace>,
    pub referenced_keys: BTreeSet<String>,
    pub missing_keys: BTreeSet<String>,
    pub warnings: Vec<ExpansionWarning>,
    pub max_depth_reached: usize,
    pub fingerprint_fnv1a64: u64,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum ScaffoldEntryKind {
    ProjectTitle,
    DirectoryPath,
    FilePath,
    TrackName,
    BusName,
    StemFileName,
    MetadataField,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ScaffoldEntrySpec {
    pub entry_id: String,
    pub kind: ScaffoldEntryKind,
    pub template: String,
    pub overrides: BTreeMap<String, String>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ExpandedScaffoldEntry {
    pub entry_id: String,
    pub kind: ScaffoldEntryKind,
    pub expanded: String,
    pub normalized_collision_key: String,
    pub missing_keys: BTreeSet<String>,
    pub warnings: Vec<ExpansionWarning>,
    pub fingerprint_fnv1a64: u64,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ScaffoldBatchResult {
    pub entries: Vec<ExpandedScaffoldEntry>,
    pub total_tokens_resolved: usize,
    pub total_warnings: usize,
    pub batch_fingerprint_fnv1a64: u64,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct TemplateAuditIssue {
    pub severity_error: bool,
    pub code: String,
    pub key: Option<String>,
    pub message_zh: String,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct TemplateAuditReport {
    pub is_ready: bool,
    pub referenced_keys: BTreeSet<String>,
    pub missing_required_keys: BTreeSet<String>,
    pub unknown_keys: BTreeSet<String>,
    pub issues: Vec<TemplateAuditIssue>,
    pub fingerprint_fnv1a64: u64,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum TokenExpandError {
    InvalidPolicy {
        field: String,
        detail: String,
    },
    InvalidSchemaDefinition {
        key: String,
        detail: String,
    },
    InvalidTokenKey {
        key: String,
        detail: String,
    },
    InvalidTimestamp {
        detail: String,
    },
    InvalidProjectSeed {
        detail: String,
    },
    InputTooLarge {
        actual_bytes: usize,
        limit_bytes: usize,
    },
    OutputBudgetExceeded {
        actual_bytes: usize,
        limit_bytes: usize,
    },
    TooManyTokens {
        actual_count: usize,
        limit_count: usize,
    },
    TooManyFilters {
        key: String,
        actual_count: usize,
        limit_count: usize,
    },
    UnclosedToken {
        offset: usize,
    },
    EmptyTokenExpression {
        offset: usize,
    },
    UnknownFilter {
        name: String,
        offset: usize,
    },
    InvalidFilterArgument {
        filter: String,
        argument: String,
        offset: usize,
    },
    UnregisteredToken {
        key: String,
    },
    MissingToken {
        key: String,
    },
    MissingRequiredToken {
        key: String,
    },
    SchemaValueViolation {
        key: String,
        detail: String,
    },
    CyclicTokenExpansion {
        cycle_path: Vec<String>,
    },
    RecursionDepthExceeded {
        key: String,
        max_depth: usize,
    },
    UnsafePathDetected {
        value: String,
        detail: String,
    },
    DuplicateScaffoldEntryId {
        entry_id: String,
    },
    ScaffoldPathCollision {
        first_entry_id: String,
        second_entry_id: String,
        colliding_path: String,
    },
}

impl TokenExpandError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::InvalidPolicy { field, detail } => {
                format!("展开策略配置无效（字段 {field}）：{detail}")
            }
            Self::InvalidSchemaDefinition { key, detail } => {
                format!("令牌模式定义无效（键 {key}）：{detail}")
            }
            Self::InvalidTokenKey { key, detail } => {
                format!("占位符令牌键名非法（{key}）：{detail}")
            }
            Self::InvalidTimestamp { detail } => {
                format!("日历时间戳无效：{detail}")
            }
            Self::InvalidProjectSeed { detail } => {
                format!("工程种子元数据无效：{detail}")
            }
            Self::InputTooLarge {
                actual_bytes,
                limit_bytes,
            } => {
                format!("模板输入长度超限：实际 {actual_bytes} 字节，上限 {limit_bytes} 字节")
            }
            Self::OutputBudgetExceeded {
                actual_bytes,
                limit_bytes,
            } => {
                format!(
                    "模板展开输出超出字节预算：实际 {actual_bytes} 字节，上限 {limit_bytes} 字节"
                )
            }
            Self::TooManyTokens {
                actual_count,
                limit_count,
            } => {
                format!("模板包含占位符令牌过多：实际 {actual_count} 个，上限 {limit_count} 个")
            }
            Self::TooManyFilters {
                key,
                actual_count,
                limit_count,
            } => {
                format!("令牌 {key} 过滤器链过长：实际 {actual_count} 个，上限 {limit_count} 个")
            }
            Self::UnclosedToken { offset } => {
                format!("字节偏移 {offset} 处存在未闭合的占位符令牌")
            }
            Self::EmptyTokenExpression { offset } => {
                format!("字节偏移 {offset} 处存在空的占位符令牌表达式")
            }
            Self::UnknownFilter { name, offset } => {
                format!("字节偏移 {offset} 处出现未知过滤器：{name}")
            }
            Self::InvalidFilterArgument {
                filter,
                argument,
                offset,
            } => {
                format!("字节偏移 {offset} 处过滤器 {filter} 参数无效：{argument}")
            }
            Self::UnregisteredToken { key } => {
                format!("白名单模式下拒绝未注册的占位符令牌：{key}")
            }
            Self::MissingToken { key } => {
                format!("缺少必需的占位符令牌值：{key}")
            }
            Self::MissingRequiredToken { key } => {
                format!("上下文缺少模式声明的必填令牌：{key}")
            }
            Self::SchemaValueViolation { key, detail } => {
                format!("令牌 {key} 的取值不符合模式约束：{detail}")
            }
            Self::CyclicTokenExpansion { cycle_path } => {
                format!("检测到占位符令牌循环展开：{}", cycle_path.join(" -> "))
            }
            Self::RecursionDepthExceeded { key, max_depth } => {
                format!("展开令牌 {key} 时超过最大递归深度上限（{max_depth}）")
            }
            Self::UnsafePathDetected { value, detail } => {
                format!("检测到不安全的路径展开结果（{value}）：{detail}")
            }
            Self::DuplicateScaffoldEntryId { entry_id } => {
                format!("工程脚手架条目标识重复：{entry_id}")
            }
            Self::ScaffoldPathCollision {
                first_entry_id,
                second_entry_id,
                colliding_path,
            } => {
                format!(
                    "工程脚手架展开后发生路径冲突：条目 {first_entry_id} 与 {second_entry_id} 均映射到 {colliding_path}"
                )
            }
        }
    }
}

impl fmt::Display for TokenExpandError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl Error for TokenExpandError {}

pub fn validate_token_key(key: &str) -> Result<(), TokenExpandError> {
    if key.is_empty() || key.len() > 96 {
        return Err(TokenExpandError::InvalidTokenKey {
            key: String::from(key),
            detail: String::from("键名长度必须位于 1..=96 字节"),
        });
    }
    if key.starts_with('.') || key.ends_with('.') || key.contains("..") {
        return Err(TokenExpandError::InvalidTokenKey {
            key: String::from(key),
            detail: String::from("键名不能以点号开头、结尾或包含连续点号"),
        });
    }
    for segment in key.split('.') {
        if segment.is_empty() {
            return Err(TokenExpandError::InvalidTokenKey {
                key: String::from(key),
                detail: String::from("键名分段不能为空"),
            });
        }
        let mut chars = segment.chars();
        let first = match chars.next() {
            Some(c) => c,
            None => {
                return Err(TokenExpandError::InvalidTokenKey {
                    key: String::from(key),
                    detail: String::from("键名分段首字符缺失"),
                });
            }
        };
        if !(first.is_ascii_lowercase() || first == '_') {
            return Err(TokenExpandError::InvalidTokenKey {
                key: String::from(key),
                detail: String::from("键名每个分段必须以小写 ASCII 字母或下划线开头"),
            });
        }
        for ch in chars {
            if !(ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '_') {
                return Err(TokenExpandError::InvalidTokenKey {
                    key: String::from(key),
                    detail: String::from("键名仅允许小写 ASCII 字母、数字、下划线与点号"),
                });
            }
        }
    }
    Ok(())
}

pub fn parse_template(
    input: &str,
    policy: &ExpansionPolicy,
) -> Result<ParsedTemplate, TokenExpandError> {
    policy.validate()?;
    if input.len() > policy.max_input_bytes {
        return Err(TokenExpandError::InputTooLarge {
            actual_bytes: input.len(),
            limit_bytes: policy.max_input_bytes,
        });
    }
    let (open_delim, close_delim) = policy.dialect.delimiters();
    let bytes = input.as_bytes();
    let mut cursor: usize = 0;
    let mut literal_buf = String::new();
    let mut literal_start: usize = 0;
    let mut nodes: Vec<TemplateNode> = Vec::new();
    let mut token_count: usize = 0;
    let mut referenced_keys = BTreeSet::new();

    while cursor < bytes.len() {
        let rest = &input[cursor..];
        if policy.preserve_escaped_delimiters
            && rest.starts_with('\\')
            && rest[1..].starts_with(open_delim)
        {
            if literal_buf.is_empty() {
                literal_start = cursor;
            }
            literal_buf.push_str(open_delim);
            cursor += 1 + open_delim.len();
            continue;
        }
        if rest.starts_with(open_delim) {
            if !literal_buf.is_empty() {
                let text = std::mem::take(&mut literal_buf);
                nodes.push(TemplateNode::Literal {
                    text,
                    span: ByteSpan {
                        start: literal_start,
                        end: cursor,
                    },
                });
            }
            let expr_body_start = cursor + open_delim.len();
            let after_open = &input[expr_body_start..];
            let close_rel = match after_open.find(close_delim) {
                Some(idx) => idx,
                None => return Err(TokenExpandError::UnclosedToken { offset: cursor }),
            };
            let expr_body_end = expr_body_start + close_rel;
            let token_end = expr_body_end + close_delim.len();
            let inner = &input[expr_body_start..expr_body_end];
            let expr = parse_token_expression(
                inner,
                &input[cursor..token_end],
                ByteSpan {
                    start: cursor,
                    end: token_end,
                },
                policy.max_filters_per_token,
            )?;
            token_count += 1;
            if token_count > policy.max_tokens_per_template {
                return Err(TokenExpandError::TooManyTokens {
                    actual_count: token_count,
                    limit_count: policy.max_tokens_per_template,
                });
            }
            referenced_keys.insert(expr.key.clone());
            nodes.push(TemplateNode::Token(expr));
            cursor = token_end;
            literal_start = cursor;
            continue;
        }
        let ch = match rest.chars().next() {
            Some(c) => c,
            None => break,
        };
        if literal_buf.is_empty() {
            literal_start = cursor;
        }
        literal_buf.push(ch);
        cursor += ch.len_utf8();
    }

    if !literal_buf.is_empty() {
        nodes.push(TemplateNode::Literal {
            text: literal_buf,
            span: ByteSpan {
                start: literal_start,
                end: input.len(),
            },
        });
    }

    Ok(ParsedTemplate {
        dialect: policy.dialect,
        source_len: input.len(),
        nodes,
        token_count,
        referenced_keys,
    })
}

pub fn expand_template(
    input: &str,
    ctx: &TokenContext,
    schema: Option<&TokenSchema>,
    policy: &ExpansionPolicy,
) -> Result<ExpansionResult, TokenExpandError> {
    let parsed = parse_template(input, policy)?;
    expand_parsed_template(&parsed, ctx, schema, policy)
}

pub fn expand_parsed_template(
    parsed: &ParsedTemplate,
    ctx: &TokenContext,
    schema: Option<&TokenSchema>,
    policy: &ExpansionPolicy,
) -> Result<ExpansionResult, TokenExpandError> {
    policy.validate()?;
    let mut stack: Vec<String> = Vec::new();
    let mut trace: Vec<TokenResolutionTrace> = Vec::new();
    let mut referenced_keys = BTreeSet::new();
    let mut missing_keys = BTreeSet::new();
    let mut warnings: Vec<ExpansionWarning> = Vec::new();
    let mut max_depth_reached: usize = 0;

    let expanded = expand_nodes_internal(
        &parsed.nodes,
        ctx,
        schema,
        policy,
        0,
        &mut stack,
        &mut trace,
        &mut referenced_keys,
        &mut missing_keys,
        &mut warnings,
        &mut max_depth_reached,
    )?;

    let final_output = finalize_output_escape(&expanded, policy)?;
    if final_output.len() > policy.max_output_bytes {
        return Err(TokenExpandError::OutputBudgetExceeded {
            actual_bytes: final_output.len(),
            limit_bytes: policy.max_output_bytes,
        });
    }

    let fingerprint = compute_expansion_fingerprint(&final_output, &trace, policy);
    Ok(ExpansionResult {
        expanded: final_output,
        trace,
        referenced_keys,
        missing_keys,
        warnings,
        max_depth_reached,
        fingerprint_fnv1a64: fingerprint,
    })
}

pub fn expand_project_scaffold(
    entries: &[ScaffoldEntrySpec],
    base_ctx: &TokenContext,
    schema: Option<&TokenSchema>,
    title_policy: &ExpansionPolicy,
    filename_policy: &ExpansionPolicy,
    path_policy: &ExpansionPolicy,
) -> Result<ScaffoldBatchResult, TokenExpandError> {
    title_policy.validate()?;
    filename_policy.validate()?;
    path_policy.validate()?;

    let mut seen_ids = BTreeSet::new();
    let mut path_owners: BTreeMap<String, String> = BTreeMap::new();
    let mut results: Vec<ExpandedScaffoldEntry> = Vec::with_capacity(entries.len());
    let mut total_tokens_resolved: usize = 0;
    let mut total_warnings: usize = 0;

    for entry in entries {
        if !seen_ids.insert(entry.entry_id.clone()) {
            return Err(TokenExpandError::DuplicateScaffoldEntryId {
                entry_id: entry.entry_id.clone(),
            });
        }
        let mut entry_ctx = base_ctx.clone();
        for (k, v) in &entry.overrides {
            entry_ctx.set(ContextLayer::TrackScope, k.clone(), v.clone())?;
        }
        let active_policy = match entry.kind {
            ScaffoldEntryKind::ProjectTitle
            | ScaffoldEntryKind::TrackName
            | ScaffoldEntryKind::BusName
            | ScaffoldEntryKind::MetadataField => title_policy,
            ScaffoldEntryKind::StemFileName => filename_policy,
            ScaffoldEntryKind::DirectoryPath | ScaffoldEntryKind::FilePath => path_policy,
        };
        let res = expand_template(&entry.template, &entry_ctx, schema, active_policy)?;
        total_tokens_resolved += res.trace.len();
        total_warnings += res.warnings.len();

        let collision_key = normalize_collision_key(entry.kind, &res.expanded);
        if matches!(
            entry.kind,
            ScaffoldEntryKind::DirectoryPath
                | ScaffoldEntryKind::FilePath
                | ScaffoldEntryKind::StemFileName
        ) {
            if let Some(first_id) = path_owners.get(&collision_key) {
                return Err(TokenExpandError::ScaffoldPathCollision {
                    first_entry_id: first_id.clone(),
                    second_entry_id: entry.entry_id.clone(),
                    colliding_path: res.expanded,
                });
            }
            path_owners.insert(collision_key.clone(), entry.entry_id.clone());
        }

        results.push(ExpandedScaffoldEntry {
            entry_id: entry.entry_id.clone(),
            kind: entry.kind,
            expanded: res.expanded,
            normalized_collision_key: collision_key,
            missing_keys: res.missing_keys,
            warnings: res.warnings,
            fingerprint_fnv1a64: res.fingerprint_fnv1a64,
        });
    }

    let mut hash = FNV1A64_OFFSET_BASIS;
    for item in &results {
        hash = fnv1a64_feed(hash, item.entry_id.as_bytes());
        hash = fnv1a64_feed(hash, &[0x1f]);
        hash = fnv1a64_feed(hash, item.expanded.as_bytes());
        hash = fnv1a64_feed(hash, &item.fingerprint_fnv1a64.to_le_bytes());
    }

    Ok(ScaffoldBatchResult {
        entries: results,
        total_tokens_resolved,
        total_warnings,
        batch_fingerprint_fnv1a64: hash,
    })
}

pub fn audit_template(
    input: &str,
    ctx: &TokenContext,
    schema: Option<&TokenSchema>,
    policy: &ExpansionPolicy,
) -> Result<TemplateAuditReport, TokenExpandError> {
    let parsed = parse_template(input, policy)?;
    let mut missing_required_keys = BTreeSet::new();
    let mut unknown_keys = BTreeSet::new();
    let mut issues: Vec<TemplateAuditIssue> = Vec::new();

    for node in &parsed.nodes {
        let expr = match node {
            TemplateNode::Literal { .. } => continue,
            TemplateNode::Token(expr) => expr,
        };
        if let Some(reg) = schema {
            match reg.get(&expr.key) {
                Some(def) => {
                    if let Some((_, val)) = ctx.resolve_with_layer(&expr.key) {
                        if let Err(err) = validate_value_against_definition(def, val) {
                            issues.push(TemplateAuditIssue {
                                severity_error: true,
                                code: String::from("schema_value_violation"),
                                key: Some(expr.key.clone()),
                                message_zh: err.message_zh(),
                            });
                        }
                    } else if expr.fallback.is_none() && def.default_value.is_none() {
                        if def.required
                            || matches!(
                                policy.missing_policy,
                                MissingTokenPolicy::Error | MissingTokenPolicy::UseDefaultOrError
                            )
                        {
                            missing_required_keys.insert(expr.key.clone());
                            issues.push(TemplateAuditIssue {
                                severity_error: true,
                                code: String::from("missing_token"),
                                key: Some(expr.key.clone()),
                                message_zh: format!(
                                    "模板引用的令牌 {} 缺少可用取值或默认值",
                                    expr.key
                                ),
                            });
                        } else {
                            issues.push(TemplateAuditIssue {
                                severity_error: false,
                                code: String::from("missing_optional_token"),
                                key: Some(expr.key.clone()),
                                message_zh: format!(
                                    "模板引用的可选令牌 {} 将按缺失策略回退处理",
                                    expr.key
                                ),
                            });
                        }
                    }
                }
                None => {
                    unknown_keys.insert(expr.key.clone());
                    issues.push(TemplateAuditIssue {
                        severity_error: policy.enforce_schema_whitelist,
                        code: String::from("unregistered_token"),
                        key: Some(expr.key.clone()),
                        message_zh: format!("模板引用了未在模式中注册的令牌：{}", expr.key),
                    });
                }
            }
        } else if ctx.resolve_with_layer(&expr.key).is_none() && expr.fallback.is_none() {
            let is_err = matches!(
                policy.missing_policy,
                MissingTokenPolicy::Error | MissingTokenPolicy::UseDefaultOrError
            );
            if is_err {
                missing_required_keys.insert(expr.key.clone());
            }
            issues.push(TemplateAuditIssue {
                severity_error: is_err,
                code: String::from("missing_token"),
                key: Some(expr.key.clone()),
                message_zh: format!("上下文中未提供令牌 {} 的取值", expr.key),
            });
        }
    }

    let is_ready = !issues.iter().any(|item| item.severity_error);
    let mut hash = FNV1A64_OFFSET_BASIS;
    hash = fnv1a64_feed(hash, input.as_bytes());
    hash = fnv1a64_feed(hash, &[u8::from(is_ready)]);
    for key in &parsed.referenced_keys {
        hash = fnv1a64_feed(hash, key.as_bytes());
        hash = fnv1a64_feed(hash, &[0x1e]);
    }
    for issue in &issues {
        hash = fnv1a64_feed(hash, issue.code.as_bytes());
        hash = fnv1a64_feed(hash, &[u8::from(issue.severity_error)]);
    }

    Ok(TemplateAuditReport {
        is_ready,
        referenced_keys: parsed.referenced_keys,
        missing_required_keys,
        unknown_keys,
        issues,
        fingerprint_fnv1a64: hash,
    })
}

pub fn sanitize_filename_component(raw: &str) -> String {
    let mut cleaned = String::with_capacity(raw.len());
    for ch in raw.chars() {
        if ch.is_control() || matches!(ch, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') {
            cleaned.push('_');
        } else {
            cleaned.push(ch);
        }
    }
    let trimmed = cleaned.trim().trim_end_matches(['.', ' ']);
    if trimmed.is_empty() {
        return String::from("_");
    }
    if is_windows_reserved_device_name(trimmed) {
        return format!("_{trimmed}");
    }
    String::from(trimmed)
}

pub fn escape_json_string(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() => {
                let code = c as u32;
                out.push_str(&format!("\\u{code:04x}"));
            }
            c => out.push(c),
        }
    }
    out
}

pub fn apply_token_filter(value: &str, filter: &TokenFilter) -> String {
    match filter {
        TokenFilter::Trim => String::from(value.trim()),
        TokenFilter::Lower => value.to_lowercase(),
        TokenFilter::Upper => value.to_uppercase(),
        TokenFilter::TitleCase => apply_title_case(value),
        TokenFilter::Slug => apply_slug(value),
        TokenFilter::SnakeCase => apply_snake_case(value),
        TokenFilter::FilenameSafe => sanitize_filename_component(value),
        TokenFilter::PadZero(width) => apply_pad_zero(value, *width),
        TokenFilter::MaxLen(limit) => truncate_chars(value, *limit),
        TokenFilter::Prefix(prefix) => format!("{prefix}{value}"),
        TokenFilter::Suffix(suffix) => format!("{value}{suffix}"),
        TokenFilter::DefaultIfEmpty(fallback) => {
            if value.trim().is_empty() {
                fallback.clone()
            } else {
                String::from(value)
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn expand_nodes_internal(
    nodes: &[TemplateNode],
    ctx: &TokenContext,
    schema: Option<&TokenSchema>,
    policy: &ExpansionPolicy,
    depth: usize,
    stack: &mut Vec<String>,
    trace: &mut Vec<TokenResolutionTrace>,
    referenced_keys: &mut BTreeSet<String>,
    missing_keys: &mut BTreeSet<String>,
    warnings: &mut Vec<ExpansionWarning>,
    max_depth_reached: &mut usize,
) -> Result<String, TokenExpandError> {
    if depth > *max_depth_reached {
        *max_depth_reached = depth;
    }
    let mut output = String::new();
    for node in nodes {
        match node {
            TemplateNode::Literal { text, .. } => {
                output.push_str(text);
                if output.len() > policy.max_output_bytes {
                    return Err(TokenExpandError::OutputBudgetExceeded {
                        actual_bytes: output.len(),
                        limit_bytes: policy.max_output_bytes,
                    });
                }
            }
            TemplateNode::Token(expr) => {
                referenced_keys.insert(expr.key.clone());
                let schema_def = match schema {
                    Some(reg) => {
                        let found = reg.get(&expr.key);
                        if found.is_none() && policy.enforce_schema_whitelist {
                            return Err(TokenExpandError::UnregisteredToken {
                                key: expr.key.clone(),
                            });
                        }
                        found
                    }
                    None => None,
                };

                let (source, raw_value) = resolve_token_raw(expr, ctx, schema_def, policy)?;
                if matches!(
                    source,
                    ResolutionSource::MissingKeptLiteral
                        | ResolutionSource::MissingReplacedEmpty
                        | ResolutionSource::MissingReplacedMarker
                ) {
                    missing_keys.insert(expr.key.clone());
                    warnings.push(ExpansionWarning {
                        code: String::from("missing_token_fallback"),
                        message_zh: format!("令牌 {} 未找到绑定值，已按缺失策略处理", expr.key),
                        key: Some(expr.key.clone()),
                    });
                }

                let mut resolved_value = raw_value.clone();
                if policy.allow_recursive_expansion
                    && !matches!(source, ResolutionSource::MissingKeptLiteral)
                {
                    let (open_delim, _) = policy.dialect.delimiters();
                    if resolved_value.contains(open_delim) {
                        if let Some(pos) = stack.iter().position(|item| item == &expr.key) {
                            let mut cycle: Vec<String> = stack[pos..].to_vec();
                            cycle.push(expr.key.clone());
                            return Err(TokenExpandError::CyclicTokenExpansion {
                                cycle_path: cycle,
                            });
                        }
                        let next_depth = depth + 1;
                        if next_depth > policy.max_recursion_depth {
                            return Err(TokenExpandError::RecursionDepthExceeded {
                                key: expr.key.clone(),
                                max_depth: policy.max_recursion_depth,
                            });
                        }
                        let nested = parse_template(&resolved_value, policy)?;
                        stack.push(expr.key.clone());
                        let expanded_nested = expand_nodes_internal(
                            &nested.nodes,
                            ctx,
                            schema,
                            policy,
                            next_depth,
                            stack,
                            trace,
                            referenced_keys,
                            missing_keys,
                            warnings,
                            max_depth_reached,
                        );
                        stack.pop();
                        resolved_value = expanded_nested?;
                    }
                }

                if let Some(def) = schema_def
                    && !matches!(
                        source,
                        ResolutionSource::MissingKeptLiteral
                            | ResolutionSource::MissingReplacedEmpty
                            | ResolutionSource::MissingReplacedMarker
                    )
                {
                    validate_value_against_definition(def, &resolved_value)?;
                }

                let mut filtered = resolved_value;
                for filter in &expr.filters {
                    filtered = apply_token_filter(&filtered, filter);
                }

                let final_value = escape_token_value(&filtered, policy)?;
                output.push_str(&final_value);
                if output.len() > policy.max_output_bytes {
                    return Err(TokenExpandError::OutputBudgetExceeded {
                        actual_bytes: output.len(),
                        limit_bytes: policy.max_output_bytes,
                    });
                }

                trace.push(TokenResolutionTrace {
                    key: expr.key.clone(),
                    source,
                    raw_value,
                    filtered_value: filtered,
                    final_value,
                    recursion_depth: depth,
                    span: expr.span,
                });
            }
        }
    }
    Ok(output)
}

fn resolve_token_raw(
    expr: &TokenExpression,
    ctx: &TokenContext,
    schema_def: Option<&TokenDefinition>,
    policy: &ExpansionPolicy,
) -> Result<(ResolutionSource, String), TokenExpandError> {
    if let Some((layer, val)) = ctx.resolve_with_layer(&expr.key) {
        return Ok((ResolutionSource::Context(layer), String::from(val)));
    }
    if let Some(ref inline_fb) = expr.fallback {
        return Ok((ResolutionSource::InlineFallback, inline_fb.clone()));
    }
    match &policy.missing_policy {
        MissingTokenPolicy::Error => Err(TokenExpandError::MissingToken {
            key: expr.key.clone(),
        }),
        MissingTokenPolicy::UseDefaultOrError => {
            if let Some(def) = schema_def
                && let Some(ref default_val) = def.default_value
            {
                return Ok((ResolutionSource::SchemaDefault, default_val.clone()));
            }
            Err(TokenExpandError::MissingToken {
                key: expr.key.clone(),
            })
        }
        MissingTokenPolicy::KeepLiteral => {
            Ok((ResolutionSource::MissingKeptLiteral, expr.raw_text.clone()))
        }
        MissingTokenPolicy::ReplaceWithEmpty => {
            Ok((ResolutionSource::MissingReplacedEmpty, String::new()))
        }
        MissingTokenPolicy::ReplaceWithMarker(marker) => {
            Ok((ResolutionSource::MissingReplacedMarker, marker.clone()))
        }
    }
}

fn parse_token_expression(
    inner: &str,
    raw_text: &str,
    span: ByteSpan,
    max_filters: usize,
) -> Result<TokenExpression, TokenExpandError> {
    let trimmed = inner.trim();
    if trimmed.is_empty() {
        return Err(TokenExpandError::EmptyTokenExpression { offset: span.start });
    }
    let parts: Vec<&str> = trimmed.split('|').collect();
    let head = parts[0].trim();
    if head.is_empty() {
        return Err(TokenExpandError::EmptyTokenExpression { offset: span.start });
    }

    let (key_part, fallback) = match head.split_once("??") {
        Some((k, fb)) => (k.trim(), Some(String::from(fb.trim()))),
        None => (head, None),
    };
    validate_token_key(key_part)?;

    let filter_slice = &parts[1..];
    if filter_slice.len() > max_filters {
        return Err(TokenExpandError::TooManyFilters {
            key: String::from(key_part),
            actual_count: filter_slice.len(),
            limit_count: max_filters,
        });
    }

    let mut filters = Vec::with_capacity(filter_slice.len());
    for raw_filter in filter_slice {
        let parsed_filter = parse_filter(raw_filter.trim(), span.start)?;
        filters.push(parsed_filter);
    }

    Ok(TokenExpression {
        key: String::from(key_part),
        fallback,
        filters,
        raw_text: String::from(raw_text),
        span,
    })
}

fn parse_filter(spec: &str, offset: usize) -> Result<TokenFilter, TokenExpandError> {
    if spec.is_empty() {
        return Err(TokenExpandError::UnknownFilter {
            name: String::new(),
            offset,
        });
    }
    let (name, arg) = match spec.split_once(':') {
        Some((n, a)) => (n.trim(), Some(a.trim())),
        None => (spec, None),
    };
    match name {
        "trim" => require_no_arg(name, arg, offset, TokenFilter::Trim),
        "lower" => require_no_arg(name, arg, offset, TokenFilter::Lower),
        "upper" => require_no_arg(name, arg, offset, TokenFilter::Upper),
        "title" => require_no_arg(name, arg, offset, TokenFilter::TitleCase),
        "slug" => require_no_arg(name, arg, offset, TokenFilter::Slug),
        "snake" => require_no_arg(name, arg, offset, TokenFilter::SnakeCase),
        "filename_safe" => require_no_arg(name, arg, offset, TokenFilter::FilenameSafe),
        "pad_zero" => {
            let raw_arg = match arg {
                Some(a) if !a.is_empty() => a,
                _ => {
                    return Err(TokenExpandError::InvalidFilterArgument {
                        filter: String::from(name),
                        argument: String::new(),
                        offset,
                    });
                }
            };
            let width = match raw_arg.parse::<usize>() {
                Ok(w) if w > 0 && w <= MAX_ALLOWED_PAD_WIDTH => w,
                _ => {
                    return Err(TokenExpandError::InvalidFilterArgument {
                        filter: String::from(name),
                        argument: String::from(raw_arg),
                        offset,
                    });
                }
            };
            Ok(TokenFilter::PadZero(width))
        }
        "max_len" => {
            let raw_arg = match arg {
                Some(a) if !a.is_empty() => a,
                _ => {
                    return Err(TokenExpandError::InvalidFilterArgument {
                        filter: String::from(name),
                        argument: String::new(),
                        offset,
                    });
                }
            };
            let limit = match raw_arg.parse::<usize>() {
                Ok(l) if l > 0 && l <= MAX_ALLOWED_OUTPUT_BYTES => l,
                _ => {
                    return Err(TokenExpandError::InvalidFilterArgument {
                        filter: String::from(name),
                        argument: String::from(raw_arg),
                        offset,
                    });
                }
            };
            Ok(TokenFilter::MaxLen(limit))
        }
        "prefix" => {
            let raw_arg = match arg {
                Some(a) => a,
                None => {
                    return Err(TokenExpandError::InvalidFilterArgument {
                        filter: String::from(name),
                        argument: String::new(),
                        offset,
                    });
                }
            };
            Ok(TokenFilter::Prefix(String::from(raw_arg)))
        }
        "suffix" => {
            let raw_arg = match arg {
                Some(a) => a,
                None => {
                    return Err(TokenExpandError::InvalidFilterArgument {
                        filter: String::from(name),
                        argument: String::new(),
                        offset,
                    });
                }
            };
            Ok(TokenFilter::Suffix(String::from(raw_arg)))
        }
        "default_if_empty" => {
            let raw_arg = match arg {
                Some(a) => a,
                None => {
                    return Err(TokenExpandError::InvalidFilterArgument {
                        filter: String::from(name),
                        argument: String::new(),
                        offset,
                    });
                }
            };
            Ok(TokenFilter::DefaultIfEmpty(String::from(raw_arg)))
        }
        _ => Err(TokenExpandError::UnknownFilter {
            name: String::from(name),
            offset,
        }),
    }
}

fn require_no_arg(
    name: &str,
    arg: Option<&str>,
    offset: usize,
    filter: TokenFilter,
) -> Result<TokenFilter, TokenExpandError> {
    if let Some(unexpected) = arg {
        return Err(TokenExpandError::InvalidFilterArgument {
            filter: String::from(name),
            argument: String::from(unexpected),
            offset,
        });
    }
    Ok(filter)
}

fn escape_token_value(value: &str, policy: &ExpansionPolicy) -> Result<String, TokenExpandError> {
    match policy.escape_mode {
        EscapeMode::None => Ok(String::from(value)),
        EscapeMode::FilenameComponent => {
            if policy.block_path_traversal && contains_path_traversal_markers(value) {
                return Err(TokenExpandError::UnsafePathDetected {
                    value: String::from(value),
                    detail: String::from("文件名令牌值包含路径穿越或分隔符标记"),
                });
            }
            Ok(sanitize_filename_component(value))
        }
        EscapeMode::RelativePath => {
            if policy.block_path_traversal && contains_path_traversal_markers(value) {
                return Err(TokenExpandError::UnsafePathDetected {
                    value: String::from(value),
                    detail: String::from("相对路径令牌值包含路径穿越或绝对路径标记"),
                });
            }
            Ok(sanitize_filename_component(value))
        }
        EscapeMode::JsonString => Ok(escape_json_string(value)),
    }
}

fn finalize_output_escape(
    expanded: &str,
    policy: &ExpansionPolicy,
) -> Result<String, TokenExpandError> {
    match policy.escape_mode {
        EscapeMode::None | EscapeMode::JsonString => Ok(String::from(expanded)),
        EscapeMode::FilenameComponent => {
            if policy.block_path_traversal && (expanded.contains('/') || expanded.contains('\\')) {
                return Err(TokenExpandError::UnsafePathDetected {
                    value: String::from(expanded),
                    detail: String::from("单文件名输出不允许包含路径分隔符"),
                });
            }
            Ok(sanitize_filename_component(expanded))
        }
        EscapeMode::RelativePath => validate_and_normalize_relative_path(expanded, policy),
    }
}

fn validate_and_normalize_relative_path(
    raw: &str,
    policy: &ExpansionPolicy,
) -> Result<String, TokenExpandError> {
    if raw.trim().is_empty() {
        return Err(TokenExpandError::UnsafePathDetected {
            value: String::from(raw),
            detail: String::from("相对路径不能为空"),
        });
    }
    if raw.contains('\0') {
        return Err(TokenExpandError::UnsafePathDetected {
            value: String::from(raw),
            detail: String::from("相对路径不允许包含空字节"),
        });
    }
    let normalized_sep = raw.replace('\\', "/");
    if policy.block_path_traversal {
        if normalized_sep.starts_with('/') {
            return Err(TokenExpandError::UnsafePathDetected {
                value: String::from(raw),
                detail: String::from("相对路径不允许以根目录分隔符开头"),
            });
        }
        let bytes = normalized_sep.as_bytes();
        if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
            return Err(TokenExpandError::UnsafePathDetected {
                value: String::from(raw),
                detail: String::from("相对路径不允许包含磁盘驱动器盘符"),
            });
        }
    }
    let mut segments = Vec::new();
    for seg in normalized_sep.split('/') {
        if seg.is_empty() || seg == "." {
            if policy.block_path_traversal {
                return Err(TokenExpandError::UnsafePathDetected {
                    value: String::from(raw),
                    detail: String::from("相对路径包含空分段或当前目录占位段"),
                });
            }
            continue;
        }
        if seg == ".." {
            return Err(TokenExpandError::UnsafePathDetected {
                value: String::from(raw),
                detail: String::from("相对路径禁止使用上级目录穿越段"),
            });
        }
        segments.push(sanitize_filename_component(seg));
    }
    if segments.is_empty() {
        return Err(TokenExpandError::UnsafePathDetected {
            value: String::from(raw),
            detail: String::from("规范化后的相对路径缺少有效分段"),
        });
    }
    Ok(segments.join("/"))
}

fn contains_path_traversal_markers(value: &str) -> bool {
    if value.contains('\0') || value.contains("..") || value.contains('/') || value.contains('\\') {
        return true;
    }
    let bytes = value.as_bytes();
    bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':'
}

fn validate_value_against_definition(
    def: &TokenDefinition,
    value: &str,
) -> Result<(), TokenExpandError> {
    if let Some(limit) = def.max_len
        && value.chars().count() > limit
    {
        return Err(TokenExpandError::SchemaValueViolation {
            key: def.key.clone(),
            detail: format!("字符数超过上限 {limit}"),
        });
    }
    if !def.allowed_values.is_empty() && !def.allowed_values.contains(value) {
        return Err(TokenExpandError::SchemaValueViolation {
            key: def.key.clone(),
            detail: format!("取值 {value} 不在允许枚举集合内"),
        });
    }
    match def.value_type {
        TokenValueType::Text => Ok(()),
        TokenValueType::Integer => {
            if value.parse::<i64>().is_err() {
                return Err(TokenExpandError::SchemaValueViolation {
                    key: def.key.clone(),
                    detail: format!("取值 {value} 不是合法整数"),
                });
            }
            Ok(())
        }
        TokenValueType::Decimal => {
            let parsed = value.parse::<f64>();
            match parsed {
                Ok(v) if v.is_finite() => Ok(()),
                _ => Err(TokenExpandError::SchemaValueViolation {
                    key: def.key.clone(),
                    detail: format!("取值 {value} 不是合法有限十进制数"),
                }),
            }
        }
        TokenValueType::Identifier => {
            if value.is_empty()
                || !value
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
            {
                return Err(TokenExpandError::SchemaValueViolation {
                    key: def.key.clone(),
                    detail: format!("标识符取值 {value} 仅允许 ASCII 字母、数字、下划线与连字符"),
                });
            }
            Ok(())
        }
        TokenValueType::PathSegment => {
            if value.trim().is_empty() || contains_path_traversal_markers(value) {
                return Err(TokenExpandError::SchemaValueViolation {
                    key: def.key.clone(),
                    detail: format!("路径分段取值 {value} 非法或包含路径分隔符"),
                });
            }
            Ok(())
        }
        TokenValueType::DateStamp => {
            let parts: Vec<&str> = value.split('-').collect();
            if parts.len() != 3 || parts[0].len() != 4 || parts[1].len() != 2 || parts[2].len() != 2
            {
                return Err(TokenExpandError::SchemaValueViolation {
                    key: def.key.clone(),
                    detail: format!("日期戳 {value} 必须符合 YYYY-MM-DD 格式"),
                });
            }
            let year = match parts[0].parse::<u16>() {
                Ok(v) => v,
                Err(_) => {
                    return Err(TokenExpandError::SchemaValueViolation {
                        key: def.key.clone(),
                        detail: format!("日期戳年份无效：{value}"),
                    });
                }
            };
            let month = match parts[1].parse::<u8>() {
                Ok(v) => v,
                Err(_) => {
                    return Err(TokenExpandError::SchemaValueViolation {
                        key: def.key.clone(),
                        detail: format!("日期戳月份无效：{value}"),
                    });
                }
            };
            let day = match parts[2].parse::<u8>() {
                Ok(v) => v,
                Err(_) => {
                    return Err(TokenExpandError::SchemaValueViolation {
                        key: def.key.clone(),
                        detail: format!("日期戳日期无效：{value}"),
                    });
                }
            };
            let _ = CalendarTimestamp::new(year, month, day, 0, 0, 0).map_err(|_| {
                TokenExpandError::SchemaValueViolation {
                    key: def.key.clone(),
                    detail: format!("日期戳不是有效公历日期：{value}"),
                }
            })?;
            Ok(())
        }
    }
}

fn days_in_month(year: u16, month: u8) -> u8 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            let is_leap =
                (year.is_multiple_of(4) && !year.is_multiple_of(100)) || year.is_multiple_of(400);
            if is_leap { 29 } else { 28 }
        }
        _ => 0,
    }
}

fn apply_title_case(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut cap_next = true;
    for ch in value.chars() {
        if ch.is_whitespace() || ch == '_' || ch == '-' {
            out.push(ch);
            cap_next = true;
        } else if cap_next {
            for upper in ch.to_uppercase() {
                out.push(upper);
            }
            cap_next = false;
        } else {
            for lower in ch.to_lowercase() {
                out.push(lower);
            }
        }
    }
    out
}

fn apply_slug(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut last_dash = false;
    for ch in value.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            last_dash = false;
        } else if !out.is_empty() && !last_dash {
            out.push('-');
            last_dash = true;
        }
    }
    while out.ends_with('-') {
        out.pop();
    }
    out
}

fn apply_snake_case(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut last_underscore = false;
    for ch in value.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            last_underscore = false;
        } else if !out.is_empty() && !last_underscore {
            out.push('_');
            last_underscore = true;
        }
    }
    while out.ends_with('_') {
        out.pop();
    }
    out
}

fn apply_pad_zero(value: &str, width: usize) -> String {
    let trimmed = value.trim();
    let (negative, digits) = match trimmed.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, trimmed),
    };
    let current_len = digits.chars().count();
    if current_len >= width {
        return String::from(trimmed);
    }
    let pad = width - current_len;
    let mut out = String::with_capacity(width + usize::from(negative));
    if negative {
        out.push('-');
    }
    for _ in 0..pad {
        out.push('0');
    }
    out.push_str(digits);
    out
}

fn truncate_chars(value: &str, limit: usize) -> String {
    value.chars().take(limit).collect()
}

fn is_windows_reserved_device_name(name: &str) -> bool {
    let stem = match name.split('.').next() {
        Some(s) => s.to_ascii_uppercase(),
        None => return false,
    };
    matches!(
        stem.as_str(),
        "CON"
            | "PRN"
            | "AUX"
            | "NUL"
            | "COM1"
            | "COM2"
            | "COM3"
            | "COM4"
            | "COM5"
            | "COM6"
            | "COM7"
            | "COM8"
            | "COM9"
            | "LPT1"
            | "LPT2"
            | "LPT3"
            | "LPT4"
            | "LPT5"
            | "LPT6"
            | "LPT7"
            | "LPT8"
            | "LPT9"
    )
}

fn normalize_collision_key(kind: ScaffoldEntryKind, expanded: &str) -> String {
    let base = expanded.replace('\\', "/").to_ascii_lowercase();
    match kind {
        ScaffoldEntryKind::DirectoryPath => format!("dir:{base}"),
        ScaffoldEntryKind::FilePath => format!("file:{base}"),
        ScaffoldEntryKind::StemFileName => format!("stem:{base}"),
        ScaffoldEntryKind::ProjectTitle => format!("title:{base}"),
        ScaffoldEntryKind::TrackName => format!("track:{base}"),
        ScaffoldEntryKind::BusName => format!("bus:{base}"),
        ScaffoldEntryKind::MetadataField => format!("meta:{base}"),
    }
}

fn compute_expansion_fingerprint(
    expanded: &str,
    trace: &[TokenResolutionTrace],
    policy: &ExpansionPolicy,
) -> u64 {
    let mut hash = FNV1A64_OFFSET_BASIS;
    hash = fnv1a64_feed(hash, policy.dialect.code_name().as_bytes());
    hash = fnv1a64_feed(hash, &[0x1d]);
    hash = fnv1a64_feed(hash, policy.escape_mode.code_name().as_bytes());
    hash = fnv1a64_feed(hash, &[0x1e]);
    hash = fnv1a64_feed(hash, expanded.as_bytes());
    for item in trace {
        hash = fnv1a64_feed(hash, &[0x1f]);
        hash = fnv1a64_feed(hash, item.key.as_bytes());
        hash = fnv1a64_feed(hash, &[0x1d]);
        hash = fnv1a64_feed(hash, item.final_value.as_bytes());
        hash = fnv1a64_feed(hash, &(item.recursion_depth as u64).to_le_bytes());
    }
    hash
}

fn fnv1a64_feed(mut state: u64, bytes: &[u8]) -> u64 {
    for &b in bytes {
        state ^= u64::from(b);
        state = state.wrapping_mul(FNV1A64_PRIME);
    }
    state
}

#[cfg(test)]
mod tests;
