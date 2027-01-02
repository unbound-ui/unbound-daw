use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const DEFAULT_MAX_AST_DEPTH: usize = 32;
const DEFAULT_MAX_AST_NODES: usize = 512;
const DEFAULT_MAX_CHILDREN: usize = 64;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0000_0100_0000_01b3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TrackId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FolderId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PluginId(pub u64);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SmartFolderError {
    EmptyFolderName,
    InvalidFolderId,
    DuplicateFolderId(FolderId),
    FolderNotFound(FolderId),
    DuplicateTrackId(TrackId),
    EmptyPredicateValue(&'static str),
    AstDepthExceeded {
        actual: usize,
        limit: usize,
    },
    AstNodeLimitExceeded {
        actual: usize,
        limit: usize,
    },
    AstChildrenLimitExceeded {
        actual: usize,
        limit: usize,
    },
    EmptyCombinator(&'static str),
    InvalidRange {
        field: &'static str,
        min: usize,
        max: usize,
    },
    InvalidNumericRange {
        field: &'static str,
        min: u32,
        max: u32,
    },
    InvalidAstLimits(&'static str),
    SnapshotChecksumMismatch {
        expected: u64,
        actual: u64,
    },
}

impl fmt::Display for SmartFolderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyFolderName => write!(f, "智能文件夹名称不能为空"),
            Self::InvalidFolderId => write!(f, "智能文件夹标识无效，不能为零"),
            Self::DuplicateFolderId(id) => write!(f, "智能文件夹标识重复：{}", id.0),
            Self::FolderNotFound(id) => write!(f, "未找到指定的智能文件夹：{}", id.0),
            Self::DuplicateTrackId(id) => write!(f, "输入轨道集合存在重复轨道标识：{}", id.0),
            Self::EmptyPredicateValue(field) => write!(f, "谓词字段“{}”的匹配值不能为空", field),
            Self::AstDepthExceeded { actual, limit } => {
                write!(
                    f,
                    "布尔表达式嵌套深度超限：实际 {} 层，允许上限 {} 层",
                    actual, limit
                )
            }
            Self::AstNodeLimitExceeded { actual, limit } => {
                write!(
                    f,
                    "布尔表达式节点数量超限：实际 {} 个，允许上限 {} 个",
                    actual, limit
                )
            }
            Self::AstChildrenLimitExceeded { actual, limit } => {
                write!(
                    f,
                    "布尔组合节点子项数量超限：实际 {} 项，允许上限 {} 项",
                    actual, limit
                )
            }
            Self::EmptyCombinator(op) => write!(f, "布尔组合运算符“{}”至少需要一个子表达式", op),
            Self::InvalidRange { field, min, max } => {
                write!(
                    f,
                    "字段“{}”的范围无效：最小值 {} 大于最大值 {}",
                    field, min, max
                )
            }
            Self::InvalidNumericRange { field, min, max } => {
                write!(
                    f,
                    "字段“{}”的数值范围无效：最小值 {} 大于最大值 {}",
                    field, min, max
                )
            }
            Self::InvalidAstLimits(reason) => write!(f, "语法树安全限制配置无效：{}", reason),
            Self::SnapshotChecksumMismatch { expected, actual } => {
                write!(
                    f,
                    "分组快照校验和不匹配：期望 {:#018x}，实际 {:#018x}",
                    expected, actual
                )
            }
        }
    }
}

impl Error for SmartFolderError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AstLimits {
    pub max_depth: usize,
    pub max_nodes: usize,
    pub max_children: usize,
}

impl Default for AstLimits {
    fn default() -> Self {
        Self {
            max_depth: DEFAULT_MAX_AST_DEPTH,
            max_nodes: DEFAULT_MAX_AST_NODES,
            max_children: DEFAULT_MAX_CHILDREN,
        }
    }
}

impl AstLimits {
    pub fn new(
        max_depth: usize,
        max_nodes: usize,
        max_children: usize,
    ) -> Result<Self, SmartFolderError> {
        if max_depth == 0 {
            return Err(SmartFolderError::InvalidAstLimits("最大深度必须大于零"));
        }
        if max_nodes == 0 {
            return Err(SmartFolderError::InvalidAstLimits("最大节点数必须大于零"));
        }
        if max_children == 0 {
            return Err(SmartFolderError::InvalidAstLimits("最大子节点数必须大于零"));
        }
        Ok(Self {
            max_depth,
            max_nodes,
            max_children,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ColorPreset {
    Red,
    Orange,
    Amber,
    Yellow,
    Lime,
    Green,
    Teal,
    Cyan,
    Blue,
    Indigo,
    Violet,
    Magenta,
    Slate,
    Custom,
}

impl ColorPreset {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Red => "红色",
            Self::Orange => "橙色",
            Self::Amber => "琥珀色",
            Self::Yellow => "黄色",
            Self::Lime => "青柠色",
            Self::Green => "绿色",
            Self::Teal => "蓝绿色",
            Self::Cyan => "青色",
            Self::Blue => "蓝色",
            Self::Indigo => "靛蓝色",
            Self::Violet => "紫罗兰色",
            Self::Magenta => "品红色",
            Self::Slate => "石板灰",
            Self::Custom => "自定义色",
        }
    }

    pub fn family(self) -> ColorFamily {
        match self {
            Self::Red | Self::Orange | Self::Amber | Self::Yellow => ColorFamily::Warm,
            Self::Lime | Self::Green | Self::Teal | Self::Cyan | Self::Blue | Self::Indigo => {
                ColorFamily::Cool
            }
            Self::Violet | Self::Magenta => ColorFamily::Accent,
            Self::Slate => ColorFamily::Neutral,
            Self::Custom => ColorFamily::Custom,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ColorFamily {
    Warm,
    Cool,
    Accent,
    Neutral,
    Custom,
}

impl ColorFamily {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Warm => "暖色系",
            Self::Cool => "冷色系",
            Self::Accent => "强调色系",
            Self::Neutral => "中性色系",
            Self::Custom => "自定义色系",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TrackColor {
    pub red: u8,
    pub green: u8,
    pub blue: u8,
    pub preset: ColorPreset,
}

impl TrackColor {
    pub fn from_rgb(red: u8, green: u8, blue: u8, preset: ColorPreset) -> Self {
        Self {
            red,
            green,
            blue,
            preset,
        }
    }

    pub fn luminance_pct(self) -> u8 {
        let r = u32::from(self.red);
        let g = u32::from(self.green);
        let b = u32::from(self.blue);
        let max_c = r.max(g).max(b);
        let min_c = r.min(g).min(b);
        let lum = ((max_c + min_c) * 100) / 510;
        lum.min(100) as u8
    }

    pub fn saturation_pct(self) -> u8 {
        let r = u32::from(self.red);
        let g = u32::from(self.green);
        let b = u32::from(self.blue);
        let max_c = r.max(g).max(b);
        let min_c = r.min(g).min(b);
        if max_c == min_c {
            return 0;
        }
        let delta = max_c - min_c;
        let sum = max_c + min_c;
        let denom = if sum > 255 { 510 - sum } else { sum };
        if denom == 0 {
            return 0;
        }
        ((delta * 100) / denom).min(100) as u8
    }

    pub fn hue_deg(self) -> u16 {
        let r = i32::from(self.red);
        let g = i32::from(self.green);
        let b = i32::from(self.blue);
        let max_c = r.max(g).max(b);
        let min_c = r.min(g).min(b);
        let delta = max_c - min_c;
        if delta == 0 {
            return 0;
        }
        let raw = if max_c == r {
            let mut h = ((g - b) * 60) / delta;
            if h < 0 {
                h += 360;
            }
            h
        } else if max_c == g {
            ((b - r) * 60) / delta + 120
        } else {
            ((r - g) * 60) / delta + 240
        };
        raw.clamp(0, 359) as u16
    }

    pub fn resolved_family(self) -> ColorFamily {
        if self.preset != ColorPreset::Custom {
            return self.preset.family();
        }
        if self.saturation_pct() < 12 {
            return ColorFamily::Neutral;
        }
        let h = self.hue_deg();
        if h < 70 || h >= 340 {
            ColorFamily::Warm
        } else if h < 260 {
            ColorFamily::Cool
        } else {
            ColorFamily::Accent
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TrackKind {
    Audio,
    Midi,
    Instrument,
    Bus,
    FxReturn,
    Vca,
    Folder,
    Master,
}

impl TrackKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Audio => "音频轨",
            Self::Midi => "MIDI 轨",
            Self::Instrument => "乐器轨",
            Self::Bus => "总线轨",
            Self::FxReturn => "效果返回轨",
            Self::Vca => "VCA 编组轨",
            Self::Folder => "文件夹轨",
            Self::Master => "主输出轨",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PluginFormat {
    Vst3,
    AudioUnit,
    Clap,
    Lv2,
    NativeDsp,
}

impl PluginFormat {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Vst3 => "VST3",
            Self::AudioUnit => "AU",
            Self::Clap => "CLAP",
            Self::Lv2 => "LV2",
            Self::NativeDsp => "原生 DSP",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PluginHealth {
    Active,
    Bypassed,
    Missing,
    Crashed,
    Disabled,
}

impl PluginHealth {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Active => "运行中",
            Self::Bypassed => "已旁路",
            Self::Missing => "缺失",
            Self::Crashed => "崩溃",
            Self::Disabled => "已禁用",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginDescriptor {
    pub id: PluginId,
    pub name: String,
    pub vendor: String,
    pub category: String,
    pub format: PluginFormat,
    pub health: PluginHealth,
    pub latency_samples: u32,
}

impl PluginDescriptor {
    pub fn new(
        id: PluginId,
        name: impl Into<String>,
        vendor: impl Into<String>,
        category: impl Into<String>,
        format: PluginFormat,
        health: PluginHealth,
        latency_samples: u32,
    ) -> Self {
        Self {
            id,
            name: name.into(),
            vendor: vendor.into(),
            category: category.into(),
            format,
            health,
            latency_samples,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MuteState {
    pub muted: bool,
    pub soloed: bool,
    pub parent_muted: bool,
    pub muted_by_other_solo: bool,
}

impl MuteState {
    pub fn new(muted: bool, soloed: bool) -> Self {
        Self {
            muted,
            soloed,
            parent_muted: false,
            muted_by_other_solo: false,
        }
    }

    pub fn effectively_muted(self) -> bool {
        if self.soloed {
            return self.parent_muted;
        }
        self.muted || self.parent_muted || self.muted_by_other_solo
    }

    pub fn group_label_zh(self) -> &'static str {
        if self.soloed {
            "独奏中"
        } else if self.effectively_muted() {
            "有效静音"
        } else {
            "正常发声"
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ArmState {
    pub record_armed: bool,
    pub input_monitoring: bool,
    pub automation_armed: bool,
}

impl ArmState {
    pub fn idle() -> Self {
        Self {
            record_armed: false,
            input_monitoring: false,
            automation_armed: false,
        }
    }

    pub fn is_any_armed(self) -> bool {
        self.record_armed || self.input_monitoring || self.automation_armed
    }

    pub fn group_label_zh(self) -> &'static str {
        if self.record_armed && self.input_monitoring {
            "录音且监听武装"
        } else if self.record_armed {
            "录音武装"
        } else if self.input_monitoring {
            "仅输入监听"
        } else if self.automation_armed {
            "自动化武装"
        } else {
            "未武装"
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackRecord {
    pub id: TrackId,
    pub order: usize,
    pub name: String,
    pub kind: TrackKind,
    pub channel_count: u16,
    pub folder_depth: u16,
    pub color: Option<TrackColor>,
    pub tags: BTreeSet<String>,
    pub mute: MuteState,
    pub arm: ArmState,
    pub plugins: Vec<PluginDescriptor>,
}

impl TrackRecord {
    pub fn normalized_tags(&self) -> BTreeSet<String> {
        self.tags.iter().map(|t| normalize_token(t)).collect()
    }

    pub fn primary_tag(&self) -> Option<String> {
        self.normalized_tags().into_iter().next()
    }

    pub fn has_missing_or_crashed_plugin(&self) -> bool {
        self.plugins
            .iter()
            .any(|p| matches!(p.health, PluginHealth::Missing | PluginHealth::Crashed))
    }

    pub fn total_plugin_latency_samples(&self) -> u64 {
        self.plugins
            .iter()
            .filter(|p| p.health == PluginHealth::Active)
            .map(|p| u64::from(p.latency_samples))
            .sum()
    }

    pub fn plugin_status_label_zh(&self) -> &'static str {
        if self.plugins.is_empty() {
            return "无插件";
        }
        if self
            .plugins
            .iter()
            .any(|p| p.health == PluginHealth::Crashed)
        {
            return "含崩溃插件";
        }
        if self
            .plugins
            .iter()
            .any(|p| p.health == PluginHealth::Missing)
        {
            return "含缺失插件";
        }
        if self
            .plugins
            .iter()
            .any(|p| p.health == PluginHealth::Active)
        {
            return "含运行中插件";
        }
        if self
            .plugins
            .iter()
            .any(|p| p.health == PluginHealth::Bypassed)
        {
            return "全部旁路";
        }
        "全部禁用"
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TextMatchMode {
    Exact,
    Contains,
    Prefix,
    Suffix,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ColorPredicate {
    HasColor(bool),
    Preset(ColorPreset),
    Family(ColorFamily),
    ExactRgb { red: u8, green: u8, blue: u8 },
    LuminanceRange { min_pct: u8, max_pct: u8 },
    SaturationRange { min_pct: u8, max_pct: u8 },
    HueRange { min_deg: u16, max_deg: u16 },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TagPredicate {
    HasTag(String),
    HasAnyTag(Vec<String>),
    HasAllTags(Vec<String>),
    TagPrefix(String),
    TagCountRange { min: usize, max: usize },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MutePredicate {
    Muted(bool),
    Soloed(bool),
    EffectivelyMuted(bool),
    MutedByOtherSolo(bool),
    ParentMuted(bool),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArmPredicate {
    RecordArmed(bool),
    InputMonitoring(bool),
    AutomationArmed(bool),
    AnyArmed(bool),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PluginPredicate {
    HasAnyPlugin(bool),
    CountRange {
        min: usize,
        max: usize,
    },
    NameMatches {
        mode: TextMatchMode,
        pattern: String,
    },
    VendorEquals(String),
    CategoryEquals(String),
    HasFormat(PluginFormat),
    HasHealth(PluginHealth),
    HasLatencyAtLeast(u32),
    TotalLatencyRange {
        min: u32,
        max: u32,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrackPredicate {
    NameMatches {
        mode: TextMatchMode,
        pattern: String,
    },
    Kind(TrackKind),
    ChannelCountRange {
        min: u32,
        max: u32,
    },
    FolderDepthRange {
        min: u32,
        max: u32,
    },
    Color(ColorPredicate),
    Tag(TagPredicate),
    Mute(MutePredicate),
    Arm(ArmPredicate),
    Plugin(PluginPredicate),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FilterExpr {
    AlwaysTrue,
    AlwaysFalse,
    Predicate(TrackPredicate),
    Not(Box<FilterExpr>),
    All(Vec<FilterExpr>),
    Any(Vec<FilterExpr>),
}

impl FilterExpr {
    pub fn and(items: Vec<FilterExpr>) -> Self {
        Self::All(items)
    }

    pub fn or(items: Vec<FilterExpr>) -> Self {
        Self::Any(items)
    }

    pub fn negate(inner: FilterExpr) -> Self {
        Self::Not(Box::new(inner))
    }

    pub fn leaf(predicate: TrackPredicate) -> Self {
        Self::Predicate(predicate)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AstMetrics {
    pub node_count: usize,
    pub max_depth: usize,
    pub leaf_count: usize,
}

pub fn validate_ast(expr: &FilterExpr, limits: AstLimits) -> Result<AstMetrics, SmartFolderError> {
    if limits.max_depth == 0 {
        return Err(SmartFolderError::InvalidAstLimits("最大深度必须大于零"));
    }
    if limits.max_nodes == 0 {
        return Err(SmartFolderError::InvalidAstLimits("最大节点数必须大于零"));
    }
    if limits.max_children == 0 {
        return Err(SmartFolderError::InvalidAstLimits("最大子节点数必须大于零"));
    }

    let mut stack: Vec<(&FilterExpr, usize)> = vec![(expr, 1)];
    let mut node_count: usize = 0;
    let mut max_depth: usize = 0;
    let mut leaf_count: usize = 0;

    while let Some((node, depth)) = stack.pop() {
        node_count += 1;
        if node_count > limits.max_nodes {
            return Err(SmartFolderError::AstNodeLimitExceeded {
                actual: node_count,
                limit: limits.max_nodes,
            });
        }
        if depth > limits.max_depth {
            return Err(SmartFolderError::AstDepthExceeded {
                actual: depth,
                limit: limits.max_depth,
            });
        }
        if depth > max_depth {
            max_depth = depth;
        }

        match node {
            FilterExpr::AlwaysTrue | FilterExpr::AlwaysFalse => {
                leaf_count += 1;
            }
            FilterExpr::Predicate(pred) => {
                validate_predicate(pred)?;
                leaf_count += 1;
            }
            FilterExpr::Not(inner) => {
                stack.push((inner.as_ref(), depth + 1));
            }
            FilterExpr::All(children) => {
                if children.is_empty() {
                    return Err(SmartFolderError::EmptyCombinator("AND"));
                }
                if children.len() > limits.max_children {
                    return Err(SmartFolderError::AstChildrenLimitExceeded {
                        actual: children.len(),
                        limit: limits.max_children,
                    });
                }
                for child in children.iter().rev() {
                    stack.push((child, depth + 1));
                }
            }
            FilterExpr::Any(children) => {
                if children.is_empty() {
                    return Err(SmartFolderError::EmptyCombinator("OR"));
                }
                if children.len() > limits.max_children {
                    return Err(SmartFolderError::AstChildrenLimitExceeded {
                        actual: children.len(),
                        limit: limits.max_children,
                    });
                }
                for child in children.iter().rev() {
                    stack.push((child, depth + 1));
                }
            }
        }
    }

    Ok(AstMetrics {
        node_count,
        max_depth,
        leaf_count,
    })
}

fn validate_predicate(predicate: &TrackPredicate) -> Result<(), SmartFolderError> {
    match predicate {
        TrackPredicate::NameMatches { pattern, .. } => {
            if pattern.trim().is_empty() {
                return Err(SmartFolderError::EmptyPredicateValue("轨道名称"));
            }
        }
        TrackPredicate::Kind(_) => {}
        TrackPredicate::ChannelCountRange { min, max } => {
            if min > max {
                return Err(SmartFolderError::InvalidNumericRange {
                    field: "声道数",
                    min: *min,
                    max: *max,
                });
            }
        }
        TrackPredicate::FolderDepthRange { min, max } => {
            if min > max {
                return Err(SmartFolderError::InvalidNumericRange {
                    field: "文件夹深度",
                    min: *min,
                    max: *max,
                });
            }
        }
        TrackPredicate::Color(color_pred) => match color_pred {
            ColorPredicate::LuminanceRange { min_pct, max_pct } => {
                if min_pct > max_pct || *max_pct > 100 {
                    return Err(SmartFolderError::InvalidNumericRange {
                        field: "颜色亮度百分比",
                        min: u32::from(*min_pct),
                        max: u32::from(*max_pct),
                    });
                }
            }
            ColorPredicate::SaturationRange { min_pct, max_pct } => {
                if min_pct > max_pct || *max_pct > 100 {
                    return Err(SmartFolderError::InvalidNumericRange {
                        field: "颜色饱和度百分比",
                        min: u32::from(*min_pct),
                        max: u32::from(*max_pct),
                    });
                }
            }
            ColorPredicate::HueRange { min_deg, max_deg } => {
                if *min_deg > 359 || *max_deg > 359 {
                    return Err(SmartFolderError::InvalidNumericRange {
                        field: "颜色色相角度",
                        min: u32::from(*min_deg),
                        max: u32::from(*max_deg),
                    });
                }
            }
            ColorPredicate::HasColor(_)
            | ColorPredicate::Preset(_)
            | ColorPredicate::Family(_)
            | ColorPredicate::ExactRgb { .. } => {}
        },
        TrackPredicate::Tag(tag_pred) => match tag_pred {
            TagPredicate::HasTag(tag) => {
                if tag.trim().is_empty() {
                    return Err(SmartFolderError::EmptyPredicateValue("标签"));
                }
            }
            TagPredicate::HasAnyTag(tags) => {
                if tags.is_empty() || tags.iter().any(|t| t.trim().is_empty()) {
                    return Err(SmartFolderError::EmptyPredicateValue("任意标签列表"));
                }
            }
            TagPredicate::HasAllTags(tags) => {
                if tags.is_empty() || tags.iter().any(|t| t.trim().is_empty()) {
                    return Err(SmartFolderError::EmptyPredicateValue("全部标签列表"));
                }
            }
            TagPredicate::TagPrefix(prefix) => {
                if prefix.trim().is_empty() {
                    return Err(SmartFolderError::EmptyPredicateValue("标签前缀"));
                }
            }
            TagPredicate::TagCountRange { min, max } => {
                if min > max {
                    return Err(SmartFolderError::InvalidRange {
                        field: "标签数量",
                        min: *min,
                        max: *max,
                    });
                }
            }
        },
        TrackPredicate::Mute(_) | TrackPredicate::Arm(_) => {}
        TrackPredicate::Plugin(plugin_pred) => match plugin_pred {
            PluginPredicate::CountRange { min, max } => {
                if min > max {
                    return Err(SmartFolderError::InvalidRange {
                        field: "插件数量",
                        min: *min,
                        max: *max,
                    });
                }
            }
            PluginPredicate::NameMatches { pattern, .. } => {
                if pattern.trim().is_empty() {
                    return Err(SmartFolderError::EmptyPredicateValue("插件名称"));
                }
            }
            PluginPredicate::VendorEquals(vendor) => {
                if vendor.trim().is_empty() {
                    return Err(SmartFolderError::EmptyPredicateValue("插件厂商"));
                }
            }
            PluginPredicate::CategoryEquals(cat) => {
                if cat.trim().is_empty() {
                    return Err(SmartFolderError::EmptyPredicateValue("插件类别"));
                }
            }
            PluginPredicate::TotalLatencyRange { min, max } => {
                if min > max {
                    return Err(SmartFolderError::InvalidNumericRange {
                        field: "插件总延迟",
                        min: *min,
                        max: *max,
                    });
                }
            }
            PluginPredicate::HasAnyPlugin(_)
            | PluginPredicate::HasFormat(_)
            | PluginPredicate::HasHealth(_)
            | PluginPredicate::HasLatencyAtLeast(_) => {}
        },
    }
    Ok(())
}

pub fn simplify_ast(expr: &FilterExpr, limits: AstLimits) -> Result<FilterExpr, SmartFolderError> {
    validate_ast(expr, limits)?;
    Ok(simplify_bounded(expr, 1, limits.max_depth))
}

fn simplify_bounded(expr: &FilterExpr, depth: usize, max_depth: usize) -> FilterExpr {
    if depth > max_depth {
        return expr.clone();
    }
    match expr {
        FilterExpr::AlwaysTrue => FilterExpr::AlwaysTrue,
        FilterExpr::AlwaysFalse => FilterExpr::AlwaysFalse,
        FilterExpr::Predicate(p) => FilterExpr::Predicate(p.clone()),
        FilterExpr::Not(inner) => {
            let simplified = simplify_bounded(inner, depth + 1, max_depth);
            match simplified {
                FilterExpr::AlwaysTrue => FilterExpr::AlwaysFalse,
                FilterExpr::AlwaysFalse => FilterExpr::AlwaysTrue,
                FilterExpr::Not(double_inner) => *double_inner,
                other => FilterExpr::Not(Box::new(other)),
            }
        }
        FilterExpr::All(children) => {
            let mut flattened = Vec::new();
            for child in children {
                let s = simplify_bounded(child, depth + 1, max_depth);
                match s {
                    FilterExpr::AlwaysFalse => return FilterExpr::AlwaysFalse,
                    FilterExpr::AlwaysTrue => {}
                    FilterExpr::All(sub) => flattened.extend(sub),
                    other => flattened.push(other),
                }
            }
            if flattened.is_empty() {
                FilterExpr::AlwaysTrue
            } else if flattened.len() == 1 {
                flattened.remove(0)
            } else {
                FilterExpr::All(flattened)
            }
        }
        FilterExpr::Any(children) => {
            let mut flattened = Vec::new();
            for child in children {
                let s = simplify_bounded(child, depth + 1, max_depth);
                match s {
                    FilterExpr::AlwaysTrue => return FilterExpr::AlwaysTrue,
                    FilterExpr::AlwaysFalse => {}
                    FilterExpr::Any(sub) => flattened.extend(sub),
                    other => flattened.push(other),
                }
            }
            if flattened.is_empty() {
                FilterExpr::AlwaysFalse
            } else if flattened.len() == 1 {
                flattened.remove(0)
            } else {
                FilterExpr::Any(flattened)
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct EvalStats {
    pub nodes_visited: usize,
    pub max_depth_reached: usize,
    pub short_circuits: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EvalOutcome {
    pub matched: bool,
    pub stats: EvalStats,
}

pub fn evaluate_expr(
    expr: &FilterExpr,
    track: &TrackRecord,
    limits: AstLimits,
) -> Result<EvalOutcome, SmartFolderError> {
    validate_ast(expr, limits)?;
    let mut stats = EvalStats::default();
    let matched = eval_node(expr, track, 1, limits.max_depth, &mut stats)?;
    Ok(EvalOutcome { matched, stats })
}

fn eval_node(
    expr: &FilterExpr,
    track: &TrackRecord,
    depth: usize,
    max_depth: usize,
    stats: &mut EvalStats,
) -> Result<bool, SmartFolderError> {
    if depth > max_depth {
        return Err(SmartFolderError::AstDepthExceeded {
            actual: depth,
            limit: max_depth,
        });
    }
    stats.nodes_visited += 1;
    if depth > stats.max_depth_reached {
        stats.max_depth_reached = depth;
    }

    match expr {
        FilterExpr::AlwaysTrue => Ok(true),
        FilterExpr::AlwaysFalse => Ok(false),
        FilterExpr::Predicate(pred) => Ok(evaluate_predicate(pred, track)),
        FilterExpr::Not(inner) => {
            let value = eval_node(inner, track, depth + 1, max_depth, stats)?;
            Ok(!value)
        }
        FilterExpr::All(children) => {
            for child in children {
                let value = eval_node(child, track, depth + 1, max_depth, stats)?;
                if !value {
                    stats.short_circuits += 1;
                    return Ok(false);
                }
            }
            Ok(true)
        }
        FilterExpr::Any(children) => {
            for child in children {
                let value = eval_node(child, track, depth + 1, max_depth, stats)?;
                if value {
                    stats.short_circuits += 1;
                    return Ok(true);
                }
            }
            Ok(false)
        }
    }
}

pub fn evaluate_predicate(predicate: &TrackPredicate, track: &TrackRecord) -> bool {
    match predicate {
        TrackPredicate::NameMatches { mode, pattern } => match_text(&track.name, pattern, *mode),
        TrackPredicate::Kind(kind) => track.kind == *kind,
        TrackPredicate::ChannelCountRange { min, max } => {
            let count = u32::from(track.channel_count);
            count >= *min && count <= *max
        }
        TrackPredicate::FolderDepthRange { min, max } => {
            let depth = u32::from(track.folder_depth);
            depth >= *min && depth <= *max
        }
        TrackPredicate::Color(color_pred) => match_color(color_pred, track.color),
        TrackPredicate::Tag(tag_pred) => match_tag(tag_pred, &track.tags),
        TrackPredicate::Mute(mute_pred) => match_mute(*mute_pred, track.mute),
        TrackPredicate::Arm(arm_pred) => match_arm(*arm_pred, track.arm),
        TrackPredicate::Plugin(plugin_pred) => match_plugin(plugin_pred, track),
    }
}

fn match_color(predicate: &ColorPredicate, color: Option<TrackColor>) -> bool {
    match predicate {
        ColorPredicate::HasColor(expected) => color.is_some() == *expected,
        ColorPredicate::Preset(preset) => color.is_some_and(|c| c.preset == *preset),
        ColorPredicate::Family(family) => color.is_some_and(|c| c.resolved_family() == *family),
        ColorPredicate::ExactRgb { red, green, blue } => {
            color.is_some_and(|c| c.red == *red && c.green == *green && c.blue == *blue)
        }
        ColorPredicate::LuminanceRange { min_pct, max_pct } => color.is_some_and(|c| {
            let lum = c.luminance_pct();
            lum >= *min_pct && lum <= *max_pct
        }),
        ColorPredicate::SaturationRange { min_pct, max_pct } => color.is_some_and(|c| {
            let sat = c.saturation_pct();
            sat >= *min_pct && sat <= *max_pct
        }),
        ColorPredicate::HueRange { min_deg, max_deg } => color.is_some_and(|c| {
            let hue = c.hue_deg();
            if min_deg <= max_deg {
                hue >= *min_deg && hue <= *max_deg
            } else {
                hue >= *min_deg || hue <= *max_deg
            }
        }),
    }
}

fn match_tag(predicate: &TagPredicate, tags: &BTreeSet<String>) -> bool {
    let normalized: BTreeSet<String> = tags.iter().map(|t| normalize_token(t)).collect();
    match predicate {
        TagPredicate::HasTag(target) => normalized.contains(&normalize_token(target)),
        TagPredicate::HasAnyTag(targets) => targets
            .iter()
            .any(|t| normalized.contains(&normalize_token(t))),
        TagPredicate::HasAllTags(targets) => targets
            .iter()
            .all(|t| normalized.contains(&normalize_token(t))),
        TagPredicate::TagPrefix(prefix) => {
            let norm_prefix = normalize_token(prefix);
            normalized.iter().any(|t| t.starts_with(&norm_prefix))
        }
        TagPredicate::TagCountRange { min, max } => {
            let count = normalized.len();
            count >= *min && count <= *max
        }
    }
}

fn match_mute(predicate: MutePredicate, state: MuteState) -> bool {
    match predicate {
        MutePredicate::Muted(expected) => state.muted == expected,
        MutePredicate::Soloed(expected) => state.soloed == expected,
        MutePredicate::EffectivelyMuted(expected) => state.effectively_muted() == expected,
        MutePredicate::MutedByOtherSolo(expected) => state.muted_by_other_solo == expected,
        MutePredicate::ParentMuted(expected) => state.parent_muted == expected,
    }
}

fn match_arm(predicate: ArmPredicate, state: ArmState) -> bool {
    match predicate {
        ArmPredicate::RecordArmed(expected) => state.record_armed == expected,
        ArmPredicate::InputMonitoring(expected) => state.input_monitoring == expected,
        ArmPredicate::AutomationArmed(expected) => state.automation_armed == expected,
        ArmPredicate::AnyArmed(expected) => state.is_any_armed() == expected,
    }
}

fn match_plugin(predicate: &PluginPredicate, track: &TrackRecord) -> bool {
    match predicate {
        PluginPredicate::HasAnyPlugin(expected) => (!track.plugins.is_empty()) == *expected,
        PluginPredicate::CountRange { min, max } => {
            let count = track.plugins.len();
            count >= *min && count <= *max
        }
        PluginPredicate::NameMatches { mode, pattern } => track
            .plugins
            .iter()
            .any(|p| match_text(&p.name, pattern, *mode)),
        PluginPredicate::VendorEquals(vendor) => {
            let target = normalize_token(vendor);
            track
                .plugins
                .iter()
                .any(|p| normalize_token(&p.vendor) == target)
        }
        PluginPredicate::CategoryEquals(category) => {
            let target = normalize_token(category);
            track
                .plugins
                .iter()
                .any(|p| normalize_token(&p.category) == target)
        }
        PluginPredicate::HasFormat(format) => track.plugins.iter().any(|p| p.format == *format),
        PluginPredicate::HasHealth(health) => track.plugins.iter().any(|p| p.health == *health),
        PluginPredicate::HasLatencyAtLeast(threshold) => track
            .plugins
            .iter()
            .any(|p| p.latency_samples >= *threshold),
        PluginPredicate::TotalLatencyRange { min, max } => {
            let total = track.total_plugin_latency_samples();
            total >= u64::from(*min) && total <= u64::from(*max)
        }
    }
}

fn normalize_token(raw: &str) -> String {
    raw.trim().to_ascii_lowercase()
}

fn match_text(value: &str, pattern: &str, mode: TextMatchMode) -> bool {
    let left = normalize_token(value);
    let right = normalize_token(pattern);
    match mode {
        TextMatchMode::Exact => left == right,
        TextMatchMode::Contains => left.contains(&right),
        TextMatchMode::Prefix => left.starts_with(&right),
        TextMatchMode::Suffix => left.ends_with(&right),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum GroupByStrategy {
    None,
    ColorPreset,
    ColorFamily,
    TrackKind,
    PrimaryTag,
    MuteState,
    ArmState,
    PluginStatus,
    FolderDepth,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SortKey {
    TrackOrder,
    TrackName,
    TrackId,
    PluginCount,
    TagCount,
    ColorHue,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SortOrder {
    Ascending,
    Descending,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SmartFolderSpec {
    pub id: FolderId,
    pub name: String,
    pub filter: FilterExpr,
    pub group_by: GroupByStrategy,
    pub sort_key: SortKey,
    pub sort_order: SortOrder,
    pub max_results: Option<usize>,
    pub pinned_includes: BTreeSet<TrackId>,
    pub pinned_excludes: BTreeSet<TrackId>,
}

impl SmartFolderSpec {
    pub fn new(id: FolderId, name: impl Into<String>, filter: FilterExpr) -> Self {
        Self {
            id,
            name: name.into(),
            filter,
            group_by: GroupByStrategy::None,
            sort_key: SortKey::TrackOrder,
            sort_order: SortOrder::Ascending,
            max_results: None,
            pinned_includes: BTreeSet::new(),
            pinned_excludes: BTreeSet::new(),
        }
    }

    pub fn validate(&self, limits: AstLimits) -> Result<AstMetrics, SmartFolderError> {
        if self.id.0 == 0 {
            return Err(SmartFolderError::InvalidFolderId);
        }
        if self.name.trim().is_empty() {
            return Err(SmartFolderError::EmptyFolderName);
        }
        validate_ast(&self.filter, limits)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FolderGroupSnapshot {
    pub group_key: String,
    pub track_ids: Vec<TrackId>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SmartFolderSnapshot {
    pub folder_id: FolderId,
    pub folder_name: String,
    pub group_by: GroupByStrategy,
    pub groups: Vec<FolderGroupSnapshot>,
    pub total_evaluated: usize,
    pub total_matched: usize,
    pub total_truncated: usize,
    pub stats: EvalStats,
    pub checksum: u64,
}

impl SmartFolderSnapshot {
    pub fn all_track_ids(&self) -> Vec<TrackId> {
        let mut out = Vec::new();
        for group in &self.groups {
            out.extend_from_slice(&group.track_ids);
        }
        out
    }

    pub fn verify_checksum(&self) -> Result<(), SmartFolderError> {
        let expected = compute_snapshot_checksum(
            self.folder_id,
            &self.folder_name,
            self.group_by,
            &self.groups,
            self.total_evaluated,
            self.total_matched,
            self.total_truncated,
        );
        if expected != self.checksum {
            return Err(SmartFolderError::SnapshotChecksumMismatch {
                expected,
                actual: self.checksum,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnapshotDiff {
    pub added: BTreeSet<TrackId>,
    pub removed: BTreeSet<TrackId>,
    pub moved: BTreeMap<TrackId, (String, String)>,
}

impl SnapshotDiff {
    pub fn is_empty(&self) -> bool {
        self.added.is_empty() && self.removed.is_empty() && self.moved.is_empty()
    }
}

pub fn diff_snapshots(
    previous: &SmartFolderSnapshot,
    current: &SmartFolderSnapshot,
) -> SnapshotDiff {
    let mut prev_map: BTreeMap<TrackId, String> = BTreeMap::new();
    for group in &previous.groups {
        for track_id in &group.track_ids {
            prev_map.insert(*track_id, group.group_key.clone());
        }
    }

    let mut curr_map: BTreeMap<TrackId, String> = BTreeMap::new();
    for group in &current.groups {
        for track_id in &group.track_ids {
            curr_map.insert(*track_id, group.group_key.clone());
        }
    }

    let mut added = BTreeSet::new();
    let mut removed = BTreeSet::new();
    let mut moved = BTreeMap::new();

    for (id, curr_group) in &curr_map {
        match prev_map.get(id) {
            None => {
                added.insert(*id);
            }
            Some(prev_group) if prev_group != curr_group => {
                moved.insert(*id, (prev_group.clone(), curr_group.clone()));
            }
            Some(_) => {}
        }
    }

    for id in prev_map.keys() {
        if !curr_map.contains_key(id) {
            removed.insert(*id);
        }
    }

    SnapshotDiff {
        added,
        removed,
        moved,
    }
}

pub fn evaluate_smart_folder(
    spec: &SmartFolderSpec,
    tracks: &[TrackRecord],
    limits: AstLimits,
) -> Result<SmartFolderSnapshot, SmartFolderError> {
    spec.validate(limits)?;
    ensure_unique_tracks(tracks)?;

    let mut aggregated_stats = EvalStats::default();
    let mut matched_tracks: Vec<&TrackRecord> = Vec::new();

    for track in tracks {
        if spec.pinned_excludes.contains(&track.id) {
            continue;
        }
        if spec.pinned_includes.contains(&track.id) {
            matched_tracks.push(track);
            continue;
        }
        let outcome = evaluate_expr(&spec.filter, track, limits)?;
        aggregated_stats.nodes_visited += outcome.stats.nodes_visited;
        aggregated_stats.short_circuits += outcome.stats.short_circuits;
        if outcome.stats.max_depth_reached > aggregated_stats.max_depth_reached {
            aggregated_stats.max_depth_reached = outcome.stats.max_depth_reached;
        }
        if outcome.matched {
            matched_tracks.push(track);
        }
    }

    matched_tracks.sort_by(|a, b| compare_tracks(a, b, spec.sort_key, spec.sort_order));

    let total_matched = matched_tracks.len();
    let mut total_truncated = 0;
    if let Some(limit) = spec.max_results {
        if matched_tracks.len() > limit {
            total_truncated = matched_tracks.len() - limit;
            matched_tracks.truncate(limit);
        }
    }

    let mut grouped: BTreeMap<String, Vec<TrackId>> = BTreeMap::new();
    for track in matched_tracks {
        let key = group_key_for(track, spec.group_by);
        grouped.entry(key).or_default().push(track.id);
    }

    let groups: Vec<FolderGroupSnapshot> = grouped
        .into_iter()
        .map(|(group_key, track_ids)| FolderGroupSnapshot {
            group_key,
            track_ids,
        })
        .collect();

    let checksum = compute_snapshot_checksum(
        spec.id,
        &spec.name,
        spec.group_by,
        &groups,
        tracks.len(),
        total_matched,
        total_truncated,
    );

    Ok(SmartFolderSnapshot {
        folder_id: spec.id,
        folder_name: spec.name.clone(),
        group_by: spec.group_by,
        groups,
        total_evaluated: tracks.len(),
        total_matched,
        total_truncated,
        stats: aggregated_stats,
        checksum,
    })
}

fn ensure_unique_tracks(tracks: &[TrackRecord]) -> Result<(), SmartFolderError> {
    let mut seen = BTreeSet::new();
    for track in tracks {
        if !seen.insert(track.id) {
            return Err(SmartFolderError::DuplicateTrackId(track.id));
        }
    }
    Ok(())
}

fn compare_tracks(
    a: &TrackRecord,
    b: &TrackRecord,
    sort_key: SortKey,
    sort_order: SortOrder,
) -> std::cmp::Ordering {
    let primary = match sort_key {
        SortKey::TrackOrder => a.order.cmp(&b.order),
        SortKey::TrackName => normalize_token(&a.name).cmp(&normalize_token(&b.name)),
        SortKey::TrackId => a.id.cmp(&b.id),
        SortKey::PluginCount => a.plugins.len().cmp(&b.plugins.len()),
        SortKey::TagCount => a.tags.len().cmp(&b.tags.len()),
        SortKey::ColorHue => {
            let ha = a.color.map(|c| c.hue_deg()).unwrap_or(u16::MAX);
            let hb = b.color.map(|c| c.hue_deg()).unwrap_or(u16::MAX);
            ha.cmp(&hb)
        }
    };
    let directed = match sort_order {
        SortOrder::Ascending => primary,
        SortOrder::Descending => primary.reverse(),
    };
    directed
        .then_with(|| a.order.cmp(&b.order))
        .then_with(|| a.id.cmp(&b.id))
}

fn group_key_for(track: &TrackRecord, strategy: GroupByStrategy) -> String {
    match strategy {
        GroupByStrategy::None => "全部匹配".to_string(),
        GroupByStrategy::ColorPreset => track
            .color
            .map(|c| c.preset.label_zh().to_string())
            .unwrap_or_else(|| "未着色".to_string()),
        GroupByStrategy::ColorFamily => track
            .color
            .map(|c| c.resolved_family().label_zh().to_string())
            .unwrap_or_else(|| "未着色".to_string()),
        GroupByStrategy::TrackKind => track.kind.label_zh().to_string(),
        GroupByStrategy::PrimaryTag => track.primary_tag().unwrap_or_else(|| "无标签".to_string()),
        GroupByStrategy::MuteState => track.mute.group_label_zh().to_string(),
        GroupByStrategy::ArmState => track.arm.group_label_zh().to_string(),
        GroupByStrategy::PluginStatus => track.plugin_status_label_zh().to_string(),
        GroupByStrategy::FolderDepth => format!("层级 {}", track.folder_depth),
    }
}

fn fnv1a_update(hash: &mut u64, bytes: &[u8]) {
    for byte in bytes {
        *hash ^= u64::from(*byte);
        *hash = hash.wrapping_mul(FNV1A_PRIME);
    }
}

fn compute_snapshot_checksum(
    folder_id: FolderId,
    folder_name: &str,
    group_by: GroupByStrategy,
    groups: &[FolderGroupSnapshot],
    total_evaluated: usize,
    total_matched: usize,
    total_truncated: usize,
) -> u64 {
    let mut hash = FNV1A_OFFSET_BASIS;
    fnv1a_update(&mut hash, &folder_id.0.to_le_bytes());
    fnv1a_update(&mut hash, folder_name.as_bytes());
    fnv1a_update(&mut hash, &[0xff]);
    fnv1a_update(&mut hash, &(group_by as u8).to_le_bytes());
    fnv1a_update(&mut hash, &(total_evaluated as u64).to_le_bytes());
    fnv1a_update(&mut hash, &(total_matched as u64).to_le_bytes());
    fnv1a_update(&mut hash, &(total_truncated as u64).to_le_bytes());
    fnv1a_update(&mut hash, &(groups.len() as u64).to_le_bytes());
    for group in groups {
        fnv1a_update(&mut hash, group.group_key.as_bytes());
        fnv1a_update(&mut hash, &[0xfe]);
        fnv1a_update(&mut hash, &(group.track_ids.len() as u64).to_le_bytes());
        for track_id in &group.track_ids {
            fnv1a_update(&mut hash, &track_id.0.to_le_bytes());
        }
    }
    hash
}

#[derive(Debug, Clone)]
pub struct SmartFolderRegistry {
    folders: BTreeMap<FolderId, SmartFolderSpec>,
    limits: AstLimits,
}

impl SmartFolderRegistry {
    pub fn new(limits: AstLimits) -> Self {
        Self {
            folders: BTreeMap::new(),
            limits,
        }
    }

    pub fn register(&mut self, spec: SmartFolderSpec) -> Result<(), SmartFolderError> {
        spec.validate(self.limits)?;
        if self.folders.contains_key(&spec.id) {
            return Err(SmartFolderError::DuplicateFolderId(spec.id));
        }
        self.folders.insert(spec.id, spec);
        Ok(())
    }

    pub fn get(&self, id: FolderId) -> Result<&SmartFolderSpec, SmartFolderError> {
        self.folders
            .get(&id)
            .ok_or(SmartFolderError::FolderNotFound(id))
    }

    pub fn evaluate_all(
        &self,
        tracks: &[TrackRecord],
    ) -> Result<BTreeMap<FolderId, SmartFolderSnapshot>, SmartFolderError> {
        ensure_unique_tracks(tracks)?;
        let mut out = BTreeMap::new();
        for (id, spec) in &self.folders {
            let snap = evaluate_smart_folder(spec, tracks, self.limits)?;
            out.insert(*id, snap);
        }
        Ok(out)
    }

    pub fn len(&self) -> usize {
        self.folders.len()
    }

    pub fn is_empty(&self) -> bool {
        self.folders.is_empty()
    }
}

#[cfg(test)]
mod tests;
